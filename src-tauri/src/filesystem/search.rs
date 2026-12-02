//! Search inside one project: file and folder names, optionally text content.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;

use ignore::WalkBuilder;
use serde::Serialize;

use super::ops::is_ignored;
use super::paths::to_rel;
use crate::error::AppResult;

const MAX_CONTENT_FILE: u64 = 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub rel_path: String,
    pub name: String,
    pub is_dir: bool,
    pub line: Option<u32>,
    pub snippet: Option<String>,
}

pub fn walker(root: &Path, ignore: &[String]) -> ignore::Walk {
    let ignore = ignore.to_vec();
    WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_exclude(true)
        .require_git(false)
        .follow_links(false)
        .filter_entry(move |e| !is_ignored(&e.file_name().to_string_lossy(), &ignore))
        .build()
}

pub fn search(
    root: &Path,
    query: &str,
    content: bool,
    limit: usize,
    ignore: &[String],
) -> AppResult<Vec<SearchHit>> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Ok(vec![]);
    }
    let root = root.canonicalize()?;
    let mut hits = vec![];
    for entry in walker(&root, ignore).flatten() {
        if hits.len() >= limit {
            break;
        }
        let path = entry.path();
        if path == root {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let rel = to_rel(&root, path);
        if name.to_lowercase().contains(&q) {
            hits.push(SearchHit {
                rel_path: rel.clone(),
                name: name.clone(),
                is_dir,
                line: None,
                snippet: None,
            });
            continue;
        }
        if content && !is_dir {
            if let Some((line, snippet)) = find_in_file(path, &q) {
                hits.push(SearchHit {
                    rel_path: rel,
                    name,
                    is_dir,
                    line: Some(line),
                    snippet: Some(snippet),
                });
            }
        }
    }
    Ok(hits)
}

fn find_in_file(path: &Path, q: &str) -> Option<(u32, String)> {
    let meta = fs::metadata(path).ok()?;
    if meta.len() > MAX_CONTENT_FILE {
        return None;
    }
    let reader = BufReader::new(fs::File::open(path).ok()?);
    for (i, line) in reader.lines().enumerate() {
        let line = line.ok()?; // non-UTF-8 → treat as binary, stop
        if line.contains('\0') {
            return None;
        }
        if line.to_lowercase().contains(q) {
            let snippet: String = line.trim().chars().take(160).collect();
            return Some((i as u32 + 1, snippet));
        }
    }
    None
}
