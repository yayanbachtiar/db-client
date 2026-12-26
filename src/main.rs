use db_client::app::DbClientApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DB Client")
            .with_inner_size([1360.0, 840.0])
            .with_min_inner_size([960.0, 620.0])
            .with_transparent(true),
        ..Default::default()
    };

    eframe::run_native(
        "DB Client",
        options,
        Box::new(|cc| Ok(Box::new(DbClientApp::new(cc)))),
    )
}
