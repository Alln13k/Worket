use rusqlite::{params, Connection, OptionalExtension, Row};

use super::model::Objective;
use crate::database::{new_id, now};
use crate::error::{AppError, AppResult};

fn from_row(r: &Row) -> rusqlite::Result<Objective> {
    Ok(Objective {
        id: r.get(0)?,
        project_id: r.get(1)?,
        title: r.get(2)?,
        done: r.get(3)?,
        position: r.get(4)?,
        created_at: r.get(5)?,
        completed_at: r.get(6)?,
    })
}

const COLS: &str = "id, project_id, title, done, position, created_at, completed_at";

pub fn get(c: &Connection, id: &str) -> AppResult<Objective> {
    c.query_row(
        &format!("SELECT {COLS} FROM objectives WHERE id=?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Objectif".into()))
}

pub fn list(c: &Connection, project_id: &str) -> AppResult<Vec<Objective>> {
    let mut stmt = c.prepare(&format!(
        "SELECT {COLS} FROM objectives WHERE project_id=?1 ORDER BY done, position, created_at"
    ))?;
    let rows = stmt.query_map([project_id], from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn add(c: &Connection, project_id: &str, title: &str) -> AppResult<Objective> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::invalid("L'objectif ne peut pas être vide"));
    }
    let id = new_id();
    let pos: i64 = c.query_row(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM objectives WHERE project_id=?1",
        [project_id],
        |r| r.get(0),
    )?;
    c.execute(
        "INSERT INTO objectives(id, project_id, title, position, created_at) VALUES (?1,?2,?3,?4,?5)",
        params![id, project_id, title, pos, now()],
    )?;
    crate::activity::record(c, project_id, "objective_added", None, Some(title))?;
    get(c, &id)
}

pub fn toggle(c: &Connection, id: &str, done: bool) -> AppResult<Objective> {
    let completed = if done { Some(now()) } else { None };
    let n = c.execute(
        "UPDATE objectives SET done=?2, completed_at=?3 WHERE id=?1",
        params![id, done, completed],
    )?;
    if n == 0 {
        return Err(AppError::NotFound("Objectif".into()));
    }
    let o = get(c, id)?;
    if done {
        crate::activity::record(c, &o.project_id, "objective_done", None, Some(&o.title))?;
    }
    Ok(o)
}

pub fn rename(c: &Connection, id: &str, title: &str) -> AppResult<Objective> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::invalid("L'objectif ne peut pas être vide"));
    }
    c.execute(
        "UPDATE objectives SET title=?2 WHERE id=?1",
        params![id, title],
    )?;
    get(c, id)
}

pub fn remove(c: &Connection, id: &str) -> AppResult<()> {
    c.execute("DELETE FROM objectives WHERE id=?1", [id])?;
    Ok(())
}
