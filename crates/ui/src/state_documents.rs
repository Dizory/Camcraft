//! Multi-document ownership for the GUI shell (#7030).
//!
//! The active document remains in `State`, so existing callers keep using
//! `state.world` and `state.history`. Inactive documents own a complete boxed
//! `State`; switching moves the states and never clones a Flecs `World`,
//! `History`, receiver, worker, or AI conversation.
//!
//! Provenance: our own lifecycle built on CamCraft's `State`, with the
//! move-only active/parked slot pattern adapted with recorded permission from
//! SolidCraft `crates/ui-egui/src/documents.rs` at
//! `f6c96216790db2919f160f531981975550bf5c6c`, under Apache-2.0
//! (SolidCraft is MIT OR Apache-2.0).

use std::path::Path;

use crate::state::World;
use super::{CommandKind, State};

#[path = "state_documents_shared.rs"]
mod shared;
#[path = "state_documents_types.rs"]
mod types;

pub use types::{DocumentId, DocumentSummary, Documents};
use types::DocumentSlot;

impl State {
    #[must_use]
    pub const fn document_id(&self) -> DocumentId {
        self.documents.active_id
    }
    #[must_use]
    pub fn document_count(&self) -> usize {
        self.documents.count()
    }

    #[must_use]
    pub fn document_summaries(&self) -> Vec<DocumentSummary> {
        if self.documents.slots.is_empty() {
            return vec![summary_of(self.documents.active_id, self, true)];
        }
        self.documents
            .slots
            .iter()
            .map(|slot| match slot {
                Some(slot) => summary_of(slot.id, &slot.state, false),
                None => summary_of(self.documents.active_id, self, true),
            })
            .collect()
    }

    /// Create a blank document when `New` is requested. Reuse an untouched
    /// blank launch tab; otherwise keep the current document and show a new
    /// one beside it.
    pub(crate) fn new_document(&mut self) {
        if self.refuse_document_post() {
            return;
        }
        if self.reusable_blank() {
            let blank = camcraft_app::world::blank_document();
            self.reset_for_open(blank);
        } else {
            let fresh = self.fresh_state();
            self.replace_active_with(fresh);
        }
        self.doc_version = self.doc_version.saturating_add(1);
        self.home_page = None;
        *self.status = String::from("new document");
    }

    /// Install a fully loaded `World`. It replaces an untouched blank tab, or
    /// opens beside the current project in a new tab.
    pub(crate) fn adopt_loaded_document(&mut self, loaded: World) -> bool {
        if self.refuse_document_post() {
            return false;
        }
        if !self.reusable_blank() {
            let fresh = self.fresh_state();
            self.replace_active_with(fresh);
        }
        self.reset_for_open(loaded);
        self.home_page = None;
        true
    }

    #[must_use]
    pub(crate) fn document_for_path(&self, path: &Path) -> Option<DocumentId> {
        if self
            .project_path
            .as_deref()
            .is_some_and(|known| same_file(known, path))
        {
            return Some(self.documents.active_id);
        }
        self.documents
            .slots
            .iter()
            .filter_map(Option::as_ref)
            .find_map(|slot| {
                slot.state
                    .project_path
                    .as_deref()
                    .is_some_and(|known| same_file(known, path))
                    .then_some(slot.id)
            })
    }

    pub(crate) fn active_document_post_target(&self) -> Option<&Path> {
        self.post_jobs.active_target().or_else(|| {
            self.documents.slots.iter().filter_map(Option::as_ref)
                .find_map(|slot| slot.state.post_jobs.active_target())
        })
    }

    fn refuse_document_post(&mut self) -> bool {
        if let Some(path) = self.active_document_post_target() {
            *self.status = format!("document switch or close refused: the post to {} is still running or stopping", path.display());
            true
        } else {
            false
        }
    }

    pub(crate) fn activate_document(&mut self, id: DocumentId) -> bool {
        self.activate_document_inner(id, true)
    }

    pub(crate) fn activate_document_from_mcp(&mut self, id: DocumentId) -> bool {
        self.activate_document_inner(id, false)
    }

    fn activate_document_inner(&mut self, id: DocumentId, pump_mcp: bool) -> bool {
        if id == self.documents.active_id {
            self.home_page = None;
            return true;
        }
        if self.unsaved_prompt.is_some() || self.mode_prompt.is_some() {
            *self.status = String::from("finish the current question before switching documents");
            return false;
        }
        if !self.documents.quitting && self.refuse_document_post() {
            return false;
        }
        // A live MCP request was made against the document that is active now.
        // Answer it before changing which World the global listeners address.
        if pump_mcp {
            crate::mcp_host::pump(self);
        }
        let mut documents = std::mem::take(&mut self.documents);
        documents.ensure_slots();
        let Some(target) = documents
            .slots
            .iter()
            .position(|slot| slot.as_ref().is_some_and(|slot| slot.id == id))
        else {
            self.documents = documents;
            *self.status = format!("document {} is not open", id.value());
            return false;
        };
        let Some(incoming) = documents.slots[target].take() else {
            self.documents = documents;
            *self.status = format!("document {} is not open", id.value());
            return false;
        };
        let old_index = documents.active;
        let old_id = documents.active_id;
        let mut outgoing = std::mem::replace(self, *incoming.state);
        self.swap_application(&mut outgoing);
        self.clear_switch_ephemera();
        outgoing.clear_switch_ephemera();
        if let Some(slot) = documents.slots.get_mut(old_index) {
            *slot = Some(DocumentSlot {
                id: old_id,
                state: Box::new(outgoing),
            });
        } else {
            // This can only happen if the manager was changed externally;
            // restoring the incoming state is safer than dropping either.
            self.documents = documents;
            *self.status = String::from("document switch refused: the tab list changed");
            return false;
        }
        documents.active = target;
        documents.active_id = incoming.id;
        self.documents = documents;
        self.home_page = None;
        true
    }

    pub(crate) fn request_close_document(&mut self, id: DocumentId) {
        self.request_close_document_inner(id, true);
    }

    pub(crate) fn request_close_document_from_mcp(&mut self, id: DocumentId) {
        self.request_close_document_inner(id, false);
    }

    fn request_close_document_inner(&mut self, id: DocumentId, pump_mcp: bool) {
        if self.documents.quitting {
            *self.status = String::from("finish or cancel the quit question first");
            return;
        }
        if self.refuse_document_post() {
            return;
        }
        if !self.activate_document_inner(id, pump_mcp) {
            return;
        }
        if self.document_work_busy() {
            *self.status =
                String::from("document close refused: finish or cancel the running work first");
            return;
        }
        if self.history.is_dirty() && !self.discard_confirmed {
            if self.unsaved_prompt.is_none() {
                self.unsaved_prompt = Some(CommandKind::CloseDocument(id));
            }
            *self.status = String::from("unsaved changes");
            return;
        }
        self.close_active_document();
    }

    pub(crate) fn request_quit_documents(&mut self) {
        if (self.unsaved_prompt.is_some() || self.mode_prompt.is_some()) && !self.documents.quitting {
            *self.status = String::from("finish the current question before quitting");
            return;
        }
        if !self.documents.quitting {
            self.documents.quitting = true;
            self.documents.quit_approved.clear();
        }
        if self.discard_confirmed {
            self.documents
                .quit_approved
                .insert(self.documents.active_id);
        }
        if self.unsaved_prompt.is_some() {
            return;
        }
        let dirty = self.next_dirty_for_quit();
        let Some(id) = dirty else {
            for slot in self.documents.slots.iter_mut().filter_map(Option::as_mut) {
                slot.state.post_jobs.stop();
            }
            self.accept_quit();
            return;
        };
        if id != self.documents.active_id && !self.activate_document(id) {
            self.cancel_document_quit();
            return;
        }
        self.unsaved_prompt = Some(CommandKind::Quit);
        *self.status = String::from("unsaved changes");
    }

    pub(crate) fn approve_current_document_quit(&mut self) {
        self.documents.quitting = true;
        self.documents
            .quit_approved
            .insert(self.documents.active_id);
    }

    pub(crate) fn cancel_document_quit(&mut self) {
        self.documents.quitting = false;
        self.documents.quit_approved.clear();
    }

    pub(crate) fn shutdown_documents(&mut self) {
        self.ai_chat.shutdown();
        for slot in self.documents.slots.iter_mut().filter_map(Option::as_mut) {
            slot.state.ai_chat.shutdown();
        }
    }

    fn fresh_state(&self) -> State {
        State::new()
    }

    fn replace_active_with(&mut self, incoming: State) -> DocumentId {
        let mut documents = std::mem::take(&mut self.documents);
        documents.ensure_slots();
        let old_id = documents.active_id;
        let old_index = documents.active;
        let id = documents.allocate_id();
        let mut outgoing = std::mem::replace(self, incoming);
        self.swap_application(&mut outgoing);
        self.clear_switch_ephemera();
        outgoing.clear_switch_ephemera();
        if let Some(slot) = documents.slots.get_mut(old_index) {
            *slot = Some(DocumentSlot {
                id: old_id,
                state: Box::new(outgoing),
            });
        }
        documents.slots.insert(old_index.saturating_add(1), None);
        documents.active = old_index.saturating_add(1);
        documents.active_id = id;
        self.documents = documents;
        id
    }

    fn reusable_blank(&self) -> bool {
        self.project_path.is_none()
            && self.history.is_empty()
            && self.import.rx.is_none()
            && self.import.queue.is_empty()
            && !self.gen_jobs.busy()
            && !self.post_jobs.busy()
            && !self.ai_chat.is_running()
            && self.ai_chat.turns().is_empty()
    }

    fn document_work_busy(&self) -> bool {
        self.import.rx.is_some()
            || !self.import.queue.is_empty()
            || self.gen_jobs.busy()
            || self.post_jobs.busy()
            || self.ai_chat.is_running()
    }

    fn close_active_document(&mut self) {
        if self.refuse_document_post() {
            return;
        }
        if self.document_work_busy() {
            *self.status =
                String::from("document close refused: finish or cancel the running work first");
            return;
        }
        if self.documents.count() == 1 {
            let mut documents = std::mem::take(&mut self.documents);
            let fresh = self.fresh_state();
            let mut outgoing = std::mem::replace(self, fresh);
            self.swap_application(&mut outgoing);
            self.doc_version = outgoing.doc_version.saturating_add(1);
            let id = documents.allocate_id();
            documents.slots.clear();
            documents.active = 0;
            documents.active_id = id;
            documents.quitting = false;
            documents.quit_approved.clear();
            self.documents = documents;
            outgoing.ai_chat.shutdown();
            self.home_page = Some(self.doc_version);
            *self.status = String::from("closed document");
            drop(outgoing);
            camcraft_app::world::forget_closed_document();
            return;
        }

        let mut documents = std::mem::take(&mut self.documents);
        documents.ensure_slots();
        let old_index = documents.active;
        let target = (old_index + 1 < documents.slots.len())
            .then_some(old_index + 1)
            .or_else(|| old_index.checked_sub(1))
            .filter(|target| documents.slots[*target].is_some());
        let Some(target) = target else {
            self.documents = documents;
            *self.status = String::from("document close refused: no next document is open");
            return;
        };
        let Some(incoming) = documents.slots[target].take() else {
            self.documents = documents;
            *self.status = String::from("document close refused: the next document disappeared");
            return;
        };
        let mut outgoing = std::mem::replace(self, *incoming.state);
        self.swap_application(&mut outgoing);
        self.clear_switch_ephemera();
        outgoing.ai_chat.shutdown();
        documents.slots.remove(old_index);
        let target = target.saturating_sub(usize::from(target > old_index));
        documents.active = target;
        documents.active_id = incoming.id;
        self.documents = documents;
        self.home_page = None;
        *self.status = String::from("closed document");
        drop(outgoing);
        camcraft_app::world::forget_closed_document();
    }

    fn next_dirty_for_quit(&self) -> Option<DocumentId> {
        let approved = &self.documents.quit_approved;
        if self.history.is_dirty() && !approved.contains(&self.documents.active_id) {
            return Some(self.documents.active_id);
        }
        self.documents
            .slots
            .iter()
            .filter_map(Option::as_ref)
            .find_map(|slot| {
                (slot.state.history.is_dirty() && !approved.contains(&slot.id)).then_some(slot.id)
            })
    }

}

fn summary_of(id: DocumentId, state: &State, active: bool) -> DocumentSummary {
    let name = state
        .project_path
        .as_ref()
        .and_then(|path| path.file_name())
        .map_or_else(
            || String::from("Untitled"),
            |name| name.to_string_lossy().into_owned(),
        );
    DocumentSummary {
        id,
        name,
        path: state.project_path.clone(),
        dirty: state.history.is_dirty(),
        read_only: state.project_read_only,
        active,
    }
}

fn same_file(first: &Path, second: &Path) -> bool {
    first == second
        || matches!(
            (std::fs::canonicalize(first), std::fs::canonicalize(second)),
            (Ok(first), Ok(second)) if first == second
        )
}
