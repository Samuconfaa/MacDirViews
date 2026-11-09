use eframe::egui::{self, Align2, Color32, FontId, Sense, Stroke};

use crate::app::block::{Rect, TreemapItem};
use crate::app::squarify::squarify;
use crate::app::ui::{folder_menu, tree_view};
use crate::app::{MacDirViewsApp, Selection, ViewMode};
use crate::strings;
use crate::utils::format::fmt_size;

const MIN_LABEL_WIDTH: f32 = 70.0;
const MIN_LABEL_HEIGHT: f32 = 28.0;
const MIN_SIZE_LINE_HEIGHT: f32 = 46.0;

pub fn show(ui: &mut egui::Ui, app: &mut MacDirViewsApp) {
    if app.has_data {
        match app.view_mode {
            ViewMode::Treemap => show_treemap(ui, app),
            ViewMode::Tree => tree_view::show(ui, app),
            ViewMode::Split => {
                ui.columns(2, |columns| {
                    show_treemap(&mut columns[0], app);
                    tree_view::show(&mut columns[1], app);
                });
            }
        }
    } else if app.no_filter_match {
        message(ui, strings::NO_FILTER_MATCH, false);
    } else if app.is_scanning() {
        message(ui, &app.status, true);
    } else if app.is_empty {
        message(ui, strings::EMPTY_FOLDER, false);
    } else {
        message(ui, strings::EMPTY_PROMPT, false);
    }
}

fn message(ui: &mut egui::Ui, text: &str, spinner: bool) {
    ui.centered_and_justified(|ui| {
        ui.vertical_centered(|ui| {
            if spinner {
                ui.spinner();
            }
            ui.label(text);
        });
    });
}

fn selection_for(item: &TreemapItem) -> Selection {
    item.id.map_or(Selection::Others, Selection::Node)
}

fn show_treemap(ui: &mut egui::Ui, app: &mut MacDirViewsApp) {
    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click());
    let area = response.rect;
    let layout_items: Vec<(u32, u64)> =
        app.items.iter().enumerate().map(|(index, item)| (index as u32, item.size)).collect();
    let bounds = Rect::new(area.min.x as f64, area.min.y as f64, area.width() as f64, area.height() as f64);
    let blocks = squarify(&layout_items, bounds);

    let screen_rect = |rect: &Rect| {
        egui::Rect::from_min_size(
            egui::pos2(rect.x as f32, rect.y as f32),
            egui::vec2(rect.w as f32, rect.h as f32),
        )
    };
    let block_at = |pos: egui::Pos2| blocks.iter().find(|block| screen_rect(&block.rect).contains(pos));

    if response.double_clicked() {
        let target = response.interact_pointer_pos().and_then(block_at).and_then(|block| {
            let item = &app.items[block.id as usize];
            item.id.filter(|_| item.is_dir)
        });
        if let Some(id) = target {
            app.navigate_to(id);
            ui.ctx().request_repaint();
            return;
        }
    }
    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            app.selected = block_at(pos).map(|block| selection_for(&app.items[block.id as usize]));
        }
    }
    if response.secondary_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            app.selected = block_at(pos).map(|block| selection_for(&app.items[block.id as usize]));
        }
    }
    let hover_text = response.hover_pos().and_then(block_at).map(|block| {
        let item = &app.items[block.id as usize];
        format!("{}\n{}", item.name, fmt_size(item.size))
    });

    let selected = app.selected;
    for block in &blocks {
        let item = &app.items[block.id as usize];
        let cell = screen_rect(&block.rect).shrink(0.5);
        let [r, g, b] = item.color;
        painter.rect_filled(cell, 2.0, Color32::from_rgb(r, g, b));
        if selected == Some(selection_for(item)) {
            painter.rect_stroke(cell.shrink(1.0), 2.0, Stroke::new(2.0_f32, Color32::WHITE));
        }
        if cell.width() >= MIN_LABEL_WIDTH && cell.height() >= MIN_LABEL_HEIGHT {
            let clipped = painter.with_clip_rect(cell);
            let origin = cell.min + egui::vec2(5.0, 4.0);
            clipped.text(origin, Align2::LEFT_TOP, &item.name, FontId::proportional(13.0), Color32::WHITE);
            if cell.height() >= MIN_SIZE_LINE_HEIGHT {
                clipped.text(
                    origin + egui::vec2(0.0, 16.0),
                    Align2::LEFT_TOP,
                    fmt_size(item.size),
                    FontId::proportional(11.0),
                    Color32::from_white_alpha(200),
                );
            }
        }
    }
    response.context_menu(|ui| folder_menu::show(ui, app));
    if let Some(text) = hover_text {
        response.on_hover_text(text);
    }
}
