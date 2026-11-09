use eframe::egui::{self, RichText};

use crate::app::filter::{min_size_for_step, AgingFilter, RankEntry, SIZE_STEP_MAX};
use crate::app::MacDirViewsApp;
use crate::strings;
use crate::system::finder;
use crate::utils::format::fmt_size;

const MAX_SKIPPED_SHOWN: usize = 200;

pub fn show(ui: &mut egui::Ui, app: &mut MacDirViewsApp) {
    egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
        ui.heading(strings::PANEL_FILTERS);
        show_filters(ui, app);
        ui.separator();

        let (dirs, files, unused, unused_aging) = match &app.analysis {
            Some(analysis) => (
                analysis.top_dirs.clone(),
                analysis.top_files.clone(),
                analysis.unused.clone(),
                analysis.unused_aging,
            ),
            None => (Vec::new(), Vec::new(), Vec::new(), AgingFilter::Year1),
        };
        if app.is_scanning() && !app.filters.is_active() {
            ui.weak(strings::PANEL_SCANNING_HINT);
        }
        ranking(ui, app, strings::PANEL_TOP_DIRS, &dirs);
        ranking(ui, app, strings::PANEL_TOP_FILES, &files);
        ranking(ui, app, &strings::panel_unused(unused_aging), &unused);
        show_skipped(ui, app);
    });
}

fn show_filters(ui: &mut egui::Ui, app: &mut MacDirViewsApp) {
    let mut changed = false;
    changed |= ui
        .add(egui::TextEdit::singleline(&mut app.filters.text).hint_text(strings::FILTER_SEARCH_HINT).desired_width(f32::INFINITY))
        .changed();

    ui.label(strings::FILTER_MIN_SIZE);
    changed |= ui
        .add(
            egui::Slider::new(&mut app.filters.size_step, 0..=SIZE_STEP_MAX)
                .show_value(true)
                .custom_formatter(|value, _| {
                    let step = value as u32;
                    if step == 0 {
                        strings::FILTER_SIZE_OFF.to_string()
                    } else {
                        fmt_size(min_size_for_step(step))
                    }
                })
                .custom_parser(|_| None),
        )
        .changed();

    ui.horizontal(|ui| {
        ui.label(strings::FILTER_AGE);
        egui::ComboBox::from_id_salt("aging_filter")
            .selected_text(strings::aging_label(app.filters.aging))
            .show_ui(ui, |ui| {
                for option in AgingFilter::ALL {
                    changed |= ui
                        .selectable_value(&mut app.filters.aging, option, strings::aging_label(option))
                        .changed();
                }
            });
    });
    ui.horizontal(|ui| {
        if ui.add_enabled(app.filters.is_active(), egui::Button::new(strings::BTN_RESET)).clicked() {
            app.reset_filters();
        }
        if let Some(analysis) = app.analysis.as_ref().filter(|_| app.filters.is_active()) {
            ui.weak(strings::filter_matches(analysis.matches));
        }
    });
    if changed {
        app.filters_changed();
    }
}

fn ranking(ui: &mut egui::Ui, app: &mut MacDirViewsApp, title: &str, entries: &[RankEntry]) {
    egui::CollapsingHeader::new(RichText::new(title).strong()).id_salt(title).default_open(true).show(ui, |ui| {
        if entries.is_empty() {
            ui.weak(strings::PANEL_EMPTY_LIST);
        }
        for entry in entries {
            let label = format!("{} — {}", entry.name, fmt_size(entry.size));
            let response = ui.add(egui::Button::new(label).frame(false).truncate()).on_hover_text(&entry.path);
            if response.clicked() {
                app.go_to_node(entry.id);
            }
        }
    });
}

fn show_skipped(ui: &mut egui::Ui, app: &mut MacDirViewsApp) {
    let title = strings::panel_skipped(app.skipped.len());
    egui::CollapsingHeader::new(RichText::new(&title).strong()).id_salt("skipped").show(ui, |ui| {
        if app.skipped.is_empty() {
            ui.weak(strings::PANEL_EMPTY_LIST);
        }
        let mut failure = None;
        for dir in app.skipped.iter().take(MAX_SKIPPED_SHOWN) {
            let response = ui
                .add(egui::Button::new(dir.path.display().to_string()).frame(false).truncate())
                .on_hover_text(&dir.reason);
            if response.clicked() {
                if let Err(detail) = finder::reveal_in_file_manager(&dir.path) {
                    failure = Some(strings::err_reveal_failed(&detail));
                }
            }
        }
        if failure.is_some() {
            app.error_message = failure;
        }
    });
}
