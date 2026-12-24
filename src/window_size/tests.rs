use super::*;
use eframe::egui::{RawInput, ViewportId, ViewportInfo};

fn run_with_viewport(
    screen_size: Vec2,
    inner_rect: Option<Rect>,
    outer_rect: Option<Rect>,
    maximized: Option<bool>,
    minimized: Option<bool>,
    fullscreen: Option<bool>,
    mut f: impl FnMut(&egui::Context),
) {
    let ctx = egui::Context::default();
    let mut info = ViewportInfo {
        inner_rect,
        outer_rect,
        maximized,
        minimized,
        fullscreen,
        ..Default::default()
    };
    info.focused = Some(true);
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen_size)),
        ..Default::default()
    };
    input.viewports.insert(ViewportId::ROOT, info);
    let mut output = ctx.run_ui(input, |ui| f(ui.ctx()));
    output.textures_delta.clear();
}

#[test]
fn restored_size_clamps_to_minimum_and_respects_maximize_capability() {
    let mut sizes = WindowSizes::new();
    let min = Vec2::new(800.0, 480.0);
    let default = Vec2::new(1200.0, 800.0);

    assert_eq!(
        restored_size(&sizes, WindowKind::History, default, min),
        (default, false)
    );

    sizes.insert(
        WindowKind::History.key().to_owned(),
        SavedWindowSize {
            width: 600.0,
            height: 300.0,
            maximized: true,
        },
    );
    assert_eq!(
        restored_size(&sizes, WindowKind::History, default, min),
        (min, true)
    );

    sizes.insert(
        WindowKind::Preferences.key().to_owned(),
        SavedWindowSize {
            width: 920.0,
            height: 610.0,
            maximized: true,
        },
    );
    assert_eq!(
        restored_size(&sizes, WindowKind::Preferences, default, min),
        (Vec2::new(920.0, 610.0), false)
    );

    sizes.insert(
        WindowKind::Blame.key().to_owned(),
        SavedWindowSize {
            width: f32::NAN,
            height: 500.0,
            maximized: false,
        },
    );
    assert_eq!(
        restored_size(&sizes, WindowKind::Blame, default, min),
        (default, false)
    );
}

#[test]
fn record_falls_back_to_viewport_rect_when_inner_rect_is_missing_wayland() {
    let mut sizes = WindowSizes::new();
    let min = Vec2::new(800.0, 480.0);

    run_with_viewport(
        Vec2::new(1340.0, 860.0),
        None,
        None,
        Some(false),
        Some(false),
        Some(false),
        |ctx| record(ctx, &mut sizes, WindowKind::History, min),
    );

    assert_eq!(
        sizes.get(WindowKind::History.key()),
        Some(&SavedWindowSize {
            width: 1340.0,
            height: 860.0,
            maximized: false,
        })
    );
}

#[test]
fn record_preserves_unmaximized_size_when_maximized_and_ignores_minimized_or_fullscreen() {
    let mut sizes = WindowSizes::new();
    let min = Vec2::new(800.0, 480.0);

    // Normal size first.
    run_with_viewport(
        Vec2::new(1280.0, 760.0),
        Some(Rect::from_min_size(
            Pos2::new(100.0, 50.0),
            Vec2::new(1280.0, 760.0),
        )),
        None,
        Some(false),
        Some(false),
        Some(false),
        |ctx| record(ctx, &mut sizes, WindowKind::ConflictSolver, min),
    );

    // Maximize: keeps 1280x760 and marks maximized = true.
    run_with_viewport(
        Vec2::new(2560.0, 1400.0),
        Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(2560.0, 1400.0))),
        None,
        Some(true),
        Some(false),
        Some(false),
        |ctx| record(ctx, &mut sizes, WindowKind::ConflictSolver, min),
    );
    assert_eq!(
        sizes.get(WindowKind::ConflictSolver.key()),
        Some(&SavedWindowSize {
            width: 1280.0,
            height: 760.0,
            maximized: true,
        })
    );

    // Minimized and fullscreen must not overwrite the saved geometry.
    run_with_viewport(
        Vec2::new(100.0, 100.0),
        None,
        None,
        Some(false),
        Some(true),
        Some(false),
        |ctx| record(ctx, &mut sizes, WindowKind::ConflictSolver, min),
    );
    run_with_viewport(
        Vec2::new(3840.0, 2160.0),
        None,
        None,
        Some(false),
        Some(false),
        Some(true),
        |ctx| record(ctx, &mut sizes, WindowKind::ConflictSolver, min),
    );
    assert_eq!(
        sizes.get(WindowKind::ConflictSolver.key()),
        Some(&SavedWindowSize {
            width: 1280.0,
            height: 760.0,
            maximized: true,
        })
    );
}

#[test]
fn initial_geometry_from_parent_prefers_saved_size_over_parent_viewport() {
    let mut sizes = WindowSizes::new();
    let min = Vec2::new(800.0, 480.0);
    let parent_outer = Rect::from_min_size(Pos2::new(100.0, 80.0), Vec2::new(1600.0, 1000.0));
    let parent_inner = Rect::from_min_size(Pos2::new(108.0, 112.0), Vec2::new(1584.0, 960.0));

    // Without saved size, inherits parent viewport size and maximized state.
    run_with_viewport(
        parent_inner.size(),
        Some(parent_inner),
        Some(parent_outer),
        Some(true),
        Some(false),
        Some(false),
        |ctx| {
            let geometry = initial_geometry_from_parent(ctx, &sizes, WindowKind::Blame, min);
            assert_eq!(geometry.inner_size, parent_inner.size());
            assert_eq!(geometry.outer_position, Some(parent_outer.min));
            assert!(geometry.maximized);
        },
    );

    // With saved size, restores saved size and centers over parent.
    sizes.insert(
        WindowKind::Blame.key().to_owned(),
        SavedWindowSize {
            width: 1024.0,
            height: 640.0,
            maximized: false,
        },
    );
    run_with_viewport(
        parent_inner.size(),
        Some(parent_inner),
        Some(parent_outer),
        Some(true),
        Some(false),
        Some(false),
        |ctx| {
            let geometry = initial_geometry_from_parent(ctx, &sizes, WindowKind::Blame, min);
            assert_eq!(geometry.inner_size, Vec2::new(1024.0, 640.0));
            assert!(!geometry.maximized);
            assert_eq!(
                geometry.outer_position,
                Some(centered_position(
                    parent_outer,
                    Some(parent_inner),
                    Vec2::new(1024.0, 640.0)
                ))
            );
        },
    );
}

#[test]
fn mirrored_geometry_copies_current_size_maximized_state_and_cascades_non_maximized() {
    let min = Vec2::new(1100.0, 700.0);
    let default_size = Vec2::new(1440.0, 900.0);
    let mut sizes = WindowSizes::new();
    sizes.insert(
        WindowKind::History.key().to_owned(),
        SavedWindowSize {
            width: 1200.0,
            height: 760.0,
            maximized: true,
        },
    );

    // Non-maximized window: mirrors current inner size (ignoring saved size/maximized)
    // and shifts from the top-left corner by NEW_WINDOW_OFFSET.
    let current_outer = Rect::from_min_size(Pos2::new(120.0, 80.0), Vec2::new(1316.0, 839.0));
    let current_inner = Rect::from_min_size(Pos2::new(128.0, 111.0), Vec2::new(1300.0, 800.0));
    run_with_viewport(
        current_inner.size(),
        Some(current_inner),
        Some(current_outer),
        Some(false),
        Some(false),
        Some(false),
        |ctx| {
            let geometry = mirrored_geometry(
                ctx,
                &sizes,
                WindowKind::History,
                default_size,
                min,
                NEW_WINDOW_OFFSET,
            );
            assert_eq!(geometry.inner_size, Vec2::new(1300.0, 800.0));
            assert!(!geometry.maximized);
            assert_eq!(
                geometry.outer_position,
                Some(current_outer.min + NEW_WINDOW_OFFSET)
            );
        },
    );

    // Maximized window: mirrors maximized state, preserves saved restored size,
    // and anchors on the same monitor without applying the cascade offset.
    let max_outer = Rect::from_min_size(Pos2::new(1912.0, -8.0), Vec2::new(1936.0, 1056.0));
    let max_inner = Rect::from_min_size(Pos2::new(1920.0, 0.0), Vec2::new(1920.0, 1040.0));
    run_with_viewport(
        max_inner.size(),
        Some(max_inner),
        Some(max_outer),
        Some(true),
        Some(false),
        Some(false),
        |ctx| {
            let geometry = mirrored_geometry(
                ctx,
                &sizes,
                WindowKind::History,
                default_size,
                min,
                NEW_WINDOW_OFFSET,
            );
            assert_eq!(geometry.inner_size, Vec2::new(1200.0, 760.0));
            assert!(geometry.maximized);
            assert_eq!(geometry.outer_position, Some(max_inner.min));
        },
    );

    // Missing outer_rect (e.g. Wayland): keeps outer_position unset.
    run_with_viewport(
        Vec2::new(1280.0, 720.0),
        None,
        None,
        Some(false),
        Some(false),
        Some(false),
        |ctx| {
            let geometry = mirrored_geometry(
                ctx,
                &sizes,
                WindowKind::History,
                default_size,
                min,
                NEW_WINDOW_OFFSET,
            );
            assert_eq!(geometry.inner_size, Vec2::new(1280.0, 720.0));
            assert!(!geometry.maximized);
            assert_eq!(geometry.outer_position, None);
        },
    );
}
