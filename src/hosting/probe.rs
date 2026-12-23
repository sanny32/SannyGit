//! Self-hosted GitLab detection for repository recognition and icons:
//! 1. Configured hosting servers and public providers (`Provider::from_remote_url_with_servers`).
//! 2. Offline hostname heuristic (domain label containing `gitlab`).
//! 3. Lightweight HTTP probe (`/api/v4/version` with optional `/users/sign_in` confirmation).

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::Duration;

use reqwest::header::HeaderMap;
use reqwest::Url;

use crate::clone_source::Provider;

use super::{extract_remote_host, HostingServer};

const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const VERSION_BODY_LIMIT: usize = 16 * 1024;
const SIGN_IN_BODY_LIMIT: usize = 32 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeCacheEntry {
    /// Confirmed provider or confirmed non-GitLab HTTP response: cached for the whole session.
    Definitive(Option<Provider>),
    /// Host could not be reached (offline, VPN disconnected, timeout): retryable after a cooldown.
    Unreachable,
}

impl ProbeCacheEntry {
    pub fn provider(self) -> Option<Provider> {
        match self {
            Self::Definitive(provider) => provider,
            Self::Unreachable => None,
        }
    }
}

/// Returns `true` when a hostname clearly identifies a self-hosted GitLab instance
/// (e.g. `gitlab.company.local`, `br-gitlab.nft.local`, `gitlab01.corp`).
pub fn is_gitlab_hostname(host: &str) -> bool {
    let normalized = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if normalized.is_empty() || normalized.parse::<IpAddr>().is_ok() {
        return false;
    }
    normalized.split('.').any(|label| {
        label.split('-').any(|token| {
            token == "gitlab"
                || token.strip_prefix("gitlab").is_some_and(|suffix| {
                    !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
                })
        })
    })
}

/// Offline provider detection for repository recognition:
/// configured hosting servers -> public providers -> self-hosted GitLab hostname heuristic.
pub fn detect_offline(remote: &str, servers: &[HostingServer]) -> Option<Provider> {
    if let Some(provider) = Provider::from_remote_url_with_servers(remote, servers) {
        return Some(provider);
    }
    let host = extract_remote_host(remote)?;
    is_gitlab_hostname(&host).then_some(Provider::GitLabSelfHosted)
}

/// Combined provider detection with per-host probe cache:
/// returns `(detected_provider, new_cache_entry)`.
pub fn detect_with_probe(
    remote: &str,
    servers: &[HostingServer],
    cache: &HashMap<String, ProbeCacheEntry>,
) -> (Option<Provider>, Option<(String, ProbeCacheEntry)>) {
    if let Some(provider) = detect_offline(remote, servers) {
        return (Some(provider), None);
    }
    let Some((cache_key, candidates)) = probe_targets(remote) else {
        return (None, None);
    };
    if let Some(&cached) = cache.get(&cache_key) {
        return (cached.provider(), None);
    }
    let entry = probe_candidates(&candidates);
    (entry.provider(), Some((cache_key, entry)))
}

fn probe_targets(remote: &str) -> Option<(String, Vec<String>)> {
    if remote.contains("://") {
        let url = Url::parse(remote).ok()?;
        let host = url.host_str()?.to_ascii_lowercase();
        if host.is_empty() {
            return None;
        }
        return match url.scheme() {
            "https" | "http" => {
                let origin = match url.port() {
                    Some(port) => format!("{}://{host}:{port}", url.scheme()),
                    None => format!("{}://{host}", url.scheme()),
                };
                Some((origin.clone(), vec![origin]))
            }
            "ssh" | "git" => Some((
                format!("host:{host}"),
                vec![format!("https://{host}"), format!("http://{host}")],
            )),
            _ => None,
        };
    }
    let host = extract_remote_host(remote)?;
    Some((
        format!("host:{host}"),
        vec![format!("https://{host}"), format!("http://{host}")],
    ))
}

fn probe_candidates(candidates: &[String]) -> ProbeCacheEntry {
    if candidates.is_empty() {
        return ProbeCacheEntry::Definitive(None);
    }
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return ProbeCacheEntry::Unreachable;
    };
    rt.block_on(probe_candidates_async(candidates))
}

async fn probe_candidates_async(candidates: &[String]) -> ProbeCacheEntry {
    let Ok(client) = reqwest::Client::builder()
        .user_agent("SannyGit")
        .timeout(PROBE_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
    else {
        return ProbeCacheEntry::Unreachable;
    };

    for base in candidates {
        match probe_base_url(&client, base).await {
            ProbeOutcome::GitLab => {
                return ProbeCacheEntry::Definitive(Some(Provider::GitLabSelfHosted));
            }
            ProbeOutcome::NotGitLab => return ProbeCacheEntry::Definitive(None),
            ProbeOutcome::Unreachable => continue,
        }
    }
    ProbeCacheEntry::Unreachable
}

enum ProbeOutcome {
    GitLab,
    NotGitLab,
    Unreachable,
}

async fn probe_base_url(client: &reqwest::Client, base: &str) -> ProbeOutcome {
    let Ok(response) = client.get(format!("{base}/api/v4/version")).send().await else {
        return ProbeOutcome::Unreachable;
    };
    if has_gitlab_headers(response.headers()) {
        return ProbeOutcome::GitLab;
    }
    let status = response.status();
    let body = read_bounded_body(response, VERSION_BODY_LIMIT).await;
    if status.is_success() && is_gitlab_version_json(&body) {
        return ProbeOutcome::GitLab;
    }
    if status.as_u16() == 401
        && is_gitlab_unauthorized_json(&body)
        && confirm_gitlab_sign_in(client, base).await
    {
        return ProbeOutcome::GitLab;
    }
    ProbeOutcome::NotGitLab
}

async fn confirm_gitlab_sign_in(client: &reqwest::Client, base: &str) -> bool {
    let Ok(response) = client.get(format!("{base}/users/sign_in")).send().await else {
        return false;
    };
    if has_gitlab_headers(response.headers()) {
        return true;
    }
    let body = read_bounded_body(response, SIGN_IN_BODY_LIMIT).await;
    has_gitlab_sign_in_marker(&body)
}

async fn read_bounded_body(mut response: reqwest::Response, limit: usize) -> Vec<u8> {
    let mut out = Vec::new();
    while out.len() < limit {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                let remaining = limit - out.len();
                out.extend_from_slice(&chunk[..chunk.len().min(remaining)]);
            }
            Ok(None) | Err(_) => break,
        }
    }
    out
}

fn has_gitlab_headers(headers: &HeaderMap) -> bool {
    for (name, value) in headers {
        let lower = name.as_str().to_ascii_lowercase();
        if lower.starts_with("x-gitlab-") || lower.starts_with("gitlab-") {
            return true;
        }
        if lower == "set-cookie"
            && value
                .to_str()
                .is_ok_and(|cookie| cookie.contains("_gitlab_session="))
        {
            return true;
        }
    }
    false
}

fn is_gitlab_version_json(body: &[u8]) -> bool {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
        return false;
    };
    let Some(obj) = value.as_object() else {
        return false;
    };
    obj.get("version").and_then(|v| v.as_str()).is_some()
        && obj.get("revision").and_then(|v| v.as_str()).is_some()
}

fn is_gitlab_unauthorized_json(body: &[u8]) -> bool {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
        return false;
    };
    value
        .get("message")
        .and_then(|v| v.as_str())
        .is_some_and(|msg| msg == "401 Unauthorized")
}

fn has_gitlab_sign_in_marker(body: &[u8]) -> bool {
    let text = String::from_utf8_lossy(body);
    text.contains("_gitlab_session")
        || text.contains("gon.gitlab_url")
        || text.contains("content=\"GitLab\"")
        || text.contains("GitLab</title>")
}

#[cfg(test)]
mod tests;
