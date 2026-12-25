use egui::{
    Align, Color32, CornerRadius, Id, Layout, Margin, RichText, Sense, Stroke, TextEdit, Ui, Vec2,
};
use egui_extras::{Column, TableBuilder};

use crate::app::{DbClientApp, GridViewMode, Screen};
use crate::mock::{FilterChip, FilterOp, PendingEdit};
use crate::theme::{
    bar_h, border_width, control_h, control_h_sm, density_toggle_button, draw_chevron_down,
    env_badge, font, font_mono, font_mono_medium, font_sans_medium, font_sans_semibold, is_neo,
    link_button, palette, primary_button, row_h, secondary_button, secondary_button_sized,
    shortcut_label, sidebar_row_h, size, stroke, theme_toggle_button, truncate_text,
};
use crate::ui::fx;

pub fn show(app: &mut DbClientApp, ui: &mut Ui) {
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
                    ui.label(
                        RichText::new(format!(
                            "{} · {}:{}",
                            conn.kind.label(),
                            conn.host,
                            conn.port
                        ))
                        .font(font_sans_medium(font::SMALL))
                        .color(p.secondary),
                    );
                    env_badge(ui, conn.environment);
                    if is_read_only {
                        let lbl = if app.prod_write_unlocked {
                            "WRITE UNLOCKED"
                        } else {
                            "read-only"
                        };
                        if secondary_button_sized(ui, lbl, 0.0, control_h() - 2.0)
                            .on_hover_text(if app.prod_write_unlocked {
                                "Klik untuk mengunci kembali ke read-only"
                            } else {
                                "Klik untuk membuka akses write sementara (verifikasi Keychain)"
                            })
                            .clicked()
                        {
                            app.request_toggle_production_write();
                        }
                    }
                } else {
                    fx::pulsing_dot(ui, p.muted, false);
                    ui.label(
                        RichText::new("DB Client")
                            .font(font_sans_semibold(font::BODY))
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new("Belum terhubung")
                            .font(font_sans_medium(font::SMALL))
                            .color(p.muted),
                    );
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if secondary_button_sized(ui, "?", control_h(), control_h())
                        .on_hover_text("Shortcut keyboard")
                        .clicked()
                    {
                        app.show_shortcuts_modal = !app.show_shortcuts_modal;
                    }
                    density_toggle_button(ui);
                    theme_toggle_button(ui);
                    if secondary_button_sized(ui, &shortcut_label("K"), 64.0, control_h())
                        .on_hover_text("Buka Command Palette")
                        .clicked()
                    {
                        app.toggle_palette();
                    }
                    if link_button(ui, "Putus").clicked() {
                        app.request_disconnect();
                    }
                    if link_button(ui, &format!("Koneksi {}", shortcut_label("N"))).clicked() {
                        app.set_screen(Screen::Connections);
                    }
                    if link_button(ui, &format!("SQL editor {}", shortcut_label("E"))).clicked() {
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
                .inner_margin(Margin::symmetric(8, 8)),
        )
        .show(ui, |ui| {
            let search_id = Id::unique("table_search_input");
            let search_edit = TextEdit::singleline(&mut app.table_search)
                .id(search_id)
                .hint_text(format!("Cari tabel ({})", shortcut_label("P")))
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
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(row_w, sidebar_row_h()),
                                Sense::click(),
                            );
                            let resp = resp
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(&tbl.name);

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

                            let display_name = if tbl.has_primary_key {
                                tbl.name.clone()
                            } else {
                                format!("{} (ro)", tbl.name)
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
                        }
                        ui.add_space(6.0);
                    }
                });
            }
        });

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
                                (GridViewMode::Data, "Data"),
                                (GridViewMode::Structure, "Structure"),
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
                        if secondary_button(ui, "+ Row").clicked() {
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
                    "Tidak terhubung".to_string()
                } else if shown_count == 0 {
                    format!(
                        "0 baris · {} ms · {}",
                        app.page_exec_ms,
                        crate::telemetry::format_bytes(app.page_payload_bytes)
                    )
                } else {
                    format!(
                        "{}–{} baris · {} ms · {}",
                        start_idx + 1,
                        start_idx + shown_count,
                        app.page_exec_ms,
                        crate::telemetry::format_bytes(app.page_payload_bytes)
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
                        "Hide Query"
                    } else {
                        "Show Query"
                    };
                    if secondary_button_sized(ui, q_lbl, 0.0, control_h() - 2.0)
                        .on_hover_text("Tampilkan/sembunyikan SQL query & statistik")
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
                                "Halaman berikutnya"
                            } else {
                                "Halaman sebelumnya"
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
                                RichText::new(format!("Hal {}", app.page))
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
                        .selected_text(format!("{} / hal", app.page_size))
                        .width(76.0)
                        .height(control_h())
                        .show_ui(ui, |ui| {
                            for sz in [25usize, 50, 100] {
                                ui.selectable_value(&mut next_sz, sz, format!("{sz} baris"));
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
                                        if ui.button("Close Tab").clicked() {
                                            app.close_table_tab(&tab);
                                            ui.close();
                                        }
                                        if ui
                                            .add_enabled(
                                                total_tabs > 1,
                                                egui::Button::new("Close Others"),
                                            )
                                            .clicked()
                                        {
                                            app.close_other_table_tabs(&tab);
                                            ui.close();
                                        }
                                        if ui
                                            .add_enabled(
                                                tab_idx + 1 < total_tabs,
                                                egui::Button::new("Close to the Right"),
                                            )
                                            .clicked()
                                        {
                                            app.close_right_table_tabs(&tab);
                                            ui.close();
                                        }
                                        if ui
                                            .add_enabled(
                                                tab_idx > 0,
                                                egui::Button::new("Close to the Left"),
                                            )
                                            .clicked()
                                        {
                                            app.close_left_table_tabs(&tab);
                                            ui.close();
                                        }
                                        ui.separator();
                                        if ui.button("Close All Tabs").clicked() {
                                            app.close_all_table_tabs();
                                            ui.close();
                                        }
                                        if ui.button("Copy Table Name").clicked() {
                                            ctx.copy_text(tab.clone());
                                            app.show_toast(format!("Disalin: {tab}"), false);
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
                                                .desired_width(96.0),
                                        );
                                        let enter = edit_resp.lost_focus()
                                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                        if (ui.small_button("Apply").clicked() || enter)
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
                        } else if app.is_live_connection && !active_cols.is_empty() {
                            let filter_btn = egui::Button::new(
                                RichText::new("+ Filter")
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
                        }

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
                                    .on_hover_text("Refresh tabel (Cmd+R)")
                                    .clicked()
                                {
                                    app.pending_page_reload = true;
                                    app.show_toast(
                                        format!("Merefresh '{}'...", app.active_table),
                                        false,
                                    );
                                }

                                let insp_lbl = if app.show_inspector {
                                    "● Inspector"
                                } else {
                                    "Inspector"
                                };
                                if secondary_button(ui, insp_lbl)
                                    .on_hover_text("Tampilkan/sembunyikan detail sel")
                                    .clicked()
                                {
                                    app.show_inspector = !app.show_inspector;
                                }

                                let col_lbl = if app.show_col_picker {
                                    "● Kolom"
                                } else {
                                    "Kolom"
                                };
                                if secondary_button(ui, col_lbl)
                                    .on_hover_text("Pilih kolom yang ditampilkan")
                                    .clicked()
                                {
                                    app.show_col_picker = !app.show_col_picker;
                                }

                                let export_resp = secondary_button(ui, "Export   ")
                                    .on_hover_text("Salin hasil ke CSV, JSON, atau SQL INSERT");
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
                                    if ui.button("Copy CSV").clicked() {
                                        ctx.copy_text(fx::format_csv(&active_cols, &raw_rows));
                                        app.show_toast(
                                            format!("{} baris disalin sebagai CSV", raw_rows.len()),
                                            false,
                                        );
                                        ui.close();
                                    }
                                    if ui.button("Copy JSON").clicked() {
                                        ctx.copy_text(fx::format_json(&active_cols, &raw_rows));
                                        app.show_toast(
                                            format!("{} baris disalin sebagai JSON", raw_rows.len()),
                                            false,
                                        );
                                        ui.close();
                                    }
                                    if ui.button("Copy SQL INSERT").clicked() {
                                        ctx.copy_text(fx::format_sql_inserts(
                                            &app.active_table,
                                            &active_cols,
                                            &raw_rows,
                                        ));
                                        app.show_toast(
                                            format!("{} INSERT SQL disalin", raw_rows.len()),
                                            false,
                                        );
                                        ui.close();
                                    }
                                });

                                // Contextual row actions (only when a row is selected)
                                if let Some(sel_pk) = app.selected_row_pk.clone() {
                                    if app.can_edit_active_table() {
                                        let del_lbl = if app.is_row_deleted(&sel_pk) {
                                            "Batal Hapus"
                                        } else {
                                            "Hapus"
                                        };
                                        if secondary_button(ui, del_lbl).clicked() {
                                            app.toggle_delete_row(&sel_pk);
                                        }
                                        if secondary_button(ui, "Duplikat").clicked() {
                                            app.start_duplicate_row(&sel_pk);
                                        }
                                    }
                                    if secondary_button(ui, "Salin").clicked()
                                        && let Some((_, row_vals)) =
                                            visible_rows.iter().find(|(pk, _)| pk == &sel_pk)
                                    {
                                        ctx.copy_text(fx::format_json(
                                            &active_cols,
                                            std::slice::from_ref(row_vals),
                                        ));
                                        app.show_toast("1 baris disalin sebagai JSON", false);
                                    }
                                }

                                ui.add(
                                    TextEdit::singleline(&mut app.row_search)
                                        .hint_text("Cari di halaman...")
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
                            .header(row_h(), |mut header| {
                                for label in ["#", "Kolom", "Tipe Data", "Key", "Numerik"] {
                                    header.col(|ui| {
                                        let r = ui.max_rect();
                                        ui.painter().rect_filled(r, CornerRadius::ZERO, p.panel);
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
            if app.open_tabs.is_empty() || app.active_table.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(96.0);
                    fx::animated_empty_hero(
                        ui,
                        "Tidak ada tabel terbuka",
                        "Pilih tabel dari sidebar kiri atau buka SQL Editor untuk menjalankan query.",
                        "TBL",
                    );
                    ui.add_space(18.0);
                    if secondary_button(ui, &format!("Buka SQL editor  {}", shortcut_label("E")))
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
                                ui.with_layout(align, |ui| {
                                    ui.add_space(size::PAD_X);
                                    let resp = ui.add(
                                        egui::Label::new(
                                            RichText::new(format!("{}{}", col.name, arrow))
                                                .font(font_mono_medium(font::MONO))
                                                .color(p.text),
                                        )
                                        .sense(Sense::click()),
                                    );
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
                                            let resp = if val == "NULL" {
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
