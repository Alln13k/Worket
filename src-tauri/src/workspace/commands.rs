use tauri::{AppHandle, State};

use super::recent::{self, RecentFile};
use crate::error::AppResult;
use crate::state::AppState;
use crate::{projects, settings};

/// Starts watching the project folder (idempotent).
#[tauri::command]
pub fn workspace_watch(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
) -> AppResult<()> {
    let (root, ignore) = state.db.with(|c| {
        let p = projects::get(c, &project_id)?;
        Ok((p.root_path, settings::ignore_list(c)?))
    })?;
    let root = std::path::PathBuf::from(root);
    if root.is_dir() {
        state.watchers.watch(&app, &project_id, root, ignore)?;
    }
    Ok(())
}

#[tauri::command]
pub fn workspace_unwatch(state: State<'_, AppState>, project_id: String) {
    state.watchers.unwatch(&project_id);
}

#[tauri::command]
pub fn recent_files_list(
    state: State<'_, AppState>,
    project_id: Option<String>,
    limit: Option<u32>,
) -> AppResult<Vec<RecentFile>> {
    state
        .db
        .with(|c| recent::list(c, project_id.as_deref(), limit.unwrap_or(12)))
}
