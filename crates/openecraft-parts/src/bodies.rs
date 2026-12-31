//! 3D models as data (review R31.2): bodies – boxes, cylinders and extrusions of an
//! outline – placed from the mounting reference of a part (for a device on a wall: the
//! wall surface, x to the right, y up, z out of the wall), each with its colour, the
//! condition under which it is there, the way it is joined to the bodies before it and
//! how it follows the number of the device (repeated per outlet, or growing with them).
//! A device family keeps its bodies in its file; nothing is generated per device in code.
//!
//! Conditions and numbers read the values of a device by name ([`Values`]): a yes / no
//! parameter or an option is 1 or 0, the number of the device is `count`.

use crate::{Mesh3d, Model2d, Prim2d};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The values of a device a model is built for: `count`, and 1 for each option or yes /
/// no parameter that is chosen (a choice: its chosen value as 1).
pub type Values = BTreeMap<String, f32>;

/// The shape of a body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum Shape {
    /// A box from `at` over `size` (x, y, z).
    Box { size: [f32; 3] },
    /// A cylinder from the centre of its base at `at` along `axis` (0 = x, 1 = y, 2 = z,
    /// out of the wall) over `len`.
    Cylinder {
        r: f32,
        len: f32,
        #[serde(default = "out_of_the_wall")]
        axis: usize,
    },
    /// The outline `outline` (x, y, a convex polygon) from `at` over `depth` along z.
    Extrusion { outline: Vec<[f32; 2]>, depth: f32 },
    /// A pyramid (review R48.17): its base the rectangle from `at` over `size` x and y on
    /// the wall side, its tip above the middle of the base, `size` z out of the wall.
    Pyramid { size: [f32; 3] },
}

fn out_of_the_wall() -> usize {
    2
}

/// How a body is joined to the bodies before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Join {
    /// Added to them.
    #[default]
    Union,
    /// Cut out of the bodies before it. Exact for all shapes: boxes, cylinders (as prisms of
    /// 24 sides, the way they are drawn) and convex outlines are cut as convex solids; a
    /// box cut by a box stays boxes.
    Difference,
    /// The bodies before it keep only what lies inside it (exact as for `Difference`).
    Intersection,
}

/// A body of a model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Body {
    /// Its name in the tree of bodies (e.g. `frame`, `outlet`, `lid`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// What a family built on its family names it by where it is renamed there (concept v2
    /// 3.6); empty: its name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// In a family built on another: the body of the base family is not there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    #[serde(flatten)]
    pub shape: Shape,
    /// Where it starts from the mounting reference (mm).
    #[serde(default)]
    pub at: [f32; 3],
    #[serde(default = "white")]
    pub color: [u8; 3],
    /// Terms that must all hold for the body to be there: `usb` (chosen), `!lid` (not
    /// chosen), `count>1`, `count=2`, `count<4`. Empty: always.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<String>,
    #[serde(default, skip_serializing_if = "is_union")]
    pub join: Join,
    /// How many times it is there, each `step` further: a number of the values such as
    /// `count` (one per outlet). Empty: once.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub repeat: String,
    /// It is moved by `step` this many times (`count`: after the outlets).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub shift: String,
    /// It grows by `step` this many times (`count-1`: a frame for all outlets, its length
    /// the length of one and the step for each further one).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub grow: String,
    /// The offset of [`Body::repeat`], [`Body::shift`] and [`Body::grow`].
    #[serde(default, skip_serializing_if = "is_zero")]
    pub step: [f32; 3],
    /// Moved out of the wall by this many mm, a number of the values such as `28*surface`
    /// (in front of the housing of a surface-mounted device).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub raise: String,
    /// What values change of the body (review R38.13: its colour with IP55), the first
    /// that holds; `recolor` in files written before.
    #[serde(default, alias = "recolor", skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<BodyChange>,
    /// The step along x, y, z as a number of the values instead of `step` where it is not
    /// empty (review R34.11): `width`, `height` and `depth` are the size of the body, so
    /// that `width` puts the copies side by side.
    #[serde(default, skip_serializing_if = "no_steps")]
    pub steps: [String; 3],
    /// The group of the family it belongs to (concept v2 0.8); its condition holds for the
    /// body too: the values hold `group:<key>` as 0 while it does not. Empty: none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// Rules on its settings (review R48, level Expert): visible, colour, place, size,
    /// raise, repeat; the most exact one that holds wins over the value above and the
    /// changes of the values (`crate::rules`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<crate::rules::Rule>,
    /// Read from files of before B7.3 only: which bodies a body that cuts cut (review R52.6:
    /// `all`, `group`, `chosen`, `condition`) and the bodies chosen; [`order_old_cuts`] puts the
    /// list in the order that cuts the same and clears them. Never written.
    #[serde(default, rename = "cuts", skip_serializing)]
    pub old_cuts: Option<String>,
    #[serde(default, rename = "cut_list", skip_serializing)]
    pub old_cut_list: Vec<String>,
    /// Never cut by another body (an insert in the opening of a frame).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncut: bool,
}

impl Body {
    /// A white body of `shape` at the mounting reference, always there, once.
    pub fn new(shape: Shape) -> Body {
        Body { name: String::new(), id: String::new(), hidden: false, shape, at: [0.0; 3], color: white(), when: Vec::new(), join: Join::Union, repeat: String::new(), shift: String::new(), grow: String::new(), step: [0.0; 3], raise: String::new(), changes: Vec::new(), steps: Default::default(), group: String::new(), rules: Vec::new(), old_cuts: None, old_cut_list: Vec::new(), uncut: false }
    }

    /// The size of the body along x, y and z (a cylinder: its diameter across its axis).
    pub fn size(&self) -> [f32; 3] {
        match &self.shape {
            Shape::Box { size } | Shape::Pyramid { size } => size.map(f32::abs),
            Shape::Cylinder { r, len, axis } => std::array::from_fn(|i| if i == (*axis).min(2) { len.abs() } else { 2.0 * r.abs() }),
            Shape::Extrusion { outline, depth } => {
                let span = |k: usize| outline.iter().map(|p| p[k]).fold(f32::MIN, f32::max) - outline.iter().map(|p| p[k]).fold(f32::MAX, f32::min);
                if outline.is_empty() { [0.0, 0.0, depth.abs()] } else { [span(0), span(1), depth.abs()] }
            }
        }
    }

    /// The step of the copies for `values`: `steps` where set (with the size of the body
    /// as `width`, `height`, `depth`), else `step`.
    pub fn step_for(&self, values: &Values) -> [f32; 3] {
        self.step_in(values, [0.0; 3])
    }

    /// [`Body::step_for`] with `piece` the size of one piece of the device along x, y, z
    /// (the name `piece` of a step, review R35.11: the pieces side by side).
    pub fn step_in(&self, values: &Values, piece: [f32; 3]) -> [f32; 3] {
        crate::repeat::named_step(self.step, &self.steps, values, piece, Some(self.size()))
    }

    /// Whether its pieces are put side by side (review R35.11): its step along x is the
    /// width of one piece of the device, along y and z nothing.
    pub fn side_by_side(&self) -> bool {
        self.steps[0].trim() == PIECE && self.steps[1].trim().is_empty() && self.steps[2].trim().is_empty() && self.step[1] == 0.0 && self.step[2] == 0.0
    }

    /// Whether it is repeated, moved or grown by the number (it has a step).
    pub fn stepped(&self) -> bool {
        !self.repeat.trim().is_empty() || !self.grow.trim().is_empty() || !self.shift.trim().is_empty()
    }
}

/// The name of a step that is the size of one piece of the device (review R35.11).
pub const PIECE: &str = "piece";

/// Whether the pieces of the model of `bodies` are put side by side (review R35.11): every
/// body repeated, moved or grown by the number steps by the width of one piece.
pub fn all_side_by_side(bodies: &[Body]) -> bool {
    let mut stepped = bodies.iter().filter(|b| b.stepped()).peekable();
    stepped.peek().is_some() && stepped.all(Body::side_by_side)
}

/// Body `i` of `bodies` following the number by `mode` (see [`Body::set_mode`]), wherever
/// that is set (the editor at every level, the command line). Without a step its copies
/// would lie on each other: side by side, one piece further, where the other bodies are put
/// so (review R48 M13), else one width of its own.
pub fn set_mode_of(bodies: &mut [Body], i: usize, mode: &str) {
    let Some(b) = bodies.get_mut(i) else { return };
    b.set_mode(mode);
    if b.mode() == "once" || b.step != [0.0; 3] || !b.steps.iter().all(String::is_empty) {
        return;
    }
    let others: Vec<Body> = bodies.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, x)| x.clone()).collect();
    let b = &mut bodies[i];
    if others.iter().any(Body::stepped) && all_side_by_side(&others) {
        b.steps = [PIECE.into(), String::new(), String::new()];
    } else {
        b.step[0] = match &b.shape {
            Shape::Box { size } | Shape::Pyramid { size } => size[0],
            Shape::Cylinder { r, .. } => 2.0 * r,
            Shape::Extrusion { outline, .. } => outline.iter().map(|p| p[0]).fold(f32::MIN, f32::max) - outline.iter().map(|p| p[0]).fold(f32::MAX, f32::min),
        };
    }
}

/// The size of one piece of the device made of `bodies` for `values` along x, y and z:
/// the box round the bodies of its base form with the number 1 (review R47.13: what a
/// value adds, a surge protection module beside it, does not widen the step).
pub fn piece_size(bodies: &[Body], values: &Values) -> [f32; 3] {
    let mut one = values.clone();
    one.insert("count".into(), 1.0);
    let none = Values::from([("count".to_string(), 1.0)]);
    let base: Vec<Body> = bodies.iter().filter(|b| holds(&b.when, &none)).map(|b| Body { when: Vec::new(), ..b.clone() }).collect();
    let made = pieces_at(if base.is_empty() { bodies } else { &base }, &one, [0.0; 3]);
    if made.is_empty() {
        return [0.0; 3];
    }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for (p, _) in &made {
        let (a, b) = p.bounds();
        for k in 0..3 {
            lo[k] = lo[k].min(a[k]);
            hi[k] = hi[k].max(b[k]);
        }
    }
    std::array::from_fn(|k| hi[k] - lo[k])
}

/// One piece of a device: its size (the name `piece` of a step) and how far the next one
/// lies.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OnePiece {
    pub size: [f32; 3],
    pub step: [f32; 3],
}

/// One piece of the device made of `bodies` for `values` (B6: one rule of repeating for every
/// kind of element): its size ([`piece_size`]) and as its step that of the first body there
/// repeated or grown by the pieces, else the size along x. What an element without a step
/// of its own repeats by, shown and computed alike (B3).
pub fn one_piece(bodies: &[Body], values: &Values) -> OnePiece {
    use crate::repeat::Mode;
    let size = piece_size(bodies, values);
    let step = bodies
        .iter()
        .filter(|b| present(b, values))
        .map(|b| b.applied(values))
        .filter(|b| matches!(b.repeat_spec().0, Mode::PerPiece | Mode::Grows))
        .map(|b| b.step_in(values, size))
        .find(|s| s.iter().any(|x| x.abs() > 1e-6))
        .unwrap_or([size[0], 0.0, 0.0]);
    OnePiece { size, step }
}

fn no_steps(s: &[String; 3]) -> bool {
    crate::repeat::no_steps(s)
}

/// A change of a body by a value (reviews R38.13, R39.5, R39.9): while `when` holds (mostly
/// the key of the value alone, `ip55`) the body has another colour, place or size – what
/// a user changes of a body taken over while that value is edited. Unset: as the body.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BodyChange {
    pub when: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    /// Its place from the mounting reference (mm), as [`Body::at`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f32; 3]>,
    /// Its size along x, y and z (mm), as [`Body::size`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f32; 3]>,
    /// Its shape where a size does not say it (TV7 e): a cylinder on another axis, an outline
    /// turned or mirrored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
}

impl BodyChange {
    /// Whether it changes nothing.
    pub fn is_empty(&self) -> bool {
        self.color.is_none() && self.at.is_none() && self.size.is_none() && self.shape.is_none()
    }
}

impl Body {
    /// The change value `key` makes to the body, if it makes one.
    pub fn change_by(&self, key: &str) -> Option<&BodyChange> {
        self.changes.iter().find(|c| c.when.len() == 1 && c.when[0] == key)
    }

    /// The colour of the body while `values` hold.
    pub fn color_in(&self, values: &Values) -> [u8; 3] {
        self.changes.iter().filter(|c| holds(&c.when, values)).find_map(|c| c.color).unwrap_or(self.color)
    }

    /// The body as it is while `values` hold: of every property the first change that
    /// holds and sets it (review R39.5), the changes themselves left out.
    pub fn applied(&self, values: &Values) -> Body {
        let held: Vec<&BodyChange> = self.changes.iter().filter(|c| holds(&c.when, values)).collect();
        let mut out = self.with(&held);
        if self.rules.is_empty() {
            return out;
        }
        // A rule wins over a change of a value where it is at least as exact (F-R48.1).
        use crate::rules::{self as r, Rule};
        let exact = |c: Option<&&BodyChange>| c.map_or(0, |c| change_exactness(&c.when, values));
        let wins = |rule: Option<&Rule>, change: Option<&&BodyChange>| rule.is_some_and(|x| change.is_none() || r::exactness(&x.when, values) >= exact(change));
        if let Some(x) = r::applying(&self.rules, r::COLOR, None, values) {
            if wins(Some(x), held.iter().find(|c| c.color.is_some())) {
                out.color = r::color(&x.value).unwrap_or(out.color);
            }
        }
        // Review R51.9: a place, size or step may use the size of the body (`width`,
        // `height`, `depth`, as it is before its rules) instead of a number.
        let mut own = values.clone();
        let sized = out.size();
        for (k, name) in ["width", "height", "depth"].into_iter().enumerate() {
            own.entry(name.to_string()).or_insert(sized[k]);
        }
        let part = |field: &str, k: usize, base: f32| r::applying(&self.rules, field, Some(k), values).and_then(|x| crate::expr::number(x.part(k).unwrap_or(""), &own)).map_or(base, |n| n as f32);
        let at_change = held.iter().find(|c| c.at.is_some());
        for (k, at) in out.at.iter_mut().enumerate() {
            if wins(r::applying(&self.rules, r::AT, Some(k), values), at_change) {
                *at = part(r::AT, k, *at);
            }
        }
        let size_change = held.iter().find(|c| c.size.is_some());
        if (0..3).any(|k| wins(r::applying(&self.rules, r::SIZE, Some(k), values), size_change)) {
            let now = out.size();
            out.set_size(std::array::from_fn(|k| if wins(r::applying(&self.rules, r::SIZE, Some(k), values), size_change) { part(r::SIZE, k, now[k]) } else { now[k] }));
        }
        if let Some(x) = r::applying(&self.rules, r::RAISE, None, values) {
            out.raise = x.value.clone();
        }
        if let Some(x) = r::applying(&self.rules, r::JOIN, None, values) {
            out.join = match x.value.trim() {
                "difference" => Join::Difference,
                "intersection" => Join::Intersection,
                _ => Join::Union,
            };
        }
        out.uncut = r::flag(&self.rules, r::UNCUT, values, out.uncut);
        if let (Shape::Cylinder { axis, .. }, Some(x)) = (&mut out.shape, r::applying(&self.rules, r::AXIS, None, values)) {
            *axis = crate::expr::number(&x.value, values).map_or(*axis, |n| (n.round().clamp(0.0, 2.0)) as usize);
        }
        for k in 0..3 {
            if let Some(x) = r::applying(&self.rules, r::STEP, Some(k), values) {
                // The size of one piece is known where the copies are made (`step_in`).
                let text = x.part(k).unwrap_or("").trim().to_string();
                if crate::expr::parse(&text).is_ok_and(|e| e.names().iter().any(|n| n == PIECE)) {
                    out.steps[k] = text;
                } else {
                    out.step[k] = part(r::STEP, k, out.step[k]);
                    out.steps[k].clear();
                }
            }
        }
        // How it follows the number (review R50.7): its formula moves to the way chosen.
        if let Some(x) = r::applying(&self.rules, r::MODE, None, values) {
            out.set_mode(x.value.trim());
        }
        if let Some(x) = r::applying(&self.rules, r::REPEAT, None, values) {
            match out.mode() {
                "grows" => out.grow = x.value.clone(),
                "after" => out.shift = x.value.clone(),
                _ => out.repeat = x.value.clone(),
            }
        }
        out.rules = self.rules.clone();
        out
    }

    /// How it follows the number as the one kind of repeating (B6) with its "how many times".
    pub fn repeat_spec(&self) -> (crate::repeat::Mode, &str) {
        use crate::repeat::Mode;
        match self.mode() {
            "piece" => (Mode::PerPiece, self.repeat.as_str()),
            "grows" => (Mode::Grows, self.grow.as_str()),
            "after" => (Mode::After, self.shift.as_str()),
            _ => (Mode::Once, ""),
        }
    }

    /// How it follows the number: `once`, `piece` (`repeat`), `grows` (`grow`) or `after`
    /// (`shift`).
    pub fn mode(&self) -> &'static str {
        if !self.repeat.trim().is_empty() {
            "piece"
        } else if !self.grow.trim().is_empty() {
            "grows"
        } else if !self.shift.trim().is_empty() {
            "after"
        } else {
            "once"
        }
    }

    /// The way it follows the number set to `mode` (see [`Body::mode`]), its formula ("how
    /// many times") kept, `count` where it had none.
    pub fn set_mode(&mut self, mode: &str) {
        if self.mode() == mode || (mode == "per_piece" && self.mode() == "piece") {
            return;
        }
        let formula = [&self.repeat, &self.grow, &self.shift].into_iter().find(|f| !f.trim().is_empty()).cloned().unwrap_or_default();
        let formula = |grows: bool| if formula.is_empty() { if grows { "count-1".to_string() } else { "count".to_string() } } else { formula.clone() };
        let (repeat, grow, shift) = match mode {
            "piece" | "per_piece" => (formula(false), String::new(), String::new()),
            "grows" => (String::new(), formula(true), String::new()),
            "after" => (String::new(), String::new(), formula(false)),
            _ => (String::new(), String::new(), String::new()),
        };
        (self.repeat, self.grow, self.shift) = (repeat, grow, shift);
    }

    /// The body with the change of value `key` alone applied (what it looks like while
    /// that value is edited).
    pub fn changed_by_value(&self, key: &str) -> Body {
        self.with(&self.change_by(key).into_iter().collect::<Vec<_>>())
    }

    fn with(&self, changes: &[&BodyChange]) -> Body {
        let mut out = Body { changes: Vec::new(), ..self.clone() };
        if let Some(c) = changes.iter().find_map(|c| c.color) {
            out.color = c;
        }
        if let Some(shape) = changes.iter().find_map(|c| c.shape.as_ref()) {
            out.shape = shape.clone();
        }
        if let Some(at) = changes.iter().find_map(|c| c.at) {
            out.at = at;
        }
        if let Some(size) = changes.iter().find_map(|c| c.size) {
            out.set_size(size);
        }
        out
    }

    /// Gives the body the size `size` along x, y and z (a cylinder: its length along its
    /// axis, its diameter the larger of the two across; an outline: scaled).
    pub fn set_size(&mut self, size: [f32; 3]) {
        let now = self.size();
        match &mut self.shape {
            Shape::Box { size: s } | Shape::Pyramid { size: s } => *s = std::array::from_fn(|k| size[k].abs().copysign(if s[k] == 0.0 { 1.0 } else { s[k] })),
            Shape::Cylinder { r, len, axis } => {
                let a = (*axis).min(2);
                *len = size[a].abs();
                *r = (0..3).filter(|k| *k != a).map(|k| size[k].abs()).fold(0.0, f32::max) / 2.0;
            }
            Shape::Extrusion { outline, depth } => {
                for k in 0..2 {
                    if now[k] > 1e-6 {
                        let f = size[k].abs() / now[k];
                        outline.iter_mut().for_each(|q| q[k] *= f);
                    }
                }
                *depth = size[2].abs();
            }
        }
    }

    /// Makes the change of value `key` what `edited` (the body as it is edited while the
    /// value is) differs from the body in: colour, place and size; none left when it
    /// differs in nothing (review R39.9: a body taken over, changed while a value is
    /// edited, is changed by that value).
    pub fn set_change_by(&mut self, key: &str, edited: &Body) {
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-4);
        // A shape the size of the body cannot give it (another axis, an outline turned).
        let mut sized = self.clone();
        sized.set_size(edited.size());
        let ch = BodyChange {
            when: vec![key.to_string()],
            color: (edited.color != self.color).then_some(edited.color),
            at: (!near(edited.at, self.at)).then_some(edited.at),
            size: (!near(edited.size(), self.size())).then_some(edited.size()),
            shape: (!same_shape(&sized.shape, &edited.shape)).then(|| edited.shape.clone()),
        };
        let i = self.changes.iter().position(|c| c.when.len() == 1 && c.when[0] == key);
        match (i, ch.is_empty()) {
            (Some(i), true) => {
                self.changes.remove(i);
            }
            (Some(i), false) => self.changes[i] = ch,
            (None, false) => self.changes.insert(0, ch),
            (None, true) => {}
        }
    }
}

/// Whether two shapes are the same up to rounding.
fn same_shape(a: &Shape, b: &Shape) -> bool {
    let near = |x: f32, y: f32| (x - y).abs() < 1e-4;
    match (a, b) {
        (Shape::Cylinder { r: r0, len: l0, axis: a0 }, Shape::Cylinder { r: r1, len: l1, axis: a1 }) => a0 == a1 && near(*r0, *r1) && near(*l0, *l1),
        (Shape::Extrusion { outline: o0, depth: d0 }, Shape::Extrusion { outline: o1, depth: d1 }) => near(*d0, *d1) && o0.len() == o1.len() && o0.iter().zip(o1).all(|(p, q)| near(p[0], q[0]) && near(p[1], q[1])),
        _ => a == b,
    }
}

fn white() -> [u8; 3] {
    [234, 236, 238]
}

fn is_union(j: &Join) -> bool {
    *j == Join::Union
}

fn is_zero(v: &[f32; 3]) -> bool {
    *v == [0.0; 3]
}

/// The name under which the values hold whether the condition of group `key` holds.
pub fn group_value(key: &str) -> String {
    format!("group:{key}")
}

/// Whether body `b` is there for `values`: its condition holds and that of its group (a
/// group the values say nothing of holds).
pub fn present(b: &Body, values: &Values) -> bool {
    let base = holds(&b.when, values) && (b.group.is_empty() || values.get(&group_value(&b.group)).is_none_or(|v| *v != 0.0));
    if b.rules.is_empty() {
        return base;
    }
    crate::rules::flag(&b.rules, crate::rules::VISIBLE, values, base)
}

/// How exact the condition of a change of a value is (as a rule, F-R48.1): the terms it
/// has, `a|b` one.
fn change_exactness(when: &[String], _values: &Values) -> usize {
    when.iter().filter(|t| !t.trim().is_empty()).count()
}

/// O30: the number of pieces condition `when` shows a body from (a term `<count>>=n`, or
/// `<count>>n` for n + 1, of the number parameter `count`); 0 where it has none.
pub fn shown_from(when: &[String], count: &str) -> u32 {
    when.iter()
        .find_map(|t| {
            let t = t.replace(' ', "");
            let rest = t.strip_prefix(count)?;
            match rest.strip_prefix(">=") {
                Some(n) => n.parse().ok(),
                None => rest.strip_prefix('>').and_then(|n| n.parse::<u32>().ok()).map(|n| n + 1),
            }
        })
        .unwrap_or(0)
}

/// O30: condition `when` with the body shown from `n` pieces of number parameter `count` on (1
/// or less: always); the other terms stay.
pub fn set_shown_from(when: &mut Vec<String>, count: &str, n: u32) {
    when.retain(|t| shown_from(std::slice::from_ref(t), count) == 0);
    if n > 1 {
        when.push(format!("{count}>={n}"));
    }
}

/// Whether condition `when` holds for `values` (a term `ip44|ip55`: one of them).
pub fn holds(when: &[String], values: &Values) -> bool {
    when.iter().all(|t| t.split('|').any(|t| term(t, values)))
}

fn term(t: &str, values: &Values) -> bool {
    {
        let t = t.trim();
        if let Some(k) = t.strip_prefix('!') {
            return values.get(k.trim()).copied().unwrap_or(0.0) == 0.0;
        }
        for (op, cmp) in [(">=", f32::ge as fn(&f32, &f32) -> bool), ("<=", f32::le), (">", f32::gt), ("<", f32::lt), ("=", f32::eq)] {
            if let Some((k, n)) = t.split_once(op) {
                let v = values.get(k.trim()).copied().unwrap_or(0.0);
                return n.trim().parse::<f32>().is_ok_and(|n| cmp(&v, &n));
            }
        }
        values.get(t).copied().unwrap_or(0.0) != 0.0
    }
}

/// The value of a sum such as `count-1`, `count+spd` or `28*surface` (unknown names are
/// 0); empty: 0.
pub fn number(expr: &str, values: &Values) -> f32 {
    if let Some(n) = crate::expr::number(expr, values) {
        return n as f32;
    }
    if expr.trim().is_empty() {
        return 0.0;
    }
    let mut total = 0.0;
    let mut sign = 1.0;
    let mut term = String::new();
    let mut add = |term: &mut String, sign: f32| {
        let t = term.trim();
        if !t.is_empty() {
            total += sign * t.split('*').map(|f| f.trim()).map(|f| f.parse::<f32>().unwrap_or_else(|_| values.get(f).copied().unwrap_or(0.0))).product::<f32>();
        }
        term.clear();
    };
    for c in expr.chars() {
        match c {
            '+' | '-' => {
                add(&mut term, sign);
                sign = if c == '-' { -1.0 } else { 1.0 };
            }
            c => term.push(c),
        }
    }
    add(&mut term, sign);
    total
}

/// A body placed: its shape where it is, at its size.
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Box { min: [f32; 3], max: [f32; 3], color: [u8; 3] },
    /// A cylinder or an outline as drawn, with the convex solid it is cut as.
    Other(Mesh3d, Solid),
    /// What is left of a body cut by another one (a convex solid).
    Solid(Solid, [u8; 3]),
}

impl Piece {
    /// The convex solid of the piece and its colour.
    fn solid(&self) -> (Solid, [u8; 3]) {
        match self {
            Piece::Box { min, max, color } => (Solid::cuboid(*min, *max), *color),
            Piece::Other(m, s) => (s.clone(), m.colors.first().copied().unwrap_or(crate::graphics::UNPAINTED)),
            Piece::Solid(s, c) => (s.clone(), *c),
        }
    }

    fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        match self {
            Piece::Box { min, max, .. } => (*min, *max),
            Piece::Other(_, s) | Piece::Solid(s, _) => s.bounds(),
        }
    }
}

/// The pieces of `bodies` for `values`: repeated, moved, grown and joined.
/// A piece of a model with the shape and place it was made from (not for cut ones).
type Made = (Piece, Option<(Shape, [f32; 3])>);

fn pieces(bodies: &[Body], values: &Values) -> Vec<Made> {
    pieces_at(bodies, values, piece_of(bodies, values))
}

/// The size of one piece where a step is named `piece`, else nothing.
fn piece_of(bodies: &[Body], values: &Values) -> [f32; 3] {
    if bodies.iter().any(|b| b.steps.iter().any(|x| x.contains(PIECE))) { piece_size(bodies, values) } else { [0.0; 3] }
}

/// [`pieces`] with `piece` the size of one piece (the steps named `piece`).
fn pieces_at(bodies: &[Body], values: &Values, piece: [f32; 3]) -> Vec<Made> {
    pieces_of(bodies, values, piece).into_iter().map(|(m, _)| m).collect()
}

/// [`pieces_at`], each piece with the body it is of (what a click meets, review R56.2).
fn pieces_of(bodies: &[Body], values: &Values, piece: [f32; 3]) -> Vec<(Made, usize)> {
    // Each piece with the body it is of; a body that cuts takes from those before it (B7.3).
    let mut out: Vec<(Made, usize)> = Vec::new();
    let applied: Vec<Option<Body>> = bodies.iter().map(|b| present(b, values).then(|| b.applied(values))).collect();
    for (i, b) in applied.iter().enumerate() {
        let Some(b) = b else { continue };
        let raise = number(&b.raise, values);
        let color = b.color;
        let (mode, how_often) = b.repeat_spec();
        for copy in crate::repeat::instances(mode, how_often, values, b.step_in(values, piece)) {
            let at: [f32; 3] = std::array::from_fn(|i| b.at[i] + copy.offset[i] + if i == 2 { raise } else { 0.0 });
            let wider = copy.grow.map(f32::abs);
            let piece = match &b.shape {
                // A negative size reaches the other way from `at` (review R34.14).
                Shape::Box { size } => {
                    let far: [f32; 3] = std::array::from_fn(|i| at[i] + size[i] + wider[i].copysign(size[i]));
                    Piece::Box { min: std::array::from_fn(|i| at[i].min(far[i])), max: std::array::from_fn(|i| at[i].max(far[i])), color }
                }
                Shape::Cylinder { r, len, axis } => {
                    let axis = (*axis).min(2);
                    let (r, len) = (r.abs(), len.abs());
                    let mut m = Mesh3d::default();
                    m.add_cylinder(at, axis, r, len + wider[axis], SIDES, color);
                    Piece::Other(m, Solid::cylinder(at, axis, r, len + wider[axis]))
                }
                Shape::Extrusion { outline, depth } => Piece::Other(extrusion(outline, at, depth.abs() + wider[2], color), Solid::extrusion(outline, at, depth.abs() + wider[2])),
                Shape::Pyramid { size } => {
                    let s: [f32; 3] = std::array::from_fn(|i| size[i].abs() + wider[i]);
                    let solid = Solid::pyramid(at, s);
                    let mut m = Mesh3d::default();
                    solid.add_to(&mut m, color);
                    Piece::Other(m, solid)
                }
            };
            match b.join {
                Join::Union => out.push(((piece, Some((b.shape.clone(), at))), i)),
                Join::Difference => out = joined_where(out, &piece, b.join, |t| !applied[t].as_ref().is_some_and(|x| x.uncut)),
                Join::Intersection => out = joined_where(out, &piece, b.join, |_| true),
            }
        }
    }
    out
}

/// Whether the body `cutter` that cuts takes from body `b`: `b` is added, not "never cut",
/// and lies before it in the list (B7.3, both with the values applied).
pub fn cut_by(cutter: (usize, &Body), b: (usize, &Body)) -> bool {
    cutter.1.join == Join::Difference && b.1.join == Join::Union && !b.1.uncut && b.0 < cutter.0
}

/// Whether body `cutter` cut body `b` by the setting "Cuts" of files of before B7.3.
fn cut_before(cutter: &Body, b: &Body) -> bool {
    if b.uncut || b.join != Join::Union {
        return false;
    }
    match cutter.old_cuts.as_deref().map(str::trim) {
        Some("group") => !cutter.group.is_empty() && cutter.group == b.group,
        Some("chosen") => cutter.old_cut_list.iter().any(|n| !n.is_empty() && (*n == b.name || *n == b.id)),
        Some("condition") => same_condition(cutter, b),
        _ => true,
    }
}

/// Puts the bodies of a file of before B7.3 (review R53.13) in the order that cuts what the
/// setting "Cuts" cut: what a body with it cut comes before it, the other added bodies after
/// it; what else was before or after a body that cuts or keeps the common part stays there.
/// Bodies keep their order where nothing asks for another. The setting, its list and its
/// rules are taken away. Answers whether a setting was there, and whether the order cuts
/// exactly the same (no order can when two settings ask for opposite orders; then the first
/// body in the list that waits goes first).
pub fn order_old_cuts(list: &mut Vec<Body>) -> (bool, bool) {
    let old = |b: &Body| b.join == Join::Difference && (b.old_cuts.is_some() || !b.old_cut_list.is_empty() || b.rules.iter().any(|r| r.field == crate::rules::CUTS));
    if !list.iter().any(|b| b.old_cuts.is_some() || !b.old_cut_list.is_empty() || b.rules.iter().any(|r| r.field == crate::rules::CUTS)) {
        return (false, true);
    }
    let n = list.len();
    // `before[j]`: the bodies that have to come before body j.
    let mut before: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut edge = |a: usize, b: usize| before[b].push(a);
    for c in 0..n {
        for t in (0..n).filter(|t| *t != c && list[*t].join == Join::Union) {
            let cutter = &list[c];
            match cutter.join {
                Join::Union => {}
                Join::Difference if old(cutter) => {
                    if list[t].uncut {
                        continue;
                    }
                    if cut_before(cutter, &list[t]) { edge(t, c) } else { edge(c, t) }
                }
                Join::Difference if list[t].uncut => {}
                _ => {
                    if t < c { edge(t, c) } else { edge(c, t) }
                }
            }
        }
    }
    let mut placed = vec![false; n];
    let mut order = Vec::with_capacity(n);
    let mut exact = true;
    while order.len() < n {
        let ready = (0..n).find(|j| !placed[*j] && before[*j].iter().all(|a| placed[*a]));
        let j = ready.unwrap_or_else(|| {
            exact = false;
            (0..n).find(|j| !placed[*j]).unwrap_or(0)
        });
        placed[j] = true;
        order.push(j);
    }
    let mut taken: Vec<Option<Body>> = std::mem::take(list).into_iter().map(Some).collect();
    *list = order.into_iter().filter_map(|j| taken[j].take()).collect();
    for b in list.iter_mut() {
        b.old_cuts = None;
        b.old_cut_list.clear();
        b.rules.retain(|r| r.field != crate::rules::CUTS);
    }
    (true, exact)
}

/// Whether two bodies are there under the same condition: the same terms (the layer in
/// Advanced) and the same rules on Visible (Expert).
pub fn same_condition(a: &Body, b: &Body) -> bool {
    let of = |x: &Body| {
        let mut when: Vec<String> = x.when.iter().map(|w| w.trim().to_string()).collect();
        when.sort();
        let mut seen: Vec<(String, String)> = x.rules.iter().filter(|r| r.field == crate::rules::VISIBLE).map(|r| (r.when.trim().to_string(), r.value.trim().to_string())).collect();
        seen.sort();
        (when, x.group.clone(), seen)
    };
    of(a) == of(b)
}

/// `out` with `cutter` joined by `join` to the pieces of the bodies `to` takes.
fn joined_where(out: Vec<(Made, usize)>, cutter: &Piece, join: Join, to: impl Fn(usize) -> bool) -> Vec<(Made, usize)> {
    let mut next = Vec::new();
    for (m, i) in out {
        if to(i) {
            next.extend(joined(vec![m], cutter, join).into_iter().map(|x| (x, i)));
        } else {
            next.push((m, i));
        }
    }
    next
}

/// The sides of a cylinder, drawn and cut.
const SIDES: usize = 24;

/// `out` with the piece `cutter` cut out of it (`Join::Difference`) or with only what
/// lies inside it kept (`Join::Intersection`). Boxes by boxes stay boxes; any other pair
/// is cut as convex solids (a cylinder as its prism of [`SIDES`] sides), exactly.
fn joined(out: Vec<Made>, cutter: &Piece, join: Join) -> Vec<Made> {
    let (cmin, cmax) = cutter.bounds();
    let mut next = Vec::new();
    for (p, src) in out {
        let (min, max) = p.bounds();
        if (0..3).any(|i| cmax[i] <= min[i] + EPS || cmin[i] >= max[i] - EPS) {
            // Apart: a cut leaves it whole, the common part is nothing.
            if join == Join::Difference {
                next.push((p, src));
            }
            continue;
        }
        match (&p, cutter) {
            (Piece::Box { min, max, color }, Piece::Box { .. }) if join == Join::Difference => {
                next.extend(box_minus(*min, *max, cmin, cmax).into_iter().map(|(min, max)| (Piece::Box { min, max, color: *color }, src.clone())));
            }
            (Piece::Box { min, max, color }, Piece::Box { .. }) => {
                let (lo, hi): ([f32; 3], [f32; 3]) = (std::array::from_fn(|i| min[i].max(cmin[i])), std::array::from_fn(|i| max[i].min(cmax[i])));
                if (0..3).all(|i| lo[i] < hi[i]) {
                    next.push((Piece::Box { min: lo, max: hi, color: *color }, src));
                }
            }
            _ => {
                let ((s, color), (c, _)) = (p.solid(), cutter.solid());
                let left = if join == Join::Difference { s.minus(&c) } else { s.common(&c).into_iter().collect() };
                next.extend(left.into_iter().map(|s| (Piece::Solid(s, color), None)));
            }
        }
    }
    next
}

/// What counts as on a plane (mm).
const EPS: f32 = 1e-3;

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: [f32; 3]) -> [f32; 3] {
    let l = dot(a, a).sqrt().max(f32::MIN_POSITIVE);
    [a[0] / l, a[1] / l, a[2] / l]
}

/// A convex solid: its faces, each a convex polygon counter clockwise seen from outside.
/// Cutting one convex solid by another leaves convex solids, so the joins of the bodies
/// stay exact for boxes, cylinders (as prisms) and convex outlines.
#[derive(Clone, Debug, PartialEq)]
struct Solid(Vec<Vec<[f32; 3]>>);

impl Solid {
    fn cuboid(min: [f32; 3], max: [f32; 3]) -> Solid {
        let ring = vec![[min[0], min[1], min[2]], [max[0], min[1], min[2]], [max[0], max[1], min[2]], [min[0], max[1], min[2]]];
        Solid::prism(ring, [0.0, 0.0, max[2] - min[2]])
    }

    fn cylinder(at: [f32; 3], axis: usize, r: f32, len: f32) -> Solid {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let ring = (0..SIDES)
            .map(|k| {
                let t = k as f32 / SIDES as f32 * std::f32::consts::TAU;
                let mut q = at;
                q[u] += r * t.cos();
                q[v] += r * t.sin();
                q
            })
            .collect();
        let mut along = [0.0; 3];
        along[axis] = len;
        Solid::prism(ring, along)
    }

    /// The pyramid of [`Shape::Pyramid`] from `at` over `size`.
    fn pyramid(at: [f32; 3], size: [f32; 3]) -> Solid {
        if size.iter().any(|v| *v < EPS) {
            return Solid(Vec::new());
        }
        let [x0, y0, z0] = at;
        let (x1, y1) = (x0 + size[0], y0 + size[1]);
        let tip = [x0 + size[0] / 2.0, y0 + size[1] / 2.0, z0 + size[2]];
        let base = [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0]];
        // Counter clockwise seen from outside: the base seen from behind the wall.
        let mut faces: Vec<Vec<[f32; 3]>> = vec![base.iter().rev().copied().collect()];
        for k in 0..4 {
            faces.push(vec![base[k], base[(k + 1) % 4], tip]);
        }
        Solid(faces)
    }

    fn extrusion(outline: &[[f32; 2]], at: [f32; 3], depth: f32) -> Solid {
        let mut ring: Vec<[f32; 3]> = outline.iter().map(|p| [at[0] + p[0], at[1] + p[1], at[2]]).collect();
        let area: f32 = (0..ring.len()).map(|k| { let (a, b) = (ring[k], ring[(k + 1) % ring.len()]); a[0] * b[1] - b[0] * a[1] }).sum();
        if area < 0.0 {
            ring.reverse();
        }
        Solid::prism(ring, [0.0, 0.0, depth])
    }

    /// The prism of `ring` (counter clockwise seen from where `along` points) moved by `along`.
    fn prism(mut ring: Vec<[f32; 3]>, along: [f32; 3]) -> Solid {
        if dot(along, along) < EPS * EPS || ring.len() < 3 {
            return Solid(Vec::new());
        }
        let normal = (0..ring.len()).fold([0.0; 3], |n, k| { let c = cross(ring[k], ring[(k + 1) % ring.len()]); [n[0] + c[0], n[1] + c[1], n[2] + c[2]] });
        if dot(normal, along) < 0.0 {
            ring.reverse();
        }
        let top: Vec<[f32; 3]> = ring.iter().map(|q| [q[0] + along[0], q[1] + along[1], q[2] + along[2]]).collect();
        let n = ring.len();
        let mut faces: Vec<Vec<[f32; 3]>> = (0..n).map(|k| vec![ring[k], ring[(k + 1) % n], top[(k + 1) % n], top[k]]).collect();
        faces.push(ring.iter().rev().copied().collect());
        faces.push(top);
        Solid(faces)
    }

    /// The plane of each face: its outward normal and distance (inside: n·x <= d).
    fn planes(&self) -> Vec<([f32; 3], f32)> {
        self.0
            .iter()
            .map(|f| {
                let n = unit((0..f.len()).fold([0.0; 3], |n, k| { let c = cross(f[k], f[(k + 1) % f.len()]); [n[0] + c[0], n[1] + c[1], n[2] + c[2]] }));
                (n, dot(n, f[0]))
            })
            .collect()
    }

    fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        self.0.iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), q| (std::array::from_fn(|i| lo[i].min(q[i])), std::array::from_fn(|i| hi[i].max(q[i]))))
    }

    fn volume(&self) -> f32 {
        self.0.iter().map(|f| (1..f.len().saturating_sub(1)).map(|k| dot(f[0], cross(f[k], f[k + 1]))).sum::<f32>()).sum::<f32>() / 6.0
    }

    /// The part on the inner side of the plane `n`·x <= `d`; `None` when nothing is left.
    fn clip(&self, n: [f32; 3], d: f32) -> Option<Solid> {
        let mut faces = Vec::new();
        let mut cut: Vec<[f32; 3]> = Vec::new();
        for f in &self.0 {
            let mut kept = Vec::new();
            for k in 0..f.len() {
                let (a, b) = (f[k], f[(k + 1) % f.len()]);
                let (da, db) = (dot(n, a) - d, dot(n, b) - d);
                if da <= EPS {
                    kept.push(a);
                }
                if da.abs() <= EPS {
                    cut.push(a);
                }
                if (da < -EPS && db > EPS) || (da > EPS && db < -EPS) {
                    let t = da / (da - db);
                    let q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
                    kept.push(q);
                    cut.push(q);
                }
            }
            if kept.len() >= 3 {
                faces.push(kept);
            }
        }
        // The new face on the plane: the points of the cut around their middle.
        let mut cap: Vec<[f32; 3]> = Vec::new();
        for q in cut {
            if !cap.iter().any(|c| dot(sub(*c, q), sub(*c, q)) < EPS * EPS * 100.0) {
                cap.push(q);
            }
        }
        if cap.len() >= 3 && !faces.iter().any(|f| f.iter().all(|q| (dot(n, *q) - d).abs() <= EPS)) {
            let mid = cap.iter().fold([0.0; 3], |m, q| [m[0] + q[0], m[1] + q[1], m[2] + q[2]]).map(|x| x / cap.len() as f32);
            let e1 = unit(sub(cap[0], mid));
            let e2 = cross(n, e1);
            cap.sort_by(|a, b| {
                let angle = |q: &[f32; 3]| dot(e2, sub(*q, mid)).atan2(dot(e1, sub(*q, mid)));
                angle(a).total_cmp(&angle(b))
            });
            faces.push(cap);
        }
        let s = Solid(faces);
        (s.0.len() >= 4 && s.volume() > EPS).then_some(s)
    }

    /// The common part of `self` and `other`.
    fn common(&self, other: &Solid) -> Option<Solid> {
        other.planes().into_iter().try_fold(self.clone(), |s, (n, d)| s.clip(n, d))
    }

    /// What is left of `self` when `other` is cut out of it: convex solids, one outside
    /// each face of `other` and inside the faces before it.
    fn minus(&self, other: &Solid) -> Vec<Solid> {
        let mut out = Vec::new();
        let mut rest = Some(self.clone());
        for (n, d) in other.planes() {
            let Some(r) = rest else { break };
            out.extend(r.clip([-n[0], -n[1], -n[2]], -d));
            rest = r.clip(n, d);
        }
        out
    }

    fn add_to(&self, m: &mut Mesh3d, color: [u8; 3]) {
        let from = m.triangles.len();
        for f in &self.0 {
            let base = m.vertices.len() as u32;
            m.vertices.extend(f.iter().copied());
            m.triangles.extend((1..f.len() as u32 - 1).map(|k| [base, base + k, base + k + 1]));
        }
        m.paint(from, color);
    }
}

/// What is left of the box `min`..`max` when the box `cmin`..`cmax` is cut out of it: up
/// to six boxes.
fn box_minus(min: [f32; 3], max: [f32; 3], cmin: [f32; 3], cmax: [f32; 3]) -> Vec<([f32; 3], [f32; 3])> {
    if (0..3).any(|i| cmax[i] <= min[i] || cmin[i] >= max[i]) {
        return vec![(min, max)];
    }
    let mut out = Vec::new();
    let (mut lo, mut hi) = (min, max);
    for i in 0..3 {
        if cmin[i] > lo[i] {
            let mut h = hi;
            h[i] = cmin[i];
            out.push((lo, h));
            lo[i] = cmin[i];
        }
        if cmax[i] < hi[i] {
            let mut l = lo;
            l[i] = cmax[i];
            out.push((l, hi));
            hi[i] = cmax[i];
        }
    }
    out
}

/// The prism of a convex outline from `at` over `depth` along z.
fn extrusion(outline: &[[f32; 2]], at: [f32; 3], depth: f32, color: [u8; 3]) -> Mesh3d {
    let mut m = Mesh3d::default();
    let n = outline.len() as u32;
    if n < 3 {
        return m;
    }
    for z in [at[2], at[2] + depth] {
        m.vertices.extend(outline.iter().map(|p| [at[0] + p[0], at[1] + p[1], z]));
    }
    for k in 0..n {
        let k1 = (k + 1) % n;
        m.triangles.push([k, k1, n + k1]);
        m.triangles.push([k, n + k1, n + k]);
    }
    for k in 1..n - 1 {
        m.triangles.push([0, k + 1, k]);
        m.triangles.push([n, n + k, n + k + 1]);
    }
    m.paint(0, color);
    m
}

/// The 3D model of `bodies` for `values`.
pub fn mesh(bodies: &[Body], values: &Values) -> Mesh3d {
    let mut m = Mesh3d::default();
    for (p, _) in pieces(bodies, values) {
        add_piece(&mut m, p);
    }
    m
}

/// `m` with piece `p` added.
fn add_piece(m: &mut Mesh3d, p: Piece) {
    match p {
        Piece::Box { min, max, color } => m.add_painted_box(min, max, color),
        Piece::Other(o, _) => {
            let base = m.vertices.len() as u32;
            let from = m.triangles.len();
            m.vertices.extend(o.vertices);
            m.triangles.extend(o.triangles.iter().map(|t| t.map(|i| i + base)));
            m.paint(from, o.colors.first().copied().unwrap_or(crate::graphics::UNPAINTED));
        }
        Piece::Solid(s, color) => s.add_to(m, color),
    }
}

/// How far along `dir` from `from` the ray first meets a triangle of `mesh` (in steps of
/// `dir`); `None` when it meets none.
pub fn ray_hit(mesh: &Mesh3d, from: [f32; 3], dir: [f32; 3]) -> Option<f32> {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let mut best: Option<f32> = None;
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
        // Möller–Trumbore.
        let (e1, e2) = (sub(b, a), sub(c, a));
        let p = cross(dir, e2);
        let det = dot(e1, p);
        if det.abs() < 1e-9 {
            continue;
        }
        let s = sub(from, a);
        let u = dot(s, p) / det;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let q = cross(s, e1);
        let v = dot(dir, q) / det;
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        let d = dot(e2, q) / det;
        if d > 0.0 && best.is_none_or(|x| d < x) {
            best = Some(d);
        }
    }
    best
}

/// The body of `bodies` for `values` a ray from `from` along `dir` meets first (review
/// R33.8: a click in the 3D view picks it), with the point it meets: [`pick_with`] with
/// no body chosen.
pub fn pick(bodies: &[Body], values: &Values, from: [f32; 3], dir: [f32; 3]) -> Option<(usize, [f32; 3])> {
    pick_with(bodies, values, from, dir, None)
}

/// [`pick`] on the bodies as they are drawn (review R56.2): the face a ray meets first among
/// the pieces of the picture, of the body that piece is of – through what a body cuts away the
/// body behind it (review R51.24), the face a cut leaves of the body it is cut from. A body
/// that cuts away is met only while it is chosen (`chosen`, review R51.22: then it is dragged
/// like the others).
pub fn pick_with(bodies: &[Body], values: &Values, from: [f32; 3], dir: [f32; 3], chosen: Option<usize>) -> Option<(usize, [f32; 3])> {
    let at = |d: f32| [from[0] + dir[0] * d, from[1] + dir[1] * d, from[2] + dir[2] * d];
    if let Some(c) = chosen.filter(|c| bodies.get(*c).is_some_and(|b| b.join == Join::Difference)) {
        if let Some(d) = ray_hit(&mesh(std::slice::from_ref(&Body { join: Join::Union, ..bodies[c].clone() }), values), from, dir) {
            return Some((c, at(d)));
        }
    }
    pieces_of(bodies, values, piece_of(bodies, values))
        .into_iter()
        .filter_map(|((p, _), i)| {
            let mut m = Mesh3d::default();
            add_piece(&mut m, p);
            ray_hit(&m, from, dir).map(|d| (i, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, d)| (i, at(d)))
}

/// `bodies` with body `i` drawn in colour `color` (the one chosen in the editor, R33.8).
/// The box body `b` fills (its numbers as written, once, without the values of a device).
pub fn bounds_of(b: &Body) -> ([f32; 3], [f32; 3]) {
    let one = Body { repeat: String::new(), grow: String::new(), shift: String::new(), when: Vec::new(), rules: Vec::new(), join: Join::Union, ..b.clone() };
    mesh(&[one], &Values::new()).bounds()
}

/// Where a new body `new` lies on the face of `under` that faces a viewer looking along
/// `looking` (review R54.3, B8.6): on the face whose outer side points most against the view,
/// in its middle; the place of `new` (`Body::at`) that does it.
pub fn on_facing_face(new: &Body, under: &Body, looking: [f32; 3]) -> [f32; 3] {
    on_facing_side(new, bounds_of(under), looking)
}

/// The bounds of `bodies` as drawn for `values` (repeated, moved, grown; what a condition
/// hides left out); `None` when nothing is drawn.
pub fn drawn_bounds(bodies: &[Body], values: &Values) -> Option<([f32; 3], [f32; 3])> {
    pieces(bodies, values).into_iter().map(|(p, _)| p.bounds()).reduce(|(a, b), (c, d)| (std::array::from_fn(|i| a[i].min(c[i])), std::array::from_fn(|i| b[i].max(d[i]))))
}

/// Where a new body `new` lies on the side of the box `(lo, hi)` that faces a viewer looking
/// along `looking`, in its middle (review R55.12: the face of the body chosen, else of the
/// whole model as drawn).
pub fn on_facing_side(new: &Body, (lo, hi): ([f32; 3], [f32; 3]), looking: [f32; 3]) -> [f32; 3] {
    let (nlo, nhi) = bounds_of(&Body { at: [0.0; 3], ..new.clone() });
    let k = (0..3).max_by(|a, b| looking[*a].abs().total_cmp(&looking[*b].abs())).unwrap_or(1);
    std::array::from_fn(|i| {
        if i == k {
            // Looking towards + the face seen is the low one, the new body before it.
            if looking[k] > 0.0 { lo[k] - nhi[k] } else { hi[k] - nlo[k] }
        } else {
            (lo[i] + hi[i]) / 2.0 - (nlo[i] + nhi[i]) / 2.0
        }
    })
}

pub fn highlighted(bodies: &[Body], i: usize, color: [u8; 3]) -> Vec<Body> {
    let mut out = bodies.to_vec();
    if let Some(b) = out.get_mut(i) {
        b.color = color;
        b.changes.iter_mut().for_each(|c| c.color = None);
    }
    out
}

/// The front view of `bodies` for `values` (seen from out of the wall, y down from the top
/// of a part `height` high): each box as a rectangle, each cylinder out of the wall as a
/// circle, each outline as a polygon, of a cut body the faces it shows to the front,
/// those standing furthest out drawn last; what lies behind the wall left out.
pub fn front(bodies: &[Body], values: &Values, width: f32, height: f32) -> Model2d {
    let mut prims = Vec::new();
    // The front faces of cut bodies; where two pieces of a cut meet is a seam, not an outline.
    let mut faces: Vec<Face> = Vec::new();
    // What lies behind the face of the wall (a flush box) is not seen from the front.
    for (p, src) in pieces(bodies, values).into_iter().filter(|(p, _)| p.bounds().1[2] > 1e-3) {
        match (p, src) {
            (Piece::Box { min, max, .. }, _) => prims.push(Prim2d::Rect { min: [min[0], height - max[1]], max: [max[0], height - min[1]], fill: false }),
            (Piece::Other(..), Some((Shape::Cylinder { r, axis: 2, .. }, at))) => prims.push(Prim2d::Circle { c: [at[0], height - at[1]], r, fill: false }),
            (Piece::Other(..), Some((Shape::Pyramid { size }, at))) => {
                let (x1, y1) = (at[0] + size[0].abs(), at[1] + size[1].abs());
                let tip = [at[0] + size[0].abs() / 2.0, height - (at[1] + size[1].abs() / 2.0)];
                prims.push(Prim2d::Rect { min: [at[0], height - y1], max: [x1, height - at[1]], fill: false });
                for c in [[at[0], height - at[1]], [x1, height - at[1]], [x1, height - y1], [at[0], height - y1]] {
                    prims.push(Prim2d::Polyline { pts: vec![c, tip], closed: false, fill: false });
                }
            }
            (Piece::Other(..), Some((Shape::Extrusion { outline, .. }, at))) => {
                prims.push(Prim2d::Polyline { pts: outline.iter().map(|p| [at[0] + p[0], height - (at[1] + p[1])]).collect(), closed: true, fill: false });
            }
            (Piece::Solid(s, _), _) => {
                faces.extend(s.0.iter().zip(s.planes()).filter(|(_, (n, _))| n[2] > 0.5).map(|(f, (n, d))| (f.clone(), n, d)));
            }
            _ => {}
        }
    }
    prims.extend(outline(&faces).into_iter().map(|(a, b)| Prim2d::Polyline { pts: vec![[a[0], height - a[1]], [b[0], height - b[1]]], closed: false, fill: false }));
    Model2d { width, height, prims }
}

/// A convex polygon with the normal and distance of its plane.
type Face = (Vec<[f32; 3]>, [f32; 3], f32);

/// The edges of `faces` (convex polygons with their plane) that are not seams: each edge
/// is split where a corner of another face lies on it, and a part is a seam when just
/// outside it lies another face of the same plane.
fn outline(faces: &[Face]) -> Vec<([f32; 3], [f32; 3])> {
    let inside = |f: &[[f32; 3]], n: [f32; 3], q: [f32; 3]| (0..f.len()).all(|k| dot(cross(sub(f[(k + 1) % f.len()], f[k]), sub(q, f[k])), n) >= -EPS);
    let mut out = Vec::new();
    for (i, (f, n, d)) in faces.iter().enumerate() {
        for k in 0..f.len() {
            let (a, b) = (f[k], f[(k + 1) % f.len()]);
            let e = sub(b, a);
            let len2 = dot(e, e);
            if len2 < EPS * EPS {
                continue;
            }
            let mut cuts = vec![0.0, 1.0];
            for (j, (g, ..)) in faces.iter().enumerate() {
                for &q in g.iter().filter(|_| j != i) {
                    let t = dot(sub(q, a), e) / len2;
                    let off = sub(sub(q, a), e.map(|x| x * t));
                    if t > 1e-4 && t < 1.0 - 1e-4 && dot(off, off) < EPS * EPS {
                        cuts.push(t);
                    }
                }
            }
            cuts.sort_by(f32::total_cmp);
            let away = unit(cross(e, *n)).map(|x| x * 10.0 * EPS);
            for w in cuts.windows(2).filter(|w| w[1] - w[0] > 1e-4) {
                let at = |t: f32| [a[0] + e[0] * t, a[1] + e[1] * t, a[2] + e[2] * t];
                let mid = at((w[0] + w[1]) / 2.0);
                let q = [mid[0] + away[0], mid[1] + away[1], mid[2] + away[2]];
                let seam = faces.iter().enumerate().any(|(j, (g, m, dg))| j != i && dot(*m, *n) > 1.0 - EPS && (dg - d).abs() < 10.0 * EPS && inside(g, *m, q));
                if !seam {
                    out.push((at(w[0]), at(w[1])));
                }
            }
        }
    }
    out
}

/// The front view and the 3D model of `bodies` for `values` as the models of a part of
/// `size` (width, height, depth, mm): the model as built, its front scaled to the width
/// and height of the part.
pub fn part_model(bodies: &[Body], values: &Values, [w, h, _]: [f32; 3]) -> (Model2d, Mesh3d) {
    let m = mesh(bodies, values);
    let (bw, bh) = m.vertices.iter().fold((0.0f32, 0.0f32), |(x, y), v| (x.max(v[0]), y.max(v[1])));
    let (sx, sy) = (w / bw.max(1.0), h / bh.max(1.0));
    let scale = |q: [f32; 2]| [q[0] * sx, q[1] * sy];
    let prims = front(bodies, values, bw, bh)
        .prims
        .into_iter()
        .map(|q| match q {
            Prim2d::Rect { min, max, fill } => Prim2d::Rect { min: scale(min), max: scale(max), fill },
            Prim2d::Circle { c, r, fill } => Prim2d::Circle { c: scale(c), r: r * sx.min(sy), fill },
            Prim2d::Polyline { pts, closed, fill } => Prim2d::Polyline { pts: pts.into_iter().map(scale).collect(), closed, fill },
            other => other,
        })
        .collect();
    (Model2d { width: w, height: h, prims }, m)
}

/// The points a click in the 3D view snaps to (review R34.1): the corners, the middles of
/// the edges and of the faces of the box round each piece of `bodies` for `values`, each
/// once; with the body each comes from.
pub fn snap_points(bodies: &[Body], values: &Values) -> Vec<([f32; 3], usize)> {
    let mut out: Vec<([f32; 3], usize)> = Vec::new();
    for (i, b) in bodies.iter().enumerate().filter(|(_, b)| b.join != Join::Difference) {
        let alone = Body { join: Join::Union, ..b.clone() };
        for (p, _) in pieces(std::slice::from_ref(&alone), values) {
            let (lo, hi) = p.bounds();
            let mid: [f32; 3] = std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0);
            // Each axis at its low end, middle or high end: corners, edge and face middles.
            for code in 0..27usize {
                let pick = [code % 3, code / 3 % 3, code / 9];
                if pick == [1, 1, 1] {
                    continue;
                }
                let q: [f32; 3] = std::array::from_fn(|k| [lo[k], mid[k], hi[k]][pick[k]]);
                if !out.iter().any(|(x, _)| (0..3).all(|k| (x[k] - q[k]).abs() < EPS)) {
                    out.push((q, i));
                }
            }
        }
    }
    out
}

/// What is wrong with a condition or a number of a body (review R34.10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// A name that is no value of the family (nor `count`).
    Unknown(String),
    /// A term that cannot be read (`count>`, `>2`, `a||b`).
    Unreadable(String),
}

/// What is wrong with condition `when`, its names checked against `known` (`count` is
/// always known); empty when it can be read.
pub fn check_condition(when: &[String], known: &[&str]) -> Vec<Problem> {
    let mut out = Vec::new();
    for t in when {
        for part in t.split('|') {
            let part = part.trim();
            let bare = part.strip_prefix('!').unwrap_or(part).trim();
            let (name, rest) = match ["<=", ">=", "<", ">", "="].iter().find_map(|op| bare.split_once(op)) {
                Some((k, n)) => (k.trim(), Some(n.trim())),
                None => (bare, None),
            };
            if name.is_empty() || rest.is_some_and(|n| n.parse::<f32>().is_err()) || (part.starts_with('!') && rest.is_some()) {
                out.push(Problem::Unreadable(t.clone()));
            } else if !known_name(name, known) {
                out.push(Problem::Unknown(name.to_string()));
            }
        }
    }
    out
}

/// What is wrong with number `expr` (`count-1`, `28*surface`), its names checked against
/// `known` (`count`, `width`, `height` and `depth` are always known).
pub fn check_number(expr: &str, known: &[&str]) -> Vec<Problem> {
    let mut out = Vec::new();
    if expr.trim().is_empty() {
        return out;
    }
    for term in expr.split(['+', '-']) {
        let term = term.trim();
        if term.is_empty() {
            // A leading sign (`-count`) leaves an empty term before it; one in the middle
            // (`count+-1`, `count-`) is not read.
            if !expr.trim_start().starts_with(['+', '-']) || expr.trim().ends_with(['+', '-']) {
                out.push(Problem::Unreadable(expr.to_string()));
            }
            continue;
        }
        for f in term.split('*').map(str::trim) {
            if f.is_empty() {
                out.push(Problem::Unreadable(expr.to_string()));
            } else if f.parse::<f32>().is_err() && !known_name(f, known) && !["width", "height", "depth", PIECE].contains(&f) {
                out.push(Problem::Unknown(f.to_string()));
            }
        }
    }
    out.dedup();
    out
}

fn known_name(name: &str, known: &[&str]) -> bool {
    name == "count" || known.contains(&name)
}

/// The bodies of a file (a JSON list).
pub fn from_json(text: &str) -> Result<Vec<Body>, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

/// The bodies of the socket outlets type F and E (device families `socket.schuko`,
/// `socket.type_e`): frame growing with the outlets, an insert per outlet with its well,
/// contacts, earthing clips or earth pin, USB charger, hinged lid of IP44 / IP55, the
/// surge protection module after the outlets, the housing of a surface-mounted one.
pub fn socket_outlet() -> &'static [Body] {
    static BODIES: std::sync::OnceLock<Vec<Body>> = std::sync::OnceLock::new();
    BODIES.get_or_init(|| from_json(include_str!("bodies/socket_outlet.json")).expect("socket_outlet.json"))
}

/// The bodies of the CEE socket outlet, three-phase (device family `socket.cee`, open
/// point of review R34): a surface-mounted housing with a red socket collar under its
/// hinged lid, one piece whatever its variant.
pub fn cee_outlet() -> &'static [Body] {
    static BODIES: std::sync::OnceLock<Vec<Body>> = std::sync::OnceLock::new();
    BODIES.get_or_init(|| from_json(include_str!("bodies/cee_outlet.json")).expect("cee_outlet.json"))
}

#[cfg(test)]
mod tests;
