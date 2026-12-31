//! TablePlus-inspired UI animation primitives, empty states, and micro-interactions.

use egui::{
    Align2, Color32, Context, CornerRadius, Id, Pos2, Rect, Stroke, Ui, Vec2, pos2, vec2,
};

use crate::driver::{DbKind, Environment};
use crate::theme::{
    border_width, control_h_sm, font, font_mono_medium, font_sans_medium, font_sans_semibold,
    is_neo, palette, stroke,
};

/// Linearly interpolates between two `Color32` values.
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 * inv + b.r() as f32 * t).round() as u8,
        (a.g() as f32 * inv + b.g() as f32 * t).round() as u8,
        (a.b() as f32 * inv + b.b() as f32 * t).round() as u8,
        (a.a() as f32 * inv + b.a() as f32 * t).round() as u8,
    )
}

/// Smooth ease-out cubic curve (`0..=1` -> `0..=1`).
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Smoothly animates a boolean state (`0.0` or `1.0`) using egui's animation clock.
pub fn anim_bool(ctx: &Context, id: Id, value: bool, duration_s: f32) -> f32 {
    ctx.animate_value_with_time(id, if value { 1.0 } else { 0.0 }, duration_s)
}

/// Smoothly animates a float target value (e.g. tab underline X or width).
pub fn anim_f32(ctx: &Context, id: Id, target: f32, duration_s: f32) -> f32 {
    ctx.animate_value_with_time(id, target, duration_s)
}

/// TablePlus-style signature accent color for each database environment.
pub fn env_accent_color(env: Environment) -> Color32 {
    match env {
        Environment::Local => Color32::from_rgb(0x22, 0xa0, 0x55),
        Environment::Staging => Color32::from_rgb(0x1f, 0x5f, 0xd1),
        Environment::Production => Color32::from_rgb(0xd9, 0x6b, 0x16),
    }
}

/// Color palette `(bg, fg, short_label)` for database engine badge pills.
pub fn engine_badge_colors(kind: DbKind) -> (Color32, Color32, &'static str) {
    match kind {
        DbKind::Postgres => (
            Color32::from_rgb(0xe6, 0xef, 0xfc),
            Color32::from_rgb(0x1f, 0x5f, 0xd1),
            "PG",
        ),
        DbKind::Mysql => (
            Color32::from_rgb(0xe0, 0xf5, 0xf4),
            Color32::from_rgb(0x0f, 0x76, 0x6e),
            "MY",
        ),
        DbKind::Sqlite => (
            Color32::from_rgb(0xfe, 0xf3, 0xc7),
            Color32::from_rgb(0x92, 0x40, 0x0e),
            "SQ",
        ),
    }
}

/// Draws a compact color-coded database engine pill (`PG` or `MY`).
pub fn engine_badge(ui: &mut Ui, kind: DbKind) {
    let p = palette();
    let neo = is_neo();
    let (bg, fg, short) = engine_badge_colors(kind);
    let galley = ui
        .painter()
        .layout_no_wrap(short.to_string(), font_mono_medium(font::SMALL), if neo { p.text } else { fg });
    let pad_x = 6.0;
    let desired = vec2(galley.size().x + pad_x * 2.0, control_h_sm());
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let radius = CornerRadius::same(if neo { 0 } else { 4 });
    if neo {
        ui.painter()
            .rect_filled(rect.translate(vec2(2.0, 2.0)), radius, p.border);
    }
    ui.painter().rect_filled(rect, radius, bg);
    if neo {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(stroke::NEO, p.border),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().galley(
        pos2(rect.left() + pad_x, rect.center().y - galley.size().y * 0.5),
        galley,
        if neo { p.text } else { fg },
    );
}

/// Draws a crisp TablePlus-style environment strip along the very top of a panel.
/// In Neo-Brutalism mode the strip is bolder (5px) with a 1.5px black bottom rule.
pub fn env_accent_strip(ui: &Ui, env: Environment, busy: bool) {
    let neo = is_neo();
    let rect = ui.max_rect();
    let strip_h = if neo { 3.0 } else { 2.0 };
    let strip = Rect::from_min_max(rect.left_top(), pos2(rect.right(), rect.top() + strip_h));
    let base = env_accent_color(env);
    ui.painter().rect_filled(strip, CornerRadius::ZERO, base);
    if neo {
        ui.painter().hline(
            strip.x_range(),
            strip.bottom(),
            Stroke::new(stroke::THIN, Color32::from_rgb(0x11, 0x11, 0x11)),
        );
    }

    if busy {
        let t = ui.input(|i| i.time) as f32;
        let phase = (t * 0.95).fract();
        let band_w = (strip.width() * 0.24).clamp(90.0, 260.0);
        let x0 = strip.left() - band_w + phase * (strip.width() + band_w * 2.0);
        let highlight = Rect::from_min_max(
            pos2(x0.max(strip.left()), strip.top()),
            pos2((x0 + band_w).min(strip.right()), strip.bottom()),
        );
        if highlight.width() > 1.0 {
            ui.painter().rect_filled(
                highlight,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(255, 255, 255, 170),
            );
        }
        ui.ctx().request_repaint();
    }
}

/// Draws a status dot indicating live/active connection state without forcing idle repaints.
pub fn pulsing_dot(ui: &mut Ui, color: Color32, active: bool) {
    let size = Vec2::splat(14.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let center = rect.center();
    let painter = ui.painter();

    if active {
        painter.circle_filled(
            center,
            6.0,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 44),
        );
    }

    painter.circle_filled(center, 3.6, color);
}

/// Draws a smooth rotating arc spinner centered at `center`.
pub fn spinner_arc(ui: &Ui, center: Pos2, radius: f32, stroke_width: f32, color: Color32) {
    let t = ui.input(|i| i.time) as f32;
    let start_angle = t * 5.2;
    let sweep = std::f32::consts::PI * 1.35;
    let segments = 18;

    let mut pts = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let a = start_angle + sweep * (i as f32 / segments as f32);
        pts.push(pos2(center.x + radius * a.cos(), center.y + radius * a.sin()));
    }

    ui.painter().circle_stroke(
        center,
        radius,
        Stroke::new(
            stroke_width,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 45),
        ),
    );
    ui.painter()
        .add(egui::Shape::line(pts, Stroke::new(stroke_width, color)));
    ui.ctx().request_repaint();
}

/// Allocates and paints a compact inline spinner widget.
pub fn inline_spinner(ui: &mut Ui, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    spinner_arc(ui, rect.center(), size * 0.36, 1.8, color);
}

/// Draws a sleek 2px sweeping indeterminate progress bar across `rect`.
pub fn indeterminate_bar(ui: &Ui, rect: Rect, color: Color32) {
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 30),
    );

    let t = ui.input(|i| i.time) as f32;
    let phase = (t * 1.15).fract();
    let seg_w = (rect.width() * 0.28).clamp(60.0, 220.0);
    let x0 = rect.left() - seg_w + phase * (rect.width() + seg_w * 2.0);
    let bar = Rect::from_min_max(
        pos2(x0.max(rect.left()), rect.top()),
        pos2((x0 + seg_w).min(rect.right()), rect.bottom()),
    );
    if bar.width() > 1.0 {
        painter.rect_filled(bar, CornerRadius::same(1), color);
    }
    ui.ctx().request_repaint();
}

/// Draws TablePlus-style animated sliding underline for a horizontal tab strip.
pub fn sliding_tab_underline(
    ui: &Ui,
    id: Id,
    target_left: f32,
    target_right: f32,
    bottom_y: f32,
    color: Color32,
) {
    let neo = is_neo();
    let anim_l = anim_f32(ui.ctx(), id.with("l"), target_left, 0.17);
    let anim_r = anim_f32(ui.ctx(), id.with("r"), target_right, 0.17);
    let h = if neo { 4.0 } else { 2.5 };
    let underline = Rect::from_min_max(pos2(anim_l, bottom_y - h), pos2(anim_r, bottom_y));
    ui.painter().rect_filled(
        underline,
        CornerRadius::same(if neo { 0 } else { 1 }),
        if neo {
            Color32::from_rgb(0x11, 0x11, 0x11)
        } else {
            color
        },
    );
}

/// Paints an animated skeleton shimmer grid while data is loading.
pub fn shimmer_skeleton_table(ui: &mut Ui, col_count: usize, row_count: usize) {
    let p = palette();
    let t = ui.input(|i| i.time) as f32;
    let cols = col_count.clamp(2, 8);
    let rows = row_count.clamp(4, 14);
    let avail_w = ui.available_width().max(240.0);
    let row_h = 36.0;
    let col_w = avail_w / cols as f32;

    let (full_rect, _) =
        ui.allocate_exact_size(vec2(avail_w, (rows + 1) as f32 * row_h), egui::Sense::hover());
    let painter = ui.painter();

    let (base_c, shine_c) = if is_neo() {
        (
            Color32::from_rgb(0xf2, 0xe8, 0xc9),
            Color32::from_rgb(0xff, 0xf6, 0xd8),
        )
    } else {
        (
            Color32::from_rgb(0xed, 0xf0, 0xf5),
            Color32::from_rgb(0xf8, 0xfa, 0xfd),
        )
    };

    for c in 0..cols {
        let x = full_rect.left() + c as f32 * col_w + 14.0;
        let w = (col_w * 0.45).clamp(40.0, 96.0);
        let pill = Rect::from_min_size(pos2(x, full_rect.top() + 12.0), vec2(w, 10.0));
        painter.rect_filled(pill, CornerRadius::same(4), base_c);
    }
    painter.hline(
        full_rect.x_range(),
        full_rect.top() + 34.0,
        Stroke::new(if is_neo() { 1.8 } else { 1.0 }, p.border),
    );

    for r in 0..rows {
        let y = full_rect.top() + 34.0 + r as f32 * row_h;
        for c in 0..cols {
            let phase = (t * 2.3 - r as f32 * 0.16 - c as f32 * 0.1).sin() * 0.5 + 0.5;
            let color = lerp_color(base_c, shine_c, phase * 0.88);
            let pseudo = ((r * 37 + c * 17) % 40) as f32 / 100.0;
            let w = (col_w * (0.42 + pseudo)).clamp(36.0, col_w - 28.0);
            let x = full_rect.left() + c as f32 * col_w + 14.0;
            let pill = Rect::from_min_size(pos2(x, y + 12.0), vec2(w, 12.0));
            painter.rect_filled(pill, CornerRadius::same(4), color);
        }
        painter.hline(
            full_rect.x_range(),
            y + row_h,
            Stroke::new(1.0, p.border_subtle),
        );
    }

    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(24));
}

/// Returns semantic pill colors `(bg, fg)` for recognizable status/boolean values.
pub fn status_pill_colors(val: &str) -> Option<(Color32, Color32)> {
    match val.trim().to_ascii_lowercase().as_str() {
        "paid" | "active" | "completed" | "success" | "succeeded" | "approved" | "shipped"
        | "true" | "ok" | "online" => Some((
            Color32::from_rgb(0xe3, 0xf5, 0xe8),
            Color32::from_rgb(0x1d, 0x6f, 0x3c),
        )),
        "pending" | "processing" | "waiting" | "draft" | "queued" | "in_progress"
        | "partially_paid" | "unpaid" => Some((
            Color32::from_rgb(0xfe, 0xf3, 0xd6),
            Color32::from_rgb(0x9a, 0x5b, 0x13),
        )),
        "failed" | "cancelled" | "canceled" | "refunded" | "error" | "rejected" | "expired"
        | "inactive" | "false" | "blocked" => Some((
            Color32::from_rgb(0xfe, 0xec, 0xec),
            Color32::from_rgb(0x9b, 0x1c, 0x1c),
        )),
        _ => None,
    }
}

/// Draws a compact semantic pill chip in the cell (TablePlus-style status readability).
pub fn draw_value_pill(ui: &mut Ui, label: &str, bg: Color32, fg: Color32) {
    let neo = is_neo();
    let p = palette();
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        font_mono_medium(font::SMALL),
        if neo { p.text } else { fg },
    );
    let pad = vec2(6.0, 2.0);
    let desired = galley.size() + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let radius = CornerRadius::same(if neo { 0 } else { 10 });
    ui.painter().rect_filled(rect, radius, bg);
    if neo {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(border_width() * 0.5, p.border),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter()
        .galley(rect.min + pad, galley, if neo { p.text } else { fg });
}

/// Renders a static empty-state database hero without forcing continuous idle repaints.
pub fn animated_empty_hero(ui: &mut Ui, title: &str, subtitle: &str, icon_glyph: &str) {
    let p = palette();
    let neo = is_neo();

    let (hero_rect, _) = ui.allocate_exact_size(vec2(120.0, 96.0), egui::Sense::hover());
    let center = hero_rect.center();
    let painter = ui.painter();

    if neo {
        let card = Rect::from_center_size(center, vec2(74.0, 64.0));
        let radius = CornerRadius::ZERO;
        painter.rect_filled(card.translate(vec2(7.0, 7.0)), radius, p.border);
        painter.rect_filled(card, radius, p.accent);
        painter.rect_stroke(
            card,
            radius,
            Stroke::new(3.2, p.border),
            egui::StrokeKind::Inside,
        );
        painter.text(
            center,
            Align2::CENTER_CENTER,
            icon_glyph,
            font_mono_medium(20.0),
            p.text,
        );
    } else {
        painter.circle_filled(
            center,
            40.0,
            Color32::from_rgba_unmultiplied(0x1f, 0x5f, 0xd1, 16),
        );
        painter.circle_filled(
            center,
            30.0,
            Color32::from_rgba_unmultiplied(0x1f, 0x5f, 0xd1, 26),
        );
        painter.circle_filled(center, 24.0, p.bg);
        painter.circle_stroke(
            center,
            24.0,
            Stroke::new(1.5, Color32::from_rgb(0xc7, 0xd7, 0xf7)),
        );
        painter.text(
            center,
            Align2::CENTER_CENTER,
            icon_glyph,
            font_mono_medium(15.0),
            p.accent,
        );
    }

    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(title)
            .font(font_sans_semibold(16.0))
            .color(p.text),
    );
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(subtitle)
            .font(font_sans_medium(12.5))
            .color(p.secondary),
    );
}

/// Subtle celebratory sparkle burst rendered near the bottom-right when an action succeeds.
/// Returns `true` when the animation has finished.
pub fn sparkle_burst(ctx: &Context, origin: Pos2, elapsed_s: f32) -> bool {
    let duration = 0.78;
    if elapsed_s >= duration {
        return true;
    }
    let progress = (elapsed_s / duration).clamp(0.0, 1.0);
    let ease = ease_out_cubic(progress);
    let fade = (1.0 - progress).powi(2);

    let colors = [
        Color32::from_rgb(0x22, 0xa0, 0x55),
        Color32::from_rgb(0x1f, 0x5f, 0xd1),
        Color32::from_rgb(0xf5, 0x9e, 0x0b),
        Color32::from_rgb(0x10, 0xb9, 0x81),
        Color32::from_rgb(0x63, 0x66, 0xf1),
    ];

    egui::Area::new(Id::unique("sparkle_burst_overlay"))
        .order(egui::Order::Tooltip)
        .fixed_pos(Pos2::ZERO)
        .interactable(false)
        .show(ctx, |ui| {
            let painter = ui.painter();
            for i in 0..14 {
                let angle = -std::f32::consts::PI * 0.95
                    + (i as f32 / 13.0) * std::f32::consts::PI * 1.15;
                let speed = 42.0 + ((i * 29) % 38) as f32;
                let dist = speed * ease;
                let gravity = 28.0 * progress * progress;
                let p = pos2(
                    origin.x + angle.cos() * dist,
                    origin.y + angle.sin() * dist + gravity,
                );
                let r = (3.4 - progress * 2.1).max(1.2);
                let base = colors[i % colors.len()];
                let c = Color32::from_rgba_unmultiplied(
                    base.r(),
                    base.g(),
                    base.b(),
                    (240.0 * fade) as u8,
                );
                painter.circle_filled(p, r, c);
            }
        });

    ctx.request_repaint_after(std::time::Duration::from_millis(16));
    false
}

/// Draws a floating animated toast notification in the bottom-right corner.
/// Returns `true` if the toast has expired and should be cleared by the caller.
pub fn show_toast(
    ctx: &Context,
    message: &str,
    is_error: bool,
    elapsed_s: f32,
    duration_s: f32,
) -> bool {
    if elapsed_s >= duration_s {
        return true;
    }

    let enter_t = ease_out_cubic((elapsed_s / 0.22).clamp(0.0, 1.0));
    let exit_t = if elapsed_s > duration_s - 0.28 {
        ((duration_s - elapsed_s) / 0.28).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let alpha_f = (enter_t * exit_t).clamp(0.0, 1.0);
    let slide_y = (1.0 - enter_t) * 18.0 + (1.0 - exit_t) * 10.0;

    let neo = is_neo();
    let (bg_base, border_base, fg_base, accent_base, icon) = if is_error {
        if neo {
            (
                Color32::from_rgb(0xff, 0x8b, 0x6b),
                Color32::from_rgb(0x11, 0x11, 0x11),
                Color32::from_rgb(0x11, 0x11, 0x11),
                Color32::from_rgb(0x11, 0x11, 0x11),
                "!",
            )
        } else {
            (
                Color32::from_rgb(0xff, 0xf5, 0xf5),
                Color32::from_rgb(0xf2, 0xb8, 0xb8),
                Color32::from_rgb(0x88, 0x13, 0x13),
                Color32::from_rgb(0xc8, 0x28, 0x28),
                "!",
            )
        }
    } else if neo {
        (
            Color32::from_rgb(0xa3, 0xe6, 0x35),
            Color32::BLACK,
            Color32::BLACK,
            Color32::BLACK,
            "✓",
        )
    } else {
        (
            Color32::from_rgb(0x18, 0x1f, 0x2c),
            Color32::from_rgb(0x2a, 0x34, 0x47),
            Color32::WHITE,
            Color32::from_rgb(0x34, 0xd3, 0x99),
            "✓",
        )
    };

    let with_alpha = |c: Color32| {
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (c.a() as f32 * alpha_f) as u8)
    };

    let screen = ctx.content_rect();
    let max_w = (screen.width() - 32.0).clamp(180.0, 380.0);

    egui::Area::new(Id::unique("floating_toast"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos2(screen.right() - 18.0, screen.bottom() - 48.0 + slide_y))
        .pivot(Align2::RIGHT_BOTTOM)
        .interactable(false)
        .show(ctx, |ui| {
            let text_galley = ui.painter().layout(
                message.to_string(),
                font_sans_medium(12.5),
                with_alpha(fg_base),
                max_w - 52.0,
            );
            let pad_y = 10.0;
            let box_w = (text_galley.size().x + 48.0).clamp(180.0, max_w);
            let box_h = text_galley.size().y + pad_y * 2.0 + 3.0;
            let (rect, _) = ui.allocate_exact_size(vec2(box_w, box_h), egui::Sense::hover());

            let painter = ui.painter();
            let radius = CornerRadius::same(if neo { 0 } else { 8 });
            let shadow = if neo {
                rect.translate(vec2(6.0, 6.0))
            } else {
                rect.translate(vec2(0.0, 4.0))
            };
            let shadow_c = if neo {
                Color32::from_rgba_unmultiplied(0, 0, 0, (255.0 * alpha_f) as u8)
            } else {
                Color32::from_rgba_unmultiplied(0, 0, 0, (44.0 * alpha_f) as u8)
            };
            painter.rect_filled(shadow, radius, shadow_c);
            painter.rect_filled(rect, radius, with_alpha(bg_base));
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(if neo { 3.0 } else { 1.0 }, with_alpha(border_base)),
                egui::StrokeKind::Inside,
            );

            let icon_center = pos2(rect.left() + 20.0, rect.center().y - 1.5);
            painter.circle_filled(
                icon_center,
                9.0,
                Color32::from_rgba_unmultiplied(
                    accent_base.r(),
                    accent_base.g(),
                    accent_base.b(),
                    (46.0 * alpha_f) as u8,
                ),
            );
            painter.text(
                icon_center,
                Align2::CENTER_CENTER,
                icon,
                font_sans_medium(11.5),
                with_alpha(accent_base),
            );

            painter.galley(
                pos2(rect.left() + 36.0, rect.top() + pad_y - 1.0),
                text_galley,
                with_alpha(fg_base),
            );

            let progress = (1.0 - elapsed_s / duration_s).clamp(0.0, 1.0);
            let bar_rect = Rect::from_min_max(
                pos2(rect.left() + 2.0, rect.bottom() - 2.5),
                pos2(rect.left() + 2.0 + (rect.width() - 4.0) * progress, rect.bottom() - 0.5),
            );
            painter.rect_filled(bar_rect, CornerRadius::same(1), with_alpha(accent_base));
        });

    ctx.request_repaint_after(std::time::Duration::from_millis(16));
    false
}

/// Strips `-- line` and `/* block */` SQL comments before safety inspection.
fn strip_sql_comments(sql: &str) -> String {
    let chars: Vec<char> = sql.chars().collect();
    let mut out = String::with_capacity(sql.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '-' && i + 1 < chars.len() && chars[i + 1] == '-' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            out.push(' ');
            continue;
        }
        if chars[i] == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            out.push(' ');
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Returns a warning reason if SQL looks destructive (DROP, TRUNCATE, DELETE/UPDATE without WHERE).
pub fn destructive_sql_reason(sql: &str) -> Option<&'static str> {
    let t = crate::i18n::tr();
    let cleaned = strip_sql_comments(sql);
    let upper = cleaned
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_uppercase();
    if upper.contains("DROP TABLE") || upper.contains("DROP DATABASE") || upper.contains("DROP SCHEMA") {
        Some(t.danger_drop)
    } else if upper.contains("TRUNCATE ") {
        Some(t.danger_truncate)
    } else if upper
        .split(';')
        .map(str::trim)
        .any(|stmt| stmt.starts_with("DELETE ") && !stmt.contains(" WHERE "))
    {
        Some(t.danger_delete_all)
    } else if upper
        .split(';')
        .map(str::trim)
        .any(|stmt| stmt.starts_with("UPDATE ") && !stmt.contains(" WHERE "))
    {
        Some(t.danger_update_all)
    } else {
        None
    }
}

/// Renders a reusable confirmation modal. Returns `Some(true)` on confirm, `Some(false)` on cancel.
pub fn show_confirm_modal(
    ctx: &Context,
    id_salt: &str,
    title: &str,
    message: &str,
    confirm_label: &str,
    danger: bool,
) -> Option<bool> {
    let p = palette();
    let neo = is_neo();
    let screen = ctx.content_rect();
    let mut decision = None;

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        return Some(false);
    }

    egui::Area::new(Id::unique((id_salt, "backdrop")))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.left_top())
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 120),
            );
            if resp.clicked() {
                decision = Some(false);
            }
        });

    let border_c = if danger {
        Color32::from_rgb(0xdc, 0x26, 0x26)
    } else {
        p.border
    };
    let fill_c = if neo && danger {
        Color32::from_rgb(0xff, 0xe4, 0xe6)
    } else {
        p.bg
    };

    egui::Area::new(Id::unique((id_salt, "modal")))
        .order(egui::Order::Tooltip)
        .fixed_pos(screen.center())
        .pivot(Align2::CENTER_CENTER)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(fill_c)
                .stroke(Stroke::new(if neo { 3.5 } else { 1.5 }, border_c))
                .corner_radius(CornerRadius::same(if neo { 0 } else { 10 }))
                .shadow(if neo {
                    egui::Shadow {
                        offset: [8, 8],
                        blur: 0,
                        spread: 0,
                        color: Color32::BLACK,
                    }
                } else {
                    egui::Shadow {
                        offset: [0, 12],
                        blur: 28,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(15, 23, 42, 70),
                    }
                })
                .inner_margin(egui::Margin::symmetric(20, 16))
                .show(ui, |ui| {
                    ui.set_width(400.0);
                    ui.label(
                        egui::RichText::new(title)
                            .font(font_sans_semibold(15.5))
                            .color(if danger {
                                Color32::from_rgb(0x99, 0x1b, 0x1b)
                            } else {
                                p.text
                            }),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(message)
                            .font(font_sans_medium(12.5))
                            .color(p.text),
                    );
                    ui.add_space(14.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        if crate::theme::primary_button(ui, confirm_label).clicked() {
                            decision = Some(true);
                        }
                        if crate::theme::secondary_button(ui, crate::i18n::tr().discard).clicked() {
                            decision = Some(false);
                        }
                    });
                });
        });

    decision
}

/// Computes quick summary stats for a column across loaded rows.
pub fn compute_column_stats(rows: &[Vec<String>], col_idx: usize) -> String {
    let total = rows.len();
    let mut nulls = 0usize;
    let mut nums = Vec::new();
    for r in rows {
        match r.get(col_idx).map(String::as_str) {
            None | Some("NULL") => nulls += 1,
            Some(v) => {
                if let Ok(n) = v.parse::<f64>()
                    && n.is_finite()
                {
                    nums.push(n);
                }
            }
        }
    }
    if !nums.is_empty() {
        let sum: f64 = nums.iter().sum();
        let min = nums.iter().copied().fold(f64::INFINITY, f64::min);
        let max = nums.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let avg = sum / nums.len() as f64;
        format!("n={total} · null={nulls} · min={min:.2} · max={max:.2} · avg={avg:.2} · sum={sum:.2}")
    } else {
        format!("n={total} · null={nulls} · non-null={}", total.saturating_sub(nulls))
    }
}

/// Generates a dialect-accurate `CREATE TABLE` DDL skeleton with quoted identifiers.
pub fn generate_create_table_ddl(
    schema: &str,
    table: &str,
    columns: &[crate::driver::ColumnInfo],
) -> String {
    let st = crate::driver::TableStructure {
        schema: schema.to_string(),
        table: table.to_string(),
        kind: crate::driver::TableKind::Table,
        columns: columns.to_vec(),
        indexes: Vec::new(),
        foreign_keys: Vec::new(),
        checks: Vec::new(),
        raw_ddl: None,
    };
    generate_structure_ddl(crate::driver::DbKind::Postgres, &st)
}

/// Generates dialect-accurate DDL for a full `TableStructure`, including quoted identifiers,
/// `NOT NULL`, `DEFAULT`, single or composite `PRIMARY KEY`, `FOREIGN KEY`, `CHECK`, and indexes.
/// If the server returned verbatim `raw_ddl` (MySQL `SHOW CREATE TABLE` / SQLite `sqlite_master`),
/// it is preferred and formatted with a trailing semicolon.
pub fn generate_structure_ddl(
    kind: crate::driver::DbKind,
    structure: &crate::driver::TableStructure,
) -> String {
    let q = |ident: &str| crate::driver::quote_ident_for(kind, ident);
    let target = match kind {
        crate::driver::DbKind::Sqlite => q(&structure.table),
        _ => {
            if structure.schema.is_empty() {
                q(&structure.table)
            } else {
                format!("{}.{}", q(&structure.schema), q(&structure.table))
            }
        }
    };

    if let Some(raw) = structure.raw_ddl.as_deref() {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let mut out = if trimmed.ends_with(';') {
                trimmed.to_string()
            } else {
                format!("{trimmed};")
            };
            // Append non-primary explicit index definitions for SQLite when available.
            if kind == crate::driver::DbKind::Sqlite {
                for idx in &structure.indexes {
                    if !idx.is_primary && !idx.definition.trim().is_empty() {
                        let d = idx.definition.trim();
                        out.push('\n');
                        if d.ends_with(';') {
                            out.push_str(d);
                        } else {
                            out.push_str(d);
                            out.push(';');
                        }
                    }
                }
            }
            out.push('\n');
            return out;
        }
    }

    // Collect primary key columns ordered by composite `pk_position` when present.
    let mut pk_cols: Vec<(u16, usize, &str)> = structure
        .columns
        .iter()
        .enumerate()
        .filter(|(_, c)| c.is_primary_key)
        .map(|(i, c)| (c.pk_position.unwrap_or((i + 1) as u16), i, c.name.as_str()))
        .collect();
    pk_cols.sort_by_key(|(pos, i, _)| (*pos, *i));

    let single_inline_pk = pk_cols.len() == 1
        && structure.foreign_keys.is_empty()
        && structure.checks.is_empty();

    let mut body: Vec<String> = Vec::new();
    for col in &structure.columns {
        let mut line = format!("  {} {}", q(&col.name), col.data_type);
        if single_inline_pk && col.is_primary_key {
            line.push_str(" PRIMARY KEY");
        } else if !col.is_nullable {
            line.push_str(" NOT NULL");
        }
        if let Some(def) = col.default_value.as_deref()
            && !def.trim().is_empty()
        {
            line.push_str(" DEFAULT ");
            line.push_str(def.trim());
        }
        body.push(line);
    }

    if !single_inline_pk && !pk_cols.is_empty() {
        let pk_list: Vec<String> = pk_cols.iter().map(|(_, _, n)| q(n)).collect();
        body.push(format!("  PRIMARY KEY ({})", pk_list.join(", ")));
    }

    for fk in &structure.foreign_keys {
        let cols_sql = fk.columns.iter().map(|c| q(c)).collect::<Vec<_>>().join(", ");
        let ref_cols_sql = fk
            .ref_columns
            .iter()
            .map(|c| q(c))
            .collect::<Vec<_>>()
            .join(", ");
        let ref_tbl = match kind {
            crate::driver::DbKind::Sqlite => q(&fk.ref_table),
            _ => {
                if fk.ref_schema.is_empty() {
                    q(&fk.ref_table)
                } else {
                    format!("{}.{}", q(&fk.ref_schema), q(&fk.ref_table))
                }
            }
        };
        let mut clause = if fk.name.is_empty() {
            format!("  FOREIGN KEY ({cols_sql}) REFERENCES {ref_tbl} ({ref_cols_sql})")
        } else {
            format!(
                "  CONSTRAINT {} FOREIGN KEY ({cols_sql}) REFERENCES {ref_tbl} ({ref_cols_sql})",
                q(&fk.name)
            )
        };
        if !fk.on_update.is_empty() && !fk.on_update.eq_ignore_ascii_case("NO ACTION") {
            clause.push_str(" ON UPDATE ");
            clause.push_str(&fk.on_update);
        }
        if !fk.on_delete.is_empty() && !fk.on_delete.eq_ignore_ascii_case("NO ACTION") {
            clause.push_str(" ON DELETE ");
            clause.push_str(&fk.on_delete);
        }
        body.push(clause);
    }

    for chk in &structure.checks {
        let expr = chk.expression.trim();
        if expr.is_empty() {
            continue;
        }
        let body_expr = if expr.to_ascii_uppercase().starts_with("CHECK") {
            expr.to_string()
        } else {
            format!("CHECK ({expr})")
        };
        if chk.name.is_empty() {
            body.push(format!("  {body_expr}"));
        } else {
            body.push(format!("  CONSTRAINT {} {body_expr}", q(&chk.name)));
        }
    }

    let mut out = format!("CREATE TABLE {target} (\n{}\n);\n", body.join(",\n"));

    for idx in &structure.indexes {
        if idx.is_primary {
            continue;
        }
        if !idx.definition.trim().is_empty() {
            let d = idx.definition.trim();
            if d.ends_with(';') {
                out.push_str(d);
            } else {
                out.push_str(d);
                out.push(';');
            }
            out.push('\n');
        } else if !idx.columns.is_empty() {
            let unique = if idx.is_unique { "UNIQUE " } else { "" };
            let cols_sql = idx
                .columns
                .iter()
                .map(|c| q(c))
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!(
                "CREATE {unique}INDEX {} ON {target} ({cols_sql});\n",
                q(&idx.name)
            ));
        }
    }

    out
}

/// Renders a crisp destructive SQL safety confirmation modal.
/// Returns `Some(true)` if user confirms execution, `Some(false)` if cancelled.
/// When `is_production` is true, requires checking the explicit acknowledgment box.
pub fn show_destructive_sql_modal(
    ctx: &Context,
    sql: &str,
    reason: &str,
    is_production: bool,
    prod_ack: &mut bool,
) -> Option<bool> {
    let p = palette();
    let neo = is_neo();
    let screen = ctx.content_rect();
    let mut decision = None;

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        *prod_ack = false;
        return Some(false);
    }

    egui::Area::new(Id::unique("danger_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.left_top())
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 120),
            );
            if resp.clicked() {
                decision = Some(false);
            }
        });

    egui::Area::new(Id::unique("danger_modal"))
        .order(egui::Order::Tooltip)
        .fixed_pos(screen.center())
        .pivot(Align2::CENTER_CENTER)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(if neo {
                    Color32::from_rgb(0xff, 0xe4, 0xe6)
                } else {
                    p.bg
                })
                .stroke(Stroke::new(if neo { 3.5 } else { 1.5 }, Color32::from_rgb(0xdc, 0x26, 0x26)))
                .corner_radius(CornerRadius::same(if neo { 0 } else { 10 }))
                .shadow(if neo {
                    egui::Shadow {
                        offset: [8, 8],
                        blur: 0,
                        spread: 0,
                        color: Color32::BLACK,
                    }
                } else {
                    egui::Shadow {
                        offset: [0, 12],
                        blur: 28,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(15, 23, 42, 70),
                    }
                })
                .inner_margin(egui::Margin::symmetric(20, 16))
                .show(ui, |ui| {
                    ui.set_width(460.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let title = if is_production {
                            "Confirm Production Query"
                        } else {
                            crate::i18n::tr().danger_title
                        };
                        ui.label(
                            egui::RichText::new(title)
                                .font(font_sans_semibold(15.5))
                                .color(Color32::from_rgb(0x99, 0x1b, 0x1b)),
                        );
                        if is_production {
                            draw_value_pill(
                                ui,
                                "PROD",
                                Color32::from_rgb(0xdc, 0x26, 0x26),
                                Color32::WHITE,
                            );
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(reason)
                            .font(font_sans_medium(12.5))
                            .color(p.text),
                    );
                    ui.add_space(10.0);
                    let preview: String = sql.chars().take(240).collect();
                    egui::Frame::NONE
                        .fill(if neo { Color32::WHITE } else { p.panel })
                        .stroke(Stroke::new(1.0, p.border))
                        .corner_radius(CornerRadius::same(if neo { 0 } else { 6 }))
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new(preview)
                                    .font(font_mono_medium(11.5))
                                    .color(p.text),
                            );
                        });
                    if is_production {
                        ui.add_space(10.0);
                        ui.checkbox(
                            prod_ack,
                            egui::RichText::new("I understand this query runs against production")
                                .font(font_sans_medium(12.0))
                                .color(Color32::from_rgb(0x99, 0x1b, 0x1b)),
                        );
                    }
                    ui.add_space(14.0);
                    let can_confirm = !is_production || *prod_ack;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.add_enabled_ui(can_confirm, |ui| {
                            if crate::theme::primary_button(ui, crate::i18n::tr().danger_run_anyway)
                                .clicked()
                            {
                                decision = Some(true);
                            }
                        });
                        if crate::theme::secondary_button(ui, crate::i18n::tr().discard).clicked() {
                            decision = Some(false);
                        }
                    });
                });
        });

    if decision.is_some() {
        *prod_ack = false;
    }
    decision
}

/// Formats rows and columns as SQL `INSERT INTO ... VALUES (...);` statements.
pub fn format_sql_inserts(
    table: &str,
    columns: &[crate::driver::ColumnInfo],
    rows: &[Vec<String>],
) -> String {
    let col_list = columns
        .iter()
        .map(|c| c.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let mut out = String::new();
    for row in rows {
        let vals = columns
            .iter()
            .enumerate()
            .map(|(idx, col)| {
                let raw = row.get(idx).map(String::as_str).unwrap_or("NULL");
                if raw == "NULL" {
                    "NULL".to_string()
                } else if col.is_numeric && raw.parse::<f64>().is_ok() {
                    raw.to_string()
                } else {
                    format!("'{}'", raw.replace('\'', "''"))
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("INSERT INTO {table} ({col_list}) VALUES ({vals});\n"));
    }
    out
}

/// Renders a crisp keyboard shortcuts cheat-sheet overlay (`Cmd+/`).
pub fn show_shortcuts_modal(ctx: &Context, open: &mut bool) {
    if !*open {
        return;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        *open = false;
        return;
    }
    let p = palette();
    let neo = is_neo();
    let screen = ctx.content_rect();
    let mut close = false;

    egui::Area::new(Id::unique("shortcuts_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.left_top())
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 95),
            );
            if resp.clicked() {
                close = true;
            }
        });

    egui::Area::new(Id::unique("shortcuts_modal"))
        .order(egui::Order::Tooltip)
        .fixed_pos(screen.center())
        .pivot(Align2::CENTER_CENTER)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(p.bg)
                .stroke(Stroke::new(if neo { 3.0 } else { 1.0 }, p.border))
                .corner_radius(CornerRadius::same(if neo { 0 } else { 10 }))
                .shadow(if neo {
                    egui::Shadow {
                        offset: [8, 8],
                        blur: 0,
                        spread: 0,
                        color: Color32::BLACK,
                    }
                } else {
                    egui::Shadow {
                        offset: [0, 12],
                        blur: 28,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(15, 23, 42, 60),
                    }
                })
                .inner_margin(egui::Margin::symmetric(20, 16))
                .show(ui, |ui| {
                    ui.set_width(380.0);
                    let t = crate::i18n::tr();
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(t.pal_shortcuts)
                                .font(font_sans_semibold(15.0))
                                .color(p.text),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::theme::link_button(ui, "×").clicked() {
                                close = true;
                            }
                        });
                    });
                    ui.add_space(10.0);
                    for (keys, desc) in [
                        ("Cmd+K", t.sc_palette),
                        ("Cmd+P", t.sc_search_tables),
                        ("Cmd+E", t.sc_sql_editor),
                        ("Cmd+N", t.sc_connections),
                        ("Cmd+R", t.sc_refresh),
                        ("Cmd+S", t.sc_commit),
                        ("Cmd+Enter", t.sc_run_sql),
                        ("Cmd+Shift+M", t.sc_privacy_mask),
                        ("Cmd+/", t.sc_cheatsheet),
                        ("Double-Click", t.sc_edit_cell),
                        ("Right-Click", t.sc_copy_cell),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(keys)
                                    .font(font_mono_medium(11.5))
                                    .color(p.text),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(desc)
                                            .font(font_sans_medium(12.0))
                                            .color(p.secondary),
                                    );
                                },
                            );
                        });
                        ui.add_space(4.0);
                    }
                });
        });

    if close {
        *open = false;
    }
}

/// Renders a TablePlus-style Settings dialog (`Cmd+,`) with dedicated Appearance, Density,
/// macOS Window Vibrancy, and Language layers.
pub fn show_settings_modal(app: &mut crate::app::DbClientApp, ctx: &Context) {
    if !app.show_settings_modal {
        return;
    }
    let p = palette();
    let neo = is_neo();
    let bw = border_width();
    let mut close = false;

    egui::Area::new(Id::unique("settings_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let screen = ctx.content_rect();
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 100),
            );
            let (_, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            if resp.clicked() {
                close = true;
            }
        });

    egui::Area::new(Id::unique("settings_card"))
        .order(egui::Order::Tooltip)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(p.bg)
                .stroke(Stroke::new(bw, p.border))
                .corner_radius(CornerRadius::same(if neo { 0 } else { 10 }))
                .shadow(egui::Shadow {
                    offset: if neo { [5, 5] } else { [0, 12] },
                    blur: if neo { 0 } else { 28 },
                    spread: 0,
                    color: if neo {
                        p.border
                    } else {
                        Color32::from_rgba_unmultiplied(0, 0, 0, 56)
                    },
                })
                .inner_margin(egui::Margin::same(20))
                .show(ui, |ui| {
                    ui.set_width(440.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Settings")
                                .font(font_sans_semibold(15.5))
                                .color(p.text),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::theme::secondary_button_sized(ui, "Done", 64.0, 26.0)
                                .clicked()
                            {
                                close = true;
                            }
                        });
                    });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(10.0);

                    // Appearance -> Theme selector
                    ui.label(
                        egui::RichText::new("THEME")
                            .font(font_sans_semibold(10.5))
                            .color(p.muted),
                    );
                    ui.add_space(6.0);
                    let cur_theme = crate::theme::theme_mode();
                    let themes = [
                        crate::theme::ThemeMode::Clean,
                        crate::theme::ThemeMode::NeoBrutal,
                        crate::theme::ThemeMode::GlassLight,
                        crate::theme::ThemeMode::GlassDark,
                    ];
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        for mode in themes {
                            let selected = mode == cur_theme;
                            let resp = if selected {
                                crate::theme::primary_button(ui, mode.label())
                            } else {
                                crate::theme::secondary_button(ui, mode.label())
                            };
                            if resp.clicked() {
                                crate::theme::set_theme_mode(ctx, mode);
                            }
                        }
                    });

                    ui.add_space(14.0);

                    // Density
                    ui.label(
                        egui::RichText::new("DENSITY")
                            .font(font_sans_semibold(10.5))
                            .color(p.muted),
                    );
                    ui.add_space(6.0);
                    let cur_density = crate::theme::density_mode();
                    ui.horizontal(|ui| {
                        for (mode, lbl) in [
                            (crate::theme::DensityMode::Compact, "Compact"),
                            (crate::theme::DensityMode::Comfortable, "Comfortable"),
                        ] {
                            let resp = if mode == cur_density {
                                crate::theme::primary_button(ui, lbl)
                            } else {
                                crate::theme::secondary_button(ui, lbl)
                            };
                            if resp.clicked() {
                                crate::theme::set_density_mode(ctx, mode);
                            }
                        }
                    });

                    ui.add_space(14.0);

                    // Language
                    ui.label(
                        egui::RichText::new("LANGUAGE")
                            .font(font_sans_semibold(10.5))
                            .color(p.muted),
                    );
                    ui.add_space(6.0);
                    let cur_lang = crate::i18n::lang();
                    ui.horizontal(|ui| {
                        for (lang, lbl) in [
                            (crate::i18n::Language::En, "English"),
                            (crate::i18n::Language::Id, "Bahasa Indonesia"),
                        ] {
                            let resp = if lang == cur_lang {
                                crate::theme::primary_button(ui, lbl)
                            } else {
                                crate::theme::secondary_button(ui, lbl)
                            };
                            if resp.clicked() {
                                crate::i18n::set_lang(lang);
                                crate::theme::persist_settings();
                                ctx.request_repaint();
                            }
                        }
                    });

                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(10.0);

                    // Privacy & PII Data Masking
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("PRIVACY & DATA MASKING")
                                .font(font_sans_semibold(10.5))
                                .color(p.muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mode_lbl = if app.privacy_mask_enabled {
                                "ON"
                            } else {
                                "OFF"
                            };
                            let resp = if app.privacy_mask_enabled {
                                crate::theme::primary_button(ui, mode_lbl)
                            } else {
                                crate::theme::secondary_button_sized(ui, mode_lbl, 46.0, 22.0)
                            };
                            if resp
                                .on_hover_text("Toggle Privacy Mode (Cmd+Shift+M)")
                                .clicked()
                            {
                                app.toggle_privacy_mask();
                            }
                        });
                    });
                    ui.add_space(6.0);

                    let mut settings_changed = false;
                    ui.horizontal(|ui| {
                        if ui
                            .checkbox(&mut app.mask_on_production, "Auto-mask Production")
                            .changed()
                        {
                            settings_changed = true;
                        }
                        ui.add_space(10.0);
                        if ui
                            .checkbox(&mut app.mask_exports, "Mask clipboard exports")
                            .changed()
                        {
                            settings_changed = true;
                        }
                    });
                    ui.add_space(6.0);

                    let mut remove_idx: Option<usize> = None;
                    egui::ScrollArea::vertical()
                        .id_salt("mask_rules_scroll")
                        .max_height(132.0)
                        .show(ui, |ui| {
                            for (idx, rule) in app.mask_rules.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    if ui.checkbox(&mut rule.enabled, "").changed() {
                                        settings_changed = true;
                                    }
                                    ui.label(
                                        egui::RichText::new(&rule.pattern)
                                            .font(crate::theme::font_mono(11.5))
                                            .color(if rule.enabled { p.text } else { p.muted }),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if crate::theme::link_button(ui, "×").clicked() {
                                                remove_idx = Some(idx);
                                            }
                                            egui::ComboBox::from_id_salt(("mask_strat", idx))
                                                .selected_text(rule.strategy.label())
                                                .width(74.0)
                                                .show_ui(ui, |ui| {
                                                    for strat in
                                                        crate::masking::MaskStrategy::ALL
                                                    {
                                                        if ui
                                                            .selectable_value(
                                                                &mut rule.strategy,
                                                                strat,
                                                                strat.label(),
                                                            )
                                                            .changed()
                                                        {
                                                            settings_changed = true;
                                                        }
                                                    }
                                                });
                                        },
                                    );
                                });
                            }
                        });
                    if let Some(idx) = remove_idx {
                        app.mask_rules.remove(idx);
                        settings_changed = true;
                    }

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut app.new_mask_pattern)
                                .hint_text("*address* or tax_id")
                                .font(crate::theme::font_mono(11.0))
                                .desired_width(170.0),
                        );
                        egui::ComboBox::from_id_salt("new_mask_strat")
                            .selected_text(app.new_mask_strategy.label())
                            .width(74.0)
                            .show_ui(ui, |ui| {
                                for strat in crate::masking::MaskStrategy::ALL {
                                    ui.selectable_value(
                                        &mut app.new_mask_strategy,
                                        strat,
                                        strat.label(),
                                    );
                                }
                            });
                        if crate::theme::secondary_button_sized(ui, "+ Add", 56.0, 24.0).clicked() {
                            let pat = app.new_mask_pattern.trim().to_string();
                            if !pat.is_empty() {
                                app.mask_rules.push(crate::masking::MaskRule {
                                    pattern: pat,
                                    strategy: app.new_mask_strategy,
                                    enabled: true,
                                });
                                app.new_mask_pattern.clear();
                                settings_changed = true;
                            }
                        }
                        if crate::theme::link_button(ui, "Reset").clicked() {
                            app.mask_rules = crate::masking::default_mask_rules();
                            settings_changed = true;
                        }
                    });
                    if settings_changed {
                        app.persist_mask_settings();
                    }

                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Shortcut: {}",
                            crate::theme::shortcut_label(",")
                        ))
                        .font(crate::theme::font_mono(10.5))
                        .color(p.muted),
                    );
                });
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || close {
        app.show_settings_modal = false;
    }
}

/// Renders an Antigravity-style unified macOS titlebar where window traffic lights sit
/// directly inside the single top bar, with sidebar toggle, search, breadcrumb, and minimal actions.
pub fn show_unified_titlebar(app: &mut crate::app::DbClientApp, ui: &mut egui::Ui) {
    let p = palette();
    let neo = is_neo();
    let bw = border_width();
    let ctx = ui.ctx().clone();
    let left_inset: i8 = if cfg!(target_os = "macos") { 76 } else { 12 };

    let conn_name = app
        .active_connection()
        .map(|c| c.name.clone())
        .unwrap_or_default();
    let screen_title = match app.screen {
        crate::app::Screen::DataGrid => {
            if app.active_table.is_empty() {
                "Data Grid".to_string()
            } else {
                app.active_table.clone()
            }
        }
        crate::app::Screen::SqlEditor => app.active_sql_tab().title.clone(),
        crate::app::Screen::Connections => "Connections".to_string(),
    };
    let env = app
        .active_connection()
        .map(|c| c.environment)
        .unwrap_or(crate::driver::Environment::Local);
    let is_loading = match app.screen {
        crate::app::Screen::DataGrid => app.page_loading || app.tables_loading,
        crate::app::Screen::SqlEditor => app.active_sql_tab().running,
        crate::app::Screen::Connections => app.conn_busy,
    };

    egui::Panel::top("unified_titlebar")
        .exact_size(38.0)
        .frame(
            egui::Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(if neo { bw } else { 1.0 }, p.border_subtle))
                .inner_margin(egui::Margin {
                    left: left_inset,
                    right: 12,
                    top: 0,
                    bottom: 0,
                }),
        )
        .show(ui, |ui| {
            if app.is_live_connection {
                env_accent_strip(ui, env, is_loading);
            }

            // Allow dragging the window by grabbing empty space in the titlebar.
            let bar_rect = ui.max_rect();
            let drag_resp = ui.interact(
                bar_rect,
                Id::unique("unified_titlebar_drag"),
                egui::Sense::drag(),
            );
            if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }

            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                // Sidebar toggle (Antigravity-style split-box glyph)
                if matches!(
                    app.screen,
                    crate::app::Screen::DataGrid | crate::app::Screen::SqlEditor
                ) {
                    let (r, resp) =
                        ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                    let resp = resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Toggle Sidebar");
                    if resp.hovered() {
                        ui.painter().rect_filled(
                            r,
                            CornerRadius::same(if neo { 0 } else { 5 }),
                            p.hover,
                        );
                    }
                    let icon_r = egui::Rect::from_center_size(r.center(), Vec2::new(13.0, 11.0));
                    let icon_c = if app.show_sidebar { p.text } else { p.muted };
                    ui.painter().rect_stroke(
                        icon_r,
                        CornerRadius::same(2),
                        Stroke::new(1.2, icon_c),
                        egui::StrokeKind::Inside,
                    );
                    if app.show_sidebar {
                        let fill_r = egui::Rect::from_min_max(
                            icon_r.min,
                            pos2(icon_r.left() + 4.5, icon_r.bottom()),
                        );
                        ui.painter()
                            .rect_filled(fill_r, CornerRadius::same(1), icon_c);
                    } else {
                        ui.painter().vline(
                            icon_r.left() + 4.5,
                            icon_r.y_range(),
                            Stroke::new(1.2, icon_c),
                        );
                    }
                    if resp.clicked() {
                        app.show_sidebar = !app.show_sidebar;
                    }
                }

                // Search / Command Palette icon button
                let (sr, sresp) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                let sresp = sresp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("Search ({})", crate::theme::shortcut_label("K")));
                if sresp.hovered() {
                    ui.painter().rect_filled(
                        sr,
                        CornerRadius::same(if neo { 0 } else { 5 }),
                        p.hover,
                    );
                }
                let sc = sr.center() + egui::vec2(-1.0, -1.0);
                ui.painter()
                    .circle_stroke(sc, 4.2, Stroke::new(1.3, p.secondary));
                ui.painter().line_segment(
                    [sc + egui::vec2(3.0, 3.0), sc + egui::vec2(6.0, 6.0)],
                    Stroke::new(1.3, p.secondary),
                );
                if sresp.clicked() {
                    app.toggle_palette();
                }

                ui.add_space(6.0);

                // Breadcrumb: conn_name / active_table
                if !conn_name.is_empty() && app.screen != crate::app::Screen::Connections {
                    ui.label(
                        egui::RichText::new(&conn_name)
                            .font(font_sans_medium(12.5))
                            .color(p.secondary),
                    );
                    ui.label(
                        egui::RichText::new("/")
                            .font(font_sans_medium(12.5))
                            .color(p.muted),
                    );
                }
                ui.label(
                    egui::RichText::new(&screen_title)
                        .font(font_sans_semibold(12.5))
                        .color(p.text),
                );

                if app.privacy_mask_enabled {
                    ui.add_space(6.0);
                    let mask_pill = egui::Button::new(
                        egui::RichText::new("MASKED")
                            .font(font_sans_semibold(10.0))
                            .color(p.badge_staging_fg),
                    )
                    .fill(p.badge_staging_bg)
                    .corner_radius(CornerRadius::same(if neo { 0 } else { 4 }))
                    .stroke(Stroke::new(stroke::THIN, p.badge_staging_fg));
                    if ui
                        .add(mask_pill)
                        .on_hover_text("Privacy Mode active — click or press Cmd+Shift+M to toggle")
                        .clicked()
                    {
                        app.toggle_privacy_mask();
                    }
                }

                // Right-aligned minimal actions (Antigravity-style)
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    if crate::theme::secondary_button_sized(ui, "Settings", 0.0, 24.0)
                        .on_hover_text(crate::theme::shortcut_label(","))
                        .clicked()
                    {
                        app.show_settings_modal = true;
                    }

                    if app.screen == crate::app::Screen::DataGrid {
                        let lbl = if app.show_inspector {
                            "Inspector"
                        } else {
                            "Inspect"
                        };
                        if crate::theme::secondary_button_sized(ui, lbl, 0.0, 24.0)
                            .on_hover_text("Toggle Cell Inspector")
                            .clicked()
                        {
                            app.show_inspector = !app.show_inspector;
                        }
                    }

                    if app.is_live_connection {
                        let (pill_lbl, target) = match app.screen {
                            crate::app::Screen::DataGrid => {
                                ("SQL Editor", crate::app::Screen::SqlEditor)
                            }
                            crate::app::Screen::SqlEditor => {
                                ("Data Grid", crate::app::Screen::DataGrid)
                            }
                            crate::app::Screen::Connections => {
                                ("Data Grid", crate::app::Screen::DataGrid)
                            }
                        };
                        if crate::theme::secondary_button_sized(ui, pill_lbl, 0.0, 24.0).clicked() {
                            app.set_screen(target);
                        }
                    }
                });
            });
        });
}

/// Renders a TablePlus-style horizontal tab strip for all open live connections.
/// Allows instant switching between connections without disconnecting and a `+` button to open another.
pub fn show_connection_tabs(app: &mut crate::app::DbClientApp, ui: &mut egui::Ui) {
    if app.open_connections.is_empty() {
        return;
    }
    let p = palette();
    let neo = is_neo();
    let open_ids = app.open_connections.clone();
    let active_id = app.active_connection_id.clone();

    let mut switch_to: Option<String> = None;
    let mut close_id: Option<String> = None;
    let mut open_new = false;

    egui::Panel::top("open_connection_tabs")
        .exact_size(28.0)
        .frame(
            egui::Frame::NONE
                .fill(p.sidebar)
                .stroke(Stroke::new(crate::theme::border_width(), p.border))
                .inner_margin(egui::Margin::symmetric(8, 0)),
        )
        .show(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("open_conn_tabs_scroll")
                .show(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for cid in &open_ids {
                            let Some(cfg) = app.connections.iter().find(|c| &c.id == cid) else {
                                continue;
                            };
                            let is_active = cid == &active_id;
                            let dirty = app.pending_count_for_conn(cid) > 0;
                            let env_c = env_accent_color(cfg.environment);

                            let fill = if is_active {
                                p.bg
                            } else {
                                Color32::TRANSPARENT
                            };
                            let stroke_c = if is_active {
                                if neo { p.border } else { env_c }
                            } else {
                                Color32::TRANSPARENT
                            };
                            let resp = egui::Frame::NONE
                                .fill(fill)
                                .stroke(Stroke::new(if is_active { 1.0 } else { 0.0 }, stroke_c))
                                .corner_radius(CornerRadius::same(if neo { 0 } else { 6 }))
                                .inner_margin(egui::Margin::symmetric(8, 2))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;
                                        let (dot_r, _) = ui.allocate_exact_size(
                                            Vec2::splat(7.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(dot_r.center(), 3.2, env_c);

                                        let label = if dirty {
                                            format!("{} •", cfg.name)
                                        } else {
                                            cfg.name.clone()
                                        };
                                        let txt_resp = ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(label)
                                                    .font(if is_active {
                                                        font_sans_semibold(11.5)
                                                    } else {
                                                        font_sans_medium(11.5)
                                                    })
                                                    .color(if is_active { p.text } else { p.secondary }),
                                            )
                                            .sense(egui::Sense::click()),
                                        );
                                        if txt_resp.clicked() {
                                            switch_to = Some(cid.clone());
                                        }

                                        let x_resp = ui
                                            .add(
                                                egui::Label::new(
                                                    egui::RichText::new("×")
                                                        .font(font_sans_semibold(12.0))
                                                        .color(p.muted),
                                                )
                                                .sense(egui::Sense::click()),
                                            )
                                            .on_hover_text("Close connection");
                                        if x_resp.clicked() {
                                            close_id = Some(cid.clone());
                                        }
                                    });
                                })
                                .response;
                            if resp.clicked() && close_id.is_none() {
                                switch_to = Some(cid.clone());
                            }
                        }

                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("+")
                                        .font(font_sans_semibold(13.0))
                                        .color(p.secondary),
                                )
                                .frame(false)
                                .min_size(Vec2::new(22.0, 20.0)),
                            )
                            .on_hover_text("Open another connection")
                            .clicked()
                        {
                            open_new = true;
                        }
                    });
                });
        });

    if let Some(cid) = close_id {
        app.request_close_connection(&cid);
    } else if let Some(cid) = switch_to {
        app.switch_to_connection(&cid);
    } else if open_new {
        app.set_screen(crate::app::Screen::Connections);
    }
}

/// Formats rows and columns as RFC-4180 CSV text.
pub fn format_csv(columns: &[crate::driver::ColumnInfo], rows: &[Vec<String>]) -> String {
    fn escape_csv(val: &str) -> String {
        if val.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", val.replace('"', "\"\""))
        } else {
            val.to_string()
        }
    }
    let mut out = columns
        .iter()
        .map(|c| escape_csv(&c.name))
        .collect::<Vec<_>>()
        .join(",");
    out.push('\n');
    for row in rows {
        let line = row
            .iter()
            .map(|v| escape_csv(v))
            .collect::<Vec<_>>()
            .join(",");
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// Formats rows and columns as a GitHub-flavored Markdown table.
pub fn format_markdown(columns: &[crate::driver::ColumnInfo], rows: &[Vec<String>]) -> String {
    fn escape_md(val: &str) -> String {
        val.replace('|', "\\|")
            .replace("\r\n", "<br>")
            .replace('\n', "<br>")
            .replace('\r', "<br>")
    }
    if columns.is_empty() {
        return String::new();
    }
    let header = columns
        .iter()
        .map(|c| escape_md(&c.name))
        .collect::<Vec<_>>()
        .join(" | ");
    let sep = columns
        .iter()
        .map(|_| "---")
        .collect::<Vec<_>>()
        .join(" | ");
    let mut out = format!("| {header} |\n| {sep} |\n");
    for row in rows {
        let cells = (0..columns.len())
            .map(|idx| escape_md(row.get(idx).map(String::as_str).unwrap_or("")))
            .collect::<Vec<_>>()
            .join(" | ");
        out.push_str(&format!("| {cells} |\n"));
    }
    out
}

/// Formats rows and columns as pretty-printed JSON array text.
pub fn format_json(columns: &[crate::driver::ColumnInfo], rows: &[Vec<String>]) -> String {
    let items: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            let mut map = serde_json::Map::new();
            for (idx, col) in columns.iter().enumerate() {
                let raw = row.get(idx).map(String::as_str).unwrap_or("");
                let val = if raw == "NULL" {
                    serde_json::Value::Null
                } else {
                    serde_json::Value::String(raw.to_string())
                };
                map.insert(col.name.clone(), val);
            }
            serde_json::Value::Object(map)
        })
        .collect();
    serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".into())
}

/// Formats a SQL string with clean keyword line breaks & uppercase keywords.
pub fn format_sql(sql: &str) -> String {
    let clauses = [
        "SELECT", "FROM", "WHERE", "LEFT JOIN", "RIGHT JOIN", "INNER JOIN", "JOIN", "GROUP BY",
        "ORDER BY", "HAVING", "LIMIT", "OFFSET", "VALUES", "SET", "AND", "OR",
    ];
    let mut text = sql.split_whitespace().collect::<Vec<_>>().join(" ");
    for kw in clauses {
        let upper_needle = format!(" {kw} ");
        let lower_needle = format!(" {} ", kw.to_lowercase());
        if text.contains(&lower_needle) {
            text = text.replace(&lower_needle, &upper_needle);
        }
        if kw == "AND" || kw == "OR" {
            text = text.replace(&upper_needle, &format!("\n  {kw} "));
        } else {
            text = text.replace(&upper_needle, &format!("\n{kw} "));
        }
    }
    if text.to_lowercase().starts_with("select ") {
        text = format!("SELECT{}", &text[6..]);
    }
    text
}

/// Parses a `postgres://` or `mysql://` connection URL into `(kind, host, port, db, user, pass)`.
pub fn parse_connection_url(
    raw: &str,
) -> Option<(crate::driver::DbKind, String, u16, String, String, String)> {
    let trimmed = raw.trim();
    if let Some(path) = trimmed.strip_prefix("sqlite://") {
        return Some((
            crate::driver::DbKind::Sqlite,
            String::new(),
            0,
            path.to_string(),
            String::new(),
            String::new(),
        ));
    }
    let (kind, rest) = if let Some(r) = trimmed
        .strip_prefix("postgres://")
        .or_else(|| trimmed.strip_prefix("postgresql://"))
    {
        (crate::driver::DbKind::Postgres, r)
    } else if let Some(r) = trimmed.strip_prefix("mysql://") {
        (crate::driver::DbKind::Mysql, r)
    } else {
        return None;
    };

    let (authority, path_part) = rest.split_once('/').unwrap_or((rest, ""));
    let database = path_part.split('?').next().unwrap_or("").to_string();

    let (userinfo, hostport) = authority
        .rsplit_once('@')
        .map_or(("", authority), |(u, h)| (u, h));
    let (username, password) = if userinfo.is_empty() {
        (kind.default_username().to_string(), String::new())
    } else if let Some((u, pw)) = userinfo.split_once(':') {
        (u.to_string(), pw.to_string())
    } else {
        (userinfo.to_string(), String::new())
    };

    let (host, port) = if let Some((h, p_str)) = hostport.rsplit_once(':') {
        let port = p_str.parse::<u16>().unwrap_or(kind.default_port());
        (h.to_string(), port)
    } else {
        (hostport.to_string(), kind.default_port())
    };

    if host.is_empty() {
        return None;
    }
    Some((kind, host, port, database, username, password))
}

/// Renders the live Process List / Active Sessions modal (`pg_stat_activity` / `PROCESSLIST` / SQLite PRAGMAs)
/// with search filter, Cancel Query, and guarded Terminate Session actions.
pub fn show_process_list_modal(app: &mut crate::app::DbClientApp, ctx: &Context) {
    use crate::theme::{font_mono, link_button, primary_button, secondary_button};
    let p = palette();
    let neo = is_neo();
    let bw = border_width();
    let is_sqlite = app
        .active_connection()
        .is_some_and(|c| c.kind == crate::driver::DbKind::Sqlite);

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.show_process_list_modal = false;
        app.confirm_process_action = None;
        return;
    }

    let mut do_refresh = false;
    let mut do_close = false;
    let mut run_action: Option<(i64, bool)> = None;

    egui::Area::new(egui::Id::unique("process_list_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(0.0, 0.0))
        .show(ctx, |ui| {
            let screen = ctx.content_rect();
            let resp = ui.allocate_response(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(15, 23, 42, 110));
            if resp.clicked() {
                do_close = true;
            }
        });

    egui::Area::new(egui::Id::unique("process_list_modal"))
        .order(egui::Order::Tooltip)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(bw, p.border))
                .corner_radius(CornerRadius::same(if neo { 0 } else { 10 }))
                .shadow(if neo {
                    egui::Shadow::NONE
                } else {
                    egui::Shadow {
                        offset: [0, 12],
                        blur: 32,
                        spread: 0,
                        color: Color32::from_black_alpha(65),
                    }
                })
                .inner_margin(egui::Margin::symmetric(20, 16))
                .show(ui, |ui| {
                    let modal_w = (ctx.content_rect().width() - 80.0).clamp(520.0, 920.0);
                    ui.set_width(modal_w);

                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(if is_sqlite {
                                "SQLite Local Diagnostics"
                            } else {
                                "Process List / Active Sessions"
                            })
                            .font(font_sans_semibold(15.5))
                            .color(p.text),
                        );
                        if app.processes_loading {
                            ui.add_space(8.0);
                            inline_spinner(ui, 13.0, p.accent);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if link_button(ui, "×").clicked() {
                                do_close = true;
                            }
                            if secondary_button(ui, "Refresh").clicked() {
                                do_refresh = true;
                            }
                        });
                    });
                    ui.add_space(8.0);

                    ui.add(
                        egui::TextEdit::singleline(&mut app.process_search)
                            .hint_text("Filter by PID, user, state, or query...")
                            .font(font_mono(font::SMALL))
                            .desired_width(f32::INFINITY),
                    );
                    if let Some(ref err) = app.processes_error {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(err)
                                .font(font_sans_medium(font::SMALL))
                                .color(Color32::from_rgb(0x9b, 0x1c, 0x1c)),
                        );
                    }

                    if let Some((target_id, is_term)) = app.confirm_process_action {
                        ui.add_space(8.0);
                        let verb = if is_term {
                            "Terminate session"
                        } else {
                            "Cancel running query on"
                        };
                        egui::Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(0xdc, 0x26, 0x26, 20))
                            .stroke(Stroke::new(stroke::THIN, Color32::from_rgb(0xdc, 0x26, 0x26)))
                            .corner_radius(CornerRadius::same(if neo { 0 } else { 6 }))
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!("{verb} PID {target_id}?"))
                                            .font(font_sans_semibold(12.5))
                                            .color(Color32::from_rgb(0x99, 0x1b, 0x1b)),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if primary_button(
                                                ui,
                                                if is_term { "Terminate" } else { "Cancel Query" },
                                            )
                                            .clicked()
                                            {
                                                run_action = Some((target_id, is_term));
                                                app.confirm_process_action = None;
                                            }
                                            if secondary_button(ui, "Back").clicked() {
                                                app.confirm_process_action = None;
                                            }
                                        },
                                    );
                                });
                            });
                    }

                    ui.add_space(10.0);
                    let q = app.process_search.trim().to_ascii_lowercase();
                    let filtered: Vec<_> = app
                        .processes
                        .iter()
                        .filter(|pr| {
                            q.is_empty()
                                || pr.id.to_string().contains(&q)
                                || pr.user.to_ascii_lowercase().contains(&q)
                                || pr.database.to_ascii_lowercase().contains(&q)
                                || pr.state.to_ascii_lowercase().contains(&q)
                                || pr.query.to_ascii_lowercase().contains(&q)
                        })
                        .cloned()
                        .collect();

                    egui::ScrollArea::vertical()
                        .id_salt("process_list_scroll")
                        .max_height(380.0)
                        .show(ui, |ui| {
                            if filtered.is_empty() {
                                ui.label(
                                    egui::RichText::new(if app.processes_loading {
                                        "Loading active sessions…"
                                    } else {
                                        "No active sessions matching filter."
                                    })
                                    .font(font_sans_medium(font::SMALL))
                                    .color(p.muted),
                                );
                            } else {
                                for pr in &filtered {
                                    egui::Frame::NONE
                                        .fill(p.bg)
                                        .stroke(Stroke::new(stroke::THIN, p.border_subtle))
                                        .corner_radius(CornerRadius::same(if neo { 0 } else { 5 }))
                                        .inner_margin(egui::Margin::symmetric(10, 7))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    egui::RichText::new(format!("PID {}", pr.id))
                                                        .font(font_mono_medium(11.5))
                                                        .color(p.text),
                                                );
                                                let state_bg =
                                                    if pr.state.eq_ignore_ascii_case("active")
                                                        || pr.state.eq_ignore_ascii_case("query")
                                                    {
                                                        p.badge_local_bg
                                                    } else {
                                                        p.panel
                                                    };
                                                let state_fg =
                                                    if pr.state.eq_ignore_ascii_case("active")
                                                        || pr.state.eq_ignore_ascii_case("query")
                                                    {
                                                        p.badge_local_fg
                                                    } else {
                                                        p.muted
                                                    };
                                                draw_value_pill(ui, &pr.state, state_bg, state_fg);
                                                ui.label(
                                                    egui::RichText::new(format!(
                                                        "{} · {} · {} ms",
                                                        pr.user, pr.database, pr.duration_ms
                                                    ))
                                                    .font(font_mono(10.5))
                                                    .color(p.secondary),
                                                );
                                                if !is_sqlite {
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            if link_button(ui, "Terminate")
                                                                .clicked()
                                                            {
                                                                app.confirm_process_action =
                                                                    Some((pr.id, true));
                                                            }
                                                            if link_button(ui, "Cancel").clicked() {
                                                                app.confirm_process_action =
                                                                    Some((pr.id, false));
                                                            }
                                                        },
                                                    );
                                                }
                                            });
                                            if !pr.query.trim().is_empty() {
                                                ui.add_space(3.0);
                                                let snippet: String =
                                                    pr.query.chars().take(180).collect();
                                                ui.label(
                                                    egui::RichText::new(snippet)
                                                        .font(font_mono(11.0))
                                                        .color(p.muted),
                                                );
                                            }
                                        });
                                    ui.add_space(5.0);
                                }
                            }
                        });
                });
        });

    if do_close {
        app.show_process_list_modal = false;
        app.confirm_process_action = None;
    } else if do_refresh {
        app.refresh_process_list(ctx);
    } else if let Some((id, terminate)) = run_action {
        app.run_process_action(id, terminate, ctx);
    }
}

/// Renders the Global Cross-Table Data Search modal (`Cmd+Shift+F`).
pub fn show_global_search_modal(app: &mut crate::app::DbClientApp, ctx: &Context) {
    use crate::theme::{font_mono, link_button, primary_button, secondary_button};
    let p = palette();
    let neo = is_neo();
    let bw = border_width();
    let is_prod = app
        .active_connection()
        .is_some_and(|c| c.environment.is_read_only());

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.stop_global_search();
        app.show_global_search_modal = false;
        return;
    }

    let mut do_close = false;
    let mut do_search = false;
    let mut do_stop = false;
    let mut jump_hit: Option<crate::global_search::SearchHit> = None;

    egui::Area::new(egui::Id::unique("global_search_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(0.0, 0.0))
        .show(ctx, |ui| {
            let screen = ctx.content_rect();
            let resp = ui.allocate_response(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(15, 23, 42, 110));
            if resp.clicked() {
                do_close = true;
            }
        });

    egui::Area::new(egui::Id::unique("global_search_modal"))
        .order(egui::Order::Tooltip)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(bw, p.border))
                .corner_radius(CornerRadius::same(if neo { 0 } else { 10 }))
                .inner_margin(egui::Margin::symmetric(20, 16))
                .show(ui, |ui| {
                    let modal_w = (ctx.content_rect().width() - 80.0).clamp(520.0, 860.0);
                    ui.set_width(modal_w);

                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Global Cross-Table Data Search")
                                .font(font_sans_semibold(15.5))
                                .color(p.text),
                        );
                        if app.global_search_running {
                            ui.add_space(6.0);
                            inline_spinner(ui, 13.0, p.accent);
                            let (done, total) = app.global_search_progress;
                            ui.label(
                                egui::RichText::new(format!("{done} / {total} tables"))
                                    .font(font_mono(11.0))
                                    .color(p.muted),
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if link_button(ui, "×").clicked() {
                                do_close = true;
                            }
                        });
                    });
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut app.global_search_query)
                                .hint_text("Search value across all tables (e.g. ord_10482, alice@example.com)")
                                .font(font_mono(font::SMALL))
                                .desired_width((ui.available_width() - 180.0).max(200.0)),
                        );
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            do_search = true;
                        }
                        ui.checkbox(&mut app.global_search_exact, "Exact");
                        if app.global_search_running {
                            if secondary_button(ui, "Stop").clicked() {
                                do_stop = true;
                            }
                        } else if primary_button(ui, "Search").clicked() {
                            do_search = true;
                        }
                    });

                    if is_prod && !app.global_search_exact {
                        ui.add_space(6.0);
                        ui.checkbox(
                            &mut app.global_search_prod_ack,
                            "I understand full-text LIKE scan on PRODUCTION may scan many rows",
                        );
                    }

                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(format!("{} hit(s)", app.global_search_results.len()))
                            .font(font_mono(10.5))
                            .color(p.muted),
                    );
                    ui.add_space(4.0);

                    egui::ScrollArea::vertical()
                        .id_salt("global_search_results_scroll")
                        .max_height(340.0)
                        .show(ui, |ui| {
                            if app.global_search_results.is_empty() {
                                ui.label(
                                    egui::RichText::new(if app.global_search_running {
                                        "Scanning tables…"
                                    } else {
                                        "No matches yet."
                                    })
                                    .font(font_sans_medium(font::SMALL))
                                    .color(p.muted),
                                );
                            } else {
                                for hit in &app.global_search_results {
                                    let shown_val = app.mask_display_value(&hit.column, &hit.value);
                                    egui::Frame::NONE
                                        .fill(p.bg)
                                        .stroke(Stroke::new(stroke::THIN, p.border_subtle))
                                        .corner_radius(CornerRadius::same(if neo { 0 } else { 5 }))
                                        .inner_margin(egui::Margin::symmetric(10, 6))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                let title = format!(
                                                    "{}.{} · {} ({}={})",
                                                    hit.schema,
                                                    hit.table,
                                                    hit.column,
                                                    hit.pk_column,
                                                    hit.pk_value
                                                );
                                                if link_button(ui, &title).clicked() {
                                                    jump_hit = Some(hit.clone());
                                                }
                                                ui.label(
                                                    egui::RichText::new(shown_val)
                                                        .font(font_mono(11.0))
                                                        .color(p.secondary),
                                                );
                                            });
                                        });
                                    ui.add_space(4.0);
                                }
                            }
                        });
                });
        });

    if do_close {
        app.stop_global_search();
        app.show_global_search_modal = false;
    } else if do_stop {
        app.stop_global_search();
    } else if do_search {
        app.start_global_search(ctx);
    } else if let Some(hit) = jump_hit {
        app.stop_global_search();
        app.show_global_search_modal = false;
        app.select_table(&hit.table);
        app.selected_row_pk = Some(hit.pk_value);
        app.set_screen(crate::app::Screen::DataGrid);
        app.grid_view_mode = crate::app::GridViewMode::Data;
    }
}

/// Extracts `sslmode=` or `ssl-mode=` from a connection URL query string, if present.
pub fn parse_ssl_mode_from_url(raw: &str) -> Option<crate::driver::SslMode> {
    let (_, query) = raw.trim().split_once('?')?;
    for pair in query.split('&') {
        let Some((k, v)) = pair.split_once('=') else {
            continue;
        };
        if matches!(k.trim().to_ascii_lowercase().as_str(), "sslmode" | "ssl-mode") {
            return crate::driver::SslMode::from_url_param(v);
        }
    }
    None
}

#[cfg(test)]
mod ddl_tests {
    use super::*;
    use crate::driver::{
        CheckConstraintInfo, ColumnInfo, DbKind, ForeignKeyInfo, IndexInfo, TableKind,
        TableStructure,
    };

    #[test]
    fn generates_quoted_composite_pk_fk_check_and_indexes_for_postgres() {
        let st = TableStructure {
            schema: "public".into(),
            table: "order".into(),
            kind: TableKind::Table,
            columns: vec![
                ColumnInfo {
                    name: "tenant_id".into(),
                    data_type: "bigint".into(),
                    is_primary_key: true,
                    is_numeric: true,
                    is_nullable: false,
                    pk_position: Some(2),
                    ..Default::default()
                },
                ColumnInfo {
                    name: "user".into(),
                    data_type: "bigint".into(),
                    is_primary_key: true,
                    is_numeric: true,
                    is_nullable: false,
                    pk_position: Some(1),
                    ..Default::default()
                },
                ColumnInfo {
                    name: "status".into(),
                    data_type: "text".into(),
                    is_nullable: false,
                    default_value: Some("'pending'::text".into()),
                    ..Default::default()
                },
            ],
            indexes: vec![
                IndexInfo {
                    name: "order_pkey".into(),
                    columns: vec!["user".into(), "tenant_id".into()],
                    is_unique: true,
                    is_primary: true,
                    method: "btree".into(),
                    definition: String::new(),
                },
                IndexInfo {
                    name: "idx_order_status".into(),
                    columns: vec!["status".into()],
                    is_unique: false,
                    is_primary: false,
                    method: "btree".into(),
                    definition: String::new(),
                },
            ],
            foreign_keys: vec![ForeignKeyInfo {
                name: "fk_order_user".into(),
                columns: vec!["user".into()],
                ref_schema: "public".into(),
                ref_table: "users".into(),
                ref_columns: vec!["id".into()],
                on_update: "NO ACTION".into(),
                on_delete: "CASCADE".into(),
            }],
            checks: vec![CheckConstraintInfo {
                name: "chk_status".into(),
                expression: "CHECK (status <> '')".into(),
            }],
            raw_ddl: None,
        };

        let ddl = generate_structure_ddl(DbKind::Postgres, &st);
        assert!(ddl.contains("CREATE TABLE \"public\".\"order\" ("));
        assert!(ddl.contains("\"status\" text NOT NULL DEFAULT 'pending'::text"));
        assert!(ddl.contains("PRIMARY KEY (\"user\", \"tenant_id\")"));
        assert!(ddl.contains(
            "CONSTRAINT \"fk_order_user\" FOREIGN KEY (\"user\") REFERENCES \"public\".\"users\" (\"id\") ON DELETE CASCADE"
        ));
        assert!(ddl.contains("CONSTRAINT \"chk_status\" CHECK (status <> '')"));
        assert!(ddl.contains("CREATE INDEX \"idx_order_status\" ON \"public\".\"order\" (\"status\");"));
        assert!(!ddl.contains("order_pkey"));
    }

    #[test]
    fn generates_backtick_quoted_ddl_for_mysql_fallback() {
        let st = TableStructure {
            schema: "shop".into(),
            table: "order".into(),
            kind: TableKind::Table,
            columns: vec![ColumnInfo {
                name: "id".into(),
                data_type: "bigint".into(),
                is_primary_key: true,
                is_numeric: true,
                is_nullable: false,
                pk_position: Some(1),
                ..Default::default()
            }],
            indexes: Vec::new(),
            foreign_keys: Vec::new(),
            checks: Vec::new(),
            raw_ddl: None,
        };
        let ddl = generate_structure_ddl(DbKind::Mysql, &st);
        assert!(ddl.contains("CREATE TABLE `shop`.`order` ("));
        assert!(ddl.contains("`id` bigint PRIMARY KEY"));
    }

    #[test]
    fn prefers_raw_ddl_for_sqlite_and_appends_indexes() {
        let st = TableStructure {
            schema: "main".into(),
            table: "items".into(),
            kind: TableKind::Table,
            columns: Vec::new(),
            indexes: vec![IndexInfo {
                name: "idx_items_code".into(),
                columns: vec!["code".into()],
                is_unique: true,
                is_primary: false,
                method: "btree".into(),
                definition: "CREATE UNIQUE INDEX idx_items_code ON items(code)".into(),
            }],
            foreign_keys: Vec::new(),
            checks: Vec::new(),
            raw_ddl: Some("CREATE TABLE items (id INTEGER PRIMARY KEY, code TEXT)".into()),
        };
        let ddl = generate_structure_ddl(DbKind::Sqlite, &st);
        assert!(ddl.contains("CREATE TABLE items (id INTEGER PRIMARY KEY, code TEXT);"));
        assert!(ddl.contains("CREATE UNIQUE INDEX idx_items_code ON items(code);"));
    }
}
