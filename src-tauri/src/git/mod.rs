//! Read-only view of a project's Git repository through the `git` CLI.
//! Nothing here writes to the repository: no commit, fetch, reset or checkout.
//! `GIT_OPTIONAL_LOCKS=0` keeps even `git status` from refreshing the index.

use std::path::Path;
use std::process::{Command, Stdio};

use serde::Serialize;
use tauri::State;

use crate::error::{AppError, AppResult};
use crate::filesystem::commands::project_root;
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub path: String,
    /// added | modified | deleted | renamed | untracked | conflict
    pub kind: String,
    pub staged: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Commit {
    pub hash: String,
    pub short: String,
    pub author: String,
    pub date: String,
    pub subject: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitInfo {
    /// False when git is missing or the folder is not a repository.
    pub is_repo: bool,
    pub git_found: bool,
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub changes: Vec<Change>,
    pub commits: Vec<Commit>,
    /// Remote URL with any embedded credentials removed.
    pub remote: Option<String>,
}

fn git(root: &Path, args: &[&str]) -> Option<std::process::Output> {
    let mut cmd = Command::new("git");
    cmd.args(args)
        .current_dir(root)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.output().ok()
}

fn kind_of(c: char) -> &'static str {
    match c {
        'A' => "added",
        'D' => "deleted",
        'R' | 'C' => "renamed",
        _ => "modified",
    }
}

/// Parses `git status --porcelain=v2 --branch`.
pub fn parse_status(text: &str, info: &mut GitInfo) {
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("# branch.head ") {
            info.branch = (v != "(detached)").then(|| v.to_string());
        } else if let Some(v) = line.strip_prefix("# branch.upstream ") {
            info.upstream = Some(v.to_string());
        } else if let Some(v) = line.strip_prefix("# branch.ab ") {
            let mut it = v.split_whitespace();
            info.ahead = it
                .next()
                .and_then(|a| a.trim_start_matches('+').parse().ok())
                .unwrap_or(0);
            info.behind = it
                .next()
                .and_then(|b| b.trim_start_matches('-').parse().ok())
                .unwrap_or(0);
        } else if let Some(path) = line.strip_prefix("? ") {
            info.changes.push(Change {
                path: path.to_string(),
                kind: "untracked".into(),
                staged: false,
            });
        } else if line.starts_with("u ") {
            if let Some(path) = line.splitn(11, ' ').nth(10) {
                info.changes.push(Change {
                    path: path.to_string(),
                    kind: "conflict".into(),
                    staged: false,
                });
            }
        } else if line.starts_with("1 ") || line.starts_with("2 ") {
            let ordinary = line.starts_with("1 ");
            let fields = if ordinary { 9 } else { 10 };
            let mut parts = line.splitn(fields, ' ');
            let xy: Vec<char> = parts.nth(1).unwrap_or("..").chars().collect();
            let Some(rest) = parts.nth(fields - 3) else {
                continue;
            };
            // Renames carry "new\told".
            let path = rest.split('\t').next().unwrap_or(rest).to_string();
            let (x, y) = (
                xy.first().copied().unwrap_or('.'),
                xy.get(1).copied().unwrap_or('.'),
            );
            let staged = x != '.';
            let code = if staged { x } else { y };
            info.changes.push(Change {
                path,
                kind: kind_of(code).into(),
                staged,
            });
        }
    }
}

const SEP: char = '\u{1f}';

pub fn parse_log(text: &str) -> Vec<Commit> {
    text.lines()
        .filter_map(|l| {
            let mut p = l.split(SEP);
            Some(Commit {
                hash: p.next()?.to_string(),
                short: p.next()?.to_string(),
                author: p.next()?.to_string(),
                date: p.next()?.to_string(),
                subject: p.next().unwrap_or("").to_string(),
            })
        })
        .collect()
}

/// Removes `user:token@` from https remotes so credentials never reach the UI.
pub fn sanitize_remote(url: &str) -> String {
    if let Some((scheme, rest)) = url.split_once("://") {
        if let Some((_, host)) = rest.split_once('@') {
            return format!("{scheme}://{host}");
        }
    }
    url.to_string()
}

pub fn read(root: &Path) -> GitInfo {
    let mut info = GitInfo::default();
    let Some(probe) = git(root, &["rev-parse", "--is-inside-work-tree"]) else {
        return info;
    };
    info.git_found = true;
    if !probe.status.success() || String::from_utf8_lossy(&probe.stdout).trim() != "true" {
        return info;
    }
    info.is_repo = true;
    if let Some(o) = git(
        root,
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            "--untracked-files=normal",
        ],
    ) {
        parse_status(&String::from_utf8_lossy(&o.stdout), &mut info);
        info.changes.truncate(500);
    }
    let format = format!("--pretty=format:%H{SEP}%h{SEP}%an{SEP}%aI{SEP}%s");
    if let Some(o) = git(root, &["log", "-n", "30", &format]) {
        if o.status.success() {
            info.commits = parse_log(&String::from_utf8_lossy(&o.stdout));
        }
    }
    if let Some(o) = git(root, &["remote", "get-url", "origin"]) {
        let url = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if o.status.success() && !url.is_empty() {
            info.remote = Some(sanitize_remote(&url));
        }
    }
    info
}

#[tauri::command]
pub async fn git_info(state: State<'_, AppState>, project_id: String) -> AppResult<GitInfo> {
    let root = project_root(&state, &project_id)?;
    tauri::async_runtime::spawn_blocking(move || read(&root))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_branch_and_changes() {
        let text = "# branch.oid abc\n# branch.head main\n# branch.upstream origin/main\n# branch.ab +2 -1\n\
1 .M N... 100644 100644 100644 aaa bbb src/app.ts\n\
1 A. N... 000000 100644 100644 000 ccc new file.ts\n\
2 R. N... 100644 100644 100644 ddd eee R100 b.ts\ta.ts\n\
? notes.md\n";
        let mut info = GitInfo::default();
        parse_status(text, &mut info);
        assert_eq!(info.branch.as_deref(), Some("main"));
        assert_eq!(info.upstream.as_deref(), Some("origin/main"));
        assert_eq!((info.ahead, info.behind), (2, 1));
        assert_eq!(
            info.changes,
            vec![
                Change {
                    path: "src/app.ts".into(),
                    kind: "modified".into(),
                    staged: false
                },
                Change {
                    path: "new file.ts".into(),
                    kind: "added".into(),
                    staged: true
                },
                Change {
                    path: "b.ts".into(),
                    kind: "renamed".into(),
                    staged: true
                },
                Change {
                    path: "notes.md".into(),
                    kind: "untracked".into(),
                    staged: false
                },
            ]
        );
    }

    #[test]
    fn detached_head_has_no_branch() {
        let mut info = GitInfo::default();
        parse_status("# branch.head (detached)\n", &mut info);
        assert_eq!(info.branch, None);
    }

    #[test]
    fn parses_log_lines() {
        let line = format!("abcdef{SEP}abc{SEP}Ada{SEP}2026-12-01T10:00:00+01:00{SEP}feat: x");
        let c = parse_log(&line);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].subject, "feat: x");
        assert_eq!(c[0].author, "Ada");
    }

    #[test]
    fn strips_credentials_from_remote() {
        assert_eq!(
            sanitize_remote("https://user:ghp_secret@github.com/a/b.git"),
            "https://github.com/a/b.git"
        );
        assert_eq!(
            sanitize_remote("git@github.com:a/b.git"),
            "git@github.com:a/b.git"
        );
    }

    #[test]
    fn non_repo_folder_reports_not_a_repo() {
        let dir = tempfile::tempdir().unwrap();
        let info = read(dir.path());
        assert!(!info.is_repo);
    }

    #[test]
    fn reads_a_real_repository_without_writing() {
        let dir = tempfile::tempdir().unwrap();
        let ok = |args: &[&str]| {
            git(dir.path(), args)
                .map(|o| o.status.success())
                .unwrap_or(false)
        };
        if !ok(&["init", "-q", "-b", "main"]) {
            return; // git not installed on this machine
        }
        ok(&["config", "user.email", "t@example.com"]);
        ok(&["config", "user.name", "T"]);
        std::fs::write(dir.path().join("a.txt"), "1").unwrap();
        ok(&["add", "a.txt"]);
        ok(&["commit", "-q", "-m", "first"]);
        std::fs::write(dir.path().join("a.txt"), "2").unwrap();
        let info = read(dir.path());
        assert!(info.is_repo);
        assert_eq!(info.branch.as_deref(), Some("main"));
        assert_eq!(info.commits.len(), 1);
        assert_eq!(info.commits[0].subject, "first");
        assert_eq!(info.changes[0].path, "a.txt");
        assert_eq!(info.changes[0].kind, "modified");
    }
}
