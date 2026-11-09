use eframe::egui::{self, RichText};

use crate::app::{MacDirViewsApp, ViewMode};
use crate::scanner::tree::ROOT_ID;
use crate::strings;

pub fn show(ui: &mut egui::Ui, app: &mut MacDirViewsApp) {
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(!app.back_stack.is_empty(), egui::Button::new(strings::BTN_BACK)).clicked() {
            app.go_back();
        }
        if ui.add_enabled(!app.forward_stack.is_empty(), egui::Button::new(strings::BTN_FORWARD)).clicked() {
            app.go_forward();
        }
        if ui.add_enabled(app.current_dir != ROOT_ID, egui::Button::new(strings::BTN_UP)).clicked() {
            app.go_up();
        }
        ui.separator();
        for (mode, label) in [
            (ViewMode::Treemap, strings::VIEW_TREEMAP),
            (ViewMode::Tree, strings::VIEW_TREE),
            (ViewMode::Split, strings::VIEW_SPLIT),
        ] {
            if ui.selectable_label(app.view_mode == mode, label).clicked() {
                app.set_view_mode(mode);
            }
        }
        ui.separator();

        let breadcrumb = app.breadcrumb.clone();
        let last = breadcrumb.len().saturating_sub(1);
        for (index, entry) in breadcrumb.iter().enumerate() {
            if index > 0 {
                ui.label(strings::BREADCRUMB_SEPARATOR);
            }
            if index == last {
                ui.label(RichText::new(&entry.name).strong());
            } else if ui.link(&entry.name).clicked() {
                app.navigate_to(entry.id);
            }
        }
    });
}
