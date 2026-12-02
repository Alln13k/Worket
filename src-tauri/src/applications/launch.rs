use std::path::Path;
use std::process::{Command, Stdio};

use super::AppEntry;
use crate::error::{AppError, AppResult};

/// Replaces `{path}` in each argument; if no argument contains it, the path is appended.
pub fn build_args(template: &[String], target: &Path) -> Vec<String> {
    let path = target.to_string_lossy();
    let mut used = false;
    let mut out: Vec<String> = template
        .iter()
        .map(|a| {
            if a.contains("{path}") {
                used = true;
                a.replace("{path}", &path)
            } else {
                a.clone()
            }
        })
        .collect();
    if !used {
        out.push(path.into_owned());
    }
    out
}

/// Starts the application detached from WORKET, without a shell.
pub fn launch(app: &AppEntry, target: &Path) -> AppResult<()> {
    let exe = Path::new(&app.exe_path);
    if !exe.is_file() {
        return Err(AppError::AppNotFound(app.name.clone()));
    }
    let mut cmd = Command::new(exe);
    cmd.args(build_args(&app.args, target))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if target.is_dir() {
        cmd.current_dir(target);
    } else if let Some(parent) = target.parent() {
        cmd.current_dir(parent);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    cmd.spawn()
        .map_err(|e| AppError::Internal(format!("Impossible de lancer {} : {e}", app.name)))?;
    Ok(())
}
