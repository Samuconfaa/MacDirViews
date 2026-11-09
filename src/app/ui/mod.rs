pub mod central;
pub mod compare_dialog;
pub mod delete_dialog;
pub mod fda_guide;
pub mod folder_menu;
pub mod duplicates_dialog;
pub mod junk_dialog;
pub mod nav_bar;
pub mod side_panel;
pub mod top_bar;
pub mod tree_view;

use eframe::egui;

use crate::app::MacDirViewsApp;
use crate::strings;
use crate::utils::format::fmt_size;

pub fn show_status_bar(ui: &mut egui::Ui, app: &MacDirViewsApp) {
    ui.horizontal(|ui| {
        if app.is_scanning() {
            ui.spinner();
        }
        ui.label(&app.status);
        if let Some((name, size)) = app.selected_info() {
            ui.separator();
            let percent = if app.total_size == 0 { 0.0 } else { size as f64 * 100.0 / app.total_size as f64 };
            ui.label(strings::selection_info(name, &fmt_size(size), percent));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if app.has_data {
                ui.label(format!("Totale: {}", fmt_size(app.total_size)));
            }
            if let Some(label) = app.live_sync_label() {
                ui.separator();
                ui.label(label);
            }
        });
    });
}
