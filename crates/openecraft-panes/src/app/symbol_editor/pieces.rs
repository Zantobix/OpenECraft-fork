//! A further piece dragged in 2D (A-R54.V.4, rollback check of test version 4 (8)): the step of
//! what it repeats follows the pointer, after the one rule of
//! [`openecraft_parts::repeat::dragged_step`] that 3D takes too.
use super::*;
use openecraft_core::symbols::layers as lay;
use super::family::bodies;

/// Where a drag in 2D leaves the step of a connection repeated per piece with a 2D step of its own
/// (R52.4), by the name of its point, for the editor to make it an edit of the connection
/// (`family::requests`): the family keeps it and the drawing follows.
pub const CONNECTION_STEP: &str = "symed_piece_connection_step";

/// A drag of a further piece while it goes on: what the piece repeats, the step it began with and
/// where it began (mm).
#[derive(Clone, Copy, Debug)]
struct PieceDrag {
    src: lay::FurtherSource,
    start: P,
    from: P,
}

/// Handles a drag that begins on a further piece of the context `under` of drawing `u` (not on
/// an element of its own): the step of what the piece repeats follows the pointer, rounded to
/// the step of the editor; letting go says the new step. Gives whether such a drag goes on, so
/// that the other tools leave the pointer alone (no band, no moving of what is chosen).
pub fn dragged(ui: &egui::Ui, se: &SymbolEditor, u: &mut UserSymbol, under: &[Prim], resp: &egui::Response, to_mm: impl Fn(Pos2) -> P) -> bool {
    let id = egui::Id::unique("symed_piece_drag");
    let mut drag: Option<PieceDrag> = ui.data(|d| d.get_temp(id));
    if resp.drag_started_by(PointerButton::Primary) {
        drag = ui.input(|i| i.pointer.press_origin()).map(&to_mm).and_then(|q| started(se, u, under, q));
    }
    let Some(d) = drag else { return false };
    let mut step = d.start;
    if let Some(now) = ui.input(|i| i.pointer.interact_pos()).map(&to_mm) {
        let s = openecraft_parts::repeat::dragged_step([d.start.x, d.start.y, 0.0], [now.x - d.from.x, now.y - d.from.y, 0.0], d.src.piece, Some(se.step()));
        step = p(s[0], s[1]);
        if lay::piece_step(&u.layers, d.src) != Some(step) {
            lay::set_piece_step(&mut u.layers, d.src, step);
            if let Some(x) = u.layers[d.src.layer].pins.get(d.src.index).filter(|x| d.src.pin && x.step.is_some()) {
                ui.data_mut(|m| m.insert_temp(egui::Id::unique(CONNECTION_STEP), (x.label.clone(), step)));
            }
        }
    }
    if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
        ui.data_mut(|m| m.remove::<PieceDrag>(id));
        super::family::toast(ui.ctx(), tr_fmt!("Step of the copies: {} mm, {} mm (piece {} dragged)", step.x, step.y, d.src.piece), true);
    } else {
        ui.data_mut(|m| m.insert_temp(id, d));
    }
    true
}

/// The drag that begins at `q` (mm) on a further piece of `under`, with the step of what it
/// repeats; `None` on an element of `u` itself, on another grey element or on the first piece.
fn started(se: &SymbolEditor, u: &UserSymbol, under: &[Prim], q: P) -> Option<PieceDrag> {
    let (_, key, hit, piece) = under_hit(se, u, under, q).filter(|(.., piece)| *piece > 1)?;
    let layer = u.layers.iter().position(|l| l.key == key && l.repeat.is_some())?;
    let (pin, index) = match hit {
        Hit::Pin(k) => (true, k),
        Hit::Prim(k) => (false, k),
    };
    let src = lay::FurtherSource { layer, pin, index, piece };
    Some(PieceDrag { src, start: lay::piece_step(&u.layers, src)?, from: q })
}

/// The element of the context `under` at `q` (mm) that is chosen on its layer
/// ([`SymbolEditor::count_under`]: the layers of the number, the further pieces, the grey elements
/// of the values shown; review R41.4), unless an element of `u` itself is there: where it is in
/// `under`, its layer, what it is there and its piece. A click and a drag find it alike.
pub fn under_hit(se: &SymbolEditor, u: &UserSymbol, under: &[Prim], q: P) -> Option<(usize, String, Hit, usize)> {
    if se.count_under.is_empty() || super::hit_seen(se, u, q, 6.0 / se.zoom).is_some() {
        return None;
    }
    let tol = 6.0 / se.zoom;
    let grey = UserSymbol { prims: se.count_under.iter().filter_map(|(i, ..)| under.get(*i).cloned()).collect(), ..Default::default() };
    // The ring of a connection point is taken inside too, as an own point is (P19b mouse check).
    let ring = || se.count_under.iter().position(|(i, _, hit, _)| matches!(hit, Hit::Pin(_)) && matches!(under.get(*i), Some(Prim::Circle { c, r, .. }) if c.dist(q) <= r + tol));
    let i = match symlib::hit(&grey, q, tol) {
        Some(Hit::Prim(i)) => i,
        _ => ring()?,
    };
    se.count_under.get(i).cloned()
}

/// The boxes of the further pieces of body `i` of family `key` (piece 2 first) in the coordinates
/// of the view, as [`bodies::chosen_box`] gives that of the first: where a drag takes the step
/// (A-R54.V.4, 3D as 2D); none for a body drawn once.
pub fn piece_boxes(prj: &Project, key: &str, (look, shown): (&str, &[String]), (row, i): (&family::Row, usize)) -> Vec<([f32; 3], [f32; 3])> {
    let Some((lo, hi)) = bodies::chosen_box(prj, key, (look, shown), (row, i)) else { return Vec::new() };
    let all = bodies::layered(prj, key);
    let Some(b) = all.get(i).filter(|b| !b.repeat.trim().is_empty()) else { return Vec::new() };
    let values = bodies::values_for(prj, key, look, shown);
    let step = b.step_in(&values, openecraft_parts::bodies::piece_size(&all, &values));
    let n = openecraft_parts::bodies::number(&b.repeat, &values).round().max(1.0) as usize;
    (1..n).map(|k| (std::array::from_fn(|a| lo[a] + step[a] * k as f32), std::array::from_fn(|a| hi[a] + step[a] * k as f32))).collect()
}

/// The edit when further piece `piece` of body `i` of family `key` is dragged by `by` (mm) in 3D:
/// its step after the rule of 2D ([`openecraft_parts::repeat::dragged_step`], to 1 mm), through the
/// one way of its properties (`families::values`, the value edited of `row` as for its other
/// fields); `start` keeps the step the drag began with and is cleared when it ends (`going` false).
pub fn body_step(prj: &Project, key: &str, (look, shown): (&str, &[String]), (row, i, piece): (&family::Row, usize, usize), by: [f32; 3], start: &mut Option<[f32; 3]>, going: bool) -> Option<family::Edit> {
    let all = bodies::layered(prj, key);
    let b = all.get(i)?;
    let values = bodies::values_for(prj, key, look, shown);
    let now = b.step_in(&values, openecraft_parts::bodies::piece_size(&all, &values));
    let from = *start.get_or_insert(now);
    if !going {
        *start = None;
    }
    let step = openecraft_parts::repeat::dragged_step(from, by, piece, Some(1.0));
    let when = openecraft_core::families::values::context_of(prj, key, &bodies::condition_of_row(row));
    (step != now).then(|| family::Edit::Property(openecraft_core::families::rules::body_target(i), openecraft_parts::rules::STEP.to_string(), format!("{}; {}; {}", step[0], step[1], step[2]), when))
}

/// A drag started on a grey element (review P21: a real edit, as a field or a double click): it becomes
/// a change of the value or variant edited and is moved at once, chosen from the next frame on.
pub fn ghost_dragged(ui: &egui::Ui, se: &mut SymbolEditor, under: &[Prim], resp: &egui::Response, (to_mm, ghosts): (impl Fn(Pos2) -> P, Option<&mut Ghosts>)) {
    let (Some(g), Some(q), true) = (ghosts, ui.input(|i| i.pointer.press_origin()).map(to_mm), resp.drag_started_by(PointerButton::Primary) && se.band.is_some()) else { return };
    let grey = UserSymbol { prims: under[..g.sources.len().min(under.len())].to_vec(), ..Default::default() };
    if let Some(e) = symlib::hit(&grey, q, 6.0 / se.zoom).and_then(|h| if let Hit::Prim(i) = h { g.sources.get(i).cloned().flatten() } else { None }) {
        *g.asked = Some((e, true));
        (se.band, se.ghost_pick, se.drag) = (None, None, Some(symlib::snap(q, se.step())));
    }
}

#[cfg(test)]
mod tests;