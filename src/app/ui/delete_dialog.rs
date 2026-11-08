use eframe::egui::{self, Align2, Color32};

use crate::app::MacDirViewsApp;
use crate::strings;
use crate::system::deletion::DeleteMode;
use crate::utils::format::fmt_size;

/// Dialog di conferma dell'eliminazione. Per quella definitiva il pulsante resta disattivato
/// finché non si spunta la casella.
pub fn show(ctx: &egui::Context, app: &mut MacDirViewsApp) {
    let Some(pending) = app.pending_delete.as_mut() else { return };
    let permanent = pending.mode == DeleteMode::Permanent;
    let summary = strings::delete_summary(&pending.name, pending.items, &fmt_size(pending.size));
    let mut confirmed = false;
    let mut cancelled = false;

    egui::Window::new(strings::delete_title(permanent))
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.label(summary);
            if permanent {
                ui.add_space(6.0);
                ui.colored_label(Color32::LIGHT_RED, strings::DELETE_PERMANENT_WARNING);
                ui.checkbox(&mut pending.acknowledged, strings::DELETE_PERMANENT_CHECK);
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let label = if permanent { strings::MENU_DELETE_CONFIRM } else { strings::MENU_TRASH_CONFIRM };
                let button = egui::Button::new(label);
                let button = if permanent { button.fill(Color32::from_rgb(160, 40, 40)) } else { button };
                if ui.add_enabled(!permanent || pending.acknowledged, button).clicked() {
                    confirmed = true;
                }
                if ui.button(strings::BTN_CANCEL).clicked() {
                    cancelled = true;
                }
            });
        });

    if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        cancelled = true;
    }
    if confirmed {
        app.confirm_delete();
    } else if cancelled {
        app.cancel_delete();
    }
}
