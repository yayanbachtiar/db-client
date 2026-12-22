use egui::{Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, TextEdit, Vec2};

use crate::app::{ConnFeedback, DbClientApp, Screen};
use crate::driver::{DbKind, Environment};
use crate::theme::{
    PALETTE, env_badge, font_mono, font_sans_medium, font_sans_semibold, link_button,
    primary_button, secondary_button,
};

pub fn show(app: &mut DbClientApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();

    // Saved connections sidebar
    egui::Panel::left("connections_sidebar")
        .exact_size(248.0)
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(PALETTE.panel)
                .stroke(Stroke::new(1.0, PALETTE.border))
                .inner_margin(Margin::symmetric(16, 16)),
        )
        .show(ui, |ui| {
            if link_button(ui, "‹ Kembali").clicked() {
                app.screen = Screen::DataGrid;
            }
            ui.add_space(16.0);
            ui.label(
                RichText::new("Koneksi tersimpan")
                    .font(font_sans_semibold(13.0))
                    .color(PALETTE.text),
            );
            ui.add_space(10.0);

            let conns = app.connections.clone();
            let active_id = app.active_connection_id.clone();
            for conn in conns {
                let selected = conn.id == active_id;
                let border = if selected {
                    Stroke::new(1.5, PALETTE.accent)
                } else {
                    Stroke::new(1.0, PALETTE.border)
                };
                let frame = egui::Frame::NONE
                    .fill(PALETTE.bg)
                    .stroke(border)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&conn.name)
                                        .font(font_sans_medium(13.0))
                                        .color(PALETTE.text),
                                );
                                ui.label(
                                    RichText::new(conn.kind.label())
                                        .font(font_sans_medium(11.0))
                                        .color(PALETTE.muted),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                env_badge(ui, conn.environment);
                            });
                        });
                    });
                if !app.conn_busy
                    && frame
                        .response
                        .interact(Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                {
                    app.start_connect_saved(conn, ctx.clone());
                }
                ui.add_space(8.0);
            }
        });

    // Centered connection form
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(PALETTE.bg))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(70.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(520.0, ui.available_height()),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.label(
                            RichText::new(format!("Koneksi {} baru", app.conn_form.kind.label()))
                                .font(font_sans_semibold(22.0))
                                .color(PALETTE.text),
                        );
                        ui.add_space(16.0);

                        form_label(ui, "Database Engine");
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 20.0;
                            let prev_kind = app.conn_form.kind;
                            ui.radio_value(
                                &mut app.conn_form.kind,
                                DbKind::Postgres,
                                "PostgreSQL",
                            );
                            ui.radio_value(&mut app.conn_form.kind, DbKind::Mysql, "MySQL");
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
                                .desired_width(f32::INFINITY)
                                .margin(Margin::symmetric(10, 8)),
                        );
                        ui.add_space(14.0);

                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                form_label(ui, "Host");
                                ui.add(
                                    TextEdit::singleline(&mut app.conn_form.host)
                                        .font(font_mono(13.0))
                                        .desired_width(370.0)
                                        .margin(Margin::symmetric(10, 8)),
                                );
                            });
                            ui.add_space(10.0);
                            ui.vertical(|ui| {
                                form_label(ui, "Port");
                                ui.add(
                                    TextEdit::singleline(&mut app.conn_form.port)
                                        .font(font_mono(13.0))
                                        .desired_width(110.0)
                                        .margin(Margin::symmetric(10, 8)),
                                );
                            });
                        });
                        ui.add_space(14.0);

                        form_label(ui, "Database");
                        ui.add(
                            TextEdit::singleline(&mut app.conn_form.database)
                                .font(font_mono(13.0))
                                .desired_width(f32::INFINITY)
                                .margin(Margin::symmetric(10, 8)),
                        );
                        ui.add_space(14.0);

                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                form_label(ui, "User");
                                ui.add(
                                    TextEdit::singleline(&mut app.conn_form.username)
                                        .font(font_mono(13.0))
                                        .desired_width(240.0)
                                        .margin(Margin::symmetric(10, 8)),
                                );
                            });
                            ui.add_space(10.0);
                            ui.vertical(|ui| {
                                form_label(ui, "Password");
                                ui.add(
                                    TextEdit::singleline(&mut app.conn_form.password)
                                        .password(true)
                                        .hint_text("Disimpan di Keychain")
                                        .desired_width(240.0)
                                        .margin(Margin::symmetric(10, 8)),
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
                                    PALETTE.badge_local_bg,
                                    Color32::from_rgb(0xb8, 0xe3, 0xc6),
                                    PALETTE.badge_local_fg,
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
                                    if app.conn_busy && matches!(feedback, ConnFeedback::Info(_)) {
                                        crate::theme::spinner_label(ui, text, fg);
                                    } else {
                                        ui.label(
                                            RichText::new(text)
                                                .font(font_sans_medium(12.0))
                                                .color(fg),
                                        );
                                    }
                                });
                        }

                        ui.add_space(22.0);
                        ui.add_enabled_ui(!app.conn_busy, |ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                if primary_button(ui, "Simpan dan hubungkan").clicked() {
                                    app.start_save_and_connect(ctx.clone());
                                }
                                if secondary_button(ui, "Tes koneksi").clicked() {
                                    app.start_test_connection(ctx.clone());
                                }
                            });
                        });
                    },
                );
            });
        });
}

fn form_label(ui: &mut egui::Ui, label: &str) {
    ui.label(
        RichText::new(label)
            .font(font_sans_medium(12.5))
            .color(PALETTE.text),
    );
    ui.add_space(4.0);
}
