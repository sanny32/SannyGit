use crate::{
    app::SannyGitApp,
    models::RefKind,
    ui::controls::{
        icons::Icon,
        popup_menu::{self, Entry},
    },
};
use eframe::egui::Ui;

#[derive(Clone)]
enum Action {
    RevealCommit,
    Auxiliary(Option<String>),
    ToggleRefFilter(String),
    ClearRefFilter,
    More,
    Incoming,
    Rewritten,
    Recyclable,
    Common,
    Labels,
    Author,
    Date,
    Hash,
    Avatar,
    Unavailable,
}

pub(super) fn show(ui: &mut Ui, app: &mut SannyGitApp) {
    if let Some(action) = popup_menu::button(ui, Icon::List, "View options", || entries(app)) {
        apply(app, action);
    }
}

fn entries(app: &SannyGitApp) -> Vec<Entry<Action>> {
    let history = &app.workspace.history;
    let not_scoped_log = history.ref_name().is_none();
    let current =
        !history.history_all_branches && not_scoped_log && history.selected_refs.is_empty();
    let preferences = &app.settings.preferences;
    let more = app.history_can_load_more();
    let more_help = if more {
        "Load up to 500 more commits from the same snapshot. Search covers loaded commits only."
    } else if app.history_at_limit() {
        "The 10,000-commit safety limit is reached. Search covers loaded commits only."
    } else {
        "No more history is available yet; wait for loading or use Reload."
    };
    let filter = |label, checked, action, help| {
        Entry::item(label, current, action)
            .checked(checked)
            .help(if current {
                help
            } else {
                "These filters apply to the current branch."
            })
    };
    let toggle = |label, checked, action| Entry::item(label, true, action).checked(checked);
    let columns = vec![
        toggle("Author", preferences.journal_column_author, Action::Author),
        toggle("Date", preferences.journal_column_date, Action::Date),
        toggle("Hash", preferences.journal_column_hash, Action::Hash),
    ];

    vec![
        Entry::item(
            "Reveal Commit…",
            !app.blocks_reads() && !history.commits.is_empty(),
            Action::RevealCommit,
        )
        .help("Jump to a commit by hash, branch, or tag (Ctrl+G)."),
        Entry::Separator,
        Entry::submenu("Show Auxiliary Branch", auxiliary(app, current)),
        Entry::submenu("Filter by Refs", ref_filter_entries(app, not_scoped_log)),
        Entry::item("Show More Commits (Temporarily)", more, Action::More).help(more_help),
        Entry::Separator,
        filter("Show Incoming Commits", preferences.journal_show_incoming, Action::Incoming,
            "Include commits from the upstream that are not on this branch."),
        filter("Show Rewritten Behind Commits", preferences.journal_show_rewritten, Action::Rewritten,
            "Include recent commits replaced by rebase or amend."),
        Entry::item("Show Recyclable Commits", not_scoped_log, Action::Recyclable)
            .checked(preferences.journal_show_recyclable)
            .help("Include unreachable commits from reflogs that are no longer on any branch or tag."),
        filter("Show Common Commits", preferences.journal_show_common, Action::Common,
            "Also show commits shared with the other branches. The current branch alone stays complete."),
        toggle("Show Branch Labels", preferences.journal_show_branch_labels, Action::Labels)
            .help("Draw branch and tag names before the commit message."),
        Entry::Separator,
        Entry::submenu("Columns", columns),
        toggle("Author Avatar", preferences.journal_show_author_avatar, Action::Avatar)
            .help("Show a colored initial in the Author column."),
    ]
}

fn auxiliary(app: &SannyGitApp, current: bool) -> Vec<Entry<Action>> {
    if !current {
        return vec![Entry::item(
            "These filters apply to the current branch.",
            false,
            Action::Unavailable,
        )];
    }
    let choices = auxiliary_choices(app);
    let choice = app.workspace.history.auxiliary_branch.as_deref();
    let mut entries =
        vec![Entry::item("None", true, Action::Auxiliary(None)).checked(choice.is_none())];
    let branch = |label, full: String| Entry::Item {
        label,
        enabled: true,
        checked: choice == Some(full.as_str()),
        action: Action::Auxiliary(Some(full)),
        help: String::new(),
        shortcut: None,
    };
    if let Some(full) = choice {
        if !choices.iter().any(|(_, name)| name == full) {
            let label = full
                .strip_prefix("refs/heads/")
                .or_else(|| full.strip_prefix("refs/remotes/"))
                .unwrap_or(full);
            entries.push(branch(label.to_owned(), full.to_owned()));
        }
    }
    if choices.is_empty() {
        entries.push(Entry::item("No other branches", false, Action::Unavailable));
    }
    entries.extend(choices.into_iter().map(|(label, full)| branch(label, full)));
    entries
}

fn auxiliary_choices(app: &SannyGitApp) -> Vec<(String, String)> {
    let mut choices: Vec<_> = app
        .branches
        .entries
        .iter()
        .filter(|entry| {
            !entry.current && matches!(entry.kind, RefKind::Local | RefKind::Remote | RefKind::Tag)
        })
        .map(|entry| (entry.name.clone(), entry.full_name.clone()))
        .collect();
    choices.sort_by(|left, right| left.0.cmp(&right.0));
    choices
}

fn ref_filter_entries(app: &SannyGitApp, allowed: bool) -> Vec<Entry<Action>> {
    if !allowed {
        return vec![Entry::item(
            "Ref filters are unavailable in single-ref or file logs.",
            false,
            Action::Unavailable,
        )];
    }
    let selected = &app.workspace.history.selected_refs;
    let mut entries = vec![
        Entry::item(
            "Clear Ref Filter",
            !selected.is_empty(),
            Action::ClearRefFilter,
        ),
        Entry::Separator,
    ];
    let mut refs: Vec<_> = app
        .branches
        .entries
        .iter()
        .map(|entry| (entry.name.clone(), entry.full_name.clone()))
        .collect();
    refs.sort_by(|left, right| left.0.cmp(&right.0));
    if refs.is_empty() {
        entries.push(Entry::item(
            "No branches or tags",
            false,
            Action::Unavailable,
        ));
    } else {
        for (label, full) in refs {
            let checked = selected.iter().any(|r| r == &full);
            entries.push(Entry::Item {
                label,
                enabled: true,
                checked,
                action: Action::ToggleRefFilter(full),
                help: String::new(),
                shortcut: None,
            });
        }
    }
    entries
}

fn apply(app: &mut SannyGitApp, action: Action) {
    match action {
        Action::RevealCommit => app.open_reveal_commit(),
        Action::Auxiliary(branch) => app.set_journal_comparison_ref(branch),
        Action::ToggleRefFilter(full_name) => app.toggle_journal_ref_filter(full_name),
        Action::ClearRefFilter => app.clear_journal_ref_filter(),
        Action::More => app.load_more_history(),
        Action::Incoming => {
            app.settings.preferences.journal_show_incoming ^= true;
            app.reload_history();
        }
        Action::Rewritten => {
            app.settings.preferences.journal_show_rewritten ^= true;
            app.reload_history();
        }
        Action::Recyclable => {
            app.settings.preferences.journal_show_recyclable ^= true;
            app.reload_history();
        }
        Action::Common => {
            app.settings.preferences.journal_show_common ^= true;
            app.reload_history();
        }
        Action::Labels => app.settings.preferences.journal_show_branch_labels ^= true,
        Action::Author => app.settings.preferences.journal_column_author ^= true,
        Action::Date => app.settings.preferences.journal_column_date ^= true,
        Action::Hash => app.settings.preferences.journal_column_hash ^= true,
        Action::Avatar => app.settings.preferences.journal_show_author_avatar ^= true,
        Action::Unavailable => {}
    }
}
