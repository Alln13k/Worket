//! Small aggregates for the dashboard.

pub mod commands;

use rusqlite::Connection;
use serde::Serialize;

use crate::error::AppResult;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DaySecs {
    /// YYYY-MM-DD, local day.
    pub day: String,
    pub secs: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekStats {
    pub sessions: i64,
    pub session_secs: i64,
    pub tasks_done: i64,
    pub ideas_added: i64,
    /// The last seven days, oldest first, today last.
    pub days: Vec<DaySecs>,
}

const SESSION_SECS: &str = "CAST(ROUND((julianday(COALESCE(ended_at, last_active_at)) - julianday(started_at)) * 86400) AS INTEGER)";

/// Work done over the last seven days (today included).
pub fn week(c: &Connection) -> AppResult<WeekStats> {
    let since = "date('now', 'localtime', '-6 days')";
    let (sessions, session_secs): (i64, i64) = c.query_row(
        &format!(
            "SELECT COUNT(*), COALESCE(SUM({SESSION_SECS}), 0) FROM sessions
             WHERE date(started_at, 'localtime') >= {since}"
        ),
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let tasks_done: i64 = c.query_row(
        &format!(
            "SELECT COUNT(*) FROM tasks WHERE completed_at IS NOT NULL AND date(completed_at, 'localtime') >= {since}"
        ),
        [],
        |r| r.get(0),
    )?;
    let ideas_added: i64 = c.query_row(
        &format!("SELECT COUNT(*) FROM ideas WHERE date(created_at, 'localtime') >= {since}"),
        [],
        |r| r.get(0),
    )?;
    let mut stmt = c.prepare(&format!(
        "WITH RECURSIVE d(n) AS (SELECT 6 UNION ALL SELECT n - 1 FROM d WHERE n > 0)
         SELECT date('now', 'localtime', '-' || n || ' days') AS day,
                (SELECT COALESCE(SUM({SESSION_SECS}), 0) FROM sessions
                 WHERE date(started_at, 'localtime') = date('now', 'localtime', '-' || n || ' days'))
         FROM d ORDER BY day"
    ))?;
    let days = stmt
        .query_map([], |r| {
            Ok(DaySecs {
                day: r.get(0)?,
                secs: r.get(1)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(WeekStats {
        sessions,
        session_secs,
        tasks_done,
        ideas_added,
        days,
    })
}

#[cfg(test)]
mod tests;
