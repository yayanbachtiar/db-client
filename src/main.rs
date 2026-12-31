use latch::app::DbClientApp;

fn main() -> eframe::Result<()> {
    let demo_mode = std::env::args().any(|arg| arg == "--demo" || arg == "--demo-mode");
    let title = if demo_mode { "Latch (Demo)" } else { "Latch" };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([1360.0, 840.0])
            .with_min_inner_size([960.0, 620.0])
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false),
        ..Default::default()
    };

    eframe::run_native(
        "Latch",
        options,
        Box::new(move |cc| Ok(Box::new(DbClientApp::new_with_demo(cc, demo_mode)))),
    )
}
