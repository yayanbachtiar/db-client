//! Structured light palette, bundled fonts, and crisp widget styling inspired by ZapFast.

use std::sync::Arc;

use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin,
    Response, RichText, Stroke, TextStyle, Ui, Vec2, Visuals,
};

use crate::driver::Environment;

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

    let mut visuals = Visuals::light();
    visuals.panel_fill = PALETTE.bg;
    visuals.window_fill = PALETTE.bg;
    visuals.extreme_bg_color = PALETTE.bg;
    visuals.faint_bg_color = PALETTE.sidebar;
    visuals.override_text_color = Some(PALETTE.text);
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x1f, 0x5f, 0xd1, 46);
    visuals.selection.stroke = Stroke::new(1.0, PALETTE.accent);

    visuals.widgets.noninteractive.bg_fill = PALETTE.bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, PALETTE.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, PALETTE.text);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = PALETTE.bg;
    visuals.widgets.inactive.weak_bg_fill = PALETTE.bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0xd5, 0xdb, 0xe5));
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, PALETTE.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = PALETTE.hover;
    visuals.widgets.hovered.weak_bg_fill = PALETTE.hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, PALETTE.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, PALETTE.text);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = PALETTE.hover;
    visuals.widgets.active.weak_bg_fill = PALETTE.hover;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, PALETTE.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, PALETTE.text);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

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
    let (bg, fg) = match env {
        Environment::Local => (PALETTE.badge_local_bg, PALETTE.badge_local_fg),
        Environment::Staging => (PALETTE.badge_staging_bg, PALETTE.badge_staging_fg),
        Environment::Production => (PALETTE.badge_prod_bg, PALETTE.badge_prod_fg),
    };
    let galley = ui
        .painter()
        .layout_no_wrap(env.label().to_string(), font_sans_medium(11.0), fg);
    let pad = Vec2::new(7.0, 3.0);
    let desired = galley.size() + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
    ui.painter().galley(rect.min + pad, galley, fg);
}

pub fn primary_button(ui: &mut Ui, label: &str) -> Response {
    let btn = egui::Button::new(
        RichText::new(label)
            .font(font_sans_medium(12.5))
            .color(PALETTE.on_accent),
    )
    .fill(PALETTE.accent)
    .stroke(Stroke::NONE)
    .corner_radius(CornerRadius::same(6))
    .min_size(Vec2::new(0.0, 30.0));
    ui.add(btn)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn secondary_button(ui: &mut Ui, label: &str) -> Response {
    let btn = egui::Button::new(
        RichText::new(label)
            .font(font_sans_medium(12.5))
            .color(PALETTE.text),
    )
    .fill(PALETTE.bg)
    .stroke(Stroke::new(1.0, Color32::from_rgb(0xcf, 0xd6, 0xe2)))
    .corner_radius(CornerRadius::same(6))
    .min_size(Vec2::new(0.0, 30.0));
    ui.add(btn)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn link_button(ui: &mut Ui, label: &str) -> Response {
    let resp = ui.add(
        egui::Label::new(
            RichText::new(label)
                .font(font_sans_medium(13.0))
                .color(PALETTE.accent),
        )
        .sense(egui::Sense::click()),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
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
