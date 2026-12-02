use super::*;
use crate::database::Db;
use std::path::Path;
use tempfile::tempdir;

fn fake_exe(dir: &Path, rel: &str) -> std::path::PathBuf {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, b"MZ").unwrap();
    p
}

#[test]
fn args_template_substitutes_path() {
    let target = Path::new("/work/my project");
    assert_eq!(
        launch::build_args(&["{path}".to_string()], target),
        vec!["/work/my project".to_string()]
    );
    assert_eq!(
        launch::build_args(&["--new-window".to_string(), "{path}".to_string()], target),
        vec!["--new-window".to_string(), "/work/my project".to_string()]
    );
    // no placeholder → path appended
    assert_eq!(
        launch::build_args(&["-n".to_string()], target),
        vec!["-n".to_string(), "/work/my project".to_string()]
    );
}

#[test]
fn missing_exe_errors() {
    let app = AppEntry {
        id: "x".into(),
        name: "Cursor".into(),
        kind: "cursor".into(),
        exe_path: "/definitely/not/here/Cursor.exe".into(),
        args: vec!["{path}".into()],
        detected: true,
        enabled: true,
        position: 0,
        available: false,
    };
    let err = launch::launch(&app, Path::new("/tmp")).unwrap_err();
    assert_eq!(err.kind(), "appNotFound");
    assert!(err.to_string().contains("Cursor"));
}

#[test]
fn save_rejects_missing_exe_and_blank_name() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let exe = fake_exe(dir.path(), "tool.exe");
    let bad = AppInput {
        id: None,
        name: "Tool".into(),
        exe_path: dir
            .path()
            .join("missing.exe")
            .to_string_lossy()
            .into_owned(),
        args: None,
    };
    assert_eq!(
        db.with(|c| save(c, &bad)).unwrap_err().kind(),
        "invalidInput"
    );
    let blank = AppInput {
        name: " ".into(),
        exe_path: exe.to_string_lossy().into_owned(),
        ..bad.clone()
    };
    assert_eq!(
        db.with(|c| save(c, &blank)).unwrap_err().kind(),
        "invalidInput"
    );
    let ok = AppInput {
        name: "Tool".into(),
        exe_path: exe.to_string_lossy().into_owned(),
        ..bad
    };
    let saved = db.with(|c| save(c, &ok)).unwrap();
    assert_eq!(saved.kind, "custom");
    assert!(saved.available);
    assert_eq!(saved.args, vec!["{path}".to_string()]);
}

#[test]
fn detects_known_locations() {
    let local = tempdir().unwrap();
    let pf = tempdir().unwrap();
    fake_exe(local.path(), "Programs/cursor/Cursor.exe");
    fake_exe(pf.path(), "Microsoft VS Code/Code.exe");
    let found = detect::known_windows_locations(Some(local.path()), Some(pf.path()), None);
    let kinds: Vec<_> = found.iter().map(|d| d.kind.as_str()).collect();
    assert!(kinds.contains(&"vscode"));
    assert!(kinds.contains(&"cursor"));
    assert!(!kinds.contains(&"windsurf"));
}

#[test]
fn sync_detected_does_not_duplicate() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let exe = fake_exe(dir.path(), "Code.exe");
    let found = vec![detect::Detected {
        kind: "vscode".into(),
        name: "VS Code".into(),
        exe_path: exe.clone(),
    }];
    db.with(|c| detect::sync(c, &found)).unwrap();
    db.with(|c| detect::sync(c, &found)).unwrap();
    let apps = db.with(list).unwrap();
    assert_eq!(apps.len(), 1);
    assert!(apps[0].detected);
}
