use super::*;
use crate::database::Db;
use chrono::{Duration, Utc};

fn ignore() -> Vec<String> {
    vec!["node_modules".into(), ".git".into(), "target".into()]
}

fn project(db: &Db) -> String {
    db.with(|c| {
        c.execute(
            "INSERT INTO projects(id,name,root_path,created_at,updated_at) VALUES('p','P','/tmp/p','t','t')",
            [],
        )?;
        Ok("p".to_string())
    })
    .unwrap()
}

#[test]
fn filters_noise() {
    let ig = ignore();
    assert!(is_noise(".git/HEAD", &ig));
    assert!(is_noise("web/node_modules/a/b.js", &ig));
    assert!(is_noise("docs/~$rapport.docx", &ig));
    assert!(is_noise("x.tmp", &ig));
    assert!(is_noise("src/.main.rs.swp", &ig));
    assert!(is_noise("a/b/file.rs~", &ig));
    assert!(is_noise("Thumbs.db", &ig));
    assert!(!is_noise("src/main.rs", &ig));
    assert!(!is_noise(".env", &ig));
}

#[test]
fn coalesces_repeated_modifications() {
    let db = Db::open_in_memory().unwrap();
    let p = project(&db);
    let t0 = Utc::now();
    db.with(|c| record_fs_at(c, &p, "file_modified", "src/a.rs", t0))
        .unwrap();
    db.with(|c| {
        record_fs_at(
            c,
            &p,
            "file_modified",
            "src/a.rs",
            t0 + Duration::minutes(3),
        )
    })
    .unwrap();
    db.with(|c| {
        record_fs_at(
            c,
            &p,
            "file_modified",
            "src/b.rs",
            t0 + Duration::minutes(4),
        )
    })
    .unwrap();
    // beyond the window → new event
    db.with(|c| {
        record_fs_at(
            c,
            &p,
            "file_modified",
            "src/a.rs",
            t0 + Duration::minutes(20),
        )
    })
    .unwrap();
    let events = db.with(|c| list(c, &p, None, 50)).unwrap();
    let a_count = events
        .iter()
        .filter(|e| e.path.as_deref() == Some("src/a.rs"))
        .count();
    assert_eq!(a_count, 2);
    assert_eq!(events.len(), 3);
    // newest first
    assert_eq!(events[0].path.as_deref(), Some("src/a.rs"));
}

#[test]
fn list_paginates_with_before() {
    let db = Db::open_in_memory().unwrap();
    let p = project(&db);
    for i in 0..5 {
        db.with(|c| record(c, &p, "note_created", None, Some(&format!("n{i}"))))
            .unwrap();
    }
    let first = db.with(|c| list(c, &p, None, 2)).unwrap();
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].detail.as_deref(), Some("n4"));
    let next = db.with(|c| list(c, &p, Some(first[1].id), 10)).unwrap();
    assert_eq!(next.len(), 3);
    assert_eq!(next[0].detail.as_deref(), Some("n2"));
}
