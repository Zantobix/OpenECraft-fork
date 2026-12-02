//! Several elements of a symbol at once: picked by a frame, moved, copied, pasted,
//! deleted and brought to the front or back together (the symbol editor's selection).

use super::{remove_pin, translate, Hit};
use crate::geom::{P, R};
use crate::model::symlib::{UserPin, UserSymbol};
use crate::symbols::{bounds_of, Dash, LineStyle, Prim};

/// Elements copied from a symbol.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Clip {
    pub prims: Vec<Prim>,
    pub pins: Vec<UserPin>,
}

impl Clip {
    pub fn is_empty(&self) -> bool {
        self.prims.is_empty() && self.pins.is_empty()
    }

    /// The elements as text for the clipboard of the system, so that they can be pasted
    /// in another window or another run of the program.
    pub fn to_text(&self) -> String {
        serde_json::json!({ CLIP_KEY: self }).to_string()
    }

    /// Elements from the clipboard text `s`, if it holds copied elements.
    pub fn from_text(s: &str) -> Option<Clip> {
        let v: serde_json::Value = serde_json::from_str(s).ok()?;
        serde_json::from_value(v.get(CLIP_KEY)?.clone()).ok()
    }
}

/// The key copied symbol elements carry on the clipboard.
const CLIP_KEY: &str = "openecraft_symbol_elements";

/// The elements lying wholly inside `frame`.
pub fn inside(u: &UserSymbol, frame: R) -> Vec<Hit> {
    let within = |b: R| b.min.x >= frame.min.x && b.min.y >= frame.min.y && b.max.x <= frame.max.x && b.max.y <= frame.max.y;
    let mut out: Vec<Hit> = u.prims.iter().enumerate().filter(|(_, prim)| within(extent(prim))).map(|(i, _)| Hit::Prim(i)).collect();
    out.extend(u.pins.iter().enumerate().filter(|(_, x)| within(R { min: x.pos, max: x.pos })).map(|(i, _)| Hit::Pin(i)));
    out
}

/// The space an element takes: texts and fields (which `bounds_of` leaves out) by
/// their length and size.
fn extent(prim: &Prim) -> R {
    use crate::symbols::Anchor;
    let (pos, chars, size, anchor) = match prim {
        Prim::Text { pos, text, size, anchor, valign, .. } => (*pos + crate::geom::p(0.0, valign.below(*size)), text.chars().count().max(1), *size, *anchor),
        Prim::Field { pos, size, anchor, .. } => (*pos, 6, *size, *anchor),
        _ => return bounds_of(std::slice::from_ref(prim), std::iter::empty()),
    };
    let w = chars as f32 * size * 0.6;
    let x = match anchor {
        Anchor::Left => pos.x,
        Anchor::Center => pos.x - w / 2.0,
        Anchor::Right => pos.x - w,
    };
    R { min: P { x, y: pos.y - size / 2.0 }, max: P { x: x + w, y: pos.y + size / 2.0 } }
}

/// Adds `h` to the selection `sel`, or takes it out when it is in it (Ctrl + click).
pub fn toggle(sel: &mut Vec<Hit>, h: Hit) {
    match sel.iter().position(|x| *x == h) {
        Some(i) => {
            sel.remove(i);
        }
        None => sel.push(h),
    }
}

/// Moves the elements `sel` by `d`.
pub fn shift(u: &mut UserSymbol, sel: &[Hit], d: P) {
    for h in sel {
        match *h {
            Hit::Prim(i) if i < u.prims.len() => translate(&mut u.prims[i], d),
            Hit::Pin(i) if i < u.pins.len() => u.pins[i].pos = u.pins[i].pos + d,
            _ => {}
        }
    }
}

/// A copy of the elements `sel`.
pub fn copy(u: &UserSymbol, sel: &[Hit]) -> Clip {
    let mut c = Clip::default();
    for h in sel {
        match *h {
            Hit::Prim(i) => c.prims.extend(u.prims.get(i).cloned()),
            Hit::Pin(i) => c.pins.extend(u.pins.get(i).cloned()),
        }
    }
    c
}

/// Deletes the elements `sel` (connection points with what refers to them).
pub fn delete(u: &mut UserSymbol, sel: &[Hit]) {
    let mut prims: Vec<usize> = sel.iter().filter_map(|h| if let Hit::Prim(i) = h { Some(*i) } else { None }).collect();
    let mut pins: Vec<usize> = sel.iter().filter_map(|h| if let Hit::Pin(i) = h { Some(*i) } else { None }).collect();
    prims.sort_unstable();
    prims.dedup();
    pins.sort_unstable();
    pins.dedup();
    let n = u.prims.len();
    for i in prims.into_iter().rev().filter(|i| *i < n) {
        u.prims.remove(i);
    }
    for i in pins.into_iter().rev() {
        remove_pin(u, i);
    }
}

/// Pastes `c` moved by `d`; connection points on a place taken already are left out (a
/// symbol has one connection point per place). Gives the pasted elements.
pub fn paste(u: &mut UserSymbol, c: &Clip, d: P) -> Vec<Hit> {
    let mut out = Vec::new();
    for prim in &c.prims {
        let mut prim = prim.clone();
        translate(&mut prim, d);
        u.prims.push(prim);
        out.push(Hit::Prim(u.prims.len() - 1));
    }
    for pin in &c.pins {
        let pos = pin.pos + d;
        if !u.pins.iter().any(|x| x.pos.same(pos)) {
            u.pins.push(UserPin { pos, label: super::next_pin_label(u), internal: pin.internal });
            out.push(Hit::Pin(u.pins.len() - 1));
        }
    }
    out
}

/// Draws the graphic elements of `sel` last (`front`) or first; gives their new places.
pub fn restack(u: &mut UserSymbol, sel: &[Hit], front: bool) -> Vec<Hit> {
    let mut picked: Vec<usize> = sel.iter().filter_map(|h| if let Hit::Prim(i) = h { Some(*i) } else { None }).filter(|i| *i < u.prims.len()).collect();
    picked.sort_unstable();
    picked.dedup();
    let moved: Vec<Prim> = picked.iter().map(|i| u.prims[*i].clone()).collect();
    for i in picked.iter().rev() {
        u.prims.remove(*i);
    }
    let n = moved.len();
    let at = if front { u.prims.len() } else { 0 };
    u.prims.splice(at..at, moved);
    let mut out: Vec<Hit> = (at..at + n).map(Hit::Prim).collect();
    out.extend(sel.iter().filter(|h| matches!(h, Hit::Pin(_))).copied());
    out
}

/// The frame of the elements `sel` (graphics and connection points); `None` when it
/// selects nothing.
pub fn frame(u: &UserSymbol, sel: &[Hit]) -> Option<R> {
    clip_frame(&copy(u, sel))
}

/// The frame around the copied elements `c` (see [`frame`]).
pub fn clip_frame(c: &Clip) -> Option<R> {
    if c.is_empty() {
        return None;
    }
    // Texts and fields by their length, the rest as `bounds_of` has it.
    let is_text = |prim: &&Prim| matches!(prim, Prim::Text { .. } | Prim::Field { .. });
    let shapes: Vec<Prim> = c.prims.iter().filter(|prim| !is_text(prim)).cloned().collect();
    let mut r = if shapes.is_empty() && c.pins.is_empty() { R::nothing() } else { bounds_of(&shapes, c.pins.iter().map(|x| x.pos)) };
    for e in c.prims.iter().filter(is_text).map(extent) {
        r.extend(e.min);
        r.extend(e.max);
    }
    (r.width().is_finite() && r.height().is_finite() && r.is_valid()).then_some(r)
}

/// The elements `sel` as `from` (a copy of them, see [`copy`]) turned by `deg` degrees
/// about `pivot`: points turn, texts, fields and attribute blocks take the angle too,
/// connection points stay on the 4 mm grid.
pub fn turn(u: &mut UserSymbol, sel: &[Hit], from: &Clip, pivot: P, deg: f32) {
    let about = |q: P| pivot + (q - pivot).turned(deg);
    let angle = |a: f32| (a + deg).rem_euclid(360.0);
    let (mut prims, mut pins) = (from.prims.iter(), from.pins.iter());
    for h in sel {
        match *h {
            Hit::Prim(i) => {
                let (Some(src), Some(dst)) = (prims.next(), u.prims.get_mut(i)) else { continue };
                let mut n = src.clone();
                match &mut n {
                    Prim::Line { a, b, .. } => {
                        *a = about(*a);
                        *b = about(*b);
                    }
                    Prim::Poly { pts, .. } | Prim::Path { pts, .. } => pts.iter_mut().for_each(|q| *q = about(*q)),
                    Prim::Curve { pts, handles, .. } => pts.iter_mut().chain(handles.iter_mut().flatten()).for_each(|q| *q = about(*q)),
                    Prim::Image { corners, .. } => corners.iter_mut().for_each(|q| *q = about(*q)),
                    Prim::Circle { c, .. } => *c = about(*c),
                    Prim::Text { pos, angle: a, .. } | Prim::Field { pos, angle: a, .. } => {
                        *pos = about(*pos);
                        let t = angle(a.unwrap_or_default());
                        *a = (t != 0.0).then_some(t);
                    }
                    Prim::PropertyBlock(b) => {
                        b.pos = about(b.pos);
                        b.angle = angle(b.angle);
                    }
                }
                *dst = n;
            }
            Hit::Pin(i) => {
                let (Some(src), Some(dst)) = (pins.next(), u.pins.get_mut(i)) else { continue };
                dst.pos = super::snap(about(src.pos), crate::geom::GRID);
            }
        }
    }
}

/// The points of a graphic element other points line up with (ends, corners, centres).
pub fn key_points(prim: &Prim) -> Vec<P> {
    match prim {
        Prim::Line { a, b, .. } => vec![*a, *b],
        Prim::Poly { pts, .. } | Prim::Path { pts, .. } | Prim::Curve { pts, .. } => pts.clone(),
        Prim::Image { corners, .. } => corners.to_vec(),
        Prim::Circle { c, .. } => vec![*c],
        Prim::Text { pos, .. } | Prim::Field { pos, .. } => vec![*pos],
        Prim::PropertyBlock(b) => vec![b.pos],
    }
}

/// `q` moved onto the alignment lines of the points of the symbol within `tol` (not of the
/// elements `skip`): gives the point and the x and y of the lines it lies on.
pub fn align(u: &UserSymbol, q: P, tol: f32, skip: &[Hit]) -> (P, Option<f32>, Option<f32>) {
    let mut pts: Vec<P> = u.prims.iter().enumerate().filter(|(i, _)| !skip.contains(&Hit::Prim(*i))).flat_map(|(_, prim)| key_points(prim)).collect();
    pts.extend(u.pins.iter().enumerate().filter(|(i, _)| !skip.contains(&Hit::Pin(*i))).map(|(_, x)| x.pos));
    let near = |d: &dyn Fn(&P) -> f32| pts.iter().map(|x| (d(x).abs(), *x)).filter(|(d, _)| *d <= tol).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, x)| x);
    let x = near(&|x: &P| x.x - q.x).map(|x| x.x);
    let y = near(&|x: &P| x.y - q.y).map(|x| x.y);
    (crate::geom::p(x.unwrap_or(q.x), y.unwrap_or(q.y)), x, y)
}

/// The arc from `a` through `m` to `b` as points about `step_deg` apart; `None` when the
/// three points lie on a line.
pub fn arc_through(a: P, m: P, b: P, step_deg: f32) -> Option<Vec<P>> {
    let d = 2.0 * (a.x * (m.y - b.y) + m.x * (b.y - a.y) + b.x * (a.y - m.y));
    if d.abs() < 1e-6 {
        return None;
    }
    let sq = |q: P| q.x * q.x + q.y * q.y;
    let c = crate::geom::p(
        (sq(a) * (m.y - b.y) + sq(m) * (b.y - a.y) + sq(b) * (a.y - m.y)) / d,
        (sq(a) * (b.x - m.x) + sq(m) * (a.x - b.x) + sq(b) * (m.x - a.x)) / d,
    );
    let r = c.dist(a);
    let ang = |q: P| (q.y - c.y).atan2(q.x - c.x);
    let (t0, tm, t1) = (ang(a), ang(m), ang(b));
    let tau = std::f32::consts::TAU;
    let ccw = |from: f32, to: f32| (to - from).rem_euclid(tau);
    // The way from a to b that passes m.
    let sweep = if ccw(t0, tm) <= ccw(t0, t1) { ccw(t0, t1) } else { ccw(t0, t1) - tau };
    let n = ((sweep.abs().to_degrees() / step_deg.max(1.0)).ceil() as usize).max(2);
    Some((0..=n).map(|i| {
        let t = t0 + sweep * i as f32 / n as f32;
        crate::geom::p(c.x + r * t.cos(), c.y + r * t.sin())
    }).collect())
}

#[cfg(test)]
mod tests;

/// The elements `sel` as `from` (a copy of them, see [`copy`]) stretched by `sx` and `sy`
/// about `pivot` (the frame of the selection pulled by a grip): points move, circles
/// stretched unevenly become ellipses, texts take the height, connection points stay on
/// the 4 mm grid.
pub fn scale(u: &mut UserSymbol, sel: &[Hit], from: &Clip, pivot: P, (sx, sy): (f32, f32)) {
    let at = |q: P| P { x: pivot.x + (q.x - pivot.x) * sx, y: pivot.y + (q.y - pivot.y) * sy };
    let tall = sy.abs().max(0.05);
    let (mut prims, mut pins) = (from.prims.iter(), from.pins.iter());
    for h in sel {
        match *h {
            Hit::Prim(i) => {
                let (Some(src), Some(dst)) = (prims.next(), u.prims.get_mut(i)) else { continue };
                let mut n = match src {
                    Prim::Circle { c, r, fill: false, .. } if (sx.abs() - sy.abs()).abs() > 1e-4 => ellipse(*c, *r, *r),
                    other => other.clone(),
                };
                match &mut n {
                    Prim::Line { a, b, .. } => {
                        *a = at(*a);
                        *b = at(*b);
                    }
                    Prim::Poly { pts, .. } | Prim::Path { pts, .. } => pts.iter_mut().for_each(|q| *q = at(*q)),
                    Prim::Curve { pts, handles, .. } => pts.iter_mut().chain(handles.iter_mut().flatten()).for_each(|q| *q = at(*q)),
                    Prim::Image { corners, .. } => corners.iter_mut().for_each(|q| *q = at(*q)),
                    Prim::Circle { c, r, .. } => {
                        *c = at(*c);
                        *r *= sx.abs().max(sy.abs());
                    }
                    Prim::Text { pos, size, .. } | Prim::Field { pos, size, .. } => {
                        *pos = at(*pos);
                        *size = (*size * tall).max(0.3);
                    }
                    Prim::PropertyBlock(b) => {
                        b.pos = at(b.pos);
                        b.size = (b.size * tall).max(0.3);
                        b.step = b.step * tall;
                    }
                }
                *dst = n;
            }
            Hit::Pin(i) => {
                let (Some(src), Some(dst)) = (pins.next(), u.pins.get_mut(i)) else { continue };
                dst.pos = super::snap(at(src.pos), crate::geom::GRID);
            }
        }
    }
}

/// An ellipse about `c` with the half axes `rx` and `ry`, as a closed curve of four
/// points (its right, bottom, left and top end).
pub fn ellipse(c: P, rx: f32, ry: f32) -> Prim {
    const K: f32 = 0.552_284_8;
    let q = |x: f32, y: f32| P { x: c.x + x, y: c.y + y };
    Prim::Curve {
        pts: vec![q(rx, 0.0), q(0.0, ry), q(-rx, 0.0), q(0.0, -ry)],
        handles: vec![
            [q(rx, -K * ry), q(rx, K * ry)],
            [q(K * rx, ry), q(-K * rx, ry)],
            [q(-rx, K * ry), q(-rx, -K * ry)],
            [q(-K * rx, -ry), q(K * rx, -ry)],
        ],
        closed: true,
        fill: false,
        style: LineStyle::default(),
    }
}

/// `prim` as a curve, to bend it or give it a line of its own: a line and the corners of
/// a polyline stay as they are, a circle has four points; with `round` a polyline of
/// many short pieces (an arc drawn as a polyline) becomes a few round points. None for
/// what is no line.
pub fn to_curve(prim: &Prim, round: bool) -> Option<Prim> {
    let dash = |dashed: bool| if dashed { Dash::Dashed } else { Dash::Solid };
    let poly = |pts: &[P], closed: bool, fill: bool, style: LineStyle| {
        if round {
            smooth(pts, closed, fill, style)
        } else {
            Prim::Curve { handles: pts.iter().map(|q| [*q, *q]).collect(), pts: pts.to_vec(), closed, fill, style }
        }
    };
    Some(match prim {
        Prim::Curve { .. } => prim.clone(),
        Prim::Line { a, b, dashed } => Prim::Curve { pts: vec![*a, *b], handles: vec![[*a, *a], [*b, *b]], closed: false, fill: false, style: LineStyle { width: 0.0, dash: dash(*dashed) } },
        Prim::Circle { c, r, fill: false, .. } => ellipse(*c, *r, *r),
        Prim::Poly { pts, closed, fill } => poly(pts, *closed, *fill, LineStyle::default()),
        Prim::Path { pts, closed, fill, width, dashed, .. } => poly(pts, *closed, *fill, LineStyle { width: *width, dash: dash(*dashed) }),
        _ => return None,
    })
}

/// A polyline as a curve: the points that carry its shape, round where
/// it bends gently, corners where it turns sharply.
fn smooth(pts: &[P], closed: bool, fill: bool, style: LineStyle) -> Prim {
    // The larger the line, the larger the tolerance (a twelfth of its size, at least
    // 0.4 mm): the handles bring the round back.
    let mut r = R::nothing();
    pts.iter().for_each(|q| r.extend(*q));
    let tol = (r.width().hypot(r.height()) / 12.0).max(0.4);
    let keep = if pts.len() > 4 { simplify(pts, tol) } else { pts.to_vec() };
    let n = keep.len();
    let mut handles: Vec<[P; 2]> = keep.iter().map(|q| [*q, *q]).collect();
    for i in 0..n {
        let (prev, next) = match (i, closed) {
            (0, false) => continue,
            (i, false) if i + 1 == n => continue,
            (i, _) => (keep[(i + n - 1) % n], keep[(i + 1) % n]),
        };
        let a = keep[i];
        let (din, dout) = (a - prev, next - a);
        let (lin, lout) = (din.len(), dout.len());
        if lin < 1e-6 || lout < 1e-6 {
            continue;
        }
        let cos = (din.x * dout.x + din.y * dout.y) / (lin * lout);
        // A gentle bend (under about 50°): round, the handles along the line through
        // the neighbours, a third of the way to them.
        if cos > 0.64 && pts.len() > 4 {
            let t = next - prev;
            let t = t * (1.0 / t.len().max(1e-6));
            handles[i] = [a - t * (lin / 3.0), a + t * (lout / 3.0)];
        }
    }
    // The ends of an open round run: their tangent mirrors the neighbour's about the
    // chord between them (as on a circle).
    if !closed && n > 2 {
        for (end, nb) in [(0, 1), (n - 1, n - 2)] {
            let (a, b) = (keep[end], keep[nb]);
            let t = handles[nb][1] - handles[nb][0];
            let d = b - a;
            if t.len() < 1e-6 || d.len() < 1e-6 {
                continue;
            }
            let (t, dh) = (t * (1.0 / t.len()), d * (1.0 / d.len()));
            let along = dh.x * t.x + dh.y * t.y;
            if along.abs() < 0.64 {
                continue;
            }
            let te = dh * (2.0 * along) - t;
            let k = if end == 0 { 1 } else { 0 };
            handles[end][k] = a + te * (d.len() / 3.0) * if end == 0 { 1.0 } else { -1.0 };
        }
    }
    Prim::Curve { pts: keep, handles, closed, fill, style }
}

/// The points of the polyline `pts` that keep its shape within `tol` (Douglas-Peucker).
fn simplify(pts: &[P], tol: f32) -> Vec<P> {
    fn go(pts: &[P], tol: f32, out: &mut Vec<P>) {
        let (a, b) = (pts[0], pts[pts.len() - 1]);
        let far = pts.iter().enumerate().skip(1).take(pts.len().saturating_sub(2)).map(|(i, q)| (i, crate::geom::dist_to_segment(*q, a, b))).max_by(|x, y| x.1.total_cmp(&y.1));
        match far {
            Some((i, d)) if d > tol => {
                go(&pts[..=i], tol, out);
                go(&pts[i..], tol, out);
            }
            _ => out.push(b),
        }
    }
    let mut out = vec![pts[0]];
    go(pts, tol, &mut out);
    out
}

/// Gives the elements `sel` the line `style` (a width or kind of line): lines, polylines
/// and circles become curves for it, texts stay as they are.
pub fn set_style(u: &mut UserSymbol, sel: &[Hit], style: impl Fn(&mut LineStyle)) {
    for h in sel {
        if let Hit::Prim(i) = *h {
            let Some(prim) = u.prims.get_mut(i) else { continue };
            if let Some(Prim::Curve { pts, handles, closed, fill, style: mut s }) = to_curve(prim, false) {
                style(&mut s);
                *prim = Prim::Curve { pts, handles, closed, fill, style: s };
            }
        }
    }
}
