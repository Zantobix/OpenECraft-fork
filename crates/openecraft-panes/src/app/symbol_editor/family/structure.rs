//! The structure of a drawing and of the 3D model (building block B11 of the unification): one
//! list for 2D and 3D, built the same way. It shows the stack of the view top first (B7.1: what
//! lies over the others first, the base form at the bottom), so that a body that cuts away cuts
//! what is listed under it (R53.13); its sections and groups fold away by their head (B7.2,
//! R53.12); the row of what is chosen is scrolled into view, and an element chosen in the list
//! is brought into view on the drawing area (B11.2, R53.8).

use egui::{RichText, Sense};
use openecraft_ui::icons::{self, Icon};

/// The rows `list` (places in the stack) in the order the structure shows them: top of the
/// stack first.
pub fn stack_order(list: &mut [usize]) {
    list.sort_unstable_by(|a, b| b.cmp(a));
}

/// Sections of rows (each with its places in the stack) in the order the structure shows them:
/// each section in [`stack_order`], the section with the highest element first; empty sections
/// (a group without elements yet) after them, in their order.
pub fn sections_in_stack_order<T>(sections: &mut Vec<T>, rows: impl Fn(&mut T) -> &mut Vec<usize>) {
    let mut keyed: Vec<(i64, usize, T)> = sections
        .drain(..)
        .enumerate()
        .map(|(n, mut s)| {
            stack_order(rows(&mut s));
            (rows(&mut s).first().map_or(-1, |i| *i as i64), n, s)
        })
        .collect();
    keyed.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    sections.extend(keyed.into_iter().map(|(_, _, s)| s));
}

/// Whether section `key` of list `list` is folded away.
pub fn folded(ui: &egui::Ui, list: &str, key: &str) -> bool {
    ui.data(|d| d.get_temp::<bool>(egui::Id::unique((list, "folded", key)))).unwrap_or(false)
}

/// Opens section `key` of list `list` again (what is chosen in it on the drawing area is shown).
pub fn unfold(ui: &egui::Ui, list: &str, key: &str) {
    ui.data_mut(|d| d.insert_temp(egui::Id::unique((list, "folded", key)), false));
}

/// The head of section or group `key` of list `list`: an arrow that folds it away and opens it
/// again, then `title` (its response: chosen by a click, its menu by a right click). Gives the
/// response of the title and whether the section is open.
pub fn head(ui: &mut egui::Ui, list: &str, key: &str, title: RichText, add_title: impl FnOnce(&mut egui::Ui, RichText) -> egui::Response) -> (egui::Response, bool) {
    let id = egui::Id::unique((list, "folded", key));
    let mut shut = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let r = ui.horizontal(|ui| {
        let (rect, arrow) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::click());
        icons::paint(ui.painter(), rect, if shut { Icon::ChevronRight } else { Icon::ChevronDown }, if arrow.hovered() { ui.visuals().strong_text_color() } else { ui.visuals().text_color() });
        if arrow.on_hover_text(if shut { openecraft_i18n::tr("Open the group") } else { openecraft_i18n::tr("Fold the group away") }).clicked() {
            shut = !shut;
        }
        add_title(ui, title)
    });
    ui.data_mut(|d| d.insert_temp(id, shut));
    (r.inner, !shut)
}

/// The bounds of what was chosen in the list, to be brought into view on the drawing area
/// (in mm of the drawing).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reveal {
    pub min: openecraft_core::geom::P,
    pub max: openecraft_core::geom::P,
}

/// The pan of a drawing area `rect` (zoom `zoom`, pan `pan`) that brings `r` into view: the same
/// pan where it is seen already, else one that puts it in the middle (B11.2).
pub fn pan_to(rect: egui::Rect, zoom: f32, pan: egui::Vec2, r: Reveal) -> egui::Vec2 {
    let origin = rect.center() + pan;
    let at = |q: openecraft_core::geom::P| egui::pos2(origin.x + q.x * zoom, origin.y + q.y * zoom);
    let seen = rect.shrink(16.0);
    if seen.contains(at(r.min)) && seen.contains(at(r.max)) {
        return pan;
    }
    let mid = egui::vec2((r.min.x + r.max.x) * 0.5, (r.min.y + r.max.y) * 0.5);
    -mid * zoom
}

#[cfg(test)]
mod tests;
