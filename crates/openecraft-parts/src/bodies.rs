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
    /// Cut out of the boxes before it (a box cuts boxes exactly; other shapes are not cut).
    Difference,
    /// The boxes before it keep only what lies inside it (a box; other shapes are kept).
    Intersection,
}

/// A body of a model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Body {
    /// Its name in the tree of bodies (e.g. `frame`, `outlet`, `lid`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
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
    /// Other colours under conditions, the first that holds (grey for IP55).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recolor: Vec<Recolor>,
}

impl Body {
    /// A white body of `shape` at the mounting reference, always there, once.
    pub fn new(shape: Shape) -> Body {
        Body { name: String::new(), shape, at: [0.0; 3], color: white(), when: Vec::new(), join: Join::Union, repeat: String::new(), shift: String::new(), grow: String::new(), step: [0.0; 3], raise: String::new(), recolor: Vec::new() }
    }
}

/// A colour of a body under a condition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recolor {
    pub when: Vec<String>,
    pub color: [u8; 3],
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
    Other(Mesh3d),
}

/// The pieces of `bodies` for `values`: repeated, moved, grown and joined.
/// A piece of a model with the shape and place it was made from (not for cut ones).
type Made = (Piece, Option<(Shape, [f32; 3])>);

fn pieces(bodies: &[Body], values: &Values) -> Vec<Made> {
    let mut out: Vec<Made> = Vec::new();
    for b in bodies.iter().filter(|b| holds(&b.when, values)) {
        let copies = if b.repeat.trim().is_empty() { 1 } else { number(&b.repeat, values).max(0.0).round() as usize };
        let shift = number(&b.shift, values);
        let grow = number(&b.grow, values).max(0.0);
        let raise = number(&b.raise, values);
        let color = b.recolor.iter().find(|r| holds(&r.when, values)).map_or(b.color, |r| r.color);
        for k in 0..copies {
            let at: [f32; 3] = std::array::from_fn(|i| b.at[i] + b.step[i] * (k as f32 + shift) + if i == 2 { raise } else { 0.0 });
            let wider: [f32; 3] = std::array::from_fn(|i| b.step[i].abs() * grow);
            let piece = match &b.shape {
                Shape::Box { size } => Piece::Box { min: at, max: std::array::from_fn(|i| at[i] + size[i] + wider[i]), color },
                Shape::Cylinder { r, len, axis } => {
                    let mut m = Mesh3d::default();
                    m.add_cylinder(at, (*axis).min(2), *r, *len + wider[(*axis).min(2)], 24, color);
                    Piece::Other(m)
                }
                Shape::Extrusion { outline, depth } => Piece::Other(extrusion(outline, at, *depth + wider[2], color)),
            };
            match b.join {
                Join::Union => out.push((piece, Some((b.shape.clone(), at)))),
                Join::Difference | Join::Intersection => {
                    let Piece::Box { min: cmin, max: cmax, .. } = piece else { continue };
                    let mut next = Vec::new();
                    for (p, src) in out {
                        match p {
                            Piece::Box { min, max, color } if b.join == Join::Difference => {
                                next.extend(box_minus(min, max, cmin, cmax).into_iter().map(|(min, max)| (Piece::Box { min, max, color }, src.clone())));
                            }
                            Piece::Box { min, max, color } => {
                                let (lo, hi): ([f32; 3], [f32; 3]) = (std::array::from_fn(|i| min[i].max(cmin[i])), std::array::from_fn(|i| max[i].min(cmax[i])));
                                if (0..3).all(|i| lo[i] < hi[i]) {
                                    next.push((Piece::Box { min: lo, max: hi, color }, src));
                                }
                            }
                            other => next.push((other, src)),
                        }
                    }
                    out = next;
                }
            }
        }
    }
    out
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
        match p {
            Piece::Box { min, max, color } => m.add_painted_box(min, max, color),
            Piece::Other(o) => {
                let base = m.vertices.len() as u32;
                let from = m.triangles.len();
                m.vertices.extend(o.vertices);
                m.triangles.extend(o.triangles.iter().map(|t| t.map(|i| i + base)));
                m.paint(from, o.colors.first().copied().unwrap_or(crate::graphics::UNPAINTED));
            }
        }
    }
    m
}

/// The front view of `bodies` for `values` (seen from out of the wall, y down from the top
/// of a part `height` high): each box as a rectangle, each cylinder out of the wall as a
/// circle, each outline as a polygon, those standing furthest out drawn last.
pub fn front(bodies: &[Body], values: &Values, width: f32, height: f32) -> Model2d {
    let mut prims = Vec::new();
    for (p, src) in pieces(bodies, values) {
        match (p, src) {
            (Piece::Box { min, max, .. }, _) => prims.push(Prim2d::Rect { min: [min[0], height - max[1]], max: [max[0], height - min[1]], fill: false }),
            (Piece::Other(_), Some((Shape::Cylinder { r, axis: 2, .. }, at))) => prims.push(Prim2d::Circle { c: [at[0], height - at[1]], r, fill: false }),
            (Piece::Other(_), Some((Shape::Extrusion { outline, .. }, at))) => {
                prims.push(Prim2d::Polyline { pts: outline.iter().map(|p| [at[0] + p[0], height - (at[1] + p[1])]).collect(), closed: true, fill: false });
            }
            _ => {}
        }
    }
    Model2d { width, height, prims }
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

#[cfg(test)]
mod tests;
