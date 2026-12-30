//! O36 (Mock e31): a value is deleted after a question that lists what it draws and changes; a
//! symbol parts of the project name after one that lists them (upstream #1370, #2672).

use super::*;

/// *Delete value* of option `o` of family `k`: asks first, then deletes it with its layers.
pub fn button(ui: &mut egui::Ui, prj: &Project, k: &str, o: &String, edits: &mut Vec<Edit>) {
    // O36 (Mock e31): asked first, with what the value changes.
    if icons::text_button(ui, Icon::Delete, tr("Delete value")).on_hover_text(tr("Deletes this value with its layers; the other values of the parameter stay")).clicked() {
        ui.data_mut(|d| d.insert_temp(egui::Id::unique(DELETE_VALUE), o.clone()));
    }
    if ui.data(|d| d.get_temp::<String>(egui::Id::unique(DELETE_VALUE))).as_ref() == Some(o) {
        if let Some(yes) = delete_value_ask(ui.ctx(), &bodies::condition_text(prj, k, std::slice::from_ref(o)), &affected_by_value(prj, k, o)) {
            ui.data_mut(|d| d.remove_temp::<String>(egui::Id::unique(DELETE_VALUE)));
            if yes {
                edits.push(Edit::Remove(Row::Option(o.clone())));
            }
        }
    }
}

/// The value whose deletion is asked about (O36).
const DELETE_VALUE: &str = "symed_delete_value";

/// O36 (Mock e31): what value `o` of family `key` changes: the elements of its layers in the
/// drawings, the bodies and connections it shows, hides or changes; each a line.
pub fn affected_by_value(prj: &Project, key: &str, o: &str) -> Vec<String> {
    let mut out = Vec::new();
    for which in drawings::Drawing::ALL {
        let Some(u) = drawings::draft(prj, key, which, &installation::current_drawing_of(which)).ok().and_then(|u| bodies::layered_as(prj, key, vec![u]).pop()) else { continue };
        let n: usize = u.layers.iter().filter(|l| l.key == o).map(|l| l.prims.len() + l.pins.len()).sum();
        let title = match which {
            drawings::Drawing::Schematic => tr("Schematic symbol"),
            drawings::Drawing::Plan => tr("Installation plan symbol"),
        };
        if n > 0 {
            out.push(tr_fmt!("{}: {} elements drawn with it", title, n));
        }
        // Mouse finding P27: what the card of the value counts as changed is listed too.
        let changed: usize = u.layers.iter().filter(|l| l.key == o).map(|l| l.changes.len()).sum();
        if changed > 0 {
            out.push(tr_fmt!("{}: {} elements changed with it", title, changed));
        }
    }
    let mentions = |when: &[String]| when.iter().any(|t| t.trim_start_matches('!').split('|').any(|x| x.trim() == o));
    // Mouse finding P27: the bodies the card of the value counts (a rule, a group), not only those naming it.
    let effects = bodies::effects(prj, key, ("", &[]), o);
    for (i, b) in bodies::layered(prj, key).iter().enumerate() {
        if mentions(&b.when) || b.changes.iter().any(|c| mentions(&c.when)) || effects.get(i).is_some_and(|e| *e != bodies::Effect::None) {
            out.push(tr_fmt!("Body {}", families::translated(&b.name)));
        }
    }
    let name = bodies::condition_text(prj, key, &[o.to_string()]);
    for c in families::connections_of(prj, key) {
        if c.rules.iter().any(|r| r.when.contains(o) || r.when.contains(&name)) {
            out.push(tr_fmt!("Connection {}", c.name));
        }
    }
    out
}

/// Asks whether value `name` is deleted, with the list `affected` of what it changes; `Some`
/// once answered (`true`: delete).
pub fn delete_value_ask(ctx: &egui::Context, name: &str, affected: &[String]) -> Option<bool> {
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("symed_delete_value_ask")).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.label(RichText::new(tr_fmt!("Delete {}?", name)).strong());
        if affected.is_empty() {
            ui.weak(tr("Nothing is drawn or changed with it."));
        } else {
            egui::ScrollArea::vertical().max_height(crate::app::dialog::room_below(ui, 0.0)).show(ui, |ui| {
                for a in affected {
                    ui.label(format!("· {a}"));
                }
            });
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button(tr("Delete")).clicked() {
                answer = Some(true);
            }
            if ui.button(tr("Cancel")).clicked() {
                answer = Some(false);
            }
        });
    });
    if answer.is_none() && modal.should_close() {
        answer = Some(false);
    }
    answer
}

/// The symbol whose deletion is asked about (upstream #1370).
const DELETE_SYMBOL: &str = "symed_delete_symbol";

/// *Delete* of own symbol `key` named `name` (`clicked`): at once when no part of the project names
/// it, else after [`delete_symbol_ask`]; whether it is deleted now.
pub fn delete_symbol(ui: &mut egui::Ui, prj: &Project, (key, name): (&str, &str), clicked: bool) -> bool {
    let id = egui::Id::unique(DELETE_SYMBOL);
    if clicked {
        if openecraft_core::parts::symbol_users(prj, key).is_empty() {
            return true;
        }
        ui.data_mut(|d| d.insert_temp(id, key.to_string()));
    }
    if ui.data(|d| d.get_temp::<String>(id)).as_deref() != Some(key) {
        return false;
    }
    let Some(yes) = delete_symbol_ask(ui.ctx(), prj, key, name) else { return false };
    ui.data_mut(|d| d.remove_temp::<String>(id));
    yes
}

/// Asks whether symbol `key` named `name` is deleted, with the parts of `prj` that name it (the first
/// ten and how many more); `Some` once answered (`true`: delete).
pub fn delete_symbol_ask(ctx: &egui::Context, prj: &Project, key: &str, name: &str) -> Option<bool> {
    const SHOWN: usize = 10;
    let users = openecraft_core::parts::symbol_users(prj, key);
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("symed_delete_symbol_ask")).show(ctx, |ui| {
        ui.set_width(420.0);
        ui.label(RichText::new(tr_fmt!("Delete the symbol {}?", name)).strong());
        ui.label(tr("These parts of the project name the symbol. Without it the built-in symbol of the kind stands in:"));
        egui::ScrollArea::vertical().max_height(crate::app::dialog::room_below(ui, 0.0)).show(ui, |ui| {
            for u in users.iter().take(SHOWN) {
                let mut uses: Vec<String> = u.functions.iter().map(|n| tr_fmt!("Function {}", n)).collect();
                uses.extend(u.symbol.then(|| tr("Symbol").to_string()));
                uses.extend(u.plan_symbol.then(|| tr("Plan symbol").to_string()));
                ui.label(tr_fmt!("{}: {}", u.part, uses.join(", ")));
            }
            if users.len() > SHOWN {
                ui.label(tr_fmt!("and {} more parts", users.len() - SHOWN));
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(tr("Delete")).clicked() {
                answer = Some(true);
            }
            if ui.button(tr("Cancel")).clicked() {
                answer = Some(false);
            }
        });
    });
    if answer.is_none() && modal.should_close() {
        answer = Some(false);
    }
    answer
}
