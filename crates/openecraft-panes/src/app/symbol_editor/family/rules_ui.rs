//! The rules of a setting at the level Expert (review R48 B): under the properties of a
//! body, a connection, a group and an element of a drawing a list "setting, when, value";
//! of the rules whose condition holds the most exact one is in effect (a tie: the upper
//! one), marked for the values of the preview, with the hints on each. In Advanced the rules
//! that are no layer are shown read only, with a lock.

use super::*;
use openecraft_core::families::rules::{self as fr, Target};
use openecraft_parts::bodies::Values;
use openecraft_parts::rules::{self as pr, Rule};

/// A text field of a rule kept while it is typed: what it was changed to once it loses
/// the focus (or Enter), when that differs from `now`.
fn field_edit(ui: &mut egui::Ui, id: egui::Id, now: &str, width: f32, hint: &str) -> Option<String> {
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| now.to_string());
    let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(width).hint_text(hint.to_string()));
    if r.changed() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
        if text != now {
            return Some(text);
        }
    }
    None
}

/// The value a new rule on `field` starts with.
pub fn new_value(field: &str) -> &'static str {
    match field {
        pr::VISIBLE => "ja",
        pr::AT | pr::SIZE | pr::SHIFT => ";;",
        _ => "",
    }
}

/// The rules of `rules` on setting `field` with their place among all, and of these the
/// place of the one in effect for `values`.
pub fn in_effect(rules: &[Rule], field: &str, values: &Values) -> Option<usize> {
    let mine: Vec<(usize, &Rule)> = rules.iter().enumerate().filter(|(_, r)| r.field == field).collect();
    let whens: Vec<&str> = mine.iter().map(|(_, r)| r.when.as_str()).collect();
    pr::winner(&whens, values, values).map(|w| mine[w.index].0)
}

/// The rules of target `t` of family `key` to edit (level Expert): each with its setting,
/// condition and value, the one in effect for `values` marked, its hints below it; what the
/// layers of Advanced still set shown read only with a button that makes them rules.
pub fn rules_section(ui: &mut egui::Ui, prj: &Project, key: &str, t: &Target, values: &Values, edits: &mut Vec<Edit>) {
    let list = fr::of(prj, key, t);
    let domain = fr::domain(prj, key);
    let salt = (key, format!("{t:?}"));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Rules")).strong()).on_hover_text(tr("When a condition holds, the setting has the value of the rule; of several that hold the most exact one is in effect, of two as exact the upper one"));
        ui.menu_button(tr("+ Rule"), |ui| {
            for field in fr::fields(t) {
                if ui.button(fr::field_title(field)).clicked() {
                    edits.push(Edit::Rule(t.clone(), None, Some(Rule::new(field, "", new_value(field)))));
                    ui.close();
                }
            }
        }).response.on_hover_text(tr("A rule more on a setting: when, then which value"));
    });
    let effect: Vec<Option<usize>> = fr::fields(t).iter().map(|f| in_effect(&list, f, values)).collect();
    // A block per rule (the pane is narrow): the setting with its mark and buttons, below it
    // "when" and "value" over the whole width.
    for (i, r) in list.iter().enumerate() {
        let field_at = fr::fields(t).iter().position(|f| *f == r.field);
        let on = field_at.and_then(|k| effect[k]) == Some(i);
        let when_id = ui.make_persistent_id(("symed_rule_when", salt.clone(), i));
        egui::Frame::group(ui.style()).inner_margin(4.0).show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut field = r.field.clone();
                egui::ComboBox::from_id_salt(("symed_rule_field", salt.clone(), i)).width(110.0).selected_text(fr::field_title(&field)).show_ui(ui, |ui| {
                    for f in fr::fields(t) {
                        ui.selectable_value(&mut field, f.to_string(), fr::field_title(f));
                    }
                });
                if field != r.field {
                    edits.push(Edit::Rule(t.clone(), Some(i), Some(Rule { field, ..r.clone() })));
                }
                if on {
                    ui.label(RichText::new(tr("in effect")).color(ui.visuals().selection.stroke.color)).on_hover_text(tr("This rule sets the value for the values of the preview"));
                }
                if i > 0 && icons::button(ui, Icon::ChevronUp, tr("Up: wins a tie")).clicked() {
                    edits.push(Edit::Rule(t.clone(), Some(i - 1), Some(r.clone())));
                    edits.push(Edit::Rule(t.clone(), Some(i), Some(list[i - 1].clone())));
                }
                if icons::button(ui, Icon::Delete, tr("Delete rule")).clicked() {
                    edits.push(Edit::Rule(t.clone(), Some(i), None));
                }
            });
            let width = (ui.available_width() - 60.0).max(80.0);
            egui::Grid::new(("symed_rule", salt.clone(), i)).num_columns(2).spacing([6.0, 3.0]).show(ui, |ui| {
                ui.label(tr("when"));
                if let Some(w) = field_edit(ui, when_id, &r.when, width, tr("always")) {
                    match openecraft_parts::expr::parse(&w) {
                        Err(e) if !w.trim().is_empty() => {
                            ui.data_mut(|d| d.insert_temp(when_id, w));
                            ui.data_mut(|d| d.insert_temp(when_id.with("error"), fr::message(&e)));
                        }
                        _ => {
                            ui.data_mut(|d| d.remove::<String>(when_id.with("error")));
                            edits.push(Edit::Rule(t.clone(), Some(i), Some(Rule { when: w, ..r.clone() })));
                        }
                    }
                }
                ui.end_row();
                ui.label(tr("value"));
                if let Some(v) = field_edit(ui, ui.make_persistent_id(("symed_rule_value", salt.clone(), i)), &r.value, width, tr("value")) {
                    edits.push(Edit::Rule(t.clone(), Some(i), Some(Rule { value: v, ..r.clone() })));
                }
                ui.end_row();
            });
            // What is wrong with it: a condition that cannot be read, never true, never in
            // effect, as exact as another.
            let mut notes: Vec<String> = ui.data(|d| d.get_temp::<String>(when_id.with("error"))).into_iter().collect();
            if let Some(k) = field_at {
                let same: Vec<&Rule> = list.iter().filter(|x| x.field == fr::fields(t)[k]).collect();
                let at = list[..i].iter().filter(|x| x.field == r.field).count();
                notes.extend(pr::hints(&same, &domain).iter().filter_map(|h| fr::hint_text(h, at, &same)));
            }
            for n in notes {
                ui.add(egui::Label::new(RichText::new(n).color(ui.visuals().warn_fg_color)).wrap());
            }
        });
    }
    // Review R48 B: what the layers of Advanced set, until made rules.
    let layered: Vec<Rule> = fr::from_layers(prj, key).into_iter().filter(|(x, _)| x == t).map(|(_, r)| r).collect();
    if !layered.is_empty() {
        ui.add_space(4.0);
        ui.label(RichText::new(tr("Set by the layers of Advanced")).weak());
        for r in &layered {
            ui.label(RichText::new(format!("{}: {} = {}", fr::field_title(&r.field), r.when, r.value)).weak().italics());
        }
        if ui.small_button(tr("Make rules of the layers")).on_hover_text(tr("The conditions and changes of the values of this family become rules: the device stays as it is")).clicked() {
            edits.push(Edit::LayersToRules);
        }
    }
}

/// The rules of target `t` in Advanced (reviews R48 B, R50.2: the levels are supersets,
/// below Expert its rules are seen read only), with a lock and the way to Expert; those the
/// layers show are not listed again (`rules::left_in_view`).
pub fn locked_rules(ui: &mut egui::Ui, prj: &Project, key: &str, t: &Target) {
    // B23.6 (P22d): a rule of one condition is edited in the rule window from "when", so only
    // the others are read only here.
    let list: Vec<Rule> = fr::left_in_view(prj, key, t).into_iter().filter(|r| !(r.field == pr::VISIBLE && r.when.trim().is_empty()) && !super::expert::one_condition(&super::expert::Draft::of(prj, key, t, None, r))).collect();
    if list.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.label(RichText::new(tr("Rules (read only here)")).strong());
    let vars = super::expert::condition_vars(prj, key);
    // Review R51.19: each rule on a coloured card in the size of the properties, the
    // condition with its labels, the value as in Expert (a colour as its swatch).
    let settings = super::expert::settings_of(t, true);
    for r in &list {
        let (title, kind) = settings.iter().find(|s| s.field == r.field).map_or_else(|| (fr::field_title(&r.field), super::expert::Kind::Text), |s| (s.title.clone(), s.kind));
        super::expert::note(ui, super::expert::Note::Warn, |ui| {
            ui.horizontal_wrapped(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                icons::paint(ui.painter(), rect, Icon::Lock, ui.visuals().text_color());
                ui.label(RichText::new(title).strong());
                super::expert::rule_word(ui, tr("when"));
                super::expert::condition(ui, &vars, &r.when);
                ui.label("→");
                super::expert::value_chip(ui, kind, &r.value);
            });
        });
    }
    expert_link(ui, tr("Rules are edited in Expert; here they are seen only"));
}

/// The rules of target `t` as level `level` shows them (review R48 B): edited in Expert,
/// those without a layer read only in Advanced, where the buttons "when" open the rule window
/// for rules of one condition (B23.6); none in Basic.
#[allow(clippy::too_many_arguments)]
pub fn rules_of_level(ui: &mut egui::Ui, prj: &Project, k: &str, level: crate::app::symbol_editor::Level, t: &openecraft_core::families::rules::Target, (values, prim): (&openecraft_parts::bodies::Values, Option<&Prim>), st: &mut super::expert::ExpertState, edits: &mut Vec<Edit>) {
    match level.rank() {
        openecraft_core::families::schema::EXPERT => rules_section(ui, prj, k, t, values, edits),
        openecraft_core::families::schema::ADVANCED => {
            super::expert::when_row(ui, prj, k, t, prim, st);
            locked_rules(ui, prj, k, t);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests;
