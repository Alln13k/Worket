//! Global search across projects, tasks, ideas, notes, Project DNA,
//! resources, sessions and recently used files.

pub mod commands;

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::error::AppResult;
use crate::project_dna::SECTIONS;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalHit {
    /// "project", "task", "idea", "note", "dna", "resource", "session" or "file"
    pub kind: String,
    pub ref_id: String,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub title: String,
    pub snippet: Option<String>,
}

/// Turns free text into a safe FTS5 prefix query: every token quoted.
pub fn fts_query(q: &str) -> Option<String> {
    let tokens: Vec<String> = q
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{}\"*", t.replace('"', "")))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

fn like(q: &str) -> String {
    format!(
        "%{}%",
        q.trim()
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    )
}

pub fn global_search(c: &Connection, q: &str, limit: u32) -> AppResult<Vec<GlobalHit>> {
    let q = q.trim();
    if q.is_empty() {
        return Ok(vec![]);
    }
    let mut hits = vec![];
    let pattern = like(q);
    // Each kind gets its own cap so one kind cannot crowd out the others.
    let per = (limit / 3).max(5);

    let mut stmt = c.prepare(
        "SELECT id, name, description FROM projects
         WHERE name LIKE ?1 ESCAPE '\\' OR description LIKE ?1 ESCAPE '\\' OR category LIKE ?1 ESCAPE '\\'
            OR id IN (SELECT pt.project_id FROM project_tags pt JOIN tags t ON t.id = pt.tag_id WHERE t.name LIKE ?1 ESCAPE '\\')
         ORDER BY archived_at IS NOT NULL, COALESCE(last_opened_at, created_at) DESC LIMIT ?2",
    )?;
    for row in stmt.query_map(params![pattern, per], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
        ))
    })? {
        let (id, name, desc) = row?;
        hits.push(GlobalHit {
            kind: "project".into(),
            ref_id: id.clone(),
            project_id: Some(id),
            project_name: Some(name.clone()),
            title: name,
            snippet: desc,
        });
    }

    if let Some(fq) = fts_query(q) {
        let mut stmt = c.prepare(
            "SELECT t.id, t.project_id, p.name, t.title, snippet(tasks_fts, 1, '', '', '…', 12)
             FROM tasks_fts JOIN tasks t ON t.rowid = tasks_fts.rowid
             LEFT JOIN projects p ON p.id = t.project_id
             WHERE tasks_fts MATCH ?1 AND (p.archived_at IS NULL)
             ORDER BY t.status = 'done', rank LIMIT ?2",
        )?;
        for row in stmt.query_map(params![fq, per], |r| {
            Ok(GlobalHit {
                kind: "task".into(),
                ref_id: r.get(0)?,
                project_id: r.get(1)?,
                project_name: r.get(2)?,
                title: r.get(3)?,
                snippet: r.get::<_, Option<String>>(4)?.filter(|s| !s.is_empty()),
            })
        })? {
            hits.push(row?);
        }

        let mut stmt = c.prepare(
            "SELECT i.id, i.project_id, p.name, i.title, snippet(ideas_fts, 1, '', '', '…', 12)
             FROM ideas_fts JOIN ideas i ON i.rowid = ideas_fts.rowid
             LEFT JOIN projects p ON p.id = i.project_id
             WHERE ideas_fts MATCH ?1 ORDER BY i.status IN ('dropped', 'converted'), rank LIMIT ?2",
        )?;
        for row in stmt.query_map(params![fq, per], |r| {
            Ok(GlobalHit {
                kind: "idea".into(),
                ref_id: r.get(0)?,
                project_id: r.get(1)?,
                project_name: r.get(2)?,
                title: r.get(3)?,
                snippet: r.get::<_, Option<String>>(4)?.filter(|s| !s.is_empty()),
            })
        })? {
            hits.push(row?);
        }

        let mut stmt = c.prepare(
            "SELECT n.id, n.project_id, p.name, n.title, snippet(notes_fts, 1, '', '', '…', 12)
             FROM notes_fts JOIN notes n ON n.rowid = notes_fts.rowid
             LEFT JOIN projects p ON p.id = n.project_id
             WHERE notes_fts MATCH ?1 ORDER BY rank LIMIT ?2",
        )?;
        for row in stmt.query_map(params![fq, per], |r| {
            Ok(GlobalHit {
                kind: "note".into(),
                ref_id: r.get(0)?,
                project_id: r.get(1)?,
                project_name: r.get(2)?,
                title: r.get::<_, String>(3)?,
                snippet: r.get(4)?,
            })
        })? {
            let mut h = row?;
            if h.title.is_empty() {
                h.title = "Note".into();
            }
            hits.push(h);
        }

        let mut stmt = c.prepare(
            "SELECT d.project_id, d.section, p.name, snippet(dna_fts, 0, '', '', '…', 12)
             FROM dna_fts JOIN dna_sections d ON d.rowid = dna_fts.rowid
             JOIN projects p ON p.id = d.project_id
             WHERE dna_fts MATCH ?1 ORDER BY rank LIMIT ?2",
        )?;
        for row in stmt.query_map(params![fq, per], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })? {
            let (pid, section, pname, snippet) = row?;
            let title = SECTIONS
                .iter()
                .find(|(k, _, _)| *k == section)
                .map(|(_, t, _)| t.to_string())
                .unwrap_or(section.clone());
            hits.push(GlobalHit {
                kind: "dna".into(),
                ref_id: section,
                project_id: Some(pid),
                project_name: Some(pname),
                title,
                snippet,
            });
        }
    }

    let mut stmt = c.prepare(
        "SELECT r.id, r.project_id, p.name, r.title, r.url FROM resources r JOIN projects p ON p.id = r.project_id
         WHERE (r.title LIKE ?1 ESCAPE '\\' OR r.url LIKE ?1 ESCAPE '\\') AND p.archived_at IS NULL
         ORDER BY r.created_at DESC LIMIT ?2",
    )?;
    for row in stmt.query_map(params![pattern, per], |r| {
        Ok(GlobalHit {
            kind: "resource".into(),
            ref_id: r.get(0)?,
            project_id: r.get(1)?,
            project_name: r.get(2)?,
            title: r.get(3)?,
            snippet: r.get(4)?,
        })
    })? {
        hits.push(row?);
    }

    let mut stmt = c.prepare(
        "SELECT s.id, s.project_id, p.name, s.started_at, s.summary, s.next_action FROM sessions s JOIN projects p ON p.id = s.project_id
         WHERE (s.summary LIKE ?1 ESCAPE '\\' OR s.next_action LIKE ?1 ESCAPE '\\') AND p.archived_at IS NULL
         ORDER BY s.started_at DESC LIMIT ?2",
    )?;
    for row in stmt.query_map(params![pattern, per], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, Option<String>>(5)?,
        ))
    })? {
        let (id, pid, pname, started, summary, next) = row?;
        let day = started.get(..10).unwrap_or(&started).to_string();
        hits.push(GlobalHit {
            kind: "session".into(),
            ref_id: id,
            project_id: Some(pid),
            project_name: Some(pname),
            title: summary
                .clone()
                .map(|s| s.chars().take(80).collect())
                .unwrap_or_else(|| format!("Session du {day}")),
            snippet: Some(match next {
                Some(n) => format!("{day} · Ensuite : {n}"),
                None => day,
            }),
        });
    }

    let mut stmt = c.prepare(
        "SELECT r.project_id, p.name, r.path FROM recent_files r JOIN projects p ON p.id = r.project_id
         WHERE r.path LIKE ?1 ESCAPE '\\' AND p.archived_at IS NULL ORDER BY r.opened_at DESC LIMIT ?2",
    )?;
    for row in stmt.query_map(params![pattern, per], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    })? {
        let (pid, pname, path) = row?;
        hits.push(GlobalHit {
            kind: "file".into(),
            ref_id: path.clone(),
            project_id: Some(pid),
            project_name: Some(pname),
            title: path.rsplit('/').next().unwrap_or(&path).to_string(),
            snippet: Some(path),
        });
    }
    hits.truncate(limit as usize);
    Ok(hits)
}

#[cfg(test)]
mod tests;
