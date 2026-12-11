//! The joints of the walls of a level as nodes (R15.1): before an edit the ends of the
//! walls that meet – at a corner (their ends together) or at a T-joint (an end on the
//! axis of another wall) – are noted; after it, ends that came apart are brought together
//! again (each sliding along its own wall where it can), and an edit that would still
//! leave a joint open or a room no longer closed is not done.

use super::*;

/// An end of a wall: its id and `true` for end `a`.
type End = (u64, bool);

/// How the walls of a level meet.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Node {
    /// Ends of walls at one corner.
    Corner(Vec<End>),
    /// An end on the axis of another wall (its id), between that one's ends.
    Tee(End, u64),
}

fn end_of(w: &BuildingWall, a: bool) -> [f32; 2] {
    if a { w.a } else { w.b }
}

fn dist(p: [f32; 2], q: [f32; 2]) -> f32 {
    (p[0] - q[0]).hypot(p[1] - q[1])
}

/// Two ends meeting: as near as the walls are thick (as where a wall ends at the outer
/// face of the other).
fn meet(w: &BuildingWall, p: [f32; 2], o: &BuildingWall, q: [f32; 2]) -> bool {
    dist(p, q) <= w.thickness.hypot(o.thickness) / 2.0 + 1.0
}

/// The nodes of walls `walls`.
pub(crate) fn nodes(walls: &[BuildingWall]) -> Vec<Node> {
    let mut out = Vec::new();
    let mut seen: Vec<End> = Vec::new();
    for (i, w) in walls.iter().enumerate() {
        for a in [true, false] {
            if seen.contains(&(w.id, a)) {
                continue;
            }
            let p = end_of(w, a);
            let mut ends = vec![(w.id, a)];
            // (Not an end nearer to the end of another wall than to this one: the other end
            // of a short wall there.)
            let all = || walls.iter().flat_map(|x| [(x.id, x.a), (x.id, x.b)]);
            let nearer = |id: u64, q: [f32; 2]| all().any(|(k, r)| k != id && dist(r, p) > 1.0 && dist(r, q) < dist(p, q) - 1.0);
            for o in walls.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, o)| o) {
                for b in [true, false] {
                    if meet(w, p, o, end_of(o, b)) && !ends.iter().any(|e| e.0 == o.id) && !nearer(o.id, end_of(o, b)) {
                        ends.push((o.id, b));
                    }
                }
            }
            seen.extend(ends.iter().copied());
            if ends.len() > 1 {
                out.push(Node::Corner(ends));
            } else if let Some(h) = walls.iter().find(|o| o.id != w.id && o.contains(p, -1.0)) {
                out.push(Node::Tee((w.id, a), h.id));
            }
        }
    }
    out
}

/// Fills the corners of `walls` where two walls meet with their ends apart (R16.5: a wall
/// ending on the face of another whose end is on its axis left a step at the corner): an
/// end that lies on the other wall short of its far face goes on along its axis to it.
pub(crate) fn fill_corners(walls: &mut [BuildingWall]) {
    for node in nodes(walls) {
        let Node::Corner(ends) = node else { continue };
        for &(x, a) in &ends {
            for &(y, _) in ends.iter().filter(|e| e.0 != x) {
                let (Some(k), Some(j)) = (walls.iter().position(|w| w.id == x), walls.iter().position(|w| w.id == y)) else { continue };
                let e = end_of(&walls[k], a);
                // (Ends together already make a corner, or a wall going on, of their own.)
                if walls.iter().any(|o| o.id != x && dist(e, o.a).min(dist(e, o.b)) <= 1.0) {
                    continue;
                }
                let (wx, wy) = (&walls[k], &walls[j]);
                let d = wx.dir();
                let out = if a { [-d[0], -d[1]] } else { d };
                let sin = (out[0] * wy.dir()[1] - out[1] * wy.dir()[0]).abs();
                if sin < 0.5 || !wy.contains(e, -1.0) {
                    continue;
                }
                let Some(c) = cross(e, out, wy) else { continue };
                let to = c + wy.thickness / 2.0 / sin;
                if to > 0.5 {
                    let at = [e[0] + out[0] * to, e[1] + out[1] * to];
                    set_end(&mut walls[k], a, at);
                }
            }
        }
    }
}

/// Whether the walls still meet at `node` (walls no longer there count as meeting).
fn holds(walls: &[BuildingWall], node: &Node) -> bool {
    let get = |id: u64| walls.iter().find(|w| w.id == id);
    match node {
        Node::Corner(ends) => {
            let pts: Vec<(&BuildingWall, [f32; 2])> = ends.iter().filter_map(|&(id, a)| get(id).map(|w| (w, end_of(w, a)))).collect();
            // All ends linked: two at each other or one in the other's wall (a wall set to
            // stand out beyond the corner, the other ending in it).
            let link = |k: usize, l: usize| {
                let ((w, p), (o, q)) = (pts[k], pts[l]);
                meet(w, p, o, q) || o.contains(p, -1.0) || w.contains(q, -1.0)
            };
            let mut reached = vec![false; pts.len()];
            let mut todo = vec![0];
            while let Some(k) = todo.pop() {
                if std::mem::replace(&mut reached[k], true) {
                    continue;
                }
                todo.extend((0..pts.len()).filter(|&l| !reached[l] && link(k, l)));
            }
            pts.is_empty() || reached.iter().all(|&r| r)
        }
        Node::Tee((id, a), h) => match (get(*id), get(*h)) {
            (Some(w), Some(h)) => {
                let p = end_of(w, *a);
                h.contains(p, -1.0) || [h.a, h.b].iter().any(|&q| meet(w, p, h, q))
            }
            _ => true,
        },
    }
}

/// Where the line through `p` along `d` crosses the axis line of `h`, as a distance along
/// `d`; `None` for lines nearly in line.
fn cross(p: [f32; 2], d: [f32; 2], h: &BuildingWall) -> Option<f32> {
    let f = h.dir();
    let den = d[0] * f[1] - d[1] * f[0];
    (den.abs() >= 0.05).then(|| ((h.a[0] - p[0]) * f[1] - (h.a[1] - p[1]) * f[0]) / den)
}

/// Sets end `a` of wall `w` to `to`, unless the wall would get shorter than
/// [`MIN_WALL`] or turn over; its doors and windows keep their place in the building.
fn set_end(w: &mut BuildingWall, a: bool, to: [f32; 2]) -> bool {
    let (fixed, d0) = (end_of(w, !a), w.dir());
    let len = dist(fixed, to);
    let d1 = if a { [(fixed[0] - to[0]) / len.max(1e-6), (fixed[1] - to[1]) / len.max(1e-6)] } else { [(to[0] - fixed[0]) / len.max(1e-6), (to[1] - fixed[1]) / len.max(1e-6)] };
    if len < MIN_WALL - 0.01 || d0[0] * d1[0] + d0[1] * d1[1] < 0.5 {
        return false;
    }
    if a {
        let shift = (w.a[0] - to[0]) * d1[0] + (w.a[1] - to[1]) * d1[1];
        for o in &mut w.openings {
            o.at += shift;
        }
        w.a = to;
    } else {
        w.b = to;
    }
    true
}

/// Brings the ends of `walls` together again at each node of `before` (from [`nodes`] of
/// the walls before an edit) where they came apart. `pinned` are the ends the edit put
/// where they are: the others go to them. Each end slides along its own wall where it
/// can, so that the walls keep their angles.
pub(crate) fn rejoin(before: &[Node], walls: &mut [BuildingWall], pinned: &[End]) {
    let idx = |walls: &[BuildingWall], id: u64| walls.iter().position(|w| w.id == id);
    for node in before {
        if holds(walls, node) {
            continue;
        }
        match node {
            Node::Corner(ends) => {
                let live: Vec<(usize, bool)> = ends.iter().filter_map(|&(id, a)| idx(walls, id).map(|i| (i, a))).collect();
                if live.len() < 2 {
                    continue;
                }
                // An end an edit put where it is stays; the others go to it, along themselves
                // onto its wall where they cross it between its ends.
                if let Some((pi, pa)) = live.iter().find(|&&(i, a)| pinned.contains(&(walls[i].id, a))).copied() {
                    let (host, target) = (walls[pi].clone(), end_of(&walls[pi], pa));
                    let (f, len) = (host.dir(), host.length());
                    let free: Vec<(usize, bool)> = live.iter().copied().filter(|&(i, a)| !pinned.contains(&(walls[i].id, a))).collect();
                    for (i, a) in free {
                        let (p, d) = (end_of(&walls[i], a), walls[i].dir());
                        let along = cross(p, d, &host).map(|t| [p[0] + d[0] * t, p[1] + d[1] * t]);
                        let u = |q: [f32; 2]| (q[0] - host.a[0]) * f[0] + (q[1] - host.a[1]) * f[1];
                        let to = along.filter(|&q| (0.0..=len).contains(&u(q))).unwrap_or(target);
                        set_end(&mut walls[i], a, to);
                    }
                    continue;
                }
                // Else where the axes of the two walls most across each other cross.
                let target = {
                    let mut best: Option<(f32, [f32; 2])> = None;
                    for (k, &(i, a)) in live.iter().enumerate() {
                        for &(j, _) in &live[k + 1..] {
                            let (w, h) = (&walls[i], &walls[j]);
                            let (d, f) = (w.dir(), h.dir());
                            let sin = (d[0] * f[1] - d[1] * f[0]).abs();
                            if let Some(t) = cross(end_of(w, a), d, h) {
                                let p = end_of(w, a);
                                if best.is_none_or(|b| sin > b.0) {
                                    best = Some((sin, [p[0] + d[0] * t, p[1] + d[1] * t]));
                                }
                            }
                        }
                    }
                    best.map_or_else(
                        || {
                            let n = live.len() as f32;
                            let s = live.iter().fold([0.0, 0.0], |s, &(i, a)| { let p = end_of(&walls[i], a); [s[0] + p[0], s[1] + p[1]] });
                            [s[0] / n, s[1] / n]
                        },
                        |b| b.1,
                    )
                };
                for &(i, a) in &live {
                    if dist(end_of(&walls[i], a), target) > 0.01 {
                        set_end(&mut walls[i], a, target);
                    }
                }
            }
            Node::Tee((id, a), h) => {
                let (Some(i), Some(j)) = (idx(walls, *id), idx(walls, *h)) else { continue };
                let (w, host) = (walls[i].clone(), walls[j].clone());
                let p = end_of(&w, *a);
                let d = w.dir();
                let (f, len) = (host.dir(), host.length());
                // Along itself onto the axis of the other wall, else onto the nearest point
                // of that axis.
                let along = cross(p, d, &host).map(|t| [p[0] + d[0] * t, p[1] + d[1] * t]);
                let u = |q: [f32; 2]| (q[0] - host.a[0]) * f[0] + (q[1] - host.a[1]) * f[1];
                let to = along.filter(|&q| (0.0..=len).contains(&u(q))).unwrap_or_else(|| {
                    let k = u(p).clamp(0.0, len);
                    [host.a[0] + f[0] * k, host.a[1] + f[1] * k]
                });
                set_end(&mut walls[i], *a, to);
            }
        }
    }
}

/// The T-joints of `nodes` on a wall in line with wall `w` (`in_line`) whose end meets an
/// end of `w`, made corners with that end of `w` (R19.11: a wall across ending on the face
/// of `w` where `w` was split from the wall beside it was noted as standing on the piece
/// beside it, and came loose when `w` was moved alone).
pub(crate) fn tees_onto(nodes: &mut [Node], walls: &[BuildingWall], w: &BuildingWall, in_line: impl Fn(&BuildingWall) -> bool) {
    let get = |id: u64| walls.iter().find(|o| o.id == id);
    for node in nodes.iter_mut() {
        let Node::Tee((x, e), h) = *node else { continue };
        let (Some(xw), Some(host)) = (get(x), get(h)) else { continue };
        let (d, f) = (xw.dir(), w.dir());
        if x == w.id || !in_line(host) || (d[0] * f[0] + d[1] * f[1]).abs() > 0.5 {
            continue;
        }
        let p = end_of(xw, e);
        if let Some(wa) = [true, false].into_iter().find(|&wa| meet(w, end_of(w, wa), xw, p)) {
            *node = Node::Corner(vec![(x, e), (w.id, wa)]);
        }
    }
}

/// The ends of wall `id` that reach past the axis of a wall across that passes wholly
/// through it there (a corner before, a crossing now) cut back to that axis (R20.8: the end
/// of a stretch moved along walls across stood out beyond them).
pub(crate) fn trim_overhangs(walls: &mut [BuildingWall], id: u64) {
    let Some(k) = walls.iter().position(|w| w.id == id) else { return };
    for a in [true, false] {
        let w = walls[k].clone();
        let (p, d, n) = (end_of(&w, a), w.dir(), w.left());
        let to = walls.iter().filter(|o| o.id != id).find_map(|o| {
            let f = o.dir();
            let sin = (d[0] * f[1] - d[1] * f[0]).abs();
            if sin < 0.5 {
                return None;
            }
            let t = cross(p, d, o)?;
            let inward = if a { t } else { -t };
            if inward <= 0.5 || inward > o.thickness / 2.0 / sin + 1.0 {
                return None;
            }
            let c = [p[0] + d[0] * t, p[1] + d[1] * t];
            let u = (c[0] - o.a[0]) * f[0] + (c[1] - o.a[1]) * f[1];
            let off = |q: [f32; 2]| (q[0] - c[0]) * n[0] + (q[1] - c[1]) * n[1];
            let (lo, hi) = (off(o.a).min(off(o.b)), off(o.a).max(off(o.b)));
            let through = lo < -w.thickness / 2.0 - 1.0 && hi > w.thickness / 2.0 + 1.0;
            (through && (0.0..=o.length()).contains(&u)).then_some(c)
        });
        if let Some(c) = to {
            set_end(&mut walls[k], a, c);
        }
    }
}

/// The corner of two walls whose end `dragged` was dragged to another angle made again
/// (R15.1, R20.8: both ends moved by as much, so that at the new angle the end dragged
/// stood out beyond the other wall as a spike): the end dragged stays where it is, the
/// other wall's end `other` goes onto its axis so far in that the end dragged is just at
/// the outer face of the other wall.
pub(crate) fn trim_corner(walls: &mut [BuildingWall], dragged: End, other: End) {
    let (Some(k), Some(j)) = (walls.iter().position(|w| w.id == dragged.0), walls.iter().position(|w| w.id == other.0)) else { return };
    let w = walls[k].clone();
    let d = w.dir();
    let out = if dragged.1 { [-d[0], -d[1]] } else { d };
    let e = end_of(&w, dragged.1);
    // Only where the end dragged stands out beyond the outer face of the other wall; ends
    // in one point make a corner of their own.
    let o = &walls[j];
    if dist(e, end_of(o, other.1)) <= 1.0 {
        return;
    }
    let sin = (out[0] * o.dir()[1] - out[1] * o.dir()[0]).abs();
    let Some(t) = cross(e, out, o) else { return };
    if sin < 0.2 || -t <= o.thickness / 2.0 / sin + 1.0 {
        return;
    }
    // (The angle of the other wall changes with its end: a few rounds.)
    for _ in 0..4 {
        let f = walls[j].dir();
        let sin = (out[0] * f[1] - out[1] * f[0]).abs();
        if sin < 0.2 {
            return;
        }
        let reach = walls[j].thickness / 2.0 / sin;
        if !set_end(&mut walls[j], other.1, [e[0] - out[0] * reach, e[1] - out[1] * reach]) {
            return;
        }
    }
}

/// Whether end `end` is joined to wall `to` at a node of `nodes`.
pub(crate) fn linked(nodes: &[Node], end: End, to: u64) -> bool {
    nodes.iter().any(|n| match n {
        Node::Corner(ends) => ends.contains(&end) && ends.iter().any(|e| e.0 == to),
        Node::Tee(e, h) => *e == end && *h == to,
    })
}

/// How many ends of walls `walls` meet no other wall (neither its ends nor its footprint),
/// those of wall `but` not counted.
pub(crate) fn loose_ends(walls: &[BuildingWall], but: Option<u64>) -> usize {
    walls
        .iter()
        .filter(|w| Some(w.id) != but)
        .flat_map(|w| [w.a, w.b].map(|p| (w, p)))
        .filter(|&(w, p)| !walls.iter().any(|o| o.id != w.id && (o.contains(p, -1.0) || [o.a, o.b].iter().any(|&q| meet(w, p, o, q)))))
        .count()
}

/// The ends of `walls` that stand out from every other wall: farther from each than half
/// their two thicknesses (R15.1, R20.8: a spike beyond a corner, a wall come off).
pub(crate) fn spikes(walls: &[BuildingWall]) -> usize {
    let seg = |q: [f32; 2], w: &BuildingWall| {
        let (d, l) = (w.dir(), w.length());
        let t = ((q[0] - w.a[0]) * d[0] + (q[1] - w.a[1]) * d[1]).clamp(0.0, l);
        dist(q, [w.a[0] + d[0] * t, w.a[1] + d[1] * t])
    };
    let solid = |w: &&BuildingWall| !w.bound && !w.fence;
    walls
        .iter()
        .filter(solid)
        .flat_map(|w| [w.a, w.b].map(|p| (w, p)))
        .filter(|&(w, p)| !walls.iter().filter(solid).any(|o| o.id != w.id && seg(p, o) <= (o.thickness + w.thickness) / 2.0 + 1.0))
        .count()
}

/// Whether every node of `before` still holds in `walls`.
pub(crate) fn joined(before: &[Node], walls: &[BuildingWall]) -> bool {
    before.iter().all(|n| holds(walls, n))
}

/// The point of space `s` with walls `walls`: its own where it is still in a closed area
/// inside where the space was, else the nearest such point inside its old outline; `None`
/// where there is none (or the space has no point). A new point is none in the area of
/// another of `spaces` (by its point).
/// A point inside an outline and on none of the walls: its middle if that is one, else the
/// one of a grid over it nearest the middle.
pub(crate) fn inner_point(outline: &[[f32; 2]], walls: &[BuildingWall]) -> Option<[f32; 2]> {
    if outline.len() < 3 {
        return None;
    }
    let (lo, hi) = crate::panel::bounds(outline);
    let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let free = |p: [f32; 2]| crate::panel::inside_outline(outline, p) && !walls.iter().any(|w| w.contains(p, -1.0));
    if free(mid) {
        return Some(mid);
    }
    let mut tries: Vec<[f32; 2]> = (1..16)
        .flat_map(|i| (1..16).map(move |k| [lo[0] + (hi[0] - lo[0]) * i as f32 / 16.0, lo[1] + (hi[1] - lo[1]) * k as f32 / 16.0]))
        .filter(|&p| free(p))
        .collect();
    tries.sort_by(|a, b| dist(*a, mid).total_cmp(&dist(*b, mid)));
    tries.first().copied()
}

pub(crate) fn seed_after(s: &Space, spaces: &[Space], walls: &[BuildingWall]) -> Option<[f32; 2]> {
    let old = &s.outline;
    // An area made without a point (taken over from a room drawn alone, R20.5): one inside
    // its outline, away from the walls.
    let q = s.seed.or_else(|| inner_point(old, walls))?;
    let within = |p: [f32; 2]| old.len() < 3 || crate::panel::inside_outline(old, p);
    let own = |p: [f32; 2]| {
        area_at(walls, p).is_ok_and(|a| !spaces.iter().any(|o| o.id != s.id && o.seed.is_some_and(|r| crate::panel::inside_outline(&a, r))))
    };
    if old.len() < 3 {
        return (area_at(walls, q).is_ok()).then_some(q);
    }
    let (lo, hi) = crate::panel::bounds(old);
    // Its own point stays where its area has no other room, or takes in nearly all of where
    // the room was (a wall between it and another one gone: one room); not where a wall
    // moved over it took the point into the room beside it.
    if within(q) {
        if let Ok(a) = area_at(walls, q) {
            let samples: Vec<[f32; 2]> = (1..10)
                .flat_map(|i| (1..10).map(move |k| [lo[0] + (hi[0] - lo[0]) * i as f32 / 10.0, lo[1] + (hi[1] - lo[1]) * k as f32 / 10.0]))
                .filter(|&p| within(p) && !walls.iter().any(|w| w.contains(p, -1.0)))
                .collect();
            let kept = samples.iter().filter(|&&p| crate::panel::inside_outline(&a, p)).count();
            if own(q) || kept * 10 >= samples.len() * 9 {
                return Some(q);
            }
        }
    }
    let mut tries: Vec<[f32; 2]> = (1..16)
        .flat_map(|i| (1..16).map(move |k| [lo[0] + (hi[0] - lo[0]) * i as f32 / 16.0, lo[1] + (hi[1] - lo[1]) * k as f32 / 16.0]))
        .filter(|&p| within(p) && !walls.iter().any(|w| w.contains(p, -1.0)))
        .collect();
    tries.sort_by(|a, b| dist(*a, q).total_cmp(&dist(*b, q)));
    tries.into_iter().find(|&p| own(p))
}

/// Whether the rooms of `spaces` closed by walls `before` are closed by walls `after` too.
pub(crate) fn rooms_closed(spaces: &[Space], before: &[BuildingWall], after: &[BuildingWall]) -> bool {
    let closed: Vec<&Space> = spaces.iter().filter(|s| s.seed.is_some_and(|q| area_at(before, q).is_ok())).collect();
    let mut areas: Vec<Vec<[f32; 2]>> = Vec::new();
    for s in &closed {
        match seed_after(s, spaces, after) {
            // Rooms apart before stay apart (moving walls and corners joins none; R15.1).
            Some(q) => {
                if areas.iter().any(|a| crate::panel::inside_outline(a, q)) {
                    return false;
                }
                let Ok(a) = area_at(after, q) else { return false };
                // Nor is one squeezed to a sliver: none goes under a square metre (or
                // under what it was, if smaller).
                let was = s.seed.and_then(|p| area_at(before, p).ok()).map_or(0.0, |b| polygon_area(&b));
                if polygon_area(&a) < was.min(1.0e6) * 0.99 {
                    return false;
                }
                areas.push(a);
            }
            None => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests;
