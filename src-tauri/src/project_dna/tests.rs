use super::*;
use crate::database::Db;
use crate::test_support::project;
use tempfile::tempdir;

#[test]
fn dna_sections_default_empty() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "A");
    let dna = db.with(|c| get(c, &p.id)).unwrap();
    let keys: Vec<_> = dna.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            "why",
            "purpose",
            "decisions",
            "problems",
            "abandoned",
            "architecture",
            "next_steps"
        ]
    );
    assert!(dna
        .iter()
        .all(|s| s.body.is_empty() && s.updated_at.is_none()));
}

#[test]
fn dna_save_and_reject_unknown_section() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "A");
    let s = db
        .with(|c| save(c, &p.id, "decisions", "SQLite over JSON files"))
        .unwrap();
    assert_eq!(s.body, "SQLite over JSON files");
    assert!(s.updated_at.is_some());
    assert_eq!(
        db.with(|c| save(c, &p.id, "nope", "x")).unwrap_err().kind(),
        "invalidInput"
    );
    let events = db
        .with(|c| crate::activity::list(c, &p.id, None, 5))
        .unwrap();
    assert_eq!(events[0].kind, "dna_updated");
}
