//! Curves of symbols made from other elements: an ellipse as four round points, a
//! polyline of many short pieces (an arc) as a few round points with handles, a point of
//! a curve made round or a corner.

use super::{LineStyle, Prim};
use crate::geom::{P, R};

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

/// A polyline as a curve: the points that carry its shape, round where
/// it bends gently, corners where it turns sharply.
pub fn smooth(pts: &[P], closed: bool, fill: bool, style: LineStyle) -> Prim {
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


/// Whether the polyline `pts` bends gently all along (an arc drawn in short pieces):
/// many points, none a sharp corner.
pub fn is_arc(pts: &[P]) -> bool {
    pts.len() >= 6
        && pts.windows(3).all(|w| {
            let (a, b) = (w[1] - w[0], w[2] - w[1]);
            let (la, lb) = (a.len(), b.len());
            la > 1e-6 && lb > 1e-6 && (a.x * b.x + a.y * b.y) / (la * lb) > 0.8
        })
}

/// Whether the points `pts` of a curve lie on one circle (an arc drawn with the tool Arc,
/// review R48 M17: named so, not a free curve): three or more, all as far from the centre
/// of the circle through the first, middle and last one.
pub fn on_one_circle(pts: &[P]) -> bool {
    if pts.len() < 3 {
        return false;
    }
    let (a, b, c) = (pts[0], pts[pts.len() / 2], pts[pts.len() - 1]);
    let d = 2.0 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
    if d.abs() < 1e-6 {
        return false;
    }
    let sq = |q: P| q.x * q.x + q.y * q.y;
    let m = P { x: (sq(a) * (b.y - c.y) + sq(b) * (c.y - a.y) + sq(c) * (a.y - b.y)) / d, y: (sq(a) * (c.x - b.x) + sq(b) * (a.x - c.x) + sq(c) * (b.x - a.x)) / d };
    let r = (a - m).len();
    pts.iter().all(|q| ((*q - m).len() - r).abs() <= 0.02 * r.max(0.1))
}

/// Whether a curve of points `pts` with `handles` is an arc as the tool Arc draws it (R63.3:
/// named as the tool that drew it): open, its points on one circle and round, not corners. A
/// triangle of three corners drawn with the tool Free curve lies on a circle too and stays a
/// free curve.
pub fn drawn_as_arc(pts: &[P], handles: &[[P; 2]], closed: bool) -> bool {
    !closed && on_one_circle(pts) && handles.iter().zip(pts).any(|(h, q)| !h[0].same(*q) || !h[1].same(*q))
}

/// A polyline of `prim` that is an arc (see [`is_arc`]) as a curve with round points;
/// none for anything else.
pub fn rounded(prim: &Prim) -> Option<Prim> {
    match prim {
        Prim::Poly { pts, closed, fill, .. } if is_arc(pts) => Some(smooth(pts, *closed, *fill, LineStyle::default())),
        _ => None,
    }
}

/// Point `i` of a curve made round (handles along the line through its neighbours, a
/// third of the way to them) when it is a corner, or a corner when it is round.
pub fn toggle_round(prim: &mut Prim, i: usize) {
    let Prim::Curve { pts, handles, closed, .. } = prim else { return };
    let n = pts.len();
    if i >= n || handles.len() != n {
        return;
    }
    let a = pts[i];
    if !handles[i][0].same(a) || !handles[i][1].same(a) {
        handles[i] = [a, a];
        return;
    }
    let prev = if i > 0 { Some(pts[i - 1]) } else if *closed { Some(pts[n - 1]) } else { None };
    let next = if i + 1 < n { Some(pts[i + 1]) } else if *closed { Some(pts[0]) } else { None };
    let dir = match (prev, next) {
        (Some(p), Some(q)) => q - p,
        (None, Some(q)) => q - a,
        (Some(p), None) => a - p,
        (None, None) => return,
    };
    if dir.len() < 1e-6 {
        return;
    }
    let t = dir * (1.0 / dir.len());
    let before = prev.map_or(0.0, |p| p.dist(a) / 3.0);
    let after = next.map_or(0.0, |q| q.dist(a) / 3.0);
    handles[i] = [a - t * before, a + t * after];
}

#[cfg(test)]
mod tests;
