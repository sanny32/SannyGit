use super::controls::tooltips::{HelpBlock, HelpCard, HelpSpan, HelpTone, HelpValue};
use crate::tracking::Status;

/// Upstream tooltip for the repository row and the status bar.
pub(super) fn card(
    status: Option<&Status>,
    error: bool,
    checked: bool,
    checking: bool,
) -> HelpCard {
    let mut card = match status {
        Some(status) => status_card(status),
        None => HelpCard {
            title: crate::i18n::tr_msg("Checking upstream status…"),
            ..HelpCard::default()
        },
    };
    if error {
        card.notes.push(crate::i18n::tr_msg(
            "Counts use the last fetched refs; retry with Fetch.",
        ));
    } else if !checked {
        card.notes.push(crate::i18n::tr_msg(
            "Remote not checked yet. Counts use cached refs; use Fetch or enable automatic fetch.",
        ));
    }
    if checking {
        card.notes.push(crate::i18n::tr_msg("Checking remote…"));
    }
    card
}

fn status_card(status: &Status) -> HelpCard {
    let Some(upstream) = status.upstream.as_deref() else {
        return HelpCard {
            title: crate::i18n::tr_msg(
                "No upstream branch. Select ‘Set as upstream’ when pushing to track a remote branch.",
            ),
            ..HelpCard::default()
        };
    };
    let mut blocks = vec![HelpBlock::field(
        crate::i18n::tr_msg("Upstream"),
        HelpValue::Plain(upstream.to_owned()),
        0,
    )];
    match (status.ahead, status.behind) {
        (Some(ahead), Some(behind)) => {
            blocks.push(HelpBlock::field(
                crate::i18n::tr_msg("Push"),
                HelpValue::Plain(count_line(ahead, status.outgoing_files)),
                1,
            ));
            blocks.push(HelpBlock::field(
                crate::i18n::tr_msg("Pull"),
                HelpValue::Plain(count_line(behind, status.incoming_files)),
                1,
            ));
        }
        _ => blocks.push(HelpBlock::text(
            crate::i18n::tr_msg(
                "Upstream is missing or unavailable; push/pull counts are unknown.",
            ),
            1,
        )),
    }
    HelpCard {
        blocks,
        ..HelpCard::default()
    }
}

fn count_line(commits: u64, files: Option<usize>) -> String {
    let files = files
        .map(|count| count.to_string())
        .unwrap_or_else(|| "unknown".into());
    format!("{commits} commits, {files} files")
}

pub(in crate::ui) fn ahead_behind(ahead: usize, behind: usize) -> HelpValue {
    if ahead == 0 && behind == 0 {
        return HelpValue::Plain(format!("✓ {}", crate::i18n::tr_msg("Up to date")));
    }
    let tone = |count: usize, active: HelpTone| {
        if count == 0 {
            HelpTone::Muted
        } else {
            active
        }
    };
    HelpValue::Spans(vec![
        HelpSpan::new(format!("↑{ahead}"), tone(ahead, HelpTone::Outgoing)),
        HelpSpan::new("  ", HelpTone::Muted),
        HelpSpan::new(format!("↓{behind}"), tone(behind, HelpTone::Incoming)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status_with_counts() -> Status {
        Status {
            upstream: Some("origin/main".into()),
            ahead: Some(1),
            behind: Some(2),
            outgoing_files: Some(3),
            incoming_files: Some(4),
            ..Status::default()
        }
    }

    fn labels(card: &HelpCard) -> Vec<&str> {
        card.blocks
            .iter()
            .filter_map(|block| match block {
                HelpBlock::Field { label, .. } => Some(label.as_str()),
                HelpBlock::Text { .. } => None,
            })
            .collect()
    }

    #[test]
    fn counted_upstream_splits_the_remote_from_push_and_pull() {
        let card = card(Some(&status_with_counts()), false, true, false);
        assert!(card.title.is_empty());
        assert_eq!(labels(&card), ["Upstream", "Push", "Pull"]);
        assert!(card.contains("origin/main"));
        assert!(card.contains("1 commits, 3 files"));
        assert!(card.contains("2 commits, 4 files"));
        let groups: Vec<u8> = card.blocks.iter().map(HelpBlock::group).collect();
        assert_eq!(groups, [0, 1, 1]);
        assert!(card.notes.is_empty());
    }

    #[test]
    fn missing_counts_stay_with_the_upstream_name() {
        let status = Status {
            upstream: Some("origin/main".into()),
            ..Status::default()
        };
        let card = card(Some(&status), false, true, false);
        assert!(card.contains("origin/main"));
        assert!(card.contains("push/pull counts are unknown"));
        assert!(!card.contains("Push"));
    }

    #[test]
    fn unchecked_remote_is_a_separate_note() {
        let card = card(Some(&status_with_counts()), false, false, true);
        assert_eq!(card.notes.len(), 2);
        assert!(card.notes[0].contains("Remote not checked yet"));
        assert!(card.notes[1].contains("Checking remote"));
    }
}
