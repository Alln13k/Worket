//! Developer tools for the assistant: what the project is, what ran, Git and
//! snippets (read), and `run_command` (write: shown verbatim, runs only after
//! the user clicks). Command output is passed through `redact` first so
//! secrets printed by a tool do not reach the model.

use std::path::Path;

use serde_json::Value;

use crate::database::Db;
use crate::filesystem::paths::resolve_in_root;
use crate::{devenv, git, runner, snippets};

type R<T> = Result<T, String>;

const SECRET_KEYS: &[&str] = &[
    "token",
    "secret",
    "password",
    "passwd",
    "api_key",
    "apikey",
    "api-key",
    "authorization",
    "private_key",
    "access_key",
    "client_secret",
];
const SECRET_PREFIXES: &[&str] = &[
    "ghp_",
    "gho_",
    "ghs_",
    "github_pat_",
    "glpat-",
    "sk-",
    "sk_live_",
    "sk_test_",
    "rk_live_",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "npm_",
    "vercel_",
    "nfp_",
    "hf_",
    "gsk_",
    "AIza",
];

/// Masks values that look like credentials: `KEY=value` pairs whose key names
/// a secret, `Bearer x`, and well-known token formats.
pub fn redact(text: &str) -> String {
    text.lines().map(redact_line).collect::<Vec<_>>().join("\n")
}

fn redact_line(line: &str) -> String {
    // ASCII lowering keeps byte offsets identical to `line`.
    let lower = line.to_ascii_lowercase();
    for key in SECRET_KEYS {
        if let Some(i) = lower.find(key) {
            let rest = &line[i + key.len()..];
            if let Some(j) = rest.find(['=', ':']) {
                // Only the separator right after the key (allowing quotes/spaces/word chars like _ID).
                let between = &rest[..j];
                if between.len() <= 12 && !between.contains(' ') || between.trim().is_empty() {
                    let cut = i + key.len() + j + 1;
                    let value = line[cut..].trim();
                    if !value.is_empty() {
                        return format!("{} [masqué]", line[..cut].trim_end());
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    let mut mask_next = false;
    for word in line.split(' ') {
        let bare = word.trim_matches(|c: char| "\"'`,;()[]{}<>".contains(c));
        if mask_next && bare.len() >= 8 {
            out.push("[masqué]".to_string());
            mask_next = false;
            continue;
        }
        mask_next = bare.eq_ignore_ascii_case("bearer") || bare.eq_ignore_ascii_case("basic");
        if bare.len() >= 16 && SECRET_PREFIXES.iter().any(|p| bare.starts_with(p)) {
            out.push(word.replace(bare, "[masqué]"));
        } else {
            out.push(word.to_string());
        }
    }
    out.join(" ")
}

pub fn get_environment(db: &Db, project_id: &str) -> R<String> {
    let env = db
        .with(|c| devenv::environment(c, project_id, false))
        .map_err(|e| e.to_string())?;
    let mut out = vec![format!(
        "{} (détection {}, type {})",
        env.summary, env.confidence, env.kind
    )];
    for c in &env.components {
        let place = if c.path.is_empty() {
            "racine".to_string()
        } else {
            c.path.clone()
        };
        out.push(format!("\n## {} ({place})", c.name));
        if !c.frameworks.is_empty() {
            out.push(format!(
                "Frameworks : {}",
                c.frameworks
                    .iter()
                    .map(|f| match &f.version {
                        Some(v) => format!("{} {v}", f.name),
                        None => f.name.clone(),
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if let Some(pm) = &c.package_manager {
            out.push(format!("Gestionnaire de paquets : {pm}"));
        }
        if let Some(i) = &c.install {
            out.push(format!("Installation : {i}"));
        }
        for s in &c.scripts {
            out.push(format!("- [{}] {} : {}", s.kind, s.name, s.command));
        }
        if let Some(port) = c.default_port {
            out.push(format!("Port par défaut : {port}"));
        }
        if !c.services.is_empty() {
            out.push(format!("Services Docker : {}", c.services.join(", ")));
        }
        out.push(format!("{} dépendances déclarées", c.dependencies.len()));
    }
    Ok(out.join("\n"))
}

pub fn list_runs(db: &Db, project_id: &str, kind: Option<&str>) -> R<String> {
    let runs = db
        .with(|c| runner::store::history(c, project_id, kind, 20))
        .map_err(|e| e.to_string())?;
    if runs.is_empty() {
        return Ok("Aucune commande lancée depuis Worket pour ce projet.".into());
    }
    Ok(runs
        .iter()
        .map(|r| {
            let code = r
                .exit_code
                .map(|c| format!(", code {c}"))
                .unwrap_or_default();
            format!(
                "- {} (id {}) : `{}` dans {} — {}{code}, démarré {}",
                r.name,
                r.id,
                r.command,
                if r.cwd.is_empty() {
                    "la racine"
                } else {
                    &r.cwd
                },
                r.status,
                r.started_at
            )
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

pub fn get_run_output(db: &Db, project_id: &str, run_id: &str) -> R<String> {
    let (run, tail) = db
        .with(|c| runner::store::get(c, run_id))
        .map_err(|e| e.to_string())?;
    if run.project_id != project_id {
        return Err("Cette exécution appartient à un autre projet".into());
    }
    let lines: Vec<&str> = tail.lines().collect();
    let shown = lines[lines.len().saturating_sub(150)..].join("\n");
    Ok(format!(
        "Commande `{}` — statut {}{}.\nFin de la sortie (secrets masqués) :\n{}",
        run.command,
        run.status,
        run.exit_code
            .map(|c| format!(", code {c}"))
            .unwrap_or_default(),
        if shown.trim().is_empty() {
            "(aucune sortie)".to_string()
        } else {
            redact(&shown)
        }
    ))
}

pub fn git_status(root: &Path) -> R<String> {
    let info = git::read(root);
    if !info.git_found {
        return Ok("Git n'est pas installé sur ce PC.".into());
    }
    if !info.is_repo {
        return Ok("Ce dossier n'est pas un dépôt Git.".into());
    }
    let mut out = vec![format!(
        "Branche {}{} (avance {}, retard {})",
        info.branch.as_deref().unwrap_or("détachée"),
        info.upstream
            .as_deref()
            .map(|u| format!(" → {u}"))
            .unwrap_or_default(),
        info.ahead,
        info.behind
    )];
    out.push(format!("{} fichier(s) modifié(s) :", info.changes.len()));
    for c in info.changes.iter().take(60) {
        out.push(format!(
            "- {} {}{}",
            c.kind,
            c.path,
            if c.staged { " (indexé)" } else { "" }
        ));
    }
    out.push("Derniers commits :".into());
    for c in info.commits.iter().take(15) {
        out.push(format!(
            "- {} {} ({}, {})",
            c.short, c.subject, c.author, c.date
        ));
    }
    Ok(out.join("\n"))
}

pub fn list_snippets(db: &Db, project_id: Option<&str>, query: Option<&str>) -> R<String> {
    let list = db
        .with(|c| snippets::list(c, project_id, query))
        .map_err(|e| e.to_string())?;
    if list.is_empty() {
        return Ok("Aucun snippet.".into());
    }
    Ok(list
        .iter()
        .take(30)
        .map(|s| {
            format!(
                "### {}{}\n```{}\n{}\n```",
                s.title,
                s.project_name
                    .as_deref()
                    .map(|p| format!(" ({p})"))
                    .unwrap_or_default(),
                s.language,
                redact(&s.body.chars().take(2000).collect::<String>())
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n"))
}

/// Checks a proposed command and returns the lines shown to the user.
pub fn describe_command(root: &Path, args: &Value) -> R<(String, Vec<String>)> {
    let command = args
        .get("command")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if command.is_empty() {
        return Err("Argument manquant : command".into());
    }
    if command.contains('\n') || command.contains('\r') || command.len() > 2000 {
        return Err("Une seule ligne de commande, 2000 caractères au plus".into());
    }
    let cwd = args
        .get("cwd")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .replace('\\', "/")
        .trim_matches('/')
        .to_string();
    let dir = resolve_in_root(root, &cwd).map_err(|e| e.to_string())?;
    if !dir.is_dir() {
        return Err(format!("Le dossier {cwd} n'existe pas dans le projet"));
    }
    let mut details = vec![
        format!("Commande exacte : {command}"),
        format!(
            "Dossier : {}",
            if cwd.is_empty() {
                "racine du projet"
            } else {
                &cwd
            }
        ),
    ];
    if let Some(reason) = args
        .get("reason")
        .and_then(Value::as_str)
        .filter(|r| !r.trim().is_empty())
    {
        details.push(format!("Pourquoi : {}", reason.trim()));
    }
    if let Some(why) = runner::destructive_reason(command) {
        details.push(format!("Attention : cette commande {why}."));
    }
    details.push("Elle s'exécutera dans l'onglet Développement, où vous pourrez l'arrêter.".into());
    Ok((format!("Lancer `{command}`"), details))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_secret_assignments() {
        assert_eq!(redact("API_KEY=abc123def"), "API_KEY= [masqué]");
        assert_eq!(redact("  password: hunter2"), "  password: [masqué]");
        assert_eq!(redact("GITHUB_TOKEN=\"x\""), "GITHUB_TOKEN= [masqué]");
    }

    #[test]
    fn masks_bearer_and_known_formats() {
        assert_eq!(
            redact("curl -H 'Authorization: Bearer abcdefghijkl'"),
            "curl -H 'Authorization: [masqué]"
        );
        assert_eq!(
            redact("using ghp_abcdefghijklmnopqrstuvwxyz0123 now"),
            "using [masqué] now"
        );
        assert_eq!(redact("Bearer abcdefghijkl done"), "Bearer [masqué] done");
    }

    #[test]
    fn leaves_ordinary_output_alone() {
        let s = "VITE v5.0.0 ready in 312 ms\n  ➜  Local: http://localhost:5179/\nerror TS2304: Cannot find name 'tokenize'.";
        assert_eq!(redact(s), s);
    }

    #[test]
    fn command_description_shows_exact_command_and_risks() {
        let dir = tempfile::tempdir().unwrap();
        let (title, d) = describe_command(
            dir.path(),
            &serde_json::json!({"command": "git clean -fdx", "reason": "nettoyer"}),
        )
        .unwrap();
        assert_eq!(title, "Lancer `git clean -fdx`");
        assert!(d.iter().any(|l| l == "Commande exacte : git clean -fdx"));
        assert!(d.iter().any(|l| l.starts_with("Attention")));
        assert!(describe_command(dir.path(), &serde_json::json!({"command": "a\nb"})).is_err());
        assert!(describe_command(
            dir.path(),
            &serde_json::json!({"command": "ls", "cwd": "../.."})
        )
        .is_err());
    }
}
