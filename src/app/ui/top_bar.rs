use eframe::egui;

use crate::app::MacDirViewsApp;
use crate::strings;

const BUTTONS_WIDTH: f32 = 380.0;

pub fn show(ui: &mut egui::Ui, app: &mut MacDirViewsApp) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let scanning = app.is_scanning();
        let field = ui.add_enabled(
            !scanning,
            egui::TextEdit::singleline(&mut app.path_input)
                .hint_text(strings::PATH_HINT)
                .desired_width((ui.available_width() - BUTTONS_WIDTH).max(120.0)),
        );
        if field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
            app.start_scan_from_input();
        }
        if ui.add_enabled(!scanning, egui::Button::new(strings::BTN_BROWSE)).clicked() {
            app.browse();
        }
        if scanning {
            if ui.button(strings::BTN_STOP).clicked() {
                app.stop_scan();
            }
        } else if ui.button(strings::BTN_SCAN).clicked() {
            app.start_scan_from_input();
        }
        if ui.add_enabled(!scanning, egui::Button::new(strings::BTN_SCAN_ALL)).clicked() {
            app.start_scan_all();
        }
    });
    if let Some(message) = &app.error_message {
        ui.colored_label(egui::Color32::LIGHT_RED, message);
    }
    ui.add_space(4.0);
}
