//! Safe, locale-independent parser and formatter for `git clone --progress` output.
use crate::i18n::{tr_args, tr_msg};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloneProgress {
    EnumeratingObjects {
        count: u64,
    },
    CountingObjects {
        percent: u8,
        done: u64,
        total: u64,
    },
    CompressingObjects {
        percent: u8,
        done: u64,
        total: u64,
    },
    ReceivingObjects {
        percent: u8,
        done: u64,
        total: u64,
        transfer: Option<String>,
    },
    ResolvingDeltas {
        percent: u8,
        done: u64,
        total: u64,
    },
    UpdatingFiles {
        percent: u8,
        done: u64,
        total: u64,
    },
    FilteringContent {
        percent: u8,
        done: u64,
        total: u64,
        transfer: Option<String>,
    },
    CheckingOutSubmodules,
    OpeningRepository,
}

impl CloneProgress {
    pub fn status_text(&self) -> String {
        match self {
            Self::EnumeratingObjects { count } => tr_args(
                "Cloning repository… Enumerating objects: %{count}",
                &[("count", &count.to_string())],
            ),
            Self::CountingObjects {
                percent,
                done,
                total,
            } => format_counts(
                "Cloning repository… Counting objects: %{percent}% (%{done}/%{total})",
                *percent,
                *done,
                *total,
            ),
            Self::CompressingObjects {
                percent,
                done,
                total,
            } => format_counts(
                "Cloning repository… Compressing objects: %{percent}% (%{done}/%{total})",
                *percent,
                *done,
                *total,
            ),
            Self::ReceivingObjects {
                percent,
                done,
                total,
                transfer: None,
            } => format_counts(
                "Cloning repository… Receiving objects: %{percent}% (%{done}/%{total})",
                *percent,
                *done,
                *total,
            ),
            Self::ReceivingObjects {
                percent,
                done,
                total,
                transfer: Some(transfer),
            } => format_counts_with_transfer(
                "Cloning repository… Receiving objects: %{percent}% (%{done}/%{total}), %{transfer}",
                *percent,
                *done,
                *total,
                transfer,
            ),
            Self::ResolvingDeltas {
                percent,
                done,
                total,
            } => format_counts(
                "Cloning repository… Resolving deltas: %{percent}% (%{done}/%{total})",
                *percent,
                *done,
                *total,
            ),
            Self::UpdatingFiles {
                percent,
                done,
                total,
            } => format_counts(
                "Cloning repository… Updating files: %{percent}% (%{done}/%{total})",
                *percent,
                *done,
                *total,
            ),
            Self::FilteringContent {
                percent,
                done,
                total,
                transfer: None,
            } => format_counts(
                "Cloning repository… Filtering content: %{percent}% (%{done}/%{total})",
                *percent,
                *done,
                *total,
            ),
            Self::FilteringContent {
                percent,
                done,
                total,
                transfer: Some(transfer),
            } => format_counts_with_transfer(
                "Cloning repository… Filtering content: %{percent}% (%{done}/%{total}), %{transfer}",
                *percent,
                *done,
                *total,
                transfer,
            ),
            Self::CheckingOutSubmodules => tr_msg("Cloning repository… Checking out submodules…"),
            Self::OpeningRepository => tr_msg("Cloning repository… Opening repository…"),
        }
    }
}

fn format_counts(key: &str, percent: u8, done: u64, total: u64) -> String {
    let percent = percent.to_string();
    let done = done.to_string();
    let total = total.to_string();
    tr_args(
        key,
        &[("percent", &percent), ("done", &done), ("total", &total)],
    )
}

fn format_counts_with_transfer(
    key: &str,
    percent: u8,
    done: u64,
    total: u64,
    transfer: &str,
) -> String {
    let percent = percent.to_string();
    let done = done.to_string();
    let total = total.to_string();
    tr_args(
        key,
        &[
            ("percent", &percent),
            ("done", &done),
            ("total", &total),
            ("transfer", transfer),
        ],
    )
}

/// Parse a single `\r`- or `\n`-delimited stderr line from `git clone --progress`.
///
/// Only structured phase/counter metrics are extracted; URLs, paths, server
/// banners and arbitrary text are never echoed into the returned progress.
pub fn parse_clone_progress_line(line: &str) -> Option<CloneProgress> {
    let cleaned = strip_terminal_escapes(line);
    let mut text = cleaned.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(rest) = text.strip_prefix("remote:") {
        text = rest.trim();
    }
    if text.starts_with("Submodule '") || text.starts_with("Submodule path '") {
        return Some(CloneProgress::CheckingOutSubmodules);
    }
    text = text
        .strip_suffix(", done.")
        .or_else(|| text.strip_suffix(", done"))
        .or_else(|| text.strip_suffix("done."))
        .unwrap_or(text)
        .trim();

    if let Some(rest) = text.strip_prefix("Enumerating objects:") {
        let count = rest.trim().parse::<u64>().ok()?;
        return Some(CloneProgress::EnumeratingObjects { count });
    }
    if let Some(rest) = text.strip_prefix("Counting objects:") {
        let (percent, done, total, _) = parse_phase_counts(rest)?;
        return Some(CloneProgress::CountingObjects {
            percent,
            done,
            total,
        });
    }
    if let Some(rest) = text.strip_prefix("Compressing objects:") {
        let (percent, done, total, _) = parse_phase_counts(rest)?;
        return Some(CloneProgress::CompressingObjects {
            percent,
            done,
            total,
        });
    }
    if let Some(rest) = text.strip_prefix("Receiving objects:") {
        let (percent, done, total, transfer) = parse_phase_counts(rest)?;
        return Some(CloneProgress::ReceivingObjects {
            percent,
            done,
            total,
            transfer,
        });
    }
    if let Some(rest) = text.strip_prefix("Resolving deltas:") {
        let (percent, done, total, _) = parse_phase_counts(rest)?;
        return Some(CloneProgress::ResolvingDeltas {
            percent,
            done,
            total,
        });
    }
    if let Some(rest) = text
        .strip_prefix("Updating files:")
        .or_else(|| text.strip_prefix("Checking out files:"))
    {
        let (percent, done, total, _) = parse_phase_counts(rest)?;
        return Some(CloneProgress::UpdatingFiles {
            percent,
            done,
            total,
        });
    }
    if let Some(rest) = text.strip_prefix("Filtering content:") {
        let (percent, done, total, transfer) = parse_phase_counts(rest)?;
        return Some(CloneProgress::FilteringContent {
            percent,
            done,
            total,
            transfer,
        });
    }
    None
}

fn parse_phase_counts(rest: &str) -> Option<(u8, u64, u64, Option<String>)> {
    let rest = rest.trim();
    let (percent_part, after_percent) = rest.split_once('%')?;
    let percent = percent_part.trim().parse::<u8>().ok()?;
    if percent > 100 {
        return None;
    }
    let after_open = after_percent.trim_start().strip_prefix('(')?;
    let (counts, tail) = after_open.split_once(')')?;
    let (done_part, total_part) = counts.split_once('/')?;
    let done = done_part.trim().parse::<u64>().ok()?;
    let total = total_part.trim().parse::<u64>().ok()?;
    let transfer = tail
        .trim()
        .strip_prefix(',')
        .and_then(|raw| sanitize_transfer_detail(raw.trim()));
    Some((percent, done, total, transfer))
}

fn sanitize_transfer_detail(raw: &str) -> Option<String> {
    let raw = raw
        .strip_suffix(", done.")
        .or_else(|| raw.strip_suffix(", done"))
        .unwrap_or(raw)
        .trim();
    if raw.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    for segment in raw.split('|') {
        if parts.len() >= 2 {
            return None;
        }
        let mut tokens = segment.split_whitespace();
        let amount = tokens.next()?;
        let unit = tokens.next()?;
        if tokens.next().is_some() || !is_decimal_number(amount) || !is_transfer_unit(unit) {
            return None;
        }
        parts.push(format!("{amount} {unit}"));
    }
    (!parts.is_empty()).then(|| parts.join(" | "))
}

fn is_decimal_number(value: &str) -> bool {
    if value.is_empty() || value.len() > 16 {
        return false;
    }
    let mut dots = 0u8;
    let mut digits = 0usize;
    for byte in value.bytes() {
        if byte.is_ascii_digit() {
            digits += 1;
        } else if byte == b'.' && dots == 0 {
            dots += 1;
        } else {
            return false;
        }
    }
    digits > 0
}

fn is_transfer_unit(unit: &str) -> bool {
    matches!(
        unit,
        "byte"
            | "bytes"
            | "B"
            | "KiB"
            | "MiB"
            | "GiB"
            | "TiB"
            | "KB"
            | "MB"
            | "GB"
            | "TB"
            | "bytes/s"
            | "B/s"
            | "KiB/s"
            | "MiB/s"
            | "GiB/s"
            | "TiB/s"
            | "KB/s"
            | "MB/s"
            | "GB/s"
            | "TB/s"
    )
}

fn strip_terminal_escapes(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
            continue;
        }
        if !ch.is_control() || ch == '\t' {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests;
