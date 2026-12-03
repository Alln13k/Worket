//! Shared application state managed by Tauri.

use std::path::PathBuf;

use crate::assistant::commands::AssistantState;
use crate::database::Db;
use crate::runner::profiles::Profiles;
use crate::runner::Runner;
use crate::services::commands::ServicesState;
use crate::workspace::watcher::WatcherRegistry;

pub struct AppState {
    pub db: Db,
    pub data_dir: PathBuf,
    pub watchers: WatcherRegistry,
    pub assistant: AssistantState,
    pub runner: Runner,
    pub profiles: Profiles,
    pub services: ServicesState,
}

impl AppState {
    pub fn backups_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }
}
