use super::*;
use crate::database::Db;

#[test]
fn settings_defaults() {
    let db = Db::open_in_memory().unwrap();
    let s = db.with(get_all).unwrap();
    assert_eq!(s.theme, "system");
    assert_eq!(s.backup_keep, 10);
    assert!(s.ignore.contains(&"node_modules".to_string()));
    assert!(s.ignore.contains(&".git".to_string()));
    assert!(s.check_updates);
}

#[test]
fn set_persists_and_validates() {
    let db = Db::open_in_memory().unwrap();
    db.with(|c| set(c, "theme", "dark")).unwrap();
    db.with(|c| set(c, "ignore", "node_modules, dist ,,build"))
        .unwrap();
    let s = db.with(get_all).unwrap();
    assert_eq!(s.theme, "dark");
    assert_eq!(s.ignore, vec!["node_modules", "dist", "build"]);
    assert_eq!(
        db.with(|c| set(c, "theme", "neon")).unwrap_err().kind(),
        "invalidInput"
    );
    assert_eq!(
        db.with(|c| set(c, "unknown", "x")).unwrap_err().kind(),
        "invalidInput"
    );
    assert_eq!(
        db.with(|c| set(c, "backupKeep", "0")).unwrap_err().kind(),
        "invalidInput"
    );
}
