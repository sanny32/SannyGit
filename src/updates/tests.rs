use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::atomic::AtomicBool,
    thread,
};

use super::{
    check_for_updates,
    client::{parse_releases_payload, sanitize_asset_filename, validate_https_url},
    download_and_verify, evaluate_release, find_checksum_asset, format_size, parse_sha256sums,
    select_latest_release, select_platform_asset, verify_sha256, LinuxPackagePreference,
    PlatformTarget, ReleaseAsset, UpdateCheckOutcome, Version,
};
use ring::digest::{Context, SHA256};

#[test]
fn version_parse_and_ordering_follow_semver() {
    let v1 = Version::parse("1.0.0").expect("1.0.0");
    let v1_build = Version::parse("1.0.0+abc1234").expect("build metadata");
    let v1_rc1 = Version::parse("v1.0.0-rc.1").expect("rc1");
    let v1_rc2 = Version::parse("v1.0.0-rc.2").expect("rc2");
    let v1_rc10 = Version::parse("v1.0.0-rc.10").expect("rc10");
    let v1_1 = Version::parse("V1.1.0").expect("1.1.0");
    let v2 = Version::parse("2.0").expect("2.0");

    assert_eq!(v1, v1_build);
    assert!(v1_rc1 < v1_rc2);
    assert!(v1_rc2 < v1_rc10);
    assert!(v1_rc10 < v1);
    assert!(v1 < v1_1);
    assert!(v1_1 < v2);
    assert!(v1_rc1.is_prerelease());
    assert!(!v1.is_prerelease());
    assert_eq!(v1_rc2.to_string(), "1.0.0-rc.2");
    assert!(Version::parse("not-a-version").is_none());
    assert!(Version::parse("1.0.0-").is_none());
    assert!(Version::parse("1.2.3.4").is_none());
}

#[test]
fn select_latest_release_respects_draft_and_prerelease_flags() {
    let payload = r#"[
        {
            "tag_name": "v2.0.0",
            "name": "Draft 2.0",
            "draft": true,
            "prerelease": false,
            "html_url": "https://github.com/sanny32/SannyGit/releases/tag/v2.0.0",
            "assets": []
        },
        {
            "tag_name": "v1.2.0-beta.1",
            "name": "SannyGit 1.2.0 Beta 1",
            "draft": false,
            "prerelease": true,
            "html_url": "https://github.com/sanny32/SannyGit/releases/tag/v1.2.0-beta.1",
            "assets": []
        },
        {
            "tag_name": "v1.1.0",
            "name": "SannyGit 1.1.0",
            "body": "Bug fixes",
            "published_at": "2026-12-01T12:00:00Z",
            "draft": false,
            "prerelease": false,
            "html_url": "https://github.com/sanny32/SannyGit/releases/tag/v1.1.0",
            "assets": []
        }
    ]"#;
    let releases = parse_releases_payload(payload).expect("valid payload");
    let stable = select_latest_release(releases, false).expect("stable release");
    assert_eq!(stable.tag_name, "v1.1.0");
    assert!(!stable.prerelease);

    let releases = parse_releases_payload(payload).expect("valid payload");
    let with_pre = select_latest_release(releases, true).expect("prerelease");
    assert_eq!(with_pre.tag_name, "v1.2.0-beta.1");
    assert!(with_pre.prerelease);

    let current = Version::parse("1.1.0").unwrap();
    assert!(matches!(
        evaluate_release(current.clone(), Some(stable)),
        UpdateCheckOutcome::UpToDate { .. }
    ));
    assert!(matches!(
        evaluate_release(current, Some(with_pre)),
        UpdateCheckOutcome::UpdateAvailable { .. }
    ));
}

#[test]
fn select_platform_asset_matches_ci_naming_conventions() {
    let assets = vec![
        ReleaseAsset {
            name: "sannygit-1.1.0-win64-setup.exe".into(),
            download_url: "https://example.com/win.exe".into(),
            size: 100,
        },
        ReleaseAsset {
            name: "sannygit-1.1.0-macos-arm64.dmg".into(),
            download_url: "https://example.com/mac-arm64.dmg".into(),
            size: 200,
        },
        ReleaseAsset {
            name: "sannygit-1.1.0-macos-x86_64.dmg".into(),
            download_url: "https://example.com/mac-x64.dmg".into(),
            size: 210,
        },
        ReleaseAsset {
            name: "SannyGit-1.1.0-x86_64.AppImage".into(),
            download_url: "https://example.com/appimage".into(),
            size: 300,
        },
        ReleaseAsset {
            name: "sannygit_1.1.0_amd64.deb".into(),
            download_url: "https://example.com/deb".into(),
            size: 310,
        },
        ReleaseAsset {
            name: "sannygit-1.1.0-1.x86_64.rpm".into(),
            download_url: "https://example.com/rpm".into(),
            size: 320,
        },
        ReleaseAsset {
            name: "SHA256SUMS".into(),
            download_url: "https://example.com/SHA256SUMS".into(),
            size: 50,
        },
    ];

    assert_eq!(
        select_platform_asset(&assets, PlatformTarget::WindowsX64)
            .unwrap()
            .name,
        "sannygit-1.1.0-win64-setup.exe"
    );
    assert_eq!(
        select_platform_asset(&assets, PlatformTarget::MacOsArm64)
            .unwrap()
            .name,
        "sannygit-1.1.0-macos-arm64.dmg"
    );
    assert_eq!(
        select_platform_asset(&assets, PlatformTarget::MacOsX64)
            .unwrap()
            .name,
        "sannygit-1.1.0-macos-x86_64.dmg"
    );
    assert_eq!(
        select_platform_asset(
            &assets,
            PlatformTarget::LinuxX64(LinuxPackagePreference::Deb)
        )
        .unwrap()
        .name,
        "sannygit_1.1.0_amd64.deb"
    );
    assert_eq!(
        select_platform_asset(
            &assets,
            PlatformTarget::LinuxX64(LinuxPackagePreference::Rpm)
        )
        .unwrap()
        .name,
        "sannygit-1.1.0-1.x86_64.rpm"
    );
    assert_eq!(
        select_platform_asset(
            &assets,
            PlatformTarget::LinuxX64(LinuxPackagePreference::AppImage)
        )
        .unwrap()
        .name,
        "SannyGit-1.1.0-x86_64.AppImage"
    );
    assert_eq!(find_checksum_asset(&assets).unwrap().name, "SHA256SUMS");
}

#[test]
fn sha256sums_parser_and_https_and_filename_safety() {
    let sha = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    let sums = format!(
        "# comment\n{sha}  sannygit-1.1.0-win64-setup.exe\n0000  invalid.exe\n{sha} *./SannyGit-1.1.0-x86_64.AppImage\n"
    );
    assert_eq!(
        parse_sha256sums(&sums, "sannygit-1.1.0-win64-setup.exe").as_deref(),
        Some(sha)
    );
    assert_eq!(
        parse_sha256sums(&sums, "SannyGit-1.1.0-x86_64.AppImage").as_deref(),
        Some(sha)
    );
    assert!(parse_sha256sums(&sums, "invalid.exe").is_none());
    assert!(parse_sha256sums(&sums, "missing.exe").is_none());

    assert!(validate_https_url("https://api.github.com/repos/sanny32/SannyGit/releases").is_ok());
    assert!(validate_https_url("http://example.com/releases").is_err());
    assert!(validate_https_url("ftp://example.com/file.exe").is_err());
    assert!(super::client::validate_download_url(
        "https://github.com/sanny32/SannyGit/releases/download/v1.0.0/setup.exe"
    )
    .is_ok());
    assert!(super::client::validate_download_url(
        "https://objects.githubusercontent.com/github-production-release-asset/setup.exe"
    )
    .is_ok());
    assert!(super::client::validate_download_url("https://evil.example/setup.exe").is_err());

    let no_checksum_asset = ReleaseAsset {
        name: "sannygit-1.2.0-win64-setup.exe".into(),
        download_url: "https://github.com/sanny32/SannyGit/releases/download/v1.2.0/setup.exe"
            .into(),
        size: 10,
    };
    let cancel = AtomicBool::new(false);
    assert!(download_and_verify(
        &no_checksum_asset,
        None,
        &std::env::temp_dir(),
        &cancel,
        |_| {}
    )
    .is_err());

    assert!(sanitize_asset_filename("sannygit-1.1.0-win64-setup.exe").is_ok());
    assert!(sanitize_asset_filename("../evil.exe").is_err());
    assert!(sanitize_asset_filename("dir/evil.exe").is_err());
    assert!(sanitize_asset_filename("").is_err());
    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(2048), "2 KB");
    assert_eq!(format_size(15 * 1024 * 1024), "15.0 MB");
}

fn sha256_hex(data: &[u8]) -> String {
    let mut ctx = Context::new(&SHA256);
    ctx.update(data);
    ctx.finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn spawn_mock_server(responses: Vec<(String, Vec<u8>)>) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local mock server");
    let addr = listener.local_addr().expect("local addr");
    let handle = thread::spawn(move || {
        for (content_type, body) in responses {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut req = [0u8; 2048];
            let _ = stream.read(&mut req);
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(&body);
            let _ = stream.flush();
        }
    });
    (format!("http://{addr}"), handle)
}

#[test]
fn check_and_download_with_sha256_verification_over_local_http() {
    let payload_bytes = b"mock-sannygit-installer-binary-bytes".to_vec();
    let expected_hash = sha256_hex(&payload_bytes);
    let sums_body = format!("{expected_hash}  sannygit-1.2.0-win64-setup.exe\n").into_bytes();

    // 1. Check for updates endpoint
    let (base, server) = spawn_mock_server(vec![
        (
            "application/json".into(),
            r#"[{
                "tag_name": "v1.2.0",
                "name": "SannyGit 1.2.0",
                "body": "Release notes",
                "published_at": "2026-12-16T10:00:00Z",
                "draft": false,
                "prerelease": false,
                "html_url": "https://github.com/sanny32/SannyGit/releases/tag/v1.2.0",
                "assets": []
            }]"#
            .as_bytes()
            .to_vec(),
        ),
        ("text/plain".into(), sums_body),
        ("application/octet-stream".into(), payload_bytes.clone()),
    ]);

    let outcome = check_for_updates(
        Version::parse("1.0.0").unwrap(),
        false,
        Some(&format!("{base}/releases")),
    )
    .expect("check succeeds");
    match outcome {
        UpdateCheckOutcome::UpdateAvailable { current, release } => {
            assert_eq!(current.to_string(), "1.0.0");
            assert_eq!(release.version.to_string(), "1.2.0");
            assert_eq!(release.body, "Release notes");
        }
        other => panic!("expected UpdateAvailable, got {other:?}"),
    }

    // 2. Download and verify SHA-256
    let temp_dir =
        std::env::temp_dir().join(format!("sannygit-update-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);

    let asset = ReleaseAsset {
        name: "sannygit-1.2.0-win64-setup.exe".into(),
        download_url: format!("{base}/download/setup.exe"),
        size: payload_bytes.len() as u64,
    };
    let checksum = ReleaseAsset {
        name: "SHA256SUMS".into(),
        download_url: format!("{base}/download/SHA256SUMS"),
        size: 0,
    };
    let cancel = AtomicBool::new(false);
    let mut last_downloaded = 0;
    let downloaded = download_and_verify(&asset, Some(&checksum), &temp_dir, &cancel, |progress| {
        last_downloaded = progress.downloaded;
    })
    .expect("download and verify succeeds");

    assert!(downloaded.sha256_verified);
    assert_eq!(downloaded.sha256_hex, expected_hash);
    assert_eq!(last_downloaded, payload_bytes.len() as u64);
    assert_eq!(
        verify_sha256(&downloaded.path, &expected_hash).expect("re-verify"),
        expected_hash
    );
    assert!(verify_sha256(&downloaded.path, &"0".repeat(64)).is_err());

    let _ = std::fs::remove_dir_all(&temp_dir);
    server.join().expect("server thread");
}

#[test]
fn download_rejects_sha256_mismatch_and_cleans_up() {
    let payload_bytes = b"tampered-bytes".to_vec();
    let wrong_hash = "f".repeat(64);
    let sums_body = format!("{wrong_hash}  sannygit-1.2.0-win64-setup.exe\n").into_bytes();

    let (base, server) = spawn_mock_server(vec![
        ("text/plain".into(), sums_body),
        ("application/octet-stream".into(), payload_bytes),
    ]);

    let temp_dir =
        std::env::temp_dir().join(format!("sannygit-update-mismatch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);

    let asset = ReleaseAsset {
        name: "sannygit-1.2.0-win64-setup.exe".into(),
        download_url: format!("{base}/download/setup.exe"),
        size: 14,
    };
    let checksum = ReleaseAsset {
        name: "SHA256SUMS".into(),
        download_url: format!("{base}/download/SHA256SUMS"),
        size: 0,
    };
    let cancel = AtomicBool::new(false);
    let error = download_and_verify(&asset, Some(&checksum), &temp_dir, &cancel, |_| {})
        .expect_err("mismatch must fail");
    assert!(
        error.contains("SHA-256 checksum mismatch"),
        "unexpected: {error}"
    );
    assert!(!temp_dir.join("sannygit-1.2.0-win64-setup.exe").exists());
    assert!(!temp_dir
        .join("sannygit-1.2.0-win64-setup.exe.part")
        .exists());

    let _ = std::fs::remove_dir_all(&temp_dir);
    server.join().expect("server thread");
}
