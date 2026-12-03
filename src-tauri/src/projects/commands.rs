use tauri::State;

use super::{objectives, Objective, Project, ProjectFilter, ProjectInput};
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub fn project_list(
    state: State<'_, AppState>,
    filter: Option<ProjectFilter>,
) -> AppResult<Vec<Project>> {
    state
        .db
        .with(|c| super::list(c, &filter.unwrap_or_default()))
}

#[tauri::command]
pub fn project_get(state: State<'_, AppState>, id: String) -> AppResult<Project> {
    state.db.with(|c| super::get(c, &id))
}

#[tauri::command]
pub fn project_create(state: State<'_, AppState>, input: ProjectInput) -> AppResult<Project> {
    state.db.with(|c| super::create(c, &input))
}

#[tauri::command]
pub fn project_update(
    state: State<'_, AppState>,
    id: String,
    input: ProjectInput,
) -> AppResult<Project> {
    state.db.with(|c| super::update(c, &id, &input))
}

#[tauri::command]
pub fn project_relink(
    state: State<'_, AppState>,
    id: String,
    root_path: String,
) -> AppResult<Project> {
    state.db.with(|c| super::relink(c, &id, &root_path))
}

#[tauri::command]
pub fn project_duplicate(
    state: State<'_, AppState>,
    id: String,
    root_path: String,
) -> AppResult<Project> {
    state
        .db
        .with(|c| super::duplicate(c, &id, Some(&root_path)))
}

#[tauri::command]
pub fn project_archive(state: State<'_, AppState>, id: String) -> AppResult<Project> {
    state.watchers.unwatch(&id);
    state.db.with(|c| super::archive(c, &id))
}

#[tauri::command]
pub fn project_restore(state: State<'_, AppState>, id: String) -> AppResult<Project> {
    state.db.with(|c| super::restore(c, &id))
}

/// Removes Worket's data about the project. The folder on disk is untouched.
#[tauri::command]
pub fn project_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.watchers.unwatch(&id);
    state.db.with(|c| super::delete(c, &id))
}

#[tauri::command]
pub fn project_set_pinned(
    state: State<'_, AppState>,
    id: String,
    pinned: bool,
) -> AppResult<Project> {
    state.db.with(|c| super::set_pinned(c, &id, pinned))
}

#[tauri::command]
pub fn project_set_status(
    state: State<'_, AppState>,
    id: String,
    status: String,
) -> AppResult<Project> {
    state.db.with(|c| super::set_status(c, &id, &status))
}

#[tauri::command]
pub fn project_categories(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    state.db.with(super::categories)
}

#[tauri::command]
pub fn objective_list(state: State<'_, AppState>, project_id: String) -> AppResult<Vec<Objective>> {
    state.db.with(|c| objectives::list(c, &project_id))
}

#[tauri::command]
pub fn objective_add(
    state: State<'_, AppState>,
    project_id: String,
    title: String,
) -> AppResult<Objective> {
    state.db.with(|c| objectives::add(c, &project_id, &title))
}

#[tauri::command]
pub fn objective_toggle(
    state: State<'_, AppState>,
    id: String,
    done: bool,
) -> AppResult<Objective> {
    state.db.with(|c| objectives::toggle(c, &id, done))
}

#[tauri::command]
pub fn objective_rename(
    state: State<'_, AppState>,
    id: String,
    title: String,
) -> AppResult<Objective> {
    state.db.with(|c| objectives::rename(c, &id, &title))
}

#[tauri::command]
pub fn objective_remove(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.db.with(|c| objectives::remove(c, &id))
}

#[tauri::command]
pub fn project_set_priority(
    state: State<'_, AppState>,
    id: String,
    priority: String,
) -> AppResult<Project> {
    state.db.with(|c| super::set_priority(c, &id, &priority))
}

#[tauri::command]
pub fn project_set_deadline(
    state: State<'_, AppState>,
    id: String,
    deadline: Option<String>,
) -> AppResult<Project> {
    state
        .db
        .with(|c| super::set_deadline(c, &id, deadline.as_deref()))
}

#[tauri::command]
pub fn project_set_favorite(
    state: State<'_, AppState>,
    id: String,
    favorite: bool,
) -> AppResult<Project> {
    state.db.with(|c| super::set_favorite(c, &id, favorite))
}
