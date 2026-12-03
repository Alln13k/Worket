use serde::Serialize;
use tauri::State;

use super::{api, check_provider, label, Deployment, Link, Target, PROVIDERS};
use crate::assistant::keys::{self, KeyStore};
use crate::error::{AppError, AppResult};
use crate::settings;
use crate::state::AppState;

pub struct ServicesState {
    pub keys: Box<dyn KeyStore>,
    pub client: reqwest::Client,
}

impl ServicesState {
    pub fn new() -> Self {
        Self {
            keys: keys::system_in("svc"),
            client: api::client(),
        }
    }

    fn token(&self, provider: &str) -> AppResult<String> {
        self.keys.get(provider).ok_or_else(|| {
            AppError::invalid(format!(
                "Connectez d'abord votre compte {} dans Réglages › Services.",
                label(provider)
            ))
        })
    }
}

impl Default for ServicesState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceInfo {
    pub provider: String,
    pub label: String,
    pub connected: bool,
    /// Account name, never the token.
    pub account: Option<String>,
}

fn account_key(provider: &str) -> String {
    format!("service:{provider}:account")
}

#[tauri::command]
pub fn service_list(state: State<'_, AppState>) -> AppResult<Vec<ServiceInfo>> {
    PROVIDERS
        .iter()
        .map(|p| {
            let connected = state.services.keys.get(p).is_some();
            let account = if connected {
                state
                    .db
                    .with(|c| settings::get_internal(c, &account_key(p)))?
                    .filter(|a| !a.is_empty())
            } else {
                None
            };
            Ok(ServiceInfo {
                provider: p.to_string(),
                label: label(p).into(),
                connected,
                account,
            })
        })
        .collect()
}

/// Checks the token with the provider, then stores it in the OS vault.
#[tauri::command]
pub async fn service_connect(
    state: State<'_, AppState>,
    provider: String,
    token: String,
) -> AppResult<ServiceInfo> {
    check_provider(&provider)?;
    let token = token.trim().to_string();
    if token.is_empty() || token.len() > 400 || token.chars().any(char::is_whitespace) {
        return Err(AppError::invalid("Jeton invalide"));
    }
    let me = api::get(
        &state.services.client,
        &provider,
        &token,
        api::account_path(&provider),
    )
    .await?;
    let account = super::parse_account(&provider, &me);
    state.services.keys.set(&provider, &token)?;
    state
        .db
        .with(|c| settings::set_internal(c, &account_key(&provider), &account))?;
    Ok(ServiceInfo {
        label: label(&provider).into(),
        provider,
        connected: true,
        account: Some(account),
    })
}

#[tauri::command]
pub fn service_disconnect(state: State<'_, AppState>, provider: String) -> AppResult<()> {
    check_provider(&provider)?;
    state.services.keys.delete(&provider)?;
    state
        .db
        .with(|c| settings::set_internal(c, &account_key(&provider), ""))
}

#[tauri::command]
pub async fn service_targets(
    state: State<'_, AppState>,
    provider: String,
) -> AppResult<Vec<Target>> {
    check_provider(&provider)?;
    let token = state.services.token(&provider)?;
    let v = api::get(
        &state.services.client,
        &provider,
        &token,
        api::targets_path(&provider),
    )
    .await?;
    Ok(super::parse_targets(&provider, &v))
}

#[tauri::command]
pub fn service_links(state: State<'_, AppState>, project_id: String) -> AppResult<Vec<Link>> {
    state.db.with(|c| super::links(c, &project_id))
}

#[tauri::command]
pub fn service_link(
    state: State<'_, AppState>,
    project_id: String,
    provider: String,
    target: Target,
) -> AppResult<Link> {
    state
        .db
        .with(|c| super::link(c, &project_id, &provider, &target))
}

#[tauri::command]
pub fn service_unlink(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.db.with(|c| super::unlink(c, &id))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkDeployments {
    pub link: Link,
    pub deployments: Vec<Deployment>,
    /// Why the provider could not be read, if it could not.
    pub error: Option<String>,
}

/// Latest deployments or runs for each target linked to the project, read live.
#[tauri::command]
pub async fn service_deployments(
    state: State<'_, AppState>,
    project_id: String,
) -> AppResult<Vec<LinkDeployments>> {
    let links = state.db.with(|c| super::links(c, &project_id))?;
    let mut out = Vec::with_capacity(links.len());
    for link in links {
        let result = match state.services.token(&link.provider) {
            Ok(token) => api::get(
                &state.services.client,
                &link.provider,
                &token,
                &api::deployments_path(&link),
            )
            .await
            .map(|v| match link.provider.as_str() {
                "vercel" => super::parse_vercel(&link, &v),
                "netlify" => super::parse_netlify(&link, &v),
                _ => super::parse_github(&link, &v),
            }),
            Err(e) => Err(e),
        };
        out.push(match result {
            Ok(deployments) => LinkDeployments {
                link,
                deployments,
                error: None,
            },
            Err(e) => LinkDeployments {
                link,
                deployments: vec![],
                error: Some(e.to_string()),
            },
        });
    }
    Ok(out)
}
