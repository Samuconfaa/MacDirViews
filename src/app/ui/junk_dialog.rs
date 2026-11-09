use eframe::egui::{self, Align2, Color32};

use crate::app::junk::JunkPhase;
use crate::app::MacDirViewsApp;
use crate::strings;
use crate::utils::format::fmt_size;

const LIST_HEIGHT: f32 = 320.0;

/// Dialog del Junk Cleaner: ricerca, elenco con checkbox, conferma, avanzamento ed esito.
pub fn show(ctx: &egui::Context, app: &mut MacDirViewsApp) {
    if app.junk.phase == JunkPhase::Closed {
        return;
    }
    let mut close = false;
    let mut stop = false;
    let mut request_clean = false;
    let mut confirm = false;
    let mut cancel_confirm = false;
    egui::Window::new(strings::JUNK_TITLE)
        .collapsible(false)
        .resizable(true)
        .default_width(560.0)
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| match app.junk.phase {
            JunkPhase::Searching => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(strings::JUNK_SEARCHING);
                });
                stop = ui.button(strings::BTN_STOP).clicked();
            }
            JunkPhase::Results => {
                if let Some(message) = &app.junk.error {
                    ui.colored_label(Color32::LIGHT_RED, message);
                } else if app.junk.rows.is_empty() {
                    ui.label(strings::JUNK_EMPTY);
                } else {
                    results(ui, app);
                    ui.horizontal(|ui| {
                        request_clean = ui
                            .add_enabled(app.junk.selected_count() > 0, egui::Button::new(strings::BTN_JUNK_CLEAN))
                            .clicked();
                    });
                }
                close = ui.button(strings::BTN_CLOSE).clicked();
            }
            JunkPhase::Confirming => {
                let size = fmt_size(app.junk.selected_total());
                ui.label(strings::junk_confirm(app.junk.selected_count(), &size));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    confirm = ui.button(strings::BTN_JUNK_CONFIRM).clicked();
                    cancel_confirm = ui.button(strings::BTN_CANCEL).clicked();
                });
            }
            JunkPhase::Cleaning => {
                let done = app.junk.cleaned_count.load(std::sync::atomic::Ordering::Acquire);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(strings::junk_progress(done, app.junk.to_clean));
                });
            }
            JunkPhase::Done => {
                if let Some(report) = &app.junk.report {
                    ui.label(strings::junk_cleaned(report.moved.len(), &fmt_size(report.freed)));
                    if !report.failed.is_empty() {
                        ui.colored_label(Color32::LIGHT_RED, strings::JUNK_FAILED_HEADER);
                        for (path, message) in &report.failed {
                            ui.colored_label(Color32::LIGHT_RED, format!("{}: {message}", path.display()));
                        }
                    }
                }
                close = ui.button(strings::BTN_CLOSE).clicked();
            }
            JunkPhase::Closed => {}
        });

    if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        match app.junk.phase {
            JunkPhase::Confirming => cancel_confirm = true,
            JunkPhase::Cleaning => {}
            _ => close = true,
        }
    }
    if stop {
        app.stop_junk_search();
    }
    if request_clean {
        app.request_junk_clean();
    }
    if confirm {
        app.confirm_junk_clean();
    }
    if cancel_confirm {
        app.cancel_junk_confirm();
    }
    if close {
        app.close_junk_cleaner();
    }
}

fn results(ui: &mut egui::Ui, app: &mut MacDirViewsApp) {
    if app.junk.cancelled {
        ui.colored_label(Color32::YELLOW, strings::JUNK_PARTIAL);
    }
    ui.horizontal(|ui| {
        if ui.button(strings::JUNK_SELECT_ALL).clicked() {
            app.junk.rows.iter_mut().for_each(|row| row.selected = true);
        }
        if ui.button(strings::JUNK_SELECT_NONE).clicked() {
            app.junk.rows.iter_mut().for_each(|row| row.selected = false);
        }
    });
    egui::ScrollArea::vertical().max_height(LIST_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
        for row in &mut app.junk.rows {
            let label = format!(
                "[{}] {} — {}",
                strings::junk_category(row.item.category),
                row.item.path.display(),
                fmt_size(row.item.size)
            );
            ui.checkbox(&mut row.selected, label);
        }
    });
    ui.label(strings::junk_selected(app.junk.selected_count(), &fmt_size(app.junk.selected_total())));
}
