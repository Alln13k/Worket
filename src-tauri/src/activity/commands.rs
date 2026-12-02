use tauri::State;

use super::ActivityEvent;
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub fn activity_list(
    state: State<'_, AppState>,
    project_id: String,
    before: Option<i64>,
    limit: Option<u32>,
) -> AppResult<Vec<ActivityEvent>> {
    state
        .db
        .with(|c| super::list(c, &project_id, before, limit.unwrap_or(100)))
}
