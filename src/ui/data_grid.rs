use egui::{
    Align, Color32, CornerRadius, Id, Layout, Margin, RichText, Sense, Stroke, TextEdit, Ui, Vec2,
};
use egui_extras::{Column, TableBuilder};

use crate::app::{DbClientApp, Screen};
use crate::mock::{FilterChip, FilterOp, PendingEdit};
use crate::theme::{
    PALETTE, animate_tab_underline, env_badge, font_mono, font_mono_medium, font_sans_medium,
    font_sans_semibold, link_button, primary_button, secondary_button, shortcut_label,
    spinner_label,
};

const PAGE_SIZE: usize = 10;

pub fn show(app: &mut DbClientApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    // Handle Cmd+S commit shortcut on the data grid.
    let commit_pressed = ctx.input_mut(|i| {
        i.consume_shortcut(&egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND,
            egui::Key::S,
        ))
    });
    if commit_pressed && !app.current_table_edits().is_empty() && app.can_edit_active_table() {
        app.commit_pending_edits(&ctx);
    }

    let conn = app.active_connection().clone();
    let is_read_only = conn.environment.is_read_only();

    // Top header bar
    egui::Panel::top("grid_header")
        .exact_size(46.0)
        .frame(
            egui::Frame::NONE
                .fill(PALETTE.panel)
                .stroke(Stroke::new(1.0, PALETTE.border))
                .inner_margin(Margin::symmetric(16, 0)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(
                    RichText::new(&conn.name)
                        .font(font_sans_semibold(13.5))
                        .color(PALETTE.text),
                );
                ui.label(
                    RichText::new(format!("{} · {}:{}", conn.kind.label(), conn.host, conn.port))
                        .font(font_sans_medium(12.0))
                        .color(PALETTE.secondary),
                );
                env_badge(ui, conn.environment);
                if is_read_only {
                    ui.label(
                        RichText::new("read-only")
                            .font(font_sans_medium(11.5))
                            .color(PALETTE.badge_prod_fg),
                    );
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 20.0;
                    if link_button(ui, &format!("Koneksi baru  {}", shortcut_label("N"))).clicked() {
                        app.screen = Screen::Connections;
                    }
                    if link_button(ui, &format!("SQL editor  {}", shortcut_label("E"))).clicked() {
                        app.screen = Screen::SqlEditor;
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
                .fill(PALETTE.sidebar)
                .stroke(Stroke::new(1.0, PALETTE.border))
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
                spinner_label(ui, "Memuat schema & tabel...", PALETTE.secondary);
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
                        ui.label(
                            RichText::new("Tabel tidak ditemukan")
                                .font(font_sans_medium(12.0))
                                .color(PALETTE.muted),
                        );
                    }
                    for (schema, schema_tables) in groups {
                        ui.label(
                            RichText::new(&schema)
                                .font(font_sans_semibold(11.5))
                                .color(PALETTE.secondary),
                        );
                        ui.add_space(4.0);

                        for tbl in schema_tables {
                            let active = tbl.name == app.active_table;
                            let row_w = ui.available_width();
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(row_w, 30.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let hover_t = ui.ctx().animate_bool_with_time(
                                egui::Id::unique(("tbl_hover", &schema, &tbl.name)),
                                resp.hovered() && !active,
                                0.12,
                            );

                            if active {
                                ui.painter()
                                    .rect_filled(rect, CornerRadius::same(6), PALETTE.accent);
                            } else if hover_t > 0.01 {
                                let c = PALETTE.hover;
                                let alpha = (hover_t * 255.0) as u8;
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(6),
                                    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha),
                                );
                            }

                            let name_color = if active {
                                PALETTE.on_accent
                            } else {
                                PALETTE.text
                            };
                            let count_color = if active {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 225)
                            } else {
                                PALETTE.secondary
                            };

                            let display_name = if tbl.has_primary_key {
                                tbl.name.clone()
                            } else {
                                format!("{} (ro)", tbl.name)
                            };

                            ui.painter().text(
                                egui::pos2(rect.left() + 10.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                display_name,
                                font_mono(12.0),
                                name_color,
                            );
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
    let (display_rows, total_pages, page_size) = if is_live {
        let pk_idx = active_cols
            .iter()
            .position(|c| c.is_primary_key)
            .unwrap_or(0);
        let rows: Vec<(String, Vec<String>)> = app
            .live_rows
            .iter()
            .map(|r| (r.get(pk_idx).cloned().unwrap_or_default(), r.clone()))
            .collect();
        let has_more = rows.len() == 50;
        let pages = if has_more { app.page + 1 } else { app.page };
        (rows, pages, 50usize)
    } else {
        let rows = app.filtered_and_patched_rows();
        let pages = rows.len().div_ceil(PAGE_SIZE).max(1);
        (rows, pages, PAGE_SIZE)
    };
    if app.page > total_pages {
        app.page = total_pages;
    }
    let start_idx = (app.page - 1) * page_size;
    let visible_rows: Vec<(String, Vec<String>)> = if is_live {
        display_rows
    } else {
        display_rows
            .into_iter()
            .skip(start_idx)
            .take(page_size)
            .collect()
    };
    let shown_count = visible_rows.len();

    egui::Panel::bottom("grid_footer")
        .exact_size(34.0)
        .frame(
            egui::Frame::NONE
                .fill(PALETTE.bg)
                .stroke(Stroke::new(1.0, PALETTE.border))
                .inner_margin(Margin::symmetric(14, 0)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let range_label = if shown_count == 0 {
                    if is_live {
                        "Baris 0".to_string()
                    } else {
                        "Baris 0 (data contoh)".to_string()
                    }
                } else if is_live {
                    format!(
                        "Baris {}–{} ({} ms)",
                        start_idx + 1,
                        start_idx + shown_count,
                        app.page_exec_ms
                    )
                } else {
                    format!("Baris {}–{} (data contoh)", start_idx + 1, start_idx + shown_count)
                };
                ui.label(
                    RichText::new(range_label)
                        .font(font_sans_medium(12.0))
                        .color(PALETTE.secondary),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui
                        .add_enabled(
                            app.page < total_pages && !app.page_loading,
                            egui::Label::new(
                                RichText::new("›")
                                    .font(font_sans_semibold(15.0))
                                    .color(PALETTE.secondary),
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
                            .color(PALETTE.secondary),
                    );
                    if ui
                        .add_enabled(
                            app.page > 1 && !app.page_loading,
                            egui::Label::new(
                                RichText::new("‹")
                                    .font(font_sans_semibold(15.0))
                                    .color(PALETTE.secondary),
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

    // Pending changes bar (smooth slide-in when active table has staged edits)
    let active_edits: Vec<PendingEdit> = app.current_table_edits();
    let bar_t = ui.ctx().animate_bool_with_time(
        Id::unique("pending_bar_visible"),
        !active_edits.is_empty(),
        0.18,
    );
    if !active_edits.is_empty() && bar_t > 0.01 {
        let can_edit = app.can_edit_active_table();
        let bar_h = 52.0 * bar_t;
        egui::Panel::bottom("pending_changes_bar")
            .exact_size(bar_h)
            .frame(
                egui::Frame::NONE
                    .fill(PALETTE.pending_bar)
                    .stroke(Stroke::new(1.0, PALETTE.pending_border))
                    .inner_margin(Margin::symmetric(16, 0)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} perubahan belum disimpan",
                            active_edits.len()
                        ))
                        .font(font_sans_medium(12.5))
                        .color(Color32::from_rgb(0x2b, 0x24, 0x10)),
                    );
                    ui.add_space(16.0);
                    ui.label(
                        RichText::new(active_edits[0].preview_sql())
                            .font(font_mono(12.0))
                            .color(Color32::from_rgb(0x2b, 0x24, 0x10)),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.add_enabled_ui(can_edit, |ui| {
                            if primary_button(ui, &format!("Commit  {}", shortcut_label("S"))).clicked() {
                                app.commit_pending_edits(&ctx);
                            }
                        });
                        if secondary_button(ui, "Batalkan").clicked() {
                            app.discard_pending_edits();
                        }
                    });
                });
            });
    }

    // Main central area: table tabs, filter bar, data grid
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(PALETTE.bg))
        .show(ui, |ui| {
            // Table tabs strip (full-width bottom hairline + sliding active underline)
            let tabs_w = ui.available_width();
            let mut active_tab_rect: Option<egui::Rect> = None;
            egui::Frame::NONE
                .fill(PALETTE.bg)
                .inner_margin(Margin::symmetric(8, 0))
                .show(ui, |ui| {
                    ui.set_min_width(tabs_w - 16.0);
                    let row_rect = ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let tabs = app.open_tabs.clone();
                        for tab in tabs {
                            let active = tab == app.active_table;
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(104.0, 38.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let fg = if active {
                                PALETTE.text
                            } else {
                                PALETTE.secondary
                            };
                            let font = if active {
                                font_mono_medium(12.5)
                            } else {
                                font_mono(12.5)
                            };
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                &tab,
                                font,
                                fg,
                            );
                            if active {
                                active_tab_rect = Some(rect);
                            }
                            if resp.clicked() {
                                app.select_table(&tab);
                            }
                        }
                    });
                    let y = row_rect.response.rect.bottom();
                    ui.painter().hline(
                        0.0..=(row_rect.response.rect.left() + tabs_w),
                        y,
                        Stroke::new(1.0, PALETTE.border),
                    );
                    if let Some(rect) = active_tab_rect {
                        animate_tab_underline(ui, "grid_tab_underline", rect.left(), rect.width(), y);
                    }
                });

            // Filter chips bar
            egui::Frame::NONE
                .fill(PALETTE.bg)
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
                                .fill(PALETTE.bg)
                                .stroke(Stroke::new(1.0, Color32::from_rgb(0xcf, 0xd6, 0xe2)))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        ui.label(
                                            RichText::new(label)
                                                .font(font_mono(11.5))
                                                .color(PALETTE.text),
                                        );
                                        if ui
                                            .add(
                                                egui::Label::new(
                                                    RichText::new("×")
                                                        .font(font_sans_medium(12.0))
                                                        .color(PALETTE.muted),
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
                                .stroke(Stroke::new(1.0, PALETTE.accent))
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
                                        .color(PALETTE.text),
                                )
                                .fill(PALETTE.bg)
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

                        if let Some(msg) = &app.status_message {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                egui::Frame::NONE
                                    .fill(PALETTE.badge_local_bg)
                                    .corner_radius(CornerRadius::same(4))
                                    .inner_margin(Margin::symmetric(8, 3))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(msg)
                                                .font(font_sans_medium(11.5))
                                                .color(PALETTE.badge_local_fg),
                                        );
                                    });
                            });
                        }
                    });
                });

            // Hairline divider under filter bar
            let sep_rect = ui.available_rect_before_wrap();
            ui.painter().hline(
                sep_rect.x_range(),
                sep_rect.top(),
                Stroke::new(1.0, PALETTE.border_subtle),
            );

            // Virtualized data table
            if app.page_loading {
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    spinner_label(ui, "Memuat data dari server...", PALETTE.secondary);
                });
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

            let cols = active_cols;
            if cols.is_empty() {
                return;
            }
            let pk_col = cols
                .iter()
                .position(|c| c.is_primary_key)
                .unwrap_or(0);
            let page_rows = visible_rows;

            let mut commit_edit: Option<(String, String, String)> = None;
            let mut cancel_edit = false;
            let can_edit = app.can_edit_active_table();

            let available_w = ui.available_width();
            let col_w = (available_w / cols.len() as f32).max(110.0);

            egui::ScrollArea::horizontal().show(ui, |ui| {
                let mut builder = TableBuilder::new(ui)
                    .striped(false)
                    .resizable(true)
                    .cell_layout(Layout::left_to_right(Align::Center));

                for idx in 0..cols.len() {
                    let initial = if idx == 0 {
                        (col_w * 0.65).max(86.0)
                    } else {
                        col_w
                    };
                    builder = builder.column(Column::initial(initial).at_least(72.0).clip(true));
                }

                builder
                    .header(34.0, |mut header| {
                        for col in &cols {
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
                                                .color(PALETTE.text),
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
                                    Stroke::new(1.0, PALETTE.border),
                                );
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(36.0, page_rows.len(), |mut row| {
                            let row_idx = row.index();
                            let (row_pk, values) = &page_rows[row_idx];
                            for (col_idx, col) in cols.iter().enumerate() {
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
                                    if is_pending {
                                        ui.painter().rect_filled(
                                            fill_rect,
                                            CornerRadius::ZERO,
                                            PALETTE.pending_cell,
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
                                            let color = if col.data_type == "timestamptz" {
                                                PALETTE.secondary
                                            } else {
                                                PALETTE.text
                                            };
                                            let text = if val == "NULL" {
                                                RichText::new("NULL")
                                                    .font(font_mono(12.0))
                                                    .italics()
                                                    .color(PALETTE.muted)
                                            } else {
                                                RichText::new(val)
                                                    .font(if is_pending {
                                                        font_mono_medium(12.5)
                                                    } else {
                                                        font_mono(12.5)
                                                    })
                                                    .color(color)
                                            };
                                            let resp = ui.add(
                                                egui::Label::new(text).sense(Sense::click()),
                                            );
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
                                        Stroke::new(1.0, PALETTE.border_subtle),
                                    );
                                });
                            }
                        });
                    });
            });

            if cancel_edit {
                app.editing_cell = None;
            } else if let Some((pk, col, new_val)) = commit_edit {
                app.stage_edit(&pk, &col, &new_val);
                app.editing_cell = None;
            }
        });
}
