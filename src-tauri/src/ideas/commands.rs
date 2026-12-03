use serde::Serialize;
use tauri::State;

use super::{Idea, IdeaFilter, IdeaInput};
use crate::error::AppResult;
use crate::projects::Project;
use crate::state::AppState;
use crate::tasks::Task;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdeaToProject {
    pub idea: Idea,
    pub project: Project,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdeaToTask {
    pub idea: Idea,
    pub task: Task,
}

#[tauri::command]
pub fn idea_list(state: State<'_, AppState>, filter: Option<IdeaFilter>) -> AppResult<Vec<Idea>> {
    state
        .db
        .with(|c| super::list(c, &filter.unwrap_or_default()))
}

#[tauri::command]
pub fn idea_get(state: State<'_, AppState>, id: String) -> AppResult<Idea> {
    state.db.with(|c| super::get(c, &id))
}

#[tauri::command]
pub fn idea_create(state: State<'_, AppState>, input: IdeaInput) -> AppResult<Idea> {
    state.db.with(|c| super::create(c, &input))
}

#[tauri::command]
pub fn idea_update(state: State<'_, AppState>, id: String, input: IdeaInput) -> AppResult<Idea> {
    state.db.with(|c| super::update(c, &id, &input))
}

#[tauri::command]
pub fn idea_set_status(state: State<'_, AppState>, id: String, status: String) -> AppResult<Idea> {
    state.db.with(|c| super::set_status(c, &id, &status))
}

#[tauri::command]
pub fn idea_set_pinned(state: State<'_, AppState>, id: String, pinned: bool) -> AppResult<Idea> {
    state.db.with(|c| super::set_pinned(c, &id, pinned))
}

#[tauri::command]
pub fn idea_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.db.with(|c| super::delete(c, &id))
}

#[tauri::command]
pub fn idea_to_project(
    state: State<'_, AppState>,
    id: String,
    root_path: String,
) -> AppResult<IdeaToProject> {
    state.db.with(|c| {
        let (idea, project) = super::to_project(c, &id, &root_path)?;
        Ok(IdeaToProject { idea, project })
    })
}

#[tauri::command]
pub fn idea_to_task(
    state: State<'_, AppState>,
    id: String,
    project_id: Option<String>,
) -> AppResult<IdeaToTask> {
    state.db.with(|c| {
        let (idea, task) = super::to_task(c, &id, project_id.as_deref())?;
        Ok(IdeaToTask { idea, task })
    })
}
