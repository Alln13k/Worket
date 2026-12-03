//! Runs project commands as real child processes: output streamed live,
//! process trees stopped together, nothing left behind when Worket exits.

pub mod commands;
pub mod process;
pub mod profiles;
pub mod shell;
pub mod store;

use std::net::TcpListener;

use serde::Serialize;

pub use process::{destructive_reason, ProcessRun, RunSpec, Runner};

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PortInfo {
    pub port: u16,
    pub in_use: bool,
    /// PID and program holding it, when the system tells us (Windows).
    pub pid: Option<u32>,
    pub process_name: Option<String>,
}

/// Whether a local port is taken. Never touches the owner.
pub fn port_info(port: u16) -> PortInfo {
    let free = TcpListener::bind(("127.0.0.1", port)).is_ok()
        && TcpListener::bind(("0.0.0.0", port)).is_ok();
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut info = PortInfo {
        port,
        in_use: !free,
        pid: None,
        process_name: None,
    };
    #[cfg(windows)]
    if info.in_use {
        if let Some(pid) = windows_port_owner(port) {
            info.pid = Some(pid);
            info.process_name = windows_process_name(pid);
        }
    }
    info
}

#[cfg(windows)]
fn hidden(program: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(program);
    c.creation_flags(0x0800_0000);
    c
}

#[cfg(windows)]
fn windows_port_owner(port: u16) -> Option<u32> {
    let out = hidden("netstat")
        .args(["-ano", "-p", "TCP"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    parse_netstat(&text, port)
}

/// Finds the PID listening on `port` in `netstat -ano` output.
pub fn parse_netstat(text: &str, port: u16) -> Option<u32> {
    let suffix = format!(":{port}");
    text.lines().find_map(|l| {
        let cols: Vec<&str> = l.split_whitespace().collect();
        if cols.len() >= 5
            && cols[0].eq_ignore_ascii_case("TCP")
            && cols[1].ends_with(&suffix)
            && cols[3].eq_ignore_ascii_case("LISTENING")
        {
            cols[4].parse().ok()
        } else {
            None
        }
    })
}

#[cfg(windows)]
fn windows_process_name(pid: u32) -> Option<String> {
    let out = hidden("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .next()
        .and_then(|l| l.split(',').next())
        .map(|s| s.trim_matches('"').to_string())
        .filter(|s| !s.is_empty() && !s.starts_with("INFO"))
}

#[cfg(test)]
mod tests;
