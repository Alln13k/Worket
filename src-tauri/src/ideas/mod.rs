//! Ideas inbox: quick captures with a status, a potential rating and tags,
//! that can later become a project or a task. Converting never deletes the
//! idea; it keeps a link to what it became.

pub mod commands;

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::database::{new_id, now};
use crate::error::{AppError, AppResult};
use crate::notes::{self, NoteInput};
use crate::projects::{self, Project, ProjectInput};
use crate::search::fts_query;
use crate::tasks::{self, Task, TaskInput};

/// Statuses the user can pick. "converted" is set by conversion only.
pub const STATUSES: &[&str] = &["new", "exploring", "promising", "dropped"];
pub const CONVERTED: &str = "converted";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Idea {
    pub id: String,
    pub title: String,
    pub body: String,
    pub status: String,
    /// 0 (not rated) to 3.
    pub potential: i64,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    /// "project" or "task" once converted.
    pub converted_kind: Option<String>,
    pub converted_id: Option<String>,
    /// Name of what the idea became, if it still exists.
    pub converted_name: Option<String>,
    pub pinned: bool,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdeaInput {
    pub title: String,
    #[serde(default)]
    pub body: String,
    pub status: Option<String>,
    pub potential: Option<i64>,
    pub project_id: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdeaFilter {
    pub status: Option<String>,
    pub project_id: Option<String>,
    /// Also list dropped and converted ideas.
    #[serde(default)]
    pub include_closed: bool,
    pub query: Option<String>,
    pub limit: Option<i64>,
}

const COLS: &str = "i.id, i.title, i.body, i.status, i.potential, i.project_id,
    (SELECT name FROM projects WHERE id = i.project_id),
    i.converted_kind, i.converted_id,
    CASE i.converted_kind
        WHEN 'project' THEN (SELECT name FROM projects WHERE id = i.converted_id)
        WHEN 'task' THEN (SELECT title FROM tasks WHERE id = i.converted_id)
    END,
    i.pinned,
    (SELECT group_concat(name, char(31)) FROM (SELECT g.name FROM idea_tags it JOIN tags g ON g.id = it.tag_id WHERE it.idea_id = i.id ORDER BY g.name COLLATE NOCASE)),
    i.created_at, i.updated_at";

fn from_row(r: &Row) -> rusqlite::Result<Idea> {
    let tags: Option<String> = r.get(11)?;
    Ok(Idea {
        id: r.get(0)?,
        title: r.get(1)?,
        body: r.get(2)?,
        status: r.get(3)?,
        potential: r.get(4)?,
        project_id: r.get(5)?,
        project_name: r.get(6)?,
        converted_kind: r.get(7)?,
        converted_id: r.get(8)?,
        converted_name: r.get(9)?,
        pinned: r.get(10)?,
        tags: tags
            .map(|s| s.split('\u{1f}').map(str::to_string).collect())
            .unwrap_or_default(),
        created_at: r.get(12)?,
        updated_at: r.get(13)?,
    })
}

pub fn get(c: &Connection, id: &str) -> AppResult<Idea> {
    c.query_row(
        &format!("SELECT {COLS} FROM ideas i WHERE i.id=?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Idée".into()))
}

pub fn list(c: &Connection, f: &IdeaFilter) -> AppResult<Vec<Idea>> {
    let mut sql = format!("SELECT {COLS} FROM ideas i WHERE 1=1");
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = vec![];
    if let Some(s) = f.status.as_ref().filter(|s| !s.is_empty()) {
        args.push(Box::new(s.clone()));
        sql += &format!(" AND i.status = ?{}", args.len());
    } else if !f.include_closed {
        sql += " AND i.status NOT IN ('dropped', 'converted')";
    }
    if let Some(p) = f.project_id.as_ref() {
        args.push(Box::new(p.clone()));
        sql += &format!(" AND i.project_id = ?{}", args.len());
    }
    if let Some(q) = f.query.as_deref().and_then(fts_query) {
        args.push(Box::new(q));
        sql += &format!(
            " AND i.rowid IN (SELECT rowid FROM ideas_fts WHERE ideas_fts MATCH ?{})",
            args.len()
        );
    }
    args.push(Box::new(f.limit.unwrap_or(500).clamp(1, 2000)));
    sql += &format!(
        " ORDER BY i.pinned DESC, i.updated_at DESC LIMIT ?{}",
        args.len()
    );
    let mut stmt = c.prepare(&sql)?;
    let rows = stmt.query_map(
        rusqlite::params_from_iter(args.iter().map(|a| a.as_ref())),
        from_row,
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Validates an input and returns (title, status, potential).
pub fn check_input(input: &IdeaInput) -> AppResult<(String, Option<String>, i64)> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err(AppError::invalid("Donnez un titre à l'idée"));
    }
    if title.chars().count() > 300 {
        return Err(AppError::invalid(
            "Titre trop long (300 caractères au plus)",
        ));
    }
    let status = match input.status.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(s) if STATUSES.contains(&s) => Some(s.to_string()),
        Some(_) => return Err(AppError::invalid("Statut d'idée inconnu")),
    };
    let potential = input.potential.unwrap_or(0);
    if !(0..=3).contains(&potential) {
        return Err(AppError::invalid("Le potentiel va de 0 à 3"));
    }
    Ok((title, status, potential))
}

fn set_tags(c: &Connection, idea_id: &str, tags: &[String]) -> AppResult<()> {
    c.execute("DELETE FROM idea_tags WHERE idea_id=?1", [idea_id])?;
    for tag in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        c.execute("INSERT OR IGNORE INTO tags(name) VALUES (?1)", [tag])?;
        c.execute(
            "INSERT OR IGNORE INTO idea_tags(idea_id, tag_id) SELECT ?1, id FROM tags WHERE name=?2",
            params![idea_id, tag],
        )?;
    }
    projects::prune_tags(c)
}

fn clean_project(c: &Connection, project_id: &Option<String>) -> AppResult<Option<String>> {
    match project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        None => Ok(None),
        Some(p) => {
            projects::get(c, p)?;
            Ok(Some(p.to_string()))
        }
    }
}

pub fn create(c: &Connection, input: &IdeaInput) -> AppResult<Idea> {
    let (title, status, potential) = check_input(input)?;
    let project_id = clean_project(c, &input.project_id)?;
    let id = new_id();
    let ts = now();
    let tx = c.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO ideas(id, title, body, status, potential, project_id, created_at, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?7)",
        params![
            id,
            title,
            input.body.trim(),
            status.unwrap_or_else(|| "new".into()),
            potential,
            project_id,
            ts
        ],
    )?;
    set_tags(&tx, &id, &input.tags)?;
    tx.commit()?;
    get(c, &id)
}

/// Updates the text, status, potential, project and tags. A converted idea
/// keeps its conversion link and status.
pub fn update(c: &Connection, id: &str, input: &IdeaInput) -> AppResult<Idea> {
    let current = get(c, id)?;
    let (title, status, potential) = check_input(input)?;
    let project_id = clean_project(c, &input.project_id)?;
    let status = if current.status == CONVERTED {
        current.status
    } else {
        status.unwrap_or(current.status)
    };
    let tx = c.unchecked_transaction()?;
    tx.execute(
        "UPDATE ideas SET title=?2, body=?3, status=?4, potential=?5, project_id=?6, updated_at=?7 WHERE id=?1",
        params![id, title, input.body.trim(), status, potential, project_id, now()],
    )?;
    set_tags(&tx, id, &input.tags)?;
    tx.commit()?;
    get(c, id)
}

pub fn set_status(c: &Connection, id: &str, status: &str) -> AppResult<Idea> {
    if !STATUSES.contains(&status) {
        return Err(AppError::invalid("Statut d'idée inconnu"));
    }
    get(c, id)?;
    c.execute(
        "UPDATE ideas SET status=?2, updated_at=?3 WHERE id=?1",
        params![id, status, now()],
    )?;
    get(c, id)
}

pub fn set_pinned(c: &Connection, id: &str, pinned: bool) -> AppResult<Idea> {
    get(c, id)?;
    c.execute(
        "UPDATE ideas SET pinned=?2 WHERE id=?1",
        params![id, pinned],
    )?;
    get(c, id)
}

pub fn delete(c: &Connection, id: &str) -> AppResult<()> {
    get(c, id)?;
    c.execute("DELETE FROM ideas WHERE id=?1", [id])?;
    projects::prune_tags(c)
}

fn open_for_conversion(c: &Connection, id: &str) -> AppResult<Idea> {
    let idea = get(c, id)?;
    if idea.status == CONVERTED {
        return Err(AppError::invalid("Cette idée a déjà été réalisée"));
    }
    Ok(idea)
}

fn mark_converted(c: &Connection, id: &str, kind: &str, target: &str) -> AppResult<()> {
    c.execute(
        "UPDATE ideas SET status=?2, converted_kind=?3, converted_id=?4, updated_at=?5 WHERE id=?1",
        params![id, CONVERTED, kind, target, now()],
    )?;
    Ok(())
}

/// First paragraph of the body, used as the project description.
fn summary(body: &str) -> Option<String> {
    let first = body.trim().split("\n\n").next()?.trim();
    if first.is_empty() {
        return None;
    }
    Some(first.chars().take(500).collect())
}

/// Turns the idea into a project rooted at `root_path`. The full text is kept
/// as a project note so nothing is lost.
pub fn to_project(c: &Connection, id: &str, root_path: &str) -> AppResult<(Idea, Project)> {
    let idea = open_for_conversion(c, id)?;
    // projects::create and notes::create run their own transactions.
    let project = projects::create(
        c,
        &ProjectInput {
            name: idea.title.clone(),
            description: summary(&idea.body),
            root_path: root_path.to_string(),
            tags: idea.tags.clone(),
            ..Default::default()
        },
    )?;
    if !idea.body.trim().is_empty() {
        notes::create(
            c,
            &NoteInput {
                project_id: Some(project.id.clone()),
                session_id: None,
                title: "Idée d'origine".into(),
                body: idea.body.clone(),
            },
        )?;
    }
    mark_converted(c, id, "project", &project.id)?;
    Ok((get(c, id)?, projects::get(c, &project.id)?))
}

/// Turns the idea into a task, personal or in `project_id`.
pub fn to_task(c: &Connection, id: &str, project_id: Option<&str>) -> AppResult<(Idea, Task)> {
    let idea = open_for_conversion(c, id)?;
    let task = tasks::create(
        c,
        &TaskInput {
            project_id: project_id.map(str::to_string),
            title: idea.title.clone(),
            notes: Some(idea.body.clone()).filter(|b| !b.trim().is_empty()),
            tags: idea.tags.clone(),
            ..Default::default()
        },
    )?;
    mark_converted(c, id, "task", &task.id)?;
    Ok((get(c, id)?, tasks::get(c, &task.id)?))
}

#[cfg(test)]
mod tests;
