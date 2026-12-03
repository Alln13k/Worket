//! Calls to the providers' public REST APIs. The token is only ever placed in
//! the Authorization header; error messages never contain it.

use std::time::Duration;

use serde_json::Value;

use super::{label, Link};
use crate::error::{AppError, AppResult};

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(25))
        .user_agent(concat!("Worket/", env!("CARGO_PKG_VERSION")))
        .build()
        .unwrap_or_default()
}

fn base(provider: &str) -> &'static str {
    match provider {
        "vercel" => "https://api.vercel.com",
        "netlify" => "https://api.netlify.com/api/v1",
        _ => "https://api.github.com",
    }
}

/// Path segment encoding for ids that come from the provider.
fn seg(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c.to_string()
            } else {
                format!("%{:02X}", c as u32)
            }
        })
        .collect()
}

pub async fn get(
    client: &reqwest::Client,
    provider: &str,
    token: &str,
    path: &str,
) -> AppResult<Value> {
    let mut req = client
        .get(format!("{}{path}", base(provider)))
        .bearer_auth(token);
    if provider == "github" {
        req = req
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
    }
    let name = label(provider);
    let resp = req
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("{name} injoignable : {}", e.without_url())))?;
    let status = resp.status();
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return Err(AppError::invalid(format!(
            "{name} a refusé le jeton (code {}). Vérifiez ses droits ou remplacez-le.",
            status.as_u16()
        )));
    }
    if status.as_u16() == 404 {
        return Err(AppError::NotFound(format!("Ressource {name}")));
    }
    if !status.is_success() {
        return Err(AppError::Internal(format!(
            "{name} a répondu avec le code {}",
            status.as_u16()
        )));
    }
    resp.json::<Value>()
        .await
        .map_err(|_| AppError::Internal(format!("Réponse illisible de {name}")))
}

pub fn account_path(provider: &str) -> &'static str {
    match provider {
        "vercel" => "/v2/user",
        "netlify" => "/user",
        _ => "/user",
    }
}

pub fn targets_path(provider: &str) -> &'static str {
    match provider {
        "vercel" => "/v9/projects?limit=100",
        "netlify" => "/sites?per_page=100&filter=all",
        _ => "/user/repos?per_page=100&sort=updated",
    }
}

pub fn deployments_path(link: &Link) -> String {
    match link.provider.as_str() {
        "vercel" => format!(
            "/v6/deployments?projectId={}&limit=10",
            seg(&link.target_id)
        ),
        "netlify" => format!("/sites/{}/deploys?per_page=10", seg(&link.target_id)),
        _ => {
            // full_name is "owner/repo": keep the slash, encode the parts.
            let (o, r) = link
                .target_id
                .split_once('/')
                .unwrap_or((&link.target_id, ""));
            format!("/repos/{}/{}/actions/runs?per_page=10", seg(o), seg(r))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_ids_in_paths() {
        let link = Link {
            id: "l".into(),
            project_id: "p".into(),
            provider: "github".into(),
            target_id: "me/my repo".into(),
            target_name: "x".into(),
            target_url: None,
            created_at: String::new(),
        };
        assert_eq!(
            deployments_path(&link),
            "/repos/me/my%20repo/actions/runs?per_page=10"
        );
        let v = Link {
            provider: "vercel".into(),
            target_id: "prj_1&x=2".into(),
            ..link
        };
        assert_eq!(
            deployments_path(&v),
            "/v6/deployments?projectId=prj_1%26x%3D2&limit=10"
        );
    }
}
