use tauri::State;

use super::{Task, TaskCounts, TaskFilter, TaskInput};
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub fn task_list(state: State<'_, AppState>, filter: Option<TaskFilter>) -> AppResult<Vec<Task>> {
    state
        .db
        .with(|c| super::list(c, &filter.unwrap_or_default()))
}

#[tauri::command]
pub fn task_get(state: State<'_, AppState>, id: String) -> AppResult<Task> {
    state.db.with(|c| super::get(c, &id))
}

#[tauri::command]
pub fn task_create(state: State<'_, AppState>, input: TaskInput) -> AppResult<Task> {
    state.db.with(|c| super::create(c, &input))
}

#[tauri::command]
pub fn task_update(state: State<'_, AppState>, id: String, input: TaskInput) -> AppResult<Task> {
    state.db.with(|c| super::update(c, &id, &input))
}

#[tauri::command]
pub fn task_set_status(state: State<'_, AppState>, id: String, status: String) -> AppResult<Task> {
    state.db.with(|c| super::set_status(c, &id, &status))
}

#[tauri::command]
pub fn task_move(
    state: State<'_, AppState>,
    id: String,
    status: String,
    before_id: Option<String>,
) -> AppResult<Task> {
    state
        .db
        .with(|c| super::move_task(c, &id, &status, before_id.as_deref()))
}

#[tauri::command]
pub fn task_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.db.with(|c| super::delete(c, &id))
}

#[tauri::command]
pub fn task_timer_start(state: State<'_, AppState>, id: String) -> AppResult<Task> {
    state.db.with(|c| super::timer_start(c, &id))
}

#[tauri::command]
pub fn task_timer_stop(state: State<'_, AppState>, id: String) -> AppResult<Task> {
    state.db.with(|c| super::timer_stop(c, &id))
}

#[tauri::command]
pub fn task_counts(state: State<'_, AppState>) -> AppResult<TaskCounts> {
    state.db.with(super::counts)
}
