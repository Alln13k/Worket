use super::*;
use crate::database::Db;
use crate::test_support::project;
use tempfile::tempdir;

#[test]
fn quick_notes_and_project_notes_are_separate() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "A");
    db.with(|c| {
        create(
            c,
            &NoteInput {
                project_id: None,
                session_id: None,
                title: "".into(),
                body: "Idée rapide".into(),
            },
        )
    })
    .unwrap();
    db.with(|c| {
        create(
            c,
            &NoteInput {
                project_id: Some(p.id.clone()),
                session_id: None,
                title: "Plan".into(),
                body: "Étapes".into(),
            },
        )
    })
    .unwrap();
    assert_eq!(db.with(|c| list(c, None, 10)).unwrap().len(), 1);
    assert_eq!(
        db.with(|c| list(c, Some(&p.id), 10)).unwrap()[0].title,
        "Plan"
    );
}

#[test]
fn empty_note_is_rejected_and_update_works() {
    let db = Db::open_in_memory().unwrap();
    let err = db
        .with(|c| {
            create(
                c,
                &NoteInput {
                    project_id: None,
                    session_id: None,
                    title: " ".into(),
                    body: "  ".into(),
                },
            )
        })
        .unwrap_err();
    assert_eq!(err.kind(), "invalidInput");
    let n = db
        .with(|c| {
            create(
                c,
                &NoteInput {
                    project_id: None,
                    session_id: None,
                    title: "a".into(),
                    body: "b".into(),
                },
            )
        })
        .unwrap();
    let u = db.with(|c| update(c, &n.id, "a2", "b2")).unwrap();
    assert_eq!(u.body, "b2");
    db.with(|c| delete(c, &n.id)).unwrap();
    assert!(db.with(|c| list(c, None, 10)).unwrap().is_empty());
}

#[test]
fn resource_rejects_bad_url() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "A");
    assert_eq!(
        db.with(|c| resources::add(c, &p.id, "x", "javascript:alert(1)"))
            .unwrap_err()
            .kind(),
        "invalidInput"
    );
    assert_eq!(
        db.with(|c| resources::add(c, &p.id, "x", "not a url"))
            .unwrap_err()
            .kind(),
        "invalidInput"
    );
    let r = db
        .with(|c| resources::add(c, &p.id, "", "https://tauri.app/"))
        .unwrap();
    assert_eq!(r.kind, "link");
    assert_eq!(r.title, "tauri.app");
    let f = db
        .with(|c| resources::add(c, &p.id, "Specs", dir.path().to_string_lossy().as_ref()))
        .unwrap();
    assert_eq!(f.kind, "folder");
    assert_eq!(db.with(|c| resources::list(c, &p.id)).unwrap().len(), 2);
}
