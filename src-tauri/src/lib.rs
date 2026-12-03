//! Worket — local-first project workspace.
//!
//! Each domain module owns its data access and exposes `#[tauri::command]`s in
//! its `commands` submodule. All state lives in SQLite under the app data dir.

pub mod activity;
pub mod applications;
pub mod assistant;
pub mod database;
pub mod devenv;
pub mod error;
pub mod filesystem;
pub mod git;
pub mod graph;
pub mod ideas;
pub mod notes;
pub mod project_dna;
pub mod projects;
pub mod runner;
pub mod search;
pub mod services;
pub mod sessions;
pub mod settings;
pub mod snippets;
pub mod state;
pub mod stats;
pub mod system;
pub mod tasks;
#[cfg(test)]
mod test_support;
pub mod workspace;

use tauri::{Manager, RunEvent};

use crate::database::{backup, Db};
use crate::state::AppState;
use crate::workspace::watcher::WatcherRegistry;

fn init_state(app: &tauri::App) -> Result<AppState, Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&data_dir)?;
    let db = Db::open(&data_dir.join("worket.db"))?;
    let closed = db.with(sessions::close_dangling)?;
    if closed > 0 {
        log::info!("closed {closed} session(s) left open by an unexpected exit");
    }
    // First launch: look for installed editors.
    let has_apps = db.with(|c| Ok(!applications::list(c)?.is_empty()))?;
    if !has_apps {
        let found = applications::detect::detect_all();
        db.with(|c| applications::detect::sync(c, &found))?;
    }
    let stale = db.with(runner::store::close_stale)?;
    if stale > 0 {
        log::info!("{stale} run(s) left running by the previous launch marked stopped");
    }
    let state = AppState {
        db,
        data_dir,
        watchers: WatcherRegistry::default(),
        assistant: assistant::commands::AssistantState::new(),
        runner: runner::Runner::new(std::sync::Arc::new(runner::commands::AppSink(
            app.handle().clone(),
        ))),
        profiles: runner::profiles::Profiles::default(),
        services: services::commands::ServicesState::new(),
    };
    daily_backup(&state);
    Ok(state)
}

/// One automatic backup per day, rotated according to settings.
fn daily_backup(state: &AppState) {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let result = (|| -> error::AppResult<()> {
        let last = state.db.with(|c| settings::get_internal(c, "lastBackup"))?;
        if last.as_deref() == Some(today.as_str()) {
            return Ok(());
        }
        let keep = state.db.with(settings::get_all)?.backup_keep as usize;
        backup::create(&state.db, &state.backups_dir())?;
        backup::rotate(&state.backups_dir(), keep)?;
        state
            .db
            .with(|c| settings::set_internal(c, "lastBackup", &today))
    })();
    if let Err(e) = result {
        log::warn!("daily backup failed: {e}");
    }
}

pub fn run() {
    // reqwest is built without a bundled crypto provider: use ring for TLS.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut builder = tauri::Builder::default();

    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }));
    }

    builder
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .max_file_size(2_000_000)
                .build(),
        )
        .plugin(tauri_plugin_window_state::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let state = init_state(app)?;
            // Mac-style traffic lights replace the native title bar unless the user prefers Windows controls.
            let native_title_bar = state
                .db
                .with(settings::get_all)
                .map(|s| s.window_controls == "windows")
                .unwrap_or(false);
            app.manage(state);
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_decorations(native_title_bar);
                system::apply_material(&window);
                window.show()?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            projects::commands::project_list,
            projects::commands::project_get,
            projects::commands::project_create,
            projects::commands::project_update,
            projects::commands::project_relink,
            projects::commands::project_duplicate,
            projects::commands::project_archive,
            projects::commands::project_restore,
            projects::commands::project_delete,
            projects::commands::project_set_pinned,
            projects::commands::project_set_status,
            projects::commands::project_categories,
            projects::commands::project_set_priority,
            projects::commands::project_set_deadline,
            projects::commands::project_set_favorite,
            tasks::commands::task_list,
            tasks::commands::task_get,
            tasks::commands::task_create,
            tasks::commands::task_update,
            tasks::commands::task_set_status,
            tasks::commands::task_move,
            tasks::commands::task_delete,
            tasks::commands::task_timer_start,
            tasks::commands::task_timer_stop,
            tasks::commands::task_counts,
            ideas::commands::idea_list,
            ideas::commands::idea_get,
            ideas::commands::idea_create,
            ideas::commands::idea_update,
            ideas::commands::idea_set_status,
            ideas::commands::idea_set_pinned,
            ideas::commands::idea_delete,
            ideas::commands::idea_to_project,
            ideas::commands::idea_to_task,
            stats::commands::stats_week,
            devenv::commands::devenv_detect,
            devenv::commands::devenv_set_override,
            devenv::commands::devenv_runtimes,
            devenv::commands::devenv_latest_versions,
            runner::commands::runner_start,
            runner::commands::runner_stop,
            runner::commands::runner_active,
            runner::commands::runner_history,
            runner::commands::runner_output,
            runner::commands::runner_port,
            runner::commands::runner_inspect,
            runner::commands::profile_list,
            runner::commands::profile_save,
            runner::commands::profile_delete,
            runner::commands::profile_start,
            runner::commands::profile_stop,
            runner::commands::profile_active,
            git::git_info,
            graph::graph_data,
            graph::graph_link_add,
            graph::graph_link_delete,
            snippets::snippet_list,
            snippets::snippet_save,
            snippets::snippet_delete,
            snippets::snippet_used,
            services::commands::service_list,
            services::commands::service_connect,
            services::commands::service_disconnect,
            services::commands::service_targets,
            services::commands::service_links,
            services::commands::service_link,
            services::commands::service_unlink,
            services::commands::service_deployments,
            projects::commands::objective_list,
            projects::commands::objective_add,
            projects::commands::objective_toggle,
            projects::commands::objective_rename,
            projects::commands::objective_remove,
            filesystem::commands::fs_list,
            filesystem::commands::fs_create_file,
            filesystem::commands::fs_create_dir,
            filesystem::commands::fs_rename,
            filesystem::commands::fs_move,
            filesystem::commands::fs_copy,
            filesystem::commands::fs_delete,
            filesystem::commands::fs_preview,
            filesystem::commands::fs_write_text,
            filesystem::commands::fs_search,
            filesystem::commands::fs_mark_opened,
            assistant::commands::assistant_providers,
            assistant::commands::assistant_key_set,
            assistant::commands::assistant_key_delete,
            assistant::commands::assistant_models,
            assistant::commands::assistant_test,
            assistant::commands::assistant_conversations,
            assistant::commands::assistant_conversation,
            assistant::commands::assistant_new,
            assistant::commands::assistant_delete,
            assistant::commands::assistant_send,
            assistant::commands::assistant_resolve,
            assistant::commands::assistant_cancel,
            applications::commands::apps_list,
            applications::commands::apps_detect,
            applications::commands::apps_save,
            applications::commands::apps_set_enabled,
            applications::commands::apps_remove,
            applications::commands::open_in_app,
            applications::commands::open_with_default,
            applications::commands::reveal_in_explorer,
            applications::commands::open_resource,
            sessions::commands::session_start,
            sessions::commands::session_heartbeat,
            sessions::commands::session_end,
            sessions::commands::session_active,
            sessions::commands::session_list,
            sessions::commands::session_files,
            sessions::commands::sessions_recent,
            sessions::commands::resume_summary,
            sessions::commands::checkpoint_create,
            sessions::commands::checkpoint_list,
            sessions::commands::checkpoint_delete,
            activity::commands::activity_list,
            workspace::commands::workspace_watch,
            workspace::commands::workspace_unwatch,
            workspace::commands::recent_files_list,
            notes::commands::note_list,
            notes::commands::note_create,
            notes::commands::note_update,
            notes::commands::note_set_pinned,
            notes::commands::note_attach,
            notes::commands::note_delete,
            notes::commands::resource_list,
            notes::commands::resource_add,
            notes::commands::resource_remove,
            project_dna::commands::dna_get,
            project_dna::commands::dna_save,
            search::commands::global_search,
            settings::commands::settings_get,
            settings::commands::settings_set,
            settings::commands::backup_create,
            settings::commands::backup_list,
            settings::commands::backup_restore,
            settings::commands::data_dir_path,
            system::window_material,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Worket")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                // Sessions the UI could not end (forced exit) are closed at
                // their last recorded activity.
                if let Some(state) = app.try_state::<AppState>() {
                    // Never leave a started process behind.
                    let n = state.runner.stop_all();
                    if n > 0 {
                        log::info!("stopped {n} running process(es) on exit");
                    }
                    let _ = state.db.with(sessions::close_dangling);
                }
            }
        });
}
