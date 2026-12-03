//! User settings stored as key/value rows with typed defaults and validation.

pub mod commands;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::error::{AppError, AppResult};

pub const DEFAULT_IGNORE: &str =
    "node_modules,.git,target,dist,build,out,.next,.nuxt,.venv,venv,__pycache__,.idea,.vs,.cache,.turbo,coverage";

pub const APP_THEMES: [&str; 9] = [
    "horizon", "graphite", "ocean", "foret", "aurore", "sable", "minuit", "cerise", "custom",
];
const MAX_CUSTOM_THEME_LEN: usize = 4096;
pub const AI_PROVIDERS: [&str; 8] = [
    "openai",
    "groq",
    "anthropic",
    "gemini",
    "mistral",
    "openrouter",
    "ollama",
    "custom",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub theme: String,
    pub ignore: Vec<String>,
    pub backup_keep: u32,
    pub check_updates: bool,
    pub default_app_id: Option<String>,
    pub reduce_transparency: bool,
    pub app_theme: String,
    pub custom_theme: Option<String>,
    pub window_controls: String,
    pub ai_provider: Option<String>,
    pub ai_model: Option<String>,
    pub ai_base_url: Option<String>,
    pub ai_notice_seen: bool,
    /// JSON array describing the dashboard widgets (order, visibility, width).
    pub dashboard_layout: Option<String>,
}

fn raw(c: &Connection, key: &str) -> AppResult<Option<String>> {
    Ok(
        c.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| {
            r.get(0)
        })
        .optional()?,
    )
}

fn parse_list(v: &str) -> Vec<String> {
    v.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn get_all(c: &Connection) -> AppResult<Settings> {
    Ok(Settings {
        theme: raw(c, "theme")?.unwrap_or_else(|| "system".into()),
        ignore: parse_list(&raw(c, "ignore")?.unwrap_or_else(|| DEFAULT_IGNORE.into())),
        backup_keep: raw(c, "backupKeep")?
            .and_then(|v| v.parse().ok())
            .unwrap_or(10),
        check_updates: raw(c, "checkUpdates")?.map(|v| v == "true").unwrap_or(true),
        default_app_id: raw(c, "defaultAppId")?.filter(|v| !v.is_empty()),
        reduce_transparency: raw(c, "reduceTransparency")?
            .map(|v| v == "true")
            .unwrap_or(false),
        app_theme: raw(c, "appTheme")?.unwrap_or_else(|| "graphite".into()),
        custom_theme: raw(c, "customTheme")?.filter(|v| !v.is_empty()),
        window_controls: raw(c, "windowControls")?.unwrap_or_else(|| "mac".into()),
        ai_provider: raw(c, "aiProvider")?.filter(|v| !v.is_empty()),
        ai_model: raw(c, "aiModel")?.filter(|v| !v.is_empty()),
        ai_base_url: raw(c, "aiBaseUrl")?.filter(|v| !v.is_empty()),
        ai_notice_seen: raw(c, "aiNoticeSeen")?
            .map(|v| v == "true")
            .unwrap_or(false),
        dashboard_layout: raw(c, "dashboardLayout")?.filter(|v| !v.is_empty()),
    })
}

pub fn ignore_list(c: &Connection) -> AppResult<Vec<String>> {
    Ok(get_all(c)?.ignore)
}

pub fn set(c: &Connection, key: &str, value: &str) -> AppResult<()> {
    let value = match key {
        "theme" => match value {
            "system" | "light" | "dark" => value.to_string(),
            _ => return Err(AppError::invalid("Thème inconnu")),
        },
        "ignore" => parse_list(value).join(","),
        "backupKeep" => match value.parse::<u32>() {
            Ok(n) if (1..=100).contains(&n) => n.to_string(),
            _ => {
                return Err(AppError::invalid(
                    "Le nombre de sauvegardes doit être entre 1 et 100",
                ))
            }
        },
        "checkUpdates" | "reduceTransparency" | "aiNoticeSeen" => match value {
            "true" | "false" => value.to_string(),
            _ => return Err(AppError::invalid("Valeur attendue : true ou false")),
        },
        "defaultAppId" => value.to_string(),
        "appTheme" if APP_THEMES.contains(&value) => value.to_string(),
        "appTheme" => return Err(AppError::invalid("Thème d'application inconnu")),
        "customTheme" => {
            let is_object = serde_json::from_str::<serde_json::Value>(value)
                .map(|v| v.is_object())
                .unwrap_or(false);
            if !is_object || value.len() > MAX_CUSTOM_THEME_LEN {
                return Err(AppError::invalid("Thème personnalisé invalide"));
            }
            value.to_string()
        }
        "dashboardLayout" => {
            let is_array = serde_json::from_str::<serde_json::Value>(value)
                .map(|v| v.is_array())
                .unwrap_or(false);
            if !is_array || value.len() > 4000 {
                return Err(AppError::invalid("Disposition du tableau de bord invalide"));
            }
            value.to_string()
        }
        "windowControls" => match value {
            "mac" | "windows" => value.to_string(),
            _ => return Err(AppError::invalid("Valeur attendue : mac ou windows")),
        },
        "aiProvider" if value.is_empty() || AI_PROVIDERS.contains(&value) => value.to_string(),
        "aiProvider" => return Err(AppError::invalid("Fournisseur d'IA inconnu")),
        "aiModel" if value.chars().count() <= 200 => value.trim().to_string(),
        "aiModel" => return Err(AppError::invalid("Nom de modèle trop long")),
        "aiBaseUrl" => {
            let v = value.trim();
            let ok = v.is_empty()
                || ((v.starts_with("http://") || v.starts_with("https://"))
                    && v.len() <= 500
                    && !v.contains(char::is_whitespace));
            if !ok {
                return Err(AppError::invalid(
                    "Adresse invalide : elle doit commencer par http:// ou https://",
                ));
            }
            v.trim_end_matches('/').to_string()
        }
        _ => return Err(AppError::invalid(format!("Réglage inconnu : {key}"))),
    };
    c.execute(
        "INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![key, value],
    )?;
    Ok(())
}

/// Internal key/value storage for app bookkeeping (e.g. last backup date).
pub fn get_internal(c: &Connection, key: &str) -> AppResult<Option<String>> {
    raw(c, &format!("_{key}"))
}

pub fn set_internal(c: &Connection, key: &str, value: &str) -> AppResult<()> {
    c.execute(
        "INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![format!("_{key}"), value],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
