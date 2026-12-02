//! Project DNA: the project's long-term memory, written by the user.
//! Sections start empty; WORKET never fills them in on its own.

pub mod commands;

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::activity;
use crate::database::now;
use crate::error::{AppError, AppResult};

/// (key, title, prompt shown in the empty state)
pub const SECTIONS: &[(&str, &str, &str)] = &[
    (
        "why",
        "Pourquoi ce projet existe",
        "Ce qui vous a donné envie de le commencer.",
    ),
    (
        "purpose",
        "Ce qu'il doit accomplir",
        "Le but, pour qui, et ce qui fera dire « c'est réussi ».",
    ),
    (
        "decisions",
        "Décisions techniques",
        "Les choix faits et leur raison, pour ne pas les rediscuter.",
    ),
    (
        "problems",
        "Problèmes rencontrés",
        "Ce qui a bloqué et comment c'a été résolu (ou pas).",
    ),
    (
        "abandoned",
        "Idées abandonnées",
        "Ce qui a été essayé puis écarté, et pourquoi.",
    ),
    (
        "architecture",
        "Architecture actuelle",
        "Comment le projet est organisé aujourd'hui.",
    ),
    (
        "next_steps",
        "Prochaines étapes",
        "Ce qui vient ensuite, dans l'ordre.",
    ),
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DnaSection {
    pub key: String,
    pub title: String,
    pub prompt: String,
    pub body: String,
    pub updated_at: Option<String>,
}

pub fn get(c: &Connection, project_id: &str) -> AppResult<Vec<DnaSection>> {
    let mut stmt =
        c.prepare("SELECT body, updated_at FROM dna_sections WHERE project_id=?1 AND section=?2")?;
    SECTIONS
        .iter()
        .map(|(key, title, prompt)| {
            let row: Option<(String, String)> = stmt
                .query_row(params![project_id, key], |r| Ok((r.get(0)?, r.get(1)?)))
                .ok();
            Ok(DnaSection {
                key: key.to_string(),
                title: title.to_string(),
                prompt: prompt.to_string(),
                body: row.as_ref().map(|r| r.0.clone()).unwrap_or_default(),
                updated_at: row.map(|r| r.1),
            })
        })
        .collect()
}

pub fn save(c: &Connection, project_id: &str, key: &str, body: &str) -> AppResult<DnaSection> {
    let Some((_, title, prompt)) = SECTIONS.iter().find(|(k, _, _)| *k == key) else {
        return Err(AppError::invalid("Section inconnue"));
    };
    let ts = now();
    c.execute(
        "INSERT INTO dna_sections(project_id, section, body, updated_at) VALUES (?1,?2,?3,?4)
         ON CONFLICT(project_id, section) DO UPDATE SET body=excluded.body, updated_at=excluded.updated_at",
        params![project_id, key, body, ts],
    )?;
    activity::record_merged(c, project_id, "dna_updated", Some(title))?;
    Ok(DnaSection {
        key: key.to_string(),
        title: title.to_string(),
        prompt: prompt.to_string(),
        body: body.to_string(),
        updated_at: Some(ts),
    })
}

#[cfg(test)]
mod tests;
