// Windows 下以 GUI 子系统启动，避免弹出控制台黑框
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod config;
mod core;
mod state;
mod ui;

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("EMSL - Easy Minecraft Server Launcher")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([1000.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "EMSL",
        opts,
        Box::new(|cc| Ok(Box::new(app::EmslApp::new(cc)))),
    )
}
