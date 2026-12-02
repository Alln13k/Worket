use tauri::State;

use super::Settings;
use crate::database::backup::{self, BackupInfo};
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> AppResult<Settings> {
    state.db.with(super::get_all)
}

#[tauri::command]
pub fn settings_set(state: State<'_, AppState>, key: String, value: String) -> AppResult<Settings> {
    state.db.with(|c| {
        super::set(c, &key, &value)?;
        super::get_all(c)
    })
}

#[tauri::command]
pub fn backup_create(state: State<'_, AppState>) -> AppResult<BackupInfo> {
    let dir = state.backups_dir();
    let path = backup::create(&state.db, &dir)?;
    let keep = state.db.with(super::get_all)?.backup_keep as usize;
    backup::rotate(&dir, keep)?;
    backup::list(&dir)?
        .into_iter()
        .find(|b| std::path::Path::new(&b.path) == path)
        .ok_or_else(|| crate::error::AppError::NotFound("Sauvegarde".into()))
}

#[tauri::command]
pub fn backup_list(state: State<'_, AppState>) -> AppResult<Vec<BackupInfo>> {
    backup::list(&state.backups_dir())
}

/// Restores a backup. A safety backup of the current state is taken first.
#[tauri::command]
pub fn backup_restore(state: State<'_, AppState>, file_name: String) -> AppResult<()> {
    let dir = state.backups_dir();
    let target = backup::list(&dir)?
        .into_iter()
        .find(|b| b.file_name == file_name)
        .ok_or_else(|| crate::error::AppError::NotFound("Sauvegarde".into()))?;
    backup::create_named(
        &state.db,
        &dir,
        &format!(
            "worket-{}-avant-restauration.db",
            chrono::Local::now().format("%Y-%m-%dT%H%M%S")
        ),
    )?;
    backup::restore(&state.db, std::path::Path::new(&target.path))
}

#[tauri::command]
pub fn data_dir_path(state: State<'_, AppState>) -> String {
    state.data_dir.to_string_lossy().into_owned()
}
