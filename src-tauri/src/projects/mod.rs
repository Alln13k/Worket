//! Projects: metadata linked to a real folder. Deleting a project removes
//! Worket's metadata only — the user's folder is never touched.

pub mod commands;
pub mod model;
pub mod objectives;

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Row};

pub use model::{Objective, Project, ProjectFilter, ProjectInput, PRIORITIES, STATUSES};

use crate::activity;
use crate::database::{new_id, now};
use crate::error::{AppError, AppResult};

const COLS: &str = "p.id, p.name, p.description, p.icon, p.color, p.cover_path, p.category, p.root_path, p.status, p.pinned, p.archived_at, p.created_at, p.updated_at, p.last_opened_at,
    (SELECT group_concat(t.name, char(31)) FROM (SELECT t.name FROM project_tags pt JOIN tags t ON t.id = pt.tag_id WHERE pt.project_id = p.id ORDER BY t.name COLLATE NOCASE) t),
    (SELECT COUNT(*) FROM objectives o WHERE o.project_id = p.id AND o.done = 0),
    p.priority, p.deadline, p.favorite,
    (SELECT COUNT(*) FROM tasks k WHERE k.project_id = p.id AND k.parent_id IS NULL),
    (SELECT COUNT(*) FROM tasks k WHERE k.project_id = p.id AND k.parent_id IS NULL AND k.status = 'done'),
    (SELECT COUNT(*) FROM tasks k WHERE k.project_id = p.id AND k.parent_id IS NULL AND k.status <> 'done' AND k.due_date < date('now', 'localtime'))";

fn from_row(r: &Row) -> rusqlite::Result<Project> {
    let root_path: String = r.get(7)?;
    let tags: Option<String> = r.get(14)?;
    Ok(Project {
        id: r.get(0)?,
        name: r.get(1)?,
        description: r.get(2)?,
        icon: r.get(3)?,
        color: r.get(4)?,
        cover_path: r.get(5)?,
        category: r.get(6)?,
        root_exists: Path::new(&root_path).is_dir(),
        root_path,
        status: r.get(8)?,
        pinned: r.get(9)?,
        archived_at: r.get(10)?,
        created_at: r.get(11)?,
        updated_at: r.get(12)?,
        last_opened_at: r.get(13)?,
        tags: tags
            .map(|s| s.split('\u{1f}').map(str::to_string).collect())
            .unwrap_or_default(),
        open_objectives: r.get(15)?,
        priority: r.get(16)?,
        deadline: r.get(17)?,
        favorite: r.get(18)?,
        tasks_total: r.get(19)?,
        tasks_done: r.get(20)?,
        tasks_overdue: r.get(21)?,
    })
}

fn clean(s: &Option<String>) -> Option<String> {
    s.as_ref()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn validate(c: &Connection, input: &ProjectInput, exclude_id: Option<&str>) -> AppResult<String> {
    if input.name.trim().is_empty() {
        return Err(AppError::invalid("Donnez un nom au projet"));
    }
    if input.name.trim().chars().count() > 120 {
        return Err(AppError::invalid(
            "Le nom est trop long (120 caractères maximum)",
        ));
    }
    if let Some(s) = &input.status {
        if !STATUSES.contains(&s.as_str()) {
            return Err(AppError::invalid("Statut inconnu"));
        }
    }
    let root = Path::new(input.root_path.trim());
    if !root.is_absolute() || !root.is_dir() {
        return Err(AppError::invalid(
            "Choisissez un dossier existant pour ce projet",
        ));
    }
    let root = dunce_canonical(root)?;
    let taken: Option<String> = c
        .query_row(
            "SELECT name FROM projects WHERE root_path=?1 AND (?2 IS NULL OR id <> ?2)",
            params![root, exclude_id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(name) = taken {
        return Err(AppError::Conflict(format!(
            "Ce dossier est déjà lié au projet « {name} »"
        )));
    }
    Ok(root)
}

/// Canonical path without the Windows `\\?\` verbatim prefix.
pub fn dunce_canonical(p: &Path) -> AppResult<String> {
    let s = p.canonicalize()?.to_string_lossy().into_owned();
    Ok(s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s))
}

fn set_tags(c: &Connection, project_id: &str, tags: &[String]) -> AppResult<()> {
    c.execute("DELETE FROM project_tags WHERE project_id=?1", [project_id])?;
    for tag in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        c.execute("INSERT OR IGNORE INTO tags(name) VALUES (?1)", [tag])?;
        c.execute(
            "INSERT OR IGNORE INTO project_tags(project_id, tag_id) SELECT ?1, id FROM tags WHERE name=?2",
            params![project_id, tag],
        )?;
    }
    prune_tags(c)
}

/// Removes tags no project, task or idea uses any more.
pub fn prune_tags(c: &Connection) -> AppResult<()> {
    c.execute(
        "DELETE FROM tags WHERE id NOT IN (SELECT tag_id FROM project_tags UNION SELECT tag_id FROM task_tags UNION SELECT tag_id FROM idea_tags)",
        [],
    )?;
    Ok(())
}

pub fn get(c: &Connection, id: &str) -> AppResult<Project> {
    c.query_row(
        &format!("SELECT {COLS} FROM projects p WHERE p.id=?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Projet".into()))
}

pub fn list(c: &Connection, f: &ProjectFilter) -> AppResult<Vec<Project>> {
    let archived = f.archived.unwrap_or(false);
    let q = f
        .query
        .as_ref()
        .map(|q| q.trim())
        .filter(|q| !q.is_empty())
        .map(|q| format!("%{}%", q.replace('%', "\\%").replace('_', "\\_")));
    let mut stmt = c.prepare(&format!(
        "SELECT {COLS} FROM projects p
         WHERE ((?1 = 1 AND p.archived_at IS NOT NULL) OR (?1 = 0 AND p.archived_at IS NULL))
           AND (?2 IS NULL OR p.status = ?2)
           AND (?3 IS NULL OR p.pinned = ?3)
           AND (?4 IS NULL OR p.name LIKE ?4 ESCAPE '\\' OR p.description LIKE ?4 ESCAPE '\\' OR p.category LIKE ?4 ESCAPE '\\')
         ORDER BY p.pinned DESC, COALESCE(p.last_opened_at, p.created_at) DESC"
    ))?;
    let rows = stmt.query_map(params![archived, f.status, f.pinned, q], from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn create(c: &Connection, input: &ProjectInput) -> AppResult<Project> {
    let root = validate(c, input, None)?;
    let id = new_id();
    let ts = now();
    let tx = c.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO projects(id, name, description, icon, color, cover_path, category, root_path, status, created_at, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?10)",
        params![
            id,
            input.name.trim(),
            clean(&input.description),
            clean(&input.icon),
            clean(&input.color),
            clean(&input.cover_path),
            clean(&input.category),
            root,
            input.status.clone().unwrap_or_else(|| "active".into()),
            ts
        ],
    )?;
    set_tags(&tx, &id, &input.tags)?;
    activity::record(&tx, &id, "project_created", None, Some(input.name.trim()))?;
    tx.commit()?;
    get(c, &id)
}

pub fn update(c: &Connection, id: &str, input: &ProjectInput) -> AppResult<Project> {
    get(c, id)?;
    let root = validate(c, input, Some(id))?;
    let tx = c.unchecked_transaction()?;
    tx.execute(
        "UPDATE projects SET name=?2, description=?3, icon=?4, color=?5, cover_path=?6, category=?7, root_path=?8, status=COALESCE(?9, status), updated_at=?10 WHERE id=?1",
        params![
            id,
            input.name.trim(),
            clean(&input.description),
            clean(&input.icon),
            clean(&input.color),
            clean(&input.cover_path),
            clean(&input.category),
            root,
            input.status,
            now()
        ],
    )?;
    set_tags(&tx, id, &input.tags)?;
    tx.commit()?;
    get(c, id)
}

/// Points a project at a new folder (after the user moved it).
pub fn relink(c: &Connection, id: &str, new_root: &str) -> AppResult<Project> {
    let p = get(c, id)?;
    let input = ProjectInput {
        name: p.name,
        description: p.description,
        icon: p.icon,
        color: p.color,
        cover_path: p.cover_path,
        category: p.category,
        root_path: new_root.to_string(),
        status: Some(p.status),
        tags: p.tags,
    };
    let updated = update(c, id, &input)?;
    activity::record(c, id, "project_relinked", Some(&updated.root_path), None)?;
    Ok(updated)
}

/// Copies metadata (tags, objectives, DNA, resources) into a new project.
/// Files are never copied. Without `new_root` the copy shares no folder yet,
/// so a folder is required.
pub fn duplicate(c: &Connection, id: &str, new_root: Option<&str>) -> AppResult<Project> {
    let p = get(c, id)?;
    let root = new_root.ok_or_else(|| AppError::invalid("Choisissez le dossier de la copie"))?;
    let input = ProjectInput {
        name: format!("{} (copie)", p.name),
        description: p.description.clone(),
        icon: p.icon.clone(),
        color: p.color.clone(),
        cover_path: p.cover_path.clone(),
        category: p.category.clone(),
        root_path: root.to_string(),
        status: Some(p.status.clone()),
        tags: p.tags.clone(),
    };
    let copy = create(c, &input)?;
    let ts = now();
    c.execute(
        "INSERT INTO objectives(id, project_id, title, done, position, created_at, completed_at)
         SELECT lower(hex(randomblob(16))), ?2, title, done, position, ?3, completed_at FROM objectives WHERE project_id=?1",
        params![id, copy.id, ts],
    )?;
    c.execute(
        "INSERT INTO dna_sections(project_id, section, body, updated_at) SELECT ?2, section, body, ?3 FROM dna_sections WHERE project_id=?1",
        params![id, copy.id, ts],
    )?;
    c.execute(
        "INSERT INTO resources(id, project_id, title, url, kind, created_at)
         SELECT lower(hex(randomblob(16))), ?2, title, url, kind, ?3 FROM resources WHERE project_id=?1",
        params![id, copy.id, ts],
    )?;
    get(c, &copy.id)
}

pub fn archive(c: &Connection, id: &str) -> AppResult<Project> {
    get(c, id)?;
    c.execute(
        "UPDATE projects SET archived_at=?2, pinned=0, updated_at=?2 WHERE id=?1",
        params![id, now()],
    )?;
    activity::record(c, id, "project_archived", None, None)?;
    get(c, id)
}

pub fn restore(c: &Connection, id: &str) -> AppResult<Project> {
    get(c, id)?;
    c.execute(
        "UPDATE projects SET archived_at=NULL, updated_at=?2 WHERE id=?1",
        params![id, now()],
    )?;
    activity::record(c, id, "project_restored", None, None)?;
    get(c, id)
}

pub fn delete(c: &Connection, id: &str) -> AppResult<()> {
    get(c, id)?;
    c.execute("DELETE FROM projects WHERE id=?1", [id])?;
    prune_tags(c)
}

pub fn set_pinned(c: &Connection, id: &str, pinned: bool) -> AppResult<Project> {
    get(c, id)?;
    c.execute(
        "UPDATE projects SET pinned=?2 WHERE id=?1",
        params![id, pinned],
    )?;
    get(c, id)
}

pub fn set_status(c: &Connection, id: &str, status: &str) -> AppResult<Project> {
    if !STATUSES.contains(&status) {
        return Err(AppError::invalid("Statut inconnu"));
    }
    get(c, id)?;
    c.execute(
        "UPDATE projects SET status=?2, updated_at=?3 WHERE id=?1",
        params![id, status, now()],
    )?;
    activity::record(c, id, "status_changed", None, Some(status))?;
    get(c, id)
}

pub fn set_priority(c: &Connection, id: &str, priority: &str) -> AppResult<Project> {
    if !PRIORITIES.contains(&priority) {
        return Err(AppError::invalid("Priorité inconnue"));
    }
    get(c, id)?;
    c.execute(
        "UPDATE projects SET priority=?2, updated_at=?3 WHERE id=?1",
        params![id, priority, now()],
    )?;
    get(c, id)
}

pub fn set_deadline(c: &Connection, id: &str, deadline: Option<&str>) -> AppResult<Project> {
    let d = crate::tasks::check_date(&deadline.map(str::to_string))?;
    get(c, id)?;
    c.execute(
        "UPDATE projects SET deadline=?2, updated_at=?3 WHERE id=?1",
        params![id, d, now()],
    )?;
    get(c, id)
}

pub fn set_favorite(c: &Connection, id: &str, favorite: bool) -> AppResult<Project> {
    get(c, id)?;
    c.execute(
        "UPDATE projects SET favorite=?2 WHERE id=?1",
        params![id, favorite],
    )?;
    get(c, id)
}

pub fn touch_opened(c: &Connection, id: &str) -> AppResult<()> {
    c.execute(
        "UPDATE projects SET last_opened_at=?2 WHERE id=?1",
        params![id, now()],
    )?;
    Ok(())
}

pub fn categories(c: &Connection) -> AppResult<Vec<String>> {
    let mut stmt = c.prepare(
        "SELECT DISTINCT category FROM projects WHERE category IS NOT NULL ORDER BY category COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests;
