//! Launch profiles: several steps started in dependency order, each waiting
//! for what it depends on to be ready. Stopping a profile stops only the
//! processes it started, newest first.

use std::collections::{HashMap, HashSet};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use super::process::{RunSpec, Runner};
use crate::database::{new_id, now};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Ready {
    /// none, port, text, url
    pub kind: String,
    #[serde(default)]
    pub value: String,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: String,
    pub name: String,
    /// process (keeps running), task (must finish successfully), url, editor
    pub kind: String,
    #[serde(default)]
    pub command: String,
    /// Folder relative to the project root.
    #[serde(default)]
    pub cwd: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub ready: Option<Ready>,
    #[serde(default)]
    pub restart_on_failure: bool,
    #[serde(default = "yes")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub steps: Vec<Step>,
    pub is_default: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInput {
    pub name: String,
    pub steps: Vec<Step>,
    #[serde(default)]
    pub is_default: bool,
}

fn row(r: &Row) -> rusqlite::Result<Profile> {
    let steps: String = r.get(3)?;
    Ok(Profile {
        id: r.get(0)?,
        project_id: r.get(1)?,
        name: r.get(2)?,
        steps: serde_json::from_str(&steps).unwrap_or_default(),
        is_default: r.get::<_, i64>(4)? != 0,
        created_at: r.get(5)?,
        updated_at: r.get(6)?,
    })
}

const COLS: &str = "id, project_id, name, steps, is_default, created_at, updated_at";

pub fn list(c: &Connection, project_id: &str) -> AppResult<Vec<Profile>> {
    let mut stmt = c.prepare(&format!(
        "SELECT {COLS} FROM launch_profiles WHERE project_id=?1 ORDER BY is_default DESC, name COLLATE NOCASE"
    ))?;
    let v = stmt
        .query_map([project_id], row)?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn get(c: &Connection, id: &str) -> AppResult<Profile> {
    c.query_row(
        &format!("SELECT {COLS} FROM launch_profiles WHERE id=?1"),
        [id],
        row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("Profil de lancement".into()))
}

/// Checks names, commands, references and cycles.
pub fn validate(input: &ProfileInput) -> AppResult<()> {
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(AppError::invalid(
            "Le nom du profil doit faire 1 à 80 caractères",
        ));
    }
    if input.steps.is_empty() || input.steps.len() > 20 {
        return Err(AppError::invalid("Un profil contient de 1 à 20 étapes"));
    }
    let ids: HashSet<&str> = input.steps.iter().map(|s| s.id.as_str()).collect();
    if ids.len() != input.steps.len() || ids.contains("") {
        return Err(AppError::invalid(
            "Chaque étape doit avoir un identifiant unique",
        ));
    }
    for s in &input.steps {
        if s.name.trim().is_empty() {
            return Err(AppError::invalid("Chaque étape doit avoir un nom"));
        }
        match s.kind.as_str() {
            "process" | "task" => {
                if s.command.trim().is_empty() || s.command.len() > 2000 {
                    return Err(AppError::invalid(format!(
                        "L'étape « {} » n'a pas de commande",
                        s.name
                    )));
                }
            }
            "url" => {
                if !(s.url.starts_with("http://") || s.url.starts_with("https://")) {
                    return Err(AppError::invalid(format!(
                        "L'étape « {} » doit ouvrir une adresse http(s)",
                        s.name
                    )));
                }
            }
            "editor" => {}
            _ => return Err(AppError::invalid("Type d'étape inconnu")),
        }
        if let Some(r) = &s.ready {
            match r.kind.as_str() {
                "none" => {}
                "port" => {
                    if r.value.trim().parse::<u16>().is_err() {
                        return Err(AppError::invalid("Port de disponibilité invalide"));
                    }
                }
                "text" if !r.value.trim().is_empty() => {}
                "url" if r.value.starts_with("http://") || r.value.starts_with("https://") => {}
                _ => return Err(AppError::invalid("Condition de disponibilité invalide")),
            }
        }
        for d in &s.depends_on {
            if !ids.contains(d.as_str()) || d == &s.id {
                return Err(AppError::invalid(format!(
                    "L'étape « {} » dépend d'une étape inconnue",
                    s.name
                )));
            }
        }
    }
    order(&input.steps).map(|_| ())
}

/// Steps in an order where dependencies come first; errors on a cycle.
pub fn order(steps: &[Step]) -> AppResult<Vec<String>> {
    let mut done: Vec<String> = vec![];
    let mut left: Vec<&Step> = steps.iter().collect();
    while !left.is_empty() {
        let before = left.len();
        left.retain(|s| {
            if s.depends_on.iter().all(|d| done.contains(d)) {
                done.push(s.id.clone());
                false
            } else {
                true
            }
        });
        if left.len() == before {
            return Err(AppError::invalid(
                "Les dépendances entre étapes forment une boucle",
            ));
        }
    }
    Ok(done)
}

pub fn save(
    c: &Connection,
    project_id: &str,
    id: Option<&str>,
    input: &ProfileInput,
) -> AppResult<Profile> {
    validate(input)?;
    let steps =
        serde_json::to_string(&input.steps).map_err(|e| AppError::invalid(e.to_string()))?;
    let ts = now();
    let id = match id {
        Some(id) => {
            let p = get(c, id)?;
            if p.project_id != project_id {
                return Err(AppError::NotFound("Profil de lancement".into()));
            }
            c.execute(
                "UPDATE launch_profiles SET name=?2, steps=?3, is_default=?4, updated_at=?5 WHERE id=?1",
                params![id, input.name.trim(), steps, input.is_default as i64, ts],
            )?;
            id.to_string()
        }
        None => {
            let id = new_id();
            c.execute(
                "INSERT INTO launch_profiles(id, project_id, name, steps, is_default, created_at, updated_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?6)",
                params![id, project_id, input.name.trim(), steps, input.is_default as i64, ts],
            )?;
            id
        }
    };
    if input.is_default {
        c.execute(
            "UPDATE launch_profiles SET is_default=0 WHERE project_id=?1 AND id<>?2",
            params![project_id, id],
        )?;
    }
    get(c, &id)
}

pub fn delete(c: &Connection, id: &str) -> AppResult<()> {
    c.execute("DELETE FROM launch_profiles WHERE id=?1", [id])?;
    Ok(())
}

// ---------------------------------------------------------------- execution

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StepState {
    pub id: String,
    /// waiting, starting, ready, done, failed, skipped
    pub status: String,
    pub run_id: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRun {
    pub profile_id: String,
    pub project_id: String,
    pub name: String,
    /// starting, running, failed, stopped
    pub status: String,
    pub steps: Vec<StepState>,
    pub started_at: String,
}

/// What the orchestrator needs from the app; tests provide their own.
pub trait Host: Send + Sync + 'static {
    /// Absolute folder for a step's command, inside the project.
    fn spec(&self, profile: &Profile, step: &Step) -> AppResult<RunSpec>;
    fn open_url(&self, url: &str) -> AppResult<()>;
    fn open_editor(&self, project_id: &str) -> AppResult<()>;
    fn emit(&self, run: &ProfileRun);
}

/// A profile's live state and its cancel flag.
type Entry = (ProfileRun, Arc<AtomicBool>);

#[derive(Clone, Default)]
pub struct Profiles {
    runs: Arc<Mutex<HashMap<String, Entry>>>,
}

const READY_TIMEOUT: Duration = Duration::from_secs(180);

fn port_open(port: u16) -> bool {
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

fn url_ok(url: &str) -> bool {
    // Plain HTTP probe without TLS: enough for local health endpoints.
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let (host_port, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = host_port
        .rsplit_once(':')
        .and_then(|(h, p)| p.parse::<u16>().ok().map(|p| (h, p)))
        .unwrap_or((host_port, 80));
    if !matches!(host, "localhost" | "127.0.0.1") {
        return false;
    }
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(500)) else {
        return false;
    };
    use std::io::{Read, Write};
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let req = format!("GET /{path} HTTP/1.0\r\nHost: {host_port}\r\n\r\n");
    if s.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let mut buf = [0u8; 16];
    let n = s.read(&mut buf).unwrap_or(0);
    let head = String::from_utf8_lossy(&buf[..n]);
    // "HTTP/1.1 200" → status digit at index 9
    head.starts_with("HTTP/")
        && head
            .split_whitespace()
            .nth(1)
            .and_then(|c| c.parse::<u16>().ok())
            .is_some_and(|c| c < 500)
}

impl Profiles {
    pub fn active(&self) -> Vec<ProfileRun> {
        let runs = self.runs.lock().unwrap_or_else(|p| p.into_inner());
        runs.values().map(|(r, _)| r.clone()).collect()
    }

    fn update(&self, host: &dyn Host, profile_id: &str, f: impl FnOnce(&mut ProfileRun)) {
        let snapshot = {
            let mut runs = self.runs.lock().unwrap_or_else(|p| p.into_inner());
            let Some((r, _)) = runs.get_mut(profile_id) else {
                return;
            };
            f(r);
            r.clone()
        };
        host.emit(&snapshot);
    }

    fn step_status(&self, profile_id: &str, step_id: &str) -> Option<String> {
        let runs = self.runs.lock().unwrap_or_else(|p| p.into_inner());
        runs.get(profile_id).and_then(|(r, _)| {
            r.steps
                .iter()
                .find(|s| s.id == step_id)
                .map(|s| s.status.clone())
        })
    }

    pub fn start(
        &self,
        runner: &Runner,
        host: Arc<dyn Host>,
        profile: Profile,
    ) -> AppResult<ProfileRun> {
        order(&profile.steps)?;
        let cancel = Arc::new(AtomicBool::new(false));
        let run = ProfileRun {
            profile_id: profile.id.clone(),
            project_id: profile.project_id.clone(),
            name: profile.name.clone(),
            status: "starting".into(),
            steps: profile
                .steps
                .iter()
                .map(|s| StepState {
                    id: s.id.clone(),
                    status: if s.enabled { "waiting" } else { "skipped" }.into(),
                    run_id: None,
                    message: (!s.enabled).then(|| "Étape désactivée".to_string()),
                })
                .collect(),
            started_at: now(),
        };
        {
            let mut runs = self.runs.lock().unwrap_or_else(|p| p.into_inner());
            if let Some((r, _)) = runs.get(&profile.id) {
                if r.status == "starting" || r.status == "running" {
                    return Err(AppError::Conflict(format!(
                        "Le profil « {} » est déjà lancé",
                        profile.name
                    )));
                }
            }
            runs.insert(profile.id.clone(), (run.clone(), cancel.clone()));
        }
        host.emit(&run);

        let mut handles = vec![];
        for step in profile.steps.clone().into_iter().filter(|s| s.enabled) {
            let this = self.clone();
            let runner = runner.clone();
            let host = host.clone();
            let profile = profile.clone();
            let cancel = cancel.clone();
            handles.push(thread::spawn(move || {
                this.run_step(&runner, host.as_ref(), &profile, &step, &cancel)
            }));
        }
        let this = self.clone();
        let pid = profile.id.clone();
        thread::spawn(move || {
            // Join every step (no short-circuit) before deciding.
            let results: Vec<bool> = handles
                .into_iter()
                .map(|h| h.join().unwrap_or(false))
                .collect();
            let ok = results.iter().all(|x| *x);
            let stopped = cancel.load(Ordering::SeqCst);
            this.update(host.as_ref(), &pid, |r| {
                if r.status != "stopped" {
                    r.status = if stopped {
                        "stopped"
                    } else if ok {
                        "running"
                    } else {
                        "failed"
                    }
                    .into();
                }
            });
        });
        Ok(run)
    }

    fn set(
        &self,
        host: &dyn Host,
        pid: &str,
        sid: &str,
        status: &str,
        run_id: Option<String>,
        msg: Option<String>,
    ) {
        self.update(host, pid, |r| {
            if let Some(s) = r.steps.iter_mut().find(|s| s.id == sid) {
                s.status = status.into();
                if run_id.is_some() {
                    s.run_id = run_id;
                }
                s.message = msg;
            }
        });
    }

    /// Returns true when the step reached ready/done.
    fn run_step(
        &self,
        runner: &Runner,
        host: &dyn Host,
        profile: &Profile,
        step: &Step,
        cancel: &AtomicBool,
    ) -> bool {
        let pid = profile.id.as_str();
        // Wait for dependencies.
        let deadline = Instant::now() + READY_TIMEOUT * 2;
        loop {
            if cancel.load(Ordering::SeqCst) {
                return false;
            }
            let states: Vec<Option<String>> = step
                .depends_on
                .iter()
                .map(|d| self.step_status(pid, d))
                .collect();
            if states
                .iter()
                .any(|s| matches!(s.as_deref(), Some("failed" | "skipped") | None))
            {
                self.set(
                    host,
                    pid,
                    &step.id,
                    "skipped",
                    None,
                    Some("Une étape préalable a échoué".into()),
                );
                return false;
            }
            if states
                .iter()
                .all(|s| matches!(s.as_deref(), Some("ready" | "done")))
            {
                break;
            }
            if Instant::now() > deadline {
                self.set(
                    host,
                    pid,
                    &step.id,
                    "skipped",
                    None,
                    Some("Attente trop longue".into()),
                );
                return false;
            }
            thread::sleep(Duration::from_millis(150));
        }

        self.set(host, pid, &step.id, "starting", None, None);
        match step.kind.as_str() {
            "url" => {
                return match host.open_url(&step.url) {
                    Ok(()) => {
                        self.set(host, pid, &step.id, "done", None, None);
                        true
                    }
                    Err(e) => {
                        self.set(host, pid, &step.id, "failed", None, Some(e.to_string()));
                        false
                    }
                };
            }
            "editor" => {
                return match host.open_editor(&profile.project_id) {
                    Ok(()) => {
                        self.set(host, pid, &step.id, "done", None, None);
                        true
                    }
                    Err(e) => {
                        self.set(host, pid, &step.id, "failed", None, Some(e.to_string()));
                        false
                    }
                };
            }
            _ => {}
        }

        let spec = match host.spec(profile, step) {
            Ok(s) => s,
            Err(e) => {
                self.set(host, pid, &step.id, "failed", None, Some(e.to_string()));
                return false;
            }
        };
        let run = match runner.start(spec) {
            Ok(r) => r,
            Err(e) => {
                self.set(host, pid, &step.id, "failed", None, Some(e.to_string()));
                return false;
            }
        };
        self.set(host, pid, &step.id, "starting", Some(run.id.clone()), None);

        if step.kind == "task" {
            // Must finish with exit code 0.
            loop {
                if cancel.load(Ordering::SeqCst) {
                    return false;
                }
                if !runner.is_running(&run.id) {
                    break;
                }
                thread::sleep(Duration::from_millis(150));
            }
            let end = runner.get(&run.id);
            return if end.as_ref().is_some_and(|r| r.status == "exited") {
                self.set(host, pid, &step.id, "done", None, None);
                true
            } else {
                let code = end.and_then(|r| r.exit_code);
                self.set(
                    host,
                    pid,
                    &step.id,
                    "failed",
                    None,
                    Some(match code {
                        Some(c) => format!("Terminée avec le code {c}"),
                        None => "Interrompue".into(),
                    }),
                );
                false
            };
        }

        // Long-running process: wait for its readiness condition.
        let ready = step.ready.clone().unwrap_or(Ready {
            kind: "none".into(),
            value: String::new(),
        });
        let deadline = Instant::now() + READY_TIMEOUT;
        loop {
            if cancel.load(Ordering::SeqCst) {
                return false;
            }
            if !runner.is_running(&run.id) {
                let code = runner.get(&run.id).and_then(|r| r.exit_code);
                self.set(
                    host,
                    pid,
                    &step.id,
                    "failed",
                    None,
                    Some(match code {
                        Some(c) => format!("S'est arrêtée (code {c}) avant d'être prête"),
                        None => "S'est arrêtée avant d'être prête".into(),
                    }),
                );
                return false;
            }
            let is_ready = match ready.kind.as_str() {
                "port" => ready.value.trim().parse::<u16>().is_ok_and(port_open),
                "text" => runner
                    .output(&run.id)
                    .is_some_and(|lines| lines.iter().any(|l| l.text.contains(ready.value.trim()))),
                "url" => url_ok(ready.value.trim()),
                _ => true,
            };
            if is_ready {
                self.set(host, pid, &step.id, "ready", None, None);
                return true;
            }
            if Instant::now() > deadline {
                self.set(
                    host,
                    pid,
                    &step.id,
                    "failed",
                    None,
                    Some("Pas prête après 3 minutes".into()),
                );
                return false;
            }
            thread::sleep(Duration::from_millis(300));
        }
    }

    /// Cancels pending steps and stops the profile's processes, newest first.
    pub fn stop(&self, runner: &Runner, host: &dyn Host, profile_id: &str) -> usize {
        if let Some((_, cancel)) = self
            .runs
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(profile_id)
        {
            cancel.store(true, Ordering::SeqCst);
        }
        let n = runner.stop_profile(profile_id);
        self.update(host, profile_id, |r| r.status = "stopped".into());
        n
    }
}
