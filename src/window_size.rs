//! Remembered sizes for resizable native application windows.
//!
//! Uses [`egui::Context::viewport_rect`] as a cross-platform fallback when
//! `ViewportInfo::inner_rect` is unavailable (for example on Wayland, where
//! winit does not expose window positions).

use crate::app::conflict::WindowGeometry;
use eframe::egui::{self, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Identifies each resizable native window whose size is remembered across
/// close/reopen cycles and application restarts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WindowKind {
    History,
    Blame,
    ConflictSolver,
    IndexEditor,
    Investigate,
    ReviewBoard,
    StandardWindow,
    Preferences,
    RepositoryLlmSettings,
    #[cfg(windows)]
    MainWindow,
}

impl WindowKind {
    pub const fn key(self) -> &'static str {
        match self {
            Self::History => "history",
            Self::Blame => "blame",
            Self::ConflictSolver => "conflict_solver",
            Self::IndexEditor => "index_editor",
            Self::Investigate => "investigate",
            Self::ReviewBoard => "review_board",
            Self::StandardWindow => "standard_window",
            Self::Preferences => "preferences",
            Self::RepositoryLlmSettings => "repository_llm_settings",
            #[cfg(windows)]
            Self::MainWindow => "main_window",
        }
    }

    pub const fn allows_maximized(self) -> bool {
        !matches!(self, Self::Preferences | Self::RepositoryLlmSettings)
    }
}

/// Persisted logical client size (in egui points) and maximized flag.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedWindowSize {
    pub width: f32,
    pub height: f32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub maximized: bool,
}

impl SavedWindowSize {
    pub fn size(self) -> Vec2 {
        Vec2::new(self.width, self.height)
    }

    fn valid_size(self) -> Option<Vec2> {
        let size = self.size();
        is_valid_size(size).then_some(size)
    }
}

pub type WindowSizes = BTreeMap<String, SavedWindowSize>;

fn is_valid_size(size: Vec2) -> bool {
    size.x.is_finite() && size.y.is_finite() && size.x > 0.0 && size.y > 0.0
}

pub fn restored_size(
    sizes: &WindowSizes,
    kind: WindowKind,
    default_size: Vec2,
    min_size: Vec2,
) -> (Vec2, bool) {
    if let Some(saved) = sizes.get(kind.key()) {
        if let Some(size) = saved.valid_size() {
            return (
                size.max(min_size),
                kind.allows_maximized() && saved.maximized,
            );
        }
    }
    (default_size.max(min_size), false)
}

pub fn centered_position(outer: Rect, inner: Option<Rect>, size: Vec2) -> Pos2 {
    let decorations = inner.map_or(Vec2::ZERO, |inner| {
        (outer.size() - inner.size()).max(Vec2::ZERO)
    });
    outer.center() - (size + decorations) / 2.0
}

/// Initial geometry for a native window that defaults to the parent window's
/// size and placement when no remembered size exists yet.
pub fn initial_geometry_from_parent(
    ctx: &egui::Context,
    sizes: &WindowSizes,
    kind: WindowKind,
    min_size: Vec2,
) -> WindowGeometry {
    if let Some(saved) = sizes.get(kind.key()) {
        if let Some(size) = saved.valid_size() {
            let inner_size = size.max(min_size);
            let maximized = kind.allows_maximized() && saved.maximized;
            let outer_position = ctx.input(|input| {
                let viewport = input.viewport();
                viewport.outer_rect.map(|outer| {
                    if maximized {
                        outer.min
                    } else {
                        centered_position(outer, viewport.inner_rect, inner_size)
                    }
                })
            });
            return WindowGeometry {
                inner_size,
                outer_position,
                maximized,
            };
        }
    }
    let fallback_size = ctx.viewport_rect().size();
    ctx.input(|input| {
        let viewport = input.viewport();
        let inner_size = viewport
            .inner_rect
            .map_or(fallback_size, |rect| rect.size())
            .max(min_size);
        WindowGeometry {
            inner_size,
            outer_position: viewport.outer_rect.map(|rect| rect.min),
            maximized: kind.allows_maximized() && viewport.maximized.unwrap_or(false),
        }
    })
}

#[cfg(any(windows, test))]
pub const NEW_WINDOW_OFFSET: Vec2 = Vec2::splat(28.0);

/// Initial geometry for a new window that mirrors the spawning window's
/// current size and maximized state. Non-maximized windows open shifted by
/// `offset` from the spawning window's top-left corner; maximized windows
/// stay on the same monitor and keep any saved restored size for un-maximizing.
#[cfg(any(windows, test))]
pub fn mirrored_geometry(
    ctx: &egui::Context,
    sizes: &WindowSizes,
    kind: WindowKind,
    default_size: Vec2,
    min_size: Vec2,
    offset: Vec2,
) -> WindowGeometry {
    let (fallback_size, _) = restored_size(sizes, kind, default_size, min_size);
    let current_size = current_viewport_size(ctx);
    ctx.input(|input| {
        let viewport = input.viewport();
        let maximized = kind.allows_maximized() && viewport.maximized.unwrap_or(false);
        let inner_size = if maximized {
            sizes
                .get(kind.key())
                .and_then(|saved| saved.valid_size())
                .or(current_size)
                .unwrap_or(fallback_size)
                .max(min_size)
        } else {
            current_size.unwrap_or(fallback_size).max(min_size)
        };
        let outer_position = if maximized {
            viewport
                .inner_rect
                .or(viewport.outer_rect)
                .map(|rect| rect.min)
        } else {
            viewport.outer_rect.map(|rect| rect.min + offset)
        };
        WindowGeometry {
            inner_size,
            outer_position,
            maximized,
        }
    })
}

/// Initial geometry for a native window with an explicit default size,
/// centered over its parent window.
pub fn initial_centered_geometry(
    ctx: &egui::Context,
    sizes: &WindowSizes,
    kind: WindowKind,
    default_size: Vec2,
    min_size: Vec2,
) -> WindowGeometry {
    let (inner_size, maximized) = restored_size(sizes, kind, default_size, min_size);
    let outer_position = ctx.input(|input| {
        let viewport = input.viewport();
        viewport.outer_rect.map(|outer| {
            if maximized {
                outer.min
            } else {
                centered_position(outer, viewport.inner_rect, inner_size)
            }
        })
    });
    WindowGeometry {
        inner_size,
        outer_position,
        maximized,
    }
}

/// Current logical inner size of the active viewport, or `None` while
/// minimized, fullscreen, or uninitialized.
pub fn current_viewport_size(ctx: &egui::Context) -> Option<Vec2> {
    let (minimized, fullscreen, inner_rect_size) = ctx.input(|input| {
        let viewport = input.viewport();
        (
            viewport.minimized.unwrap_or(false),
            viewport.fullscreen.unwrap_or(false),
            viewport.inner_rect.map(|rect| rect.size()),
        )
    });
    if minimized || fullscreen {
        return None;
    }
    let size = inner_rect_size.unwrap_or_else(|| ctx.viewport_rect().size());
    is_valid_size(size).then_some(size)
}

/// Records the active viewport's current size (and maximized state when
/// allowed) under `kind`. Call only after the viewport has been revealed so
/// hidden first-frame sizes do not overwrite the remembered value.
pub fn record(ctx: &egui::Context, sizes: &mut WindowSizes, kind: WindowKind, min_size: Vec2) {
    let maximized = ctx.input(|input| input.viewport().maximized);
    let key = kind.key();

    if kind.allows_maximized() && maximized == Some(true) {
        let existing_size = sizes.get(key).and_then(|saved| saved.valid_size());
        let Some(size) = existing_size
            .or_else(|| current_viewport_size(ctx))
            .map(|size| size.max(min_size))
        else {
            return;
        };
        let next = SavedWindowSize {
            width: size.x,
            height: size.y,
            maximized: true,
        };
        if sizes.get(key) != Some(&next) {
            sizes.insert(key.to_owned(), next);
        }
        return;
    }

    let Some(size) = current_viewport_size(ctx) else {
        return;
    };
    let size = size.max(min_size);
    let next = SavedWindowSize {
        width: size.x,
        height: size.y,
        maximized: false,
    };
    if sizes.get(key) != Some(&next) {
        sizes.insert(key.to_owned(), next);
    }
}

#[cfg(test)]
mod tests;
