use tauri::State;

use super::resources::{self, Resource};
use super::{Note, NoteInput};
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub fn note_list(
    state: State<'_, AppState>,
    project_id: Option<String>,
    limit: Option<u32>,
) -> AppResult<Vec<Note>> {
    state
        .db
        .with(|c| super::list(c, project_id.as_deref(), limit.unwrap_or(200)))
}

#[tauri::command]
pub fn note_create(state: State<'_, AppState>, input: NoteInput) -> AppResult<Note> {
    state.db.with(|c| super::create(c, &input))
}

#[tauri::command]
pub fn note_update(
    state: State<'_, AppState>,
    id: String,
    title: String,
    body: String,
) -> AppResult<Note> {
    state.db.with(|c| super::update(c, &id, &title, &body))
}

#[tauri::command]
pub fn note_set_pinned(state: State<'_, AppState>, id: String, pinned: bool) -> AppResult<Note> {
    state.db.with(|c| super::set_pinned(c, &id, pinned))
}

#[tauri::command]
pub fn note_attach(
    state: State<'_, AppState>,
    id: String,
    project_id: Option<String>,
) -> AppResult<Note> {
    state
        .db
        .with(|c| super::attach(c, &id, project_id.as_deref()))
}

#[tauri::command]
pub fn note_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.db.with(|c| super::delete(c, &id))
}

#[tauri::command]
pub fn resource_list(state: State<'_, AppState>, project_id: String) -> AppResult<Vec<Resource>> {
    state.db.with(|c| resources::list(c, &project_id))
}

#[tauri::command]
pub fn resource_add(
    state: State<'_, AppState>,
    project_id: String,
    title: String,
    url: String,
) -> AppResult<Resource> {
    state
        .db
        .with(|c| resources::add(c, &project_id, &title, &url))
}

#[tauri::command]
pub fn resource_remove(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.db.with(|c| resources::remove(c, &id))
}
