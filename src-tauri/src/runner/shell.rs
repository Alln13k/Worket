//! Builds the OS command for a command line typed or detected for a project.
//! Windows: `cmd /D /S /C "<line>"` without a console window; elsewhere `sh -c`
//! in its own process group, so the whole tree can be stopped together.

use std::path::Path;
use std::process::{Command, Stdio};

pub fn command(line: &str, cwd: &Path) -> Command {
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        let mut c = Command::new("cmd");
        // /S keeps the line exactly as written between the outer quotes.
        c.raw_arg(format!("/D /S /C \"{line}\""));
        c.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        use std::os::unix::process::CommandExt;
        let mut c = Command::new("sh");
        c.arg("-c").arg(line);
        c.process_group(0);
        c
    };
    cmd.current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}

/// Runs a short read-only probe (`node --version`) and returns its first line.
pub fn probe(program: &str, cwd: &Path) -> Option<String> {
    const ALLOWED: &[&str] = &[
        "node", "bun", "deno", "cargo", "rustc", "python", "go", "php", "java", "dotnet",
        "flutter", "dart", "docker", "git", "npm", "pnpm", "yarn", "uv", "poetry", "pipenv",
        "composer", "mvn", "gradle",
    ];
    if !ALLOWED.contains(&program) {
        return None;
    }
    let flag = if program == "java" {
        "-version"
    } else {
        "--version"
    };
    let out = command(&format!("{program} {flag}"), cwd).output().ok()?;
    if !out.status.success() {
        return None;
    }
    // java prints its version on stderr.
    let text = if out.stdout.is_empty() {
        String::from_utf8_lossy(&out.stderr).into_owned()
    } else {
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(|l| l.chars().take(120).collect())
}
