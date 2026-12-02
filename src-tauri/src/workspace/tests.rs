use super::*;
use crate::database::Db;
use notify::event::{CreateKind, DataChange, MetadataKind, ModifyKind, RemoveKind, RenameMode};
use notify::EventKind;

#[test]
fn classifies_fs_events() {
    use super::watcher::classify;
    assert_eq!(
        classify(&EventKind::Create(CreateKind::File)),
        Some("file_created")
    );
    assert_eq!(
        classify(&EventKind::Modify(ModifyKind::Data(DataChange::Content))),
        Some("file_modified")
    );
    assert_eq!(
        classify(&EventKind::Modify(ModifyKind::Name(RenameMode::Both))),
        Some("file_renamed")
    );
    assert_eq!(
        classify(&EventKind::Remove(RemoveKind::File)),
        Some("file_deleted")
    );
    // metadata-only changes (timestamps, permissions) are noise
    assert_eq!(
        classify(&EventKind::Modify(ModifyKind::Metadata(
            MetadataKind::WriteTime
        ))),
        None
    );
    assert_eq!(
        classify(&EventKind::Access(notify::event::AccessKind::Any)),
        None
    );
}

#[test]
fn recent_files_are_unique_and_newest_first() {
    let db = Db::open_in_memory().unwrap();
    db.with(|c| {
        c.execute(
            "INSERT INTO projects(id,name,root_path,created_at,updated_at) VALUES('p','P','/tmp/p','t','t')",
            [],
        )?;
        recent::touch_at(c, "p", "a.rs", "2026-01-01T10:00:00.000Z")?;
        recent::touch_at(c, "p", "b.rs", "2026-01-01T11:00:00.000Z")?;
        recent::touch_at(c, "p", "a.rs", "2026-01-01T12:00:00.000Z")?;
        Ok(())
    })
    .unwrap();
    let list = db.with(|c| recent::list(c, Some("p"), 10)).unwrap();
    let paths: Vec<_> = list.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(paths, vec!["a.rs", "b.rs"]);
    assert_eq!(list[0].project_name, "P");
}
