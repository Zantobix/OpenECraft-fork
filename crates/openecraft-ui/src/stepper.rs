//! A whole number between a smallest and a largest one with small up and down arrows
//! beside it (review R33.1): the number of outlets of a socket outlet. Dragged it changes
//! slowly (one step for some 40 points), so that it does not jump to the largest one.

use crate::icons::{self, Icon};

/// How much a dragged number changes per point.
pub const DRAG_SPEED: f64 = 0.025;

/// `n` one step up (`up`) or down, kept between `min` and `max`.
pub fn step(n: u32, (min, max): (u32, u32), up: bool) -> u32 {
    let n = if up { n.saturating_add(1) } else { n.saturating_sub(1) };
    n.clamp(min, max.max(min))
}

/// The field of `n` with its arrows; whether it changed.
pub fn number(ui: &mut egui::Ui, n: &mut u32, (min, max): (u32, u32)) -> bool {
    let before = *n;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.add(egui::DragValue::new(n).range(min..=max.max(min)).clamp_existing_to_range(false).speed(DRAG_SPEED));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let size = egui::vec2(14.0, 9.0);
            for (up, icon) in [(true, Icon::ChevronUp), (false, Icon::ChevronDown)] {
                let can = if up { *n < max } else { *n > min };
                let (rect, resp) = ui.allocate_exact_size(size, if can { egui::Sense::click() } else { egui::Sense::hover() });
                let colour = if !can { ui.visuals().weak_text_color() } else if resp.hovered() { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
                if resp.hovered() && can {
                    ui.painter().rect_filled(rect, 2.0, ui.visuals().widgets.hovered.weak_bg_fill);
                }
                icons::paint(ui.painter(), rect, icon, colour);
                if resp.clicked() {
                    *n = step(*n, (min, max), up);
                }
            }
        });
    });
    *n != before
}

#[cfg(test)]
mod tests;
