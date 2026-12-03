//! Versioned schema migrations, tracked with `PRAGMA user_version`.

use rusqlite::Connection;

use crate::error::AppResult;

const MIGRATIONS: &[&str] = &[
    // v1 — initial schema
    r#"
    CREATE TABLE projects (
        id              TEXT PRIMARY KEY,
        name            TEXT NOT NULL,
        description     TEXT,
        icon            TEXT,
        color           TEXT,
        cover_path      TEXT,
        category        TEXT,
        root_path       TEXT NOT NULL UNIQUE,
        status          TEXT NOT NULL DEFAULT 'active',
        pinned          INTEGER NOT NULL DEFAULT 0,
        archived_at     TEXT,
        created_at      TEXT NOT NULL,
        updated_at      TEXT NOT NULL,
        last_opened_at  TEXT
    );

    CREATE TABLE tags (
        id   INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL UNIQUE COLLATE NOCASE
    );

    CREATE TABLE project_tags (
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        tag_id     INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
        PRIMARY KEY (project_id, tag_id)
    );

    CREATE TABLE objectives (
        id           TEXT PRIMARY KEY,
        project_id   TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        title        TEXT NOT NULL,
        done         INTEGER NOT NULL DEFAULT 0,
        position     INTEGER NOT NULL DEFAULT 0,
        created_at   TEXT NOT NULL,
        completed_at TEXT
    );
    CREATE INDEX idx_objectives_project ON objectives(project_id, position);

    CREATE TABLE sessions (
        id            TEXT PRIMARY KEY,
        project_id    TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        started_at    TEXT NOT NULL,
        ended_at      TEXT,
        last_active_at TEXT NOT NULL,
        summary       TEXT,
        next_action   TEXT
    );
    CREATE INDEX idx_sessions_project ON sessions(project_id, started_at DESC);

    CREATE TABLE session_files (
        session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
        path       TEXT NOT NULL,
        first_at   TEXT NOT NULL,
        last_at    TEXT NOT NULL,
        count      INTEGER NOT NULL DEFAULT 1,
        PRIMARY KEY (session_id, path)
    );

    CREATE TABLE checkpoints (
        id         TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        session_id TEXT REFERENCES sessions(id) ON DELETE SET NULL,
        title      TEXT NOT NULL,
        body       TEXT,
        created_at TEXT NOT NULL
    );

    CREATE TABLE notes (
        id         TEXT PRIMARY KEY,
        project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
        session_id TEXT REFERENCES sessions(id) ON DELETE SET NULL,
        title      TEXT NOT NULL DEFAULT '',
        body       TEXT NOT NULL DEFAULT '',
        pinned     INTEGER NOT NULL DEFAULT 0,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );
    CREATE INDEX idx_notes_project ON notes(project_id, updated_at DESC);

    CREATE VIRTUAL TABLE notes_fts USING fts5(title, body, content='notes', content_rowid='rowid', tokenize='unicode61 remove_diacritics 2');
    CREATE TRIGGER notes_ai AFTER INSERT ON notes BEGIN
        INSERT INTO notes_fts(rowid, title, body) VALUES (new.rowid, new.title, new.body);
    END;
    CREATE TRIGGER notes_ad AFTER DELETE ON notes BEGIN
        INSERT INTO notes_fts(notes_fts, rowid, title, body) VALUES ('delete', old.rowid, old.title, old.body);
    END;
    CREATE TRIGGER notes_au AFTER UPDATE ON notes BEGIN
        INSERT INTO notes_fts(notes_fts, rowid, title, body) VALUES ('delete', old.rowid, old.title, old.body);
        INSERT INTO notes_fts(rowid, title, body) VALUES (new.rowid, new.title, new.body);
    END;

    CREATE TABLE resources (
        id         TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        title      TEXT NOT NULL,
        url        TEXT NOT NULL,
        kind       TEXT NOT NULL DEFAULT 'link',
        created_at TEXT NOT NULL
    );

    CREATE TABLE dna_sections (
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        section    TEXT NOT NULL,
        body       TEXT NOT NULL DEFAULT '',
        updated_at TEXT NOT NULL,
        PRIMARY KEY (project_id, section)
    );
    CREATE VIRTUAL TABLE dna_fts USING fts5(body, content='dna_sections', content_rowid='rowid', tokenize='unicode61 remove_diacritics 2');
    CREATE TRIGGER dna_ai AFTER INSERT ON dna_sections BEGIN
        INSERT INTO dna_fts(rowid, body) VALUES (new.rowid, new.body);
    END;
    CREATE TRIGGER dna_ad AFTER DELETE ON dna_sections BEGIN
        INSERT INTO dna_fts(dna_fts, rowid, body) VALUES ('delete', old.rowid, old.body);
    END;
    CREATE TRIGGER dna_au AFTER UPDATE ON dna_sections BEGIN
        INSERT INTO dna_fts(dna_fts, rowid, body) VALUES ('delete', old.rowid, old.body);
        INSERT INTO dna_fts(rowid, body) VALUES (new.rowid, new.body);
    END;

    CREATE TABLE activity (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        kind       TEXT NOT NULL,
        path       TEXT,
        detail     TEXT,
        created_at TEXT NOT NULL
    );
    CREATE INDEX idx_activity_project ON activity(project_id, id DESC);

    CREATE TABLE recent_files (
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        path       TEXT NOT NULL,
        opened_at  TEXT NOT NULL,
        PRIMARY KEY (project_id, path)
    );

    CREATE TABLE applications (
        id         TEXT PRIMARY KEY,
        name       TEXT NOT NULL,
        kind       TEXT NOT NULL,
        exe_path   TEXT NOT NULL,
        args       TEXT NOT NULL DEFAULT '["{path}"]',
        detected   INTEGER NOT NULL DEFAULT 0,
        enabled    INTEGER NOT NULL DEFAULT 1,
        position   INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    "#,
    // v2 — assistant conversations
    r#"
    CREATE TABLE assistant_conversations (
        id         TEXT PRIMARY KEY,
        project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
        provider   TEXT NOT NULL,
        model      TEXT NOT NULL,
        title      TEXT NOT NULL,
        pending    TEXT,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );
    CREATE INDEX assistant_conversations_project ON assistant_conversations(project_id, updated_at);

    CREATE TABLE assistant_messages (
        conversation_id TEXT NOT NULL REFERENCES assistant_conversations(id) ON DELETE CASCADE,
        seq             INTEGER NOT NULL,
        role            TEXT NOT NULL,
        raw             TEXT NOT NULL,
        created_at      TEXT NOT NULL,
        PRIMARY KEY (conversation_id, seq)
    );
    "#,
    // v3 — tasks, project priority / deadline / favourite
    r#"
    ALTER TABLE projects ADD COLUMN priority TEXT NOT NULL DEFAULT 'normal';
    ALTER TABLE projects ADD COLUMN deadline TEXT;
    ALTER TABLE projects ADD COLUMN favorite INTEGER NOT NULL DEFAULT 0;

    CREATE TABLE tasks (
        id               TEXT PRIMARY KEY,
        project_id       TEXT REFERENCES projects(id) ON DELETE CASCADE,
        parent_id        TEXT REFERENCES tasks(id) ON DELETE CASCADE,
        title            TEXT NOT NULL,
        notes            TEXT,
        status           TEXT NOT NULL DEFAULT 'todo',
        priority         TEXT NOT NULL DEFAULT 'normal',
        due_date         TEXT,
        start_date       TEXT,
        recurrence       TEXT,
        estimate_min     INTEGER,
        spent_secs       INTEGER NOT NULL DEFAULT 0,
        timer_started_at TEXT,
        depends_on       TEXT REFERENCES tasks(id) ON DELETE SET NULL,
        position         REAL NOT NULL DEFAULT 0,
        created_at       TEXT NOT NULL,
        updated_at       TEXT NOT NULL,
        completed_at     TEXT
    );
    CREATE INDEX tasks_project ON tasks(project_id, status);
    CREATE INDEX tasks_parent ON tasks(parent_id);
    CREATE INDEX tasks_due ON tasks(due_date) WHERE status != 'done';

    CREATE TABLE task_tags (
        task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
        tag_id  INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
        PRIMARY KEY (task_id, tag_id)
    );

    CREATE VIRTUAL TABLE tasks_fts USING fts5(title, notes, content='tasks', content_rowid='rowid', tokenize='unicode61 remove_diacritics 2');
    CREATE TRIGGER tasks_ai AFTER INSERT ON tasks BEGIN
        INSERT INTO tasks_fts(rowid, title, notes) VALUES (new.rowid, new.title, coalesce(new.notes, ''));
    END;
    CREATE TRIGGER tasks_ad AFTER DELETE ON tasks BEGIN
        INSERT INTO tasks_fts(tasks_fts, rowid, title, notes) VALUES ('delete', old.rowid, old.title, coalesce(old.notes, ''));
    END;
    CREATE TRIGGER tasks_au AFTER UPDATE OF title, notes ON tasks BEGIN
        INSERT INTO tasks_fts(tasks_fts, rowid, title, notes) VALUES ('delete', old.rowid, old.title, coalesce(old.notes, ''));
        INSERT INTO tasks_fts(rowid, title, notes) VALUES (new.rowid, new.title, coalesce(new.notes, ''));
    END;
    "#,
    // v4 — ideas inbox
    r#"
    CREATE TABLE ideas (
        id             TEXT PRIMARY KEY,
        title          TEXT NOT NULL,
        body           TEXT NOT NULL DEFAULT '',
        status         TEXT NOT NULL DEFAULT 'new',
        potential      INTEGER NOT NULL DEFAULT 0,
        project_id     TEXT REFERENCES projects(id) ON DELETE SET NULL,
        converted_kind TEXT,
        converted_id   TEXT,
        pinned         INTEGER NOT NULL DEFAULT 0,
        created_at     TEXT NOT NULL,
        updated_at     TEXT NOT NULL
    );
    CREATE INDEX ideas_status ON ideas(status, updated_at);

    CREATE TABLE idea_tags (
        idea_id TEXT NOT NULL REFERENCES ideas(id) ON DELETE CASCADE,
        tag_id  INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
        PRIMARY KEY (idea_id, tag_id)
    );

    CREATE VIRTUAL TABLE ideas_fts USING fts5(title, body, content='ideas', content_rowid='rowid', tokenize='unicode61 remove_diacritics 2');
    CREATE TRIGGER ideas_ai AFTER INSERT ON ideas BEGIN
        INSERT INTO ideas_fts(rowid, title, body) VALUES (new.rowid, new.title, new.body);
    END;
    CREATE TRIGGER ideas_ad AFTER DELETE ON ideas BEGIN
        INSERT INTO ideas_fts(ideas_fts, rowid, title, body) VALUES ('delete', old.rowid, old.title, old.body);
    END;
    CREATE TRIGGER ideas_au AFTER UPDATE OF title, body ON ideas BEGIN
        INSERT INTO ideas_fts(ideas_fts, rowid, title, body) VALUES ('delete', old.rowid, old.title, old.body);
        INSERT INTO ideas_fts(rowid, title, body) VALUES (new.rowid, new.title, new.body);
    END;
    "#,
    // v5: developer workspace — detected environment cache, process runs,
    // launch profiles.
    r#"
    CREATE TABLE project_env (
        project_id  TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
        fingerprint TEXT NOT NULL,
        data        TEXT NOT NULL,
        override    TEXT,
        detected_at TEXT NOT NULL
    );

    CREATE TABLE process_runs (
        id          TEXT PRIMARY KEY,
        project_id  TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        profile_id  TEXT,
        name        TEXT NOT NULL,
        command     TEXT NOT NULL,
        cwd         TEXT NOT NULL,
        kind        TEXT NOT NULL DEFAULT 'other',
        pid         INTEGER,
        status      TEXT NOT NULL DEFAULT 'running',
        exit_code   INTEGER,
        port        INTEGER,
        output_dir  TEXT,
        log_tail    TEXT NOT NULL DEFAULT '',
        restarts    INTEGER NOT NULL DEFAULT 0,
        started_at  TEXT NOT NULL,
        ended_at    TEXT
    );
    CREATE INDEX process_runs_project ON process_runs(project_id, started_at);

    CREATE TABLE launch_profiles (
        id          TEXT PRIMARY KEY,
        project_id  TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        name        TEXT NOT NULL,
        steps       TEXT NOT NULL DEFAULT '[]',
        is_default  INTEGER NOT NULL DEFAULT 0,
        created_at  TEXT NOT NULL,
        updated_at  TEXT NOT NULL
    );
    CREATE INDEX launch_profiles_project ON launch_profiles(project_id);
    "#,
    // v6: snippet library (global when project_id is NULL).
    r#"
    CREATE TABLE snippets (
        id          TEXT PRIMARY KEY,
        project_id  TEXT REFERENCES projects(id) ON DELETE CASCADE,
        title       TEXT NOT NULL,
        language    TEXT NOT NULL DEFAULT '',
        body        TEXT NOT NULL,
        description TEXT NOT NULL DEFAULT '',
        uses        INTEGER NOT NULL DEFAULT 0,
        created_at  TEXT NOT NULL,
        updated_at  TEXT NOT NULL
    );
    CREATE INDEX snippets_project ON snippets(project_id, updated_at);
    "#,
    // v7: links between a project and its hosting / CI targets. No secrets here:
    // tokens live in the OS credential vault.
    r#"
    CREATE TABLE project_services (
        id          TEXT PRIMARY KEY,
        project_id  TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        provider    TEXT NOT NULL,
        target_id   TEXT NOT NULL,
        target_name TEXT NOT NULL,
        target_url  TEXT,
        created_at  TEXT NOT NULL,
        UNIQUE(project_id, provider, target_id)
    );
    "#,
    // v8: links the user draws between graph elements (ids like "p:<project>").
    r#"
    CREATE TABLE graph_links (
        id         TEXT PRIMARY KEY,
        source     TEXT NOT NULL,
        target     TEXT NOT NULL,
        label      TEXT,
        created_at TEXT NOT NULL
    );
    "#,
];

pub const LATEST_VERSION: i64 = MIGRATIONS.len() as i64;

pub fn run(conn: &Connection) -> AppResult<()> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate() {
        let version = i as i64 + 1;
        if version <= current {
            continue;
        }
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
        log::info!("database migrated to v{version}");
    }
    Ok(())
}
