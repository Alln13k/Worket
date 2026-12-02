//! File operations inside a project. Nothing here overwrites an existing
//! entry, and deletion always goes through the OS recycle bin.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::paths::{resolve_in_root, to_rel, validate_name};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FsEntry {
    pub name: String,
    pub rel_path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<String>,
    pub ext: Option<String>,
}

pub fn entry_for(root: &Path, abs: &Path) -> AppResult<FsEntry> {
    let meta = fs::metadata(abs)?;
    let name = abs
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(FsEntry {
        ext: if meta.is_dir() {
            None
        } else {
            abs.extension().map(|e| e.to_string_lossy().to_lowercase())
        },
        rel_path: to_rel(root, abs),
        is_dir: meta.is_dir(),
        size: if meta.is_dir() { 0 } else { meta.len() },
        modified: meta
            .modified()
            .ok()
            .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339()),
        name,
    })
}

pub fn is_ignored(name: &str, ignore: &[String]) -> bool {
    ignore.iter().any(|i| i.eq_ignore_ascii_case(name))
}

/// Direct children of a folder: folders first, then case-insensitive by name.
pub fn list_dir(root: &Path, rel: &str, ignore: &[String]) -> AppResult<Vec<FsEntry>> {
    let dir = resolve_in_root(root, rel)?;
    if !dir.is_dir() {
        return Err(AppError::NotFound("Dossier".into()));
    }
    let mut out = vec![];
    for item in fs::read_dir(&dir)? {
        let item = item?;
        let name = item.file_name().to_string_lossy().into_owned();
        if is_ignored(&name, ignore) {
            continue;
        }
        // Skip entries we cannot stat (broken links, permission errors).
        if let Ok(e) = entry_for(root, &item.path()) {
            out.push(e);
        }
    }
    out.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(out)
}

fn ensure_free(path: &Path) -> AppResult<()> {
    if path.exists() {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        return Err(AppError::Conflict(format!("« {name} » existe déjà ici")));
    }
    Ok(())
}

fn split_parent(rel: &str) -> (String, String) {
    let rel = rel.replace('\\', "/");
    let rel = rel.trim_matches('/');
    match rel.rsplit_once('/') {
        Some((p, n)) => (p.to_string(), n.to_string()),
        None => (String::new(), rel.to_string()),
    }
}

pub fn create_file(root: &Path, rel: &str) -> AppResult<FsEntry> {
    let (parent, name) = split_parent(rel);
    validate_name(&name)?;
    let dir = resolve_in_root(root, &parent)?;
    fs::create_dir_all(&dir)?;
    let target = dir.join(&name);
    ensure_free(&target)?;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)?;
    entry_for(root, &target)
}

pub fn create_dir(root: &Path, rel: &str) -> AppResult<FsEntry> {
    let rel = rel.replace('\\', "/");
    for part in rel.split('/').filter(|p| !p.is_empty()) {
        validate_name(part)?;
    }
    let target = resolve_in_root(root, &rel)?;
    ensure_free(&target)?;
    fs::create_dir_all(&target)?;
    entry_for(root, &target)
}

pub fn rename(root: &Path, rel: &str, new_name: &str) -> AppResult<FsEntry> {
    let new_name = validate_name(new_name)?;
    let src = existing(root, rel)?;
    let target = src
        .parent()
        .ok_or(AppError::PathOutsideProject)?
        .join(new_name);
    // Case-only rename on Windows: same file, allowed.
    let same_file = target.canonicalize().map(|t| t == src).unwrap_or(false);
    if !same_file {
        ensure_free(&target)?;
    }
    fs::rename(&src, &target)?;
    entry_for(root, &target)
}

fn existing(root: &Path, rel: &str) -> AppResult<PathBuf> {
    if rel.trim().trim_matches(['/', '\\']).is_empty() {
        return Err(AppError::invalid(
            "Cette action ne s'applique pas au dossier du projet",
        ));
    }
    let p = resolve_in_root(root, rel)?;
    if !p.exists() {
        return Err(AppError::NotFound("Fichier".into()));
    }
    Ok(p)
}

pub fn move_entry(root: &Path, rel: &str, dest_dir_rel: &str) -> AppResult<FsEntry> {
    let src = existing(root, rel)?;
    let dest_dir = resolve_in_root(root, dest_dir_rel)?;
    if !dest_dir.is_dir() {
        return Err(AppError::NotFound("Dossier de destination".into()));
    }
    if src.is_dir() && dest_dir.starts_with(&src) {
        return Err(AppError::invalid(
            "Impossible de déplacer un dossier dans lui-même",
        ));
    }
    let target = dest_dir.join(src.file_name().ok_or(AppError::PathOutsideProject)?);
    if target == src {
        return entry_for(root, &src);
    }
    ensure_free(&target)?;
    if fs::rename(&src, &target).is_err() {
        // Different volume: copy then send the original to the recycle bin.
        copy_recursive(&src, &target)?;
        trash::delete(&src)?;
    }
    entry_for(root, &target)
}

pub fn copy_entry(root: &Path, rel: &str, dest_dir_rel: &str) -> AppResult<FsEntry> {
    let src = existing(root, rel)?;
    let dest_dir = resolve_in_root(root, dest_dir_rel)?;
    if !dest_dir.is_dir() {
        return Err(AppError::NotFound("Dossier de destination".into()));
    }
    if src.is_dir() && dest_dir.starts_with(&src) {
        return Err(AppError::invalid(
            "Impossible de copier un dossier dans lui-même",
        ));
    }
    let target = free_copy_name(&dest_dir, &src);
    copy_recursive(&src, &target)?;
    entry_for(root, &target)
}

/// `name`, then `name (copie)`, `name (copie 2)`… keeping the extension.
fn free_copy_name(dir: &Path, src: &Path) -> PathBuf {
    let file_name = src
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let candidate = dir.join(&file_name);
    if !candidate.exists() {
        return candidate;
    }
    let (stem, ext) = if src.is_dir() {
        (file_name.clone(), String::new())
    } else {
        match file_name.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
            _ => (file_name.clone(), String::new()),
        }
    };
    let mut n = 1;
    loop {
        let suffix = if n == 1 {
            " (copie)".to_string()
        } else {
            format!(" (copie {n})")
        };
        let c = dir.join(format!("{stem}{suffix}{ext}"));
        if !c.exists() {
            return c;
        }
        n += 1;
    }
}

fn copy_recursive(src: &Path, dst: &Path) -> AppResult<()> {
    let meta = fs::symlink_metadata(src)?;
    if meta.is_dir() {
        fs::create_dir_all(dst)?;
        for item in fs::read_dir(src)? {
            let item = item?;
            copy_recursive(&item.path(), &dst.join(item.file_name()))?;
        }
    } else if meta.is_file() {
        fs::copy(src, dst)?;
    }
    // Symlinks are skipped on purpose: copying them could point outside the project.
    Ok(())
}

pub fn delete_to_trash(root: &Path, rel: &str) -> AppResult<()> {
    let p = existing(root, rel)?;
    trash::delete(&p)?;
    Ok(())
}

pub fn read_text(root: &Path, rel: &str) -> AppResult<String> {
    let p = existing(root, rel)?;
    Ok(fs::read_to_string(p)?)
}

/// Writes a text file atomically (temp file + rename) so a crash never leaves
/// a half-written file.
pub fn write_text(root: &Path, rel: &str, content: &str) -> AppResult<FsEntry> {
    let p = resolve_in_root(root, rel)?;
    let tmp = p.with_extension(format!(
        "{}.worket-tmp",
        p.extension()
            .map(|e| e.to_string_lossy())
            .unwrap_or_default()
    ));
    fs::write(&tmp, content)?;
    fs::rename(&tmp, &p)?;
    entry_for(root, &p)
}
