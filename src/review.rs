use std::{path::Path, time::Duration};

use reqwest::Url;
use serde::Deserialize;

use crate::{
    clone_source::Provider,
    git::GitContext,
    hosting::{self, HostingServer},
    repository,
};

mod api;
mod credential;

pub(crate) use api::explain_github_read_failure;
pub(crate) use credential::{load_token, token_source, update_token, TokenSource};

pub(crate) const UNSUPPORTED: &str = "review.unsupported";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PrStateFilter {
    #[default]
    Open,
    Closed,
    All,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MergeMethod {
    #[default]
    Merge,
    Squash,
    Rebase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PullRequest {
    pub(crate) number: u64,
    pub(crate) title: String,
    pub(crate) state: String,
    pub(crate) author: String,
    pub(crate) author_avatar_url: Option<String>,
    pub(crate) author_association: Option<String>,
    pub(crate) head_branch: String,
    pub(crate) base_branch: String,
    pub(crate) draft: bool,
    pub(crate) body: String,
    pub(crate) html_url: String,
    pub(crate) updated_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReviewComment {
    pub(crate) author: String,
    pub(crate) author_avatar_url: Option<String>,
    pub(crate) author_association: Option<String>,
    pub(crate) review_state: Option<String>,
    pub(crate) file_context: Option<String>,
    pub(crate) body: String,
    pub(crate) created_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) provider: Provider,
    pub(crate) owner: String,
    pub(crate) repo: String,
    pub(crate) base_url: Option<String>,
    pub(crate) server_id: Option<String>,
    pub(crate) username: Option<String>,
}

impl Target {
    #[cfg(test)]
    pub(crate) fn discover(git: &GitContext, root: &Path) -> Result<Self, String> {
        Self::discover_with_servers(git, root, &[])
    }

    pub(crate) fn discover_with_servers(
        git: &GitContext,
        root: &Path,
        servers: &[HostingServer],
    ) -> Result<Self, String> {
        let (_, remote) =
            repository::hosting_remote_with_servers(git, root, servers)?.ok_or(UNSUPPORTED)?;
        Self::from_remote_with_servers(&remote, servers).ok_or_else(|| UNSUPPORTED.into())
    }

    #[cfg(test)]
    pub(crate) fn from_remote(remote: &str) -> Option<Self> {
        Self::from_remote_with_servers(remote, &[])
    }

    pub(crate) fn from_remote_with_servers(
        remote: &str,
        servers: &[HostingServer],
    ) -> Option<Self> {
        let matched = hosting::extract_remote_host(remote)
            .and_then(|host| hosting::find_server_for_host(servers, &host));
        let provider = matched
            .map(HostingServer::to_clone_provider)
            .or_else(|| Provider::from_remote_url(remote))?;
        if provider == Provider::Url {
            return None;
        }
        let path = if remote.contains("://") {
            Url::parse(remote)
                .ok()?
                .path()
                .trim_start_matches('/')
                .to_owned()
        } else {
            remote.split_once(':')?.1.to_owned()
        };
        let cleaned = path.trim_end_matches('/');
        let valid = |component: &str| {
            !matches!(component, "" | "." | "..")
                && component
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        };
        let base_url = matched.and_then(|server| server.normalized_base_url().ok());
        let server_id = matched.map(|server| server.id.clone());
        let username = matched
            .map(|server| server.username.trim().to_owned())
            .filter(|user| !user.is_empty());

        if matches!(provider, Provider::Azure | Provider::AzureServer) {
            // dev.azure.com/{org}/{project}/_git/{repo}
            let parts: Vec<&str> = cleaned.split('/').collect();
            let git_pos = parts.iter().position(|&p| p == "_git")?;
            if git_pos >= 1 && git_pos + 1 < parts.len() {
                let owner = parts[..git_pos].join("/");
                let repo = parts[git_pos + 1]
                    .strip_suffix(".git")
                    .unwrap_or(parts[git_pos + 1]);
                if parts[..git_pos].iter().all(|p| valid(p)) && valid(repo) {
                    return Some(Self {
                        provider,
                        owner,
                        repo: repo.into(),
                        base_url,
                        server_id,
                        username,
                    });
                }
            }
            return None;
        }

        if matches!(provider, Provider::GitLab | Provider::GitLabSelfHosted) {
            let (owner, repo) = cleaned.rsplit_once('/')?;
            let repo = repo.strip_suffix(".git").unwrap_or(repo);
            let owner_valid = !owner.is_empty() && owner.split('/').all(valid);
            return (owner_valid && valid(repo)).then(|| Self {
                provider,
                owner: owner.into(),
                repo: repo.into(),
                base_url,
                server_id,
                username,
            });
        }

        let cleaned = if provider == Provider::BitbucketServer {
            cleaned.strip_prefix("scm/").unwrap_or(cleaned)
        } else {
            cleaned
        };
        let (owner, repo) = cleaned.split_once('/')?;
        let repo = repo.strip_suffix(".git").unwrap_or(repo);
        (valid(owner) && valid(repo)).then(|| Self {
            provider,
            owner: owner.into(),
            repo: repo.into(),
            base_url,
            server_id,
            username,
        })
    }

    pub(crate) fn provider_name(&self) -> &'static str {
        match self.provider {
            Provider::GitHub | Provider::GitHubEnterprise => "GitHub",
            Provider::GitLab | Provider::GitLabSelfHosted => "GitLab",
            Provider::Bitbucket | Provider::BitbucketServer => "Bitbucket",
            Provider::Codeberg => "Codeberg",
            Provider::Gitea => "Gitea / Forgejo",
            Provider::Azure | Provider::AzureServer => "Azure DevOps",
            Provider::Url => "Git",
        }
    }

    pub(crate) fn supports_integrated_api(&self) -> bool {
        provider_supports_integrated_api(self.provider)
    }

    pub(crate) fn web_base_url(&self) -> String {
        if let Some(base) = self
            .base_url
            .as_deref()
            .map(|url| url.trim().trim_end_matches('/'))
            .filter(|url| !url.is_empty())
        {
            return base.to_owned();
        }
        match self.provider {
            Provider::GitHub | Provider::GitHubEnterprise => "https://github.com".into(),
            Provider::GitLab | Provider::GitLabSelfHosted => "https://gitlab.com".into(),
            Provider::Bitbucket | Provider::BitbucketServer => "https://bitbucket.org".into(),
            Provider::Codeberg | Provider::Gitea => "https://codeberg.org".into(),
            Provider::Azure | Provider::AzureServer => "https://dev.azure.com".into(),
            Provider::Url => "https://github.com".into(),
        }
    }

    pub(crate) fn api_base_url(&self) -> String {
        let base = self.web_base_url();
        match self.provider {
            Provider::GitHub => "https://api.github.com".into(),
            Provider::GitHubEnterprise => format!("{base}/api/v3"),
            Provider::GitLab | Provider::GitLabSelfHosted => format!("{base}/api/v4"),
            Provider::Codeberg | Provider::Gitea => format!("{base}/api/v1"),
            Provider::Bitbucket => "https://api.bitbucket.org/2.0".into(),
            Provider::BitbucketServer => format!("{base}/rest/api/1.0"),
            Provider::Azure | Provider::AzureServer | Provider::Url => base,
        }
    }

    pub(crate) fn web_url(&self) -> String {
        let base = self.web_base_url();
        match self.provider {
            Provider::Azure | Provider::AzureServer => {
                format!("{base}/{}/_git/{}", self.owner, self.repo)
            }
            _ => format!("{base}/{}/{}", self.owner, self.repo),
        }
    }

    /// Browser page that lists this repository's pull requests.
    pub(crate) fn pulls_url(&self) -> String {
        let web = self.web_url();
        match self.provider {
            Provider::GitHub
            | Provider::GitHubEnterprise
            | Provider::Codeberg
            | Provider::Gitea => format!("{web}/pulls"),
            Provider::GitLab | Provider::GitLabSelfHosted => format!("{web}/-/merge_requests"),
            Provider::Bitbucket | Provider::BitbucketServer => format!("{web}/pull-requests"),
            Provider::Azure | Provider::AzureServer => format!("{web}/pullrequests"),
            Provider::Url => web,
        }
    }

    /// Visible path of [`Self::pulls_url`], without the scheme and host.
    pub(crate) fn pulls_label(&self) -> String {
        self.pulls_url()
            .strip_prefix(&self.web_base_url())
            .unwrap_or_default()
            .trim_start_matches('/')
            .to_owned()
    }

    pub(crate) fn compare_url(&self, branch: &str) -> String {
        let encoded = url_encode_segment(branch);
        match self.provider {
            Provider::GitHub | Provider::GitHubEnterprise => {
                format!("{}/compare/{encoded}?expand=1", self.web_url())
            }
            Provider::GitLab | Provider::GitLabSelfHosted => format!(
                "{}/-/merge_requests/new?merge_request[source_branch]={encoded}",
                self.web_url()
            ),
            Provider::Codeberg | Provider::Gitea => {
                format!("{}/compare/{encoded}", self.web_url())
            }
            Provider::Bitbucket | Provider::BitbucketServer => {
                format!("{}/pull-requests/new?source={encoded}", self.web_url())
            }
            Provider::Azure | Provider::AzureServer => {
                format!("{}/pullrequestcreate?sourceRef={encoded}", self.web_url())
            }
            Provider::Url => self.web_url(),
        }
    }

    pub(crate) fn open_pull_request(&self, branch: &str) -> Result<(), String> {
        Self::open_url(&self.compare_url(branch))
    }

    pub(crate) fn open_url(url: &str) -> Result<(), String> {
        if !is_safe_browser_url(url) {
            return Err("review.browser_error".into());
        }
        webbrowser::open(url.trim()).map_err(|_| "review.browser_error".into())
    }

    pub(crate) fn sync(&self, branch: &str) -> Result<Summary, String> {
        let token = load_token(self)?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "review.network_error")?;
        match self.provider {
            Provider::GitHub | Provider::GitHubEnterprise => {
                rt.block_on(self.fetch_github_summary(branch, token.as_deref()))
            }
            Provider::GitLab | Provider::GitLabSelfHosted => {
                rt.block_on(api::sync_gitlab(self, branch, token.as_deref()))
            }
            Provider::Codeberg | Provider::Gitea => {
                rt.block_on(api::sync_gitea(self, branch, token.as_deref()))
            }
            Provider::Bitbucket => rt.block_on(api::sync_bitbucket(self, branch, token.as_deref())),
            _ => Err("review.api_browser_only".into()),
        }
    }

    pub(crate) fn list_pull_requests(
        &self,
        filter: PrStateFilter,
    ) -> Result<(Vec<PullRequest>, bool), String> {
        let token = load_token(self)?;
        let has_token = token.is_some();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "review.network_error")?;
        let list = rt.block_on(api::list_pull_requests(self, filter, token.as_deref()))?;
        Ok((list, has_token))
    }

    pub(crate) fn fetch_comments(&self, number: u64) -> Result<Vec<ReviewComment>, String> {
        let token = load_token(self)?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "review.network_error")?;
        rt.block_on(api::fetch_comments(self, number, token.as_deref()))
    }

    pub(crate) fn post_comment(&self, number: u64, body: &str) -> Result<(), String> {
        let token = load_token(self)?.ok_or("review.token_required")?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "review.network_error")?;
        rt.block_on(api::post_comment(self, number, body, &token))
    }

    pub(crate) fn merge_pull_request(
        &self,
        number: u64,
        method: MergeMethod,
    ) -> Result<(), String> {
        let token = load_token(self)?.ok_or("review.token_required")?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "review.network_error")?;
        rt.block_on(api::merge_pull_request(self, number, method, &token))
    }

    async fn fetch_github_summary(
        &self,
        branch: &str,
        token: Option<&str>,
    ) -> Result<Summary, String> {
        let client = reqwest::Client::builder()
            .user_agent("SannyGit")
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "review.network_error")?;
        let base = format!("{}/repos/{}/{}", self.api_base_url(), self.owner, self.repo);
        let request = |suffix: &str, query: &[(&str, &str)]| -> Result<_, String> {
            let url = Url::parse_with_params(&format!("{base}/{suffix}"), query)
                .map_err(|_| "review.network_error")?;
            let request = client
                .get(url)
                .header("Accept", "application/vnd.github+json");
            Ok(match token {
                Some(token) => request.bearer_auth(token),
                None => request,
            })
        };
        let head = format!("{}:{branch}", self.owner);
        let pulls = request(
            "pulls",
            &[("state", "open"), ("head", &head), ("per_page", "1")],
        )?;
        let runs = request(
            "actions/runs",
            &[
                ("branch", branch),
                ("per_page", "1"),
                ("exclude_pull_requests", "true"),
            ],
        )?;
        let (pulls, runs): (Vec<Pull>, Runs) = tokio::try_join!(fetch(pulls), fetch(runs))?;
        Ok(Summary {
            has_pull: !pulls.is_empty(),
            workflow: workflow_state(runs.workflow_runs.first()),
        })
    }
}

pub(crate) fn provider_supports_integrated_api(provider: Provider) -> bool {
    matches!(
        provider,
        Provider::GitHub
            | Provider::GitHubEnterprise
            | Provider::GitLab
            | Provider::GitLabSelfHosted
            | Provider::Codeberg
            | Provider::Gitea
            | Provider::Bitbucket
    )
}

pub(super) fn url_encode_segment(value: &str) -> String {
    use std::fmt::Write as _;
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

pub(crate) fn is_safe_browser_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return false;
    }
    let Ok(parsed) = Url::parse(trimmed) else {
        return false;
    };
    matches!(parsed.scheme(), "https" | "http") && parsed.has_host()
}

const MAX_REVIEW_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

pub(super) async fn fetch<T: serde::de::DeserializeOwned>(
    request: reqwest::RequestBuilder,
) -> Result<T, String> {
    let mut response = request.send().await.map_err(|_| "review.network_error")?;
    if !response.status().is_success() {
        if api::response_is_github(&response) {
            return Err(api::explain_github_read_failure(response).await);
        }
        let key = match response.status().as_u16() {
            401 => "review.auth_error",
            403 | 429 => "review.access_error",
            404 => "review.not_found",
            _ => "review.network_error",
        };
        return Err(key.into());
    }
    if response
        .content_length()
        .is_some_and(|len| len > MAX_REVIEW_RESPONSE_BYTES as u64)
    {
        return Err("review.network_error".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "review.network_error")? {
        if bytes.len().saturating_add(chunk.len()) > MAX_REVIEW_RESPONSE_BYTES {
            return Err("review.network_error".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| "review.network_error".into())
}

#[derive(Deserialize)]
struct Pull {}

#[derive(Deserialize)]
struct Runs {
    workflow_runs: Vec<Run>,
}

#[derive(Deserialize)]
struct Run {
    status: String,
    conclusion: Option<String>,
}

pub(crate) struct Summary {
    pub(crate) has_pull: bool,
    pub(crate) workflow: &'static str,
}

fn workflow_state(run: Option<&Run>) -> &'static str {
    let Some(run) = run else {
        return "review.ci_none";
    };
    match (run.status.as_str(), run.conclusion.as_deref()) {
        ("completed", Some("success")) => "review.ci_success",
        ("completed", Some("failure" | "timed_out" | "startup_failure")) => "review.ci_failure",
        ("completed", Some("cancelled")) => "review.ci_cancelled",
        ("completed", _) => "review.ci_completed",
        _ => "review.ci_pending",
    }
}

#[cfg(test)]
mod tests;
