//! Snippet library: reusable code, commands and text, global or tied to a project.
//! Snippets are only ever copied by the user; Worket never runs them.

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::database::{new_id, now};
use crate::error::{AppError, AppResult};
use crate::state::AppState;

const MAX_BODY: usize = 100_000;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    pub id: String,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub title: String,
    pub language: String,
    pub body: String,
    pub description: String,
    pub uses: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetInput {
    pub title: String,
    #[serde(default)]
    pub language: String,
    pub body: String,
    #[serde(default)]
    pub description: String,
    pub project_id: Option<String>,
}

const COLS: &str = "s.id, s.project_id, (SELECT name FROM projects WHERE id = s.project_id),
    s.title, s.language, s.body, s.description, s.uses, s.created_at, s.updated_at";

fn from_row(r: &Row) -> rusqlite::Result<Snippet> {
    Ok(Snippet {
        id: r.get(0)?,
        project_id: r.get(1)?,
        project_name: r.get(2)?,
        title: r.get(3)?,
        language: r.get(4)?,
        body: r.get(5)?,
        description: r.get(6)?,
        uses: r.get(7)?,
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
    })
}

fn validate(input: &SnippetInput) -> AppResult<(String, String)> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(AppError::invalid("Donnez un titre au snippet"));
    }
    if title.chars().count() > 200 {
        return Err(AppError::invalid("Titre trop long (200 caractères max)"));
    }
    if input.body.trim().is_empty() {
        return Err(AppError::invalid("Le snippet est vide"));
    }
    if input.body.len() > MAX_BODY {
        return Err(AppError::invalid("Snippet trop long (100 Ko max)"));
    }
    let language: String = input.language.trim().chars().take(40).collect();
    Ok((title.to_string(), language))
}

/// Global snippets plus, when `project_id` is set, that project's own.
pub fn list(
    c: &Connection,
    project_id: Option<&str>,
    query: Option<&str>,
) -> AppResult<Vec<Snippet>> {
    let like = query
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .map(|q| format!("%{}%", q.replace('%', "\\%").replace('_', "\\_")));
    let sql = format!(
        "SELECT {COLS} FROM snippets s
         WHERE (?1 IS NULL OR s.project_id IS NULL OR s.project_id = ?1)
           AND (?2 IS NULL OR s.title LIKE ?2 ESCAPE '\\' OR s.body LIKE ?2 ESCAPE '\\'
                OR s.language LIKE ?2 ESCAPE '\\' OR s.description LIKE ?2 ESCAPE '\\')
         ORDER BY s.uses DESC, s.updated_at DESC LIMIT 500"
    );
    let mut st = c.prepare(&sql)?;
    let rows = st.query_map(params![project_id, like], from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(c: &Connection, id: &str) -> AppResult<Snippet> {
    c.query_row(
        &format!("SELECT {COLS} FROM snippets s WHERE s.id = ?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Snippet".into()))
}

pub fn save(c: &Connection, id: Option<&str>, input: &SnippetInput) -> AppResult<Snippet> {
    let (title, language) = validate(input)?;
    let ts = now();
    match id {
        Some(id) => {
            let n = c.execute(
                "UPDATE snippets SET title = ?2, language = ?3, body = ?4, description = ?5,
                 project_id = ?6, updated_at = ?7 WHERE id = ?1",
                params![
                    id,
                    title,
                    language,
                    input.body,
                    input.description.trim(),
                    input.project_id,
                    ts
                ],
            )?;
            if n == 0 {
                return Err(AppError::NotFound("Snippet".into()));
            }
            get(c, id)
        }
        None => {
            let id = new_id();
            c.execute(
                "INSERT INTO snippets (id, project_id, title, language, body, description, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                params![id, input.project_id, title, language, input.body, input.description.trim(), ts],
            )?;
            get(c, &id)
        }
    }
}

pub fn delete(c: &Connection, id: &str) -> AppResult<()> {
    c.execute("DELETE FROM snippets WHERE id = ?1", [id])?;
    Ok(())
}

pub fn used(c: &Connection, id: &str) -> AppResult<()> {
    c.execute("UPDATE snippets SET uses = uses + 1 WHERE id = ?1", [id])?;
    Ok(())
}

#[tauri::command]
pub fn snippet_list(
    state: State<'_, AppState>,
    project_id: Option<String>,
    query: Option<String>,
) -> AppResult<Vec<Snippet>> {
    state
        .db
        .with(|c| list(c, project_id.as_deref(), query.as_deref()))
}

#[tauri::command]
pub fn snippet_save(
    state: State<'_, AppState>,
    id: Option<String>,
    input: SnippetInput,
) -> AppResult<Snippet> {
    state.db.with(|c| save(c, id.as_deref(), &input))
}

#[tauri::command]
pub fn snippet_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.db.with(|c| delete(c, &id))
}

#[tauri::command]
pub fn snippet_used(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.db.with(|c| used(c, &id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::Db;
    use crate::test_support::project;

    fn input(title: &str, body: &str) -> SnippetInput {
        SnippetInput {
            title: title.into(),
            body: body.into(),
            language: "bash".into(),
            ..Default::default()
        }
    }

    #[test]
    fn global_and_project_snippets() {
        let db = Db::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let p = project(&db, dir.path(), "A");
        let g = db
            .with(|c| save(c, None, &input("Docker prune", "docker image prune")))
            .unwrap();
        let mut local = input("Seed", "npm run seed");
        local.project_id = Some(p.id.clone());
        let l = db.with(|c| save(c, None, &local)).unwrap();
        assert_eq!(l.project_name.as_deref(), Some("A"));

        let all = db.with(|c| list(c, Some(&p.id), None)).unwrap();
        assert_eq!(all.len(), 2);
        let other = db.with(|c| list(c, Some("other"), None)).unwrap();
        assert_eq!(other, vec![g.clone()]);
        let found = db.with(|c| list(c, None, Some("prune"))).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, g.id);
    }

    #[test]
    fn rejects_empty_and_updates() {
        let db = Db::open_in_memory().unwrap();
        assert!(db.with(|c| save(c, None, &input(" ", "x"))).is_err());
        assert!(db.with(|c| save(c, None, &input("t", "  "))).is_err());
        let s = db.with(|c| save(c, None, &input("t", "a"))).unwrap();
        let u = db
            .with(|c| save(c, Some(&s.id), &input("t2", "b")))
            .unwrap();
        assert_eq!((u.title.as_str(), u.body.as_str()), ("t2", "b"));
        db.with(|c| used(c, &s.id)).unwrap();
        assert_eq!(db.with(|c| get(c, &s.id)).unwrap().uses, 1);
        db.with(|c| delete(c, &s.id)).unwrap();
        assert!(db.with(|c| get(c, &s.id)).is_err());
    }

    #[test]
    fn like_wildcards_are_literal() {
        let db = Db::open_in_memory().unwrap();
        db.with(|c| save(c, None, &input("a", "abc"))).unwrap();
        assert!(db.with(|c| list(c, None, Some("%"))).unwrap().is_empty());
    }
}
