use tauri::State;

use super::DnaSection;
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub fn dna_get(state: State<'_, AppState>, project_id: String) -> AppResult<Vec<DnaSection>> {
    state.db.with(|c| super::get(c, &project_id))
}

#[tauri::command]
pub fn dna_save(
    state: State<'_, AppState>,
    project_id: String,
    key: String,
    body: String,
) -> AppResult<DnaSection> {
    state.db.with(|c| super::save(c, &project_id, &key, &body))
}
