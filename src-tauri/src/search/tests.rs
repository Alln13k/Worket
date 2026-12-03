use super::*;
use crate::database::Db;
use crate::notes::{self, NoteInput};
use crate::test_support::project;
use tempfile::tempdir;

#[test]
fn fts_matches_note_body_accent_insensitive() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "Atelier");
    db.with(|c| {
        notes::create(
            c,
            &NoteInput {
                project_id: Some(p.id.clone()),
                session_id: None,
                title: "Réunion".into(),
                body: "Décider de l'architecture du moteur".into(),
            },
        )
    })
    .unwrap();
    let hits = db.with(|c| global_search(c, "architecture", 20)).unwrap();
    assert!(hits
        .iter()
        .any(|h| h.kind == "note" && h.project_name.as_deref() == Some("Atelier")));
    let hits = db.with(|c| global_search(c, "reunion", 20)).unwrap();
    assert!(hits.iter().any(|h| h.kind == "note"));
}

#[test]
fn finds_projects_and_dna() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "Synthwave Studio");
    db.with(|c| crate::project_dna::save(c, &p.id, "abandoned", "Tried Electron, too heavy"))
        .unwrap();
    let hits = db.with(|c| global_search(c, "synth", 20)).unwrap();
    assert_eq!(hits[0].kind, "project");
    let hits = db.with(|c| global_search(c, "electron", 20)).unwrap();
    assert!(hits.iter().any(|h| h.kind == "dna"));
}

#[test]
fn hostile_query_is_safe() {
    let db = Db::open_in_memory().unwrap();
    for q in ["\"", "a OR", "NEAR(", "*", "'); DROP TABLE notes; --", ""] {
        assert!(db.with(|c| global_search(c, q, 20)).is_ok(), "query {q:?}");
    }
}

#[test]
fn finds_tasks_ideas_resources_and_sessions() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "Atelier");
    db.with(|c| {
        crate::tasks::create(
            c,
            &crate::tasks::TaskInput {
                project_id: Some(p.id.clone()),
                title: "Corriger l'export PDF".into(),
                ..Default::default()
            },
        )
    })
    .unwrap();
    db.with(|c| {
        crate::ideas::create(
            c,
            &crate::ideas::IdeaInput {
                title: "Exportateur Markdown".into(),
                ..Default::default()
            },
        )
    })
    .unwrap();
    db.with(|c| {
        crate::notes::resources::add(
            c,
            &p.id,
            "Guide d'exportation",
            "https://example.com/export",
        )
    })
    .unwrap();
    let hits = db.with(|c| global_search(c, "export", 30)).unwrap();
    let kinds: Vec<&str> = hits.iter().map(|h| h.kind.as_str()).collect();
    assert!(kinds.contains(&"task"), "{kinds:?}");
    assert!(kinds.contains(&"idea"), "{kinds:?}");
    assert!(kinds.contains(&"resource"), "{kinds:?}");
    let task = hits.iter().find(|h| h.kind == "task").unwrap();
    assert_eq!(task.project_name.as_deref(), Some("Atelier"));

    let s = db.with(|c| crate::sessions::start(c, &p.id)).unwrap();
    db.with(|c| crate::sessions::end(c, &s.id, Some("Refonte du moteur"), Some("Tester")))
        .unwrap();
    let hits = db.with(|c| global_search(c, "moteur", 30)).unwrap();
    assert!(hits.iter().any(|h| h.kind == "session"), "{hits:?}");
}
