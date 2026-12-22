//! Structured light palette, bundled fonts, and crisp widget styling inspired by ZapFast.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin,
    Response, RichText, Stroke, TextStyle, Ui, Vec2, Visuals,
};

use crate::driver::Environment;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Clean,
    NeoBrutal,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Clean => "Clean Light",
            Self::NeoBrutal => "Neo-Brutalism",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Clean => Self::NeoBrutal,
            Self::NeoBrutal => Self::Clean,
        }
    }
}

static NEO_ACTIVE: AtomicBool = AtomicBool::new(true);

pub fn is_neo() -> bool {
    NEO_ACTIVE.load(Ordering::Relaxed)
}

pub fn theme_mode() -> ThemeMode {
    if is_neo() {
        ThemeMode::NeoBrutal
    } else {
        ThemeMode::Clean
    }
}

pub fn palette() -> Palette {
    if is_neo() { NEO_PALETTE } else { PALETTE }
}

pub fn set_theme_mode(ctx: &Context, mode: ThemeMode) {
    NEO_ACTIVE.store(mode == ThemeMode::NeoBrutal, Ordering::Relaxed);
    apply_visuals(ctx, mode);
    ctx.request_repaint();
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub sidebar: Color32,
    pub hover: Color32,
    pub border: Color32,
    pub border_subtle: Color32,
    pub text: Color32,
    pub secondary: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub on_accent: Color32,
    pub badge_local_bg: Color32,
    pub badge_local_fg: Color32,
    pub badge_staging_bg: Color32,
    pub badge_staging_fg: Color32,
    pub badge_prod_bg: Color32,
    pub badge_prod_fg: Color32,
    pub pending_cell: Color32,
    pub pending_bar: Color32,
    pub pending_border: Color32,
    pub sql_keyword: Color32,
    pub sql_string: Color32,
    pub sql_number: Color32,
    pub sql_comment: Color32,
}

pub const PALETTE: Palette = Palette {
    bg: Color32::WHITE,
    panel: Color32::from_rgb(0xf4, 0xf6, 0xf9),
    sidebar: Color32::from_rgb(0xf7, 0xf8, 0xfa),
    hover: Color32::from_rgb(0xec, 0xf0, 0xf6),
    border: Color32::from_rgb(0xdf, 0xe3, 0xea),
    border_subtle: Color32::from_rgb(0xec, 0xef, 0xf4),
    text: Color32::from_rgb(0x14, 0x19, 0x23),
    secondary: Color32::from_rgb(0x5a, 0x64, 0x75),
    muted: Color32::from_rgb(0x84, 0x90, 0xa3),
    accent: Color32::from_rgb(0x1f, 0x5f, 0xd1),
    accent_hover: Color32::from_rgb(0x19, 0x4f, 0xb0),
    on_accent: Color32::WHITE,
    badge_local_bg: Color32::from_rgb(0xe3, 0xf5, 0xe8),
    badge_local_fg: Color32::from_rgb(0x1d, 0x6f, 0x3c),
    badge_staging_bg: Color32::from_rgb(0xe6, 0xef, 0xfc),
    badge_staging_fg: Color32::from_rgb(0x1f, 0x5f, 0xd1),
    badge_prod_bg: Color32::from_rgb(0xfe, 0xf0, 0xd8),
    badge_prod_fg: Color32::from_rgb(0x9a, 0x5b, 0x13),
    pending_cell: Color32::from_rgb(0xfd, 0xe8, 0xa6),
    pending_bar: Color32::from_rgb(0xff, 0xf6, 0xd9),
    pending_border: Color32::from_rgb(0xf0, 0xdc, 0xa0),
    sql_keyword: Color32::from_rgb(0x6b, 0x21, 0xa8),
    sql_string: Color32::from_rgb(0x1d, 0x6f, 0x3c),
    sql_number: Color32::from_rgb(0x1f, 0x5f, 0xd1),
    sql_comment: Color32::from_rgb(0x84, 0x90, 0xa3),
};

/// High-contrast Neo-Brutalism palette: warm cream canvas, pitch-black ink, acid yellow accent.
pub const NEO_PALETTE: Palette = Palette {
    bg: Color32::from_rgb(0xff, 0xfd, 0xf5),
    panel: Color32::from_rgb(0xff, 0xf4, 0xd6),
    sidebar: Color32::from_rgb(0xf6, 0xf0, 0xe0),
    hover: Color32::from_rgb(0xff, 0xea, 0x9f),
    border: Color32::from_rgb(0x11, 0x11, 0x11),
    border_subtle: Color32::from_rgb(0x22, 0x22, 0x22),
    text: Color32::from_rgb(0x11, 0x11, 0x11),
    secondary: Color32::from_rgb(0x33, 0x33, 0x33),
    muted: Color32::from_rgb(0x55, 0x55, 0x55),
    accent: Color32::from_rgb(0xff, 0xe1, 0x35),
    accent_hover: Color32::from_rgb(0xff, 0xd0, 0x00),
    on_accent: Color32::from_rgb(0x11, 0x11, 0x11),
    badge_local_bg: Color32::from_rgb(0x7c, 0xf3, 0xb0),
    badge_local_fg: Color32::from_rgb(0x11, 0x11, 0x11),
    badge_staging_bg: Color32::from_rgb(0x93, 0xc5, 0xfd),
    badge_staging_fg: Color32::from_rgb(0x11, 0x11, 0x11),
    badge_prod_bg: Color32::from_rgb(0xff, 0x8b, 0x6b),
    badge_prod_fg: Color32::from_rgb(0x11, 0x11, 0x11),
    pending_cell: Color32::from_rgb(0xff, 0xea, 0x70),
    pending_bar: Color32::from_rgb(0xff, 0xe1, 0x35),
    pending_border: Color32::from_rgb(0x11, 0x11, 0x11),
    sql_keyword: Color32::from_rgb(0x7c, 0x3a, 0xed),
    sql_string: Color32::from_rgb(0x04, 0x78, 0x57),
    sql_number: Color32::from_rgb(0x1d, 0x4e, 0xd8),
    sql_comment: Color32::from_rgb(0x66, 0x66, 0x66),
};

pub fn font_sans_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("sans-medium".into()))
}

pub fn font_sans_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("sans-semibold".into()))
}

pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn font_mono_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("mono-medium".into()))
}

/// Bundles IBM Plex Sans and JetBrains Mono directly into the binary and applies light theme visuals.
pub fn install_theme(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "ibm_plex_sans".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/IBMPlexSans-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "ibm_plex_sans_medium".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/IBMPlexSans-Medium.ttf"
        ))),
    );
    fonts.font_data.insert(
        "ibm_plex_sans_semibold".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/IBMPlexSans-SemiBold.ttf"
        ))),
    );
    fonts.font_data.insert(
        "jetbrains_mono".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/JetBrainsMono-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "jetbrains_mono_medium".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/JetBrainsMono-Medium.ttf"
        ))),
    );

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "ibm_plex_sans".into());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "jetbrains_mono".into());
    fonts
        .families
        .entry(FontFamily::Name("sans-medium".into()))
        .or_default()
        .push("ibm_plex_sans_medium".into());
    fonts
        .families
        .entry(FontFamily::Name("sans-semibold".into()))
        .or_default()
        .push("ibm_plex_sans_semibold".into());
    fonts
        .families
        .entry(FontFamily::Name("mono-medium".into()))
        .or_default()
        .push("jetbrains_mono_medium".into());

    ctx.set_fonts(fonts);
    apply_visuals(ctx, theme_mode());
}

/// Applies `egui` widget visuals and spacing for the active `ThemeMode`.
pub fn apply_visuals(ctx: &Context, mode: ThemeMode) {
    let p = match mode {
        ThemeMode::Clean => PALETTE,
        ThemeMode::NeoBrutal => NEO_PALETTE,
    };
    let neo = mode == ThemeMode::NeoBrutal;
    let radius = if neo {
        CornerRadius::same(4)
    } else {
        CornerRadius::same(6)
    };
    let stroke_w = if neo { 1.5 } else { 1.0 };

    let mut visuals = Visuals::light();
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.bg;
    visuals.extreme_bg_color = if neo { Color32::WHITE } else { p.bg };
    visuals.faint_bg_color = p.sidebar;
    visuals.override_text_color = Some(p.text);
    visuals.selection.bg_fill = if neo {
        Color32::from_rgb(0xff, 0xe1, 0x35)
    } else {
        Color32::from_rgba_unmultiplied(0x1f, 0x5f, 0xd1, 46)
    };
    visuals.selection.stroke = Stroke::new(stroke_w, if neo { p.border } else { p.accent });

    visuals.widgets.noninteractive.bg_fill = p.bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(stroke_w, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.noninteractive.corner_radius = radius;

    visuals.widgets.inactive.bg_fill = if neo { Color32::WHITE } else { p.bg };
    visuals.widgets.inactive.weak_bg_fill = if neo { Color32::WHITE } else { p.bg };
    visuals.widgets.inactive.bg_stroke = Stroke::new(
        stroke_w,
        if neo {
            p.border
        } else {
            Color32::from_rgb(0xd5, 0xdb, 0xe5)
        },
    );
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.inactive.corner_radius = radius;

    visuals.widgets.hovered.bg_fill = p.hover;
    visuals.widgets.hovered.weak_bg_fill = p.hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(stroke_w, if neo { p.border } else { p.accent });
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.hovered.corner_radius = radius;

    visuals.widgets.active.bg_fill = p.hover;
    visuals.widgets.active.weak_bg_fill = p.hover;
    visuals.widgets.active.bg_stroke = Stroke::new(stroke_w, if neo { p.border } else { p.accent });
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.active.corner_radius = radius;

    ctx.set_visuals(visuals);

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.window_margin = Margin::same(0);
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(13.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(13.0, FontFamily::Name("sans-medium".into())),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.5, FontFamily::Monospace),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(11.5, FontFamily::Proportional),
        );
    });
}

/// Returns a platform-appropriate shortcut label without missing-glyph tofu boxes.
pub fn shortcut_label(key: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("Cmd+{key}")
    } else {
        format!("Ctrl+{key}")
    }
}

pub fn env_badge(ui: &mut Ui, env: Environment) {
    let p = palette();
    let neo = is_neo();
    let (bg, fg) = match env {
        Environment::Local => (p.badge_local_bg, p.badge_local_fg),
        Environment::Staging => (p.badge_staging_bg, p.badge_staging_fg),
        Environment::Production => (p.badge_prod_bg, p.badge_prod_fg),
    };
    let galley = ui.painter().layout_no_wrap(
        env.label().to_string(),
        if neo {
            font_sans_semibold(10.5)
        } else {
            font_sans_medium(11.0)
        },
        fg,
    );
    let pad = Vec2::new(7.0, 3.0);
    let desired = galley.size() + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let radius = CornerRadius::same(if neo { 3 } else { 4 });
    if neo {
        ui.painter()
            .rect_filled(rect.translate(Vec2::new(1.5, 1.5)), radius, p.border);
    }
    ui.painter().rect_filled(rect, radius, bg);
    if neo {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.5, p.border),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().galley(rect.min + pad, galley, fg);
}

pub fn theme_toggle_button(ui: &mut Ui) -> Response {
    let neo = is_neo();
    let label = if neo { "BRUTAL ✦" } else { "CLEAN" };
    let resp = secondary_button(ui, label);
    if resp.clicked() {
        set_theme_mode(ui.ctx(), theme_mode().toggle());
    }
    resp.on_hover_text(if neo {
        "Ganti ke Clean Light"
    } else {
        "Ganti ke Neo-Brutalism"
    })
}

pub fn primary_button(ui: &mut Ui, label: &str) -> Response {
    primary_button_busy(ui, label, false)
}

pub fn primary_button_busy(ui: &mut Ui, label: &str, busy: bool) -> Response {
    let p = palette();
    let neo = is_neo();
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        if neo {
            font_sans_semibold(12.5)
        } else {
            font_sans_medium(12.5)
        },
        p.on_accent,
    );
    let spinner_w = if busy { 18.0 } else { 0.0 };
    let desired = Vec2::new(galley.size().x + 24.0 + spinner_w, 30.0);
    let sense = if busy {
        egui::Sense::hover()
    } else {
        egui::Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);
    let resp = if busy {
        resp
    } else {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    };

    let hover_t =
        crate::ui::fx::anim_bool(ui.ctx(), resp.id.with("hover"), resp.hovered() && !busy, 0.12);
    let press_t = crate::ui::fx::anim_bool(
        ui.ctx(),
        resp.id.with("press"),
        resp.is_pointer_button_down_on(),
        0.07,
    );
    let base_fill = if busy {
        if neo {
            Color32::from_rgb(0xf4, 0xd8, 0x4b)
        } else {
            Color32::from_rgb(0x4b, 0x7b, 0xd8)
        }
    } else {
        crate::ui::fx::lerp_color(p.accent, p.accent_hover, hover_t)
    };
    let radius = CornerRadius::same(if neo { 4 } else { 6 });

    let draw_rect = if neo {
        // Tactile neo-brutal lift on hover, snap straight into hard shadow on press!
        let offset = press_t * 3.0 - hover_t * 1.0 * (1.0 - press_t);
        let shadow_off = (3.0 - press_t * 2.5 + hover_t * 1.0 * (1.0 - press_t)).max(0.0);
        ui.painter().rect_filled(
            rect.translate(Vec2::splat(shadow_off)),
            radius,
            p.border,
        );
        rect.translate(Vec2::splat(offset))
    } else {
        if !busy {
            let shadow_rect = rect.translate(Vec2::new(0.0, 1.5 - press_t * 1.0));
            ui.painter().rect_filled(
                shadow_rect,
                radius,
                Color32::from_rgba_unmultiplied(0x1f, 0x5f, 0xd1, (28.0 + 22.0 * hover_t) as u8),
            );
        }
        rect.translate(Vec2::new(0.0, press_t * 1.0))
    };

    ui.painter().rect_filled(draw_rect, radius, base_fill);
    if neo {
        ui.painter().rect_stroke(
            draw_rect,
            radius,
            Stroke::new(2.0, p.border),
            egui::StrokeKind::Inside,
        );
    }

    let text_x = if busy {
        draw_rect.left() + 12.0 + spinner_w
    } else {
        draw_rect.center().x - galley.size().x * 0.5
    };
    let text_pos = egui::pos2(text_x, draw_rect.center().y - galley.size().y * 0.5);
    if busy {
        let sp_center = egui::pos2(draw_rect.left() + 16.0, draw_rect.center().y);
        crate::ui::fx::spinner_arc(ui, sp_center, 5.5, 1.7, p.on_accent);
    }
    ui.painter().galley(text_pos, galley, p.on_accent);
    resp
}

pub fn secondary_button(ui: &mut Ui, label: &str) -> Response {
    let p = palette();
    let neo = is_neo();
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        if neo {
            font_sans_semibold(12.0)
        } else {
            font_sans_medium(12.5)
        },
        p.text,
    );
    let desired = Vec2::new(galley.size().x + 22.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let hover_t = crate::ui::fx::anim_bool(ui.ctx(), resp.id.with("hover"), resp.hovered(), 0.12);
    let press_t = crate::ui::fx::anim_bool(
        ui.ctx(),
        resp.id.with("press"),
        resp.is_pointer_button_down_on(),
        0.07,
    );
    let radius = CornerRadius::same(if neo { 4 } else { 6 });
    let bg = crate::ui::fx::lerp_color(if neo { Color32::WHITE } else { p.bg }, p.hover, hover_t);
    let border = if neo {
        p.border
    } else {
        crate::ui::fx::lerp_color(
            Color32::from_rgb(0xcf, 0xd6, 0xe2),
            Color32::from_rgb(0xa8, 0xb6, 0xcc),
            hover_t,
        )
    };
    let draw_rect = if neo {
        let offset = press_t * 2.0 - hover_t * 0.5 * (1.0 - press_t);
        let shadow_off = (2.5 - press_t * 2.0 + hover_t * 0.5 * (1.0 - press_t)).max(0.0);
        ui.painter().rect_filled(
            rect.translate(Vec2::splat(shadow_off)),
            radius,
            p.border,
        );
        rect.translate(Vec2::splat(offset))
    } else {
        rect.translate(Vec2::new(0.0, press_t * 1.0))
    };

    ui.painter().rect_filled(draw_rect, radius, bg);
    ui.painter().rect_stroke(
        draw_rect,
        radius,
        Stroke::new(if neo { 1.8 } else { 1.0 }, border),
        egui::StrokeKind::Inside,
    );
    let text_pos = egui::pos2(
        draw_rect.center().x - galley.size().x * 0.5,
        draw_rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(text_pos, galley, p.text);
    resp
}

pub fn link_button(ui: &mut Ui, label: &str) -> Response {
    let p = palette();
    let neo = is_neo();
    let fg_base = if neo {
        p.text
    } else {
        p.accent
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        if neo {
            font_sans_semibold(12.5)
        } else {
            font_sans_medium(13.0)
        },
        fg_base,
    );
    let desired = galley.size() + Vec2::new(10.0, 5.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let hover_t = crate::ui::fx::anim_bool(ui.ctx(), resp.id.with("hover"), resp.hovered(), 0.12);
    if hover_t > 0.01 {
        let pill_bg = if neo {
            Color32::from_rgba_unmultiplied(0xff, 0xe1, 0x35, (235.0 * hover_t) as u8)
        } else {
            Color32::from_rgba_unmultiplied(0x1f, 0x5f, 0xd1, (18.0 * hover_t) as u8)
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(if neo { 3 } else { 5 }), pill_bg);
        if neo && hover_t > 0.25 {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(3),
                Stroke::new(
                    1.5,
                    Color32::from_rgba_unmultiplied(17, 17, 17, (255.0 * hover_t) as u8),
                ),
                egui::StrokeKind::Inside,
            );
        }
    }

    let fg = if neo {
        p.text
    } else {
        crate::ui::fx::lerp_color(p.accent, p.accent_hover, hover_t)
    };
    let text_pos = rect.center() - galley.size() * 0.5;
    ui.painter().galley(text_pos, galley, fg);
    resp
}

/// Smoothly animates a horizontal tab underline between the previous and target rect.
pub fn animate_tab_underline(
    ui: &Ui,
    id_salt: impl std::hash::Hash + Copy + std::fmt::Debug,
    target_left: f32,
    target_width: f32,
    bottom_y: f32,
) {
    let ctx = ui.ctx();
    let x = ctx.animate_value_with_time(
        egui::Id::unique((id_salt, "x")),
        target_left,
        0.16,
    );
    let w = ctx.animate_value_with_time(
        egui::Id::unique((id_salt, "w")),
        target_width,
        0.16,
    );
    let underline = egui::Rect::from_min_max(
        egui::pos2(x, bottom_y - 2.0),
        egui::pos2(x + w, bottom_y),
    );
    ui.painter()
        .rect_filled(underline, CornerRadius::ZERO, PALETTE.accent);
}

/// Draws a compact native spinner beside muted status text.
pub fn spinner_label(ui: &mut Ui, text: &str, color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add(egui::Spinner::new().size(13.0).color(color));
        ui.label(RichText::new(text).font(font_sans_medium(12.0)).color(color));
    });
}
