use egui::{
    Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, TextEdit,
    TextFormat, Vec2, text::LayoutJob,
};
use egui_extras::{Column, TableBuilder};

use crate::app::{DbClientApp, Screen};
use crate::theme::{
    bar_h, border_width, control_h, density_toggle_button, font, font_mono, font_mono_medium,
    font_sans_medium, font_sans_semibold, is_neo, link_button, palette, primary_button_busy,
    row_h, secondary_button, secondary_button_sized, shortcut_label, size, stroke,
    theme_toggle_button,
};
use crate::ui::fx;

const SQL_KEYWORDS: &[&str] = &[
    "SELECT", "FROM", "WHERE", "JOIN", "INNER", "LEFT", "RIGHT", "ON", "AS", "GROUP", "BY",
    "ORDER", "DESC", "ASC", "LIMIT", "OFFSET", "AND", "OR", "NOT", "IN", "IS", "NULL", "INSERT",
    "INTO", "VALUES", "UPDATE", "SET", "DELETE", "BEGIN", "COMMIT", "ROLLBACK", "SUM", "COUNT",
    "AVG", "MIN", "MAX", "DISTINCT", "HAVING", "CASE", "WHEN", "THEN", "ELSE", "END", "TRUE",
    "FALSE",
];

fn highlight_sql(text: &str) -> LayoutJob {
    let p = palette();
    let mut job = LayoutJob::default();
    let font = font_mono(13.0);
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];

        if ch == '-' && i + 1 < chars.len() && chars[i + 1] == '-' {
            let start = i;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            job.append(
                &s,
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color: p.sql_comment,
                    ..Default::default()
                },
            );
            continue;
        }

        if ch == '\'' {
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\'' {
                    i += 1;
                    if i < chars.len() && chars[i] == '\'' {
                        i += 1;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            job.append(
                &s,
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color: p.sql_string,
                    ..Default::default()
                },
            );
            continue;
        }

        if ch.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            job.append(
                &s,
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color: p.sql_number,
                    ..Default::default()
                },
            );
            continue;
        }

        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let upper = word.to_ascii_uppercase();
            let is_kw = SQL_KEYWORDS.contains(&upper.as_str());
            job.append(
                &word,
                0.0,
                TextFormat {
                    font_id: if is_kw {
                        font_mono_medium(13.0)
                    } else {
                        font.clone()
                    },
                    color: if is_kw {
                        p.sql_keyword
                    } else {
                        p.text
                    },
                    ..Default::default()
                },
            );
            continue;
        }

        job.append(
            &ch.to_string(),
            0.0,
            TextFormat {
                font_id: font.clone(),
                color: p.text,
                ..Default::default()
            },
        );
        i += 1;
    }

    job
}

pub fn show(app: &mut DbClientApp, ui: &mut egui::Ui) {
    let p = palette();
    let _neo = is_neo();
    let bw = border_width();
    let ctx = ui.ctx().clone();
    let run_shortcut = ctx.input_mut(|i| {
        i.consume_shortcut(&egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND,
            egui::Key::Enter,
        ))
    });
    if run_shortcut {
        app.run_sql_editor(&ctx);
    }

    let conn_opt = app.active_connection().cloned();
    let env = conn_opt
        .as_ref()
        .map(|c| c.environment)
        .unwrap_or(crate::driver::Environment::Local);
    let active_title = app.active_sql_tab().title.clone();
    let is_running = app.active_sql_tab().running;

    // Header bar
    egui::Panel::top("sql_header")
        .exact_size(bar_h())
        .frame(
            egui::Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(bw, p.border))
                .inner_margin(Margin::symmetric(12, 0)),
        )
        .show(ui, |ui| {
            fx::env_accent_strip(ui, env, is_running);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if link_button(ui, "‹ Data grid").clicked() {
                    app.set_screen(Screen::DataGrid);
                }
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
                }
                ui.label(
                    RichText::new(&active_title)
                        .font(font_sans_medium(font::SMALL))
                        .color(p.secondary),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let label = if is_running {
                        "Menjalankan...".to_string()
                    } else {
                        format!("Jalankan {}", shortcut_label("Enter"))
                    };
                    if primary_button_busy(ui, &label, is_running).clicked() && !is_running {
                        app.run_sql_editor(&ctx);
                    }
                    if secondary_button(ui, "Format").clicked() {
                        let formatted = fx::format_sql(&app.active_sql_tab().sql);
                        app.active_sql_tab_mut().sql = formatted;
                        app.show_toast("SQL diformat", false);
                    }
                    if secondary_button(ui, "Duplikat Tab").clicked() {
                        app.duplicate_active_sql_tab();
                    }
                    if secondary_button(ui, "Kosongkan").clicked() {
                        app.active_sql_tab_mut().sql.clear();
                    }
                    density_toggle_button(ui);
                    theme_toggle_button(ui);
                    if link_button(ui, "Putus").clicked() {
                        app.request_disconnect();
                    }
                    if link_button(ui, &format!("Koneksi {}", shortcut_label("N"))).clicked() {
                        app.set_screen(Screen::Connections);
                    }
                    if secondary_button_sized(ui, &shortcut_label("K"), 64.0, control_h())
                        .on_hover_text("Buka Command Palette")
                        .clicked()
                    {
                        app.toggle_palette();
                    }
                });
            });
        });

    // Right sidebar: Query history
    egui::Panel::right("sql_history")
        .exact_size(264.0)
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(p.bg)
                .stroke(Stroke::new(bw, p.border))
                .inner_margin(Margin::symmetric(12, 10)),
        )
        .show(ui, |ui| {
            // Bookmark / Saved Queries section
            ui.label(
                RichText::new("Tersimpan")
                    .font(font_sans_semibold(font::BODY))
                    .color(p.text),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut app.save_query_name)
                        .hint_text("Nama bookmark...")
                        .font(font_mono(font::SMALL))
                        .desired_width(160.0)
                        .min_size(Vec2::new(160.0, control_h()))
                        .align(egui::Align2::LEFT_CENTER)
                        .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                );
                if secondary_button(ui, "Simpan").clicked() {
                    app.save_current_query();
                }
            });
            if !app.saved_queries.is_empty() {
                ui.add_space(6.0);
                let saved_clone = app.saved_queries.clone();
                let mut remove_saved = None;
                for (name, sql) in saved_clone {
                    ui.horizontal(|ui| {
                        if link_button(ui, &name).clicked() {
                            app.active_sql_tab_mut().sql = sql;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if link_button(ui, "×").clicked() {
                                remove_saved = Some(name.clone());
                            }
                        });
                    });
                }
                if let Some(n) = remove_saved {
                    app.remove_saved_query(&n);
                }
            }
            ui.add_space(12.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Riwayat")
                        .font(font_sans_semibold(13.0))
                        .color(p.text),
                );
                if !app.sql_history.is_empty() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if link_button(ui, "Bersihkan").clicked() {
                            app.clear_sql_history();
                        }
                    });
                }
            });
            ui.add_space(6.0);
            ui.add(
                TextEdit::singleline(&mut app.sql_history_search)
                    .hint_text("Cari riwayat...")
                    .font(font_mono(11.5))
                    .desired_width(f32::INFINITY)
                    .margin(Margin::symmetric(8, 5)),
            );
            ui.add_space(10.0);

            let hq = app.sql_history_search.trim().to_lowercase();
            let items: Vec<_> = app
                .sql_history
                .iter()
                .filter(|it| hq.is_empty() || it.sql.to_lowercase().contains(&hq))
                .cloned()
                .collect();
            if items.is_empty() {
                ui.label(
                    RichText::new(if hq.is_empty() {
                        "Belum ada riwayat query."
                    } else {
                        "Tidak ada riwayat cocok."
                    })
                    .font(font_sans_medium(12.0))
                    .color(p.muted),
                );
            } else {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (idx, item) in items.into_iter().enumerate() {
                        let card_id = egui::Id::unique(("sql_hist_card", idx));
                        let hover_t = fx::anim_bool(
                            ui.ctx(),
                            card_id.with("hover"),
                            ui.ctx()
                                .memory(|m| m.data.get_temp::<bool>(card_id).unwrap_or(false)),
                            0.14,
                        );
                        let border_c =
                            fx::lerp_color(p.border, p.accent, hover_t * 0.75);
                        let bg_c = fx::lerp_color(
                            p.bg,
                            Color32::from_rgb(0xf4, 0xf7, 0xff),
                            hover_t,
                        );
                        let resp = egui::Frame::NONE
                            .fill(bg_c)
                            .stroke(Stroke::new(1.0, border_c))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let lbl = ui.add(
                                    egui::Label::new(
                                        RichText::new(&item.sql)
                                            .font(font_mono(11.5))
                                            .color(p.text),
                                    )
                                    .sense(Sense::click()),
                                );
                                if hover_t > 0.08 {
                                    ui.add_space(4.0);
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new("Gunakan ›")
                                                .font(font_sans_medium(10.5))
                                                .color(Color32::from_rgba_unmultiplied(
                                                    0x1f,
                                                    0x5f,
                                                    0xd1,
                                                    (255.0 * hover_t) as u8,
                                                )),
                                        );
                                    });
                                }
                                lbl
                            });
                        let card_resp = resp
                            .response
                            .interact(Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let is_hovered = card_resp.hovered() || resp.inner.hovered();
                        ui.ctx()
                            .memory_mut(|m| m.data.insert_temp(card_id, is_hovered));
                        if card_resp.clicked() || resp.inner.clicked() {
                            app.active_sql_tab_mut().sql = item.sql;
                        }
                        ui.add_space(8.0);
                    }
                });
            }
        });

    // Central panel: multi-tab bar + SQL editor + results
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(p.bg))
        .show(ui, |ui| {
            // Multi-tab strip
            let tabs_w = ui.available_width();
            let mut switch_to = None;
            let mut close_id = None;
            let mut close_others_id = None;
            let mut close_right_id = None;
            let mut close_left_id = None;
            let mut add_new = false;
            let can_close = app.sql_tabs.len() > 1;
            let tabs_snapshot: Vec<(u64, String, bool)> = app
                .sql_tabs
                .iter()
                .map(|t| (t.id, t.title.clone(), t.running))
                .collect();
            let active_id = app.active_sql_tab_id;
            let mut active_tab_span: Option<(f32, f32)> = None;

            egui::Frame::NONE
                .fill(p.bg)
                .inner_margin(Margin::symmetric(8, 0))
                .show(ui, |ui| {
                    ui.set_min_width(tabs_w - 16.0);
                    let row_resp = ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let total_sql_tabs = tabs_snapshot.len();
                        for (tab_idx, (id, title, tab_running)) in
                            tabs_snapshot.iter().cloned().enumerate()
                        {
                            let is_active = id == active_id;
                            let tab_w = if can_close { 116.0 } else { 96.0 };
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(tab_w, bar_h()),
                                Sense::click(),
                            );
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let hover_t = fx::anim_bool(
                                ui.ctx(),
                                resp.id.with("sql_tab_hover"),
                                resp.hovered() && !is_active,
                                0.14,
                            );
                            if hover_t > 0.01 {
                                ui.painter().rect_filled(
                                    rect.shrink2(Vec2::new(3.0, 5.0)),
                                    CornerRadius::same(5),
                                    Color32::from_rgba_unmultiplied(
                                        0xec,
                                        0xf0,
                                        0xf6,
                                        (215.0 * hover_t) as u8,
                                    ),
                                );
                            }
                            let fg = if is_active {
                                p.text
                            } else {
                                fx::lerp_color(p.secondary, p.text, hover_t * 0.7)
                            };
                            if tab_running {
                                fx::spinner_arc(
                                    ui,
                                    egui::pos2(rect.left() + 12.0, rect.center().y),
                                    4.5,
                                    1.4,
                                    p.accent,
                                );
                            }
                            let text_x = if tab_running {
                                rect.left() + 22.0
                            } else if can_close {
                                rect.left() + 14.0
                            } else {
                                rect.center().x
                            };
                            let text_align = if can_close || tab_running {
                                egui::Align2::LEFT_CENTER
                            } else {
                                egui::Align2::CENTER_CENTER
                            };
                            ui.painter().text(
                                egui::pos2(text_x, rect.center().y),
                                text_align,
                                &title,
                                if is_active {
                                    font_sans_semibold(12.0)
                                } else {
                                    font_sans_medium(12.0)
                                },
                                fg,
                            );

                            if can_close {
                                let close_rect = egui::Rect::from_center_size(
                                    egui::pos2(rect.right() - 16.0, rect.center().y),
                                    Vec2::splat(16.0),
                                );
                                let close_resp = ui.interact(
                                    close_rect,
                                    egui::Id::unique(("close_sql_tab", id)),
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
                                if close_resp.clicked() {
                                    close_id = Some(id);
                                }
                            }

                            if is_active {
                                active_tab_span = Some((rect.left(), rect.right()));
                            }

                            resp.context_menu(|ui| {
                                if ui
                                    .add_enabled(can_close, egui::Button::new("Close Tab"))
                                    .clicked()
                                {
                                    close_id = Some(id);
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(
                                        total_sql_tabs > 1,
                                        egui::Button::new("Close Others"),
                                    )
                                    .clicked()
                                {
                                    close_others_id = Some(id);
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(
                                        tab_idx + 1 < total_sql_tabs,
                                        egui::Button::new("Close to the Right"),
                                    )
                                    .clicked()
                                {
                                    close_right_id = Some(id);
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(
                                        tab_idx > 0,
                                        egui::Button::new("Close to the Left"),
                                    )
                                    .clicked()
                                {
                                    close_left_id = Some(id);
                                    ui.close();
                                }
                            });
                            if resp.clicked() && close_id != Some(id) {
                                switch_to = Some(id);
                            }
                        }

                        let (plus_rect, plus_resp) = ui.allocate_exact_size(
                            Vec2::new(bar_h(), bar_h()),
                            Sense::click(),
                        );
                        ui.painter().text(
                            plus_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "+",
                            font_sans_semibold(16.0),
                            if plus_resp.hovered() {
                                p.accent
                            } else {
                                p.secondary
                            },
                        );
                        if plus_resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            add_new = true;
                        }
                    });
                    let y = row_resp.response.rect.bottom();
                    ui.painter().hline(
                        0.0..=(row_resp.response.rect.left() + tabs_w),
                        y,
                        Stroke::new(1.0, p.border),
                    );
                    if let Some((tl, tr)) = active_tab_span {
                        fx::sliding_tab_underline(
                            ui,
                            egui::Id::unique("sql_tab_underline"),
                            tl,
                            tr,
                            y,
                            fx::env_accent_color(env),
                        );
                    }
                });

            if let Some(id) = switch_to {
                app.active_sql_tab_id = id;
            }
            if let Some(id) = close_others_id {
                app.close_other_sql_tabs(id);
            } else if let Some(id) = close_right_id {
                app.close_right_sql_tabs(id);
            } else if let Some(id) = close_left_id {
                app.close_left_sql_tabs(id);
            } else if let Some(id) = close_id {
                app.close_sql_tab(id);
            }
            if add_new {
                app.new_sql_tab();
            }

            // Quick SQL snippet pills bar
            egui::Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(1.0, p.border_subtle))
                .inner_margin(Margin::symmetric(16, 6))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(
                            RichText::new("Snippet:")
                                .font(font_sans_semibold(11.0))
                                .color(p.secondary),
                        );
                        let is_mysql = conn_opt
                            .as_ref()
                            .is_some_and(|c| c.kind == crate::driver::DbKind::Mysql);
                        let tbl = if app.active_table.is_empty() {
                            "users"
                        } else {
                            &app.active_table
                        };
                        let snippets = [
                            ("SELECT *", format!("SELECT * FROM {tbl} LIMIT 50;")),
                            ("COUNT", format!("SELECT COUNT(*) AS total FROM {tbl};")),
                            (
                                "TABLES",
                                if is_mysql {
                                    "SHOW TABLES;".to_string()
                                } else {
                                    "SELECT schemaname, tablename FROM pg_tables WHERE schemaname = 'public';".to_string()
                                },
                            ),
                            (
                                "VERSION",
                                if is_mysql {
                                    "SELECT VERSION();".to_string()
                                } else {
                                    "SELECT version();".to_string()
                                },
                            ),
                        ];
                        for (lbl, sql) in snippets {
                            if link_button(ui, lbl).clicked() {
                                app.active_sql_tab_mut().sql = sql;
                                app.show_toast(format!("Snippet {lbl} dimasukkan"), false);
                            }
                        }
                    });
                });

            // Editor box
            let editor_h = 200.0;
            egui::Frame::NONE
                .fill(p.bg)
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(editor_h - 24.0)
                        .show(ui, |ui| {
                            let mut layouter =
                                |ui: &egui::Ui, string: &dyn egui::TextBuffer, wrap_width: f32| {
                                    let mut job = highlight_sql(string.as_str());
                                    job.wrap.max_width = wrap_width;
                                    ui.fonts_mut(|f| f.layout_job(job))
                                };
                            let tab = app.active_sql_tab_mut();
                            ui.add(
                                TextEdit::multiline(&mut tab.sql)
                                    .frame(egui::Frame::NONE)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(8)
                                    .font(font_mono(13.0))
                                    .hint_text("Tulis query SQL di sini...")
                                    .layouter(&mut layouter),
                            );
                        });
                });

            let (row_count, exec_ms, running, error_msg, is_live, cols, rows) = {
                let tab = app.active_sql_tab();
                (
                    tab.rows.len(),
                    tab.exec_ms,
                    tab.running,
                    tab.error.clone(),
                    tab.is_live,
                    tab.columns.clone(),
                    tab.rows.clone(),
                )
            };

            // Results status strip
            let flash_t = app
                .sql_finish_flash
                .get(&active_id)
                .map(|at| {
                    let e = at.elapsed().as_secs_f32();
                    if e < 1.1 {
                        ui.ctx().request_repaint();
                        1.0 - (e / 1.1)
                    } else {
                        0.0
                    }
                })
                .unwrap_or(0.0);

            egui::Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(bw, p.border))
                .inner_margin(Margin::symmetric(16, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if running {
                            fx::inline_spinner(ui, 14.0, p.accent);
                        }
                        let status = if running {
                            "Menjalankan query...".to_string()
                        } else if error_msg.is_some() {
                            "Query gagal".to_string()
                        } else if is_live {
                            format!("Hasil: {row_count} baris")
                        } else {
                            "Siap menjalankan query".to_string()
                        };
                        ui.label(
                            RichText::new(status)
                                .font(font_sans_medium(12.0))
                                .color(p.secondary),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let badge_bg = if exec_ms == 0 {
                                Color32::from_rgb(0xed, 0xf0, 0xf5)
                            } else if exec_ms < 100 {
                                fx::lerp_color(
                                    Color32::from_rgb(0xe3, 0xf5, 0xe8),
                                    Color32::from_rgb(0xa7, 0xf3, 0xd0),
                                    flash_t,
                                )
                            } else if exec_ms < 500 {
                                fx::lerp_color(
                                    Color32::from_rgb(0xfe, 0xf3, 0xd6),
                                    Color32::from_rgb(0xfd, 0xe6, 0x8a),
                                    flash_t,
                                )
                            } else {
                                Color32::from_rgb(0xed, 0xf0, 0xf5)
                            };
                            let badge_fg = if exec_ms == 0 {
                                p.muted
                            } else if exec_ms < 100 {
                                p.badge_local_fg
                            } else if exec_ms < 500 {
                                p.badge_prod_fg
                            } else {
                                p.secondary
                            };
                            egui::Frame::NONE
                                .fill(badge_bg)
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(8, 2))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(format!("{exec_ms} ms"))
                                            .font(font_mono_medium(11.0))
                                            .color(badge_fg),
                                    );
                                });
                            if !rows.is_empty() {
                                if link_button(ui, "SQL").clicked() {
                                    let tbl = if app.active_table.is_empty() {
                                        "query_result"
                                    } else {
                                        &app.active_table
                                    };
                                    ctx.copy_text(fx::format_sql_inserts(tbl, &cols, &rows));
                                    app.show_toast(
                                        format!("{} INSERT SQL disalin", rows.len()),
                                        false,
                                    );
                                }
                                if link_button(ui, "JSON").clicked() {
                                    ctx.copy_text(fx::format_json(&cols, &rows));
                                    app.show_toast(
                                        format!("{} baris disalin sebagai JSON", rows.len()),
                                        false,
                                    );
                                }
                                if link_button(ui, "CSV").clicked() {
                                    ctx.copy_text(fx::format_csv(&cols, &rows));
                                    app.show_toast(
                                        format!("{} baris disalin sebagai CSV", rows.len()),
                                        false,
                                    );
                                }
                            }
                        });
                    });
                });

            if running {
                let (bar_rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 2.0), Sense::hover());
                fx::indeterminate_bar(ui, bar_rect, fx::env_accent_color(env));
            }

            if let Some(err) = error_msg {
                egui::Frame::NONE
                    .fill(Color32::from_rgb(0xfe, 0xec, 0xec))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(0xf5, 0xc2, 0xc2)))
                    .inner_margin(Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(err)
                                .font(font_mono(12.0))
                                .color(Color32::from_rgb(0x9b, 0x1c, 0x1c)),
                        );
                    });
                return;
            }

            if cols.is_empty() {
                if running {
                    fx::shimmer_skeleton_table(ui, 4, 6);
                } else {
                    ui.vertical_centered(|ui| {
                        ui.add_space(48.0);
                        fx::animated_empty_hero(
                            ui,
                            "Belum ada hasil query",
                            "Tulis SQL lalu tekan Jalankan untuk melihat hasilnya.",
                            "SQL",
                        );
                    });
                }
                return;
            }

            let avail_w = (ui.available_width() - 16.0).max(200.0);
            let col_w = (avail_w / cols.len().max(1) as f32).max(120.0);

            TableBuilder::new(ui)
                .striped(false)
                .resizable(true)
                .columns(Column::initial(col_w).at_least(100.0).clip(true), cols.len())
                .header(row_h(), |mut header| {
                    for col in &cols {
                        header.col(|ui| {
                            let r = ui.max_rect();
                            ui.painter().rect_filled(r, CornerRadius::ZERO, p.panel);
                            let align = if col.is_numeric {
                                Layout::right_to_left(Align::Center)
                            } else {
                                Layout::left_to_right(Align::Center)
                            };
                            ui.with_layout(align, |ui| {
                                ui.add_space(size::PAD_X);
                                ui.label(
                                    RichText::new(&col.name)
                                        .font(font_mono_medium(font::MONO))
                                        .color(p.text),
                                );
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
                    let mut copied_toast: Option<String> = None;
                    body.rows(row_h(), rows.len(), |mut row| {
                        let row_idx = row.index();
                        let vals = &rows[row_idx];
                        for (idx, col) in cols.iter().enumerate() {
                            let val = vals.get(idx).map(String::as_str).unwrap_or("");
                            row.col(|ui| {
                                let r = ui.max_rect();
                                let hovered = ui.rect_contains_pointer(r);
                                let hover_t = fx::anim_bool(
                                    ui.ctx(),
                                    egui::Id::unique(("sql_cell_hover", row_idx, idx)),
                                    hovered,
                                    0.1,
                                );
                                if hover_t > 0.01 {
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::ZERO,
                                        Color32::from_rgba_unmultiplied(
                                            0xec,
                                            0xf0,
                                            0xf6,
                                            (180.0 * hover_t) as u8,
                                        ),
                                    );
                                } else if row_idx % 2 == 1 {
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::ZERO,
                                        Color32::from_rgba_unmultiplied(0x14, 0x19, 0x23, 8),
                                    );
                                }
                                let align = if col.is_numeric {
                                    Layout::right_to_left(Align::Center)
                                } else {
                                    Layout::left_to_right(Align::Center)
                                };
                                ui.with_layout(align, |ui| {
                                    ui.add_space(size::PAD_X);
                                    let resp = if val == "NULL" {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new("NULL")
                                                    .font(font_mono(font::SMALL))
                                                    .italics()
                                                    .color(p.muted),
                                            )
                                            .sense(Sense::click()),
                                        )
                                    } else if let Some((bg, fg)) = fx::status_pill_colors(val) {
                                        let pill_id =
                                            egui::Id::unique(("sql_pill", row_idx, idx));
                                        let before = ui.cursor().left_top();
                                        fx::draw_value_pill(ui, val, bg, fg);
                                        let after_rect = egui::Rect::from_min_max(
                                            before,
                                            ui.min_rect().right_bottom(),
                                        );
                                        ui.interact(after_rect, pill_id, Sense::click())
                                    } else {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(val)
                                                    .font(font_mono(font::MONO))
                                                    .color(Color32::from_rgb(0x1e, 0x26, 0x33)),
                                            )
                                            .sense(Sense::click()),
                                        )
                                    };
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
                                });
                                ui.painter().hline(
                                    r.x_range(),
                                    r.bottom(),
                                    Stroke::new(stroke::THIN, p.border_subtle),
                                );
                                ui.painter().vline(
                                    r.right(),
                                    r.y_range(),
                                    Stroke::new(stroke::THIN, p.border_subtle),
                                );
                            });
                        }
                    });
                    if let Some(msg) = copied_toast {
                        app.show_toast(msg, false);
                    }
                });
        });
}
