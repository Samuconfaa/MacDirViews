use eframe::egui;
use macdirviews::app::MacDirViewsApp;
use macdirviews::{icon, strings};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(strings::WINDOW_TITLE)
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([640.0, 400.0])
            .with_icon(icon::app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        strings::WINDOW_TITLE,
        options,
        Box::new(|_creation_context| Ok(Box::new(MacDirViewsApp::new()))),
    )
}
