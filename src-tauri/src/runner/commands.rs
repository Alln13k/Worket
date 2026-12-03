use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use super::process::{Line, Sink};
use super::profiles::{self, Host, Profile, ProfileInput, ProfileRun, Step};
use super::{store, PortInfo, ProcessRun, RunSpec};
use crate::activity;
use crate::applications;
use crate::error::{AppError, AppResult};
use crate::filesystem::{commands::project_root, paths::resolve_in_root};
use crate::state::AppState;

/// Persists runs and forwards them to the window.
pub struct AppSink(pub AppHandle);

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct OutputEvent<'a> {
    run_id: &'a str,
    lines: Vec<Line>,
}

impl Sink for AppSink {
    fn output(&self, run_id: &str, lines: Vec<Line>) {
        let _ = self
            .0
            .emit("runner://output", OutputEvent { run_id, lines });
    }

    fn update(&self, run: &ProcessRun, log_tail: Option<String>) {
        if let Some(state) = self.0.try_state::<AppState>() {
            let r = state.db.with(|c| {
                store::save(c, run, log_tail.as_deref())?;
                if run.ended_at.is_some() {
                    let what = match run.status.as_str() {
                        "exited" => "command_done",
                        "failed" => "command_failed",
                        _ => "command_stopped",
                    };
                    activity::record(c, &run.project_id, what, None, Some(&run.name))?;
                }
                Ok(())
            });
            if let Err(e) = r {
                log::warn!("run {} not saved: {e}", run.id);
            }
        }
        let _ = self.0.emit("runner://status", run);
    }
}

struct AppHost(AppHandle);

impl Host for AppHost {
    fn spec(&self, profile: &Profile, step: &Step) -> AppResult<RunSpec> {
        let state = self.0.state::<AppState>();
        let root = project_root(&state, &profile.project_id)?;
        let cwd = resolve_in_root(&root, &step.cwd)?;
        Ok(RunSpec {
            project_id: profile.project_id.clone(),
            profile_id: Some(profile.id.clone()),
            name: format!("{} · {}", profile.name, step.name),
            command: step.command.clone(),
            cwd,
            cwd_rel: step.cwd.clone(),
            kind: if step.kind == "task" { "other" } else { "dev" }.into(),
            output_dir: None,
            restart_on_failure: step.restart_on_failure,
        })
    }

    fn open_url(&self, url: &str) -> AppResult<()> {
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(AppError::invalid("Adresse non prise en charge"));
        }
        self.0
            .opener()
            .open_url(url, None::<&str>)
            .map_err(|e| AppError::Internal(e.to_string()))
    }

    fn open_editor(&self, project_id: &str) -> AppResult<()> {
        let state = self.0.state::<AppState>();
        let root = project_root(&state, project_id)?;
        let app = state
            .db
            .with(applications::list)?
            .into_iter()
            .find(|a| a.enabled && a.available)
            .ok_or_else(|| AppError::AppNotFound("éditeur".into()))?;
        applications::launch::launch(&app, &root)
    }

    fn emit(&self, run: &ProfileRun) {
        let _ = self.0.emit("runner://profile", run);
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn runner_start(
    state: State<'_, AppState>,
    project_id: String,
    name: String,
    command: String,
    cwd: Option<String>,
    kind: Option<String>,
    output_dir: Option<String>,
) -> AppResult<ProcessRun> {
    start(&state, &project_id, &name, &command, cwd, kind, output_dir)
}

/// Starts one command the user approved, in a folder inside the project.
pub fn start(
    state: &AppState,
    project_id: &str,
    name: &str,
    command: &str,
    cwd: Option<String>,
    kind: Option<String>,
    output_dir: Option<String>,
) -> AppResult<ProcessRun> {
    let project_id = project_id.to_string();
    let command = command.trim().to_string();
    if command.is_empty() || command.len() > 2000 {
        return Err(AppError::invalid("Commande vide ou trop longue"));
    }
    if command.contains('\n') || command.contains('\r') {
        return Err(AppError::invalid("Une commande tient sur une seule ligne"));
    }
    let root = project_root(state, &project_id)?;
    let cwd_rel = cwd.unwrap_or_default();
    let abs = resolve_in_root(&root, &cwd_rel)?;
    let run = state.runner.start(RunSpec {
        project_id: project_id.clone(),
        profile_id: None,
        name: if name.trim().is_empty() {
            command.clone()
        } else {
            name.trim().to_string()
        },
        command: command.clone(),
        cwd: abs,
        cwd_rel,
        kind: kind.unwrap_or_else(|| "other".into()),
        output_dir,
        restart_on_failure: false,
    })?;
    state
        .db
        .with(|c| activity::record(c, &project_id, "command_started", None, Some(&command)))?;
    Ok(run)
}

#[tauri::command]
pub fn runner_stop(state: State<'_, AppState>, run_id: String) -> AppResult<()> {
    state.runner.stop(&run_id)
}

#[tauri::command]
pub fn runner_active(state: State<'_, AppState>) -> Vec<ProcessRun> {
    state.runner.active()
}

#[tauri::command]
pub fn runner_history(
    state: State<'_, AppState>,
    project_id: String,
    kind: Option<String>,
    limit: Option<i64>,
) -> AppResult<Vec<ProcessRun>> {
    state
        .db
        .with(|c| store::history(c, &project_id, kind.as_deref(), limit.unwrap_or(30)))
}

/// Output of a run: live buffer while it runs, the saved tail afterwards.
#[tauri::command]
pub fn runner_output(state: State<'_, AppState>, run_id: String) -> AppResult<Vec<Line>> {
    if let Some(lines) = state.runner.output(&run_id) {
        return Ok(lines);
    }
    let (_, tail) = state.db.with(|c| store::get(c, &run_id))?;
    Ok(tail
        .lines()
        .map(|t| Line {
            err: false,
            text: t.to_string(),
        })
        .collect())
}

#[tauri::command]
pub async fn runner_port(port: u16) -> PortInfo {
    tauri::async_runtime::spawn_blocking(move || super::port_info(port))
        .await
        .unwrap_or(PortInfo {
            port,
            in_use: false,
            pid: None,
            process_name: None,
        })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    /// Why the command needs a second confirmation, if it does.
    pub destructive: Option<String>,
}

#[tauri::command]
pub fn runner_inspect(command: String) -> Inspection {
    Inspection {
        destructive: super::destructive_reason(&command).map(str::to_string),
    }
}

#[tauri::command]
pub fn profile_list(state: State<'_, AppState>, project_id: String) -> AppResult<Vec<Profile>> {
    state.db.with(|c| profiles::list(c, &project_id))
}

#[tauri::command]
pub fn profile_save(
    state: State<'_, AppState>,
    project_id: String,
    id: Option<String>,
    input: ProfileInput,
) -> AppResult<Profile> {
    state
        .db
        .with(|c| profiles::save(c, &project_id, id.as_deref(), &input))
}

#[tauri::command]
pub fn profile_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.db.with(|c| profiles::delete(c, &id))
}

#[tauri::command]
pub fn profile_start(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> AppResult<ProfileRun> {
    let profile = state.db.with(|c| profiles::get(c, &id))?;
    let run = state
        .profiles
        .start(&state.runner, Arc::new(AppHost(app)), profile.clone())?;
    state.db.with(|c| {
        activity::record(
            c,
            &profile.project_id,
            "profile_started",
            None,
            Some(&profile.name),
        )
    })?;
    Ok(run)
}

#[tauri::command]
pub fn profile_stop(app: AppHandle, state: State<'_, AppState>, id: String) -> usize {
    state.profiles.stop(&state.runner, &AppHost(app), &id)
}

#[tauri::command]
pub fn profile_active(state: State<'_, AppState>) -> Vec<ProfileRun> {
    state.profiles.active()
}
