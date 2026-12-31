//! The breaks between the parts of the properties window.

use super::*;

/// A clear break between the parts of the properties window: a strong line.
pub fn section(ui: &mut egui::Ui) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, ui.visuals().widgets.noninteractive.fg_stroke.color.gamma_multiply(0.5));
    ui.add_space(6.0);
}

/// A light break inside one part (between the drawings of *Inherits from*): a thin
/// dashed line, set in from the left.
pub fn subsection(ui: &mut egui::Ui) {
    ui.add_space(2.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    let stroke = Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color);
    let y = rect.center().y;
    ui.painter().extend(egui::Shape::dashed_line(&[egui::pos2(rect.left() + 12.0, y), egui::pos2(rect.right(), y)], stroke, 4.0, 3.0));
    ui.add_space(2.0);
}
