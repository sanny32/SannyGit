//! Configured Git hosting servers (GitHub, GitLab, Bitbucket, Codeberg, Gitea/Forgejo, Azure DevOps)
//! for Pull Request / Merge Request API integration and credential storage.

use std::collections::BTreeSet;
use std::time::Duration;

use reqwest::Url;
use serde::{Deserialize, Serialize};

use crate::clone_source::Provider;

pub mod probe;

const SECRET_SERVICE: &str = "SannyGit Hosting Server";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostingProviderKind {
    #[default]
    GitHub,
    GitLab,
    Bitbucket,
    Codeberg,
    Gitea,
    AzureDevOps,
}

impl HostingProviderKind {
    pub const ALL: [Self; 6] = [
        Self::GitHub,
        Self::GitLab,
        Self::Bitbucket,
        Self::Codeberg,
        Self::Gitea,
        Self::AzureDevOps,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::GitHub => "GitHub",
            Self::GitLab => "GitLab",
            Self::Bitbucket => "Bitbucket",
            Self::Codeberg => "Codeberg",
            Self::Gitea => "Gitea / Forgejo",
            Self::AzureDevOps => "Azure DevOps",
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::GitHub => "https://github.com",
            Self::GitLab => "https://gitlab.com",
            Self::Bitbucket => "https://bitbucket.org",
            Self::Codeberg => "https://codeberg.org",
            Self::Gitea => "",
            Self::AzureDevOps => "https://dev.azure.com",
        }
    }

    pub fn url_placeholder(self) -> &'static str {
        match self {
            Self::GitHub => "https://github.com or https://github.company.com",
            Self::GitLab => "https://gitlab.com or https://gitlab.company.com",
            Self::Bitbucket => "https://bitbucket.org",
            Self::Codeberg => "https://codeberg.org",
            Self::Gitea => "https://git.example.com",
            Self::AzureDevOps => "https://dev.azure.com",
        }
    }

    pub fn token_hint(self) -> &'static str {
        match self {
            Self::GitHub => "Personal access token (repo / pull_requests scope)",
            Self::GitLab => "Personal access token (api scope)",
            Self::Bitbucket => "Access token or App password (set username for App password)",
            Self::Codeberg | Self::Gitea => "Personal access token (read:repository, write:issue)",
            Self::AzureDevOps => "Personal access token",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HostingServer {
    pub id: String,
    pub name: String,
    pub provider: HostingProviderKind,
    pub base_url: String,
    pub username: String,
}

impl HostingServer {
    pub fn new(id: String, provider: HostingProviderKind) -> Self {
        Self {
            id,
            name: provider.label().into(),
            provider,
            base_url: provider.default_base_url().into(),
            username: String::new(),
        }
    }

    pub fn normalized_base_url(&self) -> Result<String, String> {
        let raw = self.base_url.trim().trim_end_matches('/');
        if raw.is_empty() {
            return Err("Server URL is required.".into());
        }
        if raw.chars().any(char::is_control) {
            return Err("Server URL contains invalid control characters.".into());
        }
        let parsed = Url::parse(raw)
            .map_err(|_| "Server URL must be a valid http:// or https:// address.")?;
        if !matches!(parsed.scheme(), "https" | "http") {
            return Err("Server URL must start with https:// or http://.".into());
        }
        if !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
        {
            return Err(
                "Do not include credentials, queries, or fragments in the server URL; use the token field instead.".into(),
            );
        }
        let Some(host) = parsed.host_str().filter(|h| !h.is_empty()) else {
            return Err("Server URL must include a host name.".into());
        };
        let is_loopback = host.eq_ignore_ascii_case("localhost")
            || host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback());
        if parsed.scheme() == "http" && !is_loopback {
            return Err("Hosting server URLs outside localhost require HTTPS.".into());
        }
        Ok(raw.to_owned())
    }

    pub fn host(&self) -> Option<String> {
        let parsed = Url::parse(self.base_url.trim()).ok()?;
        let host = parsed.host_str()?.to_ascii_lowercase();
        (!host.is_empty()).then_some(host)
    }

    pub fn api_base_url(&self) -> Option<String> {
        let base = self.normalized_base_url().ok()?;
        let host = self.host()?;
        Some(match self.provider {
            HostingProviderKind::GitHub => {
                if host == "github.com" {
                    "https://api.github.com".into()
                } else {
                    format!("{base}/api/v3")
                }
            }
            HostingProviderKind::GitLab => format!("{base}/api/v4"),
            HostingProviderKind::Bitbucket => {
                if host == "bitbucket.org" {
                    "https://api.bitbucket.org/2.0".into()
                } else {
                    format!("{base}/rest/api/1.0")
                }
            }
            HostingProviderKind::Codeberg | HostingProviderKind::Gitea => {
                format!("{base}/api/v1")
            }
            HostingProviderKind::AzureDevOps => base,
        })
    }

    pub fn matches_host(&self, remote_host: &str) -> bool {
        let Some(server_host) = self.host() else {
            return false;
        };
        normalize_remote_host(&remote_host.to_ascii_lowercase())
            == normalize_remote_host(&server_host)
    }

    pub fn to_clone_provider(&self) -> Provider {
        let host = self.host().unwrap_or_default();
        match self.provider {
            HostingProviderKind::GitHub => {
                if host == "github.com" {
                    Provider::GitHub
                } else {
                    Provider::GitHubEnterprise
                }
            }
            HostingProviderKind::GitLab => {
                if host == "gitlab.com" {
                    Provider::GitLab
                } else {
                    Provider::GitLabSelfHosted
                }
            }
            HostingProviderKind::Bitbucket => {
                if host == "bitbucket.org" {
                    Provider::Bitbucket
                } else {
                    Provider::BitbucketServer
                }
            }
            HostingProviderKind::Codeberg => Provider::Codeberg,
            HostingProviderKind::Gitea => Provider::Gitea,
            HostingProviderKind::AzureDevOps => {
                if host == "dev.azure.com" {
                    Provider::Azure
                } else {
                    Provider::AzureServer
                }
            }
        }
    }
}

pub fn normalize_remote_host(host: &str) -> &str {
    match host {
        "ssh.github.com" => "github.com",
        "altssh.gitlab.com" => "gitlab.com",
        "altssh.bitbucket.org" => "bitbucket.org",
        "ssh.dev.azure.com" => "dev.azure.com",
        other => other,
    }
}

pub fn extract_remote_host(remote: &str) -> Option<String> {
    if remote.contains("://") {
        let url = Url::parse(remote).ok()?;
        if !matches!(url.scheme(), "https" | "http" | "ssh" | "git") {
            return None;
        }
        return Some(url.host_str()?.to_ascii_lowercase());
    }
    let (authority, _) = remote.split_once(':')?;
    if authority.contains(['/', '\\']) {
        return None;
    }
    let host = authority.rsplit('@').next()?.to_ascii_lowercase();
    (!host.is_empty()).then_some(host)
}

pub fn find_server_for_host<'a>(
    servers: &'a [HostingServer],
    host: &str,
) -> Option<&'a HostingServer> {
    servers.iter().find(|server| server.matches_host(host))
}

pub fn validate_servers(servers: &[HostingServer]) -> Result<(), String> {
    let mut hosts = BTreeSet::new();
    for (index, server) in servers.iter().enumerate() {
        let label = if server.name.trim().is_empty() {
            format!("Server #{}", index + 1)
        } else {
            server.name.trim().to_owned()
        };
        if server.name.trim().is_empty() {
            return Err(format!("{label}: Server name is required."));
        }
        if server.name.chars().any(char::is_control) {
            return Err(format!("{label}: Server name contains invalid characters."));
        }
        if server.username.chars().any(char::is_control) {
            return Err(format!("{label}: Username contains invalid characters."));
        }
        server
            .normalized_base_url()
            .map_err(|error| format!("{label}: {error}"))?;
        if let Some(host) = server.host() {
            let normalized = normalize_remote_host(&host).to_owned();
            if !hosts.insert(normalized.clone()) {
                return Err(format!(
                    "{label}: Duplicate hosting server for host '{normalized}'."
                ));
            }
        }
    }
    Ok(())
}

pub fn next_server_id(servers: &[HostingServer]) -> String {
    let mut counter = servers.len().saturating_add(1);
    loop {
        let candidate = format!("server-{counter}");
        if servers.iter().all(|server| server.id != candidate) {
            return candidate;
        }
        counter += 1;
    }
}

pub fn load_server_token(server_id: &str) -> Result<Option<String>, String> {
    if server_id.trim().is_empty() {
        return Ok(None);
    }
    crate::secret_store::read(SECRET_SERVICE, server_id)
        .map_err(|_| "review.token_read_error".into())
}

pub fn save_server_token(server_id: &str, token: Option<&str>) -> Result<(), String> {
    if server_id.trim().is_empty() {
        return Ok(());
    }
    match token.map(str::trim).filter(|token| !token.is_empty()) {
        Some(token) => crate::secret_store::write(SECRET_SERVICE, server_id, token),
        None => crate::secret_store::delete(SECRET_SERVICE, server_id),
    }
    .map_err(|_| "review.token_write_error".into())
}

pub fn test_connection(server: &HostingServer, token: Option<&str>) -> Result<String, String> {
    let api_base = server
        .api_base_url()
        .ok_or_else(|| "Server URL must be a valid http:// or https:// address.".to_owned())?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "hosting.network_error".to_owned())?;
    rt.block_on(test_connection_async(server, &api_base, token))
}

async fn test_connection_async(
    server: &HostingServer,
    api_base: &str,
    token: Option<&str>,
) -> Result<String, String> {
    let token = token
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| "hosting.token_required".to_owned())?;
    let client = reqwest::Client::builder()
        .user_agent("SannyGit")
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "hosting.network_error".to_owned())?;

    let req = match server.provider {
        HostingProviderKind::GitHub => client
            .get(format!("{api_base}/user"))
            .header("Accept", "application/vnd.github+json")
            .bearer_auth(token),
        HostingProviderKind::GitLab => client
            .get(format!("{api_base}/user"))
            .header("PRIVATE-TOKEN", token),
        HostingProviderKind::Codeberg | HostingProviderKind::Gitea => client
            .get(format!("{api_base}/user"))
            .header("Authorization", format!("token {token}")),
        HostingProviderKind::Bitbucket => {
            if server.host().as_deref() != Some("bitbucket.org") {
                return Err("review.api_browser_only".into());
            }
            let req = client.get(format!("{api_base}/user"));
            let user = server.username.trim();
            if user.is_empty() {
                req.bearer_auth(token)
            } else {
                req.basic_auth(user, Some(token))
            }
        }
        HostingProviderKind::AzureDevOps => {
            return Err("review.api_browser_only".into());
        }
    };

    let mut response = req
        .send()
        .await
        .map_err(|_| "hosting.network_error".to_owned())?;
    if !response.status().is_success() {
        if server.provider == HostingProviderKind::GitHub {
            let explained = crate::review::explain_github_read_failure(response).await;
            return Err(hosting_github_error(explained));
        }
        let key = match response.status().as_u16() {
            401 => "hosting.auth_error",
            403 | 429 => "hosting.access_error",
            404 => "hosting.not_found",
            _ => "hosting.network_error",
        };
        return Err(key.into());
    }
    const MAX_USER_RESPONSE_BYTES: usize = 256 * 1024;
    if response
        .content_length()
        .is_some_and(|len| len > MAX_USER_RESPONSE_BYTES as u64)
    {
        return Err("hosting.network_error".to_owned());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "hosting.network_error".to_owned())?
    {
        if bytes.len().saturating_add(chunk.len()) > MAX_USER_RESPONSE_BYTES {
            return Err("hosting.network_error".to_owned());
        }
        bytes.extend_from_slice(&chunk);
    }
    let body: UserIdentity =
        serde_json::from_slice(&bytes).map_err(|_| "hosting.network_error".to_owned())?;
    let name = body
        .login
        .or(body.username)
        .or(body.nickname)
        .or(body.display_name)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "OK".into());
    Ok(name)
}

/// Keep the connection-test wording when GitHub does not name a cause. A named
/// permission, scope, rate limit, or server message is already a finished sentence
/// or the `review.rate_limited` key, and the settings window translates both.
fn hosting_github_error(explained: String) -> String {
    match explained.as_str() {
        "review.auth_error" => "hosting.auth_error".into(),
        "review.not_found" => "hosting.not_found".into(),
        "review.access_error" => "hosting.access_error".into(),
        "review.network_error" => "hosting.network_error".into(),
        _ => explained,
    }
}

#[derive(Deserialize)]
struct UserIdentity {
    login: Option<String>,
    username: Option<String>,
    nickname: Option<String>,
    display_name: Option<String>,
}

#[cfg(test)]
mod tests;
