//! Grips of the elements of a symbol in the symbol editor, like those of the shapes on
//! a page: the corners and edge middles of rectangles (also turned ones), the corners
//! of images (their aspect ratio is kept), the ends and corner points of lines and
//! polylines, the ends and the middle of arcs (polylines along a circle), the radius of
//! circles. Graphics and images are turned about their middle,
//! texts, fields and attribute blocks about their position.

use super::{normal_angle, reframe_turned, Grip, MIN_SIZE};
use crate::geom::{p, P, R};
use crate::graphics::turn_about;
use crate::symbols::Prim;

/// A rectangle of an element: the rectangle before its angle and the angle,
/// counter-clockwise about its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub r: R,
    pub angle: f32,
}

/// The corners of a rectangle in their order (four points, the sides at right angles).
fn rect_frame(pts: &[P]) -> Option<Frame> {
    let [a, b, c, d] = pts else { return None };
    let (e1, e2) = (*b - *a, *c - *b);
    let (l1, l2) = (e1.len(), e2.len());
    if l1 < 1e-4 || l2 < 1e-4 || (e1.x * e2.x + e1.y * e2.y).abs() > 1e-3 * l1 * l2 || d.dist(*a + e2) > 1e-3 * (l1 + l2) {
        return None;
    }
    // Of the four directions of the sides the one nearest to the page's axes.
    let mut angle = (-e1.y).atan2(e1.x).to_degrees().rem_euclid(90.0);
    if angle > 45.0 {
        angle -= 90.0;
    }
    if angle.abs() < 1e-3 {
        angle = 0.0;
    }
    let mid = (*a + *c) * 0.5;
    let mut r = R::nothing();
    for q in pts {
        r.extend(turn_about(mid, *q, -angle));
    }
    Some(Frame { r, angle })
}

/// The rectangle of a rectangle drawn as a closed polyline or of an image; none for
/// other elements.
pub fn frame(prim: &Prim) -> Option<Frame> {
    match prim.plain() {
        Prim::Poly { pts, closed: true, .. } | Prim::Path { pts, closed: true, .. } => rect_frame(pts),
        Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => rect_frame(corners),
        _ => None,
    }
}

/// `q` of the rectangle `from` at the same place in the rectangle `to` (both before
/// the angle, turned about their middles).
fn map_point(q: P, from: R, to: R, angle: f32) -> P {
    let l = turn_about(from.center(), q, -angle);
    let fx = if from.width() > 0.0 { (l.x - from.min.x) / from.width() } else { 0.5 };
    let fy = if from.height() > 0.0 { (l.y - from.min.y) / from.height() } else { 0.5 };
    turn_about(to.center(), p(to.min.x + fx * to.width(), to.min.y + fy * to.height()), angle)
}

fn points_mut(prim: &mut Prim) -> Option<&mut [P]> {
    match prim.plain_mut() {
        Prim::Poly { pts, .. } | Prim::Path { pts, .. } => Some(pts),
        Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => Some(corners),
        _ => None,
    }
}

/// Gives the rectangle of `prim` the rectangle `to` (before its angle); nothing for
/// elements without a rectangle.
pub fn set_frame(prim: &mut Prim, to: R) {
    let Some(f) = frame(prim) else { return };
    if let Some(pts) = points_mut(prim) {
        for q in pts {
            *q = map_point(*q, f.r, to, f.angle);
        }
    }
}

/// Width and height of a rectangle or image: a turned one keeps its middle, the other
/// its top left corner.
pub fn set_frame_size(prim: &mut Prim, w: f32, h: f32) {
    let Some(f) = frame(prim) else { return };
    let size = p(w.max(0.01), h.max(0.01));
    let min = if f.angle == 0.0 { f.r.min } else { f.r.center() - size * 0.5 };
    set_frame(prim, R { min, max: min + size });
}

/// Length of a line; its start stays.
pub fn set_length(prim: &mut Prim, l: f32) {
    if let Prim::Line { a, b, .. } = prim.plain_mut() {
        let now = a.dist(*b);
        if now > 0.0 && l > 0.0 {
            *b = *a + (*b - *a) * (l / now);
        }
    }
}

/// The centre of the circle through three points; none for points on one line.
fn centre(a: P, via: P, b: P) -> Option<P> {
    let (u, v) = (via - a, b - a);
    let cross = u.x * v.y - u.y * v.x;
    let longest = u.len().max(v.len()).max(b.dist(via));
    if cross.is_nan() || cross.abs() <= 1e-4 * longest * longest {
        return None;
    }
    let (uu, vv) = (u.x * u.x + u.y * u.y, v.x * v.x + v.y * v.y);
    Some(a + p(v.y * uu - u.y * vv, u.x * vv - v.x * uu) * (0.5 / cross))
}

/// The points along the arc from `a` to `b` through `via`, close enough for its curve to look round (at most 15°
/// apart); none for points on one line.
pub fn arc_through(a: P, via: P, b: P) -> Option<Vec<P>> {
    let c = centre(a, via, b)?;
    let r = c.dist(a);
    let angle = |q: P| (q.y - c.y).atan2(q.x - c.x);
    // Turning from a the way that meets `via` before b.
    let turn = |q: P| (angle(q) - angle(a)).rem_euclid(std::f32::consts::TAU);
    let sweep = if turn(via) < turn(b) { turn(b) } else { turn(b) - std::f32::consts::TAU };
    // The chords stay within 0.02 mm of the curve.
    let step = (2.0 * (1.0 - 0.02 / r).clamp(-1.0, 1.0).acos()).clamp(2f32.to_radians(), ARC_STEP.to_radians());
    // Even, so that the middle of the arc is one of its points.
    let n = ((sweep.abs() / step - 1e-3).ceil() as usize).max(4).next_multiple_of(2);
    let mut pts: Vec<P> = (0..=n).map(|i| angle(a) + sweep * i as f32 / n as f32).map(|t| c + p(t.cos(), t.sin()) * r).collect();
    (pts[0], pts[n]) = (a, b);
    Some(pts)
}

/// The most degrees between two points of an arc.
const ARC_STEP: f32 = 15.0;

/// The half circle over the diameter from `a` to `b`, on the side of it where `side` is.
pub fn half_circle(a: P, side: P, b: P) -> Option<Vec<P>> {
    let (mid, half) = ((a + b) * 0.5, (b - a) * 0.5);
    let out = p(half.y, -half.x);
    let d = side - mid;
    arc_through(a, if out.x * d.x + out.y * d.y < 0.0 { mid - out } else { mid + out }, b)
}

/// The start, middle and end of an open polyline that runs along a circle in small steps: an arc.
fn arc_of(prim: &Prim) -> Option<[P; 3]> {
    let (Prim::Poly { pts, closed: false, .. } | Prim::Path { pts, closed: false, .. }) = prim.plain() else { return None };
    let n = pts.len();
    if n < 5 {
        return None;
    }
    let ends = [pts[0], pts[n / 2], pts[n - 1]];
    let c = centre(ends[0], ends[1], ends[2])?;
    let r = c.dist(ends[0]);
    let round = pts.iter().all(|q| (c.dist(*q) - r).abs() <= 1e-3 * r + 1e-4);
    let most = 2.0 * r * ((ARC_STEP + 1.0) / 2.0).to_radians().sin();
    let turn = |w: &[P]| (w[1].x - w[0].x) * (w[2].y - w[1].y) - (w[1].y - w[0].y) * (w[2].x - w[1].x);
    let one_way = pts.windows(3).all(|w| turn(w) * turn(pts) > 0.0);
    (round && one_way && pts.windows(2).all(|w| w[0].dist(w[1]) <= most)).then_some(ends)
}

fn frame_grips(f: Frame, edges: bool) -> Vec<(Grip, P)> {
    super::turned(super::frame(f.r, edges), f.r, f.angle)
}

/// The grips of the handles of a curve: `Grip::Point(HANDLE + 2 * i + k)` is handle `k`
/// (0 towards the point before, 1 towards the next) of point `i`.
pub const HANDLE: usize = 1 << 20;

/// The grips of `prim` with their places; none for texts, fields and attribute blocks.
pub fn grips(prim: &Prim) -> Vec<(Grip, P)> {
    if let Some(f) = frame(prim) {
        return frame_grips(f, !matches!(prim.plain(), Prim::Image { .. }));
    }
    if let Some(ends) = arc_of(prim) {
        return ends.into_iter().enumerate().map(|(i, q)| (Grip::Point(i), q)).collect();
    }
    points(prim)
}

/// Whether handle `k` of point `i` of a curve of `n` points shapes it: an open curve has
/// none before its first point and none after its last.
pub fn handle_works(i: usize, k: usize, n: usize, closed: bool) -> bool {
    closed || !((i == 0 && k == 0) || (i + 1 == n && k == 1))
}

/// The points of `prim` as grips, whatever its shape (the direct selection): the corners
/// of a rectangle too, and the handles of a curve that shape it.
pub fn points(prim: &Prim) -> Vec<(Grip, P)> {
    match prim.plain() {
        Prim::Line { a, b, .. } => vec![(Grip::Point(0), *a), (Grip::Point(1), *b)],
        Prim::Poly { pts, .. } | Prim::Path { pts, .. } => pts.iter().enumerate().map(|(i, q)| (Grip::Point(i), *q)).collect(),
        // The points of a curve and the handles that stand off them.
        Prim::Curve { pts, handles, closed, .. } => {
            let mut out: Vec<(Grip, P)> = pts.iter().enumerate().map(|(i, q)| (Grip::Point(i), *q)).collect();
            for (i, h) in handles.iter().enumerate().filter(|(i, _)| *i < pts.len()) {
                for (k, q) in h.iter().enumerate() {
                    if !q.same(pts[i]) && handle_works(i, k, pts.len(), *closed) {
                        out.push((Grip::Point(HANDLE + 2 * i + k), *q));
                    }
                }
            }
            out
        }
        Prim::Circle { c, r, .. } => [p(*r, 0.0), p(0.0, *r), p(-*r, 0.0), p(0.0, -*r)].into_iter().enumerate().map(|(i, d)| (Grip::Radius(i as u8), *c + d)).collect(),
        Prim::Image { .. } => frame(prim).map(|f| frame_grips(f, false)).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// A grip of an element being dragged: the element at the start of the drag.
#[derive(Clone, Debug, PartialEq)]
pub struct Grab {
    pub grip: Grip,
    from: Prim,
}

impl Grab {
    /// The angle of the rectangle of the element, else 0.
    pub fn angle(&self) -> f32 {
        frame(&self.from).map_or(0.0, |f| f.angle)
    }
}

/// Takes grip `grip` of `prim`; none if it has no such grip.
pub fn grab(prim: &Prim, grip: Grip) -> Option<Grab> {
    grips(prim).iter().chain(&points(prim)).any(|(g, _)| *g == grip).then(|| Grab { grip, from: prim.clone() })
}

/// Moves the grip of `g` to `to`: `prim` takes the shape it had at the start of the
/// drag, changed by the grip.
pub fn drag(prim: &mut Prim, g: &Grab, to: P) {
    let mut n = g.from.clone();
    if let (Some(mut ends), Grip::Point(i @ 0..=2)) = (arc_of(&g.from), g.grip) {
        ends[i] = to;
        if let (Some(arc), Prim::Poly { pts, .. } | Prim::Path { pts, .. }) = (arc_through(ends[0], ends[1], ends[2]), n.plain_mut()) {
            *pts = arc;
            *prim = n;
        }
        return;
    }
    match (frame(&g.from), g.grip, n.plain_mut()) {
        (Some(f), Grip::Frame(x, y), _) => {
            let keep_aspect = matches!(g.from.plain(), Prim::Image { .. });
            set_frame(&mut n, reframe_turned(f.r, f.angle, (x, y), to, MIN_SIZE / 2.0, keep_aspect));
        }
        (_, Grip::Point(0), Prim::Line { a, .. }) => *a = to,
        (_, Grip::Point(_), Prim::Line { b, .. }) => *b = to,
        (_, Grip::Point(i), Prim::Poly { pts, .. } | Prim::Path { pts, .. }) if i < pts.len() => pts[i] = to,
        // A point of a curve takes its handles along.
        (_, Grip::Point(i), Prim::Curve { pts, handles, .. }) if i < pts.len() => {
            let d = to - pts[i];
            pts[i] = to;
            if let Some(h) = handles.get_mut(i) {
                *h = h.map(|q| q + d);
            }
        }
        // A handle: the other one of a smooth point stays opposite, at its length.
        (_, Grip::Point(g), Prim::Curve { pts, handles, .. }) if g >= HANDLE && (g - HANDLE) / 2 < pts.len().min(handles.len()) => {
            let (i, k) = ((g - HANDLE) / 2, (g - HANDLE) % 2);
            let (a, other) = (pts[i], handles[i][1 - k]);
            let was = handles[i][k];
            let smooth = !other.same(a) && !was.same(a) && ((was - a).x * (other - a).y - (was - a).y * (other - a).x).abs() < 1e-2 * (was - a).len() * (other - a).len();
            handles[i][k] = to;
            // Pulled out of a corner (both handles on the point): round, the other one
            // opposite at the same length.
            if was.same(a) && other.same(a) {
                handles[i][1 - k] = a - (to - a);
            } else if smooth && !to.same(a) {
                let dir = (to - a) * (1.0 / (to - a).len());
                handles[i][1 - k] = a - dir * (other - a).len();
            }
        }
        (None, Grip::Radius(_), Prim::Circle { c, r, .. }) => *r = c.dist(to).max(MIN_SIZE / 4.0),
        _ => return,
    }
    *prim = n;
}

/// Pulls the handles out of point `i` of a curve (a corner becomes round): the grab of
/// its handle towards the next point, the other one following opposite.
pub fn pull_handles(prim: &Prim, i: usize) -> Option<Grab> {
    match prim {
        Prim::Curve { pts, handles, .. } if i < pts.len() && i < handles.len() => Some(Grab { grip: Grip::Point(HANDLE + 2 * i + 1), from: prim.clone() }),
        _ => None,
    }
}

/// As [`drag`], but a handle of a curve moves alone: the opposite one stays where it is
/// (the point becomes a corner).
pub fn drag_alone(prim: &mut Prim, g: &Grab, to: P) {
    if let (Grip::Point(k), Prim::Curve { pts, handles, .. }) = (g.grip, &g.from) {
        if k >= HANDLE && (k - HANDLE) / 2 < pts.len().min(handles.len()) {
            let mut n = g.from.clone();
            if let Prim::Curve { handles, .. } = &mut n {
                handles[(k - HANDLE) / 2][(k - HANDLE) % 2] = to;
            }
            *prim = n;
            return;
        }
    }
    drag(prim, g, to);
}

/// The middle an element turns about and the point the turning handle grows from
/// (towards its top); none for circles.
pub fn turn_handle(prim: &Prim) -> Option<(P, P)> {
    let top = |r: R| p(r.center().x, r.min.y);
    if let Some(f) = frame(prim) {
        return Some((f.r.center(), turn_about(f.r.center(), top(f.r), f.angle)));
    }
    match prim.plain() {
        Prim::Line { a, b, .. } => Some(((*a + *b) * 0.5, top(R::from_points(*a, *b)))),
        Prim::Poly { pts, .. } | Prim::Path { pts, .. } | Prim::Curve { pts, .. } => {
            let mut r = R::nothing();
            pts.iter().for_each(|q| r.extend(*q));
            r.is_valid().then(|| (r.center(), top(r)))
        }
        Prim::Circle { .. } | Prim::Image { .. } | Prim::PartPicture { .. } => None,
        Prim::Text { .. } | Prim::Field { .. } => {
            let (m, size, angle) = text_middle(prim)?;
            Some((m, m + p(0.0, -1.5 * size.max(1.0)).turned(angle)))
        }
        Prim::PropertyBlock(b) => Some((b.pos, b.pos + p(0.0, -1.5 * b.size.max(1.0)).turned(b.angle))),
        Prim::When { .. } => None,
    }
}

/// The middle of a text or field (from its anchor, its length and size), its size and
/// angle.
fn text_middle(prim: &Prim) -> Option<(P, f32, f32)> {
    use crate::symbols::Anchor;
    let (pos, chars, size, anchor, angle) = match prim {
        Prim::Text { pos, text, size, anchor, angle, valign, .. } => (*pos + p(0.0, valign.below(*size)).turned(angle.unwrap_or_default()), text.chars().count().max(1), *size, *anchor, angle.unwrap_or_default()),
        Prim::Field { pos, size, anchor, angle, .. } => (*pos, 6, *size, *anchor, angle.unwrap_or_default()),
        _ => return None,
    };
    let half = chars as f32 * size * 0.3;
    let along = match anchor {
        Anchor::Left => half,
        Anchor::Center => 0.0,
        Anchor::Right => -half,
    };
    Some((pos + p(along, 0.0).turned(angle), size, angle))
}

/// An element being turned: the middle it turns about and the element as it was.
#[derive(Clone, Debug, PartialEq)]
pub struct Turning {
    pub pivot: P,
    from: Prim,
}

/// Starts turning `prim`; none for elements that do not turn.
pub fn start_turn(prim: &Prim) -> Option<Turning> {
    let (pivot, _) = turn_handle(prim)?;
    Some(Turning { pivot, from: prim.clone() })
}

/// Turns the element of `t` by `deg` degrees counter-clockwise from where it was at
/// the start: texts, fields and attribute blocks take an angle, the graphics turn
/// their points about the middle.
pub fn turn(prim: &mut Prim, t: &Turning, deg: f32) {
    let mut n = t.from.clone();
    match n.plain_mut() {
        Prim::Line { a, b, .. } => {
            *a = turn_about(t.pivot, *a, deg);
            *b = turn_about(t.pivot, *b, deg);
        }
        Prim::Poly { pts, .. } | Prim::Path { pts, .. } => pts.iter_mut().for_each(|q| *q = turn_about(t.pivot, *q, deg)),
        Prim::Curve { pts, handles, .. } => pts.iter_mut().chain(handles.iter_mut().flatten()).for_each(|q| *q = turn_about(t.pivot, *q, deg)),
        Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => corners.iter_mut().for_each(|q| *q = turn_about(t.pivot, *q, deg)),
        // A text turns about its middle: its place turns with it.
        Prim::Text { pos, angle, .. } | Prim::Field { pos, angle, .. } => {
            *pos = turn_about(t.pivot, *pos, deg);
            let a = normal_angle(angle.unwrap_or_default() + deg);
            *angle = (a != 0.0).then_some(a);
        }
        Prim::PropertyBlock(b) => b.angle = normal_angle(b.angle + deg),
        Prim::Circle { .. } | Prim::When { .. } => return,
    }
    *prim = n;
}

/// The grips of the frame `r` of a selection: its corners and the middles of its sides.
pub fn frame_of_selection(r: R) -> Vec<(Grip, P)> {
    super::frame(r, true)
}

/// How a selection in the frame `r` is stretched when its grip `(x, y)` is pulled to
/// `to`: the point it stretches from and the factors across and down. The opposite side
/// stays (`centre`: the middle); `keep` stretches evenly (a corner by the larger
/// change, a side both ways).
pub fn stretch(r: R, (x, y): (i8, i8), to: P, keep: bool, centre: bool) -> (P, f32, f32) {
    let c = r.center();
    let side = |g: i8, lo: f32, hi: f32, mid: f32| match (g, centre) {
        (0, _) => (mid, mid),
        (_, true) => (mid, if g > 0 { hi } else { lo }),
        (1, false) => (lo, hi),
        _ => (hi, lo),
    };
    let ((px, gx), (py, gy)) = (side(x, r.min.x, r.max.x, c.x), side(y, r.min.y, r.max.y, c.y));
    let factor = |g: i8, from: f32, grip: f32, to: f32| {
        if g == 0 || (grip - from).abs() < 1e-6 {
            return 1.0;
        }
        let f = (to - from) / (grip - from);
        // Not flat: at least a twentieth, the same way round.
        if f.abs() < 0.05 { 0.05_f32.copysign(f) } else { f }
    };
    let (mut sx, mut sy) = (factor(x, px, gx, to.x), factor(y, py, gy, to.y));
    if keep {
        let s = match (x, y) {
            (0, _) => sy.abs(),
            (_, 0) => sx.abs(),
            _ => sx.abs().max(sy.abs()),
        };
        sx = s.copysign(sx);
        sy = s.copysign(sy);
    }
    (p(px, py), sx, sy)
}

#[cfg(test)]
mod tests;
