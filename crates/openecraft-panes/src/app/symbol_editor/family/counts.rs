//! What the card of a value, a variant or the base form counts (Mock 28, 44; review R60.10), and
//! where the pictures of the cards start and the arrows of a parameter (R36.1).
use super::*;

/// What layer `key` of what is edited holds (Mock 44): its elements (bodies of the 3D model
/// with the value in their condition, elements of the drawing on its layers) and its
/// changes (of bodies and elements); `key` empty: the base form.
pub fn layer_counts(prj: &Project, doc: &Doc, u: Option<&UserSymbol>, key: &str) -> (usize, usize) {
    let mut elements = 0;
    let mut changes = 0;
    if let Doc::Family(k) = doc {
        // Review R60.10: what the value adds, changes or hides, however (a condition, a group, a rule).
        if key.is_empty() {
            // P21: a body hidden with a value or in a variant is still one of the base form.
            let base = bodies::values_for(prj, k, "", &[]);
            elements += bodies::layered(prj, k).iter().filter(|b| openecraft_parts::bodies::present(b, &base)).count();
        } else {
            let e = bodies::effects(prj, k, ("", &[]), key);
            elements += e.iter().filter(|e| **e == bodies::Effect::Added).count();
            changes += e.iter().filter(|e| matches!(e, bodies::Effect::Changed | bodies::Effect::Hidden)).count();
        }
    }
    if let Some(u) = u {
        if key.is_empty() {
            elements += u.prims.len();
        } else {
            for l in u.layers.iter().filter(|l| l.key == key) {
                elements += l.prims.len();
                changes += l.changes.len();
            }
        }
    }
    (elements, changes)
}

/// [`layer_counts`] in words.
/// Whether value `key` changes nothing of the drawings (Mock 32, review R47.25): no
/// element, change or hidden element of its own, no body shown or left out with it.
pub fn without_effect(prj: &Project, doc: &Doc, u: Option<&UserSymbol>, key: &str) -> bool {
    if key.is_empty() || layer_counts(prj, doc, u, key) != (0, 0) {
        return false;
    }
    let names = |when: &[String]| when.iter().any(|t| t.split('|').any(|x| x.trim_start_matches('!') == key));
    let bodies = match doc {
        Doc::Family(k) => bodies::layered(prj, k).iter().any(|b| names(&b.when) || b.changes.iter().any(|c| names(&c.when))),
        _ => false,
    };
    let hides = u.is_some_and(|u| u.layers.iter().any(|l| l.key == key && !l.hides.is_empty()));
    // Review R48 M12: over all views of the family, not the one open; the default of a
    // choice is the base form and needs no effect.
    let elsewhere = match doc {
        Doc::Family(k) => {
            let default = families::options(prj, k).into_iter().find(|(_, o)| o.key == key).is_some_and(|(_, o)| !o.group.is_empty() && families::default_of(prj, k, &o.group) == key);
            let drawn = drawings::Drawing::ALL.iter().filter_map(|w| openecraft_core::families::rules::drawing_view(prj, k, *w)).any(|d| d.layers.iter().any(|l| l.key == key && (!l.prims.is_empty() || !l.pins.is_empty() || !l.hides.is_empty() || !l.changes.is_empty())) || d.layers.iter().any(|l| names(&l.when)));
            let joined = openecraft_core::families::rules::connections_view(prj, k).iter().any(|c| names(&c.when) || c.moved.iter().any(|m| names(&m.when)));
            default || drawn || joined
        }
        _ => false,
    };
    !bodies && !hides && !elsewhere
}

pub fn counts_text((elements, changes): (usize, usize)) -> String {
    // Mock 28, 44: "6 elements · 1 change", one and more each a sentence of its own.
    let e = if elements == 1 { tr("1 element").to_string() } else { tr_fmt!("{} elements", elements) };
    match changes {
        0 => e,
        1 => tr_fmt!("{} · 1 change", e),
        n => tr_fmt!("{} · {} changes", e, n),
    }
}

/// Whether a picture of a card would be empty (review R60.11: an empty picture is not shown; the
/// drawing edited keeps its tile, so that it can be drawn in).
pub fn empty_picture((ghost, own, changed): (&[Prim], &[Prim], &[Prim]), pins: &[(P, String)]) -> bool {
    ghost.is_empty() && own.is_empty() && changed.is_empty() && pins.is_empty()
}

/// Where the pictures of the cards of the parameters start (R36.1), kept for the frame.
pub const PICTURES_LEFT: &str = "symed_pictures_left";

/// Puts the next pictures of a card where those of all cards start (R36.1).
pub fn align_pictures(ui: &mut egui::Ui) {
    if let Some(x) = ui.data(|d| d.get_temp::<f32>(egui::Id::unique(PICTURES_LEFT))) {
        let gap = x - ui.cursor().min.x;
        if gap > 0.0 {
            ui.add_space(gap);
        }
    }
}

/// The arrows of the parameter of value `n` (`key`) of `os`: up and down among the
/// parameters with all its values (R36.1), in a layout from right to left.
pub fn parameter_arrows(ui: &mut egui::Ui, os: &[Member], n: usize, key: &str, edits: &mut Vec<Edit>) {
    if ui.add_enabled(can_move_parameter(os, n, false), egui::Button::new("⏷")).on_hover_text(tr("Move the parameter down with all its values")).clicked() {
        edits.push(Edit::MoveParameter(key.to_string(), false));
    }
    if ui.add_enabled(can_move_parameter(os, n, true), egui::Button::new("⏶")).on_hover_text(tr("Move the parameter up with all its values: it wins over those below where they change the same")).clicked() {
        edits.push(Edit::MoveParameter(key.to_string(), true));
    }
}
