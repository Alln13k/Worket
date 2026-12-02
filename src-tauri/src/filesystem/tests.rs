use super::*;
use std::fs;
use tempfile::tempdir;

fn ignore() -> Vec<String> {
    vec!["node_modules".into(), ".git".into(), "target".into()]
}

#[test]
fn rejects_traversal() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    assert_eq!(
        paths::resolve_in_root(root, "../outside")
            .unwrap_err()
            .kind(),
        "pathOutsideProject"
    );
    assert_eq!(
        paths::resolve_in_root(root, "a/../../x")
            .unwrap_err()
            .kind(),
        "pathOutsideProject"
    );
    let abs = if cfg!(windows) {
        "C:\\Windows"
    } else {
        "/etc/passwd"
    };
    assert_eq!(
        paths::resolve_in_root(root, abs).unwrap_err().kind(),
        "pathOutsideProject"
    );
    assert!(paths::resolve_in_root(root, "a/./b/../c.txt").is_ok());
    assert_eq!(
        paths::resolve_in_root(root, "").unwrap(),
        root.canonicalize().unwrap()
    );
}

#[cfg(unix)]
#[test]
fn rejects_symlink_escape() {
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("link")).unwrap();
    assert_eq!(
        paths::resolve_in_root(dir.path(), "link/x")
            .unwrap_err()
            .kind(),
        "pathOutsideProject"
    );
}

#[test]
fn list_dir_sorts_dirs_first_and_ignores_heavy_dirs() {
    let dir = tempdir().unwrap();
    let r = dir.path();
    fs::create_dir(r.join("src")).unwrap();
    fs::create_dir(r.join("node_modules")).unwrap();
    fs::write(r.join("b.txt"), "b").unwrap();
    fs::write(r.join("A.md"), "a").unwrap();
    let entries = ops::list_dir(r, "", &ignore()).unwrap();
    let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["src", "A.md", "b.txt"]);
    assert_eq!(entries[1].rel_path, "A.md");
    assert_eq!(entries[1].ext.as_deref(), Some("md"));
}

#[test]
fn ignores_heavy_dirs_in_search() {
    let dir = tempdir().unwrap();
    let r = dir.path();
    fs::create_dir_all(r.join("node_modules/pkg")).unwrap();
    fs::write(r.join("node_modules/pkg/needle.js"), "needle").unwrap();
    fs::write(r.join("needle.rs"), "x").unwrap();
    let hits = search::search(r, "needle", false, 50, &ignore()).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].rel_path, "needle.rs");
}

#[test]
fn search_finds_name_and_content() {
    let dir = tempdir().unwrap();
    let r = dir.path();
    fs::create_dir(r.join("docs")).unwrap();
    fs::write(r.join("docs/notes.md"), "line one\nthe Resume screen\nend").unwrap();
    fs::write(r.join("resume.ts"), "x").unwrap();
    let hits = search::search(r, "resume", true, 50, &ignore()).unwrap();
    let name_hit = hits.iter().find(|h| h.rel_path == "resume.ts").unwrap();
    assert!(name_hit.line.is_none());
    let content_hit = hits.iter().find(|h| h.rel_path == "docs/notes.md").unwrap();
    assert_eq!(content_hit.line, Some(2));
    assert_eq!(content_hit.snippet.as_deref(), Some("the Resume screen"));
}

#[test]
fn create_rename_refuses_overwrite() {
    let dir = tempdir().unwrap();
    let r = dir.path();
    ops::create_file(r, "a.txt").unwrap();
    ops::create_file(r, "b.txt").unwrap();
    assert_eq!(ops::create_file(r, "a.txt").unwrap_err().kind(), "conflict");
    assert_eq!(
        ops::rename(r, "a.txt", "b.txt").unwrap_err().kind(),
        "conflict"
    );
    assert_eq!(
        ops::rename(r, "a.txt", "../x.txt").unwrap_err().kind(),
        "invalidInput"
    );
    let e = ops::rename(r, "a.txt", "c.txt").unwrap();
    assert_eq!(e.rel_path, "c.txt");
    assert!(r.join("c.txt").exists());
}

#[test]
fn copy_dir_recursive_and_move() {
    let dir = tempdir().unwrap();
    let r = dir.path();
    ops::create_dir(r, "src/inner").unwrap();
    fs::write(r.join("src/inner/f.txt"), "hello").unwrap();
    ops::create_dir(r, "dest").unwrap();
    let c = ops::copy_entry(r, "src", "dest").unwrap();
    assert_eq!(c.rel_path, "dest/src");
    assert_eq!(
        fs::read_to_string(r.join("dest/src/inner/f.txt")).unwrap(),
        "hello"
    );
    // copying again into the same folder does not overwrite
    let c2 = ops::copy_entry(r, "src", "dest").unwrap();
    assert_eq!(c2.rel_path, "dest/src (copie)");
    let m = ops::move_entry(r, "src/inner/f.txt", "").unwrap();
    assert_eq!(m.rel_path, "f.txt");
    assert!(!r.join("src/inner/f.txt").exists());
    // moving a folder into itself is refused
    assert!(ops::move_entry(r, "src", "src/inner").is_err());
}

#[test]
fn refuses_to_delete_project_root() {
    let dir = tempdir().unwrap();
    assert_eq!(
        ops::delete_to_trash(dir.path(), "").unwrap_err().kind(),
        "invalidInput"
    );
}

#[test]
fn preview_truncates_large_text() {
    let dir = tempdir().unwrap();
    let r = dir.path();
    fs::write(r.join("small.rs"), "fn main() {}").unwrap();
    fs::write(r.join("big.txt"), "a".repeat(preview::MAX_TEXT_BYTES + 10)).unwrap();
    fs::write(r.join("bin.dat"), [0u8, 159, 146, 150, 0, 1]).unwrap();
    match preview::preview(r, "small.rs").unwrap() {
        preview::Preview::Text {
            content,
            language,
            truncated,
        } => {
            assert_eq!(content, "fn main() {}");
            assert_eq!(language, "rust");
            assert!(!truncated);
        }
        other => panic!("unexpected {other:?}"),
    }
    match preview::preview(r, "big.txt").unwrap() {
        preview::Preview::Text {
            content, truncated, ..
        } => {
            assert!(truncated);
            assert_eq!(content.len(), preview::MAX_TEXT_BYTES);
        }
        other => panic!("unexpected {other:?}"),
    }
    assert!(matches!(
        preview::preview(r, "bin.dat").unwrap(),
        preview::Preview::Binary { .. }
    ));
}
