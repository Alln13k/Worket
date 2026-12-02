//! Database backups: consistent snapshots with `VACUUM INTO`, rotation, restore.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::Db;
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub file_name: String,
    pub path: String,
    pub size: u64,
    pub created_at: Option<String>,
}

const PREFIX: &str = "worket-";

pub fn create(db: &Db, dir: &Path) -> AppResult<PathBuf> {
    let name = format!(
        "{PREFIX}{}.db",
        chrono::Local::now().format("%Y-%m-%dT%H%M%S")
    );
    create_named(db, dir, &name)
}

pub fn create_named(db: &Db, dir: &Path, file_name: &str) -> AppResult<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let target = dir.join(file_name);
    if target.exists() {
        std::fs::remove_file(&target)?;
    }
    let target_str = target
        .to_str()
        .ok_or_else(|| AppError::invalid("chemin de sauvegarde invalide"))?
        .to_owned();
    db.with(|c| {
        c.execute("VACUUM INTO ?1", [&target_str])?;
        Ok(())
    })?;
    Ok(target)
}

/// Backups sorted newest first (file names embed a sortable timestamp).
pub fn list(dir: &Path) -> AppResult<Vec<BackupInfo>> {
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut out = vec![];
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !(name.starts_with(PREFIX) && name.ends_with(".db")) {
            continue;
        }
        let meta = entry.metadata()?;
        let created_at = meta
            .modified()
            .ok()
            .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339());
        out.push(BackupInfo {
            file_name: name,
            path: entry.path().to_string_lossy().into_owned(),
            size: meta.len(),
            created_at,
        });
    }
    out.sort_by(|a, b| b.file_name.cmp(&a.file_name));
    Ok(out)
}

pub fn rotate(dir: &Path, keep: usize) -> AppResult<()> {
    for old in list(dir)?.into_iter().skip(keep.max(1)) {
        std::fs::remove_file(&old.path)?;
    }
    Ok(())
}

/// Replaces the live database content with the backup's content.
pub fn restore(db: &Db, file: &Path) -> AppResult<()> {
    if !file.is_file() {
        return Err(AppError::NotFound("Sauvegarde".into()));
    }
    db.with_mut(|c| {
        c.restore(
            rusqlite::MAIN_DB,
            file,
            None::<fn(rusqlite::backup::Progress)>,
        )?;
        super::migrations::run(c)?;
        Ok(())
    })
}
