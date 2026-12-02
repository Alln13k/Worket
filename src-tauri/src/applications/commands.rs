use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use super::{detect, launch, AppEntry, AppInput};
use crate::error::{AppError, AppResult};
use crate::filesystem::{commands::project_root, paths::resolve_in_root};
use crate::state::AppState;
use crate::{activity, sessions, workspace::recent};

#[tauri::command]
pub fn apps_list(state: State<'_, AppState>) -> AppResult<Vec<AppEntry>> {
    state.db.with(super::list)
}

#[tauri::command]
pub async fn apps_detect(state: State<'_, AppState>) -> AppResult<Vec<AppEntry>> {
    let found = tauri::async_runtime::spawn_blocking(detect::detect_all)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
    state.db.with(|c| {
        detect::sync(c, &found)?;
        super::list(c)
    })
}

#[tauri::command]
pub fn apps_save(state: State<'_, AppState>, input: AppInput) -> AppResult<AppEntry> {
    state.db.with(|c| super::save(c, &input))
}

#[tauri::command]
pub fn apps_set_enabled(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> AppResult<AppEntry> {
    state.db.with(|c| super::set_enabled(c, &id, enabled))
}

#[tauri::command]
pub fn apps_remove(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.db.with(|c| super::remove(c, &id))
}

/// Opens the project folder (or one of its files) in a configured application.
#[tauri::command]
pub fn open_in_app(
    state: State<'_, AppState>,
    app_id: String,
    project_id: String,
    rel_path: Option<String>,
    session_id: Option<String>,
) -> AppResult<()> {
    let root = project_root(&state, &project_id)?;
    let target = match &rel_path {
        Some(r) if !r.is_empty() => resolve_in_root(&root, r)?,
        _ => root.clone(),
    };
    let app = state.db.with(|c| super::get(c, &app_id))?;
    launch::launch(&app, &target)?;
    state.db.with(|c| {
        if let Some(r) = rel_path.as_deref().filter(|r| !r.is_empty()) {
            match &session_id {
                Some(sid) => sessions::touch_file(c, sid, r)?,
                None => recent::touch(c, &project_id, r)?,
            }
        }
        activity::record(
            c,
            &project_id,
            "opened_in_app",
            rel_path.as_deref(),
            Some(&app.name),
        )
    })
}

/// Opens a project file with the default Windows application for its type.
#[tauri::command]
pub fn open_with_default(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    rel_path: String,
    session_id: Option<String>,
) -> AppResult<()> {
    let root = project_root(&state, &project_id)?;
    let target = resolve_in_root(&root, &rel_path)?;
    app.opener()
        .open_path(target.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::Internal(format!("Impossible d'ouvrir ce fichier : {e}")))?;
    state.db.with(|c| match &session_id {
        Some(sid) => sessions::touch_file(c, sid, &rel_path),
        None => recent::touch(c, &project_id, &rel_path),
    })
}

/// Shows the file or folder in the Windows Explorer.
#[tauri::command]
pub fn reveal_in_explorer(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    rel_path: Option<String>,
) -> AppResult<()> {
    let root = project_root(&state, &project_id)?;
    let target = match rel_path {
        Some(r) if !r.is_empty() => resolve_in_root(&root, &r)?,
        _ => root,
    };
    let res = if target.is_dir() && rel_path_is_root(&target, &state, &project_id) {
        app.opener()
            .open_path(target.to_string_lossy(), None::<&str>)
    } else {
        app.opener().reveal_item_in_dir(&target)
    };
    res.map_err(|e| AppError::Internal(format!("Impossible d'ouvrir l'Explorateur : {e}")))
}

fn rel_path_is_root(target: &std::path::Path, state: &AppState, project_id: &str) -> bool {
    project_root(state, project_id)
        .ok()
        .and_then(|r| r.canonicalize().ok())
        .map(|r| r == target)
        .unwrap_or(false)
}

/// Opens a resource: web links in the browser, local files with their default app.
#[tauri::command]
pub fn open_resource(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    let r = state.db.with(|c| crate::notes::resources::get(c, &id))?;
    let res = if r.kind == "link" {
        app.opener().open_url(&r.url, None::<&str>)
    } else {
        if !std::path::Path::new(&r.url).exists() {
            return Err(AppError::NotFound(r.title));
        }
        app.opener().open_path(&r.url, None::<&str>)
    };
    res.map_err(|e| AppError::Internal(e.to_string()))
}
