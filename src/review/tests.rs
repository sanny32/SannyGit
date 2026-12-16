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
}
