use egui::{
    Align, Color32, CornerRadius, Id, Layout, Margin, RichText, Sense, Stroke, TextEdit, Ui, Vec2,
};
use egui_extras::{Column, TableBuilder};

use crate::app::{DbClientApp, GridViewMode, Screen};
use crate::mock::{FilterChip, FilterOp, PendingEdit};
use crate::theme::{
    env_badge, font_mono, font_mono_medium, font_sans_medium, font_sans_semibold, is_neo,
    link_button, palette, primary_button, secondary_button, shortcut_label, theme_toggle_button,
};
use crate::ui::fx;

pub fn show(app: &mut DbClientApp, ui: &mut Ui) {
    let p = palette();
    let neo = is_neo();
    let bw = if neo { 3.0 } else { 1.0 };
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

    // Top header bar
    egui::Panel::top("grid_header")
        .exact_size(46.0)
        .frame(
            egui::Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(bw, p.border))
                .inner_margin(Margin::symmetric(16, 0)),
        )
        .show(ui, |ui| {
            fx::env_accent_strip(ui, env, app.page_loading || app.tables_loading);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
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
                            .font(font_sans_semibold(13.5))
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new(format!(
                            "{} · {}:{}",
                            conn.kind.label(),
                            conn.host,
                            conn.port
                        ))
                        .font(font_sans_medium(12.0))
                        .color(p.secondary),
                    );
                    env_badge(ui, conn.environment);
                    if is_read_only {
                        ui.label(
                            RichText::new("read-only")
                                .font(font_sans_medium(11.5))
                                .color(p.badge_prod_fg),
                        );
                    }
                } else {
                    fx::pulsing_dot(ui, p.muted, false);
                    ui.label(
                        RichText::new("DB Client")
                            .font(font_sans_semibold(13.5))
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new("Belum terhubung")
                            .font(font_sans_medium(12.0))
                            .color(p.muted),
                    );
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if secondary_button(ui, "?").clicked() {
                        app.show_shortcuts_modal = !app.show_shortcuts_modal;
                    }
                    theme_toggle_button(ui);
                    if secondary_button(ui, &shortcut_label("K")).clicked() {
                        app.toggle_palette();
                    }
                    if link_button(ui, &format!("Koneksi  {}", shortcut_label("N"))).clicked() {
                        app.set_screen(Screen::Connections);
                    }
                    if link_button(ui, &format!("SQL editor  {}", shortcut_label("E"))).clicked() {
                        app.set_screen(Screen::SqlEditor);
                    }
                });
            });
        });

    // Left sidebar: schema & table list
    egui::Panel::left("schema_sidebar")
        .exact_size(224.0)
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(p.sidebar)
                .stroke(Stroke::new(bw, p.border))
                .inner_margin(Margin::symmetric(10, 10)),
        )
        .show(ui, |ui| {
            let search_id = Id::unique("table_search_input");
            let search_edit = TextEdit::singleline(&mut app.table_search)
                .id(search_id)
                .hint_text(format!("Cari tabel ({})", shortcut_label("P")))
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(8, 6));
            let resp = ui.add(search_edit);
            if app.focus_table_search {
                resp.request_focus();
                app.focus_table_search = false;
            }

            ui.add_space(10.0);

            if app.tables_loading {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    fx::inline_spinner(ui, 16.0, p.accent);
                    ui.label(
                        RichText::new("Memuat schema & tabel...")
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
                                "Tabel tidak ditemukan"
                            } else {
                                "Belum ada tabel. Hubungkan ke database dulu."
                            })
                            .font(font_sans_medium(12.0))
                            .color(p.muted),
                        );
                    }
                    for (schema, schema_tables) in groups {
                        ui.label(
                            RichText::new(&schema)
                                .font(font_sans_semibold(11.5))
                                .color(p.secondary),
                        );
                        ui.add_space(4.0);

                        for tbl in schema_tables {
                            let active = tbl.name == app.active_table;
                            let has_dirty = app.is_table_dirty(&tbl.name);
                            let row_w = ui.available_width();
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(row_w, 30.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

                            let hover_t = fx::anim_bool(
                                ui.ctx(),
                                resp.id.with("tbl_hover"),
                                resp.hovered() && !active,
                                0.14,
                            );
                            let active_t = fx::anim_bool(
                                ui.ctx(),
                                resp.id.with("tbl_active"),
                                active,
                                0.16,
                            );

                            if active_t > 0.01 {
                                let bg = fx::lerp_color(p.sidebar, p.accent, active_t);
                                let radius = CornerRadius::same(if neo { 4 } else { 6 });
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
                                        Stroke::new(1.8, p.border),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                            } else if hover_t > 0.01 {
                                let bg = fx::lerp_color(p.sidebar, p.hover, hover_t);
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(if neo { 4 } else { 6 }),
                                    bg,
                                );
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

                            let display_name = if tbl.has_primary_key {
                                tbl.name.clone()
                            } else {
                                format!("{} (ro)", tbl.name)
                            };

                            let text_x = rect.left() + 10.0 + hover_t * 2.5;
                            ui.painter().text(
                                egui::pos2(text_x, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                display_name,
                                font_mono(12.0),
                                name_color,
                            );
                            if has_dirty {
                                let dot_c = if active {
                                    Color32::from_rgb(0xfd, 0xe6, 0x8a)
                                } else {
                                    Color32::from_rgb(0xd9, 0x77, 0x06)
                                };
                                ui.painter().circle_filled(
                                    egui::pos2(rect.right() - 42.0, rect.center().y),
                                    3.2,
                                    dot_c,
                                );
                            }
                            ui.painter().text(
                                egui::pos2(rect.right() - 10.0, rect.center().y),
                                egui::Align2::RIGHT_CENTER,
                                tbl.estimated_rows.to_string(),
                                font_mono(11.5),
                                count_color,
                            );

                            if resp.clicked() {
                                app.select_table(&tbl.name);
                            }
                        }
                        ui.add_space(10.0);
                    }
                });
            }
        });

    // Bottom pagination footer
    let is_live = app.is_live_connection;
    let active_cols = app.active_columns();
    let display_rows = app.patched_live_rows();
    let page_size = app.page_size;
    let has_more = display_rows.len() == page_size;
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
        .exact_size(34.0)
        .frame(
            egui::Frame::NONE
                .fill(p.bg)
                .stroke(Stroke::new(bw, p.border))
                .inner_margin(Margin::symmetric(14, 0)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let range_label = if !is_live {
                    "Tidak terhubung".to_string()
                } else if shown_count == 0 {
                    "Baris 0".to_string()
                } else {
                    format!(
                        "Baris {}–{} ({} ms)",
                        start_idx + 1,
                        start_idx + shown_count,
                        app.page_exec_ms
                    )
                };
                ui.label(
                    RichText::new(range_label)
                        .font(font_sans_medium(12.0))
                        .color(p.secondary),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui
                        .add_enabled(
                            app.page < total_pages && !app.page_loading,
                            egui::Label::new(
                                RichText::new("›")
                                    .font(font_sans_semibold(15.0))
                                    .color(p.secondary),
                            )
                            .sense(Sense::click()),
                        )
                        .clicked()
                    {
                        app.page += 1;
                        if is_live {
                            app.pending_page_reload = true;
                        }
                    }
                    ui.label(
                        RichText::new(format!("Halaman {}", app.page))
                            .font(font_sans_medium(12.0))
                            .color(p.secondary),
                    );
                    ui.add_space(10.0);
                    for sz in [100usize, 50, 25] {
                        let lbl = if app.page_size == sz {
                            format!("[{sz}]")
                        } else {
                            sz.to_string()
                        };
                        if link_button(ui, &lbl).clicked() && app.page_size != sz {
                            app.page_size = sz;
                            app.page = 1;
                            if is_live {
                                app.pending_page_reload = true;
                            }
                        }
                    }
                    if ui
                        .add_enabled(
                            app.page > 1 && !app.page_loading,
                            egui::Label::new(
                                RichText::new("‹")
                                    .font(font_sans_semibold(15.0))
                                    .color(p.secondary),
                            )
                            .sense(Sense::click()),
                        )
                        .clicked()
                    {
                        app.page -= 1;
                        if is_live {
                            app.pending_page_reload = true;
                        }
                    }
                });
            });
        });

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
                        parts.push(format!("{} hapus", active_deletes.len()));
                    }
                    ui.label(
                        RichText::new(format!("{total_pending} perubahan ({})", parts.join(" · ")))
                            .font(font_sans_semibold(12.5))
                            .color(Color32::from_rgb(0x11, 0x11, 0x11)),
                    );
                    ui.add_space(12.0);
                    let preview = if let Some(e) = active_edits.first() {
                        format!("{}  ({} → {})", e.column, e.old_value, e.new_value)
                    } else if let Some(ins) = active_inserts.first() {
                        format!("+ INSERT ({} kolom)", ins.len())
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
                        if secondary_button(ui, "Batalkan").clicked() {
                            app.discard_pending_edits();
                        }
                        let diff_lbl = if app.show_diff_drawer {
                            "Tutup Diff"
                        } else {
                            "Diff"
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
                        RichText::new("Preview Diff Perubahan (1 Transaksi)")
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

    // Right-side Cell Detail Inspector panel (JSON pretty-print + multi-line editor)
    if app.show_inspector && app.is_live_connection {
        let can_edit = app.can_edit_active_table();
        egui::Panel::right("cell_inspector")
            .exact_size(288.0)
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
                        RichText::new("Cell Inspector")
                            .font(font_sans_semibold(13.0))
                            .color(p.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if link_button(ui, "×").clicked() {
                            app.show_inspector = false;
                        }
                    });
                });
                ui.add_space(10.0);

                if let Some((pk, col, val)) = app.inspected_cell.clone() {
                    ui.label(
                        RichText::new(format!("{col}  (PK: {pk})"))
                            .font(font_mono_medium(11.5))
                            .color(p.secondary),
                    );
                    if let Some(col_idx) = app.active_columns().iter().position(|c| c.name == col) {
                        let raw_rows: Vec<Vec<String>> = app
                            .patched_live_rows()
                            .into_iter()
                            .map(|(_, r)| r)
                            .collect();
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(fx::compute_column_stats(&raw_rows, col_idx))
                                .font(font_mono(10.5))
                                .color(p.muted),
                        );
                    }
                    ui.add_space(8.0);

                    let mut draft = val.clone();
                    let is_json = serde_json::from_str::<serde_json::Value>(&draft).ok();
                    if let Some(parsed) = &is_json
                        && (draft.trim_start().starts_with('{')
                            || draft.trim_start().starts_with('['))
                    {
                        ui.label(
                            RichText::new("JSON terdeteksi (pretty-printed)")
                                .font(font_sans_medium(10.5))
                                .color(p.badge_local_fg),
                        );
                        draft = serde_json::to_string_pretty(parsed).unwrap_or(draft);
                    }

                    egui::ScrollArea::vertical()
                        .max_height((ui.available_height() - 56.0).max(120.0))
                        .show(ui, |ui| {
                            let resp = ui.add(
                                TextEdit::multiline(&mut draft)
                                    .font(font_mono(11.5))
                                    .desired_rows(12)
                                    .desired_width(f32::INFINITY),
                            );
                            if resp.changed() {
                                app.inspected_cell = Some((pk.clone(), col.clone(), draft.clone()));
                            }
                        });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if secondary_button(ui, "Salin").clicked() {
                            ctx.copy_text(draft.clone());
                            app.show_toast("Nilai disalin ke clipboard", false);
                        }
                        if can_edit && primary_button(ui, "Terapkan").clicked() {
                            app.stage_edit(&pk, &col, &draft);
                            app.show_toast(format!("Perubahan '{col}' masuk staging"), false);
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if link_button(ui, "UPDATE SQL").clicked() {
                            let pk_col = app
                                .active_columns()
                                .iter()
                                .find(|c| c.is_primary_key)
                                .map(|c| c.name.clone())
                                .unwrap_or_else(|| "id".into());
                            let val_esc = draft.replace('\'', "''");
                            let sql = format!(
                                "UPDATE {} SET {col} = '{val_esc}' WHERE {pk_col} = {pk};",
                                app.active_table
                            );
                            ctx.copy_text(sql);
                            app.show_toast("UPDATE SQL disalin", false);
                        }
                        if link_button(ui, "DELETE SQL").clicked() {
                            let pk_col = app
                                .active_columns()
                                .iter()
                                .find(|c| c.is_primary_key)
                                .map(|c| c.name.clone())
                                .unwrap_or_else(|| "id".into());
                            let sql = format!(
                                "DELETE FROM {} WHERE {pk_col} = {pk};",
                                app.active_table
                            );
                            ctx.copy_text(sql);
                            app.show_toast("DELETE SQL disalin", false);
                        }
                    });
                } else {
                    ui.label(
                        RichText::new("Klik sel di tabel untuk melihat atau mengedit detailnya di sini.")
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
            // Table tabs strip (full-width bottom hairline + sliding indicator)
            let tabs_w = ui.available_width();
            let mut active_tab_span: Option<(f32, f32)> = None;
            egui::Frame::NONE
                .fill(p.bg)
                .inner_margin(Margin::symmetric(8, 0))
                .show(ui, |ui| {
                    ui.set_min_width(tabs_w - 16.0);
                    let row_rect = ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let tabs = app.open_tabs.clone();
                        for tab in tabs {
                            let active = tab == app.active_table;
                            let dirty = app.is_table_dirty(&tab);
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(116.0, 38.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let hover_t = fx::anim_bool(
                                ui.ctx(),
                                resp.id.with("tab_hover"),
                                resp.hovered() && !active,
                                0.14,
                            );
                            if hover_t > 0.01 {
                                ui.painter().rect_filled(
                                    rect.shrink2(Vec2::new(4.0, 6.0)),
                                    CornerRadius::same(5),
                                    Color32::from_rgba_unmultiplied(
                                        0xec,
                                        0xf0,
                                        0xf6,
                                        (215.0 * hover_t) as u8,
                                    ),
                                );
                            }
                            let fg = if active {
                                p.text
                            } else {
                                fx::lerp_color(p.secondary, p.text, hover_t * 0.7)
                            };
                            let font = if active {
                                font_mono_medium(12.5)
                            } else {
                                font_mono(12.5)
                            };
                            let center_x = if dirty {
                                rect.center().x - 5.0
                            } else {
                                rect.center().x
                            };
                            ui.painter().text(
                                egui::pos2(center_x, rect.center().y),
                                egui::Align2::CENTER_CENTER,
                                &tab,
                                font,
                                fg,
                            );
                            if dirty {
                                ui.painter().circle_filled(
                                    egui::pos2(rect.right() - 28.0, rect.center().y),
                                    3.2,
                                    Color32::from_rgb(0xd9, 0x77, 0x06),
                                );
                            }
                            let close_rect = egui::Rect::from_center_size(
                                egui::pos2(rect.right() - 12.0, rect.center().y),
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
                                active_tab_span = Some((rect.left(), rect.right()));
                            }
                            if close_resp.clicked() {
                                app.close_table_tab(&tab);
                            } else if resp.clicked() {
                                app.select_table(&tab);
                            }
                        }
                    });
                    let y = row_rect.response.rect.bottom();
                    ui.painter().hline(
                        0.0..=(row_rect.response.rect.left() + tabs_w),
                        y,
                        Stroke::new(1.0, p.border),
                    );
                    if let Some((tl, tr)) = active_tab_span {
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

            // Filter chips bar
            egui::Frame::NONE
                .fill(p.bg)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        let mut remove_id = None;
                        for chip in app.current_filters() {
                            let label = if chip.operator.quotes_value() {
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
                                .fill(p.bg)
                                .stroke(Stroke::new(1.0, Color32::from_rgb(0xcf, 0xd6, 0xe2)))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        ui.label(
                                            RichText::new(label)
                                                .font(font_mono(11.5))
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

                        if app.adding_filter {
                            let cols = app.active_columns();
                            egui::Frame::NONE
                                .fill(Color32::from_rgb(0xf7, 0xfa, 0xff))
                                .stroke(Stroke::new(1.0, p.accent))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::symmetric(8, 3))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        egui::ComboBox::from_id_salt("filter_col")
                                            .selected_text(&app.new_filter_col)
                                            .width(96.0)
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
                                            .width(56.0)
                                            .show_ui(ui, |ui| {
                                                for op in FilterOp::ALL {
                                                    ui.selectable_value(
                                                        &mut app.new_filter_op,
                                                        op,
                                                        op.symbol(),
                                                    );
                                                }
                                            });
                                        let edit_resp = ui.add(
                                            TextEdit::singleline(&mut app.new_filter_val)
                                                .hint_text("nilai...")
                                                .desired_width(92.0),
                                        );
                                        let enter = edit_resp.lost_focus()
                                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                        if (ui.small_button("Terapkan").clicked() || enter)
                                            && !app.new_filter_val.trim().is_empty()
                                        {
                                            let next_id = app.next_filter_id;
                                            app.next_filter_id += 1;
                                            let chip = FilterChip {
                                                id: next_id,
                                                column: app.new_filter_col.clone(),
                                                operator: app.new_filter_op,
                                                value: app.new_filter_val.trim().to_string(),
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
                        } else if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("+ Filter")
                                        .font(font_sans_medium(11.5))
                                        .color(p.text),
                                )
                                .fill(p.bg)
                                .stroke(Stroke::new(1.0, Color32::from_rgb(0xbf, 0xc7, 0xd4)))
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(0.0, 24.0)),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            let cols = app.active_columns();
                            app.new_filter_col =
                                cols.first().map(|c| c.name.clone()).unwrap_or_default();
                            app.adding_filter = true;
                        }

                        if app.can_edit_active_table() {
                            if secondary_button(ui, "+ Row").clicked() {
                                app.start_add_row();
                            }
                            if let Some(sel_pk) = app.selected_row_pk.clone() {
                                let del_lbl = if app.is_row_deleted(&sel_pk) {
                                    "Batal Hapus"
                                } else {
                                    "Hapus Row"
                                };
                                if secondary_button(ui, del_lbl).clicked() {
                                    app.toggle_delete_row(&sel_pk);
                                }
                            }
                        }

                        if app.is_live_connection && !active_cols.is_empty() {
                            ui.add(
                                TextEdit::singleline(&mut app.row_search)
                                    .hint_text("Cari cepat...")
                                    .font(font_mono(11.5))
                                    .desired_width(126.0)
                                    .margin(Margin::symmetric(8, 4)),
                            );
                            if secondary_button(ui, "Refresh").clicked() {
                                app.pending_page_reload = true;
                                app.show_toast(
                                    format!("Merefresh '{}'...", app.active_table),
                                    false,
                                );
                            }
                            if let Some(sel_pk) = app.selected_row_pk.clone() {
                                if app.can_edit_active_table()
                                    && secondary_button(ui, "Duplikat").clicked()
                                {
                                    app.start_duplicate_row(&sel_pk);
                                }
                                if secondary_button(ui, "Salin Row").clicked() {
                                    if let Some((_, row_vals)) =
                                        visible_rows.iter().find(|(pk, _)| pk == &sel_pk)
                                    {
                                        ctx.copy_text(fx::format_json(
                                            &active_cols,
                                            std::slice::from_ref(row_vals),
                                        ));
                                        app.show_toast("1 baris disalin sebagai JSON", false);
                                    }
                                }
                            }
                            let data_lbl = if app.grid_view_mode == GridViewMode::Data {
                                "● Data"
                            } else {
                                "Data"
                            };
                            let struct_lbl = if app.grid_view_mode == GridViewMode::Structure {
                                "● Structure"
                            } else {
                                "Structure"
                            };
                            if secondary_button(ui, data_lbl).clicked() {
                                app.grid_view_mode = GridViewMode::Data;
                            }
                            if secondary_button(ui, struct_lbl).clicked() {
                                app.grid_view_mode = GridViewMode::Structure;
                            }
                            if secondary_button(ui, "CSV").clicked() {
                                let raw_rows: Vec<Vec<String>> =
                                    visible_rows.iter().map(|(_, r)| r.clone()).collect();
                                ctx.copy_text(fx::format_csv(&active_cols, &raw_rows));
                                app.show_toast(
                                    format!("{} baris disalin sebagai CSV", raw_rows.len()),
                                    false,
                                );
                            }
                            if secondary_button(ui, "JSON").clicked() {
                                let raw_rows: Vec<Vec<String>> =
                                    visible_rows.iter().map(|(_, r)| r.clone()).collect();
                                ctx.copy_text(fx::format_json(&active_cols, &raw_rows));
                                app.show_toast(
                                    format!("{} baris disalin sebagai JSON", raw_rows.len()),
                                    false,
                                );
                            }
                            if secondary_button(ui, "SQL").clicked() {
                                let raw_rows: Vec<Vec<String>> =
                                    visible_rows.iter().map(|(_, r)| r.clone()).collect();
                                ctx.copy_text(fx::format_sql_inserts(
                                    &app.active_table,
                                    &active_cols,
                                    &raw_rows,
                                ));
                                app.show_toast(
                                    format!("{} INSERT SQL disalin", raw_rows.len()),
                                    false,
                                );
                            }
                            let col_lbl = if app.show_col_picker {
                                "● Kolom"
                            } else {
                                "Kolom"
                            };
                            if secondary_button(ui, col_lbl).clicked() {
                                app.show_col_picker = !app.show_col_picker;
                            }
                            let insp_lbl = if app.show_inspector {
                                "● Inspector"
                            } else {
                                "Inspector"
                            };
                            if secondary_button(ui, insp_lbl).clicked() {
                                app.show_inspector = !app.show_inspector;
                            }
                        }

                        if let Some(msg) = &app.status_message {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                egui::Frame::NONE
                                    .fill(p.badge_local_bg)
                                    .corner_radius(CornerRadius::same(4))
                                    .inner_margin(Margin::symmetric(8, 3))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(msg)
                                                .font(font_sans_medium(11.5))
                                                .color(p.badge_local_fg),
                                        );
                                    });
                            });
                        }
                    });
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
                                RichText::new("Kolom:")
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
                                && link_button(ui, "Tampilkan semua").clicked()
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
                                RichText::new("Tambah Baris Baru (staging)")
                                    .font(font_sans_semibold(12.5))
                                    .color(p.text),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if primary_button(ui, "Masukkan Staging").clicked() {
                                    app.stage_insert_row();
                                }
                                if secondary_button(ui, "Batal").clicked() {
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

            // Hairline divider (or animated indeterminate bar while loading)
            let sep_rect = ui.available_rect_before_wrap();
            if app.page_loading {
                let bar_rect = egui::Rect::from_min_size(
                    sep_rect.left_top(),
                    Vec2::new(sep_rect.width(), 2.0),
                );
                fx::indeterminate_bar(ui, bar_rect, fx::env_accent_color(env));
            } else {
                ui.painter().hline(
                    sep_rect.x_range(),
                    sep_rect.top(),
                    Stroke::new(1.0, p.border_subtle),
                );
            }

            // Virtualized data table (or animated empty state when disconnected)
            if !app.is_live_connection {
                ui.vertical_centered(|ui| {
                    ui.add_space(96.0);
                    fx::animated_empty_hero(
                        ui,
                        "Belum terhubung ke database",
                        "Pilih koneksi tersimpan atau buat koneksi PostgreSQL / MySQL baru.",
                        "DB",
                    );
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        let pad = (ui.available_width() - 280.0).max(0.0) * 0.5;
                        ui.add_space(pad);
                        if primary_button(ui, "Hubungkan database").clicked() {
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

            // Structure View (Schema Inspector)
            if app.grid_view_mode == GridViewMode::Structure {
                let cols = &active_cols;
                egui::Frame::NONE
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Struktur Tabel: {}.{} ({} kolom)",
                                    app.active_schema,
                                    app.active_table,
                                    cols.len()
                                ))
                                .font(font_sans_semibold(13.5))
                                .color(p.text),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if secondary_button(ui, "Salin CREATE DDL").clicked() {
                                    let ddl = fx::generate_create_table_ddl(
                                        &app.active_schema,
                                        &app.active_table,
                                        cols,
                                    );
                                    ctx.copy_text(ddl);
                                    app.show_toast("CREATE TABLE DDL disalin", false);
                                }
                            });
                        });
                        ui.add_space(10.0);
                        TableBuilder::new(ui)
                            .striped(false)
                            .resizable(true)
                            .column(Column::initial(48.0).at_least(40.0))
                            .column(Column::initial(220.0).at_least(120.0))
                            .column(Column::initial(180.0).at_least(110.0))
                            .column(Column::initial(90.0).at_least(70.0))
                            .column(Column::remainder().at_least(90.0))
                            .header(34.0, |mut header| {
                                for label in ["#", "Kolom", "Tipe Data", "Key", "Numerik"] {
                                    header.col(|ui| {
                                        ui.label(
                                            RichText::new(label)
                                                .font(font_sans_semibold(12.0))
                                                .color(p.text),
                                        );
                                        let r = ui.max_rect();
                                        ui.painter().hline(
                                            r.x_range(),
                                            r.bottom(),
                                            Stroke::new(bw, p.border),
                                        );
                                    });
                                }
                            })
                            .body(|body| {
                                body.rows(34.0, cols.len(), |mut row| {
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
                                        if col.is_primary_key {
                                            fx::draw_value_pill(
                                                ui,
                                                "PK",
                                                p.badge_staging_bg,
                                                p.badge_staging_fg,
                                            );
                                        } else {
                                            ui.label(RichText::new("—").color(p.muted));
                                        }
                                    });
                                    row.col(|ui| {
                                        let (lbl, bg, fg) = if col.is_numeric {
                                            ("YES", p.badge_local_bg, p.badge_local_fg)
                                        } else {
                                            ("NO", p.panel, p.muted)
                                        };
                                        fx::draw_value_pill(ui, lbl, bg, fg);
                                    });
                                });
                            });
                    });
                return;
            }

            let visible_col_pairs: Vec<(usize, &crate::driver::ColumnInfo)> = active_cols
                .iter()
                .enumerate()
                .filter(|(_, c)| !app.hidden_columns.contains(&c.name))
                .collect();
            let cols = &active_cols;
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
                    .header(34.0, |mut header| {
                        for (_, col) in &visible_col_pairs {
                            header.col(|ui| {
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
                                ui.with_layout(align, |ui| {
                                    ui.add_space(10.0);
                                    let resp = ui.add(
                                        egui::Label::new(
                                            RichText::new(format!("{}{}", col.name, arrow))
                                                .font(font_mono_medium(12.0))
                                                .color(p.text),
                                        )
                                        .sense(Sense::click()),
                                    );
                                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                        app.toggle_sort(&col.name);
                                    }
                                });
                                let r = ui.max_rect();
                                ui.painter().hline(
                                    (r.left() - 4.0)..=(r.right() + 12.0),
                                    r.bottom(),
                                    Stroke::new(1.0, p.border),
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
                        body.rows(36.0, page_rows.len(), |mut row| {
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
                                    let fill_rect = egui::Rect::from_min_max(
                                        egui::pos2(rect.left() - 4.0, rect.top()),
                                        egui::pos2(rect.right() + 4.0, rect.bottom()),
                                    );
                                    let row_hovered = ui.rect_contains_pointer(fill_rect);
                                    let hover_t = fx::anim_bool(
                                        ui.ctx(),
                                        Id::unique(("cell_hover", row_idx, col_idx)),
                                        row_hovered && !is_editing,
                                        0.1,
                                    );

                                    if is_pending {
                                        let pulse =
                                            (ui.input(|i| i.time) as f32 * 2.6).sin() * 0.5 + 0.5;
                                        let bg = fx::lerp_color(
                                            p.pending_cell,
                                            Color32::from_rgb(0xff, 0xf2, 0xc2),
                                            pulse * 0.45,
                                        );
                                        ui.painter().rect_filled(fill_rect, CornerRadius::ZERO, bg);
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
                                    }

                                    let align = if col.is_numeric {
                                        Layout::right_to_left(Align::Center)
                                    } else {
                                        Layout::left_to_right(Align::Center)
                                    };

                                    ui.with_layout(align, |ui| {
                                        ui.add_space(10.0);
                                        if is_editing {
                                            if let Some((_, _, draft)) = &mut app.editing_cell {
                                                let te = ui.add(
                                                    TextEdit::singleline(draft)
                                                        .font(font_mono(12.5))
                                                        .desired_width(rect.width() - 20.0),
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
                                            let resp = if val == "NULL" {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new("NULL")
                                                            .font(font_mono(11.5))
                                                            .italics()
                                                            .color(fade_c(p.muted)),
                                                    )
                                                    .sense(Sense::click()),
                                                )
                                            } else if !is_pending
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
                                                let color = if col.data_type == "timestamptz" {
                                                    p.secondary
                                                } else {
                                                    p.text
                                                };
                                                let text = RichText::new(val)
                                                    .font(if is_pending {
                                                        font_mono_medium(12.5)
                                                    } else {
                                                        font_mono(12.5)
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
                                            if resp.secondary_clicked() {
                                                ctx.copy_text(val.to_string());
                                                let preview = if val.chars().count() > 28 {
                                                    format!(
                                                        "{}…",
                                                        val.chars().take(28).collect::<String>()
                                                    )
                                                } else {
                                                    val.to_string()
                                                };
                                                copied_toast = Some(format!("Disalin: {preview}"));
                                            }
                                            if resp.double_clicked()
                                                && can_edit
                                                && col_idx != pk_col
                                            {
                                                app.editing_cell = Some((
                                                    row_pk.clone(),
                                                    col.name.clone(),
                                                    val.to_string(),
                                                ));
                                            }
                                        }
                                    });

                                    ui.painter().hline(
                                        (rect.left() - 4.0)..=(rect.right() + 12.0),
                                        rect.bottom(),
                                        Stroke::new(1.0, p.border_subtle),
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
