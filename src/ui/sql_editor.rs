use egui::{
    Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, TextEdit,
    TextFormat, Vec2, text::LayoutJob,
};
use egui_extras::{Column, TableBuilder};

use crate::app::{DbClientApp, Screen};
use crate::theme::{
    PALETTE, animate_tab_underline, font_mono, font_mono_medium, font_sans_medium,
    font_sans_semibold, link_button, primary_button, shortcut_label, spinner_label,
};

const SQL_KEYWORDS: &[&str] = &[
    "SELECT", "FROM", "WHERE", "JOIN", "INNER", "LEFT", "RIGHT", "ON", "AS", "GROUP", "BY",
    "ORDER", "DESC", "ASC", "LIMIT", "OFFSET", "AND", "OR", "NOT", "IN", "IS", "NULL", "INSERT",
    "INTO", "VALUES", "UPDATE", "SET", "DELETE", "BEGIN", "COMMIT", "ROLLBACK", "SUM", "COUNT",
    "AVG", "MIN", "MAX", "DISTINCT", "HAVING", "CASE", "WHEN", "THEN", "ELSE", "END", "TRUE",
    "FALSE",
];

fn highlight_sql(text: &str) -> LayoutJob {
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
                    color: PALETTE.sql_comment,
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
                    color: PALETTE.sql_string,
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
                    color: PALETTE.sql_number,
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
                        PALETTE.sql_keyword
                    } else {
                        PALETTE.text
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
                color: PALETTE.text,
                ..Default::default()
            },
        );
        i += 1;
    }

    job
}

pub fn show(app: &mut DbClientApp, ui: &mut egui::Ui) {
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

    let conn = app.active_connection().clone();
    let active_title = app.active_sql_tab().title.clone();
    let is_running = app.active_sql_tab().running;

    // Header bar
    egui::Panel::top("sql_header")
        .exact_size(46.0)
        .frame(
            egui::Frame::NONE
                .fill(PALETTE.panel)
                .stroke(Stroke::new(1.0, PALETTE.border))
                .inner_margin(Margin::symmetric(16, 0)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                if link_button(ui, "‹ Data grid").clicked() {
                    app.screen = Screen::DataGrid;
                }
                ui.label(
                    RichText::new(&conn.name)
                        .font(font_sans_semibold(13.5))
                        .color(PALETTE.text),
                );
                ui.label(
                    RichText::new(&active_title)
                        .font(font_sans_medium(12.5))
                        .color(PALETTE.secondary),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_enabled_ui(!is_running, |ui| {
                        let label = if is_running {
                            "Menjalankan...".to_string()
                        } else {
                            format!("Jalankan  {}", shortcut_label("Enter"))
                        };
                        if primary_button(ui, &label).clicked() {
                            app.run_sql_editor(&ctx);
                        }
                    });
                });
            });
        });

    // Right sidebar: Query history
    egui::Panel::right("sql_history")
        .exact_size(264.0)
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(PALETTE.bg)
                .stroke(Stroke::new(1.0, PALETTE.border))
                .inner_margin(Margin::symmetric(14, 14)),
        )
        .show(ui, |ui| {
            ui.label(
                RichText::new("Riwayat")
                    .font(font_sans_semibold(13.0))
                    .color(PALETTE.text),
            );
            ui.add_space(10.0);

            let items = app.sql_history.clone();
            egui::ScrollArea::vertical().show(ui, |ui| {
                for item in items {
                    let resp = egui::Frame::NONE
                        .fill(PALETTE.bg)
                        .stroke(Stroke::new(1.0, PALETTE.border))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&item.sql)
                                        .font(font_mono(11.5))
                                        .color(PALETTE.text),
                                )
                                .sense(Sense::click()),
                            )
                        });
                    if resp
                        .response
                        .interact(Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                        || resp.inner.clicked()
                    {
                        app.active_sql_tab_mut().sql = item.sql;
                    }
                    ui.add_space(8.0);
                }
            });
        });

    // Central panel: multi-tab bar + SQL editor + results
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(PALETTE.bg))
        .show(ui, |ui| {
            // Multi-tab strip
            let tabs_w = ui.available_width();
            let mut active_tab_rect: Option<egui::Rect> = None;
            let mut switch_to = None;
            let mut close_id = None;
            let mut add_new = false;
            let can_close = app.sql_tabs.len() > 1;
            let tabs_snapshot: Vec<(u64, String)> = app
                .sql_tabs
                .iter()
                .map(|t| (t.id, t.title.clone()))
                .collect();
            let active_id = app.active_sql_tab_id;

            egui::Frame::NONE
                .fill(PALETTE.bg)
                .inner_margin(Margin::symmetric(8, 0))
                .show(ui, |ui| {
                    ui.set_min_width(tabs_w - 16.0);
                    let row_resp = ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (id, title) in tabs_snapshot {
                            let is_active = id == active_id;
                            let tab_w = if can_close { 108.0 } else { 92.0 };
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(tab_w, 34.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let fg = if is_active {
                                PALETTE.text
                            } else {
                                PALETTE.secondary
                            };
                            let text_x = if can_close {
                                rect.left() + 14.0
                            } else {
                                rect.center().x
                            };
                            let text_align = if can_close {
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
                                        PALETTE.text
                                    } else {
                                        PALETTE.muted
                                    },
                                );
                                if close_resp.clicked() {
                                    close_id = Some(id);
                                }
                            }

                            if is_active {
                                active_tab_rect = Some(rect);
                            }

                            if resp.clicked() && close_id != Some(id) {
                                switch_to = Some(id);
                            }
                        }

                        let (plus_rect, plus_resp) =
                            ui.allocate_exact_size(Vec2::new(34.0, 34.0), Sense::click());
                        ui.painter().text(
                            plus_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "+",
                            font_sans_semibold(16.0),
                            if plus_resp.hovered() {
                                PALETTE.accent
                            } else {
                                PALETTE.secondary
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
                        Stroke::new(1.0, PALETTE.border),
                    );
                    if let Some(rect) = active_tab_rect {
                        animate_tab_underline(ui, "sql_tab_underline", rect.left(), rect.width(), y);
                    }
                });

            if let Some(id) = switch_to {
                app.active_sql_tab_id = id;
            }
            if let Some(id) = close_id {
                app.close_sql_tab(id);
            }
            if add_new {
                app.new_sql_tab();
            }

            // Editor box
            let editor_h = 200.0;
            egui::Frame::NONE
                .fill(PALETTE.bg)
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
            egui::Frame::NONE
                .fill(PALETTE.panel)
                .stroke(Stroke::new(1.0, PALETTE.border))
                .inner_margin(Margin::symmetric(16, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if running {
                            spinner_label(ui, "Menjalankan query...", PALETTE.secondary);
                        } else {
                            let status = if error_msg.is_some() {
                                "Query gagal".to_string()
                            } else if is_live {
                                format!("Hasil: {row_count} baris")
                            } else {
                                format!("Hasil: {row_count} baris (data contoh)")
                            };
                            ui.label(
                                RichText::new(status)
                                    .font(font_sans_medium(12.0))
                                    .color(PALETTE.secondary),
                            );
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{exec_ms} ms"))
                                    .font(font_mono(11.5))
                                    .color(PALETTE.secondary),
                            );
                        });
                    });
                });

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
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.label(
                        RichText::new(if running {
                            "Memuat hasil..."
                        } else {
                            "Belum ada hasil. Tekan Jalankan untuk mengeksekusi query."
                        })
                        .font(font_sans_medium(12.5))
                        .color(PALETTE.muted),
                    );
                });
                return;
            }

            let avail_w = (ui.available_width() - 16.0).max(200.0);
            let col_w = (avail_w / cols.len().max(1) as f32).max(120.0);

            TableBuilder::new(ui)
                .striped(false)
                .resizable(true)
                .columns(Column::initial(col_w).at_least(100.0), cols.len())
                .header(34.0, |mut header| {
                    for col in &cols {
                        header.col(|ui| {
                            let align = if col.is_numeric {
                                Layout::right_to_left(Align::Center)
                            } else {
                                Layout::left_to_right(Align::Center)
                            };
                            ui.with_layout(align, |ui| {
                                ui.add_space(16.0);
                                ui.label(
                                    RichText::new(&col.name)
                                        .font(font_mono_medium(12.0))
                                        .color(PALETTE.text),
                                );
                            });
                            let r = ui.max_rect();
                            ui.painter().hline(
                                (r.left() - 4.0)..=(r.right() + 16.0),
                                r.bottom(),
                                Stroke::new(1.0, PALETTE.border),
                            );
                        });
                    }
                })
                .body(|body| {
                    body.rows(36.0, rows.len(), |mut row| {
                        let vals = &rows[row.index()];
                        for (idx, col) in cols.iter().enumerate() {
                            let val = vals.get(idx).map(String::as_str).unwrap_or("");
                            row.col(|ui| {
                                let align = if col.is_numeric {
                                    Layout::right_to_left(Align::Center)
                                } else {
                                    Layout::left_to_right(Align::Center)
                                };
                                ui.with_layout(align, |ui| {
                                    ui.add_space(16.0);
                                    let text = if val == "NULL" {
                                        RichText::new("NULL")
                                            .font(font_mono(12.0))
                                            .italics()
                                            .color(PALETTE.muted)
                                    } else {
                                        RichText::new(val)
                                            .font(font_mono(12.5))
                                            .color(Color32::from_rgb(0x1e, 0x26, 0x33))
                                    };
                                    ui.label(text);
                                });
                                let r = ui.max_rect();
                                ui.painter().hline(
                                    (r.left() - 4.0)..=(r.right() + 16.0),
                                    r.bottom(),
                                    Stroke::new(1.0, PALETTE.border_subtle),
                                );
                            });
                        }
                    });
                });
        });
}
