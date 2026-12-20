#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    if arguments.len() == 1 && arguments[0] == "--version" {
        println!("Jotta Text {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if arguments.len() == 1 && arguments[0] == "--help" {
        println!(
            "Jotta Text {}\nUsage: jotta-text [FILE ...]\n       jotta-text --version",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    let logo = image::load_from_memory(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../profile/assets/app-icons/jotta-text-256.png"
    )))
    .expect("bundled app icon")
    .to_rgba8();
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Jotta Text")
            .with_app_id("io.github.joaojotta.JottaText")
            .with_icon(eframe::egui::IconData {
                width: logo.width(),
                height: logo.height(),
                rgba: logo.into_raw(),
            })
            .with_inner_size([1100.0, 760.0]),
        ..Default::default()
    };
    #[cfg(target_os = "windows")]
    if let Some(directory) = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|parent| parent.join("user")))
        .filter(|directory| directory.is_dir())
    {
        options.persistence_path = Some(directory.join("app.ron"));
    }
    eframe::run_native(
        "Jotta Text",
        options,
        Box::new(|cc| Ok(Box::new(jotta_text_app::EditorApp::new(cc)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {}
