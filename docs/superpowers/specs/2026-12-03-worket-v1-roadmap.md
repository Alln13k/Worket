# Worket 1.0 — developer workspace roadmap

The owner asked for the dashboard widgets (stage 3, option "fixed grid"), the
"Advanced Workspace" expansion (environment detection, runner, launch profiles,
builds, automation, graph, deployments, services, history, snippets, AI) and a
premium UI pass, then a 1.0 release. This file is the working ledger.

## Audit (what 1.0 builds on)

- Tasks, ideas, global search, palette 2.0 (0.3 / 0.4 work, shipped on the branch).
- Assistant: providers, keys in Windows Credential Manager (`keyring`), tools
  with Apply/Refuse. New tools plug into `assistant/tools.rs`.
- No process management yet: the runner is new. `applications/` already opens
  editors; `filesystem/` already resolves paths inside a project root.
- No Git integration yet (the "GitHub integration" prompt was never received):
  1.0 adds a read-only local Git panel through the installed `git`.
- HTTP: `reqwest` with rustls is available for provider APIs.

## Order and dependencies

1. Dashboard widgets: show/hide, reorder, normal/wide, saved in settings.
2. Environment detection (`devenv/`): manifests → type, frameworks, languages,
   package manager (from lockfiles), scripts, config files, build tools,
   confidence; manual override; cached and refreshed when manifests change.
   Tech stack view with dependencies and versions, documentation links.
3. Runner (`runner/`): real child processes, stdout/stderr streamed as events,
   PID, start time, exit code, stop = process tree (taskkill /T on Windows),
   no duplicate launches, port detection from output, port-in-use check,
   cleanup on exit. Commands come only from detection or user configuration.
4. Launch profiles: several processes, order/parallel, depends-on, ready
   detection (port or output text), health URL, restart policy. Stop in reverse
   order, only own processes.
5. Builds: build scripts run through the runner, recorded with duration, exit
   code, output folder; history per project.
6. Workflows: saved project commands and multi-step sequences (sequential or
   parallel), each step shown before running; destructive commands confirmed.
7. Git panel (read-only): branch, status, recent commits.
8. Snippets library with highlighting, favourites, languages, import/export.
9. History: unified timeline (activity, sessions, tasks, ideas, builds,
   commits) + named snapshots (metadata only) and snapshot comparison.
10. Services hub: services per project and environment, public config vs
    secrets in the OS keychain, never sent to the AI, reachability test.
11. Deployments: Vercel and Netlify through their official APIs with a token
    stored in the keychain; status, history, logs, redeploy; failure → task or AI.
12. Graph: SVG force layout, zoom/pan/drag, filters, search, focus, views
    (global, project, knowledge, dependency), manual links.
13. AI: read tools for environment, processes, builds, git, snippets; proposing
    a command goes through Apply/Refuse with the exact command shown.
14. UI pass: control system (buttons, inputs, segmented, menus), crisp text,
    1440p density, focus rings, reduced motion.
15. 1.0.0: versions, release notes, release workflow.

## Rules

- Nothing runs without a click; the command is always visible first.
- Never kill a process Worket did not start.
- Secrets never reach SQLite, logs, backups, the webview or the AI.
- Migrations only add.

## Progress

(updated as each part lands)
