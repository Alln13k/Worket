use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;
use tauri::State;

use super::{EnvOverride, Environment};
use crate::error::{AppError, AppResult};
use crate::projects;
use crate::runner::shell;
use crate::state::AppState;

#[tauri::command]
pub fn devenv_detect(
    state: State<'_, AppState>,
    project_id: String,
    force: Option<bool>,
) -> AppResult<Environment> {
    state
        .db
        .with(|c| super::environment(c, &project_id, force.unwrap_or(false)))
}

#[tauri::command]
pub fn devenv_set_override(
    state: State<'_, AppState>,
    project_id: String,
    value: EnvOverride,
) -> AppResult<Environment> {
    state
        .db
        .with(|c| super::set_override(c, &project_id, &value))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledRuntime {
    pub program: String,
    /// First line of `<program> --version`, None when not installed.
    pub version: Option<String>,
}

/// Asks each runtime for its version (read-only, fixed list of programs).
#[tauri::command]
pub async fn devenv_runtimes(
    state: State<'_, AppState>,
    project_id: String,
    programs: Vec<String>,
) -> AppResult<Vec<InstalledRuntime>> {
    let root: PathBuf = state
        .db
        .with(|c| projects::get(c, &project_id))?
        .root_path
        .into();
    tauri::async_runtime::spawn_blocking(move || {
        programs
            .into_iter()
            .take(12)
            .map(|p| InstalledRuntime {
                version: shell::probe(&p, &root),
                program: p,
            })
            .collect()
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatestVersion {
    pub name: String,
    pub latest: Option<String>,
}

fn registry_url(ecosystem: &str, name: &str) -> Option<String> {
    let ok = !name.is_empty()
        && name.len() < 200
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "@/._-~".contains(ch));
    if !ok {
        return None;
    }
    match ecosystem {
        "node" => Some(format!(
            "https://registry.npmjs.org/{}/latest",
            name.replace('/', "%2F")
        )),
        "rust" => Some(format!("https://crates.io/api/v1/crates/{name}")),
        "python" => Some(format!("https://pypi.org/pypi/{name}/json")),
        "go" => Some(format!(
            "https://proxy.golang.org/{}/@latest",
            name.to_lowercase()
        )),
        _ => None,
    }
}

fn latest_from(ecosystem: &str, v: &serde_json::Value) -> Option<String> {
    let s = match ecosystem {
        "node" => v["version"].as_str(),
        "rust" => v["crate"]["max_stable_version"]
            .as_str()
            .or_else(|| v["crate"]["max_version"].as_str()),
        "python" => v["info"]["version"].as_str(),
        "go" => v["Version"].as_str(),
        _ => None,
    };
    s.map(str::to_string)
}

/// Latest published versions from the public registry, on demand. Never
/// changes the project: upgrading stays the user's decision.
#[tauri::command]
pub async fn devenv_latest_versions(
    ecosystem: String,
    names: Vec<String>,
) -> AppResult<Vec<LatestVersion>> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .user_agent(concat!(
            "Worket/",
            env!("CARGO_PKG_VERSION"),
            " (dependency check)"
        ))
        .build()
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let mut set = tokio::task::JoinSet::new();
    for (i, name) in names.into_iter().take(80).enumerate() {
        let client = client.clone();
        let eco = ecosystem.clone();
        set.spawn(async move {
            let latest = match registry_url(&eco, &name) {
                Some(url) => match client.get(url).send().await {
                    Ok(r) if r.status().is_success() => r
                        .json::<serde_json::Value>()
                        .await
                        .ok()
                        .and_then(|v| latest_from(&eco, &v)),
                    _ => None,
                },
                None => None,
            };
            (i, LatestVersion { name, latest })
        });
    }
    let mut out = vec![];
    while let Some(r) = set.join_next().await {
        if let Ok(x) = r {
            out.push(x);
        }
    }
    out.sort_by_key(|(i, _)| *i);
    Ok(out.into_iter().map(|(_, v)| v).collect())
}
