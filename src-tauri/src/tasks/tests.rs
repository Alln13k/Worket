use super::*;
use crate::database::Db;
use crate::test_support::project;
use tempfile::tempdir;

fn input(project_id: Option<&str>, title: &str) -> TaskInput {
    TaskInput {
        project_id: project_id.map(str::to_string),
        title: title.into(),
        ..Default::default()
    }
}

fn setup() -> (Db, tempfile::TempDir, String) {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "Atelier");
    (db, dir, p.id)
}

#[test]
fn create_list_and_subtasks() {
    let (db, _d, pid) = setup();
    let mut i = input(Some(&pid), "  Écrire le plan  ");
    i.priority = Some("high".into());
    i.due_date = Some("2026-12-10".into());
    i.tags = vec!["doc".into(), " doc ".into(), "v1".into()];
    let t = db.with(|c| create(c, &i)).unwrap();
    assert_eq!(t.title, "Écrire le plan");
    assert_eq!(t.status, "todo");
    assert_eq!(t.priority, "high");
    assert_eq!(t.project_name.as_deref(), Some("Atelier"));
    assert_eq!(t.tags, vec!["doc", "v1"]);

    let mut s = input(Some(&pid), "Sous-tâche");
    s.parent_id = Some(t.id.clone());
    let sub = db.with(|c| create(c, &s)).unwrap();
    db.with(|c| set_status(c, &sub.id, "done")).unwrap();
    let t = db.with(|c| get(c, &t.id)).unwrap();
    assert_eq!((t.subtasks_done, t.subtasks_total), (1, 1));

    let top = db
        .with(|c| {
            list(
                c,
                &TaskFilter {
                    project_id: Some(pid.clone()),
                    ..Default::default()
                },
            )
        })
        .unwrap();
    assert_eq!(top.len(), 1, "subtasks are not listed at the top level");
    let subs = db
        .with(|c| {
            list(
                c,
                &TaskFilter {
                    parent_id: Some(t.id.clone()),
                    include_done: true,
                    ..Default::default()
                },
            )
        })
        .unwrap();
    assert_eq!(subs.len(), 1);

    // A task without project (personal).
    let perso = db
        .with(|c| create(c, &input(None, "Appeler le comptable")))
        .unwrap();
    assert!(perso.project_id.is_none());
    let all = db.with(|c| list(c, &TaskFilter::default())).unwrap();
    assert_eq!(all.len(), 2);
}

#[test]
fn validation() {
    let (db, dir, pid) = setup();
    assert!(db.with(|c| create(c, &input(Some(&pid), "   "))).is_err());
    let mut i = input(Some(&pid), "x");
    i.priority = Some("urgent".into());
    assert!(db.with(|c| create(c, &i)).is_err());
    let mut i = input(Some(&pid), "x");
    i.due_date = Some("10/12/2026".into());
    assert!(db.with(|c| create(c, &i)).is_err());
    let mut i = input(Some(&pid), "x");
    i.recurrence = Some("yearly-ish".into());
    assert!(db.with(|c| create(c, &i)).is_err());
    let mut i = input(Some(&pid), "x");
    i.estimate_min = Some(-5);
    assert!(db.with(|c| create(c, &i)).is_err());

    // Parent must be in the same project.
    let other_dir = dir.path().join("b");
    std::fs::create_dir(&other_dir).unwrap();
    let other = project(&db, &other_dir, "Autre");
    let parent = db
        .with(|c| create(c, &input(Some(&other.id), "parent")))
        .unwrap();
    let mut i = input(Some(&pid), "enfant");
    i.parent_id = Some(parent.id.clone());
    assert!(db.with(|c| create(c, &i)).is_err());

    // A task cannot depend on itself.
    let t = db.with(|c| create(c, &input(Some(&pid), "t"))).unwrap();
    let mut i = input(Some(&pid), "t");
    i.depends_on = Some(t.id.clone());
    assert!(db.with(|c| update(c, &t.id, &i)).is_err());
}

#[test]
fn done_sets_completed_and_recurring_task_comes_back() {
    let (db, _d, pid) = setup();
    let mut i = input(Some(&pid), "Revue hebdo");
    i.recurrence = Some("weekly".into());
    i.due_date = Some("2026-12-03".into());
    let t = db.with(|c| create(c, &i)).unwrap();
    let mut s = input(Some(&pid), "Vérifier les mails");
    s.parent_id = Some(t.id.clone());
    db.with(|c| create(c, &s)).unwrap();

    let done = db.with(|c| set_status(c, &t.id, "done")).unwrap();
    assert!(done.completed_at.is_some());
    let open = db
        .with(|c| {
            list(
                c,
                &TaskFilter {
                    project_id: Some(pid.clone()),
                    ..Default::default()
                },
            )
        })
        .unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].title, "Revue hebdo");
    assert_eq!(open[0].due_date.as_deref(), Some("2026-12-10"));
    assert_eq!(open[0].recurrence.as_deref(), Some("weekly"));
    assert_eq!(open[0].subtasks_total, 1, "checklist is copied");
    assert_eq!(open[0].subtasks_done, 0);

    // Reopening clears the completion date.
    let again = db.with(|c| set_status(c, &t.id, "todo")).unwrap();
    assert!(again.completed_at.is_none());
}

#[test]
fn monthly_recurrence_keeps_end_of_month() {
    assert_eq!(
        next_due("2026-01-31", "monthly").as_deref(),
        Some("2026-02-28")
    );
    assert_eq!(
        next_due("2026-12-31", "daily").as_deref(),
        Some("2027-01-01")
    );
}

#[test]
fn move_between_columns_and_order() {
    let (db, _d, pid) = setup();
    let a = db.with(|c| create(c, &input(Some(&pid), "A"))).unwrap();
    let b = db.with(|c| create(c, &input(Some(&pid), "B"))).unwrap();
    let cc = db.with(|c| create(c, &input(Some(&pid), "C"))).unwrap();
    // C before A in "todo".
    db.with(|c| move_task(c, &cc.id, "todo", Some(&a.id)))
        .unwrap();
    let order: Vec<String> = db
        .with(|c| {
            list(
                c,
                &TaskFilter {
                    project_id: Some(pid.clone()),
                    ..Default::default()
                },
            )
        })
        .unwrap()
        .into_iter()
        .map(|t| t.title)
        .collect();
    assert_eq!(order, ["C", "A", "B"]);
    // B to "doing" at the end.
    let moved = db.with(|c| move_task(c, &b.id, "doing", None)).unwrap();
    assert_eq!(moved.status, "doing");
}

#[test]
fn timer_adds_time_and_done_stops_it() {
    let (db, _d, pid) = setup();
    let t = db.with(|c| create(c, &input(Some(&pid), "Coder"))).unwrap();
    db.with(|c| timer_start(c, &t.id)).unwrap();
    db.with(|c| {
        c.execute(
            "UPDATE tasks SET timer_started_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-90 seconds') WHERE id=?1",
            [&t.id],
        )?;
        Ok(())
    })
    .unwrap();
    let t1 = db.with(|c| timer_stop(c, &t.id)).unwrap();
    assert!(t1.timer_started_at.is_none());
    assert!((89..=95).contains(&t1.spent_secs), "{}", t1.spent_secs);
    db.with(|c| timer_start(c, &t.id)).unwrap();
    let t2 = db.with(|c| set_status(c, &t.id, "done")).unwrap();
    assert!(t2.timer_started_at.is_none());
}

#[test]
fn dependency_blocks_until_done() {
    let (db, _d, pid) = setup();
    let a = db.with(|c| create(c, &input(Some(&pid), "A"))).unwrap();
    let mut i = input(Some(&pid), "B");
    i.depends_on = Some(a.id.clone());
    let b = db.with(|c| create(c, &i)).unwrap();
    assert!(b.blocked);
    db.with(|c| set_status(c, &a.id, "done")).unwrap();
    assert!(!db.with(|c| get(c, &b.id)).unwrap().blocked);
}

#[test]
fn filters_due_and_search() {
    let (db, _d, pid) = setup();
    let mut i = input(Some(&pid), "Facturer le client");
    i.due_date = Some("2026-12-01".into());
    db.with(|c| create(c, &i)).unwrap();
    let mut i = input(Some(&pid), "Préparer la démo");
    i.due_date = Some("2026-12-20".into());
    i.notes = Some("avec les maquettes".into());
    db.with(|c| create(c, &i)).unwrap();
    let due = db
        .with(|c| {
            list(
                c,
                &TaskFilter {
                    due_before: Some("2026-12-05".into()),
                    ..Default::default()
                },
            )
        })
        .unwrap();
    assert_eq!(due.len(), 1);
    // Partial words and accents.
    let hits = db
        .with(|c| {
            list(
                c,
                &TaskFilter {
                    query: Some("prepar maq".into()),
                    ..Default::default()
                },
            )
        })
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].title, "Préparer la démo");
}

#[test]
fn delete_removes_subtasks_and_project_tags_survive() {
    let (db, _d, pid) = setup();
    let mut i = input(Some(&pid), "Parent");
    i.tags = vec!["urgent".into()];
    let t = db.with(|c| create(c, &i)).unwrap();
    let mut s = input(Some(&pid), "Enfant");
    s.parent_id = Some(t.id.clone());
    db.with(|c| create(c, &s)).unwrap();

    // Saving a project without tags must not delete the task's tags.
    let p = db.with(|c| crate::projects::get(c, &pid)).unwrap();
    db.with(|c| {
        crate::projects::update(
            c,
            &pid,
            &crate::projects::ProjectInput {
                name: p.name.clone(),
                description: None,
                icon: None,
                color: None,
                cover_path: None,
                category: None,
                root_path: p.root_path.clone(),
                status: None,
                tags: vec![],
            },
        )
    })
    .unwrap();
    assert_eq!(db.with(|c| get(c, &t.id)).unwrap().tags, vec!["urgent"]);

    db.with(|c| delete(c, &t.id)).unwrap();
    let n: i64 = db
        .with(|c| Ok(c.query_row("SELECT COUNT(*) FROM tasks", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(n, 0);
}

#[test]
fn project_progress_and_priority() {
    let (db, _d, pid) = setup();
    let a = db.with(|c| create(c, &input(Some(&pid), "A"))).unwrap();
    db.with(|c| create(c, &input(Some(&pid), "B"))).unwrap();
    db.with(|c| set_status(c, &a.id, "done")).unwrap();
    let p = db.with(|c| crate::projects::get(c, &pid)).unwrap();
    assert_eq!((p.tasks_done, p.tasks_total), (1, 2));
    assert_eq!(p.priority, "normal");
    let p = db
        .with(|c| crate::projects::set_priority(c, &pid, "critical"))
        .unwrap();
    assert_eq!(p.priority, "critical");
    assert!(db
        .with(|c| crate::projects::set_priority(c, &pid, "max"))
        .is_err());
    let p = db
        .with(|c| crate::projects::set_favorite(c, &pid, true))
        .unwrap();
    assert!(p.favorite);
    let p = db
        .with(|c| crate::projects::set_deadline(c, &pid, Some("2027-01-15")))
        .unwrap();
    assert_eq!(p.deadline.as_deref(), Some("2027-01-15"));
}
