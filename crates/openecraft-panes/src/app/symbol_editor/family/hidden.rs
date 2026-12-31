//! Where an element is hidden (review R61.8): in its properties at every level, 2D and 3D the
//! same, the values and variants that hide it with the way to each and "Show there again"; a
//! hiding is shown once, here, not again as a condition.

use super::*;
use openecraft_core::families::rules::Target;

/// A value or variant an element is hidden in (review R61.8): its name and the row that edits it.
#[derive(Clone, Debug, PartialEq)]
pub struct Hidden {
    pub name: String,
    pub row: crate::app::symbol_editor::Row,
}

/// The block "Hidden in" of the properties of an element (review R61.8: in every level, 2D and
/// 3D the same): each value or variant that hides it, its name a link to it (the editor goes
/// there, `ROW_REQUEST`), and "Show there again". Gives the place in `list` to show again.
pub fn hidden_in(ui: &mut egui::Ui, list: &[Hidden]) -> Option<usize> {
    if list.is_empty() {
        return None;
    }
    let mut again = None;
    ui.add_space(4.0);
    ui.label(egui::RichText::new(tr("Hidden in")).strong()).on_hover_text(tr("The element is not drawn while one of these is chosen; it is not deleted"));
    for (n, h) in list.iter().enumerate() {
        // The name whole, the button after it (mouse proof P24: beside the field column it was cut).
        ui.horizontal_wrapped(|ui| {
            if ui.link(&h.name).on_hover_text(tr("Edit there")).clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(super::bodies::ROW_REQUEST), h.row.clone()));
            }
            if ui.small_button(tr("Show there again")).on_hover_text(tr("The element is drawn there again")).clicked() {
                again = Some(n);
            }
        });
    }
    again
}

/// Where element `k` of layer `layer` of drawing `u` is hidden (review R61.8): the values and
/// variants that hide it, in its properties at every level, each with the way to it and "show
/// it there again" (B3.12: hidden there, not deleted).
pub fn hidden_rows_2d(ui: &mut egui::Ui, prj: &Project, se: &SymbolEditor, u: &mut UserSymbol, layer: Option<usize>, hit: Hit) {
    let (Hit::Prim(k), true) = (hit, se.drawn.more.is_empty()) else { return };
    let at = hidden_list_2d(prj, &se.doc, u, layer, k);
    let list: Vec<Hidden> = at.iter().map(|(_, h)| h.clone()).collect();
    if let Some(n) = hidden_in(ui, &list) {
        show_again_2d(u, layer, k, at[n].0);
    }
}

/// Where the grey element `e` picked (`ghost_properties`) is hidden, as for an element of the
/// layer edited (R61.8, mouse proof P24: the list was missing there); whether the layer `edited`
/// is one of them.
pub fn ghost_hidden(ui: &mut egui::Ui, prj: &Project, doc: &Doc, u: &mut UserSymbol, e: &lay::Element, edited: Option<usize>) -> bool {
    let layer = u.layers.iter().position(|l| l.key == e.layer);
    if !e.layer.is_empty() && layer.is_none() {
        return false;
    }
    let at = hidden_list_2d(prj, doc, u, layer, e.index);
    let list: Vec<Hidden> = at.iter().map(|(_, h)| h.clone()).collect();
    if let Some(n) = hidden_in(ui, &list) {
        show_again_2d(u, layer, e.index, at[n].0);
    }
    at.iter().any(|(j, _)| Some(*j) == edited)
}

/// The layers that hide element `k` of layer `layer` of `u` (review R61.8), with where each is.
pub fn hidden_list_2d(prj: &Project, doc: &Doc, u: &UserSymbol, layer: Option<usize>, k: usize) -> Vec<(usize, Hidden)> {
    let Some(key) = element_layer_key(u, layer) else { return Vec::new() };
    element_by_values(u, &key, k).into_iter().filter(|(_, changed)| !changed).map(|(j, _)| (j, Hidden { name: layer_title(prj, doc, &u.layers[j]), row: row_of_layer(&u.layers[j]) })).collect()
}

/// The elements of layer `layer` of `u` hidden in another value or variant (review R61.8: marked
/// orange on the drawing area after the legend), read as their "Hidden in" ([`hidden_list_2d`]).
pub fn hidden_elsewhere_2d(prj: &Project, doc: &Doc, u: &UserSymbol, layer: Option<usize>) -> Vec<usize> {
    let n = match layer {
        None => u.prims.len(),
        Some(i) => u.layers.get(i).map_or(0, |l| l.prims.len()),
    };
    (0..n).filter(|k| !hidden_list_2d(prj, doc, u, layer, *k).is_empty()).collect()
}

/// The bodies of family `key` hidden in another value or variant (review R61.8: marked orange on
/// the drawing area after the legend), read as their "Hidden in" ([`hiding_terms`]).
pub fn hidden_elsewhere_3d(prj: &Project, key: &str) -> Vec<usize> {
    families::bodies_of(prj, key)
        .iter()
        .enumerate()
        .filter(|(_, b)| !hiding_terms(prj, key, &openecraft_core::families::rules::view(prj, key, *b).when).is_empty())
        .map(|(i, _)| i)
        .collect()
}

/// Element `k` of layer `layer` of `u` drawn again in layer `j` that hid it (review R61.8).
pub fn show_again_2d(u: &mut UserSymbol, layer: Option<usize>, k: usize, j: usize) {
    let Some(key) = element_layer_key(u, layer) else { return };
    let e = lay::Element { layer: key, id: String::new(), index: k };
    if let Some(l) = u.layers.get_mut(j) {
        l.hides.retain(|h| !h.same(&e));
    }
}

/// The key an element of layer `layer` of `u` is named by when a value hides it: empty for the
/// base form, the key of a variant; none for an element of a value.
fn element_layer_key(u: &UserSymbol, layer: Option<usize>) -> Option<String> {
    match layer.and_then(|i| u.layers.get(i)) {
        None => Some(String::new()),
        Some(l) if l.role == LayerRole::Variant => Some(l.key.clone()),
        Some(_) => None,
    }
}

/// The element chosen in 2D as a target of rules in Advanced (review R61.5: the marks beside its
/// fields): the family and the target.
pub fn rule_target(se: &SymbolEditor, u: &UserSymbol, layer: Option<usize>, hit: Hit) -> Option<(String, Target)> {
    match (&se.doc, se.view.drawing(), hit) {
        (Doc::Family(key), Some(d), Hit::Prim(k)) if se.level.rank() == schema_rank::ADVANCED && se.drawn.more.is_empty() => {
            let layer_key = layer.and_then(|i| u.layers.get(i)).map(|l| l.key.clone()).unwrap_or_default();
            Some((key.clone(), openecraft_core::families::rules::element_target(d, &layer_key, k)))
        }
        _ => None,
    }
}

/// The terms of condition `when` that hide a body in a value or variant (`!v`, review R61.8):
/// their places with where they hide it. Numbers (`count`) and terms of more are no hiding.
pub fn hiding_terms(prj: &Project, key: &str, when: &[String]) -> Vec<(usize, Hidden)> {
    let variants = families::variants(prj, key);
    when.iter()
        .enumerate()
        .filter_map(|(n, t)| {
            let v = t.strip_prefix('!')?;
            if v.is_empty() || v.starts_with("count") || v.contains(['|', ' ', '<', '>', '=', '!']) {
                return None;
            }
            let hidden = match variants.iter().find(|(_, x)| x.key == v) {
                Some((_, x)) => Hidden { name: families::translated(&x.name), row: Row::Variant(v.to_string()) },
                None => Hidden { name: bodies::condition_text(prj, key, &[v.to_string()]), row: Row::Option(v.to_string()) },
            };
            Some((n, hidden))
        })
        .collect()
}

/// Where body `i` of family `key` is hidden (review R61.8): read as the layers show it, at every
/// level (in Expert from its rules), with the way to each value or variant and "show it there
/// again", which takes the hiding back and nothing else.
pub fn hidden_rows_3d(ui: &mut egui::Ui, prj: &Project, key: &str, i: usize, edits: &mut Vec<Edit>) {
    let stored = families::bodies_of(prj, key);
    let Some(before) = stored.get(i) else { return };
    let mut b = openecraft_core::families::rules::view(prj, key, before);
    let terms = hiding_terms(prj, key, &b.when);
    let shown: Vec<Hidden> = terms.iter().map(|(_, h)| h.clone()).collect();
    if let Some(n) = hidden_in(ui, &shown) {
        b.when.remove(terms[n].0);
        let after = openecraft_core::families::rules::stored(prj, key, &b, None);
        edits.push(Edit::Rules(openecraft_core::families::rules::body_target(i), after.rules));
    }
}

/// The terms of condition `when` that are no hiding in a value or variant (shown as "Visible
/// when"; the hidings are under "Hidden in").
pub fn visible_rest(prj: &Project, key: &str, when: &[String]) -> Vec<String> {
    let hides: Vec<usize> = hiding_terms(prj, key, when).into_iter().map(|(n, _)| n).collect();
    when.iter().enumerate().filter(|(n, _)| !hides.contains(n)).map(|(_, t)| t.clone()).collect()
}

/// The properties of element `hit` of layer `layer` of `u` in 2D (`element_properties`): in
/// Advanced with the marks of the rules beside its fields (R61.5), then where it is hidden.
pub fn element_properties_2d(ui: &mut egui::Ui, prj: &Project, se: &mut SymbolEditor, u: &mut UserSymbol, (layer, hit): (Option<usize>, Hit)) {
    se.rule_target = rule_target(se, u, layer, hit);
    on_layer(layer, u, |u| crate::app::symbol_editor::element_properties(ui, prj, se, u));
    se.rule_target = None;
    hidden_rows_2d(ui, prj, se, u, layer, hit);
}

#[cfg(test)]
mod tests;
