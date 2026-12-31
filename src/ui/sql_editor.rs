use egui::{
    Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, TextEdit,
    TextFormat, Vec2, text::LayoutJob,
};
use egui_extras::{Column, TableBuilder};

use crate::app::{DbClientApp, Screen};
use crate::i18n;
use crate::theme::{
    bar_h, border_width, control_h, font, font_mono, font_mono_medium, font_sans_medium,
    font_sans_semibold, is_neo, link_button, palette, primary_button_busy, row_h,
    secondary_button, secondary_button_sized, shortcut_label, size, stroke,
};
use crate::ui::fx;

const SQL_KEYWORDS: &[&str] = &[
    "SELECT", "FROM", "WHERE", "JOIN", "INNER", "LEFT", "RIGHT", "ON", "AS", "GROUP", "BY",
    "ORDER", "DESC", "ASC", "LIMIT", "OFFSET", "AND", "OR", "NOT", "IN", "IS", "NULL", "INSERT",
    "INTO", "VALUES", "UPDATE", "SET", "DELETE", "START", "TRANSACTION", "BEGIN", "COMMIT",
    "ROLLBACK", "SUM", "COUNT", "AVG", "MIN", "MAX", "DISTINCT", "HAVING", "CASE", "WHEN",
    "THEN", "ELSE", "END", "TRUE", "FALSE",
];

pub fn highlight_sql(text: &str) -> LayoutJob {
    highlight_sql_with_active(text, None)
}

pub fn highlight_sql_with_active(text: &str, active_byte_range: Option<(usize, usize)>) -> LayoutJob {
    let p = palette();
    let mut job = LayoutJob::default();
    let font = font_mono(13.0);
    let active_bg = Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 18);

    let bg_for = |byte_pos: usize| -> Color32 {
        if let Some((start, end)) = active_byte_range
            && byte_pos >= start
            && byte_pos < end
        {
            active_bg
        } else {
            Color32::TRANSPARENT
        }
    };

    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;

    while i < chars.len() {
        let (byte_start, ch) = chars[i];
        let bg = bg_for(byte_start);

        if ch == '-' && i + 1 < chars.len() && chars[i + 1].1 == '-' {
            let start = i;
            while i < chars.len() && chars[i].1 != '\n' {
                i += 1;
            }
            let end_byte = chars.get(i).map(|(b, _)| *b).unwrap_or(text.len());
            job.append(
                &text[chars[start].0..end_byte],
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color: p.sql_comment,
                    background: bg,
                    ..Default::default()
                },
            );
            continue;
        }

        if ch == '\'' {
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i].1 == '\'' {
                    i += 1;
                    if i < chars.len() && chars[i].1 == '\'' {
                        i += 1;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            let end_byte = chars.get(i).map(|(b, _)| *b).unwrap_or(text.len());
            job.append(
                &text[chars[start].0..end_byte],
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color: p.sql_string,
                    background: bg,
                    ..Default::default()
                },
            );
            continue;
        }

        if ch.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].1.is_ascii_digit() || chars[i].1 == '.') {
                i += 1;
            }
            let end_byte = chars.get(i).map(|(b, _)| *b).unwrap_or(text.len());
            job.append(
                &text[chars[start].0..end_byte],
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color: p.sql_number,
                    background: bg,
                    ..Default::default()
                },
            );
            continue;
        }

        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            while i < chars.len() && (chars[i].1.is_ascii_alphanumeric() || chars[i].1 == '_') {
                i += 1;
            }
            let end_byte = chars.get(i).map(|(b, _)| *b).unwrap_or(text.len());
            let word = &text[chars[start].0..end_byte];
            let upper = word.to_ascii_uppercase();
            let is_kw = SQL_KEYWORDS.contains(&upper.as_str());
            job.append(
                word,
                0.0,
                TextFormat {
                    font_id: if is_kw {
                        font_mono_medium(13.0)
                    } else {
                        font.clone()
                    },
                    color: if is_kw { p.sql_keyword } else { p.text },
                    background: bg,
                    ..Default::default()
                },
            );
            continue;
        }

        let end_byte = chars.get(i + 1).map(|(b, _)| *b).unwrap_or(text.len());
        job.append(
            &text[byte_start..end_byte],
            0.0,
            TextFormat {
                font_id: font.clone(),
                color: p.text,
                background: bg,
                ..Default::default()
            },
        );
        i += 1;
    }

    job
}

/// Returns the selected SQL text if the editor has a non-empty selection,
/// otherwise the single SQL statement at the current cursor position (TablePlus-style).
fn selected_or_statement_sql(
    ctx: &egui::Context,
    editor_id: egui::Id,
    sql: &str,
) -> Option<String> {
    let cursor_range = egui::TextEdit::load_state(ctx, editor_id).and_then(|s| s.cursor.char_range());
    if let Some(range) = cursor_range {
        let a = range.primary.index.0;
        let b = range.secondary.index.0;
        if a != b {
            let (start_c, end_c) = if a < b { (a, b) } else { (b, a) };
            let start_b = crate::autocomplete::char_to_byte_idx(sql, start_c);
            let end_b = crate::autocomplete::char_to_byte_idx(sql, end_c);
            let sel = sql[start_b..end_b].trim();
            if !sel.is_empty() {
                return Some(sel.to_string());
            }
        }
        if let Some(stmt) = crate::sql_script::statement_at_cursor(sql, a) {
            return Some(stmt.text);
        }
    }
    let fallback = crate::sql_script::statement_at_cursor(sql, sql.chars().count())
        .map(|s| s.text)
        .unwrap_or_else(|| sql.trim().to_string());
    if fallback.is_empty() {
        None
    } else {
        Some(fallback)
    }
}

pub fn show(app: &mut DbClientApp, ui: &mut egui::Ui) {
    let t = i18n::tr();
    let p = palette();
    let _neo = is_neo();
    let bw = border_width();
    let ctx = ui.ctx().clone();
    let active_id_early = app.active_sql_tab_id;
    let editor_id_early = egui::Id::unique(("sql_editor_input", active_id_early));

    let run_all_shortcut = ctx.input_mut(|i| {
        i.consume_shortcut(&egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            egui::Key::Enter,
        ))
    });
    let run_shortcut = !run_all_shortcut
        && ctx.input_mut(|i| {
            i.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::Enter,
            ))
        });

    if run_all_shortcut {
        app.run_sql_editor(&ctx);
    } else if run_shortcut {
        let sql_now = app.active_sql_tab().sql.clone();
        if let Some(target_sql) = selected_or_statement_sql(&ctx, editor_id_early, &sql_now) {
            app.run_sql_text(&ctx, target_sql);
        } else {
            app.show_toast(t.toast_sql_empty, true);
        }
    } else if ctx.input_mut(|i| {
        i.consume_shortcut(&egui::KeyboardShortcut::new(
            egui::Modifiers::ALT,
            egui::Key::ArrowLeft,
        ))
    }) {
        app.navigate_result_history(true);
    } else if ctx.input_mut(|i| {
        i.consume_shortcut(&egui::KeyboardShortcut::new(
            egui::Modifiers::ALT,
            egui::Key::ArrowRight,
        ))
    }) {
        app.navigate_result_history(false);
    }

    let conn_opt = app.active_connection().cloned();
    let env = conn_opt
        .as_ref()
        .map(|c| c.environment)
        .unwrap_or(crate::driver::Environment::Local);
    let active_title = app.active_sql_tab().title.clone();
    let is_running = app.active_sql_tab().running;

    // Antigravity-style unified macOS titlebar
    fx::show_unified_titlebar(app, ui);

    // TablePlus-style open connection tab strip
    fx::show_connection_tabs(app, ui);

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
                if link_button(ui, t.data_grid).clicked() {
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
                    if conn.environment.is_read_only() {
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
                }
                ui.label(
                    RichText::new(&active_title)
                        .font(font_sans_medium(font::SMALL))
                        .color(p.secondary),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if is_running {
                        if secondary_button(ui, "Cancel")
                            .on_hover_text("Cancel running query")
                            .clicked()
                        {
                            app.cancel_sql_tab(app.active_sql_tab().id);
                        }
                    }
                    let label = if is_running {
                        t.running_ellipsis.to_string()
                    } else {
                        i18n::run_shortcut_label(&shortcut_label("Enter"))
                    };
                    if primary_button_busy(ui, &label, is_running)
                        .on_hover_text(t.run_current_hover)
                        .clicked()
                        && !is_running
                    {
                        let sql_now = app.active_sql_tab().sql.clone();
                        if let Some(target_sql) =
                            selected_or_statement_sql(&ctx, editor_id_early, &sql_now)
                        {
                            app.run_sql_text(&ctx, target_sql);
                        } else {
                            app.show_toast(t.toast_sql_empty, true);
                        }
                    }
                    if secondary_button(ui, t.run_all)
                        .on_hover_text(t.run_all_hover)
                        .clicked()
                        && !is_running
                    {
                        app.run_sql_editor(&ctx);
                    }
                    if secondary_button(ui, t.explain)
                        .on_hover_text(t.explain_hover)
                        .clicked()
                        && !is_running
                    {
                        let sql_now = app.active_sql_tab().sql.clone();
                        if let Some(target_sql) =
                            selected_or_statement_sql(&ctx, editor_id_early, &sql_now)
                        {
                            let kw = crate::sql_script::leading_keyword(&target_sql);
                            let explain_sql = if kw == "EXPLAIN" {
                                target_sql
                            } else {
                                format!("EXPLAIN {target_sql}")
                            };
                            app.run_sql_text(&ctx, explain_sql);
                        } else {
                            app.show_toast(t.toast_sql_empty, true);
                        }
                    }
                    if secondary_button(ui, t.format).clicked() {
                        let formatted = fx::format_sql(&app.active_sql_tab().sql);
                        app.active_sql_tab_mut().sql = formatted;
                        app.mark_workspace_dirty();
                        app.show_toast(t.sql_formatted_toast, false);
                    }
                    if secondary_button(ui, t.duplicate_tab).clicked() {
                        app.duplicate_active_sql_tab();
                    }
                    let dock_lbl = if app.sql_results_dock_right {
                        "Results: Right"
                    } else {
                        "Results: Bottom"
                    };
                    if secondary_button(ui, dock_lbl)
                        .on_hover_text("Toggle docking SQL results panel on the right or bottom")
                        .clicked()
                    {
                        app.sql_results_dock_right = !app.sql_results_dock_right;
                    }
                    if secondary_button(ui, t.clear_editor).clicked() {
                        app.active_sql_tab_mut().sql.clear();
                        app.mark_workspace_dirty();
                    }
                    if link_button(ui, t.disconnect).clicked() {
                        app.request_disconnect();
                    }
                });
            });
        });

    // Left sidebar: collapsible Schema Explorer (lazy column loading + quick-insert)
    if app.show_sidebar && app.is_live_connection {
        let db_kind = conn_opt
            .as_ref()
            .map(|c| c.kind)
            .unwrap_or(crate::driver::DbKind::Postgres);
        let mut insert_ident: Option<String> = None;
        let mut replace_sql: Option<String> = None;
        let mut open_in_grid: Option<String> = None;
        let mut load_cols_for: Vec<crate::autocomplete::TableRef> = Vec::new();

        egui::Panel::left("sql_schema_sidebar")
            .exact_size(224.0)
            .resizable(true)
            .frame(
                egui::Frame::NONE
                    .fill(p.sidebar)
                    .stroke(Stroke::new(bw, p.border))
                    .inner_margin(Margin::symmetric(10, 10)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Schema")
                            .font(font_sans_semibold(font::BODY))
                            .color(p.text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{}", app.tables.len()))
                                .font(font_mono(10.5))
                                .color(p.muted),
                        );
                    });
                });
                ui.add_space(6.0);
                ui.add(
                    TextEdit::singleline(&mut app.table_search)
                        .hint_text("Search tables...")
                        .font(font_mono(font::SMALL))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(8.0);

                let q = app.table_search.trim().to_ascii_lowercase();
                let filtered_tables: Vec<crate::driver::TableInfo> = app
                    .tables
                    .iter()
                    .filter(|tbl| {
                        q.is_empty()
                            || tbl.name.to_ascii_lowercase().contains(&q)
                            || tbl.schema.to_ascii_lowercase().contains(&q)
                    })
                    .cloned()
                    .collect();

                egui::ScrollArea::vertical()
                    .id_salt("sql_schema_explorer_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if filtered_tables.is_empty() {
                            ui.label(
                                RichText::new("No matching tables.")
                                    .font(font_sans_medium(font::SMALL))
                                    .color(p.muted),
                            );
                        } else {
                            for tbl in &filtered_tables {
                                let header_id =
                                    egui::Id::unique(("sql_schema_tbl", &tbl.schema, &tbl.name));
                                let label_txt = if tbl.schema.is_empty() || tbl.schema == "main" {
                                    tbl.name.clone()
                                } else {
                                    format!("{}.{}", tbl.schema, tbl.name)
                                };
                                let state = egui::collapsing_header::CollapsingState::load_with_default_open(
                                    ui.ctx(),
                                    header_id,
                                    false,
                                );
                                let is_open = state.is_open();
                                if is_open {
                                    load_cols_for.push(crate::autocomplete::TableRef {
                                        schema: Some(tbl.schema.clone()),
                                        name: tbl.name.clone(),
                                        alias: None,
                                    });
                                }
                                let header_res = state.show_header(ui, |ui| {
                                    let resp = link_button(ui, &label_txt)
                                        .on_hover_text("Click to insert identifier · Right-click for actions");
                                    if resp.clicked() {
                                        insert_ident = Some(crate::driver::quote_ident_for(
                                            db_kind,
                                            &tbl.name,
                                        ));
                                    }
                                    resp.context_menu(|ui| {
                                        if ui.button("Insert Name").clicked() {
                                            insert_ident = Some(crate::driver::quote_ident_for(
                                                db_kind,
                                                &tbl.name,
                                            ));
                                            ui.close();
                                        }
                                        if ui.button("SELECT * LIMIT 50").clicked() {
                                            let q_tbl = crate::driver::quote_ident_for(
                                                db_kind,
                                                &tbl.name,
                                            );
                                            replace_sql =
                                                Some(format!("SELECT * FROM {q_tbl} LIMIT 50;"));
                                            ui.close();
                                        }
                                        if ui.button("Open in Data Grid").clicked() {
                                            open_in_grid = Some(tbl.name.clone());
                                            ui.close();
                                        }
                                    });
                                });
                                header_res.body(|ui| {
                                    if let Some(cols) = app.table_columns_cache.get(&tbl.name) {
                                        for col in cols {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                if link_button(ui, &col.name)
                                                    .on_hover_text(&col.data_type)
                                                    .clicked()
                                                {
                                                    insert_ident = Some(
                                                        crate::driver::quote_ident_for(
                                                            db_kind,
                                                            &col.name,
                                                        ),
                                                    );
                                                }
                                                if col.is_primary_key {
                                                    fx::draw_value_pill(
                                                        ui,
                                                        "PK",
                                                        p.badge_staging_bg,
                                                        p.badge_staging_fg,
                                                    );
                                                }
                                                ui.label(
                                                    RichText::new(&col.data_type)
                                                        .font(font_mono(9.5))
                                                        .color(p.muted),
                                                );
                                            });
                                        }
                                    } else {
                                        ui.label(
                                            RichText::new("Loading columns…")
                                                .font(font_sans_medium(10.5))
                                                .color(p.muted),
                                        );
                                    }
                                });
                            }
                        }
                    });
            });

        if !load_cols_for.is_empty() {
            app.ensure_columns_loaded(&load_cols_for, &ctx);
        }
        if let Some(ident) = insert_ident {
            let tab = app.active_sql_tab_mut();
            if !tab.sql.is_empty() && !tab.sql.ends_with(char::is_whitespace) {
                tab.sql.push(' ');
            }
            tab.sql.push_str(&ident);
            app.mark_workspace_dirty();
        }
        if let Some(sql) = replace_sql {
            app.active_sql_tab_mut().sql = sql;
            app.mark_workspace_dirty();
        }
        if let Some(tbl_name) = open_in_grid {
            app.select_table(&tbl_name);
            app.set_screen(Screen::DataGrid);
        }
    }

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
                RichText::new(t.saved_queries)
                    .font(font_sans_semibold(font::BODY))
                    .color(p.text),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut app.save_query_name)
                        .hint_text(t.bookmark_name_hint)
                        .font(font_mono(font::SMALL))
                        .desired_width(160.0)
                        .min_size(Vec2::new(160.0, control_h()))
                        .align(egui::Align2::LEFT_CENTER)
                        .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                );
                if secondary_button(ui, t.save).clicked() {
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
                            app.mark_workspace_dirty();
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
                    RichText::new(t.history)
                        .font(font_sans_semibold(13.0))
                        .color(p.text),
                );
                if !app.sql_history.is_empty() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if link_button(ui, t.clear).clicked() {
                            app.clear_sql_history();
                        }
                    });
                }
            });
            ui.add_space(6.0);
            ui.add(
                TextEdit::singleline(&mut app.sql_history_search)
                    .hint_text(t.search_history_hint)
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
                        t.no_history_yet
                    } else {
                        t.no_matching_history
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
                                            RichText::new(t.use_query)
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
                            app.mark_workspace_dirty();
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
            let mut start_rename_id = None;
            let mut commit_rename: Option<(u64, String)> = None;
            let mut cancel_rename = false;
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
                            let is_renaming = app
                                .renaming_sql_tab
                                .as_ref()
                                .is_some_and(|(rid, _)| *rid == id);
                            if is_renaming {
                                if let Some((_, buf)) = &mut app.renaming_sql_tab {
                                    let edit_rect = rect.shrink2(Vec2::new(6.0, 6.0));
                                    let te = ui.put(
                                        edit_rect,
                                        TextEdit::singleline(buf)
                                            .font(font_sans_medium(12.0))
                                            .desired_width(edit_rect.width())
                                            .margin(Margin::symmetric(4, 2)),
                                    );
                                    te.request_focus();
                                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                        cancel_rename = true;
                                    } else if ui.input(|i| i.key_pressed(egui::Key::Enter))
                                        || (te.lost_focus() && !te.has_focus())
                                    {
                                        commit_rename = Some((id, buf.clone()));
                                    }
                                }
                            } else {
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
                                let max_label_w = if can_close {
                                    (rect.right() - 28.0 - text_x).max(24.0)
                                } else {
                                    (rect.width() - 16.0).max(24.0)
                                };
                                let font_id = if is_active {
                                    font_sans_semibold(12.0)
                                } else {
                                    font_sans_medium(12.0)
                                };
                                let display_title = crate::theme::truncate_text(
                                    ui.painter(),
                                    &title,
                                    &font_id,
                                    fg,
                                    max_label_w,
                                );
                                ui.painter().text(
                                    egui::pos2(text_x, rect.center().y),
                                    text_align,
                                    &display_title,
                                    font_id,
                                    fg,
                                );
                                if display_title != title {
                                    let _ = resp.clone().on_hover_text(&title);
                                }
                            }

                            if !is_renaming && can_close {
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
                                if ui.button(t.rename_tab).clicked() {
                                    start_rename_id = Some(id);
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(can_close, egui::Button::new(t.close_tab))
                                    .clicked()
                                {
                                    close_id = Some(id);
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(
                                        total_sql_tabs > 1,
                                        egui::Button::new(t.close_others),
                                    )
                                    .clicked()
                                {
                                    close_others_id = Some(id);
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(
                                        tab_idx + 1 < total_sql_tabs,
                                        egui::Button::new(t.close_to_right),
                                    )
                                    .clicked()
                                {
                                    close_right_id = Some(id);
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(
                                        tab_idx > 0,
                                        egui::Button::new(t.close_to_left),
                                    )
                                    .clicked()
                                {
                                    close_left_id = Some(id);
                                    ui.close();
                                }
                            });
                            if resp.double_clicked() {
                                start_rename_id = Some(id);
                            } else if resp.clicked() && close_id != Some(id) && !is_renaming {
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

            if cancel_rename {
                app.renaming_sql_tab = None;
            } else if let Some((id, buf)) = commit_rename {
                app.rename_sql_tab(id, &buf);
            }
            if let Some(id) = start_rename_id {
                app.begin_rename_sql_tab(id);
            }
            if let Some(id) = switch_to {
                app.active_sql_tab_id = id;
                app.mark_workspace_dirty();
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
                            RichText::new(t.snippet_label)
                                .font(font_sans_semibold(11.0))
                                .color(p.secondary),
                        );
                        let db_kind = conn_opt
                            .as_ref()
                            .map(|c| c.kind)
                            .unwrap_or(crate::driver::DbKind::Postgres);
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
                                match db_kind {
                                    crate::driver::DbKind::Mysql => "SHOW TABLES;".to_string(),
                                    crate::driver::DbKind::Sqlite => {
                                        "SELECT name, type FROM sqlite_master WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%' ORDER BY name;".to_string()
                                    }
                                    crate::driver::DbKind::Postgres => {
                                        "SELECT schemaname, tablename FROM pg_tables WHERE schemaname = 'public';".to_string()
                                    }
                                },
                            ),
                            (
                                "VERSION",
                                match db_kind {
                                    crate::driver::DbKind::Mysql => "SELECT VERSION();".to_string(),
                                    crate::driver::DbKind::Sqlite => {
                                        "SELECT sqlite_version();".to_string()
                                    }
                                    crate::driver::DbKind::Postgres => {
                                        "SELECT version();".to_string()
                                    }
                                },
                            ),
                        ];
                        for (lbl, sql) in snippets {
                            if link_button(ui, lbl).clicked() {
                                app.active_sql_tab_mut().sql = sql;
                                app.mark_workspace_dirty();
                                app.show_toast(i18n::snippet_inserted_toast(lbl), false);
                            }
                        }

                        // Pre-run SQL lint diagnostics badge (pure local check, zero DB round trips)
                        let is_prod_lint = conn_opt
                            .as_ref()
                            .is_some_and(|c| c.environment.is_read_only());
                        let diags = crate::sql_lint::lint_sql(&app.active_sql_tab().sql, is_prod_lint);
                        let err_c = diags
                            .iter()
                            .filter(|d| d.severity == crate::sql_lint::LintSeverity::Error)
                            .count();
                        let warn_c = diags
                            .iter()
                            .filter(|d| d.severity == crate::sql_lint::LintSeverity::Warn)
                            .count();
                        let info_c = diags
                            .iter()
                            .filter(|d| d.severity == crate::sql_lint::LintSeverity::Info)
                            .count();
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let find_open_id = egui::Id::unique(("sql_find_open", active_id));
                            let find_open = ui
                                .ctx()
                                .memory(|m| m.data.get_temp::<bool>(find_open_id).unwrap_or(false));
                            let cmd_f = ui.ctx().input_mut(|i| {
                                i.consume_shortcut(&egui::KeyboardShortcut::new(
                                    egui::Modifiers::COMMAND,
                                    egui::Key::F,
                                ))
                            });
                            if cmd_f || link_button(ui, if find_open { "Find ×" } else { "Find" }).clicked() {
                                ui.ctx().memory_mut(|m| m.data.insert_temp(find_open_id, !find_open || cmd_f));
                            }
                            if !diags.is_empty() {
                                let tooltip = diags
                                    .iter()
                                    .take(8)
                                    .map(|d| format!("L{}: {}", d.line, d.message))
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                let (badge_txt, badge_bg, badge_fg) = if err_c > 0 {
                                    (
                                        format!("{err_c} err · {warn_c} warn"),
                                        Color32::from_rgba_unmultiplied(0xdc, 0x26, 0x26, 26),
                                        Color32::from_rgb(0x99, 0x1b, 0x1b),
                                    )
                                } else if warn_c > 0 {
                                    (
                                        format!("{warn_c} warn"),
                                        p.badge_staging_bg,
                                        p.badge_staging_fg,
                                    )
                                } else {
                                    (
                                        format!("{info_c} hint"),
                                        p.panel,
                                        p.muted,
                                    )
                                };
                                let resp = ui
                                    .add(
                                        egui::Label::new(
                                            RichText::new(badge_txt)
                                                .font(font_mono(10.5))
                                                .color(badge_fg),
                                        )
                                        .sense(Sense::hover()),
                                    )
                                    .on_hover_text(tooltip);
                                let bg_r = resp.rect.expand2(Vec2::new(5.0, 2.0));
                                ui.painter().rect_stroke(
                                    bg_r,
                                    CornerRadius::same(4),
                                    Stroke::new(stroke::THIN, badge_bg),
                                    egui::StrokeKind::Inside,
                                );
                            }
                        });
                    });

                    // Inline Cmd+F Find & Replace bar
                    let find_open_id = egui::Id::unique(("sql_find_open", active_id));
                    let find_q_id = egui::Id::unique(("sql_find_q", active_id));
                    let find_r_id = egui::Id::unique(("sql_find_r", active_id));
                    let find_open = ui
                        .ctx()
                        .memory(|m| m.data.get_temp::<bool>(find_open_id).unwrap_or(false));
                    if find_open {
                        let mut fq = ui
                            .ctx()
                            .memory(|m| m.data.get_temp::<String>(find_q_id).unwrap_or_default());
                        let mut fr = ui
                            .ctx()
                            .memory(|m| m.data.get_temp::<String>(find_r_id).unwrap_or_default());
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.add(
                                TextEdit::singleline(&mut fq)
                                    .hint_text("Find...")
                                    .font(font_mono(font::SMALL))
                                    .desired_width(160.0),
                            );
                            ui.add(
                                TextEdit::singleline(&mut fr)
                                    .hint_text("Replace with...")
                                    .font(font_mono(font::SMALL))
                                    .desired_width(160.0),
                            );
                            let matches = if fq.is_empty() {
                                0
                            } else {
                                app.active_sql_tab().sql.matches(fq.as_str()).count()
                            };
                            ui.label(
                                RichText::new(format!("{matches} match(es)"))
                                    .font(font_mono(10.5))
                                    .color(p.muted),
                            );
                            if matches > 0 && secondary_button(ui, "Replace All").clicked() {
                                let new_sql = app.active_sql_tab().sql.replace(fq.as_str(), fr.as_str());
                                app.active_sql_tab_mut().sql = new_sql;
                                app.mark_workspace_dirty();
                                app.show_toast(format!("Replaced {matches} occurrence(s)"), false);
                            }
                            if link_button(ui, "Close").clicked() {
                                ui.ctx().memory_mut(|m| m.data.insert_temp(find_open_id, false));
                            }
                        });
                        ui.ctx().memory_mut(|m| {
                            m.data.insert_temp(find_q_id, fq);
                            m.data.insert_temp(find_r_id, fr);
                        });
                    }
                });

            // Editor box + VSCode/TablePlus-style floating autocomplete dropdown
            let editor_h = 200.0;
            let editor_id = egui::Id::unique(("sql_editor_input", active_id));
            let ac_state_id = egui::Id::unique(("sql_ac_state", active_id));

            #[derive(Clone, Default)]
            struct AcPopupState {
                open: bool,
                selected: usize,
                items: Vec<crate::autocomplete::CompletionItem>,
                last_cursor: usize,
                last_caret_pos: Option<egui::Pos2>,
                dismissed_sql: Option<String>,
            }

            let mut ac_state: AcPopupState = ctx
                .memory(|m| m.data.get_temp::<AcPopupState>(ac_state_id))
                .unwrap_or_default();

            let editor_has_focus_before = ctx.memory(|m| m.has_focus(editor_id));
            let manual_trigger = ctx.input_mut(|i| {
                let ctrl_space = i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::CTRL,
                    egui::Key::Space,
                ));
                let alt_space = i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::ALT,
                    egui::Key::Space,
                ));
                ctrl_space || alt_space
            });
            if manual_trigger {
                ac_state.dismissed_sql = None;
                ac_state.open = true;
            }
            let _ = editor_has_focus_before;

            // Intercept ArrowUp / ArrowDown / Tab / Enter / Escape BEFORE TextEdit consumes them!
            let mut apply_text_now: Option<String> = None;
            if ac_state.open && !ac_state.items.is_empty() {
                let len = ac_state.items.len();
                let pressed_down = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
                let pressed_up = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
                let pressed_esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
                let pressed_tab = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab));
                let pressed_enter = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));

                if pressed_down {
                    ac_state.selected = (ac_state.selected + 1) % len;
                } else if pressed_up {
                    ac_state.selected = (ac_state.selected + len - 1) % len;
                } else if pressed_esc {
                    ac_state.open = false;
                    ac_state.dismissed_sql = Some(app.active_sql_tab().sql.clone());
                } else if pressed_tab || pressed_enter {
                    let idx = ac_state.selected.min(len - 1);
                    apply_text_now = Some(ac_state.items[idx].insert_text.clone());
                }
            }

            // Helper to replace prefix in active SQL tab & move TextEdit caret accurately.
            let apply_ac_replacement = |app: &mut DbClientApp,
                                        ctx: &egui::Context,
                                        ac: &mut AcPopupState,
                                        insert_text: &str| {
                let sql_now = app.active_sql_tab().sql.clone();
                let cursor_now = ac.last_cursor.min(sql_now.chars().count());
                let (updated, new_cursor) =
                    crate::autocomplete::apply_completion(&sql_now, cursor_now, insert_text);
                app.active_sql_tab_mut().sql = updated.clone();
                app.mark_workspace_dirty();
                if let Some(mut state) = egui::TextEdit::load_state(ctx, editor_id) {
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                        egui::text::CCursor::new(new_cursor),
                    )));
                    state.store(ctx, editor_id);
                }
                ac.last_cursor = new_cursor;
                ac.selected = 0;
                ac.open = false;
                ac.items.clear();
                ac.dismissed_sql = Some(updated);
                ctx.memory_mut(|m| m.request_focus(editor_id));
            };

            if let Some(text) = apply_text_now {
                apply_ac_replacement(app, &ctx, &mut ac_state, &text);
            }

            let (active_stmt_range, active_stmt_lines, active_stmt_meta): (
                Option<(usize, usize)>,
                Option<(usize, usize)>,
                Option<(usize, usize, String)>,
            ) = {
                let sql_now = &app.active_sql_tab().sql;
                let stmts = crate::sql_script::split_statements(sql_now);
                let cursor_c = egui::TextEdit::load_state(&ctx, editor_id)
                    .and_then(|s| s.cursor.char_range())
                    .map(|r| r.primary.index.0)
                    .unwrap_or(ac_state.last_cursor);
                if let Some((idx, total, st)) =
                    crate::sql_script::statement_with_index_at_cursor(sql_now, cursor_c)
                {
                    let end_line = sql_now[..st.end_byte.min(sql_now.len())]
                        .bytes()
                        .filter(|&b| b == b'\n')
                        .count()
                        + 1;
                    let range = if stmts.len() >= 2 {
                        Some((st.start_byte, st.end_byte))
                    } else {
                        None
                    };
                    let lines = if stmts.len() >= 2 {
                        Some((st.start_line, end_line))
                    } else {
                        None
                    };
                    let preview = crate::sql_script::statement_preview(&st.text, 52);
                    (range, lines, Some((idx, total, preview)))
                } else {
                    (None, None, None)
                }
            };

            let mut editor_output_opt = None;
            egui::Frame::NONE
                .fill(p.bg)
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height((editor_h - 46.0_f32).max(90.0))
                        .show(ui, |ui| {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;

                                // Line number gutter + active statement indicator bar
                                let sql_for_gutter = &app.active_sql_tab().sql;
                                let total_lines = sql_for_gutter
                                    .bytes()
                                    .filter(|&b| b == b'\n')
                                    .count()
                                    .saturating_add(1)
                                    .max(7);
                                let gutter_digits = total_lines.to_string().len().max(2);
                                let gutter_w = gutter_digits as f32 * 8.0 + 14.0;
                                let line_h = ui.fonts_mut(|f| f.row_height(&font_mono(13.0)));
                                let (gutter_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(gutter_w, total_lines as f32 * line_h),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    gutter_rect,
                                    CornerRadius::ZERO,
                                    p.bg,
                                );
                                for ln in 1..=total_lines {
                                    let y_top = gutter_rect.top() + (ln - 1) as f32 * line_h;
                                    let is_active_ln = active_stmt_lines
                                        .is_some_and(|(s, e)| ln >= s && ln <= e);
                                    if is_active_ln {
                                        let bar_r = egui::Rect::from_min_max(
                                            egui::pos2(gutter_rect.left(), y_top),
                                            egui::pos2(gutter_rect.left() + 2.5, y_top + line_h),
                                        );
                                        ui.painter().rect_filled(bar_r, CornerRadius::ZERO, p.accent);
                                    }
                                    ui.painter().text(
                                        egui::pos2(gutter_rect.right() - 6.0, y_top + line_h * 0.5),
                                        egui::Align2::RIGHT_CENTER,
                                        ln.to_string(),
                                        font_mono(11.5),
                                        if is_active_ln { p.accent } else { p.muted },
                                    );
                                }
                                ui.painter().vline(
                                    gutter_rect.right(),
                                    gutter_rect.y_range(),
                                    Stroke::new(stroke::THIN, p.border_subtle),
                                );

                                let mut layouter = |ui: &egui::Ui,
                                                    string: &dyn egui::TextBuffer,
                                                    wrap_width: f32| {
                                    let mut job = highlight_sql_with_active(
                                        string.as_str(),
                                        active_stmt_range,
                                    );
                                    job.wrap.max_width = wrap_width;
                                    ui.fonts_mut(|f| f.layout_job(job))
                                };
                                let tab = app.active_sql_tab_mut();
                                let out = TextEdit::multiline(&mut tab.sql)
                                    .id(editor_id)
                                    .frame(egui::Frame::NONE)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(7)
                                    .font(font_mono(13.0))
                                    .hint_text(t.sql_editor_hint)
                                    .layouter(&mut layouter)
                                    .show(ui);
                                editor_output_opt = Some(out);
                            });
                        });
                });

            // Compact TablePlus-style editor status strip (Ln/Col, active statement, selection)
            {
                let sql_now = app.active_sql_tab().sql.clone();
                let cursor_range =
                    egui::TextEdit::load_state(&ctx, editor_id).and_then(|s| s.cursor.char_range());
                let (caret_char, sel_chars) = if let Some(r) = cursor_range {
                    let a = r.primary.index.0;
                    let b = r.secondary.index.0;
                    (a, a.abs_diff(b))
                } else {
                    (ac_state.last_cursor, 0)
                };
                let caret_byte = crate::autocomplete::char_to_byte_idx(&sql_now, caret_char);
                let before_caret = &sql_now[..caret_byte];
                let ln = before_caret.bytes().filter(|&b| b == b'\n').count() + 1;
                let col = before_caret
                    .rsplit_once('\n')
                    .map(|(_, tail)| tail.chars().count() + 1)
                    .unwrap_or_else(|| before_caret.chars().count() + 1);

                egui::Frame::NONE
                    .fill(p.bg)
                    .stroke(Stroke::new(stroke::THIN, p.border_subtle))
                    .inner_margin(Margin::symmetric(16, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            ui.label(
                                RichText::new(format!("Ln {ln}, Col {col}"))
                                    .font(font_mono(11.0))
                                    .color(p.muted),
                            );
                            if sel_chars > 0 {
                                ui.label(
                                    RichText::new(format!("Selection: {sel_chars} chars"))
                                        .font(font_mono_medium(11.0))
                                        .color(p.accent),
                                );
                            } else if let Some((idx, total, ref preview)) = active_stmt_meta {
                                ui.label(
                                    RichText::new(format!("Stmt {idx}/{total}"))
                                        .font(font_mono_medium(11.0))
                                        .color(if total > 1 { p.accent } else { p.secondary }),
                                );
                                ui.label(
                                    RichText::new(preview)
                                        .font(font_mono(11.0))
                                        .color(p.muted),
                                );
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if active_stmt_meta.is_some() && link_button(ui, t.copy_stmt).clicked()
                                {
                                    if let Some(target_sql) =
                                        selected_or_statement_sql(&ctx, editor_id, &sql_now)
                                    {
                                        ctx.copy_text(target_sql);
                                        app.show_toast(t.stmt_copied_toast, false);
                                    }
                                }
                            });
                        });
                    });
            }

            // Refresh autocomplete suggestions from the latest editor cursor & caret position.
            if let Some(out) = editor_output_opt {
                let sql_snapshot = app.active_sql_tab().sql.clone();
                let cursor_char: usize = out
                    .cursor_range
                    .map(|r| r.primary.index.0)
                    .unwrap_or_else(|| sql_snapshot.chars().count());
                ac_state.last_cursor = cursor_char;

                if let Some(range) = out.cursor_range {
                    let caret_rect = out.galley.pos_from_cursor(range.primary);
                    let pos = out.galley_pos + caret_rect.left_bottom().to_vec2();
                    ac_state.last_caret_pos = Some(egui::pos2(pos.x, pos.y + 4.0));
                } else {
                    ac_state.last_caret_pos = Some(egui::pos2(
                        out.response.rect.left(),
                        out.response.rect.bottom(),
                    ));
                }

                if out.response.changed() {
                    ac_state.dismissed_sql = None;
                    app.mark_workspace_dirty();
                }

                let refs = crate::autocomplete::extract_referenced_tables(&sql_snapshot);
                if (out.response.has_focus() || manual_trigger) && !refs.is_empty() {
                    app.ensure_columns_loaded(&refs, &ctx);
                }

                let (_, prefix) =
                    crate::autocomplete::extract_word_prefix(&sql_snapshot, cursor_char);
                let dismissed_here =
                    ac_state.dismissed_sql.as_deref() == Some(sql_snapshot.as_str());
                let text_changed = out.response.changed();
                let should_query = manual_trigger
                    || (out.response.has_focus()
                        && !dismissed_here
                        && (text_changed || ac_state.open)
                        && (prefix.len() >= 2 || prefix.ends_with('.')));

                if should_query {
                    let items = crate::autocomplete::suggest(
                        &sql_snapshot,
                        cursor_char,
                        &app.tables,
                        &app.table_columns_cache,
                        8,
                    );
                    let show_now = manual_trigger
                        || crate::autocomplete::should_auto_suggest(&prefix, &items);
                    if show_now && !items.is_empty() {
                        ac_state.open = true;
                        ac_state.selected = ac_state.selected.min(items.len() - 1);
                        ac_state.items = items;
                    } else {
                        ac_state.open = false;
                        ac_state.items.clear();
                    }
                } else {
                    ac_state.open = false;
                    ac_state.items.clear();
                }
            }

            // Render floating context-menu-style autocomplete dropdown below the caret.
            if ac_state.open && !ac_state.items.is_empty() {
                let screen = ctx.content_rect();
                let popup_w = 290.0_f32;
                let row_h = 24.0_f32;
                let mut popup_pos = ac_state
                    .last_caret_pos
                    .unwrap_or_else(|| egui::pos2(screen.left() + 40.0, screen.top() + 180.0));
                if popup_pos.x + popup_w > screen.right() - 8.0 {
                    popup_pos.x = (screen.right() - popup_w - 8.0).max(screen.left() + 8.0);
                }
                let popup_h = (ac_state.items.len() as f32 * row_h + 12.0).min(240.0);
                if popup_pos.y + popup_h > screen.bottom() - 8.0 {
                    popup_pos.y = (popup_pos.y - popup_h - 24.0).max(screen.top() + 8.0);
                }

                let mut clicked_insert: Option<String> = None;
                let mut hovered_any = false;
                let area_resp = egui::Area::new(egui::Id::unique(("sql_ac_popup", active_id)))
                    .order(egui::Order::Tooltip)
                    .fixed_pos(popup_pos)
                    .show(&ctx, |ui| {
                        egui::Frame::NONE
                            .fill(p.bg)
                            .stroke(Stroke::new(bw, p.border))
                            .corner_radius(CornerRadius::same(if _neo { 0 } else { 6 }))
                            .shadow(if _neo {
                                egui::Shadow {
                                    offset: [3, 3],
                                    blur: 0,
                                    spread: 0,
                                    color: Color32::BLACK,
                                }
                            } else {
                                egui::Shadow {
                                    offset: [0, 6],
                                    blur: 16,
                                    spread: 0,
                                    color: Color32::from_rgba_unmultiplied(15, 23, 42, 42),
                                }
                            })
                            .inner_margin(Margin::symmetric(4, 4))
                            .show(ui, |ui| {
                                ui.set_width(popup_w);
                                for (idx, item) in ac_state.items.iter().enumerate() {
                                    let is_sel = idx == ac_state.selected;
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(popup_w, row_h),
                                        Sense::click(),
                                    );
                                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                    if resp.hovered() {
                                        hovered_any = true;
                                        ac_state.selected = idx;
                                    }
                                    if is_sel {
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::same(if _neo { 0 } else { 4 }),
                                            p.accent,
                                        );
                                    }
                                    let badge_fg = if is_sel {
                                        p.on_accent
                                    } else {
                                        match item.kind {
                                            crate::autocomplete::CompletionKind::Keyword => {
                                                p.sql_keyword
                                            }
                                            crate::autocomplete::CompletionKind::Table => {
                                                p.badge_staging_fg
                                            }
                                            crate::autocomplete::CompletionKind::Column => {
                                                p.badge_local_fg
                                            }
                                        }
                                    };
                                    let label_fg = if is_sel { p.on_accent } else { p.text };
                                    let detail_fg = if is_sel { p.on_accent } else { p.muted };

                                    ui.painter().text(
                                        egui::pos2(rect.left() + 8.0, rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        item.kind.badge(),
                                        font_mono_medium(font::SMALL),
                                        badge_fg,
                                    );
                                    ui.painter().text(
                                        egui::pos2(rect.left() + 38.0, rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        &item.label,
                                        font_mono_medium(font::MONO),
                                        label_fg,
                                    );
                                    ui.painter().text(
                                        egui::pos2(rect.right() - 8.0, rect.center().y),
                                        egui::Align2::RIGHT_CENTER,
                                        &item.detail,
                                        font_sans_medium(font::SMALL),
                                        detail_fg,
                                    );
                                    if resp.clicked() {
                                        clicked_insert = Some(item.insert_text.clone());
                                    }
                                }
                            });
                    })
                    .response;

                if let Some(insert_text) = clicked_insert {
                    apply_ac_replacement(app, &ctx, &mut ac_state, &insert_text);
                } else if ctx.input(|i| i.pointer.any_pressed())
                    && !hovered_any
                    && !area_resp.contains_pointer()
                {
                    // Clicked outside popup — let TextEdit focus determine if it stays closed.
                    let editor_has_focus = ctx.memory(|m| m.has_focus(editor_id));
                    if !editor_has_focus {
                        ac_state.open = false;
                    }
                }
            }

            ctx.memory_mut(|m| m.data.insert_temp(ac_state_id, ac_state));

            let (
                row_count,
                exec_ms,
                payload_bytes,
                running,
                error_msg,
                is_live,
                cols,
                all_rows,
                history_len,
                history_idx,
                pinned_labels,
                active_res_tab,
            ) = {
                let tab = app.active_sql_tab();
                let pinned_labels: Vec<String> = tab
                    .pinned_results
                    .iter()
                    .map(|(lbl, _)| lbl.clone())
                    .collect();
                let active_res_tab = tab.active_result_tab;
                let (cols, all_rows, exec_ms, payload_bytes, error_msg, is_live) =
                    match active_res_tab {
                        crate::app::ResultTabTarget::Pinned(i) => {
                            if let Some((_, snap)) = tab.pinned_results.get(i) {
                                (
                                    snap.columns.clone(),
                                    snap.rows.clone(),
                                    snap.exec_ms,
                                    snap.payload_bytes,
                                    snap.error.clone(),
                                    snap.is_live,
                                )
                            } else {
                                (
                                    tab.columns.clone(),
                                    tab.rows.clone(),
                                    tab.exec_ms,
                                    tab.payload_bytes,
                                    tab.error.clone(),
                                    tab.is_live,
                                )
                            }
                        }
                        crate::app::ResultTabTarget::Latest => (
                            tab.columns.clone(),
                            tab.rows.clone(),
                            tab.exec_ms,
                            tab.payload_bytes,
                            tab.error.clone(),
                            tab.is_live,
                        ),
                    };
                (
                    all_rows.len(),
                    exec_ms,
                    payload_bytes,
                    tab.running,
                    error_msg,
                    is_live,
                    cols,
                    all_rows,
                    tab.result_history.len(),
                    tab.result_history_idx,
                    pinned_labels,
                    active_res_tab,
                )
            };

            // Client-side quick filter over returned SQL results (persisted per tab in egui temp memory).
            let filter_id = egui::Id::unique(("sql_result_filter", active_id));
            let mut result_filter: String = ctx
                .memory(|m| m.data.get_temp::<String>(filter_id))
                .unwrap_or_default();
            let filter_needle = result_filter.trim().to_ascii_lowercase();
            let rows: Vec<Vec<String>> = if filter_needle.is_empty() {
                all_rows
            } else {
                all_rows
                    .into_iter()
                    .filter(|r| {
                        r.iter()
                            .any(|cell| cell.to_ascii_lowercase().contains(&filter_needle))
                    })
                    .collect()
            };
            let filtered_count = rows.len();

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

            // Result tabs + history + pin bar (Output + pinned result snapshots)
            let mut switch_res_tab: Option<crate::app::ResultTabTarget> = None;
            let mut unpin_idx: Option<usize> = None;
            let mut hist_nav: Option<bool> = None;
            let mut do_pin = false;
            egui::Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(stroke::THIN, p.border_subtle))
                .inner_margin(Margin::symmetric(16, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let latest_sel = active_res_tab == crate::app::ResultTabTarget::Latest;
                        if ui
                            .selectable_label(
                                latest_sel,
                                RichText::new("Output").font(font_sans_semibold(11.5)),
                            )
                            .clicked()
                        {
                            switch_res_tab = Some(crate::app::ResultTabTarget::Latest);
                        }
                        for (idx, lbl) in pinned_labels.iter().enumerate() {
                            let is_sel = active_res_tab == crate::app::ResultTabTarget::Pinned(idx);
                            if ui
                                .selectable_label(
                                    is_sel,
                                    RichText::new(format!("Pin: {lbl}")).font(font_sans_medium(11.5)),
                                )
                                .clicked()
                            {
                                switch_res_tab = Some(crate::app::ResultTabTarget::Pinned(idx));
                            }
                            if link_button(ui, "×")
                                .on_hover_text("Unpin result")
                                .clicked()
                            {
                                unpin_idx = Some(idx);
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if is_live
                                && active_res_tab == crate::app::ResultTabTarget::Latest
                                && secondary_button_sized(ui, "Pin", 0.0, control_h() - 6.0)
                                    .on_hover_text("Pin current result so re-running won't overwrite it")
                                    .clicked()
                            {
                                do_pin = true;
                            }
                            if history_len > 0 {
                                let cur = history_idx.unwrap_or(history_len.saturating_sub(1));
                                let can_back = cur > 0;
                                let can_fwd = cur + 1 < history_len;
                                if ui
                                    .add_enabled_ui(can_fwd, |ui| {
                                        secondary_button_sized(ui, "→", 22.0, control_h() - 6.0)
                                            .on_hover_text("Next result (Alt+Right)")
                                            .clicked()
                                    })
                                    .inner
                                {
                                    hist_nav = Some(false);
                                }
                                ui.label(
                                    RichText::new(format!("{}/{}", cur + 1, history_len))
                                        .font(font_mono(font::SMALL))
                                        .color(p.muted),
                                );
                                if ui
                                    .add_enabled_ui(can_back, |ui| {
                                        secondary_button_sized(ui, "←", 22.0, control_h() - 6.0)
                                            .on_hover_text("Previous result (Alt+Left)")
                                            .clicked()
                                    })
                                    .inner
                                {
                                    hist_nav = Some(true);
                                }
                            }
                        });
                    });
                });
            if let Some(target) = switch_res_tab {
                app.active_sql_tab_mut().active_result_tab = target;
            }
            if let Some(idx) = unpin_idx {
                app.unpin_result(idx);
            }
            if let Some(back) = hist_nav {
                app.navigate_result_history(back);
            }
            if do_pin {
                app.pin_current_result();
            }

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
                            t.running_query.to_string()
                        } else if error_msg.is_some() {
                            t.query_failed.to_string()
                        } else if is_live {
                            if !filter_needle.is_empty() {
                                format!("{filtered_count} / {row_count}")
                            } else {
                                i18n::results_rows(row_count)
                            }
                        } else {
                            t.ready_to_run.to_string()
                        };
                        ui.label(
                            RichText::new(status)
                                .font(font_sans_medium(12.0))
                                .color(p.secondary),
                        );
                        if is_live && row_count > 0 {
                            ui.add_space(6.0);
                            let resp = ui.add(
                                TextEdit::singleline(&mut result_filter)
                                    .hint_text(t.filter_results_hint)
                                    .font(font_mono(11.5))
                                    .desired_width(148.0)
                                    .margin(Margin::symmetric(8, 3)),
                            );
                            if resp.changed() {
                                ctx.memory_mut(|m| m.data.insert_temp(filter_id, result_filter.clone()));
                            }
                            if !result_filter.is_empty() && link_button(ui, "×").clicked() {
                                result_filter.clear();
                                ctx.memory_mut(|m| m.data.insert_temp(filter_id, String::new()));
                            }
                        }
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
                                        RichText::new(format!(
                                            "{exec_ms} ms · {}",
                                            crate::telemetry::format_bytes(payload_bytes)
                                        ))
                                        .font(font_mono_medium(font::SMALL))
                                        .color(badge_fg),
                                    );
                                });
                            let sql_log_lbl = if app.show_query_log {
                                t.hide_query
                            } else {
                                t.show_query
                            };
                            if secondary_button_sized(ui, sql_log_lbl, 0.0, control_h() - 2.0)
                                .on_hover_text(t.show_query_log_hover)
                                .clicked()
                            {
                                app.show_query_log = !app.show_query_log;
                            }
                            if !rows.is_empty() {
                                let export_rows = app.mask_rows_for_export(&cols, &rows);
                                let mask_sfx = if app.exports_masked() {
                                    t.masked_suffix
                                } else {
                                    ""
                                };
                                if link_button(ui, "SQL").clicked() {
                                    let tbl = if app.active_table.is_empty() {
                                        "query_result"
                                    } else {
                                        &app.active_table
                                    };
                                    ctx.copy_text(fx::format_sql_inserts(tbl, &cols, &export_rows));
                                    app.show_toast(
                                        format!(
                                            "{}{mask_sfx}",
                                            i18n::copied_sql_toast(export_rows.len())
                                        ),
                                        false,
                                    );
                                }
                                if link_button(ui, "JSON").clicked() {
                                    ctx.copy_text(fx::format_json(&cols, &export_rows));
                                    app.show_toast(
                                        format!(
                                            "{}{mask_sfx}",
                                            i18n::copied_json_toast(export_rows.len())
                                        ),
                                        false,
                                    );
                                }
                                if link_button(ui, "CSV").clicked() {
                                    ctx.copy_text(fx::format_csv(&cols, &export_rows));
                                    app.show_toast(
                                        format!(
                                            "{}{mask_sfx}",
                                            i18n::copied_csv_toast(export_rows.len())
                                        ),
                                        false,
                                    );
                                }
                                if link_button(ui, "MD").clicked() {
                                    ctx.copy_text(fx::format_markdown(&cols, &export_rows));
                                    app.show_toast(
                                        format!(
                                            "Copied {} rows as Markdown{mask_sfx}",
                                            export_rows.len()
                                        ),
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
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                                if secondary_button_sized(ui, t.copy_error, 0.0, control_h() - 4.0)
                                    .clicked()
                                {
                                    ctx.copy_text(err.clone());
                                    app.show_toast(t.error_copied_toast, false);
                                }
                                ui.with_layout(Layout::left_to_right(Align::TOP), |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&err)
                                                .font(font_mono(12.0))
                                                .color(Color32::from_rgb(0x9b, 0x1c, 0x1c)),
                                        )
                                        .wrap(),
                                    );
                                });
                            });
                        });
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
                            t.no_query_results_title,
                            t.no_query_results_subtitle,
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
                            let mask_tip = app
                                .effective_mask_rule(&col.name)
                                .map(|r| format!("Masked by '{}' ({})", r.pattern, r.strategy.label()));
                            let header_label = if mask_tip.is_some() {
                                format!("{} •M", col.name)
                            } else {
                                col.name.clone()
                            };
                            ui.with_layout(align, |ui| {
                                ui.add_space(size::PAD_X);
                                let lbl = ui.label(
                                    RichText::new(header_label)
                                        .font(font_mono_medium(font::MONO))
                                        .color(if mask_tip.is_some() {
                                            p.badge_staging_fg
                                        } else {
                                            p.text
                                        }),
                                );
                                if let Some(tip) = mask_tip {
                                    lbl.on_hover_text(tip);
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
                                    let col_mask =
                                        app.effective_mask_rule(&col.name).map(|r| r.strategy);
                                    let display_owned = col_mask
                                        .map(|strat| crate::masking::mask_value(val, strat));
                                    let shown_val = display_owned.as_deref().unwrap_or(val);
                                    let resp = if shown_val == "NULL" {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new("NULL")
                                                    .font(font_mono(font::SMALL))
                                                    .italics()
                                                    .color(p.muted),
                                            )
                                            .sense(Sense::click()),
                                        )
                                    } else if col_mask.is_none()
                                        && let Some((bg, fg)) = fx::status_pill_colors(val)
                                    {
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
                                                RichText::new(shown_val)
                                                    .font(font_mono(font::MONO))
                                                    .color(if col_mask.is_some() {
                                                        p.secondary
                                                    } else {
                                                        p.text
                                                    }),
                                            )
                                            .sense(Sense::click()),
                                        )
                                    };
                                    if resp.secondary_clicked() {
                                        let copy_val = if col_mask.is_some() && app.mask_exports {
                                            shown_val
                                        } else {
                                            val
                                        };
                                        ctx.copy_text(copy_val.to_string());
                                        let preview = if copy_val.chars().count() > 28 {
                                            format!(
                                                "{}…",
                                                copy_val.chars().take(28).collect::<String>()
                                            )
                                        } else {
                                            copy_val.to_string()
                                        };
                                        let sfx = if col_mask.is_some() && app.mask_exports {
                                            t.masked_suffix
                                        } else {
                                            ""
                                        };
                                        copied_toast = Some(format!(
                                            "{}{sfx}",
                                            i18n::copied_value_toast(&preview)
                                        ));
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

    if app.show_query_log {
        show_query_log_drawer(app, ui);
    }
}

/// Reusable TablePlus-style collapsible Query Log drawer (timestamp, latency, size, highlighted SQL).
pub fn show_query_log_drawer(app: &mut DbClientApp, ui: &mut egui::Ui) {
    let t = i18n::tr();
    let p = palette();
    let bw = border_width();
    let ctx = ui.ctx().clone();

    egui::Panel::bottom("query_log_drawer")
        .exact_size(148.0)
        .resizable(true)
        .frame(
            egui::Frame::NONE
                .fill(p.bg)
                .stroke(Stroke::new(bw, p.border))
                .inner_margin(Margin::symmetric(12, 6)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Query Log ({})", app.query_log.len()))
                        .font(font_sans_semibold(font::SMALL))
                        .color(p.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if link_button(ui, "×").clicked() {
                        app.show_query_log = false;
                    }
                    if link_button(ui, t.clear).clicked() {
                        app.query_log.clear();
                    }
                    if let Some(latest) = app.query_log.first()
                        && link_button(ui, t.copy_latest).clicked()
                    {
                        ctx.copy_text(latest.sql.clone());
                        app.show_toast(t.copied_latest_query, false);
                    }
                });
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if app.query_log.is_empty() {
                        ui.label(
                            RichText::new(t.query_log_empty)
                                .font(font_mono(font::SMALL))
                                .color(p.muted),
                        );
                    } else {
                        for entry in &app.query_log {
                            let status_color = if entry.is_error {
                                Color32::from_rgb(0x9b, 0x1c, 0x1c)
                            } else {
                                p.badge_local_fg
                            };
                            ui.label(
                                RichText::new(format!(
                                    "-- {} · {} ms · {} · {}",
                                    entry.timestamp,
                                    entry.execution_ms,
                                    crate::telemetry::format_bytes(entry.payload_bytes),
                                    i18n::rows_count(entry.row_count)
                                ))
                                .font(font_mono(font::SMALL))
                                .color(status_color),
                            );
                            let job = highlight_sql(&entry.sql);
                            ui.label(job);
                            ui.add_space(4.0);
                        }
                    }
                });
        });
}
