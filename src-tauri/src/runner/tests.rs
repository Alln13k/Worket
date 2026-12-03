use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::tempdir;

use super::process::{detect_port, strip_ansi, Line, Sink};
use super::profiles::{self, Host, Profile, ProfileInput, ProfileRun, Ready, Step};
use super::*;
use crate::error::AppResult;

#[derive(Default)]
struct Rec {
    lines: Mutex<Vec<(String, Line)>>,
    updates: Mutex<Vec<(ProcessRun, Option<String>)>>,
}

impl Sink for Rec {
    fn output(&self, run_id: &str, lines: Vec<Line>) {
        let mut l = self.lines.lock().unwrap();
        for x in lines {
            l.push((run_id.to_string(), x));
        }
    }
    fn update(&self, run: &ProcessRun, tail: Option<String>) {
        self.updates.lock().unwrap().push((run.clone(), tail));
    }
}

fn spec(dir: &std::path::Path, command: &str) -> RunSpec {
    RunSpec {
        project_id: "p1".into(),
        profile_id: None,
        name: command.into(),
        command: command.into(),
        cwd: dir.to_path_buf(),
        cwd_rel: String::new(),
        kind: "other".into(),
        output_dir: None,
        restart_on_failure: false,
    }
}

fn wait_until(f: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !f() {
        assert!(Instant::now() < deadline, "timed out");
        thread::sleep(Duration::from_millis(50));
    }
}

/// A command that runs for a long time on both platforms.
fn long_command() -> &'static str {
    if cfg!(windows) {
        "ping -n 60 127.0.0.1"
    } else {
        "sleep 60"
    }
}

#[test]
fn runs_a_command_and_captures_output_and_exit_code() {
    let d = tempdir().unwrap();
    let rec = Arc::new(Rec::default());
    let runner = Runner::new(rec.clone());
    let run = runner
        .start(spec(d.path(), "echo hello && echo oops 1>&2"))
        .unwrap();
    assert_eq!(run.status, "running");
    assert!(run.pid.is_some());
    wait_until(|| !runner.is_running(&run.id));
    let end = runner.get(&run.id).unwrap();
    assert_eq!(end.status, "exited");
    assert_eq!(end.exit_code, Some(0));
    let lines = rec.lines.lock().unwrap();
    assert!(lines
        .iter()
        .any(|(_, l)| l.text.trim() == "hello" && !l.err));
    assert!(lines.iter().any(|(_, l)| l.text.trim() == "oops" && l.err));
    let updates = rec.updates.lock().unwrap();
    let (last, tail) = updates.last().unwrap();
    assert_eq!(last.status, "exited");
    assert!(tail.as_deref().unwrap().contains("hello"));
}

#[test]
fn failure_is_reported_with_its_code() {
    let d = tempdir().unwrap();
    let runner = Runner::new(Arc::new(Rec::default()));
    let run = runner.start(spec(d.path(), "exit 3")).unwrap();
    wait_until(|| !runner.is_running(&run.id));
    let end = runner.get(&run.id).unwrap();
    assert_eq!(end.status, "failed");
    assert_eq!(end.exit_code, Some(3));
}

#[test]
fn same_command_cannot_run_twice_and_stop_ends_the_tree() {
    let d = tempdir().unwrap();
    let runner = Runner::new(Arc::new(Rec::default()));
    let run = runner.start(spec(d.path(), long_command())).unwrap();
    let again = runner.start(spec(d.path(), long_command()));
    assert!(again.is_err(), "duplicate launch refused");
    runner.stop(&run.id).unwrap();
    wait_until(|| !runner.is_running(&run.id));
    assert_eq!(runner.get(&run.id).unwrap().status, "stopped");
    assert!(
        runner.stop(&run.id).is_err(),
        "only live runs can be stopped"
    );
    // Once stopped it can start again.
    let next = runner.start(spec(d.path(), long_command())).unwrap();
    assert_eq!(runner.stop_all(), 1);
    wait_until(|| !runner.is_running(&next.id));
}

#[test]
fn ansi_ports_and_destructive_commands() {
    assert_eq!(
        strip_ansi("\u{1b}[32m  VITE\u{1b}[0m ready\r"),
        "  VITE ready"
    );
    assert_eq!(
        detect_port("  ➜  Local:   http://localhost:5173/"),
        Some(5173)
    );
    assert_eq!(detect_port("Server listening on port 8080"), Some(8080));
    assert_eq!(
        detect_port("Uvicorn running on http://127.0.0.1:8000"),
        Some(8000)
    );
    assert_eq!(detect_port("compiled 12 modules"), None);
    assert!(destructive_reason("rm -rf dist").is_some());
    assert!(destructive_reason("git reset --hard HEAD").is_some());
    assert!(destructive_reason("npx prisma migrate reset").is_some());
    assert!(destructive_reason("npm run dev").is_none());
    assert!(destructive_reason("cargo build --release").is_none());
}

#[test]
fn netstat_owner_is_parsed() {
    let text = "\n  Proto  Local Address          Foreign Address        State           PID\n  TCP    0.0.0.0:135            0.0.0.0:0              LISTENING       1044\n  TCP    127.0.0.1:5173         0.0.0.0:0              LISTENING       9920\n  TCP    127.0.0.1:51730        127.0.0.1:5173         ESTABLISHED     1200\n";
    assert_eq!(parse_netstat(text, 5173), Some(9920));
    assert_eq!(parse_netstat(text, 3000), None);
}

#[test]
fn port_in_use_is_seen() {
    let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = l.local_addr().unwrap().port();
    assert!(port_info(port).in_use);
}

fn step(id: &str, kind: &str, command: &str, deps: &[&str]) -> Step {
    Step {
        id: id.into(),
        name: id.into(),
        kind: kind.into(),
        command: command.into(),
        cwd: String::new(),
        url: String::new(),
        depends_on: deps.iter().map(|s| s.to_string()).collect(),
        ready: None,
        restart_on_failure: false,
        enabled: true,
    }
}

#[test]
fn profile_validation_catches_cycles_and_unknown_steps() {
    let ok = ProfileInput {
        name: "Dev".into(),
        steps: vec![
            step("a", "task", "echo a", &[]),
            step("b", "process", "x", &["a"]),
        ],
        is_default: true,
    };
    assert!(profiles::validate(&ok).is_ok());
    assert_eq!(profiles::order(&ok.steps).unwrap(), vec!["a", "b"]);

    let cycle = ProfileInput {
        name: "Dev".into(),
        steps: vec![
            step("a", "task", "x", &["b"]),
            step("b", "task", "y", &["a"]),
        ],
        is_default: false,
    };
    assert!(profiles::validate(&cycle).is_err());
    let unknown = ProfileInput {
        name: "Dev".into(),
        steps: vec![step("a", "task", "x", &["zz"])],
        is_default: false,
    };
    assert!(profiles::validate(&unknown).is_err());
    let no_cmd = ProfileInput {
        name: "Dev".into(),
        steps: vec![step("a", "process", " ", &[])],
        is_default: false,
    };
    assert!(profiles::validate(&no_cmd).is_err());
    let mut bad_ready = step("a", "process", "x", &[]);
    bad_ready.ready = Some(Ready {
        kind: "port".into(),
        value: "abc".into(),
    });
    assert!(profiles::validate(&ProfileInput {
        name: "Dev".into(),
        steps: vec![bad_ready],
        is_default: false
    })
    .is_err());
}

#[test]
fn profiles_are_saved_with_one_default() {
    let d = tempdir().unwrap();
    let db = crate::database::Db::open_in_memory().unwrap();
    let p = crate::test_support::project(&db, d.path(), "Shop");
    let input = |name: &str, def: bool| ProfileInput {
        name: name.into(),
        steps: vec![step("a", "process", "npm run dev", &[])],
        is_default: def,
    };
    let a = db
        .with(|c| profiles::save(c, &p.id, None, &input("Dev", true)))
        .unwrap();
    let b = db
        .with(|c| profiles::save(c, &p.id, None, &input("Tout", true)))
        .unwrap();
    let list = db.with(|c| profiles::list(c, &p.id)).unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].id, b.id, "default first");
    assert!(!list.iter().find(|x| x.id == a.id).unwrap().is_default);
    db.with(|c| profiles::delete(c, &a.id)).unwrap();
    assert_eq!(db.with(|c| profiles::list(c, &p.id)).unwrap().len(), 1);
}

#[test]
fn run_history_is_stored_and_stale_runs_closed() {
    let d = tempdir().unwrap();
    let db = crate::database::Db::open_in_memory().unwrap();
    let p = crate::test_support::project(&db, d.path(), "Shop");
    let mut run = ProcessRun {
        id: "r1".into(),
        project_id: p.id.clone(),
        profile_id: None,
        name: "build".into(),
        command: "npm run build".into(),
        cwd: String::new(),
        kind: "build".into(),
        pid: Some(42),
        status: "running".into(),
        exit_code: None,
        port: None,
        output_dir: Some("dist".into()),
        started_at: crate::database::now(),
        ended_at: None,
        restarts: 0,
    };
    db.with(|c| store::save(c, &run, None)).unwrap();
    run.status = "exited".into();
    run.exit_code = Some(0);
    run.ended_at = Some(crate::database::now());
    db.with(|c| store::save(c, &run, Some("done in 2s")))
        .unwrap();
    let (saved, tail) = db.with(|c| store::get(c, "r1")).unwrap();
    assert_eq!(saved.status, "exited");
    assert_eq!(tail, "done in 2s");
    assert_eq!(
        db.with(|c| store::history(c, &p.id, Some("build"), 10))
            .unwrap()
            .len(),
        1
    );
    let mut other = run.clone();
    other.id = "r2".into();
    other.status = "running".into();
    other.ended_at = None;
    db.with(|c| store::save(c, &other, None)).unwrap();
    assert_eq!(db.with(store::close_stale).unwrap(), 1);
    assert_eq!(
        db.with(|c| store::get(c, "r2")).unwrap().0.status,
        "stopped"
    );
}

struct TestHost {
    dir: std::path::PathBuf,
    events: Mutex<Vec<ProfileRun>>,
}

impl Host for TestHost {
    fn spec(&self, profile: &Profile, step: &Step) -> AppResult<RunSpec> {
        let mut s = spec(&self.dir, &step.command);
        s.profile_id = Some(profile.id.clone());
        s.name = step.name.clone();
        Ok(s)
    }
    fn open_url(&self, _url: &str) -> AppResult<()> {
        Ok(())
    }
    fn open_editor(&self, _project_id: &str) -> AppResult<()> {
        Ok(())
    }
    fn emit(&self, run: &ProfileRun) {
        self.events.lock().unwrap().push(run.clone());
    }
}

fn profile(steps: Vec<Step>) -> Profile {
    Profile {
        id: "prof".into(),
        project_id: "p1".into(),
        name: "Dev".into(),
        steps,
        is_default: true,
        created_at: String::new(),
        updated_at: String::new(),
    }
}

#[test]
fn profile_runs_steps_in_order_and_stops_its_processes() {
    let d = tempdir().unwrap();
    let runner = Runner::new(Arc::new(Rec::default()));
    let host = Arc::new(TestHost {
        dir: d.path().to_path_buf(),
        events: Mutex::new(vec![]),
    });
    let profiles = profiles::Profiles::default();
    let mut server = step("server", "process", long_command(), &["prepare"]);
    server.ready = Some(Ready {
        kind: "none".into(),
        value: String::new(),
    });
    let p = profile(vec![
        step("prepare", "task", "echo prepared", &[]),
        server,
        step("browser", "url", "", &["server"]),
    ]);
    let mut p = p;
    p.steps[2].url = "http://localhost:5173".into();
    profiles.start(&runner, host.clone(), p.clone()).unwrap();
    assert!(
        profiles.start(&runner, host.clone(), p.clone()).is_err(),
        "a profile cannot start twice"
    );
    wait_until(|| profiles.active().iter().any(|r| r.status == "running"));
    let state = profiles.active().pop().unwrap();
    let st = |id: &str| {
        state
            .steps
            .iter()
            .find(|s| s.id == id)
            .unwrap()
            .status
            .clone()
    };
    assert_eq!(st("prepare"), "done");
    assert_eq!(st("server"), "ready");
    assert_eq!(st("browser"), "done");
    assert_eq!(runner.active().len(), 1);
    assert_eq!(profiles.stop(&runner, host.as_ref(), "prof"), 1);
    wait_until(|| runner.active().is_empty());
}

#[test]
fn failed_dependency_skips_the_rest() {
    let d = tempdir().unwrap();
    let runner = Runner::new(Arc::new(Rec::default()));
    let host = Arc::new(TestHost {
        dir: d.path().to_path_buf(),
        events: Mutex::new(vec![]),
    });
    let profiles = profiles::Profiles::default();
    let p = profile(vec![
        step("install", "task", "exit 1", &[]),
        step("server", "process", long_command(), &["install"]),
    ]);
    profiles.start(&runner, host.clone(), p).unwrap();
    wait_until(|| profiles.active().iter().any(|r| r.status == "failed"));
    let state = profiles.active().pop().unwrap();
    assert_eq!(state.steps[0].status, "failed");
    assert_eq!(state.steps[1].status, "skipped");
    assert!(runner.active().is_empty(), "nothing left running");
}
