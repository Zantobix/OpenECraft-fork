//! The bodies of the 3D model of a device family (R31.2): a list to add, delete and
//! reorder them, the settings of the one chosen and the model they make. The full
//! modelling editor comes later; this one edits the data.

use super::*;
use openecraft_parts::bodies::{Body, Cuts, Join, Shape};
use crate::app::symbol_editor::marks::{self, free_colour, Mark};

/// A new body: its shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewBody {
    Box,
    Cylinder,
    Extrusion,
    /// Review R48.17.
    Pyramid,
}

/// How often a body is there (the ribbon's choice, R32.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    Once,
    /// Once per number (`repeat: count`), each moved by the step.
    PerCount,
    /// Once, longer by a step for each further number (`grow: count-1`).
    Grows,
    /// Once, moved on by a step for each number (`shift: count`): after the pieces, as a
    /// surge protection module beside the outlets (review R41.20).
    After,
}

/// A change of the list of bodies (from the ribbon's tab 3D).
#[derive(Clone, Debug, PartialEq)]
pub enum BodyOp {
    /// A new body after the chosen one.
    Add(NewBody),
    /// A new body with a condition (review R41.21: made while a value is edited, it is
    /// that value's alone, not one of the common graphics).
    AddWhen(NewBody, Vec<String>),
    Remove(usize),
    /// One place up (`true`, drawn later) or down.
    Move(usize, bool),
    Duplicate(usize),
    /// A copy made while a value is edited (review R48.15): that value's alone, once, without
    /// the changes of other values, so that it is not repeated per piece with the original.
    DuplicateWhen(usize, Vec<String>),
    /// How the body is joined to the ones before it.
    Join(usize, Join),
    Repeat(usize, Repeat),
    /// A quarter turn about the axis out of the wall, about its own middle.
    Turn(usize),
    /// Mirrored left to right about the zero point of the model.
    Mirror(usize),
    /// A new group of the user (review R43.13) with the body in it.
    Group(usize),
    /// Into the group of this key (review R46.10; empty: out of its group).
    IntoGroup(usize, String),
    /// Seen while this condition holds (empty: always), from its menu (Mock e29).
    When(usize, Vec<String>),
    /// Not seen while this value is chosen.
    HideWith(usize, String),
    /// Changed with this value: the body stays, the value is edited (`ROW_REQUEST`).
    ChangeWith(usize, String),
    /// Every body of the group of this key repeated so (its menu, O43).
    RepeatGroup(String, Repeat),
    /// A body copied with Ctrl + C or X (review R48.19) inserted after the chosen one.
    Paste(Box<Body>),
}

/// Where the body copied in the 3D view is kept (review R48.19).
pub const BODY_CLIP: &str = "symed_body_clip";

/// Body `b` as the text put on the clipboard of the system (review R50.6: without text
/// there the system sends no Ctrl + V at all).
pub fn clip_text(b: &Body) -> String {
    format!("{CLIP_HEAD}{}", serde_json::to_string(b).unwrap_or_default())
}

/// The body of a text of [`clip_text`].
pub fn from_clip(text: &str) -> Option<Body> {
    serde_json::from_str(text.strip_prefix(CLIP_HEAD)?).ok()
}

const CLIP_HEAD: &str = "OpenECraft body\n";

/// The body `b` as pasted while `when` is edited: a value's alone, once (as a copy, R48.15).
pub fn pasted(b: &Body, when: &[String]) -> Body {
    if when.is_empty() {
        return Body { id: String::new(), ..b.clone() };
    }
    Body { when: when.to_vec(), repeat: String::new(), grow: String::new(), shift: String::new(), steps: Default::default(), step: [0.0; 3], changes: Vec::new(), id: String::new(), ..b.clone() }
}

/// The row a menu asked to edit next (Change with a value), for the editor.
pub const ROW_REQUEST: &str = "symed_row_request";

/// How often `b` is there.
pub fn repeat_of(b: &Body) -> Repeat {
    if !b.repeat.trim().is_empty() {
        Repeat::PerCount
    } else if !b.grow.trim().is_empty() {
        Repeat::Grows
    } else if !b.shift.trim().is_empty() {
        Repeat::After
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
                NewBody::Pyramid => Shape::Pyramid { size: [10.0, 10.0, 10.0] },
            };
            let at = chosen.map_or(bodies.len(), |i| (i + 1).min(bodies.len()));
            let name = tr_fmt!("Body {}", bodies.len() + 1);
            bodies.insert(at, Body { name, ..Body::new(shape) });
            Some(at)
        }
        BodyOp::AddWhen(kind, ref when) => {
            let at = apply(bodies, &BodyOp::Add(kind), chosen)?;
            bodies[at].when.clone_from(when);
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
        BodyOp::DuplicateWhen(i, ref when) if i < bodies.len() && when.is_empty() => apply(bodies, &BodyOp::Duplicate(i), chosen),
        BodyOp::DuplicateWhen(i, ref when) if i < bodies.len() => {
            let b = Body { when: when.clone(), repeat: String::new(), grow: String::new(), shift: String::new(), steps: Default::default(), step: [0.0; 3], changes: Vec::new(), id: String::new(), ..bodies[i].clone() };
            bodies.insert(i + 1, b);
            Some(i + 1)
        }
        BodyOp::Paste(ref b) => {
            let at = chosen.map_or(bodies.len(), |i| (i + 1).min(bodies.len()));
            bodies.insert(at, (**b).clone());
            Some(at)
        }
        BodyOp::Join(i, join) if i < bodies.len() => {
            bodies[i].join = join;
            Some(i)
        }
        BodyOp::Repeat(i, how) if i < bodies.len() => {
            let b = &mut bodies[i];
            (b.repeat, b.grow, b.shift) = match how {
                Repeat::Once => (String::new(), String::new(), String::new()),
                Repeat::PerCount => ("count".into(), String::new(), String::new()),
                Repeat::Grows => (String::new(), "count-1".into(), String::new()),
                Repeat::After => (String::new(), String::new(), "count".into()),
            };
            // Without a step the copies would lie on each other: side by side, one piece
            // to the right, as the family's switch puts them (review R48 M13: the switch
            // stays on); a body alone one width of its own.
            let others_side = bodies.iter().enumerate().any(|(j, x)| j != i && x.stepped()) && super::side_by_side(&bodies.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, x)| x.clone()).collect::<Vec<_>>());
            let b = &mut bodies[i];
            if how != Repeat::Once && b.step == [0.0; 3] && b.steps.iter().all(String::is_empty) && others_side {
                b.steps = [openecraft_parts::bodies::PIECE.into(), String::new(), String::new()];
            } else if how != Repeat::Once && b.step == [0.0; 3] && b.steps.iter().all(String::is_empty) {
                b.step[0] = match &b.shape {
                    Shape::Box { size } | Shape::Pyramid { size } => size[0],
                    Shape::Cylinder { r, .. } => 2.0 * r,
                    Shape::Extrusion { outline, .. } => outline.iter().map(|p| p[0]).fold(f32::MIN, f32::max) - outline.iter().map(|p| p[0]).fold(f32::MAX, f32::min),
                };
            }
            Some(i)
        }
        BodyOp::Turn(i) if i < bodies.len() => {
            let b = &mut bodies[i];
            match &mut b.shape {
                Shape::Box { size } | Shape::Pyramid { size } => {
                    let c = [b.at[0] + size[0] / 2.0, b.at[1] + size[1] / 2.0];
                    size.swap(0, 1);
                    b.at[0] = c[0] - size[0] / 2.0;
                    b.at[1] = c[1] - size[1] / 2.0;
                }
                Shape::Cylinder { axis, .. } if *axis < 2 => *axis = 1 - *axis,
                Shape::Cylinder { .. } => {}
                Shape::Extrusion { outline, .. } => {
                    let (lo_x, lo_y) = (outline.iter().map(|q| q[0]).fold(f32::MAX, f32::min), outline.iter().map(|q| q[1]).fold(f32::MAX, f32::min));
                    let turned: Vec<[f32; 2]> = outline.iter().map(|q| [-q[1], q[0]]).collect();
                    let (nx, ny) = (turned.iter().map(|q| q[0]).fold(f32::MAX, f32::min), turned.iter().map(|q| q[1]).fold(f32::MAX, f32::min));
                    *outline = turned.into_iter().map(|q| [q[0] - nx + lo_x, q[1] - ny + lo_y]).collect();
                }
            }
            Some(i)
        }
        BodyOp::Mirror(i) if i < bodies.len() => {
            let b = &mut bodies[i];
            match &mut b.shape {
                Shape::Box { size } | Shape::Pyramid { size } => b.at[0] = -(b.at[0] + size[0]),
                Shape::Cylinder { len, axis: 0, .. } => b.at[0] = -(b.at[0] + *len),
                Shape::Cylinder { .. } => b.at[0] = -b.at[0],
                Shape::Extrusion { outline, .. } => {
                    outline.iter_mut().for_each(|q| q[0] = -q[0]);
                    outline.reverse();
                    b.at[0] = -b.at[0];
                }
            }
            Some(i)
        }
        BodyOp::IntoGroup(i, ref g) if i < bodies.len() => {
            bodies[i].group.clone_from(g);
            Some(i)
        }
        BodyOp::When(i, ref when) if i < bodies.len() => {
            bodies[i].when.clone_from(when);
            Some(i)
        }
        BodyOp::HideWith(i, ref v) if i < bodies.len() => {
            let not = format!("!{v}");
            if !bodies[i].when.contains(&not) {
                bodies[i].when.push(not);
            }
            Some(i)
        }
        BodyOp::ChangeWith(i, _) if i < bodies.len() => Some(i),
        BodyOp::RepeatGroup(ref g, how) => {
            let members: Vec<usize> = bodies.iter().enumerate().filter(|(_, b)| !g.is_empty() && b.group == *g).map(|(i, _)| i).collect();
            for i in members {
                apply(bodies, &BodyOp::Repeat(i, how), None);
            }
            chosen
        }
        _ => chosen,
    }
}

/// The names of the axes before the fields of a place, size or step (review R38.12).
pub const AXES: [&str; 3] = ["x ", "y ", "z "];

/// Three numbers side by side, named x, y, z; `sizes`: none below zero (review R34.14), else any (a place
/// may lie left of or below the zero point).
pub fn triple(ui: &mut egui::Ui, v: &mut [f32; 3], sizes: bool) -> bool {
    let mut changed = false;
    for (x, axis) in v.iter_mut().zip(AXES) {
        let field = egui::DragValue::new(x).speed(0.5).max_decimals(2).prefix(axis);
        changed |= ui.add(if sizes { field.range(0.0..=SIZE_MAX) } else { field }).changed();
    }
    changed
}

/// The largest size of a body field (mm).
pub const SIZE_MAX: f32 = 10_000.0;

/// `v` snapped while a body is dragged along an axis (R34.13): to a coordinate of
/// `targets` (corners, middles of the other bodies) within `reach`, else to `grid`.
/// The step of a drag in 3D and how near a point it snaps to, by how many mm a pixel of the
/// screen is (review R51.29: the closer the view, the finer; unknown: 1 mm and 1.5 mm): the
/// smallest of 0.1, 0.2, 0.5, 1, 2, 5, 10 mm that is at least 4 pixels.
pub fn drag_grid(mm_per_pixel: Option<f32>) -> (f32, f32) {
    let Some(px) = mm_per_pixel.filter(|p| p.is_finite() && *p > 0.0) else { return (1.0, 1.5) };
    // Review R52.9: coarser than R51.29, a step is at least 12 pixels.
    let grid = [0.5, 1.0, 2.0, 5.0, 10.0, 20.0].into_iter().find(|g| *g >= 12.0 * px).unwrap_or(20.0);
    (grid, (8.0 * px).clamp(0.5, 20.0))
}

pub fn snap_value(v: f32, targets: &[f32], grid: f32, reach: f32) -> f32 {
    match targets.iter().copied().filter(|t| (t - v).abs() <= reach).min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs())) {
        Some(t) => t,
        None if grid > 0.0 => (v / grid).round() * grid,
        None => v,
    }
}

/// Whether condition `when` names value `key` (also as `!key` or in a comparison).
pub fn mentions(when: &[String], key: &str) -> bool {
    when.iter().flat_map(|t| t.split('|')).any(|t| {
        let t = t.trim().trim_start_matches('!');
        let name = t.split(['<', '>', '=']).next().unwrap_or_default().trim();
        name == key
    })
}

/// The condition a body or setting made while row `row` is edited starts with (reviews
/// R41.12, R41.21): the value edited, `count>1` and so on for a layer of the number, a
/// number of pieces for a variant of the number; nothing for the common graphics.
pub fn condition_of_row(row: &Row) -> Vec<String> {
    match row {
        Row::Option(k) => vec![k.clone()],
        Row::Variant(k) if k.parse::<u32>().is_ok() => vec![format!("count={k}")],
        _ => Vec::new(),
    }
}

/// Whether body `b` belongs to what row `row` edits (R34.19): the common graphics have
/// the bodies always there; a value those whose condition names it; the number (a
/// variant of it, a layer `count>1`) those repeated, growing, moved or conditioned by it.
/// The others are drawn in the colour of what is derived.
pub fn own_body(b: &Body, row: &Row) -> bool {
    match row {
        // Review R35.14: a body there while no value is chosen (`!ip44`, `!surface`) is
        // part of the common graphics, not derived; one of a value or of the number is.
        Row::Family | Row::Base => b.when.is_empty() || (!mentions(&b.when, "count") && openecraft_parts::bodies::holds(&b.when, &openecraft_parts::bodies::Values::from([("count".to_string(), 1.0)]))),
        Row::Option(k) if k.starts_with(lay::COUNT_ABOVE) => mentions(&b.when, "count"),
        Row::Option(k) => mentions(&b.when, k),
        Row::Variant(_) => !b.repeat.trim().is_empty() || !b.grow.trim().is_empty() || !b.shift.trim().is_empty() || mentions(&b.when, "count"),
    }
}

/// Whether value `k` changes body `b` (review R38.10): its colour (R38.13), or a number of
/// it (moved out, moved, grown, its steps) names the value. How often it is repeated does
/// not change the body (review R42.2: the flush box repeated `count+spd` times is the same
/// box; the value only adds a copy of it).
pub fn changed_by(b: &Body, k: &str) -> bool {
    let names = |e: &str| e.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|t| t == k);
    b.changes.iter().any(|c| mentions(&c.when, k)) || [&b.raise, &b.shift, &b.grow].into_iter().chain(b.steps.iter()).any(|e| names(e))
}

/// Whether body `b` is one the value row `row` edits changes without having it (review
/// R38.10): to be chosen on the drawing area and marked as changed.
pub fn changed_body(b: &Body, row: &Row) -> bool {
    matches!(row, Row::Option(k) if !k.starts_with(lay::COUNT_ABOVE) && changed_by(b, k)) && !own_body(b, row)
}

/// Body `b` in the colour of `mark` (its changes of colour left out; those of its place
/// and size stay, review R39.9).
fn marked_as(b: &mut Body, mark: Mark) {
    b.color = mark.key();
    b.changes.iter_mut().for_each(|c| c.color = None);
}

/// `bodies` as a 3D view of row `row` draws them – the same rule on the drawing area and
/// in the preview (reviews R38.17, R39.8): with `marks`, those the value edited changes
/// marked as changed, those of other rows as taken over, or as per piece where they are
/// repeated per piece; those of the row in their own colours (none: all in their own
/// colours, R35.4); the one `chosen` in [`CHOSEN`]. No colour of a body is taken for a mark
/// ([`free_colour`]).
pub fn tinted(bodies: &[Body], row: &Row, chosen: Option<usize>, marks: bool) -> Vec<Body> {
    bodies
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let mut b = b.clone();
            b.color = free_colour(b.color);
            b.changes.iter_mut().for_each(|c| c.color = c.color.map(free_colour));
            if Some(i) == chosen {
                b.color = CHOSEN;
                b.changes.iter_mut().for_each(|c| c.color = None);
            } else if marks && changed_body(&b, row) {
                marked_as(&mut b, Mark::Changed);
            } else if marks && !own_body(&b, row) {
                // Taken over, also when repeated per piece (reviews R41.7, R41.10: taken over
                // wins; the pattern of the copies only marks the further pieces in the
                // preview, `repeated_marked`).
                marked_as(&mut b, Mark::Inherited);
            }
            b
        })
        .collect()
}

/// The short message with Undo after body `name` of family `key` was hidden with value `v`
/// (review R47.25, Mock e08).
pub fn hidden_message(ctx: &egui::Context, prj: &Project, key: &str, (name, i): (&str, usize), v: &str) {
    let text = tr_fmt!("{} hidden with {}", families::translated(name), condition_text(prj, key, &[v.to_string()])).to_string();
    // Review R48 B: with Delete entirely and Remember the decision, unless remembered.
    if super::del_choice(ctx).is_some() {
        super::toast(ctx, text, true);
    } else {
        super::toast_whole(ctx, text, key, i);
    }
}

/// The rule on the place of body `b` in effect for `values` (review R48 B: in Expert a body
/// dragged changes it, not the place of the body itself).
pub fn place_rule(b: &Body, values: &openecraft_parts::bodies::Values) -> Option<usize> {
    super::rules_ui::in_effect(&b.rules, openecraft_parts::rules::AT, values)
}

/// Rule `i` of body `b` set to place `at`.
pub fn set_place_rule(b: &mut Body, i: usize, at: [f32; 3]) {
    if let Some(r) = b.rules.get_mut(i) {
        r.value = format!("{}; {}; {}", at[0], at[1], at[2]);
    }
}

/// Family `key` without body `i` for every value (review R48 B: Delete entirely).
pub fn deleted_whole(prj: &Project, key: &str, i: usize) -> Option<DeviceFamily> {
    let f = families::get(prj, key)?;
    let mut list = families::bodies_of(prj, key).to_vec();
    (i < list.len()).then(|| list.remove(i))?;
    let mut own = families::editable(f);
    families::put_bodies(prj, &mut own, list);
    Some(own)
}

/// The colour of the body chosen in the 3D view (R33.8).
pub const CHOSEN: [u8; 3] = [255, 150, 40];

/// The colour a body that cuts away is drawn in, seen through, on the drawing area (review
/// R47.12).
pub const CUT: [u8; 3] = [214, 92, 92];

/// The box of the body chosen of family `key` when it cuts away and is there with the
/// values shown, in the coordinates of the view (review R47.12: their edges dashed); on the
/// drawing area those `row` draws.
pub fn cut_boxes(prj: &Project, key: &str, (look, shown): (&str, &[String]), (row, chosen): (&Row, Option<usize>), context: bool) -> Vec<([f32; 3], [f32; 3])> {
    let zero = shown_zero(prj, key, (look, shown));
    let mut values = values_for(prj, key, look, shown);
    values.insert("count".into(), 1.0);
    families::bodies_of(prj, key)
        .iter()
        .enumerate()
        // Review R51.23: only the body chosen.
        .filter(|(i, b)| b.join == Join::Difference && Some(*i) == chosen && (context || own_body(b, row) || changed_body(b, row)))
        .map(|(_, b)| b)
        .filter_map(|b| {
            let one = Body { repeat: String::new(), join: Join::Union, ..b.clone() };
            let mesh = openecraft_parts::bodies::mesh(std::slice::from_ref(&one), &values);
            (!mesh.vertices.is_empty()).then(|| {
                let (lo, hi) = mesh.bounds();
                (std::array::from_fn(|k| lo[k] - zero[k]), std::array::from_fn(|k| hi[k] - zero[k]))
            })
        })
        .collect()
}

/// The condition `when` of a body in words, with the names of the values of family
/// `key` (`usb` → USB charger, `!ip44` → not IP44 with hinged lid, `a|b` → a or b).
pub fn condition_text(prj: &Project, key: &str, when: &[String]) -> String {
    let os = families::options(prj, key);
    let known = known_names(prj, key);
    let name = |k: &str| -> String {
        // Decision A-R52: the number is `count` in every language.
        if let Some(n) = k.strip_prefix("count") {
            return format!("count {}", n.trim());
        }
        // A name that is no value is marked as the check below the field says (R35.7).
        match os.iter().find(|(_, o)| o.key == k) {
            Some((f, o)) => families::name_of(f, &o.name),
            None if known.iter().any(|x| x == k) => families::constant_title(k),
            None => tr_fmt!("{} (unknown)", k),
        }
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

/// The field Visible when in Expert (concept v2 3.2, review R43.2): each term of `when` by
/// the names of the values (a click takes it out), + the menu of the values, and the keys
/// as text to type behind the button Keys (a|b, !a, count>1). Whether `when` changed.
pub fn condition_field(ui: &mut egui::Ui, prj: &Project, key: &str, id: egui::Id, when: &mut Vec<String>) -> bool {
    let typing_id = id.with("keys");
    let mut typing: bool = ui.data(|d| d.get_temp(typing_id)).unwrap_or(false);
    let mut out: Option<Vec<String>> = None;
    ui.horizontal_wrapped(|ui| {
        if typing {
            let text_id = id.with("text");
            let mut text: String = ui.data(|d| d.get_temp(text_id)).unwrap_or_else(|| when.join(" "));
            let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(140.0).hint_text(tr("always")));
            if r.changed() {
                ui.data_mut(|d| d.insert_temp(text_id, text.clone()));
            }
            if r.lost_focus() {
                ui.data_mut(|d| d.remove::<String>(text_id));
                out = Some(text.split_whitespace().map(String::from).collect());
            }
        } else {
            if when.is_empty() {
                ui.weak(tr("always"));
            }
            for (i, t) in when.iter().enumerate() {
                if ui.small_button(condition_text(prj, key, std::slice::from_ref(t))).on_hover_text(tr_fmt!("{}: a click takes it out of the condition", t)).clicked() {
                    let mut new = when.clone();
                    new.remove(i);
                    out = Some(new);
                }
            }
        }
        if let Some(t) = ui.menu_button("+", |ui| condition_menu(ui, prj, key)).inner.flatten() {
            let mut new = out.clone().unwrap_or_else(|| when.clone());
            new.retain(|w| *w != t);
            new.push(t);
            out = Some(new);
        }
        if ui.selectable_label(typing, tr("Keys")).on_hover_text(tr("Write the condition with the keys of the values: space: and; a|b: either; !a: not; count>1: the number")).clicked() {
            typing = !typing;
            ui.data_mut(|d| d.insert_temp(typing_id, typing));
        }
    });
    match out {
        Some(new) if new != *when => {
            *when = new;
            true
        }
        _ => false,
    }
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
        Shape::Pyramid { .. } => tr("Pyramid"),
    }];
    match repeat_of(b) {
        Repeat::PerCount => parts.push(tr("per piece")),
        Repeat::Grows => parts.push(tr("grows")),
        Repeat::After => parts.push(tr("after the pieces")),
        Repeat::Once => {}
    }
    match b.join {
        Join::Difference => parts.push(tr("cut away")),
        Join::Intersection => parts.push(tr("common part")),
        Join::Union => {}
    }
    parts.join(" · ")
}

/// The kind of a mark at a row of the structure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    /// How it repeats or is joined (grey).
    Repeat,
    /// A value changes it (green).
    Changed,
    /// Taken over from the base family or set here instead (blue).
    Taken,
    /// The layer it applies in (violet).
    Layer,
}

impl Tag {
    /// Fill, frame and text of the chip (the colours of the mocks: concept v2 0.10, F2),
    /// darker fills on a dark background.
    pub fn colours(self, dark: bool) -> [egui::Color32; 3] {
        use egui::Color32 as C;
        let rgb = |c: [u8; 3]| C::from_rgb(c[0], c[1], c[2]);
        match (self, dark) {
            (Tag::Repeat, true) => [C::from_rgb(44, 46, 52), rgb(marks::GREY), C::from_rgb(190, 193, 200)],
            (Tag::Repeat, false) => [C::from_rgb(236, 237, 240), rgb(marks::GREY), C::from_rgb(70, 72, 78)],
            (Tag::Changed, true) => [C::from_rgb(0x17, 0x3a, 0x2b), C::from_rgb(0x2f, 0x9c, 0x6a), C::from_rgb(0x9b, 0xe3, 0xbf)],
            (Tag::Changed, false) => [C::from_rgb(222, 244, 230), rgb(marks::CHANGED), C::from_rgb(24, 100, 52)],
            (Tag::Taken, true) => [C::from_rgb(0x1f, 0x35, 0x50), C::from_rgb(0x3d, 0x6f, 0xa8), C::from_rgb(0xa9, 0xcd, 0xf5)],
            (Tag::Taken, false) => [C::from_rgb(224, 236, 250), rgb(marks::TAKEN), C::from_rgb(28, 74, 140)],
            (Tag::Layer, true) => [C::from_rgb(0x3b, 0x2a, 0x55), C::from_rgb(0x7a, 0x52, 0xb8), C::from_rgb(0xe6, 0xd6, 0xff)],
            (Tag::Layer, false) => [C::from_rgb(238, 228, 252), rgb(marks::MODE), C::from_rgb(84, 40, 150)],
        }
    }
}

/// The marks at the row of body `b` of family `key` (Mock 17, review R44.6): how it
/// repeats and is joined, and with which values it changes ("with IP55").
pub fn row_marks(prj: &Project, key: &str, b: &Body) -> Vec<(String, Tag)> {
    let mut out = repeat_marks(repeat_of(b));
    match b.join {
        Join::Difference => out.push((tr("cut away").to_string(), Tag::Repeat)),
        Join::Intersection => out.push((tr("common part").to_string(), Tag::Repeat)),
        Join::Union => {}
    }
    for c in &b.changes {
        if !c.when.is_empty() {
            out.push((condition_text(prj, key, &c.when), Tag::Changed));
        }
    }
    out
}

/// The grey mark of how a body or an element repeats (none drawn once): the same in the
/// structure of 2D and 3D.
pub fn repeat_marks(r: Repeat) -> Vec<(String, Tag)> {
    match r {
        Repeat::PerCount => vec![(tr("per piece").to_string(), Tag::Repeat)],
        Repeat::Grows => vec![(tr("grows").to_string(), Tag::Repeat)],
        Repeat::After => vec![(tr("after the pieces").to_string(), Tag::Repeat)],
        Repeat::Once => Vec::new(),
    }
}

/// A mark of a row as a small filled chip (Mock 17).
pub fn tag_chip(ui: &mut egui::Ui, text: &str, tag: Tag) -> egui::Response {
    let [fill, frame, ink] = tag.colours(ui.visuals().dark_mode);
    egui::Frame::new().fill(fill).stroke(Stroke::new(1.0, frame)).corner_radius(6.0).inner_margin(egui::Margin::symmetric(5, 0)).show(ui, |ui| {
        ui.label(RichText::new(text).small().color(ink));
    }).response
}

/// The menu of body `i` in the structure and on the model (review R44.8): what the ribbon
/// does with it, and Into group › with the groups of the family `groups` (key, name) and a
/// new one (review R46.10); gives what was chosen.
pub fn body_menu(ui: &mut egui::Ui, (i, b): (usize, &Body), groups: &[(String, String)], values: &[(String, String)], expert: bool) -> Option<BodyOp> {
    let group = b.group.as_str();
    let mut out = None;
    // In the order of Mock e29: its name, what is done with it, when it is seen, the values
    // it is changed or hidden with, how it repeats and joins, its group.
    ui.label(RichText::new(families::translated(&b.name)).strong());
    ui.separator();
    for (icon, text, op) in [
        (Icon::Copy, tr("Duplicate"), BodyOp::Duplicate(i)),
        (Icon::Delete, tr("Delete"), BodyOp::Remove(i)),
        (Icon::Rotate, tr("Rotate"), BodyOp::Turn(i)),
        (Icon::Mirror, tr("Mirror"), BodyOp::Mirror(i)),
        (Icon::ChevronUp, tr("Move up"), BodyOp::Move(i, true)),
        (Icon::ChevronDown, tr("Move down"), BodyOp::Move(i, false)),
    ] {
        if icons::text_button(ui, icon, text).clicked() {
            out = Some(op);
            ui.close();
        }
    }
    if !values.is_empty() {
        ui.separator();
        if expert {
            ui.menu_button(tr("Visible when"), |ui| {
                if ui.selectable_label(b.when.is_empty(), tr("Base form")).clicked() {
                    out = Some(BodyOp::When(i, Vec::new()));
                    ui.close();
                }
                for (k, name) in values {
                    if ui.selectable_label(b.when == [k.clone()], name).clicked() {
                        out = Some(BodyOp::When(i, vec![k.clone()]));
                        ui.close();
                    }
                }
            }).response.on_hover_text(tr("When the body is there: always (the base form) or with a value; the menu puts it on another layer"));
        }
        if b.when.is_empty() {
            for (change, title) in [(true, tr("Change with")), (false, tr("Hide with"))] {
                ui.menu_button(title, |ui| {
                    for (k, name) in values {
                        let text = if change { tr_fmt!("Change with {}...", name) } else { tr_fmt!("Hide with {}", name) };
                        if ui.button(text).clicked() {
                            out = Some(if change { BodyOp::ChangeWith(i, k.clone()) } else { BodyOp::HideWith(i, k.clone()) });
                            ui.close();
                        }
                    }
                });
            }
        }
    }
    ui.separator();
    let how = repeat_of(b);
    ui.menu_button(tr("Repeat"), |ui| {
        for (r, name) in [(Repeat::Once, tr("Once")), (Repeat::PerCount, tr("Per piece")), (Repeat::Grows, tr("Grows with")), (Repeat::After, tr("After the pieces"))] {
            if ui.selectable_label(how == r, name).clicked() {
                out = Some(BodyOp::Repeat(i, r));
                ui.close();
            }
        }
    });
    ui.menu_button(tr("Join"), |ui| {
        for (j, name) in [(Join::Union, tr("Add")), (Join::Difference, tr("Cut away")), (Join::Intersection, tr("Keep the common part"))] {
            if ui.selectable_label(b.join == j, name).clicked() {
                out = Some(BodyOp::Join(i, j));
                ui.close();
            }
        }
    });
    ui.separator();
    ui.menu_button(tr("Into group"), |ui| {
        for (k, name) in groups {
            if ui.selectable_label(group == k, name).clicked() {
                out = Some(BodyOp::IntoGroup(i, k.clone()));
                ui.close();
            }
        }
        if !group.is_empty() && ui.button(tr("Out of the group")).clicked() {
            out = Some(BodyOp::IntoGroup(i, String::new()));
            ui.close();
        }
        if icons::text_button(ui, Icon::Plus, tr("New group")).on_hover_text(tr("A new group with this body in it, seen while the value edited is chosen")).clicked() {
            out = Some(BodyOp::Group(i));
            ui.close();
        }
    }).response.on_hover_text(tr("A group keeps bodies together: they are seen under its condition and listed under its name"));
    out
}

/// A field of a body a value can change (concept v2 3.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Colour,
    Place,
    Size,
}

/// The conditions of the changes of body `b` that set `field`, in their order (the first
/// that holds wins).
pub fn field_changes(b: &Body, field: Field) -> Vec<Vec<String>> {
    b.changes
        .iter()
        .filter(|c| match field {
            Field::Colour => c.color.is_some(),
            Field::Place => c.at.is_some(),
            Field::Size => c.size.is_some(),
        })
        .map(|c| c.when.clone())
        .collect()
}

/// The green marks "with IP55" at a field of body `b` (Mock 12, review R44.10).
fn field_marks(ui: &mut egui::Ui, prj: &Project, key: &str, b: &Body, field: Field) {
    for when in field_changes(b, field) {
        tag_chip(ui, &condition_text(prj, key, &when), Tag::Changed);
    }
}

/// Body `b` with a change of `field` under the condition `when` added (review R47.18, concept
/// 3.3: "with …" at every field in Expert), starting from what the field is now.
pub fn field_with(b: &mut Body, field: Field, when: &str) {
    let mut c = openecraft_parts::bodies::BodyChange { when: vec![when.to_string()], ..Default::default() };
    match field {
        Field::Colour => c.color = Some(b.color),
        Field::Place => c.at = Some(b.at),
        Field::Size => c.size = Some(b.size()),
    }
    b.changes.push(c);
}

/// The menu "with …" at a field in Expert (review R47.18): the values; one chosen makes a
/// change of the field with it, edited in With values.
fn with_menu(ui: &mut egui::Ui, prj: &Project, key: &str, b: &mut Body, field: Field) -> bool {
    let menu = ui.push_id(("symed_field_with", field as u8), |ui| ui.menu_button(tr("with …"), |ui| condition_menu(ui, prj, key))).inner;
    menu.response.on_hover_text(tr("Sets this field otherwise with a value: a change under its condition, edited below in With values"));
    match menu.inner.flatten() {
        Some(t) => {
            field_with(b, field, &t);
            true
        }
        None => false,
    }
}

/// The first two changes of body `b` that set `field` swapped (Mock 13: "Change the
/// order"); gives whether there were two.
pub fn swap_first_changes(b: &mut Body, field: Field) -> bool {
    let sets = |c: &openecraft_parts::bodies::BodyChange| match field {
        Field::Colour => c.color.is_some(),
        Field::Place => c.at.is_some(),
        Field::Size => c.size.is_some(),
    };
    let found: Vec<usize> = b.changes.iter().enumerate().filter(|(_, c)| sets(c)).map(|(i, _)| i).take(2).collect();
    match found[..] {
        [i, j] => {
            b.changes.swap(i, j);
            true
        }
        _ => false,
    }
}

/// The hint of a field two values change (Mock 13, concept v2 3.5): which one wins.
pub fn conflict_text(prj: &Project, key: &str, b: &Body, field: Field) -> Option<String> {
    let list = field_changes(b, field);
    // Review R48 M9: only changes that can hold together; values of a choice of one never do.
    let (first, second) = list.iter().enumerate().find_map(|(i, x)| {
        list[i + 1..].iter().find(|y| {
            let both: Vec<String> = x.iter().chain(y.iter()).cloned().collect();
            never_true(prj, key, &both).is_none()
        }).map(|y| (x, y))
    })?;
    let (a, c) = (condition_text(prj, key, first), condition_text(prj, key, second));
    Some(match field {
        Field::Colour => tr_fmt!("The colour with {} overrides the colour with {}: the first change that holds wins", a, c),
        Field::Place => tr_fmt!("The place with {} overrides the place with {}: the first change that holds wins", a, c),
        Field::Size => tr_fmt!("The size with {} overrides the size with {}: the first change that holds wins", a, c),
    })
}

/// Where the row of the zero point leaves its click for the editor.
pub const ZERO_ROW: &str = "symed_zero_row";

/// Where a menu of a body leaves what was chosen for the next frame.
pub const MENU_OP: &str = "symed_body_menu_op";

/// The menu of body `i` of family `key`, the same in the structure and on the model in 3D
/// (reviews R47.9–R47.11); what is chosen is done by the structure.
pub fn shared_body_menu(ui: &mut egui::Ui, prj: &Project, key: &str, (i, b): (usize, &Body), expert: bool) {
    let named: Vec<(String, String)> = families::body_groups(prj, key).iter().map(|(_, g)| (g.key.clone(), families::translated(&g.name))).collect();
    let values: Vec<(String, String)> = families::options(prj, key).into_iter().filter(|(_, o)| !o.key.starts_with(lay::COUNT_ABOVE)).map(|(_, o)| (o.key.clone(), families::translated(&o.name))).collect();
    if let Some(op) = body_menu(ui, (i, b), &named, &values, expert) {
        ui.data_mut(|d| d.insert_temp(egui::Id::unique(MENU_OP), op));
    }
}

/// What the list of the structure shows (concept v2, Mock 17): all, what is seen with the
/// value edited, what has a condition, what is taken over from the base, what is the
/// family's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Value,
    Conditioned,
    Inherited,
    Own,
}

impl Filter {
    pub const ALL: [Filter; 5] = [Filter::All, Filter::Value, Filter::Conditioned, Filter::Inherited, Filter::Own];

    pub fn title(self) -> &'static str {
        match self {
            Filter::All => tr_const!("All"),
            Filter::Value => tr_const!("With the value"),
            Filter::Conditioned => tr_const!("With a condition"),
            Filter::Inherited => tr_const!("Taken over"),
            Filter::Own => tr_const!("Own"),
        }
    }
}

/// Whether body `b` is listed under `filter` with `search` (part of its name, any case);
/// `value` is the value edited, `inherited` whether the bodies come from the base family.
/// A body hidden by the value (`!value`) is listed too, under "hidden" ([`hidden_by`]).
/// `group` is the condition of the group of the body: a body of a group with a condition
/// has a condition too.
pub fn listed(b: &Body, group: &[String], (filter, search): (Filter, &str), value: Option<&str>, inherited: bool) -> bool {
    let name = families::translated(&b.name).to_lowercase();
    if !search.trim().is_empty() && !name.contains(&search.trim().to_lowercase()) && !b.name.to_lowercase().contains(&search.trim().to_lowercase()) {
        return false;
    }
    match filter {
        Filter::All => true,
        Filter::Value => value.is_none_or(|v| (b.when.is_empty() && group.is_empty()) || mentions(&b.when, v) || mentions(group, v) || changed_by(b, v)),
        Filter::Conditioned => !b.when.is_empty() || !group.is_empty(),
        Filter::Inherited => inherited,
        Filter::Own => !inherited,
    }
}

/// Whether body `b` of family `key` is one of its base family as it is: a change of
/// another body makes the whole list the family's own, this one stays inherited (found in
/// the walk of f0b50302: the filter "Own" listed the bodies taken over).
pub fn taken_over(prj: &Project, key: &str, b: &Body) -> bool {
    families::get(prj, key).is_some_and(|f| !f.parent.is_empty() && families::bodies_of(prj, &f.parent).contains(b))
}

/// Whether body `b` is hidden while `value` is chosen (its condition says `!value`).
pub fn hidden_by(b: &Body, value: &str) -> bool {
    b.when.iter().any(|t| t.split('|').all(|x| x == format!("!{value}")))
}

/// Family `key` without group `gk` (review R51.25): its bodies stay, without a group.
pub fn without_group(prj: &Project, key: &str, gk: &str) -> Option<DeviceFamily> {
    let mut own = families::editable(families::get(prj, key)?);
    let mut groups: Vec<openecraft_core::model::families::BodyGroup> = families::body_groups(prj, key).into_iter().map(|(_, g)| g.clone()).collect();
    groups.retain(|g| g.key != gk);
    let bodies: Vec<Body> = families::bodies_of(prj, key).into_iter().map(|b| if b.group == gk { Body { group: String::new(), ..b } } else { b }).collect();
    families::put_bodies(prj, &mut own, bodies);
    own.groups = groups;
    Some(own)
}

/// The line "Group" of a body (reviews R43.13, R51.25): a group of the family chosen,
/// a new one made with the body in it, the group deleted; gives the group chosen.
pub fn group_line(ui: &mut egui::Ui, prj: &Project, key: &str, (i, now): (usize, &str), edits: &mut Vec<Edit>) -> Option<String> {
    let groups = families::body_groups(prj, key);
    let name_of = |k: &str| groups.iter().find(|(_, g)| g.key == k).map_or_else(|| tr("none").to_string(), |(_, g)| families::translated(&g.name));
    let mut pick = now.to_string();
    egui::ComboBox::from_id_salt(("symed_body_group_line", i)).width(150.0).selected_text(name_of(now)).show_ui(ui, |ui| {
        ui.selectable_value(&mut pick, String::new(), tr("none"));
        for (_, g) in &groups {
            ui.selectable_value(&mut pick, g.key.clone(), families::translated(&g.name));
        }
        ui.separator();
        if icons::text_button(ui, Icon::Plus, tr("New group")).on_hover_text(tr("A new group with this body in it, seen while the value edited is chosen")).clicked() {
            ui.data_mut(|d| d.insert_temp(egui::Id::unique(MENU_OP), BodyOp::Group(i)));
        }
    });
    if !now.is_empty() && icons::button(ui, Icon::Delete, tr("Delete group: its bodies stay, without a group")).clicked() {
        if let Some(own) = without_group(prj, key, now) {
            edits.push(Edit::Family(Box::new(own)));
        }
        return None;
    }
    (pick != now).then_some(pick)
}

/// Family `f` with a new group of bodies named `name`, seen while `when` holds (empty:
/// always), the groups of its base family taken over first; gives its key.
pub fn add_group(f: &mut DeviceFamily, taken: &[openecraft_core::model::families::BodyGroup], name: &str, when: &[String]) -> String {
    if f.groups.is_empty() {
        f.groups = taken.to_vec();
    }
    let key = (1..).map(|n| format!("g{n}")).find(|k| !f.groups.iter().any(|g| &g.key == k)).unwrap_or_default();
    f.groups.push(openecraft_core::model::families::BodyGroup { key: key.clone(), name: name.into(), when: when.to_vec(), ..Default::default() });
    key
}

/// What a cell of the overview of the conditions says (Mock 17): the body is there with
/// the value, is changed by it (review R47.24: what it changes, "colour, place"), or is
/// not there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    Seen,
    Changed(String),
    Hidden,
}

/// What value `k` changes of body `b` in words (review R47.24, Mock 19): the fields of its
/// changes, and the place where a number of the body names the value.
pub fn changed_fields(b: &Body, k: &str) -> String {
    let mut what: Vec<String> = b.changes.iter().filter(|c| mentions(&c.when, k)).map(change_text).filter(|t| !t.is_empty()).collect();
    let names = |e: &str| e.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|t| t == k);
    if [&b.raise, &b.shift].into_iter().any(|e| names(e)) {
        what.push(tr("place").to_string());
    }
    if names(&b.grow) || b.steps.iter().any(|e| names(e)) {
        what.push(tr("size").to_string());
    }
    let mut out: Vec<String> = Vec::new();
    for w in what.iter().flat_map(|w| w.split(", ")) {
        if !out.iter().any(|x| x == w) {
            out.push(w.to_string());
        }
    }
    out.join(", ")
}

/// The overview of the conditions of family `key` (concept v2, Mock 17, Expert): its
/// columns, the base form and each value (with the names shown), its rows, each body with
/// what it does in each column, `look` the variant looked at.
pub fn conditions_table(prj: &Project, key: &str, look: &str) -> (Vec<String>, Vec<(String, Vec<Cell>)>) {
    let os = families::options(prj, key);
    let mut columns = vec![tr("Base form").to_string()];
    columns.extend(os.iter().map(|(f, o)| families::name_of(f, &o.name)));
    let groups = families::body_groups(prj, key);
    let rows = families::bodies_of(prj, key)
        .iter()
        .map(|b| {
            let group_when: Vec<String> = groups.iter().find(|(_, g)| g.key == b.group).map(|(_, g)| g.when.clone()).unwrap_or_default();
            let cell = |shown: &[String], value: Option<&str>| {
                let values = values_for(prj, key, look, shown);
                if !openecraft_parts::bodies::holds(&b.when, &values) || !openecraft_parts::bodies::holds(&group_when, &values) {
                    Cell::Hidden
                } else if let Some(v) = value.filter(|v| changed_by(b, v)) {
                    Cell::Changed(changed_fields(b, v))
                } else {
                    Cell::Seen
                }
            };
            let mut cells = vec![cell(&[], None)];
            cells.extend(os.iter().map(|(_, o)| cell(std::slice::from_ref(&o.key), Some(&o.key))));
            (families::translated(&b.name), cells)
        })
        .collect();
    (columns, rows)
}

/// The groups of a family with the key of the one just made.
type MadeGroup = (Vec<openecraft_core::model::families::BodyGroup>, String);

/// The search, the filters (Mock 17) and the button New group above the list of bodies;
/// gives the filter, the search and the groups of the family with the key of a group
/// made (review R43.13: with the mouse, seen with the value edited).
fn filter_bar(ui: &mut egui::Ui, prj: &Project, (key, row): (&str, &Row), valued: bool) -> (Filter, String, Option<MadeGroup>) {
    let fid = ui.make_persistent_id("symed_bodies_filter");
    let (mut filter, mut search): (Filter, String) = ui.data(|d| d.get_temp(fid)).unwrap_or_default();
    let mut made = None;
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::TextEdit::singleline(&mut search).desired_width(110.0).hint_text(tr("Search")));
        for x in Filter::ALL.into_iter().filter(|x| *x != Filter::Value || valued) {
            if ui.selectable_label(filter == x, tr(x.title())).clicked() {
                filter = x;
            }
        }
        if icons::text_button(ui, Icon::Plus, tr("New group")).on_hover_text(tr("A new group of bodies seen while the value edited is chosen (always over the base form): the body chosen goes into it, further ones by their right click › Into group")).clicked() {
            if let Some(f) = families::get(prj, key) {
                let mut own = families::editable(f);
                let taken: Vec<_> = families::body_groups(prj, key).into_iter().map(|(_, g)| g.clone()).collect();
                let n = taken.len() + 1;
                let g = add_group(&mut own, &taken, &tr_fmt!("Group {}", n), &condition_of_row(row));
                made = Some((own.groups, g));
            }
        }
    });
    if filter == Filter::Value && !valued {
        filter = Filter::All;
    }
    ui.data_mut(|d| d.insert_temp(fid, (filter, search.clone())));
    (filter, search, made)
}

/// The bodies of family `key` as the pane Structure at the left lists them (R33.7): a
/// list grouped by condition with separators, each row with an icon, its name and what
/// it is (repeated per piece, growing). `op` comes from the ribbon's tab 3D. The settings
/// of the one chosen are below it ([`body_settings`], R34.8).
#[allow(clippy::too_many_lines)]
/// At the level Expert (review R49, Mock R48-1, 2) `ex` holds the values of the preview
/// and the group chosen: each row shows the number of its rules and is grey when the rules
/// hide it, a group is chosen by its head.
#[allow(clippy::too_many_arguments)]
pub fn structure(ui: &mut egui::Ui, prj: &Project, (key, row, expert): (&str, &Row, bool), (chosen_body, chosen_point, op): (&mut Option<usize>, &mut Option<usize>, Option<BodyOp>), mut ex: Option<(&openecraft_parts::bodies::Values, &mut Option<String>)>, edits: &mut Vec<Edit>) {
    let Some(f) = families::get(prj, key) else { return };
    let inherited = f.bodies.is_none();
    let mut bodies: Vec<Body> = families::bodies_of(prj, key).to_vec();
    let mut chosen = chosen_body.filter(|i| *i < bodies.len());
    let mut changed = false;
    let mut grouped_by_ribbon: Option<MadeGroup> = None;
    // A menu of a body (review R44.8) asked in the frame before.
    let op = op.or_else(|| ui.data_mut(|d| { let id = egui::Id::unique(MENU_OP); let o = d.get_temp::<BodyOp>(id); d.remove::<BodyOp>(id); o }));
    if let Some(op) = &op {
        let op = match op {
            BodyOp::Add(kind) => BodyOp::AddWhen(*kind, condition_of_row(row)),
            // Review R48.15: a copy made in a value is that value's (not repeated per piece).
            BodyOp::Duplicate(i) if matches!(row, Row::Option(_)) => BodyOp::DuplicateWhen(*i, condition_of_row(row)),
            BodyOp::Paste(b) if matches!(row, Row::Option(_)) => BodyOp::Paste(Box::new(pasted(b, &condition_of_row(row)))),
            BodyOp::Paste(b) => BodyOp::Paste(Box::new(pasted(b, &[]))),
            other => other.clone(),
        };
        if let BodyOp::Group(i) = op {
            // Arrange › Group (concept v2 0.5): a new group with the body chosen in it.
            let mut own = families::editable(f);
            let taken: Vec<_> = families::body_groups(prj, key).into_iter().map(|(_, g)| g.clone()).collect();
            let g = add_group(&mut own, &taken, &tr_fmt!("Group {}", taken.len() + 1), &condition_of_row(row));
            chosen = Some(i);
            grouped_by_ribbon = Some((own.groups, g));
        } else if let BodyOp::ChangeWith(i, v) = &op {
            // Changed with a value (Mock e29): that value edited, the body still chosen.
            chosen = Some(*i);
            ui.data_mut(|d| d.insert_temp(egui::Id::unique(ROW_REQUEST), Row::Option(v.clone())));
        } else if let (BodyOp::Remove(i), true, false) = (&op, expert, super::del_choice(ui.ctx()) == Some(true)) {
            // Review R50.20 (A-R49.12): in Expert too Del first hides the body (its base value
            // of Visible No) and asks at the bottom of the drawing area whether to delete it
            // entirely.
            if let Some(b) = bodies.get_mut(*i) {
                b.rules = super::expert::with_visible_base(&b.rules, "nein");
                let text = tr_fmt!("{} hidden (Visible: No)", families::translated(&b.name)).to_string();
                if super::del_choice(ui.ctx()).is_some() {
                    super::toast(ui.ctx(), text, true);
                } else {
                    super::toast_whole(ui.ctx(), text, key, *i);
                }
                chosen = None;
            }
            changed = true;
        } else if let (BodyOp::Remove(i), Row::Option(v)) = (&op, row) {
            // Review R47.14: deleted while a value is edited, a body taken over is hidden
            // with the value, as the key Delete does.
            match bodies.get_mut(*i) {
                Some(b) if !v.starts_with(lay::COUNT_ABOVE) && !own_body(b, row) && super::del_choice(ui.ctx()) != Some(true) => {
                    b.when.push(format!("!{v}"));
                    hidden_message(ui.ctx(), prj, key, (&b.name, *i), v);
                    chosen = None;
                }
                _ => chosen = apply(&mut bodies, &op, chosen),
            }
            changed = true;
        } else {
            chosen = apply(&mut bodies, &op, chosen);
            changed = true;
        }
    }
    ui.label(RichText::new(tr("Bodies of the 3D model")).strong()).on_hover_text(tr("Boxes, cylinders and outlines placed from the zero point; each with a condition on the parameters, repeated or growing with the number. A click here or on the model chooses one."));
    if inherited && !bodies.is_empty() {
        ui.add(egui::Label::new(RichText::new(tr("Taken over from the base family: a change makes them the family's own.")).weak()).wrap());
    }
    if bodies.is_empty() {
        ui.add(egui::Label::new(RichText::new(tr("No bodies yet: New box, New cylinder or New extrusion in the ribbon's tab 3D.")).weak()).wrap());
    }
    // Search and filter (Mock 17), kept while the editor is open; a new group.
    let value = match row {
        Row::Option(v) if !v.starts_with(openecraft_core::symbols::layers::COUNT_ABOVE) => Some(v.clone()),
        _ => None,
    };
    let (filter, search, made) = filter_bar(ui, prj, (key, row), value.is_some());
    let made = made.or(grouped_by_ribbon);
    let mut new_groups: Option<Vec<openecraft_core::model::families::BodyGroup>> = None;
    if let Some((groups, g)) = made {
        if let Some(i) = chosen {
            bodies[i].group = g;
            changed = true;
        }
        new_groups = Some(groups);
    }
    // Chosen on the model: its row is scrolled into view (R38.4).
    let reveal = to_reveal(ui, "symed_bodies", &format!("{chosen:?}"));
    if ex.is_some() {
        ui.label(RichText::new(tr("Number = rules on the element · grey = not seen in the preview")).weak().small());
    }
    // Review R51.3: the scroll bar takes its own room, the marks at the right stay seen.
    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
    egui::ScrollArea::vertical().id_salt("symed_bodies").auto_shrink([false, false]).show(ui, |ui| {
        // The groups of the family first (concept v2 3.4, Mock 17), each with its condition,
        // then the other bodies by their condition.
        let family_groups = families::body_groups(prj, key);
        let mut sections: Vec<(String, String, Vec<usize>, Option<String>)> = family_groups
            .iter()
            .map(|(_, g)| {
                let when = if g.when.is_empty() { tr("always").to_string() } else { condition_text(prj, key, &g.when) };
                (format!("{} · {}", families::translated(&g.name), when), g.when.join(" "), bodies.iter().enumerate().filter(|(_, b)| b.group == g.key).map(|(i, _)| i).collect(), Some(g.key.clone()))
            })
            .collect();
        let grouped = |b: &Body| family_groups.iter().any(|(_, g)| g.key == b.group);
        for (when, list) in groups(&bodies) {
            let list: Vec<usize> = list.into_iter().filter(|i| !grouped(&bodies[*i])).collect();
            let title = if when.is_empty() { tr("Always").to_string() } else { condition_text(prj, key, &when) };
            sections.push((title, if when.is_empty() { tr("Bodies without a condition").to_string() } else { when.join(" ") }, list, None));
        }
        // Filtered (Mock 17): what is hidden with the value comes last, under a title of its own.
        let mut hidden: Vec<usize> = Vec::new();
        for (_, _, list, _) in sections.iter_mut() {
            list.retain(|i| {
                let b = &bodies[*i];
                if let (Filter::Value, Some(v)) = (filter, value.as_deref()) {
                    if hidden_by(b, v) {
                        hidden.push(*i);
                        return false;
                    }
                }
                let group: &[String] = family_groups.iter().find(|(_, g)| g.key == b.group).map_or(&[], |(_, g)| &g.when);
                listed(b, group, (filter, &search), value.as_deref(), inherited || taken_over(prj, key, b))
            });
        }
        if let (false, Some(v)) = (hidden.is_empty(), value.as_deref()) {
            sections.push((tr_fmt!("Hidden with {}", condition_text(prj, key, &[v.to_string()])), String::new(), hidden, None));
        }
        // A group is shown also while it is empty: its menu (right click) renames it, sets
        // when it is seen or deletes it.
        for (title, tip, list, group) in sections.into_iter().filter(|(_, _, l, g)| !l.is_empty() || (g.is_some() && filter == Filter::All && search.is_empty())) {
            ui.add_space(2.0);
            let head = match (&group, ex.as_mut()) {
                // Expert: the group is chosen by its head, its rules edited in the properties.
                (Some(gk), Some((values, chosen_group))) => {
                    let t = openecraft_core::families::rules::Target::Group(gk.clone());
                    let name = family_groups.iter().find(|(_, g)| &g.key == gk).map(|(_, g)| families::translated(&g.name)).unwrap_or_default();
                    let on = chosen_group.as_deref() == Some(gk.as_str());
                    let r = ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            super::expert::count_box(ui, super::expert::rule_count(prj, key, &t));
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                let seen = super::expert::seen_with(prj, key, &t, values);
                                let text = RichText::new(format!("⏷ {name}  ·  {}", tr("Group")));
                                ui.add(egui::Button::selectable(on, if seen { text } else { text.weak() }).truncate())
                            })
                            .inner
                        })
                        .inner
                    });
                    if r.inner.clicked() {
                        **chosen_group = Some(gk.clone());
                        chosen = None;
                        *chosen_point = None;
                    }
                    r.inner.on_hover_text(tr("A click chooses the group: its rules in the properties. Right click: rename the group, delete it"))
                }
                _ => ui.add(egui::Label::new(RichText::new(title).weak()).truncate().sense(Sense::click())).on_hover_text(if group.is_some() { tr("Right click: rename the group, set when it is seen, delete it").to_string() } else { tip.clone() }),
            };
            if let Some(gk) = &group {
                head.context_menu(|ui| {
                    if let Some(g) = group_menu(ui, prj, key, gk, chosen) {
                        new_groups = Some(g);
                    }
                });
            }
            ui.separator();
            // An empty group says how bodies come into it (review R46.10).
            if group.is_some() && list.is_empty() {
                ui.add(egui::Label::new(RichText::new(tr("Empty: right click a body › Into group, or choose a body and Arrange › Group")).weak().italics()).wrap());
            }
            for i in list {
                let b = &bodies[i];
                let icon = match b.shape {
                    Shape::Box { .. } => Icon::Cube,
                    Shape::Cylinder { .. } => Icon::Cylinder,
                    Shape::Extrusion { .. } => Icon::Polygon,
                    Shape::Pyramid { .. } => Icon::Pyramid,
                };
                let on = chosen == Some(i);
                // Reviews R50.4, R50.9: the right side first (the number of rules, the chain,
                // the marks), the name truncated in what is left, so nothing lies over it.
                let r = ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ex.is_some() {
                            let n = super::expert::rule_count(prj, key, &openecraft_core::families::rules::Target::Body(i));
                            super::expert::count_box(ui, n);
                        }
                        // In Expert the kind says it beside the name (Mock R48-1).
                        for (text, tag) in row_marks(prj, key, b).into_iter().rev().filter(|_| ex.is_none()) {
                            tag_chip(ui, &text, tag);
                        }
                        // Taken over from the base family: a blue chain (review R44.11).
                        if inherited || taken_over(prj, key, b) {
                            let from = families::get(prj, &f.parent).map_or_else(|| f.parent.clone(), |x| families::translated(&x.name));
                            super::chain_mark(ui, &from);
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                            // Review R48.16: the shape in the colour of the text, not of the body.
                            icons::paint(ui.painter(), rect, icon, if on { ui.visuals().selection.stroke.color } else { ui.visuals().text_color() });
                            // Built-in names in the language shown (R32.2), names of the user as entered.
                            let name = families::translated(&b.name);
                            let seen = ex.as_ref().is_none_or(|(values, _)| super::expert::seen_with(prj, key, &openecraft_core::families::rules::Target::Body(i), values));
                            let label = if ex.is_some() { format!("{name}  ·  {}", kind_text(b)) } else { name };
                            ui.add(egui::Button::selectable(on, if seen { RichText::new(label) } else { RichText::new(label).weak() }).truncate())
                        })
                        .inner
                    })
                    .inner
                });
                let r = egui::InnerResponse { inner: r.inner.on_hover_text(kind_text(b)), response: r.response };
                r.inner.context_menu(|ui| shared_body_menu(ui, prj, key, (i, b), expert));
                if on && reveal {
                    r.inner.scroll_to_me(Some(egui::Align::Center));
                }
                if r.inner.clicked() {
                    chosen = Some(i);
                    *chosen_point = None;
                    if let Some((_, g)) = ex.as_mut() {
                        **g = None;
                    }
                    seen(ui, "symed_bodies", &format!("{chosen:?}"));
                }
            }
        }
        // The connection points (reviews R41.1, R41.15): placed by themselves, chosen here or
        // on the model and moved by their arrows; not deleted (the family page sets them).
        let points = families::connections_of(prj, key);
        if !points.is_empty() {
            ui.add_space(2.0);
            ui.add(egui::Label::new(RichText::new(tr("Connections of the device")).weak())).on_hover_text(tr("The connections of the family (set on its page): each has its point on the model, moved by its arrows, not deleted"));
            ui.separator();
            for (i, c) in points.iter().enumerate() {
                let on = *chosen_point == Some(i);
                let r = ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    ui.painter().circle_stroke(rect.center(), 4.0, Stroke::new(1.5, if on { ui.visuals().selection.stroke.color } else { openecraft_canvas::panel_ui::mesh_view::connection_colour(ui.visuals().dark_mode) }));
                    let resp = ui.add(egui::Button::selectable(on, tr_fmt!("Connection point {}", c.name)).truncate());
                    let state = if c.at.is_some() { tr("set") } else { tr("by itself") };
                    tag_chip(ui, state, Tag::Repeat);
                    for m in &c.moved {
                        tag_chip(ui, &condition_text(prj, key, &m.when), Tag::Changed);
                    }
                    if ex.is_some() {
                        let n = super::expert::rule_count(prj, key, &openecraft_core::families::rules::Target::Connection(i));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| super::expert::count_box(ui, n));
                    }
                    resp
                });
                if r.inner.clicked() {
                    *chosen_point = Some(i);
                    chosen = None;
                    if let Some((_, g)) = ex.as_mut() {
                        **g = None;
                    }
                }
            }
        }
        // The reference (review R44.1): the zero point as a row of its own, chosen it is
        // set on the model (as Points › Zero point).
        ui.add_space(2.0);
        ui.add(egui::Label::new(RichText::new(tr("Placed from")).weak())).on_hover_text(tr("What the bodies are placed from"));
        ui.separator();
        let z = families::zero_of(prj, key);
        let r = ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
            let [red, g, b] = marks::MODE;
            let c = egui::Color32::from_rgb(red, g, b);
            ui.painter().circle_stroke(rect.center(), 5.0, Stroke::new(1.5, c));
            ui.painter().line_segment([rect.center() - vec2(7.0, 0.0), rect.center() + vec2(7.0, 0.0)], Stroke::new(1.0, c));
            ui.painter().line_segment([rect.center() - vec2(0.0, 7.0), rect.center() + vec2(0.0, 7.0)], Stroke::new(1.0, c));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ex.is_some() {
                    super::expert::count_box(ui, super::expert::rule_count(prj, key, &openecraft_core::families::rules::Target::Zero));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let resp = ui.add(egui::Button::selectable(false, tr("Zero point")));
                    ui.add(egui::Label::new(RichText::new(format!("{:.0} · {:.0} · {:.0} mm", z[0], z[1], z[2])).weak().small()).truncate());
                    resp
                })
                .inner
            })
            .inner
        });
        if r.inner.on_hover_text(tr("A click sets the zero point on the model: it snaps to corners and middles")).clicked() {
            ui.data_mut(|d| d.insert_temp(egui::Id::unique(ZERO_ROW), true));
        }
    });
    *chosen_body = chosen;
    if changed || new_groups.is_some() {
        let mut own = families::editable(f);
        families::put_bodies(prj, &mut own, bodies);
        if let Some(g) = new_groups {
            own.groups = g;
        }
        edits.push(Edit::Family(Box::new(own)));
    }
}

/// The menu of group `gk` of family `key` (review R43.13): its name, when it is seen,
/// delete; gives the groups of the family when one was changed.
fn group_menu(ui: &mut egui::Ui, prj: &Project, key: &str, gk: &str, chosen: Option<usize>) -> Option<Vec<openecraft_core::model::families::BodyGroup>> {
    let mut groups: Vec<openecraft_core::model::families::BodyGroup> = families::body_groups(prj, key).into_iter().map(|(_, g)| g.clone()).collect();
    let i = groups.iter().position(|g| g.key == gk)?;
    let before = groups.clone();
    ui.horizontal(|ui| {
        ui.label(tr("Name"));
        let mut name = families::translated(&groups[i].name);
        if ui.add(egui::TextEdit::singleline(&mut name).desired_width(140.0)).changed() {
            groups[i].name = name;
        }
    });
    ui.horizontal(|ui| {
        ui.label(tr("Seen when")).on_hover_text(tr("When the bodies of the group are there: all terms hold"));
        let when = if groups[i].when.is_empty() { tr("always").to_string() } else { condition_text(prj, key, &groups[i].when) };
        ui.weak(when);
        if let Some(t) = ui.menu_button("+", |ui| condition_menu(ui, prj, key)).inner.flatten() {
            groups[i].when.retain(|w| *w != t);
            groups[i].when.push(t);
        }
        if ui.add_enabled(!groups[i].when.is_empty(), egui::Button::new(tr("Always"))).clicked() {
            groups[i].when.clear();
        }
    });
    // What is done with the body chosen and with all of the group (O43).
    let mut op = None;
    ui.separator();
    if ui.add_enabled(chosen.is_some(), egui::Button::new(tr("Move the body chosen into it"))).clicked() {
        op = chosen.map(|c| BodyOp::IntoGroup(c, gk.to_string()));
        ui.close();
    }
    if ui.add_enabled(chosen.is_some(), egui::Button::new(tr("New group from the body chosen"))).clicked() {
        op = chosen.map(BodyOp::Group);
        ui.close();
    }
    ui.menu_button(tr("Repeat for the group"), |ui| {
        for (r, name) in [(Repeat::Once, tr("Once")), (Repeat::PerCount, tr("Per piece")), (Repeat::Grows, tr("Grows with")), (Repeat::After, tr("After the pieces"))] {
            if ui.button(name).clicked() {
                op = Some(BodyOp::RepeatGroup(gk.to_string(), r));
                ui.close();
            }
        }
    });
    if let Some(op) = op {
        ui.data_mut(|d| d.insert_temp(egui::Id::unique(MENU_OP), op));
    }
    ui.separator();
    if ui.button(tr("Delete group")).on_hover_text(tr("Its bodies stay, without a group")).clicked() {
        groups.remove(i);
        ui.close();
    }
    (groups != before).then_some(groups)
}

/// The settings of body `i` of family `key` below the list (R34.8); `look` and `shown`
/// are what the model shows (where the body lies now).
/// `row`: the row edited (a value: its change of the colour, R38.13).
pub fn body_settings(ui: &mut egui::Ui, prj: &Project, (key, row): (&str, &Row), i: usize, (look, shown): (&str, &[String]), level: crate::app::symbol_editor::Level, edits: &mut Vec<Edit>) {
    let Some(f) = families::get(prj, key) else { return };
    let mut bodies: Vec<Body> = families::bodies_of(prj, key).to_vec();
    let Some(b) = bodies.get_mut(i) else { return };
    let values = values_for(prj, key, look, shown);
    let value = match row {
        Row::Option(k) if !k.starts_with(lay::COUNT_ABOVE) => Some(k.as_str()),
        _ => None,
    };
    // Review R39.9: a body the value edited does not have itself is changed by it: what is
    // set here is the change of the value (R39.5), the body itself stays.
    let prefill = condition_of_row(row);
    // The group it lies in at the top (Mock 7, review R44.18): "in group …", else "+ Group".
    if level != crate::app::symbol_editor::Level::Basic {
        ui.horizontal(|ui| {
            match families::body_groups(prj, key).into_iter().find(|(_, g)| g.key == b.group) {
                Some((_, g)) => {
                    ui.weak(tr_fmt!("in group {}", families::translated(&g.name)));
                }
                None => {
                    if ui.small_button(tr("+ Group")).on_hover_text(tr("A new group in the structure with this body in it")).clicked() {
                        ui.data_mut(|d| d.insert_temp(egui::Id::unique(MENU_OP), BodyOp::Group(i)));
                    }
                }
            }
        });
    }
    let changed = match value {
        Some(v) if !own_body(b, row) => {
            let mut edited = b.changed_by_value(v);
            let mut done = change_settings(ui, prj, (key, v), b, &mut edited);
            if done {
                b.set_change_by(v, &edited);
            }
            // Review R41.9: all settings of the body taken over (size, place, repeat, its
            // condition …), for every value; folded, so that what the value changes comes first.
            // Review R51.20: listed below, not folded, as in Expert (without „when“).
            ui.add_space(4.0);
            ui.separator();
            ui.label(RichText::new(tr("For every value")).strong());
            done |= settings(ui, prj, (key, &prefill), b, &values, level);
            done
        }
        _ => settings(ui, prj, (key, &prefill), b, &values, level),
    };
    // The group of the body (review R43.13), once the family has one.
    let mut changed = changed;
    // Review R51.25: always (a new group made here too), an existing one chosen or deleted.
    if level != crate::app::symbol_editor::Level::Basic {
        ui.horizontal(|ui| {
            ui.label(tr("Group")).on_hover_text(tr("The group the body lies in: it is seen while the condition of the group holds"));
            if let Some(g) = group_line(ui, prj, key, (i, &b.group.clone()), edits) {
                b.group = g;
                changed = true;
            }
        });
    }
    if changed {
        let mut own = families::editable(f);
        families::put_bodies(prj, &mut own, bodies);
        edits.push(Edit::Family(Box::new(own)));
    }
}

/// The settings of connection point `i` of family `key` in the 3D view (reviews R41.2,
/// R41.15): its name (set on the family page), its place from the zero point, and back to
/// where it lies by itself. It is not deleted here.
pub fn connection_settings(ui: &mut egui::Ui, prj: &Project, key: &str, i: usize, when: &[String], edits: &mut Vec<Edit>) {
    let Some(c) = families::connections_of(prj, key).into_iter().nth(i) else { return };
    let Some(now) = families::connection_point_with(prj, key, i, when) else { return };
    let zero = families::zero_of(prj, key);
    // Its own point with the value edited (review R46.6).
    let own_with = !when.is_empty() && c.moved.iter().any(|m| m.when == when);
    ui.label(RichText::new(tr_fmt!("Connection point {}", c.name)).strong());
    egui::Grid::new("symed_connection_settings").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Place (mm)")).on_hover_text(tr("From the zero point of the family (its axes in the view): x to the right, y up, z out of the wall; below zero to the left, down or into the wall"));
        let mut at: [f32; 3] = std::array::from_fn(|k| now[k] - zero[k]);
        ui.horizontal(|ui| {
            if triple(ui, &mut at, false) {
                if let Some(own) = families::connection_moved_with(prj, key, i, Some(std::array::from_fn(|k| at[k] + zero[k])), when) {
                    edits.push(Edit::Family(Box::new(own)));
                }
            }
            if own_with {
                tag_chip(ui, &condition_text(prj, key, when), Tag::Changed);
            }
        });
        ui.end_row();
        for m in c.moved.iter().filter(|m| m.when != when) {
            ui.label("");
            tag_chip(ui, &condition_text(prj, key, &m.when), Tag::Changed).on_hover_text(tr("Another place while this value is chosen: edit the value to move it"));
            ui.end_row();
        }
        if !c.when.is_empty() {
            ui.label(tr("Condition"));
            ui.label(condition_text(prj, key, &c.when));
            ui.end_row();
        }
    });
    if !when.is_empty() {
        let text = if own_with { tr_fmt!("Moved here, the point has this place with {} only", condition_text(prj, key, when)) } else { tr_fmt!("Moved here, the point gets a place of its own with {}", condition_text(prj, key, when)) };
        ui.add(egui::Label::new(RichText::new(text).weak().small()).wrap());
    }
    // Review R48.9: a connection of each piece (its name numbered per piece).
    let mut per_piece = c.per_piece;
    if families::pieces(prj, key).1 > 1 && ui.checkbox(&mut per_piece, tr("Once per piece")).on_hover_text(tr("The connection is there on every piece, its name numbered per piece")).changed() {
        if let Some(own) = connection_changed(prj, key, i, |c| c.per_piece = per_piece) {
            edits.push(Edit::Family(Box::new(own)));
        }
    }
    // Review R51.12: where each further piece of it lies, as the step of a body.
    if c.per_piece {
        ui.horizontal(|ui| {
            ui.label(tr("Step 3D (mm)")).on_hover_text(tr("How far each further piece of the connection lies; without a step one piece of the device to the right"));
            let piece = openecraft_parts::bodies::piece_size(&families::bodies_of(prj, key), &openecraft_parts::bodies::Values::from([("count".to_string(), 1.0)]));
            let mut step = c.step.unwrap_or([piece[0], 0.0, 0.0]);
            let mut changed = false;
            for (k, axis) in ["x", "y", "z"].into_iter().enumerate() {
                changed |= ui.add(egui::DragValue::new(&mut step[k]).speed(0.5).prefix(format!("{axis} "))).changed();
            }
            if changed {
                if let Some(own) = connection_changed(prj, key, i, |c| c.step = Some(step)) {
                    edits.push(Edit::Family(Box::new(own)));
                }
            }
            if c.step.is_some() && ui.small_button(tr("One piece")).on_hover_text(tr("Each further piece one piece of the device to the right")).clicked() {
                if let Some(own) = connection_changed(prj, key, i, |c| c.step = None) {
                    edits.push(Edit::Family(Box::new(own)));
                }
            }
        });
        step_2d_row(ui, prj, key, i, edits);
    }
    electrical_settings(ui, prj, key, i, edits);
    if own_with {
        if ui.button(tr("Back to the place of the base form")).on_hover_text(tr("The point lies with this value where it lies with all others")).clicked() {
            if let Some(own) = families::connection_moved_with(prj, key, i, None, when) {
                edits.push(Edit::Family(Box::new(own)));
            }
        }
    } else if c.at.is_some() && when.is_empty() && ui.button(tr("Back where it lies by itself")).on_hover_text(tr("The point goes back to the top left of the front of the model")).clicked() {
        if let Some(own) = families::connection_moved(prj, key, i, None) {
            edits.push(Edit::Family(Box::new(own)));
        }
    }
    ui.add(egui::Label::new(RichText::new(tr("Name, number and condition are set on the page of the family. Set it on the model: drag the point itself over the faces (it snaps to corners and middles), drag one of its arrows along an axis or type its place.")).weak().small()).wrap());
}

/// The potentials a connection can have (concept v2 0.3, Mock 47), as the command
/// `set_family_connection` takes them.
pub const POTENTIALS: [(&str, &str); 9] = [("", tr_const!("free")), ("L", "L"), ("L1", "L1"), ("L2", "L2"), ("L3", "L3"), ("N", "N"), ("PE", "PE"), ("control", tr_const!("Control circuit")), ("data", tr_const!("Data"))];

/// Family `key` with connection `i` of its own list changed by `change`.
/// The 2D step of connection `i` of family `key` repeated per piece (review R52.4), shown
/// in Advanced and in Expert (without rules).
pub fn step_2d_row(ui: &mut egui::Ui, prj: &Project, key: &str, i: usize, edits: &mut Vec<Edit>) {
    let Some(c) = families::connections_of(prj, key).get(i).cloned() else { return };
    // Review R52.4: the schematic repeats it per piece with a distance of its own.
    ui.horizontal(|ui| {
        ui.label(tr("Step 2D (mm)")).on_hover_text(tr("How far each further piece of the connection lies in the schematic and the other drawings; without a step that of the drawing"));
        let mut step = c.step_2d.unwrap_or_else(|| drawing_step(prj, key));
        let mut changed = false;
        for (k, axis) in ["x", "y"].into_iter().enumerate() {
            changed |= ui.add(egui::DragValue::new(&mut step[k]).speed(0.5).prefix(format!("{axis} "))).changed();
        }
        if changed {
            if let Some(own) = connection_changed(prj, key, i, |c| c.step_2d = Some(step)) {
                edits.push(Edit::Family(Box::new(own)));
            }
        }
        if c.step_2d.is_some() && ui.small_button(tr("As the drawing")).on_hover_text(tr("Each further piece as far as the drawing repeats per piece")).clicked() {
            if let Some(own) = connection_changed(prj, key, i, |c| c.step_2d = None) {
                edits.push(Edit::Family(Box::new(own)));
            }
        }
    });
}

/// The step of the schematic of family `key` per piece (its layer repeated per piece),
/// else 8 mm to the right.
pub fn drawing_step(prj: &Project, key: &str) -> [f32; 2] {
    use openecraft_core::families::drawings;
    use openecraft_core::symbols::layers as lay;
    drawings::stored(prj, &drawings::drawing_of(prj, key, openecraft_core::families::drawings::Drawing::Schematic))
        .and_then(|u| u.layers.iter().map(lay::repeat_of).find(|(r, _)| *r == lay::Repeat::PerPiece))
        .map_or([8.0, 0.0], |(_, p)| [p.x, p.y])
}

pub fn connection_changed(prj: &Project, key: &str, i: usize, change: impl FnOnce(&mut openecraft_core::model::families::Connection)) -> Option<DeviceFamily> {
    let mut own = families::editable(families::get(prj, key)?);
    let mut list = families::own_connection_list(prj, key);
    change(list.get_mut(i)?);
    own.connections = list;
    Some(own)
}

/// Where the field `field` of connection `name` of family `key` comes from: `None` its
/// own value (or none at all), else the name of the base family it inherits it from.
pub fn inherited_from(prj: &Project, key: &str, name: &str, field: &str) -> Option<String> {
    let origin = families::connection_origin(prj, key, name);
    origin.get(field).filter(|k| k.as_str() != key).map(|k| families::get(prj, k).map_or_else(|| k.clone(), |f| families::translated(&f.name)))
}

/// The electrical properties of connection `i` of family `key` (concept v2 0.3, Mock 47):
/// potential, direction, voltage (only of L, N and control) and cross section (not of data),
/// each taken from the base family until set here ("own value", back with ↺).
pub fn electrical_settings(ui: &mut egui::Ui, prj: &Project, key: &str, i: usize, edits: &mut Vec<Edit>) {
    let Some(c) = families::connections_of(prj, key).into_iter().nth(i) else { return };
    let own = families::own_connection_list(prj, key).into_iter().nth(i).unwrap_or_default();
    // The mark of a field: inherited (grey, from where) or an own value over the base's (↺).
    let mark = |ui: &mut egui::Ui, field: &str, set: bool, edits: &mut Vec<Edit>, reset: &dyn Fn(&mut openecraft_core::model::families::Connection)| {
        let has_base = families::lineage(prj, key).iter().skip(1).any(|f| f.connections.iter().any(|b| b.name == c.name));
        if !set {
            // Taken over: the blue chain, the family in its tooltip (concept v2 0.6, Mock 19).
            if let Some(from) = inherited_from(prj, key, &c.name, field) {
                super::chain_mark(ui, &from);
            }
        } else if has_base {
            tag_chip(ui, tr("own value"), Tag::Taken);
            if openecraft_ui::icons::button(ui, openecraft_ui::icons::Icon::Undo, tr("Back to the value of the base family")).clicked() {
                if let Some(f) = connection_changed(prj, key, i, |c| reset(c)) {
                    edits.push(Edit::Family(Box::new(f)));
                }
            }
        }
    };
    ui.add_space(4.0);
    ui.label(RichText::new(tr("Electrical")).strong());
    egui::Grid::new("symed_connection_electrical").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Potential"));
        ui.horizontal(|ui| {
            let shown = POTENTIALS.iter().find(|(k, _)| *k == c.potential).map_or(c.potential.clone(), |(_, t)| tr(t).to_string());
            egui::ComboBox::from_id_salt("symed_potential").selected_text(shown).show_ui(ui, |ui| {
                for (k, t) in POTENTIALS {
                    if ui.selectable_label(c.potential == k, tr(t)).clicked() {
                        if let Some(f) = connection_changed(prj, key, i, |c| c.potential = k.into()) {
                            edits.push(Edit::Family(Box::new(f)));
                        }
                    }
                }
            });
            mark(ui, "potential", !own.potential.is_empty(), edits, &|c| c.potential.clear());
        });
        ui.end_row();
        ui.label(tr("Direction"));
        ui.horizontal(|ui| {
            for (k, t) in [("in", tr("Input")), ("out", tr("Output")), ("through", tr("Through"))] {
                if ui.radio(c.direction == k, t).clicked() {
                    if let Some(f) = connection_changed(prj, key, i, |c| c.direction = k.into()) {
                        edits.push(Edit::Family(Box::new(f)));
                    }
                }
            }
            mark(ui, "direction", !own.direction.is_empty(), edits, &|c| c.direction.clear());
        });
        ui.end_row();
        if matches!(c.potential.as_str(), "L" | "L1" | "L2" | "L3" | "N" | "control") {
            ui.label(tr("Voltage (V)"));
            ui.horizontal(|ui| {
                let mut v = c.voltage.unwrap_or(0.0);
                if ui.add(egui::DragValue::new(&mut v).range(0.0..=1000.0).speed(1.0).clamp_existing_to_range(false)).changed() {
                    if let Some(f) = connection_changed(prj, key, i, |c| c.voltage = Some(v)) {
                        edits.push(Edit::Family(Box::new(f)));
                    }
                }
                mark(ui, "voltage", own.voltage.is_some(), edits, &|c| c.voltage = None);
            });
            ui.end_row();
        }
        if c.potential != "data" {
            ui.label(tr("Cross section (mm²)"));
            ui.horizontal(|ui| {
                let mut v = c.section.unwrap_or(0.0);
                if ui.add(egui::DragValue::new(&mut v).range(0.0..=300.0).speed(0.1).clamp_existing_to_range(false)).changed() {
                    if let Some(f) = connection_changed(prj, key, i, |c| c.section = Some(v)) {
                        edits.push(Edit::Family(Box::new(f)));
                    }
                }
                mark(ui, "section", own.section.is_some(), edits, &|c| c.section = None);
            });
            ui.end_row();
            ui.label(tr("Terminal points")).on_hover_text(tr("How many conductors the terminal of the connection takes"));
            ui.horizontal(|ui| {
                let mut v = c.terminals.unwrap_or(1);
                if ui.add(egui::DragValue::new(&mut v).range(1..=10).clamp_existing_to_range(false)).changed() {
                    if let Some(f) = connection_changed(prj, key, i, |c| c.terminals = Some(v)) {
                        edits.push(Edit::Family(Box::new(f)));
                    }
                }
                mark(ui, "terminals", own.terminals.is_some(), edits, &|c| c.terminals = None);
            });
            ui.end_row();
        }
        // The colour of the conductor its potential gives (Mock 47), not set by hand.
        if let Some(colour) = potential_colour(&c.potential) {
            ui.label(tr("Colour"));
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(28.0, 14.0), Sense::hover());
                ui.painter().rect_filled(rect, 3.0, egui::Color32::from_rgb(colour[0], colour[1], colour[2]));
                ui.weak(tr("by the potential"));
            });
            ui.end_row();
        }
    });
}

/// The colour of a conductor of potential `p` (IEC 60445): L brown, L2 black, L3 grey,
/// N blue, PE green-yellow (drawn green); none for the others.
pub fn potential_colour(p: &str) -> Option<[u8; 3]> {
    match p {
        "L" | "L1" => Some([139, 90, 43]),
        "L2" => Some([30, 30, 30]),
        "L3" => Some([128, 128, 128]),
        "N" => Some([40, 100, 220]),
        "PE" => Some([90, 170, 60]),
        _ => None,
    }
}

/// The names the conditions and numbers of the bodies of family `key` may use: its values
/// and constants (`count`, `width`, … are known anyway).
pub fn known_names(prj: &Project, key: &str) -> Vec<String> {
    let mut out: Vec<String> = families::options(prj, key).into_iter().map(|(_, o)| o.key.clone()).collect();
    for f in families::lineage(prj, key) {
        out.extend(f.constants.keys().cloned());
    }
    out
}

/// What is wrong with a condition or number, in words (R34.10).
pub fn problems_text(problems: &[openecraft_parts::bodies::Problem]) -> Vec<String> {
    problems
        .iter()
        .map(|p| match p {
            openecraft_parts::bodies::Problem::Unknown(n) => tr_fmt!("Unknown name: {} (no value of the family; + lists them)", n),
            openecraft_parts::bodies::Problem::Unreadable(t) => tr_fmt!("Cannot be read: {}", t),
        })
        .collect()
}

/// Shows `problems` in red under a field (rows of the grid).
/// The first two terms of condition `when` of family `key` that are values of one
/// parameter of which only one is chosen (Mock 32): the condition never holds.
pub fn never_true(prj: &Project, key: &str, when: &[String]) -> Option<(usize, usize)> {
    let os = families::options(prj, key);
    let together = families::together_groups(prj, key);
    let group = |t: &str| os.iter().find(|(_, o)| o.key == t).map(|(_, o)| o.group.clone()).filter(|g| !g.is_empty() && !together.contains(g));
    for x in 0..when.len() {
        let Some(gx) = group(&when[x]) else { continue };
        for y in x + 1..when.len() {
            if when[y] != when[x] && group(&when[y]).as_deref() == Some(gx.as_str()) {
                return Some((x, y));
            }
        }
    }
    None
}

/// Terms `x` and `y` of `when` joined to one: either of them (`x|y`, at the place of `x`).
pub fn either(when: &mut Vec<String>, x: usize, y: usize) {
    let joined = format!("{}|{}", when[x], when[y]);
    when[x] = joined;
    when.remove(y);
}

fn show_problems(ui: &mut egui::Ui, problems: &[openecraft_parts::bodies::Problem]) {
    for m in problems_text(problems) {
        ui.label("");
        ui.add(egui::Label::new(RichText::new(m).color(ui.visuals().error_fg_color)).wrap());
        ui.end_row();
    }
}

/// The menu "+" of a condition (R34.10): each value of each parameter with where it comes
/// from, its "not", and the number; gives the term chosen.
pub fn condition_menu(ui: &mut egui::Ui, prj: &Project, key: &str) -> Option<String> {
    let mut out = None;
    let os = families::options(prj, key);
    let mut folders: Vec<String> = Vec::new();
    for (_, o) in &os {
        if !folders.contains(&o.group) {
            folders.push(o.group.clone());
        }
    }
    for g in folders {
        let title = if g.is_empty() { tr("Yes / no").to_string() } else { families::translated(&g) };
        ui.menu_button(title, |ui| {
            for (f, o) in os.iter().filter(|(_, o)| o.group == g) {
                let name = families::name_of(f, &o.name);
                if ui.button(name.clone()).on_hover_text(tr("Only with this value")).clicked() {
                    out = Some(o.key.clone());
                    ui.close();
                }
                if ui.button(tr_fmt!("not {}", name)).on_hover_text(tr("Only without this value")).clicked() {
                    out = Some(format!("!{}", o.key));
                    ui.close();
                }
            }
        });
    }
    if families::count_range(prj, key).is_some() {
        let count = families::count_of(prj, key).map_or_else(|| tr("Number").to_string(), |(n, _)| n);
        ui.menu_button(count, |ui| {
            for (t, what) in [("count>1", tr("from two pieces on")), ("count=1", tr("one piece only")), ("count>2", tr("from three pieces on"))] {
                if ui.button(format!("{t}  ({what})")).clicked() {
                    out = Some(t.to_string());
                    ui.close();
                }
            }
        });
    }
    out
}

/// The menu "+" of a number (R34.10): the number of pieces and the values, each 1 when
/// chosen; gives the name chosen.
pub fn number_menu(ui: &mut egui::Ui, prj: &Project, key: &str, sizes: bool) -> Option<String> {
    let mut out = None;
    let mut add = |ui: &mut egui::Ui, text: String, what: String| {
        if ui.button(format!("{text}  ({what})")).clicked() {
            out = Some(text);
            ui.close();
        }
    };
    add(ui, "count".into(), tr("the number of pieces").into());
    add(ui, "count-1".into(), tr("one less than the number").into());
    if sizes {
        add(ui, "width".into(), tr("the width of the body").into());
        add(ui, "height".into(), tr("the height of the body").into());
        add(ui, "depth".into(), tr("the depth of the body").into());
    }
    for (f, o) in families::options(prj, key) {
        add(ui, o.key.clone(), tr_fmt!("1 with {}, else 0", families::name_of(f, &o.name)));
    }
    out
}

/// A field of a number of the values (repeat, grows by, raised by) with its menu "+" and
/// the check of its names; whether it changed.
fn number_field(ui: &mut egui::Ui, prj: &Project, key: &str, text: &mut String, known: &[&str]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        changed |= ui.add(egui::TextEdit::singleline(text).desired_width(120.0)).changed();
        if let Some(t) = ui.menu_button("+", |ui| number_menu(ui, prj, key, false)).inner.flatten() {
            if text.trim().is_empty() {
                *text = t;
            } else {
                text.push('+');
                text.push_str(&t);
            }
            changed = true;
        }
    });
    ui.end_row();
    show_problems(ui, &openecraft_parts::bodies::check_number(text, known));
    changed
}

/// What a cut cuts, as Advanced names it (review R52.6).
pub const CUTS: [(Cuts, &str); 4] = [(Cuts::All, tr_const!("all bodies")), (Cuts::Group, tr_const!("only bodies of the same group")), (Cuts::Chosen, tr_const!("only chosen bodies")), (Cuts::Condition, tr_const!("only this layer"))];

/// "Cuts" of body `b` of family `key` (review R52.6): which bodies, with the list of the
/// bodies to tick for "only chosen bodies"; whether it changed. Expert names the bodies
/// of the same layer "bodies with the same condition".
pub fn cut_settings(ui: &mut egui::Ui, prj: &Project, key: &str, b: &mut Body, level: crate::app::symbol_editor::Level) -> bool {
    let mut changed = false;
    let name = |c: Cuts| if c == Cuts::Condition && level == crate::app::symbol_editor::Level::Expert { tr("bodies with the same condition") } else { CUTS.iter().find(|(x, _)| *x == c).map_or("", |(_, t)| tr(t)) };
    // A file written before: the bodies before it in the list.
    let shown = b.cuts.map_or_else(|| tr("the bodies before it in the list").to_string(), |c| name(c).to_string());
    ui.vertical(|ui| {
        egui::ComboBox::from_id_salt(("symed_cuts", key)).selected_text(shown).show_ui(ui, |ui| {
            for (c, _) in CUTS {
                if ui.selectable_label(b.cuts == Some(c), name(c)).clicked() {
                    b.cuts = Some(c);
                    changed = true;
                }
            }
        });
        if b.cuts == Some(Cuts::Chosen) {
            changed |= chosen_cuts(ui, prj, key, b);
        }
    });
    changed
}

/// The bodies to tick that body `b` cuts with "only chosen bodies"; whether one changed.
pub fn chosen_cuts(ui: &mut egui::Ui, prj: &Project, key: &str, b: &mut Body) -> bool {
    let mut changed = false;
    for other in families::bodies_of(prj, key).iter().filter(|o| o.join == Join::Union && !o.name.is_empty() && o.name != b.name) {
        let mut on = b.cut_list.contains(&other.name);
        if ui.checkbox(&mut on, families::translated(&other.name)).changed() {
            b.cut_list.retain(|n| *n != other.name);
            if on {
                b.cut_list.push(other.name.clone());
            }
            changed = true;
        }
    }
    changed
}

/// The settings of body `b` of family `key`; whether one changed. Places count from the
/// zero point of the family (R34.12, where its axes are drawn); `values` are those of the
/// model shown, to say where the body lies now.
#[allow(clippy::too_many_lines)]
pub fn settings(ui: &mut egui::Ui, prj: &Project, (key, prefill): (&str, &[String]), b: &mut Body, values: &openecraft_parts::bodies::Values, level: crate::app::symbol_editor::Level) -> bool {
    use crate::app::symbol_editor::Level;
    let (expert, basic) = (level == Level::Expert, level == Level::Basic);
    // In the order of what depends on what (concept v2 0.3): Name, Form, Join, Colour (only
    // added bodies have one), Size, Place, Repeat, Step and Grows (only when repeated),
    // Conditions (Expert). Settings without effect are left out.
    let mut changed = false;
    let names = known_names(prj, key);
    let known: Vec<&str> = names.iter().map(String::as_str).collect();
    let zero = families::zero_of(prj, key);
    let (_, max) = families::pieces(prj, key);
    egui::Grid::new("symed_body_settings").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Name"));
        // A built-in name in the language shown, as in the list (open point of R34).
        let mut name = families::translated(&b.name);
        if ui.add(egui::TextEdit::singleline(&mut name).desired_width(150.0)).changed() {
            b.name = name;
            changed = true;
        }
        ui.end_row();
        ui.label(tr("Form"));
        ui.label(kind_text(&Body { repeat: String::new(), grow: String::new(), shift: String::new(), join: Join::Union, ..b.clone() }));
        ui.end_row();
        ui.label(tr("Join")).on_hover_text(tr("How the body is joined to the bodies before it in the list"));
        // Review R52.3: a list to choose from, as in Expert.
        let joins = [(Join::Union, tr("Add")), (Join::Difference, tr("Cut away")), (Join::Intersection, tr("Keep the common part"))];
        let now = joins.iter().find(|(j, _)| *j == b.join).map_or("", |(_, n)| *n);
        egui::ComboBox::from_id_salt(("symed_join", key)).width(150.0).selected_text(now).show_ui(ui, |ui| {
            for (j, name) in joins {
                if ui.selectable_value(&mut b.join, j, name).changed() {
                    changed = true;
                    if j == Join::Difference && b.cuts.is_none() {
                        b.cuts = Some(Cuts::All);
                    }
                }
            }
        });
        ui.end_row();
        // Review R52.6: what a cut cuts, in any order; a body that is never cut.
        if b.join == Join::Difference {
            ui.label(tr("Cuts")).on_hover_text(tr("The bodies this body cuts away from, wherever they are in the list"));
            changed |= cut_settings(ui, prj, key, b, level);
            ui.end_row();
        } else if b.join == Join::Union {
            ui.label("");
            changed |= ui.checkbox(&mut b.uncut, tr("not cut away")).on_hover_text(tr("No body cuts this body, e.g. the insert in an opening")).changed();
            ui.end_row();
        }
        if b.join == Join::Union {
            ui.label(tr("Colour"));
            ui.horizontal(|ui| {
                changed |= ui.color_edit_button_srgb(&mut b.color).changed();
                field_marks(ui, prj, key, b, Field::Colour);
                if expert {
                    changed |= with_menu(ui, prj, key, b, Field::Colour);
                }
            });
            ui.end_row();
        }
        match &mut b.shape {
            Shape::Box { size } | Shape::Pyramid { size } => {
                ui.label(tr("Size (mm)")).on_hover_text(tr("Width, height, depth; none below zero"));
                ui.horizontal(|ui| changed |= triple(ui, size, true));
            }
            Shape::Cylinder { r, len, axis } => {
                ui.label(tr("Radius, length (mm)"));
                ui.horizontal(|ui| {
                    changed |= ui.add(size_drag(r)).changed();
                    changed |= ui.add(size_drag(len)).changed();
                });
                // A row of its own: wrapped beside the sizes it ran into the next row in
                // the narrow pane Structure.
                ui.end_row();
                ui.label(tr("Axis"));
                egui::ComboBox::from_id_salt(("symed_axis", key)).width(60.0).selected_text(["x", "y", "z"][(*axis).min(2)]).show_ui(ui, |ui| {
                    for (k, name) in ["x", "y", "z"].into_iter().enumerate() {
                        changed |= ui.selectable_value(axis, k, name).changed();
                    }
                });
            }
            Shape::Extrusion { depth, .. } => {
                ui.label(tr("Depth (mm)"));
                changed |= ui.add(size_drag(depth)).changed();
            }
        }
        ui.end_row();
        // From the zero point (R34.12): the axes drawn in the view are where 0 is.
        ui.label(tr("Place (mm)")).on_hover_text(tr("From the zero point of the family (its axes in the view): x to the right, y up, z out of the wall; below zero to the left, down or into the wall"));
        let mut at: [f32; 3] = std::array::from_fn(|k| b.at[k] - zero[k]);
        ui.horizontal(|ui| {
            if triple(ui, &mut at, false) {
                b.at = std::array::from_fn(|k| at[k] + zero[k]);
                changed = true;
            }
            field_marks(ui, prj, key, b, Field::Place);
            if expert {
                changed |= with_menu(ui, prj, key, b, Field::Place);
            }
        });
        ui.end_row();
        // Size marks of every form in a row of their own, then the conflicts (Mock 13).
        if expert || !field_changes(b, Field::Size).is_empty() {
            ui.label("");
            ui.horizontal(|ui| {
                field_marks(ui, prj, key, b, Field::Size);
                if expert {
                    changed |= with_menu(ui, prj, key, b, Field::Size);
                }
            });
            ui.end_row();
        }
        for field in [Field::Colour, Field::Place, Field::Size] {
            if let Some(t) = conflict_text(prj, key, b, field) {
                ui.label("");
                egui::Frame::new().stroke(Stroke::new(1.0, ui.visuals().warn_fg_color)).corner_radius(4.0).inner_margin(4).show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(t).small().color(ui.visuals().warn_fg_color)).wrap());
                    // Mock 13: the order decides; the link lets the other win.
                    if ui.link(tr("Change the order")).on_hover_text(tr("The second change comes first and wins")).clicked() {
                        changed |= swap_first_changes(b, field);
                    }
                });
                ui.end_row();
            }
        }
        ui.label(tr("Moved out by")).on_hover_text(tr("A number of the values the body is moved out of the wall by, e.g. 28*surface: in front of the housing of a surface-mounted device"));
        changed |= number_field(ui, prj, key, &mut b.raise, &known);
        // Where it lies with the values shown: the place and what moves it out.
        let raise = openecraft_parts::bodies::number(&b.raise, values);
        let now: [f32; 3] = std::array::from_fn(|k| b.at[k] - zero[k] + if k == 2 { raise } else { 0.0 });
        ui.label("");
        ui.add(egui::Label::new(RichText::new(tr_fmt!("Lies now at {} / {} / {} mm from the zero point", fmt_mm(now[0]), fmt_mm(now[1]), fmt_mm(now[2]))).weak().small()).wrap());
        ui.end_row();
        // Repeat: one choice (concept v2 0.4: only here, no more in the ribbon); its fields
        // only where they matter.
        let how = repeat_of(b);
        if !basic {
        ui.label(tr("Repeat")).on_hover_text(tr("How the body follows the number of pieces of the family (set at the top of the pane Parameters)"));
        // Rows of two buttons (Mock 45, review R44.18): a wrapped row overlaps the next
        // line of the grid.
        ui.vertical(|ui| {
            let items = [
                (Repeat::Once, tr("Once"), tr("The body is there once")),
                (Repeat::PerCount, tr("Per piece"), tr("Once per piece, each moved by the step")),
                (Repeat::Grows, tr("Grows with"), tr("Once, longer by a step for each further piece: a frame around all pieces")),
                (Repeat::After, tr("After the pieces"), tr("Once, moved on by a step for each piece: beside the pieces")),
            ];
            // Review R52.3: a list to choose from, as in Expert.
            let now = items.iter().find(|(r, ..)| *r == how).map_or("", |(_, n, _)| *n);
            egui::ComboBox::from_id_salt(("symed_repeat", key)).width(150.0).selected_text(now).show_ui(ui, |ui| {
                for (r, name, tip) in &items {
                    if ui.selectable_label(how == *r, *name).on_hover_text(*tip).clicked() && how != *r {
                        // With the other bodies, so that it is put side by side as they are.
                        let mut list = vec![b.clone()];
                        list.extend(families::bodies_of(prj, key).into_iter().filter(|x| x.id != b.id || b.id.is_empty() && x.name != b.name));
                        apply(&mut list, &BodyOp::Repeat(0, *r), Some(0));
                        *b = list.remove(0);
                        changed = true;
                    }
                }
            });
            if max <= 1 {
                ui.add(egui::Label::new(RichText::new(tr("The family has one piece only: set a number of pieces from–to in the pane Parameters to repeat bodies.")).weak().small()).wrap());
            }
        });
        ui.end_row();
        if how != Repeat::Once {
            match how {
                Repeat::PerCount => {
                    ui.label(tr("How many times")).on_hover_text(tr("How many times, e.g. count: once per outlet, each moved by the step"));
                    changed |= number_field(ui, prj, key, &mut b.repeat, &known);
                }
                Repeat::Grows => {
                    ui.label(tr("Grows by")).on_hover_text(tr("How many steps the body is longer, e.g. count-1: a frame around all outlets"));
                    changed |= number_field(ui, prj, key, &mut b.grow, &known);
                }
                _ => {
                    // Review R39.18: no field of a body the editor does not show.
                    ui.label(tr("Moved by steps")).on_hover_text(tr("How many steps the body is moved along, e.g. count: beside the outlets (a surge protection module)"));
                    changed |= number_field(ui, prj, key, &mut b.shift, &known);
                }
            }
            ui.label(tr("Step (mm)")).on_hover_text(tr("The offset of each further piece along x, y, z: a number, or the width, height or depth of the body (menu of each)"));
            ui.horizontal(|ui| changed |= step_fields(ui, b));
            ui.end_row();
            for k in 0..3 {
                show_problems(ui, &openecraft_parts::bodies::check_number(&b.steps[k], &known));
            }
        }
        }
        // Conditions: a field of their own in Expert; in Advanced the layer says when.
        if expert {
            ui.label(tr("Visible when")).on_hover_text(tr("When the body is there: all terms hold (space: and); a|b: either; !a: not; count>1, count=2, count<4: the number. + lists the values with their parameter."));
            changed |= condition_field(ui, prj, key, ui.scope_id().with("body_when"), &mut b.when);
            ui.end_row();
            show_problems(ui, &openecraft_parts::bodies::check_condition(&b.when, &known));
            // Mock 32: two values of one parameter that exclude each other never hold together.
            if let Some((x, y)) = never_true(prj, key, &b.when) {
                let (a, c) = (condition_text(prj, key, &b.when[x..=x]), condition_text(prj, key, &b.when[y..=y]));
                ui.label("");
                ui.add(egui::Label::new(RichText::new(tr_fmt!("Never true: {} and {} are never chosen together", a, c)).color(ui.visuals().warn_fg_color)).wrap());
                ui.end_row();
                ui.label("");
                if ui.button(tr("Either of them")).on_hover_text(tr("Visible with either of the two values")).clicked() {
                    either(&mut b.when, x, y);
                    changed = true;
                }
                ui.end_row();
            }
        } else if !b.when.is_empty() && !basic {
            ui.label(tr("Visible when"));
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(RichText::new(condition_text(prj, key, &b.when)).weak()).wrap());
                super::expert_link(ui, tr("Set by the layer the body was made in; a condition of its own is set in Expert"));
            });
            ui.end_row();
        }
        // With values (Mock 12, review R44.10): every value of a field with its condition;
        // in Advanced too, as the layers make them.
        if !basic && (expert || !b.changes.is_empty()) {
            changed |= changes_list(ui, prj, (key, prefill), b);
        }
    });
    changed
}

/// Family `key` without body `i` (review R39.14, the key Delete): removed from the list
/// where the row edited has it itself or no value is edited; a body taken over while a
/// value is edited is left out with the value (`!value` added to its condition).
pub fn deleted(prj: &Project, key: &str, row: &Row, i: usize) -> Option<DeviceFamily> {
    let f = families::get(prj, key)?;
    let mut list = families::bodies_of(prj, key).to_vec();
    let b = list.get_mut(i)?;
    match row {
        Row::Option(v) if !v.starts_with(lay::COUNT_ABOVE) && !own_body(b, row) => b.when.push(format!("!{v}")),
        _ => {
            list.remove(i);
        }
    }
    let mut own = families::editable(f);
    families::put_bodies(prj, &mut own, list);
    Some(own)
}

/// The changes values make to the body (reviews R38.13, R39.5, R41.12): each with its
/// condition (a field and the menu "+" of the values), what it changes – colour, place,
/// size, each switched on by its box – and a button that takes it back; a new change
/// starts with the condition `prefill` (the value edited). Also made by changing the body
/// while a value is edited ([`change_settings`]). Rows of the grid of [`settings`].
fn changes_list(ui: &mut egui::Ui, prj: &Project, (key, prefill): (&str, &[String]), b: &mut Body) -> bool {
    let mut changed = false;
    let names = known_names(prj, key);
    let known: Vec<&str> = names.iter().map(String::as_str).collect();
    let zero = families::zero_of(prj, key);
    ui.label(tr("With values")).on_hover_text(tr("What values change of the body (the first that holds): its colour, place or size under a condition; also made by choosing the value in the pane Parameters and then changing the body"));
    ui.vertical(|ui| {
        let mut gone = None;
        let (colour, at, size) = (b.color, b.at, b.size());
        for (i, c) in b.changes.iter_mut().enumerate() {
            // A row per change (Mock 12): its value as a green mark, what it changes, ×.
            ui.horizontal(|ui| {
                tag_chip(ui, &condition_text(prj, key, &c.when), Tag::Changed);
                ui.label(change_text(c));
                if icons::button(ui, Icon::Close, tr("Take back this change")).clicked() {
                    gone = Some(i);
                }
            });
            egui::CollapsingHeader::new(tr("Change")).id_salt(("symed_body_change_row", i)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr("Condition"));
                    // Review R48 M10: the values by their names, the keys only behind Keys.
                    changed |= condition_field(ui, prj, key, ui.make_persistent_id(("symed_change_when", i)), &mut c.when);
                });
                for m in problems_text(&openecraft_parts::bodies::check_condition(&c.when, &known)) {
                    ui.colored_label(ui.visuals().error_fg_color, m);
                }
                ui.horizontal(|ui| {
                    let mut on = c.color.is_some();
                    if ui.checkbox(&mut on, tr("Colour")).changed() {
                        c.color = on.then_some(colour);
                        changed = true;
                    }
                    if let Some(rgb) = c.color.as_mut() {
                        changed |= ui.color_edit_button_srgb(rgb).changed();
                    }
                });
                ui.horizontal(|ui| {
                    let mut on = c.at.is_some();
                    if ui.checkbox(&mut on, tr("Place (mm)")).changed() {
                        c.at = on.then_some(at);
                        changed = true;
                    }
                    if let Some(q) = c.at.as_mut() {
                        let mut from: [f32; 3] = std::array::from_fn(|k| q[k] - zero[k]);
                        if triple(ui, &mut from, false) {
                            *q = std::array::from_fn(|k| from[k] + zero[k]);
                            changed = true;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    let mut on = c.size.is_some();
                    if ui.checkbox(&mut on, tr("Size (mm)")).changed() {
                        c.size = on.then_some(size);
                        changed = true;
                    }
                    if let Some(v) = c.size.as_mut() {
                        changed |= triple(ui, v, true);
                    }
                });
                if ui.button(tr("Take back this change")).clicked() {
                    gone = Some(i);
                }
            });
        }
        if let Some(i) = gone {
            b.changes.remove(i);
            changed = true;
        }
        let tip = if prefill.is_empty() { tr("A colour, place or size of the body under a condition, chosen with + (e.g. grey with IP55)").to_string() } else { tr_fmt!("A colour, place or size of the body under a condition, starting with: {}", condition_text(prj, key, prefill)) };
        if ui.button(tr("Add a change by a value")).on_hover_text(tip).clicked() {
            b.changes.push(openecraft_parts::bodies::BodyChange { when: prefill.to_vec(), color: Some(b.color), ..Default::default() });
            changed = true;
        }
    });
    ui.end_row();
    changed
}

/// What change `c` changes, in words (colour, place, size).
pub fn change_text(c: &openecraft_parts::bodies::BodyChange) -> String {
    let mut what = Vec::new();
    if c.color.is_some() {
        what.push(tr("colour"));
    }
    if c.at.is_some() {
        what.push(tr("place"));
    }
    if c.size.is_some() {
        what.push(tr("size"));
    }
    what.join(", ")
}

/// The settings of body `b` the value `value` edited does not have itself (review R39.9):
/// its size, place and colour as they are with the value (`edited`), each change made
/// here a change of the body by the value (R39.5), with a button that takes them back.
/// Whether something changed.
pub fn change_settings(ui: &mut egui::Ui, prj: &Project, (key, value): (&str, &str), b: &Body, edited: &mut Body) -> bool {
    let mut changed = false;
    let zero = families::zero_of(prj, key);
    let name = condition_text(prj, key, &[value.to_string()]);
    ui.add(egui::Label::new(RichText::new(tr_fmt!("Taken over: what is changed here, {} changes", name)).weak()).wrap());
    egui::Grid::new("symed_body_change").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Name"));
        ui.label(families::translated(&b.name));
        ui.end_row();
        ui.label(tr("Size (mm)")).on_hover_text(tr("Width, height, depth; none below zero"));
        let mut size = edited.size();
        ui.horizontal(|ui| {
            if triple(ui, &mut size, true) {
                edited.set_size(size);
                changed = true;
            }
        });
        ui.end_row();
        ui.label(tr("Place (mm)")).on_hover_text(tr("From the zero point of the family (its axes in the view): x to the right, y up, z out of the wall; below zero to the left, down or into the wall"));
        let mut at: [f32; 3] = std::array::from_fn(|k| edited.at[k] - zero[k]);
        ui.horizontal(|ui| {
            if triple(ui, &mut at, false) {
                edited.at = std::array::from_fn(|k| at[k] + zero[k]);
                changed = true;
            }
        });
        ui.end_row();
        ui.label(tr("Colour"));
        changed |= ui.color_edit_button_srgb(&mut edited.color).changed();
        ui.end_row();
        if b.change_by(value).is_some() {
            ui.label("");
            if ui.button(tr("Reset")).on_hover_text(tr("The body is with this value as it is without it")).clicked() {
                *edited = Body { changes: Vec::new(), ..b.clone() };
                changed = true;
            }
            ui.end_row();
        }
    });
    changed
}

/// The field of a size: none below zero (R34.14).
fn size_drag(x: &mut f32) -> egui::DragValue<'_> {
    egui::DragValue::new(x).speed(0.2).max_decimals(2).range(0.0..=SIZE_MAX).clamp_existing_to_range(false)
}

/// A length in mm, one decimal at most.
fn fmt_mm(v: f32) -> String {
    let r = (v * 10.0).round() / 10.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r:.1}") }
}

/// The step of body `b` along x, y, z: each a number or, chosen in its menu, the width,
/// height or depth of the body (R34.11); whether one changed.
pub fn step_fields(ui: &mut egui::Ui, b: &mut Body) -> bool {
    let mut changed = false;
    for (k, axis) in AXES.iter().enumerate() {
        if b.steps[k].trim().is_empty() {
            changed |= ui.add(egui::DragValue::new(&mut b.step[k]).speed(0.5).max_decimals(2).prefix(*axis)).changed();
        } else {
            ui.label(axis.trim_end());
            changed |= ui.add(egui::TextEdit::singleline(&mut b.steps[k]).desired_width(48.0)).changed();
        }
        let r = ui.menu_button("⏷", |ui| {
            let mut pick = None;
            if ui.button(tr("A number")).clicked() {
                pick = Some(String::new());
            }
            for (t, what) in [("width", tr("Width of the body")), ("height", tr("Height of the body")), ("depth", tr("Depth of the body")), (openecraft_parts::bodies::PIECE, tr("Size of one piece of the device"))] {
                if ui.button(format!("{what}  ({t})")).clicked() {
                    pick = Some(t.to_string());
                }
            }
            if pick.is_some() {
                ui.close();
            }
            pick
        });
        if let Some(t) = r.inner.flatten() {
            if t.is_empty() && !b.steps[k].is_empty() {
                // Back to a number: the one it was.
                b.step[k] = b.step_for(&openecraft_parts::bodies::Values::new())[k];
            }
            b.steps[k] = t;
            changed = true;
        }
    }
    changed
}

/// How a 3D view draws the bodies of a family (review R37.12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// The drawing area: the bodies of the row edited in their colours, each once (no
    /// copies per piece), the one chosen in [`CHOSEN`], those the value edited changes
    /// marked so (R38.10); the others, the context, marked as taken over when `context`,
    /// else left out (review R37.11, R38.9).
    Canvas { context: bool },
    /// The drawing area of the level Expert (review R49, Mock R48-2, 4): the base form with
    /// the values of the preview, the copies per piece too; with `faded` ("Show the unseen
    /// pale") the bodies the rules hide pale, so that they can be chosen.
    Expert { faded: bool },
    /// The preview: the device as it is, the copies per piece and the marks of the
    /// preview `p` (what is taken over or changed, the copies, R38.17).
    Preview(Preview),
}

/// The 3D model of the bodies of family `key` for `look` with the options `shown`, drawn
/// as `how` asks while row `row` is edited (the body `chosen` marked on the drawing area),
/// moved to the family's zero point; `None` without bodies.
pub fn model(prj: &Project, key: &str, (look, shown): (&str, &[String]), (row, chosen): (&Row, Option<usize>), how: Shown) -> Option<openecraft_parts::Mesh3d> {
    let bodies = &families::bodies_of(prj, key);
    if bodies.is_empty() {
        return None;
    }
    let values = values_for(prj, key, look, shown);
    let drawn = match how {
        Shown::Canvas { context } => {
            // The context, in the order of the bodies (a cut still cuts), each body once.
            let mine: Vec<usize> = (0..bodies.len()).filter(|i| context || Some(*i) == chosen || own_body(&bodies[*i], row) || changed_body(&bodies[*i], row)).collect();
            // Review R52.6: a body of another layer that cuts the bodies shown cuts them here
            // too, as in the preview.
            let applied: Vec<Body> = bodies.iter().map(|b| b.applied(&values)).collect();
            let cuts_mine = |i: usize| {
                bodies[i].join == Join::Difference
                    && openecraft_parts::bodies::present(&bodies[i], &values)
                    && mine.iter().any(|k| match applied[i].cuts {
                        Some(_) => openecraft_parts::bodies::cut_by(&applied[i], &applied[*k]),
                        None => *k < i && !applied[*k].uncut,
                    })
            };
            let kept: Vec<usize> = (0..bodies.len()).filter(|i| mine.contains(i) || cuts_mine(*i)).collect();
            let list: Vec<Body> = kept.iter().map(|i| bodies[*i].clone()).collect();
            let mut list = tinted(&list, row, chosen.and_then(|c| kept.iter().position(|i| *i == c)), true);
            for b in &mut list {
                b.repeat.clear();
            }
            // Review R47.12: what a body cuts away is seen through, after the rest.
            // Review R51.23: only that of the body chosen.
            let at = chosen.and_then(|c| kept.iter().position(|i| *i == c));
            let cuts: Vec<Body> = list.iter().enumerate().filter(|(j, b)| b.join == Join::Difference && Some(*j) == at).map(|(_, b)| b).map(|b| Body { join: Join::Union, color: CUT, changes: Vec::new(), ..b.clone() }).collect();
            list.extend(cuts);
            list
        }
        Shown::Expert { faded } => {
            let back = [128u8, 128, 128];
            let mut list = tinted(bodies, row, chosen, true);
            // A body that cuts and is not there cuts nothing, also when faded.
            for b in list.iter_mut().filter(|b| faded && b.join == Join::Union) {
                if !openecraft_parts::bodies::present(b, &values) {
                    b.when.clear();
                    b.rules.retain(|r| r.field != openecraft_parts::rules::VISIBLE);
                    b.color = std::array::from_fn(|k| ((b.color[k] as u16 + 3 * back[k] as u16) / 4) as u8);
                }
            }
            list
        }
        Shown::Preview(p) => {
            let mut drawn = tinted(bodies, row, None, p.derived);
            if p.repeated {
                drawn = repeated_marked(&drawn, &values, None);
            }
            drawn
        }
    };
    let mut mesh = openecraft_parts::bodies::mesh(&drawn, &values);
    marks::striped(&mut mesh);
    families::shift_to_zero(&mut mesh, shown_zero(prj, key, (look, shown)));
    Some(mesh)
}

/// The bodies of `bodies` the 3D view draws with their indices, and where the one chosen
/// is among them: all of them, or on the drawing area (`edited`, review R37.12) those of
/// row `row` and the one chosen, each once (no copies per piece).
pub fn drawn_bodies(bodies: &[Body], (row, chosen): (&Row, Option<usize>), edited: bool) -> (Vec<(usize, Body)>, Option<usize>) {
    let list: Vec<(usize, Body)> = bodies
        .iter()
        .enumerate()
        .filter(|(i, b)| !edited || Some(*i) == chosen || own_body(b, row) || changed_body(b, row))
        .map(|(i, b)| (i, if edited { Body { repeat: String::new(), ..b.clone() } } else { b.clone() }))
        .collect();
    let at = chosen.and_then(|c| list.iter().position(|(i, _)| *i == c));
    (list, at)
}

/// `bodies` with the copies of each body repeated per piece after the first one marked as
/// repeated (R35.4, R38.11): such a body is split into its first piece and the others, moved
/// on by one step. The body `chosen` and bodies that cut are left as they are.
pub fn repeated_marked(bodies: &[Body], values: &openecraft_parts::bodies::Values, chosen: Option<usize>) -> Vec<Body> {
    let mut out = Vec::new();
    for (i, b) in bodies.iter().enumerate() {
        let copies = if b.repeat.trim().is_empty() { 1.0 } else { openecraft_parts::bodies::number(&b.repeat, values).round() };
        if copies < 2.0 || Some(i) == chosen || b.join != Join::Union {
            out.push(b.clone());
            continue;
        }
        out.push(Body { repeat: "1".into(), ..b.clone() });
        let shift = if b.shift.trim().is_empty() { "1".to_string() } else { format!("{}+1", b.shift) };
        let mut more = Body { repeat: format!("{}", copies - 1.0), shift, ..b.clone() };
        marked_as(&mut more, Mark::Repeated);
        out.push(more);
    }
    out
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

/// The zero point of family `key` while the values `(look, shown)` are seen (review
/// R51.28): of a layer or by a rule, else that of the family; the model, the wall and what
/// is picked on them are placed from it.
pub fn shown_zero(prj: &Project, key: &str, (look, shown): (&str, &[String])) -> [f32; 3] {
    families::zero_in(prj, key, &values_for(prj, key, look, shown))
}

/// The body of family `key` a click in the 3D view meets (the ray `ray` in the
/// coordinates of the model drawn from the zero point), with the point it meets in the
/// coordinates of the bodies.
/// Only the bodies drawn are met (`drawn`: the row and the body chosen of the raw view,
/// review R36.4).
/// `chosen`: the body chosen, met also where it cuts away (review R51.22).
pub fn picked(prj: &Project, key: &str, (look, shown): (&str, &[String]), (from, dir): ([f32; 3], [f32; 3]), drawn: Option<(&Row, Option<usize>)>, chosen: Option<usize>) -> Option<(usize, [f32; 3])> {
    let zero = shown_zero(prj, key, (look, shown));
    let from = [from[0] + zero[0], from[1] + zero[1], from[2] + zero[2]];
    let all = &families::bodies_of(prj, key);
    let (list, _) = match drawn {
        Some(d) => drawn_bodies(all, d, true),
        None => drawn_bodies(all, (&Row::Base, None), false),
    };
    let only: Vec<Body> = list.iter().map(|(_, b)| b.clone()).collect();
    let mine = chosen.and_then(|c| list.iter().position(|(i, _)| *i == c));
    openecraft_parts::bodies::pick_with(&only, &values_for(prj, key, look, shown), from, dir, mine).map(|(i, at)| (list[i].0, at))
}

/// The points of the bodies of family `key` the zero point and a dragged body snap to
/// (R34.1), in the coordinates of the model drawn from the zero point; those of the
/// bodies drawn only (`drawn`, as [`picked`]).
pub fn snaps(prj: &Project, key: &str, (look, shown): (&str, &[String]), drawn: Option<(&Row, Option<usize>)>) -> Vec<([f32; 3], usize)> {
    let zero = shown_zero(prj, key, (look, shown));
    let bodies = &families::bodies_of(prj, key);
    let kept: Vec<usize> = match drawn {
        Some(d) => drawn_bodies(bodies, d, true).0.into_iter().map(|(i, _)| i).collect(),
        None => (0..bodies.len()).collect(),
    };
    openecraft_parts::bodies::snap_points(bodies, &values_for(prj, key, look, shown))
        .into_iter()
        .filter(|(_, i)| kept.contains(i))
        .map(|(q, i)| (std::array::from_fn(|k| q[k] - zero[k]), i))
        .collect()
}

/// Where the arrows of body `i` of family `key` start (R34.13): the middle of the body as
/// it is drawn with the values shown (review R41.19: at the body, not at its corner `at`),
/// in the coordinates of the model drawn from the zero point; `row` edited (a body taken
/// over: as the value edited changes it).
pub fn anchor(prj: &Project, key: &str, (look, shown): (&str, &[String]), (row, i): (&Row, usize)) -> Option<[f32; 3]> {
    let (lo, hi) = chosen_box(prj, key, (look, shown), (row, i))?;
    Some(std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0))
}

/// The box around body `i` (one piece of it) in the coordinates of the view (from the zero
/// point): where a drag on the body takes it (concept v2 F8).
pub fn chosen_box(prj: &Project, key: &str, (look, shown): (&str, &[String]), (row, i): (&Row, usize)) -> Option<([f32; 3], [f32; 3])> {
    let all = families::bodies_of(prj, key);
    let b = all.get(i)?;
    let b = match row {
        Row::Option(v) if !v.starts_with(lay::COUNT_ABOVE) && !own_body(b, row) => b.changed_by_value(v),
        _ => b.clone(),
    };
    let zero = shown_zero(prj, key, (look, shown));
    let mut values = values_for(prj, key, look, shown);
    values.insert("count".into(), 1.0);
    let one = Body { repeat: String::new(), join: Join::Union, when: Vec::new(), ..b.clone() };
    let mesh = openecraft_parts::bodies::mesh(std::slice::from_ref(&one), &values);
    if mesh.vertices.is_empty() {
        let raise = openecraft_parts::bodies::number(&b.raise, &values);
        let at: [f32; 3] = std::array::from_fn(|k| b.at[k] - zero[k] + if k == 2 { raise } else { 0.0 });
        return Some((at, at));
    }
    let (lo, hi) = mesh.bounds();
    Some((std::array::from_fn(|k| lo[k] - zero[k]), std::array::from_fn(|k| hi[k] - zero[k])))
}

#[cfg(test)]
mod tests;
