//! The one way a property of an element of a family is read and written (building block B3
//! of the unification of the family editor): a base value and rules "when condition → value"
//! (B3.1); the rule that holds and is the most exact wins (B3.2); an edit goes to the context
//! being edited (B3.4: always, one value of a parameter, a condition); where a value comes
//! from is told the same way for every property (B3.9). A layer of Advanced is a view on the
//! rules whose condition is one value of a parameter (B3.5), not a store of its own.
//!
//! The values of a device name every parameter (`complete`): a name the values do not know
//! would be read as its text in a condition, and a text holds.

use super::params::{self, Kind};
use super::rules::{self as fr, Target};
use crate::model::families::FamilyChoice;
use crate::model::Project;
use openecraft_parts::bodies::{Join, Shape, Values};
use openecraft_parts::rules::{self as r, Rule};

/// Where an edit goes (B3.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Context {
    /// The base value: for every value of the parameters.
    Always,
    /// A layer: one value of a parameter (`value` is the key of a value of a choice, or yes
    /// / no of a yes / no parameter).
    Layer { param: String, value: String },
    /// A rule with this condition.
    When(String),
}

impl Context {
    /// The condition an edit in this context writes (empty for [`Context::Always`]).
    pub fn condition(&self, prj: &Project, key: &str) -> String {
        match self {
            Context::Always => String::new(),
            Context::When(w) => w.trim().to_string(),
            Context::Layer { param, value } => {
                let list = params::of_family(prj, key);
                let term = match list.get(param).map(|p| &p.kind) {
                    Some(Kind::YesNo) if value == params::NO => format!("!{param}"),
                    Some(Kind::YesNo) => param.clone(),
                    _ => value.clone(),
                };
                let w = fr::layer_condition(prj, key, &[term]);
                // A value the old names do not know (a number of pieces): compared by its
                // parameter's name.
                if w == *value && openecraft_parts::expr::parse(&w).is_ok_and(|e| matches!(e, openecraft_parts::expr::Expr::Num(_))) {
                    let name = list.get(param).map_or(param.clone(), |p| fr::written_name(&p.name));
                    format!("{name} == {value}")
                } else {
                    w
                }
            }
        }
    }
}

/// Where the value of a property comes from (B3.9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// From the base family of this key: the element is not changed here.
    Inherited(String),
    /// The family's own base value.
    Own,
    /// Rule `i` (counted among the rules of the element on this property) holds and wins.
    Rule(usize),
}

/// Puts into `values` every name the conditions of family `key` may read that the values do
/// not set yet, as 0 (no, not chosen): a name a condition does not find is its text, and a
/// text holds.
pub fn complete(prj: &Project, key: &str, values: &mut Values) {
    let list = params::of_family(prj, key);
    // Not the key of a choice: a condition reads a choice by its name as the text of the
    // value chosen, and a number under the same name would hide it.
    for p in list.list.iter().filter(|p| p.role == params::Role::Settable) {
        if p.kind == Kind::YesNo {
            values.entry(p.key.clone()).or_insert(0.0);
        }
        if matches!(p.kind, Kind::Choice { .. }) {
            for v in p.values.iter().filter(|v| !v.key.is_empty()) {
                values.entry(v.key.clone()).or_insert(0.0);
            }
        }
    }
    for (k, name) in fr::names(prj, key) {
        values.entry(k).or_insert(0.0);
        // A yes / no parameter by its name; a value of a choice is told by its text.
        if !name.contains('=') {
            values.entry(name).or_insert(0.0);
        }
    }
}

/// The values the rules of a device of the family of `choice` see, naming every parameter.
pub fn of_device(prj: &Project, choice: &FamilyChoice) -> Values {
    super::body_values(prj, choice)
}

/// The rules on target `t` of family `key`: its rules and, read as rules, what an older form
/// keeps as the condition of an element or as a change by a value (B3.1: one form).
pub fn rules_of(prj: &Project, key: &str, t: &Target) -> Vec<Rule> {
    let mut list = fr::of(prj, key, t);
    list.extend(fr::from_layers(prj, key).into_iter().filter(|(x, _)| x == t).map(|(_, r)| r));
    list
}

fn three(v: [f32; 3]) -> String {
    format!("{}; {}; {}", v[0], v[1], v[2])
}

fn yes(b: bool) -> String {
    if b { "ja".into() } else { "nein".into() }
}

fn read_three(v: &str) -> Option<[f32; 3]> {
    let n: Vec<f32> = v.split(';').map(|x| x.trim().replace(',', ".").parse::<f32>()).collect::<Result<_, _>>().ok()?;
    match n.as_slice() {
        [x, y, z] => Some([*x, *y, *z]),
        [x, y] => Some([*x, *y, 0.0]),
        _ => None,
    }
}

/// Keys of the description of a body (`schema`) that carry no rules.
pub const NAME: &str = "name";
pub const SHAPE: &str = "shape";
pub const RADIUS: &str = "radius";
pub const LENGTH: &str = "length";
pub const DEPTH: &str = "depth";
pub const OUTLINE: &str = "outline";
/// The connections of the family the line stub of the plan stands for.
pub const CONNECTIONS: &str = "connections";
/// The group an element belongs to (its key; empty: none).
pub const GROUP: &str = "group";

/// The base value of property `field` of target `t` of family `key`, as a rule writes it;
/// `None` where the element has none (a property only rules set). A rule without condition
/// is the base value where there is one (laid over the element's own value part by part: a
/// part it leaves empty is the element's), else the element's own value (B3.1: one form, the
/// same in every window, for Expert, the other levels and the command line).
pub fn base(prj: &Project, key: &str, t: &Target, field: &str) -> Option<String> {
    let own = own_base(prj, key, t, field);
    match free_rule(prj, key, t, field) {
        Some(v) => Some(match &own {
            Some(o) => overlay(o, &v),
            None => v,
        }),
        None => own,
    }
}

/// The value of the rule without condition on property `field` of target `t`, if there is one.
fn free_rule(prj: &Project, key: &str, t: &Target, field: &str) -> Option<String> {
    if !fr::fields(t).contains(&field) {
        return None;
    }
    fr::of(prj, key, t).into_iter().find(|x| x.field == field && x.when.trim().is_empty()).map(|x| x.value)
}

/// `value` laid over `own` part by part (`5; ; 3` over `1; 2; 4` is `5; 2; 3`); a value of one
/// part replaces it.
pub fn overlay(own: &str, value: &str) -> String {
    if !value.contains(';') {
        return value.to_string();
    }
    let (o, v) = (Rule::new("", "", own), Rule::new("", "", value));
    let n = own.split(';').count().max(value.split(';').count());
    (0..n).map(|k| v.part(k).or(o.part(k)).unwrap_or("0").to_string()).collect::<Vec<_>>().join("; ")
}

/// Whether two values of a property are the same (yes / no by their truth).
fn same_value(a: &str, b: &str) -> bool {
    match (openecraft_parts::expr::truth(a), openecraft_parts::expr::truth(b)) {
        (Some(x), Some(y)) => x == y,
        _ => a.trim() == b.trim(),
    }
}

/// The bodies of group `g` of family `key`, by their places.
fn members(prj: &Project, key: &str, g: &str) -> Vec<usize> {
    super::bodies_of(prj, key).iter().enumerate().filter(|(_, b)| !g.is_empty() && b.group == g).map(|(i, _)| i).collect()
}

/// The element's own value of property `field` (see [`base`]).
fn own_base(prj: &Project, key: &str, t: &Target, field: &str) -> Option<String> {
    match t {
        Target::Body(i) => {
            let b = super::bodies_of(prj, key).get(*i)?.clone();
            Some(match field {
                r::VISIBLE => yes(b.when.is_empty()),
                r::COLOR => r::color_text(b.color),
                r::AT => three(b.at),
                r::SIZE => three(b.size()),
                r::RAISE => b.raise.clone(),
                r::UNCUT => yes(b.uncut),
                // Kept for older data only (B7.3), read and written as every other value.
                r::CUTS => b.cuts.unwrap_or_default().key().to_string(),
                // The formula of the way it follows the number (as a rule on it sets it).
                r::REPEAT => b.repeat_spec().1.to_string(),
                // A part of the step may be a name (`piece`, the width of one piece).
                r::STEP => openecraft_parts::repeat::step_text(b.step, &b.steps),
                GROUP => b.group.clone(),
                r::JOIN => match b.join {
                    Join::Union => "union",
                    Join::Difference => "difference",
                    Join::Intersection => "intersection",
                }
                .into(),
                r::AXIS => match b.shape {
                    Shape::Cylinder { axis, .. } => axis.to_string(),
                    _ => return None,
                },
                // The properties without rules of the description of a body (B10): read the
                // same way, so that one window shows every property.
                r::MODE => match b.mode() {
                    "piece" => "per_piece",
                    m => m,
                }
                .into(),
                NAME => b.name.clone(),
                SHAPE => match b.shape {
                    Shape::Box { .. } => "box",
                    Shape::Cylinder { .. } => "cylinder",
                    Shape::Extrusion { .. } => "extrusion",
                    Shape::Pyramid { .. } => "pyramid",
                }
                .into(),
                // The corners of the cross-section of a profile, `x; y` after each other.
                OUTLINE => match &b.shape {
                    Shape::Extrusion { outline, .. } => outline.iter().map(|q| format!("{}; {}", q[0], q[1])).collect::<Vec<_>>().join("; "),
                    _ => return None,
                },
                RADIUS | LENGTH | DEPTH => match (field, &b.shape) {
                    (RADIUS, Shape::Cylinder { r, .. }) => r.to_string(),
                    (LENGTH, Shape::Cylinder { len, .. }) => len.to_string(),
                    (DEPTH, Shape::Extrusion { depth, .. }) => depth.to_string(),
                    _ => return None,
                },
                _ => return None,
            })
        }
        Target::Connection(i) => {
            let c = super::connections_of(prj, key).get(*i)?.clone();
            Some(match field {
                r::VISIBLE => yes(c.when.is_empty()),
                r::LABEL => c.name.clone(),
                // Not placed yet: where it lies by itself (review R41.15).
                r::AT => three(c.at.unwrap_or_else(|| super::default_connection_point(prj, key, *i))),
                // How it follows the number, as a body (B6.1).
                r::MODE => if c.mode.is_empty() { "once".into() } else { c.repeat_mode().key().into() },
                r::REPEAT => c.times.clone(),
                // Without a step of its own: the step of one piece of the device, the same the
                // points are put by (B3), for the values the family starts with.
                r::STEP => openecraft_parts::repeat::step_text(c.step.unwrap_or_else(|| super::piece_of(prj, key, &super::body_values(prj, &super::initial(prj, key))).step), &c.steps),
                r::STEP_2D => {
                    let [x, y] = c.step_2d.unwrap_or_else(|| super::drawings::piece_step_2d(prj, key));
                    let t = openecraft_parts::repeat::step_text([x, y, 0.0], &c.steps_2d);
                    t.rsplit_once(';').map_or(t.clone(), |(xy, _)| xy.to_string())
                }
                r::POTENTIAL => c.potential.clone(),
                r::DIRECTION => c.direction.clone(),
                r::VOLTAGE => c.voltage.map(|v| v.to_string()).unwrap_or_default(),
                r::SECTION => c.section.map(|v| v.to_string()).unwrap_or_default(),
                r::TERMINALS => c.terminals.map(|v| v.to_string()).unwrap_or_default(),
                _ => return None,
            })
        }
        // A group: its name, and how it repeats as the bodies in it do (B7.2: what is set on
        // a group holds for everything in it).
        Target::Group(g) if field == NAME => super::body_groups(prj, key).into_iter().find(|(_, x)| &x.key == g).map(|(_, x)| x.name),
        Target::Group(g) if [r::MODE, r::REPEAT, r::STEP].contains(&field) => match members(prj, key, g).first() {
            Some(i) => own_base(prj, key, &Target::Body(*i), field),
            None => Some(if field == r::MODE { "once".into() } else if field == r::STEP { "0; 0; 0".into() } else { String::new() }),
        },
        Target::Group(_) | Target::Element(..) if field == r::VISIBLE => Some(yes(true)),
        Target::Element(d, e) => match field {
            r::SHIFT => Some("0; 0".into()),
            r::SIZE => Some("1; 1".into()),
            // The geometry and look of the element itself (2c of P5: through the values, not
            // set on the drawing by each window).
            _ => super::drawings::stored(prj, &super::drawings::drawing_of(prj, key, *d)).and_then(|u| element_prim(u, e)).and_then(|p| if field == SHAPE { crate::symlib::prim_values::shape(p).map(str::to_string) } else { crate::symlib::prim_values::get(p, field) }),
        },
        Target::Zero if field == r::AT => Some(three(super::zero_of(prj, key))),
        // The line stub (B1.13): seen, where it is drawn.
        Target::LineStub(_) if field == r::VISIBLE => Some(yes(true)),
        Target::LineStub(i) if field == CONNECTIONS => super::drawings::stored(prj, &super::drawings::drawing_of(prj, key, super::drawings::Drawing::Plan)).and_then(|u| u.pins.get(*i)).map(|p| p.label.clone()),
        Target::LineStub(i) if field == r::AT => super::drawings::stored(prj, &super::drawings::drawing_of(prj, key, super::drawings::Drawing::Plan)).and_then(|u| u.pins.get(*i)).map(|p| format!("{}; {}", p.pos.x, p.pos.y)),
        _ => None,
    }
}

/// The element `e` of drawing `u`: of its common graphics or of the layer it names.
fn element_prim<'a>(u: &'a crate::model::symlib::UserSymbol, e: &crate::symbols::layers::Element) -> Option<&'a crate::symbols::Prim> {
    if e.layer.is_empty() {
        u.prims.get(e.index)
    } else {
        u.layers.iter().find(|l| l.key == e.layer)?.prims.get(e.index)
    }
}

/// The key property `field` of target `t` is kept under in view `view` (B6.2: the step is the
/// view's own): the step of a connection in a 2D drawing is [`r::STEP_2D`]; every other key
/// is kept as it is.
pub fn stored_key<'a>(t: &Target, field: &'a str, view: &str) -> &'a str {
    match (t, field) {
        (Target::Connection(_), r::STEP) if view != "model" => r::STEP_2D,
        _ => field,
    }
}

/// Whether field `field` of target `t` shown at a point of a drawing has the rules of the
/// family: not a field the drawing keeps as its own (B6.2: the step of a connection).
pub fn ruled_in_drawing(t: &Target, field: &str) -> bool {
    stored_key(t, field, "schematic") == field
}

/// The value of property `field` of target `t` of family `key` for `values`: of the rules
/// that hold the most exact (B3.2), else the base value.
pub fn get(prj: &Project, key: &str, t: &Target, field: &str, values: &Values) -> Option<String> {
    let list = rules_of(prj, key, t);
    match r::applying(&list, field, None, values) {
        Some(x) => Some(x.value.clone()),
        None => base(prj, key, t, field),
    }
}

/// Where the value of property `field` of target `t` of family `key` comes from for `values`
/// (B3.9).
pub fn origin(prj: &Project, key: &str, t: &Target, field: &str, values: &Values) -> Origin {
    let list = rules_of(prj, key, t);
    if let Some(won) = r::applying(&list, field, None, values) {
        let i = list.iter().filter(|x| x.field == field).position(|x| std::ptr::eq(x, won)).unwrap_or(0);
        return Origin::Rule(i);
    }
    match inherited_from(prj, key, t, field) {
        Some(from) => Origin::Inherited(from),
        None => Origin::Own,
    }
}

/// The fields of a connection that a family building on another may take over one by one
/// (concept v2 0.6, Mock 19): each its own value or the base's.
const CONNECTION_OWN: [&str; 5] = [r::POTENTIAL, r::DIRECTION, r::VOLTAGE, r::SECTION, r::TERMINALS];

/// Whether property `field` of target `t` of family `key` is a value of its own over one a
/// base family has, which [`back_to_base`] takes back.
pub fn over_base(prj: &Project, key: &str, t: &Target, field: &str) -> bool {
    let Target::Connection(i) = t else { return false };
    if !CONNECTION_OWN.contains(&field) {
        return false;
    }
    let Some(c) = super::connections_of(prj, key).get(*i).cloned() else { return false };
    let origin = super::connection_origin(prj, key, &c.name);
    // Along the names it inherits from: renamed (L to L1), it still has the base's value.
    let in_base = super::connection_line(prj, key, &c.name).iter().any(|(f, _)| f.key != key);
    in_base && origin.get(field).is_some_and(|k| k == key)
}

/// Takes back the own value of property `field` of target `t` of family `key`, so that it
/// has the value of its base family again; `false` where it has no such value.
pub fn back_to_base(prj: &mut Project, key: &str, t: &Target, field: &str) -> Result<bool, String> {
    if !over_base(prj, key, t, field) {
        return Ok(false);
    }
    let Target::Connection(i) = t else { return Ok(false) };
    let list = super::own_connections(prj, key)?;
    let Some(c) = list.get_mut(*i) else { return Ok(false) };
    match field {
        r::POTENTIAL => c.potential.clear(),
        r::DIRECTION => c.direction.clear(),
        r::VOLTAGE => c.voltage = None,
        r::SECTION => c.section = None,
        _ => c.terminals = None,
    }
    Ok(true)
}

/// The family target `t` of family `key` comes from when it is not changed in `key` itself.
fn inherited_from(prj: &Project, key: &str, t: &Target, field: &str) -> Option<String> {
    let line = super::lineage(prj, key);
    let own = line.first()?;
    let name = |k: &str| super::get(prj, k).map(|f| f.name.clone()).unwrap_or_else(|| k.to_string());
    match t {
        Target::Body(i) => {
            if own.bodies.is_some() {
                return None;
            }
            let b = super::bodies_of(prj, key).get(*i)?.clone();
            if own.body_overrides.iter().any(|o| super::body_id(o) == super::body_id(&b)) {
                return None;
            }
            line.iter().find(|f| f.bodies.is_some()).map(|f| name(&f.key))
        }
        // Field by field where the family has its own list (concept v2 0.6, Mock 19), each
        // field the base family gives (P18: the repeat of a connection read as its own once
        // another field was changed).
        Target::Connection(i) if !own.connections.is_empty() && super::CONNECTION_FIELDS.contains(&field) => {
            let c = super::connections_of(prj, key).get(*i)?.clone();
            match super::connection_origin(prj, key, &c.name).get(field) {
                Some(k) => (k.as_str() != key).then(|| name(k)),
                // Set nowhere: as the base family has it.
                None => super::connection_line(prj, key, &c.name).iter().find(|(f, _)| f.key != key).map(|(f, _)| name(&f.key)),
            }
        }
        Target::Connection(_) if own.connections.is_empty() => line.iter().find(|f| !f.connections.is_empty()).map(|f| name(&f.key)),
        Target::Group(g) => super::body_groups(prj, key).into_iter().find(|(_, x)| &x.key == g).filter(|(f, _)| f.key != key).map(|(f, _)| name(&f.key)),
        _ => None,
    }
}

/// Writes `value` as the base value of property `field` of target `t` where the element
/// has one; `false` where it has none (then an unconditioned rule stands for it).
#[allow(clippy::too_many_lines)]
fn put_base(prj: &mut Project, key: &str, t: &Target, field: &str, value: &str) -> Result<bool, String> {
    match t {
        Target::Body(i) => {
            let mut list = super::bodies_of(prj, key);
            if field == r::MODE && *i < list.len() {
                // With the step its copies need (the same at every level).
                openecraft_parts::bodies::set_mode_of(&mut list, *i, value.trim());
                super::set_bodies(prj, key, list)?;
                return Ok(true);
            }
            let Some(b) = list.get_mut(*i) else { return Err(openecraft_i18n::tr_fmt!("There is no body {}", i + 1)) };
            let done = match field {
                r::COLOR => r::color(value).map(|c| b.color = c).is_some(),
                r::AT => read_three(value).map(|v| b.at = v).is_some(),
                r::SIZE => read_three(value).map(|v| b.set_size(v)).is_some(),
                r::STEP => {
                    openecraft_parts::repeat::put_step(value, &mut b.step, &mut b.steps);
                    true
                }
                GROUP => {
                    b.group = value.trim().to_string();
                    true
                }
                r::UNCUT => {
                    b.uncut = openecraft_parts::expr::truth(value).unwrap_or(false);
                    true
                }
                r::CUTS => {
                    b.cuts = Some(openecraft_parts::bodies::Cuts::of(value.trim()));
                    true
                }
                r::RAISE => {
                    b.raise = value.trim().to_string();
                    true
                }
                r::REPEAT => {
                    let v = value.trim().to_string();
                    match b.mode() {
                        "grows" => b.grow = v,
                        "after" => b.shift = v,
                        _ => b.repeat = v,
                    }
                    true
                }
                r::JOIN => {
                    b.join = match value.trim() {
                        "difference" => Join::Difference,
                        "intersection" => Join::Intersection,
                        _ => Join::Union,
                    };
                    // A body that cuts away cuts all bodies before it until told otherwise.
                    if b.join == Join::Difference && b.cuts.is_none() {
                        b.cuts = Some(openecraft_parts::bodies::Cuts::All);
                    }
                    true
                }
                NAME => {
                    b.name = value.trim().to_string();
                    true
                }
                // Another shape of the same size (a box becomes a cylinder as wide and deep).
                SHAPE => {
                    let size = b.size();
                    b.shape = match value.trim() {
                        "box" => Shape::Box { size },
                        "pyramid" => Shape::Pyramid { size },
                        "cylinder" => Shape::Cylinder { r: size[0].max(size[1]) / 2.0, len: size[2], axis: 2 },
                        "extrusion" => Shape::Extrusion { outline: vec![[0.0, 0.0], [size[0], 0.0], [size[0], size[1]], [0.0, size[1]]], depth: size[2] },
                        _ => return Err(openecraft_i18n::tr_fmt!("Not a value of {}: {}", field, value)),
                    };
                    true
                }
                OUTLINE => {
                    let n: Option<Vec<f32>> = value.split(';').map(|x| x.trim().replace(',', ".").parse::<f32>().ok()).collect();
                    match (n, &mut b.shape) {
                        (Some(n), Shape::Extrusion { outline, .. }) if n.len() >= 6 && n.len() % 2 == 0 => *outline = n.chunks(2).map(|q| [q[0], q[1]]).collect(),
                        _ => return Err(openecraft_i18n::tr_fmt!("Not a value of {}: {}", field, value)),
                    }
                    true
                }
                r::AXIS | RADIUS | LENGTH | DEPTH => {
                    let n = value.trim().replace(',', ".").parse::<f32>().ok();
                    match (field, &mut b.shape, n) {
                        (r::AXIS, Shape::Cylinder { axis, .. }, Some(n)) if (0.0..=2.0).contains(&n) => *axis = n as usize,
                        (RADIUS, Shape::Cylinder { r, .. }, Some(n)) if n > 0.0 => *r = n,
                        (LENGTH, Shape::Cylinder { len, .. }, Some(n)) if n > 0.0 => *len = n,
                        (DEPTH, Shape::Extrusion { depth, .. }, Some(n)) if n > 0.0 => *depth = n,
                        _ => return Err(openecraft_i18n::tr_fmt!("Not a value of {}: {}", field, value)),
                    }
                    true
                }
                _ => false,
            };
            if done {
                super::set_bodies(prj, key, list)?;
            }
            Ok(done)
        }
        Target::Connection(i) => {
            let i = *i;
            let field = field.to_string();
            let value = value.trim().to_string();
            let list = super::own_connections(prj, key)?;
            let Some(c) = list.get_mut(i) else { return Err(openecraft_i18n::tr_fmt!("There is no connection {}", i + 1)) };
            let number = || value.replace(',', ".").parse::<f32>().ok();
            let done = match field.as_str() {
                r::AT => read_three(&value).map(|v| c.at = Some(v)).is_some(),
                // Each part a number or a name (`piece`), as the step of a body (review R55.5).
                r::STEP => {
                    let mut step = c.step.unwrap_or_default();
                    openecraft_parts::repeat::put_step(&value, &mut step, &mut c.steps);
                    c.step = Some(step);
                    true
                }
                r::MODE => {
                    let m = openecraft_parts::repeat::Mode::from_key(&value);
                    c.mode = if m == openecraft_parts::repeat::Mode::Once { String::new() } else { m.key().to_string() };
                    true
                }
                r::REPEAT => {
                    c.times = value;
                    true
                }
                // Review R56.9: a part may be a name (`piece`) as in 3D.
                r::STEP_2D => {
                    let [x, y] = c.step_2d.unwrap_or_default();
                    let mut step = [x, y, 0.0];
                    openecraft_parts::repeat::put_step(&value, &mut step, &mut c.steps_2d);
                    c.steps_2d[2].clear();
                    c.step_2d = Some([step[0], step[1]]);
                    true
                }
                r::POTENTIAL => {
                    c.potential = value;
                    true
                }
                r::DIRECTION => {
                    c.direction = value;
                    true
                }
                r::VOLTAGE => {
                    c.voltage = number();
                    true
                }
                r::SECTION => {
                    c.section = number();
                    true
                }
                // As entered ("2,5" stays 2.5): a statement is never rounded.
                r::TERMINALS => {
                    c.terminals = number();
                    true
                }
                // Renamed with what refers to it (B8 `rename_connection`).
                r::LABEL => {
                    let old = c.name.clone();
                    super::drawings::rename_connection(prj, key, &old, &value)?;
                    true
                }
                _ => false,
            };
            // Review R58.3: the points of the further pieces in the drawings follow at once.
            if done && [r::STEP_2D, r::MODE, r::REPEAT].contains(&field.as_str()) {
                super::drawings::sync(prj, key)?;
            }
            Ok(done)
        }
        Target::Element(d, e) if ![r::VISIBLE, r::SHIFT, r::SIZE].contains(&field) => {
            // Only where the element has the property (no drawing of its own made for nothing).
            if base(prj, key, t, field).is_none() {
                return Ok(false);
            }
            let sym = super::drawings::ensure(prj, key, *d, &|_, _| None)?;
            let Some(u) = prj.symbols.iter_mut().find(|u| u.key == sym) else { return Ok(false) };
            let prim = if e.layer.is_empty() { u.prims.get_mut(e.index) } else { u.layers.iter_mut().find(|l| l.key == e.layer).and_then(|l| l.prims.get_mut(e.index)) };
            Ok(prim.is_some_and(|p| crate::symlib::prim_values::set(p, field, value)))
        }
        Target::Group(g) if field == NAME => {
            let groups: Vec<_> = super::body_groups(prj, key).into_iter().map(|(_, x)| x).collect();
            let f = super::drawings::own(prj, key)?;
            if f.groups.is_empty() {
                f.groups = groups;
            }
            let Some(x) = f.groups.iter_mut().find(|x| &x.key == g) else { return Ok(false) };
            x.name = value.trim().to_string();
            Ok(true)
        }
        // Every body of the group repeats so (B7.2).
        Target::Group(g) if [r::MODE, r::REPEAT, r::STEP].contains(&field) => {
            let list = members(prj, key, g);
            for i in &list {
                put_base(prj, key, &Target::Body(*i), field, value)?;
            }
            Ok(!list.is_empty())
        }
        // The zero point of the family itself, as the tool Zero point sets it.
        Target::Zero if field == r::AT => match read_three(value) {
            Some(v) => {
                super::drawings::own(prj, key)?.zero = v;
                Ok(true)
            }
            None => Ok(false),
        },
        // The place of the line stub itself, as the drawing area sets it.
        Target::LineStub(i) if field == r::AT => put_stub_at(prj, key, *i, value),
        Target::LineStub(i) if field == CONNECTIONS => {
            let sym = super::drawings::ensure(prj, key, super::drawings::Drawing::Plan, &|_, _| None)?;
            let Some(p) = prj.symbols.iter_mut().find(|u| u.key == sym).and_then(|u| u.pins.get_mut(*i)) else { return Ok(false) };
            p.label = value.trim().to_string();
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// The line stub `i` of the plan symbol of family `key` put at `value` (`x; y`).
fn put_stub_at(prj: &mut Project, key: &str, i: usize, value: &str) -> Result<bool, String> {
    let Some(v) = read_three(value) else { return Ok(false) };
    let sym = super::drawings::ensure(prj, key, super::drawings::Drawing::Plan, &|_, _| None)?;
    let Some(p) = prj.symbols.iter_mut().find(|u| u.key == sym).and_then(|u| u.pins.get_mut(i)) else { return Ok(false) };
    p.pos = crate::symbols::layers::P { x: v[0], y: v[1] };
    Ok(true)
}

/// Sets property `field` of target `t` of family `key` to `value` in context `ctx` (B3.4):
/// always the base value (or, where the element has none, the rule without condition); in
/// a layer or under a condition the rule with that condition, made where there is none.
///
/// Always, a part left empty keeps the value it has (`5; ; 3`); a rule without condition is
/// written only where the element cannot hold the value itself (visible), and taken away
/// where the value is the element's own again.
pub fn set(prj: &mut Project, key: &str, t: &Target, field: &str, value: &str, ctx: &Context) -> Result<(), String> {
    let when = ctx.condition(prj, key);
    let value = match (when.is_empty(), base(prj, key, t, field)) {
        (true, Some(now)) if value.contains(';') => overlay(&now, value),
        _ => value.to_string(),
    };
    if !fr::fields(t).contains(&field) {
        // A property without rules (name, the measures of a shape) has its base value only.
        if *ctx == Context::Always && put_base(prj, key, t, field, &value)? {
            return Ok(());
        }
        return Err(openecraft_i18n::tr_fmt!("No rule can be put on {}", field));
    }
    if when.is_empty() && (put_base(prj, key, t, field, &value)? || own_base(prj, key, t, field).is_some_and(|o| same_value(&o, &value))) {
        return drop_free_rule(prj, key, t, field);
    }
    let mut list = fr::of(prj, key, t);
    match list.iter_mut().find(|x| x.field == field && same(&x.when, &when)) {
        Some(x) => x.value = value,
        // The base value before the rules with a condition.
        None if when.is_empty() => list.insert(0, Rule::new(field, "", &value)),
        None => list.push(Rule::new(field, &when, &value)),
    }
    fr::put(prj, key, t, list)
}

/// Takes the rule without condition on property `field` of target `t` away, if there is one.
fn drop_free_rule(prj: &mut Project, key: &str, t: &Target, field: &str) -> Result<(), String> {
    let mut list = fr::of(prj, key, t);
    let before = list.len();
    list.retain(|x| !(x.field == field && x.when.trim().is_empty()));
    if list.len() == before {
        return Ok(());
    }
    fr::put(prj, key, t, list)
}

/// The value context `ctx` gives property `field` of target `t` of family `key` itself: always
/// the base value, in a layer or under a condition the value of the rule with that condition
/// (`None` where it has none).
pub fn in_context(prj: &Project, key: &str, t: &Target, field: &str, ctx: &Context) -> Option<String> {
    let when = ctx.condition(prj, key);
    if when.is_empty() {
        return base(prj, key, t, field).or_else(|| rules_of(prj, key, t).into_iter().find(|x| x.field == field && x.when.trim().is_empty()).map(|x| x.value));
    }
    rules_of(prj, key, t).into_iter().find(|x| x.field == field && same(&x.when, &when)).map(|x| x.value)
}

/// The context of the layer of `term` (B3.5, B21.5): a key of a value of a choice, the key of
/// a yes / no parameter (yes) or `!key` (no); `None` for anything else (a number of pieces).
pub fn layer_context(prj: &Project, key: &str, term: &str) -> Option<Context> {
    let list = params::of_family(prj, key);
    let (no, k) = term.strip_prefix('!').map_or((false, term), |k| (true, k));
    if let Some(p) = list.get(k).filter(|p| p.kind == Kind::YesNo) {
        return Some(Context::Layer { param: p.key.clone(), value: if no { params::NO } else { params::YES }.to_string() });
    }
    if no {
        return None;
    }
    list.list.iter().find(|p| matches!(p.kind, Kind::Choice { .. }) && p.values.iter().any(|v| v.key == k)).map(|p| Context::Layer { param: p.key.clone(), value: k.to_string() })
}

/// The context of condition `when` (terms that all hold, as a row of the editor has them):
/// none is always, one value of a parameter its layer, anything else the rule with that
/// condition (B3.4) – every condition is edited the one way, none needs a field of its own.
pub fn context_of(prj: &Project, key: &str, when: &[String]) -> Context {
    match when {
        [] => Context::Always,
        [t] => layer_context(prj, key, t).unwrap_or_else(|| Context::When(fr::layer_condition(prj, key, when))),
        _ => Context::When(fr::layer_condition(prj, key, when)),
    }
}

/// Takes back what context `ctx` sets on property `field` of target `t` of family `key`: the
/// rule with its condition; always, the rule without condition.
pub fn reset(prj: &mut Project, key: &str, t: &Target, field: &str, ctx: &Context) -> Result<(), String> {
    let when = ctx.condition(prj, key);
    let mut list = fr::of(prj, key, t);
    let before = list.len();
    list.retain(|x| !(x.field == field && same(&x.when, &when)));
    if list.len() == before {
        return Ok(());
    }
    fr::put(prj, key, t, list)
}

/// Whether two conditions are the same (spaces and case aside, as written).
fn same(a: &str, b: &str) -> bool {
    openecraft_parts::expr::same(a, b)
}

/// The layer rule `rule` is in (B3.5): the parameter and value its condition is exactly; `None`
/// for a rule only Expert edits (a comparison, two parameters, an expression as value).
pub fn layer_of(prj: &Project, key: &str, rule: &Rule) -> Option<(String, String)> {
    let terms = fr::layer_terms(prj, key, &rule.when)?;
    let [term] = terms.as_slice() else { return None };
    if term.contains('|') {
        return None;
    }
    let list = params::of_family(prj, key);
    if let Some(k) = term.strip_prefix('!') {
        return list.get(k).filter(|p| p.kind == Kind::YesNo).map(|p| (p.key.clone(), params::NO.to_string()));
    }
    if let Some(p) = list.get(term).filter(|p| p.kind == Kind::YesNo) {
        return Some((p.key.clone(), params::YES.to_string()));
    }
    list.list.iter().find(|p| matches!(p.kind, Kind::Choice { .. }) && p.values.iter().any(|v| &v.key == term)).map(|p| (p.key.clone(), term.clone()))
}

/// The layers of family `key` (B3.5): each parameter value some rule is in, once, in the
/// order of the parameters.
pub fn layers(prj: &Project, key: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for (t, _) in fr::targets(prj, key) {
        for rule in rules_of(prj, key, &t) {
            if let Some(l) = layer_of(prj, key, &rule) {
                if !found.contains(&l) {
                    found.push(l);
                }
            }
        }
    }
    let list = params::of_family(prj, key);
    let rank = |(p, v): &(String, String)| {
        let i = list.list.iter().position(|x| &x.key == p).unwrap_or(usize::MAX);
        let j = list.get(p).and_then(|x| x.values.iter().position(|y| &y.key == v)).unwrap_or(0);
        (i, j)
    };
    found.sort_by_key(rank);
    found
}

/// The rules of family `key` that are no layer (B3.5, B3.7): shown with a lock in Advanced,
/// named in the hint when the level goes down; empty when nothing is restricted there.
pub fn only_expert(prj: &Project, key: &str) -> Vec<(Target, Rule)> {
    let mut out = Vec::new();
    for (t, _) in fr::targets(prj, key) {
        for rule in fr::of(prj, key, &t) {
            if !rule.when.trim().is_empty() && layer_of(prj, key, &rule).is_none() {
                out.push((t.clone(), rule));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
