use std::{path::Path, time::Duration};

use reqwest::Url;
use serde::Deserialize;

use crate::{clone_source::Provider, git::GitContext, repository};

mod credential;

pub(crate) use credential::{load_token, update_token};

pub(crate) const UNSUPPORTED: &str = "review.unsupported";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    owner: String,
    repo: String,
}

impl Target {
    pub(crate) fn discover(git: &GitContext, root: &Path) -> Result<Self, String> {
        let (_, remote) = repository::hosting_remote(git, root)?.ok_or(UNSUPPORTED)?;
        Self::from_remote(&remote).ok_or_else(|| UNSUPPORTED.into())
    }

    fn from_remote(remote: &str) -> Option<Self> {
        if Provider::from_remote_url(remote)? != Provider::GitHub {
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
        let (owner, repo) = path.trim_end_matches('/').split_once('/')?;
        let repo = repo.strip_suffix(".git").unwrap_or(repo);
        let valid = |component: &str| {
            !matches!(component, "" | "." | "..")
                && component
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        };
        (valid(owner) && valid(repo)).then(|| Self {
            owner: owner.into(),
            repo: repo.into(),
        })
    }

    pub(crate) fn web_url(&self) -> String {
        format!("https://github.com/{}/{}", self.owner, self.repo)
    }

    fn compare_url(&self, branch: &str) -> String {
        // Encode the whole branch as one path segment, including slashes and
        // characters that would otherwise introduce a query or fragment.
        let encoded: String = url_encode_segment(branch);
        format!("{}/compare/{encoded}?expand=1", self.web_url())
    }

    pub(crate) fn open_pull_request(&self, branch: &str) -> Result<(), String> {
        webbrowser::open(&self.compare_url(branch)).map_err(|_| "review.browser_error".into())
    }

    pub(crate) fn sync(&self, branch: &str) -> Result<Summary, String> {
        let token = load_token(self)?;
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "review.network_error")?
            .block_on(self.fetch_summary(branch, token.as_deref()))
    }

    async fn fetch_summary(&self, branch: &str, token: Option<&str>) -> Result<Summary, String> {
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

fn url_encode_segment(value: &str) -> String {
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

async fn fetch<T: serde::de::DeserializeOwned>(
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
