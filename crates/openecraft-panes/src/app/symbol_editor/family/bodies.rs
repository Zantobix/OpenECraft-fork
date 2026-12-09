//! The bodies of the 3D model of a device family (R31.2): a list to add, delete and
//! reorder them, the settings of the one chosen and the model they make. The full
//! modelling editor comes later; this one edits the data.

use super::*;
use openecraft_parts::bodies::{Body, Join, Shape};

/// A new body: its shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewBody {
    Box,
    Cylinder,
    Extrusion,
}

/// How often a body is there (the ribbon's choice, R32.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    Once,
    /// Once per number (`repeat: count`), each moved by the step.
    PerCount,
    /// Once, longer by a step for each further number (`grow: count-1`).
    Grows,
}

/// A change of the list of bodies (from the ribbon's tab 3D).
#[derive(Clone, Debug, PartialEq)]
pub enum BodyOp {
    /// A new body after the chosen one.
    Add(NewBody),
    Remove(usize),
    /// One place up (`true`, drawn later) or down.
    Move(usize, bool),
    Duplicate(usize),
    /// How the body is joined to the ones before it.
    Join(usize, Join),
    Repeat(usize, Repeat),
}

/// How often `b` is there.
pub fn repeat_of(b: &Body) -> Repeat {
    if !b.repeat.trim().is_empty() {
        Repeat::PerCount
    } else if !b.grow.trim().is_empty() {
        Repeat::Grows
    } else {
        Repeat::Once
    }
}

/// `bodies` with `op` done; gives the index of the body chosen after it.
pub fn apply(bodies: &mut Vec<Body>, op: &BodyOp, chosen: Option<usize>) -> Option<usize> {
    match *op {
        BodyOp::Add(kind) => {
            let shape = match kind {
                NewBody::Box => Shape::Box { size: [10.0, 10.0, 10.0] },
                NewBody::Cylinder => Shape::Cylinder { r: 5.0, len: 10.0, axis: 2 },
                NewBody::Extrusion => Shape::Extrusion { outline: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], depth: 10.0 },
            };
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
        BodyOp::Join(i, join) if i < bodies.len() => {
            bodies[i].join = join;
            Some(i)
        }
        BodyOp::Repeat(i, how) if i < bodies.len() => {
            let b = &mut bodies[i];
            (b.repeat, b.grow) = match how {
                Repeat::Once => (String::new(), String::new()),
                Repeat::PerCount => ("count".into(), String::new()),
                Repeat::Grows => (String::new(), "count-1".into()),
            };
            // Without a step the copies would lie on each other: one width to the right.
            if how != Repeat::Once && b.step == [0.0; 3] {
                b.step[0] = match &b.shape {
                    Shape::Box { size } => size[0],
                    Shape::Cylinder { r, .. } => 2.0 * r,
                    Shape::Extrusion { outline, .. } => outline.iter().map(|p| p[0]).fold(f32::MIN, f32::max) - outline.iter().map(|p| p[0]).fold(f32::MAX, f32::min),
                };
            }
            Some(i)
        }
        _ => chosen,
    }
}

/// Three numbers side by side.
pub fn triple(ui: &mut egui::Ui, v: &mut [f32; 3]) -> bool {
    let mut changed = false;
    for x in v.iter_mut() {
        changed |= ui.add(egui::DragValue::new(x).speed(0.5)).changed();
    }
    changed
}

/// The colour of the body chosen in the 3D view (R33.8).
pub const CHOSEN: [u8; 3] = [255, 150, 40];

/// The condition `when` of a body in words, with the names of the values of family
/// `key` (`usb` → USB charger, `!ip44` → not IP44 with hinged lid, `a|b` → a or b).
pub fn condition_text(prj: &Project, key: &str, when: &[String]) -> String {
    let os = families::options(prj, key);
    let name = |k: &str| -> String {
        if let Some(n) = k.strip_prefix("count") {
            let count = families::count_of(prj, key).map_or_else(|| tr("Number").to_string(), |(n, _)| n);
            return format!("{count} {}", n.trim());
        }
        os.iter().find(|(_, o)| o.key == k).map_or_else(|| k.to_string(), |(f, o)| families::name_of(f, &o.name))
    };
    let term = |t: &str| -> String {
        let either: Vec<String> = t.split('|').map(|x| match x.strip_prefix('!') {
            Some(n) => tr_fmt!("not {}", name(n)),
            None => name(x),
        }).collect();
        either.into_iter().reduce(|a, b| tr_fmt!("{} or {}", a, b)).unwrap_or_default()
    };
    when.iter().map(|t| term(t)).collect::<Vec<_>>().join(" · ")
}

/// The bodies of `bodies` grouped by their condition (R33.7), in the order the groups
/// first come: those always there first, then each condition with its bodies.
pub fn groups(bodies: &[Body]) -> Vec<(Vec<String>, Vec<usize>)> {
    let mut out: Vec<(Vec<String>, Vec<usize>)> = vec![(Vec::new(), Vec::new())];
    for (i, b) in bodies.iter().enumerate() {
        match out.iter_mut().find(|(w, _)| *w == b.when) {
            Some((_, list)) => list.push(i),
            None => out.push((b.when.clone(), vec![i])),
        }
    }
    out.retain(|(_, l)| !l.is_empty());
    out
}

/// What a body is, in short: its shape and how it is repeated and joined.
pub fn kind_text(b: &Body) -> String {
    let mut parts = vec![match b.shape {
        Shape::Box { .. } => tr("Box"),
        Shape::Cylinder { .. } => tr("Cylinder"),
        Shape::Extrusion { .. } => tr("Extrusion"),
    }];
    match repeat_of(b) {
        Repeat::PerCount => parts.push(tr("per piece")),
        Repeat::Grows => parts.push(tr("grows")),
        Repeat::Once => {}
    }
    match b.join {
        Join::Difference => parts.push(tr("cut away")),
        Join::Intersection => parts.push(tr("common part")),
        Join::Union => {}
    }
    parts.join(" · ")
}

/// The bodies of family `key` as the pane Structure at the left shows them (R33.7): a
/// list grouped by condition with separators, each row with an icon, its name and what it
/// is; under it the settings of the one chosen. `op` comes from the ribbon's tab 3D.
pub fn structure(ui: &mut egui::Ui, prj: &Project, key: &str, (chosen_body, op): (&mut Option<usize>, Option<BodyOp>), edits: &mut Vec<Edit>) {
    let Some(f) = families::get(prj, key) else { return };
    let inherited = f.bodies.is_empty();
    let mut bodies: Vec<Body> = families::bodies_of(prj, key).to_vec();
    let mut chosen = chosen_body.filter(|i| *i < bodies.len());
    let mut changed = false;
    if let Some(op) = &op {
        chosen = apply(&mut bodies, op, chosen);
        changed = true;
    }
    ui.label(RichText::new(tr("Bodies of the 3D model")).strong()).on_hover_text(tr("Boxes, cylinders and outlines placed from the zero point; each with a condition on the parameters, repeated or growing with the number. A click here or on the model chooses one."));
    if inherited && !bodies.is_empty() {
        ui.add(egui::Label::new(RichText::new(tr("Taken over from the base family: a change makes them the family's own.")).weak()).wrap());
    }
    if bodies.is_empty() {
        ui.add(egui::Label::new(RichText::new(tr("No bodies yet: New box, New cylinder or New extrusion in the ribbon's tab 3D.")).weak()).wrap());
    }
    let list_height = (ui.available_height() * 0.5).clamp(120.0, 420.0);
    egui::ScrollArea::vertical().id_salt("symed_bodies").max_height(list_height).auto_shrink([false, true]).show(ui, |ui| {
        for (when, list) in groups(&bodies) {
            ui.add_space(2.0);
            let title = if when.is_empty() { tr("Always").to_string() } else { condition_text(prj, key, &when) };
            ui.add(egui::Label::new(RichText::new(title).small().weak()).truncate()).on_hover_text(if when.is_empty() { tr("Bodies without a condition").to_string() } else { when.join(" ") });
            ui.separator();
            for i in list {
                let b = &bodies[i];
                let icon = match b.shape {
                    Shape::Box { .. } => Icon::Cube,
                    Shape::Cylinder { .. } => Icon::Circle,
                    Shape::Extrusion { .. } => Icon::Polygon,
                };
                let on = chosen == Some(i);
                let r = ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    let colour = egui::Color32::from_rgb(b.color[0], b.color[1], b.color[2]);
                    icons::paint(ui.painter(), rect, icon, if on { ui.visuals().selection.stroke.color } else { colour });
                    // Built-in names in the language shown (R32.2), names of the user as entered.
                    let name = families::translated(&b.name);
                    let resp = ui.add(egui::Button::selectable(on, name).truncate());
                    ui.add(egui::Label::new(RichText::new(kind_text(b)).weak().small()).truncate());
                    resp
                });
                if r.inner.clicked() {
                    chosen = Some(i);
                }
                if on && r.inner.gained_focus() {
                    r.inner.scroll_to_me(None);
                }
            }
        }
    });
    if let Some(b) = chosen.and_then(|i| bodies.get_mut(i)) {
        ui.add_space(6.0);
        ui.separator();
        ui.label(RichText::new(tr("Properties of the body")).strong());
        egui::ScrollArea::vertical().id_salt("symed_body_props").auto_shrink([false, false]).show(ui, |ui| {
            changed |= settings(ui, prj, key, b);
        });
    }
    *chosen_body = chosen;
    if changed {
        let mut own = families::editable(f);
        own.bodies.clone_from(&bodies);
        edits.push(Edit::Family(Box::new(own)));
    }
}

/// The settings of body `b` of family `key`; whether one changed.
pub fn settings(ui: &mut egui::Ui, prj: &Project, key: &str, b: &mut Body) -> bool {
    let mut changed = false;
    egui::Grid::new("symed_body_settings").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Name"));
        changed |= ui.add(egui::TextEdit::singleline(&mut b.name).desired_width(150.0)).changed();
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
                });
                // A row of its own: wrapped beside the sizes it ran into the next row in
                // the narrow pane Structure.
                ui.end_row();
                ui.label(tr("Axis"));
                ui.horizontal(|ui| {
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
        ui.horizontal(|ui| {
            if ui.add(egui::TextEdit::singleline(&mut when).desired_width(120.0)).changed() {
                b.when = when.split_whitespace().map(String::from).collect();
                changed = true;
            }
            // The values of the parameters to choose from, instead of typing their keys.
            ui.menu_button("+", |ui| {
                for (f, o) in families::options(prj, key) {
                    if ui.button(families::name_of(f, &o.name)).clicked() {
                        b.when.retain(|w| w != &o.key);
                        b.when.push(o.key.clone());
                        changed = true;
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text(tr("Shown only with this value"));
        });
        ui.end_row();
        if !b.when.is_empty() {
            ui.label("");
            ui.add(egui::Label::new(RichText::new(condition_text(prj, key, &b.when)).weak().small()).wrap());
            ui.end_row();
        }
        ui.label(tr("Join"));
        ui.vertical(|ui| {
            for (j, name) in [(Join::Union, tr("Add")), (Join::Difference, tr("Cut away")), (Join::Intersection, tr("Keep the common part"))] {
                changed |= ui.radio_value(&mut b.join, j, name).changed();
            }
        });
        ui.end_row();
        ui.label(tr("Repeat")).on_hover_text(tr("How many times, e.g. count: once per outlet, each moved by the step"));
        changed |= ui.add(egui::TextEdit::singleline(&mut b.repeat).desired_width(150.0)).changed();
        ui.end_row();
        ui.label(tr("Grows by")).on_hover_text(tr("How many steps the body is longer, e.g. count-1: a frame around all outlets"));
        changed |= ui.add(egui::TextEdit::singleline(&mut b.grow).desired_width(150.0)).changed();
        ui.end_row();
        ui.label(tr("Step (mm)")).on_hover_text(tr("The offset of each further piece; the same for all bodies in the folder of the number (pane Parameters)"));
        ui.horizontal(|ui| changed |= triple(ui, &mut b.step));
        ui.end_row();
    });
    changed
}

/// The 3D model of the bodies of family `key` for `look` with the options `shown`, the
/// body `chosen` in [`CHOSEN`], moved to the family's zero point; `None` without bodies.
pub fn model(prj: &Project, key: &str, (look, shown): (&str, &[String]), chosen: Option<usize>) -> Option<openecraft_parts::Mesh3d> {
    let bodies = families::bodies_of(prj, key);
    if bodies.is_empty() {
        return None;
    }
    let values = values_for(prj, key, look, shown);
    let drawn = match chosen {
        Some(i) if i < bodies.len() => openecraft_parts::bodies::highlighted(bodies, i, CHOSEN),
        _ => bodies.to_vec(),
    };
    let mut mesh = openecraft_parts::bodies::mesh(&drawn, &values);
    families::shift_to_zero(&mut mesh, families::zero_of(prj, key));
    Some(mesh)
}

/// What the conditions of the bodies of family `key` see for `look` and `shown`.
pub fn values_for(prj: &Project, key: &str, look: &str, shown: &[String]) -> openecraft_parts::bodies::Values {
    let choice = openecraft_core::model::families::FamilyChoice { family: key.into(), variant: look.into(), options: shown.to_vec(), ..Default::default() };
    let mut values = families::body_values(prj, &choice);
    if look.parse::<u32>().is_err() {
        values.insert("count".into(), 1.0);
    }
    values
}

/// The body of family `key` a click in the 3D view meets (the ray `ray` in the
/// coordinates of the model drawn from the zero point), with the point it meets in the
/// coordinates of the bodies.
pub fn picked(prj: &Project, key: &str, (look, shown): (&str, &[String]), (from, dir): ([f32; 3], [f32; 3])) -> Option<(usize, [f32; 3])> {
    let zero = families::zero_of(prj, key);
    let from = [from[0] + zero[0], from[1] + zero[1], from[2] + zero[2]];
    openecraft_parts::bodies::pick(families::bodies_of(prj, key), &values_for(prj, key, look, shown), from, dir)
}

#[cfg(test)]
mod tests;
