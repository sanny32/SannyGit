use super::*;
use reqwest::StatusCode;

#[test]
fn review_api_status_codes_project_id_and_payload_conversions() {
    assert!(check_status(StatusCode::OK).is_ok());
    assert!(check_status(StatusCode::CREATED).is_ok());
    assert_eq!(
        check_status(StatusCode::UNAUTHORIZED),
        Err("review.auth_error".into())
    );
    assert_eq!(
        check_status(StatusCode::FORBIDDEN),
        Err("review.access_error".into())
    );
    assert_eq!(
        check_status(StatusCode::TOO_MANY_REQUESTS),
        Err("review.access_error".into())
    );
    assert_eq!(
        check_status(StatusCode::NOT_FOUND),
        Err("review.not_found".into())
    );
    for code in [
        StatusCode::METHOD_NOT_ALLOWED,
        StatusCode::CONFLICT,
        StatusCode::UNPROCESSABLE_ENTITY,
    ] {
        assert_eq!(check_status(code), Err("review.merge_conflict".into()));
    }
    assert_eq!(
        check_status(StatusCode::INTERNAL_SERVER_ERROR),
        Err("review.network_error".into())
    );

    let gl_target = Target {
        provider: Provider::GitLab,
        owner: "my-group/sub".into(),
        repo: "my-repo".into(),
        base_url: None,
        server_id: None,
        username: None,
    };
    assert_eq!(gitlab_project_id(&gl_target), "my-group%2Fsub%2Fmy-repo");
    assert!(http_client().is_ok());

    let gh_pull: GhPull = serde_json::from_str(
        r#"{
            "number": 42,
            "title": "Add tests",
            "state": "open",
            "user": {"login": "alice"},
            "head": {"ref": "feat/tests"},
            "base": {"ref": "main"},
            "draft": true,
            "body": "Details",
            "html_url": "https://github.com/org/repo/pull/42",
            "updated_at": "2026-12-16T00:00:00Z"
        }"#,
    )
    .unwrap();
    let pr = PullRequest::from(gh_pull);
    assert_eq!(pr.number, 42);
    assert_eq!(pr.author, "alice");
    assert!(pr.draft);
    assert_eq!(pr.head_branch, "feat/tests");

    let gl_mr: GlMergeRequest = serde_json::from_str(
        r#"{
            "iid": 7,
            "title": "GitLab MR",
            "state": "opened",
            "author": null,
            "source_branch": "fix/bug",
            "target_branch": "main",
            "description": null,
            "web_url": "https://gitlab.com/org/repo/-/merge_requests/7",
            "updated_at": "2026-12-16T00:00:00Z"
        }"#,
    )
    .unwrap();
    let mr = PullRequest::from(gl_mr);
    assert_eq!(mr.number, 7);
    assert_eq!(mr.author, "unknown");
    assert_eq!(mr.body, "");

    let gh_comment: GhComment =
        serde_json::from_str(r#"{"user":null,"body":"hi","created_at":"2026-12-16"}"#).unwrap();
    assert!(gh_comment.user.is_none());
    assert_eq!(gh_comment.body.as_deref(), Some("hi"));

    let gl_note: GlNote = serde_json::from_str(
        r#"{"author":{"username":"bob"},"body":"note","created_at":"2026-12-16","system":true}"#,
    )
    .unwrap();
    assert!(gl_note.system);
    assert_eq!(gl_note.author.unwrap().username, "bob");

    let _summary: GitLabMrSummary = serde_json::from_str("{}").unwrap();
    let pipe: GitLabPipeline = serde_json::from_str(r#"{"status":"success"}"#).unwrap();
    assert_eq!(pipe.status, "success");

    let gitea_pull: providers::GiteaPull = serde_json::from_str(
        r#"{
            "number": 12,
            "title": "Codeberg PR",
            "state": "closed",
            "merged": true,
            "user": {"login": "carol"},
            "head": {"ref": "feat/cb"},
            "base": {"ref": "main"},
            "draft": false,
            "body": "Body",
            "html_url": "https://codeberg.org/org/repo/pulls/12",
            "updated_at": "2026-12-20T00:00:00Z"
        }"#,
    )
    .unwrap();
    let pr = PullRequest::from(gitea_pull);
    assert_eq!(pr.number, 12);
    assert_eq!(pr.state, "merged");
    assert_eq!(pr.author, "carol");

    let bb_pull: providers::BbPull = serde_json::from_str(
        r#"{
            "id": 9,
            "title": "Bitbucket PR",
            "state": "OPEN",
            "author": {"nickname": "dave", "display_name": "Dave"},
            "source": {"branch": {"name": "feat/bb"}},
            "destination": {"branch": {"name": "main"}},
            "draft": false,
            "description": "BB desc",
            "links": {"html": {"href": "https://bitbucket.org/org/repo/pull-requests/9"}},
            "updated_on": "2026-12-20T00:00:00Z"
        }"#,
    )
    .unwrap();
    let pr = PullRequest::from(bb_pull);
    assert_eq!(pr.number, 9);
    assert_eq!(pr.state, "open");
    assert_eq!(pr.author, "dave");
    assert_eq!(pr.head_branch, "feat/bb");
    assert_eq!(
        pr.html_url,
        "https://bitbucket.org/org/repo/pull-requests/9"
    );
}
