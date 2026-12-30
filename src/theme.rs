//! Structured light palette, bundled fonts, and crisp widget styling inspired by ZapFast.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin,
    Response, RichText, Stroke, TextStyle, Ui, Vec2, Visuals,
};
use serde::{Deserialize, Serialize};

use crate::driver::Environment;
use crate::i18n;

/// Shared layout sizing tokens so bars, controls, grid rows, and sidebar stay aligned.
pub mod size {
    pub const CONTROL_H: f32 = 24.0;
    pub const CONTROL_H_SM: f32 = 20.0;
    pub const ROW_H: f32 = 24.0;
    pub const SIDEBAR_ROW_H: f32 = 22.0;
    pub const BAR_H: f32 = 36.0;
    pub const PAD_X: f32 = 8.0;
}

/// Shared typography scale (3 consistent sizes).
pub mod font {
    pub const BODY: f32 = 12.5;
    pub const SMALL: f32 = 11.0;
    pub const MONO: f32 = 12.0;
}

/// Shared border thicknesses (2 consistent weights).
pub mod stroke {
    pub const THIN: f32 = 1.0;
    pub const NEO: f32 = 2.0;
}

/// Returns the active border stroke width for the current theme mode.
pub fn border_width() -> f32 {
    if is_neo() {
        stroke::NEO
    } else {
        stroke::THIN
    }
}

/// Truncates `text` with `…` so it fits inside `max_width`.
pub fn truncate_text(
    painter: &egui::Painter,
    text: &str,
    font_id: &FontId,
    color: Color32,
    max_width: f32,
) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    let full_w = painter
        .layout_no_wrap(text.to_string(), font_id.clone(), color)
        .size()
        .x;
    if full_w <= max_width {
        return text.to_string();
    }
    let ellipsis = "…";
    let ellipsis_w = painter
        .layout_no_wrap(ellipsis.to_string(), font_id.clone(), color)
        .size()
        .x;
    let target_w = (max_width - ellipsis_w).max(0.0);
    let mut out = String::new();
    for ch in text.chars() {
        let mut candidate = out.clone();
        candidate.push(ch);
        let w = painter
            .layout_no_wrap(candidate.clone(), font_id.clone(), color)
            .size()
            .x;
        if w > target_w {
            break;
        }
        out = candidate;
    }
    out.push_str(ellipsis);
    out
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Clean,
    #[default]
    NeoBrutal,
    GlassLight,
    GlassDark,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Clean => "Clean Light",
            Self::NeoBrutal => "Neo-Brutalism",
            Self::GlassLight => "Glass Light",
            Self::GlassDark => "Glass Dark",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Clean => "CLEAN",
            Self::NeoBrutal => "BRUTAL!!",
            Self::GlassLight => "GLASS",
            Self::GlassDark => "GLASS DK",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Clean => Self::NeoBrutal,
            Self::NeoBrutal => Self::GlassLight,
            Self::GlassLight => Self::GlassDark,
            Self::GlassDark => Self::Clean,
        }
    }

    fn to_code(self) -> u8 {
        match self {
            Self::Clean => 0,
            Self::NeoBrutal => 1,
            Self::GlassLight => 2,
            Self::GlassDark => 3,
        }
    }

    fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Clean,
            1 => Self::NeoBrutal,
            2 => Self::GlassLight,
            3 => Self::GlassDark,
            _ => Self::NeoBrutal,
        }
    }
}

/// Density preset for table rows, bars, and controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DensityMode {
    #[default]
    Compact,
    Comfortable,
}

impl DensityMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Compact => "CMP",
            Self::Comfortable => "CMF",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Compact => Self::Comfortable,
            Self::Comfortable => Self::Compact,
        }
    }
}

static THEME_MODE_CODE: AtomicU8 = AtomicU8::new(1); // ThemeMode::NeoBrutal
static COMPACT_ACTIVE: AtomicBool = AtomicBool::new(true);
static VIBRANCY_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn is_neo() -> bool {
    theme_mode() == ThemeMode::NeoBrutal
}

pub fn is_glass() -> bool {
    matches!(theme_mode(), ThemeMode::GlassLight | ThemeMode::GlassDark)
}

pub fn is_dark() -> bool {
    theme_mode() == ThemeMode::GlassDark
}

pub fn is_vibrancy_enabled() -> bool {
    VIBRANCY_ACTIVE.load(Ordering::Relaxed)
}

pub fn set_vibrancy_enabled(ctx: &Context, enabled: bool) {
    VIBRANCY_ACTIVE.store(enabled, Ordering::Relaxed);
    persist_settings();
    ctx.request_repaint();
}

pub fn set_vibrancy_enabled_quiet(enabled: bool) {
    VIBRANCY_ACTIVE.store(enabled, Ordering::Relaxed);
}

pub fn is_compact() -> bool {
    COMPACT_ACTIVE.load(Ordering::Relaxed)
}

pub fn density_mode() -> DensityMode {
    if is_compact() {
        DensityMode::Compact
    } else {
        DensityMode::Comfortable
    }
}

pub fn persist_settings() {
    let mut settings = crate::store::load_settings();
    settings.language = i18n::lang();
    settings.theme = theme_mode();
    settings.density = density_mode();
    settings.vibrancy = is_vibrancy_enabled();
    let _ = crate::store::save_settings(&settings);
}

pub fn set_density_mode(ctx: &Context, mode: DensityMode) {
    COMPACT_ACTIVE.store(mode == DensityMode::Compact, Ordering::Relaxed);
    apply_visuals(ctx, theme_mode());
    persist_settings();
    ctx.request_repaint();
}

pub fn set_density_mode_quiet(mode: DensityMode) {
    COMPACT_ACTIVE.store(mode == DensityMode::Compact, Ordering::Relaxed);
}

pub fn control_h() -> f32 {
    if is_compact() {
        size::CONTROL_H
    } else {
        28.0
    }
}

pub fn control_h_sm() -> f32 {
    if is_compact() {
        size::CONTROL_H_SM
    } else {
        24.0
    }
}

pub fn row_h() -> f32 {
    if is_compact() {
        size::ROW_H
    } else {
        28.0
    }
}

pub fn sidebar_row_h() -> f32 {
    if is_compact() {
        size::SIDEBAR_ROW_H
    } else {
        26.0
    }
}

pub fn bar_h() -> f32 {
    if is_compact() {
        size::BAR_H
    } else {
        40.0
    }
}

pub fn density_toggle_button(ui: &mut Ui) -> Response {
    let mode = density_mode();
    let t = i18n::tr();
    let resp = secondary_button_sized(ui, mode.label(), 44.0, control_h());
    if resp.clicked() {
        set_density_mode(ui.ctx(), mode.toggle());
    }
    resp.on_hover_text(match mode {
        DensityMode::Compact => t.density_compact_hover,
        DensityMode::Comfortable => t.density_comfortable_hover,
    })
}

pub fn lang_toggle_button(ui: &mut Ui) -> Response {
    let current = i18n::lang();
    let resp = secondary_button_sized(ui, current.label(), 36.0, control_h());
    if resp.clicked() {
        i18n::set_lang(current.toggle());
        persist_settings();
        ui.ctx().request_repaint();
    }
    resp.on_hover_text(i18n::tr().lang_toggle_hover)
}

/// Draws a crisp vector down-chevron inside a button rect (avoids missing-glyph tofu boxes).
pub fn draw_chevron_down(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    let pts = vec![
        egui::pos2(center.x - 3.5, center.y - 1.5),
        egui::pos2(center.x, center.y + 2.0),
        egui::pos2(center.x + 3.5, center.y - 1.5),
    ];
    painter.add(egui::Shape::line(pts, Stroke::new(1.5, color)));
}

pub fn theme_mode() -> ThemeMode {
    ThemeMode::from_code(THEME_MODE_CODE.load(Ordering::Relaxed))
}

pub fn palette() -> Palette {
    match theme_mode() {
        ThemeMode::Clean => PALETTE,
        ThemeMode::NeoBrutal => NEO_PALETTE,
        ThemeMode::GlassLight => GLASS_LIGHT_PALETTE,
        ThemeMode::GlassDark => GLASS_DARK_PALETTE,
    }
}

pub fn set_theme_mode(ctx: &Context, mode: ThemeMode) {
    THEME_MODE_CODE.store(mode.to_code(), Ordering::Relaxed);
    apply_visuals(ctx, mode);
    persist_settings();
    ctx.request_repaint();
}

pub fn set_theme_mode_quiet(mode: ThemeMode) {
    THEME_MODE_CODE.store(mode.to_code(), Ordering::Relaxed);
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

/// Full-throttle Neo-Brutalism palette: warm poster cream, acid yellow, bold lilac, hot pink, neon lime, pure #000 ink.
pub const NEO_PALETTE: Palette = Palette {
    bg: Color32::from_rgb(0xff, 0xf8, 0xdc),
    panel: Color32::from_rgb(0xff, 0xde, 0x00),
    sidebar: Color32::from_rgb(0xc4, 0xb5, 0xfd),
    hover: Color32::from_rgb(0xa3, 0xe6, 0x35),
    border: Color32::BLACK,
    border_subtle: Color32::BLACK,
    text: Color32::BLACK,
    secondary: Color32::from_rgb(0x18, 0x18, 0x1b),
    muted: Color32::from_rgb(0x27, 0x27, 0x2a),
    accent: Color32::from_rgb(0xff, 0x5c, 0x8d),
    accent_hover: Color32::from_rgb(0xff, 0x33, 0x70),
    on_accent: Color32::BLACK,
    badge_local_bg: Color32::from_rgb(0xa3, 0xe6, 0x35),
    badge_local_fg: Color32::BLACK,
    badge_staging_bg: Color32::from_rgb(0x38, 0xbd, 0xf8),
    badge_staging_fg: Color32::BLACK,
    badge_prod_bg: Color32::from_rgb(0xff, 0x55, 0x55),
    badge_prod_fg: Color32::BLACK,
    pending_cell: Color32::from_rgb(0xfe, 0xf0, 0x8a),
    pending_bar: Color32::from_rgb(0x38, 0xbd, 0xf8),
    pending_border: Color32::BLACK,
    sql_keyword: Color32::from_rgb(0xd9, 0x00, 0x6c),
    sql_string: Color32::from_rgb(0x00, 0x7a, 0x33),
    sql_number: Color32::from_rgb(0x00, 0x44, 0xff),
    sql_comment: Color32::from_rgb(0x52, 0x52, 0x5b),
};

/// Crisp Glass Light palette: clean frosted slate tones, rounded specular borders, vibrant macOS blue accent.
/// Fully opaque by default so text and data rows stay razor-sharp; optional sidebar/toolbar blur lives in Settings.
pub const GLASS_LIGHT_PALETTE: Palette = Palette {
    bg: Color32::from_rgb(0xfb, 0xfc, 0xfe),
    panel: Color32::from_rgb(0xee, 0xf2, 0xf8),
    sidebar: Color32::from_rgb(0xe7, 0xed, 0xf6),
    hover: Color32::from_rgb(0xdc, 0xe6, 0xf5),
    border: Color32::from_rgb(0xc8, 0xd4, 0xe6),
    border_subtle: Color32::from_rgb(0xdf, 0xe6, 0xf1),
    text: Color32::from_rgb(0x0f, 0x17, 0x2a),
    secondary: Color32::from_rgb(0x47, 0x55, 0x69),
    muted: Color32::from_rgb(0x6e, 0x7e, 0x96),
    accent: Color32::from_rgb(0x00, 0x7a, 0xff),
    accent_hover: Color32::from_rgb(0x00, 0x62, 0xcc),
    on_accent: Color32::WHITE,
    badge_local_bg: Color32::from_rgb(0xdc, 0xf5, 0xe6),
    badge_local_fg: Color32::from_rgb(0x0f, 0x6a, 0x38),
    badge_staging_bg: Color32::from_rgb(0xdc, 0xec, 0xff),
    badge_staging_fg: Color32::from_rgb(0x00, 0x56, 0xb8),
    badge_prod_bg: Color32::from_rgb(0xff, 0xe8, 0xda),
    badge_prod_fg: Color32::from_rgb(0x9a, 0x34, 0x12),
    pending_cell: Color32::from_rgb(0xfe, 0xf0, 0xb4),
    pending_bar: Color32::from_rgb(0xff, 0xf7, 0xd4),
    pending_border: Color32::from_rgb(0xe8, 0xcb, 0x74),
    sql_keyword: Color32::from_rgb(0x6d, 0x28, 0xd9),
    sql_string: Color32::from_rgb(0x0e, 0x74, 0x45),
    sql_number: Color32::from_rgb(0x00, 0x66, 0xd6),
    sql_comment: Color32::from_rgb(0x74, 0x84, 0x9c),
};

/// Crisp Glass Dark palette: obsidian slate surfaces, luminous hairline borders, vibrant sapphire accent.
/// Fully opaque by default so text and data rows stay razor-sharp; optional sidebar/toolbar blur lives in Settings.
pub const GLASS_DARK_PALETTE: Palette = Palette {
    bg: Color32::from_rgb(0x13, 0x17, 0x20),
    panel: Color32::from_rgb(0x1b, 0x21, 0x2e),
    sidebar: Color32::from_rgb(0x16, 0x1b, 0x26),
    hover: Color32::from_rgb(0x28, 0x32, 0x46),
    border: Color32::from_rgb(0x31, 0x3c, 0x52),
    border_subtle: Color32::from_rgb(0x23, 0x2b, 0x3b),
    text: Color32::from_rgb(0xec, 0xf1, 0xf8),
    secondary: Color32::from_rgb(0xa3, 0xb1, 0xc6),
    muted: Color32::from_rgb(0x6f, 0x7f, 0x96),
    accent: Color32::from_rgb(0x0a, 0x84, 0xff),
    accent_hover: Color32::from_rgb(0x3b, 0x9e, 0xff),
    on_accent: Color32::WHITE,
    badge_local_bg: Color32::from_rgb(0x16, 0x3e, 0x2a),
    badge_local_fg: Color32::from_rgb(0x6e, 0xe7, 0xa8),
    badge_staging_bg: Color32::from_rgb(0x14, 0x34, 0x5c),
    badge_staging_fg: Color32::from_rgb(0x7d, 0xc4, 0xff),
    badge_prod_bg: Color32::from_rgb(0x54, 0x22, 0x18),
    badge_prod_fg: Color32::from_rgb(0xff, 0xa0, 0x7a),
    pending_cell: Color32::from_rgb(0x4c, 0x3e, 0x14),
    pending_bar: Color32::from_rgb(0x38, 0x2e, 0x12),
    pending_border: Color32::from_rgb(0x9a, 0x7b, 0x2c),
    sql_keyword: Color32::from_rgb(0xc4, 0x90, 0xff),
    sql_string: Color32::from_rgb(0x6e, 0xe7, 0xa8),
    sql_number: Color32::from_rgb(0x79, 0xc0, 0xff),
    sql_comment: Color32::from_rgb(0x6f, 0x7f, 0x96),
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
        ThemeMode::GlassLight => GLASS_LIGHT_PALETTE,
        ThemeMode::GlassDark => GLASS_DARK_PALETTE,
    };
    let neo = mode == ThemeMode::NeoBrutal;
    let glass = matches!(mode, ThemeMode::GlassLight | ThemeMode::GlassDark);
    let dark = mode == ThemeMode::GlassDark;
    let radius = if neo {
        CornerRadius::ZERO
    } else if glass {
        CornerRadius::same(8)
    } else {
        CornerRadius::same(6)
    };
    let stroke_w = if neo { stroke::NEO } else { stroke::THIN };

    let mut visuals = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.panel;
    visuals.extreme_bg_color = if neo {
        Color32::WHITE
    } else if dark {
        Color32::from_rgb(0x0d, 0x10, 0x17)
    } else {
        p.bg
    };
    visuals.faint_bg_color = p.sidebar;
    visuals.override_text_color = Some(p.text);
    visuals.selection.bg_fill = if neo {
        Color32::from_rgb(0xff, 0xe1, 0x35)
    } else if dark {
        Color32::from_rgba_unmultiplied(0x0a, 0x84, 0xff, 72)
    } else {
        Color32::from_rgba_unmultiplied(0x1f, 0x5f, 0xd1, 46)
    };
    visuals.selection.stroke = Stroke::new(stroke_w, if neo { p.border } else { p.accent });

    visuals.widgets.noninteractive.bg_fill = p.bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(stroke_w, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.noninteractive.corner_radius = radius;

    let inactive_fill = if neo {
        Color32::WHITE
    } else if glass && !dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 210)
    } else if dark {
        Color32::from_rgba_unmultiplied(36, 44, 60, 210)
    } else {
        p.bg
    };
    visuals.widgets.inactive.bg_fill = inactive_fill;
    visuals.widgets.inactive.weak_bg_fill = inactive_fill;
    visuals.widgets.inactive.bg_stroke = Stroke::new(
        stroke_w,
        if neo {
            p.border
        } else if dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 36)
        } else if glass {
            Color32::from_rgba_unmultiplied(255, 255, 255, 220)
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
        style.spacing.item_spacing = Vec2::new(6.0, 4.0);
        style.spacing.button_padding = Vec2::new(size::PAD_X, 3.0);
        style.spacing.interact_size.y = control_h();
        style.spacing.window_margin = Margin::same(0);
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(font::BODY, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(font::BODY, FontFamily::Name("sans-medium".into())),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(font::MONO, FontFamily::Monospace),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(font::SMALL, FontFamily::Proportional),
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
            font_sans_semibold(font::SMALL)
        } else {
            font_sans_medium(font::SMALL)
        },
        fg,
    );
    let pad_x = 7.0;
    let desired = Vec2::new(galley.size().x + pad_x * 2.0, control_h_sm());
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let radius = CornerRadius::same(if neo { 0 } else { 4 });
    if neo {
        ui.painter()
            .rect_filled(rect.translate(Vec2::new(2.0, 2.0)), radius, p.border);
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
        egui::pos2(rect.left() + pad_x, rect.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );
}

pub fn theme_toggle_button(ui: &mut Ui) -> Response {
    let mode = theme_mode();
    let next = mode.toggle();
    let resp = secondary_button(ui, mode.short_label());
    if resp.clicked() {
        set_theme_mode(ui.ctx(), next);
    }
    resp.on_hover_text(i18n::switch_theme_label(next.label()))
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
            font_sans_semibold(font::BODY)
        } else {
            font_sans_medium(font::BODY)
        },
        p.on_accent,
    );
    let spinner_w = if busy { 16.0 } else { 0.0 };
    let desired = Vec2::new(
        galley.size().x + size::PAD_X * 2.0 + spinner_w,
        control_h(),
    );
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
    let radius = CornerRadius::same(if neo {
        0
    } else if is_glass() {
        8
    } else {
        5
    });

    let draw_rect = if neo {
        // Hard brutalist shadow drawn outside the layout rect so baseline stays aligned.
        let shadow_off = 2.0;
        let shift = press_t * shadow_off;
        ui.painter().rect_filled(
            rect.translate(Vec2::splat(shadow_off)),
            radius,
            p.border,
        );
        rect.translate(Vec2::splat(shift))
    } else {
        rect.translate(Vec2::new(0.0, press_t * 1.0))
    };

    ui.painter().rect_filled(draw_rect, radius, base_fill);
    if neo {
        ui.painter().rect_stroke(
            draw_rect,
            radius,
            Stroke::new(stroke::NEO, p.border),
            egui::StrokeKind::Inside,
        );
    } else if is_glass() {
        ui.painter().rect_stroke(
            draw_rect,
            radius,
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 86)),
            egui::StrokeKind::Inside,
        );
    }

    let text_x = if busy {
        draw_rect.left() + size::PAD_X + spinner_w
    } else {
        draw_rect.center().x - galley.size().x * 0.5
    };
    let text_pos = egui::pos2(text_x, draw_rect.center().y - galley.size().y * 0.5);
    if busy {
        let sp_center = egui::pos2(draw_rect.left() + size::PAD_X + 5.0, draw_rect.center().y);
        crate::ui::fx::spinner_arc(ui, sp_center, 5.0, 1.6, p.on_accent);
    }
    ui.painter().galley(text_pos, galley, p.on_accent);
    resp
}

pub fn secondary_button(ui: &mut Ui, label: &str) -> Response {
    secondary_button_sized(ui, label, 0.0, control_h())
}

pub fn secondary_button_sized(ui: &mut Ui, label: &str, min_w: f32, height: f32) -> Response {
    let p = palette();
    let neo = is_neo();
    let font_sz = if height <= control_h_sm() {
        font::SMALL
    } else {
        font::BODY
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        if neo {
            font_sans_semibold(font_sz)
        } else {
            font_sans_medium(font_sz)
        },
        p.text,
    );
    let desired = Vec2::new((galley.size().x + size::PAD_X * 2.0).max(min_w), height);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let hover_t = crate::ui::fx::anim_bool(ui.ctx(), resp.id.with("hover"), resp.hovered(), 0.12);
    let press_t = crate::ui::fx::anim_bool(
        ui.ctx(),
        resp.id.with("press"),
        resp.is_pointer_button_down_on(),
        0.07,
    );
    let glass = is_glass();
    let dark = is_dark();
    let radius = CornerRadius::same(if neo {
        0
    } else if glass {
        8
    } else {
        5
    });
    let base_bg = if neo {
        Color32::WHITE
    } else if glass && !dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 210)
    } else if dark {
        Color32::from_rgba_unmultiplied(36, 44, 60, 210)
    } else {
        p.bg
    };
    let bg = crate::ui::fx::lerp_color(base_bg, p.hover, hover_t);
    let border = if neo {
        p.border
    } else if dark {
        crate::ui::fx::lerp_color(
            Color32::from_rgba_unmultiplied(255, 255, 255, 36),
            Color32::from_rgba_unmultiplied(255, 255, 255, 76),
            hover_t,
        )
    } else if glass {
        crate::ui::fx::lerp_color(
            Color32::from_rgba_unmultiplied(200, 212, 232, 220),
            p.accent,
            hover_t * 0.6,
        )
    } else {
        crate::ui::fx::lerp_color(
            Color32::from_rgb(0xcf, 0xd6, 0xe2),
            Color32::from_rgb(0xa8, 0xb6, 0xcc),
            hover_t,
        )
    };
    let draw_rect = if neo {
        let shadow_off = 2.0;
        let shift = press_t * shadow_off;
        ui.painter().rect_filled(
            rect.translate(Vec2::splat(shadow_off)),
            radius,
            p.border,
        );
        rect.translate(Vec2::splat(shift))
    } else {
        rect.translate(Vec2::new(0.0, press_t * 1.0))
    };

    ui.painter().rect_filled(draw_rect, radius, bg);
    ui.painter().rect_stroke(
        draw_rect,
        radius,
        Stroke::new(border_width(), border),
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
    let fg_base = if neo { p.text } else { p.accent };
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        if neo {
            font_sans_semibold(font::BODY)
        } else {
            font_sans_medium(font::BODY)
        },
        fg_base,
    );
    let desired = Vec2::new(galley.size().x + size::PAD_X + 2.0, control_h());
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
            .rect_filled(rect, CornerRadius::same(if neo { 0 } else { 5 }), pill_bg);
        if neo && hover_t > 0.25 {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(0),
                Stroke::new(
                    stroke::THIN,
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
        .rect_filled(underline, CornerRadius::ZERO, palette().accent);
}

/// Draws a compact native spinner beside muted status text.
pub fn spinner_label(ui: &mut Ui, text: &str, color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add(egui::Spinner::new().size(13.0).color(color));
        ui.label(RichText::new(text).font(font_sans_medium(12.0)).color(color));
    });
}
