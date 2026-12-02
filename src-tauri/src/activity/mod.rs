//! Project activity timeline. Filesystem events are filtered (`is_noise`) and
//! repeated modifications of one file are coalesced so the timeline stays calm.

pub mod commands;

use chrono::{DateTime, Duration, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::database::now;
use crate::error::AppResult;

/// Repeated `file_modified` events on the same file within this window are merged.
pub const COALESCE_MINUTES: i64 = 10;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEvent {
    pub id: i64,
    pub project_id: String,
    pub kind: String,
    pub path: Option<String>,
    pub detail: Option<String>,
    pub created_at: String,
}

pub fn record(
    c: &Connection,
    project_id: &str,
    kind: &str,
    path: Option<&str>,
    detail: Option<&str>,
) -> AppResult<()> {
    c.execute(
        "INSERT INTO activity(project_id, kind, path, detail, created_at) VALUES (?1,?2,?3,?4,?5)",
        params![project_id, kind, path, detail, now()],
    )?;
    Ok(())
}

/// Like [`record`], but refreshes the latest identical event (same kind and
/// detail) if it is younger than the coalescing window, instead of adding one.
pub fn record_merged(
    c: &Connection,
    project_id: &str,
    kind: &str,
    detail: Option<&str>,
) -> AppResult<()> {
    let since = (Utc::now() - Duration::minutes(COALESCE_MINUTES))
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let existing: Option<i64> = c
        .query_row(
            "SELECT id FROM activity WHERE project_id=?1 AND kind=?2 AND detail IS ?3 AND created_at >= ?4
             AND id = (SELECT MAX(id) FROM activity WHERE project_id=?1)",
            params![project_id, kind, detail, since],
            |r| r.get(0),
        )
        .optional()?;
    match existing {
        Some(id) => {
            c.execute(
                "UPDATE activity SET created_at=?1 WHERE id=?2",
                params![now(), id],
            )?;
            Ok(())
        }
        None => record(c, project_id, kind, None, detail),
    }
}

pub fn record_fs(c: &Connection, project_id: &str, kind: &str, path: &str) -> AppResult<()> {
    record_fs_at(c, project_id, kind, path, Utc::now())
}

pub fn record_fs_at(
    c: &Connection,
    project_id: &str,
    kind: &str,
    path: &str,
    at: DateTime<Utc>,
) -> AppResult<()> {
    let ts = at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    if kind == "file_modified" {
        let since = (at - Duration::minutes(COALESCE_MINUTES))
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let existing: Option<i64> = c
            .query_row(
                "SELECT id FROM activity WHERE project_id=?1 AND path=?2 AND kind IN ('file_modified','file_created') AND created_at >= ?3 ORDER BY id DESC LIMIT 1",
                params![project_id, path, since],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = existing {
            // Keep the event where it is in the list, just refresh its time.
            c.execute(
                "UPDATE activity SET created_at=?1 WHERE id=?2",
                params![ts, id],
            )?;
            return Ok(());
        }
    }
    c.execute(
        "INSERT INTO activity(project_id, kind, path, created_at) VALUES (?1,?2,?3,?4)",
        params![project_id, kind, path, ts],
    )?;
    Ok(())
}

/// Newest first. `before` is an event id for pagination.
pub fn list(
    c: &Connection,
    project_id: &str,
    before: Option<i64>,
    limit: u32,
) -> AppResult<Vec<ActivityEvent>> {
    let mut stmt = c.prepare(
        "SELECT id, project_id, kind, path, detail, created_at FROM activity
         WHERE project_id=?1 AND (?2 IS NULL OR id < ?2)
         ORDER BY id DESC LIMIT ?3",
    )?;
    let rows = stmt.query_map(params![project_id, before, limit], |r| {
        Ok(ActivityEvent {
            id: r.get(0)?,
            project_id: r.get(1)?,
            kind: r.get(2)?,
            path: r.get(3)?,
            detail: r.get(4)?,
            created_at: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Count of events since a timestamp, grouped by kind (used by the resume screen).
pub fn count_since(c: &Connection, project_id: &str, since: &str) -> AppResult<Vec<(String, i64)>> {
    let mut stmt = c.prepare(
        "SELECT kind, COUNT(*) FROM activity WHERE project_id=?1 AND created_at > ?2 GROUP BY kind ORDER BY 2 DESC",
    )?;
    let rows = stmt.query_map(params![project_id, since], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// True for paths that must never reach the timeline: ignored folders,
/// editor swap/backup files, Office lock files, OS metadata.
pub fn is_noise(rel: &str, ignore: &[String]) -> bool {
    let rel = rel.replace('\\', "/");
    let mut parts = rel.split('/').filter(|p| !p.is_empty()).peekable();
    let mut last = "";
    while let Some(part) = parts.next() {
        if ignore.iter().any(|i| i.eq_ignore_ascii_case(part)) {
            return true;
        }
        if parts.peek().is_none() {
            last = part;
        }
    }
    let lower = last.to_ascii_lowercase();
    lower.starts_with("~$")
        || lower.ends_with('~')
        || lower.ends_with(".tmp")
        || lower.ends_with(".temp")
        || lower.ends_with(".swp")
        || lower.ends_with(".swx")
        || lower.ends_with(".crdownload")
        || lower.ends_with(".part")
        || lower.ends_with(".worket-tmp")
        || lower == "thumbs.db"
        || lower == "desktop.ini"
        || lower == ".ds_store"
        || lower.starts_with(".#")
}

#[cfg(test)]
mod tests;
