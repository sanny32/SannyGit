//! GitHub PR conversation, review, and inline review-comment fetching with pagination.

use chrono::DateTime;
use serde::{de::DeserializeOwned, Deserialize};

use super::{non_empty, normalize_association, GhUser};
use crate::review::{ReviewComment, Target};

const MAX_PAGES: usize = 5;

pub(super) async fn fetch_github_comments(
    client: &reqwest::Client,
    target: &Target,
    number: u64,
    token: Option<&str>,
) -> Result<Vec<ReviewComment>, String> {
    let base = format!(
        "{}/repos/{}/{}",
        target.api_base_url(),
        target.owner,
        target.repo
    );
    let issue_url = format!("{base}/issues/{number}/comments?per_page=100");
    let reviews_url = format!("{base}/pulls/{number}/reviews?per_page=100");
    let diff_url = format!("{base}/pulls/{number}/comments?per_page=100");
    let events_url = format!("{base}/issues/{number}/events?per_page=100");

    let (issue_comments, reviews, diff_comments, events): (
        Vec<GhIssueComment>,
        Vec<GhReview>,
        Vec<GhPullComment>,
        Vec<GhIssueEvent>,
    ) = tokio::try_join!(
        fetch_paginated_github(client, issue_url, token),
        fetch_paginated_github(client, reviews_url, token),
        fetch_paginated_github(client, diff_url, token),
        fetch_paginated_github(client, events_url, token),
    )?;

    let mut merged = Vec::with_capacity(
        issue_comments.len() + reviews.len() + diff_comments.len() + events.len(),
    );

    for c in issue_comments {
        merged.push(from_issue_comment(c));
    }
    for r in reviews {
        if let Some(comment) = from_review(r) {
            merged.push(comment);
        }
    }
    for d in diff_comments {
        merged.push(from_pull_comment(d));
    }
    merged.extend(from_issue_events(events));

    sort_comments_chronologically(&mut merged);
    Ok(merged)
}

async fn fetch_paginated_github<T: DeserializeOwned>(
    client: &reqwest::Client,
    first_url: String,
    token: Option<&str>,
) -> Result<Vec<T>, String> {
    let mut all = Vec::new();
    let mut next_url = Some(first_url);
    for _ in 0..MAX_PAGES {
        let Some(url) = next_url.take() else {
            break;
        };
        let mut req = client
            .get(&url)
            .header("Accept", "application/vnd.github+json");
        if let Some(tok) = token {
            req = req.bearer_auth(tok);
        }
        let response = req.send().await.map_err(|_| "review.network_error")?;
        if !response.status().is_success() {
            let key = match response.status().as_u16() {
                401 => "review.auth_error",
                403 | 429 => "review.access_error",
                404 => "review.not_found",
                _ => "review.network_error",
            };
            return Err(key.into());
        }
        next_url = response
            .headers()
            .get(reqwest::header::LINK)
            .and_then(|v| v.to_str().ok())
            .and_then(parse_next_link);
        let page: Vec<T> = response.json().await.map_err(|_| "review.network_error")?;
        all.extend(page);
    }
    Ok(all)
}

pub(super) fn parse_next_link(header: &str) -> Option<String> {
    for part in header.split(',') {
        let mut segments = part.split(';');
        let url_part = segments.next()?.trim();
        let is_next = segments.any(|s| s.trim().eq_ignore_ascii_case("rel=\"next\""));
        if is_next {
            let url = url_part.strip_prefix('<')?.strip_suffix('>')?.trim();
            if !url.is_empty() {
                return Some(url.to_owned());
            }
        }
    }
    None
}

pub(super) fn sort_comments_chronologically(comments: &mut [ReviewComment]) {
    comments.sort_by(|a, b| {
        let pa = DateTime::parse_from_rfc3339(&a.created_at)
            .ok()
            .map(|dt| dt.timestamp_nanos_opt().unwrap_or(0));
        let pb = DateTime::parse_from_rfc3339(&b.created_at)
            .ok()
            .map(|dt| dt.timestamp_nanos_opt().unwrap_or(0));
        match (pa, pb) {
            (Some(ta), Some(tb)) => ta.cmp(&tb),
            _ => a.created_at.cmp(&b.created_at),
        }
    });
}

fn from_issue_comment(c: GhIssueComment) -> ReviewComment {
    let (author, author_avatar_url) = extract_user(c.user);
    ReviewComment {
        author,
        author_avatar_url,
        author_association: normalize_association(c.author_association),
        review_state: None,
        file_context: None,
        body: c.body.unwrap_or_default(),
        created_at: c.created_at,
    }
}

pub(super) fn from_review(r: GhReview) -> Option<ReviewComment> {
    let body = r.body.unwrap_or_default();
    let normalized_state = match r.state.trim().to_ascii_uppercase().as_str() {
        "APPROVED" => Some("APPROVED".to_owned()),
        "CHANGES_REQUESTED" => Some("CHANGES_REQUESTED".to_owned()),
        _ => None,
    };
    if body.trim().is_empty() && normalized_state.is_none() {
        return None;
    }
    let (author, author_avatar_url) = extract_user(r.user);
    Some(ReviewComment {
        author,
        author_avatar_url,
        author_association: normalize_association(r.author_association),
        review_state: normalized_state,
        file_context: None,
        body,
        created_at: r.submitted_at.unwrap_or_default(),
    })
}

pub(super) fn from_pull_comment(c: GhPullComment) -> ReviewComment {
    let (author, author_avatar_url) = extract_user(c.user);
    let file_context =
        c.path
            .filter(|p| !p.trim().is_empty())
            .map(|path| match c.line.or(c.original_line) {
                Some(line) => format!("{path}:{line}"),
                None => path,
            });
    ReviewComment {
        author,
        author_avatar_url,
        author_association: normalize_association(c.author_association),
        review_state: None,
        file_context,
        body: c.body.unwrap_or_default(),
        created_at: c.created_at,
    }
}

fn extract_user(user: Option<GhUser>) -> (String, Option<String>) {
    match user {
        Some(u) => (u.login, non_empty(u.avatar_url)),
        None => ("unknown".into(), None),
    }
}

#[derive(Deserialize)]
pub(super) struct GhIssueComment {
    pub(super) user: Option<GhUser>,
    #[serde(default)]
    pub(super) author_association: Option<String>,
    pub(super) body: Option<String>,
    pub(super) created_at: String,
}

#[derive(Deserialize)]
pub(super) struct GhReview {
    pub(super) user: Option<GhUser>,
    #[serde(default)]
    pub(super) author_association: Option<String>,
    pub(super) body: Option<String>,
    #[serde(default)]
    pub(super) state: String,
    #[serde(default)]
    pub(super) submitted_at: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct GhPullComment {
    pub(super) user: Option<GhUser>,
    #[serde(default)]
    pub(super) author_association: Option<String>,
    pub(super) body: Option<String>,
    pub(super) created_at: String,
    #[serde(default)]
    pub(super) path: Option<String>,
    #[serde(default)]
    pub(super) line: Option<u64>,
    #[serde(default)]
    pub(super) original_line: Option<u64>,
}

#[derive(Deserialize)]
pub(super) struct GhIssueEvent {
    pub(super) event: String,
    pub(super) actor: Option<GhUser>,
    #[serde(default)]
    pub(super) commit_id: Option<String>,
    pub(super) created_at: String,
}

pub(super) fn from_issue_events(events: Vec<GhIssueEvent>) -> Vec<ReviewComment> {
    let merged_timestamps: Vec<Option<i64>> = events
        .iter()
        .filter(|e| e.event.eq_ignore_ascii_case("merged"))
        .map(|e| {
            DateTime::parse_from_rfc3339(&e.created_at)
                .ok()
                .map(|dt| dt.timestamp())
        })
        .collect();

    let mut out = Vec::new();
    for e in events {
        let state = match e.event.as_str() {
            "merged" => "MERGED",
            "closed" => {
                // GitHub emits a `closed` event right alongside `merged`; skip the duplicate.
                let ts = DateTime::parse_from_rfc3339(&e.created_at)
                    .ok()
                    .map(|dt| dt.timestamp());
                let is_merge_close = e.commit_id.is_some()
                    && merged_timestamps.iter().any(|m| match (m, ts) {
                        (Some(mt), Some(ct)) => (mt - ct).abs() <= 2,
                        _ => false,
                    });
                if is_merge_close {
                    continue;
                }
                "CLOSED"
            }
            "reopened" => "REOPENED",
            "head_ref_force_pushed" => "FORCE_PUSHED",
            _ => continue,
        };
        let (author, author_avatar_url) = extract_user(e.actor);
        let short_sha = if state == "MERGED" {
            e.commit_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.chars().take(7).collect::<String>())
                .unwrap_or_default()
        } else {
            String::new()
        };
        out.push(ReviewComment {
            author,
            author_avatar_url,
            author_association: None,
            review_state: Some(state.to_owned()),
            file_context: None,
            body: short_sha,
            created_at: e.created_at,
        });
    }
    out
}
