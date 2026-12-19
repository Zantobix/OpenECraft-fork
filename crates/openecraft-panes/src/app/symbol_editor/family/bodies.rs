//! The bodies of the 3D model of a device family (R31.2): a list to add, delete and
//! reorder them, the settings of the one chosen and the model they make. The full
//! modelling editor comes later; this one edits the data.

use super::*;
use openecraft_parts::bodies::{Body, Cuts, Join, Shape};
use openecraft_parts::stack;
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
    /// The group of this key as a block one place up (`true`) or down in the stack (B7.2).
    MoveGroup(String, bool),
    /// The bodies at these places (a section by condition, review R55.2) moved as a block up
    /// (`true`) or down, as a group.
    MoveBlock(Vec<usize>, bool),
    /// A body (by its place) or a group (by its key) dragged onto the body at this place: it
    /// lands over it, a body in its group (B7.2, B11.5).
    Drop(super::structure::Dragged, usize),
    /// A body copied with Ctrl + C or X (review R48.19) inserted after the chosen one.
    Paste(Box<Body>),
    /// A command on every body chosen (B13.8): the changes in turn, each on the body it names
    /// wherever the ones before put it; those without a body (Paste) after the one before.
    Many(Vec<BodyOp>),
    /// A command of the stack on the bodies at these places (B7, B8: the one rule of 2D and
    /// 3D, `families::commands`): one place up or down, to the top or the bottom.
    Arrange(openecraft_core::families::commands::Op, Vec<usize>),
    /// These bodies chosen, nothing changed (Copy keeps the choice, Select all).
    Choose(Vec<usize>),
}

impl BodyOp {
    /// The body the change is made to, if it names one.
    pub fn body(&self) -> Option<usize> {
        match *self {
            BodyOp::Remove(i) | BodyOp::Move(i, _) | BodyOp::Duplicate(i) | BodyOp::DuplicateWhen(i, _) | BodyOp::Join(i, _) | BodyOp::Repeat(i, _) | BodyOp::Turn(i) | BodyOp::Mirror(i) | BodyOp::Group(i) | BodyOp::IntoGroup(i, _) | BodyOp::When(i, _) | BodyOp::HideWith(i, _) | BodyOp::ChangeWith(i, _) => Some(i),
            _ => None,
        }
    }

    /// The same change made to body `to`.
    pub fn on(&self, to: usize) -> BodyOp {
        let mut op = self.clone();
        match &mut op {
            BodyOp::Remove(i) | BodyOp::Move(i, _) | BodyOp::Duplicate(i) | BodyOp::DuplicateWhen(i, _) | BodyOp::Join(i, _) | BodyOp::Repeat(i, _) | BodyOp::Turn(i) | BodyOp::Mirror(i) | BodyOp::Group(i) | BodyOp::IntoGroup(i, _) | BodyOp::When(i, _) | BodyOp::HideWith(i, _) | BodyOp::ChangeWith(i, _) => *i = to,
            _ => {}
        }
        op
    }

    /// Body `i` dragged onto the head of the condition `when` (R48.14, B13): it gets that
    /// condition, with every body of `chosen` when it is one of them, as the command
    /// "Belongs to" does.
    pub fn onto_condition(i: usize, chosen: &[usize], when: &[String]) -> BodyOp {
        let all = if chosen.contains(&i) { chosen.to_vec() } else { vec![i] };
        let mut ops: Vec<BodyOp> = all.into_iter().map(|j| BodyOp::When(j, when.to_vec())).collect();
        if ops.len() == 1 { ops.remove(0) } else { BodyOp::Many(ops) }
    }

    /// The command `what` of the table of the commands on every body of `chosen` (B12, B13.8),
    /// in the order that keeps the places right (`openecraft_parts::chosen::order`).
    pub fn of_all(what: crate::app::symbol_editor::Do, chosen: &[usize]) -> Option<BodyOp> {
        use crate::app::symbol_editor::Do;
        use openecraft_core::families::commands::Op;
        // The stack as one: every body chosen moved as the 2D drawing moves its elements.
        let arrange = match what {
            Do::Up => Some(Op::Up),
            Do::Down => Some(Op::Down),
            Do::Front => Some(Op::Front),
            Do::Back => Some(Op::Back),
            _ => None,
        };
        if let Some(op) = arrange {
            return (!chosen.is_empty()).then(|| BodyOp::Many(vec![BodyOp::Arrange(op, chosen.to_vec())]));
        }
        let down = matches!(what, crate::app::symbol_editor::Do::Down);
        let ops: Vec<BodyOp> = openecraft_parts::chosen::order(chosen, down).into_iter().filter_map(|i| body_op(what, i)).collect();
        match ops.len() {
            0 => None,
            1 => ops.into_iter().next(),
            _ => Some(BodyOp::Many(ops)),
        }
    }

    /// [`BodyOp::of_all`] with the clipboard `clip` of the bodies `list` (B8.1: the clipboard of
    /// 3D as the one of 2D): Copy fills it and keeps the choice, Cut fills it and deletes,
    /// Paste puts it in after what is chosen, Select all chooses every body.
    pub fn of_all_with(what: crate::app::symbol_editor::Do, chosen: &[usize], list: &[Body], clip: &mut Vec<Body>) -> Option<BodyOp> {
        use crate::app::symbol_editor::Do;
        match what {
            Do::Copy | Do::Cut => {
                *clip = chosen.iter().filter_map(|i| list.get(*i).cloned()).collect();
                if what == Do::Copy {
                    Some(BodyOp::Choose(chosen.to_vec()))
                } else {
                    BodyOp::of_all(Do::Delete, chosen)
                }
            }
            Do::Paste if !clip.is_empty() => Some(BodyOp::Many(clip.iter().map(|b| BodyOp::Paste(Box::new(b.clone()))).collect())),
            Do::SelectAll => Some(BodyOp::Choose((0..list.len()).collect())),
            _ => BodyOp::of_all(what, chosen),
        }
    }
}

/// The changes `ops` made in turn (B13.8): each on the body it named before any of them was
/// made, wherever the changes before put it; one without a body after the body the one
/// before gave. Gives the bodies chosen afterwards: what each change gave (the copy of a
/// duplicate, the body moved; nothing for one deleted).
pub fn apply_many(bodies: &mut Vec<Body>, ops: &[BodyOp], chosen: Option<usize>) -> Vec<usize> {
    match ops {
        [BodyOp::Arrange(op, list)] => return openecraft_core::families::commands::run_on_bodies(bodies, *op, list, &mut Vec::new()),
        [BodyOp::Choose(list)] => return list.iter().copied().filter(|i| *i < bodies.len()).collect(),
        _ => {}
    }
    // The bodies are followed by marks in their keys, put back at the end.
    let mark = |n: usize| format!("{MARK}chosen{n}");
    let mut kept: Vec<(String, String)> = Vec::new();
    for (n, op) in ops.iter().enumerate() {
        if let Some(b) = op.body().and_then(|i| bodies.get_mut(i)) {
            kept.push((mark(n), std::mem::replace(&mut b.id, mark(n))));
        }
    }
    let mut last = chosen;
    let mut gave: Vec<String> = Vec::new();
    for (n, op) in ops.iter().enumerate() {
        let op = match op.body() {
            Some(_) => match bodies.iter().position(|b| b.id == mark(n)) {
                Some(i) => op.on(i),
                None => continue,
            },
            None => op.clone(),
        };
        let before = bodies.len();
        let target = op.body().or(last);
        last = apply(bodies, &op, target);
        if matches!(op, BodyOp::Remove(_)) && bodies.len() < before {
            continue;
        }
        if let Some(r) = last.filter(|r| *r < bodies.len()) {
            if !bodies[r].id.starts_with(MARK) || (bodies.len() > before && Some(r) != target) {
                let m = format!("{MARK}gave{n}");
                kept.push((m.clone(), std::mem::replace(&mut bodies[r].id, m.clone())));
                gave.push(m);
            } else {
                gave.push(bodies[r].id.clone());
            }
        }
    }
    let out: Vec<usize> = gave.iter().filter_map(|m| bodies.iter().rposition(|b| b.id == *m)).collect();
    for b in bodies.iter_mut() {
        // A copy took the mark of its original: followed back to the key it had.
        for _ in 0..3 {
            match kept.iter().find(|(m, _)| *m == b.id) {
                Some((_, id)) => b.id.clone_from(id),
                None => break,
            }
        }
    }
    out
}

/// The start of the marks [`apply_many`] follows the bodies by.
const MARK: &str = "#chosen:";

/// The places of the bodies of `ops` (B13.8), for a delete or hide of all of them.
pub fn bodies_of_ops(ops: &[BodyOp]) -> Vec<usize> {
    ops.iter().filter_map(BodyOp::body).collect()
}

/// Where the body copied in the 3D view is kept (review R48.19).
pub const BODY_CLIP: &str = "symed_body_clip";

/// Body `b` as the text put on the clipboard of the system (review R50.6: without text
/// there the system sends no Ctrl + V at all).
pub fn clip_text(b: &Body) -> String {
    format!("{CLIP_HEAD}{}", serde_json::to_string(b).unwrap_or_default())
}

/// The bodies `list` as the text put on the clipboard (B13.8: all chosen); one body as
/// [`clip_text`].
pub fn clip_text_all(list: &[Body]) -> String {
    match list {
        [b] => clip_text(b),
        _ => format!("{CLIP_HEAD}{}", serde_json::to_string(list).unwrap_or_default()),
    }
}

/// The body of a text of [`clip_text`].
pub fn from_clip(text: &str) -> Option<Body> {
    serde_json::from_str(text.strip_prefix(CLIP_HEAD)?).ok()
}

/// The bodies of a text of [`clip_text_all`] (one or several).
pub fn from_clip_all(text: &str) -> Option<Vec<Body>> {
    let json = text.strip_prefix(CLIP_HEAD)?;
    serde_json::from_str::<Vec<Body>>(json).ok().or_else(|| from_clip(text).map(|b| vec![b])).filter(|l| !l.is_empty())
}

/// The bodies of family `key` drawn (`drawn`, as [`picked`]): what Select all chooses in 3D
/// (B13.8).
pub fn all_drawn(prj: &Project, key: &str, drawn: Option<(&Row, Option<usize>)>) -> Vec<usize> {
    let all = &layered(prj, key);
    match drawn {
        Some(d) => drawn_bodies(all, d, true).0.into_iter().map(|(i, _)| i).collect(),
        None => (0..all.len()).collect(),
    }
}

const CLIP_HEAD: &str = "OpenECraft body\n";

/// The body `b` as pasted while `when` is edited: a value's alone, once (as a copy, R48.15).
pub fn pasted(b: &Body, when: &[String]) -> Body {
    if when.is_empty() {
        return Body { id: String::new(), ..b.clone() };
    }
    Body { when: when.to_vec(), repeat: String::new(), grow: String::new(), shift: String::new(), steps: Default::default(), step: [0.0; 3], changes: Vec::new(), id: String::new(), ..b.clone() }
}

/// The direction the 3D view looks in, kept by the editor for a new body (R54.3).
pub const LOOKING: &str = "symed_looking";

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
        // Nothing chosen afterwards, as in 2D (B8.1).
        BodyOp::Remove(i) if i < bodies.len() => {
            bodies.remove(i);
            None
        }
        BodyOp::Arrange(op, ref list) => openecraft_core::families::commands::run_on_bodies(bodies, op, list, &mut Vec::new()).first().copied(),
        BodyOp::Choose(ref list) => list.first().copied(),
        // B7.2: past a whole group; at the edge of its own group out of it.
        BodyOp::Move(i, up) => match stack::moved(&group_keys(bodies), i, up) {
            Some((_, true)) => {
                bodies[i].group.clear();
                Some(i)
            }
            Some((order, false)) => {
                stack::permute(bodies, &order);
                stack::place_of(&order, i)
            }
            None => chosen,
        },
        BodyOp::MoveGroup(..) | BodyOp::MoveBlock(..) | BodyOp::Drop(..) => moved_in_stack(bodies, op, chosen),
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
        // Inside a group only where it lands between two of its bodies (B7.6).
        BodyOp::Paste(ref b) => {
            let at = chosen.map_or(bodies.len(), |i| (i + 1).min(bodies.len()));
            let inner = if at > 0 && at < bodies.len() && bodies[at - 1].group == bodies[at].group { bodies[at].group.clone() } else { String::new() };
            bodies.insert(at, Body { group: inner, ..(**b).clone() });
            Some(at)
        }
        BodyOp::Join(i, join) if i < bodies.len() => {
            bodies[i].join = join;
            Some(i)
        }
        BodyOp::Repeat(i, how) if i < bodies.len() => {
            // A new formula for the way chosen, then the step it needs (one rule for every
            // level: `set_mode_of`).
            (bodies[i].repeat, bodies[i].grow, bodies[i].shift) = (String::new(), String::new(), String::new());
            let mode = match how {
                Repeat::Once => "once",
                Repeat::PerCount => "piece",
                Repeat::Grows => "grows",
                Repeat::After => "after",
            };
            openecraft_parts::bodies::set_mode_of(bodies, i, mode);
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
        // B7.2: a group lies together; the body comes over the others of it.
        BodyOp::IntoGroup(i, ref g) if i < bodies.len() => {
            let top = bodies.iter().rposition(|b| !g.is_empty() && b.group == *g);
            bodies[i].group.clone_from(g);
            match top {
                Some(t) if t != i => {
                    let b = bodies.remove(i);
                    let at = if t > i { t } else { t + 1 };
                    bodies.insert(at, b);
                    Some(at)
                }
                _ => Some(i),
            }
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

/// `bodies` with a group moved as a block or something dragged to another place (B7.2);
/// gives the index of the body chosen after it.
fn moved_in_stack(bodies: &mut Vec<Body>, op: &BodyOp, chosen: Option<usize>) -> Option<usize> {
    match *op {
        BodyOp::MoveGroup(ref g, up) => {
            let was = chosen.and_then(|c| bodies.get(c)).cloned();
            if let Some(order) = stack::group_moved(&group_keys(bodies), g, up) {
                stack::permute(bodies, &order);
            }
            was.and_then(|b| bodies.iter().position(|x| *x == b)).or(chosen)
        }
        BodyOp::MoveBlock(ref members, up) => {
            let was = chosen.and_then(|c| bodies.get(c)).cloned();
            if let Some(order) = stack::block_moved(&group_keys(bodies), members, up) {
                stack::permute(bodies, &order);
            }
            was.and_then(|b| bodies.iter().position(|x| *x == b)).or(chosen)
        }
        BodyOp::Drop(super::structure::Dragged::Block(ref members), onto) if onto < bodies.len() => {
            let Some(order) = stack::block_dropped(&group_keys(bodies), members, onto) else { return chosen };
            stack::permute(bodies, &order);
            chosen.and_then(|c| stack::place_of(&order, c))
        }
        BodyOp::Drop(ref what, onto) if onto < bodies.len() => {
            let keys = group_keys(bodies);
            let (from, block) = match what {
                super::structure::Dragged::Row(_, i) if *i < bodies.len() => (*i..*i + 1, false),
                super::structure::Dragged::Group(g) => match stack::units(&keys).into_iter().find(|r| !g.is_empty() && keys[r.start] == g) {
                    Some(r) => (r, true),
                    None => return chosen,
                },
                super::structure::Dragged::Row(..) | super::structure::Dragged::Block(..) => return chosen,
            };
            let to_group = bodies[onto].group.clone();
            let Some(order) = stack::dropped(&keys, from.clone(), onto, block) else { return chosen };
            stack::permute(bodies, &order);
            if block {
                return chosen.and_then(|c| stack::place_of(&order, c));
            }
            let at = stack::place_of(&order, from.start)?;
            bodies[at].group = to_group;
            Some(at)
        }
        _ => chosen,
    }
}

/// The keys of the groups of `bodies`, place by place (empty: none), for [`stack`].
pub fn group_keys(bodies: &[Body]) -> Vec<&str> {
    bodies.iter().map(|b| b.group.as_str()).collect()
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
/// screen is: the step chosen, else that of the zoom, from the one source of 2D and 3D
/// (B14.1, R53.9; unknown zoom: 1 mm and 1.5 mm).
pub fn drag_grid(fixed: Option<f32>, mm_per_pixel: Option<f32>) -> (f32, f32) {
    let zoom = mm_per_pixel.filter(|p| p.is_finite() && *p > 0.0).map(|p| 1.0 / p);
    (openecraft_parts::step::chosen(fixed, zoom), openecraft_parts::step::reach(zoom))
}

pub fn snap_value(v: f32, targets: &[f32], grid: f32, reach: f32) -> f32 {
    openecraft_parts::step::snap_to(v, targets, grid, reach)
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
pub fn hidden_message(ctx: &egui::Context, prj: &Project, key: &str, (name, i): (&str, &[usize]), v: &str) {
    let text = match i.len() {
        0 | 1 => tr_fmt!("{} hidden with {}", families::translated(name), condition_text(prj, key, &[v.to_string()])).to_string(),
        n => tr_fmt!("{} bodies hidden with {}", n, condition_text(prj, key, &[v.to_string()])).to_string(),
    };
    // Review R48 B: with Delete entirely and Remember the decision, unless remembered.
    if super::del_choice(ctx).is_some() {
        super::toast(ctx, text, true);
    } else {
        super::toast_whole(ctx, text, key, i);
    }
}

/// Whether deleting body `b` of family `key` only hides it first and asks (review R55.13): it
/// holds with other values than now (a condition, a change or a rule by a value) or is taken
/// over from the base family; a body made just now or the same with every value is deleted
/// without asking.
pub fn hidden_first(prj: &Project, key: &str, b: &Body) -> bool {
    !b.when.is_empty() || !b.changes.is_empty() || b.rules.iter().any(|r| !r.when.trim().is_empty()) || taken_over(prj, key, b)
}

/// The box a new body `n` of `bodies` is put on (review R55.12): the body `under` chosen where
/// it is drawn (its rules and the value `row` edited), else the whole model drawn for `values`
/// without the new body; `None` when there is nothing.
pub fn facing_bounds(bodies: &[Body], (under, n): (Option<usize>, usize), row: &Row, expert: bool, values: &openecraft_parts::bodies::Values) -> Option<([f32; 3], [f32; 3])> {
    if let Some(u) = under.filter(|u| *u != n).and_then(|u| bodies.get(u)) {
        let shown = Body { at: place_of(u, row, expert, values), ..u.applied(values) };
        return Some(openecraft_parts::bodies::bounds_of(&shown));
    }
    let others: Vec<Body> = bodies.iter().enumerate().filter(|(i, _)| *i != n).map(|(_, b)| b.clone()).collect();
    openecraft_parts::bodies::drawn_bounds(&others, values)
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

/// Where body `i` of family `key` is, read the one way every move takes (B13.1: dragged by
/// its arrows or itself, moved by the arrow keys): with `row` edited and the values
/// `values`, by the rule on its place in effect (Expert, review R48 B), as the value edited
/// changes it (a body taken over, R39.9), else its own place.
pub fn place_of(b: &Body, row: &Row, expert: bool, values: &openecraft_parts::bodies::Values) -> [f32; 3] {
    match row {
        _ if expert && place_rule(b, values).is_some() => b.applied(values).at,
        Row::Option(v) if !v.starts_with(lay::COUNT_ABOVE) && !own_body(b, row) => b.changed_by_value(v).at,
        _ => b.at,
    }
}

/// Body `b` put at `at` the way [`place_of`] reads it.
pub fn put_place(b: &mut Body, row: &Row, expert: bool, values: &openecraft_parts::bodies::Values, at: [f32; 3]) {
    match row {
        _ if expert && place_rule(b, values).is_some() => {
            let rule = place_rule(b, values).unwrap_or_default();
            set_place_rule(b, rule, at);
        }
        Row::Option(v) if !v.starts_with(lay::COUNT_ABOVE) && !own_body(b, row) => {
            let mut edited = b.changed_by_value(v);
            edited.at = at;
            let v = v.clone();
            b.set_change_by(&v, &edited);
        }
        _ => b.at = at,
    }
}

/// Family `key` with the bodies `moves` (index, new place) put there, all in one change
/// (B13.8: what is chosen moves together); `None` when nothing moves.
pub fn placed(prj: &Project, key: &str, (look, shown): (&str, &[String]), (row, expert): (&Row, bool), moves: &[(usize, [f32; 3])]) -> Option<DeviceFamily> {
    let f = families::get(prj, key)?;
    let values = values_for(prj, key, look, shown);
    let mut list = families::bodies_of(prj, key);
    let mut changed = false;
    for (i, at) in moves {
        let Some(b) = list.get_mut(*i) else { continue };
        if place_of(b, row, expert, &values) != *at {
            put_place(b, row, expert, &values, *at);
            changed = true;
        }
    }
    if !changed {
        return None;
    }
    let mut own = families::editable(f);
    families::put_bodies(prj, &mut own, list);
    Some(own)
}

/// Where the bodies chosen go while body `i` of them is dragged (B13.5, B13.8): `to(axis,
/// start, targets)` gives each coordinate of body `i` from where the drag began and the
/// coordinates of the other bodies on that axis to snap to; the others chosen keep their
/// distance to it. `starts` keeps the places at the beginning of the drag (empty: begins now).
#[allow(clippy::too_many_arguments)]
pub fn dragged(prj: &Project, key: &str, (look, shown): (&str, &[String]), (row, expert): (&Row, bool), (i, chosen): (usize, &[usize]), starts: &mut Vec<(usize, [f32; 3])>, drawn: Option<(&Row, Option<usize>)>, to: impl Fn(usize, f32, &[f32]) -> f32) -> Vec<(usize, [f32; 3])> {
    let values = values_for(prj, key, look, shown);
    let list = families::bodies_of(prj, key);
    if starts.is_empty() {
        *starts = std::iter::once(i).chain(chosen.iter().copied().filter(|j| *j != i)).filter_map(|j| list.get(j).map(|b| (j, place_of(b, row, expert, &values)))).collect();
    }
    let Some(start) = starts.iter().find(|(j, _)| *j == i).map(|(_, s)| *s) else { return Vec::new() };
    let zero = shown_zero(prj, key, (look, shown));
    let points = snaps(prj, key, (look, shown), drawn);
    let at: [f32; 3] = std::array::from_fn(|axis| {
        let targets: Vec<f32> = points.iter().filter(|(_, j)| !starts.iter().any(|(s, _)| s == j)).map(|(q, _)| q[axis] + zero[axis]).collect();
        to(axis, start[axis], &targets)
    });
    starts.iter().map(|(j, s)| (*j, std::array::from_fn(|k| s[k] + at[k] - start[k]))).collect()
}

/// Family `key` with the bodies `chosen` moved by `by` (mm): the arrow keys in 3D (B13.1).
pub fn shifted(prj: &Project, key: &str, (look, shown): (&str, &[String]), (row, expert): (&Row, bool), chosen: &[usize], by: [f32; 3]) -> Option<DeviceFamily> {
    let values = values_for(prj, key, look, shown);
    let list = families::bodies_of(prj, key);
    let moves: Vec<(usize, [f32; 3])> = chosen.iter().filter_map(|i| list.get(*i).map(|b| (*i, place_of(b, row, expert, &values)))).map(|(i, at)| (i, std::array::from_fn(|k| at[k] + by[k]))).collect();
    placed(prj, key, (look, shown), (row, expert), &moves)
}

/// Family `key` without body `i` for every value (review R48 B: Delete entirely).
pub fn deleted_whole(prj: &Project, key: &str, i: usize) -> Option<DeviceFamily> {
    deleted_whole_all(prj, key, &[i])
}

/// Family `key` without the bodies `chosen` for every value (B13.8: all chosen at once).
pub fn deleted_whole_all(prj: &Project, key: &str, chosen: &[usize]) -> Option<DeviceFamily> {
    let f = families::get(prj, key)?;
    let mut list = layered(prj, key).to_vec();
    let gone: Vec<usize> = openecraft_parts::chosen::order(chosen, false).into_iter().filter(|i| *i < list.len()).collect();
    if gone.is_empty() {
        return None;
    }
    for i in gone {
        list.remove(i);
    }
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
    layered(prj, key)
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
    /// Fill, frame and text of the chip: its mark of the colour table (B19), faint behind
    /// the text in either theme.
    pub fn colours(self, dark: bool) -> [egui::Color32; 3] {
        let line = match self {
            Tag::Repeat => marks::GREY,
            Tag::Changed => marks::CHANGED,
            Tag::Taken => marks::TAKEN,
            Tag::Layer => marks::MODE,
        };
        openecraft_ui::style::tag(marks::ink(line), dark)
    }
}

/// The marks at the row of body `b` of family `key` (Mock 17, review R44.6): how it
/// repeats and is joined, and with which values it changes ("with IP55").
pub fn row_marks(prj: &Project, key: &str, b: &Body, shown: super::structure::Shown) -> Vec<(String, Tag)> {
    let mut out = if shown.repeat { repeat_marks(repeat_of(b)) } else { Vec::new() };
    match b.join {
        Join::Difference if shown.join => out.push((tr("cut away").to_string(), Tag::Repeat)),
        Join::Intersection if shown.join => out.push((tr("common part").to_string(), Tag::Repeat)),
        _ => {}
    }
    for c in &b.changes {
        if !c.when.is_empty() && shown.conditions {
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
/// What a command of the table of the shell does with body `i` (`None`: not for a body, or
/// done elsewhere: the clipboard).
pub fn body_op(what: crate::app::symbol_editor::Do, i: usize) -> Option<BodyOp> {
    use crate::app::symbol_editor::Do;
    Some(match what {
        Do::Duplicate => BodyOp::Duplicate(i),
        Do::Delete => BodyOp::Remove(i),
        Do::Turn => BodyOp::Turn(i),
        Do::Mirror => BodyOp::Mirror(i),
        Do::Up => BodyOp::Move(i, true),
        Do::Down => BodyOp::Move(i, false),
        _ => return None,
    })
}

pub fn body_menu(ui: &mut egui::Ui, (i, b): (usize, &Body), groups: &[(String, String)], values: &[(String, String)], rank: u8) -> Option<BodyOp> {
    use openecraft_core::families::schema::{ADVANCED, EXPERT};
    let expert = rank == EXPERT;
    let group = b.group.as_str();
    let mut out = None;
    // In the order of Mock e29: its name, what is done with it, when it is seen, the values
    // it is changed or hidden with, how it repeats and joins, its group.
    ui.label(RichText::new(families::translated(&b.name)).strong());
    ui.separator();
    // The commands on an element of the table of the shell, as in 2D (R53.16).
    if let Some(what) = crate::app::symbol_editor::element_actions(ui, true) {
        out = body_op(what, i);
        ui.close();
    }
    if !values.is_empty() {
        ui.separator();
        // R48.14: where it belongs, the same command as in 2D (Advanced: a layer, Expert: a rule).
        if rank >= ADVANCED {
            let (title, tip) = openecraft_shell::symbol_commands::belonging(expert);
            ui.menu_button(tr(title), |ui| {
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
            }).response.on_hover_text(tr(tip));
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
pub fn shared_body_menu(ui: &mut egui::Ui, prj: &Project, key: &str, (i, b): (usize, &Body), rank: u8) {
    let named: Vec<(String, String)> = families::body_groups(prj, key).iter().map(|(_, g)| (g.key.clone(), families::translated(&g.name))).collect();
    let values: Vec<(String, String)> = families::options(prj, key).into_iter().filter(|(_, o)| !o.key.starts_with(lay::COUNT_ABOVE)).map(|(_, o)| (o.key.clone(), families::translated(&o.name))).collect();
    if let Some(op) = body_menu(ui, (i, b), &named, &values, rank) {
        ui.data_mut(|d| d.insert_temp(egui::Id::unique(MENU_OP), op));
    }
}

pub use super::structure::Filter;

/// Whether body `b` is listed under `filter` with `search` (part of its name, any case);
/// `value` is the value edited, `inherited` whether the bodies come from the base family.
/// A body hidden by the value (`!value`) is listed too, under "hidden" ([`hidden_by`]).
/// `group` is the condition of the group of the body: a body of a group with a condition
/// has a condition too.
pub fn listed(b: &Body, group: &[String], (filter, search): (Filter, &str), value: Option<&str>, inherited: bool) -> bool {
    if !super::structure::found(search, &families::translated(&b.name), &b.name) {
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
    families::get(prj, key).is_some_and(|f| !f.parent.is_empty() && layered_as(prj, key, families::bodies_of(prj, &f.parent)).contains(b))
}

/// The bodies of family `key` as the editor shows them at the level the family is kept at:
/// where rules are offered as stored, below as Advanced shows them (S10, B3.5: a condition and changes by
/// a value are a view of the rules, `rules::view`); written back through
/// `families::put_bodies`, which stores them with rules again.
/// From the cache (B15.7): the views are made once per state of the family.
pub fn layered(prj: &Project, key: &str) -> Vec<Body> {
    thread_local! {
        static LAYERED: std::cell::RefCell<crate::app::symbol_editor::memo::Memo<Vec<Body>>> = const { std::cell::RefCell::new(crate::app::symbol_editor::memo::Memo::new(8)) };
    }
    let list = families::bodies_of(prj, key);
    if !shows_layers(prj, key) {
        return list;
    }
    let id = crate::app::symbol_editor::memo::fingerprint(prj, key, &serde_json::to_string(&list).unwrap_or_default());
    crate::app::symbol_editor::memo::cached(&LAYERED, id, || openecraft_core::families::rules::views(prj, key, &list))
}

/// The connections of family `key` as the editor shows them (see [`layered`]); written back
/// through `families::connections_edited`.
pub fn connections_layered(prj: &Project, key: &str) -> Vec<openecraft_core::model::families::Connection> {
    layered_as(prj, key, families::connections_of(prj, key))
}

/// `list` of family `key` (bodies, connections) as the family shows them (see [`layered`]).
pub fn layered_as<T: openecraft_core::families::rules::Layered>(prj: &Project, key: &str, list: Vec<T>) -> Vec<T> {
    if !shows_layers(prj, key) {
        return list;
    }
    openecraft_core::families::rules::views(prj, key, &list)
}

/// Whether the editor shows family `key` with layers, a view of its rules (the levels that
/// do not offer rules, `schema::offers`).
pub fn shows_layers(prj: &Project, key: &str) -> bool {
    use openecraft_core::families::schema;
    !families::get(prj, key).is_some_and(|f| schema::offers(&f.level, schema::Context::Rule))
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
    let bodies: Vec<Body> = layered(prj, key).into_iter().map(|b| if b.group == gk { Body { group: String::new(), ..b } } else { b }).collect();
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
    egui::ComboBox::from_id_salt(("symed_body_group_line", i)).width(openecraft_ui::fields::CHOICE_WIDTH).selected_text(name_of(now)).show_ui(ui, |ui| {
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
    let rows = layered(prj, key)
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

/// The line above the list of bodies (B11.6, shared with 2D: [`super::structure::filter_bar`]);
/// gives the filter, the search and the groups of the family with the key of a group made
/// (review R43.13: with the mouse, seen with the value edited).
fn filter_bar(ui: &mut egui::Ui, prj: &Project, (key, row): (&str, &Row), valued: bool, level: crate::app::symbol_editor::Level) -> (Filter, String, Option<MadeGroup>) {
    let shown = super::structure::shown(openecraft_core::families::schema::ElementKind::Body, level);
    let offered = super::structure::filters(&Filter::ALL, valued, shown);
    let grouped = shown.groups;
    let tip = tr("A new group of bodies seen while the value edited is chosen (always over the base form): the body chosen goes into it, further ones by their right click › Into group");
    let (filter, search, clicked) = super::structure::filter_bar(ui, "symed_bodies", &offered, grouped.then_some((true, tip)));
    let mut made = None;
    if clicked {
        if let Some(f) = families::get(prj, key) {
            let mut own = families::editable(f);
            let taken: Vec<_> = families::body_groups(prj, key).into_iter().map(|(_, g)| g.clone()).collect();
            let n = taken.len() + 1;
            let g = add_group(&mut own, &taken, &tr_fmt!("Group {}", n), &condition_of_row(row));
            made = Some((own.groups, g));
        }
    }
    (filter, search, made)
}

/// A section of the structure of 3D: its title, its tip, its bodies, the key of its group
/// and the condition it stands for (bodies dropped on its head get it, R48.14).
type Section = (String, String, Vec<usize>, Option<String>, Option<Vec<String>>);

/// The bodies of family `key` as the pane Structure at the left lists them (R33.7): a
/// list grouped by condition with separators, each row with an icon, its name and what
/// it is (repeated per piece, growing). `op` comes from the ribbon's tab 3D. The settings
/// of the one chosen are below it ([`body_settings`], R34.8).
#[allow(clippy::too_many_lines)]
/// At the level Expert (review R49, Mock R48-1, 2) `ex` holds the values of the preview
/// and the group chosen: each row shows the number of its rules and is grey when the rules
/// hide it, a group is chosen by its head.
#[allow(clippy::too_many_arguments)]
pub fn structure(ui: &mut egui::Ui, prj: &Project, (key, row, level): (&str, &Row, crate::app::symbol_editor::Level), (chosen_bodies, chosen_point, op): (&mut Vec<usize>, &mut Option<usize>, Option<BodyOp>), mut ex: Option<(&openecraft_parts::bodies::Values, &mut Option<String>)>, edits: &mut Vec<Edit>) {
    let Some(f) = families::get(prj, key) else { return };
    let expert = ex.is_some();
    let inherited = f.bodies.is_none();
    let mut bodies: Vec<Body> = layered(prj, key).to_vec();
    chosen_bodies.retain(|i| *i < bodies.len());
    let mut chosen = chosen_bodies.first().copied();
    let first_chosen = chosen;
    // All chosen (B13.8) when a command or Ctrl + click changed more than the first.
    let mut all_chosen: Option<Vec<usize>> = None;
    let add = ui.input(|i| i.modifiers.command);
    let mut changed = false;
    let mut grouped_by_ribbon: Option<MadeGroup> = None;
    // A menu of a body (review R44.8) asked in the frame before.
    let op = op.or_else(|| ui.data_mut(|d| { let id = egui::Id::unique(MENU_OP); let o = d.get_temp::<BodyOp>(id); d.remove::<BodyOp>(id); o }));
    // A command on every body chosen (B13.8): Delete hides those taken over as for one.
    let (op, many) = match op {
        Some(BodyOp::Many(ops)) => (None, Some(ops)),
        other => (other, None),
    };
    if let Some(ops) = many {
        let gone = bodies_of_ops(&ops);
        let removes = !ops.is_empty() && ops.iter().all(|o| matches!(o, BodyOp::Remove(_)));
        let gone: Vec<usize> = if removes && expert { gone.into_iter().filter(|i| bodies.get(*i).is_some_and(|b| hidden_first(prj, key, b))).collect() } else { gone };
        if removes && expert && super::del_choice(ui.ctx()) != Some(true) && !gone.is_empty() {
            let plain: Vec<BodyOp> = ops.iter().filter(|o| o.body().is_some_and(|i| !gone.contains(&i))).cloned().collect();
            for i in &gone {
                if let Some(b) = bodies.get_mut(*i) {
                    b.rules = super::expert::with_visible_base(&b.rules, "nein");
                }
            }
            let text = tr_fmt!("{} bodies hidden (Visible: No)", gone.len()).to_string();
            // The others (the same with every value) are deleted; the places of the hidden
            // ones follow.
            let order: Vec<Body> = bodies.clone();
            apply_many(&mut bodies, &plain, None);
            let gone: Vec<usize> = gone.iter().filter_map(|i| bodies.iter().position(|b| *b == order[*i])).collect();
            if super::del_choice(ui.ctx()).is_some() {
                super::toast(ui.ctx(), text, true);
            } else {
                super::toast_whole(ui.ctx(), text, key, &gone);
            }
            all_chosen = Some(Vec::new());
        } else if let (true, Row::Option(v)) = (removes && super::del_choice(ui.ctx()) != Some(true), row) {
            let taken: Vec<usize> = gone.iter().copied().filter(|i| bodies.get(*i).is_some_and(|b| !v.starts_with(lay::COUNT_ABOVE) && !own_body(b, row))).collect();
            for i in &taken {
                bodies[*i].when.push(format!("!{v}"));
            }
            if let Some(first) = taken.first() {
                hidden_message(ui.ctx(), prj, key, (&bodies[*first].name.clone(), &taken), v);
            }
            let own: Vec<BodyOp> = ops.into_iter().filter(|o| o.body().is_some_and(|i| !taken.contains(&i))).collect();
            apply_many(&mut bodies, &own, chosen);
            all_chosen = Some(Vec::new());
        } else {
            let ops: Vec<BodyOp> = ops.iter().map(|o| match o {
                BodyOp::Duplicate(i) if matches!(row, Row::Option(_)) => BodyOp::DuplicateWhen(*i, condition_of_row(row)),
                BodyOp::Paste(b) => BodyOp::Paste(Box::new(pasted(b, &condition_of_row(row)))),
                other => other.clone(),
            }).collect();
            all_chosen = Some(apply_many(&mut bodies, &ops, chosen));
        }
        chosen = all_chosen.as_ref().and_then(|l| l.first().copied());
        changed = true;
    }
    if let Some(op) = &op {
        let op = match op {
            BodyOp::Add(kind) => BodyOp::AddWhen(*kind, condition_of_row(row)),
            // Review R48.15: a copy made in a value is that value's (not repeated per piece).
            BodyOp::Duplicate(i) if matches!(row, Row::Option(_)) => BodyOp::DuplicateWhen(*i, condition_of_row(row)),
            BodyOp::Paste(b) if matches!(row, Row::Option(_)) => BodyOp::Paste(Box::new(pasted(b, &condition_of_row(row)))),
            BodyOp::Paste(b) => BodyOp::Paste(Box::new(pasted(b, &[]))),
            other => other.clone(),
        };
        let hide_first = matches!(&op, BodyOp::Remove(i) if bodies.get(*i).is_some_and(|b| hidden_first(prj, key, b)));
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
        } else if let (BodyOp::Remove(i), true, false, true) = (&op, expert, super::del_choice(ui.ctx()) == Some(true), hide_first) {
            // Review R50.20 (A-R49.12): in Expert too Del first hides the body (its base value
            // of Visible No) and asks at the bottom of the drawing area whether to delete it
            // entirely.
            if let Some(b) = bodies.get_mut(*i) {
                b.rules = super::expert::with_visible_base(&b.rules, "nein");
                let text = tr_fmt!("{} hidden (Visible: No)", families::translated(&b.name)).to_string();
                if super::del_choice(ui.ctx()).is_some() {
                    super::toast(ui.ctx(), text, true);
                } else {
                    super::toast_whole(ui.ctx(), text, key, &[*i]);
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
                    hidden_message(ui.ctx(), prj, key, (&b.name, &[*i]), v);
                    chosen = None;
                }
                _ => chosen = apply(&mut bodies, &op, chosen),
            }
            changed = true;
        } else {
            let under = chosen;
            chosen = apply(&mut bodies, &op, chosen);
            // R54.3, B8.6, R55.12: a new body in the middle of the face the view looks at, of
            // the chosen body where it is drawn (its rules and the value edited), else of the
            // whole model.
            if let (BodyOp::AddWhen(..), Some(n), Some(dir)) = (&op, chosen, ui.data(|d| d.get_temp::<[f32; 3]>(egui::Id::unique(LOOKING)))) {
                let values = ex.as_ref().map_or_else(|| values_for(prj, key, "", &[]), |(v, _)| (*v).clone());
                if let Some(side) = facing_bounds(&bodies, (under, n), row, expert, &values) {
                    bodies[n].at = openecraft_parts::bodies::on_facing_side(&bodies[n], side, dir);
                }
            }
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
    let (filter, search, made) = filter_bar(ui, prj, (key, row), value.is_some(), level);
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
    let reveal = to_reveal(ui, "symed_bodies", &chosen_key(chosen, *chosen_point));
    if ex.is_some() {
        ui.label(RichText::new(tr("Number = rules on the element · grey = not seen in the preview")).weak().small());
    }
    // Review R51.3: the scroll bar takes its own room, the marks at the right stay seen.
    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
    egui::ScrollArea::vertical().id_salt("symed_bodies").auto_shrink([false, false]).show(ui, |ui| {
        // The groups of the family first (concept v2 3.4, Mock 17), each with its condition,
        // then the other bodies by their condition.
        let shown = super::structure::shown(openecraft_core::families::schema::ElementKind::Body, level);
        let all_groups = families::body_groups(prj, key);
        // A level without groups lists their bodies as the others (B10.2).
        let family_groups: Vec<_> = all_groups.iter().filter(|_| shown.groups).cloned().collect();
        let mut sections: Vec<Section> = family_groups
            .iter()
            .map(|(_, g)| {
                let when = if g.when.is_empty() { tr("always").to_string() } else { condition_text(prj, key, &g.when) };
                (format!("{} · {}", families::translated(&g.name), when), g.when.join(" "), bodies.iter().enumerate().filter(|(_, b)| b.group == g.key).map(|(i, _)| i).collect(), Some(g.key.clone()), None)
            })
            .collect();
        let grouped = |b: &Body| family_groups.iter().any(|(_, g)| g.key == b.group);
        for (when, list) in groups(&bodies) {
            let list: Vec<usize> = list.into_iter().filter(|i| !grouped(&bodies[*i])).collect();
            let title = if when.is_empty() { tr("Base form").to_string() } else { condition_text(prj, key, &when) };
            sections.push((title, if when.is_empty() { tr("Bodies without a condition").to_string() } else { when.join(" ") }, list, None, Some(when)));
        }
        // A level without conditions (Basic, B7.5): the base form and one section of what is
        // there only with a value, kept and shown (B3.6), instead of a section per condition.
        if !shown.conditions {
            let group_when = |b: &Body| all_groups.iter().find(|(_, g)| g.key == b.group).is_some_and(|(_, g)| !g.when.is_empty());
            let (plain, with): (Vec<usize>, Vec<usize>) = sections.drain(..).flat_map(|s| s.2).partition(|i| bodies[*i].when.is_empty() && !group_when(&bodies[*i]));
            sections.push((tr("Base form").to_string(), tr("Bodies without a condition").to_string(), plain, None, None));
            if !with.is_empty() {
                sections.push((super::structure::with_a_value(), tr("Edited in Advanced or Expert").to_string(), with, None, None));
            }
        }
        // Filtered (Mock 17): what is hidden with the value comes last, under a title of its own.
        let mut hidden: Vec<usize> = Vec::new();
        for (_, _, list, _, _) in sections.iter_mut() {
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
        // The stack top first (B7.1, R53.13): a body that cuts away cuts what is listed under it.
        super::structure::sections_in_stack_order(&mut sections, |s| &mut s.2);
        super::structure::stack_order(&mut hidden);
        if let (false, Some(v)) = (hidden.is_empty(), value.as_deref()) {
            sections.push((tr_fmt!("Hidden with {}", condition_text(prj, key, &[v.to_string()])), String::new(), hidden, None, None));
        }
        // A group is shown also while it is empty: its menu (right click) renames it, sets
        // when it is seen or deletes it.
        let mut dropped: Option<BodyOp> = None;
        let from = families::get(prj, &f.parent).map_or_else(|| f.parent.clone(), |x| families::translated(&x.name));
        for (title, tip, list, group, condition) in sections.into_iter().filter(|(_, _, l, g, _)| !l.is_empty() || (g.is_some() && filter == Filter::All && search.is_empty())) {
            ui.add_space(2.0);
            // A section and a group fold away by their head (B7.2), as in 2D.
            let fold_key = group.clone().unwrap_or_else(|| title.clone());
            let mut group_grip: Option<egui::Response> = None;
            // Review R55.2: a section by condition moves as a block like a group (all of it:
            // not while the list is filtered).
            let block = (group.is_none() && !inherited && !list.is_empty() && filter == Filter::All && search.trim().is_empty()).then(|| list.clone());
            let (head, open) = super::structure::head(ui, "symed_bodies", &fold_key, RichText::new(title.clone()), |ui, _| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // A group is moved as a block by its grip (B7.2, B11.5).
                    if group.is_some() || block.is_some() {
                        let (rect, g) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::drag());
                        icons::paint(ui.painter(), rect, Icon::Grip, if g.hovered() { ui.visuals().strong_text_color() } else { ui.visuals().weak_text_color() });
                        group_grip = Some(g.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text(tr("Drag the group as a block to another place in the stack")));
                    }
                    match (&group, ex.as_mut()) {
                        // Expert: the group is chosen by its head, its rules edited in the properties.
                        (Some(gk), Some((values, chosen_group))) => {
                            let t = openecraft_core::families::rules::Target::Group(gk.clone());
                            super::expert::count_box(ui, super::expert::rule_count(prj, key, &t));
                            let name = family_groups.iter().find(|(_, g)| &g.key == gk).map(|(_, g)| families::translated(&g.name)).unwrap_or_default();
                            let on = chosen_group.as_deref() == Some(gk.as_str());
                            let seen = super::expert::seen_with(prj, key, &t, values);
                            let r = ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                let text = RichText::new(format!("{name}  ·  {}", tr("Group")));
                                ui.add(egui::Button::selectable(on, if seen { text } else { text.weak() }).truncate())
                            }).inner;
                            if r.clicked() {
                                **chosen_group = Some(gk.clone());
                                chosen = None;
                                *chosen_point = None;
                            }
                            r.on_hover_text(tr("A click chooses the group: its rules in the properties. Right click: rename the group, delete it"))
                        }
                        _ => ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(RichText::new(title.clone()).weak()).truncate().sense(Sense::click())).on_hover_text(if group.is_some() { tr("Right click: rename the group, set when it is seen, delete it").to_string() } else { tip.clone() })).inner,
                    }
                }).inner
            });
            if let Some(gk) = &group {
                head.context_menu(|ui| {
                    for (icon, text, up) in [(Icon::ChevronUp, tr("Move the group up"), true), (Icon::ChevronDown, tr("Move the group down"), false)] {
                        if icons::text_button(ui, icon, text).clicked() {
                            dropped = Some(BodyOp::MoveGroup(gk.clone(), up));
                            ui.close();
                        }
                    }
                    ui.separator();
                    if let Some(g) = group_menu(ui, prj, key, gk, chosen) {
                        new_groups = Some(g);
                    }
                });
                // Dropped on the head of a group: into it, over the others of it.
                if let Some(top) = list.first() {
                    if let Some(d) = super::structure::drag_and_drop(ui, group_grip.as_ref(), &head, super::structure::Dragged::Group(gk.clone())) {
                        dropped = Some(BodyOp::Drop(d, *top));
                    }
                } else if let Some(g) = &group_grip {
                    if g.drag_started() {
                        egui::DragAndDrop::set_payload(ui.ctx(), super::structure::Dragged::Group(gk.clone()));
                    }
                }
            } else {
                if let Some(members) = &block {
                    head.context_menu(|ui| {
                        for (icon, text, up) in [(Icon::ChevronUp, tr("Move the group up"), true), (Icon::ChevronDown, tr("Move the group down"), false)] {
                            if icons::text_button(ui, icon, text).clicked() {
                                dropped = Some(BodyOp::MoveBlock(members.clone(), up));
                                ui.close();
                            }
                        }
                    });
                }
                let what = block.clone().map_or(super::structure::Dragged::Row(None, 0), super::structure::Dragged::Block);
                match super::structure::drag_and_drop(ui, group_grip.as_ref(), &head, what) {
                    // R48.14: dropped on the head of a condition, the body gets it, as an element
                    // dropped on a layer in 2D (the command "Belongs to").
                    Some(super::structure::Dragged::Row(None, i)) => {
                        if let (Some(when), true) = (&condition, level.rank() >= openecraft_core::families::schema::ADVANCED && !inherited) {
                            dropped = Some(BodyOp::onto_condition(i, &all_chosen.clone().unwrap_or_else(|| chosen_bodies.clone()), when));
                        }
                    }
                    // A group or another section dropped on it: over its top body.
                    Some(d @ (super::structure::Dragged::Block(_) | super::structure::Dragged::Group(_))) => {
                        if let Some(top) = list.first() {
                            dropped = Some(BodyOp::Drop(d, *top));
                        }
                    }
                    _ => {}
                }
            }
            ui.separator();
            // Chosen on the model inside a section folded away: it opens (B11.2).
            if !open && reveal && chosen.is_some_and(|c| list.contains(&c)) {
                super::structure::unfold(ui, "symed_bodies", &fold_key);
            } else if !open {
                continue;
            }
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
                // Built-in names in the language shown (R32.2), names of the user as entered;
                // in Expert the kind beside the name instead of the marks (Mock R48-1).
                let name = families::translated(&b.name);
                let target = openecraft_core::families::rules::Target::Body(i);
                let mut l = super::structure::Line::new(super::structure::Glyph::Icon(icon), if expert { format!("{name}  ·  {}", kind_text(b)) } else { name });
                l.on = chosen == Some(i) || (chosen == first_chosen && all_chosen.is_none() && chosen_bodies.contains(&i)) || all_chosen.as_ref().is_some_and(|l| l.contains(&i));
                l.seen = ex.as_ref().is_none_or(|(values, _)| super::expert::seen_with(prj, key, &target, values));
                l.marks = if expert { Vec::new() } else { row_marks(prj, key, b, shown).into_iter().map(|(t, tag)| super::structure::Chip::new(t, tag)).collect() };
                // Taken over from the base family: a blue chain (review R44.11).
                l.taken = (inherited || taken_over(prj, key, b)).then(|| from.clone());
                l.rules = expert.then(|| super::expert::rule_count(prj, key, &target));
                l.tip = kind_text(b);
                l.grip = !inherited;
                let r = super::structure::line(ui, &l);
                r.name.context_menu(|ui| shared_body_menu(ui, prj, key, (i, b), level.rank()));
                if let Some(d) = super::structure::drag_and_drop(ui, r.grip.as_ref(), &r.row, super::structure::Dragged::Row(None, i)) {
                    dropped = Some(BodyOp::Drop(d, i));
                }
                if l.on && reveal {
                    r.name.scroll_to_me(Some(egui::Align::Center));
                }
                if r.name.clicked() {
                    // A click chooses one, with Ctrl it is added or taken away (B13.8, as on
                    // the drawing area).
                    let mut list = all_chosen.clone().unwrap_or_else(|| chosen_bodies.clone());
                    openecraft_parts::chosen::click(&mut list, i, add);
                    chosen = list.first().copied();
                    all_chosen = Some(list);
                    *chosen_point = None;
                    if let Some((_, g)) = ex.as_mut() {
                        **g = None;
                    }
                    seen(ui, "symed_bodies", &chosen_key(chosen, None));
                }
            }
        }
        match dropped {
            Some(BodyOp::Many(ops)) => {
                all_chosen = Some(apply_many(&mut bodies, &ops, chosen));
                chosen = all_chosen.as_ref().and_then(|l| l.first().copied());
                changed = true;
            }
            Some(op) => {
                chosen = apply(&mut bodies, &op, chosen);
                changed = true;
            }
            None => {}
        }
        // The connection points (reviews R41.1, R41.15): placed by themselves, chosen here or
        // on the model and moved by their arrows; not deleted (the family page sets them).
        let points = connections_layered(prj, key);
        if !points.is_empty() && super::structure::plain_head(ui, "symed_bodies", tr("Connections of the device"), tr("The connections of the family (set on its page): each has its point on the model, moved by its arrows, not deleted")) {
            for (i, c) in points.iter().enumerate() {
                let mut l = super::structure::Line::new(super::structure::Glyph::Connection, tr_fmt!("Connection point {}", c.name));
                l.on = *chosen_point == Some(i);
                l.marks.push(super::structure::Chip::new(if c.at.is_some() { tr("set") } else { tr("by itself") }, Tag::Repeat));
                l.marks.extend(c.moved.iter().filter(|_| shown.conditions).map(|m| super::structure::Chip::new(condition_text(prj, key, &m.when), Tag::Changed)));
                l.rules = expert.then(|| super::expert::rule_count(prj, key, &openecraft_core::families::rules::Target::Connection(i)));
                let r = super::structure::line(ui, &l);
                // R53.8: a connection chosen on the model comes into view in the list, as a body does.
                if l.on && reveal {
                    r.name.scroll_to_me(Some(egui::Align::Center));
                }
                if r.name.clicked() {
                    *chosen_point = Some(i);
                    chosen = None;
                    if let Some((_, g)) = ex.as_mut() {
                        **g = None;
                    }
                    seen(ui, "symed_bodies", &chosen_key(None, Some(i)));
                }
            }
        }
        // The reference (review R44.1): the zero point as a row of its own, chosen it is
        // set on the model (as Points › Zero point).
        if super::structure::plain_head(ui, "symed_bodies", tr("Placed from"), tr("What the bodies are placed from")) {
            let z = families::zero_of(prj, key);
            let mut l = super::structure::Line::new(super::structure::Glyph::Zero, tr("Zero point"));
            l.note = format!("{:.0} · {:.0} · {:.0} mm", z[0], z[1], z[2]);
            l.rules = expert.then(|| super::expert::rule_count(prj, key, &openecraft_core::families::rules::Target::Zero));
            l.tip = tr("A click sets the zero point on the model: it snaps to corners and middles").to_string();
            if super::structure::line(ui, &l).name.clicked() {
                ui.data_mut(|d| d.insert_temp(egui::Id::unique(ZERO_ROW), true));
            }
        }
    });
    *chosen_bodies = match all_chosen {
        Some(list) if list.first().copied() == chosen => list,
        _ if chosen == first_chosen => std::mem::take(chosen_bodies),
        _ => chosen.into_iter().collect(),
    };
    if changed || new_groups.is_some() {
        let mut own = families::editable(f);
        families::put_bodies(prj, &mut own, bodies);
        if let Some(g) = new_groups {
            own.groups = g;
        }
        edits.push(Edit::Family(Box::new(own)));
    }
}

/// What is chosen in the list of the 3D model as the list remembers it (R53.8): a body or a
/// connection point, so that either chosen on the model comes into view.
pub fn chosen_key(body: Option<usize>, point: Option<usize>) -> String {
    format!("{body:?} {point:?}")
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
    let mut bodies: Vec<Body> = layered(prj, key).to_vec();
    let Some(b) = bodies.get_mut(i) else { return };
    let values = values_for(prj, key, look, shown);
    let value = match row {
        Row::Option(k) if !k.starts_with(lay::COUNT_ABOVE) => Some(k.as_str()),
        _ => None,
    };
    // Review R39.9: a body the value edited does not have itself is changed by it: what is
    // set here is the change of the value (R39.5), the body itself stays.
    let prefill = condition_of_row(row);
    let changed = match value {
        Some(v) if !own_body(b, row) => {
            // S10, B10: what the value changes is set in its layer, read and written as rules.
            let mut done = false;
            let ctx = openecraft_core::families::values::layer_context(prj, key, v);
            let schema = openecraft_core::families::schema::Schema::builtin();
            if let (Some(ctx), Some(slevel), Some(view)) = (ctx, schema.level(level.key()), schema.view("model")) {
                let name = condition_text(prj, key, &[v.to_string()]);
                ui.add(egui::Label::new(RichText::new(tr_fmt!("Taken over: what is changed here, {} changes", name)).weak()).wrap());
                let e = super::props_ui::Element { prj, key, target: openecraft_core::families::rules::body_target(i), kind: openecraft_core::families::schema::ElementKind::Body, values: &values, zero: families::zero_of(prj, key), ctx };
                use openecraft_parts::rules as r;
                let fields = [r::SIZE, r::AT, r::COLOR];
                super::props_ui::element_rows(ui, &e, (&schema, slevel, view), &fields, edits);
                if fields.iter().any(|f| e.sets(f)) && ui.button(tr("Reset")).on_hover_text(tr("The body is with this value as it is without it")).clicked() {
                    b.changes.retain(|c| !(c.when.len() == 1 && c.when[0] == v));
                    done = true;
                }
            }
            // Review R41.9: all settings of the body taken over (size, place, repeat, its
            // condition …), for every value; folded, so that what the value changes comes first.
            // Review R51.20: listed below, not folded, as in Expert (without „when“).
            ui.add_space(4.0);
            ui.separator();
            ui.label(RichText::new(tr("For every value")).strong());
            done |= settings(ui, prj, (key, &prefill), (i, b), &values, level, edits);
            done
        }
        _ => settings(ui, prj, (key, &prefill), (i, b), &values, level, edits),
    };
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
    let Some(c) = connections_layered(prj, key).into_iter().nth(i) else { return };
    let zero = families::zero_of(prj, key);
    // Its own point with the value edited (review R46.6).
    let own_with = !when.is_empty() && c.moved.iter().any(|m| m.when == when);
    ui.label(RichText::new(tr_fmt!("Connection point {}", c.name)).strong());
    // S10, B10: the place in the context edited (always, the layer of a value, any other
    // condition), read and written the one way (`families::values`): a place with a value is
    // a rule on it.
    let schema = openecraft_core::families::schema::Schema::builtin();
    let ctx = openecraft_core::families::values::context_of(prj, key, when);
    let ctx_of_row = ctx.clone();
    let slevel = schema.level(&families::level_of(prj, key)).unwrap_or(&schema.levels[0]).to_owned();
    if let Some(view) = schema.view("model") {
        let values = openecraft_core::families::rules::domain(prj, key);
        let e = super::props_ui::Element { prj, key, target: openecraft_core::families::rules::connection_target(i), kind: openecraft_core::families::schema::ElementKind::Connection, values: &values, zero, ctx };
        super::props_ui::element_rows(ui, &e, (&schema, &slevel, view), &[openecraft_parts::rules::AT], edits);
    }
    // The places it has with other values, and its condition: rows of the field set.
    for m in c.moved.iter().filter(|m| m.when != when) {
        openecraft_ui::fields::row(ui, "", "", |ui| tag_chip(ui, &condition_text(prj, key, &m.when), Tag::Changed).on_hover_text(tr("Another place while this value is chosen: edit the value to move it")));
    }
    if !c.when.is_empty() {
        openecraft_ui::fields::row(ui, tr("Condition"), "", |ui| ui.label(condition_text(prj, key, &c.when)));
    }
    if !when.is_empty() {
        let text = if own_with { tr_fmt!("Moved here, the point has this place with {} only", condition_text(prj, key, when)) } else { tr_fmt!("Moved here, the point gets a place of its own with {}", condition_text(prj, key, when)) };
        ui.add(egui::Label::new(RichText::new(text).weak().small()).wrap());
    }
    // B6.1 (review R53.6): it repeats as a body does – the block Repeat of the description
    // (how, how many times, the step of this view), in the context edited.
    repeat_rows(ui, prj, key, i, (&ctx_of_row, "model", &[]), edits);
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


/// The settings of the zero point of family `key` below Expert (B10): the rows of the
/// description of a zero point in the context of condition `when` (always, the layer of a
/// value, any other condition), as for every other element.
pub fn zero_settings(ui: &mut egui::Ui, prj: &Project, key: &str, when: &[String], level: crate::app::symbol_editor::Level, edits: &mut Vec<Edit>) {
    use openecraft_core::families::schema::{ElementKind, Schema};
    ui.label(RichText::new(tr(ElementKind::Zero.title())).strong());
    let schema = Schema::builtin();
    if let (Some(slevel), Some(view)) = (schema.level(level.key()), schema.view("model")) {
        let values = openecraft_core::families::rules::domain(prj, key);
        let ctx = openecraft_core::families::values::context_of(prj, key, when);
        let e = super::props_ui::Element { prj, key, target: openecraft_core::families::rules::zero_target(), kind: ElementKind::Zero, values: &values, zero: [0.0; 3], ctx };
        super::props_ui::element_rows(ui, &e, (&schema, slevel, view), &[openecraft_parts::rules::AT], edits);
    }
    weak_note(ui, tr("Where the device touches what it is mounted on; the tool Zero point (O) sets it with a click on the model."));
}

/// The block Repeat of connection `i` of family `key` (B6.1, review R53.6): the rows of the
/// description – how it follows the number, how many times, the step of view `view` (B6.2) –
/// in context `ctx`, the same as for a body, at the level of the family; of them those of
/// `keys`, all where empty.
pub fn repeat_rows(ui: &mut egui::Ui, prj: &Project, key: &str, i: usize, (ctx, view, keys): (&openecraft_core::families::values::Context, &str, &[&str]), edits: &mut Vec<Edit>) {
    use openecraft_core::families::schema::{ElementKind, Schema};
    use openecraft_parts::rules as r;
    let schema = Schema::builtin();
    let (Some(slevel), Some(view)) = (schema.level(&families::level_of(prj, key)).copied(), schema.view(view).copied()) else { return };
    let values = openecraft_core::families::rules::domain(prj, key);
    let e = super::props_ui::Element { prj, key, target: openecraft_core::families::rules::connection_target(i), kind: ElementKind::Connection, values: &values, zero: families::zero_of(prj, key), ctx: ctx.clone() };
    super::props_ui::element_rows(ui, &e, (&schema, &slevel, &view), if keys.is_empty() { &[r::MODE, r::REPEAT, r::STEP] } else { keys }, edits);
}

/// Family `key` with connection `i` of its own list changed by `change`.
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
/// the rows of the description (potential, direction, voltage of the live potentials, cross
/// section and terminals but of data), each with where its value comes from and, where it is
/// its own over the base family's, the button that takes it back; then the colour its
/// potential gives.
pub fn electrical_settings(ui: &mut egui::Ui, prj: &Project, key: &str, i: usize, edits: &mut Vec<Edit>) {
    let Some(c) = families::connections_of(prj, key).into_iter().nth(i) else { return };
    use openecraft_core::families::schema::{ElementKind, Schema};
    use openecraft_parts::rules as r;
    let schema = Schema::builtin();
    let level = families::level_of(prj, key);
    ui.add_space(4.0);
    ui.label(RichText::new(tr("Electrical")).strong());
    if let (Some(slevel), Some(view)) = (schema.level(&level), schema.view("model")) {
        let values = openecraft_core::families::rules::domain(prj, key);
        let e = super::props_ui::Element { prj, key, target: openecraft_core::families::rules::connection_target(i), kind: ElementKind::Connection, values: &values, zero: families::zero_of(prj, key), ctx: openecraft_core::families::values::Context::Always };
        super::props_ui::element_rows(ui, &e, (&schema, slevel, view), &[r::POTENTIAL, r::DIRECTION, r::VOLTAGE, r::SECTION, r::TERMINALS], edits);
    }
    // The colour of the conductor its potential gives (Mock 47), not set by hand.
    if let Some(colour) = potential_colour(&c.potential) {
        openecraft_ui::fields::row(ui, tr("Colour"), "", |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(28.0, 14.0), Sense::hover());
            ui.painter().rect_filled(rect, 3.0, openecraft_ui::style::rgb(colour));
            ui.weak(tr("by the potential"));
        });
    }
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

/// The names the conditions and numbers of the bodies of family `key` may use: those of its
/// parameters and their values (B4, B5.2).
pub fn known_names(prj: &Project, key: &str) -> Vec<String> {
    families::params::of_family(prj, key).names()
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

/// A small weak note under a row of the field set, from the column of the fields on.
fn weak_note(ui: &mut egui::Ui, text: &str) {
    in_field_column(ui, |ui| ui.add(egui::Label::new(RichText::new(text).weak().small()).wrap()));
}

/// The problems of a field under its row of the field set.
fn problems_note(ui: &mut egui::Ui, problems: &[openecraft_parts::bodies::Problem]) {
    for m in problems_text(problems) {
        in_field_column(ui, |ui| ui.add(egui::Label::new(RichText::new(m).color(ui.visuals().error_fg_color)).wrap()));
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

/// What a cut cuts, as Advanced names it (review R52.6).
pub const CUTS: [(Cuts, &str); 4] = [(Cuts::All, tr_const!("all bodies")), (Cuts::Group, tr_const!("only bodies of the same group")), (Cuts::Chosen, tr_const!("only chosen bodies")), (Cuts::Condition, tr_const!("only this layer"))];

/// "Cuts" of body `b` of family `key` (review R52.6): which bodies (the list of the bodies to
/// tick for "only chosen bodies" is `chosen_cuts`, below the row); whether it changed. Expert
/// names the bodies of the same layer "bodies with the same condition".
pub fn cut_settings(ui: &mut egui::Ui, key: &str, b: &mut Body, level: crate::app::symbol_editor::Level) -> bool {
    let mut changed = false;
    let name = |c: Cuts| if c == Cuts::Condition && level == crate::app::symbol_editor::Level::Expert { tr("bodies with the same condition") } else { CUTS.iter().find(|(x, _)| *x == c).map_or("", |(_, t)| tr(t)) };
    // A file written before: the bodies before it in the list.
    let shown = b.cuts.map_or_else(|| tr("the bodies before it in the list").to_string(), |c| name(c).to_string());
    // A row of the field set (the list of the bodies to tick below it, `chosen_cuts`).
    let list: Vec<(Option<Cuts>, String)> = std::iter::once((None, shown.clone())).filter(|_| b.cuts.is_none()).chain(CUTS.iter().map(|(c, _)| (Some(*c), name(*c).to_string()))).collect();
    let mut now = b.cuts;
    if openecraft_ui::fields::choice(ui, ("symed_cuts", key), &mut now, &list) && now.is_some() {
        b.cuts = now;
        changed = true;
    }
    changed
}

/// The bodies to tick that body `b` cuts with "only chosen bodies"; whether one changed.
pub fn chosen_cuts(ui: &mut egui::Ui, prj: &Project, key: &str, b: &mut Body) -> bool {
    let mut changed = false;
    for other in layered(prj, key).iter().filter(|o| o.join == Join::Union && !o.name.is_empty() && o.name != b.name) {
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
pub fn settings(ui: &mut egui::Ui, prj: &Project, (key, prefill): (&str, &[String]), (i, b): (usize, &mut Body), values: &openecraft_parts::bodies::Values, level: crate::app::symbol_editor::Level, edits: &mut Vec<Edit>) -> bool {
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
    // B10: every property the description has, read and written the one way
    // (`families::values`, the base value: for every value of the parameters); the levels and
    // the kind of the body say which (`schema`: the join from Advanced, the colour of a body
    // that adds). Name (a built-in one in the language shown), join (cutting away cuts all
    // bodies before it until told otherwise), colour, measures and place.
    let schema = openecraft_core::families::schema::Schema::builtin();
    let bridge = (schema.level(level.key()), schema.view("model"));
    let e = super::props_ui::Element { prj, key, target: openecraft_core::families::rules::body_target(i), kind: openecraft_core::families::schema::ElementKind::Body, values, zero, ctx: openecraft_core::families::values::Context::Always };
    if let (Some(slevel), Some(view)) = bridge {
        use openecraft_core::families::values::NAME;
        super::props_ui::element_rows(ui, &e, (&schema, slevel, view), &[NAME], edits);
        openecraft_ui::fields::row(ui, tr("Form"), "", |ui| ui.label(kind_text(&Body { repeat: String::new(), grow: String::new(), shift: String::new(), join: Join::Union, ..b.clone() })));
        // The group (reviews R43.13, R51.25) in the row of the description, once (B9): a group
        // chosen, a new one made, the group deleted.
        super::props_ui::element_rows(ui, &e, (&schema, slevel, view), &[openecraft_core::families::values::GROUP, openecraft_parts::rules::JOIN], edits);
    }
    // Review R52.6 until B7.3 (R53.13): what a cut cuts is decided by the order alone; the
    // setting "Cuts" of older data the conversion could not put in order shows where it is set,
    // so that it can be taken away.
    if !basic && b.join == Join::Difference && (b.cuts.is_some() || !b.cut_list.is_empty()) {
        changed |= openecraft_ui::fields::row(ui, tr("Cuts"), tr("The bodies this body cuts away from, wherever they are in the list"), |ui| cut_settings(ui, key, b, level));
        if b.cuts == Some(Cuts::Chosen) {
            ui.indent("symed_chosen_cuts", |ui| changed |= chosen_cuts(ui, prj, key, b));
        }
    } else if let (Some(slevel), Some(view)) = bridge {
        // "not cut away" from the description (only where the body is added and older data
        // set it).
        super::props_ui::element_rows(ui, &e, (&schema, slevel, view), &[openecraft_parts::rules::UNCUT], edits);
    }
    // B10: colour, measures and place from the description of the families, read and written
    // the one way (`families::values`, the base value: for every value of the parameters).
    if let (Some(slevel), Some(view)) = bridge {
        use openecraft_core::families::values::{DEPTH, LENGTH, RADIUS};
        use openecraft_parts::rules as r;
        super::props_ui::element_rows(ui, &e, (&schema, slevel, view), &[r::COLOR, r::SIZE, RADIUS, LENGTH, r::AXIS, DEPTH, r::AT], edits);
    }
    // What the layers change of colour, place and size, with the menu of the changes in Expert
    // (Mock 13), then the conflicts.
    let marked: Vec<Field> = [Field::Colour, Field::Place, Field::Size].into_iter().filter(|f| (*f != Field::Colour || b.join == Join::Union) && (expert || !field_changes(b, *f).is_empty())).collect();
    if !marked.is_empty() {
        // Under the rows they belong to, in the column of the fields.
        in_field_column(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for f in marked {
                    field_marks(ui, prj, key, b, f);
                    if expert {
                        changed |= with_menu(ui, prj, key, b, f);
                    }
                }
            })
        });
    }
    for field in [Field::Colour, Field::Place, Field::Size] {
        if let Some(t) = conflict_text(prj, key, b, field) {
            egui::Frame::new().stroke(Stroke::new(1.0, ui.visuals().warn_fg_color)).corner_radius(4.0).inner_margin(4).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(t).small().color(ui.visuals().warn_fg_color)).wrap());
                // Mock 13: the order decides; the link lets the other win.
                if ui.link(tr("Change the order")).on_hover_text(tr("The second change comes first and wins")).clicked() {
                    changed |= swap_first_changes(b, field);
                }
            });
        }
    }
    // The rows of the field set (B9), the same column of labels as the rows of the description.
    use openecraft_ui::fields::row;
    {
        // Moved out by, from the description: a formula is shown read only in Simple.
        if let (Some(slevel), Some(view)) = bridge {
            super::props_ui::element_rows(ui, &e, (&schema, slevel, view), &[openecraft_parts::rules::RAISE], edits);
        }
        problems_note(ui, &openecraft_parts::bodies::check_number(&b.raise, &known));
        // Where it lies with the values shown: the place and what moves it out.
        let raise = openecraft_parts::bodies::number(&b.raise, values);
        let now: [f32; 3] = std::array::from_fn(|k| b.at[k] - zero[k] + if k == 2 { raise } else { 0.0 });
        weak_note(ui, &tr_fmt!("Lies now at {} / {} / {} mm from the zero point", fmt_mm(now[0]), fmt_mm(now[1]), fmt_mm(now[2])));
        // Repeat: one choice (concept v2 0.4: only here, no more in the ribbon); its fields
        // only where they matter.
        let how = repeat_of(b);
        if !basic {
            // Review R52.3: a list to choose from; B10: the row of the description, written
            // with the step its copies need (`values`, the same in Expert and on the command
            // line).
            if let (Some(slevel), Some(view)) = bridge {
                super::props_ui::element_rows(ui, &e, (&schema, slevel, view), &[openecraft_parts::rules::MODE], edits);
            }
            if max <= 1 {
                weak_note(ui, tr("The family has one piece only: set a number of pieces from–to in the pane Parameters to repeat bodies."));
            }
            if how != Repeat::Once {
                // B10: the formula of the way it follows the number, of the description (one
                // row "How many times" for each way, as a rule on it sets it).
                // Review R55.5: the step too, with its names, the same row as of a connection.
                if let (Some(slevel), Some(view)) = bridge {
                    super::props_ui::element_rows(ui, &e, (&schema, slevel, view), &[openecraft_parts::rules::REPEAT, openecraft_parts::rules::STEP], edits);
                }
                for k in 0..3 {
                    problems_note(ui, &openecraft_parts::bodies::check_number(&b.steps[k], &known));
                }
            }
        }
    }
    // Conditions: a field of their own in Expert; in Advanced the layer says when.
    if expert {
        changed |= row(ui, tr("Visible when"), tr("When the body is there: all terms hold (space: and); a|b: either; !a: not; count>1, count=2, count<4: the number. + lists the values with their parameter."), |ui| condition_field(ui, prj, key, ui.scope_id().with("body_when"), &mut b.when));
        problems_note(ui, &openecraft_parts::bodies::check_condition(&b.when, &known));
        // Mock 32: two values of one parameter that exclude each other never hold together.
        if let Some((x, y)) = never_true(prj, key, &b.when) {
            let (a, c) = (condition_text(prj, key, &b.when[x..=x]), condition_text(prj, key, &b.when[y..=y]));
            in_field_column(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(tr_fmt!("Never true: {} and {} are never chosen together", a, c)).color(ui.visuals().warn_fg_color)).wrap());
                if ui.button(tr("Either of them")).on_hover_text(tr("Visible with either of the two values")).clicked() {
                    either(&mut b.when, x, y);
                    changed = true;
                }
            });
        }
    } else if !b.when.is_empty() && !basic {
        row(ui, tr("Visible when"), "", |ui| {
            ui.add(egui::Label::new(RichText::new(condition_text(prj, key, &b.when)).weak()).truncate());
            super::expert_link(ui, tr("Set by the layer the body was made in; a condition of its own is set in Expert"));
        });
    }
    // With values (Mock 12, review R44.10): every value of a field with its condition;
    // in Advanced too, as the layers make them.
    if !basic && (expert || !b.changes.is_empty()) {
        changed |= changes_list(ui, prj, (key, prefill), b);
    }
    changed
}

/// `add` in the column of the fields of the field set, under a row (notes, lists).
fn in_field_column<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.add_space(openecraft_ui::fields::LABEL_WIDTH + ui.spacing().item_spacing.x);
        ui.vertical(add).inner
    })
    .inner
}

/// Family `key` without body `i` (review R39.14, the key Delete): removed from the list
/// where the row edited has it itself or no value is edited; a body taken over while a
/// value is edited is left out with the value (`!value` added to its condition).
pub fn deleted(prj: &Project, key: &str, row: &Row, i: usize) -> Option<DeviceFamily> {
    deleted_all(prj, key, row, &[i])
}

/// [`deleted`] for every body of `chosen` at once (B13.8).
pub fn deleted_all(prj: &Project, key: &str, row: &Row, chosen: &[usize]) -> Option<DeviceFamily> {
    let f = families::get(prj, key)?;
    let mut list = layered(prj, key).to_vec();
    let gone: Vec<usize> = openecraft_parts::chosen::order(chosen, false).into_iter().filter(|i| *i < list.len()).collect();
    if gone.is_empty() {
        return None;
    }
    for i in gone {
        match row {
            Row::Option(v) if !v.starts_with(lay::COUNT_ABOVE) && !own_body(&list[i], row) => list[i].when.push(format!("!{v}")),
            _ => {
                list.remove(i);
            }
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
/// while a value is edited (its layer, `body_settings`). Rows of the grid of [`settings`].
fn changes_list(ui: &mut egui::Ui, prj: &Project, (key, prefill): (&str, &[String]), b: &mut Body) -> bool {
    let mut changed = false;
    let names = known_names(prj, key);
    let known: Vec<&str> = names.iter().map(String::as_str).collect();
    let zero = families::zero_of(prj, key);
    openecraft_ui::fields::row(ui, tr("With values"), tr("What values change of the body (the first that holds): its colour, place or size under a condition; also made by choosing the value in the pane Parameters and then changing the body"), |_| ());
    in_field_column(ui, |ui| {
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

/// A length in mm, one decimal at most.
fn fmt_mm(v: f32) -> String {
    let r = (v * 10.0).round() / 10.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r:.1}") }
}

/// The step of body `b` set to `parts` (each a number or a name; empty: back to the number
/// the name stands for now).
pub fn put_step(b: &mut Body, parts: &[String]) {
    let now = b.step_for(&openecraft_parts::bodies::Values::new());
    for (k, p) in parts.iter().enumerate().take(3) {
        let p = p.trim();
        if p.is_empty() {
            b.step[k] = now[k];
            b.steps[k].clear();
        } else if let Some(v) = openecraft_ui::fields::parse_number(p) {
            b.step[k] = v as f32;
            b.steps[k].clear();
        } else {
            b.steps[k] = p.to_string();
        }
    }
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
/// From the cache (B15.7): made once per state of the family and what is asked.
pub fn model(prj: &Project, key: &str, (look, shown): (&str, &[String]), (row, chosen): (&Row, Option<usize>), how: Shown) -> Option<openecraft_parts::Mesh3d> {
    thread_local! {
        static MODELS: std::cell::RefCell<crate::app::symbol_editor::memo::Memo<Option<openecraft_parts::Mesh3d>>> = const { std::cell::RefCell::new(crate::app::symbol_editor::memo::Memo::new(16)) };
    }
    let drawn = (serde_json::to_string(&families::bodies_of(prj, key)).unwrap_or_default(), serde_json::to_string(&families::connections_of(prj, key)).unwrap_or_default());
    let asked = (look, shown, format!("{row:?} {chosen:?} {how:?}"), drawn);
    let id = crate::app::symbol_editor::memo::fingerprint(prj, key, &asked);
    crate::app::symbol_editor::memo::cached(&MODELS, id, || made_model(prj, key, (look, shown), (row, chosen), how))
}

fn made_model(prj: &Project, key: &str, (look, shown): (&str, &[String]), (row, chosen): (&Row, Option<usize>), how: Shown) -> Option<openecraft_parts::Mesh3d> {
    let drawn: Vec<Body> = drawn_list(prj, key, (look, shown), (row, chosen), how).into_iter().map(|(_, b)| b).collect();
    if drawn.is_empty() {
        return None;
    }
    let values = values_for(prj, key, look, shown);
    let mut mesh = openecraft_parts::bodies::mesh(&drawn, &values);
    marks::striped(&mut mesh);
    families::shift_to_zero(&mut mesh, shown_zero(prj, key, (look, shown)));
    Some(mesh)
}

/// The bodies a 3D view of family `key` draws as `how` asks, each with the body of the
/// family it shows (`None`: a mark a click passes through, the see-through of a cut): one
/// list for what is drawn and what a click meets (review R55.1: a click meets what is seen,
/// also where a body of another layer cuts it; review R55.9: the further pieces of what is
/// repeated pale, as [`Mark::Repeated`], a click on one chooses its body).
pub fn drawn_list(prj: &Project, key: &str, (look, shown): (&str, &[String]), (row, chosen): (&Row, Option<usize>), how: Shown) -> Vec<(Option<usize>, Body)> {
    let bodies = &layered(prj, key);
    if bodies.is_empty() {
        return Vec::new();
    }
    let values = values_for(prj, key, look, shown);
    let some = |list: Vec<(usize, Body)>| list.into_iter().map(|(i, b)| (Some(i), b)).collect::<Vec<_>>();
    match how {
        Shown::Canvas { context } => {
            // The context, in the order of the bodies (a cut still cuts).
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
            let at = chosen.and_then(|c| kept.iter().position(|i| *i == c));
            let list = tinted(&list, row, at, true);
            // Review R47.12: what a body cuts away is seen through, after the rest.
            // Review R51.23: only that of the body chosen.
            let cuts: Vec<(Option<usize>, Body)> = list.iter().enumerate().filter(|(j, b)| b.join == Join::Difference && Some(*j) == at).map(|(_, b)| (None, Body { join: Join::Union, color: CUT, changes: Vec::new(), repeat: String::new(), ..b.clone() })).collect();
            let mut out = some(repeated_split(&list, &values, at, true).into_iter().map(|(j, b)| (kept[j], b)).collect());
            out.extend(cuts);
            out
        }
        Shown::Expert { faded } => {
            let back = openecraft_ui::style::mark::CONTEXT;
            let mut list = tinted(bodies, row, chosen, true);
            // A body that cuts and is not there cuts nothing, also when faded.
            for b in list.iter_mut().filter(|b| faded && b.join == Join::Union) {
                if !openecraft_parts::bodies::present(b, &values) {
                    b.when.clear();
                    b.rules.retain(|r| r.field != openecraft_parts::rules::VISIBLE);
                    b.color = std::array::from_fn(|k| ((b.color[k] as u16 + 3 * back[k] as u16) / 4) as u8);
                }
            }
            some(repeated_split(&list, &values, chosen, true))
        }
        Shown::Preview(p) => {
            let drawn = tinted(bodies, row, None, p.derived);
            if p.repeated {
                some(repeated_split(&drawn, &values, None, false))
            } else {
                some(drawn.into_iter().enumerate().collect())
            }
        }
    }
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
    repeated_split(bodies, values, chosen, false).into_iter().map(|(_, b)| b).collect()
}

/// [`repeated_marked`] with the index in `bodies` of the body each one shows; `keep`: the
/// further pieces of a body marked otherwise keep its mark (the drawing area, reviews R41.7,
/// R55.9: taken over wins). The steps are numbers then, as with all bodies together (a step
/// `piece` is one piece of the device, not of the bodies split).
pub fn repeated_split(bodies: &[Body], values: &openecraft_parts::bodies::Values, chosen: Option<usize>, keep: bool) -> Vec<(usize, Body)> {
    let mut out = Vec::new();
    let piece = openecraft_parts::bodies::piece_size(bodies, values);
    for (i, b) in bodies.iter().enumerate() {
        let b = &Body { step: b.step_in(values, piece), steps: Default::default(), ..b.clone() };
        let copies = if b.repeat.trim().is_empty() { 1.0 } else { openecraft_parts::bodies::number(&b.repeat, values).round() };
        if copies < 2.0 || Some(i) == chosen || b.join != Join::Union {
            out.push((i, b.clone()));
            continue;
        }
        out.push((i, Body { repeat: "1".into(), ..b.clone() }));
        // The others: from the second piece on (one kind of repeating, B6).
        let mut more = Body { repeat: format!("{}", copies - 1.0), at: std::array::from_fn(|k| b.at[k] + b.step[k]), ..b.clone() };
        if !(keep && Mark::ALL.iter().any(|m| m.key() == b.color)) {
            marked_as(&mut more, Mark::Repeated);
        }
        out.push((i, more));
    }
    out
}

/// What the conditions of the bodies of family `key` see for `look` and `shown`.
pub fn values_for(prj: &Project, key: &str, look: &str, shown: &[String]) -> openecraft_parts::bodies::Values {
    let choice = families::choice(prj, key, look, shown);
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
/// coordinates of the bodies: of the bodies drawn as `how` asks while row `row` is edited
/// (review R36.4; review R55.1: as they are drawn, cut by the bodies of other layers too; a
/// further piece of a body repeated is that body, review R55.9).
/// `chosen`: the body chosen, met also where it cuts away (review R51.22).
pub fn picked(prj: &Project, key: &str, (look, shown): (&str, &[String]), (from, dir): ([f32; 3], [f32; 3]), (row, how): (&Row, Shown), chosen: Option<usize>) -> Option<(usize, [f32; 3])> {
    let zero = shown_zero(prj, key, (look, shown));
    let from = [from[0] + zero[0], from[1] + zero[1], from[2] + zero[2]];
    let list: Vec<(usize, Body)> = drawn_list(prj, key, (look, shown), (row, chosen), how).into_iter().filter_map(|(i, b)| i.map(|i| (i, b))).collect();
    let only: Vec<Body> = list.iter().map(|(_, b)| b.clone()).collect();
    let mine = chosen.and_then(|c| list.iter().position(|(i, _)| *i == c));
    openecraft_parts::bodies::pick_with(&only, &values_for(prj, key, look, shown), from, dir, mine).map(|(i, at)| (list[i].0, at))
}

/// The points of the bodies of family `key` the zero point and a dragged body snap to
/// (R34.1), in the coordinates of the model drawn from the zero point; those of the
/// bodies drawn only (`drawn`, as [`picked`]).
pub fn snaps(prj: &Project, key: &str, (look, shown): (&str, &[String]), drawn: Option<(&Row, Option<usize>)>) -> Vec<([f32; 3], usize)> {
    let zero = shown_zero(prj, key, (look, shown));
    let bodies = &layered(prj, key);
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
    let all = layered(prj, key);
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
