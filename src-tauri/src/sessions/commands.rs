use tauri::State;

use super::{Checkpoint, RecentSession, ResumeSummary, Session, SessionFile};
use crate::error::AppResult;
use crate::state::AppState;

#[tauri::command]
pub fn session_start(state: State<'_, AppState>, project_id: String) -> AppResult<Session> {
    state.db.with(|c| super::start(c, &project_id))
}

#[tauri::command]
pub fn session_heartbeat(state: State<'_, AppState>, session_id: String) -> AppResult<()> {
    state.db.with(|c| super::heartbeat(c, &session_id))
}

#[tauri::command]
pub fn session_end(
    state: State<'_, AppState>,
    session_id: String,
    summary: Option<String>,
    next_action: Option<String>,
) -> AppResult<Session> {
    state
        .db
        .with(|c| super::end(c, &session_id, summary.as_deref(), next_action.as_deref()))
}

#[tauri::command]
pub fn session_active(
    state: State<'_, AppState>,
    project_id: String,
) -> AppResult<Option<Session>> {
    state.db.with(|c| super::active(c, &project_id))
}

#[tauri::command]
pub fn session_list(
    state: State<'_, AppState>,
    project_id: String,
    limit: Option<u32>,
) -> AppResult<Vec<Session>> {
    state
        .db
        .with(|c| super::list(c, &project_id, limit.unwrap_or(50)))
}

#[tauri::command]
pub fn session_files(
    state: State<'_, AppState>,
    session_id: String,
) -> AppResult<Vec<SessionFile>> {
    state.db.with(|c| super::session_files(c, &session_id))
}

#[tauri::command]
pub fn sessions_recent(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> AppResult<Vec<RecentSession>> {
    state.db.with(|c| super::recent(c, limit.unwrap_or(6)))
}

#[tauri::command]
pub fn resume_summary(state: State<'_, AppState>, project_id: String) -> AppResult<ResumeSummary> {
    state.db.with(|c| super::resume_summary(c, &project_id))
}

#[tauri::command]
pub fn checkpoint_create(
    state: State<'_, AppState>,
    project_id: String,
    session_id: Option<String>,
    title: String,
    body: Option<String>,
) -> AppResult<Checkpoint> {
    state.db.with(|c| {
        super::checkpoint_create(
            c,
            &project_id,
            session_id.as_deref(),
            &title,
            body.as_deref(),
        )
    })
}

#[tauri::command]
pub fn checkpoint_list(
    state: State<'_, AppState>,
    project_id: String,
) -> AppResult<Vec<Checkpoint>> {
    state.db.with(|c| super::checkpoints(c, &project_id, 100))
}

#[tauri::command]
pub fn checkpoint_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.db.with(|c| super::checkpoint_delete(c, &id))
}
