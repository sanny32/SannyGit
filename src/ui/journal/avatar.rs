use eframe::egui::{Color32, FontId, Painter, Pos2};

pub(super) fn draw_avatar_initial(
    painter: &Painter,
    center: Pos2,
    author: &str,
    font_size: f32,
    color: Color32,
) {
    let galley = painter.layout_no_wrap(
        author_initial(author),
        FontId::proportional(font_size),
        color,
    );
    if galley.mesh_bounds.is_positive() {
        // Center the rendered glyphs within the badge, independent of the line metrics.
        painter.galley(
            center - galley.mesh_bounds.center().to_vec2(),
            galley,
            color,
        );
    }
}

fn author_initial(author: &str) -> String {
    author
        .chars()
        .find(|ch| !ch.is_whitespace())
        .unwrap_or('?')
        .to_uppercase()
        .to_string()
}
