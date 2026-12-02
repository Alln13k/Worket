# WORKET — Design

Status: approved by owner on 2026-12-02 ("je te fais confiance" — go with the recommended options).

## Intent

WORKET is a local-first Windows desktop app that is the first thing the user opens to start working on anything. It links each project to a real directory, keeps its notes / resources / memory ("Project DNA"), records what happened (timeline), and — most importantly — tells the user honestly where they left off and what to do next (session memory + resume screen). The goal: "you never truly lose track of a project again".

## Goals

- Projects: create, edit, duplicate, archive, restore, delete (metadata only — never the user's files unless explicitly asked), pin; linked to a real folder.
- Workspace per project: file tree, create/rename/move/copy/delete (to Recycle Bin), preview (text/code/images/markdown), search inside files, recent files, notes, resources/links, activity history.
- Open project folder in VS Code / Cursor / custom apps; open files with their default app. Editors are auto-detected; custom executable paths are configurable; clear error when an app is missing.
- Sessions: start/end automatically when a project workspace is opened/left or the app closes; record files opened, activity, duration, session notes, completed tasks, objectives, a user-written "next action", optional checkpoints. Resume screen on reopen, built only from recorded data.
- Activity timeline with debounced, filtered filesystem events (ignore `.git`, `node_modules`, `target`, build dirs, temp files).
- Global dashboard: pinned, recent, active projects, recent sessions, recent files, quick notes, quick create, global search.
- Project DNA: editable sections (why, purpose, technical decisions, problems, abandoned ideas, architecture, next steps). Empty by default — never generated.
- Settings: theme (system/light/dark), editors, ignore patterns, backups.
- Backups: automatic daily SQLite backup with rotation + manual backup/restore.
- Distribution: Windows NSIS `.exe` installer (+ MSI) built by GitHub Actions on `windows-latest`, published as GitHub Release.
- In-app updates: the app checks GitHub Releases (`latest.json`) for a newer version, downloads + installs it, then restarts (tauri-plugin-updater + tauri-plugin-process). Signed with a Tauri updater key.

## Non-goals

- No account, no cloud sync, no telemetry.
- No claim to restore an editor's internal state (open tabs inside VS Code etc.) — WORKET only records what it observed.
- No AI-generated project history.

## Anti-goals

- Template dashboard look (identical cards, gradient washes, ALL-CAPS eyebrows).
- Noisy timeline flooding the user with file events.
- Any operation that can silently destroy user files.

## Constraints

- Tauri 2, Rust, React + TypeScript, Vite, SQLite. No Electron.
- Development container is Linux: Rust and frontend are compiled/tested here; the Windows build and installer are produced by CI. Real Windows 11 verification is done by the owner.
- Repo `alln13k/worket` is public → updater endpoint can be the public GitHub "latest release" asset.

## Approaches considered

1. **Installer via GitHub Actions (picked).** `tauri-apps/tauri-action` on `windows-latest` builds NSIS + MSI, signs updater artifacts, uploads `latest.json`. Official and reliable.
2. Cross-compile from Linux with `cargo-xwin` — experimental, NSIS only, untestable here. Rejected.
3. Owner builds locally — works, but no automatic releases for the updater. Rejected as primary path.

Visual direction: Liquid Glass translated to the web (picked) — layered translucent materials via `backdrop-filter`, specular edge highlights, depth via layered shadows, plus native Windows 11 Mica behind the window (`window-vibrancy`). Public Liquid Glass skills target SwiftUI only, so they were not installed.

## Architecture

```
src-tauri/src/
  main.rs / lib.rs        app bootstrap, plugin registration, state
  error.rs                AppError (thiserror) → serialized to frontend {kind, message}
  database/               connection pool (r2d2-sqlite or Mutex<Connection>), migrations, backup
  projects/               CRUD, duplicate, archive, pin, tags, objectives
  filesystem/             safe path resolution (inside project root), tree listing, ops, preview, trash
  workspace/              watcher (notify + debounce), recent files
  applications/           editor detection (registry/known paths/PATH), launch without shell
  sessions/               start/end, checkpoints, resume summary
  activity/               event log + noise filtering
  notes/                  project notes + quick notes, resources/links
  project_dna/            DNA sections
  search/                 FTS5 over notes/DNA/projects + file-name/content search in project
  settings/               key/value settings
src/                      React app
  app/                    shell, router, providers, theme
  design/                 tokens.css, glass primitives
  components/             shared UI (Button, Glass panel, Dialog, Toast, Icon...)
  features/<module>/      pages + hooks per domain
  lib/ipc.ts              typed command wrappers (one place calling invoke)
  lib/types.ts            shared types mirroring Rust DTOs (serde camelCase)
```

Typed IPC: every Rust command returns DTOs with `#[serde(rename_all = "camelCase")]`; `src/lib/types.ts` mirrors them and `src/lib/ipc.ts` is the only place calling `invoke`. (Hand-maintained mirror rather than codegen to avoid an RC-only dependency; kept small and colocated.)

Data: SQLite at `%APPDATA%/com.worket.app/worket.db` (WAL), backups in `.../backups/`. Metadata never written into project folders.

## Schema (v1)

- `projects(id, name, description, icon, color, cover_path, category, root_path UNIQUE, status, pinned, archived_at, created_at, updated_at, last_opened_at)`
- `tags(id, name UNIQUE)`, `project_tags(project_id, tag_id)`
- `objectives(id, project_id, title, done, position, created_at, completed_at)`
- `notes(id, project_id NULL, title, body, pinned, session_id NULL, created_at, updated_at)` (+ FTS5 `notes_fts`)
- `resources(id, project_id, title, url, kind, created_at)`
- `dna_sections(project_id, section, body, updated_at)` PK(project_id, section) (+ FTS)
- `sessions(id, project_id, started_at, ended_at, duration_secs, summary, next_action)`
- `session_files(session_id, path, first_at, last_at, count)`
- `checkpoints(id, project_id, session_id, title, body, created_at)`
- `activity(id, project_id, kind, path, detail, created_at)`
- `recent_files(project_id, path, opened_at)` PK(project_id, path)
- `applications(id, name, kind, exe_path, args_template, detected, enabled)`
- `settings(key PRIMARY KEY, value)`

## Left to the builder

Exact visual tokens, copy, component breakdown, debounce timings, ignore defaults.
