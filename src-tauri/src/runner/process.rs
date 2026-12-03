//! Live child processes started by Worket. The runner never touches a process
//! it did not start: every stop goes through a run id it handed out.

use std::collections::{HashMap, VecDeque};
use std::io::{BufReader, Read};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::shell;
use crate::database::{new_id, now};
use crate::error::{AppError, AppResult};

/// Lines kept in memory per run, and saved when it ends.
const LOG_LINES: usize = 3000;
const TAIL_LINES: usize = 400;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub err: bool,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProcessRun {
    pub id: String,
    pub project_id: String,
    pub profile_id: Option<String>,
    pub name: String,
    pub command: String,
    /// Folder relative to the project root ("" for the root).
    pub cwd: String,
    /// dev, build, test, lint, preview, install, other
    pub kind: String,
    pub pid: Option<u32>,
    /// running, exited, failed, stopped
    pub status: String,
    pub exit_code: Option<i32>,
    pub port: Option<u16>,
    pub output_dir: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub restarts: u32,
}

#[derive(Debug, Clone)]
pub struct RunSpec {
    pub project_id: String,
    pub profile_id: Option<String>,
    pub name: String,
    pub command: String,
    pub cwd: PathBuf,
    pub cwd_rel: String,
    pub kind: String,
    pub output_dir: Option<String>,
    pub restart_on_failure: bool,
}

/// Where the runner reports: the app persists and emits events, tests record.
pub trait Sink: Send + Sync + 'static {
    fn output(&self, run_id: &str, lines: Vec<Line>);
    /// Called on start, when a port is found, and at the end (with the log tail).
    fn update(&self, run: &ProcessRun, log_tail: Option<String>);
}

struct Live {
    run: ProcessRun,
    key: String,
    log: Arc<Mutex<VecDeque<Line>>>,
    stopping: Arc<AtomicBool>,
    #[cfg(windows)]
    job: isize,
}

#[derive(Clone)]
pub struct Runner {
    live: Arc<Mutex<HashMap<String, Live>>>,
    /// Recently finished runs, so profiles can read a step's outcome.
    done: Arc<Mutex<VecDeque<ProcessRun>>>,
    sink: Arc<dyn Sink>,
}

fn key_of(spec: &RunSpec) -> String {
    format!(
        "{}\u{1f}{}\u{1f}{}",
        spec.project_id,
        spec.cwd.to_string_lossy(),
        spec.command.trim()
    )
}

/// Removes ANSI escape sequences (colours, cursor moves).
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            match chars.peek() {
                Some('[') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    // OSC: until BEL or ESC \
                    chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\u{7}' {
                            break;
                        }
                        if c == '\u{1b}' {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {
                    chars.next();
                }
            }
        } else if ch != '\r' {
            out.push(ch);
        }
    }
    out
}

/// A local URL or "port 1234" in a dev server's output.
pub fn detect_port(line: &str) -> Option<u16> {
    let lower = line.to_ascii_lowercase();
    for marker in ["localhost:", "127.0.0.1:", "0.0.0.0:", "[::]:", "[::1]:"] {
        if let Some(i) = lower.find(marker) {
            let digits: String = lower[i + marker.len()..]
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(p) = digits.parse::<u16>() {
                if p >= 80 {
                    return Some(p);
                }
            }
        }
    }
    for marker in ["listening on port ", "running on port ", "on port "] {
        if let Some(i) = lower.find(marker) {
            let digits: String = lower[i + marker.len()..]
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(p) = digits.parse::<u16>() {
                if p >= 80 {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn reader<R: Read + Send + 'static>(src: R, err: bool, tx: mpsc::Sender<Line>) {
    thread::spawn(move || {
        let mut r = BufReader::new(src);
        let mut buf = Vec::with_capacity(4096);
        let mut chunk = [0u8; 4096];
        loop {
            let n = match r.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            buf.extend_from_slice(&chunk[..n]);
            // Split on \n; a lone \r (progress bars) also ends a line.
            while let Some(pos) = buf.iter().position(|b| *b == b'\n' || *b == b'\r') {
                let line: Vec<u8> = buf.drain(..=pos).collect();
                let text = strip_ansi(String::from_utf8_lossy(&line[..line.len() - 1]).as_ref());
                if text.trim().is_empty() && line[line.len() - 1] == b'\r' {
                    continue;
                }
                if tx.send(Line { err, text }).is_err() {
                    return;
                }
            }
            if buf.len() > 64 * 1024 {
                let text = strip_ansi(String::from_utf8_lossy(&buf).as_ref());
                buf.clear();
                let _ = tx.send(Line { err, text });
            }
        }
        if !buf.is_empty() {
            let text = strip_ansi(String::from_utf8_lossy(&buf).as_ref());
            let _ = tx.send(Line { err, text });
        }
    });
}

#[cfg(windows)]
mod job {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    /// A job that kills every process in it when its handle closes, so no
    /// child survives its run, even if Worket crashes.
    pub fn attach(child: &std::process::Child) -> isize {
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return 0;
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE);
            job as isize
        }
    }

    pub fn terminate(job: isize) {
        if job != 0 {
            unsafe {
                TerminateJobObject(job as HANDLE, 1);
            }
        }
    }

    pub fn close(job: isize) {
        if job != 0 {
            unsafe {
                CloseHandle(job as HANDLE);
            }
        }
    }
}

/// Asks the process tree to stop; `force` kills it. False when the polite
/// request could not be delivered (Windows console programs without a window).
fn signal_tree(pid: u32, force: bool) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("taskkill");
        c.args(["/PID", &pid.to_string(), "/T"]);
        if force {
            c.arg("/F");
        }
        c.creation_flags(0x0800_0000)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        c.status().map(|s| s.success()).unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        // The run is its own process group (pgid == pid).
        let sig = if force { "-KILL" } else { "-TERM" };
        std::process::Command::new("kill")
            .args([sig, "--", &format!("-{pid}")])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

impl Runner {
    pub fn new(sink: Arc<dyn Sink>) -> Self {
        Runner {
            live: Arc::new(Mutex::new(HashMap::new())),
            done: Arc::new(Mutex::new(VecDeque::new())),
            sink,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Live>> {
        self.live.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn active(&self) -> Vec<ProcessRun> {
        let mut v: Vec<ProcessRun> = self.lock().values().map(|l| l.run.clone()).collect();
        v.sort_by(|a, b| a.started_at.cmp(&b.started_at));
        v
    }

    /// A live run, or one that finished recently.
    pub fn get(&self, id: &str) -> Option<ProcessRun> {
        if let Some(r) = self.lock().get(id).map(|l| l.run.clone()) {
            return Some(r);
        }
        let done = self.done.lock().unwrap_or_else(|p| p.into_inner());
        done.iter().rev().find(|r| r.id == id).cloned()
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.lock().contains_key(id)
    }

    pub fn output(&self, id: &str) -> Option<Vec<Line>> {
        let log = self.lock().get(id).map(|l| l.log.clone())?;
        let v = log.lock().unwrap_or_else(|p| p.into_inner());
        Some(v.iter().cloned().collect())
    }

    /// Starts a command. The same command in the same folder cannot run twice.
    pub fn start(&self, spec: RunSpec) -> AppResult<ProcessRun> {
        let key = key_of(&spec);
        if let Some(l) = self.lock().values().find(|l| l.key == key) {
            return Err(AppError::Conflict(format!(
                "« {} » est déjà en cours d'exécution",
                l.run.name
            )));
        }
        if !spec.cwd.is_dir() {
            return Err(AppError::NotFound("Dossier de la commande".into()));
        }
        let run = ProcessRun {
            id: new_id(),
            project_id: spec.project_id.clone(),
            profile_id: spec.profile_id.clone(),
            name: spec.name.clone(),
            command: spec.command.trim().to_string(),
            cwd: spec.cwd_rel.clone(),
            kind: spec.kind.clone(),
            pid: None,
            status: "running".into(),
            exit_code: None,
            port: None,
            output_dir: spec.output_dir.clone(),
            started_at: now(),
            ended_at: None,
            restarts: 0,
        };
        self.launch(spec, run, key)
    }

    fn launch(&self, spec: RunSpec, mut run: ProcessRun, key: String) -> AppResult<ProcessRun> {
        let mut cmd = shell::command(&run.command, &spec.cwd);
        // Ask tools for plain output; colours are stripped anyway.
        cmd.env("FORCE_COLOR", "0")
            .env("NO_COLOR", "1")
            .env("CI_WORKET", "1");
        let mut child = cmd.spawn().map_err(|e| {
            AppError::Internal(format!("Impossible de lancer « {} » : {e}", run.command))
        })?;
        #[cfg(windows)]
        let job = job::attach(&child);
        run.pid = Some(child.id());
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let log = Arc::new(Mutex::new(VecDeque::with_capacity(256)));
        let stopping = Arc::new(AtomicBool::new(false));
        self.lock().insert(
            run.id.clone(),
            Live {
                run: run.clone(),
                key: key.clone(),
                log: log.clone(),
                stopping: stopping.clone(),
                #[cfg(windows)]
                job,
            },
        );
        self.sink.update(&run, None);

        let (tx, rx) = mpsc::channel::<Line>();
        if let Some(o) = stdout {
            reader(o, false, tx.clone());
        }
        if let Some(e) = stderr {
            reader(e, true, tx.clone());
        }
        drop(tx);

        // Emitter: batches lines every 100 ms, keeps the ring buffer, finds the port.
        let emitter = {
            let this = self.clone();
            let id = run.id.clone();
            let log = log.clone();
            thread::spawn(move || {
                let mut batch: Vec<Line> = vec![];
                let mut last = Instant::now();
                let mut port_found = false;
                loop {
                    let msg = rx.recv_timeout(Duration::from_millis(100));
                    let done = matches!(msg, Err(mpsc::RecvTimeoutError::Disconnected));
                    if let Ok(line) = msg {
                        if !port_found {
                            if let Some(p) = detect_port(&line.text) {
                                port_found = true;
                                this.set_port(&id, p);
                            }
                        }
                        {
                            let mut l = log.lock().unwrap_or_else(|p| p.into_inner());
                            if l.len() >= LOG_LINES {
                                l.pop_front();
                            }
                            l.push_back(line.clone());
                        }
                        batch.push(line);
                    }
                    if !batch.is_empty()
                        && (done
                            || batch.len() >= 400
                            || last.elapsed() >= Duration::from_millis(100))
                    {
                        this.sink.output(&id, std::mem::take(&mut batch));
                        last = Instant::now();
                    }
                    if done {
                        break;
                    }
                }
            })
        };

        // Waiter: exit code, cleanup of the tree, restart policy.
        {
            let this = self.clone();
            let id = run.id.clone();
            let run = run.clone();
            thread::spawn(move || {
                let status = child.wait();
                #[cfg(not(windows))]
                let pid = run.pid.unwrap_or(0);
                // Whatever the main process left behind goes with it.
                #[cfg(windows)]
                {
                    let job = this.lock().get(&id).map(|l| l.job).unwrap_or(0);
                    job::terminate(job);
                    job::close(job);
                }
                #[cfg(not(windows))]
                let _ = signal_tree(pid, true);
                let _ = emitter.join();
                let stopped = stopping.load(Ordering::SeqCst);
                let code = status.ok().and_then(|s| s.code());
                let mut finished = this
                    .lock()
                    .remove(&id)
                    .map(|l| l.run)
                    .unwrap_or_else(|| run.clone());
                finished.exit_code = code;
                finished.ended_at = Some(now());
                finished.status = if stopped {
                    "stopped"
                } else if code == Some(0) {
                    "exited"
                } else {
                    "failed"
                }
                .into();
                let tail: String = {
                    let l = log.lock().unwrap_or_else(|p| p.into_inner());
                    let skip = l.len().saturating_sub(TAIL_LINES);
                    l.iter()
                        .skip(skip)
                        .map(|x| x.text.as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                {
                    let mut done = this.done.lock().unwrap_or_else(|p| p.into_inner());
                    if done.len() >= 100 {
                        done.pop_front();
                    }
                    done.push_back(finished.clone());
                }
                this.sink.update(&finished, Some(tail));

                if finished.status == "failed" && spec.restart_on_failure && finished.restarts < 3 {
                    thread::sleep(Duration::from_secs(2 * (finished.restarts as u64 + 1)));
                    let mut again = finished.clone();
                    again.restarts += 1;
                    again.status = "running".into();
                    again.exit_code = None;
                    again.ended_at = None;
                    again.port = None;
                    again.started_at = now();
                    let _ = this.launch(spec, again, key);
                }
            });
        }
        Ok(run)
    }

    fn set_port(&self, id: &str, port: u16) {
        let run = {
            let mut map = self.lock();
            let Some(l) = map.get_mut(id) else { return };
            l.run.port = Some(port);
            l.run.clone()
        };
        self.sink.update(&run, None);
    }

    /// Stops a run Worket started: polite first, then forced after 4 s.
    pub fn stop(&self, id: &str) -> AppResult<()> {
        let (pid, stopping) = {
            let map = self.lock();
            let l = map
                .get(id)
                .ok_or_else(|| AppError::NotFound("Processus en cours".into()))?;
            (l.run.pid.unwrap_or(0), l.stopping.clone())
        };
        if stopping.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let this = self.clone();
        let id = id.to_string();
        if !signal_tree(pid, false) {
            this.kill(&id);
            return Ok(());
        }
        thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(4);
            while Instant::now() < deadline {
                if !this.lock().contains_key(&id) {
                    return;
                }
                thread::sleep(Duration::from_millis(100));
            }
            this.kill(&id);
        });
        Ok(())
    }

    fn kill(&self, id: &str) {
        let target = self.lock().get(id).map(|l| {
            l.stopping.store(true, Ordering::SeqCst);
            #[cfg(windows)]
            job::terminate(l.job);
            l.run.pid.unwrap_or(0)
        });
        if let Some(pid) = target {
            let _ = signal_tree(pid, true);
        }
    }

    /// Stops everything at once (app exit). Returns how many were running.
    pub fn stop_all(&self) -> usize {
        let ids: Vec<String> = self.lock().keys().cloned().collect();
        for id in &ids {
            self.kill(id);
        }
        ids.len()
    }

    /// Stops every run started by a launch profile, newest first.
    pub fn stop_profile(&self, profile_id: &str) -> usize {
        let mut runs: Vec<ProcessRun> = self
            .active()
            .into_iter()
            .filter(|r| r.profile_id.as_deref() == Some(profile_id))
            .collect();
        runs.sort_by(|a, b| b.started_at.cmp(&a.started_at));
        for r in &runs {
            let _ = self.stop(&r.id);
        }
        runs.len()
    }
}

/// Commands that delete data or publish something: the UI asks twice.
pub fn destructive_reason(command: &str) -> Option<&'static str> {
    let c = format!(" {} ", command.to_ascii_lowercase().replace('\t', " "));
    const RULES: &[(&str, &str)] = &[
        (" rm ", "supprime des fichiers"),
        (" rmdir ", "supprime un dossier"),
        (" del ", "supprime des fichiers"),
        (" rd ", "supprime un dossier"),
        (" erase ", "supprime des fichiers"),
        (" format ", "formate un disque"),
        (
            "git reset --hard",
            "efface les modifications Git non enregistrées",
        ),
        ("git clean", "supprime les fichiers non suivis par Git"),
        ("git push --force", "réécrit l'historique distant"),
        ("git push -f", "réécrit l'historique distant"),
        ("drop database", "supprime une base de données"),
        ("drop table", "supprime une table"),
        ("migrate reset", "réinitialise la base de données"),
        ("db reset", "réinitialise la base de données"),
        ("compose down -v", "supprime les volumes Docker"),
        ("system prune", "supprime des données Docker"),
        ("volume rm", "supprime des volumes Docker"),
        (" publish", "publie un paquet"),
        (" deploy", "déploie en ligne"),
        ("remove-item", "supprime des fichiers"),
    ];
    RULES
        .iter()
        .find(|(needle, _)| c.contains(needle))
        .map(|(_, why)| *why)
}
