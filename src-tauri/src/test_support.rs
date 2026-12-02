//! Helpers shared by unit tests.

use crate::database::Db;
use crate::projects::{self, Project, ProjectInput};

pub fn project(db: &Db, dir: &std::path::Path, name: &str) -> Project {
    db.with(|c| {
        projects::create(
            c,
            &ProjectInput {
                name: name.into(),
                description: None,
                icon: None,
                color: None,
                cover_path: None,
                category: None,
                root_path: dir.to_string_lossy().into_owned(),
                status: None,
                tags: vec![],
            },
        )
    })
    .unwrap()
}
