use eframe::egui;

use crate::app::MacDirViewsApp;
use crate::scanner::export::ExportFormat;
use crate::strings;
use crate::system::protection;
use crate::utils::format::fmt_size;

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
    disk_row(ui, app);
    if let Some(message) = &app.error_message {
        ui.colored_label(egui::Color32::LIGHT_RED, message);
    }
    ui.add_space(4.0);
}

const DISK_BAR_WIDTH: f32 = 240.0;

/// Seconda riga: menu volumi, barra usato/libero del volume corrente, badge Admin, guida FDA.
fn disk_row(ui: &mut egui::Ui, app: &mut MacDirViewsApp) {
    ui.horizontal(|ui| {
        let scanning = app.is_scanning();
        let mut chosen = None;
        ui.add_enabled_ui(!scanning, |ui| {
            ui.menu_button(strings::MENU_VOLUMES, |ui| {
                if app.volumes.is_empty() {
                    ui.add_enabled(false, egui::Label::new(strings::MENU_NO_VOLUMES));
                }
                for volume in &app.volumes {
                    if ui.button(&volume.name).on_hover_text(volume.path.display().to_string()).clicked() {
                        chosen = Some(volume.path.clone());
                        ui.close_menu();
                    }
                }
            });
        });
        if let Some(path) = chosen {
            app.scan_volume(path);
        }
        if let Some(usage) = app.disk_usage {
            let name = protection::volume_for(&app.volumes, &app.disk_target)
                .map_or_else(|| app.disk_target.display().to_string(), |volume| volume.name.clone());
            let text = strings::disk_summary(
                &name,
                &fmt_size(usage.used()),
                &fmt_size(usage.free),
                &fmt_size(usage.total),
            );
            ui.add(egui::ProgressBar::new(usage.used_fraction()).desired_width(DISK_BAR_WIDTH));
            ui.label(text);
        } else if let Some(message) = &app.disk_error {
            ui.colored_label(egui::Color32::LIGHT_RED, message);
        }
        if app.is_admin {
            ui.label(egui::RichText::new(strings::BADGE_ADMIN).strong().color(egui::Color32::LIGHT_GREEN))
                .on_hover_text(strings::BADGE_ADMIN_HINT);
        }
        if ui.add_enabled(app.can_open_junk(), egui::Button::new(strings::BTN_JUNK)).clicked() {
            app.open_junk_cleaner();
        }
        if ui.add_enabled(app.can_open_duplicates(), egui::Button::new(strings::BTN_DUPLICATES)).clicked() {
            app.open_duplicates();
        }
        ui.add_enabled_ui(app.can_export(), |ui| {
            ui.menu_button(strings::BTN_EXPORT, |ui| {
                if ui.button(strings::MENU_EXPORT_CSV).clicked() {
                    ui.close_menu();
                    app.export_scan(ExportFormat::Csv);
                }
                if ui.button(strings::MENU_EXPORT_JSON).clicked() {
                    ui.close_menu();
                    app.export_scan(ExportFormat::Json);
                }
            });
        });
        let can_compare = app.scan_root.is_some() && !app.is_scanning();
        if ui.add_enabled(can_compare, egui::Button::new(strings::BTN_COMPARE)).clicked() {
            app.open_compare();
        }
        #[cfg(windows)]
        if !app.is_admin
            && ui.button(strings::BTN_RESTART_ADMIN).on_hover_text(strings::BTN_RESTART_ADMIN_HINT).clicked()
        {
            app.restart_as_admin();
        }
        if cfg!(target_os = "macos") && ui.button(strings::BTN_FDA_GUIDE).clicked() {
            app.show_fda_guide = true;
        }
    });
}
