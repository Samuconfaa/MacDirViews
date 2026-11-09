use std::sync::atomic::Ordering;

use eframe::egui::{self, Align2, Color32};

use crate::app::duplicates::DuplicatesPhase;
use crate::app::MacDirViewsApp;
use crate::scanner::duplicates::{STAGE_FULL, STAGE_LISTING};
use crate::strings;
use crate::utils::format::{fmt_date, fmt_size};

const LIST_HEIGHT: f32 = 340.0;
const MAX_MIN_SIZE_MB: u32 = 1_000_000;

#[derive(Default)]
struct Actions {
    search: bool,
    stop: bool,
    close: bool,
    request_clean: bool,
    confirm: bool,
    cancel_confirm: bool,
}

/// Dialog del Duplicate Finder: parametri, avanzamento, gruppi con checkbox, conferma ed esito.
pub fn show(ctx: &egui::Context, app: &mut MacDirViewsApp) {
    if app.duplicates.phase == DuplicatesPhase::Closed {
        return;
    }
    let mut actions = Actions::default();
    egui::Window::new(strings::DUP_TITLE)
        .collapsible(false)
        .resizable(true)
        .default_width(640.0)
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| match app.duplicates.phase {
            DuplicatesPhase::Setup => setup(ui, app, &mut actions),
            DuplicatesPhase::Searching => searching(ui, app, &mut actions),
            DuplicatesPhase::Results => results(ui, app, &mut actions),
            DuplicatesPhase::Confirming => {
                let size = fmt_size(app.duplicates.selected_total());
                ui.label(strings::dup_confirm(app.duplicates.selected_count(), &size));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    actions.confirm = ui.button(strings::BTN_DUP_CONFIRM).clicked();
                    actions.cancel_confirm = ui.button(strings::BTN_CANCEL).clicked();
                });
            }
            DuplicatesPhase::Cleaning => {
                let done = app.duplicates.cleaned_count.load(Ordering::Acquire);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(strings::dup_progress(done, app.duplicates.to_clean));
                });
            }
            DuplicatesPhase::Done => done(ui, app, &mut actions),
            DuplicatesPhase::Closed => {}
        });

    if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        match app.duplicates.phase {
            DuplicatesPhase::Confirming => actions.cancel_confirm = true,
            DuplicatesPhase::Cleaning => {}
            _ => actions.close = true,
        }
    }
    if actions.search {
        app.start_duplicate_search();
    }
    if actions.stop {
        app.stop_duplicate_search();
    }
    if actions.request_clean {
        app.request_duplicates_clean();
    }
    if actions.confirm {
        app.confirm_duplicates_clean();
    }
    if actions.cancel_confirm {
        app.cancel_duplicates_confirm();
    }
    if actions.close {
        app.close_duplicates();
    }
}

fn setup(ui: &mut egui::Ui, app: &mut MacDirViewsApp, actions: &mut Actions) {
    ui.label(strings::DUP_INTRO);
    if let Some(root) = &app.scan_root {
        ui.label(format!("{} {}", strings::DUP_ROOT, root.display()));
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(strings::DUP_MIN_SIZE);
        ui.add(egui::DragValue::new(&mut app.duplicates.min_size_mb).range(1..=MAX_MIN_SIZE_MB));
    });
    ui.checkbox(&mut app.duplicates.include_hidden, strings::DUP_HIDDEN);
    ui.add_space(6.0);
    ui.weak(strings::DUP_APFS_NOTE);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        actions.search = ui.button(strings::BTN_DUP_SEARCH).clicked();
        actions.close = ui.button(strings::BTN_CLOSE).clicked();
    });
}

fn searching(ui: &mut egui::Ui, app: &MacDirViewsApp, actions: &mut Actions) {
    let progress = &app.duplicates.progress;
    let done = progress.done.load(Ordering::Acquire);
    let total = progress.total.load(Ordering::Acquire);
    let stage = progress.stage.load(Ordering::Acquire);
    ui.horizontal(|ui| {
        ui.spinner();
        if stage == STAGE_LISTING {
            ui.label(strings::dup_listing(done));
        } else {
            let name = if stage == STAGE_FULL { strings::DUP_STAGE_FULL } else { strings::DUP_STAGE_PARTIAL };
            ui.label(strings::dup_hashing(name, done, total));
        }
    });
    if stage != STAGE_LISTING && total > 0 {
        ui.add(egui::ProgressBar::new((done as f32 / total as f32).min(1.0)));
    }
    actions.stop = ui.button(strings::BTN_STOP).clicked();
}

fn results(ui: &mut egui::Ui, app: &mut MacDirViewsApp, actions: &mut Actions) {
    if let Some(message) = &app.duplicates.error {
        ui.colored_label(Color32::LIGHT_RED, message);
    } else if app.duplicates.cancelled {
        ui.colored_label(Color32::YELLOW, strings::DUP_PARTIAL);
    } else if app.duplicates.groups.is_empty() {
        ui.label(strings::DUP_EMPTY);
    } else {
        ui.label(strings::dup_summary(
            app.duplicates.groups.len(),
            &fmt_size(app.duplicates.reclaimable_total()),
        ));
    }
    if app.duplicates.unreadable > 0 {
        ui.colored_label(Color32::YELLOW, strings::dup_unreadable(app.duplicates.unreadable));
    }
    if !app.duplicates.groups.is_empty() {
        ui.horizontal(|ui| {
            if ui.button(strings::BTN_DUP_KEEP_NEWEST).clicked() {
                app.keep_newest_everywhere();
            }
            if ui.button(strings::BTN_DUP_SELECT_NONE).clicked() {
                for group in &mut app.duplicates.groups {
                    group.rows.iter_mut().for_each(|row| row.selected = false);
                }
            }
        });
        groups_list(ui, app);
        ui.weak(strings::DUP_ONE_KEPT);
        ui.label(strings::dup_selected(
            app.duplicates.selected_count(),
            &fmt_size(app.duplicates.selected_total()),
        ));
        actions.request_clean =
            ui.add_enabled(app.duplicates.can_clean(), egui::Button::new(strings::BTN_DUP_CLEAN)).clicked();
    }
    ui.horizontal(|ui| {
        actions.search = ui.button(strings::BTN_DUP_AGAIN).clicked();
        actions.close = ui.button(strings::BTN_CLOSE).clicked();
    });
}

fn groups_list(ui: &mut egui::Ui, app: &mut MacDirViewsApp) {
    egui::ScrollArea::vertical().max_height(LIST_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
        for (index, group) in app.duplicates.groups.iter_mut().enumerate() {
            let title = strings::dup_group_title(group.rows.len(), &fmt_size(group.size));
            egui::CollapsingHeader::new(title).id_salt(("dup-group", index)).default_open(true).show(ui, |ui| {
                // Una copia non spuntata è bloccata se spuntarla le selezionerebbe tutte.
                let locked_unselected = group.is_last_kept();
                for row in &mut group.rows {
                    let label = format!("{} — {}", row.path.display(), fmt_date(row.modified));
                    ui.add_enabled(row.selected || !locked_unselected, egui::Checkbox::new(&mut row.selected, label));
                }
            });
        }
    });
}

fn done(ui: &mut egui::Ui, app: &MacDirViewsApp, actions: &mut Actions) {
    if let Some(report) = &app.duplicates.report {
        ui.label(strings::duplicates_cleaned(report.moved.len(), &fmt_size(report.freed)));
        if !report.failed.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, strings::DUP_FAILED_HEADER);
            for (path, message) in &report.failed {
                ui.colored_label(Color32::LIGHT_RED, format!("{}: {message}", path.display()));
            }
        }
    }
    ui.horizontal(|ui| {
        actions.search = ui.button(strings::BTN_DUP_AGAIN).clicked();
        actions.close = ui.button(strings::BTN_CLOSE).clicked();
    });
}
