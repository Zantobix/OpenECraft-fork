//! Several elements lined up and spaced (G6, upstream #1434) and the arrow at the edge of the
//! canvas to a selection outside the view (O12, concept 0.7).

use super::*;

/// The ways to line up several elements (G6, upstream #1434): to the edges or the middle of the
/// one chosen first.
pub const ALIGNS: [(symlib::Align, &str); 6] = [
    (symlib::Align::Left, tr_const!("Left edges")),
    (symlib::Align::Right, tr_const!("Right edges")),
    (symlib::Align::Top, tr_const!("Top edges")),
    (symlib::Align::Bottom, tr_const!("Bottom edges")),
    (symlib::Align::HCentre, tr_const!("Centre on vertical axis")),
    (symlib::Align::VCentre, tr_const!("Centre on horizontal axis")),
];

/// The ways to space three or more elements evenly (G6): by their gaps or by their middles,
/// across or down.
pub const DISTRIBUTES: [(bool, bool, &str); 4] = [
    (false, false, tr_const!("Equal gaps horizontally")),
    (true, false, tr_const!("Equal gaps vertically")),
    (false, true, tr_const!("Equal centre distances horizontally")),
    (true, true, tr_const!("Equal centre distances vertically")),
];

/// Lines up the selection as `how` says, the one chosen first staying where it is (G6).
pub fn align_selection(se: &SymbolEditor, u: &mut UserSymbol, how: symlib::Align) {
    symlib::align(u, &se.selection(), how);
}

/// Spaces the selection evenly (G6): `vertical` down, else across; `centres` by the middles.
pub fn distribute_selection(se: &SymbolEditor, u: &mut UserSymbol, vertical: bool, centres: bool) {
    let sel = se.selection();
    if centres { symlib::distribute_centres(u, &sel, vertical) } else { symlib::distribute(u, &sel, vertical) }
}

/// The submenus Align (two or more chosen) and Distribute (three or more) of the menu of the
/// drawing area; whether one of their rows was clicked.
pub fn align_menus(ui: &mut egui::Ui, se: &SymbolEditor, u: &mut UserSymbol) -> bool {
    let n = se.selection().len();
    let mut done = false;
    ui.add_enabled_ui(n > 1, |ui| ui.menu_button(tr("Align"), |ui| {
        ui.weak(tr("To the element selected first"));
        for (how, label) in ALIGNS {
            if ui.button(tr(label)).clicked() {
                align_selection(se, u, how);
                done = true;
            }
        }
    }));
    ui.add_enabled_ui(n > 2, |ui| ui.menu_button(tr("Distribute"), |ui| {
        for (vertical, centres, label) in DISTRIBUTES {
            if ui.button(tr(label)).clicked() {
                distribute_selection(se, u, vertical, centres);
                done = true;
            }
        }
    }));
    done
}

/// O12: where the selection (`frame`, on the screen) lies outside the canvas `rect`: the
/// point at the edge of the canvas towards it and the direction it is in.
pub fn edge_arrow(rect: egui::Rect, frame: egui::Rect) -> Option<(Pos2, egui::Vec2)> {
    if rect.intersects(frame) {
        return None;
    }
    let c = rect.center();
    let dir = (frame.center() - c).normalized();
    let inner = rect.shrink(14.0);
    let t = |d: f32, lo: f32, hi: f32, at: f32| if d > 1e-6 { (hi - at) / d } else if d < -1e-6 { (lo - at) / d } else { f32::INFINITY };
    let k = t(dir.x, inner.left(), inner.right(), c.x).min(t(dir.y, inner.top(), inner.bottom(), c.y));
    k.is_finite().then(|| (c + dir * k, dir))
}

/// O12: draws the arrow at the edge of the canvas of `resp` to the selection outside it; a click
/// on it brings the selection into view. Whether the click was on the arrow.
pub fn edge_arrow_ui(ui: &egui::Ui, se: &mut SymbolEditor, u: &UserSymbol, (resp, painter, pal): (&egui::Response, &egui::Painter, &Palette), to_screen: impl Fn(P) -> Pos2) -> bool {
    let rect = resp.rect;
    let arrow = selection_frame(se, u).and_then(|r| edge_arrow(rect, egui::Rect::from_two_pos(to_screen(r.min), to_screen(r.max))).map(|a| (a, r)));
    let on_arrow = arrow.is_some_and(|((at, _), _)| resp.clicked_by(PointerButton::Primary) && resp.interact_pointer_pos().is_some_and(|s| s.distance(at) < 16.0));
    if let (true, Some((_, r))) = (on_arrow, arrow) {
        se.pan = family::structure::pan_to(rect, se.zoom, se.pan, family::structure::Reveal { min: r.min, max: r.max });
    }
    if let Some(((at, dir), _)) = arrow.filter(|_| !on_arrow) {
        let side = vec2(-dir.y, dir.x) * 7.0;
        painter.add(egui::Shape::convex_polygon(vec![at + dir * 10.0, at - dir * 4.0 + side, at - dir * 4.0 - side], pal.selected, Stroke::NONE));
        if resp.hover_pos().is_some_and(|s| s.distance(at) < 16.0) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    on_arrow
}
