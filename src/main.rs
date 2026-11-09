use eframe::egui;
use macdirviews::app::MacDirViewsApp;
use macdirviews::strings;

fn main() -> eframe::Result {
    let viewport = egui::ViewportBuilder::default()
        .with_title(strings::WINDOW_TITLE)
        .with_inner_size([1200.0, 800.0])
        .with_min_inner_size([640.0, 400.0]);
    // Su macOS l'icona del Dock è quella del bundle (con i bordi arrotondati del sistema):
    // impostarla a runtime la sostituirebbe con un quadrato.
    #[cfg(not(target_os = "macos"))]
    let viewport = viewport.with_icon(macdirviews::icon::app_icon());
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        strings::WINDOW_TITLE,
        options,
        Box::new(|_creation_context| Ok(Box::new(MacDirViewsApp::new()))),
    )
}
