//! Device families in the building window: the variant and options of the part picked
//! in the installation menu, and the variant, options and text at the symbol of a
//! socket outlet, switch, light or box selected in a room
//! ([`openecraft_core::families`]).

use super::PanelUi;
use openecraft_core::panel;
use egui::RichText;
use openecraft_core::families;
use openecraft_core::installation as inst;
use openecraft_core::model::families::FamilyChoice;
use openecraft_core::model::Project;
use openecraft_i18n::{tr, tr_fmt};

/// The parameters of a device of a family (review R31.9, R31.10), one row each in a list
/// that scrolls when it is long: the number as a number field, a choice as a row with a
/// small triangle that opens its values, yes or no as a check box, the product series
/// last; the presets above. The choice changed, `None` while nothing was changed.
pub fn choice_buttons(ui: &mut egui::Ui, prj: &Project, c: &FamilyChoice) -> Option<FamilyChoice> {
    let mut out = None;
    let set = |k: &str, v: String| {
        let mut values = std::collections::BTreeMap::new();
        values.insert(k.to_string(), v);
        families::with_values(prj, c, &values).ok()
    };
    // The presets (the outdoor socket outlet): one click sets their values.
    let presets = families::presets(prj, &c.family);
    if !presets.is_empty() {
        let now = families::preset_of(prj, c).map(|(_, p)| p.key.clone());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr("Presets")).weak()).on_hover_text(tr("Named combinations of options of the family: a click sets them"));
            for (of, p) in &presets {
                if ui.add(egui::Button::selectable(now.as_deref() == Some(p.key.as_str()), families::name_of(of, &p.name))).clicked() {
                    out = families::apply_preset(prj, &c.family, &p.key, c);
                }
            }
        });
    }
    let values = families::values_of(prj, c);
    let variant = values.get(families::params::TYPE).or_else(|| values.get(families::COUNT_PARAMETER)).cloned().unwrap_or_default();
    egui::ScrollArea::vertical().id_salt(("family_parameters", &c.family)).max_height(260.0).auto_shrink([false, true]).show(ui, |ui| {
        for p in families::params::of_device(prj, &c.family) {
            let now = values.get(&p.key).cloned().unwrap_or_default();
            match &p.kind {
                families::params::Kind::Count { min, max } => {
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(&p.name).wrap());
                        let mut n: u32 = now.parse().unwrap_or(*min);
                        if openecraft_ui::stepper::number(ui, &mut n, (*min, *max)) {
                            out = set(&p.key, n.to_string()).or(out.take());
                        }
                    });
                }
                families::params::Kind::YesNo => {
                    let mut on = now == families::params::YES;
                    let fits = families::options(prj, &c.family).iter().find(|(_, o)| o.key == p.key).is_none_or(|(_, o)| families::fits(o, &variant));
                    if ui.add_enabled(fits, egui::Checkbox::new(&mut on, &p.name)).changed() {
                        out = set(&p.key, on.to_string()).or(out.take());
                    }
                }
                families::params::Kind::Choice { .. } => {
                    let list = p.choices();
                    let shown = list.iter().find(|(k, _)| *k == now).map(|(_, n)| n.clone()).unwrap_or_default();
                    egui::CollapsingHeader::new(format!("{}: {}", p.name, shown)).id_salt(("family_parameter", &c.family, &p.key)).show(ui, |ui| {
                        for (k, n) in &list {
                            if ui.radio(*k == now, n).clicked() && *k != now {
                                out = set(&p.key, k.clone()).or(out.take());
                            }
                        }
                    });
                }
                families::params::Kind::Number => {}
            }
        }
    });
    out
}

/// The family chosen in the Insert center, where it comes from (built in, the user's
/// library `lib`, the project), with a button that opens it in the symbol editor (true
/// when clicked).
pub fn family_header(ui: &mut egui::Ui, prj: &Project, lib: &Project, family: &str) -> bool {
    let name = families::get(prj, family).map(families::title).unwrap_or_default();
    let origin = families::library::origin(lib, prj, family);
    // Wrapped: in a narrow pane the button goes onto the next line instead of being cut
    // off (R33.5).
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(tr("Device family")).weak());
        ui.label(RichText::new(name).strong());
        ui.label(RichText::new(format!("({})", origin.short())).weak()).on_hover_text(origin.describe());
        openecraft_ui::icons::text_button(ui, openecraft_ui::icons::Icon::SymbolEditor, tr("Edit")).on_hover_text(tr("Opens the device family in the symbol editor: its variants, options, drawings and products")).clicked()
    })
    .inner
}

/// The picture and data of part `p` being placed from the Insert center: its 3D model as
/// on the cards of the family in the symbol editor (else its front view), its number,
/// description and mounting height. The model is that of the family of `choice` as it is now,
/// the one the device placed gets (review R60.1).
pub fn part_card(ui: &mut egui::Ui, prj: &Project, p: &openecraft_core::parts::Part, choice: Option<&FamilyChoice>) {
    let made = choice.and_then(|c| families::part_models(prj, c, [p.width, p.height, p.depth])).map(|(_, mesh)| openecraft_parts::Shared::new(mesh));
    ui.horizontal_top(|ui| {
        // As large as the pane allows (up to 480 x 360), so that a hinged lid or a USB
        // charger can be made out.
        let w = (ui.available_width() * 0.55).clamp(128.0, 480.0);
        let size = egui::vec2(w, 0.75 * w);
        match made.as_ref().or(p.model_3d.as_ref()) {
            Some(mesh) => {
                if super::mesh_view::mesh_picture(ui, mesh, size, egui::Id::unique(("insert_center_part", p.number.as_str()))).is_none() {
                    openecraft_ui::part_editor::mesh_picture(ui, mesh, size);
                }
            }
            None => openecraft_ui::part_editor::model_2d_preview(ui, prj.symbol_cache.front_view(p).as_deref(), size),
        }
        ui.vertical(|ui| {
            ui.set_max_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(p.number.as_str()).strong()).wrap());
            ui.add(egui::Label::new(p.description.as_str()).wrap());
            if let Some(h) = p.tech_value("Mounting height") {
                ui.weak(tr_fmt!("Mounting height: {}", h.trim()));
            }
        });
    });
}

/// A text field for the text at the symbol with the suggested texts of family `family`
/// beside it; whether `text` changed and is to be taken (Enter, leaving the field or a
/// suggestion clicked).
pub fn text_field(ui: &mut egui::Ui, prj: &Project, family: &str, text: &mut String) -> bool {
    let mut take = false;
    let texts = if family.is_empty() { Vec::new() } else { families::texts(prj, family) };
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Text at the symbol")).weak()).on_hover_text(tr("Shown beside the symbol on installation plans, e.g. what is connected"));
        let r = ui.add(egui::TextEdit::singleline(text).hint_text(tr("own text or a suggestion")).desired_width(150.0));
        take |= r.lost_focus();
        // The suggestions of the family in a list beside the field.
        egui::ComboBox::from_id_salt(("family_texts", family)).width(18.0).selected_text("").show_ui(ui, |ui| {
            if ui.selectable_label(text.is_empty(), tr("No text")).clicked() {
                text.clear();
                take = true;
            }
            for t in texts {
                if ui.selectable_label(*text == t, &t).clicked() {
                    *text = t;
                    take = true;
                }
            }
        });
    });
    take
}

/// The room item of device `tag` (its id), if it is a socket outlet, switch, light or
/// box placed in a room.
pub fn item_of_device(prj: &Project, tag: &str) -> Option<u64> {
    if tag.is_empty() {
        return None;
    }
    panel::rooms(&prj.layout).into_iter().find_map(|ri| prj.layout.enclosures[ri].items.iter().find(|i| i.tag == tag).map(|i| i.id))
}

/// The device a family choice of the user is for: an item in a room (by its id) or a
/// device elsewhere (a circuit breaker of a distribution board, by its tag).
#[derive(Clone, Debug, PartialEq)]
pub enum ChoiceFor {
    Item(u64),
    Device(String),
}

/// The arguments of the command `set_device_variant` that sets `choice` on `target`: the
/// editor runs it, so that the change is one step of the engine (no write beside it).
pub fn choice_args(target: &ChoiceFor, choice: &FamilyChoice) -> serde_json::Map<String, serde_json::Value> {
    let mut a = serde_json::Map::new();
    match target {
        ChoiceFor::Item(id) => a.insert("item".into(), (*id).into()),
        ChoiceFor::Device(tag) => a.insert("device".into(), tag.clone().into()),
    };
    a.insert("variant".into(), choice.variant().to_string().into());
    a.insert("options".into(), choice.options().join(",").into());
    if matches!(target, ChoiceFor::Item(_)) {
        a.insert("text".into(), choice.text.clone().into());
    }
    a.insert("values".into(), serde_json::json!({ families::PRODUCT_PARAMETER: choice.series }));
    a
}

/// The line of the status bar for the answer of `set_device_variant`.
pub fn choice_status(answer: &serde_json::Value) -> String {
    let s = |k: &str| answer.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    match (answer.get("item").is_some(), s("part"), s("old_part")) {
        (true, part, old) if part != old => tr_fmt!("Now {}", part),
        (true, ..) => tr("Text at the symbol changed").to_string(),
        (false, ..) => tr_fmt!("Now {}", s("variant")),
    }
}

/// Sets `choice` on `target` directly (the building view of the canvas, whose edits the
/// editor takes as they are); the answer for the status line.
pub fn set_choice(prj: &mut Project, target: &ChoiceFor, choice: FamilyChoice) -> String {
    match target {
        ChoiceFor::Item(id) => match inst::set_family(prj, *id, choice) {
            Ok(ch) if ch.part != ch.old_part => tr_fmt!("Now {}", ch.part),
            Ok(_) => tr("Text at the symbol changed").to_string(),
            Err(e) => e,
        },
        ChoiceFor::Device(tag) => match families::set_device(prj, tag, choice) {
            Ok(_) => tr_fmt!("Now {}", families::of_device(prj, tag).variant()),
            Err(e) => e,
        },
    }
}

/// Section *Device family* of the properties of device `tag` (in the schematic and in
/// the building): its family, the variant and the options to choose and, for a device in
/// a room, the text at its symbol. The choice made and the device it is for (set by the
/// command `set_device_variant`, so that both views follow); `None` when nothing changed
/// or the device belongs to no family.
pub fn device_section(ui: &mut egui::Ui, prj: &Project, tag: &str) -> Option<(ChoiceFor, FamilyChoice)> {
    let item = item_of_device(prj, tag).and_then(|id| panel_item(prj, id).map(|it| (id, it)));
    let current = match &item {
        Some((_, it)) => families::of_item(prj, it),
        None => families::of_device(prj, tag),
    };
    if current.family.is_empty() || families::get(prj, &current.family).is_none() {
        return None;
    }
    // A card of its own, as the other sections of the properties.
    ui.add_space(6.0);
    openecraft_ui::ui_kit::card(ui, |ui| {
        openecraft_ui::ui_kit::card_header(ui, tr("Device family"));
        ui.label(families::get(prj, &current.family).map_or_else(String::new, families::title))
            .on_hover_text(tr("The variants of a device, each a part with its schematic symbol, plan symbol and 3D model, and the options it can be fitted with"));
        let mut next = choice_buttons(ui, prj, &current);
        if let Some((id, _)) = &item {
            let key = egui::Id::unique(("family_text", *id));
            let mut text: String = ui.data(|d| d.get_temp(key)).unwrap_or_else(|| current.text.clone());
            if text_field(ui, prj, &current.family, &mut text) && text.trim() != current.text {
                next = Some(FamilyChoice { text: text.clone(), ..current.clone() });
            }
            ui.data_mut(|d| d.insert_temp(key, text));
            if next.is_some() {
                ui.data_mut(|d| d.remove::<String>(key));
            }
        }
        let c = next?;
        Some((item.map_or_else(|| ChoiceFor::Device(tag.to_string()), |(id, _)| ChoiceFor::Item(id)), c))
    })
}

/// Submenu *Device family* of a context menu for room item `id`: submenus with the
/// variants, the options (those that do not fit the variant disabled) and the suggested
/// texts. The variant, options or text picked; `None` when nothing was picked or the
/// item is no device of a family.
pub fn family_menu(ui: &mut egui::Ui, prj: &Project, id: u64) -> Option<(ChoiceFor, FamilyChoice)> {
    let it = prj.layout.enclosures.iter().find_map(|e| e.item(id).cloned())?;
    inst::find_part(prj, &it.part).and_then(inst::kind_of)?;
    let current = families::of_item(prj, &it);
    Some((ChoiceFor::Item(id), choice_menu(ui, prj, &current, true)?))
}

/// Submenu *Device family* for device `tag` without an item in a room (a circuit breaker
/// of a distribution board): its variants and options picked; `None` when nothing was
/// picked or the device belongs to no family.
pub fn device_family_menu(ui: &mut egui::Ui, prj: &Project, tag: &str) -> Option<(ChoiceFor, FamilyChoice)> {
    let current = families::of_device(prj, tag);
    if current.family.is_empty() {
        return None;
    }
    Some((ChoiceFor::Device(tag.to_string()), choice_menu(ui, prj, &current, false)?))
}

/// The submenu *Device family* (review R31.3, R31.9, R31.10): the presets, then a submenu
/// per parameter (a choice as a list to pick one, the number from 1 to its largest, yes
/// or no to tick), the product series last; each submenu as high as the screen allows,
/// scrolling beyond. With `texts`, the suggested texts. The choice picked.
fn choice_menu(ui: &mut egui::Ui, prj: &Project, current: &FamilyChoice, texts: bool) -> Option<FamilyChoice> {
    let mut next: Option<FamilyChoice> = None;
    ui.menu_button(tr("Device family"), |ui| {
        if current.family.is_empty() {
            ui.weak(tr("None"));
        }
        let height = (ui.ctx().content_rect().height() * 0.6).max(160.0);
        let set = |k: &str, v: String| {
            let mut values = std::collections::BTreeMap::new();
            values.insert(k.to_string(), v);
            families::with_values(prj, current, &values).ok()
        };
        let presets = families::presets(prj, &current.family);
        if !presets.is_empty() {
            ui.menu_button(tr("Presets"), |ui| {
                let now = families::preset_of(prj, current).map(|(_, p)| p.key.clone());
                for (of, p) in &presets {
                    if ui.add(egui::Button::selectable(now.as_deref() == Some(p.key.as_str()), families::name_of(of, &p.name))).clicked() {
                        next = families::apply_preset(prj, &current.family, &p.key, current);
                        ui.close();
                    }
                }
            });
        }
        let values = families::values_of(prj, current);
        for p in families::params::of_device(prj, &current.family) {
            let now = values.get(&p.key).cloned().unwrap_or_default();
            let list: Vec<(String, String)> = match &p.kind {
                families::params::Kind::YesNo => {
                    let mut on = now == families::params::YES;
                    if ui.checkbox(&mut on, &p.name).changed() {
                        next = set(&p.key, on.to_string());
                        ui.close();
                    }
                    continue;
                }
                _ => p.choices(),
            };
            let shown = list.iter().find(|(k, _)| *k == now).map(|(_, n)| n.clone()).unwrap_or_default();
            ui.menu_button(format!("{}: {}", p.name, shown), |ui| {
                egui::ScrollArea::vertical().max_height(height).show(ui, |ui| {
                    for (k, n) in &list {
                        if ui.add(egui::Button::selectable(*k == now, n)).clicked() && *k != now {
                            next = set(&p.key, k.clone());
                            ui.close();
                        }
                    }
                });
            });
        }
        if !texts {
            return;
        }
        let texts = if current.family.is_empty() { Vec::new() } else { families::texts(prj, &current.family) };
        ui.menu_button(tr("Text at the symbol"), |ui| {
            if ui.add_enabled(!current.text.is_empty(), egui::Button::new(tr("No text"))).clicked() {
                next = Some(FamilyChoice { text: String::new(), ..current.clone() });
                ui.close();
            }
            for t in texts {
                if ui.add(egui::Button::selectable(current.text == t, &t)).clicked() && current.text != t {
                    next = Some(FamilyChoice { text: t.clone(), ..current.clone() });
                    ui.close();
                }
            }
        });
    });
    next
}

impl PanelUi {
    /// For a socket outlet, switch, light or box of a room: its device family, the
    /// values of its options and the text at its symbol.
    pub(super) fn family_tools(&mut self, ui: &mut egui::Ui, prj: &mut Project, ei: usize, id: u64) {
        let e = &prj.layout.enclosures[ei];
        if !e.is_room() {
            return;
        }
        let Some(it) = e.item(id).cloned() else { return };
        if inst::find_part(prj, &it.part).and_then(inst::kind_of).is_none() {
            return;
        }
        let current = families::of_item(prj, &it);
        ui.separator();
        ui.label(RichText::new(tr("Device family")).strong()).on_hover_text(tr("The variants of a device, each a part with its schematic symbol, plan symbol and 3D model, and the options it can be fitted with"));
        let mut next: Option<FamilyChoice> = None;
        // Changed only within its family: the family is shown, not chosen.
        ui.label(families::get(prj, &current.family).map_or_else(|| tr("None").to_string(), families::title));
        if !current.family.is_empty() {
            if let Some(c) = choice_buttons(ui, prj, &current) {
                next = Some(c);
            }
        }
        let key = egui::Id::unique(("family_text", id));
        let mut text: String = ui.data(|d| d.get_temp(key)).unwrap_or_else(|| current.text.clone());
        if text_field(ui, prj, &current.family, &mut text) && text.trim() != current.text {
            next = Some(FamilyChoice { text: text.clone(), ..current.clone() });
        }
        ui.data_mut(|d| d.insert_temp(key, text));
        if let Some(c) = next {
            ui.data_mut(|d| d.remove::<String>(key));
            self.status = match inst::set_family(prj, id, c) {
                Ok(ch) if ch.part != ch.old_part => tr_fmt!("Now {}", ch.part),
                Ok(_) => String::new(),
                Err(e) => e,
            };
        }
    }

    /// After a part of the installation menu was placed as item `id`: the text typed in
    /// the menu goes to its symbol.
    pub(super) fn apply_pick_text(&mut self, prj: &mut Project, id: u64) {
        let text = self.installation.text.trim().to_string();
        let Some(it) = panel_item(prj, id) else { return };
        // The family the part was chosen by goes with it (a part can be in several).
        let chosen = self.installation.family.clone().filter(|c| families::resolve_choice(prj, c).is_ok_and(|r| r.part == it.part));
        if text.is_empty() && chosen.as_ref().is_none_or(|c| families::of_part(prj, &it.part).is_some_and(|o| o.family == c.family)) {
            return;
        }
        let mut c = chosen.or_else(|| families::of_part(prj, &it.part)).unwrap_or_default();
        c.text = text;
        if let Err(e) = inst::set_family(prj, id, c) {
            self.status = e;
        }
    }
}

fn panel_item(prj: &Project, id: u64) -> Option<openecraft_core::panel::PanelItem> {
    prj.layout.enclosures.iter().find_map(|e| e.item(id).cloned())
}

#[cfg(test)]
mod tests;
