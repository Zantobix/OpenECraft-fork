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

/// The anchor points of the walls of a level: every end of a wall, once.
pub fn anchors(walls: &[BuildingWall]) -> Vec<[f32; 2]> {
    let mut out: Vec<[f32; 2]> = Vec::new();
    for w in walls {
        for q in [w.a, w.b] {
            if !out.iter().any(|&o| same(o, q)) {
                out.push(q);
            }
        }
    }
    out
}

/// Moves anchor point `at` of the walls of level `level` to `to`: every wall ending there
/// gets that end there (its other end stays). Refused where a wall would get shorter than
/// [`MIN_WALL`] or a door or window would come beyond its end. Gives how many walls moved.
pub fn move_anchor(prj: &mut Project, level: u64, at: [f32; 2], to: [f32; 2]) -> Result<usize, String> {
    let lv = level_of(prj, level)?;
    let mut walls = lv.walls.clone();
    let mut n = 0;
    for w in walls.iter_mut() {
        let before = w.clone();
        if same(w.a, at) {
            w.a = to;
        } else if same(w.b, at) {
            w.b = to;
        } else {
            continue;
        }
        n += 1;
        check_wall(w.a, w.b, w.thickness)?;
        // The openings keep their place in the building along the wall.
        if same(before.a, at) {
            let d = w.dir();
            let shift = (before.a[0] - w.a[0]) * d[0] + (before.a[1] - w.a[1]) * d[1];
            for o in &mut w.openings {
                o.at += shift;
            }
        }
        let len = w.length();
        if let Some(o) = w.openings.iter().find(|o| o.at < -0.5 || o.at + o.width > len + 0.5) {
            return Err(tr_fmt!("Opening {} would be beyond the end of the wall", o.id));
        }
    }
    if n == 0 {
        return Err(tr("No wall ends there").to_string());
    }
    tidy(&mut walls);
    level_mut(prj, level)?.walls = walls;
    sync(prj, level)?;
    Ok(n)
}

/// Removes anchor point `at` where exactly two walls meet: they become one wall from the
/// far end of the one to the far end of the other, with the thickness of the first and
/// the doors and windows of both where they still fit.
pub fn remove_anchor(prj: &mut Project, level: u64, at: [f32; 2]) -> Result<u64, String> {
    let lv = level_of(prj, level)?;
    let meeting: Vec<&BuildingWall> = lv.walls.iter().filter(|w| same(w.a, at) || same(w.b, at)).collect();
    if meeting.len() != 2 {
        return Err(tr("Only a point where two walls meet can be removed").to_string());
    }
    let far = |w: &BuildingWall| if same(w.a, at) { w.b } else { w.a };
    let (a, b) = (far(meeting[0]), far(meeting[1]));
    check_wall(a, b, meeting[0].thickness)?;
    let mut merged = BuildingWall { id: meeting[0].id, a, b, thickness: meeting[0].thickness, openings: Vec::new(), apart: false };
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

/// Adds a garden fence to level `level` from `a` to `b` (its axis): gives its id.
pub fn add_fence(prj: &mut Project, level: u64, a: [f32; 2], b: [f32; 2]) -> Result<u64, String> {
    check_wall(a, b, FENCE)?;
    level_of(prj, level)?;
    let id = prj.new_id();
    level_mut(prj, level)?.fences.push(BuildingWall { id, a, b, thickness: FENCE, openings: Vec::new(), apart: false });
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

#[cfg(test)]
mod tests;
