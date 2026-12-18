use super::{
    menus::{add_branch_menu, remote_header_menu},
    row::branch_row,
    BranchListCtx, BranchRequest,
};
use crate::{
    models::{BranchRef, RefKind},
    theme::Palette,
    ui::controls::{popup_menu, section_header, tree_indent, tree_step},
};
use eframe::egui::{self, RichText, Ui};

pub(super) fn branch_group(
    ui: &mut Ui,
    refs: &[BranchRef],
    local_tree: Option<&LocalTree<'_>>,
    kind: RefKind,
    ctx: &mut BranchListCtx<'_>,
) -> bool {
    let title = match kind {
        RefKind::Local => "Local Branches",
        RefKind::Remote => "Remote Branches",
        RefKind::Tag => "Tags",
    };
    let localized_title = crate::i18n::tr_msg(title);
    let mut matching: Vec<_> = refs.iter().filter(|r| r.kind == kind).collect();
    if kind == RefKind::Tag {
        matching.sort_by(|left, right| crate::branches::compare_tags_newest_first(left, right));
    }
    if matching.is_empty() && kind != RefKind::Tag {
        return false;
    }
    // Folder groups are top-level sections, so this header keeps only the
    // branches that sit directly under refs/heads.
    let owned = (kind == RefKind::Local && local_tree.is_none())
        .then(|| LocalTree::build(matching.iter().copied()));
    let tree = local_tree.or(owned.as_ref());
    let shown = tree.map_or(matching.len(), |tree| tree.leaves.len());
    if kind == RefKind::Local && shown == 0 {
        return false;
    }
    let mut add_tag_requested = false;
    let group_selected = *ctx.selected_group == Some(kind);
    let group = show_section(
        ui,
        RichText::new(crate::i18n::tr_args(
            "%{title} (%{count})",
            &[("title", &localized_title), ("count", &shown.to_string())],
        ))
        .text_style(eframe::egui::TextStyle::Body),
        title,
        kind == RefKind::Local,
        group_selected,
        ctx.palette,
        |ui| {
            let indent = tree_step(ui);
            if let Some(tree) = tree {
                for branch in &tree.leaves {
                    branch_row(ui, branch, &branch.name, RefKind::Local, indent, ctx);
                }
            } else {
                for branch in &matching {
                    branch_row(ui, branch, &branch.name, kind, indent, ctx);
                }
            }
        },
    );
    if group.header_response.clicked() || group.header_response.secondary_clicked() {
        *ctx.selected_group = Some(kind);
        ctx.selected.clear();
    }
    if kind == RefKind::Remote {
        let names = remote_names(&matching);
        if !names.is_empty() {
            if let Some(action) = popup_menu::context(&group.header_response, ctx.palette, || {
                let remotes: Vec<(String, Option<String>)> = names
                    .iter()
                    .map(|name| {
                        (
                            name.clone(),
                            crate::app::configured_remote_url(
                                std::path::Path::new(ctx.repository_path),
                                name,
                            ),
                        )
                    })
                    .collect();
                let view: Vec<(&str, Option<&str>)> = remotes
                    .iter()
                    .map(|(name, url)| (name.as_str(), url.as_deref()))
                    .collect();
                remote_header_menu(&view, ctx.requested)
            }) {
                ctx.requested.action = Some(action);
            }
        }
    }
    if kind == RefKind::Local
        && popup_menu::context(&group.header_response, ctx.palette, || {
            add_branch_menu(ctx.requested.add_branch_allowed)
        })
        .is_some()
    {
        ctx.requested.action = Some(BranchRequest::AddBranch);
    }
    if kind == RefKind::Tag {
        add_tag_requested = popup_menu::context(&group.header_response, ctx.palette, || {
            vec![popup_menu::Entry::item(
                crate::i18n::tr_msg("Add Tag…"),
                ctx.requested.tag_add_allowed,
                (),
            )
            .help(crate::i18n::tr_msg(
                "Wait for the current operation to finish",
            ))]
        })
        .is_some();
    }
    add_tag_requested
}

fn show_section(
    ui: &mut Ui,
    title: RichText,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    default_open: bool,
    selected: bool,
    palette: Palette,
    body: impl FnOnce(&mut Ui),
) -> egui::CollapsingResponse<()> {
    let previous_visuals = ui.visuals().clone();
    let fill = if selected {
        palette.selection
    } else {
        eframe::egui::Color32::TRANSPARENT
    };
    ui.visuals_mut().collapsing_header_frame = true;
    let widgets = &mut ui.visuals_mut().widgets;
    for visuals in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
    ] {
        visuals.weak_bg_fill = fill;
        visuals.bg_stroke = eframe::egui::Stroke::NONE;
        visuals.corner_radius = eframe::egui::CornerRadius::same(0);
    }
    let body_visuals = previous_visuals.clone();
    let response = section_header(title)
        .id_salt(id_salt)
        .default_open(default_open)
        .show_unindented(ui, |ui| {
            *ui.visuals_mut() = body_visuals;
            body(ui);
        });
    *ui.visuals_mut() = previous_visuals;
    response
}

/// First path segment of each `remote/branch` name, in alphabetical order.
fn remote_names(refs: &[&BranchRef]) -> Vec<String> {
    let mut names = Vec::new();
    for branch in refs {
        let Some((remote, branch_name)) = branch.name.split_once('/') else {
            continue;
        };
        if remote.is_empty() || branch_name.is_empty() || names.iter().any(|name| name == remote) {
            continue;
        }
        names.push(remote.to_owned());
    }
    names.sort();
    names
}

/// Slash-separated local feature branches, nested by path segment.
#[derive(Default)]
pub(super) struct LocalTree<'a> {
    pub(super) leaves: Vec<&'a BranchRef>,
    pub(super) children: Vec<(String, LocalTree<'a>)>,
}

/// Only feature folders form their own sections; SmartGit keeps other
/// slash-prefixed locals such as `release/1.x` under **Local Branches**.
pub(super) fn is_group_folder(segment: &str) -> bool {
    segment.eq_ignore_ascii_case("feature") || segment.eq_ignore_ascii_case("features")
}

impl<'a> LocalTree<'a> {
    pub(super) fn build(branches: impl IntoIterator<Item = &'a BranchRef>) -> Self {
        let mut tree = Self::default();
        for branch in branches {
            let segments: Vec<_> = branch.name.split('/').collect();
            // The last segment is the branch name; earlier ones are folders.
            let Some((_, folders)) = segments.split_last() else {
                continue;
            };
            if !folders
                .first()
                .is_some_and(|folder| is_group_folder(folder))
            {
                tree.leaves.push(branch);
                continue;
            }
            tree.insert(folders, branch);
        }
        tree
    }

    fn insert(&mut self, path: &[&str], branch: &'a BranchRef) {
        let Some((segment, rest)) = path.split_first() else {
            self.leaves.push(branch);
            return;
        };
        let index = match self
            .children
            .binary_search_by(|(name, _)| name.as_str().cmp(segment))
        {
            Ok(index) => index,
            Err(index) => {
                self.children
                    .insert(index, ((*segment).to_owned(), Self::default()));
                index
            }
        };
        self.children[index].1.insert(rest, branch);
    }

    pub(super) fn count(&self) -> usize {
        self.leaves.len()
            + self
                .children
                .iter()
                .map(|(_, child)| child.count())
                .sum::<usize>()
    }
}

/// Turn a path segment into a SmartGit-style group title: `feature` → `Features`.
pub(super) fn group_title(segment: &str) -> String {
    let mut chars = segment.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut title: String = first.to_uppercase().chain(chars).collect();
    let lower = segment.to_ascii_lowercase();
    let Some(last) = lower.chars().last() else {
        return title;
    };
    if !last.is_ascii_alphabetic() || lower.ends_with('s') {
        return title;
    }
    if lower.ends_with('x')
        || lower.ends_with('z')
        || lower.ends_with("ch")
        || lower.ends_with("sh")
    {
        title.push_str("es");
    } else {
        title.push('s');
    }
    title
}

/// Top-level folder groups such as `Features`, siblings of **Local Branches**.
pub(super) fn local_folder_groups(ui: &mut Ui, tree: &LocalTree<'_>, ctx: &mut BranchListCtx<'_>) {
    for (segment, child) in &tree.children {
        local_group(ui, segment, child, segment, ctx);
    }
}

fn local_tree(ui: &mut Ui, tree: &LocalTree<'_>, path: &str, ctx: &mut BranchListCtx<'_>) {
    for branch in &tree.leaves {
        let name = branch.name.rsplit('/').next().unwrap_or(&branch.name);
        branch_row(ui, branch, name, RefKind::Local, tree_step(ui), ctx);
    }
    for (segment, child) in &tree.children {
        let path = if path.is_empty() {
            segment.clone()
        } else {
            format!("{path}/{segment}")
        };
        tree_indent(ui, ("local-branch-group", &path), |ui| {
            local_group(ui, segment, child, &path, ctx);
        });
    }
}

fn local_group(
    ui: &mut Ui,
    segment: &str,
    child: &LocalTree<'_>,
    path: &str,
    ctx: &mut BranchListCtx<'_>,
) {
    let header = section_header(
        RichText::new(format!("{} ({})", group_title(segment), child.count()))
            .text_style(egui::TextStyle::Body),
    )
    .id_salt(("local-branch-group", path))
    .default_open(true)
    .show_unindented(ui, |ui| {
        local_tree(ui, child, path, ctx);
    });
    if popup_menu::context(&header.header_response, ctx.palette, || {
        add_branch_menu(ctx.requested.add_branch_allowed)
    })
    .is_some()
    {
        ctx.requested.action = Some(BranchRequest::AddBranch);
    }
}
