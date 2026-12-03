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

#[test]
fn appearance_defaults() {
    let db = Db::open_in_memory().unwrap();
    let s = db.with(get_all).unwrap();
    assert_eq!(s.app_theme, "graphite");
    assert_eq!(s.custom_theme, None);
    assert_eq!(s.window_controls, "mac");
}

#[test]
fn app_theme_must_be_known() {
    let db = Db::open_in_memory().unwrap();
    for id in APP_THEMES {
        db.with(|c| set(c, "appTheme", id)).unwrap();
    }
    db.with(|c| set(c, "appTheme", "ocean")).unwrap();
    assert_eq!(db.with(get_all).unwrap().app_theme, "ocean");
    assert_eq!(
        db.with(|c| set(c, "appTheme", "neon")).unwrap_err().kind(),
        "invalidInput"
    );
}

#[test]
fn custom_theme_must_be_a_json_object() {
    let db = Db::open_in_memory().unwrap();
    let json = r##"{"base":"ocean","primary":"#ff0000"}"##;
    db.with(|c| set(c, "customTheme", json)).unwrap();
    assert_eq!(
        db.with(get_all).unwrap().custom_theme.as_deref(),
        Some(json)
    );
    for bad in ["not json", "[1,2]", "\"text\""] {
        assert_eq!(
            db.with(|c| set(c, "customTheme", bad)).unwrap_err().kind(),
            "invalidInput"
        );
    }
    let huge = format!(r#"{{"x":"{}"}}"#, "a".repeat(5000));
    assert_eq!(
        db.with(|c| set(c, "customTheme", &huge))
            .unwrap_err()
            .kind(),
        "invalidInput"
    );
}

#[test]
fn window_controls_is_mac_or_windows() {
    let db = Db::open_in_memory().unwrap();
    db.with(|c| set(c, "windowControls", "windows")).unwrap();
    assert_eq!(db.with(get_all).unwrap().window_controls, "windows");
    assert_eq!(
        db.with(|c| set(c, "windowControls", "linux"))
            .unwrap_err()
            .kind(),
        "invalidInput"
    );
}
