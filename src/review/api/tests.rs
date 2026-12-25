use super::*;
use reqwest::StatusCode;

#[test]
fn github_failure_names_the_missing_token_permission() {
    crate::i18n::activate_english();
    let merge = github_failure_text(
        403,
        Some("contents=write"),
        None,
        None,
        Some("Resource not accessible by personal access token"),
        true,
    );
    assert_eq!(
        merge,
        "Merging writes a commit on the base branch. This token needs Contents: Read and write."
    );
    let comment = github_failure_text(
        403,
        Some("pull_requests=write, metadata=read"),
        None,
        None,
        None,
        false,
    );
    assert_eq!(
        comment,
        "The token cannot do this. GitHub requires Pull requests: Read and write, Metadata: Read."
    );
    assert_eq!(
        github_failure_text(403, None, None, None, None, true),
        "review.access_error"
    );
    assert_eq!(
        github_failure_text(429, Some("contents=write"), None, None, None, true),
        "review.rate_limited"
    );
    assert_eq!(
        github_failure_text(403, None, Some("repo"), Some("public_repo"), None, true),
        "The token cannot do this. GitHub requires the repo scope."
    );
    // An empty classic-scope grant is a fine-grained token, not a missing `repo` scope.
    assert_eq!(
        github_failure_text(403, None, Some("repo"), Some(""), None, true),
        "review.access_error"
    );
    assert_eq!(
        github_failure_text(
            405,
            None,
            None,
            None,
            Some("Repository rule violations found\n\nCodeQL code scanning is required."),
            true,
        ),
        "GitHub refused the request: Repository rule violations found CodeQL code scanning is required."
    );
}

#[test]
fn github_api_host_matches_github_and_enterprise_cloud_only() {
    assert!(super::github_api_host("api.github.com"));
    assert!(super::github_api_host("GitHub.com"));
    assert!(super::github_api_host("uploads.github.com"));
    assert!(super::github_api_host("acme.ghe.com"));
    assert!(!super::github_api_host("gitlab.com"));
    assert!(!super::github_api_host("github.com.evil.test"));
    assert!(!super::github_api_host("notgithub.com"));
    assert!(!super::github_api_host("git.company.example"));
    assert!(!super::github_api_host("ghe.com"));
}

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

    let gh_comment: github_comments::GhIssueComment =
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

#[test]
fn review_api_extracts_avatars_and_author_associations() {
    let gh_pull: GhPull = serde_json::from_str(
        r#"{
            "number": 97,
            "title": "Avatars",
            "state": "open",
            "user": {"login": "raspopov", "avatar_url": "https://avatars.githubusercontent.com/u/1?v=4"},
            "author_association": "CONTRIBUTOR",
            "head": {"ref": "feat"},
            "base": {"ref": "dev"},
            "body": "Body",
            "html_url": "https://github.com/org/repo/pull/97",
            "updated_at": "2026-03-19T18:06:00Z"
        }"#,
    )
    .unwrap();
    let pr = PullRequest::from(gh_pull);
    assert_eq!(
        pr.author_avatar_url.as_deref(),
        Some("https://avatars.githubusercontent.com/u/1?v=4")
    );
    assert_eq!(pr.author_association.as_deref(), Some("CONTRIBUTOR"));

    assert_eq!(normalize_association(Some("NONE".into())), None);
    assert_eq!(
        normalize_association(Some("owner".into())),
        Some("OWNER".into())
    );

    let bb_pull: providers::BbPull = serde_json::from_str(
        r#"{
            "id": 10,
            "title": "BB avatar",
            "state": "OPEN",
            "author": {
                "nickname": "dave",
                "links": {"avatar": {"href": "https://avatar.bitbucket.org/dave.png"}}
            },
            "source": {"branch": {"name": "a"}},
            "destination": {"branch": {"name": "b"}},
            "updated_on": "2026-03-19T18:06:00Z"
        }"#,
    )
    .unwrap();
    let pr = PullRequest::from(bb_pull);
    assert_eq!(
        pr.author_avatar_url.as_deref(),
        Some("https://avatar.bitbucket.org/dave.png")
    );

    // GitHub PR reviews (Changes Requested / Approved / empty COMMENTED wrapper)
    let review: github_comments::GhReview = serde_json::from_str(
        r#"{
            "user": {"login": "sanny32", "avatar_url": "https://avatars.githubusercontent.com/u/2"},
            "author_association": "OWNER",
            "body": "Please fix mergeProjects.",
            "state": "CHANGES_REQUESTED",
            "submitted_at": "2026-07-07T10:00:00Z"
        }"#,
    )
    .unwrap();
    let review_comment = github_comments::from_review(review).expect("changes requested review");
    assert_eq!(review_comment.author, "sanny32");
    assert_eq!(
        review_comment.review_state.as_deref(),
        Some("CHANGES_REQUESTED")
    );
    assert_eq!(review_comment.body, "Please fix mergeProjects.");

    let empty_commented: github_comments::GhReview = serde_json::from_str(
        r#"{"user":{"login":"sanny32"},"body":"","state":"COMMENTED","submitted_at":"2026-07-07T10:00:00Z"}"#,
    )
    .unwrap();
    assert!(github_comments::from_review(empty_commented).is_none());

    // GitHub inline diff comment
    let inline: github_comments::GhPullComment = serde_json::from_str(
        r#"{
            "user": {"login": "sanny32"},
            "body": "Use swap here.",
            "created_at": "2026-07-07T10:05:00Z",
            "path": "src/appproject.cpp",
            "line": 1968
        }"#,
    )
    .unwrap();
    let inline_comment = github_comments::from_pull_comment(inline);
    assert_eq!(
        inline_comment.file_context.as_deref(),
        Some("src/appproject.cpp:1968")
    );

    // Pagination Link header parsing & chronological sorting
    let link = r#"<https://api.github.com/repos/o/r/issues/1/comments?page=2>; rel="next", <https://api.github.com/repos/o/r/issues/1/comments?page=4>; rel="last""#;
    assert_eq!(
        github_comments::parse_next_link(link).as_deref(),
        Some("https://api.github.com/repos/o/r/issues/1/comments?page=2")
    );
    assert_eq!(
        github_comments::parse_next_link(r#"<https://api.github.com/p?page=1>; rel="prev""#),
        None
    );

    let mut list = vec![inline_comment, review_comment];
    github_comments::sort_comments_chronologically(&mut list);
    assert_eq!(list[0].created_at, "2026-07-07T10:00:00Z");
    assert_eq!(list[1].created_at, "2026-07-07T10:05:00Z");

    // Issue lifecycle events: keep merged/closed/reopened/force-pushed, drop noisy & duplicate closed.
    let raw_events: Vec<github_comments::GhIssueEvent> = serde_json::from_str(
        r#"[
            {"event":"head_ref_force_pushed","actor":{"login":"raspopov"},"created_at":"2026-07-08T10:00:00Z"},
            {"event":"labeled","actor":{"login":"sanny32"},"created_at":"2026-07-08T11:00:00Z"},
            {"event":"merged","actor":{"login":"sanny32"},"commit_id":"060b95e1234567890","created_at":"2026-07-13T08:21:00Z"},
            {"event":"closed","actor":{"login":"sanny32"},"commit_id":"060b95e1234567890","created_at":"2026-07-13T08:21:00Z"},
            {"event":"head_ref_deleted","actor":{"login":"raspopov"},"created_at":"2026-07-13T08:22:00Z"},
            {"event":"reopened","actor":{"login":"sanny32"},"created_at":"2026-07-14T09:00:00Z"},
            {"event":"closed","actor":{"login":"sanny32"},"created_at":"2026-07-15T09:00:00Z"}
        ]"#,
    )
    .unwrap();
    let parsed_events = github_comments::from_issue_events(raw_events);
    let states: Vec<Option<&str>> = parsed_events
        .iter()
        .map(|e| e.review_state.as_deref())
        .collect();
    assert_eq!(
        states,
        vec![
            Some("FORCE_PUSHED"),
            Some("MERGED"),
            Some("REOPENED"),
            Some("CLOSED"),
        ]
    );
    assert_eq!(parsed_events[1].body, "060b95e");
}
