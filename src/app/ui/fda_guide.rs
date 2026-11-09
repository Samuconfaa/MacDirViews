use eframe::egui;

use crate::app::MacDirViewsApp;
use crate::strings;

/// Finestra con i passi per concedere l'Accesso completo al disco.
pub fn show(ctx: &egui::Context, app: &mut MacDirViewsApp) {
    if !app.show_fda_guide {
        return;
    }
    let mut open = true;
    let mut open_settings = false;
    let mut close = false;
    egui::Window::new(strings::FDA_TITLE)
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.label(strings::FDA_INTRO);
            ui.add_space(8.0);
            for step in strings::FDA_STEPS {
                ui.label(step);
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                open_settings = ui.button(strings::BTN_OPEN_SETTINGS).clicked();
                close = ui.button(strings::BTN_CLOSE).clicked();
            });
        });
    if open_settings {
        app.open_fda_settings();
    }
    app.show_fda_guide = open && !close;
}
