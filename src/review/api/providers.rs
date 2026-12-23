//! Codeberg / Forgejo / Gitea and Bitbucket Cloud REST API adapters.

use reqwest::Url;
use serde::Deserialize;

use super::{check_status, http_client, non_empty};
use crate::review::{
    fetch, url_encode_segment, MergeMethod, PrStateFilter, PullRequest, ReviewComment, Summary,
    Target,
};

fn with_gitea_auth(req: reqwest::RequestBuilder, token: Option<&str>) -> reqwest::RequestBuilder {
    match token {
        Some(tok) => req.header("Authorization", format!("token {tok}")),
        None => req,
    }
}

fn with_bitbucket_auth(
    req: reqwest::RequestBuilder,
    target: &Target,
    token: Option<&str>,
) -> reqwest::RequestBuilder {
    match token {
        Some(tok) => match target.username.as_deref() {
            Some(user) if !user.is_empty() => req.basic_auth(user, Some(tok)),
            _ => req.bearer_auth(tok),
        },
        None => req,
    }
}

pub(in crate::review) async fn sync_gitea(
    target: &Target,
    branch: &str,
    token: Option<&str>,
) -> Result<Summary, String> {
    let client = http_client()?;
    let base = format!(
        "{}/repos/{}/{}",
        target.api_base_url(),
        target.owner,
        target.repo
    );
    let pulls_url = Url::parse_with_params(
        &format!("{base}/pulls"),
        &[("state", "open"), ("limit", "50")],
    )
    .map_err(|_| "review.network_error")?;
    let status_url = format!("{base}/commits/{}/status", url_encode_segment(branch));
    let pulls_req = with_gitea_auth(client.get(pulls_url), token);
    let status_req = with_gitea_auth(client.get(status_url), token);
    let (pulls, status): (
        Result<Vec<GiteaPull>, String>,
        Result<GiteaCombinedStatus, String>,
    ) = tokio::join!(fetch(pulls_req), fetch(status_req));
    let pulls = pulls?;
    let has_pull = pulls.iter().any(|pr| pr.head.ref_name == branch);
    let workflow = match status.ok().map(|s| s.state) {
        None => "review.ci_none",
        Some(ref s) if s.is_empty() => "review.ci_none",
        Some(ref s) if s == "success" => "review.ci_success",
        Some(ref s) if matches!(s.as_str(), "failure" | "error") => "review.ci_failure",
        Some(ref s) if s == "pending" => "review.ci_pending",
        Some(_) => "review.ci_completed",
    };
    Ok(Summary { has_pull, workflow })
}

pub(super) async fn list_gitea_pulls(
    client: &reqwest::Client,
    target: &Target,
    filter: PrStateFilter,
    token: Option<&str>,
) -> Result<Vec<PullRequest>, String> {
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
        &[("state", state), ("limit", "30")],
    )
    .map_err(|_| "review.network_error")?;
    let req = with_gitea_auth(client.get(url), token);
    let items: Vec<GiteaPull> = fetch(req).await?;
    Ok(items.into_iter().map(PullRequest::from).collect())
}

pub(super) async fn fetch_gitea_comments(
    client: &reqwest::Client,
    target: &Target,
    number: u64,
    token: Option<&str>,
) -> Result<Vec<ReviewComment>, String> {
    let url = format!(
        "{}/repos/{}/{}/issues/{number}/comments?limit=50",
        target.api_base_url(),
        target.owner,
        target.repo
    );
    let req = with_gitea_auth(client.get(url), token);
    let items: Vec<GiteaComment> = fetch(req).await?;
    Ok(items
        .into_iter()
        .map(|c| {
            let (author, author_avatar_url) = match c.user {
                Some(u) => (u.login, non_empty(u.avatar_url)),
                None => ("unknown".into(), None),
            };
            ReviewComment {
                author,
                author_avatar_url,
                author_association: None,
                review_state: None,
                file_context: None,
                body: c.body.unwrap_or_default(),
                created_at: c.created_at,
            }
        })
        .collect())
}

pub(super) async fn post_gitea_comment(
    client: &reqwest::Client,
    target: &Target,
    number: u64,
    body: &str,
    token: &str,
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/issues/{number}/comments",
        target.api_base_url(),
        target.owner,
        target.repo
    );
    let response = with_gitea_auth(client.post(url), Some(token))
        .json(&serde_json::json!({ "body": body }))
        .send()
        .await
        .map_err(|_| "review.network_error")?;
    check_status(response.status())
}

pub(super) async fn merge_gitea_pull(
    client: &reqwest::Client,
    target: &Target,
    number: u64,
    method: MergeMethod,
    token: &str,
) -> Result<(), String> {
    let url = format!(
        "{}/repos/{}/{}/pulls/{number}/merge",
        target.api_base_url(),
        target.owner,
        target.repo
    );
    let do_method = match method {
        MergeMethod::Merge => "merge",
        MergeMethod::Squash => "squash",
        MergeMethod::Rebase => "rebase",
    };
    let response = with_gitea_auth(client.post(url), Some(token))
        .json(&serde_json::json!({ "Do": do_method }))
        .send()
        .await
        .map_err(|_| "review.network_error")?;
    check_status(response.status())
}

pub(in crate::review) async fn sync_bitbucket(
    target: &Target,
    branch: &str,
    token: Option<&str>,
) -> Result<Summary, String> {
    let client = http_client()?;
    let base = format!(
        "{}/repositories/{}/{}",
        target.api_base_url(),
        target.owner,
        target.repo
    );
    let escaped = branch.replace('\\', "\\\\").replace('"', "\\\"");
    let query = format!("source.branch.name=\"{escaped}\"");
    let pulls_url = Url::parse_with_params(
        &format!("{base}/pullrequests"),
        &[("state", "OPEN"), ("q", &query), ("pagelen", "1")],
    )
    .map_err(|_| "review.network_error")?;
    let pulls_req = with_bitbucket_auth(client.get(pulls_url), target, token);
    let pulls: BbPage<BbPull> = fetch(pulls_req).await?;
    Ok(Summary {
        has_pull: !pulls.values.is_empty(),
        workflow: "review.ci_none",
    })
}

pub(super) async fn list_bitbucket_pulls(
    client: &reqwest::Client,
    target: &Target,
    filter: PrStateFilter,
    token: Option<&str>,
) -> Result<Vec<PullRequest>, String> {
    let mut url = Url::parse(&format!(
        "{}/repositories/{}/{}/pullrequests",
        target.api_base_url(),
        target.owner,
        target.repo
    ))
    .map_err(|_| "review.network_error")?;
    {
        let mut pairs = url.query_pairs_mut();
        match filter {
            PrStateFilter::Open => {
                pairs.append_pair("state", "OPEN");
            }
            PrStateFilter::Closed => {
                pairs.append_pair("state", "MERGED");
                pairs.append_pair("state", "DECLINED");
            }
            PrStateFilter::All => {
                pairs.append_pair("state", "OPEN");
                pairs.append_pair("state", "MERGED");
                pairs.append_pair("state", "DECLINED");
            }
        }
        pairs.append_pair("pagelen", "30");
    }
    let req = with_bitbucket_auth(client.get(url), target, token);
    let page: BbPage<BbPull> = fetch(req).await?;
    Ok(page.values.into_iter().map(PullRequest::from).collect())
}

pub(super) async fn fetch_bitbucket_comments(
    client: &reqwest::Client,
    target: &Target,
    number: u64,
    token: Option<&str>,
) -> Result<Vec<ReviewComment>, String> {
    let url = format!(
        "{}/repositories/{}/{}/pullrequests/{number}/comments?pagelen=50",
        target.api_base_url(),
        target.owner,
        target.repo
    );
    let req = with_bitbucket_auth(client.get(url), target, token);
    let page: BbPage<BbComment> = fetch(req).await?;
    Ok(page
        .values
        .into_iter()
        .filter(|c| !c.deleted)
        .map(|c| {
            let (author, author_avatar_url) = bb_user_info(c.user);
            ReviewComment {
                author,
                author_avatar_url,
                author_association: None,
                review_state: None,
                file_context: None,
                body: c.content.map_or_else(String::new, |content| content.raw),
                created_at: c.created_on,
            }
        })
        .collect())
}

pub(super) async fn post_bitbucket_comment(
    client: &reqwest::Client,
    target: &Target,
    number: u64,
    body: &str,
    token: &str,
) -> Result<(), String> {
    let url = format!(
        "{}/repositories/{}/{}/pullrequests/{number}/comments",
        target.api_base_url(),
        target.owner,
        target.repo
    );
    let response = with_bitbucket_auth(client.post(url), target, Some(token))
        .json(&serde_json::json!({ "content": { "raw": body } }))
        .send()
        .await
        .map_err(|_| "review.network_error")?;
    check_status(response.status())
}

pub(super) async fn merge_bitbucket_pull(
    client: &reqwest::Client,
    target: &Target,
    number: u64,
    method: MergeMethod,
    token: &str,
) -> Result<(), String> {
    let url = format!(
        "{}/repositories/{}/{}/pullrequests/{number}/merge",
        target.api_base_url(),
        target.owner,
        target.repo
    );
    let merge_strategy = match method {
        MergeMethod::Merge => "merge_commit",
        MergeMethod::Squash => "squash",
        MergeMethod::Rebase => "fast_forward",
    };
    let response = with_bitbucket_auth(client.post(url), target, Some(token))
        .json(&serde_json::json!({ "merge_strategy": merge_strategy }))
        .send()
        .await
        .map_err(|_| "review.network_error")?;
    check_status(response.status())
}

#[derive(Deserialize)]
pub(super) struct GiteaUser {
    pub(super) login: String,
    #[serde(default)]
    pub(super) avatar_url: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct GiteaRef {
    #[serde(rename = "ref")]
    pub(super) ref_name: String,
}

#[derive(Deserialize)]
pub(super) struct GiteaPull {
    pub(super) number: u64,
    pub(super) title: String,
    pub(super) state: String,
    #[serde(default)]
    pub(super) merged: bool,
    pub(super) user: Option<GiteaUser>,
    pub(super) head: GiteaRef,
    pub(super) base: GiteaRef,
    #[serde(default)]
    pub(super) draft: bool,
    pub(super) body: Option<String>,
    pub(super) html_url: String,
    pub(super) updated_at: String,
}

impl From<GiteaPull> for PullRequest {
    fn from(pr: GiteaPull) -> Self {
        let state = if pr.merged { "merged".into() } else { pr.state };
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
            author_association: None,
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
pub(super) struct GiteaComment {
    pub(super) user: Option<GiteaUser>,
    pub(super) body: Option<String>,
    pub(super) created_at: String,
}

#[derive(Deserialize)]
struct GiteaCombinedStatus {
    #[serde(default)]
    state: String,
}

#[derive(Deserialize)]
pub(super) struct BbPage<T> {
    pub(super) values: Vec<T>,
}

#[derive(Deserialize)]
pub(super) struct BbUserLinks {
    pub(super) avatar: Option<BbLink>,
}

#[derive(Deserialize)]
pub(super) struct BbUser {
    pub(super) nickname: Option<String>,
    pub(super) display_name: Option<String>,
    #[serde(default)]
    pub(super) links: Option<BbUserLinks>,
}

fn bb_user_info(user: Option<BbUser>) -> (String, Option<String>) {
    match user {
        Some(u) => {
            let name = u
                .nickname
                .or(u.display_name)
                .unwrap_or_else(|| "unknown".into());
            let avatar = non_empty(u.links.and_then(|l| l.avatar).map(|a| a.href));
            (name, avatar)
        }
        None => ("unknown".into(), None),
    }
}

#[derive(Deserialize)]
pub(super) struct BbBranch {
    pub(super) name: String,
}

#[derive(Deserialize)]
pub(super) struct BbEndpoint {
    pub(super) branch: BbBranch,
}

#[derive(Deserialize)]
pub(super) struct BbLink {
    pub(super) href: String,
}

#[derive(Deserialize)]
pub(super) struct BbLinks {
    pub(super) html: Option<BbLink>,
}

#[derive(Deserialize)]
pub(super) struct BbPull {
    pub(super) id: u64,
    pub(super) title: String,
    pub(super) state: String,
    pub(super) author: Option<BbUser>,
    pub(super) source: BbEndpoint,
    pub(super) destination: BbEndpoint,
    #[serde(default)]
    pub(super) draft: bool,
    pub(super) description: Option<String>,
    pub(super) links: Option<BbLinks>,
    pub(super) updated_on: String,
}

impl From<BbPull> for PullRequest {
    fn from(pr: BbPull) -> Self {
        let state = match pr.state.as_str() {
            "OPEN" => "open",
            "MERGED" => "merged",
            "DECLINED" | "SUPERSEDED" => "closed",
            other => other,
        }
        .to_ascii_lowercase();
        let (author, author_avatar_url) = bb_user_info(pr.author);
        Self {
            number: pr.id,
            title: pr.title,
            state,
            author,
            author_avatar_url,
            author_association: None,
            head_branch: pr.source.branch.name,
            base_branch: pr.destination.branch.name,
            draft: pr.draft,
            body: pr.description.unwrap_or_default(),
            html_url: pr
                .links
                .and_then(|l| l.html)
                .map_or_else(String::new, |html| html.href),
            updated_at: pr.updated_on,
        }
    }
}

#[derive(Deserialize)]
pub(super) struct BbContent {
    #[serde(default)]
    pub(super) raw: String,
}

#[derive(Deserialize)]
pub(super) struct BbComment {
    pub(super) user: Option<BbUser>,
    pub(super) content: Option<BbContent>,
    pub(super) created_on: String,
    #[serde(default)]
    pub(super) deleted: bool,
}
