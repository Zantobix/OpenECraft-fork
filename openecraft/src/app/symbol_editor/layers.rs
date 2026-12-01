//! The layers of a symbol in the symbol editor: the graphics of the variants and the
//! options of a device family, listed from the top down like the layers of a picture.

use super::SymbolEditor;
use openecraft_i18n::{tr, tr_fmt};
use openecraft_core::symbols::layers::{self, LayerRole, SymbolLayer};
use openecraft_core::symlib::UserSymbol;
use egui::RichText;
use openecraft_ui::icons::{self, Icon};

/// Runs `f` with the graphics of the edited layer in `u.prims`, so that the tools of the
/// editor draw on it.
pub(super) fn on_layer<R>(layer: Option<usize>, u: &mut UserSymbol, f: impl FnOnce(&mut UserSymbol) -> R) -> R {
    let Some(i) = layer.filter(|i| *i < u.layers.len()) else { return f(u) };
    std::mem::swap(&mut u.prims, &mut u.layers[i].prims);
    let out = f(u);
    std::mem::swap(&mut u.prims, &mut u.layers[i].prims);
    out
}

/// What shows through under the edited layer.
pub(super) fn under(se: &SymbolEditor, u: &UserSymbol) -> Vec<openecraft_core::symbols::Prim> {
    match se.layer.filter(|i| *i < u.layers.len()) {
        Some(i) => layers::under(&u.prims, &u.layers, i),
        None => Vec::new(),
    }
}

fn role_name(role: LayerRole) -> &'static str {
    match role {
        LayerRole::Variant => tr("Variant"),
        LayerRole::Option => tr("Option"),
    }
}

/// The list of layers (topmost first), the common graphics at the bottom, and the
/// settings of the edited layer.
pub(super) fn layer_list(ui: &mut egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol) {
    ui.label(RichText::new(tr("Layers")).strong()).on_hover_text(tr("Variants and options of a device family: a variant is drawn over the layer it builds on, an option over every variant unless a variant has a layer of its own for it. The layers under the edited one show through."));
    let n = u.layers.len();
    let mut pick = None;
    let mut swap = None;
    let mut delete = None;
    for i in (0..n).rev() {
        let l = &u.layers[i];
        ui.horizontal(|ui| {
            let text = format!("{}  ·  {}", l.name, role_name(l.role));
            if ui.selectable_label(se.layer == Some(i), text).clicked() {
                pick = Some(Some(i));
            }
            if ui.add_enabled(i + 1 < n, egui::Button::new("⏶").small()).on_hover_text(tr("Move up")).clicked() {
                swap = Some((i, i + 1));
            }
            if ui.add_enabled(i > 0, egui::Button::new("⏷").small()).on_hover_text(tr("Move down")).clicked() {
                swap = Some((i - 1, i));
            }
            if icons::button(ui, Icon::Delete, tr("Delete layer")).clicked() {
                delete = Some(i);
            }
        });
    }
    if ui.selectable_label(se.layer.is_none(), tr("Common graphics")).clicked() {
        pick = Some(None);
    }
    ui.horizontal_wrapped(|ui| {
        for role in [LayerRole::Variant, LayerRole::Option] {
            let label = if role == LayerRole::Variant { tr("Add variant") } else { tr("Add option") };
            if icons::text_button(ui, Icon::Plus, label).clicked() {
                let key = layers::new_key(&u.layers, role);
                let name = if role == LayerRole::Variant { tr_fmt!("Variant {}", key) } else { tr_fmt!("Option {}", u.layers.iter().filter(|l| l.role == role).count() + 1) };
                // A new variant builds on the topmost one, as the next size of a family does.
                let base = if role == LayerRole::Variant { layers::keys(&u.layers, role).last().map(|k| k.to_string()).unwrap_or_default() } else { String::new() };
                u.layers.push(SymbolLayer { key, name, role, base, ..Default::default() });
                pick = Some(Some(u.layers.len() - 1));
            }
        }
    });
    if let Some((a, b)) = swap {
        u.layers.swap(a, b);
        se.layer = se.layer.map(|i| if i == a { b } else if i == b { a } else { i });
    }
    if let Some(i) = delete {
        layers::remove(&mut u.layers, i);
        se.layer = None;
        se.hit = None;
    }
    if let Some(l) = pick {
        if se.layer != l {
            se.layer = l;
            se.hit = None;
            se.start = None;
        }
    }
    let Some(i) = se.layer.filter(|i| *i < u.layers.len()) else { return };
    let variants: Vec<(String, String)> = u.layers.iter().filter(|l| l.role == LayerRole::Variant).map(|l| (l.key.clone(), l.name.clone())).collect();
    egui::Grid::new("symlayer_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Key"));
        let mut key = u.layers[i].key.clone();
        if ui.text_edit_singleline(&mut key).changed() && !key.trim().is_empty() {
            let key = key.trim().to_string();
            if u.layers[i].role == LayerRole::Variant {
                let old = u.layers[i].key.clone();
                if !variants.iter().any(|(k, _)| *k == key) {
                    layers::rename_variant(&mut u.layers, &old, &key);
                }
            } else {
                u.layers[i].key = key;
            }
        }
        ui.end_row();
        ui.label(tr("Name"));
        ui.text_edit_singleline(&mut u.layers[i].name);
        ui.end_row();
        let name_of = |key: &str, none: String| variants.iter().find(|(k, _)| k == key).map(|(_, n)| n.clone()).unwrap_or(none);
        let l = &mut u.layers[i];
        match l.role {
            LayerRole::Variant => {
                ui.label(tr("Draws over"));
                egui::ComboBox::from_id_salt("symlayer_base").selected_text(name_of(&l.base, tr("Common graphics").to_string())).show_ui(ui, |ui| {
                    ui.selectable_value(&mut l.base, String::new(), tr("Common graphics"));
                    for (k, name) in variants.iter().filter(|(k, _)| *k != l.key) {
                        ui.selectable_value(&mut l.base, k.clone(), name);
                    }
                });
            }
            LayerRole::Option => {
                ui.label(tr("For variant"));
                egui::ComboBox::from_id_salt("symlayer_variant").selected_text(name_of(&l.variant, tr("Every variant").to_string())).show_ui(ui, |ui| {
                    ui.selectable_value(&mut l.variant, String::new(), tr("Every variant"));
                    for (k, name) in &variants {
                        ui.selectable_value(&mut l.variant, k.clone(), name);
                    }
                });
            }
        }
        ui.end_row();
    });
}
