//! Work sessions and the resume summary.
//!
//! A session starts when a project workspace is opened and ends when the user
//! leaves it or closes Worket. If Worket was killed, the session is closed at
//! its last recorded activity on next launch. The resume summary is built only
//! from what was recorded — nothing is inferred or invented.

pub mod commands;

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;

use crate::activity::{self, ActivityEvent};
use crate::database::{new_id, now};
use crate::error::{AppError, AppResult};
use crate::notes::{self, Note};
use crate::projects::{self, Objective, Project};
use crate::workspace::recent::{self, RecentFile};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub project_id: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub last_active_at: String,
    pub summary: Option<String>,
    pub next_action: Option<String>,
    pub duration_secs: i64,
    pub files_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionFile {
    pub path: String,
    pub first_at: String,
    pub last_at: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Checkpoint {
    pub id: String,
    pub project_id: String,
    pub session_id: Option<String>,
    pub title: String,
    pub body: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentSession {
    pub session: Session,
    pub project_name: String,
    pub project_icon: Option<String>,
    pub project_color: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumeSummary {
    pub project: Project,
    pub active_session: Option<Session>,
    pub last_session: Option<Session>,
    pub last_session_files: Vec<SessionFile>,
    pub recent_files: Vec<RecentFile>,
    /// File events since the start of the last session, newest first.
    pub changes: Vec<ActivityEvent>,
    pub open_objectives: Vec<Objective>,
    pub last_notes: Vec<Note>,
    pub next_action: Option<String>,
    pub checkpoints: Vec<Checkpoint>,
    pub total_sessions: i64,
}

const COLS: &str = "s.id, s.project_id, s.started_at, s.ended_at, s.last_active_at, s.summary, s.next_action,
    CAST(ROUND((julianday(COALESCE(s.ended_at, s.last_active_at)) - julianday(s.started_at)) * 86400) AS INTEGER),
    (SELECT COUNT(*) FROM session_files f WHERE f.session_id = s.id)";

fn from_row(r: &Row) -> rusqlite::Result<Session> {
    Ok(Session {
        id: r.get(0)?,
        project_id: r.get(1)?,
        started_at: r.get(2)?,
        ended_at: r.get(3)?,
        last_active_at: r.get(4)?,
        summary: r.get(5)?,
        next_action: r.get(6)?,
        duration_secs: r.get::<_, Option<i64>>(7)?.unwrap_or(0).max(0),
        files_count: r.get(8)?,
    })
}

fn clean(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn get(c: &Connection, id: &str) -> AppResult<Session> {
    c.query_row(
        &format!("SELECT {COLS} FROM sessions s WHERE s.id=?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Session".into()))
}

pub fn active(c: &Connection, project_id: &str) -> AppResult<Option<Session>> {
    Ok(c.query_row(
        &format!("SELECT {COLS} FROM sessions s WHERE s.project_id=?1 AND s.ended_at IS NULL ORDER BY s.started_at DESC LIMIT 1"),
        [project_id],
        from_row,
    )
    .optional()?)
}

pub fn last_ended(c: &Connection, project_id: &str) -> AppResult<Option<Session>> {
    Ok(c.query_row(
        &format!("SELECT {COLS} FROM sessions s WHERE s.project_id=?1 AND s.ended_at IS NOT NULL ORDER BY s.ended_at DESC LIMIT 1"),
        [project_id],
        from_row,
    )
    .optional()?)
}

pub fn start(c: &Connection, project_id: &str) -> AppResult<Session> {
    projects::get(c, project_id)?;
    c.execute(
        "UPDATE sessions SET ended_at = last_active_at WHERE project_id=?1 AND ended_at IS NULL",
        [project_id],
    )?;
    let id = new_id();
    let ts = now();
    c.execute(
        "INSERT INTO sessions(id, project_id, started_at, last_active_at) VALUES (?1,?2,?3,?3)",
        params![id, project_id, ts],
    )?;
    projects::touch_opened(c, project_id)?;
    activity::record(c, project_id, "session_started", None, None)?;
    get(c, &id)
}

pub fn heartbeat(c: &Connection, session_id: &str) -> AppResult<()> {
    c.execute(
        "UPDATE sessions SET last_active_at=?2 WHERE id=?1 AND ended_at IS NULL",
        params![session_id, now()],
    )?;
    Ok(())
}

pub fn touch_file(c: &Connection, session_id: &str, path: &str) -> AppResult<()> {
    let s = get(c, session_id)?;
    let ts = now();
    c.execute(
        "INSERT INTO session_files(session_id, path, first_at, last_at) VALUES (?1,?2,?3,?3)
         ON CONFLICT(session_id, path) DO UPDATE SET last_at=excluded.last_at, count=count+1",
        params![session_id, path, ts],
    )?;
    recent::touch(c, &s.project_id, path)?;
    heartbeat(c, session_id)
}

pub fn end(
    c: &Connection,
    session_id: &str,
    summary: Option<&str>,
    next_action: Option<&str>,
) -> AppResult<Session> {
    let s = get(c, session_id)?;
    let ts = now();
    c.execute(
        "UPDATE sessions SET ended_at=COALESCE(ended_at, ?2), last_active_at=?2,
            summary=COALESCE(?3, summary), next_action=COALESCE(?4, next_action) WHERE id=?1",
        params![session_id, ts, clean(summary), clean(next_action)],
    )?;
    if s.ended_at.is_none() {
        activity::record(
            c,
            &s.project_id,
            "session_ended",
            None,
            clean(summary).as_deref(),
        )?;
    }
    get(c, session_id)
}

/// Records the project's next step on the running session, or else on the
/// last ended one (the one the resume card reads).
pub fn set_next_action(c: &Connection, project_id: &str, text: &str) -> AppResult<()> {
    let text = clean(Some(text)).ok_or_else(|| AppError::invalid("La prochaine étape est vide"))?;
    let target = match active(c, project_id)? {
        Some(s) => s,
        None => last_ended(c, project_id)?.ok_or_else(|| {
            AppError::invalid("Aucune session pour ce projet : démarrez-en une d'abord")
        })?,
    };
    c.execute(
        "UPDATE sessions SET next_action=?2 WHERE id=?1",
        params![target.id, text],
    )?;
    Ok(())
}

/// Closes sessions left open by a crash at their last recorded activity.
pub fn close_dangling(c: &Connection) -> AppResult<usize> {
    Ok(c.execute(
        "UPDATE sessions SET ended_at = last_active_at WHERE ended_at IS NULL",
        [],
    )?)
}

pub fn session_files(c: &Connection, session_id: &str) -> AppResult<Vec<SessionFile>> {
    let mut stmt = c.prepare(
        "SELECT path, first_at, last_at, count FROM session_files WHERE session_id=?1 ORDER BY last_at DESC LIMIT 30",
    )?;
    let rows = stmt.query_map([session_id], |r| {
        Ok(SessionFile {
            path: r.get(0)?,
            first_at: r.get(1)?,
            last_at: r.get(2)?,
            count: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn list(c: &Connection, project_id: &str, limit: u32) -> AppResult<Vec<Session>> {
    let mut stmt = c.prepare(&format!(
        "SELECT {COLS} FROM sessions s WHERE s.project_id=?1 ORDER BY s.started_at DESC LIMIT ?2"
    ))?;
    let rows = stmt.query_map(params![project_id, limit], from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Last ended sessions across active projects (dashboard).
pub fn recent(c: &Connection, limit: u32) -> AppResult<Vec<RecentSession>> {
    let mut stmt = c.prepare(&format!(
        "SELECT {COLS}, p.name, p.icon, p.color FROM sessions s JOIN projects p ON p.id = s.project_id
         WHERE s.ended_at IS NOT NULL AND p.archived_at IS NULL
           AND s.id = (SELECT s2.id FROM sessions s2 WHERE s2.project_id = s.project_id AND s2.ended_at IS NOT NULL ORDER BY s2.ended_at DESC LIMIT 1)
         ORDER BY s.ended_at DESC LIMIT ?1"
    ))?;
    let rows = stmt.query_map([limit], |r| {
        Ok(RecentSession {
            session: from_row(r)?,
            project_name: r.get(9)?,
            project_icon: r.get(10)?,
            project_color: r.get(11)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn checkpoint_create(
    c: &Connection,
    project_id: &str,
    session_id: Option<&str>,
    title: &str,
    body: Option<&str>,
) -> AppResult<Checkpoint> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::invalid("Donnez un titre au point d'étape"));
    }
    let id = new_id();
    c.execute(
        "INSERT INTO checkpoints(id, project_id, session_id, title, body, created_at) VALUES (?1,?2,?3,?4,?5,?6)",
        params![id, project_id, session_id, title, clean(body), now()],
    )?;
    activity::record(c, project_id, "checkpoint_saved", None, Some(title))?;
    Ok(c.query_row(
        "SELECT id, project_id, session_id, title, body, created_at FROM checkpoints WHERE id=?1",
        [&id],
        checkpoint_row,
    )?)
}

fn checkpoint_row(r: &Row) -> rusqlite::Result<Checkpoint> {
    Ok(Checkpoint {
        id: r.get(0)?,
        project_id: r.get(1)?,
        session_id: r.get(2)?,
        title: r.get(3)?,
        body: r.get(4)?,
        created_at: r.get(5)?,
    })
}

pub fn checkpoints(c: &Connection, project_id: &str, limit: u32) -> AppResult<Vec<Checkpoint>> {
    let mut stmt = c.prepare(
        "SELECT id, project_id, session_id, title, body, created_at FROM checkpoints WHERE project_id=?1 ORDER BY created_at DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![project_id, limit], checkpoint_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn checkpoint_delete(c: &Connection, id: &str) -> AppResult<()> {
    c.execute("DELETE FROM checkpoints WHERE id=?1", [id])?;
    Ok(())
}

pub fn resume_summary(c: &Connection, project_id: &str) -> AppResult<ResumeSummary> {
    let project = projects::get(c, project_id)?;
    let active_session = active(c, project_id)?;
    let last_session = last_ended(c, project_id)?;
    let last_session_files = match &last_session {
        Some(s) => session_files(c, &s.id)?,
        None => vec![],
    };
    let changes = match &last_session {
        Some(s) => {
            let mut stmt = c.prepare(
                "SELECT id, project_id, kind, path, detail, created_at FROM activity
                 WHERE project_id=?1 AND created_at >= ?2 AND kind LIKE 'file_%'
                 ORDER BY id DESC LIMIT 20",
            )?;
            let rows = stmt.query_map(params![project_id, s.started_at], |r| {
                Ok(ActivityEvent {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    kind: r.get(2)?,
                    path: r.get(3)?,
                    detail: r.get(4)?,
                    created_at: r.get(5)?,
                })
            })?;
            rows.collect::<Result<_, _>>()?
        }
        None => vec![],
    };
    let open_objectives = projects::objectives::list(c, project_id)?
        .into_iter()
        .filter(|o| !o.done)
        .collect();
    let total_sessions: i64 = c.query_row(
        "SELECT COUNT(*) FROM sessions WHERE project_id=?1",
        [project_id],
        |r| r.get(0),
    )?;
    Ok(ResumeSummary {
        next_action: last_session.as_ref().and_then(|s| s.next_action.clone()),
        recent_files: recent::list(c, Some(project_id), 8)?,
        last_notes: notes::list(c, Some(project_id), 3)?,
        checkpoints: checkpoints(c, project_id, 3)?,
        project,
        active_session,
        last_session,
        last_session_files,
        changes,
        open_objectives,
        total_sessions,
    })
}

#[cfg(test)]
mod tests;
