use super::*;
use crate::database::Db;
use crate::test_support::project;
use tempfile::tempdir;

fn idea(title: &str) -> IdeaInput {
    IdeaInput {
        title: title.into(),
        ..Default::default()
    }
}

#[test]
fn create_list_and_filter() {
    let db = Db::open_in_memory().unwrap();
    let a = db
        .with(|c| {
            create(
                c,
                &IdeaInput {
                    title: "  Appli de recettes  ".into(),
                    body: "Scanner le frigo".into(),
                    tags: vec!["cuisine".into()],
                    potential: Some(3),
                    ..Default::default()
                },
            )
        })
        .unwrap();
    assert_eq!(a.title, "Appli de recettes");
    assert_eq!(a.status, "new");
    assert_eq!(a.potential, 3);
    assert_eq!(a.tags, vec!["cuisine"]);
    let b = db.with(|c| create(c, &idea("Podcast"))).unwrap();
    db.with(|c| set_status(c, &b.id, "dropped")).unwrap();

    let open = db.with(|c| list(c, &IdeaFilter::default())).unwrap();
    assert_eq!(open.len(), 1, "dropped ideas are hidden by default");
    let all = db
        .with(|c| {
            list(
                c,
                &IdeaFilter {
                    include_closed: true,
                    ..Default::default()
                },
            )
        })
        .unwrap();
    assert_eq!(all.len(), 2);
    let found = db
        .with(|c| {
            list(
                c,
                &IdeaFilter {
                    query: Some("frigo".into()),
                    ..Default::default()
                },
            )
        })
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, a.id);
}

#[test]
fn validation() {
    let db = Db::open_in_memory().unwrap();
    assert!(db.with(|c| create(c, &idea("   "))).is_err());
    assert!(db.with(|c| create(c, &idea(&"x".repeat(301)))).is_err());
    let bad = IdeaInput {
        title: "Ok".into(),
        potential: Some(9),
        ..Default::default()
    };
    assert!(db.with(|c| create(c, &bad)).is_err());
    let i = db.with(|c| create(c, &idea("Ok"))).unwrap();
    assert!(db.with(|c| set_status(c, &i.id, "converted")).is_err());
    assert!(db.with(|c| set_status(c, &i.id, "nope")).is_err());
}

#[test]
fn pinned_first_and_update_keeps_conversion() {
    let db = Db::open_in_memory().unwrap();
    let a = db.with(|c| create(c, &idea("A"))).unwrap();
    let _b = db.with(|c| create(c, &idea("B"))).unwrap();
    db.with(|c| set_pinned(c, &a.id, true)).unwrap();
    let l = db.with(|c| list(c, &IdeaFilter::default())).unwrap();
    assert_eq!(l[0].id, a.id);
    let u = db
        .with(|c| {
            update(
                c,
                &a.id,
                &IdeaInput {
                    title: "A2".into(),
                    body: "plus".into(),
                    status: Some("exploring".into()),
                    ..Default::default()
                },
            )
        })
        .unwrap();
    assert_eq!(u.title, "A2");
    assert_eq!(u.status, "exploring");
    assert!(u.pinned);
}

#[test]
fn convert_to_project_keeps_the_text() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let i = db
        .with(|c| {
            create(
                c,
                &IdeaInput {
                    title: "Jeu de cartes".into(),
                    body: "Un deckbuilder coopératif.\n\nDétails longs ici.".into(),
                    tags: vec!["jeu".into()],
                    ..Default::default()
                },
            )
        })
        .unwrap();
    let (converted, p) = db
        .with(|c| to_project(c, &i.id, &dir.path().to_string_lossy()))
        .unwrap();
    assert_eq!(p.name, "Jeu de cartes");
    assert_eq!(p.description.as_deref(), Some("Un deckbuilder coopératif."));
    assert_eq!(p.tags, vec!["jeu"]);
    assert_eq!(converted.status, "converted");
    assert_eq!(converted.converted_kind.as_deref(), Some("project"));
    assert_eq!(converted.converted_id.as_deref(), Some(p.id.as_str()));
    assert_eq!(converted.converted_name.as_deref(), Some("Jeu de cartes"));
    let notes = db.with(|c| crate::notes::list(c, Some(&p.id), 10)).unwrap();
    assert!(notes.iter().any(|n| n.body.contains("Détails longs ici.")));
    // Converting twice is refused.
    assert!(db
        .with(|c| to_project(c, &i.id, &dir.path().to_string_lossy()))
        .is_err());
}

#[test]
fn convert_to_task_and_survive_project_removal() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "Atelier");
    let i = db
        .with(|c| {
            create(
                c,
                &IdeaInput {
                    title: "Mode sombre".into(),
                    body: "Pour le soir".into(),
                    project_id: Some(p.id.clone()),
                    ..Default::default()
                },
            )
        })
        .unwrap();
    assert_eq!(i.project_name.as_deref(), Some("Atelier"));
    let (converted, t) = db.with(|c| to_task(c, &i.id, Some(&p.id))).unwrap();
    assert_eq!(t.title, "Mode sombre");
    assert_eq!(t.notes.as_deref(), Some("Pour le soir"));
    assert_eq!(converted.converted_kind.as_deref(), Some("task"));
    db.with(|c| crate::projects::delete(c, &p.id)).unwrap();
    let after = db.with(|c| get(c, &i.id)).unwrap();
    assert_eq!(after.project_id, None, "the idea outlives its project");
    assert_eq!(after.converted_name, None, "the task went with the project");
}

#[test]
fn idea_tags_survive_prune() {
    let db = Db::open_in_memory().unwrap();
    let i = db
        .with(|c| {
            create(
                c,
                &IdeaInput {
                    title: "Tagged".into(),
                    tags: vec!["rare".into()],
                    ..Default::default()
                },
            )
        })
        .unwrap();
    db.with(crate::projects::prune_tags).unwrap();
    assert_eq!(db.with(|c| get(c, &i.id)).unwrap().tags, vec!["rare"]);
    db.with(|c| delete(c, &i.id)).unwrap();
    assert!(db.with(|c| get(c, &i.id)).is_err());
}
