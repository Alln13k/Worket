use super::*;
use std::fs;
use tempfile::tempdir;

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

fn script<'a>(c: &'a Component, name: &str) -> &'a Script {
    c.scripts
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no script {name}: {:?}", c.scripts))
}

#[test]
fn vite_react_with_pnpm() {
    let d = tempdir().unwrap();
    write(
        d.path(),
        "package.json",
        r#"{"name":"shop","scripts":{"dev":"vite","build":"tsc && vite build","test":"vitest","lint":"eslint ."},
            "dependencies":{"react":"^19.0.0"},"devDependencies":{"vite":"^7.1.0","typescript":"^5.9.0"},
            "engines":{"node":">=20"}}"#,
    );
    write(d.path(), "pnpm-lock.yaml", "lockfileVersion: '9.0'");
    write(d.path(), "vite.config.ts", "export default {}");
    let env = detect(d.path());
    let c = &env.components[0];
    assert_eq!(c.path, "");
    assert_eq!(c.package_manager.as_deref(), Some("pnpm"));
    assert!(c.frameworks.iter().any(|f| f.id == "react"));
    assert!(c.frameworks.iter().any(|f| f.id == "vite"));
    assert!(c.languages.contains(&"TypeScript".to_string()));
    assert_eq!(script(c, "dev").command, "pnpm run dev");
    assert_eq!(script(c, "dev").kind, "dev");
    assert_eq!(script(c, "build").kind, "build");
    assert_eq!(script(c, "test").kind, "test");
    assert_eq!(c.install.as_deref(), Some("pnpm install"));
    assert!(c.config_files.contains(&"vite.config.ts".to_string()));
    assert!(c
        .runtimes
        .iter()
        .any(|r| r.name == "Node.js" && r.requirement.as_deref() == Some(">=20")));
    assert_eq!(c.default_port, Some(5173));
    assert_eq!(env.confidence, "high");
    assert!(env.summary.contains("Vite"), "{}", env.summary);
}

#[test]
fn npm_lockfile_means_npm_ci_and_package_manager_field_wins() {
    let d = tempdir().unwrap();
    write(
        d.path(),
        "package.json",
        r#"{"scripts":{"start":"node server.js"},"dependencies":{"express":"4"}}"#,
    );
    write(d.path(), "package-lock.json", "{}");
    let c = &detect(d.path()).components[0];
    assert_eq!(c.install.as_deref(), Some("npm ci"));
    assert_eq!(script(c, "start").command, "npm run start");
    assert!(c.frameworks.iter().any(|f| f.id == "express"));

    let d = tempdir().unwrap();
    write(
        d.path(),
        "package.json",
        r#"{"packageManager":"yarn@4.1.0","scripts":{"dev":"next dev"},"dependencies":{"next":"15"}}"#,
    );
    let c = &detect(d.path()).components[0];
    assert_eq!(c.package_manager.as_deref(), Some("yarn"));
    assert_eq!(script(c, "dev").command, "yarn run dev");
    assert_eq!(c.default_port, Some(3000));
}

#[test]
fn tauri_app_has_two_components() {
    let d = tempdir().unwrap();
    write(
        d.path(),
        "package.json",
        r#"{"scripts":{"dev":"vite","tauri":"tauri"},"dependencies":{"react":"19","@tauri-apps/api":"2"},"devDependencies":{"@tauri-apps/cli":"2","vite":"7"}}"#,
    );
    write(d.path(), "package-lock.json", "{}");
    write(
        d.path(),
        "src-tauri/Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\ntauri = { version = \"2\" }\nserde = \"1\"\n",
    );
    write(d.path(), "src-tauri/tauri.conf.json", "{}");
    write(d.path(), "src-tauri/src/main.rs", "fn main() {}");
    let env = detect(d.path());
    assert_eq!(env.kind, "desktop");
    assert!(env.summary.contains("Tauri"), "{}", env.summary);
    let web = env.components.iter().find(|c| c.path.is_empty()).unwrap();
    assert_eq!(script(web, "tauri dev").command, "npm run tauri dev");
    assert_eq!(script(web, "tauri build").kind, "build");
    let rust = env
        .components
        .iter()
        .find(|c| c.path == "src-tauri")
        .unwrap();
    assert_eq!(rust.package_manager.as_deref(), Some("cargo"));
    assert!(rust
        .dependencies
        .iter()
        .any(|d| d.name == "tauri" && d.version == "2"));
    assert!(rust.config_files.contains(&"tauri.conf.json".to_string()));
}

#[test]
fn python_projects() {
    let d = tempdir().unwrap();
    write(
        d.path(),
        "requirements.txt",
        "Django==5.1\npytest>=8\n# comment\n",
    );
    write(d.path(), "manage.py", "import django");
    let c = &detect(d.path()).components[0];
    assert!(c.frameworks.iter().any(|f| f.id == "django"));
    assert_eq!(script(c, "runserver").command, "python manage.py runserver");
    assert_eq!(script(c, "pytest").kind, "test");
    assert_eq!(c.default_port, Some(8000));

    let d = tempdir().unwrap();
    write(
        d.path(),
        "pyproject.toml",
        "[project]\nname = \"api\"\ndependencies = [\"fastapi>=0.110\", \"uvicorn\"]\n",
    );
    write(d.path(), "uv.lock", "");
    write(
        d.path(),
        "app/main.py",
        "from fastapi import FastAPI\napp = FastAPI()\n",
    );
    let c = &detect(d.path()).components[0];
    assert_eq!(c.package_manager.as_deref(), Some("uv"));
    assert_eq!(
        script(c, "uvicorn").command,
        "uv run uvicorn app.main:app --reload"
    );
}

#[test]
fn go_docker_and_static() {
    let d = tempdir().unwrap();
    write(d.path(), "go.mod", "module example.com/api\n\ngo 1.23\n");
    write(d.path(), "main.go", "package main\nfunc main() {}\n");
    write(
        d.path(),
        "docker-compose.yml",
        "services:\n  db:\n    image: postgres\n  api:\n    build: .\n",
    );
    let env = detect(d.path());
    let go = env
        .components
        .iter()
        .find(|c| c.languages.contains(&"Go".to_string()))
        .unwrap();
    assert_eq!(script(go, "go run").command, "go run .");
    let docker = env.components.iter().find(|c| c.id == "docker").unwrap();
    assert_eq!(docker.services, vec!["db", "api"]);
    assert_eq!(script(docker, "compose up").command, "docker compose up");

    let d = tempdir().unwrap();
    write(d.path(), "index.html", "<html></html>");
    let env = detect(d.path());
    assert_eq!(env.kind, "static");
    assert!(env.components[0].scripts.is_empty(), "no invented command");
}

#[test]
fn unknown_folder_is_low_confidence_and_ignores_node_modules() {
    let d = tempdir().unwrap();
    write(d.path(), "notes.txt", "hello");
    write(
        d.path(),
        "node_modules/x/package.json",
        r#"{"scripts":{"dev":"x"}}"#,
    );
    let env = detect(d.path());
    assert!(env.components.is_empty());
    assert_eq!(env.confidence, "low");
    assert_eq!(env.kind, "unknown");
}

#[test]
fn fingerprint_changes_when_a_manifest_changes() {
    let d = tempdir().unwrap();
    write(d.path(), "package.json", r#"{"scripts":{}}"#);
    let a = fingerprint(d.path());
    std::thread::sleep(std::time::Duration::from_millis(20));
    write(d.path(), "package.json", r#"{"scripts":{"dev":"vite"}}"#);
    assert_ne!(a, fingerprint(d.path()));
}

#[test]
fn environment_is_cached_and_correctable() {
    let d = tempdir().unwrap();
    write(
        d.path(),
        "package.json",
        r#"{"scripts":{"dev":"vite"},"devDependencies":{"vite":"7"}}"#,
    );
    let db = crate::database::Db::open_in_memory().unwrap();
    let p = crate::test_support::project(&db, d.path(), "Shop");
    let first = db.with(|c| environment(c, &p.id, false)).unwrap();
    let again = db.with(|c| environment(c, &p.id, false)).unwrap();
    assert_eq!(first.detected_at, again.detected_at, "served from cache");

    let fixed = db
        .with(|c| {
            set_override(
                c,
                &p.id,
                &EnvOverride {
                    summary: Some("Boutique en ligne".into()),
                    kind: Some("web".into()),
                },
            )
        })
        .unwrap();
    assert_eq!(fixed.summary, "Boutique en ligne");
    assert!(fixed.corrected);
    let bad = db.with(|c| {
        set_override(
            c,
            &p.id,
            &EnvOverride {
                summary: None,
                kind: Some("spaceship".into()),
            },
        )
    });
    assert!(bad.is_err());

    std::thread::sleep(std::time::Duration::from_millis(20));
    write(
        d.path(),
        "package.json",
        r#"{"scripts":{"dev":"vite","build":"vite build"},"devDependencies":{"vite":"7"}}"#,
    );
    let after = db.with(|c| environment(c, &p.id, false)).unwrap();
    assert!(after.components[0]
        .scripts
        .iter()
        .any(|s| s.name == "build"));
    assert_eq!(
        after.summary, "Boutique en ligne",
        "correction survives re-detection"
    );
}
