//! Startup reopen of the last open project (#7552): records the active saved
//! project path on clean quit, reopens it at startup when `reopen_last_project`
//! is on and no command-line file was given, and skips reopening one time if
//! `reopening.json` remains from an interrupted startup.
//! Provenance: our own startup persistence over `camcraft_app::prefs`;
//! mirrors SolidCraft's `reopen_designs` / `reopening.json` guard.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::state::State;

/// Last open saved project recorded on clean quit.
pub const LAST_PROJECT_FILE: &str = "last_project.json";
/// One-shot crash guard written while reopening and removed once open finishes.
pub const REOPENING_FILE: &str = "reopening.json";

#[derive(Serialize, Deserialize)]
struct LastProject {
    path: String,
}

fn config_dir_of(state: &State) -> Option<PathBuf> {
    state
        .prefs_path()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .or_else(|| camcraft_app::prefs::store_path().and_then(|p| p.parent().map(Path::to_path_buf)))
}

/// Record the open project path on clean quit (or clear it if unsaved).
pub fn record_clean_quit(config_dir: &Path, project_path: Option<&Path>) {
    let target = config_dir.join(LAST_PROJECT_FILE);
    let Some(path) = project_path else {
        let _ = std::fs::remove_file(&target);
        return;
    };
    if let Some(parent) = target.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let payload = LastProject {
        path: path.to_string_lossy().into_owned(),
    };
    if let Ok(text) = serde_json::to_string_pretty(&payload) {
        let _ = std::fs::write(&target, text);
    }
}

/// Record the clean quit using `state`'s preferences directory.
pub(crate) fn record_clean_quit_for_state(state: &State) {
    if let Some(dir) = config_dir_of(state) {
        record_clean_quit(&dir, state.project_path.as_deref());
    }
}

/// Try to reopen the last project at startup inside `config_dir`.
/// Returns `true` if the project opened (so the Start page stays closed).
pub fn at_start(state: &mut State, files: &[String], config_dir: &Path) -> bool {
    if !files.is_empty() || !state.reopen_last_project {
        return false;
    }
    let guard = config_dir.join(REOPENING_FILE);
    if guard.exists() {
        let _ = std::fs::remove_file(&guard);
        *state.status = "skipped reopening last project after previous interrupted start".to_owned();
        return false;
    }
    let last_file = config_dir.join(LAST_PROJECT_FILE);
    let Ok(text) = std::fs::read_to_string(&last_file) else {
        return false;
    };
    let Ok(parsed) = serde_json::from_str::<LastProject>(&text) else {
        return false;
    };
    if parsed.path.trim().is_empty() {
        return false;
    }
    let path = PathBuf::from(&parsed.path);
    if !path.is_file() {
        let name = path
            .file_name()
            .map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
        *state.status = format!("cannot reopen last project: {name} was not found");
        return false;
    }
    let _ = std::fs::write(&guard, "{}");
    state.open_project_path(path.clone());
    let _ = std::fs::remove_file(&guard);
    state.project_path.as_deref() == Some(path.as_path())
}

/// Startup entrypoint using the live preferences directory.
pub(crate) fn at_start_default(state: &mut State, files: &[String]) -> bool {
    let Some(dir) = config_dir_of(state) else {
        return false;
    };
    at_start(state, files, &dir)
}
