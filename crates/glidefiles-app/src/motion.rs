use crate::icons::{paint_icon, Icon};
use crate::theme::Palette;
use egui::{pos2, vec2, Color32, CornerRadius, Id, Response, Sense, Stroke, Ui, Vec2};

/// Standardized motion-craft timing constants (in seconds).
pub const T_PRESS: f32 = 0.11;
pub const T_HOVER: f32 = 0.14;
pub const T_POPOVER: f32 = 0.20;
pub const T_TOAST: f32 = 0.24;
#[allow(dead_code)]
pub const T_MOVE: f32 = 0.28;

/// Fast start, smooth deceleration — no overshoot, no bounce.
pub fn ease_out_expo(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t >= 1.0 {
        1.0
    } else {
        1.0 - (1.0 - t).powi(3)
    }
}

/// Accelerating curve for quick dismissals.
#[allow(dead_code)]
pub fn ease_in_exit(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t
}

/// Smooth RGBA interpolation on the compositor side.
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

pub fn with_alpha(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// Tactile icon-only toolbar button with smooth hover fill and subtle press contraction.
pub fn icon_button(
    ui: &mut Ui,
    id_seed: impl std::hash::Hash,
    icon: Icon,
    palette: &Palette,
    size: f32,
    active: bool,
    enabled: bool,
    tooltip: &str,
) -> Response {
    let id = ui.make_persistent_id(id_seed);
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::splat(size),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );

    let hover_t = ui.ctx().animate_bool_with_time(
        id.with("h"),
        enabled && (resp.hovered() || resp.has_focus()),
        T_HOVER,
    );
    let press_t = ui
        .ctx()
        .animate_bool_with_time(id.with("p"), enabled && resp.is_pointer_button_down_on(), T_PRESS);
    let active_t = ui.ctx().animate_bool_with_time(id.with("a"), active, T_HOVER);

    // Subtle press scale (0.95 feel via inset without moving layout)
    let inset = press_t * 1.4;
    let draw_rect = rect.shrink(inset);

    let bg = if active_t > 0.01 {
        lerp_color(palette.bg_hover, palette.accent_soft, active_t)
    } else {
        lerp_color(Color32::TRANSPARENT, palette.bg_hover, hover_t)
    };
    let border = if active_t > 0.01 {
        Stroke::new(1.0_f32, lerp_color(Color32::TRANSPARENT, with_alpha(palette.accent, 110), active_t))
    } else if resp.has_focus() {
        Stroke::new(1.5_f32, palette.accent)
    } else {
        Stroke::NONE
    };

    if bg.a() > 0 || border.width > 0.0 {
        ui.painter()
            .rect(draw_rect, CornerRadius::same(6), bg, border, egui::StrokeKind::Inside);
    }

    let icon_color = if !enabled {
        with_alpha(palette.text_muted, 90)
    } else if active {
        palette.accent
    } else {
        lerp_color(palette.text_secondary, palette.text_primary, hover_t)
    };

    paint_icon(ui.painter(), draw_rect.center(), 15.0, icon, icon_color);

    resp.on_hover_text(tooltip)
}

/// Toolbar button combining a crisp vector icon with a concise text label.
pub fn toolbar_chip_button(
    ui: &mut Ui,
    id_seed: impl std::hash::Hash,
    icon: Icon,
    label: &str,
    palette: &Palette,
    active: bool,
    show_label: bool,
    tooltip: &str,
) -> Response {
    let id = ui.make_persistent_id(id_seed);
    let height = 28.0;
    let font_id = egui::FontId::proportional(12.5);
    let text_galley = if show_label {
        Some(ui.painter().layout_no_wrap(label.to_string(), font_id, palette.text_primary))
    } else {
        None
    };
    let width = if let Some(ref g) = text_galley {
        10.0 + 15.0 + 6.0 + g.size().x + 10.0
    } else {
        height
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());

    let hover_t = ui.ctx().animate_bool_with_time(
        id.with("h"),
        resp.hovered() || resp.has_focus(),
        T_HOVER,
    );
    let press_t = ui
        .ctx()
        .animate_bool_with_time(id.with("p"), resp.is_pointer_button_down_on(), T_PRESS);
    let active_t = ui.ctx().animate_bool_with_time(id.with("a"), active, T_HOVER);

    let draw_rect = rect.shrink(press_t * 1.2);

    let base_bg = lerp_color(Color32::TRANSPARENT, palette.bg_hover, hover_t);
    let bg = lerp_color(base_bg, palette.accent_soft, active_t);
    let border = if active_t > 0.01 {
        Stroke::new(1.0_f32, with_alpha(palette.accent, (120.0 * active_t) as u8))
    } else if resp.has_focus() {
        Stroke::new(1.5_f32, palette.accent)
    } else {
        Stroke::NONE
    };

    if bg.a() > 0 || border.width > 0.0 {
        ui.painter()
            .rect(draw_rect, CornerRadius::same(6), bg, border, egui::StrokeKind::Inside);
    }

    let fg = if active {
        palette.accent
    } else {
        lerp_color(palette.text_secondary, palette.text_primary, hover_t)
    };

    if let Some(g) = text_galley {
        let icon_center = pos2(draw_rect.left() + 17.5, draw_rect.center().y);
        paint_icon(ui.painter(), icon_center, 14.5, icon, fg);
        let text_pos = pos2(draw_rect.left() + 30.0, draw_rect.center().y - g.size().y * 0.5);
        ui.painter().galley(text_pos, g, fg);
    } else {
        paint_icon(ui.painter(), draw_rect.center(), 15.0, icon, fg);
    }

    resp.on_hover_text(tooltip)
}

/// Custom animated toggle switch with subtle knob stretch during travel (motion-craft rule 3.2).
pub fn toggle_switch(ui: &mut Ui, id_seed: impl std::hash::Hash, on: &mut bool, palette: &Palette) -> Response {
    let id = ui.make_persistent_id(id_seed);
    let size = vec2(36.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }

    let t = ui.ctx().animate_bool_with_time(id, *on, 0.16);
    // Mid-travel stretch factor (~12% along horizontal motion vector)
    let stretch = (t * (1.0 - t) * 4.0).clamp(0.0, 1.0);
    let track_bg = lerp_color(palette.bg_raised, palette.accent, t);
    let track_stroke = if *on {
        Stroke::NONE
    } else {
        Stroke::new(1.0_f32, palette.border_strong)
    };
    ui.painter()
        .rect(rect, CornerRadius::same(10), track_bg, track_stroke, egui::StrokeKind::Inside);

    let knob_h = 14.0;
    let knob_w = knob_h * (1.0 + 0.14 * stretch);
    let travel = size.x - knob_h - 6.0;
    let knob_x = rect.left() + 3.0 + travel * ease_out_expo(t) - (knob_w - knob_h) * 0.5;
    let knob_rect = egui::Rect::from_min_size(
        pos2(knob_x, rect.center().y - knob_h * 0.5),
        vec2(knob_w, knob_h),
    );
    let knob_color = if *on {
        palette.on_accent
    } else {
        palette.text_secondary
    };
    ui.painter()
        .rect_filled(knob_rect, CornerRadius::same(7), knob_color);

    resp
}

/// Quiet hairline keycap badge for keyboard shortcuts (unslop signature detail).
pub fn keycap(ui: &mut Ui, text: &str, palette: &Palette) {
    let font_id = egui::FontId::monospace(10.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font_id, palette.text_muted);
    let size = galley.size() + vec2(10.0, 4.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(4),
        palette.bg_raised,
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );
    let pos = pos2(rect.center().x - galley.size().x * 0.5, rect.center().y - galley.size().y * 0.5);
    ui.painter().galley(pos, galley, palette.text_muted);
}

/// Paints a small vertical divider hairline between toolbar groups.
pub fn toolbar_divider(ui: &mut Ui, palette: &Palette, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, height), Sense::hover());
    ui.painter().line_segment(
        [
            pos2(rect.center().x, rect.top() + 5.0),
            pos2(rect.center().x, rect.bottom() - 5.0),
        ],
        Stroke::new(1.0_f32, palette.border),
    );
}

/// Helper to smoothly animate a floating card's entrance progress from 0 -> 1.
pub fn entrance_progress(ctx: &egui::Context, id: Id, duration: f32) -> f32 {
    let raw = ctx.animate_bool_with_time(id, true, duration);
    ease_out_expo(raw)
}
