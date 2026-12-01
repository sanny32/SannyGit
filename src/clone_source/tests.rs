use super::*;

#[test]
fn detects_hosting_from_https_and_ssh_without_guessing_from_paths() {
    for (remote, expected) in [
        ("https://github.com/owner/repo.git", Some(Provider::GitHub)),
        ("git@GitHub.com:owner/repo.git", Some(Provider::GitHub)),
        (
            "ssh://git@gitlab.com:2222/group/repo.git",
            Some(Provider::GitLab),
        ),
        ("git@bitbucket.org:team/repo.git", Some(Provider::Bitbucket)),
        (
            "https://dev.azure.com/org/project/_git/repo",
            Some(Provider::Azure),
        ),
        (
            "git@ssh.dev.azure.com:v3/org/project/repo",
            Some(Provider::Azure),
        ),
        (
            "https://org.visualstudio.com/project/_git/repo",
            Some(Provider::Azure),
        ),
        ("https://github.com.example.org/repo", None),
        ("https://github.com@other.example/repo", None),
        ("https://example.org/github.com/repo", None),
        ("/tmp/github.com:repo", None),
        (r"C:\github.com\repo", None),
        ("file://github.com/repo", None),
        ("git@gitlab.internal:group/repo", None),
    ] {
        assert_eq!(Provider::from_remote_url(remote), expected, "{remote}");
    }
}

#[test]
fn resolves_every_provider_and_keeps_each_form() {
    let mut form = Form::default();
    for (provider, input, server, expected) in [
        (Provider::Url, " ~/repo ", "", "~/repo"),
        (
            Provider::GitHub,
            "owner/repo",
            "",
            "https://github.com/owner/repo.git",
        ),
        (
            Provider::GitHubEnterprise,
            "owner/repo.git",
            "https://github.example/",
            "https://github.example/owner/repo.git",
        ),
        (
            Provider::Bitbucket,
            "team/repo",
            "",
            "https://bitbucket.org/team/repo.git",
        ),
        (
            Provider::BitbucketServer,
            "PROJ/repo",
            "https://bitbucket.example:8443/context",
            "https://bitbucket.example:8443/context/scm/PROJ/repo.git",
        ),
        (
            Provider::GitLab,
            "group/subgroup/repo",
            "",
            "https://gitlab.com/group/subgroup/repo.git",
        ),
        (
            Provider::GitLabSelfHosted,
            "group/repo",
            "https://gitlab.example",
            "https://gitlab.example/group/repo.git",
        ),
        (
            Provider::Azure,
            "org/project/repo",
            "",
            "https://dev.azure.com/org/project/_git/repo",
        ),
        (
            Provider::AzureServer,
            "project/repo",
            "http://azure.example/tfs/collection",
            "http://azure.example/tfs/collection/project/_git/repo",
        ),
    ] {
        form.provider = provider;
        *form.input() = input.into();
        *form.server() = server.into();
        assert_eq!(form.resolve().unwrap(), expected);
    }
    form.provider = Provider::GitHub;
    assert_eq!(form.input(), "owner/repo");
    for provider in Provider::ALL {
        form.provider = provider;
        *form.input() = "ssh://git@host:2222/context/repo.git".into();
        assert_eq!(
            form.resolve().unwrap(),
            "ssh://git@host:2222/context/repo.git"
        );
    }
}

#[test]
fn rejects_incomplete_paths_and_invalid_server_addresses() {
    let mut form = Form {
        provider: Provider::GitHub,
        ..Default::default()
    };
    for input in [
        "",
        "repo",
        "owner/",
        "../repo",
        "owner/repo?x",
        "owner/re\npo",
        "owner//repo",
        "owner/repo name",
    ] {
        *form.input() = input.into();
        assert!(form.resolve().is_err(), "{input:?}");
    }
    form.provider = Provider::GitLabSelfHosted;
    *form.input() = "group/repo".into();
    for server in [
        "",
        "host",
        "file:///tmp",
        "https://user:secret@host",
        "https://host?query",
        "https://host#fragment",
    ] {
        *form.server() = server.into();
        assert!(form.resolve().is_err(), "{server:?}");
    }
}

#[test]
fn prefills_valid_remote_urls_scp_addresses_and_local_paths() {
    for (clipboard, expected_provider, expected_value) in [
        (
            "  https://github.com/owner/repo.git\r\n",
            Provider::GitHub,
            "https://github.com/owner/repo.git",
        ),
        (
            "https://github.com/owner/repo",
            Provider::GitHub,
            "https://github.com/owner/repo",
        ),
        (
            "git@GitHub.com:owner/repo.git",
            Provider::GitHub,
            "git@GitHub.com:owner/repo.git",
        ),
        (
            "deploy@github.com:owner/repo.git",
            Provider::GitHub,
            "deploy@github.com:owner/repo.git",
        ),
        (
            "ssh://git@gitlab.com:2222/group/subgroup/repo.git",
            Provider::GitLab,
            "ssh://git@gitlab.com:2222/group/subgroup/repo.git",
        ),
        (
            "git@bitbucket.org:team/repo.git",
            Provider::Bitbucket,
            "git@bitbucket.org:team/repo.git",
        ),
        (
            "https://dev.azure.com/org/project/_git/repo",
            Provider::Azure,
            "https://dev.azure.com/org/project/_git/repo",
        ),
        (
            "https://org.visualstudio.com/_git/repo",
            Provider::Azure,
            "https://org.visualstudio.com/_git/repo",
        ),
        (
            "git@ssh.dev.azure.com:v3/org/project/repo",
            Provider::Azure,
            "git@ssh.dev.azure.com:v3/org/project/repo",
        ),
        (
            "https://git.internal:8443/team/repo.git",
            Provider::Url,
            "https://git.internal:8443/team/repo.git",
        ),
        (
            "git@gitlab.internal:group/repo.git",
            Provider::Url,
            "git@gitlab.internal:group/repo.git",
        ),
        (
            "git://git.example.com/repo.git",
            Provider::Url,
            "git://git.example.com/repo.git",
        ),
        (
            "file:///tmp/my-repo.git",
            Provider::Url,
            "file:///tmp/my-repo.git",
        ),
        (
            "/srv/git/project.git",
            Provider::Url,
            "/srv/git/project.git",
        ),
        ("~/repos/sannygit", Provider::Url, "~/repos/sannygit"),
        ("../sibling-repo", Provider::Url, "../sibling-repo"),
        (r"D:\Work\SannyGit", Provider::Url, r"D:\Work\SannyGit"),
        ("D:/Work/My Repo", Provider::Url, "D:/Work/My Repo"),
        (
            r"\\fileserver\git\repo.git",
            Provider::Url,
            r"\\fileserver\git\repo.git",
        ),
    ] {
        let mut form = Form::default();
        assert!(
            form.prefill_from_clipboard(clipboard),
            "expected prefill for {clipboard:?}"
        );
        assert_eq!(form.provider, expected_provider, "{clipboard:?}");
        assert_eq!(form.input(), expected_value, "{clipboard:?}");
        assert_eq!(form.resolve().unwrap(), expected_value, "{clipboard:?}");
    }
}

#[test]
fn skips_multiline_whitespace_prose_unsafe_urls_and_web_pages() {
    for clipboard in [
        "",
        "   \r\n\t  ",
        "https://github.com/owner/repo.git\nhttps://github.com/other/repo.git",
        "hello world",
        "fix: handle clipboard paste",
        "yes/no",
        "owner/repo",
        "https://github.com",
        "https://github.com/",
        "https://github.com/owner",
        "https://github.com/owner/repo/pull/42",
        "https://gitlab.com/group/repo/-/merge_requests/1",
        "https://bitbucket.org/team/repo/pull-requests/1",
        "https://dev.azure.com/org/project/_workitems/edit/1",
        "https://example.com/search?q=git",
        "https://example.com/repo#readme",
        "https://user:secret@github.com/owner/repo.git",
        "https://user@github.com/owner/repo.git",
        "ssh://user:secret@github.com/owner/repo.git",
        "ftp://example.com/repo.git",
        "mailto:user@example.com",
        "ext::sh -c id",
        "-u /tmp/repo",
        "/",
        "// comment line",
        "/* block comment */",
        "~",
        "~/",
        r"C:\",
        "C:relative",
        r"\\server\",
        "git@host:",
        "git@host::helper",
    ] {
        let mut form = Form::default();
        assert!(
            !form.prefill_from_clipboard(clipboard),
            "unexpected prefill for {clipboard:?}"
        );
        assert_eq!(form.provider, Provider::Url, "{clipboard:?}");
        assert!(form.input().is_empty(), "{clipboard:?}");
    }
}

#[test]
fn clipboard_prefill_never_overwrites_non_empty_active_or_target_input() {
    let mut form = Form::default();
    *form.input() = "/existing/repo".into();
    assert!(!form.prefill_from_clipboard("https://github.com/owner/repo.git"));
    assert_eq!(form.provider, Provider::Url);
    assert_eq!(form.input(), "/existing/repo");

    let mut form = Form {
        provider: Provider::GitHub,
        ..Default::default()
    };
    *form.input() = "owner/existing".into();
    form.provider = Provider::Url;
    assert!(!form.prefill_from_clipboard("https://github.com/owner/new-repo.git"));
    assert_eq!(form.provider, Provider::Url);
    assert!(form.input().is_empty());
    form.provider = Provider::GitHub;
    assert_eq!(form.input(), "owner/existing");
}
