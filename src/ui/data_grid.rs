use egui::{
    Align, Color32, CornerRadius, Id, Layout, Margin, RichText, Sense, Stroke, TextEdit, Ui, Vec2,
};
use egui_extras::{Column, TableBuilder};

use crate::app::{DbClientApp, GridViewMode, Screen, StructureSubTab};
use crate::i18n;
use crate::mock::{FilterChip, FilterOp, PendingEdit};
use crate::theme::{
    bar_h, border_width, control_h, control_h_sm, draw_chevron_down, env_badge, font, font_mono,
    font_mono_medium, font_sans_medium, font_sans_semibold, is_neo, link_button, palette,
    primary_button, row_h, secondary_button, secondary_button_sized, shortcut_label,
    sidebar_row_h, size, stroke, truncate_text,
};
use crate::ui::fx;

pub fn show(app: &mut DbClientApp, ui: &mut Ui) {
    let t = i18n::tr();
    let p = palette();
    let neo = is_neo();
    let bw = border_width();
    let ctx = ui.ctx().clone();
    // Handle Cmd+S commit shortcut on the data grid.
    let commit_pressed = ctx.input_mut(|i| {
        i.consume_shortcut(&egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND,
            egui::Key::S,
        ))
    });
    if commit_pressed && app.total_pending_for_active() > 0 && app.can_edit_active_table() {
        app.commit_pending_edits(&ctx);
    }

    let conn_opt = app.active_connection().cloned();
    let is_read_only = conn_opt
        .as_ref()
        .is_some_and(|c| c.environment.is_read_only());
    let env = conn_opt
        .as_ref()
        .map(|c| c.environment)
        .unwrap_or(crate::driver::Environment::Local);

    // Antigravity-style unified macOS titlebar
    fx::show_unified_titlebar(app, ui);

    // TablePlus-style open connection tab strip
    fx::show_connection_tabs(app, ui);

    // Top header bar
    egui::Panel::top("grid_header")
        .exact_size(bar_h())
        .frame(
            egui::Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(bw, p.border))
                .inner_margin(Margin::symmetric(12, 0)),
        )
        .show(ui, |ui| {
            fx::env_accent_strip(ui, env, app.page_loading || app.tables_loading);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if let Some(conn) = &conn_opt {
                    let dot_color = if app.is_live_connection {
                        Color32::from_rgb(0x22, 0xa0, 0x55)
                    } else {
                        fx::env_accent_color(conn.environment)
                    };
                    fx::pulsing_dot(ui, dot_color, app.is_live_connection);
                    fx::engine_badge(ui, conn.kind);
                    ui.label(
                        RichText::new(&conn.name)
                            .font(font_sans_semibold(font::BODY))
                            .color(p.text),
                    );
                    let subtitle = if conn.kind == crate::driver::DbKind::Sqlite {
                        let base = std::path::Path::new(&conn.database)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .filter(|s| !s.is_empty())
                            .unwrap_or(&conn.database);
                        format!("{} · {base}", conn.kind.label())
                    } else {
                        format!(
                            "{} · {}:{}",
                            conn.kind.label(),
                            conn.host,
                            conn.port
                        )
                    };
                    ui.label(
                        RichText::new(subtitle)
                            .font(font_sans_medium(font::SMALL))
                            .color(p.secondary),
                    );
                    env_badge(ui, conn.environment);
                    if is_read_only {
                        let lbl = if app.prod_write_unlocked {
                            t.write_unlocked
                        } else {
                            t.read_only
                        };
                        if secondary_button_sized(ui, lbl, 0.0, control_h() - 2.0)
                            .on_hover_text(if app.prod_write_unlocked {
                                t.write_unlock_hover_lock
                            } else {
                                t.write_unlock_hover_open
                            })
                            .clicked()
                        {
                            app.request_toggle_production_write();
                        }
                    }
                } else {
                    fx::pulsing_dot(ui, p.muted, false);
                    ui.label(
                        RichText::new("Latch")
                            .font(font_sans_semibold(font::BODY))
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new(t.not_connected)
                            .font(font_sans_medium(font::SMALL))
                            .color(p.muted),
                    );
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if secondary_button_sized(ui, "?", control_h(), control_h())
                        .on_hover_text(t.keyboard_shortcuts)
                        .clicked()
                    {
                        app.show_shortcuts_modal = !app.show_shortcuts_modal;
                    }
                    if link_button(ui, t.disconnect).clicked() {
                        app.request_disconnect();
                    }
                });
            });
        });

    // Left sidebar: schema & table list
    if app.show_sidebar {
    egui::Panel::left("schema_sidebar")
        .exact_size(224.0)
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(p.sidebar)
                .stroke(Stroke::new(bw, p.border))
                .inner_margin(Margin::symmetric(8, 8)),
        )
        .show(ui, |ui| {
            let search_id = Id::unique("table_search_input");
            let search_edit = TextEdit::singleline(&mut app.table_search)
                .id(search_id)
                .hint_text(i18n::search_table_hint(&shortcut_label("P")))
                .font(font_sans_medium(font::SMALL))
                .desired_width(f32::INFINITY)
                .min_size(Vec2::new(0.0, control_h()))
                .align(egui::Align2::LEFT_CENTER)
                .margin(Margin::symmetric(size::PAD_X as i8, 0));
            let resp = ui.add(search_edit);
            if app.focus_table_search {
                resp.request_focus();
                app.focus_table_search = false;
            }

            ui.add_space(8.0);

            if app.tables_loading {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    fx::inline_spinner(ui, 16.0, p.accent);
                    ui.label(
                        RichText::new(t.loading_schema)
                            .font(font_sans_medium(12.0))
                            .color(p.secondary),
                    );
                });
            } else if let Some(err) = &app.tables_error {
                ui.label(
                    RichText::new(err)
                        .font(font_sans_medium(11.5))
                        .color(Color32::from_rgb(0x9b, 0x1c, 0x1c)),
                );
            } else {
                let groups = crate::app::group_tables_by_schema(&app.tables, &app.table_search);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if groups.is_empty() {
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(if app.is_live_connection {
                                t.no_tables_found
                            } else {
                                t.no_tables_disconnected
                            })
                            .font(font_sans_medium(12.0))
                            .color(p.muted),
                        );
                    }
                    let pinned_tables: Vec<crate::driver::TableInfo> = groups
                        .iter()
                        .flat_map(|(_, list)| list.iter())
                        .filter(|tbl| app.is_table_pinned(&tbl.schema, &tbl.name))
                        .cloned()
                        .collect();
                    let render_groups: Vec<(String, Vec<crate::driver::TableInfo>, bool)> = {
                        let mut v = Vec::new();
                        if !pinned_tables.is_empty() {
                            v.push(("★ Pinned".to_string(), pinned_tables, true));
                        }
                        for (schema, schema_tables) in groups {
                            v.push((schema, schema_tables, false));
                        }
                        v
                    };
                    for (schema, schema_tables, is_pinned_section) in render_groups {
                        ui.label(
                            RichText::new(&schema)
                                .font(font_sans_semibold(11.5))
                                .color(if is_pinned_section { p.accent } else { p.secondary }),
                        );
                        ui.add_space(4.0);

                        for tbl in schema_tables {
                            let active = tbl.name == app.active_table;
                            let has_dirty = app.is_table_dirty(&tbl.name);
                            let pinned = app.is_table_pinned(&tbl.schema, &tbl.name);
                            let row_w = ui.available_width();
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(row_w, sidebar_row_h()),
                                Sense::click(),
                            );
                            let resp = resp
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(&tbl.name);

                            let hover_t = fx::anim_bool(
                                ui.ctx(),
                                resp.id.with(if is_pinned_section { "pin_hover" } else { "tbl_hover" }),
                                resp.hovered() && !active,
                                0.14,
                            );
                            let active_t = fx::anim_bool(
                                ui.ctx(),
                                resp.id.with(if is_pinned_section { "pin_active" } else { "tbl_active" }),
                                active,
                                0.16,
                            );

                            let radius = CornerRadius::same(if neo { 0 } else { 4 });
                            if active_t > 0.01 {
                                let bg = fx::lerp_color(p.sidebar, p.accent, active_t);
                                if neo {
                                    ui.painter().rect_filled(
                                        rect.translate(Vec2::splat(2.0)),
                                        radius,
                                        p.border,
                                    );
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
                            } else if hover_t > 0.01 {
                                let bg = fx::lerp_color(p.sidebar, p.hover, hover_t);
                                ui.painter().rect_filled(rect, radius, bg);
                            }

                            let name_color = fx::lerp_color(p.text, p.on_accent, active_t);
                            let count_color = fx::lerp_color(
                                p.secondary,
                                if neo {
                                    p.on_accent
                                } else {
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 225)
                                },
                                active_t,
                            );

                            let base_name = if tbl.has_primary_key {
                                tbl.name.clone()
                            } else {
                                format!("{} (ro)", tbl.name)
                            };
                            let display_name = if pinned && !is_pinned_section {
                                format!("★ {base_name}")
                            } else {
                                base_name
                            };

                            // Measure count column first so table name truncates cleanly without overlapping.
                            let count_str = tbl.estimated_rows.to_string();
                            let count_font = font_mono(font::SMALL);
                            let count_w = ui
                                .painter()
                                .layout_no_wrap(count_str.clone(), count_font.clone(), count_color)
                                .size()
                                .x
                                .max(28.0);
                            let right_pad = 8.0;
                            let count_left = rect.right() - right_pad - count_w;
                            let dirty_w = if has_dirty { 10.0 } else { 0.0 };
                            let text_x = rect.left() + 8.0;
                            let name_max_w = (count_left - dirty_w - 6.0 - text_x).max(0.0);
                            let name_font = font_mono(font::MONO);
                            let clipped_name = truncate_text(
                                ui.painter(),
                                &display_name,
                                &name_font,
                                name_color,
                                name_max_w,
                            );

                            let name_clip = egui::Rect::from_min_max(
                                egui::pos2(text_x, rect.top()),
                                egui::pos2(count_left - dirty_w - 4.0, rect.bottom()),
                            );
                            ui.painter().with_clip_rect(name_clip).text(
                                egui::pos2(text_x, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                clipped_name,
                                name_font,
                                name_color,
                            );
                            if has_dirty {
                                let dot_c = if active {
                                    Color32::from_rgb(0xfd, 0xe6, 0x8a)
                                } else {
                                    Color32::from_rgb(0xd9, 0x77, 0x06)
                                };
                                ui.painter().circle_filled(
                                    egui::pos2(count_left - 5.0, rect.center().y),
                                    3.0,
                                    dot_c,
                                );
                            }
                            ui.painter().text(
                                egui::pos2(rect.right() - right_pad, rect.center().y),
                                egui::Align2::RIGHT_CENTER,
                                count_str,
                                count_font,
                                count_color,
                            );

                            if resp.clicked() {
                                app.select_table(&tbl.name);
                            }
                            resp.context_menu(|ui| {
                                let lbl = if pinned { "Unpin Table" } else { "Pin Table" };
                                if ui.button(lbl).clicked() {
                                    app.toggle_pin_table(&tbl.schema, &tbl.name);
                                    ui.close();
                                }
                            });
                        }
                        ui.add_space(6.0);
                    }
                });
            }
        });
    }

    // Bottom pagination footer
    let is_live = app.is_live_connection;
    let active_cols = app.active_columns();
    let display_rows = app.patched_live_rows();
    let page_size = app.page_size;
    let has_more = app.page_has_more;
    let total_pages = if has_more { app.page + 1 } else { app.page.max(1) };
    if app.page > total_pages {
        app.page = total_pages;
    }
    let start_idx = (app.page - 1) * page_size;
    let row_q = app.row_search.trim().to_lowercase();
    let visible_rows: Vec<(String, Vec<String>)> = if row_q.is_empty() {
        display_rows
    } else {
        display_rows
            .into_iter()
            .filter(|(_, vals)| vals.iter().any(|v| v.to_lowercase().contains(&row_q)))
            .collect()
    };
    let shown_count = visible_rows.len();

    egui::Panel::bottom("grid_footer")
        .exact_size(bar_h())
        .frame(
            egui::Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(bw, p.border))
                .inner_margin(Margin::symmetric(12, 0)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                // Left: TablePlus-style Data | Structure segmented toggle + row CRUD + count
                if is_live && !active_cols.is_empty() {
                    let seg_frame = egui::Frame::NONE
                        .fill(p.bg)
                        .stroke(Stroke::new(bw, p.border))
                        .corner_radius(CornerRadius::same(if neo { 0 } else { 5 }))
                        .inner_margin(Margin::symmetric(2, 2));
                    seg_frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for (mode, lbl) in [
                                (GridViewMode::Data, t.tab_data),
                                (GridViewMode::Structure, t.tab_structure),
                            ] {
                                let selected = app.grid_view_mode == mode;
                                let btn = egui::Button::new(
                                    RichText::new(lbl)
                                        .font(if selected {
                                            font_sans_semibold(font::SMALL)
                                        } else {
                                            font_sans_medium(font::SMALL)
                                        })
                                        .color(if selected { p.on_accent } else { p.secondary }),
                                )
                                .fill(if selected {
                                    p.accent
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(if neo { 0 } else { 4 }))
                                .min_size(Vec2::new(0.0, control_h_sm()));
                                if ui
                                    .add(btn)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    app.grid_view_mode = mode;
                                }
                            }
                        });
                    });

                    if app.can_edit_active_table() {
                        ui.add_space(6.0);
                        if secondary_button(ui, t.add_row).clicked() {
                            app.start_add_row();
                        }
                    }

                    ui.add_space(8.0);
                    let sep_h = 16.0;
                    let (sr, _) = ui.allocate_exact_size(Vec2::new(1.0, sep_h), Sense::hover());
                    ui.painter()
                        .vline(sr.center().x, sr.y_range(), Stroke::new(stroke::THIN, p.border));
                    ui.add_space(8.0);
                }

                let range_label = if !is_live {
                    t.not_connected.to_string()
                } else if shown_count == 0 {
                    i18n::rows_zero(
                        app.page_exec_ms,
                        &crate::telemetry::format_bytes(app.page_payload_bytes),
                    )
                } else {
                    i18n::rows_range(
                        start_idx + 1,
                        start_idx + shown_count,
                        app.page_exec_ms,
                        &crate::telemetry::format_bytes(app.page_payload_bytes),
                    )
                };
                ui.label(
                    RichText::new(range_label)
                        .font(font_mono(font::SMALL))
                        .color(p.secondary),
                );
                if is_live {
                    ui.add_space(6.0);
                    let q_lbl = if app.show_query_log {
                        t.hide_query
                    } else {
                        t.show_query
                    };
                    if secondary_button_sized(ui, q_lbl, 0.0, control_h() - 2.0)
                        .on_hover_text(t.show_query_log_hover)
                        .clicked()
                    {
                        app.show_query_log = !app.show_query_log;
                    }
                }

                // Right: clean ascending page-size selector + boxed prev/next pagination
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    let nav_btn = |ui: &mut Ui, glyph: &str, enabled: bool| -> bool {
                        let btn = egui::Button::new(
                            RichText::new(glyph)
                                .font(font_sans_semibold(font::BODY))
                                .color(if enabled { p.text } else { p.muted }),
                        )
                        .fill(if enabled { p.bg } else { Color32::TRANSPARENT })
                        .stroke(Stroke::new(
                            bw,
                            if enabled { p.border } else { p.border_subtle },
                        ))
                        .corner_radius(CornerRadius::same(if neo { 0 } else { 5 }))
                        .min_size(Vec2::new(control_h(), control_h()));
                        ui.add_enabled(enabled, btn)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(if glyph == "›" {
                                t.next_page
                            } else {
                                t.prev_page
                            })
                            .clicked()
                    };

                    if nav_btn(ui, "›", app.page < total_pages && !app.page_loading) {
                        app.page += 1;
                        if is_live {
                            app.pending_page_reload = true;
                        }
                    }

                    egui::Frame::NONE
                        .inner_margin(Margin::symmetric(6, 0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(i18n::page_label(app.page))
                                    .font(font_mono_medium(font::SMALL))
                                    .color(p.text),
                            );
                        });

                    if nav_btn(ui, "‹", app.page > 1 && !app.page_loading) {
                        app.page -= 1;
                        if is_live {
                            app.pending_page_reload = true;
                        }
                    }

                    ui.add_space(6.0);
                    let (sr, _) = ui.allocate_exact_size(Vec2::new(1.0, 16.0), Sense::hover());
                    ui.painter()
                        .vline(sr.center().x, sr.y_range(), Stroke::new(stroke::THIN, p.border));
                    ui.add_space(6.0);

                    // Rows-per-page dropdown (clean ascending options)
                    let mut next_sz = app.page_size;
                    egui::ComboBox::from_id_salt("footer_page_size")
                        .selected_text(i18n::per_page_label(app.page_size))
                        .width(76.0)
                        .height(control_h())
                        .show_ui(ui, |ui| {
                            for sz in [25usize, 50, 100] {
                                ui.selectable_value(&mut next_sz, sz, i18n::rows_count(sz));
                            }
                        });
                    if next_sz != app.page_size {
                        app.page_size = next_sz;
                        app.page = 1;
                        if is_live {
                            app.pending_page_reload = true;
                        }
                    }
                });
            });
        });

    // Collapsible TablePlus-style Query Log drawer
    if app.show_query_log {
        crate::ui::sql_editor::show_query_log_drawer(app, ui);
    }

    // Pending changes bar + expandable Diff preview drawer
    let active_edits: Vec<PendingEdit> = app.current_table_edits();
    let active_deletes = app.current_table_deletes();
    let active_inserts = app.current_table_inserts();
    let total_pending = active_edits.len() + active_deletes.len() + active_inserts.len();
    let bar_t = ui.ctx().animate_bool_with_time(
        Id::unique("pending_bar_visible"),
        total_pending > 0,
        0.18,
    );
    if total_pending > 0 && bar_t > 0.01 {
        let can_edit = app.can_edit_active_table();
        let bar_h = 52.0 * bar_t;
        egui::Panel::bottom("pending_changes_bar")
            .exact_size(bar_h)
            .frame(
                egui::Frame::NONE
                    .fill(p.pending_bar)
                    .stroke(Stroke::new(bw, p.pending_border))
                    .inner_margin(Margin::symmetric(16, 0)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    fx::pulsing_dot(ui, Color32::from_rgb(0xd9, 0x77, 0x06), true);
                    let mut parts = Vec::new();
                    if !active_edits.is_empty() {
                        parts.push(format!("{} update", active_edits.len()));
                    }
                    if !active_inserts.is_empty() {
                        parts.push(format!("{} insert", active_inserts.len()));
                    }
                    if !active_deletes.is_empty() {
                        parts.push(i18n::deletes_count(active_deletes.len()));
                    }
                    ui.label(
                        RichText::new(i18n::pending_changes_summary(
                            total_pending,
                            &parts.join(" · "),
                        ))
                        .font(font_sans_semibold(12.5))
                        .color(Color32::from_rgb(0x11, 0x11, 0x11)),
                    );
                    ui.add_space(12.0);
                    let preview = if let Some(e) = active_edits.first() {
                        format!("{}  ({} → {})", e.column, e.old_value, e.new_value)
                    } else if let Some(ins) = active_inserts.first() {
                        i18n::insert_cols_preview(ins.len())
                    } else if let Some((pk_col, pk_val)) = active_deletes.first() {
                        format!("- DELETE WHERE {pk_col} = {pk_val}")
                    } else {
                        String::new()
                    };
                    ui.label(
                        RichText::new(preview)
                            .font(font_mono(11.5))
                            .color(Color32::from_rgb(0x33, 0x29, 0x0a)),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.add_enabled_ui(can_edit, |ui| {
                            if primary_button(ui, &format!("Commit  {}", shortcut_label("S")))
                                .clicked()
                            {
                                app.commit_pending_edits(&ctx);
                            }
                        });
                        if secondary_button(ui, t.discard).clicked() {
                            app.discard_pending_edits();
                        }
                        let diff_lbl = if app.show_diff_drawer {
                            t.close_diff
                        } else {
                            t.diff
                        };
                        if secondary_button(ui, diff_lbl).clicked() {
                            app.show_diff_drawer = !app.show_diff_drawer;
                        }
                    });
                });
            });

        if app.show_diff_drawer {
            egui::Panel::bottom("pending_diff_drawer")
                .exact_size(148.0)
                .frame(
                    egui::Frame::NONE
                        .fill(p.panel)
                        .stroke(Stroke::new(bw, p.border))
                        .inner_margin(Margin::symmetric(16, 10)),
                )
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(t.diff_preview_title)
                            .font(font_sans_semibold(12.0))
                            .color(p.text),
                    );
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for e in &active_edits {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("UPDATE {} [{}={}].{}", e.table, e.pk_column, e.row_pk_value, e.column))
                                        .font(font_mono_medium(11.5))
                                        .color(p.text),
                                );
                                ui.label(
                                    RichText::new(&e.old_value)
                                        .font(font_mono(11.5))
                                        .strikethrough()
                                        .color(Color32::from_rgb(0x9b, 0x1c, 0x1c)),
                                );
                                ui.label(RichText::new("→").color(p.muted));
                                ui.label(
                                    RichText::new(&e.new_value)
                                        .font(font_mono_medium(11.5))
                                        .color(Color32::from_rgb(0x04, 0x78, 0x57)),
                                );
                            });
                        }
                        for ins in &active_inserts {
                            let pairs: Vec<String> =
                                ins.iter().map(|(k, v)| format!("{k}={v}")).collect();
                            ui.label(
                                RichText::new(format!("+ INSERT  {}", pairs.join(", ")))
                                    .font(font_mono(11.5))
                                    .color(Color32::from_rgb(0x04, 0x78, 0x57)),
                            );
                        }
                        for (pk_col, pk_val) in &active_deletes {
                            ui.label(
                                RichText::new(format!("- DELETE  WHERE {pk_col} = {pk_val}"))
                                    .font(font_mono(11.5))
                                    .color(Color32::from_rgb(0x9b, 0x1c, 0x1c)),
                            );
                        }
                    });
                });
        }
    }

    // Right-side Whole-Row Inspector panel (all fields + field search + batch Apply)
    if app.show_inspector && app.is_live_connection {
        let can_edit = app.can_edit_active_table();
        let active_pk = app
            .selected_row_pk
            .clone()
            .or_else(|| app.inspected_cell.as_ref().map(|(pk, _, _)| pk.clone()));
        let active_cols_snap = app.active_columns();
        let patched_rows_snap = app.patched_live_rows();
        let current_row = active_pk
            .as_deref()
            .and_then(|pk| patched_rows_snap.iter().find(|(rpk, _)| rpk == pk).cloned());

        // Reset drafts whenever the selected row changes.
        if app.inspector_draft_pk != active_pk {
            app.inspector_draft_pk = active_pk.clone();
            app.inspector_row_drafts.clear();
            if let Some((_, ref rvals)) = current_row {
                for (i, col) in active_cols_snap.iter().enumerate() {
                    if let Some(v) = rvals.get(i) {
                        app.inspector_row_drafts.insert(col.name.clone(), v.clone());
                    }
                }
            }
        }

        egui::Panel::right("cell_inspector")
            .exact_size(340.0)
            .resizable(true)
            .frame(
                egui::Frame::NONE
                    .fill(p.sidebar)
                    .stroke(Stroke::new(bw, p.border))
                    .inner_margin(Margin::symmetric(14, 12)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Row Inspector")
                            .font(font_sans_semibold(13.0))
                            .color(p.text),
                    );
                    if let Some(ref pk) = active_pk {
                        fx::draw_value_pill(
                            ui,
                            &format!("PK: {pk}"),
                            p.badge_staging_bg,
                            p.badge_staging_fg,
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if link_button(ui, "×").clicked() {
                            app.show_inspector = false;
                        }
                    });
                });
                ui.add_space(8.0);

                if let (Some(pk), Some((_, orig_vals))) = (active_pk.clone(), current_row) {
                    // Field search filter bar
                    ui.horizontal(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut app.inspector_field_search)
                                .hint_text("Search field...")
                                .font(font_mono(font::SMALL))
                                .desired_width((ui.available_width() - 32.0).max(120.0))
                                .min_size(Vec2::new(0.0, control_h_sm())),
                        );
                        if !app.inspector_field_search.is_empty() && link_button(ui, "×").clicked()
                        {
                            app.inspector_field_search.clear();
                        }
                    });
                    ui.add_space(6.0);

                    let q = app.inspector_field_search.trim().to_ascii_lowercase();
                    let matching_cols: Vec<(usize, crate::driver::ColumnInfo)> = active_cols_snap
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| {
                            q.is_empty()
                                || c.name.to_ascii_lowercase().contains(&q)
                                || c.data_type.to_ascii_lowercase().contains(&q)
                        })
                        .map(|(i, c)| (i, c.clone()))
                        .collect();

                    ui.label(
                        RichText::new(format!(
                            "Showing {} / {} fields",
                            matching_cols.len(),
                            active_cols_snap.len()
                        ))
                        .font(font_sans_medium(10.5))
                        .color(p.muted),
                    );
                    ui.add_space(6.0);

                    let mut dirty_count = 0usize;
                    let mut staged_changes: Vec<(String, String)> = Vec::new();
                    let mut copied_toast: Option<String> = None;
                    let inspector_db_kind = app
                        .active_connection()
                        .map(|c| c.kind)
                        .unwrap_or(crate::driver::DbKind::Postgres);
                    let footer_reserve = 82.0;

                    egui::ScrollArea::vertical()
                        .id_salt("row_inspector_fields")
                        .max_height((ui.available_height() - footer_reserve).max(140.0))
                        .show(ui, |ui| {
                            if matching_cols.is_empty() {
                                ui.label(
                                    RichText::new("No matching fields.")
                                        .font(font_sans_medium(font::SMALL))
                                        .color(p.muted),
                                );
                            }
                            for (col_idx, col) in &matching_cols {
                                let orig = orig_vals
                                    .get(*col_idx)
                                    .map(|s| s.as_str())
                                    .unwrap_or("");
                                let mask_rule = app.effective_mask_rule(&col.name).cloned();
                                let is_col_masked = mask_rule.is_some();

                                let draft = app
                                    .inspector_row_drafts
                                    .entry(col.name.clone())
                                    .or_insert_with(|| orig.to_string());
                                let is_dirty = !is_col_masked && draft.as_str() != orig;
                                if is_dirty {
                                    dirty_count += 1;
                                    staged_changes.push((col.name.clone(), draft.clone()));
                                }

                                let card_bg = if is_dirty {
                                    p.pending_cell
                                } else {
                                    p.bg
                                };
                                egui::Frame::NONE
                                    .fill(card_bg)
                                    .stroke(Stroke::new(stroke::THIN, p.border_subtle))
                                    .corner_radius(CornerRadius::same(if neo { 0 } else { 5 }))
                                    .inner_margin(Margin::symmetric(8, 6))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(&col.name)
                                                    .font(font_mono_medium(11.5))
                                                    .color(p.text),
                                            );
                                            if col.is_primary_key {
                                                fx::draw_value_pill(
                                                    ui,
                                                    "PK",
                                                    p.badge_staging_bg,
                                                    p.badge_staging_fg,
                                                );
                                            }
                                            if is_col_masked {
                                                fx::draw_value_pill(
                                                    ui,
                                                    "MASK",
                                                    p.badge_staging_bg,
                                                    p.badge_staging_fg,
                                                );
                                            }
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if link_button(ui, t.copy).clicked() {
                                                        let to_copy =
                                                            if let Some(ref rule) = mask_rule
                                                                && app.mask_exports
                                                            {
                                                                crate::masking::mask_value(
                                                                    orig,
                                                                    rule.strategy,
                                                                )
                                                            } else {
                                                                draft.clone()
                                                            };
                                                        ctx.copy_text(to_copy);
                                                        let sfx = if is_col_masked
                                                            && app.mask_exports
                                                        {
                                                            t.masked_suffix
                                                        } else {
                                                            ""
                                                        };
                                                        copied_toast = Some(format!(
                                                            "{}{sfx}",
                                                            t.value_copied_toast
                                                        ));
                                                    }
                                                    ui.label(
                                                        RichText::new(&col.data_type)
                                                            .font(font_mono(10.0))
                                                            .color(p.muted),
                                                    );
                                                },
                                            );
                                        });
                                        ui.add_space(4.0);
                                        if let Some(ref rule) = mask_rule {
                                            let mut masked_display =
                                                crate::masking::mask_value(orig, rule.strategy);
                                            ui.add_enabled(
                                                false,
                                                TextEdit::singleline(&mut masked_display)
                                                    .font(font_mono(11.5))
                                                    .desired_width(f32::INFINITY),
                                            );
                                        } else {
                                            let db_kind = inspector_db_kind;
                                            let is_bool = crate::driver::is_boolean_type(
                                                db_kind,
                                                &col.data_type,
                                            );
                                            let is_json_col = col
                                                .data_type
                                                .to_ascii_lowercase()
                                                .contains("json");

                                            if is_bool {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    let cur = draft.trim().to_ascii_lowercase();
                                                    let is_true = matches!(cur.as_str(), "true" | "t" | "1");
                                                    let is_false = matches!(cur.as_str(), "false" | "f" | "0");
                                                    let true_lbl = if is_true { "● true" } else { "true" };
                                                    let false_lbl = if is_false { "● false" } else { "false" };
                                                    if secondary_button_sized(ui, true_lbl, 64.0, control_h_sm()).clicked() {
                                                        *draft = "true".to_string();
                                                    }
                                                    if secondary_button_sized(ui, false_lbl, 64.0, control_h_sm()).clicked() {
                                                        *draft = "false".to_string();
                                                    }
                                                    if col.is_nullable
                                                        && link_button(ui, "NULL").clicked()
                                                    {
                                                        *draft = "NULL".to_string();
                                                    }
                                                });
                                            } else if !col.enum_values.is_empty() {
                                                egui::ComboBox::from_id_salt((
                                                    "inspector_enum",
                                                    &col.name,
                                                ))
                                                .selected_text(draft.as_str())
                                                .width(ui.available_width().max(120.0))
                                                .show_ui(ui, |ui| {
                                                    if col.is_nullable {
                                                        ui.selectable_value(
                                                            draft,
                                                            "NULL".to_string(),
                                                            "NULL",
                                                        );
                                                    }
                                                    for ev in &col.enum_values {
                                                        ui.selectable_value(
                                                            draft,
                                                            ev.clone(),
                                                            ev.as_str(),
                                                        );
                                                    }
                                                });
                                            } else {
                                                let is_long_or_json = is_json_col
                                                    || orig.len() > 64
                                                    || orig.contains('\n')
                                                    || orig.trim_start().starts_with('{')
                                                    || orig.trim_start().starts_with('[');
                                                if is_long_or_json {
                                                    let mut disp = draft.clone();
                                                    if ui
                                                        .add(
                                                            TextEdit::multiline(&mut disp)
                                                                .font(font_mono(11.5))
                                                                .desired_rows(3)
                                                                .desired_width(f32::INFINITY),
                                                        )
                                                        .changed()
                                                    {
                                                        *draft = disp;
                                                    }
                                                    if is_json_col
                                                        && !draft.trim().eq_ignore_ascii_case("NULL")
                                                    {
                                                        ui.add_space(2.0);
                                                        ui.horizontal(|ui| {
                                                            match serde_json::from_str::<
                                                                serde_json::Value,
                                                            >(
                                                                draft.trim()
                                                            ) {
                                                                Ok(parsed) => {
                                                                    ui.label(
                                                                        RichText::new("● Valid JSON")
                                                                            .font(font_sans_medium(
                                                                                10.0,
                                                                            ))
                                                                            .color(
                                                                                p.badge_local_fg,
                                                                            ),
                                                                    );
                                                                    if link_button(ui, "Pretty")
                                                                        .clicked()
                                                                        && let Ok(pretty) =
                                                                            serde_json::to_string_pretty(
                                                                                &parsed,
                                                                            )
                                                                    {
                                                                        *draft = pretty;
                                                                    }
                                                                }
                                                                Err(_) => {
                                                                    ui.label(
                                                                        RichText::new(
                                                                            "● Invalid JSON",
                                                                        )
                                                                        .font(font_sans_medium(
                                                                            10.0,
                                                                        ))
                                                                        .color(Color32::from_rgb(
                                                                            0x9b, 0x1c, 0x1c,
                                                                        )),
                                                                    );
                                                                }
                                                            }
                                                        });
                                                    }
                                                } else {
                                                    ui.add(
                                                        TextEdit::singleline(draft)
                                                            .font(font_mono(11.5))
                                                            .desired_width(f32::INFINITY),
                                                    );
                                                }
                                                if col.is_nullable || col.default_value.is_some() {
                                                    ui.horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing.x = 8.0;
                                                        if col.is_nullable
                                                            && !draft
                                                                .trim()
                                                                .eq_ignore_ascii_case("NULL")
                                                            && link_button(ui, "Set NULL").clicked()
                                                        {
                                                            *draft = "NULL".to_string();
                                                        }
                                                        if let Some(ref def) = col.default_value
                                                            && link_button(ui, "Use Default")
                                                                .on_hover_text(def)
                                                                .clicked()
                                                        {
                                                            *draft = def.clone();
                                                        }
                                                    });
                                                }
                                            }
                                        }
                                    });
                                ui.add_space(5.0);
                            }
                        });

                    if let Some(msg) = copied_toast {
                        app.show_toast(msg, false);
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let apply_lbl = if dirty_count > 0 {
                            format!("Apply ({dirty_count})")
                        } else {
                            t.apply.to_string()
                        };
                        if can_edit
                            && dirty_count > 0
                            && primary_button(ui, &apply_lbl).clicked()
                        {
                            for (c, v) in &staged_changes {
                                app.stage_edit(&pk, c, v);
                            }
                            app.show_toast(
                                format!("Staged {} field change(s) on row {pk}", staged_changes.len()),
                                false,
                            );
                        }
                        if dirty_count > 0 && secondary_button(ui, "Reset").clicked() {
                            app.inspector_row_drafts.clear();
                            for (i, col) in active_cols_snap.iter().enumerate() {
                                if let Some(v) = orig_vals.get(i) {
                                    app.inspector_row_drafts.insert(col.name.clone(), v.clone());
                                }
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if link_button(ui, "Copy Row JSON").clicked() {
                            let mut obj = serde_json::Map::new();
                            for (i, col) in active_cols_snap.iter().enumerate() {
                                let raw = orig_vals.get(i).map(|s| s.as_str()).unwrap_or("");
                                let val_str = app.mask_export_cell(&col.name, raw);
                                obj.insert(
                                    col.name.clone(),
                                    if val_str.eq_ignore_ascii_case("NULL") {
                                        serde_json::Value::Null
                                    } else {
                                        serde_json::Value::String(val_str)
                                    },
                                );
                            }
                            let json_str =
                                serde_json::to_string_pretty(&serde_json::Value::Object(obj))
                                    .unwrap_or_default();
                            ctx.copy_text(json_str);
                            let sfx = if app.exports_masked() {
                                t.masked_suffix
                            } else {
                                ""
                            };
                            app.show_toast(format!("Row JSON copied{sfx}"), false);
                        }
                        if link_button(ui, "DELETE SQL").clicked() {
                            let pk_col = active_cols_snap
                                .iter()
                                .find(|c| c.is_primary_key)
                                .map(|c| c.name.clone())
                                .unwrap_or_else(|| "id".into());
                            let sql = format!(
                                "DELETE FROM {} WHERE {pk_col} = {pk};",
                                app.active_table
                            );
                            ctx.copy_text(sql);
                            app.show_toast(t.delete_sql_copied, false);
                        }
                    });
                } else {
                    ui.label(
                        RichText::new("Select any row in the grid to inspect all fields.")
                            .font(font_sans_medium(12.0))
                            .color(p.muted),
                    );
                }
            });
    }

    // Main central area: table tabs, filter bar, data grid
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(p.bg))
        .show(ui, |ui| {
            // Table tabs strip (dynamic width, underscore -> space, scrollable, crisp dividers)
            let tabs_w = ui.available_width();
            let mut active_tab_span: Option<(f32, f32)> = None;
            egui::Frame::NONE
                .fill(p.bg)
                .inner_margin(Margin::symmetric(0, 0))
                .show(ui, |ui| {
                    let strip_rect = egui::Rect::from_min_size(
                        ui.cursor().left_top(),
                        Vec2::new(tabs_w, bar_h()),
                    );
                    egui::ScrollArea::horizontal()
                        .id_salt("table_tabs_scroll")
                        .scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                        )
                        .show(ui, |ui| {
                            ui.set_min_height(bar_h());
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                let tabs = app.open_tabs.clone();
                                let total_tabs = tabs.len();
                                for (tab_idx, tab) in tabs.into_iter().enumerate() {
                                    let active = tab == app.active_table;
                                    let dirty = app.is_table_dirty(&tab);
                                    let display_label = tab.replace('_', " ");
                                    let font = if active {
                                        font_sans_semibold(font::BODY)
                                    } else {
                                        font_sans_medium(font::BODY)
                                    };
                                    let galley = ui.painter().layout_no_wrap(
                                        display_label.clone(),
                                        font.clone(),
                                        p.text,
                                    );
                                    let text_w = galley.size().x.clamp(48.0, 220.0);
                                    let dirty_w = if dirty { 12.0 } else { 0.0 };
                                    let tab_w = (14.0 + text_w + dirty_w + 26.0).ceil();

                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(tab_w, bar_h()),
                                        Sense::click(),
                                    );
                                    let resp = resp
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text(&tab);
                                    let hover_t = fx::anim_bool(
                                        ui.ctx(),
                                        resp.id.with("tab_hover"),
                                        resp.hovered() && !active,
                                        0.14,
                                    );
                                    if active {
                                        ui.painter().rect_filled(rect, CornerRadius::ZERO, p.panel);
                                    } else if hover_t > 0.01 {
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::ZERO,
                                            Color32::from_rgba_unmultiplied(
                                                0xec,
                                                0xf0,
                                                0xf6,
                                                (150.0 * hover_t) as u8,
                                            ),
                                        );
                                    }

                                    // Vertical separator between tabs
                                    ui.painter().vline(
                                        rect.right(),
                                        (rect.top() + 8.0)..=(rect.bottom() - 8.0),
                                        Stroke::new(1.0, p.border_subtle),
                                    );

                                    let fg = if active {
                                        p.text
                                    } else {
                                        fx::lerp_color(p.secondary, p.text, hover_t * 0.7)
                                    };
                                    let text_clip = egui::Rect::from_min_max(
                                        egui::pos2(rect.left() + 12.0, rect.top()),
                                        egui::pos2(rect.right() - 26.0 - dirty_w, rect.bottom()),
                                    );
                                    let painter = ui.painter().with_clip_rect(text_clip);
                                    painter.text(
                                        egui::pos2(text_clip.left(), rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        &display_label,
                                        font,
                                        fg,
                                    );

                                    if dirty {
                                        ui.painter().circle_filled(
                                            egui::pos2(rect.right() - 29.0, rect.center().y),
                                            3.2,
                                            Color32::from_rgb(0xd9, 0x77, 0x06),
                                        );
                                    }
                                    let close_rect = egui::Rect::from_center_size(
                                        egui::pos2(rect.right() - 13.0, rect.center().y),
                                        Vec2::splat(16.0),
                                    );
                                    let close_resp = ui.interact(
                                        close_rect,
                                        Id::unique(("close_grid_tab", &tab)),
                                        Sense::click(),
                                    );
                                    ui.painter().text(
                                        close_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        "×",
                                        font_sans_medium(13.0),
                                        if close_resp.hovered() {
                                            p.text
                                        } else {
                                            p.muted
                                        },
                                    );
                                    if active {
                                        active_tab_span = Some((
                                            rect.left().max(strip_rect.left()),
                                            rect.right().min(strip_rect.right()),
                                        ));
                                    }
                                    resp.context_menu(|ui| {
                                        if ui.button(t.close_tab).clicked() {
                                            app.close_table_tab(&tab);
                                            ui.close();
                                        }
                                        if ui
                                            .add_enabled(
                                                total_tabs > 1,
                                                egui::Button::new(t.close_others),
                                            )
                                            .clicked()
                                        {
                                            app.close_other_table_tabs(&tab);
                                            ui.close();
                                        }
                                        if ui
                                            .add_enabled(
                                                tab_idx + 1 < total_tabs,
                                                egui::Button::new(t.close_to_right),
                                            )
                                            .clicked()
                                        {
                                            app.close_right_table_tabs(&tab);
                                            ui.close();
                                        }
                                        if ui
                                            .add_enabled(
                                                tab_idx > 0,
                                                egui::Button::new(t.close_to_left),
                                            )
                                            .clicked()
                                        {
                                            app.close_left_table_tabs(&tab);
                                            ui.close();
                                        }
                                        ui.separator();
                                        if ui.button(t.close_all_tabs).clicked() {
                                            app.close_all_table_tabs();
                                            ui.close();
                                        }
                                        if ui.button(t.copy_table_name).clicked() {
                                            ctx.copy_text(tab.clone());
                                            app.show_toast(i18n::copied_value_toast(&tab), false);
                                            ui.close();
                                        }
                                    });
                                    if close_resp.clicked() {
                                        app.close_table_tab(&tab);
                                    } else if resp.clicked() {
                                        app.select_table(&tab);
                                    }
                                }
                            });
                        });
                    let y = strip_rect.bottom();
                    ui.painter().hline(
                        strip_rect.left()..=strip_rect.right(),
                        y,
                        Stroke::new(bw, p.border),
                    );
                    if let Some((tl, tr)) = active_tab_span
                        && tr > tl
                    {
                        fx::sliding_tab_underline(
                            ui,
                            Id::unique("grid_tab_underline"),
                            tl,
                            tr,
                            y,
                            fx::env_accent_color(env),
                        );
                    }
                });

            // Clean TablePlus-style Filter & Tools bar (single uniform BAR_H row)
            egui::Frame::NONE
                .fill(p.bg)
                .inner_margin(Margin::symmetric(12, 0))
                .show(ui, |ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), bar_h()),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                        // Left: Filter trigger + active filter chips
                        if app.adding_filter {
                            let cols = app.active_columns();
                            egui::Frame::NONE
                                .fill(p.panel)
                                .stroke(Stroke::new(if neo { 2.0 } else { 1.0 }, p.accent))
                                .corner_radius(CornerRadius::same(if neo { 2 } else { 6 }))
                                .inner_margin(Margin::symmetric(8, 3))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        egui::ComboBox::from_id_salt("filter_col")
                                            .selected_text(&app.new_filter_col)
                                            .width(104.0)
                                            .show_ui(ui, |ui| {
                                                for col in &cols {
                                                    ui.selectable_value(
                                                        &mut app.new_filter_col,
                                                        col.name.clone(),
                                                        &col.name,
                                                    );
                                                }
                                            });
                                        egui::ComboBox::from_id_salt("filter_op")
                                            .selected_text(app.new_filter_op.symbol())
                                            .width(84.0)
                                            .show_ui(ui, |ui| {
                                                for op in FilterOp::ALL {
                                                    ui.selectable_value(
                                                        &mut app.new_filter_op,
                                                        op,
                                                        op.symbol(),
                                                    );
                                                }
                                            });
                                        let needs_val = app.new_filter_op.requires_value();
                                        let enter = if needs_val {
                                            let hint = if app.new_filter_op == FilterOp::In {
                                                t.filter_in_hint
                                            } else {
                                                t.filter_value_hint
                                            };
                                            let edit_resp = ui.add(
                                                TextEdit::singleline(&mut app.new_filter_val)
                                                    .hint_text(hint)
                                                    .desired_width(110.0),
                                            );
                                            edit_resp.lost_focus()
                                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                        } else {
                                            false
                                        };
                                        let can_apply = !needs_val
                                            || !app.new_filter_val.trim().is_empty();
                                        if (ui.small_button(t.apply).clicked() || enter)
                                            && can_apply
                                        {
                                            let next_id = app.next_filter_id;
                                            app.next_filter_id += 1;
                                            let chip = FilterChip {
                                                id: next_id,
                                                column: app.new_filter_col.clone(),
                                                operator: app.new_filter_op,
                                                value: if needs_val {
                                                    app.new_filter_val.trim().to_string()
                                                } else {
                                                    String::new()
                                                },
                                            };
                                            app.add_filter(chip);
                                            app.new_filter_val.clear();
                                            app.adding_filter = false;
                                        }
                                        if ui.small_button("×").clicked() {
                                            app.adding_filter = false;
                                        }
                                    });
                                });
                        } else if app.is_live_connection && !active_cols.is_empty() {
                            let filter_btn = egui::Button::new(
                                RichText::new(t.add_filter)
                                    .font(font_sans_medium(font::BODY))
                                    .color(p.text),
                            )
                            .fill(p.panel)
                            .stroke(Stroke::new(bw, p.border))
                            .corner_radius(CornerRadius::same(if neo { 0 } else { 5 }))
                            .min_size(Vec2::new(0.0, control_h()));
                            if ui
                                .add(filter_btn)
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                let cols = app.active_columns();
                                app.new_filter_col =
                                    cols.first().map(|c| c.name.clone()).unwrap_or_default();
                                app.adding_filter = true;
                            }
                            if app.show_raw_where {
                                egui::Frame::NONE
                                    .fill(p.panel)
                                    .stroke(Stroke::new(if neo { 2.0 } else { 1.0 }, p.accent))
                                    .corner_radius(CornerRadius::same(if neo { 2 } else { 6 }))
                                    .inner_margin(Margin::symmetric(8, 3))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("WHERE")
                                                    .font(font_mono_medium(11.0))
                                                    .color(p.accent),
                                            );
                                            let edit_resp = ui.add(
                                                TextEdit::singleline(&mut app.raw_where_draft)
                                                    .hint_text(t.raw_where_hint)
                                                    .font(font_mono(11.0))
                                                    .desired_width(180.0),
                                            );
                                            let enter = edit_resp.lost_focus()
                                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                            if ui.small_button(t.apply).clicked() || enter {
                                                let expr = app.raw_where_draft.clone();
                                                app.apply_raw_where(&expr);
                                            }
                                            if ui.small_button("×").clicked() {
                                                app.show_raw_where = false;
                                            }
                                        });
                                    });
                            } else {
                                let has_raw = app.current_raw_where().is_some();
                                let where_btn = egui::Button::new(
                                    RichText::new(if has_raw { "● WHERE" } else { "WHERE" })
                                        .font(font_mono_medium(11.0))
                                        .color(if has_raw { p.accent } else { p.secondary }),
                                )
                                .fill(p.panel)
                                .stroke(Stroke::new(
                                    bw,
                                    if has_raw { p.accent } else { p.border },
                                ))
                                .corner_radius(CornerRadius::same(if neo { 0 } else { 5 }))
                                .min_size(Vec2::new(0.0, control_h()));
                                if ui
                                    .add(where_btn)
                                    .on_hover_text(t.raw_where_hint)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    app.raw_where_draft = app
                                        .current_raw_where()
                                        .unwrap_or("")
                                        .to_string();
                                    app.show_raw_where = true;
                                }
                            }
                        }

                        if !app.show_raw_where
                            && let Some(raw_expr) = app.current_raw_where().map(str::to_string)
                        {
                            egui::Frame::NONE
                                .fill(p.panel)
                                .stroke(Stroke::new(if neo { 1.8 } else { 1.0 }, p.accent))
                                .corner_radius(CornerRadius::same(if neo { 2 } else { 5 }))
                                .inner_margin(Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        ui.label(
                                            RichText::new(format!("WHERE {raw_expr}"))
                                                .font(font_mono(11.0))
                                                .color(p.accent),
                                        );
                                        if ui
                                            .add(
                                                egui::Label::new(
                                                    RichText::new("×")
                                                        .font(font_sans_medium(12.0))
                                                        .color(p.muted),
                                                )
                                                .sense(Sense::click()),
                                            )
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            app.clear_raw_where();
                                        }
                                    });
                                });
                        }

                        let mut remove_id = None;
                        for chip in app.current_filters() {
                            let label = if !chip.operator.requires_value() {
                                format!("{} {}", chip.column, chip.operator.symbol())
                            } else if chip.operator == FilterOp::In {
                                format!("{} IN ({})", chip.column, chip.value)
                            } else if chip.operator.quotes_value() {
                                format!(
                                    "{} {} '{}'",
                                    chip.column,
                                    chip.operator.symbol(),
                                    chip.value
                                )
                            } else {
                                format!(
                                    "{} {} {}",
                                    chip.column,
                                    chip.operator.symbol(),
                                    chip.value
                                )
                            };
                            egui::Frame::NONE
                                .fill(p.panel)
                                .stroke(Stroke::new(if neo { 1.8 } else { 1.0 }, p.border))
                                .corner_radius(CornerRadius::same(if neo { 2 } else { 5 }))
                                .inner_margin(Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        ui.label(
                                            RichText::new(label)
                                                .font(font_mono(11.0))
                                                .color(p.text),
                                        );
                                        if ui
                                            .add(
                                                egui::Label::new(
                                                    RichText::new("×")
                                                        .font(font_sans_medium(12.0))
                                                        .color(p.muted),
                                                )
                                                .sense(Sense::click()),
                                            )
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            remove_id = Some(chip.id);
                                        }
                                    });
                                });
                        }
                        if let Some(id) = remove_id {
                            app.remove_filter(id);
                        }

                        // Right: Search + grouped tools (Export menu, Columns, Inspector, Refresh)
                        if app.is_live_connection && !active_cols.is_empty() {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;

                                if secondary_button_sized(ui, "↻", control_h(), control_h())
                                    .on_hover_text(t.refresh_table_hover)
                                    .clicked()
                                {
                                    app.pending_page_reload = true;
                                    app.show_toast(
                                        i18n::refreshing_table_toast(&app.active_table),
                                        false,
                                    );
                                }

                                let views_resp = secondary_button(ui, "Views")
                                    .on_hover_text("Saved table views (filters, sort, hidden columns)");
                                draw_chevron_down(
                                    ui.painter(),
                                    egui::pos2(
                                        views_resp.rect.right() - 11.0,
                                        views_resp.rect.center().y,
                                    ),
                                    p.text,
                                );
                                egui::Popup::menu(&views_resp).show(|ui| {
                                    ui.set_min_width(220.0);
                                    let active_tbl = app.active_table.clone();
                                    let active_conn = app.active_connection_id.clone();
                                    let table_views: Vec<_> = app
                                        .saved_views
                                        .iter()
                                        .filter(|v| v.connection_id == active_conn && v.table == active_tbl)
                                        .cloned()
                                        .collect();
                                    if table_views.is_empty() {
                                        ui.label(
                                            RichText::new("No saved views yet.")
                                                .font(font_sans_medium(font::SMALL))
                                                .color(p.muted),
                                        );
                                    } else {
                                        for view in table_views {
                                            ui.horizontal(|ui| {
                                                if ui.button(&view.name).clicked() {
                                                    app.apply_table_view(&view);
                                                    ui.close();
                                                }
                                                if link_button(ui, "×").clicked() {
                                                    app.delete_table_view(&view.id);
                                                }
                                            });
                                        }
                                    }
                                    ui.separator();
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            TextEdit::singleline(&mut app.new_view_name)
                                                .hint_text("View name...")
                                                .font(font_mono(font::SMALL))
                                                .desired_width(130.0),
                                        );
                                        if secondary_button(ui, "Save").clicked() {
                                            app.save_current_table_view();
                                            ui.close();
                                        }
                                    });
                                });

                                let col_lbl = if app.show_col_picker {
                                    t.columns_active
                                } else {
                                    t.columns
                                };
                                if secondary_button(ui, col_lbl)
                                    .on_hover_text(t.columns_hover)
                                    .clicked()
                                {
                                    app.show_col_picker = !app.show_col_picker;
                                }

                                let export_resp = secondary_button(ui, t.export)
                                    .on_hover_text(t.export_hover);
                                draw_chevron_down(
                                    ui.painter(),
                                    egui::pos2(
                                        export_resp.rect.right() - 11.0,
                                        export_resp.rect.center().y,
                                    ),
                                    p.text,
                                );
                                egui::Popup::menu(&export_resp).show(|ui| {
                                    let raw_rows: Vec<Vec<String>> =
                                        visible_rows.iter().map(|(_, r)| r.clone()).collect();
                                    let export_rows =
                                        app.mask_rows_for_export(&active_cols, &raw_rows);
                                    let mask_sfx = if app.exports_masked() {
                                        t.masked_suffix
                                    } else {
                                        ""
                                    };
                                    if ui.button(t.copy_csv).clicked() {
                                        ctx.copy_text(fx::format_csv(&active_cols, &export_rows));
                                        app.show_toast(
                                            format!(
                                                "{}{mask_sfx}",
                                                i18n::copied_csv_toast(export_rows.len())
                                            ),
                                            false,
                                        );
                                        ui.close();
                                    }
                                    if ui.button(t.copy_json).clicked() {
                                        ctx.copy_text(fx::format_json(&active_cols, &export_rows));
                                        app.show_toast(
                                            format!(
                                                "{}{mask_sfx}",
                                                i18n::copied_json_toast(export_rows.len())
                                            ),
                                            false,
                                        );
                                        ui.close();
                                    }
                                    if ui.button(t.copy_sql_insert).clicked() {
                                        ctx.copy_text(fx::format_sql_inserts(
                                            &app.active_table,
                                            &active_cols,
                                            &export_rows,
                                        ));
                                        app.show_toast(
                                            format!(
                                                "{}{mask_sfx}",
                                                i18n::copied_sql_toast(export_rows.len())
                                            ),
                                            false,
                                        );
                                        ui.close();
                                    }
                                    if ui.button("Copy Markdown").clicked() {
                                        ctx.copy_text(fx::format_markdown(
                                            &active_cols,
                                            &export_rows,
                                        ));
                                        app.show_toast(
                                            format!(
                                                "Copied {} rows as Markdown{mask_sfx}",
                                                export_rows.len()
                                            ),
                                            false,
                                        );
                                        ui.close();
                                    }
                                });

                                // Contextual row actions (only when a row is selected)
                                if let Some(sel_pk) = app.selected_row_pk.clone() {
                                    if app.can_edit_active_table() {
                                        let del_lbl = if app.is_row_deleted(&sel_pk) {
                                            t.undo_delete
                                        } else {
                                            t.delete
                                        };
                                        if secondary_button(ui, del_lbl).clicked() {
                                            app.toggle_delete_row(&sel_pk);
                                        }
                                        if secondary_button(ui, t.duplicate).clicked() {
                                            app.start_duplicate_row(&sel_pk);
                                        }
                                    }
                                    if secondary_button(ui, t.copy).clicked()
                                        && let Some((_, row_vals)) =
                                            visible_rows.iter().find(|(pk, _)| pk == &sel_pk)
                                    {
                                        let export_one = app.mask_rows_for_export(
                                            &active_cols,
                                            std::slice::from_ref(row_vals),
                                        );
                                        let mask_sfx = if app.exports_masked() {
                                            t.masked_suffix
                                        } else {
                                            ""
                                        };
                                        ctx.copy_text(fx::format_json(&active_cols, &export_one));
                                        app.show_toast(
                                            format!("{}{mask_sfx}", t.copied_one_row_json),
                                            false,
                                        );
                                    }
                                }

                                ui.add(
                                    TextEdit::singleline(&mut app.row_search)
                                        .hint_text(t.search_page_hint)
                                        .font(font_mono(font::SMALL))
                                        .desired_width(142.0)
                                        .min_size(Vec2::new(142.0, control_h()))
                                        .align(egui::Align2::LEFT_CENTER)
                                        .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                                );
                            });
                        }
                        },
                    );
                });

            // Column Visibility Picker inline strip
            if app.show_col_picker && !active_cols.is_empty() {
                egui::Frame::NONE
                    .fill(p.panel)
                    .stroke(Stroke::new(1.5, p.border))
                    .inner_margin(Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                            ui.label(
                                RichText::new(t.columns_label)
                                    .font(font_sans_semibold(11.5))
                                    .color(p.text),
                            );
                            for col in &active_cols {
                                let mut visible = !app.hidden_columns.contains(&col.name);
                                if ui.checkbox(&mut visible, col.name.as_str()).changed() {
                                    if visible {
                                        app.hidden_columns.remove(&col.name);
                                    } else if app.hidden_columns.len() + 1 < active_cols.len() {
                                        app.hidden_columns.insert(col.name.clone());
                                    }
                                }
                            }
                            if !app.hidden_columns.is_empty()
                                && link_button(ui, t.show_all).clicked()
                            {
                                app.hidden_columns.clear();
                            }
                        });
                    });
            }

            // Inline Insert New Row form card
            if app.adding_row {
                egui::Frame::NONE
                    .fill(p.panel)
                    .stroke(Stroke::new(bw, p.border))
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(t.add_row_staging_title)
                                    .font(font_sans_semibold(12.5))
                                    .color(p.text),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if primary_button(ui, t.add_to_staging).clicked() {
                                    app.stage_insert_row();
                                }
                                if secondary_button(ui, t.cancel).clicked() {
                                    app.adding_row = false;
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(10.0, 6.0);
                            for (col_name, draft_val) in &mut app.new_row_draft {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(col_name.as_str())
                                            .font(font_mono_medium(11.0))
                                            .color(p.secondary),
                                    );
                                    ui.add(
                                        TextEdit::singleline(draft_val)
                                            .hint_text("NULL / default")
                                            .font(font_mono(11.5))
                                            .desired_width(130.0),
                                    );
                                });
                            }
                        });
                    });
            }

            // Hairline divider (allocates space so first grid row never clips under header)
            let (sep_rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 2.0), Sense::hover());
            if app.page_loading {
                fx::indeterminate_bar(ui, sep_rect, fx::env_accent_color(env));
            } else {
                ui.painter().hline(
                    sep_rect.x_range(),
                    sep_rect.top(),
                    Stroke::new(stroke::THIN, p.border),
                );
            }

            // Virtualized data table (or animated empty state when disconnected)
            if !app.is_live_connection {
                ui.vertical_centered(|ui| {
                    ui.add_space(96.0);
                    fx::animated_empty_hero(
                        ui,
                        t.not_connected_title,
                        t.not_connected_subtitle,
                        "DB",
                    );
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        let pad = (ui.available_width() - 280.0).max(0.0) * 0.5;
                        ui.add_space(pad);
                        if primary_button(ui, t.connect_database).clicked() {
                            app.set_screen(Screen::Connections);
                        }
                        if secondary_button(ui, &format!("Command  {}", shortcut_label("K"))).clicked() {
                            app.toggle_palette();
                        }
                    });
                });
                return;
            }
            if app.page_loading {
                fx::shimmer_skeleton_table(ui, active_cols.len().max(4), 9);
                return;
            }
            if let Some(err) = &app.page_error {
                egui::Frame::NONE
                    .fill(Color32::from_rgb(0xfe, 0xec, 0xec))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(0xf5, 0xc2, 0xc2)))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(err)
                                .font(font_sans_medium(12.0))
                                .color(Color32::from_rgb(0x9b, 0x1c, 0x1c)),
                        );
                    });
                return;
            }

            // Structure View (Schema Inspector: Columns | Indexes | Foreign Keys | DDL)
            if app.grid_view_mode == GridViewMode::Structure {
                app.ensure_structure_loaded(&ctx);
                let db_kind = app
                    .active_connection()
                    .map(|c| c.kind)
                    .unwrap_or(crate::driver::DbKind::Postgres);
                let struct_key = (app.active_schema.clone(), app.active_table.clone());
                let is_struct_loading = app.structure_loading.contains(&struct_key);
                let struct_err = app.structure_error.clone();
                let structure_opt = app.active_structure().cloned();
                let cols: Vec<crate::driver::ColumnInfo> = structure_opt
                    .as_ref()
                    .map(|s| s.columns.clone())
                    .unwrap_or_else(|| active_cols.clone());
                let ddl_text = if let Some(ref st) = structure_opt {
                    fx::generate_structure_ddl(db_kind, st)
                } else {
                    let fallback = crate::driver::TableStructure {
                        schema: app.active_schema.clone(),
                        table: app.active_table.clone(),
                        kind: crate::driver::TableKind::Table,
                        columns: cols.clone(),
                        indexes: Vec::new(),
                        foreign_keys: Vec::new(),
                        checks: Vec::new(),
                        raw_ddl: None,
                    };
                    fx::generate_structure_ddl(db_kind, &fallback)
                };
                let fk_cols: std::collections::HashSet<String> = structure_opt
                    .as_ref()
                    .map(|s| {
                        s.foreign_keys
                            .iter()
                            .flat_map(|fk| fk.columns.iter().cloned())
                            .collect()
                    })
                    .unwrap_or_default();
                let composite_pk = cols.iter().filter(|c| c.is_primary_key).count() > 1;
                let mut jump_to_table: Option<(String, String)> = None;
                let mut open_ddl_in_sql = false;

                egui::Frame::NONE
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(i18n::structure_title(
                                    &app.active_schema,
                                    &app.active_table,
                                    cols.len(),
                                ))
                                .font(font_sans_semibold(13.5))
                                .color(p.text),
                            );
                            if let Some(ref st) = structure_opt {
                                fx::draw_value_pill(
                                    ui,
                                    st.kind.label(),
                                    p.panel,
                                    p.secondary,
                                );
                            }
                            if is_struct_loading {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Loading metadata…")
                                        .font(font_sans_medium(font::SMALL))
                                        .color(p.muted),
                                );
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if secondary_button(ui, t.copy_create_ddl).clicked() {
                                    ctx.copy_text(ddl_text.clone());
                                    app.show_toast(t.create_ddl_copied, false);
                                }
                                if secondary_button(ui, "Refresh").clicked() {
                                    app.refresh_active_structure(&ctx);
                                }
                            });
                        });
                        if let Some(err) = struct_err {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!("Metadata warning: {err}"))
                                    .font(font_sans_medium(font::SMALL))
                                    .color(Color32::from_rgb(0xb4, 0x53, 0x09)),
                            );
                        }
                        ui.add_space(8.0);
                        let idx_count = structure_opt.as_ref().map(|s| s.indexes.len()).unwrap_or(0);
                        let fk_count = structure_opt
                            .as_ref()
                            .map(|s| s.foreign_keys.len())
                            .unwrap_or(0);
                        let sub_tabs = [
                            (StructureSubTab::Columns, format!("Columns ({})", cols.len())),
                            (StructureSubTab::Indexes, format!("Indexes ({idx_count})")),
                            (
                                StructureSubTab::ForeignKeys,
                                format!("Foreign Keys ({fk_count})"),
                            ),
                            (StructureSubTab::Ddl, "DDL".to_string()),
                        ];
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (tab, label) in sub_tabs {
                                let active = app.structure_sub_tab == tab;
                                let (fill, fg, bdr) = if active {
                                    (p.badge_local_bg, p.badge_local_fg, p.accent)
                                } else {
                                    (p.panel, p.secondary, p.border)
                                };
                                let btn = egui::Button::new(
                                    RichText::new(label)
                                        .font(font_sans_semibold(font::SMALL))
                                        .color(fg),
                                )
                                .fill(fill)
                                .stroke(Stroke::new(stroke::THIN, bdr))
                                .corner_radius(CornerRadius::same(if neo { 0 } else { 5 }));
                                if ui.add(btn).clicked() {
                                    app.structure_sub_tab = tab;
                                }
                            }
                        });
                        ui.add_space(10.0);

                        match app.structure_sub_tab {
                            StructureSubTab::Columns => {
                                TableBuilder::new(ui)
                                    .id_salt("structure_cols_table")
                                    .striped(false)
                                    .resizable(true)
                                    .column(Column::initial(42.0).at_least(36.0))
                                    .column(Column::initial(180.0).at_least(110.0))
                                    .column(Column::initial(150.0).at_least(100.0))
                                    .column(Column::initial(72.0).at_least(60.0))
                                    .column(Column::initial(160.0).at_least(90.0))
                                    .column(Column::initial(96.0).at_least(76.0))
                                    .column(Column::remainder().at_least(100.0))
                                    .header(row_h(), |mut header| {
                                        for label in [
                                            "#",
                                            t.col_column,
                                            t.col_data_type,
                                            "Null",
                                            "Default",
                                            t.col_key,
                                            "Comment",
                                        ] {
                                            header.col(|ui| {
                                                let r = ui.max_rect();
                                                ui.painter()
                                                    .rect_filled(r, CornerRadius::ZERO, p.panel);
                                                ui.label(
                                                    RichText::new(label)
                                                        .font(font_sans_semibold(font::MONO))
                                                        .color(p.text),
                                                );
                                                ui.painter().hline(
                                                    r.x_range(),
                                                    r.bottom(),
                                                    Stroke::new(bw, p.border),
                                                );
                                            });
                                        }
                                    })
                                    .body(|body| {
                                        body.rows(row_h(), cols.len(), |mut row| {
                                            let idx = row.index();
                                            let col = &cols[idx];
                                            row.col(|ui| {
                                                ui.label(
                                                    RichText::new((idx + 1).to_string())
                                                        .font(font_mono(11.5))
                                                        .color(p.muted),
                                                );
                                            });
                                            row.col(|ui| {
                                                ui.label(
                                                    RichText::new(&col.name)
                                                        .font(font_mono_medium(12.5))
                                                        .color(p.text),
                                                );
                                            });
                                            row.col(|ui| {
                                                ui.label(
                                                    RichText::new(&col.data_type)
                                                        .font(font_mono(12.0))
                                                        .color(p.secondary),
                                                );
                                            });
                                            row.col(|ui| {
                                                let (lbl, bg, fg) = if col.is_nullable {
                                                    ("YES", p.panel, p.muted)
                                                } else {
                                                    ("NO", p.badge_local_bg, p.badge_local_fg)
                                                };
                                                fx::draw_value_pill(ui, lbl, bg, fg);
                                            });
                                            row.col(|ui| {
                                                if let Some(ref def) = col.default_value {
                                                    ui.label(
                                                        RichText::new(def)
                                                            .font(font_mono(11.5))
                                                            .color(p.secondary),
                                                    );
                                                } else {
                                                    ui.label(RichText::new("—").color(p.muted));
                                                }
                                            });
                                            row.col(|ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 4.0;
                                                    if col.is_primary_key {
                                                        let lbl = if composite_pk {
                                                            match col.pk_position {
                                                                Some(pos) => format!("PK #{pos}"),
                                                                None => "PK".to_string(),
                                                            }
                                                        } else {
                                                            "PK".to_string()
                                                        };
                                                        fx::draw_value_pill(
                                                            ui,
                                                            &lbl,
                                                            p.badge_staging_bg,
                                                            p.badge_staging_fg,
                                                        );
                                                    }
                                                    if fk_cols.contains(&col.name) {
                                                        fx::draw_value_pill(
                                                            ui,
                                                            "FK",
                                                            p.badge_local_bg,
                                                            p.badge_local_fg,
                                                        );
                                                    }
                                                    if !col.is_primary_key
                                                        && !fk_cols.contains(&col.name)
                                                    {
                                                        ui.label(RichText::new("—").color(p.muted));
                                                    }
                                                });
                                            });
                                            row.col(|ui| {
                                                if let Some(ref cmt) = col.comment {
                                                    ui.label(
                                                        RichText::new(cmt)
                                                            .font(font_sans_medium(font::SMALL))
                                                            .color(p.secondary),
                                                    );
                                                } else if !col.enum_values.is_empty() {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "enum: {}",
                                                            col.enum_values.join(", ")
                                                        ))
                                                        .font(font_mono(11.0))
                                                        .color(p.muted),
                                                    );
                                                } else {
                                                    ui.label(RichText::new("—").color(p.muted));
                                                }
                                            });
                                        });
                                    });
                            }
                            StructureSubTab::Indexes => {
                                let can_ddl = app.can_edit_active_table();
                                let mut create_sql_to_run: Option<(String, String)> = None;
                                let mut drop_sql_to_run: Option<(String, String)> = None;

                                ui.horizontal(|ui| {
                                    let toggle_lbl = if app.show_add_index {
                                        "Cancel"
                                    } else {
                                        "+ Add Index"
                                    };
                                    ui.add_enabled_ui(can_ddl, |ui| {
                                        if secondary_button(ui, toggle_lbl).clicked() {
                                            app.show_add_index = !app.show_add_index;
                                            app.confirm_drop_index = None;
                                        }
                                    });
                                    if !can_ddl {
                                        ui.label(
                                            RichText::new("Read-only connection — unlock writes to manage indexes.")
                                                .font(font_sans_medium(font::SMALL))
                                                .color(p.muted),
                                        );
                                    }
                                });

                                if app.show_add_index && can_ddl {
                                    ui.add_space(6.0);
                                    egui::Frame::NONE
                                        .fill(p.panel)
                                        .stroke(Stroke::new(stroke::THIN, p.border))
                                        .corner_radius(CornerRadius::same(if neo { 0 } else { 6 }))
                                        .inner_margin(Margin::symmetric(12, 10))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new("Index name:")
                                                        .font(font_sans_medium(font::SMALL))
                                                        .color(p.text),
                                                );
                                                ui.add(
                                                    TextEdit::singleline(&mut app.new_index_name)
                                                        .hint_text("auto-generated if empty")
                                                        .font(font_mono(font::SMALL))
                                                        .desired_width(220.0),
                                                );
                                                ui.checkbox(&mut app.new_index_unique, "UNIQUE");
                                            });
                                            ui.add_space(6.0);
                                            ui.label(
                                                RichText::new("Select column(s):")
                                                    .font(font_sans_medium(font::SMALL))
                                                    .color(p.secondary),
                                            );
                                            ui.horizontal_wrapped(|ui| {
                                                for col in &cols {
                                                    let mut checked = app
                                                        .new_index_cols
                                                        .iter()
                                                        .any(|c| c == &col.name);
                                                    if ui
                                                        .checkbox(&mut checked, col.name.as_str())
                                                        .changed()
                                                    {
                                                        if checked {
                                                            if !app
                                                                .new_index_cols
                                                                .contains(&col.name)
                                                            {
                                                                app.new_index_cols
                                                                    .push(col.name.clone());
                                                            }
                                                        } else {
                                                            app.new_index_cols
                                                                .retain(|c| c != &col.name);
                                                        }
                                                    }
                                                }
                                            });
                                            let preview = crate::driver::build_create_index_sql(
                                                db_kind,
                                                &app.active_schema,
                                                &app.active_table,
                                                &app.new_index_name,
                                                &app.new_index_cols,
                                                app.new_index_unique,
                                            );
                                            ui.add_space(6.0);
                                            match preview {
                                                Ok(sql) => {
                                                    ui.label(
                                                        RichText::new(&sql)
                                                            .font(font_mono(11.0))
                                                            .color(p.secondary),
                                                    );
                                                    ui.add_space(6.0);
                                                    if primary_button(ui, "Create Index").clicked()
                                                    {
                                                        let label = if app
                                                            .new_index_name
                                                            .trim()
                                                            .is_empty()
                                                        {
                                                            "Index created".to_string()
                                                        } else {
                                                            format!(
                                                                "Index '{}' created",
                                                                app.new_index_name.trim()
                                                            )
                                                        };
                                                        create_sql_to_run = Some((sql, label));
                                                    }
                                                }
                                                Err(err) => {
                                                    ui.label(
                                                        RichText::new(err.to_string())
                                                            .font(font_sans_medium(font::SMALL))
                                                            .color(p.muted),
                                                    );
                                                }
                                            }
                                        });
                                }

                                if let Some(drop_name) = app.confirm_drop_index.clone() {
                                    ui.add_space(6.0);
                                    let drop_sql = crate::driver::build_drop_index_sql(
                                        db_kind,
                                        &app.active_schema,
                                        &app.active_table,
                                        &drop_name,
                                    )
                                    .unwrap_or_default();
                                    egui::Frame::NONE
                                        .fill(Color32::from_rgba_unmultiplied(0xdc, 0x26, 0x26, 20))
                                        .stroke(Stroke::new(
                                            stroke::THIN,
                                            Color32::from_rgb(0xdc, 0x26, 0x26),
                                        ))
                                        .corner_radius(CornerRadius::same(if neo { 0 } else { 6 }))
                                        .inner_margin(Margin::symmetric(12, 8))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(format!("Drop index?  {drop_sql}"))
                                                        .font(font_mono(11.5))
                                                        .color(Color32::from_rgb(0x99, 0x1b, 0x1b)),
                                                );
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        if primary_button(ui, "Confirm Drop")
                                                            .clicked()
                                                        {
                                                            drop_sql_to_run = Some((
                                                                drop_sql.clone(),
                                                                format!(
                                                                    "Index '{drop_name}' dropped"
                                                                ),
                                                            ));
                                                        }
                                                        if secondary_button(ui, "Cancel").clicked()
                                                        {
                                                            app.confirm_drop_index = None;
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                }

                                ui.add_space(8.0);
                                let indexes = structure_opt
                                    .as_ref()
                                    .map(|s| s.indexes.as_slice())
                                    .unwrap_or(&[]);
                                if indexes.is_empty() {
                                    ui.label(
                                        RichText::new(if is_struct_loading {
                                            "Loading indexes…"
                                        } else {
                                            "No indexes found."
                                        })
                                        .font(font_sans_medium(font::SMALL))
                                        .color(p.muted),
                                    );
                                } else {
                                    TableBuilder::new(ui)
                                        .id_salt("structure_indexes_table")
                                        .striped(false)
                                        .resizable(true)
                                        .column(Column::initial(200.0).at_least(120.0))
                                        .column(Column::initial(170.0).at_least(100.0))
                                        .column(Column::initial(66.0).at_least(56.0))
                                        .column(Column::initial(66.0).at_least(56.0))
                                        .column(Column::remainder().at_least(130.0))
                                        .column(Column::initial(74.0).at_least(64.0))
                                        .header(row_h(), |mut header| {
                                            for label in [
                                                "Index Name",
                                                "Columns",
                                                "Unique",
                                                "Primary",
                                                "Method / Definition",
                                                "Action",
                                            ] {
                                                header.col(|ui| {
                                                    let r = ui.max_rect();
                                                    ui.painter().rect_filled(
                                                        r,
                                                        CornerRadius::ZERO,
                                                        p.panel,
                                                    );
                                                    ui.label(
                                                        RichText::new(label)
                                                            .font(font_sans_semibold(font::MONO))
                                                            .color(p.text),
                                                    );
                                                    ui.painter().hline(
                                                        r.x_range(),
                                                        r.bottom(),
                                                        Stroke::new(bw, p.border),
                                                    );
                                                });
                                            }
                                        })
                                        .body(|body| {
                                            body.rows(row_h(), indexes.len(), |mut row| {
                                                let ix = &indexes[row.index()];
                                                row.col(|ui| {
                                                    ui.label(
                                                        RichText::new(&ix.name)
                                                            .font(font_mono_medium(12.0))
                                                            .color(p.text),
                                                    );
                                                });
                                                row.col(|ui| {
                                                    ui.label(
                                                        RichText::new(ix.columns.join(", "))
                                                            .font(font_mono(11.5))
                                                            .color(p.secondary),
                                                    );
                                                });
                                                row.col(|ui| {
                                                    let (lbl, bg, fg) = if ix.is_unique {
                                                        ("YES", p.badge_local_bg, p.badge_local_fg)
                                                    } else {
                                                        ("NO", p.panel, p.muted)
                                                    };
                                                    fx::draw_value_pill(ui, lbl, bg, fg);
                                                });
                                                row.col(|ui| {
                                                    let (lbl, bg, fg) = if ix.is_primary {
                                                        (
                                                            "PK",
                                                            p.badge_staging_bg,
                                                            p.badge_staging_fg,
                                                        )
                                                    } else {
                                                        ("—", p.panel, p.muted)
                                                    };
                                                    fx::draw_value_pill(ui, lbl, bg, fg);
                                                });
                                                row.col(|ui| {
                                                    let info = if ix.definition.is_empty() {
                                                        ix.method.as_str()
                                                    } else {
                                                        ix.definition.as_str()
                                                    };
                                                    ui.label(
                                                        RichText::new(info)
                                                            .font(font_mono(11.0))
                                                            .color(p.muted),
                                                    );
                                                });
                                                row.col(|ui| {
                                                    if !ix.is_primary && can_ddl {
                                                        if link_button(ui, "Drop").clicked() {
                                                            app.confirm_drop_index =
                                                                Some(ix.name.clone());
                                                            app.show_add_index = false;
                                                        }
                                                    } else {
                                                        ui.label(RichText::new("—").color(p.muted));
                                                    }
                                                });
                                            });
                                        });
                                }

                                if let Some((sql, msg)) = create_sql_to_run {
                                    app.execute_index_ddl(sql, msg, ctx.clone());
                                }
                                if let Some((sql, msg)) = drop_sql_to_run {
                                    app.execute_index_ddl(sql, msg, ctx.clone());
                                }
                            }
                            StructureSubTab::ForeignKeys => {
                                let fks = structure_opt
                                    .as_ref()
                                    .map(|s| s.foreign_keys.as_slice())
                                    .unwrap_or(&[]);
                                if fks.is_empty() {
                                    ui.label(
                                        RichText::new(if is_struct_loading {
                                            "Loading foreign keys…"
                                        } else {
                                            "No foreign keys defined on this table."
                                        })
                                        .font(font_sans_medium(font::SMALL))
                                        .color(p.muted),
                                    );
                                } else {
                                    TableBuilder::new(ui)
                                        .id_salt("structure_fks_table")
                                        .striped(false)
                                        .resizable(true)
                                        .column(Column::initial(200.0).at_least(110.0))
                                        .column(Column::initial(150.0).at_least(90.0))
                                        .column(Column::initial(240.0).at_least(140.0))
                                        .column(Column::initial(100.0).at_least(80.0))
                                        .column(Column::remainder().at_least(90.0))
                                        .header(row_h(), |mut header| {
                                            for label in [
                                                "Constraint",
                                                "Column(s)",
                                                "References",
                                                "On Update",
                                                "On Delete",
                                            ] {
                                                header.col(|ui| {
                                                    let r = ui.max_rect();
                                                    ui.painter().rect_filled(
                                                        r,
                                                        CornerRadius::ZERO,
                                                        p.panel,
                                                    );
                                                    ui.label(
                                                        RichText::new(label)
                                                            .font(font_sans_semibold(font::MONO))
                                                            .color(p.text),
                                                    );
                                                    ui.painter().hline(
                                                        r.x_range(),
                                                        r.bottom(),
                                                        Stroke::new(bw, p.border),
                                                    );
                                                });
                                            }
                                        })
                                        .body(|body| {
                                            body.rows(row_h(), fks.len(), |mut row| {
                                                let fk = &fks[row.index()];
                                                row.col(|ui| {
                                                    ui.label(
                                                        RichText::new(&fk.name)
                                                            .font(font_mono_medium(12.0))
                                                            .color(p.text),
                                                    );
                                                });
                                                row.col(|ui| {
                                                    ui.label(
                                                        RichText::new(fk.columns.join(", "))
                                                            .font(font_mono(11.5))
                                                            .color(p.secondary),
                                                    );
                                                });
                                                row.col(|ui| {
                                                    let target_lbl = format!(
                                                        "{}.{}({}) ↗",
                                                        fk.ref_schema,
                                                        fk.ref_table,
                                                        fk.ref_columns.join(", ")
                                                    );
                                                    if link_button(ui, &target_lbl).clicked() {
                                                        jump_to_table = Some((
                                                            fk.ref_schema.clone(),
                                                            fk.ref_table.clone(),
                                                        ));
                                                    }
                                                });
                                                row.col(|ui| {
                                                    ui.label(
                                                        RichText::new(&fk.on_update)
                                                            .font(font_mono(11.0))
                                                            .color(p.muted),
                                                    );
                                                });
                                                row.col(|ui| {
                                                    ui.label(
                                                        RichText::new(&fk.on_delete)
                                                            .font(font_mono(11.0))
                                                            .color(p.muted),
                                                    );
                                                });
                                            });
                                        });
                                }
                            }
                            StructureSubTab::Ddl => {
                                ui.horizontal(|ui| {
                                    if secondary_button(ui, "Open in SQL Editor").clicked() {
                                        open_ddl_in_sql = true;
                                    }
                                });
                                ui.add_space(6.0);
                                let mut preview = ddl_text.clone();
                                egui::ScrollArea::both().show(ui, |ui| {
                                    ui.add(
                                        TextEdit::multiline(&mut preview)
                                            .font(font_mono(12.5))
                                            .desired_width(f32::INFINITY)
                                            .interactive(true),
                                    );
                                });
                            }
                        }
                    });

                if let Some((ref_schema, ref_table)) = jump_to_table {
                    app.select_table(&ref_table);
                    if !ref_schema.is_empty() {
                        app.active_schema = ref_schema;
                    }
                    app.grid_view_mode = GridViewMode::Data;
                }
                if open_ddl_in_sql {
                    app.new_sql_tab();
                    app.active_sql_tab_mut().sql = ddl_text;
                    app.mark_workspace_dirty();
                    app.set_screen(Screen::SqlEditor);
                }
                return;
            }

            let visible_col_pairs: Vec<(usize, &crate::driver::ColumnInfo)> = active_cols
                .iter()
                .enumerate()
                .filter(|(_, c)| !app.hidden_columns.contains(&c.name))
                .collect();
            let cols = &active_cols;
            if app.open_tabs.is_empty() || app.active_table.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(96.0);
                    fx::animated_empty_hero(
                        ui,
                        t.no_open_table_title,
                        t.no_open_table_subtitle,
                        "TBL",
                    );
                    ui.add_space(18.0);
                    if secondary_button(
                        ui,
                        &format!("{}  {}", t.sql_editor, shortcut_label("E")),
                    )
                    .clicked()
                    {
                        app.set_screen(Screen::SqlEditor);
                    }
                });
                return;
            }
            if visible_col_pairs.is_empty() {
                return;
            }
            let pk_col = cols
                .iter()
                .position(|c| c.is_primary_key)
                .unwrap_or(0);
            let page_rows = visible_rows;

            let mut commit_edit: Option<(String, String, String)> = None;
            let mut cancel_edit = false;
            let mut copied_toast: Option<String> = None;
            let mut clicked_row_pk: Option<String> = None;
            let mut clicked_cell: Option<(String, String, String)> = None;
            let mut ctx_open_inspector = false;
            let mut ctx_filter: Option<(String, FilterOp, String)> = None;
            let mut ctx_stage_null: Option<(String, String)> = None;
            let mut ctx_revert: Option<(String, String)> = None;
            let mut ctx_toggle_delete: Option<String> = None;
            let can_edit = app.can_edit_active_table();
            let selected_row = app.selected_row_pk.clone();

            let available_w = ui.available_width();
            let col_w = (available_w / visible_col_pairs.len() as f32).max(110.0);

            egui::ScrollArea::horizontal().show(ui, |ui| {
                let mut builder = TableBuilder::new(ui)
                    .striped(false)
                    .resizable(true)
                    .cell_layout(Layout::left_to_right(Align::Center));

                for idx in 0..visible_col_pairs.len() {
                    let initial = if idx == 0 {
                        (col_w * 0.65).max(86.0)
                    } else {
                        col_w
                    };
                    builder = builder.column(Column::initial(initial).at_least(72.0).clip(true));
                }

                builder
                    .header(row_h(), |mut header| {
                        for (_, col) in &visible_col_pairs {
                            header.col(|ui| {
                                let r = ui.max_rect();
                                ui.painter().rect_filled(r, CornerRadius::ZERO, p.panel);
                                let is_sorted = app.sort_column.as_deref() == Some(&col.name);
                                let arrow = if is_sorted {
                                    if app.sort_desc { " ↓" } else { " ↑" }
                                } else {
                                    ""
                                };
                                let align = if col.is_numeric {
                                    Layout::right_to_left(Align::Center)
                                } else {
                                    Layout::left_to_right(Align::Center)
                                };
                                let mask_tip = app
                                    .effective_mask_rule(&col.name)
                                    .map(|r| format!("Masked by '{}' ({})", r.pattern, r.strategy.label()));
                                let header_label = if mask_tip.is_some() {
                                    format!("{} •M{}", col.name, arrow)
                                } else {
                                    format!("{}{}", col.name, arrow)
                                };
                                ui.with_layout(align, |ui| {
                                    ui.add_space(size::PAD_X);
                                    let mut resp = ui.add(
                                        egui::Label::new(
                                            RichText::new(header_label)
                                                .font(font_mono_medium(font::MONO))
                                                .color(if mask_tip.is_some() {
                                                    p.badge_staging_fg
                                                } else {
                                                    p.text
                                                }),
                                        )
                                        .sense(Sense::click()),
                                    );
                                    if let Some(tip) = mask_tip {
                                        resp = resp.on_hover_text(tip);
                                    }
                                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                        app.toggle_sort(&col.name);
                                    }
                                });
                                ui.painter().hline(
                                    r.x_range(),
                                    r.bottom(),
                                    Stroke::new(stroke::THIN, p.border),
                                );
                                ui.painter().vline(
                                    r.right(),
                                    r.y_range(),
                                    Stroke::new(stroke::THIN, p.border_subtle),
                                );
                            });
                        }
                    })
                    .body(|body| {
                        let load_elapsed = app
                            .page_loaded_at
                            .map(|at| at.elapsed().as_secs_f32())
                            .unwrap_or(1.0);
                        if load_elapsed < 0.45 {
                            ctx.request_repaint();
                        }
                        body.rows(row_h(), page_rows.len(), |mut row| {
                            let row_idx = row.index();
                            let row_delay = (row_idx as f32 * 0.018).min(0.2);
                            let row_alpha = fx::ease_out_cubic(
                                ((load_elapsed - row_delay) / 0.22).clamp(0.0, 1.0),
                            );
                            let (row_pk, values) = &page_rows[row_idx];
                            let is_row_selected = selected_row.as_deref() == Some(row_pk.as_str());
                            for &(col_idx, col) in &visible_col_pairs {
                                let val = values.get(col_idx).map(String::as_str).unwrap_or("");
                                let is_pending = app.has_pending_edit(row_pk, &col.name);
                                let is_editing = app
                                    .editing_cell
                                    .as_ref()
                                    .is_some_and(|e| e.0 == *row_pk && e.1 == col.name);

                                row.col(|ui| {
                                    let rect = ui.max_rect();
                                    let fill_rect = rect;
                                    let row_hovered = ui.rect_contains_pointer(fill_rect);
                                    let hover_t = fx::anim_bool(
                                        ui.ctx(),
                                        Id::unique(("cell_hover", row_idx, col_idx)),
                                        row_hovered && !is_editing,
                                        0.1,
                                    );

                                    if is_pending {
                                        // Static amber tint + left accent notch (avoids continuous idle CPU repaints).
                                        ui.painter().rect_filled(
                                            fill_rect,
                                            CornerRadius::ZERO,
                                            p.pending_cell,
                                        );
                                        let notch = egui::Rect::from_min_max(
                                            fill_rect.left_top(),
                                            egui::pos2(fill_rect.left() + 3.0, fill_rect.bottom()),
                                        );
                                        ui.painter().rect_filled(
                                            notch,
                                            CornerRadius::ZERO,
                                            Color32::from_rgb(0xd9, 0x77, 0x06),
                                        );
                                    } else if app.is_row_deleted(row_pk) {
                                        ui.painter().rect_filled(
                                            fill_rect,
                                            CornerRadius::ZERO,
                                            Color32::from_rgb(0xff, 0xd6, 0xd6),
                                        );
                                    } else if is_row_selected {
                                        ui.painter().rect_filled(
                                            fill_rect,
                                            CornerRadius::ZERO,
                                            Color32::from_rgb(0xed, 0xf3, 0xff),
                                        );
                                    } else if hover_t > 0.01 {
                                        ui.painter().rect_filled(
                                            fill_rect,
                                            CornerRadius::ZERO,
                                            Color32::from_rgba_unmultiplied(
                                                0xec,
                                                0xf0,
                                                0xf6,
                                                (190.0 * hover_t) as u8,
                                            ),
                                        );
                                    } else if row_idx % 2 == 1 {
                                        // Subtle alternating zebra tint (TablePlus-style scannability)
                                        ui.painter().rect_filled(
                                            fill_rect,
                                            CornerRadius::ZERO,
                                            if neo {
                                                Color32::from_rgba_unmultiplied(0, 0, 0, 10)
                                            } else {
                                                Color32::from_rgba_unmultiplied(0x14, 0x19, 0x23, 8)
                                            },
                                        );
                                    }

                                    let align = if col.is_numeric {
                                        Layout::right_to_left(Align::Center)
                                    } else {
                                        Layout::left_to_right(Align::Center)
                                    };

                                    ui.with_layout(align, |ui| {
                                        ui.add_space(size::PAD_X);
                                        if is_editing {
                                            if let Some((_, _, draft)) = &mut app.editing_cell {
                                                let te = ui.add(
                                                    TextEdit::singleline(draft)
                                                        .font(font_mono(font::MONO))
                                                        .desired_width(rect.width() - size::PAD_X * 2.0),
                                                );
                                                te.request_focus();
                                                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                                    cancel_edit = true;
                                                } else if ui.input(|i| i.key_pressed(egui::Key::Enter))
                                                    || (te.lost_focus() && !te.has_focus())
                                                {
                                                    commit_edit = Some((
                                                        row_pk.clone(),
                                                        col.name.clone(),
                                                        draft.clone(),
                                                    ));
                                                }
                                            }
                                        } else {
                                            let fade_c = |c: Color32| {
                                                Color32::from_rgba_unmultiplied(
                                                    c.r(),
                                                    c.g(),
                                                    c.b(),
                                                    (c.a() as f32 * row_alpha) as u8,
                                                )
                                            };
                                            let col_mask =
                                                app.effective_mask_rule(&col.name).map(|r| r.strategy);
                                            let display_owned = col_mask
                                                .map(|strat| crate::masking::mask_value(val, strat));
                                            let shown_val =
                                                display_owned.as_deref().unwrap_or(val);
                                            let resp = if shown_val == "NULL" {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new("NULL")
                                                            .font(font_mono(font::SMALL))
                                                            .italics()
                                                            .color(fade_c(p.muted)),
                                                    )
                                                    .sense(Sense::click()),
                                                )
                                            } else if !is_pending
                                                && col_mask.is_none()
                                                && let Some((bg, fg)) = fx::status_pill_colors(val)
                                            {
                                                let pill_id =
                                                    Id::unique(("pill", row_idx, col_idx));
                                                let before = ui.cursor().left_top();
                                                fx::draw_value_pill(ui, val, fade_c(bg), fade_c(fg));
                                                let after_rect = egui::Rect::from_min_max(
                                                    before,
                                                    ui.min_rect().right_bottom(),
                                                );
                                                ui.interact(after_rect, pill_id, Sense::click())
                                            } else {
                                                let color = if col_mask.is_some() {
                                                    p.secondary
                                                } else if col.data_type == "timestamptz" {
                                                    p.secondary
                                                } else {
                                                    p.text
                                                };
                                                let text = RichText::new(shown_val)
                                                    .font(if is_pending {
                                                        font_mono_medium(font::MONO)
                                                    } else {
                                                        font_mono(font::MONO)
                                                    })
                                                    .color(fade_c(color));
                                                ui.add(egui::Label::new(text).sense(Sense::click()))
                                            };

                                            if resp.clicked() {
                                                clicked_row_pk = Some(row_pk.clone());
                                                clicked_cell = Some((
                                                    row_pk.clone(),
                                                    col.name.clone(),
                                                    val.to_string(),
                                                ));
                                            }
                                            resp.context_menu(|ui| {
                                                let copy_val =
                                                    if col_mask.is_some() && app.mask_exports {
                                                        shown_val
                                                    } else {
                                                        val
                                                    };
                                                if ui.button("Copy Cell").clicked() {
                                                    ctx.copy_text(copy_val.to_string());
                                                    let preview = if copy_val.chars().count() > 28 {
                                                        format!(
                                                            "{}…",
                                                            copy_val
                                                                .chars()
                                                                .take(28)
                                                                .collect::<String>()
                                                        )
                                                    } else {
                                                        copy_val.to_string()
                                                    };
                                                    let sfx =
                                                        if col_mask.is_some() && app.mask_exports {
                                                            t.masked_suffix
                                                        } else {
                                                            ""
                                                        };
                                                    copied_toast = Some(format!(
                                                        "{}{sfx}",
                                                        i18n::copied_value_toast(&preview)
                                                    ));
                                                    ui.close();
                                                }
                                                if ui.button("Inspect Row").clicked() {
                                                    clicked_row_pk = Some(row_pk.clone());
                                                    clicked_cell = Some((
                                                        row_pk.clone(),
                                                        col.name.clone(),
                                                        val.to_string(),
                                                    ));
                                                    ctx_open_inspector = true;
                                                    ui.close();
                                                }
                                                ui.separator();
                                                let is_null_val = val.eq_ignore_ascii_case("NULL");
                                                if is_null_val {
                                                    if ui.button("Filter IS NULL").clicked() {
                                                        ctx_filter = Some((
                                                            col.name.clone(),
                                                            FilterOp::IsNull,
                                                            String::new(),
                                                        ));
                                                        ui.close();
                                                    }
                                                    if ui.button("Filter IS NOT NULL").clicked() {
                                                        ctx_filter = Some((
                                                            col.name.clone(),
                                                            FilterOp::IsNotNull,
                                                            String::new(),
                                                        ));
                                                        ui.close();
                                                    }
                                                } else if col_mask.is_none() {
                                                    if ui.button("Filter = value").clicked() {
                                                        ctx_filter = Some((
                                                            col.name.clone(),
                                                            FilterOp::Eq,
                                                            val.to_string(),
                                                        ));
                                                        ui.close();
                                                    }
                                                    if ui.button("Filter != value").clicked() {
                                                        ctx_filter = Some((
                                                            col.name.clone(),
                                                            FilterOp::Neq,
                                                            val.to_string(),
                                                        ));
                                                        ui.close();
                                                    }
                                                }
                                                if can_edit && col_idx != pk_col {
                                                    ui.separator();
                                                    if col.is_nullable
                                                        && col_mask.is_none()
                                                        && !is_null_val
                                                        && ui.button("Set NULL").clicked()
                                                    {
                                                        ctx_stage_null = Some((
                                                            row_pk.clone(),
                                                            col.name.clone(),
                                                        ));
                                                        ui.close();
                                                    }
                                                    if is_pending
                                                        && ui.button("Revert Cell").clicked()
                                                    {
                                                        ctx_revert = Some((
                                                            row_pk.clone(),
                                                            col.name.clone(),
                                                        ));
                                                        ui.close();
                                                    }
                                                    let del_lbl = if app.is_row_deleted(row_pk) {
                                                        "Restore Row"
                                                    } else {
                                                        "Delete Row"
                                                    };
                                                    if ui.button(del_lbl).clicked() {
                                                        ctx_toggle_delete = Some(row_pk.clone());
                                                        ui.close();
                                                    }
                                                }
                                            });
                                            if resp.double_clicked()
                                                && can_edit
                                                && col_idx != pk_col
                                            {
                                                if col_mask.is_some() {
                                                    copied_toast =
                                                        Some(t.toast_masked_edit_blocked.into());
                                                } else {
                                                    app.editing_cell = Some((
                                                        row_pk.clone(),
                                                        col.name.clone(),
                                                        val.to_string(),
                                                    ));
                                                }
                                            }
                                        }
                                    });

                                    ui.painter().hline(
                                        rect.x_range(),
                                        rect.bottom(),
                                        Stroke::new(stroke::THIN, p.border_subtle),
                                    );
                                    ui.painter().vline(
                                        rect.right(),
                                        rect.y_range(),
                                        Stroke::new(stroke::THIN, p.border_subtle),
                                    );
                                });
                            }
                        });
                    });
            });

            if let Some(pk) = clicked_row_pk {
                app.selected_row_pk = Some(pk);
            }
            if let Some(cell) = clicked_cell {
                app.inspected_cell = Some(cell);
            }
            if ctx_open_inspector {
                app.show_inspector = true;
            }
            if let Some((col_name, op, val)) = ctx_filter {
                let id = app.next_filter_id;
                app.next_filter_id += 1;
                app.add_filter(FilterChip {
                    id,
                    column: col_name,
                    operator: op,
                    value: val,
                });
            }
            if let Some((pk, col_name)) = ctx_stage_null {
                app.stage_edit(&pk, &col_name, "NULL");
            }
            if let Some((pk, col_name)) = ctx_revert {
                app.pending_edits.retain(|e| {
                    !(e.table == app.active_table && e.row_pk_value == pk && e.column == col_name)
                });
            }
            if let Some(pk) = ctx_toggle_delete {
                app.toggle_delete_row(&pk);
            }
            if let Some(msg) = copied_toast {
                app.show_toast(msg, false);
            }
            if cancel_edit {
                app.editing_cell = None;
            } else if let Some((pk, col, new_val)) = commit_edit {
                app.stage_edit(&pk, &col, &new_val);
                app.editing_cell = None;
            }
        });
}
