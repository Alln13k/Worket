//! Shared application state managed by Tauri.

use std::path::PathBuf;

use crate::database::Db;
use crate::workspace::watcher::WatcherRegistry;

pub struct AppState {
    pub db: Db,
    pub data_dir: PathBuf,
    pub watchers: WatcherRegistry,
}

impl AppState {
    pub fn backups_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }
}
