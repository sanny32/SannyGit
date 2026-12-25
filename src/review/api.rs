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
    finish_write(target, response, false).await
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
    finish_write(target, response, true).await
}

async fn finish_write(
    target: &Target,
    response: reqwest::Response,
    merge: bool,
) -> Result<(), String> {
    if !matches!(
        target.provider,
        Provider::GitHub | Provider::GitHubEnterprise
    ) {
        return check_status(response.status());
    }
    if response.status().is_success() {
        return Ok(());
    }
    Err(explain_github_failure(response, merge).await)
}

/// True for github.com and for GitHub Enterprise responses, which carry these headers
/// even when the host is a company domain. Other forges do not.
pub(super) fn response_is_github(response: &reqwest::Response) -> bool {
    response.url().host_str().is_some_and(github_api_host)
        || response.headers().contains_key("x-github-request-id")
        || response.headers().contains_key("x-github-media-type")
        || response
            .headers()
            .contains_key("x-accepted-github-permissions")
        || response.headers().contains_key("x-accepted-oauth-scopes")
}

fn github_api_host(host: &str) -> bool {
    let host = host.trim_end_matches('.');
    if host.eq_ignore_ascii_case("github.com")
        || host.eq_ignore_ascii_case("api.github.com")
        || host.eq_ignore_ascii_case("uploads.github.com")
    {
        return true;
    }
    [".github.com", ".ghe.com"].into_iter().any(|suffix| {
        let Some(split) = host.len().checked_sub(suffix.len()) else {
            return false;
        };
        split > 0 && host.is_char_boundary(split) && host[split..].eq_ignore_ascii_case(suffix)
    })
}

/// GitHub sends the missing fine-grained permission in `x-accepted-github-permissions`
/// and the missing classic scope in `x-accepted-oauth-scopes`.
async fn explain_github_failure(response: reqwest::Response, merge: bool) -> String {
    let status = response.status().as_u16();
    let permissions = header_value(&response, "x-accepted-github-permissions");
    let accepted_scopes = header_value(&response, "x-accepted-oauth-scopes");
    let granted_scopes = header_value(&response, "x-oauth-scopes");
    let message = github_error_message(response).await;
    github_failure_text(
        status,
        permissions.as_deref(),
        accepted_scopes.as_deref(),
        granted_scopes.as_deref(),
        message.as_deref(),
        merge,
    )
}

/// Read failures share the permission and rate-limit text. A status that only means
/// "this merge is blocked" stays a network error, because nothing was being merged.
pub(crate) async fn explain_github_read_failure(response: reqwest::Response) -> String {
    let text = explain_github_failure(response, false).await;
    if text == "review.merge_conflict" {
        "review.network_error".into()
    } else {
        text
    }
}

pub(super) fn github_failure_text(
    status: u16,
    permissions: Option<&str>,
    accepted_scopes: Option<&str>,
    granted_scopes: Option<&str>,
    message: Option<&str>,
    merge: bool,
) -> String {
    use crate::i18n::tr_args;

    if status == 401 {
        return "review.auth_error".into();
    }
    if status == 404 {
        return "review.not_found".into();
    }
    if status == 429 {
        return "review.rate_limited".into();
    }
    if let Some(header) = permissions.filter(|value| !value.trim().is_empty()) {
        let specs = permission_specs(header);
        let label = specs
            .iter()
            .map(|spec| permission_label(spec))
            .collect::<Vec<_>>()
            .join(", ");
        if merge && specs.contains(&"contents=write") {
            return tr_args(
                "review.token_needs_contents_write",
                &[("permission", &label)],
            );
        }
        return tr_args("review.token_missing_permission", &[("permission", &label)]);
    }
    if let Some(scope) = missing_classic_scope(accepted_scopes, granted_scopes) {
        return tr_args("review.token_missing_scope", &[("scope", &scope)]);
    }
    if matches!(status, 403 | 405 | 409 | 422) {
        if let Some(reason) = message.and_then(useful_github_message) {
            return tr_args("review.server_reason", &[("reason", &reason)]);
        }
    }
    match status {
        403 => "review.access_error".into(),
        405 | 409 | 422 => "review.merge_conflict".into(),
        _ => "review.network_error".into(),
    }
}

fn header_value(response: &reqwest::Response, name: &str) -> Option<String> {
    response
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn permission_specs(header: &str) -> Vec<&str> {
    header
        .split([',', ';'])
        .map(str::trim)
        .filter(|spec| !spec.is_empty())
        .collect()
}

fn permission_label(spec: &str) -> String {
    let key = match spec {
        "contents=write" => "review.perm_contents_write",
        "contents=read" => "review.perm_contents_read",
        "pull_requests=write" => "review.perm_pull_requests_write",
        "pull_requests=read" => "review.perm_pull_requests_read",
        "metadata=read" => "review.perm_metadata_read",
        "actions=write" => "review.perm_actions_write",
        "actions=read" => "review.perm_actions_read",
        _ => return spec.to_owned(),
    };
    crate::i18n::tr_key(key)
}

/// Classic tokens list granted scopes. An empty grant is a fine-grained token, which
/// does not use this header, so it must not be reported as a missing `repo` scope.
fn missing_classic_scope(accepted: Option<&str>, granted: Option<&str>) -> Option<String> {
    let granted = granted?;
    let accepted = accepted?;
    let granted: Vec<&str> = permission_specs(granted);
    if granted.is_empty() {
        return None;
    }
    let missing: Vec<&str> = permission_specs(accepted)
        .into_iter()
        .filter(|scope| !granted.contains(scope))
        .collect();
    if missing.is_empty() {
        None
    } else {
        Some(missing.join(", "))
    }
}

fn useful_github_message(message: &str) -> Option<String> {
    let collapsed = message.split_whitespace().collect::<Vec<_>>().join(" ");
    let reason = collapsed.trim();
    if reason.is_empty()
        || reason.eq_ignore_ascii_case("Resource not accessible by personal access token")
        || reason.contains("ghp_")
        || reason.contains("github_pat_")
    {
        return None;
    }
    let mut text: String = reason.chars().take(300).collect();
    if reason.chars().count() > 300 {
        text.push('…');
    }
    Some(text)
}

async fn github_error_message(mut response: reqwest::Response) -> Option<String> {
    const MAX: usize = 8 * 1024;
    let mut bytes = Vec::new();
    loop {
        let chunk = match response.chunk().await {
            Ok(Some(chunk)) => chunk,
            _ => break,
        };
        let room = MAX.saturating_sub(bytes.len());
        if room == 0 {
            break;
        }
        let take = chunk.len().min(room);
        bytes.extend_from_slice(&chunk[..take]);
        if take < chunk.len() {
            break;
        }
    }
    let text = String::from_utf8_lossy(&bytes);
    serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|value| value.get("message")?.as_str().map(str::to_owned))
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
