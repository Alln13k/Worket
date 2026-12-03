use super::*;
use crate::database::Db;
use crate::test_support::project;
use tempfile::tempdir;

#[test]
fn start_closes_previous_open_session() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "A");
    let s1 = db.with(|c| start(c, &p.id)).unwrap();
    let s2 = db.with(|c| start(c, &p.id)).unwrap();
    assert_ne!(s1.id, s2.id);
    let s1 = db.with(|c| get(c, &s1.id)).unwrap();
    assert!(s1.ended_at.is_some());
    assert!(db.with(|c| get(c, &s2.id)).unwrap().ended_at.is_none());
}

#[test]
fn closes_dangling_sessions() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "A");
    let s = db.with(|c| start(c, &p.id)).unwrap();
    db.with(|c| {
        c.execute(
            "UPDATE sessions SET started_at='2026-01-01T10:00:00.000Z', last_active_at='2026-01-01T11:30:00.000Z' WHERE id=?1",
            [&s.id],
        )?;
        Ok(())
    })
    .unwrap();
    let n = db.with(close_dangling).unwrap();
    assert_eq!(n, 1);
    let s = db.with(|c| get(c, &s.id)).unwrap();
    assert_eq!(s.ended_at.as_deref(), Some("2026-01-01T11:30:00.000Z"));
    assert_eq!(s.duration_secs, 5400);
}

#[test]
fn end_records_summary_and_next_action() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "A");
    let s = db.with(|c| start(c, &p.id)).unwrap();
    db.with(|c| touch_file(c, &s.id, "src/main.rs")).unwrap();
    db.with(|c| touch_file(c, &s.id, "src/main.rs")).unwrap();
    let ended = db
        .with(|c| end(c, &s.id, Some("Parser done"), Some("Write the tests")))
        .unwrap();
    assert_eq!(ended.summary.as_deref(), Some("Parser done"));
    assert_eq!(ended.next_action.as_deref(), Some("Write the tests"));
    assert_eq!(ended.files_count, 1);
    let files = db.with(|c| session_files(c, &s.id)).unwrap();
    assert_eq!(files[0].count, 2);
}

#[test]
fn resume_summary_uses_only_recorded_data() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "A");
    let r = db.with(|c| resume_summary(c, &p.id)).unwrap();
    assert!(r.last_session.is_none());
    assert!(r.next_action.is_none());
    assert!(r.recent_files.is_empty());
    assert!(r.last_session_files.is_empty());
    assert!(r.open_objectives.is_empty());
    assert!(r.last_notes.is_empty());
    assert!(r.checkpoints.is_empty());
    assert!(r.changes.is_empty());
}

#[test]
fn resume_summary_reports_last_session() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "A");
    let s = db.with(|c| start(c, &p.id)).unwrap();
    db.with(|c| touch_file(c, &s.id, "README.md")).unwrap();
    db.with(|c| crate::activity::record_fs(c, &p.id, "file_modified", "README.md"))
        .unwrap();
    db.with(|c| crate::projects::objectives::add(c, &p.id, "Finish docs"))
        .unwrap();
    db.with(|c| checkpoint_create(c, &p.id, Some(&s.id), "Before refactor", None))
        .unwrap();
    db.with(|c| {
        end(
            c,
            &s.id,
            Some("Docs half done"),
            Some("Finish the install section"),
        )
    })
    .unwrap();
    let r = db.with(|c| resume_summary(c, &p.id)).unwrap();
    assert_eq!(r.last_session.as_ref().unwrap().id, s.id);
    assert_eq!(r.next_action.as_deref(), Some("Finish the install section"));
    assert_eq!(r.last_session_files[0].path, "README.md");
    assert_eq!(r.open_objectives.len(), 1);
    assert_eq!(r.checkpoints[0].title, "Before refactor");
    assert!(r
        .changes
        .iter()
        .any(|e| e.path.as_deref() == Some("README.md")));
}

#[test]
fn recent_sessions_for_dashboard() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "Alpha");
    let s = db.with(|c| start(c, &p.id)).unwrap();
    db.with(|c| end(c, &s.id, None, None)).unwrap();
    let list = db.with(|c| recent(c, 5)).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].project_name, "Alpha");
}

#[test]
fn set_next_action_targets_the_session_the_resume_card_reads() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "A");
    assert!(db.with(|c| set_next_action(c, &p.id, "x")).is_err());
    let s = db.with(|c| start(c, &p.id)).unwrap();
    db.with(|c| end(c, &s.id, None, None)).unwrap();
    db.with(|c| set_next_action(c, &p.id, "  Écrire les tests  "))
        .unwrap();
    let r = db.with(|c| resume_summary(c, &p.id)).unwrap();
    assert_eq!(r.next_action.as_deref(), Some("Écrire les tests"));
    // With a session running, it goes to that session and survives its end.
    let s2 = db.with(|c| start(c, &p.id)).unwrap();
    db.with(|c| set_next_action(c, &p.id, "Publier")).unwrap();
    db.with(|c| end(c, &s2.id, Some("fini"), None)).unwrap();
    let r = db.with(|c| resume_summary(c, &p.id)).unwrap();
    assert_eq!(r.next_action.as_deref(), Some("Publier"));
    assert!(db.with(|c| set_next_action(c, &p.id, "   ")).is_err());
}
