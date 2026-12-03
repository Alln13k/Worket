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

#[test]
fn assistant_settings_defaults_and_validation() {
    let db = Db::open_in_memory().unwrap();
    let s = db.with(get_all).unwrap();
    assert_eq!(s.ai_provider, None);
    assert_eq!(s.ai_model, None);
    assert_eq!(s.ai_base_url, None);
    assert!(!s.ai_notice_seen);

    db.with(|c| set(c, "aiProvider", "groq")).unwrap();
    db.with(|c| set(c, "aiModel", "llama-3.3-70b-versatile"))
        .unwrap();
    db.with(|c| set(c, "aiBaseUrl", "http://localhost:11434/v1"))
        .unwrap();
    db.with(|c| set(c, "aiNoticeSeen", "true")).unwrap();
    let s = db.with(get_all).unwrap();
    assert_eq!(s.ai_provider.as_deref(), Some("groq"));
    assert_eq!(s.ai_model.as_deref(), Some("llama-3.3-70b-versatile"));
    assert_eq!(s.ai_base_url.as_deref(), Some("http://localhost:11434/v1"));
    assert!(s.ai_notice_seen);

    db.with(|c| set(c, "aiProvider", "")).unwrap();
    assert_eq!(db.with(get_all).unwrap().ai_provider, None);

    for (k, bad) in [
        ("aiProvider", "skynet"),
        ("aiBaseUrl", "ftp://x"),
        ("aiBaseUrl", "pas une url"),
        ("aiNoticeSeen", "oui"),
    ] {
        assert_eq!(
            db.with(|c| set(c, k, bad)).unwrap_err().kind(),
            "invalidInput",
            "{k}={bad}"
        );
    }
    let long = "m".repeat(201);
    assert_eq!(
        db.with(|c| set(c, "aiModel", &long)).unwrap_err().kind(),
        "invalidInput"
    );
}

#[test]
fn dashboard_layout_is_a_json_array() {
    let db = Db::open_in_memory().unwrap();
    assert_eq!(db.with(get_all).unwrap().dashboard_layout, None);
    let layout = r#"[{"id":"today","visible":true,"wide":false}]"#;
    db.with(|c| set(c, "dashboardLayout", layout)).unwrap();
    assert_eq!(
        db.with(get_all).unwrap().dashboard_layout.as_deref(),
        Some(layout)
    );
    assert!(db.with(|c| set(c, "dashboardLayout", "{}")).is_err());
    assert!(db.with(|c| set(c, "dashboardLayout", "nope")).is_err());
    let huge = format!("[{}]", "1,".repeat(5000) + "1");
    assert!(db.with(|c| set(c, "dashboardLayout", &huge)).is_err());
}
