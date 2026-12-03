//! Hosting and CI services: Vercel, Netlify, GitHub Actions.
//!
//! Tokens are checked against the provider, then stored in the OS credential
//! vault; they never reach SQLite, logs, the webview or the assistant.
//! Everything here reads status from the provider's real API. A deployment is
//! shown as online only when the provider itself reports it ready.

pub mod api;
pub mod commands;

use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::database::{new_id, now};
use crate::error::{AppError, AppResult};

pub const PROVIDERS: &[&str] = &["vercel", "netlify", "github"];

pub fn label(provider: &str) -> &'static str {
    match provider {
        "vercel" => "Vercel",
        "netlify" => "Netlify",
        "github" => "GitHub",
        _ => "Service",
    }
}

pub fn check_provider(provider: &str) -> AppResult<()> {
    if PROVIDERS.contains(&provider) {
        Ok(())
    } else {
        Err(AppError::invalid("Service inconnu"))
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub id: String,
    pub project_id: String,
    pub provider: String,
    pub target_id: String,
    pub target_name: String,
    pub target_url: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub id: String,
    pub name: String,
    pub url: Option<String>,
}

/// One deployment or CI run, as the provider reported it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Deployment {
    pub provider: String,
    pub link_id: String,
    pub id: String,
    /// ready | error | building | queued | canceled | unknown
    pub state: String,
    /// The provider's own word for the state, shown as-is.
    pub raw_state: String,
    pub url: Option<String>,
    pub dashboard_url: Option<String>,
    pub created_at: String,
    pub message: Option<String>,
    pub branch: Option<String>,
    pub environment: Option<String>,
    pub error: Option<String>,
}

fn from_row(r: &Row) -> rusqlite::Result<Link> {
    Ok(Link {
        id: r.get(0)?,
        project_id: r.get(1)?,
        provider: r.get(2)?,
        target_id: r.get(3)?,
        target_name: r.get(4)?,
        target_url: r.get(5)?,
        created_at: r.get(6)?,
    })
}

pub fn links(c: &Connection, project_id: &str) -> AppResult<Vec<Link>> {
    let mut st = c.prepare(
        "SELECT id, project_id, provider, target_id, target_name, target_url, created_at
         FROM project_services WHERE project_id = ?1 ORDER BY created_at",
    )?;
    let rows = st.query_map([project_id], from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn link(c: &Connection, project_id: &str, provider: &str, target: &Target) -> AppResult<Link> {
    check_provider(provider)?;
    if target.id.trim().is_empty() || target.name.trim().is_empty() {
        return Err(AppError::invalid("Cible invalide"));
    }
    c.execute(
        "INSERT INTO project_services (id, project_id, provider, target_id, target_name, target_url, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(project_id, provider, target_id) DO UPDATE SET target_name = excluded.target_name,
           target_url = excluded.target_url",
        params![new_id(), project_id, provider, target.id, target.name, target.url, now()],
    )?;
    links(c, project_id)?
        .into_iter()
        .find(|l| l.provider == provider && l.target_id == target.id)
        .ok_or_else(|| AppError::Internal("Liaison introuvable".into()))
}

pub fn unlink(c: &Connection, id: &str) -> AppResult<()> {
    c.execute("DELETE FROM project_services WHERE id = ?1", [id])?;
    Ok(())
}

pub fn get_link(c: &Connection, id: &str) -> AppResult<Link> {
    c.query_row(
        "SELECT id, project_id, provider, target_id, target_name, target_url, created_at
         FROM project_services WHERE id = ?1",
        [id],
        from_row,
    )
    .map_err(|_| AppError::NotFound("Liaison".into()))
}

// ---- Normalisation of provider answers ----

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .filter(|x| !x.is_empty())
        .map(str::to_string)
}

fn https(u: Option<String>) -> Option<String> {
    u.map(|u| {
        if u.starts_with("http") {
            u
        } else {
            format!("https://{u}")
        }
    })
}

fn ms_to_iso(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|d| d.to_rfc3339())
        .unwrap_or_default()
}

pub fn vercel_state(raw: &str) -> &'static str {
    match raw {
        "READY" => "ready",
        "ERROR" => "error",
        "BUILDING" | "INITIALIZING" => "building",
        "QUEUED" => "queued",
        "CANCELED" => "canceled",
        _ => "unknown",
    }
}

pub fn netlify_state(raw: &str) -> &'static str {
    match raw {
        "ready" => "ready",
        "error" | "rejected" => "error",
        "building" | "uploading" | "uploaded" | "preparing" | "prepared" | "processing"
        | "processed" | "retrying" => "building",
        "new" | "enqueued" | "pending_review" | "accepted" => "queued",
        _ => "unknown",
    }
}

pub fn github_state(status: &str, conclusion: Option<&str>) -> &'static str {
    match (status, conclusion) {
        ("completed", Some("success")) => "ready",
        ("completed", Some("failure" | "timed_out" | "startup_failure")) => "error",
        ("completed", Some("cancelled" | "skipped")) => "canceled",
        ("completed", _) => "unknown",
        ("in_progress", _) => "building",
        _ => "queued",
    }
}

pub fn parse_vercel(link: &Link, v: &Value) -> Vec<Deployment> {
    let Some(list) = v.get("deployments").and_then(Value::as_array) else {
        return vec![];
    };
    list.iter()
        .filter_map(|d| {
            let raw = s(d, "readyState")
                .or_else(|| s(d, "state"))
                .unwrap_or_default();
            let meta = d.get("meta").cloned().unwrap_or(Value::Null);
            Some(Deployment {
                provider: "vercel".into(),
                link_id: link.id.clone(),
                id: s(d, "uid")?,
                state: vercel_state(&raw).into(),
                raw_state: raw,
                url: https(s(d, "url")),
                dashboard_url: s(d, "inspectorUrl"),
                created_at: d
                    .get("createdAt")
                    .or_else(|| d.get("created"))
                    .and_then(Value::as_i64)
                    .map(ms_to_iso)
                    .unwrap_or_default(),
                message: s(&meta, "githubCommitMessage"),
                branch: s(&meta, "githubCommitRef"),
                environment: s(d, "target").or(Some("preview".into())),
                error: s(d, "errorMessage"),
            })
        })
        .collect()
}

pub fn parse_netlify(link: &Link, v: &Value) -> Vec<Deployment> {
    let Some(list) = v.as_array() else {
        return vec![];
    };
    list.iter()
        .filter_map(|d| {
            let raw = s(d, "state").unwrap_or_default();
            Some(Deployment {
                provider: "netlify".into(),
                link_id: link.id.clone(),
                id: s(d, "id")?,
                state: netlify_state(&raw).into(),
                raw_state: raw,
                url: s(d, "deploy_ssl_url").or_else(|| s(d, "ssl_url")),
                dashboard_url: s(d, "admin_url")
                    .map(|a| format!("{a}/deploys/{}", s(d, "id").unwrap_or_default())),
                created_at: s(d, "created_at").unwrap_or_default(),
                message: s(d, "title"),
                branch: s(d, "branch"),
                environment: s(d, "context"),
                error: s(d, "error_message"),
            })
        })
        .collect()
}

pub fn parse_github(link: &Link, v: &Value) -> Vec<Deployment> {
    let Some(list) = v.get("workflow_runs").and_then(Value::as_array) else {
        return vec![];
    };
    list.iter()
        .filter_map(|d| {
            let status = s(d, "status").unwrap_or_default();
            let conclusion = s(d, "conclusion");
            let raw = conclusion.clone().unwrap_or_else(|| status.clone());
            Some(Deployment {
                provider: "github".into(),
                link_id: link.id.clone(),
                id: d.get("id")?.as_i64()?.to_string(),
                state: github_state(&status, conclusion.as_deref()).into(),
                raw_state: raw,
                url: None,
                dashboard_url: s(d, "html_url"),
                created_at: s(d, "created_at").unwrap_or_default(),
                message: s(d, "display_title")
                    .or_else(|| d.get("head_commit").and_then(|h| s(h, "message"))),
                branch: s(d, "head_branch"),
                environment: s(d, "name"),
                error: None,
            })
        })
        .collect()
}

pub fn parse_targets(provider: &str, v: &Value) -> Vec<Target> {
    let list = match provider {
        "vercel" => v.get("projects").and_then(Value::as_array),
        _ => v.as_array(),
    };
    let Some(list) = list else { return vec![] };
    list.iter()
        .filter_map(|t| match provider {
            "vercel" => Some(Target {
                id: s(t, "id")?,
                name: s(t, "name")?,
                url: None,
            }),
            "netlify" => Some(Target {
                id: s(t, "id")?,
                name: s(t, "name")?,
                url: s(t, "ssl_url").or_else(|| s(t, "url")),
            }),
            "github" => Some(Target {
                id: s(t, "full_name")?,
                name: s(t, "full_name")?,
                url: s(t, "html_url"),
            }),
            _ => None,
        })
        .collect()
}

/// Account name shown after a token was accepted.
pub fn parse_account(provider: &str, v: &Value) -> String {
    let n = match provider {
        "vercel" => v
            .get("user")
            .and_then(|u| s(u, "username").or_else(|| s(u, "name"))),
        "netlify" => s(v, "full_name").or_else(|| s(v, "slug")),
        "github" => s(v, "login"),
        _ => None,
    };
    n.unwrap_or_else(|| "compte connecté".into())
}

#[cfg(test)]
mod tests;
