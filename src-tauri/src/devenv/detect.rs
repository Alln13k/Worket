//! Manifest readers. Each ecosystem adds at most one component per folder.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value as Json;

use super::{scan_dirs, Component, Dependency, Environment, Framework, Runtime, Script};

/// Known frameworks: (dependency name, id, display name, docs, default port).
const NODE_FRAMEWORKS: &[(&str, &str, &str, &str, Option<u16>)] = &[
    (
        "@tauri-apps/cli",
        "tauri",
        "Tauri",
        "https://v2.tauri.app",
        None,
    ),
    (
        "@tauri-apps/api",
        "tauri",
        "Tauri",
        "https://v2.tauri.app",
        None,
    ),
    (
        "electron",
        "electron",
        "Electron",
        "https://www.electronjs.org/docs",
        None,
    ),
    (
        "@neutralinojs/lib",
        "neutralino",
        "Neutralino",
        "https://neutralino.js.org/docs",
        None,
    ),
    (
        "react-native",
        "react-native",
        "React Native",
        "https://reactnative.dev/docs",
        None,
    ),
    ("expo", "expo", "Expo", "https://docs.expo.dev", Some(8081)),
    (
        "next",
        "next",
        "Next.js",
        "https://nextjs.org/docs",
        Some(3000),
    ),
    ("nuxt", "nuxt", "Nuxt", "https://nuxt.com/docs", Some(3000)),
    (
        "@sveltejs/kit",
        "sveltekit",
        "SvelteKit",
        "https://svelte.dev/docs/kit",
        Some(5173),
    ),
    (
        "astro",
        "astro",
        "Astro",
        "https://docs.astro.build",
        Some(4321),
    ),
    (
        "@angular/core",
        "angular",
        "Angular",
        "https://angular.dev",
        Some(4200),
    ),
    (
        "@remix-run/react",
        "remix",
        "Remix",
        "https://remix.run/docs",
        Some(5173),
    ),
    (
        "@nestjs/core",
        "nestjs",
        "NestJS",
        "https://docs.nestjs.com",
        Some(3000),
    ),
    (
        "express",
        "express",
        "Express",
        "https://expressjs.com",
        Some(3000),
    ),
    (
        "fastify",
        "fastify",
        "Fastify",
        "https://fastify.dev/docs",
        Some(3000),
    ),
    ("react", "react", "React", "https://react.dev", None),
    ("vue", "vue", "Vue", "https://vuejs.org/guide", None),
    (
        "svelte",
        "svelte",
        "Svelte",
        "https://svelte.dev/docs",
        None,
    ),
    (
        "solid-js",
        "solid",
        "Solid",
        "https://docs.solidjs.com",
        None,
    ),
    ("vite", "vite", "Vite", "https://vite.dev/guide", Some(5173)),
    (
        "tailwindcss",
        "tailwind",
        "Tailwind CSS",
        "https://tailwindcss.com/docs",
        None,
    ),
];

const PY_FRAMEWORKS: &[(&str, &str, &str, &str, Option<u16>)] = &[
    (
        "django",
        "django",
        "Django",
        "https://docs.djangoproject.com",
        Some(8000),
    ),
    (
        "fastapi",
        "fastapi",
        "FastAPI",
        "https://fastapi.tiangolo.com",
        Some(8000),
    ),
    (
        "flask",
        "flask",
        "Flask",
        "https://flask.palletsprojects.com",
        Some(5000),
    ),
    (
        "streamlit",
        "streamlit",
        "Streamlit",
        "https://docs.streamlit.io",
        Some(8501),
    ),
];

const RUST_FRAMEWORKS: &[(&str, &str, &str, &str)] = &[
    ("tauri", "tauri", "Tauri", "https://v2.tauri.app"),
    ("axum", "axum", "Axum", "https://docs.rs/axum"),
    ("actix-web", "actix", "Actix Web", "https://actix.rs/docs"),
    ("bevy", "bevy", "Bevy", "https://bevyengine.org/learn"),
    ("leptos", "leptos", "Leptos", "https://book.leptos.dev"),
];

/// Framework order in the summary: the one that names the app first.
const SUMMARY_ORDER: &[&str] = &[
    "tauri",
    "electron",
    "neutralino",
    "react-native",
    "expo",
    "flutter",
    "unity",
    "godot",
    "bevy",
    "next",
    "nuxt",
    "sveltekit",
    "astro",
    "remix",
    "angular",
    "laravel",
    "django",
    "fastapi",
    "flask",
    "streamlit",
    "spring",
    "nestjs",
    "express",
    "fastify",
    "axum",
    "actix",
    "leptos",
    "react",
    "vue",
    "svelte",
    "solid",
    "vite",
];

const DESKTOP: &[&str] = &["tauri", "electron", "neutralino"];
const MOBILE: &[&str] = &["react-native", "expo", "flutter"];
const GAME: &[&str] = &["godot", "unity", "bevy"];
const WEB: &[&str] = &[
    "next",
    "nuxt",
    "sveltekit",
    "astro",
    "remix",
    "angular",
    "react",
    "vue",
    "svelte",
    "solid",
    "vite",
    "leptos",
];
const BACKEND: &[&str] = &[
    "django",
    "fastapi",
    "flask",
    "streamlit",
    "laravel",
    "spring",
    "nestjs",
    "express",
    "fastify",
    "axum",
    "actix",
];

fn read(p: &Path) -> Option<String> {
    // Manifests are small; refuse anything absurd.
    let meta = fs::metadata(p).ok()?;
    if !meta.is_file() || meta.len() > 2_000_000 {
        return None;
    }
    fs::read_to_string(p).ok()
}

fn exists(dir: &Path, name: &str) -> bool {
    dir.join(name).exists()
}

fn present(dir: &Path, names: &[&str]) -> Vec<String> {
    names
        .iter()
        .filter(|n| exists(dir, n))
        .map(|n| n.to_string())
        .collect()
}

fn dir_name(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn framework(id: &str, name: &str, version: Option<String>, docs: &str) -> Framework {
    Framework {
        id: id.into(),
        name: name.into(),
        version,
        docs: Some(docs.into()),
    }
}

fn script(name: &str, command: String, kind: &str, source: &str) -> Script {
    Script {
        name: name.into(),
        command,
        kind: kind.into(),
        source: source.into(),
    }
}

fn clean_version(v: &str) -> String {
    v.trim()
        .trim_start_matches(['^', '~', '=', 'v'])
        .trim()
        .to_string()
}

/// Lockfile in this folder or a parent up to the project root (monorepos).
fn find_up(root: &Path, dir: &Path, names: &[&str]) -> Option<(PathBuf, String)> {
    let mut cur = Some(dir);
    while let Some(d) = cur {
        for n in names {
            if d.join(n).exists() {
                return Some((d.to_path_buf(), n.to_string()));
            }
        }
        if d == root {
            break;
        }
        cur = d.parent();
    }
    None
}

// ---------------------------------------------------------------- node

fn script_kind(name: &str) -> &'static str {
    let n = name.to_ascii_lowercase();
    if n == "dev" || n == "start" || n == "serve" || n.starts_with("dev:") || n == "develop" {
        "dev"
    } else if n.starts_with("build") {
        "build"
    } else if n.starts_with("test") || n == "e2e" || n.starts_with("e2e:") || n == "coverage" {
        "test"
    } else if n.starts_with("lint") || n.starts_with("format") || n == "typecheck" || n == "check" {
        "lint"
    } else if n == "preview" {
        "preview"
    } else {
        "other"
    }
}

fn node(root: &Path, dir: &Path, rel: &str) -> Option<Component> {
    let raw = read(&dir.join("package.json"))?;
    let pkg: Json = serde_json::from_str(&raw).ok()?;
    let mut c = Component {
        id: "node".into(),
        path: rel.into(),
        name: pkg["name"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| dir_name(dir)),
        ..Default::default()
    };

    // Package manager: the packageManager field, then the lockfile.
    let declared = pkg["packageManager"]
        .as_str()
        .and_then(|s| s.split('@').next())
        .filter(|s| ["npm", "pnpm", "yarn", "bun"].contains(s))
        .map(str::to_string);
    let lock = find_up(
        root,
        dir,
        &[
            "pnpm-lock.yaml",
            "yarn.lock",
            "bun.lockb",
            "bun.lock",
            "package-lock.json",
        ],
    );
    let from_lock = lock.as_ref().map(|(_, n)| {
        match n.as_str() {
            "pnpm-lock.yaml" => "pnpm",
            "yarn.lock" => "yarn",
            "package-lock.json" => "npm",
            _ => "bun",
        }
        .to_string()
    });
    let pm = declared.or(from_lock).unwrap_or_else(|| "npm".into());
    c.install = Some(match pm.as_str() {
        "npm" if lock.as_ref().is_some_and(|(_, n)| n == "package-lock.json") => "npm ci".into(),
        other => format!("{other} install"),
    });
    c.package_manager = Some(pm.clone());

    let mut deps: Vec<Dependency> = vec![];
    for (key, dev) in [("dependencies", false), ("devDependencies", true)] {
        if let Some(obj) = pkg[key].as_object() {
            for (name, v) in obj {
                deps.push(Dependency {
                    name: name.clone(),
                    version: v.as_str().unwrap_or("").to_string(),
                    dev,
                });
            }
        }
    }
    let has = |n: &str| deps.iter().any(|d| d.name == n);

    for (dep, id, name, docs, port) in NODE_FRAMEWORKS {
        if has(dep) && !c.frameworks.iter().any(|f| f.id == *id) {
            let version = deps
                .iter()
                .find(|d| d.name == *dep)
                .map(|d| clean_version(&d.version));
            c.frameworks.push(framework(id, name, version, docs));
            if c.default_port.is_none() {
                c.default_port = *port;
            }
        }
    }
    for tool in [
        "vite",
        "webpack",
        "esbuild",
        "rollup",
        "turbo",
        "parcel",
        "typescript",
    ] {
        if has(tool) {
            c.build_tools.push(tool.into());
        }
    }

    let ts = has("typescript") || exists(dir, "tsconfig.json");
    c.languages
        .push(if ts { "TypeScript" } else { "JavaScript" }.into());

    if let Some(scripts) = pkg["scripts"].as_object() {
        for name in scripts.keys() {
            if name == "tauri" {
                c.scripts.push(script(
                    "tauri dev",
                    format!("{pm} run tauri dev"),
                    "dev",
                    "package.json",
                ));
                c.scripts.push(script(
                    "tauri build",
                    format!("{pm} run tauri build"),
                    "build",
                    "package.json",
                ));
                continue;
            }
            c.scripts.push(script(
                name,
                format!("{pm} run {name}"),
                script_kind(name),
                "package.json",
            ));
        }
    }

    let engines = pkg["engines"]["node"].as_str().map(str::to_string);
    c.runtimes.push(Runtime {
        name: "Node.js".into(),
        requirement: engines,
        program: "node".into(),
    });
    if pm == "bun" {
        c.runtimes.push(Runtime {
            name: "Bun".into(),
            requirement: None,
            program: "bun".into(),
        });
    }

    c.config_files = present(
        dir,
        &[
            "tsconfig.json",
            "vite.config.ts",
            "vite.config.js",
            "vite.config.mjs",
            "next.config.js",
            "next.config.mjs",
            "next.config.ts",
            "nuxt.config.ts",
            "svelte.config.js",
            "astro.config.mjs",
            "angular.json",
            "tailwind.config.js",
            "tailwind.config.ts",
            "postcss.config.js",
            "eslint.config.js",
            "eslint.config.mjs",
            ".eslintrc.json",
            ".prettierrc",
            "vitest.config.ts",
            "jest.config.js",
            "playwright.config.ts",
            "webpack.config.js",
            "electron-builder.yml",
            "pnpm-workspace.yaml",
            "turbo.json",
            ".nvmrc",
            ".env.example",
        ],
    );
    if c.frameworks.iter().any(|f| f.id == "next") {
        c.output_dir = Some(join_rel(rel, ".next"));
    } else if c.build_tools.iter().any(|t| t == "vite") {
        c.output_dir = Some(join_rel(rel, "dist"));
    }
    c.dependencies = deps;
    Some(c)
}

fn join_rel(rel: &str, name: &str) -> String {
    if rel.is_empty() {
        name.into()
    } else {
        format!("{rel}/{name}")
    }
}

// ---------------------------------------------------------------- rust

fn toml_deps(t: &toml::Table, key: &str, dev: bool, out: &mut Vec<Dependency>) {
    if let Some(tbl) = t.get(key).and_then(|v| v.as_table()) {
        for (name, v) in tbl {
            let version = v
                .as_str()
                .map(str::to_string)
                .or_else(|| {
                    v.get("version")
                        .and_then(|x| x.as_str())
                        .map(str::to_string)
                })
                .unwrap_or_else(|| {
                    if v.get("path").is_some() {
                        "local".into()
                    } else if v.get("git").is_some() {
                        "git".into()
                    } else if v.get("workspace").is_some() {
                        "workspace".into()
                    } else {
                        String::new()
                    }
                });
            out.push(Dependency {
                name: name.clone(),
                version,
                dev,
            });
        }
    }
}

fn rust(dir: &Path, rel: &str) -> Option<Component> {
    let raw = read(&dir.join("Cargo.toml"))?;
    let t: toml::Table = raw.parse().ok()?;
    let pkg = t.get("package").and_then(|v| v.as_table());
    let mut c = Component {
        id: "rust".into(),
        path: rel.into(),
        name: pkg
            .and_then(|p| p.get("name"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| dir_name(dir)),
        package_manager: Some("cargo".into()),
        install: Some("cargo fetch".into()),
        languages: vec!["Rust".into()],
        build_tools: vec!["cargo".into()],
        ..Default::default()
    };
    let mut deps = vec![];
    toml_deps(&t, "dependencies", false, &mut deps);
    toml_deps(&t, "dev-dependencies", true, &mut deps);
    toml_deps(&t, "build-dependencies", true, &mut deps);
    if let Some(ws) = t
        .get("workspace")
        .and_then(|w| w.get("dependencies"))
        .and_then(|v| v.as_table())
    {
        let mut tmp = toml::Table::new();
        tmp.insert("d".into(), toml::Value::Table(ws.clone()));
        toml_deps(&tmp, "d", false, &mut deps);
    }
    for (dep, id, name, docs) in RUST_FRAMEWORKS {
        if let Some(d) = deps.iter().find(|d| d.name == *dep) {
            c.frameworks
                .push(framework(id, name, Some(clean_version(&d.version)), docs));
        }
    }
    let is_tauri = exists(dir, "tauri.conf.json") || exists(dir, "Tauri.toml");
    let has_main = exists(dir, "src/main.rs") || t.get("bin").is_some();
    if has_main && !is_tauri {
        c.scripts
            .push(script("cargo run", "cargo run".into(), "dev", "Cargo.toml"));
    }
    if pkg.is_some() || t.get("workspace").is_some() {
        c.scripts.push(script(
            "cargo build",
            "cargo build --release".into(),
            "build",
            "Cargo.toml",
        ));
        c.scripts.push(script(
            "cargo test",
            "cargo test".into(),
            "test",
            "Cargo.toml",
        ));
        c.scripts.push(script(
            "cargo clippy",
            "cargo clippy --all-targets".into(),
            "lint",
            "Cargo.toml",
        ));
    }
    c.runtimes.push(Runtime {
        name: "Rust".into(),
        requirement: pkg
            .and_then(|p| p.get("rust-version"))
            .and_then(|v| v.as_str())
            .map(str::to_string),
        program: "cargo".into(),
    });
    c.config_files = present(
        dir,
        &[
            "tauri.conf.json",
            "Tauri.toml",
            "rust-toolchain.toml",
            "rust-toolchain",
            "rustfmt.toml",
            "clippy.toml",
            ".cargo/config.toml",
            "build.rs",
            "Cargo.lock",
        ],
    );
    c.output_dir = Some(if is_tauri {
        join_rel(rel, "target/release/bundle")
    } else {
        join_rel(rel, "target/release")
    });
    c.dependencies = deps;
    Some(c)
}

// ---------------------------------------------------------------- python

/// Splits a PEP 508 requirement ("Django>=5,<6; python_version>'3'") into name and spec.
fn pep508(line: &str) -> Option<(String, String)> {
    let line = line.split('#').next()?.trim();
    if line.is_empty() || line.starts_with('-') {
        return None;
    }
    let line = line.split(';').next()?.trim();
    let end = line
        .find(|ch: char| "<>=!~[ (@".contains(ch))
        .unwrap_or(line.len());
    let name = line[..end].trim();
    if name.is_empty() {
        return None;
    }
    let mut rest = line[end..].trim();
    if rest.starts_with('[') {
        rest = rest.split_once(']').map(|x| x.1).unwrap_or("").trim();
    }
    Some((
        name.to_string(),
        rest.trim_start_matches("==").trim().to_string(),
    ))
}

fn fastapi_module(dir: &Path) -> Option<String> {
    for cand in [
        "main.py",
        "app.py",
        "app/main.py",
        "src/main.py",
        "api/main.py",
        "src/app/main.py",
    ] {
        if let Some(text) = read(&dir.join(cand)) {
            if text.contains("FastAPI(") {
                let module = cand.trim_end_matches(".py").replace('/', ".");
                let var = text
                    .lines()
                    .find_map(|l| {
                        let (lhs, rhs) = l.split_once('=')?;
                        rhs.contains("FastAPI(").then(|| lhs.trim().to_string())
                    })
                    .filter(|v| v.chars().all(|ch| ch.is_alphanumeric() || ch == '_'))
                    .unwrap_or_else(|| "app".into());
                return Some(format!("{module}:{var}"));
            }
        }
    }
    None
}

fn python(dir: &Path, rel: &str) -> Option<Component> {
    let markers = [
        "pyproject.toml",
        "requirements.txt",
        "Pipfile",
        "setup.py",
        "manage.py",
    ];
    if !markers.iter().any(|m| exists(dir, m)) {
        return None;
    }
    let mut c = Component {
        id: "python".into(),
        path: rel.into(),
        name: dir_name(dir),
        languages: vec!["Python".into()],
        ..Default::default()
    };
    let mut deps = vec![];
    let mut requires_python = None;
    let mut poetry = false;
    if let Some(text) = read(&dir.join("requirements.txt")) {
        for l in text.lines() {
            if let Some((n, v)) = pep508(l) {
                deps.push(Dependency {
                    name: n,
                    version: v,
                    dev: false,
                });
            }
        }
    }
    if let Some(t) = read(&dir.join("pyproject.toml")).and_then(|r| r.parse::<toml::Table>().ok()) {
        if let Some(p) = t.get("project") {
            if let Some(n) = p.get("name").and_then(|v| v.as_str()) {
                c.name = n.to_string();
            }
            requires_python = p
                .get("requires-python")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            for v in p
                .get("dependencies")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
            {
                if let Some((n, ver)) = v.as_str().and_then(pep508) {
                    deps.push(Dependency {
                        name: n,
                        version: ver,
                        dev: false,
                    });
                }
            }
        }
        if let Some(po) = t.get("tool").and_then(|v| v.get("poetry")) {
            poetry = true;
            if let Some(tbl) = po.get("dependencies").and_then(|v| v.as_table()) {
                for (n, v) in tbl {
                    if n == "python" {
                        requires_python = v.as_str().map(str::to_string);
                        continue;
                    }
                    deps.push(Dependency {
                        name: n.clone(),
                        version: v
                            .as_str()
                            .or_else(|| v.get("version").and_then(|x| x.as_str()))
                            .unwrap_or("")
                            .to_string(),
                        dev: false,
                    });
                }
            }
        }
    }
    let pm = if exists(dir, "uv.lock") {
        "uv"
    } else if poetry || exists(dir, "poetry.lock") {
        "poetry"
    } else if exists(dir, "Pipfile") {
        "pipenv"
    } else {
        "pip"
    };
    c.package_manager = Some(pm.into());
    let run = match pm {
        "uv" => "uv run ",
        "poetry" => "poetry run ",
        "pipenv" => "pipenv run ",
        _ => "",
    };
    c.install = match pm {
        "uv" => Some("uv sync".into()),
        "poetry" => Some("poetry install".into()),
        "pipenv" => Some("pipenv install".into()),
        _ if exists(dir, "requirements.txt") => Some("pip install -r requirements.txt".into()),
        _ if exists(dir, "pyproject.toml") => Some("pip install -e .".into()),
        _ => None,
    };
    let has = |n: &str| deps.iter().any(|d| d.name.eq_ignore_ascii_case(n));
    for (dep, id, name, docs, port) in PY_FRAMEWORKS {
        let found = has(dep) || (*id == "django" && exists(dir, "manage.py"));
        if found {
            let version = deps
                .iter()
                .find(|d| d.name.eq_ignore_ascii_case(dep))
                .map(|d| clean_version(&d.version))
                .filter(|v| !v.is_empty());
            c.frameworks.push(framework(id, name, version, docs));
            if c.default_port.is_none() {
                c.default_port = *port;
            }
        }
    }
    if exists(dir, "manage.py") {
        c.scripts.push(script(
            "runserver",
            format!("{run}python manage.py runserver"),
            "dev",
            "manage.py",
        ));
    } else if has("fastapi") {
        if let Some(m) = fastapi_module(dir) {
            c.scripts.push(script(
                "uvicorn",
                format!("{run}uvicorn {m} --reload"),
                "dev",
                "FastAPI",
            ));
        }
    } else if has("flask") {
        c.scripts.push(script(
            "flask run",
            format!("{run}flask run"),
            "dev",
            "Flask",
        ));
    }
    if has("pytest") || exists(dir, "pytest.ini") || exists(dir, "conftest.py") {
        c.scripts
            .push(script("pytest", format!("{run}pytest"), "test", "pytest"));
    }
    if has("ruff") {
        c.scripts
            .push(script("ruff", format!("{run}ruff check ."), "lint", "ruff"));
    }
    c.runtimes.push(Runtime {
        name: "Python".into(),
        requirement: requires_python,
        program: "python".into(),
    });
    c.config_files = present(
        dir,
        &[
            "pyproject.toml",
            "setup.cfg",
            "tox.ini",
            "pytest.ini",
            ".python-version",
            "alembic.ini",
            "ruff.toml",
            "mypy.ini",
            ".env.example",
        ],
    );
    c.dependencies = deps;
    Some(c)
}

// ---------------------------------------------------------------- go

fn go(dir: &Path, rel: &str) -> Option<Component> {
    let text = read(&dir.join("go.mod"))?;
    let mut c = Component {
        id: "go".into(),
        path: rel.into(),
        name: text
            .lines()
            .find_map(|l| l.strip_prefix("module "))
            .map(|m| m.trim().rsplit('/').next().unwrap_or(m).to_string())
            .unwrap_or_else(|| dir_name(dir)),
        package_manager: Some("go".into()),
        install: Some("go mod download".into()),
        languages: vec!["Go".into()],
        build_tools: vec!["go".into()],
        ..Default::default()
    };
    let mut in_block = false;
    for l in text.lines() {
        let l = l.trim();
        if l.starts_with("require (") {
            in_block = true;
            continue;
        }
        if in_block && l == ")" {
            in_block = false;
            continue;
        }
        let spec = if in_block {
            Some(l)
        } else {
            l.strip_prefix("require ")
        };
        if let Some(spec) = spec {
            let mut parts = spec.split_whitespace();
            if let (Some(n), Some(v)) = (parts.next(), parts.next()) {
                if !n.starts_with("//") {
                    c.dependencies.push(Dependency {
                        name: n.into(),
                        version: v.into(),
                        dev: spec.contains("// indirect"),
                    });
                }
            }
        }
    }
    if c.dependencies
        .iter()
        .any(|d| d.name.contains("gin-gonic/gin"))
    {
        c.frameworks
            .push(framework("gin", "Gin", None, "https://gin-gonic.com/docs"));
        c.default_port = Some(8080);
    }
    if exists(dir, "main.go") {
        c.scripts
            .push(script("go run", "go run .".into(), "dev", "go.mod"));
    }
    c.scripts.push(script(
        "go build",
        "go build ./...".into(),
        "build",
        "go.mod",
    ));
    c.scripts
        .push(script("go test", "go test ./...".into(), "test", "go.mod"));
    c.runtimes.push(Runtime {
        name: "Go".into(),
        requirement: text
            .lines()
            .find_map(|l| l.trim().strip_prefix("go "))
            .map(|v| v.trim().to_string()),
        program: "go".into(),
    });
    c.config_files = present(dir, &["go.sum", ".golangci.yml", "Makefile"]);
    Some(c)
}

// ---------------------------------------------------------------- php / java / dotnet / dart

fn php(dir: &Path, rel: &str) -> Option<Component> {
    let raw = read(&dir.join("composer.json"))?;
    let pkg: Json = serde_json::from_str(&raw).ok()?;
    let mut c = Component {
        id: "php".into(),
        path: rel.into(),
        name: pkg["name"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| dir_name(dir)),
        package_manager: Some("composer".into()),
        install: Some("composer install".into()),
        languages: vec!["PHP".into()],
        ..Default::default()
    };
    for (key, dev) in [("require", false), ("require-dev", true)] {
        if let Some(obj) = pkg[key].as_object() {
            for (n, v) in obj {
                c.dependencies.push(Dependency {
                    name: n.clone(),
                    version: v.as_str().unwrap_or("").into(),
                    dev,
                });
            }
        }
    }
    if exists(dir, "artisan") {
        let v = c
            .dependencies
            .iter()
            .find(|d| d.name == "laravel/framework")
            .map(|d| clean_version(&d.version));
        c.frameworks.push(framework(
            "laravel",
            "Laravel",
            v,
            "https://laravel.com/docs",
        ));
        c.scripts.push(script(
            "artisan serve",
            "php artisan serve".into(),
            "dev",
            "artisan",
        ));
        c.default_port = Some(8000);
    }
    if let Some(obj) = pkg["scripts"].as_object() {
        for name in obj.keys() {
            c.scripts.push(script(
                name,
                format!("composer run-script {name}"),
                script_kind(name),
                "composer.json",
            ));
        }
    }
    c.runtimes.push(Runtime {
        name: "PHP".into(),
        requirement: pkg["require"]["php"].as_str().map(str::to_string),
        program: "php".into(),
    });
    c.config_files = present(dir, &["phpunit.xml", ".env.example", "artisan"]);
    Some(c)
}

fn wrapper(dir: &Path, name: &str, fallback: &str) -> String {
    if exists(dir, name)
        || exists(dir, &format!("{name}.cmd"))
        || exists(dir, &format!("{name}.bat"))
    {
        if cfg!(windows) {
            name.to_string()
        } else {
            format!("./{name}")
        }
    } else {
        fallback.to_string()
    }
}

fn java(dir: &Path, rel: &str) -> Option<Component> {
    let maven = exists(dir, "pom.xml");
    let gradle = exists(dir, "build.gradle") || exists(dir, "build.gradle.kts");
    if !maven && !gradle {
        return None;
    }
    let manifest = if maven {
        read(&dir.join("pom.xml"))
    } else {
        read(&dir.join("build.gradle")).or_else(|| read(&dir.join("build.gradle.kts")))
    }
    .unwrap_or_default();
    let kotlin = exists(dir, "build.gradle.kts") || manifest.contains("kotlin");
    let mut c = Component {
        id: "java".into(),
        path: rel.into(),
        name: dir_name(dir),
        languages: vec![if kotlin { "Kotlin" } else { "Java" }.into()],
        ..Default::default()
    };
    let spring = manifest.contains("spring-boot");
    if spring {
        c.frameworks.push(framework(
            "spring",
            "Spring Boot",
            None,
            "https://docs.spring.io/spring-boot",
        ));
        c.default_port = Some(8080);
    }
    if maven {
        let mvn = wrapper(dir, "mvnw", "mvn");
        c.package_manager = Some("maven".into());
        c.build_tools.push("maven".into());
        c.install = Some(format!("{mvn} dependency:resolve"));
        if spring {
            c.scripts.push(script(
                "spring-boot:run",
                format!("{mvn} spring-boot:run"),
                "dev",
                "pom.xml",
            ));
        }
        c.scripts.push(script(
            "package",
            format!("{mvn} package"),
            "build",
            "pom.xml",
        ));
        c.scripts
            .push(script("test", format!("{mvn} test"), "test", "pom.xml"));
        c.output_dir = Some(join_rel(rel, "target"));
    } else {
        let gw = wrapper(dir, "gradlew", "gradle");
        c.package_manager = Some("gradle".into());
        c.build_tools.push("gradle".into());
        if spring {
            c.scripts.push(script(
                "bootRun",
                format!("{gw} bootRun"),
                "dev",
                "build.gradle",
            ));
        }
        c.scripts.push(script(
            "build",
            format!("{gw} build"),
            "build",
            "build.gradle",
        ));
        c.scripts
            .push(script("test", format!("{gw} test"), "test", "build.gradle"));
        c.output_dir = Some(join_rel(rel, "build"));
    }
    c.runtimes.push(Runtime {
        name: "Java".into(),
        requirement: None,
        program: "java".into(),
    });
    Some(c)
}

fn dotnet(dir: &Path, rel: &str) -> Option<Component> {
    let projects: Vec<String> = fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".csproj") || n.ends_with(".fsproj") || n.ends_with(".sln"))
        .collect();
    if projects.is_empty() {
        return None;
    }
    let fsharp = projects.iter().any(|p| p.ends_with(".fsproj"));
    let mut c = Component {
        id: "dotnet".into(),
        path: rel.into(),
        name: projects[0]
            .rsplit_once('.')
            .map(|x| x.0.to_string())
            .unwrap_or_default(),
        package_manager: Some("nuget".into()),
        install: Some("dotnet restore".into()),
        languages: vec![if fsharp { "F#" } else { "C#" }.into()],
        build_tools: vec!["dotnet".into()],
        config_files: projects,
        ..Default::default()
    };
    c.scripts
        .push(script("dotnet run", "dotnet run".into(), "dev", ".NET"));
    c.scripts.push(script(
        "dotnet build",
        "dotnet build".into(),
        "build",
        ".NET",
    ));
    c.scripts
        .push(script("dotnet test", "dotnet test".into(), "test", ".NET"));
    c.runtimes.push(Runtime {
        name: ".NET".into(),
        requirement: None,
        program: "dotnet".into(),
    });
    Some(c)
}

fn dart(dir: &Path, rel: &str) -> Option<Component> {
    let text = read(&dir.join("pubspec.yaml"))?;
    let flutter = text.lines().any(|l| l.trim_start().starts_with("flutter:"));
    let tool = if flutter { "flutter" } else { "dart" };
    let mut c = Component {
        id: "dart".into(),
        path: rel.into(),
        name: text
            .lines()
            .find_map(|l| l.strip_prefix("name:"))
            .map(|n| n.trim().to_string())
            .unwrap_or_else(|| dir_name(dir)),
        package_manager: Some("pub".into()),
        install: Some(format!("{tool} pub get")),
        languages: vec!["Dart".into()],
        ..Default::default()
    };
    if flutter {
        c.frameworks.push(framework(
            "flutter",
            "Flutter",
            None,
            "https://docs.flutter.dev",
        ));
        c.scripts.push(script(
            "flutter run",
            "flutter run".into(),
            "dev",
            "pubspec.yaml",
        ));
        c.scripts.push(script(
            "flutter test",
            "flutter test".into(),
            "test",
            "pubspec.yaml",
        ));
    } else {
        c.scripts
            .push(script("dart run", "dart run".into(), "dev", "pubspec.yaml"));
        c.scripts.push(script(
            "dart test",
            "dart test".into(),
            "test",
            "pubspec.yaml",
        ));
    }
    c.runtimes.push(Runtime {
        name: if flutter { "Flutter" } else { "Dart" }.into(),
        requirement: None,
        program: tool.into(),
    });
    Some(c)
}

// ---------------------------------------------------------------- engines

fn godot(dir: &Path, rel: &str) -> Option<Component> {
    let text = read(&dir.join("project.godot"))?;
    let name = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("config/name="))
        .map(|n| n.trim_matches('"').to_string())
        .unwrap_or_else(|| dir_name(dir));
    let version = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("config/features=PackedStringArray("))
        .and_then(|s| s.split('"').nth(1))
        .map(str::to_string);
    Some(Component {
        id: "godot".into(),
        path: rel.into(),
        name,
        languages: vec!["GDScript".into()],
        frameworks: vec![framework(
            "godot",
            "Godot",
            version,
            "https://docs.godotengine.org",
        )],
        config_files: vec!["project.godot".into()],
        ..Default::default()
    })
}

fn unity(dir: &Path, rel: &str) -> Option<Component> {
    let text = read(&dir.join("ProjectSettings/ProjectVersion.txt"))?;
    if !dir.join("Assets").is_dir() {
        return None;
    }
    let version = text
        .lines()
        .find_map(|l| l.strip_prefix("m_EditorVersion:"))
        .map(|v| v.trim().to_string());
    Some(Component {
        id: "unity".into(),
        path: rel.into(),
        name: dir_name(dir),
        languages: vec!["C#".into()],
        frameworks: vec![framework(
            "unity",
            "Unity",
            version,
            "https://docs.unity3d.com",
        )],
        config_files: vec!["ProjectSettings/ProjectVersion.txt".into()],
        ..Default::default()
    })
}

// ---------------------------------------------------------------- docker

/// Top-level keys under `services:` in a Compose file.
fn compose_services(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut inside = false;
    let mut indent: Option<usize> = None;
    for line in text.lines() {
        let trimmed = line.trim_end();
        let body = trimmed.trim_start();
        if body.is_empty() || body.starts_with('#') {
            continue;
        }
        let ind = trimmed.len() - body.len();
        if ind == 0 {
            inside = body == "services:";
            indent = None;
            continue;
        }
        if !inside {
            continue;
        }
        let level = *indent.get_or_insert(ind);
        if ind == level {
            if let Some(name) = body.strip_suffix(':') {
                out.push(name.trim_matches(['"', '\'']).to_string());
            }
        }
    }
    out
}

fn docker(dir: &Path, rel: &str) -> Option<Component> {
    let compose = [
        "compose.yaml",
        "compose.yml",
        "docker-compose.yml",
        "docker-compose.yaml",
    ]
    .into_iter()
    .find(|n| exists(dir, n));
    let dockerfile = exists(dir, "Dockerfile");
    if compose.is_none() && !dockerfile {
        return None;
    }
    let mut c = Component {
        id: "docker".into(),
        path: rel.into(),
        name: dir_name(dir),
        build_tools: vec!["docker".into()],
        config_files: present(
            dir,
            &[
                "Dockerfile",
                "compose.yaml",
                "compose.yml",
                "docker-compose.yml",
                "docker-compose.yaml",
                ".dockerignore",
            ],
        ),
        ..Default::default()
    };
    if let Some(file) = compose {
        c.services = compose_services(&read(&dir.join(file)).unwrap_or_default());
        c.scripts.push(script(
            "compose up",
            "docker compose up".into(),
            "dev",
            file,
        ));
        c.scripts.push(script(
            "compose build",
            "docker compose build".into(),
            "build",
            file,
        ));
        c.scripts.push(script(
            "compose down",
            "docker compose down".into(),
            "other",
            file,
        ));
    } else {
        let tag: String = c
            .name
            .to_ascii_lowercase()
            .chars()
            .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
            .collect();
        c.scripts.push(script(
            "docker build",
            format!("docker build -t {tag} ."),
            "build",
            "Dockerfile",
        ));
    }
    c.runtimes.push(Runtime {
        name: "Docker".into(),
        requirement: None,
        program: "docker".into(),
    });
    Some(c)
}

// ---------------------------------------------------------------- assembly

type Reader = fn(&Path, &str) -> Option<Component>;

pub fn detect(root: &Path) -> Environment {
    let readers: [Reader; 9] = [rust, python, go, php, java, dotnet, dart, godot, unity];
    let mut components = vec![];
    for rel in scan_dirs(root) {
        let dir = if rel.is_empty() {
            root.to_path_buf()
        } else {
            root.join(&rel)
        };
        if let Some(c) = node(root, &dir, &rel) {
            components.push(c);
        }
        for r in readers {
            if let Some(c) = r(&dir, &rel) {
                components.push(c);
            }
        }
        if let Some(c) = docker(&dir, &rel) {
            components.push(c);
        }
    }
    if components.is_empty() && exists(root, "index.html") {
        components.push(Component {
            id: "static".into(),
            name: dir_name(root),
            languages: vec!["HTML".into()],
            config_files: vec!["index.html".into()],
            ..Default::default()
        });
    }
    assemble(components)
}

fn assemble(components: Vec<Component>) -> Environment {
    let mut ids: Vec<&str> = components
        .iter()
        .flat_map(|c| c.frameworks.iter().map(|f| f.id.as_str()))
        .collect();
    ids.sort_by_key(|id| {
        SUMMARY_ORDER
            .iter()
            .position(|x| x == id)
            .unwrap_or(usize::MAX)
    });
    ids.dedup();
    let any = |set: &[&str]| ids.iter().any(|i| set.contains(i));
    let only = |id: &str| !components.is_empty() && components.iter().all(|c| c.id == id);
    let has_main = components.iter().any(|c| {
        c.scripts
            .iter()
            .any(|s| s.kind == "dev" && (c.id == "rust" || c.id == "go" || c.id == "dotnet"))
    });
    let kind = if components.is_empty() {
        "unknown"
    } else if only("static") {
        "static"
    } else if any(DESKTOP) {
        "desktop"
    } else if any(MOBILE) {
        "mobile"
    } else if any(GAME) {
        "game"
    } else if any(WEB) {
        "web"
    } else if any(BACKEND) {
        "backend"
    } else if only("docker") {
        "container"
    } else if has_main {
        "cli"
    } else {
        "library"
    };

    let mut languages: Vec<String> = vec![];
    for c in &components {
        for l in &c.languages {
            if !languages.contains(l) {
                languages.push(l.clone());
            }
        }
    }

    let names: BTreeMap<&str, &str> = components
        .iter()
        .flat_map(|c| {
            c.frameworks
                .iter()
                .map(|f| (f.id.as_str(), f.name.as_str()))
        })
        .collect();
    let major: Vec<&str> = ids
        .iter()
        .filter(|i| SUMMARY_ORDER.contains(i))
        .filter_map(|i| names.get(i).copied())
        .collect();
    let label = kind_label(kind);
    let summary = match major.split_first() {
        Some((first, rest)) if !rest.is_empty() => {
            format!("{label} {first} · {}", rest.join(" + "))
        }
        Some((first, _)) => format!("{label} {first}"),
        None if !languages.is_empty() => format!("{label} · {}", languages.join(", ")),
        None => label.to_string(),
    };

    let confidence = if components.is_empty() {
        "low"
    } else if !major.is_empty()
        || components
            .iter()
            .any(|c| c.id != "static" && !c.scripts.is_empty())
    {
        "high"
    } else {
        "medium"
    };

    Environment {
        kind: kind.into(),
        summary,
        confidence: confidence.into(),
        languages,
        components,
        detected_at: String::new(),
        corrected: false,
    }
}

pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "desktop" => "Application de bureau",
        "web" => "Application web",
        "mobile" => "Application mobile",
        "backend" => "Service backend",
        "library" => "Bibliothèque",
        "cli" => "Outil en ligne de commande",
        "game" => "Jeu",
        "static" => "Site statique",
        "container" => "Conteneurs Docker",
        _ => "Projet non reconnu",
    }
}
