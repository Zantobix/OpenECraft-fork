//! The dimension plan (R7.6): an installation plan page of a level showing its walls and
//! rooms with dimension lines instead of the devices – the walls on the outside of the
//! building as chains of their doors and windows and their whole length, the clear width
//! of every wall of a room inside it, and the floor area of each room.

use super::*;

/// Distance of the first dimension line from what it measures and between two lines,
/// mm on the page.
pub(super) const GAP: f32 = 6.0;
/// The room dimensions: distance from the wall face inside the room, mm on the page.
const INSIDE: f32 = 4.0;

/// Space the dimension lines round the building take beside the drawing, mm on the page.
pub(super) const MARGIN: f32 = 2.0 * GAP + 6.0;

/// Draws the dimensions of level `lv` (walls in the floor plan of the building at pose
/// `bp`, given together) and of its rooms `rooms` on a page laid out by `map`; texts `size` mm high.
pub(super) fn draw(d: &mut dyn Draw, prj: &Project, (lv, bp): (&crate::model::panel::Level, &panel::SitePose), rooms: &[usize], poses: &[panel::SitePose], map: &Map, size: f32) {
    let layout = &prj.layout;
    let page = |q: [f32; 2]| {
        let v = bp.apply([q[0], 0.0, q[1]]);
        map.at([v[0], v[2]])
    };
    // The outlines of the rooms in the floor plan of the building: a side of a wall
    // without a room is its outside.
    let outlines: Vec<Vec<[f32; 2]>> = rooms
        .iter()
        .filter(|&&ri| !layout.enclosures[ri].outdoor)
        .map(|&ri| {
            panel::outline(&layout.enclosures[ri])
                .into_iter()
                .map(|q| {
                    let v = bp.local(poses[ri].apply([q[0], 0.0, q[1]]));
                    [v[0], v[2]]
                })
                .collect()
        })
        .collect();
    let in_room = |q: [f32; 2]| outlines.iter().any(|o| panel::inside_outline(o, q));
    let in_wall = |q: [f32; 2]| lv.walls.iter().any(|w| w.contains(q, 0.0));
    for w in lv.walls.iter().filter(|w| !w.bound) {
        let (len, h) = (w.length(), w.thickness / 2.0);
        // Its outside: the side with neither a room nor a wall right beside its middle.
        let free = |s: f32| {
            let q = w.at(len / 2.0, s * (h + 50.0));
            !in_room(q) && !in_wall(q)
        };
        let Some(s) = [1.0f32, -1.0].into_iter().find(|&s| free(s)) else { continue };
        // Where it starts and ends and its doors and windows, along its axis.
        let mut cuts = vec![0.0, len];
        for o in w.openings.iter().filter(|o| matches!(o.opening, Opening::Door | Opening::Window)) {
            cuts.extend([o.at, o.at + o.width]);
        }
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        let base: Vec<P> = cuts.iter().map(|&u| page(w.at(u, s * h))).collect();
        let values: Vec<f32> = cuts.windows(2).map(|c| c[1] - c[0]).collect();
        let off = outward(page(w.at(0.0, s * h)), page(w.at(0.0, s * (h + 100.0))));
        if cuts.len() > 2 {
            chain(d, &base, &values, off, GAP, size);
            chain(d, &[base[0], base[base.len() - 1]], &[len], off, 2.0 * GAP, size);
        } else {
            chain(d, &base, &values, off, GAP, size);
        }
    }
    // The rooms: the clear width of each of their walls (one of two equal opposite ones)
    // and their floor area.
    for &ri in rooms {
        let e = &layout.enclosures[ri];
        if e.outdoor {
            continue;
        }
        let at = |q: [f32; 2]| map.at(plant(&poses[ri], q));
        let ws = panel::walls(e);
        let mut done: Vec<([f32; 2], f32)> = Vec::new();
        for w in &ws {
            let len = w.length();
            if done.iter().any(|(n, l)| n[0] * w.normal[0] + n[1] * w.normal[1] < -0.99 && (l - len).abs() < 0.5) {
                continue;
            }
            done.push((w.normal, len));
            let (a, b) = (at(w.a), at(w.b));
            let off = outward(a, at([w.a[0] + w.normal[0] * 100.0, w.a[1] + w.normal[1] * 100.0]));
            chain(d, &[a, b], &[len], off, INSIDE, size);
        }
        let outline = panel::outline(e);
        // The angles of its corners other than right angles (R10.2: slanted walls).
        let corners: Vec<P> = outline.iter().map(|&q| at(q)).collect();
        for ((k, dirs), angle) in corner_angles(&corners) {
            if (angle - 90.0).abs() < 0.5 || (angle - 180.0).abs() < 0.5 {
                continue;
            }
            angle_mark(d, &dirs, corners[k], angle, size);
        }
        let area = panel::roofs::area(&outline).abs() / 1.0e6;
        if area > 0.0 {
            let c = outline.iter().fold([0.0, 0.0], |s, q| [s[0] + q[0], s[1] + q[1]]).map(|v| v / outline.len() as f32);
            let m = at(c);
            d.text(p(m.x, m.y - size * 0.7), &e.name, size, Anchor::Center, VAnchor::Middle, Ink::Text);
            d.text(p(m.x, m.y + size * 0.7), &format!("{area:.2} m²"), size, Anchor::Center, VAnchor::Middle, Ink::Text);
        }
    }
}

/// The inner angles of the corners of the polygon `pts` (page), degrees: for each its
/// index with the directions from it to the previous and to the next corner.
#[allow(clippy::type_complexity)]
pub(super) fn corner_angles(pts: &[P]) -> Vec<((usize, [P; 2]), f32)> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    // Its sense round: the sign of its area.
    let area: f32 = (0..n).map(|k| { let (a, b) = (pts[k], pts[(k + 1) % n]); a.x * b.y - b.x * a.y }).sum();
    (0..n)
        .map(|k| {
            let (prev, v, next) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
            let (u, w) = (outward(v, prev), outward(v, next));
            let between = (u.x * w.x + u.y * w.y).clamp(-1.0, 1.0).acos().to_degrees();
            let turn = (v.x - prev.x) * (next.y - v.y) - (v.y - prev.y) * (next.x - v.x);
            // Turning the way the polygon runs round: a corner pointing out (convex).
            let angle = if turn * area >= 0.0 { between } else { 360.0 - between };
            ((k, [u, w]), angle)
        })
        .collect()
}

/// An arc in corner `v` between the directions `dirs` inside the room, with its angle
/// (degrees) written in it.
fn angle_mark(d: &mut dyn Draw, dirs: &[P; 2], v: P, angle: f32, size: f32) {
    let r = 3.0 * size;
    let (a0, a1) = (dirs[0].y.atan2(dirs[0].x), dirs[1].y.atan2(dirs[1].x));
    // From the first direction round the inside to the second.
    let mut sweep = a1 - a0;
    let want = angle.to_radians();
    while sweep < 0.0 {
        sweep += std::f32::consts::TAU;
    }
    if (sweep - want).abs() > 0.01 {
        sweep -= std::f32::consts::TAU;
    }
    let arc: Vec<P> = (0..=16).map(|k| { let t = a0 + sweep * k as f32 / 16.0; p(v.x + r * t.cos(), v.y + r * t.sin()) }).collect();
    d.poly(&arc, false, 0.18, Ink::Line, false);
    let mid = a0 + sweep / 2.0;
    let at = p(v.x + (r + size * 1.3) * mid.cos(), v.y + (r + size * 1.3) * mid.sin());
    d.text(at, &format!("{angle:.0}°"), size * 0.9, Anchor::Center, VAnchor::Middle, Ink::Text);
}

/// The unit vector on the page from `a` towards `b`.
fn outward(a: P, b: P) -> P {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l = dx.hypot(dy).max(1e-6);
    p(dx / l, dy / l)
}

/// The angle in degrees (counter-clockwise on the page, y down) to write along the line
/// from `a` to `b`, so that the text reads from left to right or from bottom to top.
pub(super) fn reading_angle(a: P, b: P) -> f32 {
    let mut angle = (-(b.y - a.y)).atan2(b.x - a.x).to_degrees();
    if angle > 90.5 {
        angle -= 180.0;
    } else if angle <= -89.5 {
        angle += 180.0;
    }
    angle
}

/// A chain of dimensions of the points `base` (on a line, in order) on a line `dist` mm
/// out from them along `off`: extension lines, oblique ticks and the lengths `values`
/// (mm, one per stretch between two points) written above it.
pub(super) fn chain(d: &mut dyn Draw, base: &[P], values: &[f32], off: P, dist: f32, size: f32) {
    if base.len() < 2 {
        return;
    }
    let line: Vec<P> = base.iter().map(|q| p(q.x + off.x * dist, q.y + off.y * dist)).collect();
    let (first, last) = (line[0], line[line.len() - 1]);
    let t = outward(first, last);
    let width = 0.13;
    d.line(p(first.x - t.x * 1.5, first.y - t.y * 1.5), p(last.x + t.x * 1.5, last.y + t.y * 1.5), width, Ink::Line, false);
    for (q, l) in base.iter().zip(&line) {
        d.line(p(q.x + off.x * 1.0, q.y + off.y * 1.0), p(l.x + off.x * 1.5, l.y + off.y * 1.5), width, Ink::Line, false);
        // The tick: at 45° to the line.
        let k = p((t.x + off.x) * 0.9, (t.y + off.y) * 0.9);
        d.line(p(l.x - k.x, l.y - k.y), p(l.x + k.x, l.y + k.y), 0.35, Ink::Line, false);
    }
    let angle = reading_angle(first, last);
    for (k, v) in values.iter().enumerate() {
        let (a, b) = (line[k], line[k + 1]);
        let m = p((a.x + b.x) / 2.0 + off.x * (size * 0.6 + 0.4), (a.y + b.y) / 2.0 + off.y * (size * 0.6 + 0.4));
        d.styled_text(m, &format!("{v:.0}"), &TextStyle { angle, ..TextStyle::plain(size, Anchor::Center, VAnchor::Middle) }, Ink::Text);
    }
}
