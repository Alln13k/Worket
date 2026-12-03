use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub cover_path: Option<String>,
    pub category: Option<String>,
    pub root_path: String,
    pub status: String,
    pub pinned: bool,
    pub archived_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub last_opened_at: Option<String>,
    pub tags: Vec<String>,
    /// False when the linked folder was moved or deleted outside Worket.
    pub root_exists: bool,
    pub open_objectives: i64,
    /// "low", "normal", "high" or "critical".
    pub priority: String,
    pub deadline: Option<String>,
    pub favorite: bool,
    /// Top-level tasks only; subtasks are a checklist.
    pub tasks_total: i64,
    pub tasks_done: i64,
    pub tasks_overdue: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInput {
    pub name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub cover_path: Option<String>,
    pub category: Option<String>,
    pub root_path: String,
    pub status: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFilter {
    pub status: Option<String>,
    /// `None`/`Some(false)` = active projects only, `Some(true)` = archived only.
    pub archived: Option<bool>,
    pub pinned: Option<bool>,
    pub query: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Objective {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub done: bool,
    pub position: i64,
    pub created_at: String,
    pub completed_at: Option<String>,
}

pub const STATUSES: &[&str] = &["idea", "active", "paused", "done"];
pub const PRIORITIES: &[&str] = &["low", "normal", "high", "critical"];
