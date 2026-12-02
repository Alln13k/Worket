//! External applications (editors and tools) that can open a project or file.
//! Launching never goes through a shell: the executable is started directly
//! with an explicit argument list.

pub mod commands;
pub mod detect;
pub mod launch;

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::database::new_id;
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    /// "vscode", "cursor", "windsurf", "sublime", "notepadpp", "custom"
    pub kind: String,
    pub exe_path: String,
    pub args: Vec<String>,
    pub detected: bool,
    pub enabled: bool,
    pub position: i64,
    /// Whether the executable currently exists on disk.
    pub available: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInput {
    pub id: Option<String>,
    pub name: String,
    pub exe_path: String,
    pub args: Option<Vec<String>>,
}

const COLS: &str = "id, name, kind, exe_path, args, detected, enabled, position";

fn from_row(r: &Row) -> rusqlite::Result<AppEntry> {
    let exe: String = r.get(3)?;
    let args_json: String = r.get(4)?;
    Ok(AppEntry {
        id: r.get(0)?,
        name: r.get(1)?,
        kind: r.get(2)?,
        available: Path::new(&exe).is_file(),
        exe_path: exe,
        args: serde_json::from_str(&args_json).unwrap_or_else(|_| vec!["{path}".into()]),
        detected: r.get(5)?,
        enabled: r.get(6)?,
        position: r.get(7)?,
    })
}

pub fn list(c: &Connection) -> AppResult<Vec<AppEntry>> {
    let mut stmt = c.prepare(&format!(
        "SELECT {COLS} FROM applications ORDER BY position, name COLLATE NOCASE"
    ))?;
    let rows = stmt.query_map([], from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(c: &Connection, id: &str) -> AppResult<AppEntry> {
    c.query_row(
        &format!("SELECT {COLS} FROM applications WHERE id=?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Application".into()))
}

pub fn save(c: &Connection, input: &AppInput) -> AppResult<AppEntry> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::invalid("Donnez un nom à l'application"));
    }
    let exe = Path::new(input.exe_path.trim());
    if !exe.is_absolute() || !exe.is_file() {
        return Err(AppError::invalid(
            "Choisissez le fichier exécutable de l'application (.exe)",
        ));
    }
    let args = input.args.clone().unwrap_or_else(|| vec!["{path}".into()]);
    let args_json = serde_json::to_string(&args).map_err(|e| AppError::Internal(e.to_string()))?;
    let exe_str = exe.to_string_lossy().into_owned();
    match &input.id {
        Some(id) => {
            get(c, id)?;
            c.execute(
                "UPDATE applications SET name=?2, exe_path=?3, args=?4 WHERE id=?1",
                params![id, name, exe_str, args_json],
            )?;
            get(c, id)
        }
        None => {
            let id = new_id();
            c.execute(
                "INSERT INTO applications(id, name, kind, exe_path, args, detected, position)
                 VALUES (?1,?2,'custom',?3,?4,0,(SELECT COALESCE(MAX(position),-1)+1 FROM applications))",
                params![id, name, exe_str, args_json],
            )?;
            get(c, &id)
        }
    }
}

pub fn set_enabled(c: &Connection, id: &str, enabled: bool) -> AppResult<AppEntry> {
    c.execute(
        "UPDATE applications SET enabled=?2 WHERE id=?1",
        params![id, enabled],
    )?;
    get(c, id)
}

pub fn remove(c: &Connection, id: &str) -> AppResult<()> {
    c.execute("DELETE FROM applications WHERE id=?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests;
