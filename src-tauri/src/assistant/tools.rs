//! Tools the model can call. Read tools run straight away; write tools are
//! first described to the user (`describe`) and only run after approval
//! (`run_write`). Every path is resolved inside the project root.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::dev_tools;
use crate::database::Db;
use crate::error::AppError;
use crate::filesystem::{ops, paths::resolve_in_root, search};
use crate::projects::{self, Project, ProjectFilter, ProjectInput};
use crate::workspace::recent;
use crate::{activity, applications, ideas, notes, project_dna, sessions, settings, tasks};

/// 200 KB: enough for any source file worth reading in a chat.
const MAX_READ: usize = 200_000;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scope {
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: Value,
    pub write: bool,
}

/// A write the model asked for, waiting for the user's decision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingAction {
    pub id: String,
    pub tool_call_id: String,
    pub name: String,
    pub args: Value,
    pub project_id: Option<String>,
    pub title: String,
    pub details: Vec<String>,
}

type R<T> = Result<T, String>;

/// Starts an approved command: (project id, command, folder) → message for the model.
pub type Launcher<'a> = dyn Fn(&str, &str, &str) -> Result<String, String> + Send + Sync + 'a;

fn e(err: AppError) -> String {
    err.to_string()
}

struct Spec {
    name: &'static str,
    description: &'static str,
    /// (name, type, description)
    props: &'static [(&'static str, &'static str, &'static str)],
    required: &'static [&'static str],
    /// Works on one project (takes `project_id` in global scope).
    scoped: bool,
    write: bool,
}

const SPECS: &[Spec] = &[
    Spec { name: "list_projects", description: "Liste les projets de Worket (nom, statut, dossier).", props: &[], required: &[], scoped: false, write: false },
    Spec { name: "get_project", description: "Détails d'un projet : description, objectifs, prochaine étape, DNA, dernières sessions, notes récentes et activité récente.", props: &[], required: &[], scoped: true, write: false },
    Spec { name: "list_dir", description: "Liste un dossier du projet. path est relatif à la racine du projet ('' pour la racine).", props: &[("path", "string", "Chemin relatif du dossier")], required: &["path"], scoped: true, write: false },
    Spec { name: "find_files", description: "Cherche des fichiers ou dossiers par nom dans le projet.", props: &[("query", "string", "Partie du nom")], required: &["query"], scoped: true, write: false },
    Spec { name: "search_in_files", description: "Cherche un texte à l'intérieur des fichiers du projet.", props: &[("query", "string", "Texte à chercher")], required: &["query"], scoped: true, write: false },
    Spec { name: "read_file", description: "Lit un fichier texte du projet (200 Ko au plus).", props: &[("path", "string", "Chemin relatif du fichier")], required: &["path"], scoped: true, write: false },
    Spec { name: "create_project", description: "Crée un projet Worket relié à un dossier existant de l'ordinateur.", props: &[("name", "string", "Nom du projet"), ("folder", "string", "Chemin absolu du dossier"), ("description", "string", "Description courte")], required: &["name", "folder"], scoped: false, write: true },
    Spec { name: "add_note", description: "Ajoute une note au projet.", props: &[("title", "string", "Titre"), ("body", "string", "Contenu en markdown")], required: &["title", "body"], scoped: true, write: true },
    Spec { name: "set_next_step", description: "Note la prochaine étape du projet (affichée sur l'écran de reprise).", props: &[("text", "string", "La prochaine étape, en une phrase")], required: &["text"], scoped: true, write: true },
    Spec { name: "update_dna", description: "Remplace le texte d'une section du DNA. section parmi : why, purpose, decisions, problems, abandoned, architecture, next_steps.", props: &[("section", "string", "Clé de la section"), ("body", "string", "Nouveau texte")], required: &["section", "body"], scoped: true, write: true },
    Spec { name: "add_objective", description: "Ajoute un objectif au projet.", props: &[("title", "string", "Objectif")], required: &["title"], scoped: true, write: true },
    Spec { name: "create_file", description: "Crée un fichier texte (les dossiers manquants sont créés). Échoue si le fichier existe.", props: &[("path", "string", "Chemin relatif"), ("content", "string", "Contenu")], required: &["path", "content"], scoped: true, write: true },
    Spec { name: "create_folder", description: "Crée un dossier.", props: &[("path", "string", "Chemin relatif")], required: &["path"], scoped: true, write: true },
    Spec { name: "rename_path", description: "Renomme un fichier ou dossier (même dossier parent).", props: &[("path", "string", "Chemin relatif actuel"), ("new_name", "string", "Nouveau nom, sans dossier")], required: &["path", "new_name"], scoped: true, write: true },
    Spec { name: "move_path", description: "Déplace un fichier ou dossier dans un autre dossier du projet.", props: &[("path", "string", "Chemin relatif"), ("dest_dir", "string", "Dossier de destination relatif ('' = racine)")], required: &["path", "dest_dir"], scoped: true, write: true },
    Spec { name: "delete_path", description: "Envoie un fichier ou dossier dans la Corbeille de Windows.", props: &[("path", "string", "Chemin relatif")], required: &["path"], scoped: true, write: true },
    Spec { name: "list_tasks", description: "Liste les tâches ouvertes du projet (id, colonne, priorité, échéance, sous-tâches).", props: &[], required: &[], scoped: true, write: false },
    Spec { name: "create_task", description: "Crée une tâche dans le projet. priority parmi low, normal, high, critical ; due_date au format AAAA-MM-JJ ; parent_id pour une sous-tâche.", props: &[("title", "string", "Titre de la tâche"), ("notes", "string", "Détails"), ("priority", "string", "low, normal, high ou critical"), ("due_date", "string", "Échéance AAAA-MM-JJ"), ("parent_id", "string", "Tâche parente pour une sous-tâche")], required: &["title"], scoped: true, write: true },
    Spec { name: "update_task", description: "Modifie une tâche du projet : titre, colonne (status parmi todo, doing, done), priorité ou échéance. Seuls les champs donnés changent.", props: &[("task_id", "string", "Identifiant de la tâche (voir list_tasks)"), ("title", "string", "Nouveau titre"), ("status", "string", "todo, doing ou done"), ("priority", "string", "low, normal, high ou critical"), ("due_date", "string", "Échéance AAAA-MM-JJ, ou vide pour la retirer")], required: &["task_id"], scoped: true, write: true },
    Spec { name: "list_ideas", description: "Liste les idées de la boîte à idées (id, statut, potentiel, étiquettes, projet). query filtre par mots.", props: &[("query", "string", "Mots à chercher (facultatif)")], required: &[], scoped: false, write: false },
    Spec { name: "create_idea", description: "Note une idée dans la boîte à idées (rattachée au projet ouvert s'il y en a un).", props: &[("title", "string", "L'idée en une ligne"), ("body", "string", "Développement en markdown"), ("tags", "string", "Étiquettes séparées par des virgules")], required: &["title"], scoped: false, write: true },
    Spec { name: "get_environment", description: "Ce que Worket a détecté du projet : type, frameworks, gestionnaire de paquets, scripts (dev, build, test…), port, services Docker.", props: &[], required: &[], scoped: true, write: false },
    Spec { name: "list_runs", description: "Dernières commandes lancées depuis Worket pour ce projet (id, commande, statut, code de sortie). kind parmi dev, build, test, lint, install, other.", props: &[("kind", "string", "Filtre facultatif")], required: &[], scoped: true, write: false },
    Spec { name: "get_run_output", description: "Fin de la sortie d'une commande lancée depuis Worket (voir list_runs). Les secrets sont masqués.", props: &[("run_id", "string", "Identifiant de l'exécution")], required: &["run_id"], scoped: true, write: false },
    Spec { name: "git_status", description: "État Git du projet en lecture seule : branche, avance/retard, fichiers modifiés, derniers commits.", props: &[], required: &[], scoped: true, write: false },
    Spec { name: "list_snippets", description: "Snippets enregistrés par l'utilisateur (globaux et du projet). query filtre par mots.", props: &[("query", "string", "Mots à chercher (facultatif)")], required: &[], scoped: false, write: false },
    Spec { name: "run_command", description: "Propose de lancer UNE commande dans le projet (une seule ligne, dossier relatif). L'utilisateur voit la commande exacte et décide. N'invente pas de commande : appuie-toi sur get_environment.", props: &[("command", "string", "Commande exacte"), ("cwd", "string", "Dossier relatif ('' = racine)"), ("reason", "string", "Pourquoi la lancer, en une phrase")], required: &["command"], scoped: true, write: true },
    Spec { name: "open_in_editor", description: "Ouvre le projet, ou un fichier du projet, dans l'éditeur par défaut.", props: &[("path", "string", "Chemin relatif (vide = tout le projet)")], required: &[], scoped: true, write: true },
];

fn spec(name: &str) -> R<&'static Spec> {
    SPECS
        .iter()
        .find(|s| s.name == name)
        .ok_or_else(|| format!("Outil inconnu : {name}"))
}

pub fn definitions(scope: &Scope) -> Vec<ToolDef> {
    SPECS
        .iter()
        .map(|s| {
            let mut props = serde_json::Map::new();
            let mut required: Vec<&str> = s.required.to_vec();
            if s.scoped && scope.project_id.is_none() {
                props.insert(
                    "project_id".into(),
                    json!({"type": "string", "description": "Identifiant du projet (voir list_projects)"}),
                );
                required.insert(0, "project_id");
            }
            for (name, ty, desc) in s.props {
                props.insert((*name).into(), json!({"type": ty, "description": desc}));
            }
            ToolDef {
                name: s.name,
                description: s.description,
                schema: json!({"type": "object", "properties": props, "required": required}),
                write: s.write,
            }
        })
        .collect()
}

pub fn is_write(name: &str) -> bool {
    spec(name).map(|s| s.write).unwrap_or(false)
}

fn arg<'a>(args: &'a Value, key: &str) -> R<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Argument manquant : {key}"))
}

fn opt_arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or("")
}

fn project_id(scope: &Scope, args: &Value) -> R<String> {
    match &scope.project_id {
        Some(id) => Ok(id.clone()),
        None => arg(args, "project_id").map(str::to_string),
    }
}

fn project(db: &Db, scope: &Scope, args: &Value) -> R<(Project, PathBuf)> {
    let id = project_id(scope, args)?;
    let p = db.with(|c| projects::get(c, &id)).map_err(e)?;
    let root = PathBuf::from(&p.root_path);
    if !root.is_dir() {
        return Err(format!("Le dossier du projet {} est introuvable", p.name));
    }
    Ok((p, root))
}

fn ignore(db: &Db) -> Vec<String> {
    db.with(settings::ignore_list).unwrap_or_default()
}

fn clean_rel(path: &str) -> String {
    path.trim().replace('\\', "/").trim_matches('/').to_string()
}

// ---------- read tools ----------

pub fn run_read(db: &Db, scope: &Scope, name: &str, args: &Value) -> R<String> {
    let s = spec(name)?;
    if s.write {
        return Err(format!(
            "{name} modifie des données : il demande l'accord de l'utilisateur"
        ));
    }
    match name {
        "list_projects" => {
            let list = db
                .with(|c| projects::list(c, &ProjectFilter::default()))
                .map_err(e)?;
            if list.is_empty() {
                return Ok("Aucun projet.".into());
            }
            Ok(list
                .iter()
                .map(|p| {
                    format!(
                        "- {} (id {}, statut {}, dossier {})",
                        p.name, p.id, p.status, p.root_path
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"))
        }
        "get_project" => get_project(db, scope, args),
        "list_ideas" => {
            let list = db
                .with(|c| {
                    ideas::list(
                        c,
                        &ideas::IdeaFilter {
                            query: opt_string(args, "query"),
                            limit: Some(60),
                            ..Default::default()
                        },
                    )
                })
                .map_err(e)?;
            if list.is_empty() {
                return Ok("Aucune idée ouverte.".into());
            }
            Ok(list.iter().map(idea_line).collect::<Vec<_>>().join("\n"))
        }
        "list_tasks" => {
            let pid = project_id(scope, args)?;
            let list = db
                .with(|c| {
                    tasks::list(
                        c,
                        &tasks::TaskFilter {
                            project_id: Some(pid.clone()),
                            ..Default::default()
                        },
                    )
                })
                .map_err(e)?;
            if list.is_empty() {
                return Ok("Aucune tâche ouverte.".into());
            }
            Ok(list.iter().map(task_line).collect::<Vec<_>>().join("\n"))
        }
        "list_dir" => {
            let (_, root) = project(db, scope, args)?;
            let rel = clean_rel(arg(args, "path")?);
            let entries = ops::list_dir(&root, &rel, &ignore(db)).map_err(e)?;
            if entries.is_empty() {
                return Ok("Dossier vide.".into());
            }
            Ok(entries
                .iter()
                .take(300)
                .map(|en| {
                    if en.is_dir {
                        format!("{}/", en.rel_path)
                    } else {
                        format!("{} ({} o)", en.rel_path, en.size)
                    }
                })
                .collect::<Vec<_>>()
                .join("\n"))
        }
        "find_files" | "search_in_files" => {
            let (_, root) = project(db, scope, args)?;
            let content = name == "search_in_files";
            let hits =
                search::search(&root, arg(args, "query")?, content, 40, &ignore(db)).map_err(e)?;
            if hits.is_empty() {
                return Ok("Aucun résultat.".into());
            }
            Ok(hits
                .iter()
                .map(|h| match (h.line, &h.snippet) {
                    (Some(l), Some(s)) => format!("{}:{}: {}", h.rel_path, l, s.trim()),
                    _ if h.is_dir => format!("{}/", h.rel_path),
                    _ => h.rel_path.clone(),
                })
                .collect::<Vec<_>>()
                .join("\n"))
        }
        "read_file" => {
            let (_, root) = project(db, scope, args)?;
            read_file(&root, arg(args, "path")?)
        }
        "get_environment" => dev_tools::get_environment(db, &project_id(scope, args)?),
        "list_runs" => dev_tools::list_runs(
            db,
            &project_id(scope, args)?,
            Some(opt_arg(args, "kind")).filter(|k| !k.is_empty()),
        ),
        "get_run_output" => {
            dev_tools::get_run_output(db, &project_id(scope, args)?, arg(args, "run_id")?)
        }
        "git_status" => {
            let (_, root) = project(db, scope, args)?;
            dev_tools::git_status(&root)
        }
        "list_snippets" => dev_tools::list_snippets(
            db,
            scope.project_id.as_deref(),
            Some(opt_arg(args, "query")).filter(|q| !q.is_empty()),
        ),
        _ => Err(format!("Outil inconnu : {name}")),
    }
}

fn read_file(root: &Path, rel: &str) -> R<String> {
    let p = resolve_in_root(root, rel).map_err(e)?;
    if !p.is_file() {
        return Err(format!("{rel} n'est pas un fichier existant"));
    }
    let bytes = std::fs::read(&p).map_err(|err| err.to_string())?;
    let head = &bytes[..bytes.len().min(8000)];
    if head.contains(&0) {
        return Err(format!(
            "{rel} est un fichier binaire : il ne peut pas être lu comme du texte"
        ));
    }
    let text = String::from_utf8_lossy(&bytes);
    if text.len() <= MAX_READ {
        return Ok(text.into_owned());
    }
    let mut cut = MAX_READ;
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    Ok(format!(
        "{}\n\n[… fichier tronqué : {} octets au total, seuls les {} premiers sont affichés]",
        &text[..cut],
        bytes.len(),
        cut
    ))
}

fn status_label(s: &str) -> &'static str {
    match s {
        "doing" => "En cours",
        "done" => "Terminée",
        _ => "À faire",
    }
}

fn priority_label(p: &str) -> &'static str {
    match p {
        "low" => "Basse",
        "high" => "Haute",
        "critical" => "Critique",
        _ => "Normale",
    }
}

fn task_line(t: &tasks::Task) -> String {
    let mut parts = vec![
        status_label(&t.status).to_string(),
        format!("priorité {}", priority_label(&t.priority).to_lowercase()),
    ];
    if let Some(d) = &t.due_date {
        parts.push(format!("échéance {d}"));
    }
    if t.subtasks_total > 0 {
        parts.push(format!(
            "{}/{} sous-tâches",
            t.subtasks_done, t.subtasks_total
        ));
    }
    if t.blocked {
        parts.push("bloquée par une autre tâche".into());
    }
    format!("- {} (id {}, {})", t.title, t.id, parts.join(", "))
}

fn get_project(db: &Db, scope: &Scope, args: &Value) -> R<String> {
    let id = project_id(scope, args)?;
    db.with(|c| {
        let r = sessions::resume_summary(c, &id)?;
        let dna = project_dna::get(c, &id)?;
        let activity = activity::list(c, &id, None, 20)?;
        let mut out = vec![
            format!("Projet : {} (id {})", r.project.name, r.project.id),
            format!("Dossier : {}", r.project.root_path),
            format!("Statut : {}", r.project.status),
        ];
        if let Some(d) = &r.project.description {
            out.push(format!("Description : {d}"));
        }
        if let Some(n) = &r.next_action {
            out.push(format!("Prochaine étape notée : {n}"));
        }
        if !r.open_objectives.is_empty() {
            out.push("Objectifs ouverts :".into());
            out.extend(r.open_objectives.iter().map(|o| format!("- {}", o.title)));
        }
        let open_tasks = tasks::list(
            c,
            &tasks::TaskFilter {
                project_id: Some(id.clone()),
                limit: Some(40),
                ..Default::default()
            },
        )?;
        out.push(format!(
            "Tâches : {} terminées sur {}, {} en retard",
            r.project.tasks_done, r.project.tasks_total, r.project.tasks_overdue
        ));
        out.extend(open_tasks.iter().map(task_line));
        if let Some(s) = &r.last_session {
            out.push(format!(
                "Dernière session : {} ({} min){}",
                s.started_at,
                s.duration_secs / 60,
                s.summary
                    .as_deref()
                    .map(|x| format!(", résumé : {x}"))
                    .unwrap_or_default()
            ));
        }
        let filled: Vec<_> = dna.iter().filter(|s| !s.body.trim().is_empty()).collect();
        if !filled.is_empty() {
            out.push("DNA :".into());
            out.extend(
                filled
                    .iter()
                    .map(|s| format!("## {} ({})\n{}", s.title, s.key, s.body)),
            );
        }
        if !r.last_notes.is_empty() {
            out.push("Notes récentes :".into());
            out.extend(r.last_notes.iter().map(|n| {
                format!(
                    "- {} : {}",
                    n.title,
                    n.body.chars().take(300).collect::<String>()
                )
            }));
        }
        if !activity.is_empty() {
            out.push("Activité récente :".into());
            out.extend(activity.iter().map(|a| {
                format!(
                    "- {} {} {}",
                    a.created_at,
                    a.kind,
                    a.path.as_deref().unwrap_or("")
                )
            }));
        }
        Ok(out.join("\n"))
    })
    .map_err(e)
}

// ---------- write tools ----------

/// Checks the arguments and explains in plain French what will happen. Changes nothing.
pub fn describe(db: &Db, scope: &Scope, name: &str, args: &Value) -> R<PendingAction> {
    let s = spec(name)?;
    if !s.write {
        return Err(format!("{name} ne modifie rien et ne demande pas d'accord"));
    }
    let mut project_id_used = None;
    let (title, details) = if s.scoped {
        let (p, root) = project(db, scope, args)?;
        project_id_used = Some(p.id.clone());
        let in_project = format!("Projet : {}", p.name);
        match name {
            "add_note" => (
                format!("Ajouter la note « {} »", arg(args, "title")?),
                vec![in_project, preview(arg(args, "body")?)],
            ),
            "set_next_step" => (
                "Noter la prochaine étape".into(),
                vec![in_project, arg(args, "text")?.to_string()],
            ),
            "update_dna" => {
                let key = arg(args, "section")?;
                let section = project_dna::SECTIONS
                    .iter()
                    .find(|(k, _, _)| *k == key)
                    .ok_or_else(|| format!("Section du DNA inconnue : {key}"))?;
                (
                    format!("Remplacer la section DNA « {} »", section.1),
                    vec![in_project, preview(arg(args, "body")?)],
                )
            }
            "add_objective" => (
                "Ajouter un objectif".into(),
                vec![in_project, arg(args, "title")?.to_string()],
            ),
            "create_task" => {
                let input = task_input(args, &p.id)?;
                db.with(|c| tasks::check_input(c, &input)).map_err(e)?;
                let mut d = vec![in_project];
                d.push(format!(
                    "Priorité : {}",
                    priority_label(input.priority.as_deref().unwrap_or("normal"))
                ));
                if let Some(due) = &input.due_date {
                    d.push(format!("Échéance : {due}"));
                }
                if let Some(n) = &input.notes {
                    d.push(preview(n));
                }
                (format!("Créer la tâche « {} »", input.title.trim()), d)
            }
            "update_task" => {
                let (t, input) = task_update(db, args, &p.id)?;
                db.with(|c| tasks::check_input(c, &input)).map_err(e)?;
                let mut d = vec![in_project];
                if input.title.trim() != t.title {
                    d.push(format!("Titre : {} → {}", t.title, input.title.trim()));
                }
                if let Some(st) = input.status.as_deref().filter(|st| *st != t.status) {
                    d.push(format!(
                        "Colonne : {} → {}",
                        status_label(&t.status),
                        status_label(st)
                    ));
                }
                if input.priority.as_deref() != Some(t.priority.as_str()) {
                    d.push(format!(
                        "Priorité : {} → {}",
                        priority_label(&t.priority),
                        priority_label(input.priority.as_deref().unwrap_or("normal"))
                    ));
                }
                if input.due_date != t.due_date {
                    d.push(format!(
                        "Échéance : {} → {}",
                        t.due_date.as_deref().unwrap_or("aucune"),
                        input.due_date.as_deref().unwrap_or("aucune")
                    ));
                }
                if d.len() == 1 {
                    return Err("Aucun changement demandé pour cette tâche".into());
                }
                (format!("Modifier la tâche « {} »", t.title), d)
            }
            "create_file" => {
                let rel = clean_rel(arg(args, "path")?);
                check_free(&root, &rel)?;
                (
                    format!("Créer le fichier {rel}"),
                    vec![in_project, preview(arg(args, "content")?)],
                )
            }
            "create_folder" => {
                let rel = clean_rel(arg(args, "path")?);
                check_free(&root, &rel)?;
                (format!("Créer le dossier {rel}"), vec![in_project])
            }
            "rename_path" => {
                let rel = clean_rel(arg(args, "path")?);
                check_exists(&root, &rel)?;
                let new_name = arg(args, "new_name")?;
                let parent = rel
                    .rsplit_once('/')
                    .map(|(d, _)| format!("{d}/"))
                    .unwrap_or_default();
                (
                    format!("Renommer {rel}"),
                    vec![in_project, format!("{rel} → {parent}{new_name}")],
                )
            }
            "move_path" => {
                let rel = clean_rel(arg(args, "path")?);
                check_exists(&root, &rel)?;
                let dest = clean_rel(opt_arg(args, "dest_dir"));
                resolve_in_root(&root, &dest).map_err(e)?;
                let shown = if dest.is_empty() {
                    "la racine du projet".to_string()
                } else {
                    format!("{dest}/")
                };
                (
                    format!("Déplacer {rel}"),
                    vec![in_project, format!("{rel} → {shown}")],
                )
            }
            "delete_path" => {
                let rel = clean_rel(arg(args, "path")?);
                check_exists(&root, &rel)?;
                (
                    format!("Envoyer {rel} à la Corbeille"),
                    vec![
                        in_project,
                        "Récupérable depuis la Corbeille de Windows.".into(),
                    ],
                )
            }
            "run_command" => {
                let (title, mut d) = dev_tools::describe_command(&root, args)?;
                d.insert(0, in_project);
                (title, d)
            }
            "open_in_editor" => {
                let rel = clean_rel(opt_arg(args, "path"));
                if !rel.is_empty() {
                    check_exists(&root, &rel)?;
                }
                let app = default_app(db)?;
                let what = if rel.is_empty() { p.name.clone() } else { rel };
                (format!("Ouvrir {what} dans {}", app.name), vec![in_project])
            }
            _ => return Err(format!("Outil inconnu : {name}")),
        }
    } else if name == "create_idea" {
        let input = idea_input(scope, args);
        ideas::check_input(&input).map_err(e)?;
        let mut d = vec![];
        if let Some(pid) = &input.project_id {
            if let Ok(p) = db.with(|c| projects::get(c, pid)) {
                d.push(format!("Projet : {}", p.name));
            }
        }
        if !input.tags.is_empty() {
            d.push(format!("Étiquettes : {}", input.tags.join(", ")));
        }
        if !input.body.trim().is_empty() {
            d.push(preview(&input.body));
        }
        (format!("Noter l'idée « {} »", input.title.trim()), d)
    } else {
        // create_project
        let folder = arg(args, "folder")?;
        if !Path::new(folder).is_dir() {
            return Err(format!("Le dossier {folder} n'existe pas"));
        }
        (
            format!("Créer le projet « {} »", arg(args, "name")?),
            vec![format!("Dossier : {folder}")],
        )
    };
    Ok(PendingAction {
        id: uuid::Uuid::new_v4().to_string(),
        tool_call_id: String::new(),
        name: name.to_string(),
        args: args.clone(),
        project_id: project_id_used,
        title,
        details,
    })
}

fn idea_input(scope: &Scope, args: &Value) -> ideas::IdeaInput {
    ideas::IdeaInput {
        title: opt_arg(args, "title").to_string(),
        body: opt_arg(args, "body").to_string(),
        project_id: scope.project_id.clone(),
        tags: opt_arg(args, "tags")
            .split(',')
            .map(|t| t.trim().trim_start_matches('#').to_string())
            .filter(|t| !t.is_empty())
            .collect(),
        ..Default::default()
    }
}

fn idea_line(i: &ideas::Idea) -> String {
    let mut s = format!(
        "- {} (id {}, {}",
        i.title,
        i.id,
        idea_status_label(&i.status)
    );
    if i.potential > 0 {
        s += &format!(", potentiel {}/3", i.potential);
    }
    if !i.tags.is_empty() {
        s += &format!(", étiquettes {}", i.tags.join(", "));
    }
    if let Some(p) = &i.project_name {
        s += &format!(", projet {p}");
    }
    s.push(')');
    s
}

fn idea_status_label(s: &str) -> &'static str {
    match s {
        "new" => "nouvelle",
        "exploring" => "à creuser",
        "promising" => "prometteuse",
        "dropped" => "écartée",
        _ => "réalisée",
    }
}

fn opt_string(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

fn task_input(args: &Value, project_id: &str) -> R<tasks::TaskInput> {
    Ok(tasks::TaskInput {
        project_id: Some(project_id.to_string()),
        parent_id: opt_string(args, "parent_id"),
        title: arg(args, "title")?.to_string(),
        notes: opt_string(args, "notes"),
        priority: opt_string(args, "priority"),
        due_date: opt_string(args, "due_date"),
        ..Default::default()
    })
}

/// The task as it is, and the full input after applying the given fields.
fn task_update(db: &Db, args: &Value, project_id: &str) -> R<(tasks::Task, tasks::TaskInput)> {
    let t = db
        .with(|c| tasks::get(c, arg(args, "task_id").map_err(AppError::invalid)?))
        .map_err(e)?;
    if t.project_id.as_deref() != Some(project_id) {
        return Err("Cette tâche n'appartient pas à ce projet".into());
    }
    let due = match args.get("due_date").and_then(Value::as_str) {
        Some(v) => opt_string(&json!({ "v": v }), "v"),
        None => t.due_date.clone(),
    };
    let input = tasks::TaskInput {
        project_id: t.project_id.clone(),
        parent_id: t.parent_id.clone(),
        title: opt_string(args, "title").unwrap_or_else(|| t.title.clone()),
        notes: t.notes.clone(),
        status: Some(opt_string(args, "status").unwrap_or_else(|| t.status.clone())),
        priority: Some(opt_string(args, "priority").unwrap_or_else(|| t.priority.clone())),
        due_date: due,
        start_date: t.start_date.clone(),
        recurrence: t.recurrence.clone(),
        estimate_min: t.estimate_min,
        depends_on: t.depends_on.clone(),
        tags: t.tags.clone(),
    };
    Ok((t, input))
}

fn preview(text: &str) -> String {
    let t: String = text.chars().take(600).collect();
    if text.chars().count() > 600 {
        format!("{t}…")
    } else {
        t
    }
}

fn check_exists(root: &Path, rel: &str) -> R<()> {
    if rel.is_empty() {
        return Err("Cette action ne s'applique pas au dossier du projet lui-même".into());
    }
    let p = resolve_in_root(root, rel).map_err(e)?;
    if !p.exists() {
        return Err(format!("{rel} n'existe pas"));
    }
    Ok(())
}

fn check_free(root: &Path, rel: &str) -> R<()> {
    if rel.is_empty() {
        return Err("Chemin vide".into());
    }
    let p = resolve_in_root(root, rel).map_err(e)?;
    if p.exists() {
        return Err(format!("{rel} existe déjà"));
    }
    Ok(())
}

fn default_app(db: &Db) -> R<applications::AppEntry> {
    db.with(|c| {
        let s = settings::get_all(c)?;
        let apps = applications::list(c)?;
        let chosen = s
            .default_app_id
            .and_then(|id| apps.iter().find(|a| a.id == id && a.enabled).cloned())
            .or_else(|| apps.into_iter().find(|a| a.enabled && a.available));
        chosen.ok_or_else(|| {
            AppError::invalid("Aucun éditeur configuré dans Réglages → Applications")
        })
    })
    .map_err(e)
}

/// Runs an approved action. Re-checks everything: the files may have changed since.
pub fn run_write(db: &Db, scope: &Scope, action: &PendingAction) -> R<String> {
    let args = &action.args;
    let name = action.name.as_str();
    let s = spec(name)?;
    if !s.write {
        return Err(format!("{name} n'est pas une action"));
    }
    if name == "run_command" {
        return Err("Le lancement de commandes n'est pas disponible ici".into());
    }
    if name == "create_idea" {
        let input = idea_input(scope, args);
        let i = db.with(|c| ideas::create(c, &input)).map_err(e)?;
        return Ok(format!("Idée notée : {} (id {})", i.title, i.id));
    }
    if name == "create_project" {
        let p = db
            .with(|c| {
                projects::create(
                    c,
                    &ProjectInput {
                        name: arg(args, "name").map_err(AppError::invalid)?.to_string(),
                        description: args
                            .get("description")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        icon: None,
                        color: None,
                        cover_path: None,
                        category: None,
                        root_path: arg(args, "folder").map_err(AppError::invalid)?.to_string(),
                        status: None,
                        tags: vec![],
                    },
                )
            })
            .map_err(e)?;
        return Ok(format!("Projet créé : {} (id {})", p.name, p.id));
    }
    let (p, root) = project(db, scope, args)?;
    let pid = p.id.as_str();
    let result = match name {
        "add_note" => {
            let n = db
                .with(|c| {
                    notes::create(
                        c,
                        &notes::NoteInput {
                            project_id: Some(pid.to_string()),
                            session_id: None,
                            title: arg(args, "title").map_err(AppError::invalid)?.to_string(),
                            body: arg(args, "body").map_err(AppError::invalid)?.to_string(),
                        },
                    )
                })
                .map_err(e)?;
            format!("Note ajoutée : {}", n.title)
        }
        "set_next_step" => {
            let text = arg(args, "text")?;
            db.with(|c| sessions::set_next_action(c, pid, text))
                .map_err(e)?;
            "Prochaine étape enregistrée.".into()
        }
        "update_dna" => {
            db.with(|c| {
                project_dna::save(
                    c,
                    pid,
                    arg(args, "section").map_err(AppError::invalid)?,
                    arg(args, "body").map_err(AppError::invalid)?,
                )
            })
            .map_err(e)?;
            "Section du DNA mise à jour.".into()
        }
        "add_objective" => {
            db.with(|c| {
                projects::objectives::add(c, pid, arg(args, "title").map_err(AppError::invalid)?)
            })
            .map_err(e)?;
            "Objectif ajouté.".into()
        }
        "create_task" => {
            let input = task_input(args, pid)?;
            let t = db.with(|c| tasks::create(c, &input)).map_err(e)?;
            format!("Tâche créée : {} (id {})", t.title, t.id)
        }
        "update_task" => {
            let (t, input) = task_update(db, args, pid)?;
            let t = db.with(|c| tasks::update(c, &t.id, &input)).map_err(e)?;
            format!("Tâche modifiée : {}", task_line(&t))
        }
        "create_file" => {
            let rel = clean_rel(arg(args, "path")?);
            ops::create_file(&root, &rel).map_err(e)?;
            ops::write_text(&root, &rel, arg(args, "content")?).map_err(e)?;
            format!("Fichier créé : {rel}")
        }
        "create_folder" => {
            let rel = clean_rel(arg(args, "path")?);
            ops::create_dir(&root, &rel).map_err(e)?;
            format!("Dossier créé : {rel}")
        }
        "rename_path" => {
            let rel = clean_rel(arg(args, "path")?);
            let en = ops::rename(&root, &rel, arg(args, "new_name")?).map_err(e)?;
            let _ = db.with(|c| recent::rename_path(c, pid, &rel, &en.rel_path));
            format!("Renommé en {}", en.rel_path)
        }
        "move_path" => {
            let rel = clean_rel(arg(args, "path")?);
            let en =
                ops::move_entry(&root, &rel, &clean_rel(opt_arg(args, "dest_dir"))).map_err(e)?;
            let _ = db.with(|c| recent::rename_path(c, pid, &rel, &en.rel_path));
            format!("Déplacé vers {}", en.rel_path)
        }
        "delete_path" => {
            let rel = clean_rel(arg(args, "path")?);
            ops::delete_to_trash(&root, &rel).map_err(e)?;
            let _ = db.with(|c| recent::forget(c, pid, &rel));
            format!("{rel} est dans la Corbeille.")
        }
        "open_in_editor" => {
            let rel = clean_rel(opt_arg(args, "path"));
            let target = if rel.is_empty() {
                root.clone()
            } else {
                resolve_in_root(&root, &rel).map_err(e)?
            };
            let app = default_app(db)?;
            applications::launch::launch(&app, &target).map_err(e)?;
            format!("Ouvert dans {}", app.name)
        }
        _ => return Err(format!("Outil inconnu : {name}")),
    };
    let _ = db.with(|c| activity::record(c, pid, "assistant_action", None, Some(&action.title)));
    Ok(result)
}
