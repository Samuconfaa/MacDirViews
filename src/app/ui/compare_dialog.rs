use eframe::egui::{self, Align2, Color32};

use crate::app::archive::{ChangeFilter, ComparePhase};
use crate::app::MacDirViewsApp;
use crate::scanner::compare::{Change, ChangeKind};
use crate::strings;
use crate::utils::format::fmt_size;

const LIST_HEIGHT: f32 = 340.0;
const MAX_ROWS: usize = 500;

#[derive(Default)]
struct Actions {
    run: bool,
    close: bool,
    export: bool,
}

fn kind_label(kind: ChangeKind) -> &'static str {
    match kind {
        ChangeKind::New => strings::CMP_KIND_NEW,
        ChangeKind::Removed => strings::CMP_KIND_REMOVED,
        ChangeKind::Grown => strings::CMP_KIND_GROWN,
        ChangeKind::Shrunk => strings::CMP_KIND_SHRUNK,
    }
}

fn kind_color(kind: ChangeKind) -> Color32 {
    match kind {
        ChangeKind::New | ChangeKind::Grown => Color32::LIGHT_RED,
        ChangeKind::Removed | ChangeKind::Shrunk => Color32::LIGHT_GREEN,
    }
}

fn fmt_delta(delta: i64) -> String {
    let sign = if delta < 0 { "−" } else { "+" };
    format!("{sign}{}", fmt_size(delta.unsigned_abs()))
}

/// Dialog del confronto tra due scansioni: scelta, avanzamento ed elenco delle differenze.
pub fn show(ctx: &egui::Context, app: &mut MacDirViewsApp) {
    if app.archive.compare.phase == ComparePhase::Closed {
        return;
    }
    let mut actions = Actions::default();
    egui::Window::new(strings::CMP_TITLE)
        .collapsible(false)
        .resizable(true)
        .default_width(640.0)
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| match app.archive.compare.phase {
            ComparePhase::Choose => choose(ui, app, &mut actions),
            ComparePhase::Computing => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(strings::CMP_COMPUTING);
                });
            }
            ComparePhase::Result => result(ui, app, &mut actions),
            ComparePhase::Closed => {}
        });
    if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        actions.close = true;
    }
    if actions.run {
        app.run_compare();
    }
    if actions.export {
        app.export_changes();
    }
    if actions.close {
        app.close_compare();
    }
}

fn pick(ui: &mut egui::Ui, label: &str, id: &str, current: &mut usize, labels: &[String]) {
    ui.horizontal(|ui| {
        ui.label(label);
        let selected = labels.get(*current).map_or("", String::as_str);
        egui::ComboBox::from_id_salt(id).selected_text(selected).width(360.0).show_ui(ui, |ui| {
            for (index, text) in labels.iter().enumerate() {
                ui.selectable_value(current, index, text);
            }
        });
    });
}

fn choose(ui: &mut egui::Ui, app: &mut MacDirViewsApp, actions: &mut Actions) {
    ui.label(strings::CMP_INTRO);
    let compare = &mut app.archive.compare;
    let labels: Vec<String> = compare.sources.iter().map(|source| source.label()).collect();
    if labels.len() < 2 {
        ui.colored_label(Color32::YELLOW, strings::CMP_NEED_TWO);
    } else {
        ui.add_space(6.0);
        pick(ui, strings::CMP_BEFORE, "cmp-before", &mut compare.before, &labels);
        pick(ui, strings::CMP_AFTER, "cmp-after", &mut compare.after, &labels);
    }
    if let Some(message) = &compare.error {
        ui.colored_label(Color32::LIGHT_RED, message);
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        actions.run = ui.add_enabled(labels.len() >= 2, egui::Button::new(strings::BTN_COMPARE_RUN)).clicked();
        actions.close = ui.button(strings::BTN_CLOSE).clicked();
    });
}

fn matches(filter: ChangeFilter, change: &Change) -> bool {
    match filter {
        ChangeFilter::All => true,
        ChangeFilter::Kind(kind) => change.kind == kind,
    }
}

fn result(ui: &mut egui::Ui, app: &mut MacDirViewsApp, actions: &mut Actions) {
    let compare = &mut app.archive.compare;
    let Some(comparison) = &compare.result else {
        return;
    };
    let delta = comparison.new_total as i64 - comparison.old_total as i64;
    ui.label(strings::cmp_totals(&fmt_size(comparison.old_total), &fmt_size(comparison.new_total), &fmt_delta(delta)));
    if comparison.changes.is_empty() {
        ui.label(strings::CMP_NONE);
    } else {
        ui.horizontal_wrapped(|ui| {
            let filters = [
                (ChangeFilter::All, strings::CMP_FILTER_ALL, comparison.changes.len()),
                (ChangeFilter::Kind(ChangeKind::New), strings::CMP_FILTER_NEW, comparison.count(ChangeKind::New)),
                (ChangeFilter::Kind(ChangeKind::Removed), strings::CMP_FILTER_REMOVED, comparison.count(ChangeKind::Removed)),
                (ChangeFilter::Kind(ChangeKind::Grown), strings::CMP_FILTER_GROWN, comparison.count(ChangeKind::Grown)),
                (ChangeFilter::Kind(ChangeKind::Shrunk), strings::CMP_FILTER_SHRUNK, comparison.count(ChangeKind::Shrunk)),
            ];
            for (filter, label, count) in filters {
                ui.selectable_value(&mut compare.filter, filter, format!("{label} ({count})"));
            }
        });
        let filtered: Vec<&Change> = comparison.changes.iter().filter(|change| matches(compare.filter, change)).collect();
        egui::ScrollArea::vertical().max_height(LIST_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
            for change in filtered.iter().take(MAX_ROWS) {
                ui.horizontal(|ui| {
                    ui.colored_label(kind_color(change.kind), kind_label(change.kind));
                    ui.colored_label(kind_color(change.kind), fmt_delta(change.delta()));
                    ui.label(&change.path).on_hover_text(format!(
                        "{} → {}",
                        fmt_size(change.old_size),
                        fmt_size(change.new_size)
                    ));
                });
            }
        });
        if filtered.len() > MAX_ROWS {
            ui.weak(strings::cmp_truncated(MAX_ROWS, filtered.len()));
        }
    }
    if let Some(message) = &compare.error {
        ui.colored_label(Color32::LIGHT_RED, message);
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        actions.export = ui
            .add_enabled(!comparison.changes.is_empty(), egui::Button::new(strings::BTN_EXPORT_CHANGES))
            .clicked();
        if ui.button(strings::BTN_COMPARE_RUN).clicked() {
            compare.phase = ComparePhase::Choose;
        }
        actions.close = ui.button(strings::BTN_CLOSE).clicked();
    });
}
