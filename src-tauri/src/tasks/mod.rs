//! Tasks: personal or attached to a project, with one level of subtasks
//! (the checklist), priorities, due dates, recurrence, a dependency and a
//! simple timer. Positions are floats so a kanban drop rewrites one row.

pub mod commands;

use chrono::{Months, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::activity;
use crate::database::{new_id, now};
use crate::error::{AppError, AppResult};

pub const STATUSES: &[&str] = &["todo", "doing", "done"];
pub const PRIORITIES: &[&str] = &["low", "normal", "high", "critical"];
pub const RECURRENCES: &[&str] = &["daily", "weekly", "monthly"];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub parent_id: Option<String>,
    pub title: String,
    pub notes: Option<String>,
    pub status: String,
    pub priority: String,
    pub due_date: Option<String>,
    pub start_date: Option<String>,
    pub recurrence: Option<String>,
    pub estimate_min: Option<i64>,
    pub spent_secs: i64,
    pub timer_started_at: Option<String>,
    pub depends_on: Option<String>,
    /// True while the task it depends on is not done.
    pub blocked: bool,
    pub tags: Vec<String>,
    pub position: f64,
    pub subtasks_total: i64,
    pub subtasks_done: i64,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskInput {
    pub project_id: Option<String>,
    pub parent_id: Option<String>,
    pub title: String,
    pub notes: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub due_date: Option<String>,
    pub start_date: Option<String>,
    pub recurrence: Option<String>,
    pub estimate_min: Option<i64>,
    pub depends_on: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskFilter {
    pub project_id: Option<String>,
    /// Lists the subtasks of this task instead of top-level tasks.
    pub parent_id: Option<String>,
    #[serde(default)]
    pub include_done: bool,
    /// Only tasks due on or before this day (YYYY-MM-DD).
    pub due_before: Option<String>,
    /// Full-text search over titles and notes, subtasks included.
    pub query: Option<String>,
    pub limit: Option<i64>,
}

const COLS: &str = "t.id, t.project_id, (SELECT name FROM projects WHERE id = t.project_id), t.parent_id, t.title, t.notes, t.status, t.priority,
    t.due_date, t.start_date, t.recurrence, t.estimate_min, t.spent_secs, t.timer_started_at, t.depends_on,
    (t.depends_on IS NOT NULL AND COALESCE((SELECT d.status FROM tasks d WHERE d.id = t.depends_on), 'done') <> 'done'),
    (SELECT group_concat(name, char(31)) FROM (SELECT g.name FROM task_tags tt JOIN tags g ON g.id = tt.tag_id WHERE tt.task_id = t.id ORDER BY g.name COLLATE NOCASE)),
    t.position,
    (SELECT COUNT(*) FROM tasks s WHERE s.parent_id = t.id),
    (SELECT COUNT(*) FROM tasks s WHERE s.parent_id = t.id AND s.status = 'done'),
    t.created_at, t.updated_at, t.completed_at";

fn from_row(r: &Row) -> rusqlite::Result<Task> {
    let tags: Option<String> = r.get(16)?;
    Ok(Task {
        id: r.get(0)?,
        project_id: r.get(1)?,
        project_name: r.get(2)?,
        parent_id: r.get(3)?,
        title: r.get(4)?,
        notes: r.get(5)?,
        status: r.get(6)?,
        priority: r.get(7)?,
        due_date: r.get(8)?,
        start_date: r.get(9)?,
        recurrence: r.get(10)?,
        estimate_min: r.get(11)?,
        spent_secs: r.get(12)?,
        timer_started_at: r.get(13)?,
        depends_on: r.get(14)?,
        blocked: r.get(15)?,
        tags: tags
            .map(|s| s.split('\u{1f}').map(str::to_string).collect())
            .unwrap_or_default(),
        position: r.get(17)?,
        subtasks_total: r.get(18)?,
        subtasks_done: r.get(19)?,
        created_at: r.get(20)?,
        updated_at: r.get(21)?,
        completed_at: r.get(22)?,
    })
}

fn clean(s: &Option<String>) -> Option<String> {
    s.as_ref()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Accepts `YYYY-MM-DD` only; empty means no date.
pub fn check_date(d: &Option<String>) -> AppResult<Option<String>> {
    match clean(d) {
        None => Ok(None),
        Some(v) => NaiveDate::parse_from_str(&v, "%Y-%m-%d")
            .map(|n| Some(n.format("%Y-%m-%d").to_string()))
            .map_err(|_| AppError::invalid("Date invalide (format attendu : AAAA-MM-JJ)")),
    }
}

fn check_in(value: &Option<String>, allowed: &[&str], what: &str) -> AppResult<Option<String>> {
    match clean(value) {
        None => Ok(None),
        Some(v) if allowed.contains(&v.as_str()) => Ok(Some(v)),
        Some(_) => Err(AppError::invalid(format!("{what} inconnue"))),
    }
}

/// Next due date of a recurring task. Monthly keeps the end of the month.
pub fn next_due(from: &str, recurrence: &str) -> Option<String> {
    let d = NaiveDate::parse_from_str(from, "%Y-%m-%d").ok()?;
    let next = match recurrence {
        "daily" => d.succ_opt()?,
        "weekly" => d + chrono::Duration::days(7),
        "monthly" => d.checked_add_months(Months::new(1))?,
        _ => return None,
    };
    Some(next.format("%Y-%m-%d").to_string())
}

fn today() -> String {
    chrono::Local::now()
        .date_naive()
        .format("%Y-%m-%d")
        .to_string()
}

pub fn get(c: &Connection, id: &str) -> AppResult<Task> {
    c.query_row(
        &format!("SELECT {COLS} FROM tasks t WHERE t.id=?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Tâche".into()))
}

pub fn list(c: &Connection, f: &TaskFilter) -> AppResult<Vec<Task>> {
    let fts = f.query.as_deref().and_then(crate::search::fts_query);
    let due_before = check_date(&f.due_before)?;
    let limit = f.limit.unwrap_or(500).clamp(1, 2000);
    // Global lists put what is due first; a project or a checklist keeps its manual order.
    let order = if f.project_id.is_none() && f.parent_id.is_none() {
        "COALESCE(t.due_date, '9999-12-31'),
         CASE t.priority WHEN 'critical' THEN 0 WHEN 'high' THEN 1 WHEN 'normal' THEN 2 ELSE 3 END,
         t.position"
    } else {
        "t.position"
    };
    let mut stmt = c.prepare(&format!(
        "SELECT {COLS} FROM tasks t
         WHERE (?1 IS NULL OR t.project_id = ?1)
           AND (CASE WHEN ?2 IS NOT NULL THEN t.parent_id = ?2
                     WHEN ?5 IS NOT NULL THEN 1
                     ELSE t.parent_id IS NULL END)
           AND (?3 = 1 OR t.status <> 'done')
           AND (?4 IS NULL OR (t.due_date IS NOT NULL AND t.due_date <= ?4))
           AND (?5 IS NULL OR t.rowid IN (SELECT rowid FROM tasks_fts WHERE tasks_fts MATCH ?5))
           AND (t.project_id IS NULL OR (SELECT archived_at FROM projects WHERE id = t.project_id) IS NULL OR ?1 IS NOT NULL)
         ORDER BY {order}
         LIMIT ?6"
    ))?;
    let rows = stmt.query_map(
        params![
            f.project_id,
            f.parent_id,
            f.include_done,
            due_before,
            fts,
            limit
        ],
        from_row,
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

struct Clean {
    project_id: Option<String>,
    parent_id: Option<String>,
    title: String,
    notes: Option<String>,
    status: Option<String>,
    priority: String,
    due_date: Option<String>,
    start_date: Option<String>,
    recurrence: Option<String>,
    estimate_min: Option<i64>,
    depends_on: Option<String>,
}

fn validate(c: &Connection, i: &TaskInput, self_id: Option<&str>) -> AppResult<Clean> {
    let title = i.title.trim();
    if title.is_empty() {
        return Err(AppError::invalid("Donnez un titre à la tâche"));
    }
    if title.chars().count() > 300 {
        return Err(AppError::invalid(
            "Le titre est trop long (300 caractères maximum)",
        ));
    }
    let status = check_in(&i.status, STATUSES, "Colonne")?;
    let priority =
        check_in(&i.priority, PRIORITIES, "Priorité")?.unwrap_or_else(|| "normal".into());
    let recurrence = check_in(&i.recurrence, RECURRENCES, "Répétition")?;
    if matches!(i.estimate_min, Some(m) if !(0..=100_000).contains(&m)) {
        return Err(AppError::invalid("Estimation invalide"));
    }
    let mut project_id = clean(&i.project_id);
    let parent_id = clean(&i.parent_id);
    if let Some(pid) = &parent_id {
        if Some(pid.as_str()) == self_id {
            return Err(AppError::invalid(
                "Une tâche ne peut pas être sa propre sous-tâche",
            ));
        }
        let parent = get(c, pid)?;
        if parent.parent_id.is_some() {
            return Err(AppError::invalid(
                "Une sous-tâche ne peut pas avoir ses propres sous-tâches",
            ));
        }
        if project_id.is_none() {
            project_id = parent.project_id.clone();
        }
        if project_id != parent.project_id {
            return Err(AppError::invalid(
                "Une sous-tâche doit être dans le même projet que sa tâche",
            ));
        }
    }
    if let Some(p) = &project_id {
        crate::projects::get(c, p)?;
    }
    let depends_on = clean(&i.depends_on);
    if let Some(d) = &depends_on {
        if Some(d.as_str()) == self_id {
            return Err(AppError::invalid(
                "Une tâche ne peut pas dépendre d'elle-même",
            ));
        }
        let dep = get(c, d)?;
        if self_id.is_some() && dep.depends_on.as_deref() == self_id {
            return Err(AppError::invalid(
                "Ces deux tâches dépendraient l'une de l'autre",
            ));
        }
    }
    Ok(Clean {
        project_id,
        parent_id,
        title: title.to_string(),
        notes: clean(&i.notes),
        status,
        priority,
        due_date: check_date(&i.due_date)?,
        start_date: check_date(&i.start_date)?,
        recurrence,
        estimate_min: i.estimate_min,
        depends_on,
    })
}

/// Checks an input the way `create` would, without writing anything.
pub fn check_input(c: &Connection, input: &TaskInput) -> AppResult<()> {
    validate(c, input, None).map(|_| ())
}

fn set_tags(c: &Connection, task_id: &str, tags: &[String]) -> AppResult<()> {
    c.execute("DELETE FROM task_tags WHERE task_id=?1", [task_id])?;
    for tag in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        c.execute("INSERT OR IGNORE INTO tags(name) VALUES (?1)", [tag])?;
        c.execute(
            "INSERT OR IGNORE INTO task_tags(task_id, tag_id) SELECT ?1, id FROM tags WHERE name=?2",
            params![task_id, tag],
        )?;
    }
    crate::projects::prune_tags(c)
}

fn end_position(
    c: &Connection,
    project_id: &Option<String>,
    parent_id: &Option<String>,
) -> AppResult<f64> {
    let max: Option<f64> = c.query_row(
        "SELECT MAX(position) FROM tasks WHERE project_id IS ?1 AND parent_id IS ?2",
        params![project_id, parent_id],
        |r| r.get(0),
    )?;
    Ok(max.unwrap_or(0.0) + 1.0)
}

pub fn create(c: &Connection, input: &TaskInput) -> AppResult<Task> {
    let v = validate(c, input, None)?;
    let id = new_id();
    let ts = now();
    let status = v.status.clone().unwrap_or_else(|| "todo".into());
    let tx = c.unchecked_transaction()?;
    let position = end_position(&tx, &v.project_id, &v.parent_id)?;
    tx.execute(
        "INSERT INTO tasks(id, project_id, parent_id, title, notes, status, priority, due_date, start_date, recurrence,
                           estimate_min, depends_on, position, created_at, updated_at, completed_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?14, CASE WHEN ?6 = 'done' THEN ?14 END)",
        params![
            id,
            v.project_id,
            v.parent_id,
            v.title,
            v.notes,
            status,
            v.priority,
            v.due_date,
            v.start_date,
            v.recurrence,
            v.estimate_min,
            v.depends_on,
            position,
            ts
        ],
    )?;
    set_tags(&tx, &id, &input.tags)?;
    if let (Some(pid), None) = (&v.project_id, &v.parent_id) {
        activity::record(&tx, pid, "task_created", None, Some(&v.title))?;
    }
    tx.commit()?;
    get(c, &id)
}

/// Saves every field. The parent is fixed at creation; moving a task to
/// another project moves its subtasks with it.
pub fn update(c: &Connection, id: &str, input: &TaskInput) -> AppResult<Task> {
    let old = get(c, id)?;
    let input = TaskInput {
        parent_id: old.parent_id.clone(),
        ..input.clone()
    };
    let v = validate(c, &input, Some(id))?;
    let tx = c.unchecked_transaction()?;
    tx.execute(
        "UPDATE tasks SET project_id=?2, title=?3, notes=?4, priority=?5, due_date=?6, start_date=?7, recurrence=?8,
                          estimate_min=?9, depends_on=?10, updated_at=?11 WHERE id=?1",
        params![
            id,
            v.project_id,
            v.title,
            v.notes,
            v.priority,
            v.due_date,
            v.start_date,
            v.recurrence,
            v.estimate_min,
            v.depends_on,
            now()
        ],
    )?;
    if old.project_id != v.project_id {
        tx.execute(
            "UPDATE tasks SET project_id=?2 WHERE parent_id=?1",
            params![id, v.project_id],
        )?;
    }
    set_tags(&tx, id, &input.tags)?;
    tx.commit()?;
    match &v.status {
        Some(s) if *s != old.status => set_status(c, id, s),
        _ => get(c, id),
    }
}

fn stop_timer(c: &Connection, id: &str) -> AppResult<()> {
    c.execute(
        "UPDATE tasks SET spent_secs = spent_secs + MAX(0, CAST(ROUND((julianday('now') - julianday(timer_started_at)) * 86400) AS INTEGER)),
                          timer_started_at = NULL
         WHERE id=?1 AND timer_started_at IS NOT NULL",
        [id],
    )?;
    Ok(())
}

pub fn set_status(c: &Connection, id: &str, status: &str) -> AppResult<Task> {
    if !STATUSES.contains(&status) {
        return Err(AppError::invalid("Colonne inconnue"));
    }
    let old = get(c, id)?;
    if old.status == status {
        return Ok(old);
    }
    let ts = now();
    let tx = c.unchecked_transaction()?;
    if status == "done" {
        stop_timer(&tx, id)?;
        // The series goes on with a fresh copy; the finished one leaves the series.
        tx.execute(
            "UPDATE tasks SET status='done', completed_at=?2, recurrence=NULL, updated_at=?2 WHERE id=?1",
            params![id, ts],
        )?;
        if let Some(rec) = &old.recurrence {
            let base = old.due_date.clone().unwrap_or_else(today);
            if let Some(due) = next_due(&base, rec) {
                repeat(&tx, &old, &due)?;
            }
        }
        if let (Some(pid), None) = (&old.project_id, &old.parent_id) {
            activity::record(&tx, pid, "task_done", None, Some(&old.title))?;
        }
    } else {
        tx.execute(
            "UPDATE tasks SET status=?2, completed_at=NULL, updated_at=?3 WHERE id=?1",
            params![id, status, ts],
        )?;
    }
    tx.commit()?;
    get(c, id)
}

/// Next occurrence of a recurring task, with its checklist reset.
fn repeat(c: &Connection, t: &Task, due: &str) -> AppResult<()> {
    let id = new_id();
    let ts = now();
    let start = match (&t.start_date, &t.due_date) {
        (Some(s), Some(d)) => {
            let shift = NaiveDate::parse_from_str(due, "%Y-%m-%d")
                .ok()
                .zip(NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
                .map(|(n, o)| n - o);
            NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .ok()
                .zip(shift)
                .map(|(s, sh)| (s + sh).format("%Y-%m-%d").to_string())
        }
        _ => None,
    };
    c.execute(
        "INSERT INTO tasks(id, project_id, parent_id, title, notes, status, priority, due_date, start_date, recurrence,
                           estimate_min, depends_on, position, created_at, updated_at)
         SELECT ?2, project_id, NULL, title, notes, 'todo', priority, ?3, ?4, ?5, estimate_min, NULL, position, ?6, ?6
         FROM tasks WHERE id=?1",
        params![t.id, id, due, start, t.recurrence, ts],
    )?;
    c.execute(
        "INSERT INTO tasks(id, project_id, parent_id, title, notes, status, priority, position, created_at, updated_at)
         SELECT lower(hex(randomblob(16))), project_id, ?2, title, notes, 'todo', priority, position, ?3, ?3
         FROM tasks WHERE parent_id=?1",
        params![t.id, id, ts],
    )?;
    c.execute(
        "INSERT INTO task_tags(task_id, tag_id) SELECT ?2, tag_id FROM task_tags WHERE task_id=?1",
        params![t.id, id],
    )?;
    Ok(())
}

/// Kanban drop: sets the column and places the task before `before_id`
/// (or at the end of its list).
pub fn move_task(
    c: &Connection,
    id: &str,
    status: &str,
    before_id: Option<&str>,
) -> AppResult<Task> {
    let t = get(c, id)?;
    let tx = c.unchecked_transaction()?;
    let position = match before_id.filter(|b| *b != id) {
        None => end_position(&tx, &t.project_id, &t.parent_id)?,
        Some(b) => {
            let mut before = get(&tx, b)?;
            if before.project_id != t.project_id || before.parent_id != t.parent_id {
                return Err(AppError::invalid(
                    "Ces tâches ne sont pas dans la même liste",
                ));
            }
            let mut prev = prev_position(&tx, &t, status, before.position)?;
            if before.position - prev.unwrap_or(before.position - 1.0) < 1e-6 {
                renumber(&tx, &t.project_id, &t.parent_id)?;
                before = get(&tx, b)?;
                prev = prev_position(&tx, &t, status, before.position)?;
            }
            (prev.unwrap_or(before.position - 1.0) + before.position) / 2.0
        }
    };
    tx.execute(
        "UPDATE tasks SET position=?2, updated_at=?3 WHERE id=?1",
        params![id, position, now()],
    )?;
    tx.commit()?;
    set_status(c, id, status)
}

fn prev_position(c: &Connection, t: &Task, status: &str, before: f64) -> AppResult<Option<f64>> {
    Ok(c.query_row(
        "SELECT MAX(position) FROM tasks WHERE project_id IS ?1 AND parent_id IS ?2 AND status=?3 AND position < ?4 AND id <> ?5",
        params![t.project_id, t.parent_id, status, before, t.id],
        |r| r.get(0),
    )?)
}

fn renumber(
    c: &Connection,
    project_id: &Option<String>,
    parent_id: &Option<String>,
) -> AppResult<()> {
    let ids: Vec<String> = {
        let mut stmt = c.prepare(
            "SELECT id FROM tasks WHERE project_id IS ?1 AND parent_id IS ?2 ORDER BY position, created_at",
        )?;
        let rows = stmt.query_map(params![project_id, parent_id], |r| r.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    for (i, id) in ids.iter().enumerate() {
        c.execute(
            "UPDATE tasks SET position=?2 WHERE id=?1",
            params![id, (i + 1) as f64],
        )?;
    }
    Ok(())
}

pub fn delete(c: &Connection, id: &str) -> AppResult<()> {
    get(c, id)?;
    c.execute("DELETE FROM tasks WHERE id=?1", [id])?;
    crate::projects::prune_tags(c)
}

/// Starts the timer. Only one timer runs at a time: others are stopped.
pub fn timer_start(c: &Connection, id: &str) -> AppResult<Task> {
    let t = get(c, id)?;
    if t.timer_started_at.is_some() {
        return Ok(t);
    }
    let tx = c.unchecked_transaction()?;
    let running: Vec<String> = {
        let mut stmt = tx.prepare("SELECT id FROM tasks WHERE timer_started_at IS NOT NULL")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        rows.collect::<Result<_, _>>()?
    };
    for other in running {
        stop_timer(&tx, &other)?;
    }
    tx.execute(
        "UPDATE tasks SET timer_started_at=?2, status=CASE WHEN status='todo' THEN 'doing' ELSE status END WHERE id=?1",
        params![id, now()],
    )?;
    tx.commit()?;
    get(c, id)
}

pub fn timer_stop(c: &Connection, id: &str) -> AppResult<Task> {
    get(c, id)?;
    stop_timer(c, id)?;
    get(c, id)
}

/// Counts for "Mon travail": overdue, due today, in progress.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskCounts {
    pub overdue: i64,
    pub today: i64,
    pub doing: i64,
    pub open: i64,
}

pub fn counts(c: &Connection) -> AppResult<TaskCounts> {
    let day = today();
    Ok(c.query_row(
        "SELECT
            COALESCE(SUM(due_date < ?1), 0),
            COALESCE(SUM(due_date = ?1), 0),
            COALESCE(SUM(status = 'doing'), 0),
            COUNT(*)
         FROM tasks t
         WHERE status <> 'done' AND parent_id IS NULL
           AND (project_id IS NULL OR (SELECT archived_at FROM projects WHERE id = t.project_id) IS NULL)",
        [day],
        |r| {
            Ok(TaskCounts {
                overdue: r.get(0)?,
                today: r.get(1)?,
                doing: r.get(2)?,
                open: r.get(3)?,
            })
        },
    )?)
}

#[cfg(test)]
mod tests;
