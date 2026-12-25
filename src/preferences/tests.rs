use super::*;

#[test]
fn dates_use_selected_formats_and_local_calendar_days() {
    let now = DateTime::parse_from_rfc3339("2026-11-09T00:15:00+07:00").unwrap();
    let mut preferences = Preferences {
        date_format: DateFormat::DayMonthYear,
        time_format: TimeFormat::Hours12,
        ..Default::default()
    };
    assert_eq!(
        preferences.commit_date_at("2026-11-08T18:00:00Z", now),
        "09.11.2026 01:00 AM"
    );
    preferences.verbose_dates = true;
    assert_eq!(
        preferences.commit_date_at("2026-11-08T18:00:00Z", now),
        "Today 01:00 AM"
    );
    assert_eq!(
        preferences.commit_date_at("2026-11-08T16:30:00Z", now),
        "Yesterday 11:30 PM"
    );
    preferences.time_format = TimeFormat::Hours24;
    preferences.date_format = DateFormat::MonthDayYear;
    assert_eq!(
        preferences.commit_date_at("2026-11-07T05:00:00Z", now),
        "11/07/2026 12:00"
    );
    assert_eq!(
        preferences.commit_date_at("2026-11-10T05:00:00Z", now),
        "11/10/2026 12:00"
    );
    assert_eq!(
        preferences.commit_date_at("invalid date", now),
        "invalid date"
    );
}

#[test]
fn preferences_round_trip_and_missing_fields_use_defaults() {
    let preferences = Preferences {
        show_repository_path: false,
        file_double_click: FileDoubleClick::ToggleStage,
        staged_only_after_staging: false,
        allow_modifying_pushed_commits: true,
        verbose_dates: true,
        skip_sync_confirmation: true,
        sync_order: crate::remotes::SyncOrder::PullThenPush,
        log_level: crate::logging::Level::Debug,
        git_executable: "/Applications/Git Tools/git".into(),
        git_timeout_seconds: 45,
        external_diff_tool: ExternalTool {
            command: "/usr/bin/meld".into(),
            arguments: "--diff \"${leftFile}\" \"${rightFile}\"".into(),
        },
        external_merge_tool: ExternalTool {
            command: "/usr/bin/kdiff3".into(),
            arguments: "${baseFile} ${leftFile} ${rightFile} -o ${mergedFile}".into(),
        },
        external_edit_tool: ExternalTool {
            command: "/usr/bin/code".into(),
            arguments: "--reuse-window \"${filePath}\"".into(),
        },
        show_commit_token_usage: false,
        show_unchanged_files: true,
        show_assume_unchanged_files: true,
        show_skip_worktree_files: true,
        diff_compact: true,
        diff_show_line_endings: true,
        ..Default::default()
    };
    assert!(preferences.external_diff_tool.is_configured());
    assert!(preferences.external_merge_tool.is_configured());
    assert!(preferences.external_edit_tool.is_configured());
    assert!(!Preferences::default().external_diff_tool.is_configured());
    assert!(!Preferences::default().external_merge_tool.is_configured());
    assert!(!Preferences::default().external_edit_tool.is_configured());
    assert!(Preferences::default().show_repository_path);
    assert!(!Preferences::default().allow_modifying_pushed_commits);
    assert_eq!(
        Preferences::default().git_timeout_seconds,
        Preferences::DEFAULT_GIT_TIMEOUT_SECONDS
    );
    assert_eq!(
        preferences.git_timeout(),
        std::time::Duration::from_secs(45)
    );
    let json = serde_json::to_string(&preferences).unwrap();
    assert_eq!(
        serde_json::from_str::<Preferences>(&json).unwrap(),
        preferences
    );
    assert_eq!(
        serde_json::from_str::<Preferences>("{}").unwrap(),
        Preferences::default()
    );

    let proxy_with_creds = ProxySettings {
        mode: ProxyMode::Manual,
        http_proxy: "http://user:secret@proxy.example.com:8080".into(),
        https_proxy: String::new(),
        no_proxy: String::new(),
    };
    assert!(proxy_with_creds.validate().is_err());

    let proxy_clean = ProxySettings {
        mode: ProxyMode::Manual,
        http_proxy: "http://proxy.example.com:8080".into(),
        https_proxy: "https://proxy.example.com:8443".into(),
        no_proxy: "localhost,127.0.0.1".into(),
    };
    assert!(proxy_clean.validate().is_ok());
}

#[test]
fn git_timeout_clamps_out_of_range_values() {
    let low = Preferences {
        git_timeout_seconds: 0,
        ..Default::default()
    };
    assert_eq!(
        low.git_timeout(),
        std::time::Duration::from_secs(u64::from(*Preferences::GIT_TIMEOUT_RANGE.start()))
    );
    let high = Preferences {
        git_timeout_seconds: u16::MAX,
        ..Default::default()
    };
    assert_eq!(
        high.git_timeout(),
        std::time::Duration::from_secs(u64::from(*Preferences::GIT_TIMEOUT_RANGE.end()))
    );
}
