use egui::{Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, TextEdit, Vec2};

use crate::app::{ConnFeedback, DbClientApp, Screen};
use crate::driver::{DbKind, Environment, SslMode};
use crate::i18n;
use crate::theme::{
    border_width, control_h, env_badge, font, font_mono, font_sans_medium, font_sans_semibold,
    is_neo, link_button, palette, primary_button_busy, secondary_button, secondary_button_sized,
    size, stroke, truncate_text,
};
use crate::ui::fx;

pub fn show(app: &mut DbClientApp, ui: &mut egui::Ui) {
    let t = i18n::tr();
    let p = palette();
    let neo = is_neo();
    let bw = border_width();
    let ctx = ui.ctx().clone();

    // Antigravity-style unified macOS titlebar
    fx::show_unified_titlebar(app, ui);

    // TablePlus-style open connection tab strip (shown when at least one DB is open)
    fx::show_connection_tabs(app, ui);

    // Saved connections sidebar (TablePlus-inspired scannable list with isolated actions)
    egui::Panel::left("connections_sidebar")
        .exact_size(296.0)
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(bw, p.border))
                .inner_margin(Margin::symmetric(12, 12)),
        )
        .show(ui, |ui| {
            if app.is_live_connection {
                ui.horizontal(|ui| {
                    if link_button(ui, t.back).clicked() {
                        app.set_screen(Screen::DataGrid);
                    }
                });
                ui.add_space(10.0);
            }

            // Search + New connection button row (stored in egui temp state)
            let search_state_id = egui::Id::unique("conn_sidebar_search");
            let mut search_query = ui
                .ctx()
                .memory(|m| m.data.get_temp::<String>(search_state_id).unwrap_or_default());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if secondary_button_sized(ui, "+", control_h(), control_h())
                    .on_hover_text(t.new_connection_hover)
                    .clicked()
                {
                    app.cancel_edit_connection();
                }
                let search_w = (ui.available_width()).max(80.0);
                ui.add(
                    TextEdit::singleline(&mut search_query)
                        .hint_text(t.search_connections_hint)
                        .font(font_sans_medium(font::SMALL))
                        .desired_width(search_w)
                        .min_size(Vec2::new(search_w, control_h()))
                        .align(egui::Align2::LEFT_CENTER)
                        .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                );
            });
            ui.ctx()
                .memory_mut(|m| m.data.insert_temp(search_state_id, search_query.clone()));

            ui.add_space(10.0);
            ui.label(
                RichText::new(t.saved_connections)
                    .font(font_sans_semibold(font::SMALL))
                    .color(p.secondary),
            );
            ui.add_space(6.0);

            let q = search_query.trim().to_lowercase();
            let conns: Vec<_> = app
                .connections
                .iter()
                .filter(|c| {
                    q.is_empty()
                        || c.name.to_lowercase().contains(&q)
                        || c.host.to_lowercase().contains(&q)
                        || c.database.to_lowercase().contains(&q)
                })
                .cloned()
                .collect();

            if app.connections.is_empty() {
                ui.label(
                    RichText::new(t.no_saved_connections)
                        .font(font_sans_medium(font::BODY))
                        .color(p.muted),
                );
            } else if conns.is_empty() {
                ui.label(
                    RichText::new(t.no_matching_connections)
                        .font(font_sans_medium(font::SMALL))
                        .color(p.muted),
                );
            }

            let active_id = app.active_connection_id.clone();
            let editing_id = app.editing_conn_id.clone();

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let groups = [
                        (Environment::Production, "PRODUCTION", true),
                        (Environment::Staging, "STAGING", false),
                        (Environment::Local, "LOCAL", false),
                    ];
                    for (env_kind, group_label, show_ro) in groups {
                        let group_conns: Vec<_> = conns
                            .iter()
                            .filter(|c| c.environment == env_kind)
                            .cloned()
                            .collect();
                        if group_conns.is_empty() {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let dot_c = fx::env_accent_color(env_kind);
                            let (dr, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                            ui.painter().circle_filled(dr.center(), 3.0, dot_c);
                            ui.label(
                                RichText::new(format!("{group_label} · {}", group_conns.len()))
                                    .font(font_sans_semibold(10.5))
                                    .color(p.secondary),
                            );
                            if show_ro {
                                fx::draw_value_pill(
                                    ui,
                                    "RO",
                                    Color32::from_rgba_unmultiplied(0xdc, 0x26, 0x26, 28),
                                    Color32::from_rgb(0xdc, 0x26, 0x26),
                                );
                            }
                        });
                        ui.add_space(4.0);
                        for conn in group_conns {
                        let is_active = conn.id == active_id && app.is_live_connection;
                        let is_editing = editing_id.as_deref() == Some(conn.id.as_str());
                        let border_c = if is_editing {
                            p.accent
                        } else if is_active {
                            fx::env_accent_color(conn.environment)
                        } else {
                            p.border
                        };
                        let bg_c = if is_editing {
                            if neo {
                                Color32::from_rgb(0xff, 0xf2, 0xc2)
                            } else {
                                Color32::from_rgb(0xed, 0xf3, 0xff)
                            }
                        } else if neo {
                            Color32::WHITE
                        } else {
                            p.bg
                        };

                        let mut connect_now = false;
                        let mut edit_conn = None;
                        let mut delete_conn_id = None;

                        egui::Frame::NONE
                            .fill(bg_c)
                            .stroke(Stroke::new(
                                if is_editing || is_active { bw } else { stroke::THIN },
                                border_c,
                            ))
                            .corner_radius(CornerRadius::same(if neo { 0 } else { 6 }))
                            .shadow(if neo {
                                egui::Shadow {
                                    offset: [2, 2],
                                    blur: 0,
                                    spread: 0,
                                    color: Color32::BLACK,
                                }
                            } else {
                                egui::Shadow::NONE
                            })
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());

                                // Info header (ONLY this region handles double-click connect & context menu)
                                let header_resp = ui
                                    .horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        if is_active {
                                            fx::pulsing_dot(
                                                ui,
                                                fx::env_accent_color(conn.environment),
                                                true,
                                            );
                                        }
                                        fx::engine_badge(ui, conn.kind);

                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 2.0;
                                            let row_w = ui.available_width();
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                let max_name_w = (row_w - 78.0).max(40.0);
                                                let name_font = font_sans_semibold(font::BODY);
                                                let name_lbl = truncate_text(
                                                    ui.painter(),
                                                    &conn.name,
                                                    &name_font,
                                                    p.text,
                                                    max_name_w,
                                                );
                                                ui.label(
                                                    RichText::new(name_lbl)
                                                        .font(name_font)
                                                        .color(p.text),
                                                );
                                                env_badge(ui, conn.environment);
                                            });

                                            let subtitle = if conn.database.is_empty() {
                                                format!("{}:{}", conn.host, conn.port)
                                            } else {
                                                format!("{}:{} · {}", conn.host, conn.port, conn.database)
                                            };
                                            let sub_font = font_mono(font::SMALL);
                                            let sub_lbl = truncate_text(
                                                ui.painter(),
                                                &subtitle,
                                                &sub_font,
                                                p.muted,
                                                row_w,
                                            );
                                            ui.label(
                                                RichText::new(sub_lbl)
                                                    .font(sub_font)
                                                    .color(p.muted),
                                            );
                                        });
                                    })
                                    .response;

                                let info_interact = ui
                                    .interact(
                                        header_resp.rect,
                                        egui::Id::unique(("conn_info", &conn.id)),
                                        Sense::click(),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(t.conn_card_hover);

                                if info_interact.double_clicked() && !app.conn_busy {
                                    connect_now = true;
                                }
                                info_interact.context_menu(|ui| {
                                    if ui
                                        .add_enabled(!app.conn_busy, egui::Button::new(t.connect))
                                        .clicked()
                                    {
                                        connect_now = true;
                                        ui.close();
                                    }
                                    if ui.button(t.edit).clicked() {
                                        edit_conn = Some(conn.clone());
                                        ui.close();
                                    }
                                    ui.separator();
                                    if ui.button(t.delete).clicked() {
                                        delete_conn_id = Some(conn.id.clone());
                                        ui.close();
                                    }
                                });

                                ui.add_space(6.0);

                                // Isolated action row (NEVER covered by row click handler)
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    if ui
                                        .add_enabled_ui(!app.conn_busy, |ui| {
                                            secondary_button_sized(
                                                ui,
                                                t.connect,
                                                0.0,
                                                control_h() - 2.0,
                                            )
                                            .clicked()
                                        })
                                        .inner
                                    {
                                        connect_now = true;
                                    }
                                    if link_button(ui, t.edit).clicked() {
                                        edit_conn = Some(conn.clone());
                                    }
                                    if link_button(ui, t.delete).clicked() {
                                        delete_conn_id = Some(conn.id.clone());
                                    }
                                });
                            });

                        if let Some(c) = edit_conn {
                            app.load_connection_to_form(&c);
                        } else if let Some(id) = delete_conn_id {
                            app.pending_delete_conn = Some((id, conn.name.clone()));
                        } else if connect_now && !app.conn_busy {
                            app.request_connect_saved(conn, ctx.clone());
                        }
                        ui.add_space(6.0);
                    }
                    ui.add_space(6.0);
                    }
                });
        });

    // Centered connection form
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(p.bg))
        .show(ui, |ui| {
            // Live-updating TablePlus environment strip matching selected form environment
            fx::env_accent_strip(ui, app.conn_form.environment, app.conn_busy);
            ui.vertical_centered(|ui| {
                ui.add_space(70.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(520.0, ui.available_height()),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        let title = if app.editing_conn_id.is_some() {
                            i18n::edit_conn_title(app.conn_form.kind.label())
                        } else {
                            i18n::new_conn_title(app.conn_form.kind.label())
                        };
                        ui.label(
                            RichText::new(title)
                                .font(font_sans_semibold(22.0))
                                .color(p.text),
                        );
                        ui.add_space(12.0);

                        // Paste connection URL quick-fill (postgres:// or mysql://) — hidden for local SQLite file mode
                        if app.conn_form.kind != DbKind::Sqlite {
                        form_label(ui, t.import_from_url);
                        ui.horizontal(|ui| {
                            ui.add(
                                TextEdit::singleline(&mut app.conn_url_input)
                                    .hint_text("postgres://user:pass@localhost:5432/dbname")
                                    .font(font_mono(font::SMALL))
                                    .desired_width(405.0)
                                    .min_size(Vec2::new(405.0, control_h()))
                                    .align(egui::Align2::LEFT_CENTER)
                                    .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                            );
                            if secondary_button(ui, t.fill).clicked() {
                                if let Some((kind, host, port, db, user, pass)) =
                                    fx::parse_connection_url(&app.conn_url_input)
                                {
                                    app.conn_form.kind = kind;
                                    app.conn_form.host = host;
                                    app.conn_form.port = port.to_string();
                                    app.conn_form.database = db.clone();
                                    if app.conn_form.name.trim().is_empty() && !db.is_empty() {
                                        app.conn_form.name = db;
                                    }
                                    app.conn_form.username = user;
                                    app.conn_form.password = pass;
                                    if let Some(mode) =
                                        fx::parse_ssl_mode_from_url(&app.conn_url_input)
                                    {
                                        app.conn_form.ssl_mode = mode;
                                    }
                                    app.conn_url_input.clear();
                                    app.show_toast(t.url_parsed_toast, false);
                                } else {
                                    app.show_toast(t.url_invalid_toast, true);
                                }
                            }
                        });
                        ui.add_space(8.0);
                        // Collapsible DataGrip / DBeaver local connection importer
                        let import_open_id = egui::Id::unique("conn_import_open");
                        let import_buf_id = egui::Id::unique("conn_import_buf");
                        let mut import_open = ui
                            .ctx()
                            .memory(|m| m.data.get_temp::<bool>(import_open_id).unwrap_or(false));
                        let toggle_lbl = if import_open {
                            "▾ Hide DataGrip / DBeaver importer"
                        } else {
                            "▸ Import from DataGrip (XML) or DBeaver (JSON)"
                        };
                        if link_button(ui, toggle_lbl).clicked() {
                            import_open = !import_open;
                            ui.ctx()
                                .memory_mut(|m| m.data.insert_temp(import_open_id, import_open));
                        }
                        if import_open {
                            ui.add_space(6.0);
                            let mut buf = ui
                                .ctx()
                                .memory(|m| m.data.get_temp::<String>(import_buf_id).unwrap_or_default());
                            egui::Frame::NONE
                                .fill(p.panel)
                                .stroke(Stroke::new(stroke::THIN, p.border))
                                .corner_radius(CornerRadius::same(if neo { 0 } else { 6 }))
                                .inner_margin(Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.add(
                                        TextEdit::multiline(&mut buf)
                                            .hint_text("Paste dataSources.xml or data-sources.json here (passwords are never imported)")
                                            .font(font_mono(font::SMALL))
                                            .desired_rows(4)
                                            .desired_width(f32::INFINITY),
                                    );
                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        if secondary_button(ui, "Import").clicked() {
                                            match crate::import::parse_import_auto(&buf) {
                                                Ok(parsed) => {
                                                    let added = app.import_connections(parsed);
                                                    buf.clear();
                                                    import_open = false;
                                                    ui.ctx().memory_mut(|m| {
                                                        m.data.insert_temp(import_open_id, false);
                                                    });
                                                    app.show_toast(
                                                        format!("Imported {added} connection(s) (passwords excluded)"),
                                                        false,
                                                    );
                                                }
                                                Err(err) => {
                                                    app.show_toast(err, true);
                                                }
                                            }
                                        }
                                        ui.label(
                                            RichText::new("Passwords are never imported.")
                                                .font(font_sans_medium(font::SMALL))
                                                .color(p.muted),
                                        );
                                    });
                                });
                            ui.ctx()
                                .memory_mut(|m| m.data.insert_temp(import_buf_id, buf));
                        }
                        ui.add_space(14.0);
                        }

                        form_label(ui, t.database_engine);
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let prev_kind = app.conn_form.kind;
                            for (kind, label) in [
                                (DbKind::Postgres, "PostgreSQL"),
                                (DbKind::Mysql, "MySQL"),
                                (DbKind::Sqlite, "SQLite"),
                            ] {
                                let selected = app.conn_form.kind == kind;
                                let (_, accent, short) = fx::engine_badge_colors(kind);
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(146.0, 36.0),
                                    Sense::click(),
                                );
                                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                let sel_t = fx::anim_bool(
                                    ui.ctx(),
                                    resp.id.with("eng_sel"),
                                    selected,
                                    0.15,
                                );
                                let hov_t = fx::anim_bool(
                                    ui.ctx(),
                                    resp.id.with("eng_hov"),
                                    resp.hovered() && !selected,
                                    0.12,
                                );
                                let bg = if selected {
                                    fx::lerp_color(
                                        p.bg,
                                        Color32::from_rgb(0xf2, 0xf6, 0xff),
                                        sel_t,
                                    )
                                } else {
                                    fx::lerp_color(p.bg, p.hover, hov_t)
                                };
                                let border = fx::lerp_color(p.border, accent, sel_t);
                                let eng_radius = CornerRadius::same(if neo { 0 } else { 5 });
                                ui.painter().rect_filled(rect, eng_radius, bg);
                                ui.painter().rect_stroke(
                                    rect,
                                    eng_radius,
                                    Stroke::new(
                                        if selected { bw } else { stroke::THIN },
                                        border,
                                    ),
                                    egui::StrokeKind::Inside,
                                );
                                ui.painter().text(
                                    egui::pos2(rect.left() + 14.0, rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    short,
                                    font_mono(11.0),
                                    accent,
                                );
                                ui.painter().text(
                                    egui::pos2(rect.left() + 40.0, rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    label,
                                    if selected {
                                        font_sans_semibold(12.5)
                                    } else {
                                        font_sans_medium(12.5)
                                    },
                                    p.text,
                                );
                                if resp.clicked() {
                                    app.conn_form.kind = kind;
                                }
                            }
                            if app.conn_form.kind != prev_kind {
                                if app.conn_form.port.trim() == prev_kind.default_port().to_string()
                                {
                                    app.conn_form.port =
                                        app.conn_form.kind.default_port().to_string();
                                }
                                if app.conn_form.username.trim() == prev_kind.default_username() {
                                    app.conn_form.username =
                                        app.conn_form.kind.default_username().to_string();
                                }
                            }
                        });
                        ui.add_space(14.0);

                        form_label(ui, t.name);
                        ui.add(
                            TextEdit::singleline(&mut app.conn_form.name)
                                .hint_text("my_local_db")
                                .font(font_mono(font::MONO))
                                .desired_width(f32::INFINITY)
                                .min_size(Vec2::new(0.0, control_h() + 4.0))
                                .align(egui::Align2::LEFT_CENTER)
                                .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                        );
                        ui.add_space(12.0);

                        if app.conn_form.kind == DbKind::Sqlite {
                            form_label(ui, "Database File Path");
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let btn_reserve = 112.0;
                                let input_w = (ui.available_width() - btn_reserve).max(160.0);
                                ui.add(
                                    TextEdit::singleline(&mut app.conn_form.database)
                                        .hint_text("/path/to/database.db or :memory:")
                                        .font(font_mono(font::MONO))
                                        .desired_width(input_w)
                                        .min_size(Vec2::new(input_w, control_h() + 4.0))
                                        .align(egui::Align2::LEFT_CENTER)
                                        .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                                );
                                if secondary_button(ui, "Open File…").clicked() {
                                    app.pick_sqlite_file_async(ctx.clone());
                                }
                            });
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("Pilih file SQLite lokal (.db / .sqlite / .sqlite3) atau ketik path / :memory:.")
                                    .font(font_sans_medium(font::SMALL))
                                    .color(p.muted),
                            );
                            ui.add_space(14.0);
                        } else {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                form_label(ui, t.host);
                                ui.add(
                                    TextEdit::singleline(&mut app.conn_form.host)
                                        .font(font_mono(font::MONO))
                                        .desired_width(370.0)
                                        .min_size(Vec2::new(370.0, control_h() + 4.0))
                                        .align(egui::Align2::LEFT_CENTER)
                                        .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                                );
                            });
                            ui.add_space(10.0);
                            ui.vertical(|ui| {
                                form_label(ui, t.port);
                                ui.add(
                                    TextEdit::singleline(&mut app.conn_form.port)
                                        .font(font_mono(font::MONO))
                                        .desired_width(110.0)
                                        .min_size(Vec2::new(110.0, control_h() + 4.0))
                                        .align(egui::Align2::LEFT_CENTER)
                                        .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                                );
                            });
                        });
                        ui.add_space(12.0);

                        form_label(ui, t.database);
                        ui.add(
                            TextEdit::singleline(&mut app.conn_form.database)
                                .font(font_mono(font::MONO))
                                .desired_width(f32::INFINITY)
                                .min_size(Vec2::new(0.0, control_h() + 4.0))
                                .align(egui::Align2::LEFT_CENTER)
                                .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                        );
                        ui.add_space(12.0);

                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                form_label(ui, t.user);
                                ui.add(
                                    TextEdit::singleline(&mut app.conn_form.username)
                                        .font(font_mono(font::MONO))
                                        .desired_width(240.0)
                                        .min_size(Vec2::new(240.0, control_h() + 4.0))
                                        .align(egui::Align2::LEFT_CENTER)
                                        .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                                );
                            });
                            ui.add_space(10.0);
                            ui.vertical(|ui| {
                                form_label(ui, t.password);
                                ui.add(
                                    TextEdit::singleline(&mut app.conn_form.password)
                                        .password(true)
                                        .hint_text(t.password_keychain_hint)
                                        .font(font_mono(font::MONO))
                                        .desired_width(240.0)
                                        .min_size(Vec2::new(240.0, control_h() + 4.0))
                                        .align(egui::Align2::LEFT_CENTER)
                                        .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                                );
                            });
                        });
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                form_label(ui, "SSL Mode");
                                egui::ComboBox::from_id_salt("conn_ssl_mode")
                                    .width(160.0)
                                    .selected_text(app.conn_form.ssl_mode.label())
                                    .show_ui(ui, |ui| {
                                        for mode in SslMode::ALL {
                                            ui.selectable_value(
                                                &mut app.conn_form.ssl_mode,
                                                mode,
                                                mode.label(),
                                            );
                                        }
                                    });
                            });
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.add_space(22.0);
                                ui.label(
                                    RichText::new(app.conn_form.ssl_mode.hint())
                                        .font(font_sans_medium(font::SMALL))
                                        .color(p.muted),
                                );
                            });
                        });
                        if matches!(
                            app.conn_form.ssl_mode,
                            SslMode::VerifyCa | SslMode::VerifyFull
                        ) {
                            ui.add_space(10.0);
                            form_label(ui, "CA Cert Path (optional)");
                            ui.add(
                                TextEdit::singleline(&mut app.conn_form.ssl_ca_cert)
                                    .hint_text("/path/to/ca-cert.pem")
                                    .font(font_mono(font::MONO))
                                    .desired_width(f32::INFINITY)
                                    .min_size(Vec2::new(0.0, control_h() + 2.0))
                                    .align(egui::Align2::LEFT_CENTER)
                                    .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                            );
                        }
                        ui.add_space(14.0);
                        }

                        form_label(ui, t.environment);
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 20.0;
                            ui.radio_value(
                                &mut app.conn_form.environment,
                                Environment::Local,
                                "local",
                            );
                            ui.radio_value(
                                &mut app.conn_form.environment,
                                Environment::Staging,
                                "staging",
                            );
                            ui.radio_value(
                                &mut app.conn_form.environment,
                                Environment::Production,
                                t.env_prod_readonly,
                            );
                        });

                        if let Some(feedback) = &app.conn_feedback {
                            let (bg, border, fg, text) = match feedback {
                                ConnFeedback::Info(msg) => (
                                    Color32::from_rgb(0xf0, 0xf6, 0xff),
                                    Color32::from_rgb(0xcf, 0xe0, 0xfb),
                                    Color32::from_rgb(0x1e, 0x3a, 0x6e),
                                    msg.as_str(),
                                ),
                                ConnFeedback::Success(msg) => (
                                    p.badge_local_bg,
                                    Color32::from_rgb(0xb8, 0xe3, 0xc6),
                                    p.badge_local_fg,
                                    msg.as_str(),
                                ),
                                ConnFeedback::Error(msg) => (
                                    Color32::from_rgb(0xfe, 0xec, 0xec),
                                    Color32::from_rgb(0xf5, 0xc2, 0xc2),
                                    Color32::from_rgb(0x9b, 0x1c, 0x1c),
                                    msg.as_str(),
                                ),
                            };
                            ui.add_space(14.0);
                            egui::Frame::NONE
                                .fill(bg)
                                .stroke(Stroke::new(1.0, border))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        if app.conn_busy
                                            && matches!(feedback, ConnFeedback::Info(_))
                                        {
                                            fx::inline_spinner(ui, 14.0, fg);
                                        }
                                        ui.label(
                                            RichText::new(text)
                                                .font(font_sans_medium(12.0))
                                                .color(fg),
                                        );
                                    });
                                });
                        }

                        ui.add_space(22.0);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let save_label = if app.conn_busy {
                                t.connecting
                            } else {
                                t.save_and_connect
                            };
                            if primary_button_busy(ui, save_label, app.conn_busy).clicked()
                                && !app.conn_busy
                            {
                                app.start_save_and_connect(ctx.clone());
                            }
                            ui.add_enabled_ui(!app.conn_busy, |ui| {
                                if secondary_button(ui, t.test_connection).clicked() {
                                    app.start_test_connection(ctx.clone());
                                }
                                if app.editing_conn_id.is_some()
                                    && secondary_button(ui, t.cancel_edit).clicked()
                                {
                                    app.cancel_edit_connection();
                                }
                            });
                        });
                    },
                );
            });
        });
}

fn form_label(ui: &mut egui::Ui, label: &str) {
    let p = palette();
    ui.label(
        RichText::new(label)
            .font(font_sans_medium(12.5))
            .color(p.text),
    );
    ui.add_space(4.0);
}
