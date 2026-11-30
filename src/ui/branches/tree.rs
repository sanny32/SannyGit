use super::{row::branch_row, BranchRequests};
use crate::{
    models::{BranchRef, RefKind},
    theme::Palette,
    ui::controls::{popup_menu, section_header, tree_indent, tree_step},
};
use eframe::egui::{self, RichText, Ui};
#[allow(clippy::too_many_arguments)]
pub(super) fn branch_group(
    ui: &mut Ui,
    refs: &[BranchRef],
    local_tree: Option<&LocalTree<'_>>,
    selected: &mut String,
    selected_group: &mut Option<RefKind>,
    kind: RefKind,
    palette: Palette,
    requested: &mut BranchRequests,
    shortcuts: &crate::shortcuts::ShortcutBindings,
) -> bool {
    let title = match kind {
        RefKind::Local => "Local Branches",
        RefKind::Remote => "Remote Branches",
        RefKind::Tag => "Tags",
    };
    let localized_title = crate::i18n::tr_msg(title);
    let matching: Vec<_> = refs.iter().filter(|r| r.kind == kind).collect();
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
    let previous_visuals = ui.visuals().clone();
    let fill = if *selected_group == Some(kind) {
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
    let group = section_header(
        RichText::new(crate::i18n::tr_args(
            "%{title} (%{count})",
            &[("title", &localized_title), ("count", &shown.to_string())],
        ))
        .text_style(eframe::egui::TextStyle::Body),
    )
    .id_salt(title)
    .default_open(kind == RefKind::Local)
    .show_unindented(ui, |ui| {
        *ui.visuals_mut() = body_visuals;
        let indent = tree_step(ui);
        if let Some(tree) = tree {
            for branch in &tree.leaves {
                branch_row(
                    ui,
                    branch,
                    &branch.name,
                    RefKind::Local,
                    indent,
                    palette,
                    selected,
                    selected_group,
                    requested,
                    shortcuts,
                );
            }
        } else {
            for branch in matching {
                branch_row(
                    ui,
                    branch,
                    &branch.name,
                    kind,
                    indent,
                    palette,
                    selected,
                    selected_group,
                    requested,
                    shortcuts,
                );
            }
        }
    });
    *ui.visuals_mut() = previous_visuals;
    if group.header_response.clicked() || group.header_response.secondary_clicked() {
        *selected_group = Some(kind);
        selected.clear();
    }
    if kind == RefKind::Tag {
        add_tag_requested = popup_menu::context(&group.header_response, palette, || {
            vec![popup_menu::Entry::item(
                crate::i18n::tr_msg("Add Tag…"),
                requested.tag_add_allowed,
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
#[allow(clippy::too_many_arguments)]
pub(super) fn local_folder_groups(
    ui: &mut Ui,
    tree: &LocalTree<'_>,
    palette: Palette,
    selected: &mut String,
    selected_group: &mut Option<RefKind>,
    requested: &mut BranchRequests,
    shortcuts: &crate::shortcuts::ShortcutBindings,
) {
    for (segment, child) in &tree.children {
        local_group(
            ui,
            segment,
            child,
            segment,
            palette,
            selected,
            selected_group,
            requested,
            shortcuts,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn local_tree(
    ui: &mut Ui,
    tree: &LocalTree<'_>,
    path: &str,
    palette: Palette,
    selected: &mut String,
    selected_group: &mut Option<RefKind>,
    requested: &mut BranchRequests,
    shortcuts: &crate::shortcuts::ShortcutBindings,
) {
    for branch in &tree.leaves {
        let name = branch.name.rsplit('/').next().unwrap_or(&branch.name);
        branch_row(
            ui,
            branch,
            name,
            RefKind::Local,
            tree_step(ui),
            palette,
            selected,
            selected_group,
            requested,
            shortcuts,
        );
    }
    for (segment, child) in &tree.children {
        let path = if path.is_empty() {
            segment.clone()
        } else {
            format!("{path}/{segment}")
        };
        tree_indent(ui, ("local-branch-group", &path), |ui| {
            local_group(
                ui,
                segment,
                child,
                &path,
                palette,
                selected,
                selected_group,
                requested,
                shortcuts,
            );
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn local_group(
    ui: &mut Ui,
    segment: &str,
    child: &LocalTree<'_>,
    path: &str,
    palette: Palette,
    selected: &mut String,
    selected_group: &mut Option<RefKind>,
    requested: &mut BranchRequests,
    shortcuts: &crate::shortcuts::ShortcutBindings,
) {
    section_header(
        RichText::new(format!("{} ({})", group_title(segment), child.count()))
            .text_style(egui::TextStyle::Body),
    )
    .id_salt(("local-branch-group", path))
    .default_open(true)
    .show_unindented(ui, |ui| {
        local_tree(
            ui,
            child,
            path,
            palette,
            selected,
            selected_group,
            requested,
            shortcuts,
        );
    });
}
