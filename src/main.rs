fn main() -> eframe::Result {
    // SEEWO_SIZE=800x360 可指定窗口逻辑尺寸（手机横屏截图/调试用）
    let size = std::env::var("SEEWO_SIZE").ok()
        .and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some([w.parse().ok()?, h.parse().ok()?])
        })
        .unwrap_or([1440.0, 900.0]);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_title("希沃白板5 Rust重写版"),
        ..Default::default()
    };
    seewo_board_rust::run_app(options)
}
