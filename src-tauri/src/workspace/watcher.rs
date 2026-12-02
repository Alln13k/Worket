//! Filesystem watcher per open project. Events are debounced, filtered and
//! written to the activity log; the frontend is notified to refresh its tree.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use notify::event::ModifyKind;
use notify::{EventKind, RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{new_debouncer, DebounceEventResult, Debouncer, RecommendedCache};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::activity;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

type ProjectDebouncer = Debouncer<RecommendedWatcher, RecommendedCache>;

#[derive(Default)]
pub struct WatcherRegistry {
    inner: Mutex<HashMap<String, ProjectDebouncer>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FsChanged {
    project_id: String,
    paths: Vec<String>,
}

/// Maps a raw notify event to a timeline kind, or `None` if it is not worth showing.
pub fn classify(kind: &EventKind) -> Option<&'static str> {
    match kind {
        EventKind::Create(_) => Some("file_created"),
        EventKind::Modify(ModifyKind::Name(_)) => Some("file_renamed"),
        EventKind::Modify(ModifyKind::Data(_)) | EventKind::Modify(ModifyKind::Any) => {
            Some("file_modified")
        }
        EventKind::Remove(_) => Some("file_deleted"),
        _ => None,
    }
}

fn rel(root: &Path, p: &Path) -> Option<String> {
    p.strip_prefix(root)
        .ok()
        .map(|r| r.to_string_lossy().replace('\\', "/"))
        .filter(|r| !r.is_empty())
}

impl WatcherRegistry {
    pub fn watch(
        &self,
        app: &AppHandle,
        project_id: &str,
        root: PathBuf,
        ignore: Vec<String>,
    ) -> AppResult<()> {
        let mut map = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("watchers".into()))?;
        if map.contains_key(project_id) {
            return Ok(());
        }
        let app_handle = app.clone();
        let pid = project_id.to_string();
        let root_clone = root.clone();
        let mut debouncer = new_debouncer(
            Duration::from_millis(1200),
            None,
            move |res: DebounceEventResult| {
                let Ok(events) = res else { return };
                let state = app_handle.state::<AppState>();
                let mut changed = vec![];
                for ev in events {
                    let Some(kind) = classify(&ev.event.kind) else {
                        continue;
                    };
                    let paths: Vec<String> = ev
                        .event
                        .paths
                        .iter()
                        .filter_map(|p| rel(&root_clone, p))
                        .filter(|r| !activity::is_noise(r, &ignore))
                        .collect();
                    if paths.is_empty() {
                        continue;
                    }
                    // Directories modified because a child changed are not interesting.
                    if kind == "file_modified" && ev.event.paths.iter().all(|p| p.is_dir()) {
                        changed.extend(paths);
                        continue;
                    }
                    let _ = state.db.with(|c| {
                        if kind == "file_renamed" && paths.len() == 2 {
                            activity::record(c, &pid, kind, Some(&paths[1]), Some(&paths[0]))?;
                            crate::workspace::recent::rename_path(c, &pid, &paths[0], &paths[1])
                        } else {
                            activity::record_fs(c, &pid, kind, &paths[0])
                        }
                    });
                    changed.extend(paths);
                }
                if !changed.is_empty() {
                    changed.sort();
                    changed.dedup();
                    let _ = app_handle.emit(
                        "fs-changed",
                        FsChanged {
                            project_id: pid.clone(),
                            paths: changed,
                        },
                    );
                }
            },
        )
        .map_err(|e| AppError::Internal(format!("surveillance impossible : {e}")))?;
        debouncer
            .watch(&root, RecursiveMode::Recursive)
            .map_err(|e| AppError::Internal(format!("surveillance impossible : {e}")))?;
        map.insert(project_id.to_string(), debouncer);
        Ok(())
    }

    pub fn unwatch(&self, project_id: &str) {
        if let Ok(mut map) = self.inner.lock() {
            if let Some(d) = map.remove(project_id) {
                d.stop_nonblocking();
            }
        }
    }
}
