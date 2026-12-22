use super::*;
use crate::test_support::TempRepo;
use crate::test_support::SYSTEM_GIT;

fn fixture(theirs: Option<&str>) -> TempRepo {
    let repo = TempRepo::new();
    repo.write("file", "start\nbase\nend\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "base"]);
    repo.git(&["checkout", "-b", "incoming"]);
    if let Some(theirs) = theirs {
        repo.write("file", theirs);
        repo.git(&["add", "file"]);
    } else {
        repo.git(&["rm", "file"]);
    }
    repo.git(&["commit", "-m", "incoming"]);
    repo.git(&["checkout", "main"]);
    repo.write("file", "start\nours\nend\n");
    repo.git(&["add", "file"]);
    repo.git(&["commit", "-m", "ours"]);
    assert!(git::run(
        &SYSTEM_GIT,
        &repo.0,
        &["-c", "merge.conflictStyle=diff3", "merge", "incoming"]
    )
    .is_err());
    repo
}

#[test]
fn recovers_conflict_location_when_working_copy_markers_were_removed() {
    use crate::app::conflict::Dialog;
    use eframe::egui::{
        Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2,
    };
    use std::sync::Arc;

    let repo = fixture(Some("start\ntheirs\nend\n"));
    let resolved = "unrelated insertion\nstart\nmanual resolution\nend\n";
    repo.write("file", resolved);
    let review = prepare(&SYSTEM_GIT, &repo.0, "file", Action::Edit).unwrap();
    assert!(review.conflicts.is_empty());
    let mut dialog = Dialog::new(repo.0.clone(), "file".into(), Action::Edit);
    dialog.set_review(Arc::new(review));
    assert!(dialog.ready());
    assert!(!dialog.dirty());
    let comparison = dialog.comparison.as_ref().unwrap();
    assert_eq!(comparison.result, resolved);
    assert_eq!(comparison.conflict_rows.len(), 1);
    let rows = comparison.conflict_rows[0].clone();
    let line = comparison.rows[rows.start].lines[2].as_ref().unwrap();
    assert_eq!(&comparison.result[line.span.clone()], "manual resolution");
    assert_eq!(rows.len(), 1);
    dialog.go_to_conflict(0);
    assert_eq!(dialog.jump_to_row, Some(rows.start));

    let theme = crate::theme::ThemeChoice::Light;
    let ctx = Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    theme.apply(&ctx);
    crate::theme::typography::apply(&ctx, Some(14));
    let mut app = crate::app::SannyGitApp::with_theme(theme);
    app.dialogs.conflict_dialog = Some(dialog);
    let frame = |app: &mut crate::app::SannyGitApp, events| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1320.0, 850.0))),
                events,
                ..Default::default()
            },
            |ui| crate::ui::show(ui, app),
        );
        output.textures_delta.clear();
        output
    };
    frame(&mut app, Vec::new());
    let click_take = |app: &mut crate::app::SannyGitApp, full, compact| {
        let output = frame(app, Vec::new());
        let toolbar_clip = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.job.text == "Save" => Some(shape.clip_rect),
                _ => None,
            })
            .expect("missing solver toolbar");
        let pos = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(text)
                    if shape.clip_rect == toolbar_clip
                        && (text.galley.job.text == full || text.galley.job.text == compact) =>
                {
                    Some(text.galley.rect.translate(text.pos.to_vec2()).center())
                }
                _ => None,
            })
            .unwrap();
        frame(app, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                app,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
    };
    let choices = [
        ("Take Left", "Left", "ours\n"),
        ("Take Right", "Right", "theirs\n"),
        ("Take Left, Right", "L → R", "ours\ntheirs\n"),
        ("Take Right, Left", "R → L", "theirs\nours\n"),
    ];
    for (caption, compact, replacement) in choices {
        click_take(&mut app, caption, compact);
        let dialog = app.dialogs.conflict_dialog.as_mut().unwrap();
        assert_eq!(
            dialog.comparison.as_ref().unwrap().result,
            resolved.replace("manual resolution\n", replacement),
            "{caption}"
        );
        assert!(dialog.dirty() && dialog.ready());
        dialog.undo_conflict(0);
        assert!(!dialog.dirty());
    }
    let dialog = app.dialogs.conflict_dialog.as_mut().unwrap();
    let offset = resolved.find("manual resolution").unwrap();
    dialog.begin_draft(offset);
    dialog
        .draft
        .as_mut()
        .unwrap()
        .insert_str(offset, "ручная правка\n");
    dialog.draft_text_changed();
    let edited = dialog.draft.clone().unwrap();
    let caret = edited[..edited.find("manual resolution").unwrap()]
        .chars()
        .count()
        + 1;
    dialog.manual_edit_start = Some(caret);
    for (caption, compact, replacement) in choices {
        click_take(&mut app, caption, compact);
        let dialog = app.dialogs.conflict_dialog.as_mut().unwrap();
        assert_eq!(
            dialog.draft.as_deref(),
            Some(edited.replace("manual resolution\n", replacement).as_str()),
            "{caption} in Working Tree"
        );
        dialog.undo_draft_block(0);
        assert_eq!(dialog.draft.as_deref(), Some(edited.as_str()));
    }
    assert_eq!(fs::read_to_string(repo.0.join("file")).unwrap(), resolved);
}

#[test]
fn combines_multiple_blocks_without_changing_surrounding_bytes() {
    let text = "start\r\n<<<< ours\r\na\r\n|||| base\r\nb\r\n====\r\nc\r\n>>>> theirs\r\nkeep\n<<<< ours\n====\nd\n>>>> theirs";
    let blocks = parse(text, 4).unwrap();
    assert_eq!(blocks.len(), 2);
    assert_eq!(
        &text[blocks[0].ours.end..blocks[0].theirs.start],
        "|||| base\r\nb\r\n====\r\n"
    );
    assert_eq!(&text[blocks[1].ours.clone()], "");
    assert!(combine(text, &blocks, &[None, Some(String::new())]).is_none());
    assert_eq!(
        combine(
            text,
            &blocks,
            &[Some("a\r\nc\r\n".into()), Some(String::new())]
        )
        .unwrap(),
        "start\r\na\r\nc\r\nkeep\n"
    );
    assert!(parse("<<<< ours\n", 4).is_err());
    let preview = Comparison::new(
        text,
        &blocks,
        &[Some("a\r\nc\r\n".into()), None],
        [None; 2],
        &[],
    );
    assert!(preview.result.starts_with("start\r\na\r\nc\r\nkeep\n"));
    let first = preview.conflict_rows[0].start;
    assert_eq!(preview.rows[first].conflict, Some(0));
    let [ours, _, result] = &preview.rows[first].lines;
    assert_eq!(
        &preview.sources[0][ours.as_ref().unwrap().span.clone()],
        "a"
    );
    assert_eq!(result.as_ref().unwrap().number, 2);
    assert!(preview.rows[first + 1].lines[0].is_none());
    assert!(preview
        .rows
        .iter()
        .filter(|row| row.marker)
        .all(|row| row.changes == [None; 2]));
}

#[test]
fn compares_actual_git_sides_and_keeps_unchanged_lines_aligned() {
    use LineChange::{Added, Removed, Replaced};
    let ours = "Start\nRemove this\nRepeated\nOld wording\nRepeated\nLast line\n";
    let result = "Start\nRepeated\nNew wording\nRepeated\nInsert this\nLast line\n";
    let theirs = "Start\nRepeated\nNew wording\nRepeated\nInsert this\nLast line\n";
    let comparison = Comparison::new(result, &[], &[], [Some(ours), Some(theirs)], &[]);
    assert_eq!(
        comparison
            .rows
            .iter()
            .map(|row| row.changes)
            .collect::<Vec<_>>(),
        [
            [None, None],
            [Some(Removed), None],
            [None, None],
            [Some(Replaced), None],
            [None, None],
            [Some(Added), None],
            [None, None]
        ]
    );
    let numbers = comparison
        .rows
        .last()
        .unwrap()
        .lines
        .each_ref()
        .map(|line| line.as_ref().unwrap().number);
    assert_eq!(numbers, [6, 6, 6]);
}

#[test]
fn connector_edits_apply_full_blocks_and_can_be_undone_independently() {
    let result = "head\r\ninserted\r\nstable a\r\nnew\r\nstable b\r\ntail\r\n";
    let ours = "head\nstable a\nold\nstable b\nrestored\ntail\n";
    let compare =
        |edits: &[BlockEdit]| Comparison::new(result, &[], &[], [Some(ours), Some(result)], edits);
    let initial = compare(&[]);
    let mut edits: Vec<_> = initial.connectors[0]
        .iter()
        .map(|run| {
            let target = initial.block_target(run).unwrap();
            initial.block_edit(run, 0, result, target).unwrap()
        })
        .collect();
    assert_eq!(edits.len(), 3);
    let changed = compare(&edits);
    assert_eq!(changed.result, ours.replace('\n', "\r\n"));
    assert!(changed.connectors[0].is_empty());
    assert_eq!(changed.applied_rows.len(), 3);
    edits.remove(1);
    assert_eq!(
        compare(&edits).result,
        "head\r\nstable a\r\nnew\r\nstable b\r\nrestored\r\ntail\r\n"
    );
}

#[test]
fn undo_from_a_connector_restores_the_previous_choice_for_that_conflict() {
    use crate::app::conflict::Dialog;
    let repo = fixture(Some("start\ntheirs\nend\n"));
    let mut dialog = Dialog::new(repo.0.clone(), "file".into(), Action::Edit);
    dialog.set_review(std::sync::Arc::new(
        prepare(&SYSTEM_GIT, &repo.0, "file", Action::Edit).unwrap(),
    ));
    dialog.take_conflict(0, 0);
    assert!(dialog.ready());
    assert_eq!(
        dialog.comparison.as_ref().unwrap().result,
        "start\nours\nend\n"
    );
    dialog.take_conflict(0, 1);
    assert_eq!(
        dialog.comparison.as_ref().unwrap().result,
        "start\ntheirs\nend\n"
    );
    dialog.undo_conflict(0);
    assert_eq!(
        dialog.comparison.as_ref().unwrap().result,
        "start\nours\nend\n"
    );
    assert_eq!(
        fs::read_to_string(repo.0.join("file")).unwrap(),
        dialog.review.as_ref().unwrap().text.as_deref().unwrap()
    );
}

#[test]
fn saves_and_stages_the_reviewed_result_then_recreates_the_conflict() {
    let repo = fixture(Some("start\ntheirs\nend\n"));
    repo.write("unrelated", "keep\n");
    let review = prepare(&SYSTEM_GIT, &repo.0, "file", Action::Edit).unwrap();
    assert_eq!(review.conflicts.len(), 1);
    let draft = combine(
        review.text.as_deref().unwrap(),
        &review.conflicts,
        &[Some("combined\n".into())],
    );
    apply(&SYSTEM_GIT, &repo.0, "file", Action::Edit, &review, draft).unwrap();
    assert_eq!(repo.git(&["show", ":file"]), "start\ncombined\nend\n");
    assert_eq!(fs::read(repo.0.join("unrelated")).unwrap(), b"keep\n");
    assert!(repo.git(&["ls-files", "-u"]).is_empty());
    let review = prepare(&SYSTEM_GIT, &repo.0, "file", Action::Recreate).unwrap();
    apply(
        &SYSTEM_GIT,
        &repo.0,
        "file",
        Action::Recreate,
        &review,
        None,
    )
    .unwrap();
    assert!(!repo.git(&["ls-files", "-u"]).is_empty());
    assert!(fs::read_to_string(repo.0.join("file"))
        .unwrap()
        .contains("<<<<<<<"));
}

#[test]
fn refuses_a_stale_review_and_can_accept_the_deleted_side() {
    let repo = fixture(None);
    let stale = prepare(&SYSTEM_GIT, &repo.0, "file", Action::Theirs).unwrap();
    repo.write("file", "external edit\n");
    assert!(apply(&SYSTEM_GIT, &repo.0, "file", Action::Theirs, &stale, None).is_err());
    assert_eq!(fs::read(repo.0.join("file")).unwrap(), b"external edit\n");
    let current = prepare(&SYSTEM_GIT, &repo.0, "file", Action::Theirs).unwrap();
    apply(&SYSTEM_GIT, &repo.0, "file", Action::Theirs, &current, None).unwrap();
    assert!(!repo.0.join("file").exists());
    assert!(repo.git(&["ls-files", "--", "file"]).is_empty());
}

#[test]
fn takes_the_incoming_version_and_stages_only_the_selected_file() {
    let repo = fixture(Some("start\ntheirs\nend\n"));
    repo.write("unrelated", "keep\n");
    let review = prepare(&SYSTEM_GIT, &repo.0, "file", Action::Theirs).unwrap();
    apply(&SYSTEM_GIT, &repo.0, "file", Action::Theirs, &review, None).unwrap();
    assert_eq!(repo.git(&["show", ":file"]), "start\ntheirs\nend\n");
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "file\n");
}

#[test]
fn solver_controls_fit_in_both_themes() {
    use crate::{
        app::conflict::{Dialog, Layout},
        theme::{install_fonts, ThemeChoice},
    };
    use eframe::egui::{
        Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2,
    };
    use std::sync::Arc;

    let repo = fixture(Some("start\ntheirs\nend\n"));
    let working = fs::read_to_string(repo.0.join("file")).unwrap();
    repo.write(
        "file",
        &format!("inserted header\nsecond header\n{working}"),
    );
    let review = Arc::new(prepare(&SYSTEM_GIT, &repo.0, "file", Action::Edit).unwrap());
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [
            Vec2::new(890.0, 560.0),
            Vec2::new(1320.0, 850.0),
            Vec2::new(1536.0, 1024.0),
        ] {
            let ctx = Context::default();
            install_fonts(&ctx);
            egui_extras::install_image_loaders(&ctx);
            theme.apply(&ctx);
            crate::theme::typography::apply(&ctx, Some(14));
            let mut app = crate::app::SannyGitApp::with_theme(theme);
            let mut dialog = Dialog::new(repo.0.clone(), "file".into(), Action::Edit);
            dialog.set_review(Arc::clone(&review));
            app.dialogs.conflict_dialog = Some(dialog);
            let bounds = Rect::from_min_size(Pos2::ZERO, size);
            let render = |app: &mut crate::app::SannyGitApp, events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(bounds),
                        events,
                        ..Default::default()
                    },
                    |ui| crate::ui::show(ui, app),
                );
                output.textures_delta.clear();
                output
            };
            render(&mut app, Vec::new());
            let output = render(&mut app, Vec::new());
            // The underlying workspace also paints an "All" filter. Match
            // the solver's label within Save's scroll clip.
            let toolbar_clip = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    Shape::Text(text) if text.galley.job.text == "Save" => Some(shape.clip_rect),
                    _ => None,
                })
                .expect("missing solver Save button");
            let position = |label, toolbar_y: Option<f32>, rightmost: bool| {
                output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        Shape::Text(text) if text.galley.job.text == label => {
                            let rect = text.galley.rect.translate(text.pos.to_vec2());
                            (bounds.intersect(shape.clip_rect).contains_rect(rect)
                                && toolbar_y.is_none_or(|y| (rect.center().y - y).abs() < 2.0)
                                && (label != "All" || shape.clip_rect == toolbar_clip)
                                // Exclude the macOS workspace title behind the solver.
                                && (label != "Working Tree" || rect.center().y > toolbar_clip.top()))
                                .then(|| rect.center())
                        }
                        _ => None,
                    })
                    .min_by(|left, right| {
                        let horizontal_order = || {
                            if rightmost {
                                right.x.total_cmp(&left.x)
                            } else {
                                left.x.total_cmp(&right.x)
                            }
                        };
                        // Within a row, glyph alignment must not decide which
                        // of the duplicate compact navigation labels is selected.
                        if toolbar_y.is_some() {
                            horizontal_order()
                        } else {
                            left.y.total_cmp(&right.y).then_with(horizontal_order)
                        }
                    })
                    .unwrap_or_else(|| panic!("missing or clipped {label} at {size:?}"))
            };
            let status = position("Ready", None, false);
            let (line, column) = app
                .dialogs
                .conflict_dialog
                .as_ref()
                .unwrap()
                .cursor_position
                .unwrap();
            let coordinates = format!("{line}:{column}");
            let caret = position(&coordinates, Some(status.y), true);
            assert!(
                status.x < 70.0 && status.y > size.y - 55.0,
                "status at {status:?} in {size:?}"
            );
            // Line and column stay with the status message. The provider icon owns the right edge.
            assert!(
                caret.x > status.x + 8.0 && caret.x < size.x * 0.55,
                "coordinates at {caret:?} in {size:?}"
            );
            let save = position("Save", None, false);
            let compact = output.shapes.iter().any(|shape| {
                shape.clip_rect == toolbar_clip
                    && matches!(&shape.shape, Shape::Text(text) if text.galley.job.text == "Base")
            });
            if size.x < 1000.0 {
                assert!(compact);
            } else if size.x >= 1536.0 {
                assert!(!compact);
            }
            let change_prev = if compact { "Prev." } else { "Prev. Change" };
            let change_next = if compact { "Next" } else { "Next Change" };
            let take_left = if compact { "Left" } else { "Take Left" };
            let base_label = if compact { "Base" } else { "Base Changes" };
            let merge_left = if compact { "L + Merge" } else { "Left + Merge" };
            let merge_right = if compact {
                "Merge + R"
            } else {
                "Merge + Right"
            };
            let merge_below = if compact { "Below" } else { "Merge Below" };
            let take_both = if compact {
                "L → R"
            } else {
                "Take Left, Right"
            };
            let take_right = if compact { "Right" } else { "Take Right" };
            let take_both_reversed = if compact {
                "R → L"
            } else {
                "Take Right, Left"
            };
            let captions = [
                base_label,
                "Save",
                change_prev,
                change_next,
                take_both,
                take_left,
                take_right,
                take_both_reversed,
                merge_left,
                "All",
                merge_right,
                merge_below,
            ];
            let mut previous = f32::NEG_INFINITY;
            for caption in captions {
                let current = position(caption, Some(save.y), false);
                assert!(
                    previous < current.x,
                    "{caption} at {current:?} follows x={previous} at {size:?}"
                );
                previous = current.x;
            }
            let conflict_next = if compact { "Next" } else { "Next Conflict" };
            let conflict_prev = if compact { "Prev." } else { "Prev. Conflict" };
            let next_conflict = position(conflict_next, Some(save.y), true);
            assert!(next_conflict.x > previous && next_conflict.x > size.x - 110.0);
            assert!(output.shapes.iter().any(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.job.text == "Working Tree" => {
                    let rect = text.galley.rect.translate(text.pos.to_vec2());
                    bounds.intersect(shape.clip_rect).contains_rect(rect)
                        && rect.center().y > save.y
                }
                _ => false,
            }));
            let pitch = save.x - position(base_label, Some(save.y), false).x;
            for (left, right, rightmost) in [
                (change_prev, change_next, false),
                (take_both, take_left, false),
                (take_left, take_right, false),
                (take_right, take_both_reversed, false),
                (merge_left, "All", false),
                ("All", merge_right, false),
                (merge_right, merge_below, false),
                (conflict_prev, conflict_next, true),
            ] {
                let gap = position(right, Some(save.y), rightmost).x
                    - position(left, Some(save.y), rightmost).x;
                assert!(
                    (gap - pitch).abs() < 1.0,
                    "{left} and {right} have a different pitch at {size:?}"
                );
            }

            let click = |app: &mut crate::app::SannyGitApp, pos| {
                render(app, vec![Event::PointerMoved(pos)]);
                for pressed in [true, false] {
                    render(
                        app,
                        vec![
                            Event::PointerMoved(pos),
                            Event::PointerButton {
                                pos,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                    );
                }
            };
            click(&mut app, position("inserted header", None, false));
            let dialog = app.dialogs.conflict_dialog.as_ref().unwrap();
            let clicked = dialog.cursor_position;
            assert!(matches!(clicked, Some((1, 7..=10))), "got {clicked:?}");
            assert_eq!(dialog.pane_caret.unwrap().column, 2);
            let line_position = position("inserted header", None, false);
            let output_with_caret = render(&mut app, Vec::new());
            assert!(output_with_caret.shapes.iter().any(|shape| {
                matches!(&shape.shape, Shape::Rect(rect)
                    if rect.rect.width() == 1.5
                        && rect.rect.height() > 8.0
                        && rect.rect.expand(8.0).contains(line_position))
            }));
            for (caption, layout) in [
                ("All", Layout::ThreeWay),
                (merge_right, Layout::ResultTheirs),
                (merge_below, Layout::ResultBelow),
                (merge_left, Layout::OursResult),
            ] {
                click(&mut app, position(caption, Some(save.y), false));
                assert!(
                    app.dialogs.conflict_dialog.as_ref().unwrap().layout == layout,
                    "{caption} did not switch layout"
                );
            }
            click(&mut app, next_conflict);
            let dialog = app.dialogs.conflict_dialog.as_ref().unwrap();
            assert_eq!(
                dialog.conflict_navigation_row,
                Some(dialog.comparison.as_ref().unwrap().conflict_rows[0].start)
            );
            click(&mut app, position(change_prev, Some(save.y), false));
            let dialog = app.dialogs.conflict_dialog.as_ref().unwrap();
            assert_eq!(dialog.change_row, Some(0));
            assert_eq!(
                dialog.comparison.as_ref().unwrap().change_ranges[0][0],
                0..2
            );
            let accent = app.palette().accent;
            let selected = render(&mut app, Vec::new());
            assert_eq!(
                selected
                    .shapes
                    .iter()
                    .filter(|shape| {
                        matches!(&shape.shape, Shape::Rect(rect)
                        if rect.fill == accent && rect.rect.width() == 3.0)
                    })
                    .count(),
                4,
                "both changed rows should be highlighted in each of the two visible panes"
            );
            click(&mut app, position("start", None, false));
            click(&mut app, position(take_left, Some(save.y), false));
            assert!(app
                .dialogs
                .conflict_dialog
                .as_ref()
                .unwrap()
                .block_edits
                .is_empty());

            click(&mut app, position("second header", None, false));
            assert_eq!(
                app.dialogs.conflict_dialog.as_ref().unwrap().change_row,
                Some(1)
            );
            click(&mut app, position(take_right, Some(save.y), false));
            assert!(app
                .dialogs
                .conflict_dialog
                .as_ref()
                .unwrap()
                .block_edits
                .is_empty());
            click(&mut app, position(take_left, Some(save.y), false));
            let dialog = app.dialogs.conflict_dialog.as_ref().unwrap();
            let merge_text = dialog.comparison.as_ref().unwrap().result.clone();
            assert!(!merge_text.contains("inserted header"));
            assert!(merge_text.contains("<<<<<<<"));
            let base = position(base_label, Some(save.y), false);
            click(&mut app, base);
            let dialog = app.dialogs.conflict_dialog.as_ref().unwrap();
            assert!(dialog.show_base);
            assert_eq!(
                dialog.comparison.as_ref().unwrap().result,
                "start\nbase\nend\n"
            );
            assert!(!dialog.ready());
            click(&mut app, base);
            let dialog = app.dialogs.conflict_dialog.as_ref().unwrap();
            assert!(!dialog.show_base);
            assert_eq!(dialog.comparison.as_ref().unwrap().result, merge_text);

            let output = render(&mut app, Vec::new());
            let edit_position = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    Shape::Text(text) if text.galley.job.text == "start" => {
                        Some(text.galley.rect.translate(text.pos.to_vec2()).center())
                    }
                    _ => None,
                })
                .max_by(|a, b| a.x.total_cmp(&b.x))
                .unwrap();
            click(&mut app, edit_position);
            let dialog = app.dialogs.conflict_dialog.as_ref().unwrap();
            assert!(dialog.draft.is_none());
            let index = dialog.pane_caret.unwrap().character;
            assert!((1..5).contains(&index), "editor caret at {index}");
            render(&mut app, vec![Event::Text("!".into())]);
            let dialog = app.dialogs.conflict_dialog.as_ref().unwrap();
            let mut expected = merge_text.clone();
            expected.insert(index, '!');
            assert_eq!(dialog.draft.as_deref(), Some(expected.as_str()));
            let palette = app.palette();
            let edited = render(&mut app, Vec::new());
            assert!(
                edited.shapes.iter().any(|shape| {
                    matches!(&shape.shape, Shape::Text(text)
                    if text.galley.job.text == "1" && text.pos.x > size.x / 2.0)
                }),
                "missing Working Tree line number at {size:?}"
            );
            assert!(
                edited
                    .shapes
                    .iter()
                    .any(|shape| { matches!(shape.shape, Shape::Band(_)) }),
                "missing connection to the editable Working Tree at {size:?}"
            );
            for fill in [palette.modified_background, palette.hunk_background] {
                assert!(edited.shapes.iter().any(|shape| {
                    matches!(&shape.shape, Shape::Vec(bands)
                        if bands.iter().any(|band| matches!(band, Shape::Rect(rect) if rect.fill == fill)))
                }), "missing edited row or conflict marker highlight at {size:?}");
            }
            click(&mut app, next_conflict);
            let dialog = app.dialogs.conflict_dialog.as_ref().unwrap();
            assert_eq!(
                dialog.draft_selection.as_ref(),
                dialog
                    .draft_comparison
                    .as_ref()
                    .unwrap()
                    .conflict_rows
                    .first()
            );
            assert!(dialog.draft_selection.is_some());
            click(&mut app, position(change_prev, Some(save.y), false));
            let dialog = app.dialogs.conflict_dialog.as_ref().unwrap();
            assert_eq!(dialog.draft_selection, Some(0..1));
            assert_eq!(dialog.draft.as_deref(), Some(expected.as_str()));
        }
    }
}

#[test]
fn whitespace_modes_normalize_and_align_lines() {
    let ours = "  alpha   beta  \ngamma delta\n";
    let theirs = " alpha beta\ngamma   delta\n";
    let result = " alpha beta\ngammadelta\n";

    let exact = Comparison::new_with_whitespace(
        result,
        &[],
        &[],
        [Some(ours), Some(theirs)],
        &[],
        WhitespaceMode::Exact,
    );
    assert_eq!(exact.rows[0].changes[0], Some(LineChange::Replaced));
    assert_eq!(exact.rows[0].changes[1], None);
    assert_eq!(
        exact.between_sides(&exact.rows[0]),
        Some(LineChange::Replaced)
    );
    assert_eq!(exact.rows[1].changes[0], Some(LineChange::Replaced));

    let ignore_change = Comparison::new_with_whitespace(
        result,
        &[],
        &[],
        [Some(ours), Some(theirs)],
        &[],
        WhitespaceMode::IgnoreChange,
    );
    assert_eq!(ignore_change.rows[0].changes[0], None);
    assert_eq!(ignore_change.between_sides(&ignore_change.rows[0]), None);
    assert_eq!(ignore_change.rows[1].changes[0], Some(LineChange::Replaced));

    let ignore_all = Comparison::new_with_whitespace(
        result,
        &[],
        &[],
        [Some(ours), Some(theirs)],
        &[],
        WhitespaceMode::IgnoreAll,
    );
    assert_eq!(ignore_all.rows[0].changes[0], None);
    assert_eq!(ignore_all.rows[1].changes[0], None);
    assert_eq!(ignore_all.rows[1].changes[1], None);
    assert_eq!(ignore_all.between_sides(&ignore_all.rows[1]), None);
}

#[test]
fn inner_line_changes_and_apply_preserve_other_parts_of_line() {
    use crate::app::conflict::Dialog;
    use std::sync::Arc;

    let repo = fixture(Some("start\ntheirs\nend\n"));
    let working = "let alpha = 10; let beta = 20;\nstart\nmanual\nend\n";
    let ours = "let alpha = 1; let beta = 2;\nstart\nours\nend\n";
    repo.write("file", working);
    let mut review = prepare(&SYSTEM_GIT, &repo.0, "file", Action::Edit).unwrap();
    review.versions[1] = Some(ours.to_owned());

    let mut dialog = Dialog::new(repo.0.clone(), "file".into(), Action::Edit);
    dialog.set_review(Arc::new(review));

    let comparison = dialog.comparison.as_ref().unwrap();
    let changes = comparison.inner_line_changes(0, 0);
    assert_eq!(changes.len(), 2);
    assert_eq!(&comparison.sources[0][changes[0].side_bytes.clone()], "");
    assert_eq!(&comparison.result[changes[0].result_bytes.clone()], "0");
    assert_eq!(&comparison.result[changes[1].result_bytes.clone()], "0");

    // Apply only the first inner-line change (10 -> 1).
    let first_edit = comparison.inner_line_edit(0, 0, &changes[0]).unwrap();
    dialog.apply_inner_line(first_edit);
    assert!(
        dialog.draft.is_none(),
        "first non-overlapping edit stays in block mode"
    );
    let after_first = dialog.comparison.as_ref().unwrap();
    assert!(after_first
        .result
        .starts_with("let alpha = 1; let beta = 20;\n"));

    // Apply the second inner-line change on the same line (20 -> 2).
    let remaining = after_first.inner_line_changes(0, 0);
    assert_eq!(remaining.len(), 1);
    let second_edit = after_first.inner_line_edit(0, 0, &remaining[0]).unwrap();
    dialog.apply_inner_line(second_edit);
    let final_text = dialog
        .draft
        .as_deref()
        .unwrap_or_else(|| &dialog.comparison.as_ref().unwrap().result);
    assert!(final_text.starts_with("let alpha = 1; let beta = 2;\n"));

    // Whitespace-only inner-line changes are filtered when IgnoreChange is active.
    let ws_changes =
        inner_line_changes("foo   bar baz", "foo bar qux", WhitespaceMode::IgnoreChange);
    assert_eq!(ws_changes.len(), 1);
    assert_eq!(&"foo   bar baz"[ws_changes[0].side_bytes.clone()], "baz");
    assert_eq!(&"foo bar qux"[ws_changes[0].result_bytes.clone()], "qux");
}

#[test]
fn find_matches_across_panes_case_sensitivity_and_stepping() {
    use crate::app::conflict::{Dialog, Layout};
    use std::sync::Arc;

    let repo = fixture(Some("Alpha\nBeta\nalpha\n"));
    repo.write("file", "Alpha\nmanual\nend\n");
    let review = prepare(&SYSTEM_GIT, &repo.0, "file", Action::Edit).unwrap();
    let mut dialog = Dialog::new(repo.0.clone(), "file".into(), Action::Edit);
    dialog.layout = Layout::ThreeWay;
    dialog.set_review(Arc::new(review));

    dialog.open_find();
    dialog.find.query = "alpha".into();
    dialog.refresh_find_matches();
    // Matches: row 0 Working Tree ("Alpha"), row 0 Theirs ("Alpha"), row 2 Theirs ("alpha").
    assert!(dialog.find.matches.len() >= 3);
    assert_eq!(dialog.find.active, Some(0));

    dialog.step_find_match(true);
    assert_eq!(dialog.find.active, Some(1));
    dialog.step_find_match(false);
    assert_eq!(dialog.find.active, Some(0));
    dialog.step_find_match(false);
    assert_eq!(dialog.find.active, Some(dialog.find.matches.len() - 1));

    // Case-sensitive narrows to lowercase "alpha" only.
    dialog.find.case_sensitive = true;
    dialog.find.active = None;
    dialog.refresh_find_matches();
    assert_eq!(dialog.find.matches.len(), 1);
    assert_eq!(dialog.find.active, Some(0));
    assert_eq!(dialog.find.matches[0].column, 1);
}
