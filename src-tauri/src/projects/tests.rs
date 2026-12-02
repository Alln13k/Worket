use super::*;
use crate::database::Db;
use tempfile::tempdir;

fn input(name: &str, root: &std::path::Path) -> ProjectInput {
    ProjectInput {
        name: name.into(),
        description: Some("desc".into()),
        icon: Some("🌅".into()),
        color: Some("#E8892B".into()),
        cover_path: None,
        category: Some("Code".into()),
        root_path: root.to_string_lossy().into_owned(),
        status: Some("active".into()),
        tags: vec!["rust".into(), "desktop".into()],
    }
}

#[test]
fn create_requires_existing_dir() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let missing = dir.path().join("nope");
    let err = db.with(|c| create(c, &input("A", &missing))).unwrap_err();
    assert_eq!(err.kind(), "invalidInput");
    let ok = db.with(|c| create(c, &input("A", dir.path()))).unwrap();
    assert_eq!(ok.name, "A");
    assert!(ok.root_exists);
}

#[test]
fn create_rejects_blank_name_and_duplicate_root() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    assert!(db.with(|c| create(c, &input("   ", dir.path()))).is_err());
    db.with(|c| create(c, &input("A", dir.path()))).unwrap();
    let err = db.with(|c| create(c, &input("B", dir.path()))).unwrap_err();
    assert_eq!(err.kind(), "conflict");
}

#[test]
fn tags_roundtrip() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = db.with(|c| create(c, &input("A", dir.path()))).unwrap();
    assert_eq!(p.tags, vec!["desktop".to_string(), "rust".to_string()]);
    let mut upd = input("A2", dir.path());
    upd.tags = vec!["web".into()];
    let p2 = db.with(|c| update(c, &p.id, &upd)).unwrap();
    assert_eq!(p2.name, "A2");
    assert_eq!(p2.tags, vec!["web".to_string()]);
}

#[test]
fn duplicate_copies_metadata_not_files() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "x").unwrap();
    let p = db.with(|c| create(c, &input("A", dir.path()))).unwrap();
    db.with(|c| objectives::add(c, &p.id, "Ship v1")).unwrap();
    let other = tempdir().unwrap();
    let d = db
        .with(|c| duplicate(c, &p.id, Some(other.path().to_string_lossy().as_ref())))
        .unwrap();
    assert_ne!(d.id, p.id);
    assert_eq!(d.name, "A (copie)");
    assert_eq!(d.tags, p.tags);
    assert!(!other.path().join("a.txt").exists());
    let objs = db.with(|c| objectives::list(c, &d.id)).unwrap();
    assert_eq!(objs.len(), 1);
}

#[test]
fn archive_and_restore() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = db.with(|c| create(c, &input("A", dir.path()))).unwrap();
    db.with(|c| archive(c, &p.id)).unwrap();
    let active = db.with(|c| list(c, &ProjectFilter::default())).unwrap();
    assert!(active.is_empty());
    let archived = db
        .with(|c| {
            list(
                c,
                &ProjectFilter {
                    archived: Some(true),
                    ..Default::default()
                },
            )
        })
        .unwrap();
    assert_eq!(archived.len(), 1);
    db.with(|c| restore(c, &p.id)).unwrap();
    assert_eq!(
        db.with(|c| list(c, &ProjectFilter::default()))
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn delete_removes_metadata_only() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    std::fs::write(dir.path().join("keep.txt"), "x").unwrap();
    let p = db.with(|c| create(c, &input("A", dir.path()))).unwrap();
    db.with(|c| delete(c, &p.id)).unwrap();
    assert!(dir.path().join("keep.txt").exists());
    assert_eq!(db.with(|c| get(c, &p.id)).unwrap_err().kind(), "notFound");
}

#[test]
fn missing_root_is_flagged() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let root = dir.path().join("proj");
    std::fs::create_dir(&root).unwrap();
    let p = db.with(|c| create(c, &input("A", &root))).unwrap();
    std::fs::remove_dir(&root).unwrap();
    let again = db.with(|c| get(c, &p.id)).unwrap();
    assert!(!again.root_exists);
    // relink to a new folder
    let relinked = db
        .with(|c| relink(c, &p.id, dir.path().to_string_lossy().as_ref()))
        .unwrap();
    assert!(relinked.root_exists);
}

#[test]
fn pin_and_objectives() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = db.with(|c| create(c, &input("A", dir.path()))).unwrap();
    db.with(|c| set_pinned(c, &p.id, true)).unwrap();
    let pinned = db
        .with(|c| {
            list(
                c,
                &ProjectFilter {
                    pinned: Some(true),
                    ..Default::default()
                },
            )
        })
        .unwrap();
    assert_eq!(pinned.len(), 1);
    let o = db
        .with(|c| objectives::add(c, &p.id, "Write tests"))
        .unwrap();
    let o2 = db.with(|c| objectives::toggle(c, &o.id, true)).unwrap();
    assert!(o2.done);
    assert!(o2.completed_at.is_some());
    db.with(|c| objectives::remove(c, &o.id)).unwrap();
    assert!(db.with(|c| objectives::list(c, &p.id)).unwrap().is_empty());
}

#[test]
fn creation_is_recorded_in_activity() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = db.with(|c| create(c, &input("A", dir.path()))).unwrap();
    let events = db
        .with(|c| crate::activity::list(c, &p.id, None, 10))
        .unwrap();
    assert_eq!(events[0].kind, "project_created");
}
