use rusqlite::{params, Connection};
use serde::Serialize;

use crate::database::now;
use crate::error::AppResult;

const KEEP_PER_PROJECT: i64 = 50;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentFile {
    pub project_id: String,
    pub project_name: String,
    pub path: String,
    pub opened_at: String,
}

pub fn touch(c: &Connection, project_id: &str, path: &str) -> AppResult<()> {
    touch_at(c, project_id, path, &now())
}

pub fn touch_at(c: &Connection, project_id: &str, path: &str, at: &str) -> AppResult<()> {
    c.execute(
        "INSERT INTO recent_files(project_id, path, opened_at) VALUES (?1,?2,?3)
         ON CONFLICT(project_id, path) DO UPDATE SET opened_at=excluded.opened_at",
        params![project_id, path, at],
    )?;
    c.execute(
        "DELETE FROM recent_files WHERE project_id=?1 AND path NOT IN
         (SELECT path FROM recent_files WHERE project_id=?1 ORDER BY opened_at DESC LIMIT ?2)",
        params![project_id, KEEP_PER_PROJECT],
    )?;
    Ok(())
}

/// Recent files of one project, or across all non-archived projects.
pub fn list(c: &Connection, project_id: Option<&str>, limit: u32) -> AppResult<Vec<RecentFile>> {
    let mut stmt = c.prepare(
        "SELECT r.project_id, p.name, r.path, r.opened_at FROM recent_files r
         JOIN projects p ON p.id = r.project_id
         WHERE (?1 IS NULL OR r.project_id = ?1) AND p.archived_at IS NULL
         ORDER BY r.opened_at DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![project_id, limit], |r| {
        Ok(RecentFile {
            project_id: r.get(0)?,
            project_name: r.get(1)?,
            path: r.get(2)?,
            opened_at: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn rename_path(c: &Connection, project_id: &str, from: &str, to: &str) -> AppResult<()> {
    c.execute(
        "UPDATE OR REPLACE recent_files SET path=?3 WHERE project_id=?1 AND path=?2",
        params![project_id, from, to],
    )?;
    Ok(())
}

pub fn forget(c: &Connection, project_id: &str, path: &str) -> AppResult<()> {
    c.execute(
        "DELETE FROM recent_files WHERE project_id=?1 AND (path=?2 OR path LIKE ?2 || '/%')",
        params![project_id, path],
    )?;
    Ok(())
}
