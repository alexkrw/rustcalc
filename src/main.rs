#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod calc;

fn main() -> eframe::Result<()> {
    eframe::run_native(
        "Калькулятор",
        app::native_options(),
        Box::new(|cc| Ok(Box::new(app::RustCalcApp::new(cc)))),
    )
}
