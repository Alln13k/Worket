//! File commands. Every call names a project and a path relative to its root;
//! the root is looked up here, never trusted from the UI.

use std::path::PathBuf;

use tauri::State;

use super::ops::{self, FsEntry};
use super::preview::{self, Preview};
use super::search::{self, SearchHit};
use crate::activity;
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::workspace::recent;
use crate::{projects, settings};

pub fn project_root(state: &AppState, project_id: &str) -> AppResult<PathBuf> {
    let root = PathBuf::from(state.db.with(|c| projects::get(c, project_id))?.root_path);
    if !root.is_dir() {
        return Err(AppError::NotFound("Dossier du projet".into()));
    }
    Ok(root)
}

fn ignore(state: &AppState) -> AppResult<Vec<String>> {
    state.db.with(settings::ignore_list)
}

#[tauri::command]
pub fn fs_list(
    state: State<'_, AppState>,
    project_id: String,
    rel_path: String,
) -> AppResult<Vec<FsEntry>> {
    let root = project_root(&state, &project_id)?;
    ops::list_dir(&root, &rel_path, &ignore(&state)?)
}

#[tauri::command]
pub fn fs_create_file(
    state: State<'_, AppState>,
    project_id: String,
    rel_path: String,
) -> AppResult<FsEntry> {
    let root = project_root(&state, &project_id)?;
    ops::create_file(&root, &rel_path)
}

#[tauri::command]
pub fn fs_create_dir(
    state: State<'_, AppState>,
    project_id: String,
    rel_path: String,
) -> AppResult<FsEntry> {
    let root = project_root(&state, &project_id)?;
    ops::create_dir(&root, &rel_path)
}

#[tauri::command]
pub fn fs_rename(
    state: State<'_, AppState>,
    project_id: String,
    rel_path: String,
    new_name: String,
) -> AppResult<FsEntry> {
    let root = project_root(&state, &project_id)?;
    let e = ops::rename(&root, &rel_path, &new_name)?;
    state
        .db
        .with(|c| recent::rename_path(c, &project_id, &rel_path, &e.rel_path))?;
    Ok(e)
}

#[tauri::command]
pub fn fs_move(
    state: State<'_, AppState>,
    project_id: String,
    rel_path: String,
    dest_dir: String,
) -> AppResult<FsEntry> {
    let root = project_root(&state, &project_id)?;
    let e = ops::move_entry(&root, &rel_path, &dest_dir)?;
    state
        .db
        .with(|c| recent::rename_path(c, &project_id, &rel_path, &e.rel_path))?;
    Ok(e)
}

#[tauri::command]
pub fn fs_copy(
    state: State<'_, AppState>,
    project_id: String,
    rel_path: String,
    dest_dir: String,
) -> AppResult<FsEntry> {
    let root = project_root(&state, &project_id)?;
    ops::copy_entry(&root, &rel_path, &dest_dir)
}

/// Sends the entry to the recycle bin (recoverable from Windows).
#[tauri::command]
pub fn fs_delete(
    state: State<'_, AppState>,
    project_id: String,
    rel_path: String,
) -> AppResult<()> {
    let root = project_root(&state, &project_id)?;
    ops::delete_to_trash(&root, &rel_path)?;
    state.db.with(|c| recent::forget(c, &project_id, &rel_path))
}

#[tauri::command]
pub fn fs_preview(
    state: State<'_, AppState>,
    project_id: String,
    rel_path: String,
) -> AppResult<Preview> {
    let root = project_root(&state, &project_id)?;
    preview::preview(&root, &rel_path)
}

#[tauri::command]
pub fn fs_write_text(
    state: State<'_, AppState>,
    project_id: String,
    rel_path: String,
    content: String,
) -> AppResult<FsEntry> {
    let root = project_root(&state, &project_id)?;
    ops::write_text(&root, &rel_path, &content)
}

#[tauri::command]
pub async fn fs_search(
    state: State<'_, AppState>,
    project_id: String,
    query: String,
    content: bool,
) -> AppResult<Vec<SearchHit>> {
    let root = project_root(&state, &project_id)?;
    let ig = ignore(&state)?;
    tauri::async_runtime::spawn_blocking(move || search::search(&root, &query, content, 200, &ig))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

/// Records that a file was opened from WORKET (session memory + recent files).
#[tauri::command]
pub fn fs_mark_opened(
    state: State<'_, AppState>,
    project_id: String,
    rel_path: String,
    session_id: Option<String>,
) -> AppResult<()> {
    state.db.with(|c| {
        match session_id {
            Some(sid) => crate::sessions::touch_file(c, &sid, &rel_path)?,
            None => recent::touch(c, &project_id, &rel_path)?,
        }
        activity::record_merged(c, &project_id, "file_opened", Some(&rel_path))
    })
}
