use super::*;
use crate::test_support::{TempRepo, SYSTEM_GIT};

#[test]
fn detects_github_remote_and_builds_browser_link_without_credentials() {
    let repo = TempRepo::new();
    repo.git(&[
        "config",
        "url.ssh://git@ssh.github.com:443/.insteadOf",
        "work:",
    ]);
    repo.git(&["remote", "add", "origin", "work:Owner/project.git"]);
    let target = Target::discover(&SYSTEM_GIT, &repo.0).unwrap();
    assert_eq!(target.web_url(), "https://github.com/Owner/project");
    assert_eq!(target.pulls_url(), "https://github.com/Owner/project/pulls");
    assert_eq!(target.pulls_label(), "Owner/project/pulls");
    assert_eq!(
        target.compare_url("feature/fix#42+é"),
        "https://github.com/Owner/project/compare/feature%2Ffix%2342%2B%C3%A9?expand=1"
    );
    assert_eq!(
        Target::from_remote("git@github.com:Owner/project.git"),
        Some(target)
    );

    repo.git(&[
        "remote",
        "set-url",
        "origin",
        "https://gitlab.com/group/project.git",
    ]);
    let gl = Target::discover(&SYSTEM_GIT, &repo.0).unwrap();
    assert_eq!(gl.provider, Provider::GitLab);
    assert_eq!(gl.web_url(), "https://gitlab.com/group/project");
    assert_eq!(
        gl.pulls_url(),
        "https://gitlab.com/group/project/-/merge_requests"
    );
    assert_eq!(gl.pulls_label(), "group/project/-/merge_requests");
    assert_eq!(
        gl.compare_url("feat/login"),
        "https://gitlab.com/group/project/-/merge_requests/new?merge_request[source_branch]=feat%2Flogin"
    );

    repo.git(&[
        "remote",
        "set-url",
        "origin",
        "https://bitbucket.org/team/repo.git",
    ]);
    let bb = Target::discover(&SYSTEM_GIT, &repo.0).unwrap();
    assert_eq!(bb.provider, Provider::Bitbucket);
    assert_eq!(bb.web_url(), "https://bitbucket.org/team/repo");
    assert_eq!(
        bb.pulls_url(),
        "https://bitbucket.org/team/repo/pull-requests"
    );
    assert_eq!(bb.pulls_label(), "team/repo/pull-requests");

    repo.git(&[
        "remote",
        "set-url",
        "origin",
        "https://example.com/group/project.git",
    ]);
    assert_eq!(
        Target::discover(&SYSTEM_GIT, &repo.0),
        Err(UNSUPPORTED.into())
    );
}

#[test]
fn rejects_remote_addresses_without_a_valid_github_repository() {
    for remote in [
        "https://github.com.example.org/owner/repo.git",
        "https://example.org@github.com/owner",
        "git@github.com:owner/repo/extra",
        "git@github.com:../repo",
        "https://github.com/owner/%2f",
    ] {
        assert_eq!(Target::from_remote(remote), None, "{remote}");
    }
}

#[test]
fn reports_missing_pending_and_completed_workflow_runs() {
    for (json, expected) in [
        (r#"{"workflow_runs":[]}"#, "review.ci_none"),
        (
            r#"{"workflow_runs":[{"status":"queued","conclusion":null}]}"#,
            "review.ci_pending",
        ),
        (
            r#"{"workflow_runs":[{"status":"completed","conclusion":"success"}]}"#,
            "review.ci_success",
        ),
        (
            r#"{"workflow_runs":[{"status":"completed","conclusion":"timed_out"}]}"#,
            "review.ci_failure",
        ),
    ] {
        let response: Runs = serde_json::from_str(json).unwrap();
        assert_eq!(workflow_state(response.workflow_runs.first()), expected);
    }
    assert_eq!(workflow_state(None), "review.ci_none");
    let cancelled: Runs = serde_json::from_str(
        r#"{"workflow_runs":[{"status":"completed","conclusion":"cancelled"}]}"#,
    )
    .unwrap();
    assert_eq!(
        workflow_state(cancelled.workflow_runs.first()),
        "review.ci_cancelled"
    );
    let neutral: Runs = serde_json::from_str(
        r#"{"workflow_runs":[{"status":"completed","conclusion":"neutral"}]}"#,
    )
    .unwrap();
    assert_eq!(
        workflow_state(neutral.workflow_runs.first()),
        "review.ci_completed"
    );
}

#[test]
fn target_provider_names_urls_and_azure_remote_parsing() {
    let azure = Target::from_remote("https://dev.azure.com/myorg/myproj/_git/myrepo.git")
        .expect("azure remote parsed");
    assert_eq!(azure.provider, Provider::Azure);
    assert_eq!(azure.owner, "myorg/myproj");
    assert_eq!(azure.repo, "myrepo");
    assert_eq!(azure.provider_name(), "Azure DevOps");
    assert!(!azure.supports_integrated_api());
    assert_eq!(
        azure.web_url(),
        "https://dev.azure.com/myorg/myproj/_git/myrepo"
    );
    assert_eq!(
        azure.pulls_url(),
        "https://dev.azure.com/myorg/myproj/_git/myrepo/pullrequests"
    );
    assert_eq!(azure.pulls_label(), "myorg/myproj/_git/myrepo/pullrequests");
    assert!(azure.compare_url("feat/x").contains("sourceRef=feat%2Fx"));

    for (provider, expected_name, api) in [
        (Provider::GitHub, "GitHub", true),
        (Provider::GitHubEnterprise, "GitHub", true),
        (Provider::GitLab, "GitLab", true),
        (Provider::GitLabSelfHosted, "GitLab", true),
        (Provider::Codeberg, "Codeberg", true),
        (Provider::Gitea, "Gitea / Forgejo", true),
        (Provider::Bitbucket, "Bitbucket", true),
        (Provider::BitbucketServer, "Bitbucket", false),
        (Provider::Azure, "Azure DevOps", false),
        (Provider::Url, "Git", false),
    ] {
        let target = Target {
            provider,
            owner: "org".into(),
            repo: "repo".into(),
            base_url: None,
            server_id: None,
            username: None,
        };
        assert_eq!(target.provider_name(), expected_name);
        assert_eq!(target.supports_integrated_api(), api);
        assert!(!target.web_url().is_empty());
        assert!(target.pulls_url().starts_with(&target.web_url()));
        assert!(!target.compare_url("main").is_empty());
    }
}

#[test]
fn parses_codeberg_nested_gitlab_and_configured_self_hosted_servers() {
    let cb = Target::from_remote("https://codeberg.org/alice/demo.git").unwrap();
    assert_eq!(cb.provider, Provider::Codeberg);
    assert_eq!(cb.web_url(), "https://codeberg.org/alice/demo");
    assert_eq!(cb.pulls_url(), "https://codeberg.org/alice/demo/pulls");
    assert_eq!(cb.pulls_label(), "alice/demo/pulls");
    assert_eq!(cb.api_base_url(), "https://codeberg.org/api/v1");
    assert!(cb.supports_integrated_api());

    let nested_gl = Target::from_remote("https://gitlab.com/org/sub/team/app.git").unwrap();
    assert_eq!(nested_gl.provider, Provider::GitLab);
    assert_eq!(nested_gl.owner, "org/sub/team");
    assert_eq!(nested_gl.repo, "app");

    let servers = vec![
        crate::hosting::HostingServer {
            id: "s-gitea".into(),
            name: "Self Gitea".into(),
            provider: crate::hosting::HostingProviderKind::Gitea,
            base_url: "https://git.corp.local".into(),
            username: String::new(),
        },
        crate::hosting::HostingServer {
            id: "s-gl".into(),
            name: "Self GitLab".into(),
            provider: crate::hosting::HostingProviderKind::GitLab,
            base_url: "https://gitlab.corp.local".into(),
            username: String::new(),
        },
    ];
    let gitea = Target::from_remote_with_servers("git@git.corp.local:dev/tool.git", &servers)
        .expect("self-hosted gitea matched");
    assert_eq!(gitea.provider, Provider::Gitea);
    assert_eq!(gitea.server_id.as_deref(), Some("s-gitea"));
    assert_eq!(gitea.web_url(), "https://git.corp.local/dev/tool");
    assert_eq!(gitea.pulls_url(), "https://git.corp.local/dev/tool/pulls");
    assert_eq!(gitea.pulls_label(), "dev/tool/pulls");
    assert_eq!(gitea.api_base_url(), "https://git.corp.local/api/v1");

    let self_gl =
        Target::from_remote_with_servers("https://gitlab.corp.local/a/b/repo.git", &servers)
            .expect("self-hosted gitlab matched");
    assert_eq!(self_gl.provider, Provider::GitLabSelfHosted);
    assert_eq!(self_gl.owner, "a/b");
    assert_eq!(self_gl.repo, "repo");
    assert_eq!(self_gl.api_base_url(), "https://gitlab.corp.local/api/v4");
}

#[test]
fn review_api_deserializers_status_codes_and_browser_only_errors() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();

    // Browser-only providers return review.api_browser_only without network I/O.
    let azure = Target {
        provider: Provider::Azure,
        owner: "org/proj".into(),
        repo: "repo".into(),
        base_url: None,
        server_id: None,
        username: None,
    };
    assert_eq!(
        rt.block_on(api::list_pull_requests(&azure, PrStateFilter::Open, None)),
        Err("review.api_browser_only".into())
    );
    assert_eq!(
        rt.block_on(api::fetch_comments(&azure, 1, None)),
        Err("review.api_browser_only".into())
    );
    assert_eq!(
        rt.block_on(api::post_comment(&azure, 1, "hi", "tok")),
        Err("review.api_browser_only".into())
    );
    assert_eq!(
        rt.block_on(api::merge_pull_request(
            &azure,
            1,
            MergeMethod::Merge,
            "tok"
        )),
        Err("review.api_browser_only".into())
    );

    // Local TCP mock server tests fetch() across 200, 401, 403, 404, 500, and invalid JSON.
    let client = reqwest::Client::new();
    for (status_line, body, expected_err) in [
        ("200 OK", r#"{"workflow_runs":[]}"#, None),
        ("401 Unauthorized", "{}", Some("review.auth_error")),
        ("403 Forbidden", "{}", Some("review.access_error")),
        ("404 Not Found", "{}", Some("review.not_found")),
        (
            "500 Internal Server Error",
            "{}",
            Some("review.network_error"),
        ),
        ("200 OK", "not-json", Some("review.network_error")),
    ] {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let response = format!(
            "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let server = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                use std::io::{Read, Write};
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(response.as_bytes());
            }
        });
        let req = client.get(format!("http://{addr}/test"));
        let res: Result<Runs, String> = rt.block_on(fetch(req));
        let _ = server.join();
        match expected_err {
            None => assert!(res.is_ok(), "{status_line}"),
            Some(key) => assert_eq!(res.err().as_deref(), Some(key), "{status_line}"),
        }
    }
}

#[test]
fn github_fetch_explains_permission_rate_limit_and_server_reason() {
    crate::i18n::activate_english();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let client = reqwest::Client::new();
    let cases = [
        (
            "403 Forbidden",
            "x-accepted-github-permissions: contents=write\r\n",
            r#"{"message":"Resource not accessible by personal access token"}"#,
            "The token cannot do this. GitHub requires Contents: Read and write.",
        ),
        (
            "429 Too Many Requests",
            "x-github-request-id: ABCD\r\n",
            "{}",
            "review.rate_limited",
        ),
        (
            "403 Forbidden",
            "x-github-request-id: ABCD\r\n",
            r#"{"message":"Repository rule violations found"}"#,
            "GitHub refused the request: Repository rule violations found",
        ),
    ];
    for (status_line, extra_headers, body, expected) in cases {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let response = format!(
            "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\n{extra_headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let server = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                use std::io::{Read, Write};
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(response.as_bytes());
            }
        });
        let req = client.get(format!("http://{addr}/repos/o/r/pulls"));
        let res: Result<Runs, String> = rt.block_on(fetch(req));
        let _ = server.join();
        assert_eq!(res.err().as_deref(), Some(expected), "{status_line}");
    }
}

#[test]
fn open_url_rejects_non_http_schemes() {
    assert!(is_safe_browser_url("https://github.com/org/repo/pull/1"));
    assert!(is_safe_browser_url(
        "http://127.0.0.1:3000/org/repo/pulls/1"
    ));
    for unsafe_url in [
        "",
        "file:///etc/passwd",
        "file:///C:/Windows/System32/calc.exe",
        "smb://attacker/share/payload.exe",
        "javascript:alert(1)",
        "ms-msdt:/id",
        "https://github.com/org/repo\nmalicious",
    ] {
        assert!(!is_safe_browser_url(unsafe_url), "{unsafe_url}");
        assert_eq!(
            Target::open_url(unsafe_url),
            Err("review.browser_error".into()),
            "{unsafe_url}"
        );
    }
}
