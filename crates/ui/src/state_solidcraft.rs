//! Desktop SolidCraft selection (#10107). Read and mesh on the import worker.
//! Only the final checked batch can change the document.
//! Provenance: CamCraft's SolidCraft catalog and import commands.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, atomic::AtomicBool};

use camcraft_app::commands::solidcraft_selection::{self, Role};
use camcraft_app::commands::{CommandError, ImportModel};
use camcraft_app::geometry::{import, solidcraft, with_user_stop};
use camcraft_app::schema::ModelSource;
use camcraft_app::{model, setup};

use super::State;
use super::import_fields::ImportReply;
use super::import_run::ImportTask;

pub(crate) struct Row {
    id: usize,
    pub title: String,
    pub placement: String,
    pub axes: String,
    pub hidden: bool,
    pub checked: bool,
    pub name: String,
    pub role: Role,
    search: String,
}

pub(crate) struct Chooser {
    path: PathBuf,
    digest: String,
    pub file: String,
    pub setup: Option<String>,
    pub rows: Vec<Row>,
    pub filter: String,
    pub matching: Vec<usize>,
    pub page: usize,
    pub error: Option<String>,
}

impl Chooser {
    fn new(path: &Path, digest: String, catalog: &solidcraft::Bodies) -> Self {
        let mut names = HashSet::new();
        let mut rows = Vec::new();
        for item in catalog.items() {
            let [x, y, z, t] = item.transform;
            let (title, parent) = match item.occurrence {
                Some(id) => (
                    format!("{} / {}", item.label, item.body),
                    format!("Component {} · occurrence {id}", item.component),
                ),
                None => (item.body.clone(), format!("Root · body {}", item.id + 1)),
            };
            let placement = format!(
                "{parent} · X {:.3}   Y {:.3}   Z {:.3} mm",
                t[0], t[1], t[2]
            );
            let axes = format!("Local axes in assembly coordinates\nX {x:?}\nY {y:?}\nZ {z:?}");
            let mut name = if item.occurrence.is_some() {
                format!("{} ({})", item.body, item.label)
            } else {
                item.body.clone()
            };
            if name.trim().is_empty()
                || name.len() > 256
                || name.chars().any(char::is_control)
                || names.contains(&name)
            {
                name = format!("Body {}", item.id + 1);
                while names.contains(&name) {
                    name.push('_');
                }
            }
            names.insert(name.clone());
            rows.push(Row {
                id: item.id,
                search: format!("{title} {parent}").to_lowercase(),
                title,
                placement,
                axes,
                hidden: item.hidden,
                name,
                role: Role::Model,
                checked: false,
            });
        }
        Self {
            path: path.to_owned(),
            digest,
            file: State::file_name(path),
            setup: None,
            filter: String::new(),
            matching: (0..rows.len()).collect(),
            page: 0,
            rows,
            error: None,
        }
    }

    pub fn filter_changed(&mut self) {
        let needle = self.filter.trim().to_lowercase();
        self.matching = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| row.search.contains(&needle).then_some(i))
            .collect();
        self.page = 0;
    }
}

pub(super) struct Selection {
    digest: String,
    setup: Option<String>,
    picks: Vec<(usize, String, Role)>,
}

pub(crate) struct Selected {
    setup: Option<String>,
    rows: Vec<(String, Role, solidcraft::Snapshot)>,
}

fn read(path: &Path) -> Result<(Vec<u8>, String), CommandError> {
    let bytes = camcraft_app::data_dir::read_bounded_bytes(path, solidcraft::MAX_SC_BYTES as u64)
        .map_err(import::ImportError::Io)?;
    let digest = solidcraft::sha256_hex(&bytes);
    Ok((bytes, digest))
}

fn refused(error: solidcraft::SolidcraftError) -> CommandError {
    import::ImportError::Solidcraft(error.to_string()).into()
}

/// Keep the linked single-body path, including older cache formats. A
/// selection is offered only for designs with multiple or placed bodies.
pub(super) fn open(path: &Path, stop: Arc<AtomicBool>) -> Result<ImportReply, CommandError> {
    with_user_stop(stop, || {
        let (bytes, digest) = read(path)?;
        let file = path.to_string_lossy();
        match ImportModel::from_bytes(&file, &bytes, None) {
            Ok(cmd) => {
                let source = ModelSource {
                    path: file.into_owned(),
                    sha256: digest,
                    base: None,
                };
                Ok(ImportReply::Single(Box::new(cmd.with_source(Some(source)))))
            }
            Err(error @ CommandError::Import(import::ImportError::Solidcraft(_))) => {
                let catalog = solidcraft::Bodies::read(&bytes).map_err(refused)?;
                if matches!(catalog.items(), [single] if single.occurrence.is_none()) {
                    return Err(error);
                }
                Ok(ImportReply::Choose(Box::new(Chooser::new(
                    path, digest, &catalog,
                ))))
            }
            Err(error) => Err(error),
        }
    })
}

impl Selection {
    pub(super) fn mesh(
        &self,
        path: &Path,
        stop: Arc<AtomicBool>,
    ) -> Result<ImportReply, CommandError> {
        with_user_stop(stop, || {
            let (bytes, digest) = read(path)?;
            if digest != self.digest {
                return Err(CommandError::Needs(
                    "The SolidCraft file changed. Open it again to choose bodies.".into(),
                ));
            }
            let catalog = solidcraft::Bodies::read(&bytes).map_err(refused)?;
            drop(bytes);
            let ids: Vec<_> = self.picks.iter().map(|p| p.0).collect();
            let parts = catalog
                .selected(&ids, import::MAX_FACETS, import::step::CHORD_CAP)
                .map_err(refused)?;
            let rows = self
                .picks
                .iter()
                .zip(parts)
                .map(|((_, name, role), part)| (name.clone(), *role, part))
                .collect();
            Ok(ImportReply::Selected(Selected {
                setup: self.setup.clone(),
                rows,
            }))
        })
    }
}

impl State {
    pub(super) fn can_choose_solidcraft(&self, path: &Path) -> bool {
        matches!(
            import::format_from_path(path),
            Ok(import::Format::Solidcraft)
        ) && !self.link_watch.refreshing(path)
    }

    pub(crate) fn solidcraft_choice(&self) -> Option<&Chooser> {
        self.import.chooser.as_deref()
    }

    pub(crate) fn solidcraft_choice_mut(&mut self) -> Option<&mut Chooser> {
        self.import.chooser.as_deref_mut()
    }

    pub(super) fn offer_solidcraft(&mut self, mut choice: Box<Chooser>) {
        self.import.started = None;
        self.import.file = None;
        if let Some(binding) = self.import_as_fixture.take() {
            choice.setup = binding;
            for row in &mut choice.rows {
                row.role = Role::Fixture;
            }
        } else {
            choice.setup = setup::active(&self.world);
        }
        *self.status = format!("Choose bodies to import from {}", choice.file);
        self.import.chooser = Some(choice);
    }

    pub(super) fn resolve_solidcraft(&mut self, confirm: bool) {
        let Some(mut choice) = self.import.chooser.take() else {
            return;
        };
        if !confirm {
            *self.status = format!("import of {} cancelled", choice.file);
            self.promote_step_units_question();
            return;
        }
        let mut picks = Vec::new();
        let mut names = HashSet::new();
        let mut stock = false;
        let result = choice
            .rows
            .iter()
            .filter(|row| row.checked)
            .try_for_each(|row| {
                solidcraft_selection::check_name(&self.world, &row.name)?;
                if !names.insert(&row.name) {
                    return Err(CommandError::NameConflict(row.name.clone()));
                }
                if row.role == Role::Stock && std::mem::replace(&mut stock, true) {
                    return Err(CommandError::Needs("Choose only one stock body.".into()));
                }
                picks.push((row.id, row.name.clone(), row.role));
                Ok(())
            });
        if result.is_err() || picks.is_empty() {
            choice.error = Some(
                result
                    .err()
                    .map_or_else(|| "Select at least one body.".into(), |e| e.to_string()),
            );
            self.import.chooser = Some(choice);
            return;
        }
        let selection = Selection {
            digest: choice.digest,
            setup: choice.setup,
            picks,
        };
        self.start_import_task(choice.path, ImportTask::Select(Arc::new(selection)));
    }

    pub(super) fn land_solidcraft(&mut self, batch: Selected) {
        let file = self.import.file.take();
        self.import.started = None;
        let count = batch.rows.len();
        let first = model::model_entities(&self.world).is_empty();
        let watch = camcraft_app::wcs_origin_watch::OriginWatch::take(&self.world);
        match solidcraft_selection::prepare(&self.world, batch.setup.as_deref(), batch.rows) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                self.import.failure = None;
                self.clear_reason("Open");
                self.clear_reason("Drop");
                self.note_recent_model(file.as_deref());
                if first {
                    self.frame_all();
                }
                *self.status = match count {
                    1 => "Imported one independent SolidCraft model".into(),
                    _ => format!("Imported {count} independent SolidCraft models"),
                };
                self.tell_moved_origins(&watch);
            }
            Err(error) => self.import_failed(file.as_deref(), error.to_string()),
        }
        self.promote_step_units_question();
    }
}

#[cfg(test)]
#[path = "state_solidcraft_tests.rs"]
mod tests;
