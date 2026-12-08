//! The bodies of the 3D model of a device family (R31.2): a list to add, delete and
//! reorder them, the settings of the one chosen and the model they make. The full
//! modelling editor comes later; this one edits the data.

use super::*;
use openecraft_parts::bodies::{Body, Join, Shape};

/// A change of the list of bodies.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum BodyOp {
    /// A new box (`false`) or cylinder (`true`) after the chosen one.
    Add(bool),
    Remove(usize),
    /// One place up (`true`, drawn later) or down.
    Move(usize, bool),
    Duplicate(usize),
}

/// `bodies` with `op` done; gives the index of the body chosen after it.
pub(super) fn apply(bodies: &mut Vec<Body>, op: &BodyOp, chosen: Option<usize>) -> Option<usize> {
    match *op {
        BodyOp::Add(round) => {
            let shape = if round { Shape::Cylinder { r: 5.0, len: 10.0, axis: 2 } } else { Shape::Box { size: [10.0, 10.0, 10.0] } };
            let at = chosen.map_or(bodies.len(), |i| (i + 1).min(bodies.len()));
            let name = tr_fmt!("Body {}", bodies.len() + 1);
            bodies.insert(at, Body { name, ..Body::new(shape) });
            Some(at)
        }
        BodyOp::Remove(i) if i < bodies.len() => {
            bodies.remove(i);
            (!bodies.is_empty()).then(|| i.min(bodies.len() - 1))
        }
        BodyOp::Move(i, up) => {
            let j = if up { i + 1 } else { i.wrapping_sub(1) };
            if i < bodies.len() && j < bodies.len() {
                bodies.swap(i, j);
                Some(j)
            } else {
                chosen
            }
        }
        BodyOp::Duplicate(i) if i < bodies.len() => {
            let b = bodies[i].clone();
            bodies.insert(i + 1, b);
            Some(i + 1)
        }
        _ => chosen,
    }
}

/// Three numbers side by side.
fn triple(ui: &mut egui::Ui, v: &mut [f32; 3]) -> bool {
    let mut changed = false;
    for x in v.iter_mut() {
        changed |= ui.add(egui::DragValue::new(x).speed(0.5)).changed();
    }
    changed
}

/// The list and settings of the bodies of family `key` (its own, or those of a base it
/// takes over when changed); gives the 3D model they make for `look` with the options
/// `shown`, or `None` without bodies.
pub(super) fn panel(ui: &mut egui::Ui, prj: &Project, key: &str, (look, shown): (&str, &[String]), edits: &mut Vec<Edit>) -> Option<openecraft_parts::Mesh3d> {
    let f = families::get(prj, key)?;
    let inherited = f.bodies.is_empty();
    let mut bodies: Vec<Body> = families::bodies_of(prj, key).to_vec();
    let id = ui.make_persistent_id(("symed_body", key));
    let mut chosen = ui.data(|d| d.get_temp::<usize>(id)).filter(|i| *i < bodies.len());
    let mut op = None;
    let mut changed = false;
    ui.label(RichText::new(tr("Bodies of the 3D model")).strong()).on_hover_text(tr("Boxes, cylinders and outlines placed from the mounting reference; each with a condition on the parameters, repeated or growing with the number"));
    if inherited && !bodies.is_empty() {
        ui.weak(tr("Taken over from the base family: a change makes them the family's own."));
    }
    egui::ScrollArea::vertical().id_salt("symed_bodies").max_height(220.0).show(ui, |ui| {
        for (i, b) in bodies.iter().enumerate().rev() {
            let what = match b.shape {
                Shape::Box { .. } => tr("Box"),
                Shape::Cylinder { .. } => tr("Cylinder"),
                Shape::Extrusion { .. } => tr("Extrusion"),
            };
            let text = if b.when.is_empty() { format!("{} ({what})", b.name) } else { format!("{} ({what}) · {}", b.name, b.when.join(" ")) };
            if ui.selectable_label(chosen == Some(i), text).clicked() {
                chosen = Some(i);
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button(tr("New box")).clicked() {
            op = Some(BodyOp::Add(false));
        }
        if ui.button(tr("New cylinder")).clicked() {
            op = Some(BodyOp::Add(true));
        }
        if let Some(i) = chosen {
            if ui.button(tr("Duplicate")).clicked() {
                op = Some(BodyOp::Duplicate(i));
            }
            if ui.button(tr("Delete")).clicked() {
                op = Some(BodyOp::Remove(i));
            }
            if ui.add_enabled(i + 1 < bodies.len(), egui::Button::new("⏶").small()).on_hover_text(tr("Move up")).clicked() {
                op = Some(BodyOp::Move(i, true));
            }
            if ui.add_enabled(i > 0, egui::Button::new("⏷").small()).on_hover_text(tr("Move down")).clicked() {
                op = Some(BodyOp::Move(i, false));
            }
        }
    });
    if let Some(op) = &op {
        chosen = apply(&mut bodies, op, chosen);
        changed = true;
    }
    if let Some(b) = chosen.and_then(|i| bodies.get_mut(i)) {
        egui::Grid::new("symed_body_settings").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label(tr("Name"));
            changed |= ui.text_edit_singleline(&mut b.name).changed();
            ui.end_row();
            match &mut b.shape {
                Shape::Box { size } => {
                    ui.label(tr("Size (mm)"));
                    ui.horizontal(|ui| changed |= triple(ui, size));
                }
                Shape::Cylinder { r, len, axis } => {
                    ui.label(tr("Radius, length (mm)"));
                    ui.horizontal(|ui| {
                        changed |= ui.add(egui::DragValue::new(r).speed(0.2)).changed();
                        changed |= ui.add(egui::DragValue::new(len).speed(0.2)).changed();
                        for (k, name) in ["x", "y", "z"].into_iter().enumerate() {
                            changed |= ui.radio_value(axis, k, name).changed();
                        }
                    });
                }
                Shape::Extrusion { depth, .. } => {
                    ui.label(tr("Depth (mm)"));
                    changed |= ui.add(egui::DragValue::new(depth).speed(0.2)).changed();
                }
            }
            ui.end_row();
            ui.label(tr("Place (mm)")).on_hover_text(tr("From the mounting reference: x to the right, y up, z out of the wall"));
            ui.horizontal(|ui| changed |= triple(ui, &mut b.at));
            ui.end_row();
            ui.label(tr("Colour"));
            changed |= ui.color_edit_button_srgb(&mut b.color).changed();
            ui.end_row();
            ui.label(tr("Condition")).on_hover_text(tr("Shown only when all hold: an option key (usb), !key (not chosen), count>1, a|b (either)"));
            let mut when = b.when.join(" ");
            if ui.text_edit_singleline(&mut when).changed() {
                b.when = when.split_whitespace().map(String::from).collect();
                changed = true;
            }
            ui.end_row();
            ui.label(tr("Join"));
            ui.horizontal(|ui| {
                for (j, name) in [(Join::Union, tr("Add")), (Join::Difference, tr("Cut away")), (Join::Intersection, tr("Keep the common part"))] {
                    changed |= ui.radio_value(&mut b.join, j, name).changed();
                }
            });
            ui.end_row();
            ui.label(tr("Repeat")).on_hover_text(tr("How many times, e.g. count: once per outlet, each moved by the step"));
            changed |= ui.text_edit_singleline(&mut b.repeat).changed();
            ui.end_row();
            ui.label(tr("Grows by")).on_hover_text(tr("How many steps the body is longer, e.g. count-1: a frame around all outlets"));
            changed |= ui.text_edit_singleline(&mut b.grow).changed();
            ui.end_row();
            ui.label(tr("Step (mm)"));
            ui.horizontal(|ui| changed |= triple(ui, &mut b.step));
            ui.end_row();
        });
    }
    ui.data_mut(|d| match chosen {
        Some(i) => {
            d.insert_temp(id, i);
        }
        None => d.remove::<usize>(id),
    });
    if changed {
        let mut own = families::editable(f);
        own.bodies.clone_from(&bodies);
        edits.push(Edit::Family(Box::new(own)));
    }
    if bodies.is_empty() {
        return None;
    }
    let choice = openecraft_core::model::families::FamilyChoice { family: key.into(), variant: look.into(), options: shown.to_vec(), ..Default::default() };
    let mut values = families::body_values(prj, &choice);
    if look.parse::<u32>().is_err() {
        values.insert("count".into(), 1.0);
    }
    Some(openecraft_parts::bodies::mesh(&bodies, &values))
}

#[cfg(test)]
mod tests;
