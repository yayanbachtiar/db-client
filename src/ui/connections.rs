use egui::{Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, TextEdit, Vec2};

use crate::app::{ConnFeedback, DbClientApp, Screen};
use crate::driver::{DbKind, Environment};
use crate::theme::{
    border_width, control_h, density_toggle_button, env_badge, font, font_mono, font_sans_medium,
    font_sans_semibold, is_neo, link_button, palette, primary_button_busy, secondary_button, size,
    stroke, theme_toggle_button,
};
use crate::ui::fx;

pub fn show(app: &mut DbClientApp, ui: &mut egui::Ui) {
    let p = palette();
    let neo = is_neo();
    let bw = border_width();
    let ctx = ui.ctx().clone();

    // Saved connections sidebar
    egui::Panel::left("connections_sidebar")
        .exact_size(248.0)
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(bw, p.border))
                .inner_margin(Margin::symmetric(16, 16)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if app.is_live_connection && link_button(ui, "‹ Kembali").clicked() {
                    app.set_screen(Screen::DataGrid);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    theme_toggle_button(ui);
                    density_toggle_button(ui);
                });
            });
            ui.add_space(16.0);
            ui.label(
                RichText::new("Koneksi tersimpan")
                    .font(font_sans_semibold(13.0))
                    .color(p.text),
            );
            ui.add_space(10.0);

            let conns = app.connections.clone();
            if conns.is_empty() {
                ui.label(
                    RichText::new("Belum ada koneksi tersimpan.\nTambahkan koneksi baru di kanan.")
                        .font(font_sans_medium(12.0))
                        .color(p.muted),
                );
            }
            let active_id = app.active_connection_id.clone();
            for conn in conns {
                let selected = conn.id == active_id;
                let card_id = egui::Id::unique(("conn_card", &conn.id));
                let was_hovered = ui
                    .ctx()
                    .memory(|m| m.data.get_temp::<bool>(card_id).unwrap_or(false));
                let hover_t = fx::anim_bool(ui.ctx(), card_id.with("hover"), was_hovered, 0.14);
                let base_border = if selected {
                    fx::env_accent_color(conn.environment)
                } else {
                    p.border
                };
                let border_c = if selected {
                    base_border
                } else {
                    fx::lerp_color(base_border, p.accent, hover_t * 0.7)
                };
                let bg_c = fx::lerp_color(
                    p.bg,
                    Color32::from_rgb(0xf4, 0xf7, 0xff),
                    hover_t * 0.75,
                );
                let mut edit_conn = None;
                let mut delete_conn_id = None;
                let frame = egui::Frame::NONE
                    .fill(if neo { Color32::WHITE } else { bg_c })
                    .stroke(Stroke::new(bw, border_c))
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
                        ui.horizontal(|ui| {
                            if selected {
                                fx::pulsing_dot(
                                    ui,
                                    fx::env_accent_color(conn.environment),
                                    app.is_live_connection,
                                );
                            }
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&conn.name)
                                        .font(font_sans_medium(13.0))
                                        .color(p.text),
                                );
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    fx::engine_badge(ui, conn.kind);
                                    ui.label(
                                        RichText::new(format!("{}:{}", conn.host, conn.port))
                                            .font(font_mono(10.5))
                                            .color(p.muted),
                                    );
                                });
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                env_badge(ui, conn.environment);
                            });
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if link_button(ui, "Edit").clicked() {
                                edit_conn = Some(conn.clone());
                            }
                            if link_button(ui, "Hapus").clicked() {
                                delete_conn_id = Some(conn.id.clone());
                            }
                        });
                    });
                let card_resp = frame
                    .response
                    .interact(Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                ui.ctx()
                    .memory_mut(|m| m.data.insert_temp(card_id, card_resp.hovered()));
                if let Some(c) = edit_conn {
                    app.load_connection_to_form(&c);
                } else if let Some(id) = delete_conn_id {
                    app.pending_delete_conn = Some((id, conn.name.clone()));
                } else if !app.conn_busy && card_resp.clicked() {
                    app.request_connect_saved(conn, ctx.clone());
                }
                ui.add_space(8.0);
            }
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
                            format!("Edit koneksi {}", app.conn_form.kind.label())
                        } else {
                            format!("Koneksi {} baru", app.conn_form.kind.label())
                        };
                        ui.label(
                            RichText::new(title)
                                .font(font_sans_semibold(22.0))
                                .color(p.text),
                        );
                        ui.add_space(12.0);

                        // Paste connection URL quick-fill (postgres:// or mysql://)
                        form_label(ui, "Import dari URL (opsional)");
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
                            if secondary_button(ui, "Isi").clicked() {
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
                                    app.conn_url_input.clear();
                                    app.show_toast("URL berhasil diparsing ke form!", false);
                                } else {
                                    app.show_toast(
                                        "Format URL harus postgres:// atau mysql://",
                                        true,
                                    );
                                }
                            }
                        });
                        ui.add_space(14.0);

                        form_label(ui, "Database Engine");
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let prev_kind = app.conn_form.kind;
                            for (kind, label) in [
                                (DbKind::Postgres, "PostgreSQL"),
                                (DbKind::Mysql, "MySQL"),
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

                        form_label(ui, "Nama");
                        ui.add(
                            TextEdit::singleline(&mut app.conn_form.name)
                                .hint_text("toko_lokal")
                                .font(font_mono(font::MONO))
                                .desired_width(f32::INFINITY)
                                .min_size(Vec2::new(0.0, control_h() + 4.0))
                                .align(egui::Align2::LEFT_CENTER)
                                .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                        );
                        ui.add_space(12.0);

                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                form_label(ui, "Host");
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
                                form_label(ui, "Port");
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

                        form_label(ui, "Database");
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
                                form_label(ui, "User");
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
                                form_label(ui, "Password");
                                ui.add(
                                    TextEdit::singleline(&mut app.conn_form.password)
                                        .password(true)
                                        .hint_text("Disimpan di Keychain")
                                        .font(font_mono(font::MONO))
                                        .desired_width(240.0)
                                        .min_size(Vec2::new(240.0, control_h() + 4.0))
                                        .align(egui::Align2::LEFT_CENTER)
                                        .margin(Margin::symmetric(size::PAD_X as i8, 0)),
                                );
                            });
                        });
                        ui.add_space(16.0);

                        form_label(ui, "Lingkungan");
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
                                "production (read-only)",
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
                                "Menghubungkan..."
                            } else {
                                "Simpan dan hubungkan"
                            };
                            if primary_button_busy(ui, save_label, app.conn_busy).clicked()
                                && !app.conn_busy
                            {
                                app.start_save_and_connect(ctx.clone());
                            }
                            ui.add_enabled_ui(!app.conn_busy, |ui| {
                                if secondary_button(ui, "Tes koneksi").clicked() {
                                    app.start_test_connection(ctx.clone());
                                }
                                if app.editing_conn_id.is_some()
                                    && secondary_button(ui, "Batal Edit").clicked()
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
