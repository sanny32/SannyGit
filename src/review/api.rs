use std::time::Duration;

use reqwest::Url;
use serde::Deserialize;

use super::{
    fetch, url_encode_segment, MergeMethod, PrStateFilter, PullRequest, ReviewComment, Summary,
    Target,
};
use crate::clone_source::Provider;

mod github_comments;
mod providers;

pub(super) use providers::{sync_bitbucket, sync_gitea};

pub(super) fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("SannyGit")
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "review.network_error".into())
}

fn gitlab_project_id(target: &Target) -> String {
    url_encode_segment(&format!("{}/{}", target.owner, target.repo))
}

pub(super) async fn sync_gitlab(
    target: &Target,
    branch: &str,
    token: Option<&str>,
) -> Result<Summary, String> {
    let client = http_client()?;
    let project = gitlab_project_id(target);
    let base = format!("{}/projects/{project}", target.api_base_url());
    let build = |suffix: &str, query: &[(&str, &str)]| -> Result<_, String> {
        let url = Url::parse_with_params(&format!("{base}/{suffix}"), query)
            .map_err(|_| "review.network_error")?;
        let req = client.get(url);
        Ok(match token {
            Some(tok) => req.header("PRIVATE-TOKEN", tok),
            None => req,
        })
    };
    let mrs = build(
        "merge_requests",
        &[
            ("state", "opened"),
            ("source_branch", branch),
            ("per_page", "1"),
        ],
    )?;
    let pipes = build("pipelines", &[("ref", branch), ("per_page", "1")])?;
    let (mrs, pipes): (Vec<GitLabMrSummary>, Vec<GitLabPipeline>) =
        tokio::try_join!(fetch(mrs), fetch(pipes))?;
    let workflow = match pipes.first().map(|p| p.status.as_str()) {
        None => "review.ci_none",
        Some("success") => "review.ci_success",
        Some("failed") => "review.ci_failure",
        Some("canceled" | "cancelled") => "review.ci_cancelled",
        Some("running" | "pending" | "created" | "waiting_for_resource" | "preparing") => {
            "review.ci_pending"
        }
        Some(_) => "review.ci_completed",
    };
    Ok(Summary {
        has_pull: !mrs.is_empty(),
        workflow,
    })
}

pub(super) async fn list_pull_requests(
    target: &Target,
    filter: PrStateFilter,
    token: Option<&str>,
) -> Result<Vec<PullRequest>, String> {
    let client = http_client()?;
    match target.provider {
        Provider::GitHub | Provider::GitHubEnterprise => {
            let state = match filter {
                PrStateFilter::Open => "open",
                PrStateFilter::Closed => "closed",
                PrStateFilter::All => "all",
            };
            let url = Url::parse_with_params(
                &format!(
                    "{}/repos/{}/{}/pulls",
                    target.api_base_url(),
                    target.owner,
                    target.repo
                ),
                &[("state", state), ("per_page", "30")],
            )
            .map_err(|_| "review.network_error")?;
            let mut req = client
                .get(url)
                .header("Accept", "application/vnd.github+json");
            if let Some(tok) = token {
                req = req.bearer_auth(tok);
            }
            let items: Vec<GhPull> = fetch(req).await?;
            Ok(items.into_iter().map(PullRequest::from).collect())
        }
        Provider::GitLab | Provider::GitLabSelfHosted => {
            let state = match filter {
                PrStateFilter::Open => "opened",
                PrStateFilter::Closed => "closed",
                PrStateFilter::All => "all",
            };
            let project = gitlab_project_id(target);
            let url = Url::parse_with_params(
                &format!(
                    "{}/projects/{project}/merge_requests",
                    target.api_base_url()
                ),
                &[("state", state), ("per_page", "30")],
            )
            .map_err(|_| "review.network_error")?;
            let mut req = client.get(url);
            if let Some(tok) = token {
                req = req.header("PRIVATE-TOKEN", tok);
            }
            let items: Vec<GlMergeRequest> = fetch(req).await?;
            Ok(items.into_iter().map(PullRequest::from).collect())
        }
        Provider::Codeberg | Provider::Gitea => {
            providers::list_gitea_pulls(&client, target, filter, token).await
        }
        Provider::Bitbucket => {
            providers::list_bitbucket_pulls(&client, target, filter, token).await
        }
        _ => Err("review.api_browser_only".into()),
    }
}

pub(super) async fn fetch_comments(
    target: &Target,
    number: u64,
    token: Option<&str>,
) -> Result<Vec<ReviewComment>, String> {
    let client = http_client()?;
    match target.provider {
        Provider::GitHub | Provider::GitHubEnterprise => {
            github_comments::fetch_github_comments(&client, target, number, token).await
        }
        Provider::GitLab | Provider::GitLabSelfHosted => {
            let project = gitlab_project_id(target);
            let url = format!(
                "{}/projects/{project}/merge_requests/{number}/notes?per_page=100&sort=asc",
                target.api_base_url()
            );
            let mut req = client.get(url);
            if let Some(tok) = token {
                req = req.header("PRIVATE-TOKEN", tok);
            }
            let items: Vec<GlNote> = fetch(req).await?;
            Ok(items
                .into_iter()
                .filter(|n| !n.system)
                .map(|n| {
                    let (author, author_avatar_url) = match n.author {
                        Some(a) => (a.username, non_empty(a.avatar_url)),
                        None => ("unknown".into(), None),
                    };
                    ReviewComment {
                        author,
                        author_avatar_url,
                        author_association: None,
                        review_state: None,
                        file_context: None,
                        body: n.body,
                        created_at: n.created_at,
                    }
                })
                .collect())
        }
        Provider::Codeberg | Provider::Gitea => {
            providers::fetch_gitea_comments(&client, target, number, token).await
        }
        Provider::Bitbucket => {
            providers::fetch_bitbucket_comments(&client, target, number, token).await
        }
        _ => Err("review.api_browser_only".into()),
    }
}

pub(super) async fn post_comment(
    target: &Target,
    number: u64,
    body: &str,
    token: &str,
) -> Result<(), String> {
    let client = http_client()?;
    let response = match target.provider {
        Provider::GitHub | Provider::GitHubEnterprise => {
            let url = format!(
                "{}/repos/{}/{}/issues/{number}/comments",
                target.api_base_url(),
                target.owner,
                target.repo
            );
            client
                .post(url)
                .header("Accept", "application/vnd.github+json")
                .bearer_auth(token)
                .json(&serde_json::json!({ "body": body }))
                .send()
                .await
                .map_err(|_| "review.network_error")?
        }
        Provider::GitLab | Provider::GitLabSelfHosted => {
            let project = gitlab_project_id(target);
            let url = format!(
                "{}/projects/{project}/merge_requests/{number}/notes",
                target.api_base_url()
            );
            client
                .post(url)
                .header("PRIVATE-TOKEN", token)
                .json(&serde_json::json!({ "body": body }))
                .send()
                .await
                .map_err(|_| "review.network_error")?
        }
        Provider::Codeberg | Provider::Gitea => {
            return providers::post_gitea_comment(&client, target, number, body, token).await;
        }
        Provider::Bitbucket => {
            return providers::post_bitbucket_comment(&client, target, number, body, token).await;
        }
        _ => return Err("review.api_browser_only".into()),
    };
    check_status(response.status())
}

pub(super) async fn merge_pull_request(
    target: &Target,
    number: u64,
    method: MergeMethod,
    token: &str,
) -> Result<(), String> {
    let client = http_client()?;
    let response = match target.provider {
        Provider::GitHub | Provider::GitHubEnterprise => {
            let url = format!(
                "{}/repos/{}/{}/pulls/{number}/merge",
                target.api_base_url(),
                target.owner,
                target.repo
            );
            let merge_method = match method {
                MergeMethod::Merge => "merge",
                MergeMethod::Squash => "squash",
                MergeMethod::Rebase => "rebase",
            };
            client
                .put(url)
                .header("Accept", "application/vnd.github+json")
                .bearer_auth(token)
                .json(&serde_json::json!({ "merge_method": merge_method }))
                .send()
                .await
                .map_err(|_| "review.network_error")?
        }
        Provider::GitLab | Provider::GitLabSelfHosted => {
            let project = gitlab_project_id(target);
            let url = format!(
                "{}/projects/{project}/merge_requests/{number}/merge",
                target.api_base_url()
            );
            let squash = matches!(method, MergeMethod::Squash);
            client
                .put(url)
                .header("PRIVATE-TOKEN", token)
                .json(&serde_json::json!({ "squash": squash }))
                .send()
                .await
                .map_err(|_| "review.network_error")?
        }
        Provider::Codeberg | Provider::Gitea => {
            return providers::merge_gitea_pull(&client, target, number, method, token).await;
        }
        Provider::Bitbucket => {
            return providers::merge_bitbucket_pull(&client, target, number, method, token).await;
        }
        _ => return Err("review.api_browser_only".into()),
    };
    check_status(response.status())
}

pub(super) fn check_status(status: reqwest::StatusCode) -> Result<(), String> {
    if status.is_success() {
        return Ok(());
    }
    let key = match status.as_u16() {
        401 => "review.auth_error",
        403 | 429 => "review.access_error",
        404 => "review.not_found",
        405 | 409 | 422 => "review.merge_conflict",
        _ => "review.network_error",
    };
    Err(key.into())
}

#[derive(Deserialize)]
struct GitLabMrSummary {}

#[derive(Deserialize)]
struct GitLabPipeline {
    status: String,
}

pub(super) fn non_empty(value: Option<String>) -> Option<String> {
    value.and_then(|s| {
        let trimmed = s.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    })
}

pub(super) fn normalize_association(value: Option<String>) -> Option<String> {
    value.and_then(|raw| match raw.trim().to_ascii_uppercase().as_str() {
        "OWNER" | "MEMBER" | "COLLABORATOR" | "CONTRIBUTOR" => {
            Some(raw.trim().to_ascii_uppercase())
        }
        _ => None,
    })
}

#[derive(Deserialize)]
pub(super) struct GhUser {
    pub(super) login: String,
    #[serde(default)]
    pub(super) avatar_url: Option<String>,
}

#[derive(Deserialize)]
struct GhRef {
    #[serde(rename = "ref")]
    ref_name: String,
}

#[derive(Deserialize)]
struct GhPull {
    number: u64,
    title: String,
    state: String,
    #[serde(default)]
    merged_at: Option<String>,
    user: Option<GhUser>,
    #[serde(default)]
    author_association: Option<String>,
    head: GhRef,
    base: GhRef,
    #[serde(default)]
    draft: bool,
    body: Option<String>,
    html_url: String,
    updated_at: String,
}

impl From<GhPull> for PullRequest {
    fn from(pr: GhPull) -> Self {
        let state = if pr.merged_at.is_some() {
            "merged".into()
        } else {
            pr.state
        };
        let (author, author_avatar_url) = match pr.user {
            Some(u) => (u.login, non_empty(u.avatar_url)),
            None => ("unknown".into(), None),
        };
        Self {
            number: pr.number,
            title: pr.title,
            state,
            author,
            author_avatar_url,
            author_association: normalize_association(pr.author_association),
            head_branch: pr.head.ref_name,
            base_branch: pr.base.ref_name,
            draft: pr.draft,
            body: pr.body.unwrap_or_default(),
            html_url: pr.html_url,
            updated_at: pr.updated_at,
        }
    }
}

#[derive(Deserialize)]
struct GlAuthor {
    username: String,
    #[serde(default)]
    avatar_url: Option<String>,
}

#[derive(Deserialize)]
struct GlMergeRequest {
    iid: u64,
    title: String,
    state: String,
    author: Option<GlAuthor>,
    source_branch: String,
    target_branch: String,
    #[serde(default)]
    draft: bool,
    description: Option<String>,
    web_url: String,
    updated_at: String,
}

impl From<GlMergeRequest> for PullRequest {
    fn from(mr: GlMergeRequest) -> Self {
        let (author, author_avatar_url) = match mr.author {
            Some(a) => (a.username, non_empty(a.avatar_url)),
            None => ("unknown".into(), None),
        };
        Self {
            number: mr.iid,
            title: mr.title,
            state: mr.state,
            author,
            author_avatar_url,
            author_association: None,
            head_branch: mr.source_branch,
            base_branch: mr.target_branch,
            draft: mr.draft,
            body: mr.description.unwrap_or_default(),
            html_url: mr.web_url,
            updated_at: mr.updated_at,
        }
    }
}

#[derive(Deserialize)]
struct GlNote {
    author: Option<GlAuthor>,
    body: String,
    created_at: String,
    #[serde(default)]
    system: bool,
}

#[cfg(test)]
mod tests;
