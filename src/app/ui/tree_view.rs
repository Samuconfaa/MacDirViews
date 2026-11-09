use eframe::egui::{self, Align2, Color32, FontId, Sense, Stroke};

use crate::app::ui::folder_menu;
use crate::app::{MacDirViewsApp, Selection};
use crate::utils::format::fmt_size;

const INDENT: f32 = 16.0;
const TOGGLE_WIDTH: f32 = 16.0;
const SIZE_COLUMN: f32 = 72.0;

/// Azione scelta in una riga, applicata dopo il disegno: cambiare le righe mentre si scorrono
/// invaliderebbe gli indici.
enum RowAction {
    Toggle(u32),
    Enter(u32),
}

pub fn show(ui: &mut egui::Ui, app: &mut MacDirViewsApp) {
    let row_height = ui.text_style_height(&egui::TextStyle::Body) + 6.0;
    let mut action = None;
    egui::ScrollArea::vertical().auto_shrink([false; 2]).show_rows(
        ui,
        row_height,
        app.tree_rows.len(),
        |ui, range| {
            for index in range {
                let row = app.tree_rows[index].clone();
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(ui.available_width(), row_height), Sense::click());
                let painter = ui.painter_at(rect);
                let selected = app.selected == Some(Selection::Node(row.id));
                if selected {
                    painter.rect_filled(rect, 2.0, ui.visuals().selection.bg_fill);
                } else if response.hovered() {
                    painter.rect_filled(rect, 2.0, ui.visuals().widgets.hovered.weak_bg_fill);
                }

                let [r, g, b] = row.color;
                let bar_area = egui::Rect::from_min_max(
                    egui::pos2(rect.min.x, rect.max.y - 4.0),
                    egui::pos2(rect.max.x, rect.max.y - 1.0),
                );
                let bar = egui::Rect::from_min_size(
                    bar_area.min,
                    egui::vec2(bar_area.width() * row.fraction.clamp(0.0, 1.0), bar_area.height()),
                );
                painter.rect_filled(bar, 1.0, Color32::from_rgb(r, g, b));

                let x = rect.min.x + row.depth as f32 * INDENT;
                let toggle_rect = egui::Rect::from_min_size(
                    egui::pos2(x, rect.min.y),
                    egui::vec2(TOGGLE_WIDTH, row_height),
                );
                if row.expandable {
                    let c = toggle_rect.center();
                    let points = if row.expanded {
                        vec![c + egui::vec2(-4.0, -2.0), c + egui::vec2(4.0, -2.0), c + egui::vec2(0.0, 3.0)]
                    } else {
                        vec![c + egui::vec2(-2.0, -4.0), c + egui::vec2(-2.0, 4.0), c + egui::vec2(3.0, 0.0)]
                    };
                    painter.add(egui::Shape::convex_polygon(
                        points,
                        ui.visuals().text_color(),
                        Stroke::NONE,
                    ));
                }
                let size_text = fmt_size(row.size);
                painter.text(
                    egui::pos2(rect.max.x - 6.0, rect.min.y + 3.0),
                    Align2::RIGHT_TOP,
                    &size_text,
                    FontId::proportional(13.0),
                    ui.visuals().weak_text_color(),
                );
                let label_rect = egui::Rect::from_min_max(
                    egui::pos2(x + TOGGLE_WIDTH, rect.min.y),
                    egui::pos2((rect.max.x - SIZE_COLUMN).max(x + TOGGLE_WIDTH), rect.max.y),
                );
                painter.with_clip_rect(label_rect).text(
                    egui::pos2(label_rect.min.x, rect.min.y + 3.0),
                    Align2::LEFT_TOP,
                    &row.name,
                    FontId::proportional(13.0),
                    ui.visuals().text_color(),
                );
                if selected {
                    painter.rect_stroke(rect.shrink(0.5), 2.0, Stroke::new(1.0_f32, ui.visuals().selection.stroke.color));
                }

                let pointer = response.interact_pointer_pos();
                let on_toggle = row.expandable && pointer.is_some_and(|pos| toggle_rect.contains(pos));
                if response.double_clicked() && row.is_dir && !on_toggle {
                    action = Some(RowAction::Enter(row.id));
                } else if response.clicked() {
                    if on_toggle {
                        action = Some(RowAction::Toggle(row.id));
                    } else {
                        app.selected = Some(Selection::Node(row.id));
                    }
                }
                if response.secondary_clicked() {
                    app.selected = Some(Selection::Node(row.id));
                }
                response.context_menu(|ui| folder_menu::show(ui, app));
            }
        },
    );
    match action {
        Some(RowAction::Toggle(id)) => app.toggle_expanded(id),
        Some(RowAction::Enter(id)) => app.navigate_to(id),
        None => {}
    }
}
