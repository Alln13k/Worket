//! Conversations and their messages. Each message keeps the provider's raw JSON
//! so it can be replayed byte for byte.

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;
use serde_json::Value;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub project_id: Option<String>,
    pub provider: String,
    pub model: String,
    pub title: String,
    pub pending: Option<Value>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredMessage {
    pub seq: i64,
    pub role: String,
    pub raw: Value,
    pub created_at: String,
}

const COLS: &str = "id, project_id, provider, model, title, pending, created_at, updated_at";

fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

fn row(r: &Row) -> rusqlite::Result<Conversation> {
    let pending: Option<String> = r.get(5)?;
    Ok(Conversation {
        id: r.get(0)?,
        project_id: r.get(1)?,
        provider: r.get(2)?,
        model: r.get(3)?,
        title: r.get(4)?,
        pending: pending.and_then(|p| serde_json::from_str(&p).ok()),
        created_at: r.get(6)?,
        updated_at: r.get(7)?,
    })
}

pub const DEFAULT_TITLE: &str = "Nouvelle conversation";

pub fn create_conversation(
    c: &Connection,
    project_id: Option<&str>,
    provider: &str,
    model: &str,
) -> AppResult<Conversation> {
    let id = uuid::Uuid::new_v4().to_string();
    let t = now();
    c.execute(
        "INSERT INTO assistant_conversations(id, project_id, provider, model, title, created_at, updated_at)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![id, project_id, provider, model, DEFAULT_TITLE, t],
    )?;
    get(c, &id)
}

pub fn get(c: &Connection, id: &str) -> AppResult<Conversation> {
    c.query_row(
        &format!("SELECT {COLS} FROM assistant_conversations WHERE id=?1"),
        [id],
        row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Conversation".into()))
}

/// Conversations of one project, or the global ones when `project_id` is None.
pub fn list_conversations(
    c: &Connection,
    project_id: Option<&str>,
) -> AppResult<Vec<Conversation>> {
    let sql = format!(
        "SELECT {COLS} FROM assistant_conversations WHERE project_id IS ?1 ORDER BY updated_at DESC LIMIT 50"
    );
    let mut st = c.prepare(&sql)?;
    let rows = st.query_map([project_id], row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn append(c: &Connection, conv_id: &str, role: &str, raw: &Value) -> AppResult<StoredMessage> {
    let t = now();
    let seq: i64 = c.query_row(
        "SELECT COALESCE(MAX(seq), 0) + 1 FROM assistant_messages WHERE conversation_id=?1",
        [conv_id],
        |r| r.get(0),
    )?;
    c.execute(
        "INSERT INTO assistant_messages(conversation_id, seq, role, raw, created_at) VALUES(?1, ?2, ?3, ?4, ?5)",
        params![conv_id, seq, role, raw.to_string(), t],
    )?;
    c.execute(
        "UPDATE assistant_conversations SET updated_at=?2 WHERE id=?1",
        params![conv_id, t],
    )?;
    Ok(StoredMessage {
        seq,
        role: role.into(),
        raw: raw.clone(),
        created_at: t,
    })
}

pub fn messages(c: &Connection, conv_id: &str) -> AppResult<Vec<StoredMessage>> {
    let mut st = c.prepare(
        "SELECT seq, role, raw, created_at FROM assistant_messages WHERE conversation_id=?1 ORDER BY seq",
    )?;
    let rows = st.query_map([conv_id], |r| {
        let raw: String = r.get(2)?;
        Ok(StoredMessage {
            seq: r.get(0)?,
            role: r.get(1)?,
            raw: serde_json::from_str(&raw).unwrap_or(Value::Null),
            created_at: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn set_pending(c: &Connection, conv_id: &str, pending: Option<&Value>) -> AppResult<()> {
    c.execute(
        "UPDATE assistant_conversations SET pending=?2 WHERE id=?1",
        params![conv_id, pending.map(|p| p.to_string())],
    )?;
    Ok(())
}

pub fn rename(c: &Connection, conv_id: &str, title: &str) -> AppResult<()> {
    let title: String = title.trim().chars().take(80).collect();
    if title.is_empty() {
        return Err(AppError::invalid("Le titre ne peut pas être vide"));
    }
    c.execute(
        "UPDATE assistant_conversations SET title=?2 WHERE id=?1",
        params![conv_id, title],
    )?;
    Ok(())
}

pub fn delete_conversation(c: &Connection, conv_id: &str) -> AppResult<()> {
    c.execute("DELETE FROM assistant_conversations WHERE id=?1", [conv_id])?;
    Ok(())
}
