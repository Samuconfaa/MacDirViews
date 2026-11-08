use eframe::egui;

use crate::app::MacDirViewsApp;
use crate::strings;
use crate::system::deletion::DeleteMode;

/// Menu contestuale del blocco selezionato. Senza un elemento reale (clic nel vuoto o su "altri")
/// si chiude subito.
pub fn show(ui: &mut egui::Ui, app: &mut MacDirViewsApp) {
    if app.selected_path().is_none() {
        ui.close_menu();
        return;
    }
    if ui.button(strings::MENU_REVEAL).clicked() {
        app.reveal_selected();
        ui.close_menu();
    }
    ui.separator();
    let allowed = app.can_delete_selected();
    if ui.add_enabled(allowed, egui::Button::new(strings::MENU_TRASH)).clicked() {
        app.request_delete(DeleteMode::Trash);
        ui.close_menu();
    }
    if ui.add_enabled(allowed, egui::Button::new(strings::MENU_DELETE)).clicked() {
        app.request_delete(DeleteMode::Permanent);
        ui.close_menu();
    }
}
