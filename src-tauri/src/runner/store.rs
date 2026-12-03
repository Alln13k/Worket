//! Run history in SQLite.

use rusqlite::{params, Connection, OptionalExtension, Row};

use super::process::ProcessRun;
use crate::database::now;
use crate::error::{AppError, AppResult};

const COLS: &str = "id, project_id, profile_id, name, command, cwd, kind, pid, status, exit_code, port, output_dir, started_at, ended_at, restarts";

fn row(r: &Row) -> rusqlite::Result<ProcessRun> {
    Ok(ProcessRun {
        id: r.get(0)?,
        project_id: r.get(1)?,
        profile_id: r.get(2)?,
        name: r.get(3)?,
        command: r.get(4)?,
        cwd: r.get(5)?,
        kind: r.get(6)?,
        pid: r.get::<_, Option<i64>>(7)?.map(|p| p as u32),
        status: r.get(8)?,
        exit_code: r.get(9)?,
        port: r.get::<_, Option<i64>>(10)?.map(|p| p as u16),
        output_dir: r.get(11)?,
        started_at: r.get(12)?,
        ended_at: r.get(13)?,
        restarts: r.get::<_, i64>(14)? as u32,
    })
}

/// Inserts or updates a run; `tail` replaces the saved output when given.
pub fn save(c: &Connection, run: &ProcessRun, tail: Option<&str>) -> AppResult<()> {
    c.execute(
        &format!(
            "INSERT INTO process_runs({COLS}, log_tail) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15, COALESCE(?16, ''))
             ON CONFLICT(id) DO UPDATE SET pid=excluded.pid, status=excluded.status, exit_code=excluded.exit_code,
               port=excluded.port, started_at=excluded.started_at, ended_at=excluded.ended_at, restarts=excluded.restarts,
               log_tail=COALESCE(?16, log_tail)"
        ),
        params![
            run.id,
            run.project_id,
            run.profile_id,
            run.name,
            run.command,
            run.cwd,
            run.kind,
            run.pid.map(|p| p as i64),
            run.status,
            run.exit_code,
            run.port.map(|p| p as i64),
            run.output_dir,
            run.started_at,
            run.ended_at,
            run.restarts as i64,
            tail,
        ],
    )?;
    if run.ended_at.is_some() {
        // Keep the 200 most recent runs per project.
        c.execute(
            "DELETE FROM process_runs WHERE project_id=?1 AND id NOT IN
               (SELECT id FROM process_runs WHERE project_id=?1 ORDER BY started_at DESC LIMIT 200)",
            [&run.project_id],
        )?;
    }
    Ok(())
}

pub fn history(
    c: &Connection,
    project_id: &str,
    kind: Option<&str>,
    limit: i64,
) -> AppResult<Vec<ProcessRun>> {
    let mut stmt = c.prepare(&format!(
        "SELECT {COLS} FROM process_runs WHERE project_id=?1 AND (?2 IS NULL OR kind=?2)
         ORDER BY started_at DESC LIMIT ?3"
    ))?;
    let v = stmt
        .query_map(params![project_id, kind, limit.clamp(1, 200)], row)?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn get(c: &Connection, id: &str) -> AppResult<(ProcessRun, String)> {
    c.query_row(
        &format!("SELECT {COLS}, log_tail FROM process_runs WHERE id=?1"),
        [id],
        |r| Ok((row(r)?, r.get(15)?)),
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Exécution".into()))
}

/// Runs still marked running from a previous launch: their processes ended
/// with Worket (the job object or process group took them down).
pub fn close_stale(c: &Connection) -> AppResult<usize> {
    Ok(c.execute(
        "UPDATE process_runs SET status='stopped', ended_at=?1 WHERE status='running'",
        [now()],
    )?)
}
