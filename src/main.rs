fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_title("希沃白板5 Rust重写版"),
        ..Default::default()
    };
    seewo_board_rust::run_app(options)
}
