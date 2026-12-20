#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod caption;
mod ffi;
mod glass;
mod icons;
mod live;
mod optical_test;
mod pdf;
mod performance;
mod platform;
mod printer;
mod printing;
mod probe;
mod reader;
mod sheets;
mod shell;
mod style;
mod verify;
mod web;
mod worker;
fn main() {
    let a: Vec<_> = std::env::args_os().skip(1).collect();
    if a.first().is_some_and(|v| v == "--verify") {
        let dir = std::path::PathBuf::from(&a[1]);
        let result = verify::check(&dir);
        let _ = std::fs::write(dir.join("result.txt"), format!("{result:?}"));
        if result.is_err() {
            std::process::exit(1)
        }
        return;
    }
    use eframe::egui::*;
    let profile = std::env::var_os("LUMEN_TEST_DIR")
        .filter(|p| Some(p.clone()) == std::env::var_os("LUMEN_RUST_DATA"))
        .map(std::path::PathBuf::from);
    let mut args: Vec<std::path::PathBuf> = a.into_iter().map(Into::into).collect();
    let prefs = app::Prefs::load(&mut args);
    let mut size = platform::initial_size();
    if prefs.eco() {
        size[0] = size[0].min(950.);
        size[1] = size[1].min(620.);
    }
    let mut viewport = ViewportBuilder::default()
        .with_inner_size(size)
        .with_min_inner_size([850., 570.])
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(true);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/lumen.png")) {
        viewport = viewport.with_icon(icon);
    }
    let opts = eframe::NativeOptions {
        viewport,
        centered: true,
        vsync: true,
        renderer: eframe::Renderer::Glow,
        persist_window: false,
        ..Default::default()
    };
    if let Err(err) = eframe::run_native(
        "LUMEN PDF",
        opts,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, args, prefs, profile)))),
    ) {
        rfd::MessageDialog::new()
            .set_title("Lumen could not start")
            .set_description(err.to_string())
            .show();
    }
}
