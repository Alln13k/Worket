//! Project environment detection: reads manifests (package.json, Cargo.toml,
//! pyproject.toml, go.mod, …) to tell what a project is, how it is built and
//! which commands it offers. Commands come only from what the files declare or
//! from the standard tool of a detected ecosystem; nothing is guessed from
//! folder names alone.

pub mod commands;
mod detect;

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::database::now;
use crate::error::{AppError, AppResult};
use crate::projects;

pub use detect::detect;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Framework {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub docs: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Script {
    pub name: String,
    pub command: String,
    /// dev, build, test, lint, preview, install or other
    pub kind: String,
    /// Where the command comes from ("package.json", "Cargo.toml", …).
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Runtime {
    pub name: String,
    /// Version constraint declared by the project, if any.
    pub requirement: Option<String>,
    /// Program to ask for its version (`node`, `cargo`, …).
    pub program: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Dependency {
    pub name: String,
    pub version: String,
    pub dev: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Component {
    /// Ecosystem: node, rust, python, go, php, java, dotnet, flutter, godot, docker, static
    pub id: String,
    /// Folder relative to the project root, "" for the root, with '/' separators.
    pub path: String,
    pub name: String,
    pub frameworks: Vec<Framework>,
    pub languages: Vec<String>,
    pub package_manager: Option<String>,
    /// Command that installs dependencies, respecting the lockfile.
    pub install: Option<String>,
    pub scripts: Vec<Script>,
    pub runtimes: Vec<Runtime>,
    pub config_files: Vec<String>,
    pub build_tools: Vec<String>,
    pub dependencies: Vec<Dependency>,
    /// Port the dev server uses by default, when the framework has one.
    pub default_port: Option<u16>,
    /// Docker Compose services.
    pub services: Vec<String>,
    /// Where builds land, relative to the project root, when known.
    pub output_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Environment {
    /// desktop, web, mobile, backend, library, cli, game, static, container or unknown
    pub kind: String,
    /// One line in French, e.g. "Application de bureau Tauri · React + Vite".
    pub summary: String,
    /// high, medium or low
    pub confidence: String,
    pub languages: Vec<String>,
    pub components: Vec<Component>,
    pub detected_at: String,
    /// True when the user corrected the summary or kind by hand.
    #[serde(default)]
    pub corrected: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvOverride {
    pub summary: Option<String>,
    pub kind: Option<String>,
}

/// Folders never scanned.
pub(crate) const SKIP_DIRS: &[&str] = &[
    "node_modules",
    "target",
    "dist",
    "build",
    "out",
    "vendor",
    "venv",
    ".venv",
    "env",
    "__pycache__",
    "bin",
    "obj",
    "coverage",
];

pub(crate) const MANIFESTS: &[&str] = &[
    "package.json",
    "Cargo.toml",
    "pyproject.toml",
    "requirements.txt",
    "Pipfile",
    "setup.py",
    "manage.py",
    "go.mod",
    "composer.json",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "pubspec.yaml",
    "project.godot",
    "Dockerfile",
    "docker-compose.yml",
    "docker-compose.yaml",
    "compose.yml",
    "compose.yaml",
    "tauri.conf.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "package-lock.json",
    "bun.lockb",
    "bun.lock",
    "poetry.lock",
    "uv.lock",
    "index.html",
];

/// Folders scanned: the root, its children, and grandchildren (monorepos).
pub(crate) fn scan_dirs(root: &Path) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut level = vec![String::new()];
    for _ in 0..2 {
        let mut next = vec![];
        for rel in &level {
            let dir = if rel.is_empty() {
                root.to_path_buf()
            } else {
                root.join(rel)
            };
            let Ok(rd) = fs::read_dir(&dir) else { continue };
            let mut names: Vec<String> = rd
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| !n.starts_with('.') && !SKIP_DIRS.contains(&n.as_str()))
                .collect();
            names.sort();
            for n in names.into_iter().take(60) {
                let child = if rel.is_empty() {
                    n
                } else {
                    format!("{rel}/{n}")
                };
                next.push(child);
            }
        }
        out.extend(next.iter().cloned());
        level = next;
    }
    out
}

/// Changes whenever a manifest or lockfile is added, removed or edited.
pub fn fingerprint(root: &Path) -> String {
    let mut h = DefaultHasher::new();
    for rel in scan_dirs(root) {
        let dir = if rel.is_empty() {
            root.to_path_buf()
        } else {
            root.join(&rel)
        };
        for m in MANIFESTS {
            if let Ok(meta) = fs::metadata(dir.join(m)) {
                (rel.as_str(), *m, meta.len()).hash(&mut h);
                if let Ok(t) = meta.modified() {
                    t.hash(&mut h);
                }
            }
        }
    }
    format!("{:016x}", h.finish())
}

fn apply_override(mut env: Environment, o: Option<EnvOverride>) -> Environment {
    if let Some(o) = o {
        if let Some(s) = o.summary.filter(|s| !s.trim().is_empty()) {
            env.summary = s.trim().to_string();
            env.corrected = true;
        }
        if let Some(k) = o.kind.filter(|k| !k.trim().is_empty()) {
            env.kind = k.trim().to_string();
            env.corrected = true;
        }
    }
    env
}

fn read_override(c: &Connection, project_id: &str) -> AppResult<Option<EnvOverride>> {
    let raw: Option<Option<String>> = c
        .query_row(
            "SELECT override FROM project_env WHERE project_id=?1",
            [project_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(raw
        .flatten()
        .and_then(|s| serde_json::from_str::<EnvOverride>(&s).ok()))
}

/// The project's environment: cached, re-detected when a manifest changed or
/// when `force` is set.
pub fn environment(c: &Connection, project_id: &str, force: bool) -> AppResult<Environment> {
    let p = projects::get(c, project_id)?;
    let root = Path::new(&p.root_path);
    if !root.is_dir() {
        return Err(AppError::invalid("Le dossier du projet est introuvable"));
    }
    let fp = fingerprint(root);
    if !force {
        let cached: Option<(String, String)> = c
            .query_row(
                "SELECT fingerprint, data FROM project_env WHERE project_id=?1",
                [project_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((old, data)) = cached {
            if old == fp {
                if let Ok(env) = serde_json::from_str::<Environment>(&data) {
                    return Ok(apply_override(env, read_override(c, project_id)?));
                }
            }
        }
    }
    let mut env = detect(root);
    env.detected_at = now();
    let data = serde_json::to_string(&env).map_err(|e| AppError::invalid(e.to_string()))?;
    c.execute(
        "INSERT INTO project_env(project_id, fingerprint, data, detected_at) VALUES (?1,?2,?3,?4)
         ON CONFLICT(project_id) DO UPDATE SET fingerprint=excluded.fingerprint, data=excluded.data, detected_at=excluded.detected_at",
        params![project_id, fp, data, env.detected_at],
    )?;
    Ok(apply_override(env, read_override(c, project_id)?))
}

/// Saves the user's correction (empty fields clear it).
pub fn set_override(c: &Connection, project_id: &str, o: &EnvOverride) -> AppResult<Environment> {
    projects::get(c, project_id)?;
    let summary = o.summary.as_deref().map(str::trim).unwrap_or("");
    if summary.chars().count() > 200 {
        return Err(AppError::invalid(
            "Description trop longue (200 caractères au plus)",
        ));
    }
    const KINDS: &[&str] = &[
        "",
        "desktop",
        "web",
        "mobile",
        "backend",
        "library",
        "cli",
        "game",
        "static",
        "container",
        "unknown",
    ];
    let kind = o.kind.as_deref().map(str::trim).unwrap_or("");
    if !KINDS.contains(&kind) {
        return Err(AppError::invalid("Type de projet inconnu"));
    }
    environment(c, project_id, false)?;
    let json = serde_json::to_string(o).map_err(|e| AppError::invalid(e.to_string()))?;
    c.execute(
        "UPDATE project_env SET override=?2 WHERE project_id=?1",
        params![project_id, json],
    )?;
    environment(c, project_id, false)
}

#[cfg(test)]
mod tests;
