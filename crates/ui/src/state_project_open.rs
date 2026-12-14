//! Opening a project, the window title and posting the program (#6203 split).
//! Provenance: our own app state, moved out of state.rs along its domain seams (#6203).

use super::*;

impl State {
    pub(super) fn open_project_path(&mut self, path: PathBuf) {
        let loaded = new_world();
        // #3608: stamped before the read, so a write during the load asks at the next Save.
        let stamp = camcraft_app::project::DiskStamp::of(&path);
        match project::load_noted(&loaded, &path) {
            Ok(notes) => {
                self.reset_for_open(loaded);
                self.project_path = Some(path.clone());
                self.save_guard.stamp = stamp;
                self.note_recent(camcraft_app::recent::RecentKind::Project, &path);
                // The loaded document is the new clean point (#107).
                self.history.mark_clean();
                self.doc_version += 1;
                // #342: what a migration changed is said, never silent.
                *self.status = if notes.is_empty() {
                    format!("opened {}", path.display())
                } else {
                    format!("opened {} - {}", path.display(), notes.join("; "))
                };
            }
            Err(err) => self.fail("Open", "open failed", format!("{}: {err}", path.display())),
        }
    }

    /// Install a fully loaded replacement (disk or browser bytes, #1613).
    /// User preferences belong to the window, not to either document.
    pub(super) fn reset_for_open(&mut self, loaded: World) {
        self.guided_tool = None;
        use camcraft_app::commands::{color_vision_of, color_vision_set, theme_set};
        theme_set(&loaded, &theme_of(&self.world));
        color_vision_set(&loaded, color_vision_of(&self.world));
        self.reset_document_work();
        self.setups_ui.guide = None;
        self.project_path = None;
        self.project_read_only = false;
        self.hidden_stocks.clear();
        self.hidden_offsets.clear();
        self.shown_setups.clear();
        model::clear_named(&self.world);
        self.history.clear();
        self.post_view = None; // the old document's program is not this one's
        self.post_refusal = None; self.clear_reasons(); // nor its refused post
        self.program_sim = None; // and neither is its stock verdict
        self.field_view = None; // nor its traced stock
        self.field_play = None; // nor its playback
        self.stock_mesh.clear(); // nor the mesh extracted from it
        self.machine_editor = None; // nor a draft over its machine's numbers
        self.post_dialog = None;
        self.post_last_dir = None;
        self.post_last_name = None;
        self.rename_draft = None;
        self.hole_scan = HoleScan::default();
        self.reset_model_group_view();
        self.browser = solidcraft_ui_kit::browser::BrowserState::default();
        // #3608: the old document's stamp and a held Save are dropped; a
        // desktop open stamps its own file after this.
        self.save_guard = crate::save_guard::SaveGuard::default();
        self.world = loaded;
        self.forget_closed_document();
        // #1997: the orbit pivot is the new document's part and stock, never
        // the old document's target (the envelope is not in the bounds).
        self.frame_all();
    }

    #[must_use]
    pub fn window_title(&self) -> String {
        let filename = self.project_path.as_ref().and_then(|path| path.file_name());
        // A leading '*' while the document has unsaved changes (#107).
        let mark = if self.history.is_dirty() { "*" } else { "" };
        // #3609: a project open read-only says so.
        let read_only = if self.project_read_only { " (read-only)" } else { "" };
        match filename {
            Some(name) => format!("{mark}CamCraft - {}{read_only}", name.to_string_lossy()),
            None => format!("{mark}CamCraft - Untitled"),
        }
    }

    /// The file law's third effect (M1.7b): post, or be refused by name.
    /// Like save/open, the outcome is a status line, not a pane error -
    /// and the gate writes nothing on refusal (posting's own law), so a
    /// refused post leaves both the document and any previous program on
    /// disk exactly as they were.
    pub(super) fn post_program_path(&mut self, path: PathBuf) {
        // #388: setups on different machines or posts write one file each.
        match posting::post_mounts(&self.world, &path) {
            Ok(files) if files.len() > 1 => {
                // A program went out: an earlier refusal no longer
                // describes the document's post (#265).
                self.post_last_dir = path
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(PathBuf::from);
                self.post_last_name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(str::to_owned);
                self.post_refusal = None; self.clear_reason("Post warning");
                self.show_posted_mounts(files);
            }
            Ok(files) => {
                let Some(first) = files.into_iter().next() else { return };
                let (path, posted) = (first.path, first.posted);
                self.post_last_dir = path
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(PathBuf::from);
                self.post_last_name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(str::to_owned);
                // A program went out: an earlier refusal no longer
                // describes the document's post (#265).
                self.post_refusal = None; self.clear_reason("Post warning");
                if !posted.bundle_files.is_empty() {
                    self.post_view = None;
                    *self.status = format!(
                        "Agie Wire EDM job prepared in {} ({} controller files, zero working steps)",
                        path.display(), posted.bundle_files.len()
                    );
                    if let Some(review) = posted.controller_review {
                        self.status.push_str(&format!(" — {review}"));
                    }
                    if let Some(note) = posted.not_judged {
                        self.warn_post(&note);
                    }
                    return;
                }
                *self.status = format!(
                    "posted {} op(s), {} lines in {} to {}",
                    posted.ops,
                    posted.lines,
                    posting::unit_word(self.units()),
                    path.display()
                );
                // A program the material sim refused to judge posts
                // only on its generator-time verdicts - and says so on
                // the status line, never silently.
                if let Some(line) = &posted.not_judged {
                    self.warn_post(line);
                }
                self.append_post_warnings(posted.warnings.iter().map(String::as_str));
                // The viewer shows what the gate just wrote - text and
                // positions from the same engine run, so highlighting a
                // line highlights the move that line posts.
                self.post_view = Some(PostView {
                    path,
                    program: posted.program,
                    line_pos: posted.line_pos,
                    open: true,
                    line: 0,
                    blocks: posted.blocks,
                    trace: false,
                    not_judged: posted.not_judged,
                });
            }
            // A refused post leaves any previous program (file and viewer)
            // exactly as it was - the gate writes nothing on refusal. The
            // reason also goes to its own window (#265), because the
            // status line is overwritten by the next click or command.
            Err(err) => {
                let reason = err.to_string();
                *self.status = camcraft_app::post_refusal_note::status_line(&reason);
                self.post_refusal = Some(crate::egui_app::post_refusal::PostRefusal::new(self, path, reason));
            }
        }
    }
}
