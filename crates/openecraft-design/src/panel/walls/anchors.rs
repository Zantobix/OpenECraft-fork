//! The walls of a level as paths drawn with the pen tool (R13.3): their corners are the
//! anchor points of the paths, moved and removed like those of a vector drawing; fences
//! are paths of their own that bound no room.

use super::*;

/// Thickness of a garden fence, mm.
pub const FENCE: f32 = 50.0;
/// Height of a garden fence above the ground, mm.
pub const FENCE_HEIGHT: f32 = 1200.0;

/// Two points closer than this (mm) are the same anchor point.
const SAME: f32 = 1.0;

fn same(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= SAME
}

/// Two ends of walls that make one corner: as near as the walls are thick, as where a wall
/// ends at the outer face of the other.
fn joined(walls: &[BuildingWall], (i, p): (usize, [f32; 2]), (j, q): (usize, [f32; 2])) -> bool {
    i != j && (p[0] - q[0]).hypot(p[1] - q[1]) <= walls[i].thickness.hypot(walls[j].thickness) / 2.0 + SAME
}

/// The ends of the walls (index, `true` for end `a`) that make the corner at `at`: the end
/// nearest to it within [`SAME`] and those joined to that.
fn corner(walls: &[BuildingWall], at: [f32; 2]) -> Vec<(usize, bool)> {
    let ends = || walls.iter().enumerate().flat_map(|(i, w)| [(i, true, w.a), (i, false, w.b)]);
    let dist = |q: [f32; 2]| (q[0] - at[0]).hypot(q[1] - at[1]);
    let Some((i, ia, p)) = ends().filter(|e| same(e.2, at)).min_by(|x, y| dist(x.2).total_cmp(&dist(y.2))) else {
        return Vec::new();
    };
    let mut out = vec![(i, ia)];
    // (Not an end at the other end of a short wall there: nearer to that than to this, R15.1.)
    let nearer = |j: usize, q: [f32; 2]| ends().any(|(k, _, r)| k != j && !same(r, p) && (r[0] - q[0]).hypot(r[1] - q[1]) < (p[0] - q[0]).hypot(p[1] - q[1]) - SAME);
    for (j, ja, q) in ends() {
        if joined(walls, (i, p), (j, q)) && !out.iter().any(|o| o.0 == j) && !nearer(j, q) {
            out.push((j, ja));
        }
    }
    out
}

/// The angle at corner `at` where exactly two walls meet (R20.1: shown while the corner is
/// dragged): the point their axes cross and the direction of each wall away from it, in
/// radians; `None` at a free end or where more walls meet. The ends need not be one point,
/// as where a wall ends at the outer face of the other.
pub fn corner_angle(walls: &[BuildingWall], at: [f32; 2]) -> Option<([f32; 2], f32, f32)> {
    // The corner of the end nearest to `at`, else the two walls ending nearest to it: walls
    // ending at the face of another are trimmed to it again after the corner moved, so their
    // ends leave the point moved to and may lie farther apart than at a right angle.
    let reach = walls.iter().map(|w| w.thickness).fold(0.0, f32::max) * 1.5;
    let dist = |q: [f32; 2]| (q[0] - at[0]).hypot(q[1] - at[1]);
    let mut ends: Vec<(f32, usize, bool)> = walls.iter().enumerate().flat_map(|(i, w)| [(dist(w.a), i, true), (dist(w.b), i, false)]).filter(|e| e.0 <= reach).collect();
    ends.sort_by(|x, y| x.0.total_cmp(&y.0));
    let (_, i, ia) = *ends.first()?;
    let own = corner(walls, if ia { walls[i].a } else { walls[i].b });
    let (j, ja) = match own[..] {
        [_, other] => other,
        [_] => ends.iter().find(|e| e.1 != i).map(|e| (e.1, e.2))?,
        _ => return None,
    };
    let (u, v) = (&walls[i], &walls[j]);
    let (pu, fu) = if ia { (u.a, u.b) } else { (u.b, u.a) };
    let (pv, fv) = if ja { (v.a, v.b) } else { (v.b, v.a) };
    let (du, dv) = ([fu[0] - pu[0], fu[1] - pu[1]], [fv[0] - pv[0], fv[1] - pv[1]]);
    let cross = du[0] * dv[1] - du[1] * dv[0];
    // Where the axes cross (in line: at the end dragged).
    let c = if cross.abs() < 1e-6 * du[0].hypot(du[1]) * dv[0].hypot(dv[1]) {
        pu
    } else {
        let t = ((pv[0] - pu[0]) * dv[1] - (pv[1] - pu[1]) * dv[0]) / cross;
        [pu[0] + du[0] * t, pu[1] + du[1] * t]
    };
    Some((c, (fu[1] - c[1]).atan2(fu[0] - c[0]), (fv[1] - c[1]).atan2(fv[0] - c[0])))
}

/// The anchor points of the walls of a level: one end of every corner (the ends of walls
/// meeting there count once, R13.4), every free end.
pub fn anchors(walls: &[BuildingWall]) -> Vec<[f32; 2]> {
    let mut out: Vec<[f32; 2]> = Vec::new();
    let mut seen: Vec<(usize, bool)> = Vec::new();
    for (i, w) in walls.iter().enumerate() {
        for (ia, q) in [(true, w.a), (false, w.b)] {
            if !seen.contains(&(i, ia)) {
                seen.extend(corner(walls, q));
                out.push(q);
            }
        }
    }
    out
}

/// Moves anchor point `at` of the walls of level `level` to `to`: every wall ending at that
/// corner gets that end moved by as much (its other end stays). Refused where a wall would
/// get shorter than [`MIN_WALL`] or a door or window would come beyond its end. Gives how
/// many walls moved.
pub fn move_anchor(prj: &mut Project, level: u64, at: [f32; 2], to: [f32; 2]) -> Result<usize, String> {
    let lv = level_of(prj, level)?;
    let ends = corner(&lv.walls, at);
    if ends.is_empty() {
        return Err(tr("No wall ends there").to_string());
    }
    let off = [to[0] - at[0], to[1] - at[1]];
    let walls = match anchor_moved(&lv.walls, &lv.spaces, &ends, off) {
        Ok(w) => w,
        Err(e) => {
            // As far as the walls stay joined and the rooms closed (R15.1), when that is
            // a step at all.
            let (mut ok, mut bad) = (0.0f32, 1.0f32);
            for _ in 0..20 {
                let mid = (ok + bad) / 2.0;
                if anchor_moved(&lv.walls, &lv.spaces, &ends, [off[0] * mid, off[1] * mid]).is_ok() {
                    ok = mid;
                } else {
                    bad = mid;
                }
            }
            if ok * off[0].hypot(off[1]) < 1.0 {
                return Err(e);
            }
            anchor_moved(&lv.walls, &lv.spaces, &ends, [off[0] * ok, off[1] * ok])?
        }
    };
    level_mut(prj, level)?.walls = walls;
    sync(prj, level)?;
    Ok(ends.len())
}

/// The walls `before` with the ends `ends` of a corner moved by `off` ([`move_anchor`]),
/// tidied; refused where a wall would get too short, a door or window would come beyond
/// the end of its wall, the walls would come apart or a room of `spaces` would open.
fn anchor_moved(before: &[BuildingWall], spaces: &[Space], ends: &[(usize, bool)], off: [f32; 2]) -> Result<Vec<BuildingWall>, String> {
    let joints = nodes::nodes(before);
    let mut walls = before.to_vec();
    let mut moved = Vec::new();
    for &(i, end_a) in ends {
        let w = &mut walls[i];
        let before = w.clone();
        moved.push((before.clone(), i));
        let q = if end_a { &mut w.a } else { &mut w.b };
        *q = [q[0] + off[0], q[1] + off[1]];
        check_wall(w.a, w.b, w.thickness)?;
        // The openings keep their place in the building along the wall.
        if end_a {
            let d = w.dir();
            let shift = (before.a[0] - w.a[0]) * d[0] + (before.a[1] - w.a[1]) * d[1];
            for o in &mut w.openings {
                o.at += shift;
            }
        }
        let len = w.length();
        // (The glass of a window front is fitted to its new length afterwards, R20.2.)
        if let Some(o) = w.openings.iter().find(|o| !w.glass && (o.at < -0.5 || o.at + o.width > len + 0.5)) {
            return Err(tr_fmt!("Opening {} would be beyond the end of the wall", o.id));
        }
    }
    // A corner of two walls at a new angle made again, before the walls ending at them
    // follow (R15.1, R20.8).
    if let [(i, a), (k, b)] = ends[..] {
        let (dragged, other) = ((walls[i].id, a), (walls[k].id, b));
        nodes::trim_corner(&mut walls, dragged, other);
    }
    // The walls ending at the moved ones (T-joints) slide along themselves onto their new
    // axes, so that the rooms stay closed.
    let ids: Vec<u64> = moved.iter().map(|m| m.0.id).collect();
    let mut rest: Vec<BuildingWall> = walls.iter().filter(|w| !ids.contains(&w.id)).cloned().collect();
    for (before, i) in &moved {
        follow_axis(&mut rest, before, walls[*i].a, walls[*i].b, &joints);
    }
    for r in rest {
        if let Some(w) = walls.iter_mut().find(|w| w.id == r.id) {
            *w = r;
        }
    }
    let pinned: Vec<(u64, bool)> = ends.iter().map(|&(i, a)| (walls[i].id, a)).collect();
    nodes::rejoin(&joints, &mut walls, &pinned);
    if !nodes::joined(&joints, &walls) || !nodes::rooms_closed(spaces, before, &walls) {
        return Err(tr("The walls would come apart there").to_string());
    }
    for w in &walls {
        check_wall(w.a, w.b, w.thickness)?;
    }
    tidy(&mut walls);
    if nodes::loose_ends(&walls, None) > nodes::loose_ends(before, None) || nodes::spikes(&walls) > nodes::spikes(before) || !nodes::rooms_closed(spaces, before, &walls) {
        return Err(tr("The walls would come apart there").to_string());
    }
    Ok(walls)
}

/// Removes anchor point `at` where exactly two walls meet: they become one wall from the
/// far end of the one to the far end of the other, with the thickness of the first and
/// the doors and windows of both where they still fit.
pub fn remove_anchor(prj: &mut Project, level: u64, at: [f32; 2]) -> Result<u64, String> {
    let lv = level_of(prj, level)?;
    let ends = corner(&lv.walls, at);
    if ends.len() != 2 {
        return Err(tr("Only a point where two walls meet can be removed").to_string());
    }
    let meeting: Vec<&BuildingWall> = ends.iter().map(|e| &lv.walls[e.0]).collect();
    let far = |(i, end_a): (usize, bool)| if end_a { lv.walls[i].b } else { lv.walls[i].a };
    let (a, b) = (far(ends[0]), far(ends[1]));
    check_wall(a, b, meeting[0].thickness)?;
    let mut merged = BuildingWall { id: meeting[0].id, a, b, thickness: meeting[0].thickness, openings: Vec::new(), apart: false, facade: meeting[0].facade, bound: meeting[0].bound, glass: meeting[0].glass, fence: meeting[0].fence };
    let (d, len) = (merged.dir(), merged.length());
    for w in &meeting {
        for o in &w.openings {
            let mid = w.at(o.at + o.width / 2.0, 0.0);
            let u = (mid[0] - a[0]) * d[0] + (mid[1] - a[1]) * d[1] - o.width / 2.0;
            if u >= 0.0 && u + o.width <= len {
                // The side it opens to, seen along the new wall.
                let wd = w.dir();
                let left = if wd[0] * d[0] + wd[1] * d[1] >= 0.0 { o.left } else { !o.left };
                merged.openings.push(WallOpening { at: u, left, ..o.clone() });
            }
        }
    }
    let ids = [meeting[0].id, meeting[1].id];
    let lv = level_mut(prj, level)?;
    lv.walls.retain(|w| !ids.contains(&w.id));
    lv.walls.push(merged);
    tidy(&mut lv.walls);
    sync(prj, level)?;
    Ok(ids[0])
}

/// Adds an anchor point to the wall of level `level` at point `at` (R15.6): the wall becomes
/// two in line, kept apart, that meet there, so that the point can be dragged. A door or
/// window over the point refuses it. Gives the id of the new wall (the second piece).
pub fn add_anchor(prj: &mut Project, level: u64, at: [f32; 2]) -> Result<u64, String> {
    let lv = level_of(prj, level)?;
    let w = lv.walls.iter().find(|w| w.contains(at, 0.0)).ok_or_else(|| tr("There is no wall at this point").to_string())?.clone();
    let d = w.dir();
    let u = (at[0] - w.a[0]) * d[0] + (at[1] - w.a[1]) * d[1];
    if u < MIN_WALL || u > w.length() - MIN_WALL {
        return Err(tr("The point is too near the end of the wall").to_string());
    }
    if w.openings.iter().any(|o| o.at < u && u < o.at + o.width) {
        return Err(tr("A door or window lies at this point").to_string());
    }
    let id = prj.new_id();
    let p = w.at(u, 0.0);
    let first = BuildingWall { id: w.id, a: w.a, b: p, thickness: w.thickness, facade: w.facade, bound: w.bound, glass: w.glass, fence: w.fence, openings: w.openings.iter().filter(|o| o.at < u).cloned().collect(), apart: true };
    let second = BuildingWall { id, a: p, b: w.b, thickness: w.thickness, facade: w.facade, bound: w.bound, glass: w.glass, fence: w.fence, openings: w.openings.iter().filter(|o| o.at >= u).map(|o| WallOpening { at: o.at - u, ..o.clone() }).collect(), apart: true };
    let lv = level_mut(prj, level)?;
    lv.walls.retain(|x| x.id != w.id);
    lv.walls.extend([first, second]);
    sync(prj, level)?;
    Ok(id)
}

/// Adds a garden fence to level `level` from `a` to `b` (its axis): gives its id.
pub fn add_fence(prj: &mut Project, level: u64, a: [f32; 2], b: [f32; 2]) -> Result<u64, String> {
    check_wall(a, b, FENCE)?;
    level_of(prj, level)?;
    let id = prj.new_id();
    level_mut(prj, level)?.fences.push(BuildingWall { id, a, b, thickness: FENCE, openings: Vec::new(), apart: false, facade: 0.0, bound: false, glass: false, fence: false });
    Ok(id)
}

/// Removes fence `id` of level `level`.
pub fn remove_fence(prj: &mut Project, level: u64, id: u64) -> Result<(), String> {
    let lv = level_mut(prj, level)?;
    let n = lv.fences.len();
    lv.fences.retain(|f| f.id != id);
    if lv.fences.len() == n {
        return Err(tr_fmt!("No fence {}", id));
    }
    Ok(())
}

/// The ends of the garden fences of a level (each place once): the anchor points of
/// their paths, dragged like those of the walls (R16.27).
pub fn fence_points(fences: &[BuildingWall]) -> Vec<[f32; 2]> {
    let mut out: Vec<[f32; 2]> = Vec::new();
    for q in fences.iter().flat_map(|f| [f.a, f.b]) {
        if !out.iter().any(|o| same(*o, q)) {
            out.push(q);
        }
    }
    out
}

/// Moves the ends of the garden fences of level `level` at `at` to `to` (R16.27): the
/// fences of a path meeting there go along. Gives how many ends moved.
pub fn move_fence_point(prj: &mut Project, level: u64, at: [f32; 2], to: [f32; 2]) -> Result<usize, String> {
    let lv = level_of(prj, level)?;
    let mut fences = lv.fences.clone();
    let mut moved = 0;
    for f in &mut fences {
        for e in [&mut f.a, &mut f.b] {
            if same(*e, at) {
                *e = to;
                moved += 1;
            }
        }
    }
    if moved == 0 {
        return Err(tr("No fence ends there").to_string());
    }
    for f in fences.iter().filter(|f| same(f.a, to) || same(f.b, to)) {
        check_wall(f.a, f.b, FENCE)?;
    }
    level_mut(prj, level)?.fences = fences;
    Ok(moved)
}

/// Makes wall `id` of level `level` a garden fence along the same axis (R15.6: the kind of
/// a drawn path changed); its doors and windows go. Gives the id of the fence.
pub fn wall_to_fence(prj: &mut Project, level: u64, id: u64) -> Result<u64, String> {
    let w = level_of(prj, level)?.walls.iter().find(|w| w.id == id).ok_or_else(|| tr_fmt!("No wall {}", id))?.clone();
    let lv = level_mut(prj, level)?;
    lv.walls.retain(|x| x.id != id);
    lv.fences.push(BuildingWall { id, a: w.a, b: w.b, thickness: FENCE, openings: Vec::new(), apart: false, facade: 0.0, bound: false, glass: false, fence: false });
    sync(prj, level)?;
    Ok(id)
}

/// Makes fence `id` of level `level` a wall `thickness` thick along the same axis (R15.6).
pub fn fence_to_wall(prj: &mut Project, level: u64, id: u64, thickness: f32) -> Result<u64, String> {
    let f = level_of(prj, level)?.fences.iter().find(|f| f.id == id).ok_or_else(|| tr_fmt!("No fence {}", id))?.clone();
    check_wall(f.a, f.b, thickness)?;
    let lv = level_mut(prj, level)?;
    lv.fences.retain(|x| x.id != id);
    lv.walls.push(BuildingWall { id, a: f.a, b: f.b, thickness, openings: Vec::new(), apart: false, facade: 0.0, bound: false, glass: false, fence: false });
    tidy(&mut lv.walls);
    sync(prj, level)?;
    Ok(id)
}

#[cfg(test)]
mod tests;

