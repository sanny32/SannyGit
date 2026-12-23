use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use crate::clone_source::Provider;
use crate::hosting::{HostingProviderKind, HostingServer};

use super::*;

#[test]
fn detects_gitlab_hostnames_without_false_positives() {
    for host in [
        "gitlab.company.local",
        "gitlab.internal",
        "br-gitlab.nft.local",
        "gitlab-ce.example.org",
        "my-gitlab.corp",
        "gitlab01.corp.lan",
        "GITLAB.EXAMPLE.LOCAL.",
        "gitlab",
    ] {
        assert!(is_gitlab_hostname(host), "expected match for {host}");
    }
    for host in [
        "",
        "git.company.local",
        "code.internal",
        "localhost",
        "127.0.0.1",
        "::1",
        "mygitlabish.example.com",
        "github.com",
    ] {
        assert!(!is_gitlab_hostname(host), "unexpected match for {host}");
    }
}

#[test]
fn offline_detection_prioritizes_configured_servers_then_public_then_gitlab_heuristic() {
    let custom_github = HostingServer {
        id: "srv-1".into(),
        name: "GHE".into(),
        provider: HostingProviderKind::GitHub,
        base_url: "https://gitlab.override.local".into(),
        username: String::new(),
    };
    // Configured server wins over hostname heuristic.
    assert_eq!(
        detect_offline(
            "https://gitlab.override.local/org/repo.git",
            &[custom_github]
        ),
        Some(Provider::GitHubEnterprise)
    );
    // Public GitLab stays Provider::GitLab.
    assert_eq!(
        detect_offline("git@gitlab.com:group/repo.git", &[]),
        Some(Provider::GitLab)
    );
    // Unconfigured self-hosted GitLab hostname resolves to GitLabSelfHosted.
    assert_eq!(
        detect_offline("git@br-gitlab.nft.local:group/repo.git", &[]),
        Some(Provider::GitLabSelfHosted)
    );
    assert_eq!(
        detect_offline("https://gitlab.company.local/group/repo.git", &[]),
        Some(Provider::GitLabSelfHosted)
    );
    // Neutral hostname returns None offline.
    assert_eq!(
        detect_offline("https://git.company.local/group/repo.git", &[]),
        None
    );
    // Local paths return None.
    assert_eq!(detect_offline("/local/repo.git", &[]), None);
}

fn spawn_mock_http_server(
    responses: Vec<(&'static str, &'static str)>,
) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
    let addr = listener.local_addr().expect("local addr");
    let handle = thread::spawn(move || {
        for (expected_path, raw_response) in responses {
            let (mut stream, _) = listener.accept().expect("accept connection");
            let mut buf = [0u8; 2048];
            let read = stream.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..read]);
            let first_line = request.lines().next().unwrap_or("");
            assert!(
                first_line.contains(expected_path),
                "expected request for {expected_path}, got {first_line:?}"
            );
            let _ = stream.write_all(raw_response.as_bytes());
            let _ = stream.flush();
        }
    });
    (format!("http://127.0.0.1:{}", addr.port()), handle)
}

#[test]
fn probe_detects_gitlab_via_version_json_and_uses_cache() {
    let (base, handle) = spawn_mock_http_server(vec![(
        "GET /api/v4/version",
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 43\r\nConnection: close\r\n\r\n{\"version\":\"17.5.1\",\"revision\":\"abcdef123\"}",
    )]);
    let remote = format!("{base}/team/project.git");
    let mut cache = HashMap::new();
    let (provider, entry) = detect_with_probe(&remote, &[], &cache);
    assert_eq!(provider, Some(Provider::GitLabSelfHosted));
    let (key, cached_entry) = entry.expect("should return cache entry");
    assert_eq!(key, base);
    assert_eq!(
        cached_entry,
        ProbeCacheEntry::Definitive(Some(Provider::GitLabSelfHosted))
    );
    handle.join().unwrap();

    // Second call hits cache without touching the network.
    cache.insert(key, cached_entry);
    let (provider2, entry2) = detect_with_probe(&remote, &[], &cache);
    assert_eq!(provider2, Some(Provider::GitLabSelfHosted));
    assert!(entry2.is_none());
}

#[test]
fn probe_detects_gitlab_via_401_and_sign_in_confirmation() {
    let (base, handle) = spawn_mock_http_server(vec![
        (
            "GET /api/v4/version",
            "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: 30\r\nConnection: close\r\n\r\n{\"message\":\"401 Unauthorized\"}",
        ),
        (
            "GET /users/sign_in",
            "HTTP/1.1 200 OK\r\nSet-Cookie: _gitlab_session=abc123; path=/; HttpOnly\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK",
        ),
    ]);
    let remote = format!("{base}/team/project.git");
    let (provider, entry) = detect_with_probe(&remote, &[], &HashMap::new());
    assert_eq!(provider, Some(Provider::GitLabSelfHosted));
    assert_eq!(
        entry,
        Some((
            base,
            ProbeCacheEntry::Definitive(Some(Provider::GitLabSelfHosted))
        ))
    );
    handle.join().unwrap();
}

#[test]
fn probe_returns_definitive_none_for_non_gitlab_http_server() {
    let (base, handle) = spawn_mock_http_server(vec![(
        "GET /api/v4/version",
        "HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot Found",
    )]);
    let remote = format!("{base}/team/project.git");
    let (provider, entry) = detect_with_probe(&remote, &[], &HashMap::new());
    assert_eq!(provider, None);
    assert_eq!(entry, Some((base, ProbeCacheEntry::Definitive(None))));
    handle.join().unwrap();
}

#[test]
fn probe_marks_unreachable_hosts_as_retryable() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = listener.local_addr().expect("local addr").port();
    drop(listener);
    let base = format!("http://127.0.0.1:{port}");
    let remote = format!("{base}/team/project.git");
    let (provider, entry) = detect_with_probe(&remote, &[], &HashMap::new());
    assert_eq!(provider, None);
    assert_eq!(entry, Some((base, ProbeCacheEntry::Unreachable)));
}
