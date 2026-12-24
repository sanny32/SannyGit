use crate::{
    app::{RepositoryJob, SannyGitApp},
    menu::MenuAction,
    ui::controls::popup_menu,
};
use eframe::egui::Ui;

#[derive(Clone)]
pub(super) enum GroupAction {
    Add,
    MoveUp(String),
    MoveDown(String),
    Rename(String),
    Delete(String),
}

pub(super) fn group_menu_entries(
    group: &str,
    index: usize,
    count: usize,
    idle: bool,
) -> Vec<popup_menu::Entry<GroupAction>> {
    use popup_menu::Entry as E;
    let busy_help = "Wait for the current operation to finish";
    let move_up = E::item(
        "Move Up",
        idle && index > 0,
        GroupAction::MoveUp(group.to_owned()),
    );
    let move_down = E::item(
        "Move Down",
        idle && index + 1 < count,
        GroupAction::MoveDown(group.to_owned()),
    );
    let rename = E::item("Rename…", idle, GroupAction::Rename(group.to_owned()));
    let delete = E::item("Delete…", idle, GroupAction::Delete(group.to_owned()));
    if idle {
        vec![move_up, move_down, E::Separator, rename, delete]
    } else {
        vec![
            move_up.help(busy_help),
            move_down.help(busy_help),
            E::Separator,
            rename.help(busy_help),
            delete.help(busy_help),
        ]
    }
}

pub(super) fn apply_group_action(app: &mut SannyGitApp, action: GroupAction) {
    match action {
        GroupAction::Add => app.open_add_group(),
        GroupAction::MoveUp(name) => {
            app.move_group(&name, -1);
        }
        GroupAction::MoveDown(name) => {
            app.move_group(&name, 1);
        }
        GroupAction::Rename(name) => app.open_rename_group(name),
        GroupAction::Delete(name) => app.open_delete_group(name),
    }
}

#[derive(Clone)]
pub(super) enum RepositoryAction {
    Open,
    NewWindow,
    Reveal,
    OpenInTerminal,
    OpenInVsCode,
    CopyPath,
    Remove,
    Commit,
    Log,
    Menu(MenuAction),
    MoveTo(Option<String>),
    Favorite,
    Rename,
}

pub(super) fn repository_menu_entries(
    active: bool,
    favorite: bool,
    groups: &[String],
    enabled: &[MenuAction],
) -> Vec<popup_menu::Entry<Option<RepositoryAction>>> {
    use popup_menu::Entry as E;
    let idle = enabled.contains(&MenuAction::NewWindow);
    let item = |label, available, action| E::item(label, available, Some(action));
    let reveal = if cfg!(target_os = "macos") {
        "Reveal in Finder"
    } else if cfg!(target_os = "windows") {
        "Show in Explorer"
    } else {
        "Show in File Manager"
    };
    let mut entries = vec![
        item("Open Repository", !active, RepositoryAction::Open),
        item(
            "Open Repository in New Window",
            idle || !active,
            RepositoryAction::NewWindow,
        ),
        E::submenu(
            "Open",
            vec![
                item(reveal, idle, RepositoryAction::Reveal),
                item("Open in Terminal", idle, RepositoryAction::OpenInTerminal)
                    .help("Wait for the current operation to finish"),
                item("Open in VS Code", idle, RepositoryAction::OpenInVsCode)
                    .help("Wait for the current operation to finish"),
            ],
        ),
        item(
            "Close Repository",
            active && enabled.contains(&MenuAction::CloseRepository),
            RepositoryAction::Menu(MenuAction::CloseRepository),
        ),
        E::Separator,
        item("Commit…", active && idle, RepositoryAction::Commit),
        item(
            "Log",
            active && enabled.contains(&MenuAction::ReloadHistory),
            RepositoryAction::Log,
        ),
    ];
    for (label, command) in [
        ("Pull…", MenuAction::Pull),
        ("Push", MenuAction::Push),
        ("Synchronize…", MenuAction::Synchronize),
    ] {
        entries.push(item(
            label,
            active && enabled.contains(&command),
            RepositoryAction::Menu(command),
        ));
    }
    entries.extend([
        E::Separator,
        item(
            "Refresh",
            active && enabled.contains(&MenuAction::Refresh),
            RepositoryAction::Menu(MenuAction::Refresh),
        ),
        E::Separator,
        E::submenu(
            "Move To",
            std::iter::once(E::item(
                "Ungrouped",
                true,
                Some(RepositoryAction::MoveTo(None)),
            ))
            .chain(groups.iter().map(|group| {
                E::item(
                    group,
                    true,
                    Some(RepositoryAction::MoveTo(Some(group.clone()))),
                )
            }))
            .collect(),
        ),
        item(
            if favorite {
                "Unmark as Favorite"
            } else {
                "Mark as Favorite"
            },
            true,
            RepositoryAction::Favorite,
        ),
        item("Rename…", idle, RepositoryAction::Rename)
            .help("Wait for the current operation to finish"),
        item("Remove…", idle, RepositoryAction::Remove),
        E::Separator,
        item("Copy Path", true, RepositoryAction::CopyPath),
        E::Separator,
        item(
            "Settings…",
            active && enabled.contains(&MenuAction::RepositorySettings),
            RepositoryAction::Menu(MenuAction::RepositorySettings),
        ),
    ]);
    entries
}

pub(super) fn apply_repository_action(
    app: &mut SannyGitApp,
    ui: &mut Ui,
    path: String,
    action: RepositoryAction,
) {
    match action {
        RepositoryAction::MoveTo(group) => app.assign_group(&path, group),
        RepositoryAction::Open => app.open_repository(path),
        RepositoryAction::NewWindow => {
            app.run_repository_job(RepositoryJob::NewRepositoryWindow(path))
        }
        RepositoryAction::Reveal => app.run_repository_job(RepositoryJob::Reveal(path)),
        RepositoryAction::OpenInTerminal => {
            app.run_repository_job(RepositoryJob::OpenInTerminal(path))
        }
        RepositoryAction::OpenInVsCode => app.run_repository_job(RepositoryJob::OpenInVsCode(path)),
        RepositoryAction::CopyPath => {
            ui.ctx()
                .copy_text(crate::repository::native_path_string(std::path::Path::new(
                    &path,
                )))
        }
        RepositoryAction::Remove => app.request_remove_repository(path),
        RepositoryAction::Commit => ui
            .ctx()
            .memory_mut(|memory| memory.request_focus(eframe::egui::Id::unique("commit.message"))),
        RepositoryAction::Log => {
            if app
                .repository_list
                .repositories
                .get(app.repository_list.selected_repository)
                .is_some_and(|repository| crate::repository::same_path(&repository.path, &path))
            {
                app.open_repository_log(ui.ctx());
            }
        }
        RepositoryAction::Menu(action) => {
            if app
                .repository_list
                .repositories
                .get(app.repository_list.selected_repository)
                .is_some_and(|repository| crate::repository::same_path(&repository.path, &path))
            {
                app.handle_menu_action(action, ui.ctx());
            }
        }
        RepositoryAction::Favorite => app.toggle_favorite(&path),
        RepositoryAction::Rename => app.open_rename_repository(path),
    }
}
