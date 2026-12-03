# Worket — expansion roadmap (from 0.2 to 1.0)

The owner asked to turn Worket into a personal operating system for projects:
projects, tasks, knowledge, ideas, productivity, files, Git and an AI assistant,
in one coherent local-first desktop app. This file records the audit and the
order in which the work ships. Each stage leaves the app working and releasable.

## Audit: what already exists (0.2.0, not released yet)

| Area | Exists | Where |
|---|---|---|
| Projects | name, description, icon, colour, cover, category, tags, fixed statuses (idea/active/paused/done), pinned, archive/restore, duplicate, relink, last opened | `projects/`, migration v1 |
| Objectives | per project, done/undone | `projects/objectives.rs` |
| Sessions | start/end, heartbeat, files touched, summary, next step, checkpoints, resume screen, close guard, crash recovery | `sessions/`, `ResumeScreen` |
| Notes | quick notes + project notes, pinned, FTS search | `notes/` |
| Resources | links and files per project, open in browser/app | `notes/resources.rs` |
| Project DNA | 7 sections, FTS | `project_dna/` |
| Activity | timeline of file and session events, file watcher | `activity/`, `workspace/watcher.rs` |
| Files | explorer, preview, create/rename/move/copy/trash, search by name and content | `filesystem/` |
| Applications | VS Code/Cursor/etc. detection, open project or file in editor | `applications/` |
| Search | Ctrl+K palette over projects, notes, DNA | `search/`, `CommandPalette.tsx` |
| Backups | daily automatic, manual, restore, rotation | `database/backup.rs` |
| Settings | themes (8 + custom), light/dark, macOS-style window buttons, ignore list, default editor, updates | `settings/` |
| Updater | GitHub releases, in-app install and restart | `features/updater` |
| AI assistant | 8 providers, keys in Windows Credential Manager, 6 read tools + 11 write tools with Apply/Refuse, streamed loop, history per project (Rust side done, panel in progress) | `assistant/` |

Database: SQLite, migrations by `PRAGMA user_version` (v1 base, v2 assistant). FTS5 for notes and DNA.

## Gaps against the request

Missing: project priority, deadlines, milestones, progress, dependencies, templates, custom statuses, favourites, health; the whole task system (subtasks, checklists, recurrence, estimates, time spent, kanban/list/calendar/timeline, My Work); ideas inbox; Git; dashboard widgets; pomodoro/focus/pause/statistics; note folders, tags, wiki links, backlinks, graph; global resource library; notifications; export/import; density, animation, startup and shortcut settings; contextual AI actions and AI access to tasks/ideas.

## Order of work

Each stage: migration if needed (never destructive), Rust services with tests, commands, typed IPC, UI, assistant tools for the new data, then CI gates and a release the owner can install.

0. **0.2.0: finish the assistant.** Panel (robot button + Ctrl+J), Apply/Refuse card, Settings → Assistant IA, contextual actions ("Résume ce projet", "Que faire ensuite ?", "Travail inachevé", "Fais le point", "Feuille de route", "Explique l'architecture", "Problèmes potentiels"), drafts in the end-session dialog.
1. **0.3.0: tasks and project management.** Migration v3: `tasks` (parent for subtasks/checklists, status todo/doing/done, priority, due date, recurrence, estimate, time spent, notes, position), task tags, project priority/deadline/favourite, milestones, project dependencies. Project Tasks tab (list + kanban), global "Mon travail" page, quick task from Ctrl+K, progress and health on projects, assistant tools for tasks.
2. **0.4.0: ideas and command centre.** Ideas inbox with statuses and convert-to-project, AI "analyse this idea". Palette 2.0: actions (create project/task/note/idea, start session, open page, recent files) and search over tasks, ideas, sessions, activity, resources with prefix matching.
3. **0.5.0: dashboard 2.0 and project overview.** Widgets (session, today's tasks, deadlines, pinned/recent/active projects, activity, quick notes, ideas, week stats) that can be shown/hidden, reordered and sized, saved in settings. Overview answering what / where / what changed / needs attention / next. Calendar and timeline task views.
4. **0.6.0: sessions and productivity.** Pause/resume, session objectives, pomodoro with set durations, focus mode, end-of-session summary (worked on, completed, left, next), daily/weekly statistics page.
5. **0.7.0: knowledge.** Note folders, tags, favourites, `[[wiki links]]`, backlinks, light graph of projects/notes/ideas; global resource library (categories, tags, descriptions, snippets, links to tasks/notes).
6. **0.8.0: Git, notifications, data safety, settings.** Read-only Git panel (branch, last/recent commits, changes) via the installed `git`; in-app notification centre plus Windows notifications for deadlines, overdue tasks, milestones and reminders (global and per project); JSON export/import; density, animations, startup, default project folder, shortcut list; project templates.

## Rules that hold in every stage

- Never drop or rewrite user data; migrations only add.
- AI never changes or deletes anything without an explicit click.
- Git stays read-only.
- Backups and restores never touch project folders.
- No new dependency unless the platform needs it (Windows notifications are the only one planned).
