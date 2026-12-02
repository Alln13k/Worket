use std::path::Path;

use rusqlite::{params, Connection, Row};
use serde::Serialize;

use crate::activity;
use crate::database::{new_id, now};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resource {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub url: String,
    /// "link", "file" or "folder"
    pub kind: String,
    pub created_at: String,
}

fn from_row(r: &Row) -> rusqlite::Result<Resource> {
    Ok(Resource {
        id: r.get(0)?,
        project_id: r.get(1)?,
        title: r.get(2)?,
        url: r.get(3)?,
        kind: r.get(4)?,
        created_at: r.get(5)?,
    })
}

/// Returns (kind, default title) for a URL or an absolute local path.
fn classify(target: &str) -> AppResult<(&'static str, String)> {
    let lower = target.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        let host = target
            .split("://")
            .nth(1)
            .unwrap_or("")
            .split(['/', '?', '#'])
            .next()
            .unwrap_or("")
            .to_string();
        if host.is_empty() || host.contains(' ') {
            return Err(AppError::invalid("Ce lien n'est pas valide"));
        }
        return Ok(("link", host));
    }
    let p = Path::new(target);
    if p.is_absolute() && p.exists() {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| target.to_string());
        return Ok((if p.is_dir() { "folder" } else { "file" }, name));
    }
    Err(AppError::invalid(
        "Entrez un lien commençant par https:// ou le chemin d'un fichier existant",
    ))
}

pub fn add(c: &Connection, project_id: &str, title: &str, target: &str) -> AppResult<Resource> {
    let target = target.trim();
    let (kind, default_title) = classify(target)?;
    let title = if title.trim().is_empty() {
        default_title
    } else {
        title.trim().to_string()
    };
    let id = new_id();
    c.execute(
        "INSERT INTO resources(id, project_id, title, url, kind, created_at) VALUES (?1,?2,?3,?4,?5,?6)",
        params![id, project_id, title, target, kind, now()],
    )?;
    activity::record(c, project_id, "resource_added", Some(target), Some(&title))?;
    Ok(c.query_row(
        "SELECT id, project_id, title, url, kind, created_at FROM resources WHERE id=?1",
        [&id],
        from_row,
    )?)
}

pub fn list(c: &Connection, project_id: &str) -> AppResult<Vec<Resource>> {
    let mut stmt = c.prepare(
        "SELECT id, project_id, title, url, kind, created_at FROM resources WHERE project_id=?1 ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map([project_id], from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(c: &Connection, id: &str) -> AppResult<Resource> {
    c.query_row(
        "SELECT id, project_id, title, url, kind, created_at FROM resources WHERE id=?1",
        [id],
        from_row,
    )
    .map_err(|_| AppError::NotFound("Ressource".into()))
}

pub fn remove(c: &Connection, id: &str) -> AppResult<()> {
    c.execute("DELETE FROM resources WHERE id=?1", [id])?;
    Ok(())
}
