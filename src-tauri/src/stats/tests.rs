use super::*;
use crate::database::Db;
use crate::test_support::project;
use rusqlite::params;
use tempfile::tempdir;

#[test]
fn week_counts_sessions_tasks_and_ideas() {
    let db = Db::open_in_memory().unwrap();
    let dir = tempdir().unwrap();
    let p = project(&db, dir.path(), "Atelier");
    db.with(|c| {
        // Two hours today, one hour two days ago, and an old session that must not count.
        for (start, end) in [
            ("-0 days", 7200),
            ("-2 days", 3600),
            ("-20 days", 3600),
        ] {
            c.execute(
                "INSERT INTO sessions(id, project_id, started_at, ended_at, last_active_at)
                 VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?3, 'start of day', '+8 hours'),
                         strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?3, 'start of day', '+8 hours', ?4),
                         strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?3, 'start of day', '+8 hours', ?4))",
                params![crate::database::new_id(), p.id, start, format!("+{end} seconds")],
            )?;
        }
        Ok(())
    })
    .unwrap();
    let t = db
        .with(|c| {
            crate::tasks::create(
                c,
                &crate::tasks::TaskInput {
                    title: "Fini".into(),
                    ..Default::default()
                },
            )
        })
        .unwrap();
    db.with(|c| crate::tasks::set_status(c, &t.id, "done"))
        .unwrap();
    db.with(|c| {
        crate::ideas::create(
            c,
            &crate::ideas::IdeaInput {
                title: "Idée".into(),
                ..Default::default()
            },
        )
    })
    .unwrap();

    let w = db.with(week).unwrap();
    assert_eq!(w.sessions, 2);
    assert_eq!(w.session_secs, 3 * 3600);
    assert_eq!(w.tasks_done, 1);
    assert_eq!(w.ideas_added, 1);
    assert_eq!(w.days.len(), 7);
    assert_eq!(w.days[6].secs, 7200, "last entry is today");
    assert_eq!(w.days[4].secs, 3600);
}
