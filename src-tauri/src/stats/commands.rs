use tauri::State;

use super::WeekStats;
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub fn stats_week(state: State<'_, AppState>) -> AppResult<WeekStats> {
    state.db.with(super::week)
}
