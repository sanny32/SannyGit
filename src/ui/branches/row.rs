use super::{
    menus::{branch_menu, tag_menu},
    BranchListCtx, BranchRequest,
};
use crate::{
    models::{BranchRef, RefKind},
    theme::{semibold_family, Palette},
    ui::controls::{
        icons::{self, Icon},
        popup_menu,
        tooltips::TooltipResponse,
    },
};
use eframe::egui::{self, text::LayoutJob, Align, FontSelection, Layout, RichText, Ui, Vec2};
pub(super) fn branch_row(
    ui: &mut Ui,
    branch: &BranchRef,
    display_name: &str,
    kind: RefKind,
    indent: f32,
    ctx: &mut BranchListCtx<'_>,
) {
    // Avoid text layout for rows outside the viewport in large ref lists.
    let size = Vec2::new(ui.available_width(), 22.0);
    let rect = eframe::egui::Rect::from_min_size(ui.next_widget_position(), size);
    if !ui.is_rect_visible(rect) {
        ui.allocate_space(size);
        return;
    }
    ui.push_id(&branch.full_name, |ui| {
        let drag_id = egui::Id::unique("branches.ref.drag");
        let dragged: Option<(String, String)> = ui.data(|data| data.get_temp(drag_id));
        let pointer_released = ui.input(|input| input.pointer.any_released());
        let response = crate::ui::controls::selectable_row_with_outset(
            ui,
            ctx.selected_group.is_none() && *ctx.selected == branch.full_name,
            22.0,
            8.0,
            eframe::egui::Sense::click_and_drag(),
            |ui| branch_row_contents(ui, branch, display_name, kind, indent, ctx.palette),
        )
        .help_text(branch_tooltip(branch, kind));
        if response.clicked() || response.secondary_clicked() {
            *ctx.selected_group = None;
            *ctx.selected = branch.full_name.clone();
        }
        if ctx.requested.tag_merge_allowed
            && !branch.current
            && response.drag_started_by(egui::PointerButton::Primary)
        {
            ui.data_mut(|data| {
                data.insert_temp(drag_id, (branch.full_name.clone(), branch.name.clone()));
            });
        }
        if let Some((ref src_full, ref src_name)) = dragged {
            if src_full != &branch.full_name && response.hovered() {
                ui.painter().rect_stroke(
                    response.rect,
                    2.0,
                    (1.5, ctx.palette.accent),
                    egui::StrokeKind::Inside,
                );
                if pointer_released {
                    ctx.requested.action = Some(BranchRequest::DropBranch {
                        source_full: src_full.clone(),
                        source_name: src_name.clone(),
                        target_name: branch.name.clone(),
                    });
                }
            }
            if pointer_released {
                ui.data_mut(|data| data.remove::<(String, String)>(drag_id));
            } else if src_full == &branch.full_name {
                crate::ui::journal::dialogs::paint_drag_ghost(ui.ctx(), ctx.palette, src_name);
            }
        }
        response.widget_info(|| {
            let label = if let Some(path) = &branch.worktree_path {
                crate::i18n::tr_args(
                    "%{name} (worktree: %{path})",
                    &[("name", display_name), ("path", path)],
                )
            } else {
                display_name.to_owned()
            };
            eframe::egui::WidgetInfo::selected(
                eframe::egui::Role::Button,
                true,
                ctx.selected_group.is_none() && *ctx.selected == branch.full_name,
                label,
            )
        });
        if response.double_clicked() {
            ctx.requested.action = Some(BranchRequest::Switch(branch.full_name.clone()));
        }
        if let Some(action) = popup_menu::context(&response, ctx.palette, || match kind {
            RefKind::Tag => tag_menu(branch, ctx.requested),
            RefKind::Local | RefKind::Remote => branch_menu(branch, ctx.requested, ctx.shortcuts),
        }) {
            ctx.requested.action = Some(action);
        }
    });
}

fn branch_row_contents(
    ui: &mut Ui,
    branch: &BranchRef,
    display_name: &str,
    kind: RefKind,
    indent: f32,
    palette: Palette,
) {
    ui.add_space(ui.spacing().indent + indent);
    icons::paint(
        ui,
        if kind == RefKind::Tag {
            Icon::Tag
        } else {
            Icon::Branch
        },
        palette.text,
        14.0,
    );
    let name = RichText::new(display_name).text_style(egui::TextStyle::Body);
    let name = if branch.current {
        name.family(semibold_family())
    } else {
        name
    };
    let mut text = LayoutJob::default();
    name.append_to(&mut text, ui.style(), FontSelection::Default, Align::Center);
    if let Some(subject) = &branch.tag_subject {
        RichText::new(format!(" - {subject}"))
            .text_style(egui::TextStyle::Body)
            .color(palette.muted.lerp_to_gamma(palette.text, 0.25))
            .append_to(&mut text, ui.style(), FontSelection::Default, Align::Center);
    }
    if branch.upstream_gone {
        RichText::new(crate::i18n::tr_msg(" ?"))
            .text_style(egui::TextStyle::Body)
            .color(palette.removed_text)
            .append_to(&mut text, ui.style(), FontSelection::Default, Align::Center);
    }
    if !branch.upstream_gone {
        if let Some(delta) = branch.upstream_delta {
            let sign = match delta {
                (0, 0) => " =",
                (0, _) => " <",
                (_, 0) => " >",
                _ => " ↕",
            };
            RichText::new(sign).color(palette.muted).append_to(
                &mut text,
                ui.style(),
                FontSelection::Default,
                Align::Center,
            );
        }
    }
    if let Some(remote) = branch.upstream_remote.as_ref().or(branch.upstream.as_ref()) {
        let color = if branch.upstream_gone {
            palette.removed_text
        } else {
            palette.muted.lerp_to_gamma(palette.accent, 0.5)
        };
        RichText::new(format!(" {remote}"))
            .text_style(egui::TextStyle::Body)
            .color(color)
            .append_to(&mut text, ui.style(), FontSelection::Default, Align::Center);
    }
    // Reserve the right-side checked-out marker (star for HEAD, folder for another worktree)
    // before the name claims the row width.
    let in_other_worktree = !branch.current && branch.worktree_path.is_some();
    let marker = if branch.current || in_other_worktree {
        22.0
    } else {
        0.0
    };
    let delta = match branch.upstream_delta {
        None | Some((0, 0)) => String::new(),
        Some((ahead, 0)) => format!("+{ahead}"),
        Some((0, behind)) => format!("-{behind}"),
        Some((ahead, behind)) => format!("+{ahead} -{behind}"),
    };
    let badge = ui.painter().layout_no_wrap(
        delta,
        egui::TextStyle::Body.resolve(ui.style()),
        palette.muted,
    );
    let available = ui.available_width() - badge.size().x;
    ui.scope(|ui| {
        ui.set_max_width((available - marker).max(0.0));
        ui.add(
            egui::Label::new(egui::WidgetText::from(text))
                .truncate()
                .show_tooltip_when_elided(false),
        );
    });
    if branch.current || in_other_worktree || !badge.text().is_empty() {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if branch.current {
                icons::paint(ui, Icon::Star, palette.accent, 14.0);
            } else if in_other_worktree {
                icons::paint(
                    ui,
                    Icon::Folder,
                    palette.muted.lerp_to_gamma(palette.accent, 0.65),
                    14.0,
                );
            }
            if !badge.text().is_empty() {
                ui.label(badge);
            }
        });
    }
}

pub(super) fn branch_tooltip(branch: &BranchRef, kind: RefKind) -> String {
    let upstream = branch
        .upstream
        .as_ref()
        .map(|upstream| {
            let state = if let Some((ahead, behind)) = branch.upstream_delta {
                format!(" (+{ahead} / -{behind})")
            } else if !branch.upstream_gone {
                String::new()
            } else if let Some(remote) = &branch.upstream_remote {
                crate::i18n::tr_args(" (gone on %{remote})", &[("remote", remote)])
            } else {
                crate::i18n::tr_msg(" (gone)")
            };
            crate::i18n::tr_args(
                "\nUpstream: %{upstream}%{state}",
                &[("upstream", upstream), ("state", &state)],
            )
        })
        .unwrap_or_default();
    let worktree = branch
        .worktree_path
        .as_ref()
        .map(|path| {
            format!(
                "\n{}",
                crate::i18n::tr_args("Worktree: %{path}", &[("path", path)])
            )
        })
        .unwrap_or_default();
    let action = if kind == RefKind::Local && branch.worktree_path.is_some() {
        format!("\n{}", crate::i18n::tr_msg("Double-click to open worktree"))
    } else {
        crate::i18n::tr_msg(match kind {
            RefKind::Local => "\nDouble-click to switch",
            RefKind::Remote => {
                "\nDouble-click to switch to a local branch or choose checkout options"
            }
            RefKind::Tag => "\nDouble-click to check out a detached HEAD",
        })
    };
    crate::i18n::tr_args(
        "%{name}\nObject: %{object}%{upstream}%{subject}%{action}",
        &[
            ("name", &branch.full_name),
            ("object", &branch.hash),
            ("upstream", &format!("{upstream}{worktree}")),
            (
                "subject",
                &branch
                    .tag_subject
                    .as_ref()
                    .map(|subject| crate::i18n::tr_args("\n%{subject}", &[("subject", subject)]))
                    .unwrap_or_default(),
            ),
            ("action", &action),
        ],
    )
}
