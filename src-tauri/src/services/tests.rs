use serde_json::json;

use super::*;
use crate::database::Db;
use crate::test_support::project;

fn lnk(provider: &str) -> Link {
    Link {
        id: "l1".into(),
        project_id: "p".into(),
        provider: provider.into(),
        target_id: "t".into(),
        target_name: "t".into(),
        target_url: None,
        created_at: String::new(),
    }
}

#[test]
fn vercel_deployments_keep_provider_state() {
    let v = json!({"deployments": [
        {"uid": "dpl_1", "url": "app-abc.vercel.app", "readyState": "READY", "createdAt": 1764759600000i64,
         "target": "production", "inspectorUrl": "https://vercel.com/x/dpl_1",
         "meta": {"githubCommitMessage": "fix: paiement", "githubCommitRef": "main"}},
        {"uid": "dpl_2", "url": "app-def.vercel.app", "state": "ERROR", "created": 1764759000000i64},
        {"uid": "dpl_3", "readyState": "BUILDING", "createdAt": 1764759000000i64},
        {"url": "no-id"}
    ]});
    let d = parse_vercel(&lnk("vercel"), &v);
    assert_eq!(d.len(), 3);
    assert_eq!(d[0].state, "ready");
    assert_eq!(d[0].raw_state, "READY");
    assert_eq!(d[0].url.as_deref(), Some("https://app-abc.vercel.app"));
    assert_eq!(d[0].message.as_deref(), Some("fix: paiement"));
    assert_eq!(d[0].environment.as_deref(), Some("production"));
    assert!(d[0].created_at.starts_with("2025-12-03"));
    assert_eq!(d[1].state, "error");
    assert_eq!(d[2].state, "building");
}

#[test]
fn netlify_and_unknown_states() {
    let v = json!([
        {"id": "d1", "state": "ready", "deploy_ssl_url": "https://d1--site.netlify.app",
         "admin_url": "https://app.netlify.com/sites/site", "created_at": "2026-12-01T10:00:00Z",
         "title": "Mise à jour", "branch": "main", "context": "production"},
        {"id": "d2", "state": "error", "error_message": "Build script returned non-zero exit code: 2"},
        {"id": "d3", "state": "enqueued"},
        {"id": "d4", "state": "something-new"}
    ]);
    let d = parse_netlify(&lnk("netlify"), &v);
    assert_eq!(
        d.iter().map(|x| x.state.as_str()).collect::<Vec<_>>(),
        vec!["ready", "error", "queued", "unknown"]
    );
    assert_eq!(
        d[0].dashboard_url.as_deref(),
        Some("https://app.netlify.com/sites/site/deploys/d1")
    );
    assert!(d[1].error.as_deref().unwrap().contains("exit code: 2"));
}

#[test]
fn github_runs_need_a_success_conclusion_to_be_ready() {
    let v = json!({"workflow_runs": [
        {"id": 1, "status": "completed", "conclusion": "success", "name": "Deploy", "head_branch": "main",
         "display_title": "feat: x", "html_url": "https://github.com/a/b/actions/runs/1", "created_at": "2026-12-01T10:00:00Z"},
        {"id": 2, "status": "completed", "conclusion": "failure"},
        {"id": 3, "status": "in_progress", "conclusion": null},
        {"id": 4, "status": "completed", "conclusion": "neutral"}
    ]});
    let d = parse_github(&lnk("github"), &v);
    assert_eq!(
        d.iter().map(|x| x.state.as_str()).collect::<Vec<_>>(),
        vec!["ready", "error", "building", "unknown"]
    );
    assert_eq!(d[0].message.as_deref(), Some("feat: x"));
}

#[test]
fn targets_and_accounts() {
    let t = parse_targets(
        "vercel",
        &json!({"projects": [{"id": "prj_1", "name": "shop"}]}),
    );
    assert_eq!(
        t,
        vec![Target {
            id: "prj_1".into(),
            name: "shop".into(),
            url: None
        }]
    );
    let t = parse_targets(
        "github",
        &json!([{"full_name": "a/b", "html_url": "https://github.com/a/b"}]),
    );
    assert_eq!(t[0].id, "a/b");
    assert_eq!(
        parse_account("vercel", &json!({"user": {"username": "ada"}})),
        "ada"
    );
    assert_eq!(parse_account("github", &json!({"login": "ada"})), "ada");
    assert_eq!(parse_account("netlify", &json!({})), "compte connecté");
}

#[test]
fn links_are_unique_per_target() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let p = project(&db, dir.path(), "A");
    let target = Target {
        id: "prj_1".into(),
        name: "shop".into(),
        url: None,
    };
    let a = db.with(|c| link(c, &p.id, "vercel", &target)).unwrap();
    let renamed = Target {
        name: "shop-2".into(),
        ..target.clone()
    };
    let b = db
        .with(|c| super::link(c, &p.id, "vercel", &renamed))
        .unwrap();
    assert_eq!(a.id, b.id);
    assert_eq!(b.target_name, "shop-2");
    assert!(db
        .with(|c| super::link(c, &p.id, "heroku", &target))
        .is_err());
    db.with(|c| unlink(c, &a.id)).unwrap();
    assert!(db.with(|c| links(c, &p.id)).unwrap().is_empty());
}
