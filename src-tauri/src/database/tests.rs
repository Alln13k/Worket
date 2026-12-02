use super::*;
use tempfile::tempdir;

#[test]
fn migrations_are_idempotent() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("w.db");
    {
        let db = Db::open(&path).unwrap();
        let v: i64 = db
            .with(|c| Ok(c.query_row("PRAGMA user_version", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(v, migrations::LATEST_VERSION);
    }
    let db = Db::open(&path).unwrap();
    let v: i64 = db
        .with(|c| Ok(c.query_row("PRAGMA user_version", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(v, migrations::LATEST_VERSION);
    let tables: i64 = db
        .with(|c| {
            Ok(c.query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('projects','sessions','activity','notes','dna_sections','applications','settings')",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(tables, 7);
}

#[test]
fn backup_rotation_keeps_n() {
    let dir = tempdir().unwrap();
    let db = Db::open(&dir.path().join("w.db")).unwrap();
    let bdir = dir.path().join("backups");
    for i in 0..5 {
        backup::create_named(&db, &bdir, &format!("worket-2026-01-0{}T000000.db", i + 1)).unwrap();
    }
    backup::rotate(&bdir, 3).unwrap();
    let list = backup::list(&bdir).unwrap();
    assert_eq!(list.len(), 3);
    // newest kept
    assert!(list
        .iter()
        .any(|b| b.file_name == "worket-2026-01-05T000000.db"));
    assert!(!list
        .iter()
        .any(|b| b.file_name == "worket-2026-01-01T000000.db"));
}

#[test]
fn backup_restore_roundtrip() {
    let dir = tempdir().unwrap();
    let db = Db::open(&dir.path().join("w.db")).unwrap();
    db.with(|c| {
        c.execute("INSERT INTO settings(key,value) VALUES('k','before')", [])?;
        Ok(())
    })
    .unwrap();
    let bdir = dir.path().join("backups");
    let file = backup::create(&db, &bdir).unwrap();
    db.with(|c| {
        c.execute("UPDATE settings SET value='after' WHERE key='k'", [])?;
        Ok(())
    })
    .unwrap();
    backup::restore(&db, &file).unwrap();
    let v: String = db
        .with(|c| Ok(c.query_row("SELECT value FROM settings WHERE key='k'", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(v, "before");
}
