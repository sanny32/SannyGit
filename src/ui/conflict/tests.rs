use super::ai_cancel_id;
use crate::app::conflict::Dialog;
use crate::app::{AiConnectionStatus, SannyGitApp};
use crate::conflict::Action;
use crate::llm::{SubscriptionProvider, TokenUsage};
use crate::models::Repository;
use crate::theme::ThemeChoice;
use eframe::egui::{
    self, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2,
};
use std::path::PathBuf;

const REPOSITORY: &str = r"D:\repositories\example";

fn solver_app(theme: ThemeChoice) -> SannyGitApp {
    let mut app = SannyGitApp::with_theme(theme);
    app.repository_list.repositories = vec![Repository {
        name: "Project".into(),
        path: REPOSITORY.into(),
    }];
    app.repository_list.selected_repository = 0;
    app.branches.current_branch = "main".into();
    let mut dialog = Dialog::new(PathBuf::from(REPOSITORY), "file.txt".into(), Action::Edit);
    dialog.cursor_position = Some((12, 4));
    dialog.last_ai_tokens = Some(TokenUsage {
        input: 2_048,
        output: 35,
        total: 2_083,
    });
    app.settings.llm_session_usage.total.total = 5_000;
    app.dialogs.conflict_dialog = Some(dialog);
    app
}

fn context_for(theme: ThemeChoice) -> Context {
    let context = Context::default();
    context.set_embed_viewports(true);
    crate::theme::install_fonts(&context);
    egui_extras::install_image_loaders(&context);
    theme.apply(&context);
    context
}

fn render(
    context: &Context,
    app: &mut SannyGitApp,
    size: Vec2,
    events: Vec<Event>,
) -> egui::FullOutput {
    let mut output = context.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ui| crate::ui::show(ui, app),
    );
    output.textures_delta.clear();
    output
}

fn text_rects(shapes: &[egui::epaint::ClippedShape], expected: &str) -> Vec<Rect> {
    shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            Shape::Text(text) if text.galley.job.text == expected => {
                Some(Rect::from_min_size(text.pos, text.galley.size()))
            }
            _ => None,
        })
        .collect()
}

fn dialog_ready(shapes: &[egui::epaint::ClippedShape]) -> Rect {
    text_rects(shapes, "Ready")
        .into_iter()
        .min_by(|left, right| left.top().total_cmp(&right.top()))
        .expect("Conflict Solver status")
}

fn provider_id() -> egui::Id {
    egui::Id::unique("conflict.status.provider")
}

fn provider_icon(context: &Context) -> Option<Rect> {
    context.data(|data| data.get_temp::<Rect>(provider_id()))
}

fn text_on_row(shapes: &[egui::epaint::ClippedShape], expected: &str, row_y: f32) -> Rect {
    text_rects(shapes, expected)
        .into_iter()
        .find(|rect| (rect.center().y - row_y).abs() < 8.0)
        .unwrap_or_else(|| panic!("missing {expected} on the status row"))
}

#[test]
fn status_bar_places_token_counts_before_the_provider_icon() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        for size in [Vec2::new(1100.0, 700.0), Vec2::new(1400.0, 900.0)] {
            let context = context_for(theme);
            let mut app = solver_app(theme);
            let _ = render(&context, &mut app, size, vec![]);
            let output = render(&context, &mut app, size, vec![]);
            let ready = dialog_ready(&output.shapes);
            let column = text_on_row(&output.shapes, "12:4", ready.center().y);
            let tokens = text_on_row(&output.shapes, "↑2.0k ↓35", ready.center().y);
            let icon = provider_icon(&context)
                .unwrap_or_else(|| panic!("provider icon missing in {theme:?} at {size:?}"));
            assert!(
                tokens.left() + 1.0 >= column.right(),
                "{theme:?} {size:?}: tokens {tokens:?} should follow the cursor {column:?}"
            );
            assert!(
                icon.left() + 1.0 >= tokens.right(),
                "{theme:?} {size:?}: icon {icon:?} should follow tokens {tokens:?}"
            );
            assert!(
                (icon.center().y - ready.center().y).abs() < 8.0,
                "{theme:?} {size:?}: icon left the status row, ready {ready:?} icon {icon:?}"
            );
            assert!(
                icon.bottom() < size.y - 26.0,
                "{theme:?} {size:?}: dialog icon fell into the main status bar {icon:?}"
            );

            app.settings.preferences.show_commit_token_usage = false;
            let hidden = render(&context, &mut app, size, vec![]);
            assert!(
                text_rects(&hidden.shapes, "↑2.0k ↓35").is_empty(),
                "{theme:?}: token summary stays visible when the preference is off"
            );
            assert_eq!(
                dialog_ready(&hidden.shapes).min,
                ready.min,
                "{theme:?}: hiding token counts moved the status message"
            );
            assert!(
                provider_icon(&context).is_some(),
                "{theme:?}: provider icon hides with the token counts"
            );
        }
    }
}

#[test]
fn signed_out_provider_leaves_the_dialog_status_without_an_icon() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let context = context_for(theme);
        let size = Vec2::new(1100.0, 700.0);
        let mut app = solver_app(theme);
        let _ = render(&context, &mut app, size, vec![]);
        let shown = render(&context, &mut app, size, vec![]);
        let ready = dialog_ready(&shown.shapes);
        assert!(provider_icon(&context).is_some());

        app.settings.llm_config.chatgpt_subscription = true;
        app.settings.llm_config.subscription_provider = SubscriptionProvider::Copilot;
        app.settings.settings_window.copilot_status = AiConnectionStatus::SignedOut;
        let hidden = render(&context, &mut app, size, vec![]);
        assert!(
            provider_icon(&context).is_none(),
            "{theme:?}: signed-out Copilot still paints a provider icon"
        );
        assert!(
            text_rects(&hidden.shapes, "↑2.0k ↓35").len() == 1,
            "{theme:?}: token summary disappeared with the signed-out icon"
        );
        assert_eq!(dialog_ready(&hidden.shapes).min, ready.min);
    }
}

#[test]
fn provider_icon_opens_ai_settings_for_the_conflict_repository() {
    let context = context_for(ThemeChoice::Light);
    let size = Vec2::new(1100.0, 700.0);
    let mut app = solver_app(ThemeChoice::Light);
    let _ = render(&context, &mut app, size, vec![]);
    let _ = render(&context, &mut app, size, vec![]);
    let target = provider_icon(&context).expect("provider icon").center();
    for pressed in [true, false] {
        render(
            &context,
            &mut app,
            size,
            vec![
                Event::PointerMoved(target),
                Event::PointerButton {
                    pos: target,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
    assert!(app.settings.settings_window.open);
    assert_eq!(
        app.settings.settings_window.page,
        crate::app::SettingsPage::Llm
    );
    assert!(app.settings.settings_window.llm_repository.is_none());

    let mut app = solver_app(ThemeChoice::Light);
    app.settings.repository_llm_instructions.insert(
        REPOSITORY.into(),
        "Solve conflicts in the project style.".into(),
    );
    let _ = render(&context, &mut app, size, vec![]);
    let _ = render(&context, &mut app, size, vec![]);
    let target = provider_icon(&context).expect("provider icon").center();
    for pressed in [true, false] {
        render(
            &context,
            &mut app,
            size,
            vec![
                Event::PointerMoved(target),
                Event::PointerButton {
                    pos: target,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
    assert_eq!(
        app.settings.settings_window.llm_repository.as_deref(),
        Some(REPOSITORY)
    );
}

#[test]
fn cancel_stays_beside_the_message_while_the_provider_icon_stays_at_the_right() {
    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let context = context_for(theme);
        let size = Vec2::new(1100.0, 700.0);
        let mut app = solver_app(theme);
        app.dialogs.conflict_dialog.as_mut().unwrap().ai_solving = true;
        let _ = render(&context, &mut app, size, vec![]);
        let output = render(&context, &mut app, size, vec![]);
        let message = text_rects(&output.shapes, "Resolving conflict with AI…")
            .into_iter()
            .min_by(|left, right| left.top().total_cmp(&right.top()))
            .unwrap_or_else(|| panic!("solving status missing in {theme:?}"));
        let cancel = context
            .data(|data| data.get_temp::<Rect>(ai_cancel_id()))
            .unwrap_or_else(|| panic!("cancel control missing in {theme:?}"));
        let icon =
            provider_icon(&context).unwrap_or_else(|| panic!("provider icon missing in {theme:?}"));
        let tokens = text_on_row(&output.shapes, "↑2.0k ↓35", message.center().y);
        assert!(
            cancel.left() >= message.right() - 1.0,
            "{theme:?}: cancel {cancel:?} overlaps the message {message:?}"
        );
        assert!(
            cancel.right() + 8.0 < tokens.left(),
            "{theme:?}: cancel {cancel:?} crowds the tokens {tokens:?}"
        );
        assert!(
            tokens.right() <= icon.left() + 1.0,
            "{theme:?}: tokens {tokens:?} overlap the icon {icon:?}"
        );
        assert!(
            (cancel.center().y - message.center().y).abs() < 8.0,
            "{theme:?}: cancel left the status row"
        );
    }
}

#[test]
fn find_bar_shortcuts_and_whitespace_markers_render_in_both_themes() {
    use crate::conflict::prepare;
    use crate::test_support::{TempRepo, SYSTEM_GIT};
    use std::sync::Arc;

    let repo = TempRepo::new();
    repo.write("file.txt", "hello base\tneedle\nsecond needle\n");
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "base"]);
    repo.git(&["checkout", "-b", "incoming"]);
    repo.write("file.txt", "hello theirs\tneedle\nsecond needle\n");
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "incoming"]);
    repo.git(&["checkout", "main"]);
    repo.write("file.txt", "hello ours\tneedle\nsecond needle\n");
    repo.git(&["add", "file.txt"]);
    repo.git(&["commit", "-m", "ours"]);
    assert!(crate::git::run(&SYSTEM_GIT, &repo.0, &["merge", "incoming"]).is_err());
    let review = Arc::new(prepare(&SYSTEM_GIT, &repo.0, "file.txt", Action::Edit).unwrap());

    for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
        let context = context_for(theme);
        let size = Vec2::new(1100.0, 700.0);
        let mut app = solver_app(theme);
        let dialog = app.dialogs.conflict_dialog.as_mut().unwrap();
        dialog.set_review(Arc::clone(&review));
        dialog.show_whitespace = true;

        // Open Find bar with Ctrl+F.
        let _ = render(&context, &mut app, size, vec![]);
        let _ = render(
            &context,
            &mut app,
            size,
            vec![Event::Key {
                key: egui::Key::F,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            }],
        );
        {
            let dialog = app.dialogs.conflict_dialog.as_mut().unwrap();
            assert!(dialog.find.open, "{theme:?}: Ctrl+F should open Find bar");
            dialog.find.query = "needle".into();
            dialog.refresh_find_matches();
        }
        let output = render(&context, &mut app, size, vec![]);
        for menu_title in ["File", "Edit", "View", "Go To"] {
            assert!(
                !text_rects(&output.shapes, menu_title).is_empty(),
                "{theme:?}: Conflict Solver menu '{menu_title}' missing"
            );
        }
        let find_label = text_rects(&output.shapes, "Find:")
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{theme:?}: Find bar label missing"));
        let query_text = text_rects(&output.shapes, "needle")
            .into_iter()
            .find(|rect| (rect.center().y - find_label.center().y).abs() < 4.0)
            .unwrap_or_else(|| {
                panic!(
                    "{theme:?}: Find input text is not vertically aligned with Find: ({find_label:?})"
                )
            });
        let case_label = text_rects(&output.shapes, "Aa")
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{theme:?}: Match case button missing"));
        assert!(
            (query_text.center().y - case_label.center().y).abs() < 2.0,
            "{theme:?}: Find input text {query_text:?} and Aa {case_label:?} are misaligned"
        );
        assert!(
            !text_rects(&output.shapes, "·").is_empty(),
            "{theme:?}: space whitespace marker missing"
        );
        assert!(
            !text_rects(&output.shapes, "→").is_empty(),
            "{theme:?}: tab whitespace marker missing"
        );

        // Close Find bar with Escape.
        let _ = render(
            &context,
            &mut app,
            size,
            vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(
            !app.dialogs.conflict_dialog.as_ref().unwrap().find.open,
            "{theme:?}: Escape should close Find bar"
        );
    }
}
