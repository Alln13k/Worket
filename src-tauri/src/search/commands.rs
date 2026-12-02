use tauri::State;

use super::GlobalHit;
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub fn global_search(
    state: State<'_, AppState>,
    query: String,
    limit: Option<u32>,
) -> AppResult<Vec<GlobalHit>> {
    state
        .db
        .with(|c| super::global_search(c, &query, limit.unwrap_or(30)))
}
