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

    db.with(|c| store::append(c, &conv.id, "user", &json!({"role":"user","content":"Salut"})))
        .unwrap();
    db.with(|c| store::append(c, &conv.id, "assistant", &json!({"role":"assistant","content":"Bonjour"})))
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
    assert_eq!(unscoped.iter().map(|c| &c.id).collect::<Vec<_>>(), vec![&global.id]);

    db.with(|c| store::rename(c, &conv.id, "Refonte du menu")).unwrap();
    assert_eq!(db.with(|c| store::get(c, &conv.id)).unwrap().title, "Refonte du menu");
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
    assert_eq!(db.with(|c| store::get(c, &conv.id)).unwrap().pending, Some(pending));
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
    db.with(|c| store::append(c, &a.id, "user", &json!({}))).unwrap();
    db.with(|c| store::delete_conversation(c, &a.id)).unwrap();
    assert_eq!(db.with(|c| store::get(c, &a.id)).unwrap_err().kind(), "notFound");
    let count: i64 = db
        .with(|c| Ok(c.query_row("SELECT COUNT(*) FROM assistant_messages", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(count, 0);

    let b = db
        .with(|c| store::create_conversation(c, Some(&p.id), "groq", "m"))
        .unwrap();
    db.with(|c| crate::projects::delete(c, &p.id)).unwrap();
    assert_eq!(db.with(|c| store::get(c, &b.id)).unwrap_err().kind(), "notFound");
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
