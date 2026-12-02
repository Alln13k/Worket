//! Path safety: every path received from the UI is relative to a project root
//! and must stay inside it, including through symlinks.

use std::path::{Component, Path, PathBuf};

use crate::error::{AppError, AppResult};

/// Resolves `rel` (forward or back slashes) inside `root`. The result is
/// canonical for existing paths; for a path that does not exist yet, its
/// nearest existing ancestor is canonicalized and checked.
pub fn resolve_in_root(root: &Path, rel: &str) -> AppResult<PathBuf> {
    let root = root
        .canonicalize()
        .map_err(|_| AppError::NotFound("Dossier du projet".into()))?;
    let rel_path = Path::new(rel.trim());
    let mut out = root.clone();
    for comp in rel_path.components() {
        match comp {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                if out == root || !out.pop() {
                    return Err(AppError::PathOutsideProject);
                }
                if !out.starts_with(&root) {
                    return Err(AppError::PathOutsideProject);
                }
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(AppError::PathOutsideProject)
            }
        }
    }
    // Symlink / junction escape check on the deepest existing ancestor.
    let mut probe = out.as_path();
    loop {
        if probe.exists() {
            let real = probe.canonicalize()?;
            if !real.starts_with(&root) {
                return Err(AppError::PathOutsideProject);
            }
            break;
        }
        match probe.parent() {
            Some(p) => probe = p,
            None => return Err(AppError::PathOutsideProject),
        }
    }
    if out.exists() {
        Ok(out.canonicalize()?)
    } else {
        Ok(out)
    }
}

/// Root-relative path with forward slashes ("" for the root itself).
pub fn to_rel(root: &Path, abs: &Path) -> String {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    abs.strip_prefix(&root)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default()
}

/// A single file or folder name: no separators, not `.`/`..`, no characters
/// Windows refuses.
pub fn validate_name(name: &str) -> AppResult<&str> {
    let name = name.trim();
    let bad = name.is_empty()
        || name == "."
        || name == ".."
        || name.ends_with('.')
        || name.chars().any(|ch| {
            matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || ch.is_control()
        });
    let reserved = {
        let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
        matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.as_bytes()[3].is_ascii_digit())
    };
    if bad || reserved {
        return Err(AppError::invalid(format!("« {name} » n'est pas un nom valide")));
    }
    Ok(name)
}
