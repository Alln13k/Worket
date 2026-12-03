use serde_json::json;

use super::keys::{KeyStore, Memory};
use super::store;
use crate::database::Db;
use crate::test_support;

#[test]
fn conversation_round_trip() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let p = test_support::project(&db, dir.path(), "Atelier");
    let conv = db
        .with(|c| store::create_conversation(c, Some(&p.id), "groq", "llama"))
        .unwrap();
    assert_eq!(conv.title, "Nouvelle conversation");
    assert_eq!(conv.pending, None);

    db.with(|c| {
        store::append(
            c,
            &conv.id,
            "user",
            &json!({"role":"user","content":"Salut"}),
        )
    })
    .unwrap();
    db.with(|c| {
        store::append(
            c,
            &conv.id,
            "assistant",
            &json!({"role":"assistant","content":"Bonjour"}),
        )
    })
    .unwrap();
    let msgs = db.with(|c| store::messages(c, &conv.id)).unwrap();
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[0].role, "user");
    assert_eq!(msgs[1].raw["content"], "Bonjour");
    assert!(msgs[0].seq < msgs[1].seq);

    let global = db
        .with(|c| store::create_conversation(c, None, "openai", "gpt"))
        .unwrap();
    let scoped = db
        .with(|c| store::list_conversations(c, Some(&p.id)))
        .unwrap();
    assert_eq!(scoped.len(), 1);
    let unscoped = db.with(|c| store::list_conversations(c, None)).unwrap();
    assert_eq!(
        unscoped.iter().map(|c| &c.id).collect::<Vec<_>>(),
        vec![&global.id]
    );

    db.with(|c| store::rename(c, &conv.id, "Refonte du menu"))
        .unwrap();
    assert_eq!(
        db.with(|c| store::get(c, &conv.id)).unwrap().title,
        "Refonte du menu"
    );
}

#[test]
fn pending_is_persisted_and_cleared() {
    let db = Db::open_in_memory().unwrap();
    let conv = db
        .with(|c| store::create_conversation(c, None, "openai", "gpt"))
        .unwrap();
    let pending = json!({"id":"a1","name":"rename_path"});
    db.with(|c| store::set_pending(c, &conv.id, Some(&pending)))
        .unwrap();
    assert_eq!(
        db.with(|c| store::get(c, &conv.id)).unwrap().pending,
        Some(pending)
    );
    db.with(|c| store::set_pending(c, &conv.id, None)).unwrap();
    assert_eq!(db.with(|c| store::get(c, &conv.id)).unwrap().pending, None);
}

#[test]
fn deleting_a_conversation_or_its_project_removes_messages() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let p = test_support::project(&db, dir.path(), "Atelier");
    let a = db
        .with(|c| store::create_conversation(c, Some(&p.id), "groq", "m"))
        .unwrap();
    db.with(|c| store::append(c, &a.id, "user", &json!({})))
        .unwrap();
    db.with(|c| store::delete_conversation(c, &a.id)).unwrap();
    assert_eq!(
        db.with(|c| store::get(c, &a.id)).unwrap_err().kind(),
        "notFound"
    );
    let count: i64 = db
        .with(|c| Ok(c.query_row("SELECT COUNT(*) FROM assistant_messages", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(count, 0);

    let b = db
        .with(|c| store::create_conversation(c, Some(&p.id), "groq", "m"))
        .unwrap();
    db.with(|c| crate::projects::delete(c, &p.id)).unwrap();
    assert_eq!(
        db.with(|c| store::get(c, &b.id)).unwrap_err().kind(),
        "notFound"
    );
}

#[test]
fn memory_key_store() {
    let keys = Memory::default();
    assert_eq!(keys.get("groq"), None);
    keys.set("groq", "gsk_123").unwrap();
    assert_eq!(keys.get("groq").as_deref(), Some("gsk_123"));
    keys.delete("groq").unwrap();
    assert_eq!(keys.get("groq"), None);
}

mod tools_tests {
    use serde_json::json;

    use crate::assistant::tools::{self, Scope};
    use crate::database::Db;
    use crate::test_support;

    fn setup() -> (Db, tempfile::TempDir, Scope) {
        let db = Db::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(dir.path().join("README.md"), "# Atelier\nUn projet.\n").unwrap();
        let p = test_support::project(&db, dir.path(), "Atelier");
        (
            db,
            dir,
            Scope {
                project_id: Some(p.id),
            },
        )
    }

    #[test]
    fn definitions_mark_writes_and_hide_project_id_in_project_scope() {
        let (_db, _dir, scope) = setup();
        let defs = tools::definitions(&scope);
        let read = defs.iter().find(|d| d.name == "read_file").unwrap();
        assert!(!read.write);
        assert!(read.schema["properties"].get("project_id").is_none());
        assert!(defs.iter().find(|d| d.name == "rename_path").unwrap().write);
        let global = tools::definitions(&Scope { project_id: None });
        let read = global.iter().find(|d| d.name == "read_file").unwrap();
        assert!(read.schema["properties"].get("project_id").is_some());
    }

    #[test]
    fn read_file_inside_project() {
        let (db, _dir, scope) = setup();
        let out =
            tools::run_read(&db, &scope, "read_file", &json!({"path": "src/main.rs"})).unwrap();
        assert!(out.contains("fn main()"));
    }

    #[test]
    fn paths_outside_the_project_are_refused() {
        let (db, _dir, scope) = setup();
        for bad in ["../secret.txt", "/etc/passwd", "C:\\Windows\\win.ini"] {
            assert!(
                tools::run_read(&db, &scope, "read_file", &json!({"path": bad})).is_err(),
                "{bad}"
            );
        }
        assert!(tools::describe(&db, &scope, "delete_path", &json!({"path": "../x"})).is_err());
    }

    #[test]
    fn binary_files_are_refused_and_big_files_truncated() {
        let (db, dir, scope) = setup();
        std::fs::write(
            dir.path().join("logo.png"),
            [0x89, b'P', b'N', b'G', 0, 0, 1, 2],
        )
        .unwrap();
        let err =
            tools::run_read(&db, &scope, "read_file", &json!({"path": "logo.png"})).unwrap_err();
        assert!(err.contains("binaire"), "{err}");
        std::fs::write(dir.path().join("big.txt"), "a".repeat(300_000)).unwrap();
        let out = tools::run_read(&db, &scope, "read_file", &json!({"path": "big.txt"})).unwrap();
        assert!(out.len() < 210_000);
        assert!(out.contains("tronqué"));
    }

    #[test]
    fn list_and_find() {
        let (db, _dir, scope) = setup();
        let out = tools::run_read(&db, &scope, "list_dir", &json!({"path": ""})).unwrap();
        assert!(out.contains("src/") && out.contains("README.md"), "{out}");
        let out = tools::run_read(&db, &scope, "find_files", &json!({"query": "main"})).unwrap();
        assert!(out.contains("src/main.rs"));
        let out = tools::run_read(
            &db,
            &scope,
            "search_in_files",
            &json!({"query": "Un projet"}),
        )
        .unwrap();
        assert!(out.contains("README.md"));
    }

    #[test]
    fn get_project_and_list_projects() {
        let (db, _dir, scope) = setup();
        let out = tools::run_read(&db, &scope, "get_project", &json!({})).unwrap();
        assert!(out.contains("Atelier"));
        let out = tools::run_read(
            &db,
            &Scope { project_id: None },
            "list_projects",
            &json!({}),
        )
        .unwrap();
        assert!(out.contains("Atelier"));
    }

    #[test]
    fn describe_then_run_rename() {
        let (db, dir, scope) = setup();
        let action = tools::describe(
            &db,
            &scope,
            "rename_path",
            &json!({"path": "README.md", "new_name": "LISEZMOI.md"}),
        )
        .unwrap();
        assert!(action.title.contains("Renommer"));
        assert!(action.details.iter().any(|d| d.contains("README.md")));
        assert!(action.details.iter().any(|d| d.contains("LISEZMOI.md")));
        // Describing changes nothing.
        assert!(dir.path().join("README.md").exists());
        tools::run_write(&db, &scope, &action).unwrap();
        assert!(dir.path().join("LISEZMOI.md").exists());
        assert!(!dir.path().join("README.md").exists());
    }

    #[test]
    fn create_file_with_content_and_add_note() {
        let (db, dir, scope) = setup();
        let a = tools::describe(
            &db,
            &scope,
            "create_file",
            &json!({"path": "docs/plan.md", "content": "# Plan"}),
        )
        .unwrap();
        tools::run_write(&db, &scope, &a).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.path().join("docs/plan.md")).unwrap(),
            "# Plan"
        );

        let a = tools::describe(
            &db,
            &scope,
            "add_note",
            &json!({"title": "Idée", "body": "Ajouter un export"}),
        )
        .unwrap();
        tools::run_write(&db, &scope, &a).unwrap();
        let notes = db
            .with(|c| crate::notes::list(c, scope.project_id.as_deref(), 10))
            .unwrap();
        assert_eq!(notes[0].title, "Idée");
    }

    #[test]
    fn unknown_tool_and_bad_arguments_are_errors() {
        let (db, _dir, scope) = setup();
        assert!(tools::run_read(&db, &scope, "format_disk", &json!({})).is_err());
        assert!(tools::run_read(&db, &scope, "read_file", &json!({})).is_err());
        assert!(tools::describe(&db, &scope, "read_file", &json!({"path": "README.md"})).is_err());
    }

    #[test]
    fn tasks_tools_list_create_and_update() {
        let (db, _dir, scope) = setup();
        let pid = scope.project_id.clone().unwrap();
        assert!(tools::is_write("create_task") && tools::is_write("update_task"));
        assert!(!tools::is_write("list_tasks"));

        let a = tools::describe(
            &db,
            &scope,
            "create_task",
            &json!({"title": "Écrire les tests", "priority": "high", "due_date": "2026-12-10"}),
        )
        .unwrap();
        assert!(a.title.contains("Écrire les tests"), "{}", a.title);
        // Describing changes nothing.
        assert!(db
            .with(|c| crate::tasks::list(c, &Default::default()))
            .unwrap()
            .is_empty());
        // Bad values are refused before the user is asked.
        assert!(tools::describe(
            &db,
            &scope,
            "create_task",
            &json!({"title": "x", "priority": "max"})
        )
        .is_err());
        assert!(tools::describe(
            &db,
            &scope,
            "create_task",
            &json!({"title": "x", "due_date": "demain"})
        )
        .is_err());

        tools::run_write(&db, &scope, &a).unwrap();
        let out = tools::run_read(&db, &scope, "list_tasks", &json!({})).unwrap();
        assert!(
            out.contains("Écrire les tests") && out.contains("2026-12-10"),
            "{out}"
        );
        let t = &db
            .with(|c| crate::tasks::list(c, &Default::default()))
            .unwrap()[0];
        assert_eq!(t.project_id.as_deref(), Some(pid.as_str()));

        let u = tools::describe(
            &db,
            &scope,
            "update_task",
            &json!({"task_id": t.id, "status": "done"}),
        )
        .unwrap();
        assert!(
            u.details.iter().any(|d| d.contains("Terminée")),
            "{:?}",
            u.details
        );
        tools::run_write(&db, &scope, &u).unwrap();
        assert_eq!(
            db.with(|c| crate::tasks::get(c, &t.id)).unwrap().status,
            "done"
        );

        // A task from another project cannot be touched from this one.
        let other = db
            .with(|c| {
                crate::tasks::create(
                    c,
                    &crate::tasks::TaskInput {
                        title: "perso".into(),
                        ..Default::default()
                    },
                )
            })
            .unwrap();
        assert!(tools::describe(
            &db,
            &scope,
            "update_task",
            &json!({"task_id": other.id, "status": "done"})
        )
        .is_err());

        let out = tools::run_read(&db, &scope, "get_project", &json!({})).unwrap();
        assert!(out.contains("Tâches"), "{out}");
    }

    #[test]
    fn ideas_tools_capture_and_list() {
        let (db, _dir, scope) = setup();
        assert!(tools::is_write("create_idea"));
        assert!(!tools::is_write("list_ideas"));
        let a = tools::describe(
            &db,
            &scope,
            "create_idea",
            &json!({"title": "Mode hors ligne", "body": "Synchroniser plus tard", "tags": "sync, v2"}),
        )
        .unwrap();
        assert!(a.title.contains("Mode hors ligne"), "{}", a.title);
        assert!(db
            .with(|c| crate::ideas::list(c, &Default::default()))
            .unwrap()
            .is_empty());
        assert!(tools::describe(&db, &scope, "create_idea", &json!({"title": "  "})).is_err());
        tools::run_write(&db, &scope, &a).unwrap();
        let i = &db
            .with(|c| crate::ideas::list(c, &Default::default()))
            .unwrap()[0];
        assert_eq!(
            i.project_id, scope.project_id,
            "captured in the open project"
        );
        assert_eq!(i.tags, vec!["sync", "v2"]);
        let out = tools::run_read(&db, &scope, "list_ideas", &json!({})).unwrap();
        assert!(
            out.contains("Mode hors ligne") && out.contains("sync"),
            "{out}"
        );
        let none = tools::run_read(&db, &scope, "list_ideas", &json!({"query": "zzz"})).unwrap();
        assert!(none.contains("Aucune idée"), "{none}");
    }
}
