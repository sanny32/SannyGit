//! Bounded, thread-safe live output log of executed Git commands.
use std::{
    collections::VecDeque,
    sync::{Mutex, OnceLock},
};

const MAX_ENTRIES: usize = 300;
const MAX_DETAILS_BYTES: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputOutcome {
    Ok,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputEntry {
    pub sequence: u64,
    pub timestamp: String,
    pub repo: String,
    pub command: String,
    pub outcome: OutputOutcome,
    pub duration_ms: u128,
    pub details: String,
}

struct OutputStore {
    next_sequence: u64,
    entries: VecDeque<OutputEntry>,
}

fn store() -> &'static Mutex<OutputStore> {
    static STORE: OnceLock<Mutex<OutputStore>> = OnceLock::new();
    STORE.get_or_init(|| {
        Mutex::new(OutputStore {
            next_sequence: 1,
            entries: VecDeque::with_capacity(64),
        })
    })
}

pub(crate) fn record(
    repo: &str,
    command: &str,
    outcome: OutputOutcome,
    duration_ms: u128,
    details: &str,
) {
    let trimmed = details.trim();
    let bounded = if trimmed.len() > MAX_DETAILS_BYTES {
        let end = trimmed.floor_char_boundary(MAX_DETAILS_BYTES);
        format!("{}…", &trimmed[..end])
    } else {
        trimmed.to_owned()
    };
    let timestamp = current_hms();
    if let Ok(mut guard) = store().lock() {
        let sequence = guard.next_sequence;
        guard.next_sequence = sequence.wrapping_add(1);
        if guard.entries.len() >= MAX_ENTRIES {
            guard.entries.pop_front();
        }
        guard.entries.push_back(OutputEntry {
            sequence,
            timestamp,
            repo: repo.to_owned(),
            command: command.to_owned(),
            outcome,
            duration_ms,
            details: bounded,
        });
    }
}

pub fn entries() -> Vec<OutputEntry> {
    store()
        .lock()
        .map(|guard| guard.entries.iter().cloned().collect())
        .unwrap_or_default()
}

pub fn is_empty() -> bool {
    store()
        .lock()
        .map(|guard| guard.entries.is_empty())
        .unwrap_or(true)
}

pub fn clear() {
    if let Ok(mut guard) = store().lock() {
        guard.entries.clear();
    }
}

fn current_hms() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
        % 86_400;
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::{ProxyMode, ProxySettings};

    #[test]
    fn records_bounds_and_clears_git_output_entries() {
        clear();
        assert!(is_empty());
        let long = "x".repeat(MAX_DETAILS_BYTES + 50);
        record("/repo", "git status", OutputOutcome::Ok, 12, "");
        record("/repo", "git fetch", OutputOutcome::Error, 45, &long);
        let list = entries();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].command, "git status");
        assert_eq!(list[0].outcome, OutputOutcome::Ok);
        assert_eq!(list[1].outcome, OutputOutcome::Error);
        assert!(list[1].details.ends_with('…'));
        assert!(list[1].details.len() <= MAX_DETAILS_BYTES + 4);
        clear();
        assert!(is_empty());
    }

    #[test]
    fn proxy_validation_and_obsolete_repository_detection_work() {
        let valid = ProxySettings {
            mode: ProxyMode::Manual,
            http_proxy: "http://proxy.local:8080".into(),
            https_proxy: "socks5h://127.0.0.1:1080".into(),
            no_proxy: "localhost,127.0.0.1".into(),
        };
        assert!(valid.validate().is_ok());

        let invalid = ProxySettings {
            mode: ProxyMode::Manual,
            http_proxy: "ftp://bad-scheme".into(),
            https_proxy: String::new(),
            no_proxy: String::new(),
        };
        assert!(invalid.validate().is_err());

        let missing = std::env::temp_dir().join("sannygit-nonexistent-repo-check-99999");
        assert!(crate::repository::is_obsolete(&missing));
        let repo = crate::test_support::TempRepo::new();
        assert!(!crate::repository::is_obsolete(&repo.0));
    }
}
