use chrono::{DateTime, Local, TimeZone};
use serde::{Deserialize, Serialize};

use crate::shortcuts::ShortcutBindings;

pub const STORAGE_KEY: &str = "sannygit.preferences";
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "ru")]
    Russian,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::Russian];

    pub fn label(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Russian => "Русский",
        }
    }

    pub fn locale(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Russian => "ru",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileDoubleClick {
    #[default]
    ShowDiff,
    ToggleStage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateFormat {
    #[default]
    Iso,
    DayMonthYear,
    MonthDayYear,
}

impl DateFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Iso => "yyyy-MM-dd",
            Self::DayMonthYear => "dd.MM.yyyy",
            Self::MonthDayYear => "MM/dd/yyyy",
        }
    }

    pub(crate) fn pattern(self) -> &'static str {
        match self {
            Self::Iso => "%Y-%m-%d",
            Self::DayMonthYear => "%d.%m.%Y",
            Self::MonthDayYear => "%m/%d/%Y",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeFormat {
    #[default]
    Hours24,
    Hours12,
}

impl TimeFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Hours24 => "HH:mm",
            Self::Hours12 => "hh:mm AM/PM",
        }
    }

    pub(crate) fn pattern(self) -> &'static str {
        match self {
            Self::Hours24 => "%H:%M",
            Self::Hours12 => "%I:%M %p",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChangesScope {
    #[default]
    All,
    Staged,
    Unstaged,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExternalTool {
    pub command: String,
    pub arguments: String,
}

impl ExternalTool {
    pub const DEFAULT_DIFF_ARGUMENTS: &str = "\"${leftFile}\" \"${rightFile}\"";
    pub const DEFAULT_MERGE_ARGUMENTS: &str =
        "\"${baseFile}\" \"${leftFile}\" \"${rightFile}\" \"${mergedFile}\"";
    pub const DEFAULT_EDIT_ARGUMENTS: &str = "\"${filePath}\"";

    pub fn default_diff() -> Self {
        Self {
            command: String::new(),
            arguments: Self::DEFAULT_DIFF_ARGUMENTS.into(),
        }
    }

    pub fn default_merge() -> Self {
        Self {
            command: String::new(),
            arguments: Self::DEFAULT_MERGE_ARGUMENTS.into(),
        }
    }

    pub fn default_edit() -> Self {
        Self {
            command: String::new(),
            arguments: Self::DEFAULT_EDIT_ARGUMENTS.into(),
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.command.trim().is_empty()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProxyMode {
    #[default]
    System,
    None,
    Manual,
}

impl ProxyMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Use system proxy settings",
            Self::None => "No proxy (direct connection)",
            Self::Manual => "Manual proxy configuration",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProxySettings {
    pub mode: ProxyMode,
    pub http_proxy: String,
    pub https_proxy: String,
    pub no_proxy: String,
}

impl ProxySettings {
    pub fn validate(&self) -> Result<(), String> {
        if self.mode != ProxyMode::Manual {
            return Ok(());
        }
        for (label, value) in [
            ("HTTP proxy", self.http_proxy.trim()),
            ("HTTPS proxy", self.https_proxy.trim()),
        ] {
            if value.is_empty() {
                continue;
            }
            if value.chars().any(char::is_control) {
                return Err(format!("{label} URL contains invalid control characters."));
            }
            let Ok(parsed) = reqwest::Url::parse(value) else {
                return Err(format!(
                    "{label} URL must start with http://, https://, socks5://, or socks5h://."
                ));
            };
            if !matches!(parsed.scheme(), "http" | "https" | "socks5" | "socks5h")
                || !parsed.has_host()
            {
                return Err(format!(
                    "{label} URL must start with http://, https://, socks5://, or socks5h://."
                ));
            }
            if !parsed.username().is_empty() || parsed.password().is_some() {
                return Err(format!(
                    "{label} URL must not include embedded credentials. Configure proxy authentication in your OS or Git credential helper instead."
                ));
            }
        }
        if self.no_proxy.chars().any(char::is_control) {
            return Err("No-proxy list contains invalid control characters.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub language: Language,
    pub git_executable: String,
    pub git_timeout_seconds: u16,
    pub external_diff_tool: ExternalTool,
    pub external_merge_tool: ExternalTool,
    pub external_edit_tool: ExternalTool,
    pub follow_system_theme: bool,
    pub ui_font_family: crate::theme::typography::UiFontFamily,
    pub ui_font_size: Option<u8>,
    pub show_welcome: bool,
    pub show_repository_path: bool,
    pub file_double_click: FileDoubleClick,
    pub staged_only_after_staging: bool,
    pub date_format: DateFormat,
    pub time_format: TimeFormat,
    pub verbose_dates: bool,
    pub confirm_pick_or_revert: bool,
    pub allow_modifying_pushed_commits: bool,
    pub auto_fetch_inactive_repositories: bool,
    pub skip_sync_confirmation: bool,
    pub sync_order: crate::remotes::SyncOrder,
    pub log_level: crate::logging::Level,
    pub show_toolbar: bool,
    pub show_output_panel: bool,
    pub proxy: ProxySettings,
    pub changes_group_directories: bool,
    pub separate_working_tree_and_index: bool,
    pub changes_scope: ChangesScope,
    pub show_submodule_files: bool,
    pub show_subdirectory_files: bool,
    pub show_unversioned_files: bool,
    pub show_ignored_files: bool,
    pub show_unchanged_files: bool,
    pub show_assume_unchanged_files: bool,
    pub show_skip_worktree_files: bool,
    pub show_rename_source: bool,
    pub diff_side_by_side: bool,
    pub diff_compact: bool,
    pub diff_show_line_endings: bool,
    pub diff_ignore_whitespace: bool,
    pub journal_show_incoming: bool,
    pub journal_show_rewritten: bool,
    pub journal_show_recyclable: bool,
    pub journal_show_common: bool,
    pub journal_show_branch_labels: bool,
    pub journal_show_author_avatar: bool,
    pub journal_column_author: bool,
    pub journal_column_date: bool,
    pub journal_column_hash: bool,
    pub show_commit_token_usage: bool,
    pub check_for_updates_automatically: bool,
    pub include_prerelease_updates: bool,
    pub skipped_update_version: String,
    pub last_update_check_unix: i64,
    pub clone_parent_directory: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_board_list_height: Option<u16>,
    pub hosting_servers: Vec<crate::hosting::HostingServer>,
    pub shortcuts: crate::shortcuts::ShortcutBindings,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: Language::English,
            git_executable: String::new(),
            git_timeout_seconds: Self::DEFAULT_GIT_TIMEOUT_SECONDS,
            external_diff_tool: ExternalTool::default_diff(),
            external_merge_tool: ExternalTool::default_merge(),
            external_edit_tool: ExternalTool::default_edit(),
            follow_system_theme: true,
            ui_font_family: {
                #[cfg(target_os = "windows")]
                {
                    crate::theme::typography::UiFontFamily::Inter
                }
                #[cfg(not(target_os = "windows"))]
                {
                    crate::theme::typography::UiFontFamily::default()
                }
            },
            ui_font_size: None,
            show_welcome: true,
            show_repository_path: true,
            file_double_click: FileDoubleClick::default(),
            staged_only_after_staging: true,
            date_format: DateFormat::default(),
            time_format: TimeFormat::default(),
            verbose_dates: false,
            confirm_pick_or_revert: false,
            allow_modifying_pushed_commits: false,
            auto_fetch_inactive_repositories: false,
            skip_sync_confirmation: false,
            sync_order: crate::remotes::SyncOrder::default(),
            log_level: crate::logging::Level::default(),
            show_toolbar: true,
            show_output_panel: false,
            proxy: ProxySettings::default(),
            changes_group_directories: false,
            separate_working_tree_and_index: false,
            changes_scope: ChangesScope::All,
            show_submodule_files: false,
            show_subdirectory_files: true,
            show_unversioned_files: true,
            show_ignored_files: false,
            show_unchanged_files: false,
            show_assume_unchanged_files: false,
            show_skip_worktree_files: false,
            show_rename_source: false,
            diff_side_by_side: false,
            diff_compact: false,
            diff_show_line_endings: false,
            diff_ignore_whitespace: false,
            journal_show_incoming: true,
            journal_show_rewritten: false,
            journal_show_recyclable: false,
            journal_show_common: true,
            journal_show_branch_labels: true,
            journal_show_author_avatar: false,
            journal_column_author: true,
            journal_column_date: true,
            journal_column_hash: true,
            show_commit_token_usage: true,
            check_for_updates_automatically: false,
            include_prerelease_updates: false,
            skipped_update_version: String::new(),
            last_update_check_unix: 0,
            clone_parent_directory: String::new(),
            review_board_list_height: None,
            hosting_servers: Vec::new(),
            shortcuts: ShortcutBindings::default(),
        }
    }
}

impl Preferences {
    pub const DEFAULT_GIT_TIMEOUT_SECONDS: u16 = 15;
    pub const GIT_TIMEOUT_RANGE: std::ops::RangeInclusive<u16> = 5..=300;

    pub fn git_timeout(&self) -> std::time::Duration {
        std::time::Duration::from_secs(u64::from(self.git_timeout_seconds.clamp(
            *Self::GIT_TIMEOUT_RANGE.start(),
            *Self::GIT_TIMEOUT_RANGE.end(),
        )))
    }

    pub(crate) fn shows_index_files(&self) -> bool {
        self.show_unchanged_files
            || self.show_assume_unchanged_files
            || self.show_skip_worktree_files
    }

    pub(crate) fn shows_index_entry(&self, flags: crate::git::index_files::IndexFlags) -> bool {
        (self.show_unchanged_files && flags == Default::default())
            || (self.show_assume_unchanged_files && flags.assume_unchanged)
            || (self.show_skip_worktree_files && flags.skip_worktree)
    }
}

impl Preferences {
    pub fn commit_date(&self, raw: &str) -> String {
        self.commit_date_at(raw, Local::now())
    }

    pub fn commit_date_at<Tz: TimeZone>(&self, raw: &str, now: DateTime<Tz>) -> String
    where
        Tz::Offset: std::fmt::Display,
    {
        let Ok(date) = DateTime::parse_from_rfc3339(raw) else {
            return raw.to_owned();
        };
        let date = date.with_timezone(&now.timezone());
        let days = now
            .date_naive()
            .signed_duration_since(date.date_naive())
            .num_days();
        let day = match (self.verbose_dates, days) {
            (true, 0) => crate::i18n::tr_msg("Today"),
            (true, 1) => crate::i18n::tr_msg("Yesterday"),
            _ => date.format(self.date_format.pattern()).to_string(),
        };
        format!("{day} {}", date.format(self.time_format.pattern()))
    }

    pub fn date_example(&self) -> String {
        Local::now().format(self.date_format.pattern()).to_string()
    }

    pub fn time_example(&self) -> String {
        Local::now().format(self.time_format.pattern()).to_string()
    }
}

#[cfg(test)]
mod tests;
