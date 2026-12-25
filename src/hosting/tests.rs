use super::*;
use std::io::{Read, Write};
use std::net::TcpListener;

#[test]
fn hosting_server_urls_hosts_and_api_endpoints() {
    let gh = HostingServer::new("s1".into(), HostingProviderKind::GitHub);
    assert_eq!(gh.api_base_url().as_deref(), Some("https://api.github.com"));
    assert!(gh.matches_host("github.com"));
    assert!(gh.matches_host("ssh.github.com"));
    assert!(!gh.matches_host("gitlab.com"));
    assert_eq!(gh.to_clone_provider(), Provider::GitHub);

    let ghe = HostingServer {
        id: "s2".into(),
        name: "Work GitHub".into(),
        provider: HostingProviderKind::GitHub,
        base_url: "https://git.company.example/".into(),
        username: String::new(),
    };
    assert_eq!(
        ghe.api_base_url().as_deref(),
        Some("https://git.company.example/api/v3")
    );
    assert_eq!(ghe.to_clone_provider(), Provider::GitHubEnterprise);
    assert!(ghe.matches_host("GIT.COMPANY.EXAMPLE"));

    let gl = HostingServer {
        id: "s3".into(),
        name: "Work GitLab".into(),
        provider: HostingProviderKind::GitLab,
        base_url: "https://gitlab.company.example".into(),
        username: String::new(),
    };
    assert_eq!(
        gl.api_base_url().as_deref(),
        Some("https://gitlab.company.example/api/v4")
    );
    assert_eq!(gl.to_clone_provider(), Provider::GitLabSelfHosted);

    let cb = HostingServer::new("s4".into(), HostingProviderKind::Codeberg);
    assert_eq!(
        cb.api_base_url().as_deref(),
        Some("https://codeberg.org/api/v1")
    );
    assert_eq!(cb.to_clone_provider(), Provider::Codeberg);

    let gitea = HostingServer {
        id: "s5".into(),
        name: "Home Forgejo".into(),
        provider: HostingProviderKind::Gitea,
        base_url: "https://forge.home.arpa:3000".into(),
        username: String::new(),
    };
    assert_eq!(
        gitea.api_base_url().as_deref(),
        Some("https://forge.home.arpa:3000/api/v1")
    );
    assert_eq!(gitea.to_clone_provider(), Provider::Gitea);

    let bb = HostingServer::new("s6".into(), HostingProviderKind::Bitbucket);
    assert_eq!(
        bb.api_base_url().as_deref(),
        Some("https://api.bitbucket.org/2.0")
    );
    assert!(bb.matches_host("altssh.bitbucket.org"));
    assert_eq!(bb.to_clone_provider(), Provider::Bitbucket);
}

#[test]
fn validate_servers_rejects_invalid_urls_credentials_and_duplicates() {
    let valid = vec![
        HostingServer::new("server-1".into(), HostingProviderKind::GitHub),
        HostingServer::new("server-2".into(), HostingProviderKind::Codeberg),
    ];
    assert!(validate_servers(&valid).is_ok());

    let dup = vec![
        HostingServer::new("server-1".into(), HostingProviderKind::GitHub),
        HostingServer {
            id: "server-2".into(),
            name: "GitHub 2".into(),
            provider: HostingProviderKind::GitHub,
            base_url: "https://ssh.github.com".into(),
            username: String::new(),
        },
    ];
    assert!(validate_servers(&dup).is_err());

    let bad_creds = vec![HostingServer {
        id: "server-1".into(),
        name: "Bad".into(),
        provider: HostingProviderKind::Gitea,
        base_url: "https://user:pass@git.example.com".into(),
        username: String::new(),
    }];
    assert!(validate_servers(&bad_creds).is_err());

    let bad_scheme = vec![HostingServer {
        id: "server-1".into(),
        name: "Bad".into(),
        provider: HostingProviderKind::Gitea,
        base_url: "ftp://git.example.com".into(),
        username: String::new(),
    }];
    assert!(validate_servers(&bad_scheme).is_err());

    let remote_http = vec![HostingServer {
        id: "server-1".into(),
        name: "Insecure".into(),
        provider: HostingProviderKind::Gitea,
        base_url: "http://git.example.com".into(),
        username: String::new(),
    }];
    assert!(validate_servers(&remote_http).is_err());

    let local_http = vec![HostingServer {
        id: "server-1".into(),
        name: "Local".into(),
        provider: HostingProviderKind::Gitea,
        base_url: "http://127.0.0.1:3000".into(),
        username: String::new(),
    }];
    assert!(validate_servers(&local_http).is_ok());

    let empty_name = vec![HostingServer {
        id: "server-1".into(),
        name: "   ".into(),
        provider: HostingProviderKind::Codeberg,
        base_url: "https://codeberg.org".into(),
        username: String::new(),
    }];
    assert!(validate_servers(&empty_name).is_err());
}

#[test]
fn extract_remote_host_handles_https_ssh_and_scp() {
    assert_eq!(
        extract_remote_host("https://codeberg.org/owner/repo.git").as_deref(),
        Some("codeberg.org")
    );
    assert_eq!(
        extract_remote_host("git@git.company.example:team/app.git").as_deref(),
        Some("git.company.example")
    );
    assert_eq!(
        extract_remote_host("ssh://git@gitlab.company.example:2222/a/b/c.git").as_deref(),
        Some("gitlab.company.example")
    );
    assert_eq!(extract_remote_host("file:///tmp/repo"), None);
}

#[test]
fn test_connection_against_local_mock_server() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 2048];
        let n = stream.read(&mut buf).unwrap();
        let req = String::from_utf8_lossy(&buf[..n]).into_owned();
        let body = r#"{"login":"octocat"}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream.write_all(response.as_bytes()).unwrap();
        req
    });

    let server = HostingServer {
        id: "server-1".into(),
        name: "Local Gitea".into(),
        provider: HostingProviderKind::Gitea,
        base_url: format!("http://{addr}"),
        username: String::new(),
    };
    let user = test_connection(&server, Some("secret-tok")).unwrap();
    assert_eq!(user, "octocat");
    assert_eq!(
        test_connection(&server, None),
        Err("hosting.token_required".into())
    );
    let req = handle.join().unwrap();
    assert!(req.contains("GET /api/v1/user "));
    assert!(
        req.contains("authorization: token secret-tok")
            || req.contains("Authorization: token secret-tok")
    );
}

#[test]
fn github_connection_test_names_a_missing_permission_and_keeps_generic_errors() {
    crate::i18n::activate_english();
    let permission = github_connection_response(
        "403 Forbidden",
        "x-accepted-github-permissions: contents=write\r\n",
        r#"{"message":"Resource not accessible by personal access token"}"#,
    );
    assert_eq!(
        permission,
        "The token cannot do this. GitHub requires Contents: Read and write."
    );
    let unauthorized = github_connection_response("401 Unauthorized", "", "{}");
    assert_eq!(unauthorized, "hosting.auth_error");
}

fn github_connection_response(status_line: &str, extra_headers: &str, body: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let response = format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\n{extra_headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 2048];
        let _ = stream.read(&mut buf);
        stream.write_all(response.as_bytes()).unwrap();
    });
    let server = HostingServer {
        id: "server-1".into(),
        name: "GitHub".into(),
        provider: HostingProviderKind::GitHub,
        base_url: format!("http://{addr}"),
        username: String::new(),
    };
    let result = test_connection(&server, Some("secret-tok"));
    handle.join().unwrap();
    result.expect_err("GitHub returned an error status")
}
