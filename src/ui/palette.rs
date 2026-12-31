//! TablePlus-inspired `Cmd+K` animated Command Palette for quick jumping & actions.

use egui::{
    Align, Align2, Color32, Context, CornerRadius, Id, Key, Layout, Margin, RichText,
    Sense, Stroke, TextEdit, pos2, vec2,
};

use crate::app::{DbClientApp, Screen};
use crate::i18n;
use crate::theme::{
    border_width, font, font_mono, font_sans_medium, font_sans_semibold, is_neo, palette,
    set_theme_mode, shortcut_label, stroke, theme_mode,
};
use crate::ui::fx;

enum PaletteAction {
    OpenTable(String),
    SwitchScreen(Screen),
    NewSqlTab,
    RenameSqlTab,
    ConnectSaved(String),
    RefreshActiveTable,
    ToggleTheme,
    TogglePrivacyMask,
    OpenSettings,
    ToggleInspector,
    ToggleStructureView,
    ShowProcessList,
    GlobalDataSearch,
    ToggleShortcuts,
    Disconnect,
}

struct PaletteItem {
    category: &'static str,
    label: String,
    hint: String,
    action: PaletteAction,
}

pub fn show(app: &mut DbClientApp, ctx: &Context) {
    if !app.palette_open {
        return;
    }

    let elapsed = app.palette_opened_at.elapsed().as_secs_f32();
    let enter_t = fx::ease_out_cubic((elapsed / 0.16).clamp(0.0, 1.0));
    if enter_t < 1.0 {
        ctx.request_repaint();
    }

    // Close on Escape
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        app.palette_open = false;
        return;
    }

    let t = i18n::tr();
    let mut items = Vec::new();
    // Quick screen & editor actions (connection-scoped when offline)
    if app.is_live_connection {
        items.push(PaletteItem {
            category: t.cat_action,
            label: t.pal_open_grid.into(),
            hint: "Screen".into(),
            action: PaletteAction::SwitchScreen(Screen::DataGrid),
        });
        items.push(PaletteItem {
            category: t.cat_action,
            label: t.pal_open_sql.into(),
            hint: shortcut_label("E"),
            action: PaletteAction::SwitchScreen(Screen::SqlEditor),
        });
        items.push(PaletteItem {
            category: t.cat_action,
            label: t.pal_new_sql_tab.into(),
            hint: "SQL".into(),
            action: PaletteAction::NewSqlTab,
        });
        items.push(PaletteItem {
            category: t.cat_action,
            label: t.pal_rename_sql_tab.into(),
            hint: "SQL".into(),
            action: PaletteAction::RenameSqlTab,
        });
        items.push(PaletteItem {
            category: t.cat_action,
            label: t.pal_disconnect.into(),
            hint: t.disconnect.into(),
            action: PaletteAction::Disconnect,
        });
    }
    items.push(PaletteItem {
        category: t.cat_action,
        label: t.pal_manage_conn.into(),
        hint: shortcut_label("N"),
        action: PaletteAction::SwitchScreen(Screen::Connections),
    });
    items.push(PaletteItem {
        category: t.cat_theme,
        label: i18n::switch_theme_label(theme_mode().toggle().label()),
        hint: "Theme".into(),
        action: PaletteAction::ToggleTheme,
    });
    items.push(PaletteItem {
        category: t.cat_action,
        label: if app.privacy_mask_enabled {
            t.pal_privacy_mask_off.into()
        } else {
            t.pal_privacy_mask_on.into()
        },
        hint: "Cmd+Shift+M".into(),
        action: PaletteAction::TogglePrivacyMask,
    });
    items.push(PaletteItem {
        category: t.cat_action,
        label: "Open Settings".into(),
        hint: shortcut_label(","),
        action: PaletteAction::OpenSettings,
    });
    if app.is_live_connection {
        items.push(PaletteItem {
            category: t.cat_action,
            label: t.pal_toggle_inspector.into(),
            hint: "Panel".into(),
            action: PaletteAction::ToggleInspector,
        });
        items.push(PaletteItem {
            category: t.cat_action,
            label: t.pal_toggle_structure.into(),
            hint: "Schema".into(),
            action: PaletteAction::ToggleStructureView,
        });
        items.push(PaletteItem {
            category: t.cat_action,
            label: "Show Process List / Active Sessions".into(),
            hint: "Kill / Monitor".into(),
            action: PaletteAction::ShowProcessList,
        });
        items.push(PaletteItem {
            category: t.cat_action,
            label: "Global Cross-Table Data Search".into(),
            hint: shortcut_label("Shift+F"),
            action: PaletteAction::GlobalDataSearch,
        });
    }
    items.push(PaletteItem {
        category: t.cat_help,
        label: t.pal_shortcuts.into(),
        hint: shortcut_label("/"),
        action: PaletteAction::ToggleShortcuts,
    });
    if app.is_live_connection && !app.active_table.is_empty() {
        items.push(PaletteItem {
            category: t.cat_action,
            label: i18n::refresh_table_pal_label(&app.active_table),
            hint: "Reload".into(),
            action: PaletteAction::RefreshActiveTable,
        });
    }

    for tbl in &app.tables {
        items.push(PaletteItem {
            category: t.cat_table,
            label: format!("{}.{}", tbl.schema, tbl.name),
            hint: i18n::rows_count_i64(tbl.estimated_rows),
            action: PaletteAction::OpenTable(tbl.name.clone()),
        });
    }

    for conn in &app.connections {
        items.push(PaletteItem {
            category: t.cat_connection,
            label: conn.name.clone(),
            hint: format!("{} · {}", conn.kind.label(), conn.environment.label()),
            action: PaletteAction::ConnectSaved(conn.id.clone()),
        });
    }

    let q = app.palette_query.trim().to_lowercase();
    let filtered: Vec<PaletteItem> = items
        .into_iter()
        .filter(|it| {
            q.is_empty()
                || it.label.to_lowercase().contains(&q)
                || it.category.to_lowercase().contains(&q)
                || it.hint.to_lowercase().contains(&q)
        })
        .take(10)
        .collect();

    if filtered.is_empty() {
        app.palette_selected = 0;
    } else if app.palette_selected >= filtered.len() {
        app.palette_selected = filtered.len() - 1;
    }

    // Keyboard arrow navigation
    if !filtered.is_empty() {
        if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
            app.palette_selected = (app.palette_selected + 1) % filtered.len();
        } else if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
            app.palette_selected = if app.palette_selected == 0 {
                filtered.len() - 1
            } else {
                app.palette_selected - 1
            };
        }
    }

    let screen = ctx.content_rect();
    let backdrop_alpha = (95.0 * enter_t) as u8;
    let mut close_clicked = false;

    // Dimmed backdrop
    egui::Area::new(Id::unique("palette_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.left_top())
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(15, 23, 42, backdrop_alpha),
            );
            if resp.clicked() {
                close_clicked = true;
            }
        });

    let p = palette();
    let neo = is_neo();
    let modal_w = (screen.width() - 48.0).clamp(320.0, 520.0);
    let slide_y = (1.0 - enter_t) * -14.0;
    let modal_pos = pos2(screen.center().x, screen.top() + 88.0 + slide_y);
    let mut chosen_action: Option<usize> = None;

    egui::Area::new(Id::unique("palette_modal"))
        .order(egui::Order::Tooltip)
        .fixed_pos(modal_pos)
        .pivot(Align2::CENTER_TOP)
        .show(ctx, |ui| {
            let card_bg = Color32::from_rgba_unmultiplied(
                p.bg.r(),
                p.bg.g(),
                p.bg.b(),
                (255.0 * enter_t) as u8,
            );
            let modal_radius = CornerRadius::same(if neo { 0 } else { 10 });
            let modal_shadow = if neo {
                egui::Shadow {
                    offset: [9, 9],
                    blur: 0,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, (255.0 * enter_t) as u8),
                }
            } else {
                egui::Shadow {
                    offset: [0, 12],
                    blur: 32,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(15, 23, 42, (58.0 * enter_t) as u8),
                }
            };
            egui::Frame::NONE
                .fill(card_bg)
                .stroke(Stroke::new(
                    border_width(),
                    if neo { p.border } else { Color32::from_rgb(0xd5, 0xdb, 0xe5) },
                ))
                .corner_radius(modal_radius)
                .shadow(modal_shadow)
                .inner_margin(Margin::symmetric(0, 0))
                .show(ui, |ui| {
                    ui.set_width(modal_w);

                    // Search header
                    egui::Frame::NONE
                        .inner_margin(Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(shortcut_label("K"))
                                        .font(font_mono(font::SMALL))
                                        .color(if neo { p.text } else { p.accent }),
                                );
                                let te = ui.add(
                                    TextEdit::singleline(&mut app.palette_query)
                                        .frame(egui::Frame::NONE)
                                        .hint_text(t.pal_search_hint)
                                        .font(font_sans_medium(14.0))
                                        .desired_width(modal_w - 76.0),
                                );
                                te.request_focus();
                                if ui.input(|i| i.key_pressed(Key::Enter)) && !filtered.is_empty() {
                                    chosen_action = Some(app.palette_selected);
                                }
                            });
                        });

                    // Hairline separator
                    let sep = ui.available_rect_before_wrap();
                    ui.painter().hline(
                        sep.x_range(),
                        sep.top(),
                        Stroke::new(border_width(), p.border),
                    );

                    // Results list
                    egui::Frame::NONE
                        .inner_margin(Margin::symmetric(8, 8))
                        .show(ui, |ui| {
                            if filtered.is_empty() {
                                ui.vertical_centered(|ui| {
                                    ui.add_space(16.0);
                                    ui.label(
                                        RichText::new(t.pal_no_results)
                                            .font(font_sans_medium(12.5))
                                            .color(p.muted),
                                    );
                                    ui.add_space(16.0);
                                });
                            } else {
                                for (idx, item) in filtered.iter().enumerate() {
                                    let is_sel = idx == app.palette_selected;
                                    let (rect, resp) = ui.allocate_exact_size(
                                        vec2(modal_w - 16.0, 34.0),
                                        Sense::click(),
                                    );
                                    let resp =
                                        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                    if resp.hovered() {
                                        app.palette_selected = idx;
                                    }
                                    let active_t = fx::anim_bool(
                                        ui.ctx(),
                                        resp.id.with("pal_sel"),
                                        is_sel || resp.hovered(),
                                        0.1,
                                    );
                                    if active_t > 0.01 {
                                        let sel_bg = if neo {
                                            p.accent
                                        } else {
                                            Color32::from_rgb(0xed, 0xf3, 0xff)
                                        };
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::same(if neo { 4 } else { 6 }),
                                            fx::lerp_color(p.bg, sel_bg, active_t),
                                        );
                                        if neo && active_t > 0.3 {
                                            ui.painter().rect_stroke(
                                                rect,
                                                CornerRadius::same(0),
                                                Stroke::new(stroke::NEO, p.border),
                                                egui::StrokeKind::Inside,
                                            );
                                        }
                                    }

                                    let label_color = if neo {
                                        p.text
                                    } else if is_sel {
                                        p.accent
                                    } else {
                                        p.text
                                    };
                                    ui.painter().text(
                                        pos2(rect.left() + 10.0, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        item.category,
                                        font_sans_medium(10.5),
                                        p.muted,
                                    );
                                    ui.painter().text(
                                        pos2(rect.left() + 68.0, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        &item.label,
                                        if is_sel {
                                            font_sans_semibold(12.5)
                                        } else {
                                            font_sans_medium(12.5)
                                        },
                                        label_color,
                                    );
                                    ui.painter().text(
                                        pos2(rect.right() - 10.0, rect.center().y),
                                        Align2::RIGHT_CENTER,
                                        &item.hint,
                                        font_mono(11.0),
                                        p.secondary,
                                    );

                                    if resp.clicked() {
                                        chosen_action = Some(idx);
                                    }
                                }
                            }
                        });

                    // Footer hints
                    let sep2 = ui.available_rect_before_wrap();
                    ui.painter().hline(
                        sep2.x_range(),
                        sep2.top(),
                        Stroke::new(stroke::THIN, p.border_subtle),
                    );
                    egui::Frame::NONE
                        .fill(p.panel)
                        .corner_radius(CornerRadius {
                            nw: 0,
                            ne: 0,
                            sw: if neo { 5 } else { 10 },
                            se: if neo { 5 } else { 10 },
                        })
                        .inner_margin(Margin::symmetric(14, 7))
                        .show(ui, |ui| {
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(t.pal_footer_hint)
                                        .font(font_sans_medium(11.0))
                                        .color(p.muted),
                                );
                            });
                        });
                });
        });

    if close_clicked {
        app.palette_open = false;
        return;
    }

    if let Some(idx) = chosen_action
        && let Some(item) = filtered.get(idx)
    {
        app.palette_open = false;
        app.palette_query.clear();
        match &item.action {
            PaletteAction::OpenTable(name) => {
                app.set_screen(Screen::DataGrid);
                app.select_table(name);
            }
            PaletteAction::SwitchScreen(s) => {
                app.set_screen(*s);
            }
            PaletteAction::NewSqlTab => {
                app.new_sql_tab();
                app.set_screen(Screen::SqlEditor);
            }
            PaletteAction::RenameSqlTab => {
                let id = app.active_sql_tab().id;
                app.set_screen(Screen::SqlEditor);
                app.begin_rename_sql_tab(id);
            }
            PaletteAction::ConnectSaved(id) => {
                if let Some(cfg) = app.connections.iter().find(|c| c.id == *id).cloned() {
                    app.request_connect_saved(cfg, ctx.clone());
                }
            }
            PaletteAction::Disconnect => {
                app.request_disconnect();
            }
            PaletteAction::RefreshActiveTable => {
                app.pending_page_reload = true;
            }
            PaletteAction::ToggleTheme => {
                let next = theme_mode().toggle();
                set_theme_mode(ctx, next);
                app.show_toast(i18n::theme_toast(next.label()), false);
            }
            PaletteAction::TogglePrivacyMask => {
                app.toggle_privacy_mask();
            }
            PaletteAction::OpenSettings => {
                app.show_settings_modal = true;
            }
            PaletteAction::ToggleInspector => {
                app.set_screen(Screen::DataGrid);
                app.show_inspector = !app.show_inspector;
            }
            PaletteAction::ToggleStructureView => {
                app.set_screen(Screen::DataGrid);
                app.grid_view_mode = match app.grid_view_mode {
                    crate::app::GridViewMode::Data => crate::app::GridViewMode::Structure,
                    crate::app::GridViewMode::Structure => crate::app::GridViewMode::Data,
                };
            }
            PaletteAction::ShowProcessList => {
                app.open_process_list(ctx);
            }
            PaletteAction::GlobalDataSearch => {
                app.show_global_search_modal = true;
            }
            PaletteAction::ToggleShortcuts => {
                app.show_shortcuts_modal = !app.show_shortcuts_modal;
            }
        }
    }
}
