use crate::{
    app::SannyGitApp, models::RefKind, ui::controls::menu_rows,
    ui::controls::tooltips::TooltipResponse,
};
use eframe::egui::Ui;

pub(super) fn show(ui: &mut Ui, app: &mut SannyGitApp, history_window: bool) {
    let current =
        !app.workspace.history.history_all_branches && app.workspace.history.ref_name().is_none();
    crate::ui::controls::icons::menu(
        ui,
        crate::ui::controls::icons::Icon::List,
        "View options",
        |ui| {
            ui.set_min_width(300.0);
            menu_rows::metrics(ui);
            auxiliary(ui, app, current);
            more(ui, app);
            menu_rows::separator(ui);
            walk_flags(ui, app, current);
            menu_rows::separator(ui);
            columns(ui, app, history_window);
            let mut avatar = app.settings.preferences.journal_show_author_avatar;
            if checkbox(
                ui,
                &mut avatar,
                "Author Avatar",
                true,
                "Show a colored initial in the Author column.",
            ) {
                app.settings.preferences.journal_show_author_avatar = avatar;
            }
        },
    );
}

fn auxiliary(ui: &mut Ui, app: &mut SannyGitApp, current: bool) {
    let choices = auxiliary_choices(app);
    let mut choice = app.workspace.history.auxiliary_branch.clone();
    let mut changed = false;
    menu_rows::submenu(ui, &crate::i18n::tr_msg("Show Auxiliary Branch"), |ui| {
        ui.set_min_width(220.0);
        if !current {
            let _ = menu_rows::row(
                ui,
                &crate::i18n::tr_msg("These filters apply to the current branch."),
                false,
                false,
                None,
            );
            return;
        }
        if menu_rows::row(
            ui,
            &crate::i18n::tr_msg("None"),
            true,
            choice.is_none(),
            None,
        )
        .clicked()
            && choice.is_some()
        {
            choice = None;
            changed = true;
            ui.close();
        }
        if let Some(full) = choice.clone() {
            if !choices.iter().any(|(_, name)| name == &full) {
                let label = full
                    .strip_prefix("refs/heads/")
                    .or_else(|| full.strip_prefix("refs/remotes/"))
                    .unwrap_or(full.as_str())
                    .to_owned();
                let _ = menu_rows::row(ui, &label, true, true, None);
            }
        }
        if choices.is_empty() {
            let _ = menu_rows::row(
                ui,
                &crate::i18n::tr_msg("No other branches"),
                false,
                false,
                None,
            );
        }
        for (name, full) in &choices {
            let selected = choice.as_deref() == Some(full.as_str());
            if menu_rows::row(ui, name, true, selected, None).clicked() && !selected {
                choice = Some(full.clone());
                changed = true;
                ui.close();
            }
        }
    });
    if changed {
        app.workspace.history.auxiliary_branch = choice;
        app.reload_history();
    }
}

fn auxiliary_choices(app: &SannyGitApp) -> Vec<(String, String)> {
    let mut choices: Vec<_> = app
        .branches
        .entries
        .iter()
        .filter(|entry| !entry.current && matches!(entry.kind, RefKind::Local | RefKind::Remote))
        .map(|entry| (entry.name.clone(), entry.full_name.clone()))
        .collect();
    choices.sort_by(|left, right| left.0.cmp(&right.0));
    choices
}

fn more(ui: &mut Ui, app: &mut SannyGitApp) {
    let enabled = app.history_can_load_more();
    let response = menu_rows::row(
        ui,
        &crate::i18n::tr_msg("Show More Commits (Temporarily)"),
        enabled,
        false,
        None,
    );
    let help = if enabled {
        "Load up to 500 more commits from the same snapshot. Search covers loaded commits only."
    } else if app.history_at_limit() {
        "The 10,000-commit safety limit is reached. Search covers loaded commits only."
    } else {
        "No more history is available yet; wait for loading or use Reload."
    };
    let response = if enabled {
        response.help_text(crate::i18n::tr_msg(help))
    } else {
        response.disabled_help_text(crate::i18n::tr_msg(help))
    };
    if response.clicked() {
        app.load_more_history();
        ui.close();
    }
}

fn walk_flags(ui: &mut Ui, app: &mut SannyGitApp, current: bool) {
    let mut incoming = app.settings.preferences.journal_show_incoming;
    if checkbox(
        ui,
        &mut incoming,
        "Show Incoming Commits",
        current,
        "Include commits from the upstream that are not on this branch.",
    ) {
        app.settings.preferences.journal_show_incoming = incoming;
        app.reload_history();
    }
    let mut rewritten = app.settings.preferences.journal_show_rewritten;
    if checkbox(
        ui,
        &mut rewritten,
        "Show Rewritten Behind Commits",
        current,
        "Include recent commits replaced by rebase or amend.",
    ) {
        app.settings.preferences.journal_show_rewritten = rewritten;
        app.reload_history();
    }
    let mut common = app.settings.preferences.journal_show_common;
    if checkbox(
        ui,
        &mut common,
        "Show Common Commits",
        current,
        "Also show commits shared with the other branches. The current branch alone stays complete.",
    ) {
        app.settings.preferences.journal_show_common = common;
        app.reload_history();
    }
    let mut labels = app.settings.preferences.journal_show_branch_labels;
    if checkbox(
        ui,
        &mut labels,
        "Show Branch Labels",
        true,
        "Draw branch and tag names before the commit message.",
    ) {
        app.settings.preferences.journal_show_branch_labels = labels;
    }
}

fn columns(ui: &mut Ui, app: &mut SannyGitApp, history_window: bool) {
    let mut author = app.settings.preferences.journal_column_author;
    let mut date = app.settings.preferences.journal_column_date;
    let mut hash = app.settings.preferences.journal_column_hash;
    menu_rows::submenu(ui, &crate::i18n::tr_msg("Columns"), |ui| {
        ui.set_min_width(140.0);
        if checkbox(ui, &mut author, "Author", true, "") {
            app.settings.preferences.journal_column_author = author;
        }
        if checkbox(ui, &mut date, "Date", true, "") {
            app.settings.preferences.journal_column_date = date;
        }
        if !history_window && checkbox(ui, &mut hash, "Hash", true, "") {
            app.settings.preferences.journal_column_hash = hash;
        }
    });
}

fn checkbox(ui: &mut Ui, value: &mut bool, label: &str, enabled: bool, help: &str) -> bool {
    let response = menu_rows::row(ui, &crate::i18n::tr_msg(label), enabled, *value, None);
    let response = if help.is_empty() {
        response
    } else if enabled {
        response.help_text(crate::i18n::tr_msg(help))
    } else {
        response.disabled_help_text(crate::i18n::tr_msg(
            "These filters apply to the current branch.",
        ))
    };
    let toggled = enabled && response.clicked();
    if toggled {
        *value = !*value;
    }
    toggled
}
