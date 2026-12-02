//! Notes (per project, or "quick notes" when not attached to a project)
//! and project resources (links, files, folders).

pub mod commands;
pub mod resources;

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::activity;
use crate::database::{new_id, now};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub project_id: Option<String>,
    pub session_id: Option<String>,
    pub title: String,
    pub body: String,
    pub pinned: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteInput {
    pub project_id: Option<String>,
    pub session_id: Option<String>,
    pub title: String,
    pub body: String,
}

const COLS: &str = "id, project_id, session_id, title, body, pinned, created_at, updated_at";

fn from_row(r: &Row) -> rusqlite::Result<Note> {
    Ok(Note {
        id: r.get(0)?,
        project_id: r.get(1)?,
        session_id: r.get(2)?,
        title: r.get(3)?,
        body: r.get(4)?,
        pinned: r.get(5)?,
        created_at: r.get(6)?,
        updated_at: r.get(7)?,
    })
}

pub fn get(c: &Connection, id: &str) -> AppResult<Note> {
    c.query_row(
        &format!("SELECT {COLS} FROM notes WHERE id=?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Note".into()))
}

/// `project_id = None` lists quick notes (not attached to any project).
pub fn list(c: &Connection, project_id: Option<&str>, limit: u32) -> AppResult<Vec<Note>> {
    let mut stmt = c.prepare(&format!(
        "SELECT {COLS} FROM notes WHERE (?1 IS NULL AND project_id IS NULL) OR project_id = ?1
         ORDER BY pinned DESC, updated_at DESC LIMIT ?2"
    ))?;
    let rows = stmt.query_map(params![project_id, limit], from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn create(c: &Connection, input: &NoteInput) -> AppResult<Note> {
    if input.title.trim().is_empty() && input.body.trim().is_empty() {
        return Err(AppError::invalid("La note est vide"));
    }
    let id = new_id();
    let ts = now();
    c.execute(
        "INSERT INTO notes(id, project_id, session_id, title, body, created_at, updated_at) VALUES (?1,?2,?3,?4,?5,?6,?6)",
        params![id, input.project_id, input.session_id, input.title.trim(), input.body, ts],
    )?;
    if let Some(pid) = &input.project_id {
        let label = if input.title.trim().is_empty() {
            input
                .body
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(80)
                .collect::<String>()
        } else {
            input.title.trim().to_string()
        };
        activity::record(c, pid, "note_created", None, Some(&label))?;
    }
    get(c, &id)
}

pub fn update(c: &Connection, id: &str, title: &str, body: &str) -> AppResult<Note> {
    if title.trim().is_empty() && body.trim().is_empty() {
        return Err(AppError::invalid("La note est vide"));
    }
    let n = c.execute(
        "UPDATE notes SET title=?2, body=?3, updated_at=?4 WHERE id=?1",
        params![id, title.trim(), body, now()],
    )?;
    if n == 0 {
        return Err(AppError::NotFound("Note".into()));
    }
    get(c, id)
}

pub fn set_pinned(c: &Connection, id: &str, pinned: bool) -> AppResult<Note> {
    c.execute(
        "UPDATE notes SET pinned=?2 WHERE id=?1",
        params![id, pinned],
    )?;
    get(c, id)
}

/// Moves a quick note into a project (or back to quick notes with `None`).
pub fn attach(c: &Connection, id: &str, project_id: Option<&str>) -> AppResult<Note> {
    c.execute(
        "UPDATE notes SET project_id=?2, updated_at=?3 WHERE id=?1",
        params![id, project_id, now()],
    )?;
    get(c, id)
}

pub fn delete(c: &Connection, id: &str) -> AppResult<()> {
    c.execute("DELETE FROM notes WHERE id=?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests;
