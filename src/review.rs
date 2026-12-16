use std::{path::Path, time::Duration};

use reqwest::Url;
use serde::Deserialize;

use crate::{clone_source::Provider, git::GitContext, repository};

mod api;
mod credential;

pub(crate) use credential::{load_token, update_token};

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
    pub(crate) body: String,
    pub(crate) created_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) provider: Provider,
    pub(crate) owner: String,
    pub(crate) repo: String,
}

impl Target {
    pub(crate) fn discover(git: &GitContext, root: &Path) -> Result<Self, String> {
        let (_, remote) = repository::hosting_remote(git, root)?.ok_or(UNSUPPORTED)?;
        Self::from_remote(&remote).ok_or_else(|| UNSUPPORTED.into())
    }

    pub(crate) fn from_remote(remote: &str) -> Option<Self> {
        let provider = Provider::from_remote_url(remote)?;
        if !matches!(
            provider,
            Provider::GitHub | Provider::GitLab | Provider::Bitbucket | Provider::Azure
        ) {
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

        if provider == Provider::Azure {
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
                    });
                }
            }
            return None;
        }

        let (owner, repo) = cleaned.split_once('/')?;
        let repo = repo.strip_suffix(".git").unwrap_or(repo);
        (valid(owner) && valid(repo)).then(|| Self {
            provider,
            owner: owner.into(),
            repo: repo.into(),
        })
    }

    pub(crate) fn provider_name(&self) -> &'static str {
        match self.provider {
            Provider::GitHub | Provider::GitHubEnterprise => "GitHub",
            Provider::GitLab | Provider::GitLabSelfHosted => "GitLab",
            Provider::Bitbucket | Provider::BitbucketServer => "Bitbucket",
            Provider::Azure | Provider::AzureServer => "Azure DevOps",
            Provider::Url => "Git",
        }
    }

    pub(crate) fn supports_integrated_api(&self) -> bool {
        matches!(self.provider, Provider::GitHub | Provider::GitLab)
    }

    pub(crate) fn web_url(&self) -> String {
        match self.provider {
            Provider::GitHub => format!("https://github.com/{}/{}", self.owner, self.repo),
            Provider::GitLab => format!("https://gitlab.com/{}/{}", self.owner, self.repo),
            Provider::Bitbucket => format!("https://bitbucket.org/{}/{}", self.owner, self.repo),
            Provider::Azure => {
                format!("https://dev.azure.com/{}/_git/{}", self.owner, self.repo)
            }
            _ => format!("https://github.com/{}/{}", self.owner, self.repo),
        }
    }

    pub(crate) fn compare_url(&self, branch: &str) -> String {
        let encoded = url_encode_segment(branch);
        match self.provider {
            Provider::GitHub => format!("{}/compare/{encoded}?expand=1", self.web_url()),
            Provider::GitLab => format!(
                "{}/-/merge_requests/new?merge_request[source_branch]={encoded}",
                self.web_url()
            ),
            Provider::Bitbucket => {
                format!("{}/pull-requests/new?source={encoded}", self.web_url())
            }
            Provider::Azure => {
                format!("{}/pullrequestcreate?sourceRef={encoded}", self.web_url())
            }
            _ => self.web_url(),
        }
    }

    pub(crate) fn open_pull_request(&self, branch: &str) -> Result<(), String> {
        webbrowser::open(&self.compare_url(branch)).map_err(|_| "review.browser_error".into())
    }

    pub(crate) fn open_url(url: &str) -> Result<(), String> {
        webbrowser::open(url).map_err(|_| "review.browser_error".into())
    }

    pub(crate) fn sync(&self, branch: &str) -> Result<Summary, String> {
        let token = load_token(self)?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "review.network_error")?;
        match self.provider {
            Provider::GitHub => rt.block_on(self.fetch_github_summary(branch, token.as_deref())),
            Provider::GitLab => rt.block_on(api::sync_gitlab(self, branch, token.as_deref())),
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
        let base = format!("https://api.github.com/repos/{}/{}", self.owner, self.repo);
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

pub(super) async fn fetch<T: serde::de::DeserializeOwned>(
    request: reqwest::RequestBuilder,
) -> Result<T, String> {
    let response = request.send().await.map_err(|_| "review.network_error")?;
    if !response.status().is_success() {
        let key = match response.status().as_u16() {
            401 => "review.auth_error",
            403 | 429 => "review.access_error",
            404 => "review.not_found",
            _ => "review.network_error",
        };
        return Err(key.into());
    }
    response
        .json()
        .await
        .map_err(|_| "review.network_error".into())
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
