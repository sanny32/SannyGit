use super::*;
use crate::theme::{install_fonts, ThemeChoice};

#[test]
fn commit_picker_layout_stays_stable_when_loading_filtering_and_reporting_errors() {
    for operation in [Operation::Merge, Operation::Rebase] {
        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            for size in [egui::vec2(1100.0, 700.0), egui::vec2(1536.0, 1024.0)] {
                let ctx = egui::Context::default();
                install_fonts(&ctx);
                egui_extras::install_image_loaders(&ctx);
                theme.apply(&ctx);
                let mut app = SannyGitApp::with_theme(theme);
                let mut dialog = crate::mock_data::merge_dialog();
                dialog.operation = operation;
                let snapshot = dialog.snapshot.take();
                app.dialogs.merge_dialog = Some(dialog);
                let mut baseline = None;
                for stage in 0..4 {
                    if stage == 1 {
                        app.dialogs.merge_dialog.as_mut().unwrap().snapshot = snapshot
                            .as_ref()
                            .map(|_| crate::mock_data::merge_dialog().snapshot.unwrap());
                    }
                    if stage == 2 {
                        app.dialogs.merge_dialog.as_mut().unwrap().filter = "no matches".into();
                    }
                    if stage == 3 {
                        app.workspace.error = Some("Failure details ".repeat(200));
                    }
                    for frame in 0..4 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    size,
                                )),
                                ..Default::default()
                            },
                            |ui| show(ui.ctx(), &mut app),
                        );
                        output.textures_delta.clear();
                        if frame < 3 {
                            continue;
                        }
                        let rect = ctx
                            .memory(|memory| memory.area_rect(egui::Id::unique(operation.id())))
                            .unwrap();
                        assert!(
                            egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect)
                        );
                        let header = output
                            .shapes
                            .iter()
                            .find_map(|shape| match &shape.shape {
                                egui::Shape::Rect(shape)
                                    if shape.corner_radius.nw == 7
                                        && shape.corner_radius.sw == 0 =>
                                {
                                    Some(shape.rect)
                                }
                                _ => None,
                            })
                            .expect("commit picker header should be painted");
                        let content = rect.shrink(2.0); // One point each for stroke and padding.
                        assert_eq!(
                            (header.left(), header.right()),
                            (content.left(), content.right())
                        );
                        if let Some(before) = baseline {
                            assert_eq!(rect, before, "stage {stage} {theme:?}");
                        } else {
                            baseline = Some(rect);
                        }
                        assert!(!app.busy());
                    }
                }
                app.dialogs.merge_dialog.as_mut().unwrap().branches_open = true;
                for _ in 0..4 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| show(ui.ctx(), &mut app),
                    );
                    output.textures_delta.clear();
                }
                let rect = ctx
                    .memory(|memory| {
                        memory.area_rect(egui::Id::unique(format!("{}.branches", operation.id())))
                    })
                    .unwrap();
                assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect));
            }
        }
    }
}

#[test]
fn tag_confirmation_keeps_its_size_as_merge_options_load() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [egui::vec2(1100.0, 700.0), egui::vec2(1400.0, 900.0)] {
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            theme.apply(&ctx);
            let mut dialog = crate::mock_data::merge_dialog();
            let mut snapshot = dialog.snapshot.take().unwrap();
            snapshot.tag = Some(crate::app::merge::TagTarget {
                commit: dialog.selected.take().unwrap(),
                fast_forward: true,
                already_merged: false,
            });
            let mut snapshot = Some(snapshot);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let mut previous = None;
            for stage in 0..3 {
                for _ in 0..3 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ui| {
                            let (close, mode) = tag_confirmation(
                                ui.ctx(),
                                &dialog,
                                "v1.0",
                                stage != 1,
                                theme.palette(),
                            );
                            assert!(!close && mode.is_none());
                        },
                    );
                    output.textures_delta.clear();
                }
                let rect = ctx
                    .memory(|memory| memory.area_rect(egui::Id::unique("merge.tag")))
                    .unwrap();
                assert!(screen.contains_rect(rect));
                if let Some(previous) = previous {
                    assert_eq!(rect, previous);
                }
                previous = Some(rect);
                if stage == 0 {
                    dialog.snapshot = snapshot.take();
                }
            }
        }
    }
}

#[test]
fn rebase_confirmation_keeps_its_size_as_the_commit_check_loads() {
    for theme in [
        crate::theme::ThemeChoice::Light,
        crate::theme::ThemeChoice::Dark,
    ] {
        for size in [egui::vec2(1100.0, 700.0), egui::vec2(1400.0, 900.0)] {
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            theme.apply(&ctx);
            let hash = "ab".repeat(20);
            let mut dialog = crate::mock_data::merge_dialog();
            dialog.operation = crate::app::merge::Operation::Rebase;
            dialog.tag = Some(hash.clone());
            let mut snapshot = dialog.snapshot.take().unwrap();
            snapshot.tag = Some(crate::app::merge::TagTarget {
                commit: hash.clone(),
                fast_forward: false,
                already_merged: true,
            });
            let mut snapshot = Some(snapshot);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let mut previous = None;
            for stage in 0..3 {
                for _ in 0..3 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ui| {
                            let (close, rebase) = rebase_confirmation(
                                ui.ctx(),
                                &dialog,
                                &hash,
                                stage != 1,
                                theme.palette(),
                            );
                            assert!(!close && !rebase);
                        },
                    );
                    output.textures_delta.clear();
                }
                let rect = ctx
                    .memory(|memory| memory.area_rect(egui::Id::unique("rebase.commit")))
                    .unwrap();
                assert!(screen.contains_rect(rect));
                if let Some(previous) = previous {
                    assert_eq!(rect, previous);
                }
                previous = Some(rect);
                if stage == 0 {
                    dialog.snapshot = snapshot.take();
                }
            }
        }
    }
}
