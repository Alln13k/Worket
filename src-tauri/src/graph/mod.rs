//! Ecosystem graph: nodes and edges built only from data Worket holds
//! (projects, tags, detected technologies, linked services, Git remotes,
//! attached items, dependencies between projects) plus links the user drew.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use rusqlite::{params, Connection};
use serde::Serialize;
use tauri::State;

use crate::database::{new_id, now};
use crate::devenv::Environment;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub id: String,
    /// project, idea, task, note, resource, snippet, tech, tag, service, repo
    pub kind: String,
    pub label: String,
    pub detail: Option<String>,
    /// Owning project for attached items.
    pub project_id: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    pub id: String,
    pub source: String,
    pub target: String,
    /// tech, tag, service, repo, item, depends, manual
    pub kind: String,
    pub label: Option<String>,
    pub manual: bool,
}

#[derive(Debug, Serialize, Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

impl Graph {
    fn node(&mut self, seen: &mut HashSet<String>, n: Node) {
        if seen.insert(n.id.clone()) {
            self.nodes.push(n);
        }
    }
    fn edge(&mut self, source: &str, target: &str, kind: &str, label: Option<String>) {
        self.edges.push(Edge {
            id: format!("{kind}:{source}>{target}"),
            source: source.into(),
            target: target.into(),
            kind: kind.into(),
            label,
            manual: false,
        });
    }
}

fn item(kind: &str, id: String, label: String, project: &str) -> Node {
    Node {
        id,
        kind: kind.into(),
        label,
        detail: None,
        project_id: Some(project.into()),
        color: None,
    }
}

/// `owner/repo` from a GitHub remote in `.git/config`, credentials dropped.
pub fn github_repo(git_config: &str) -> Option<String> {
    git_config.lines().find_map(|l| {
        let url = l
            .trim()
            .strip_prefix("url")?
            .trim()
            .strip_prefix('=')?
            .trim();
        let rest = url.split("github.com").nth(1)?;
        let path = rest.trim_start_matches([':', '/']).trim_end_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let mut parts = path.split('/');
        let (o, r) = (parts.next()?, parts.next()?);
        (!o.is_empty() && !r.is_empty()).then(|| format!("{o}/{r}"))
    })
}

type ProjectRow = (
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
);

pub fn build(c: &Connection) -> AppResult<Graph> {
    let mut g = Graph::default();
    let mut seen = HashSet::new();
    let mut roots = Vec::new();

    let mut st = c.prepare(
        "SELECT id, name, description, color, category, root_path FROM projects WHERE archived_at IS NULL",
    )?;
    let projects: Vec<ProjectRow> = st
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let ids: HashSet<String> = projects.iter().map(|p| p.0.clone()).collect();
    for (id, name, desc, color, category, root) in &projects {
        let pid = format!("p:{id}");
        g.node(
            &mut seen,
            Node {
                id: pid.clone(),
                kind: "project".into(),
                label: name.clone(),
                detail: desc.clone(),
                project_id: Some(id.clone()),
                color: color.clone(),
            },
        );
        if let Some(cat) = category.as_deref().filter(|s| !s.trim().is_empty()) {
            let t = format!("t:{}", cat.trim().to_lowercase());
            g.node(
                &mut seen,
                Node {
                    id: t.clone(),
                    kind: "tag".into(),
                    label: cat.trim().into(),
                    detail: Some("Catégorie".into()),
                    project_id: None,
                    color: None,
                },
            );
            g.edge(&pid, &t, "tag", Some("catégorie".into()));
        }
        roots.push((id.clone(), root.clone()));
    }

    // Tags
    let mut st = c.prepare(
        "SELECT pt.project_id, t.name FROM project_tags pt JOIN tags t ON t.id = pt.tag_id",
    )?;
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (p, name) = row?;
        if !ids.contains(&p) {
            continue;
        }
        let t = format!("t:{}", name.trim().to_lowercase());
        g.node(
            &mut seen,
            Node {
                id: t.clone(),
                kind: "tag".into(),
                label: name,
                detail: Some("Étiquette".into()),
                project_id: None,
                color: None,
            },
        );
        g.edge(&format!("p:{p}"), &t, "tag", None);
    }

    // Technologies and dependencies between projects, from the cached detection.
    let mut st = c.prepare("SELECT project_id, data FROM project_env")?;
    let envs: Vec<(String, String)> = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut package_owner: HashMap<String, String> = HashMap::new();
    let mut deps: Vec<(String, Vec<String>)> = Vec::new();
    for (p, data) in &envs {
        if !ids.contains(p) {
            continue;
        }
        let Ok(env) = serde_json::from_str::<Environment>(data) else {
            continue;
        };
        let mut techs = HashSet::new();
        let mut names = Vec::new();
        for comp in &env.components {
            if !comp.name.is_empty() {
                package_owner
                    .entry(comp.name.to_lowercase())
                    .or_insert_with(|| p.clone());
            }
            for f in &comp.frameworks {
                techs.insert(f.name.clone());
            }
            for l in &comp.languages {
                techs.insert(l.clone());
            }
            names.extend(comp.dependencies.iter().map(|d| d.name.to_lowercase()));
        }
        for tech in techs {
            let t = format!("x:{}", tech.to_lowercase());
            g.node(
                &mut seen,
                Node {
                    id: t.clone(),
                    kind: "tech".into(),
                    label: tech,
                    detail: None,
                    project_id: None,
                    color: None,
                },
            );
            g.edge(&format!("p:{p}"), &t, "tech", None);
        }
        deps.push((p.clone(), names));
    }
    for (p, names) in deps {
        let mut done = HashSet::new();
        for n in names {
            if let Some(owner) = package_owner.get(&n) {
                if owner != &p && done.insert(owner.clone()) {
                    g.edge(&format!("p:{p}"), &format!("p:{owner}"), "depends", Some(n));
                }
            }
        }
    }

    // Linked hosting and CI targets.
    let mut st = c.prepare(
        "SELECT project_id, provider, target_id, target_name, target_url FROM project_services",
    )?;
    for row in st.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, Option<String>>(4)?,
        ))
    })? {
        let (p, provider, target, name, url) = row?;
        if !ids.contains(&p) {
            continue;
        }
        let (id, kind) = if provider == "github" {
            (format!("r:{}", name.to_lowercase()), "repo")
        } else {
            (format!("s:{provider}:{target}"), "service")
        };
        g.node(
            &mut seen,
            Node {
                id: id.clone(),
                kind: kind.into(),
                label: name,
                detail: url.or(Some(provider.clone())),
                project_id: None,
                color: None,
            },
        );
        g.edge(
            &format!("p:{p}"),
            &id,
            if kind == "repo" { "repo" } else { "service" },
            Some(provider),
        );
    }
    // GitHub remotes read from each project's Git config (no git process, no network).
    for (p, root) in &roots {
        let Ok(cfg) = std::fs::read_to_string(Path::new(root).join(".git").join("config")) else {
            continue;
        };
        if let Some(repo) = github_repo(&cfg) {
            let id = format!("r:{}", repo.to_lowercase());
            g.node(
                &mut seen,
                Node {
                    id: id.clone(),
                    kind: "repo".into(),
                    label: repo.clone(),
                    detail: Some(format!("https://github.com/{repo}")),
                    project_id: None,
                    color: None,
                },
            );
            let pid = format!("p:{p}");
            if !g.edges.iter().any(|e| e.source == pid && e.target == id) {
                g.edge(&pid, &id, "repo", Some("remote Git".into()));
            }
        }
    }

    // Attached items.
    let attached: [(&str, &str, &str); 5] = [
        ("idea", "i", "SELECT id, title, project_id FROM ideas WHERE project_id IS NOT NULL AND converted_kind IS NULL"),
        ("task", "k", "SELECT id, title, project_id FROM tasks WHERE project_id IS NOT NULL AND parent_id IS NULL AND status != 'done' LIMIT 400"),
        ("note", "n", "SELECT id, CASE WHEN title = '' THEN 'Note sans titre' ELSE title END, project_id FROM notes WHERE project_id IS NOT NULL"),
        ("resource", "u", "SELECT id, title, project_id FROM resources"),
        ("snippet", "c", "SELECT id, title, project_id FROM snippets WHERE project_id IS NOT NULL"),
    ];
    for (kind, prefix, sql) in attached {
        let mut st = c.prepare(sql)?;
        for row in st.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (id, title, p) = row?;
            if !ids.contains(&p) {
                continue;
            }
            let nid = format!("{prefix}:{id}");
            g.node(&mut seen, item(kind, nid.clone(), title, &p));
            g.edge(&format!("p:{p}"), &nid, "item", None);
        }
    }

    // Links drawn by the user; dropped when an end no longer exists.
    let mut st = c.prepare("SELECT id, source, target, label FROM graph_links")?;
    for row in st.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?,
        ))
    })? {
        let (id, source, target, label) = row?;
        if seen.contains(&source) && seen.contains(&target) {
            g.edges.push(Edge {
                id,
                source,
                target,
                kind: "manual".into(),
                label,
                manual: true,
            });
        }
    }
    Ok(g)
}

pub fn add_link(
    c: &Connection,
    source: &str,
    target: &str,
    label: Option<&str>,
) -> AppResult<String> {
    if source.is_empty() || target.is_empty() || source == target {
        return Err(AppError::invalid("Choisissez deux éléments différents"));
    }
    let label = label.map(str::trim).filter(|l| !l.is_empty());
    if label.is_some_and(|l| l.chars().count() > 80) {
        return Err(AppError::invalid(
            "Libellé trop long (80 caractères au plus)",
        ));
    }
    let id = new_id();
    c.execute(
        "INSERT INTO graph_links (id, source, target, label, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, source, target, label, now()],
    )?;
    Ok(id)
}

#[tauri::command]
pub fn graph_data(state: State<'_, AppState>) -> AppResult<Graph> {
    state.db.with(build)
}

#[tauri::command]
pub fn graph_link_add(
    state: State<'_, AppState>,
    source: String,
    target: String,
    label: Option<String>,
) -> AppResult<String> {
    state
        .db
        .with(|c| add_link(c, &source, &target, label.as_deref()))
}

#[tauri::command]
pub fn graph_link_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.db.with(|c| {
        c.execute("DELETE FROM graph_links WHERE id = ?1", [id])?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_github_remote_without_credentials() {
        let cfg = "[remote \"origin\"]\n\turl = https://user:tok@github.com/acme/shop.git\n";
        assert_eq!(github_repo(cfg).as_deref(), Some("acme/shop"));
        assert_eq!(
            github_repo("\turl = git@github.com:acme/api\n").as_deref(),
            Some("acme/api")
        );
        assert_eq!(github_repo("\turl = https://gitlab.com/a/b.git\n"), None);
    }

    #[test]
    fn links_only_real_data_and_user_links() {
        let c = Connection::open_in_memory().unwrap();
        crate::database::migrations::run(&c).unwrap();
        for (id, name) in [("a", "Shop"), ("b", "Api")] {
            c.execute(
                "INSERT INTO projects (id, name, root_path, created_at, updated_at) VALUES (?1, ?2, ?3, '', '')",
                params![id, name, format!("/nope/{id}")],
            ).unwrap();
        }
        let g = build(&c).unwrap();
        assert_eq!(g.nodes.len(), 2);
        assert!(g.edges.is_empty(), "no data, no invented link");
        add_link(&c, "p:a", "p:b", Some("appelle")).unwrap();
        add_link(&c, "p:a", "p:gone", None).unwrap();
        assert!(add_link(&c, "p:a", "p:a", None).is_err());
        let g = build(&c).unwrap();
        assert_eq!(g.edges.len(), 1);
        assert!(g.edges[0].manual);
    }
}
