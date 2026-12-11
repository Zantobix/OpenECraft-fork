//! Buildings drawn from walls: a level has walls (an axis at any angle in the building's
//! floor plan with a thickness of its own) with their doors, windows, penetrations and
//! building entries, and spaces – rooms and outdoor areas as areas of the floor plan with
//! their location identifier, found from the walls round a point or drawn as a polygon.
//!
//! A door belongs to its wall: a wall between two rooms is one wall of both, its door is
//! there once. The rooms of a level with walls are made of its spaces ([`sync`]): each
//! space is a room ([`EnclosureKind::Room`], `space` its id) with the outline of the
//! space, and every opening of a wall on its boundary is a cutout of the room's wall
//! there (derived, `class` `wall_opening:<id>`), so that the 3D view, the routing, the
//! checks and the installation keep working on rooms. [`walls_from_rooms`] turns the
//! rooms of a level with outlines of their own into walls and spaces.

use super::buildings::{find_level, room_height_on, rooms_on, set_room_level};
use super::rooms::{DOOR_SIZE, ENTRY_SILL, ENTRY_SIZE, MIN_WALL, PENETRATION_SIZE, PENETRATION_TOP, WINDOW_SILL, WINDOW_SIZE};
use super::{bounds, normalize_outline, outline, walls as room_walls, Enclosure, EnclosureKind, Face, ItemKind, Opening, PanelItem, SitePlace, Swing};
use crate::model::panel::{BuildingWall, Level, Space, WallOpening};
use crate::model::Project;
use openecraft_i18n::{tr, tr_fmt};

pub mod anchors;
pub mod grounds;
mod nodes;
pub use anchors::{add_anchor, add_fence, anchors, corner_angle, fence_points, fence_to_wall, move_anchor, move_fence_point, remove_anchor, remove_fence, wall_to_fence, FENCE, FENCE_HEIGHT};

/// Thickness of a new outer wall and of a new inner wall, mm.
pub const OUTER_WALL: f32 = 365.0;
/// The side of a new pillar, mm (R15.8).
pub const PILLAR: f32 = 300.0;
pub const INNER_WALL: f32 = 115.0;
/// Thickest wall, mm.
pub const MAX_THICKNESS: f32 = 1000.0;
/// Widest space between two rooms that [`walls_from_rooms`] makes one wall of both, mm.
pub const SHARED_MAX: f32 = 500.0;
/// Prefix of the class of the cutouts of a room made from the openings of its walls.
const DERIVED: &str = "wall_opening:";

/// The level `id` of a building, to change.
fn level_mut(prj: &mut Project, id: u64) -> Result<&mut Level, String> {
    let (bi, li) = find_level(&prj.layout, id).ok_or_else(|| tr("No such level").to_string())?;
    Ok(&mut prj.layout.buildings[bi].levels[li])
}

fn level_of(prj: &Project, id: u64) -> Result<&Level, String> {
    let (bi, li) = find_level(&prj.layout, id).ok_or_else(|| tr("No such level").to_string())?;
    Ok(&prj.layout.buildings[bi].levels[li])
}

/// Checks a wall: at least [`MIN_WALL`] long, 10 mm to [`MAX_THICKNESS`]
/// thick.
fn check_wall(a: [f32; 2], b: [f32; 2], thickness: f32) -> Result<(), String> {
    // (At any angle, R7.6.)
    if (b[0] - a[0]).hypot(b[1] - a[1]) < MIN_WALL - 0.01 {
        return Err(tr_fmt!("Walls are at least {} mm long", MIN_WALL));
    }
    if !(10.0..=MAX_THICKNESS).contains(&thickness) {
        return Err(tr_fmt!("Walls are 10 to {} mm thick", MAX_THICKNESS));
    }
    Ok(())
}

/// Whether a wall from `a` to `b`, `thickness` mm thick, would reach into a door or window
/// of `walls` (R16.26): into its gap or up to its face there.
fn into_opening(walls: &[BuildingWall], a: [f32; 2], b: [f32; 2], thickness: f32) -> bool {
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    let steps = (len / 20.0).ceil().max(1.0) as usize;
    walls.iter().filter(|o| !o.openings.is_empty()).any(|o| {
        let (d, n) = (o.dir(), o.left());
        (0..=steps).any(|k| {
            let t = k as f32 / steps as f32;
            let q = [a[0] + (b[0] - a[0]) * t - o.a[0], a[1] + (b[1] - a[1]) * t - o.a[1]];
            let (u, v) = (q[0] * d[0] + q[1] * d[1], q[0] * n[0] + q[1] * n[1]);
            // (The glass of a window front gives way at its ends to a wall joining it there,
            // R17.6.)
            let end = if o.glass { thickness } else { 0.0 };
            v.abs() < o.thickness / 2.0 + 1.0 && o.openings.iter().any(|op| u > op.at + end - thickness / 2.0 + 1.0 && u < op.at + op.width - end + thickness / 2.0 - 1.0)
        })
    })
}

/// Adds a wall to level `level`: its axis from `a` to `b` (building floor plan, mm),
/// `thickness` mm thick; the rooms of the level follow. Gives its id. Never into a door
/// or window.
pub fn add_wall(prj: &mut Project, level: u64, a: [f32; 2], b: [f32; 2], thickness: f32) -> Result<u64, String> {
    add_path(prj, level, a, b, thickness, false)
}

/// How thick a room boundary is drawn and counted where it closes a room, mm.
pub const BOUND: f32 = 10.0;
/// Width and height of a new gate in a garden fence, mm (R18.11).
pub const GATE_SIZE: (f32, f32) = (1000.0, 1200.0);

/// Adds a room boundary to level `level` from `a` to `b` (R16.10): no wall, a line that
/// closes a room with the walls (the open side of a shelter). Gives its id.
pub fn add_bound(prj: &mut Project, level: u64, a: [f32; 2], b: [f32; 2]) -> Result<u64, String> {
    add_path(prj, level, a, b, BOUND, true)
}

/// Adds a window front (R17.6) to level `level` from `a` to `b`, `thickness` mm thick:
/// glass from end to end ([`set_wall_kind`]). Gives its id.
pub fn add_window_front(prj: &mut Project, level: u64, a: [f32; 2], b: [f32; 2], thickness: f32) -> Result<u64, String> {
    add_path_of(prj, level, a, b, thickness, WallKind::WindowFront)
}

/// Adds a garden fence to level `level` from `a` to `b` that closes in an area like a room
/// boundary (R17.12: a path of the grounds). Gives its id.
pub fn add_fence_path(prj: &mut Project, level: u64, a: [f32; 2], b: [f32; 2]) -> Result<u64, String> {
    add_path_of(prj, level, a, b, FENCE, WallKind::Fence)
}

/// [`add_wall`], or [`add_bound`] with `bound`.
fn add_path(prj: &mut Project, level: u64, a: [f32; 2], b: [f32; 2], thickness: f32, bound: bool) -> Result<u64, String> {
    add_path_of(prj, level, a, b, thickness, if bound { WallKind::Bound } else { WallKind::Wall })
}

/// A path of kind `kind` added to level `level`.
fn add_path_of(prj: &mut Project, level: u64, a: [f32; 2], b: [f32; 2], thickness: f32, kind: WallKind) -> Result<u64, String> {
    let (bound, glass, fence) = (matches!(kind, WallKind::Bound | WallKind::Fence), kind == WallKind::WindowFront, kind == WallKind::Fence);
    check_wall(a, b, thickness)?;
    if into_opening(&level_of(prj, level)?.walls, a, b, thickness) {
        return Err(tr("A wall cannot be placed in a door or window").to_string());
    }
    let id = prj.new_id();
    let lv = level_mut(prj, level)?;
    lv.walls.push(BuildingWall { id, a, b, thickness, openings: Vec::new(), apart: false, facade: 0.0, bound, glass, fence });
    tidy(&mut lv.walls);
    // A wall in line with one there is part of it now.
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    // (Only one along it: a wall it crosses has its middle on its axis too.)
    let len = (b[0] - a[0]).hypot(b[1] - a[1]).max(1.0);
    let dir = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
    let id = lv.walls.iter().find(|w| w.id == id || ((w.dir()[0] * dir[0] + w.dir()[1] * dir[1]).abs() > 0.99 && on_axis(w, mid))).map_or(id, |w| w.id);
    sync(prj, level)?;
    Ok(id)
}

/// Splits wall `id` of level `level` at the axes of the walls across it that end at it or
/// cross it (R8.11): one wall from junction to junction, each kept apart from the others
/// in line (not joined again), with the doors and windows of its stretch. Gives the ids
/// of the walls.
pub fn split_wall(prj: &mut Project, level: u64, id: u64) -> Result<Vec<u64>, String> {
    let lv = level_of(prj, level)?;
    let w = lv.walls.iter().find(|w| w.id == id).ok_or_else(|| tr_fmt!("No wall {}", id))?.clone();
    let spans = stretches(&lv.walls, &w);
    if spans.len() < 2 {
        return Err(tr("No wall across it to split it at").to_string());
    }
    let mut made = Vec::new();
    let mut pieces = Vec::new();
    let last = spans.len() - 1;
    for (k, &(u0, u1)) in spans.iter().enumerate() {
        let pid = if k == 0 { id } else { prj.new_id() };
        // An opening goes with the piece its middle lies in (or the next one).
        let next = spans.get(k + 1).map_or(f32::MAX, |s| s.0);
        let ops = w.openings.iter().filter(|o| { let m = o.at + o.width / 2.0; (m >= u0 || k == 0) && (m < next || k == last) }).map(|o| WallOpening { at: (o.at - u0).max(0.0), ..o.clone() }).collect();
        pieces.push(BuildingWall { id: pid, a: w.at(u0, 0.0), b: w.at(u1, 0.0), thickness: w.thickness, openings: ops, apart: true, facade: w.facade, bound: w.bound, glass: w.glass, fence: w.fence });
        made.push(pid);
    }
    let lv = level_mut(prj, level)?;
    lv.walls.retain(|x| x.id != id);
    lv.walls.extend(pieces);
    sync(prj, level)?;
    Ok(made)
}

/// The stretch of wall `id` under point `q`: from the wall across it before `q` to the
/// one after it (mm along the wall), the whole wall where none crosses it (R18.3).
pub fn stretch_at(walls: &[BuildingWall], id: u64, q: [f32; 2]) -> Option<(f32, f32)> {
    let w = walls.iter().find(|w| w.id == id)?;
    let (u, _) = along_across(w, q);
    let spans = stretches(walls, w);
    spans.iter().copied().find(|&(u0, u1)| u >= u0 - 1.0 && u <= u1 + 1.0).or_else(|| spans.into_iter().min_by(|a, b| (a.0 - u).abs().min((a.1 - u).abs()).total_cmp(&(b.0 - u).abs().min((b.1 - u).abs()))))
}

/// The stretches of wall `w` between the walls across it (mm along it): split at the axes
/// of those that end at it, and around those that cross it wholly (R8.11, R10.13).
fn stretches(walls: &[BuildingWall], w: &BuildingWall) -> Vec<(f32, f32)> {
    let id = w.id;
    let lv_walls = walls;
    let (d, n, len) = (w.dir(), w.left(), w.length());
    // Where each wall across it meets its axis: a cut there, or, where the wall crosses it
    // wholly, a gap as wide as that wall (the parts end at its faces as before they were
    // joined, R10.13).
    let mut cuts: Vec<(f32, f32)> = lv_walls
        .iter()
        .filter(|o| o.id != id && (o.dir()[0] * n[0] + o.dir()[1] * n[1]).abs() >= ACROSS)
        .filter_map(|o| {
            let od = o.dir();
            let k = od[0] * n[0] + od[1] * n[1];
            let reach = (o.thickness + w.thickness) / 2.0 + 1.0;
            let u = ((w.a[0] - o.a[0]) * n[0] + (w.a[1] - o.a[1]) * n[1]) / k;
            let p = [o.a[0] + od[0] * u, o.a[1] + od[1] * u];
            let t = (p[0] - w.a[0]) * d[0] + (p[1] - w.a[1]) * d[1];
            if t <= 1.0 || t >= len - 1.0 || u <= -reach || u >= o.length() + reach {
                return None;
            }
            let off = |q: [f32; 2]| (q[0] - w.a[0]) * n[0] + (q[1] - w.a[1]) * n[1];
            let (lo, hi) = (off(o.a).min(off(o.b)), off(o.a).max(off(o.b)));
            let crosses = lo < -w.thickness / 2.0 - 1.0 && hi > w.thickness / 2.0 + 1.0;
            let half = if crosses { o.thickness / 2.0 / k.abs() } else { 0.0 };
            // (No cut where the wall across stands at an end of this one, a corner: what
            // reaches beyond its axis there lies within it and is no stretch of its own,
            // R20.8.)
            let within = o.thickness / 2.0 / k.abs();
            (t - within > 1.0 && t + within < len - 1.0).then_some((t - half, t + half))
        })
        .collect();
    cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
    cuts.dedup_by(|a, b| (a.0 - b.0).abs() < 1.0);
    // The stretches between the cuts.
    let mut spans = Vec::new();
    let mut from = 0.0;
    for &(c0, c1) in &cuts {
        if c0 - from >= 1.0 {
            spans.push((from, c0));
        }
        from = from.max(c1);
    }
    spans.push((from, len));
    spans
}

/// Joins wall `id` of level `level` again with the walls in line with it that it touches
/// (or reaches through walls across it), undoing [`split_wall`] (R10.13). Gives how many
/// walls it joined.
pub fn join_wall(prj: &mut Project, level: u64, id: u64) -> Result<usize, String> {
    let lv = level_mut(prj, level)?;
    let before = lv.walls.len();
    let w = lv.walls.iter_mut().find(|w| w.id == id).ok_or_else(|| tr_fmt!("No wall {}", id))?;
    w.apart = false;
    tidy(&mut lv.walls);
    let joined = before - lv.walls.len();
    if let Some(w) = lv.walls.iter_mut().find(|w| w.id == id) {
        w.apart = false;
    }
    sync(prj, level)?;
    Ok(joined)
}

/// Point `q` lies on the axis of wall `w`, between its ends.
fn on_axis(w: &BuildingWall, q: [f32; 2]) -> bool {
    let (d, n) = (w.dir(), w.left());
    let rel = [q[0] - w.a[0], q[1] - w.a[1]];
    let u = rel[0] * d[0] + rel[1] * d[1];
    (rel[0] * n[0] + rel[1] * n[1]).abs() < 1.0 && u > -0.5 && u < w.length() + 0.5
}

/// Point `q` lies in a wall of `walls` but those at `skip` (half a millimetre outside
/// counts).
fn covered(q: [f32; 2], walls: &[BuildingWall], skip: &[usize]) -> bool {
    walls.iter().enumerate().any(|(k, w)| !skip.contains(&k) && w.contains(q, -0.5))
}

/// The stretch of wall `w` from `u0` to `u1` along it (its whole thickness) lies in walls of
/// `walls` but those at `skip` (R15.1: their footprints, not the rectangles round them, which
/// for a slanted wall take in the walls beside it).
fn band_covered(walls: &[BuildingWall], w: &BuildingWall, u0: f32, u1: f32, skip: &[usize]) -> bool {
    let h = w.thickness / 2.0;
    let n = (((u1 - u0) / 50.0).ceil() as usize).clamp(6, 2000);
    (0..=n).all(|i| {
        let u = u0 + 1.0 + (u1 - u0 - 2.0).max(0.0) * i as f32 / n as f32;
        (0..=6).all(|j| covered(w.at(u, -h + 1.0 + (2.0 * h - 2.0).max(0.0) * j as f32 / 6.0), walls, skip))
    })
}

/// Tidies the walls of a level: walls in line with each other, as thick and touching
/// (or with only other walls between them, at a T-joint or a crossing) become one wall
/// with the openings of both; a wall without openings lying wholly in other walls goes.
pub fn tidy(walls: &mut Vec<BuildingWall>) {
    'again: loop {
        for i in 0..walls.len() {
            for j in 0..walls.len() {
                let (wi, wj) = (&walls[i], &walls[j]);
                if i == j || (wi.apart && wj.apart) || wi.bound != wj.bound || wi.glass != wj.glass || wi.fence != wj.fence || (wi.thickness - wj.thickness).abs() > 0.5 || (wi.dir()[0] * wj.dir()[0] + wi.dir()[1] * wj.dir()[1]).abs() < 0.99 {
                    continue;
                }
                let (d, n) = (wi.dir(), wi.left());
                let u = |q: [f32; 2]| (q[0] - wi.a[0]) * d[0] + (q[1] - wi.a[1]) * d[1];
                // Both its ends on the axis of the other (R15.1: not two walls at a slight
                // angle, the corner between them would go).
                if [wj.a, wj.b].iter().any(|q| ((q[0] - wi.a[0]) * n[0] + (q[1] - wi.a[1]) * n[1]).abs() > 1.0) {
                    continue;
                }
                let (j0, j1) = (u(wj.a).min(u(wj.b)), u(wj.a).max(u(wj.b)));
                let (i0, i1) = (0.0, wi.length());
                // The stretch between both, if any, has to be in other walls.
                let (g0, g1) = if j0 >= i1 { (i1, j0) } else if j1 <= i0 { (j1, i0) } else { (0.0, 0.0) };
                if g1 - g0 > 0.5 && !band_covered(walls, wi, g0, g1, &[i, j]) {
                    continue;
                }
                let (lo, hi) = (j0.min(i0), j1.max(i1));
                let same = wj.left()[0] * n[0] + wj.left()[1] * n[1] > 0.0;
                let mut ops: Vec<WallOpening> = wi.openings.iter().map(|o| WallOpening { at: o.at - lo, ..o.clone() }).collect();
                for o in &wj.openings {
                    let (x0, x1) = (u(wj.at(o.at, 0.0)), u(wj.at(o.at + o.width, 0.0)));
                    ops.push(WallOpening { at: x0.min(x1) - lo, left: if same { o.left } else { !o.left }, ..o.clone() });
                }
                let merged = BuildingWall { id: wi.id, a: wi.at(lo, 0.0), b: wi.at(hi, 0.0), thickness: wi.thickness, openings: ops, apart: false, facade: wi.facade.max(wj.facade), bound: wi.bound, glass: wi.glass, fence: wi.fence };
                walls[i] = merged;
                walls.remove(j);
                continue 'again;
            }
        }
        // A piece lying wholly in other walls.
        for k in 0..walls.len() {
            if walls[k].openings.is_empty() && band_covered(walls, &walls[k], 0.0, walls[k].length(), &[k]) {
                walls.remove(k);
                continue 'again;
            }
        }
        break;
    }
}

/// A device on a wall of a room of level `level`: its id, where it is in the building's
/// floor plan (the middle of it on its wall) and whether it is on the outside.
fn wall_anchors(prj: &Project, level: u64) -> Vec<(u64, [f32; 2], bool, [f32; 2])> {
    let mut out = Vec::new();
    for ri in rooms_on(&prj.layout, level) {
        let e = &prj.layout.enclosures[ri];
        let Some(site) = e.site.filter(|_| e.space != 0) else { continue };
        for it in e.items.iter().filter(|i| matches!(i.kind, ItemKind::Device | ItemKind::Accessory)) {
            let outside = matches!(it.face, Face::Outside(_));
            if !matches!(it.face, Face::Wall(_) | Face::Outside(_)) {
                continue;
            }
            let Some(w) = super::side(e, it.face) else { continue };
            let (st, r) = (w.start(), w.right());
            let along = it.x + it.w / 2.0;
            let n = if outside { [-w.normal[0], -w.normal[1]] } else { w.normal };
            out.push((it.id, [st[0] + r[0] * along + site.x, st[1] + r[1] * along + site.z], outside, n));
        }
    }
    out
}

/// The devices of `anchors` back on the wall of their room nearest to where they were in
/// the building, off the doors of that wall.
fn reanchor(prj: &mut Project, level: u64, anchors: &[(u64, [f32; 2], bool, [f32; 2])]) -> Vec<u64> {
    let mut pushed = Vec::new();
    for ri in rooms_on(&prj.layout, level) {
        let e = &prj.layout.enclosures[ri];
        let Some(site) = e.site.filter(|_| e.space != 0) else { continue };
        let walls = room_walls(e);
        let doors: Vec<(Face, f32, f32)> = e.items.iter().filter(|i| i.kind == ItemKind::Cutout && i.opening == Opening::Door).map(|i| (i.face, i.x, i.x + i.w)).collect();
        let mut moves: Vec<(u64, Face, f32)> = Vec::new();
        for it in e.items.iter() {
            let Some(&(_, q, outside, _)) = anchors.iter().find(|a| a.0 == it.id) else { continue };
            let l = [q[0] - site.x, q[1] - site.z];
            let best = (0..walls.len())
                .filter_map(|n| {
                    let face = if outside { Face::Outside(n as u16) } else { Face::Wall(n as u16) };
                    // (Not onto a window front, R16.3.)
                    if super::glazed(e, face) {
                        return None;
                    }
                    let w = super::side(e, face)?;
                    let (st, r, nm) = (w.start(), w.right(), w.normal);
                    let along = ((l[0] - st[0]) * r[0] + (l[1] - st[1]) * r[1]).clamp(0.0, w.length());
                    let off = (l[0] - st[0]) * nm[0] + (l[1] - st[1]) * nm[1];
                    let gap = ((l[0] - st[0]) * r[0] + (l[1] - st[1]) * r[1] - along).abs() + off.abs();
                    Some((gap, face, along, w.length()))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, face, mut along, len)) = best else { continue };
            // Not in the gap of a door: beside it, on the nearer side.
            if let Some(&(_, d0, d1)) = doors.iter().find(|d| d.0 == face && along > d.1 - it.w / 2.0 && along < d.2 + it.w / 2.0) {
                // (The other side when the nearer one is beyond the end of the wall.)
                let (before, after) = (d0 - it.w / 2.0 - 50.0, d1 + it.w / 2.0 + 50.0);
                let fits = |a: f32| a >= it.w / 2.0 && a <= len - it.w / 2.0;
                along = if (along - d0 < d1 - along && fits(before)) || !fits(after) { before } else { after };
                pushed.push(it.id);
            }
            moves.push((it.id, face, (along - it.w / 2.0).clamp(0.0, (len - it.w).max(0.0))));
        }
        let e = &mut prj.layout.enclosures[ri];
        for (id, face, x) in moves {
            if let Some(k) = e.items.iter().position(|i| i.id == id) {
                let mut it = e.items[k].clone();
                (it.face, it.x) = (face, x);
                // Not hanging in a door or window (above or below it may stay).
                if super::off_openings(e, &mut it) {
                    pushed.push(id);
                }
                e.items[k] = it;
            }
        }
    }
    pushed
}

/// The room of the walls of level `level` (index of its enclosure) that point `q` of the
/// building's floor plan lies in.
fn room_with(prj: &Project, level: u64, q: [f32; 2]) -> Option<usize> {
    let lv = level_of(prj, level).ok()?;
    let s = lv.spaces.iter().find(|s| super::inside_outline(&s.outline, q))?;
    prj.layout.enclosures.iter().position(|e| e.is_room() && e.level == level && e.space == s.id)
}

/// The room of level `level` a device of `anchors` stands in: the one a little into the
/// room from its wall, else (its place kept from before the wall it was pushed onto) one
/// a little from it in any direction.
fn room_of_anchor(prj: &Project, level: u64, a: &(u64, [f32; 2], bool, [f32; 2])) -> Option<usize> {
    let d = std::f32::consts::FRAC_1_SQRT_2;
    std::iter::once(a.3).chain([[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0], [d, d], [d, -d], [-d, d], [-d, -d]]).find_map(|n| room_with(prj, level, [a.1[0] + n[0] * 40.0, a.1[1] + n[1] * 40.0]))
}

/// The devices of `anchors` whose place lies in another room of level `level` now (a wall
/// drawn across their room, R16.25): they go into that room, staying where they were
/// (their tags follow with `installation::retag_orphans`).
fn rehome(prj: &mut Project, level: u64, anchors: &[(u64, [f32; 2], bool, [f32; 2])]) {
    for a in anchors.iter().filter(|a| !a.2) {
        let Some(to) = room_of_anchor(prj, level, a) else { continue };
        let Some(from) = rooms_on(&prj.layout, level).into_iter().find(|&ri| prj.layout.enclosures[ri].items.iter().any(|i| i.id == a.0)) else { continue };
        if from == to {
            continue;
        }
        let Some(k) = prj.layout.enclosures[from].items.iter().position(|i| i.id == a.0) else { continue };
        let it = prj.layout.enclosures[from].items.remove(k);
        prj.layout.enclosures[to].items.push(it);
    }
}

/// Two rooms on one area (the wall between them removed or moved away): the first keeps
/// it, the devices, other items and cabinets of the other go into it (same outline, so
/// the same places), and the other goes. Their device tags are renamed by
/// `installation::retag_orphans`.
fn join_same_areas(prj: &mut Project, spaces: &mut Vec<Space>) {
    let same = |a: &Space, b: &Space| {
        let ((al, ah), (bl, bh)) = (bounds(&a.outline), bounds(&b.outline));
        (0..2).all(|k| (al[k] - bl[k]).abs() < 1.0 && (ah[k] - bh[k]).abs() < 1.0) && (polygon_area(&a.outline) - polygon_area(&b.outline)).abs() < 1.0e4
    };
    let mut joins: Vec<(u64, u64)> = Vec::new();
    for j in 0..spaces.len() {
        if let Some(i) = (0..j).find(|&i| !joins.iter().any(|x| x.1 == spaces[i].id) && same(&spaces[i], &spaces[j])) {
            joins.push((spaces[i].id, spaces[j].id));
        }
    }
    spaces.retain(|s| !joins.iter().any(|x| x.1 == s.id));
    for (keep, gone) in joins {
        let find = |id: u64| prj.layout.enclosures.iter().position(|e| e.is_room() && e.space == id);
        let (Some(k), Some(g)) = (find(keep), find(gone)) else { continue };
        let moved: Vec<PanelItem> = prj.layout.enclosures[g].items.iter().filter(|i| !i.class.starts_with(DERIVED)).cloned().collect();
        prj.layout.enclosures[k].items.extend(moved);
        prj.layout.enclosures[g].items.retain(|i| i.class.starts_with(DERIVED));
        let (kid, gid) = (prj.layout.enclosures[k].id, prj.layout.enclosures[g].id);
        for e in prj.layout.enclosures.iter_mut().filter(|e| !e.is_room() && e.room == gid) {
            e.room = kid;
        }
    }
}

/// Makes a room of every area of level `level` that its walls close in and no room
/// covers yet (named `+ROOM…`, following the walls): the rooms of the level it made.
pub fn close_areas(prj: &mut Project, level: u64) -> Result<Vec<usize>, String> {
    let mut made = Vec::new();
    // Areas no room is made of: slivers under 1 m² between walls nearly in line, and
    // those a room could not be made of (R16.24: one such stopped the others).
    let mut skipped: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut tried: Vec<[f32; 2]> = Vec::new();
    loop {
        let lv = level_of(prj, level)?;
        let free = lv
            .walls
            .iter()
            .flat_map(|w| {
                let h = w.thickness / 2.0 + 30.0;
                [0.25, 0.5, 0.75].into_iter().flat_map(move |f| [w.at(w.length() * f, h), w.at(w.length() * f, -h)])
            })
            .filter(|&q| !covered(q, &lv.walls, &[]) && !lv.spaces.iter().any(|s| super::inside_outline(&s.outline, q)) && !skipped.iter().any(|o| super::inside_outline(o, q)) && !tried.contains(&q))
            .find_map(|q| area_at(&lv.walls, q).ok().map(|o| (q, o)));
        let Some((q, area)) = free else { return Ok(made) };
        tried.push(q);
        if polygon_area(&area) < 1.0e6 {
            skipped.push(area);
            continue;
        }
        // (On the grounds an outdoor area, R17.9.)
        let open = super::buildings::is_grounds_level(&prj.layout, level);
        let name = super::free_name(&prj.layout, if open { "+OUT" } else { "+ROOM" });
        let before = prj.layout.clone();
        match add_space(prj, level, &name, Some(q), None, open) {
            Ok(ri) => made.push(ri),
            Err(_) => {
                prj.layout = before;
                skipped.push(area);
            }
        }
    }
}

/// Point `q` along wall `w` from its start and across it to the left (mm).
fn along_across(w: &BuildingWall, q: [f32; 2]) -> (f32, f32) {
    let (d, l) = (w.dir(), w.left());
    let v = [q[0] - w.a[0], q[1] - w.a[1]];
    (v[0] * d[0] + v[1] * d[1], v[0] * l[0] + v[1] * l[1])
}

/// Where the line through `a` and `b` crosses the line through `c` and `d`; `None` when
/// they run side by side.
fn crossing(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> Option<[f32; 2]> {
    let (r, s) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
    let den = r[0] * s[1] - r[1] * s[0];
    if den.abs() < 1e-3 * r[0].hypot(r[1]) * s[0].hypot(s[1]) {
        return None;
    }
    let t = ((c[0] - a[0]) * s[1] - (c[1] - a[1]) * s[0]) / den;
    Some([a[0] + t * r[0], a[1] + t * r[1]])
}

/// Changes a wall of level `level` (`None` keeps a value) or removes it with its doors
/// and windows; the rooms of the level follow.
pub fn set_wall(prj: &mut Project, level: u64, id: u64, a: Option<[f32; 2]>, b: Option<[f32; 2]>, thickness: Option<f32>, remove: bool) -> Result<(), String> {
    let lv = level_of(prj, level)?;
    let w = lv.walls.iter().find(|w| w.id == id).ok_or_else(|| tr_fmt!("No wall {}", id))?.clone();
    if remove {
        // An outer wall leaves a room boundary in its place, so that its room stays (R17.7):
        // a thin one on its middle line, the room grows by half the wall (R18).
        if !w.bound && outer_side(lv, &w).is_some() {
            set_wall_kind(prj, level, id, WallKind::Bound, None)?;
            let lv = level_mut(prj, level)?;
            if let Some(b) = lv.walls.iter_mut().find(|x| x.id == id) {
                b.thickness = BOUND;
            }
            // The walls that ended in it end on its middle line, so that the rooms stay
            // apart and closed.
            for o in lv.walls.iter_mut().filter(|o| o.id != id) {
                for end in [0, 1] {
                    let q = if end == 0 { o.a } else { o.b };
                    let (u, d) = along_across(&w, q);
                    if d.abs() > 0.5 && d.abs() <= w.thickness / 2.0 + 1.0 && u >= -w.thickness && u <= w.length() + w.thickness {
                        if let Some(x) = crossing(o.a, o.b, w.a, w.b) {
                            if end == 0 { o.a = x } else { o.b = x }
                        }
                    }
                }
            }
            return sync(prj, level);
        }
        level_mut(prj, level)?.walls.retain(|w| w.id != id);
        return sync(prj, level);
    }
    let (na, nb, nt) = (a.unwrap_or(w.a), b.unwrap_or(w.b), thickness.unwrap_or(w.thickness));
    check_wall(na, nb, nt)?;
    // Only moved across itself: the walls joining it follow (as when dragged).
    let (sa, sb) = ([na[0] - w.a[0], na[1] - w.a[1]], [nb[0] - w.b[0], nb[1] - w.b[1]]);
    let l = w.left();
    let across = sa[0] * l[0] + sa[1] * l[1];
    let same = (sa[0] - sb[0]).abs() < 0.01 && (sa[1] - sb[1]).abs() < 0.01;
    if same && across.abs() > 0.01 && (sa[0] - l[0] * across).abs() < 0.01 && (sa[1] - l[1] * across).abs() < 0.01 {
        let done = move_wall(prj, level, id, across)?;
        if (done - across).abs() > 0.5 {
            return Err(tr_fmt!("The wall stops {} mm before the next wall parallel to it", format!("{MIN_ROOM:.0}")));
        }
        if nt != w.thickness {
            return set_wall(prj, level, id, None, None, Some(nt), false);
        }
        return Ok(());
    }
    let len = (nb[0] - na[0]).hypot(nb[1] - na[1]);
    if let Some(o) = w.openings.iter().find(|o| !w.glass && o.at + o.width > len + 0.5) {
        return Err(tr_fmt!("Opening {} would be beyond the end of the wall", o.id));
    }
    let lv = level_mut(prj, level)?;
    let (joints, walls_before, spaces) = (nodes::nodes(&lv.walls), lv.walls.clone(), lv.spaces.clone());
    // Thicker or thinner: the walls ending at its faces end at them still (R8.1).
    if (nt - w.thickness).abs() > 0.01 && na == w.a && nb == w.b {
        let (d, n, len) = (w.dir(), w.left(), w.length());
        let half = (nt - w.thickness) / 2.0;
        for o in lv.walls.iter_mut().filter(|o| o.id != id && (o.dir()[0] * d[0] + o.dir()[1] * d[1]).abs() < 0.01) {
            for end in [&mut o.a, &mut o.b] {
                let rel = [end[0] - w.a[0], end[1] - w.a[1]];
                let (u, off) = (rel[0] * d[0] + rel[1] * d[1], rel[0] * n[0] + rel[1] * n[1]);
                if u >= -1.0 && u <= len + 1.0 && off.abs() > 1.0 && (off.abs() - w.thickness / 2.0).abs() <= 1.0 {
                    let s = off.signum();
                    *end = [end[0] + n[0] * s * half, end[1] + n[1] * s * half];
                }
            }
        }
    }
    // Turned or moved at one end: the walls joining it follow along themselves (R10.19).
    if na != w.a || nb != w.b {
        follow_axis(&mut lv.walls, &w, na, nb, &joints);
    }
    if let Some(x) = lv.walls.iter_mut().find(|x| x.id == id) {
        (x.a, x.b, x.thickness) = (na, nb, nt);
        if na != w.a || nb != w.b {
            x.apart = false;
        }
    }
    // The walls stay joined and the rooms closed (R15.1).
    nodes::rejoin(&joints, &mut lv.walls, &[(id, true), (id, false)]);
    if !nodes::joined(&joints, &lv.walls) || !nodes::rooms_closed(&spaces, &walls_before, &lv.walls) {
        lv.walls = walls_before;
        return Err(tr("The walls would come apart there").to_string());
    }
    tidy(&mut lv.walls);
    if nodes::loose_ends(&lv.walls, Some(id)) > nodes::loose_ends(&walls_before, Some(id)) || !nodes::rooms_closed(&spaces, &walls_before, &lv.walls) {
        lv.walls = walls_before;
        return Err(tr("The walls would come apart there").to_string());
    }
    sync(prj, level)
}

/// Least sine of the angle between two walls for one to follow the other as a wall across
/// it (about 11.5°); walls nearer in line stay.
const ACROSS: f32 = 0.2;

/// The walls ending at or crossing wall `w` (its axis band, along its length) follow it to
/// its new axis from `na` to `nb`: each end there slides along its own wall onto that
/// axis, so that each keeps its angle and only gets longer or shorter (R10.19: a wall of a
/// room turned). An end that would pass the other end of its wall stays.
fn follow_axis(walls: &mut [BuildingWall], w: &BuildingWall, na: [f32; 2], nb: [f32; 2], joints: &[nodes::Node]) {
    let (d, n, len) = (w.dir(), w.left(), w.length());
    let nl = (nb[0] - na[0]).hypot(nb[1] - na[1]).max(1e-6);
    let nd = [(nb[0] - na[0]) / nl, (nb[1] - na[1]) / nl];
    let nn = [nd[1], -nd[0]];
    for o in walls.iter_mut().filter(|o| o.id != w.id) {
        let od = o.dir();
        // Across the old axis and the new one.
        if (od[0] * n[0] + od[1] * n[1]).abs() < ACROSS || (od[0] * nn[0] + od[1] * nn[1]).abs() < ACROSS {
            continue;
        }
        let reach = w.thickness / 2.0 + o.thickness / 2.0 + 1.0;
        // (Only an end joined to it: not one of a wall beside it, R15.1.)
        let oid = o.id;
        let near = |q: [f32; 2], a: bool| {
            if !nodes::linked(joints, (oid, a), w.id) {
                return false;
            }
            let rel = [q[0] - w.a[0], q[1] - w.a[1]];
            let u = rel[0] * d[0] + rel[1] * d[1];
            u >= -reach && u <= len + reach && (rel[0] * n[0] + rel[1] * n[1]).abs() <= reach
        };
        let olen = o.length();
        // Where the line of o meets the new axis, as a distance along o from its start.
        let s_new = {
            let k = od[0] * nn[0] + od[1] * nn[1];
            ((na[0] - o.a[0]) * nn[0] + (na[1] - o.a[1]) * nn[1]) / k
        };
        // Its end keeps its distance to the old axis along o (a T-joint at the face stays
        // at the face).
        let s_old = {
            let k = od[0] * n[0] + od[1] * n[1];
            ((w.a[0] - o.a[0]) * n[0] + (w.a[1] - o.a[1]) * n[1]) / k
        };
        let shift = s_new - s_old;
        if near(o.a, true) && olen - shift >= MIN_WALL {
            o.a = [o.a[0] + od[0] * shift, o.a[1] + od[1] * shift];
            // Its doors and windows keep their place in the building.
            for op in &mut o.openings {
                op.at = (op.at - shift).clamp(0.0, (olen - shift - op.width).max(0.0));
            }
        } else if near(o.b, false) && olen + shift >= MIN_WALL {
            o.b = [o.b[0] + od[0] * shift, o.b[1] + od[1] * shift];
            for op in &mut o.openings {
                op.at = op.at.clamp(0.0, (olen + shift - op.width).max(0.0));
            }
        }
    }
}

/// Narrowest room left between a moved wall and the next wall parallel to it, mm.
pub const MIN_ROOM: f32 = 600.0;

/// Moves wall `id` of level `level` across itself by `offset` mm (to its left side, see
/// [`BuildingWall::left`]); the walls that end at it (at a corner or a T-joint) follow
/// with that end, so that they stay joined. The rooms of the level follow. It stops
/// [`MIN_ROOM`] before the next wall parallel to it, so that no room between them
/// vanishes; the points of the rooms it passes go with it. The walls in line with it,
/// joined end to end (one straight wall split at the walls across it), go with it (R17.4:
/// no step; [`move_stretch`] moves it alone). Gives the offset done.
pub fn move_wall(prj: &mut Project, level: u64, id: u64, offset: f32) -> Result<f32, String> {
    let lv = level_of(prj, level)?;
    let run = in_line(&lv.walls, id);
    if run.len() < 2 {
        return move_stretch(prj, level, id, offset);
    }
    // One wall over the whole run, moved, then parted again where it was.
    let before = lv.walls.clone();
    let w = before.iter().find(|w| w.id == id).ok_or_else(|| tr_fmt!("No wall {}", id))?.clone();
    let (d, n) = (w.dir(), w.left());
    let u = |q: [f32; 2]| (q[0] - w.a[0]) * d[0] + (q[1] - w.a[1]) * d[1];
    let members: Vec<BuildingWall> = before.iter().filter(|x| run.contains(&x.id)).cloned().collect();
    let (lo, hi) = members.iter().flat_map(|m| [u(m.a), u(m.b)]).fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
    let mut whole = w.clone();
    (whole.a, whole.b, whole.apart) = (w.at(lo, 0.0), w.at(hi, 0.0), true);
    whole.openings = members
        .iter()
        .flat_map(|m| {
            let same = m.dir()[0] * d[0] + m.dir()[1] * d[1] > 0.0;
            let base = u(m.a);
            m.openings.iter().map(move |o| WallOpening { at: if same { base + o.at - lo } else { base - o.at - o.width - lo }, left: if same { o.left } else { !o.left }, ..o.clone() })
        })
        .collect();
    let lv = level_mut(prj, level)?;
    lv.walls.retain(|x| !run.contains(&x.id) || x.id == id);
    if let Some(x) = lv.walls.iter_mut().find(|x| x.id == id) {
        *x = whole.clone();
    }
    let done = match move_stretch(prj, level, id, offset) {
        Ok(done) => done,
        Err(e) => {
            level_mut(prj, level)?.walls = before;
            sync(prj, level)?;
            return Err(e);
        }
    };
    // Parted again: each piece where it was, moved across; the ends of the run where the
    // whole wall ends now.
    let lv = level_mut(prj, level)?;
    let Some(moved) = lv.walls.iter().find(|x| x.id == id).cloned() else { return Ok(done) };
    let by = [n[0] * done, n[1] * done];
    let place = |q: [f32; 2]| {
        let k = u(q);
        if (k - lo).abs() < 1.0 {
            moved.a
        } else if (k - hi).abs() < 1.0 {
            moved.b
        } else {
            [q[0] + by[0], q[1] + by[1]]
        }
    };
    lv.walls.retain(|x| x.id != id);
    for m in &members {
        let mut x = m.clone();
        (x.a, x.b) = (place(m.a), place(m.b));
        // Openings measured from its start, which may have slid along at a corner.
        let slid = (x.a[0] - m.a[0] - by[0]) * m.dir()[0] + (x.a[1] - m.a[1] - by[1]) * m.dir()[1];
        for o in &mut x.openings {
            o.at -= slid;
        }
        lv.walls.push(x);
    }
    sync(prj, level)?;
    Ok(done)
}

/// The walls of `walls` in line with wall `id` and joined with it end to end, one after
/// the other (same thickness and kind), with it; its ids.
fn in_line(walls: &[BuildingWall], id: u64) -> Vec<u64> {
    let Some(w) = walls.iter().find(|w| w.id == id) else { return Vec::new() };
    let (d, n) = (w.dir(), w.left());
    let along = |x: &BuildingWall| {
        (x.dir()[0] * d[0] + x.dir()[1] * d[1]).abs() > 0.999
            && [x.a, x.b].iter().all(|q| ((q[0] - w.a[0]) * n[0] + (q[1] - w.a[1]) * n[1]).abs() < 1.0)
            && (x.thickness - w.thickness).abs() < 0.5
            && x.bound == w.bound
            && x.glass == w.glass
            && x.fence == w.fence
    };
    let near = |p: [f32; 2], q: [f32; 2]| (p[0] - q[0]).hypot(p[1] - q[1]) < 1.0;
    let mut run = vec![w.id];
    loop {
        let found: Vec<u64> = walls
            .iter()
            .filter(|x| !run.contains(&x.id) && along(x))
            .filter(|x| walls.iter().filter(|m| run.contains(&m.id)).any(|m| [m.a, m.b].iter().any(|&e| near(e, x.a) || near(e, x.b))))
            .map(|x| x.id)
            .collect();
        if found.is_empty() {
            return run;
        }
        run.extend(found);
    }
}

/// [`move_wall`] for wall `id` alone, the walls in line with it staying.
pub fn move_stretch(prj: &mut Project, level: u64, id: u64, offset: f32) -> Result<f32, String> {
    // (Ids for the short walls that may close a step at its ends.)
    let stub_ids = [prj.new_id(), prj.new_id()];
    let lv = level_of(prj, level)?;
    let w = lv.walls.iter().find(|w| w.id == id).ok_or_else(|| tr_fmt!("No wall {}", id))?.clone();
    let n = w.left();
    let offset = offset_limit(&lv.walls, &w, offset);
    let mut offset = clear_of_openings(&lv.walls, &w, offset);
    // Back off to the largest offset at which no wall gets too short or turns over (R11.2:
    // a slanted neighbour sliding past its other end, a wall shrinking to nothing) and the
    // walls stay joined (R15.1).
    let mut joints = nodes::nodes(&lv.walls);
    // The walls in line with it at its ends stay where they are: they are no longer joined
    // to its ends (R19.11: else they were pulled after it and turned aslant); a wall across
    // there, or a short one put in, closes the step.
    let wd = w.dir();
    let in_line = |o: &BuildingWall| o.id != w.id && (o.dir()[0] * wd[0] + o.dir()[1] * wd[1]).abs() > 0.999;
    nodes::tees_onto(&mut joints, &lv.walls, &w, in_line);
    let mut steps: Vec<([f32; 2], bool, f32)> = Vec::new();
    for node in &mut joints {
        let nodes::Node::Corner(ends) = node else { continue };
        for wa in [true, false] {
            if !ends.contains(&(w.id, wa)) {
                continue;
            }
            let wall = |e: &(u64, bool)| lv.walls.iter().find(|o| o.id == e.0);
            let beside: Vec<(u64, bool)> = ends.iter().copied().filter(|e| wall(e).is_some_and(in_line)).collect();
            if beside.is_empty() {
                continue;
            }
            let across = ends.iter().filter(|e| e.0 != w.id && !beside.contains(e)).filter_map(wall).map(|o| o.thickness).fold(0.0, f32::max);
            ends.retain(|e| !beside.contains(e));
            steps.push((if wa { w.a } else { w.b }, wa, if across > 0.0 { across } else { w.thickness }));
        }
    }
    joints.retain(|node| !matches!(node, nodes::Node::Corner(ends) if ends.len() < 2));
    let pins = [(w.id, true), (w.id, false)];
    let tried = |by: f32| {
        let mut after = moved_walls(&lv.walls, &w, by);
        // (Its ends slide along its axis too: none of them stays where it is.)
        nodes::rejoin(&joints, &mut after, if steps.is_empty() { &[] } else { &pins });
        // A step at an end that no wall across it closes: a short wall from where the
        // walls beside it end to its end.
        for (k, &(at, wa, thickness)) in steps.iter().enumerate() {
            let Some(m) = after.iter().find(|o| o.id == w.id) else { continue };
            let to = if wa { m.a } else { m.b };
            let closed = after.iter().any(|o| o.id != w.id && !in_line(o) && axis_gap(o, at) < 1.0 && axis_gap(o, to) < 1.0);
            if (to[0] - at[0]).hypot(to[1] - at[1]) > 1.0 && !closed {
                after.push(BuildingWall { id: stub_ids[k.min(1)], a: at, b: to, thickness, ..Default::default() });
            }
        }
        if !(sound(&lv.walls, &after) && nodes::joined(&joints, &after) && nodes::rooms_closed(&lv.spaces, &lv.walls, &after)) {
            return None;
        }
        let mut tidied = after.clone();
        tidy(&mut tidied);
        // (Nor an end standing out as a spike, R20.8.)
        (nodes::loose_ends(&tidied, None) <= nodes::loose_ends(&lv.walls, None) && nodes::spikes(&tidied) <= nodes::spikes(&lv.walls) && nodes::rooms_closed(&lv.spaces, &lv.walls, &tidied)).then_some(after)
    };
    let mut walls = match tried(offset) {
        Some(walls) => walls,
        None => {
            let (mut ok, mut bad) = (0.0, offset);
            for _ in 0..24 {
                let mid = (ok + bad) / 2.0;
                if tried(mid).is_some() {
                    ok = mid;
                } else {
                    bad = mid;
                }
            }
            offset = ok;
            tried(offset).unwrap_or_else(|| lv.walls.clone())
        }
    };
    nodes::trim_overhangs(&mut walls, w.id);
    let (d, len) = (w.dir(), w.length());
    for o in &walls {
        check_wall(o.a, o.b, o.thickness)?;
        if let Some(op) = o.openings.iter().find(|op| !o.glass && op.at + op.width > o.length() + 0.5) {
            return Err(tr_fmt!("Opening {} would be beyond the end of the wall", op.id));
        }
    }
    tidy(&mut walls);
    let lv = level_mut(prj, level)?;
    lv.walls = walls;
    // A point of a room in the band the wall swept over moves with it (else the room
    // would be found on the other side of the wall).
    for s in &mut lv.spaces {
        let Some(q) = s.seed else { continue };
        let rel = [q[0] - w.a[0], q[1] - w.a[1]];
        let (u, off) = (rel[0] * d[0] + rel[1] * d[1], rel[0] * n[0] + rel[1] * n[1]);
        if u >= 0.0 && u <= len && off * offset > 0.0 && off.abs() <= offset.abs() + w.thickness / 2.0 + 1.0 {
            // Just beyond the wall where it is now: inside the room left there (at least
            // MIN_ROOM wide).
            let beyond = offset + offset.signum() * (w.thickness / 2.0 + MIN_ROOM / 2.0);
            s.seed = Some([w.a[0] + d[0] * u + n[0] * beyond, w.a[1] + d[1] * u + n[1] * beyond]);
        }
    }
    sync_moved(prj, level, Some((&w, [n[0] * offset, n[1] * offset])))?;
    Ok(offset)
}

/// The walls of a level with wall `w` moved across itself by `offset` and the walls ending
/// at it following ([`move_wall`]), unchecked.
fn moved_walls(walls_before: &[BuildingWall], w: &BuildingWall, offset: f32) -> Vec<BuildingWall> {
    let (n, d, len, id) = (w.left(), w.dir(), w.length(), w.id);
    let shift = |q: [f32; 2]| [q[0] + n[0] * offset, q[1] + n[1] * offset];
    // An end of another wall on this wall's axis band (within half its thickness and the
    // other's), along this wall's length.
    let on_axis = |q: [f32; 2], other: &BuildingWall| {
        let rel = [q[0] - w.a[0], q[1] - w.a[1]];
        let u = rel[0] * d[0] + rel[1] * d[1];
        let off = rel[0] * n[0] + rel[1] * n[1];
        let reach = w.thickness / 2.0 + other.thickness / 2.0 + 1.0;
        // Measured from the axis between its ends (R12.1: not the corner of a wall beyond
        // the end of this one).
        let uc = u.clamp(0.0, len);
        let gap = (u - uc).hypot(off);
        // And it hangs on this wall, not on another one nearer to it (the corner of a
        // short wall beside this one).
        gap <= reach && walls_before.iter().filter(|x| x.id != w.id && x.id != other.id).all(|x| axis_gap(x, q) + 0.5 >= gap)
    };
    let old = walls_before.to_vec();
    let mut walls = walls_before.to_vec();
    // A corner of this wall with a slanted one moves along that one: this wall's end goes
    // with it (it gets longer or shorter instead of standing out beyond the corner).
    let at_corner = |q: [f32; 2], e: [f32; 2]| (q[0] - e[0]).hypot(q[1] - e[1]) <= 1.0;
    let mut corners: [Option<[f32; 2]>; 2] = [None, None];
    for o in walls.iter_mut() {
        if o.id == id {
            (o.a, o.b) = (shift(o.a), shift(o.b));
            // Moved: it may join walls in line with it again (R10.13).
            o.apart = o.apart && offset.abs() < 0.01;
            continue;
        }
        // Only walls across this one follow (a wall in line with it stays), each along
        // itself: it keeps its angle and only gets longer or shorter (R10.15).
        let k = o.dir()[0] * n[0] + o.dir()[1] * n[1];
        if k.abs() < ACROSS {
            continue;
        }
        let (mut ma, mut mb) = (on_axis(o.a, o), on_axis(o.b, o));
        if !ma && !mb {
            continue;
        }
        // A short wall with both ends near this one: only the end at it follows (R12.1),
        // the other stays at the wall it joins.
        if ma && mb {
            let gap = |q: [f32; 2]| {
                let rel = [q[0] - w.a[0], q[1] - w.a[1]];
                let u = (rel[0] * d[0] + rel[1] * d[1]).clamp(0.0, len);
                (rel[0] - d[0] * u).hypot(rel[1] - d[1] * u)
            };
            if gap(o.a) <= gap(o.b) {
                mb = false;
            } else {
                ma = false;
            }
        }
        let before = o.clone();
        let od = o.dir();
        let slide = |q: [f32; 2]| [q[0] + od[0] * offset / k, q[1] + od[1] * offset / k];
        if ma {
            o.a = held(&old, w.id, &before, before.a, slide(o.a));
        }
        if mb {
            o.b = held(&old, w.id, &before, before.b, slide(o.b));
        }
        for (end, was, now) in [(0, before.a, o.a), (0, before.b, o.b), (1, before.a, o.a), (1, before.b, o.b)] {
            let e = if end == 0 { w.a } else { w.b };
            // (Where it got onto the new axis: not where another wall held it, R15.1.)
            let on_new = ((now[0] - e[0]) * n[0] + (now[1] - e[1]) * n[1] - offset).abs() < 1.0;
            if was != now && at_corner(was, e) && on_new {
                corners[end] = Some(now);
            }
        }
        stretch_openings(&before, o, &old, id);
    }
    if let Some(m) = walls.iter_mut().find(|o| o.id == id) {
        if let Some(q) = corners[0] {
            m.a = q;
        }
        if let Some(q) = corners[1] {
            m.b = q;
        }
    }
    walls
}

/// How far `q` lies from the axis of wall `x` between its ends.
fn axis_gap(x: &BuildingWall, q: [f32; 2]) -> f32 {
    let (d, len) = (x.dir(), x.length());
    let rel = [q[0] - x.a[0], q[1] - x.a[1]];
    let u = (rel[0] * d[0] + rel[1] * d[1]).clamp(0.0, len);
    (rel[0] - d[0] * u).hypot(rel[1] - d[1] * u)
}

/// Where end `end` of wall `o` goes when it slides to `to` along `o`: where it gets shorter,
/// it stops at the last wall across it that ends at it on the way (R11.13: a wall split
/// into pieces, one piece moved away from the wall at its end, keeps that wall joined with
/// the other pieces; rooms on both sides stay closed).
fn held(walls: &[BuildingWall], moved: u64, o: &BuildingWall, end: [f32; 2], to: [f32; 2]) -> [f32; 2] {
    let fixed = if end == o.a { o.b } else { o.a };
    let len = (end[0] - fixed[0]).hypot(end[1] - fixed[1]).max(1.0);
    let e = [(end[0] - fixed[0]) / len, (end[1] - fixed[1]) / len];
    let along = |q: [f32; 2]| (q[0] - fixed[0]) * e[0] + (q[1] - fixed[1]) * e[1];
    let off = |q: [f32; 2]| (q[0] - fixed[0]) * -e[1] + (q[1] - fixed[1]) * e[0];
    let (uo, un) = (len, along(to));
    if un >= uo - 0.5 {
        return to;
    }
    let n = o.left();
    let mut stop = un;
    // A wall that ends at the moved one follows it too: it does not hold this end (R12.1:
    // the short wall beside a slanted one moved back).
    let follows = |x: &BuildingWall| {
        walls.iter().find(|m| m.id == moved).is_some_and(|m| {
            let (d, len) = (m.dir(), m.length());
            let reach = (m.thickness + x.thickness) / 2.0 + 1.0;
            [x.a, x.b].iter().any(|q| {
                let rel = [q[0] - m.a[0], q[1] - m.a[1]];
                let u = rel[0] * d[0] + rel[1] * d[1];
                let off = rel[0] * -d[1] + rel[1] * d[0];
                u >= -reach && u <= len + reach && off.abs() <= reach
            })
        })
    };
    for x in walls.iter().filter(|x| x.id != o.id && x.id != moved && (x.dir()[0] * n[0] + x.dir()[1] * n[1]).abs() >= ACROSS && !follows(x)) {
        let reach = (o.thickness + x.thickness) / 2.0 + 1.0;
        for q in [x.a, x.b] {
            let u = along(q);
            if off(q).abs() <= reach && u > un + 0.5 && u <= uo + reach {
                stop = stop.max(u.min(uo));
            }
        }
    }
    [fixed[0] + e[0] * stop, fixed[1] + e[1] * stop]
}

/// Whether the walls after a move are still sound: each changed wall keeps its direction and
/// at least [`MIN_WALL`] of length.
fn sound(before: &[BuildingWall], after: &[BuildingWall]) -> bool {
    after.iter().all(|o| {
        let Some(b) = before.iter().find(|b| b.id == o.id) else { return true };
        if b.a == o.a && b.b == o.b {
            return true;
        }
        let (d0, d1) = (b.dir(), o.dir());
        o.length() >= MIN_WALL - 0.01
            && d0[0] * d1[0] + d0[1] * d1[1] > 0.99
            // (The glass of a window front is fitted to its new length afterwards, R19.12.)
            && (o.glass || o.openings.iter().all(|op| op.at + op.width <= o.length() + 0.5))
    })
}

/// The openings of wall `before`, whose end at the moved wall `moved` became that of
/// `after`: those between that end and the next wall joining or crossing it keep their
/// place relative to that stretch (it got longer or shorter), the others their place in
/// the building.
fn stretch_openings(before: &BuildingWall, after: &mut BuildingWall, walls: &[BuildingWall], moved: u64) {
    let (d, len) = (before.dir(), before.length());
    let u = |q: [f32; 2]| (q[0] - before.a[0]) * d[0] + (q[1] - before.a[1]) * d[1];
    // Where the walls that join or cross it lie along it (old frame), but the moved one.
    let (lo, hi) = before.rect();
    let joints: Vec<(f32, f32)> = walls
        .iter()
        .filter(|o| o.id != before.id && o.id != moved && (o.dir()[0] * d[0] + o.dir()[1] * d[1]).abs() < 0.5)
        .filter_map(|o| {
            let (olo, ohi) = o.rect();
            let touch = !(olo[0] > hi[0] + 0.5 || ohi[0] < lo[0] - 0.5 || olo[1] > hi[1] + 0.5 || ohi[1] < lo[1] - 0.5);
            touch.then(|| (u(olo).min(u(ohi)), u(olo).max(u(ohi))))
        })
        .collect();
    // The new ends in the old frame.
    let (sa, sb) = (u(after.a), u(after.b));
    // The stretch next to each moved end: old and new extent.
    let mut stretches: Vec<((f32, f32), (f32, f32))> = Vec::new();
    if sa.abs() > 0.01 {
        let to = joints.iter().map(|j| j.0).filter(|&c| c > 1.0).fold(len, f32::min);
        stretches.push(((0.0, to), (sa, to)));
    }
    if (sb - len).abs() > 0.01 {
        let from = joints.iter().map(|j| j.1).filter(|&c| c < len - 1.0).fold(0.0, f32::max);
        stretches.push(((from, len), (from, sb)));
    }
    let new_len = after.length();
    for o in &mut after.openings {
        let mid = o.at + o.width / 2.0;
        let mut new_mid = mid;
        for &((a0, a1), (b0, b1)) in &stretches {
            if mid >= a0 && mid <= a1 && a1 - a0 > 1.0 {
                new_mid = b0 + (mid - a0) * (b1 - b0) / (a1 - a0);
                // Inside its stretch still.
                // Inside its stretch still; one narrower than the opening keeps it in its
                // middle (R16.18: dragging the wall of a wide window panicked here).
                let (lo, hi) = (b0.min(b1) + o.width / 2.0, b0.max(b1) - o.width / 2.0);
                new_mid = if lo <= hi { new_mid.clamp(lo, hi) } else { (b0 + b1) / 2.0 };
            }
        }
        // Back to the new start of the wall.
        o.at = ((new_mid - o.width / 2.0 - sa) / 10.0).round() * 10.0;
        o.at = o.at.clamp(0.0, (new_len - o.width).max(0.0));
    }
}

/// `offset` for wall `w` cut so that it stays [`MIN_ROOM`] clear of the walls parallel
/// to it that it would pass along its length.
fn offset_limit(walls: &[BuildingWall], w: &BuildingWall, offset: f32) -> f32 {
    let (d, n, len) = (w.dir(), w.left(), w.length());
    let mut lo = f32::MIN;
    let mut hi = f32::MAX;
    for o in walls.iter().filter(|o| o.id != w.id && (o.dir()[0] * d[0] + o.dir()[1] * d[1]).abs() > 0.99) {
        let ua = (o.a[0] - w.a[0]) * d[0] + (o.a[1] - w.a[1]) * d[1];
        let ub = (o.b[0] - w.a[0]) * d[0] + (o.b[1] - w.a[1]) * d[1];
        // Only those beside it along its length, not one overlapping it only where its end
        // reaches into a wall across at a corner (R20.7: a stretch moved out could not come
        // back in line with the walls beside it).
        let overlap = ua.max(ub).min(len) - ua.min(ub).max(0.0);
        if overlap <= w.thickness.max(o.thickness) / 2.0 + 1.0 {
            continue;
        }
        let pos = (o.a[0] - w.a[0]) * n[0] + (o.a[1] - w.a[1]) * n[1];
        let clear = (o.thickness + w.thickness) / 2.0 + MIN_ROOM;
        if pos > 0.0 {
            hi = hi.min(pos - clear);
        } else {
            lo = lo.max(pos + clear);
        }
    }
    if lo > hi {
        return 0.0;
    }
    offset.clamp(lo.min(0.0), hi.max(0.0))
}

/// The clear widths beside wall `id` of level `level`: from its face to the face of the
/// nearest wall parallel to it along its length, on its left side ([`BuildingWall::left`])
/// and on its right; `None` where there is none (R7.5: walls placed by dimension).
pub fn clear_widths(prj: &Project, level: u64, id: u64) -> Result<(Option<f32>, Option<f32>), String> {
    let lv = level_of(prj, level)?;
    let w = lv.walls.iter().find(|w| w.id == id).ok_or_else(|| tr_fmt!("No wall {}", id))?;
    let (d, n, len) = (w.dir(), w.left(), w.length());
    let (mut left, mut right): (Option<f32>, Option<f32>) = (None, None);
    for o in lv.walls.iter().filter(|o| o.id != id && (o.dir()[0] * d[0] + o.dir()[1] * d[1]).abs() > 0.99) {
        let ua = (o.a[0] - w.a[0]) * d[0] + (o.a[1] - w.a[1]) * d[1];
        let ub = (o.b[0] - w.a[0]) * d[0] + (o.b[1] - w.a[1]) * d[1];
        if ua.max(ub) <= 1.0 || ua.min(ub) >= len - 1.0 {
            continue;
        }
        let pos = (o.a[0] - w.a[0]) * n[0] + (o.a[1] - w.a[1]) * n[1];
        let clear = pos.abs() - (o.thickness + w.thickness) / 2.0;
        let side = if pos > 0.0 { &mut left } else { &mut right };
        if side.is_none_or(|c| clear < c) {
            *side = Some(clear);
        }
    }
    Ok((left, right))
}

/// Moves door, window or other opening `id` of level `level` onto wall `to`, its start
/// `at` mm from the start of that wall, keeping its size and way of opening (R7.2).
pub fn opening_to_wall(prj: &mut Project, level: u64, id: u64, to: u64, at: f32) -> Result<(), String> {
    let (from, o) = wall_opening(prj, level, id)?;
    if from.id == to {
        return move_opening(prj, level, id, at);
    }
    let lv = level_of(prj, level)?;
    let target = lv.walls.iter().find(|w| w.id == to).ok_or_else(|| tr_fmt!("No wall {}", to))?;
    let at = (at / 10.0).round() * 10.0;
    if at < 0.0 || at + o.width > target.length() + 0.5 {
        return Err(tr("The opening does not fit on that wall").to_string());
    }
    opening_fits(&lv.walls, to, at, o.width, id)?;
    let lv = level_mut(prj, level)?;
    for w in lv.walls.iter_mut() {
        w.openings.retain(|x| x.id != id);
    }
    if let Some(w) = lv.walls.iter_mut().find(|w| w.id == to) {
        w.openings.push(WallOpening { at, ..o });
    }
    sync(prj, level)
}

/// `offset` (see [`move_wall`]) or as near to it as wall `w` can go towards it without an
/// end of it coming to lie in a door, window or other opening of a wall it ends at
/// (R7.2): 0 when every place up to it is in one.
fn clear_of_openings(walls: &[BuildingWall], w: &BuildingWall, offset: f32) -> f32 {
    let n = w.left();
    // The walls across this one that it ends at or crosses (R8.12: also those it was
    // joined in line through), with where along them it meets them.
    let (wd, wlen) = (w.dir(), w.length());
    let ends: Vec<(&BuildingWall, f32, f32)> = walls
        .iter()
        .filter(|o| o.id != w.id && (o.dir()[0] * n[0] + o.dir()[1] * n[1]).abs() >= ACROSS)
        .filter_map(|o| {
            let d = o.dir();
            let k = n[0] * d[0] + n[1] * d[1];
            let reach = (o.thickness + w.thickness) / 2.0 + 1.0;
            // Where w's axis meets o's along o, and where that is along w.
            let u = ((w.a[0] - o.a[0]) * n[0] + (w.a[1] - o.a[1]) * n[1]) / k;
            let p = [o.a[0] + d[0] * u, o.a[1] + d[1] * u];
            let t = (p[0] - w.a[0]) * wd[0] + (p[1] - w.a[1]) * wd[1];
            (t >= -reach && t <= wlen + reach && u > -reach && u < o.length() + reach).then_some((o, u, k))
        })
        .collect();
    let fits = |off: f32| {
        // (The glass of a window front it makes a corner with is fitted to it again, R18.5.)
        ends.iter().filter(|&&(o, u, _)| !(o.glass && (u < o.thickness.max(w.thickness) || u > o.length() - o.thickness.max(w.thickness)))).all(|&(o, u, k)| {
            let half = w.thickness / 2.0 / k.abs();
            let (a, b) = (u + off / k - half, u + off / k + half);
            !o.openings.iter().any(|op| a < op.at + op.width && b > op.at)
        })
    };
    if fits(offset) {
        return offset;
    }
    let step = 10.0f32.copysign(offset);
    let mut at = (offset / 10.0).round() * 10.0;
    while at.abs() > 0.0 && !fits(at) {
        at -= step;
        if at * offset <= 0.0 {
            return 0.0;
        }
    }
    if fits(at) { at } else { 0.0 }
}

/// A point of room `ri` (x, z of the room) and a direction in it in the floor plan of
/// its building; `None` for a room on no level.
fn room_to_building(prj: &Project, ri: usize) -> Option<impl Fn([f32; 2], bool) -> [f32; 2]> {
    let e = prj.layout.enclosures.get(ri)?;
    let (bi, _) = find_level(&prj.layout, e.level)?;
    let bp = super::buildings::building_pose(&prj.layout.buildings[bi]);
    let pose = *super::site_poses(prj).get(ri)?;
    Some(move |q: [f32; 2], direction: bool| {
        let v = if direction { bp.unturn(pose.turn([q[0], 0.0, q[1]])) } else { bp.local(pose.apply([q[0], 0.0, q[1]])) };
        [v[0], v[2]]
    })
}

/// Moves wall `n` of room `ri`, a room of the walls of its level, to point `to` of the
/// room (x, z of the room): the wall of the level behind it moves across itself by as
/// much (see [`move_wall`]). For the editing of installation plan pages.
pub fn move_room_wall(prj: &mut Project, ri: usize, n: usize, to: [f32; 2]) -> Result<f32, String> {
    let e = prj.layout.enclosures.get(ri).filter(|e| e.space != 0).ok_or_else(|| tr("No such room").to_string())?;
    let level = e.level;
    let rw = *room_walls(e).get(n).ok_or_else(|| tr_fmt!("No wall {}", n + 1))?;
    let into = (to[0] - rw.a[0]) * rw.normal[0] + (to[1] - rw.a[1]) * rw.normal[1];
    let map = room_to_building(prj, ri).ok_or_else(|| tr("No such level").to_string())?;
    let mid = map([(rw.a[0] + rw.b[0]) / 2.0, (rw.a[1] + rw.b[1]) / 2.0], false);
    let nb = map(rw.normal, true);
    let lv = level_of(prj, level)?;
    // The wall of the level just behind the room's wall.
    let behind = [mid[0] - nb[0] * 5.0, mid[1] - nb[1] * 5.0];
    let w = lv.walls.iter().find(|w| {
        let rel = [behind[0] - w.a[0], behind[1] - w.a[1]];
        let (d, l) = (w.dir(), w.left());
        let u = rel[0] * d[0] + rel[1] * d[1];
        u >= -1.0 && u <= w.length() + 1.0 && (rel[0] * l[0] + rel[1] * l[1]).abs() <= w.thickness / 2.0 + 1.0
    }).ok_or_else(|| tr("No wall near the point").to_string())?;
    let (id, l) = (w.id, w.left());
    move_wall(prj, level, id, into * (nb[0] * l[0] + nb[1] * l[1]))
}

/// Wall `n` of room `ri` (a room of a level drawn from walls) `length` mm long, as seen in
/// the room: the wall of the level at the room's next wall moves along it, so that the
/// room keeps its walls (the room is not given an outline of its own). Gives the length
/// done (a wall stops before the next one, [`MIN_ROOM`]).
pub fn set_room_wall_length(prj: &mut Project, ri: usize, n: usize, length: f32) -> Result<f32, String> {
    let e = prj.layout.enclosures.get(ri).filter(|e| e.space != 0).ok_or_else(|| tr("No such room").to_string())?;
    let walls = room_walls(e);
    let k = walls.len();
    let rw = *walls.get(n).ok_or_else(|| tr_fmt!("No wall {}", n + 1))?;
    let (old, d) = (rw.length(), rw.dir());
    let delta = length - old;
    let to = [rw.b[0] + d[0] * delta, rw.b[1] + d[1] * delta];
    let done = move_room_wall(prj, ri, (n + 1) % k, to)?;
    Ok(old + done.abs() * delta.signum())
}

/// Moves the opening of the walls a room shows as its cutout `class`
/// (`wall_opening:<id>`) so that its middle comes to point `to` of the room (x, z of
/// the room), along its wall.
pub fn move_room_opening(prj: &mut Project, ri: usize, class: &str, to: [f32; 2]) -> Result<(), String> {
    let id: u64 = class.strip_prefix(DERIVED).and_then(|v| v.parse().ok()).ok_or_else(|| tr("No door or window there").to_string())?;
    let level = prj.layout.enclosures.get(ri).map(|e| e.level).ok_or_else(|| tr("No such room").to_string())?;
    let q = room_to_building(prj, ri).ok_or_else(|| tr("No such level").to_string())?(to, false);
    let lv = level_of(prj, level)?;
    let (w, o) = lv.walls.iter().find_map(|w| w.openings.iter().find(|o| o.id == id).map(|o| (w, o))).ok_or_else(|| tr_fmt!("No door or window {}", id))?;
    let d = w.dir();
    let u = (q[0] - w.a[0]) * d[0] + (q[1] - w.a[1]) * d[1];
    let at = ((u - o.width / 2.0) / 10.0).round() * 10.0;
    move_opening(prj, level, id, at)
}

/// The room of level `level` whose wall is the side `left` (or the other one) of wall
/// `id` at `u` mm along it, and that wall of the room: to show it in the wall view.
pub fn room_face_of(prj: &Project, level: u64, id: u64, left: bool, u: f32) -> Option<(usize, Face)> {
    let lv = level_of(prj, level).ok()?;
    let w = lv.walls.iter().find(|w| w.id == id)?;
    let side = if left { w.thickness / 2.0 } else { -w.thickness / 2.0 };
    let q = w.at(u, side);
    let poses = super::site_poses(prj);
    let bp = find_level(&prj.layout, level).map(|(bi, _)| super::buildings::building_pose(&prj.layout.buildings[bi]))?;
    rooms_on(&prj.layout, level).into_iter().filter(|&ri| prj.layout.enclosures[ri].space != 0).find_map(|ri| {
        let e = &prj.layout.enclosures[ri];
        let l = poses[ri].local(bp.apply([q[0], 0.0, q[1]]));
        room_walls(e).iter().enumerate().find_map(|(n, rw)| {
            let (s, r, nm) = (rw.start(), rw.right(), rw.normal);
            let along = (l[0] - s[0]) * r[0] + (l[2] - s[1]) * r[1];
            let off = (l[0] - s[0]) * nm[0] + (l[2] - s[1]) * nm[1];
            (off.abs() < 1.0 && along >= -1.0 && along <= rw.length() + 1.0).then_some((ri, Face::Wall(n as u16)))
        })
    })
}

/// Adds a door, window, wall penetration or building entry to wall `wall` of level
/// `level`: its left edge `at` mm from the wall's start along the axis (centred when
/// `None`), the default size and sill of its kind when not given; a door's leaf opens as
/// `swing` says, seen from the left side of the wall (`left`) or the other one. Gives
/// its id.
#[allow(clippy::too_many_arguments)]
pub fn add_opening(prj: &mut Project, level: u64, wall: u64, opening: Opening, at: Option<f32>, size: Option<(f32, f32)>, sill: Option<f32>, swing: Swing, left: bool) -> Result<u64, String> {
    let lv = level_of(prj, level)?;
    let w = lv.walls.iter().find(|w| w.id == wall).ok_or_else(|| tr_fmt!("No wall {}", wall))?;
    // A garden fence takes gates (R18.11): doors in it, no windows.
    if w.fence && opening != Opening::Door {
        return Err(tr("A garden fence takes gates only").to_string());
    }
    if (w.bound && !w.fence) || w.glass {
        return Err(tr("A room boundary or a window front takes no doors or windows").to_string());
    }
    let gate = w.fence;
    let (width, height, sill) = match opening {
        Opening::Door => {
            let (w, h) = size.unwrap_or(if gate { GATE_SIZE } else { DOOR_SIZE });
            (w, h, 0.0)
        }
        Opening::Window => {
            let (w, h) = size.unwrap_or(WINDOW_SIZE);
            (w, h, sill.unwrap_or(WINDOW_SILL))
        }
        Opening::Penetration => {
            let (w, h) = size.unwrap_or(PENETRATION_SIZE);
            let room = room_height_on(&prj.layout, level);
            (w, h, sill.unwrap_or((room - PENETRATION_TOP - h).max(0.0)))
        }
        Opening::Entry => {
            let (w, h) = size.unwrap_or(ENTRY_SIZE);
            (w, h, sill.unwrap_or(ENTRY_SILL))
        }
        Opening::Cutout => return Err(tr("Doors and windows go into walls").to_string()),
    };
    let at = at.unwrap_or((w.length() - width) / 2.0);
    opening_fits(&lv.walls, wall, at, width, 0)?;
    let id = prj.new_id();
    let o = WallOpening { id, opening, at, width, height, sill, swing, left };
    if let Some(w) = level_mut(prj, level)?.walls.iter_mut().find(|w| w.id == wall) {
        w.openings.push(o);
    }
    sync(prj, level)?;
    Ok(id)
}

/// Removes opening `id` from the walls of level `level`.
pub fn remove_opening(prj: &mut Project, level: u64, id: u64) -> Result<(), String> {
    let lv = level_mut(prj, level)?;
    let before: usize = lv.walls.iter().map(|w| w.openings.len()).sum();
    for w in &mut lv.walls {
        w.openings.retain(|o| o.id != id);
    }
    if lv.walls.iter().map(|w| w.openings.len()).sum::<usize>() == before {
        return Err(tr_fmt!("No door or window {}", id));
    }
    sync(prj, level)
}

/// Moves door, window or penetration `id` of level `level` along its wall: its start
/// `at` mm from the wall's start, kept on the wall and off the other openings. The rooms
/// on both sides follow.
pub fn move_opening(prj: &mut Project, level: u64, id: u64, at: f32) -> Result<(), String> {
    let o = wall_opening(prj, level, id)?.1;
    set_opening(prj, level, id, Some(at), Some((o.width, o.height)), None, None, None)
}

/// The wall of level `level` with opening `id`, and the opening.
pub fn wall_opening(prj: &Project, level: u64, id: u64) -> Result<(BuildingWall, WallOpening), String> {
    let lv = level_of(prj, level)?;
    lv.walls.iter().find_map(|w| w.openings.iter().find(|o| o.id == id).map(|o| (w.clone(), o.clone()))).ok_or_else(|| tr_fmt!("No door or window {}", id))
}

/// Changes opening `id` of level `level` (`None` keeps a value): its start along the wall
/// (kept on it), its width and height, its sill (windows, penetrations, entries), how a
/// door opens and the side of the wall it opens to. It has to stay off the other openings
/// of its wall and off the walls that join or cross it there.
#[allow(clippy::too_many_arguments)]
pub fn set_opening(prj: &mut Project, level: u64, id: u64, at: Option<f32>, size: Option<(f32, f32)>, sill: Option<f32>, swing: Option<Swing>, left: Option<bool>) -> Result<(), String> {
    let (w, o) = wall_opening(prj, level, id)?;
    let room = room_height_on(&prj.layout, level);
    let (width, height) = size.map_or((o.width, o.height), |(a, b)| (a.max(100.0), b.clamp(100.0, room)));
    let at = at.unwrap_or(o.at).clamp(0.0, (w.length() - width).max(0.0));
    opening_fits(&level_of(prj, level)?.walls, w.id, at, width, id)?;
    let sill = if o.opening == Opening::Door { 0.0 } else { sill.unwrap_or(o.sill).clamp(0.0, (room - height).max(0.0)) };
    // The devices on the wall stay where they are; one in its way steps aside and comes
    // back once it has gone (R10.8, see `sync`).
    let lv = level_mut(prj, level)?;
    if let Some(x) = lv.walls.iter_mut().flat_map(|w| w.openings.iter_mut()).find(|x| x.id == id) {
        (x.at, x.width, x.height, x.sill) = (at, width, height, sill);
        if let Some(s) = swing {
            x.swing = s;
        }
        if let Some(l) = left {
            x.left = l;
        }
    }
    sync(prj, level)
}

/// The stretches along wall `w` (from its end `a`) that walls joining or crossing it take,
/// at any angle (R11.29): from where the first face of the other meets a face of `w` to
/// where the last does – the corner piece at a slanted joint included: a piece of wall
/// between a door or window and the corner inside it is not drawn (no spike, R12.14).
pub fn joined_stretches(walls: &[BuildingWall], w: &BuildingWall) -> Vec<(f32, f32)> {
    let (d, n, len) = (w.dir(), w.left(), w.length());
    let mut out = Vec::new();
    for o in walls.iter().filter(|o| o.id != w.id) {
        let f = o.dir();
        let sin = d[0] * f[1] - d[1] * f[0];
        if sin.abs() < 0.1 {
            continue;
        }
        // Where the axes cross: along w (`t`) and along o (`s`).
        let r = [o.a[0] - w.a[0], o.a[1] - w.a[1]];
        let t = (r[0] * f[1] - r[1] * f[0]) / sin;
        let s = (r[0] * d[1] - r[1] * d[0]) / sin;
        let (rw, ro) = (o.thickness / 2.0 / sin.abs() + 1.0, w.thickness / 2.0 / sin.abs() + 1.0);
        if t < -rw || t > len + rw || s < -ro || s > o.length() + ro {
            continue;
        }
        // The four points where the faces cross, along w.
        let u = |sw: f32, so: f32| {
            let p = [w.a[0] + n[0] * sw, w.a[1] + n[1] * sw];
            let no = o.left();
            let q = [o.a[0] + no[0] * so - p[0], o.a[1] + no[1] * so - p[1]];
            (q[0] * f[1] - q[1] * f[0]) / sin
        };
        let (hw, ho) = (w.thickness / 2.0, o.thickness / 2.0);
        let us = [u(hw, ho), u(hw, -ho), u(-hw, ho), u(-hw, -ho)];
        out.push((us.iter().copied().fold(f32::MAX, f32::min), us.iter().copied().fold(f32::MIN, f32::max)));
    }
    out
}

/// The stretches along wall `w` that walls joining or crossing it block for a door or
/// window: where the other wall covers both faces of `w` (R12.14) – an opening goes into
/// the corner of a slanted joint up to where the walls really meet.
pub fn blocked_stretches(walls: &[BuildingWall], w: &BuildingWall) -> Vec<(f32, f32)> {
    let (d, n, len) = (w.dir(), w.left(), w.length());
    let mut out = Vec::new();
    for o in walls.iter().filter(|o| o.id != w.id) {
        let f = o.dir();
        let sin = d[0] * f[1] - d[1] * f[0];
        if sin.abs() < 0.1 {
            continue;
        }
        let r = [o.a[0] - w.a[0], o.a[1] - w.a[1]];
        let t = (r[0] * f[1] - r[1] * f[0]) / sin;
        let s = (r[0] * d[1] - r[1] * d[0]) / sin;
        let (rw, ro) = (o.thickness / 2.0 / sin.abs() + 1.0, w.thickness / 2.0 / sin.abs() + 1.0);
        if t < -rw || t > len + rw || s < -ro || s > o.length() + ro {
            continue;
        }
        let u = |sw: f32, so: f32| {
            let p = [w.a[0] + n[0] * sw, w.a[1] + n[1] * sw];
            let no = o.left();
            let q = [o.a[0] + no[0] * so - p[0], o.a[1] + no[1] * so - p[1]];
            (q[0] * f[1] - q[1] * f[0]) / sin
        };
        let (hw, ho) = (w.thickness / 2.0, o.thickness / 2.0);
        let face = |sw: f32| { let (x, y) = (u(sw, ho), u(sw, -ho)); (x.min(y), x.max(y)) };
        let ((l0, l1), (r0, r1)) = (face(hw), face(-hw));
        let (c0, c1) = (l0.max(r0), l1.min(r1));
        // (Very flat joints: where its faces cross the axis of `w`.)
        out.push(if c1 > c0 { (c0, c1) } else { face(0.0) });
    }
    out
}

/// An opening from `at` mm along wall `wall`, `width` wide, fits: on the wall, off its
/// other openings (but `own`) and off the walls that join or cross it there (a door
/// cannot open into a wall).
fn opening_fits(walls: &[BuildingWall], wall: u64, at: f32, width: f32, own: u64) -> Result<(), String> {
    let w = walls.iter().find(|w| w.id == wall).ok_or_else(|| tr_fmt!("No wall {}", wall))?;
    let len = w.length();
    if w.bound && !w.fence {
        return Err(tr("A room boundary has no doors or windows").to_string());
    }
    if width < 100.0 || at < -0.5 || at + width > len + 0.5 {
        return Err(tr_fmt!("The opening does not fit into the wall ({} mm long)", format!("{len:.0}")));
    }
    if w.openings.iter().any(|o| o.id != own && o.at < at + width - 0.5 && at < o.at + o.width - 0.5) {
        return Err(tr("The opening overlaps another one of the wall").to_string());
    }
    for (c0, c1) in blocked_stretches(walls, w) {
        if at < c1 - 0.5 && c0 < at + width - 0.5 {
            return Err(tr("The opening would lie where another wall joins or crosses this one").to_string());
        }
    }
    Ok(())
}

/// Point `q` inside the convex quadrilateral `c` (its corners in order either way round),
/// `margin` mm inside its edges.
pub fn in_quad(c: &[[f32; 2]; 4], q: [f32; 2], margin: f32) -> bool {
    let mut sign = 0.0f32;
    for k in 0..4 {
        let (p, r) = (c[k], c[(k + 1) % 4]);
        let e = [r[0] - p[0], r[1] - p[1]];
        let len = e[0].hypot(e[1]);
        if len < 1e-6 {
            continue;
        }
        let d = (e[0] * (q[1] - p[1]) - e[1] * (q[0] - p[0])) / len;
        if sign == 0.0 {
            sign = if d >= 0.0 { 1.0 } else { -1.0 };
        }
        if d * sign < margin {
            return false;
        }
    }
    sign != 0.0
}

/// The corner pieces where a wall ends at another one at an angle (R7.6): the place both
/// would cover if they ran on (where their strips cross), so that the faces meet in a
/// mitre and no notch is left at the outer corner. (Walls along x and z reaching over the
/// corner cover theirs already; they are drawn by their boxes then, without these.)
pub fn joints(walls: &[BuildingWall]) -> Vec<[[f32; 2]; 4]> {
    let mut out = Vec::new();
    for (i, w) in walls.iter().enumerate() {
        for e in [w.a, w.b] {
            // An end at a corner with others is joined there, not to a wall it reaches into
            // (R15.1: past a short wall, a long piece at a small angle).
            let cornered = walls.iter().enumerate().any(|(j, o)| j != i && [o.a, o.b].iter().any(|q| (q[0] - e[0]).hypot(q[1] - e[1]) < 1.0));
            for (j, o) in walls.iter().enumerate().filter(|(j, _)| *j != i) {
                let (d, f) = (w.dir(), o.dir());
                let sin = d[0] * f[1] - d[1] * f[0];
                // Its end at an end of the other (the pair once) or on its axis inside it.
                let shared = [o.a, o.b].iter().any(|q| (q[0] - e[0]).hypot(q[1] - e[1]) < 1.0);
                // (Ends together at any angle but in line, R15.1: the wedge between them closed.)
                if sin.abs() < if shared { 1e-3 } else { 0.1 } {
                    continue;
                }
                if if shared { j < i } else { cornered || !o.contains(e, -1.0) } {
                    continue;
                }
                if shared {
                    out.extend(mitre(w, e, o));
                    continue;
                }
                // (At a small angle its end lies along the faces of the other: nothing to fill.)
                if sin.abs() < 0.5 {
                    continue;
                }
                // The corners of the parallelogram both strips share: on w's line at
                // offset `sw` and on o's at `so`.
                let (nw, no) = (w.left(), o.left());
                let cross = |sw: f32, so: f32| {
                    let p = [e[0] + nw[0] * sw, e[1] + nw[1] * sw];
                    let q = [o.a[0] + no[0] * so, o.a[1] + no[1] * so];
                    let t = ((q[0] - p[0]) * f[1] - (q[1] - p[1]) * f[0]) / sin;
                    [p[0] + d[0] * t, p[1] + d[1] * t]
                };
                let (hw, ho) = (w.thickness / 2.0, o.thickness / 2.0);
                // From its end on to the far face of the other wall (R15.1: not the whole
                // crossing of both, long where they meet at a small angle).
                let out_dir = if (w.a[0] - e[0]).hypot(w.a[1] - e[1]) < 1.0 { [-d[0], -d[1]] } else { d };
                // (Half a millimetre short of it: not along its face, where both would not
                // quite be one line.)
                let far = if out_dir[0] * no[0] + out_dir[1] * no[1] >= 0.0 { ho - 0.5 } else { 0.5 - ho };
                let mut c = [[e[0] + nw[0] * hw, e[1] + nw[1] * hw], cross(hw, far), cross(-hw, far), [e[0] - nw[0] * hw, e[1] - nw[1] * hw]];
                // Turning the way round the corners of walls do.
                if area2(&c) * area2(&w.corners()) < 0.0 {
                    c.reverse();
                }
                out.push(c);
            }
        }
    }
    out
}

/// Farthest the outer corner of a mitre goes from the corner of the axes, in half wall
/// thicknesses: beyond it (walls meeting at less than 60°) the mitre is cut off square to
/// the corner (R15.1: no spikes).
const MITRE_LIMIT: f32 = 2.0;

/// The piece filling the outer corner where walls `w` and `o` end at point `e`: the mitre
/// of their outer faces, cut off at [`MITRE_LIMIT`] (then two pieces).
fn mitre(w: &BuildingWall, e: [f32; 2], o: &BuildingWall) -> Vec<[[f32; 2]; 4]> {
    // Into each wall from the corner, and each outer side: away from the other wall.
    let into = |x: &BuildingWall| { let d = x.dir(); if (x.a[0] - e[0]).hypot(x.a[1] - e[1]) < 1.0 { d } else { [-d[0], -d[1]] } };
    let (u, v) = (into(w), into(o));
    let side = |u: [f32; 2], v: [f32; 2]| { let n = [-u[1], u[0]]; if n[0] * v[0] + n[1] * v[1] > 0.0 { [-n[0], -n[1]] } else { n } };
    let (hw, ho) = (w.thickness / 2.0, o.thickness / 2.0);
    let (nw, no) = (side(u, v), side(v, u));
    let pw = [e[0] + nw[0] * hw, e[1] + nw[1] * hw];
    let po = [e[0] + no[0] * ho, e[1] + no[1] * ho];
    // Where the outer faces meet: pw + u s = po + v t.
    let den = u[0] * v[1] - u[1] * v[0];
    if den.abs() < 1e-6 {
        return Vec::new();
    }
    let s = ((po[0] - pw[0]) * v[1] - (po[1] - pw[1]) * v[0]) / den;
    let m = [pw[0] + u[0] * s, pw[1] + u[1] * s];
    let orient = |mut c: [[f32; 2]; 4]| {
        if area2(&c) * area2(&w.corners()) < 0.0 {
            c.reverse();
        }
        c
    };
    let h = hw.max(ho);
    let reach = (m[0] - e[0]).hypot(m[1] - e[1]);
    if reach <= MITRE_LIMIT * h {
        return vec![orient([e, pw, m, po])];
    }
    // Cut off square to the line from the corner to the mitre's tip.
    let b = [(m[0] - e[0]) / reach, (m[1] - e[1]) / reach];
    let cut = |p: [f32; 2], d: [f32; 2]| {
        let k = d[0] * b[0] + d[1] * b[1];
        let t = (MITRE_LIMIT * h - ((p[0] - e[0]) * b[0] + (p[1] - e[1]) * b[1])) / k;
        [p[0] + d[0] * t, p[1] + d[1] * t]
    };
    let (x1, x2) = (cut(pw, u), cut(po, v));
    let mid = [(x1[0] + x2[0]) / 2.0, (x1[1] + x2[1]) / 2.0];
    vec![orient([e, pw, x1, mid]), orient([e, mid, x2, po])]
}

/// Twice the signed area of quadrilateral `c`.
fn area2(c: &[[f32; 2]; 4]) -> f32 {
    (0..4).map(|k| c[k][0] * c[(k + 1) % 4][1] - c[(k + 1) % 4][0] * c[k][1]).sum()
}

/// The footprints of walls `walls` (their corners) followed by their [`joints`].
pub fn footprints(walls: &[BuildingWall]) -> Vec<[[f32; 2]; 4]> {
    let mut out: Vec<[[f32; 2]; 4]> = walls.iter().map(BuildingWall::corners).collect();
    out.extend(joints(walls));
    out
}

/// The parts of the segment from `a` to `b` not inside a footprint of `shapes` (from
/// [`footprints`]) but the one at `skip` (walls at any angle, R7.6): where an outline of a
/// wall shows.
pub fn uncovered_by(a: [f32; 2], b: [f32; 2], shapes: &[[[f32; 2]; 4]], skip: usize) -> Vec<([f32; 2], [f32; 2])> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let mut ts = vec![0.0f32, 1.0];
    for c in shapes.iter().enumerate().filter(|(j, _)| *j != skip).map(|(_, c)| c) {
        for k in 0..4 {
            let (p, q) = (c[k], c[(k + 1) % 4]);
            let f = [q[0] - p[0], q[1] - p[1]];
            let den = d[0] * f[1] - d[1] * f[0];
            if den.abs() < 1e-9 {
                continue;
            }
            let pa = [p[0] - a[0], p[1] - a[1]];
            let (t, u) = ((pa[0] * f[1] - pa[1] * f[0]) / den, (pa[0] * d[1] - pa[1] * d[0]) / den);
            if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&t) {
                ts.push(t);
            }
        }
    }
    ts.sort_by(f32::total_cmp);
    let at = |t: f32| [a[0] + d[0] * t, a[1] + d[1] * t];
    let mut out: Vec<([f32; 2], [f32; 2])> = Vec::new();
    for w in ts.windows(2).filter(|w| w[1] - w[0] > 1e-5) {
        let m = at((w[0] + w[1]) / 2.0);
        if shapes.iter().enumerate().any(|(j, c)| j != skip && in_quad(c, m, 0.5)) {
            continue;
        }
        match out.last_mut() {
            Some(last) if (last.1[0] - at(w[0])[0]).abs() < 0.01 && (last.1[1] - at(w[0])[1]).abs() < 0.01 => last.1 = at(w[1]),
            _ => out.push((at(w[0]), at(w[1]))),
        }
    }
    out
}

/// [`area_at`] for walls at any angle: the edges of the footprints of the walls cut where
/// they cross, those between wall and free space kept, oriented with the free space on
/// their left and chained into loops; the loop round the point with the free space inside
/// is the area (its corners, points in line dropped).
fn area_at_any(walls: &[BuildingWall], q: [f32; 2]) -> Result<Vec<[f32; 2]>, String> {
    if walls.iter().any(|w| w.contains(q, 0.0)) {
        return Err(tr("The point is in a wall: click inside a room").to_string());
    }
    if walls.is_empty() {
        return Err(tr("No walls round the point").to_string());
    }
    // The pieces at the corners count as wall too (R15.1: else the wedge between the ends
    // of two walls at a slight angle is a slit of the room).
    let pieces_at = joints(walls);
    let in_wall = |p: [f32; 2]| walls.iter().any(|w| w.contains(p, 0.0)) || pieces_at.iter().any(|c| in_quad(c, p, 0.01));
    let segs: Vec<([f32; 2], [f32; 2])> = walls.iter().map(BuildingWall::corners).chain(pieces_at.iter().copied()).flat_map(|c| (0..4).map(move |k| (c[k], c[(k + 1) % 4]))).collect();
    // Every edge cut where another one crosses or touches it.
    let mut pieces: Vec<([f32; 2], [f32; 2])> = Vec::new();
    for (i, &(a, b)) in segs.iter().enumerate() {
        let d = [b[0] - a[0], b[1] - a[1]];
        let mut ts = vec![0.0f32, 1.0];
        for (j, &(c, e)) in segs.iter().enumerate() {
            if i == j {
                continue;
            }
            let f = [e[0] - c[0], e[1] - c[1]];
            let den = d[0] * f[1] - d[1] * f[0];
            let ca = [c[0] - a[0], c[1] - a[1]];
            if den.abs() < 1e-9 {
                // In line: the ends of the other one on this one.
                if (ca[0] * d[1] - ca[1] * d[0]).abs() < 1e-3 * d[0].hypot(d[1]) {
                    let dd = d[0] * d[0] + d[1] * d[1];
                    for p in [c, e] {
                        ts.push(((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / dd);
                    }
                }
                continue;
            }
            let t = (ca[0] * f[1] - ca[1] * f[0]) / den;
            let u = (ca[0] * d[1] - ca[1] * d[0]) / den;
            if (-1e-6..=1.0 + 1e-6).contains(&u) {
                ts.push(t);
            }
        }
        ts.retain(|t| (0.0..=1.0).contains(t));
        ts.sort_by(f32::total_cmp);
        ts.dedup_by(|x, y| (*x - *y).abs() * d[0].hypot(d[1]) < 0.05);
        for w in ts.windows(2) {
            let (p, r) = ([a[0] + d[0] * w[0], a[1] + d[1] * w[0]], [a[0] + d[0] * w[1], a[1] + d[1] * w[1]]);
            if (r[0] - p[0]).hypot(r[1] - p[1]) > 0.05 {
                pieces.push((p, r));
            }
        }
    }
    // Between wall and free space, the free space on the left.
    // (Near, not on one grid: points either side of a step of a grid would part, R15.1.)
    let near = |p: [f32; 2], q: [f32; 2]| (p[0] - q[0]).abs() < 0.1 && (p[1] - q[1]).abs() < 0.1;
    let mut edges: Vec<([f32; 2], [f32; 2])> = Vec::new();
    for (a, b) in pieces {
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = [(b[1] - a[1]) / l, -(b[0] - a[0]) / l];
        let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let (left, right) = (in_wall([m[0] + n[0] * 0.5, m[1] + n[1] * 0.5]), in_wall([m[0] - n[0] * 0.5, m[1] - n[1] * 0.5]));
        let e = match (left, right) {
            (false, true) => (a, b),
            (true, false) => (b, a),
            _ => continue,
        };
        if !edges.iter().any(|x| near(x.0, e.0) && near(x.1, e.1)) {
            edges.push(e);
        }
    }
    // Chained into loops, turning as far left as there is at a point several meet.
    let mut used = vec![false; edges.len()];
    let mut best: Option<(f32, Vec<[f32; 2]>)> = None;
    let inside = |poly: &[[f32; 2]], p: [f32; 2]| super::inside_outline(poly, p);
    for s in 0..edges.len() {
        if used[s] {
            continue;
        }
        let mut ring = vec![edges[s].0];
        let mut cur = s;
        used[s] = true;
        let mut closed = false;
        for _ in 0..edges.len() {
            let (a, b) = edges[cur];
            // Back at a point of the loop: closed there (a spur before it left out, R15.1:
            // slivers where walls meet at a slight angle).
            if let Some(k) = ring.iter().position(|&r| near(r, b)) {
                ring.drain(..k);
                closed = true;
                break;
            }
            ring.push(b);
            let din = [b[0] - a[0], b[1] - a[1]];
            let next = (0..edges.len()).filter(|&k| !used[k] && near(edges[k].0, b)).max_by(|&x, &y| {
                let turn = |k: usize| { let d = [edges[k].1[0] - b[0], edges[k].1[1] - b[1]]; (din[0] * d[1] - din[1] * d[0]).atan2(din[0] * d[0] + din[1] * d[1]) };
                // (Left of travel is the side n = (dz, -dx): a turn that way is negative here.)
                (-turn(x)).total_cmp(&(-turn(y)))
            });
            let Some(k) = next else { break };
            used[k] = true;
            cur = k;
        }
        if !closed || ring.len() < 3 || !inside(&ring, q) {
            continue;
        }
        // The free space inside the loop (not the walls round a free outside).
        let (a, b) = (ring[0], ring[1]);
        let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
        let probe = [(a[0] + b[0]) / 2.0 + (b[1] - a[1]) / l * 1.0, (a[1] + b[1]) / 2.0 - (b[0] - a[0]) / l * 1.0];
        if !inside(&ring, probe) {
            continue;
        }
        let area = bounds(&ring);
        let size = (area.1[0] - area.0[0]) * (area.1[1] - area.0[1]);
        if best.as_ref().is_none_or(|b| size < b.0) {
            best = Some((size, ring));
        }
    }
    let ring = best.ok_or_else(|| tr("The walls round the point are not closed").to_string())?.1;
    // Corners only: points in line with their neighbours go.
    let n = ring.len();
    Ok((0..n)
        .filter(|&k| {
            let (p, c, r) = (ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]);
            ((c[0] - p[0]) * (r[1] - c[1]) - (c[1] - p[1]) * (r[0] - c[0])).abs() > 0.01 * (c[0] - p[0]).hypot(c[1] - p[1]).max(1.0)
        })
        .map(|k| ring[k])
        .collect())
}

/// The area round point `q` of the floor plan that the walls close in (rectilinear,
/// walls along x or z): its corners. A door does not open the area (it is a room's
/// boundary); an area not closed all round is refused.
pub fn area_at(walls: &[BuildingWall], q: [f32; 2]) -> Result<Vec<[f32; 2]>, String> {
    // Walls at an angle (R7.6): the boundary of the free space round the point traced.
    let pts = if walls.iter().any(BuildingWall::slanted) { area_at_any(walls, q)? } else { area_at_square(walls, q)? };
    Ok(without_short_edges(pts))
}

/// Outline `pts` without edges shorter than [`MIN_WALL`] (R16.24: a wall drawn with its
/// end inside another one left a step of a few mm in the area, and the room refused it):
/// of the two corners of such an edge the one whose removal changes the area least goes,
/// then corners nearly in line.
fn without_short_edges(mut pts: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    let cross = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs();
    loop {
        let n = pts.len();
        if n <= 3 {
            return pts;
        }
        let len = |k: usize| (pts[(k + 1) % n][0] - pts[k][0]).hypot(pts[(k + 1) % n][1] - pts[k][1]);
        // Corners nearly in line first (under 3°, which a room takes for walls crossing).
        if let Some(k) = (0..n).find(|&k| {
            let (a, b, c) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
            cross(a, b, c) < 0.05 * len((k + n - 1) % n).max(1.0) * len(k).max(1.0)
        }) {
            pts.remove(k);
            continue;
        }
        let Some(k) = (0..n).filter(|&k| len(k) < MIN_WALL - 0.01).min_by(|&a, &b| len(a).total_cmp(&len(b))) else { return pts };
        let k1 = (k + 1) % n;
        let cost = |i: usize| cross(pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        pts.remove(if cost(k) <= cost(k1) { k } else { k1 });
    }
}

/// [`area_at`] for walls along x and z only: the free cells of a grid of the faces of the
/// walls filled from the point.
fn area_at_square(walls: &[BuildingWall], q: [f32; 2]) -> Result<Vec<[f32; 2]>, String> {
    let rects: Vec<([f32; 2], [f32; 2])> = walls.iter().map(BuildingWall::rect).collect();
    if rects.iter().any(|(lo, hi)| q[0] > lo[0] && q[0] < hi[0] && q[1] > lo[1] && q[1] < hi[1]) {
        return Err(tr("The point is in a wall: click inside a room").to_string());
    }
    let mut xs: Vec<f32> = rects.iter().flat_map(|(lo, hi)| [lo[0], hi[0]]).collect();
    let mut zs: Vec<f32> = rects.iter().flat_map(|(lo, hi)| [lo[1], hi[1]]).collect();
    if xs.is_empty() {
        return Err(tr("No walls round the point").to_string());
    }
    let (blo, bhi) = (xs.iter().copied().fold(f32::MAX, f32::min), xs.iter().copied().fold(f32::MIN, f32::max));
    let (zlo, zhi) = (zs.iter().copied().fold(f32::MAX, f32::min), zs.iter().copied().fold(f32::MIN, f32::max));
    xs.extend([blo - 1000.0, bhi + 1000.0]);
    zs.extend([zlo - 1000.0, zhi + 1000.0]);
    for v in [&mut xs, &mut zs] {
        v.sort_by(f32::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    }
    let (nx, nz) = (xs.len() - 1, zs.len() - 1);
    let solid = |i: usize, j: usize| {
        let c = [(xs[i] + xs[i + 1]) / 2.0, (zs[j] + zs[j + 1]) / 2.0];
        rects.iter().any(|(lo, hi)| c[0] > lo[0] && c[0] < hi[0] && c[1] > lo[1] && c[1] < hi[1])
    };
    let cell = |v: &[f32], x: f32| v.windows(2).position(|w| x >= w[0] && x <= w[1]);
    let (Some(i0), Some(j0)) = (cell(&xs, q[0]), cell(&zs, q[1])) else { return Err(tr("No walls round the point").to_string()) };
    let mut fill = vec![false; nx * nz];
    let mut stack = vec![(i0, j0)];
    while let Some((i, j)) = stack.pop() {
        if fill[j * nx + i] || solid(i, j) {
            continue;
        }
        if i == 0 || j == 0 || i + 1 == nx || j + 1 == nz {
            return Err(tr("The walls round the point are not closed").to_string());
        }
        fill[j * nx + i] = true;
        stack.extend([(i - 1, j), (i + 1, j), (i, j - 1), (i, j + 1)]);
    }
    // The boundary of the filled cells, edge by edge with the area on the left, chained.
    let on = |i: isize, j: isize| i >= 0 && j >= 0 && (i as usize) < nx && (j as usize) < nz && fill[j as usize * nx + i as usize];
    let mut edges: Vec<([usize; 2], [usize; 2])> = Vec::new();
    for j in 0..nz {
        for i in 0..nx {
            if !fill[j * nx + i] {
                continue;
            }
            let (ii, jj) = (i as isize, j as isize);
            if !on(ii, jj - 1) {
                edges.push(([i, j], [i + 1, j]));
            }
            if !on(ii + 1, jj) {
                edges.push(([i + 1, j], [i + 1, j + 1]));
            }
            if !on(ii, jj + 1) {
                edges.push(([i + 1, j + 1], [i, j + 1]));
            }
            if !on(ii - 1, jj) {
                edges.push(([i, j + 1], [i, j]));
            }
        }
    }
    // The outer loop: the one through the lowest corner.
    let start = *edges.iter().map(|(a, _)| a).min_by_key(|a| (a[1], a[0])).ok_or_else(|| tr("No walls round the point").to_string())?;
    let mut ring = vec![start];
    let mut at = start;
    while let Some(k) = edges.iter().position(|(a, _)| *a == at) {
        let (_, b) = edges.swap_remove(k);
        if b == start {
            break;
        }
        ring.push(b);
        at = b;
    }
    let pts: Vec<[f32; 2]> = ring.iter().map(|c| [xs[c[0]], zs[c[1]]]).collect();
    // Corners only: points on a straight line go.
    let n = pts.len();
    let corners: Vec<[f32; 2]> = (0..n)
        .filter(|&k| {
            let (p, c, nn) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
            !(((p[0] - c[0]).abs() < 0.01 && (nn[0] - c[0]).abs() < 0.01) || ((p[1] - c[1]).abs() < 0.01 && (nn[1] - c[1]).abs() < 0.01))
        })
        .map(|k| pts[k])
        .collect();
    Ok(corners)
}

/// Adds a space to level `level`: the area the walls close in round point `at`, or the
/// polygon `outline` (building floor plan, at right angles); a room or, `outdoor`, an
/// outdoor area named `name` (its location identifier). Gives the index of its room.
pub fn add_space(prj: &mut Project, level: u64, name: &str, at: Option<[f32; 2]>, outline: Option<Vec<[f32; 2]>>, outdoor: bool) -> Result<usize, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(tr("A room needs a name").to_string());
    }
    if prj.layout.enclosures.iter().any(|e| e.name == name) {
        return Err(tr_fmt!("Room {} exists already", name));
    }
    let lv = level_of(prj, level)?;
    let pts = match (at, outline) {
        (_, Some(o)) => o,
        (Some(q), None) => area_at(&lv.walls, q)?,
        (None, None) => return Err(tr("Give a point inside the walls or the corners of the area").to_string()),
    };
    normalize_outline(&pts)?;
    // An outdoor area belongs to the site, not to the building (R7.17): a room on no
    // level, where the corners are in the plant.
    if outdoor && !super::buildings::is_grounds_level(&prj.layout, level) {
        let (bi, _) = find_level(&prj.layout, level).ok_or_else(|| tr("No such level").to_string())?;
        let b = &prj.layout.buildings[bi];
        let (lo, _) = bounds(&pts);
        let q = super::buildings::building_pose(b).apply([lo[0], 0.0, lo[1]]);
        let angle = b.site.angle;
        let ri = super::buildings::add_room(prj, name, None)?;
        let local: Vec<[f32; 2]> = pts.iter().map(|p| [p[0] - lo[0], p[1] - lo[1]]).collect();
        let e = &mut prj.layout.enclosures[ri];
        e.outdoor = true;
        e.site = Some(SitePlace { x: q[0], z: q[2], angle });
        super::set_outline(e, &local)?;
        return Ok(ri);
    }
    let id = prj.new_id();
    level_mut(prj, level)?.spaces.push(Space { id, name: name.to_string(), outline: pts, seed: at, outdoor });
    sync(prj, level)?;
    prj.layout.enclosures.iter().position(|e| e.space == id).ok_or_else(|| tr_fmt!("Room {} could not be made", name))
}

/// Removes space `id` of level `level` with its room (and what is in the room).
pub fn remove_space(prj: &mut Project, level: u64, id: u64) -> Result<(), String> {
    let lv = level_mut(prj, level)?;
    let n = lv.spaces.len();
    lv.spaces.retain(|s| s.id != id);
    if lv.spaces.len() == n {
        return Err(tr_fmt!("No room {}", id));
    }
    sync(prj, level)
}

/// How a door's leaf opens seen from the other side of its wall: left and right, in and
/// out change.
fn mirrored(s: Swing) -> Swing {
    match s {
        Swing::LeftIn => Swing::RightOut,
        Swing::RightIn => Swing::LeftOut,
        Swing::LeftOut => Swing::RightIn,
        Swing::RightOut => Swing::LeftIn,
        Swing::SlideLeft => Swing::SlideRight,
        Swing::SlideRight => Swing::SlideLeft,
        Swing::DoubleIn => Swing::DoubleOut,
        Swing::DoubleOut => Swing::DoubleIn,
    }
}

/// The cutouts of room `e` (at `origin` of the floor plan) made from the openings of the
/// walls along its walls: on each wall of the room whose face is the face of a
/// [`BuildingWall`], at the place of the opening seen from inside the room.
fn derived_cutouts(e: &Enclosure, origin: [f32; 2], walls: &[BuildingWall]) -> Vec<PanelItem> {
    let mut out = Vec::new();
    for (n, rw) in room_walls(e).iter().enumerate() {
        let (start, right) = (rw.start(), rw.right());
        let s = [start[0] + origin[0], start[1] + origin[1]];
        let len = rw.length();
        for w in walls {
            let d = w.dir();
            // Parallel, its face where the room's wall is.
            if (d[0] * right[0] + d[1] * right[1]).abs() < 0.999 {
                continue;
            }
            let off = (s[0] - w.a[0]) * w.left()[0] + (s[1] - w.a[1]) * w.left()[1];
            if (off.abs() - w.thickness / 2.0).abs() > 1.0 {
                continue;
            }
            // The room is on the side of the wall its face is on.
            let room_left = off > 0.0;
            for o in &w.openings {
                let (p0, p1) = (w.at(o.at, off), w.at(o.at + o.width, off));
                let along = |p: [f32; 2]| (p[0] - s[0]) * right[0] + (p[1] - s[1]) * right[1];
                let (x0, x1) = (along(p0).min(along(p1)), along(p0).max(along(p1)));
                if x1 <= 0.5 || x0 >= len - 0.5 {
                    continue;
                }
                let swing = if room_left == o.left { o.swing } else { mirrored(o.swing) };
                let y = e.height - o.sill - o.height;
                out.push(PanelItem { kind: ItemKind::Cutout, opening: o.opening, face: Face::Wall(n as u16), x: x0, y, w: x1 - x0, h: o.height, z: -w.thickness, d: w.thickness, swing, class: format!("{DERIVED}{}", o.id), ..Default::default() });
            }
            // A room boundary (R16.10): open from the floor to the ceiling, like a window
            // front no device goes on.
            if w.bound {
                let along = |p: [f32; 2]| (p[0] - s[0]) * right[0] + (p[1] - s[1]) * right[1];
                let (x0, x1) = (along(w.a).min(along(w.b)).max(0.0), along(w.a).max(along(w.b)).min(len));
                if x1 - x0 > 0.5 {
                    out.push(PanelItem { kind: ItemKind::Cutout, opening: Opening::Window, face: Face::Wall(n as u16), x: x0, y: 0.0, w: x1 - x0, h: e.height, z: -w.thickness, d: w.thickness, class: format!("{DERIVED}bound{}", w.id), ..Default::default() });
                }
            }
        }
    }
    out
}

/// Makes the rooms of level `level` from its spaces: a room for each space with its
/// outline (an area found from the walls again from its point), its doors and windows
/// from the walls on its boundary; rooms whose space is gone go. Rooms with outlines of
/// their own stay as they are.
pub fn sync(prj: &mut Project, level: u64) -> Result<(), String> {
    sync_moved(prj, level, None)
}

/// [`sync`] after wall `moved.0` (as it was) moved by `moved.1`: the devices on it go
/// with it (R12.1: not onto the next wall where it was).
fn sync_moved(prj: &mut Project, level: u64, moved: Option<(&BuildingWall, [f32; 2])>) -> Result<(), String> {
    nodes::fill_corners(&mut level_mut(prj, level)?.walls);
    fit_fronts(prj, level)?;
    // Where the devices on the walls of the rooms are in the building: they go back onto
    // the wall there when the rooms change (the numbers of their walls may change).
    let mut anchors = wall_anchors(prj, level);
    // A device pushed aside by a door or window tries its own place again (R10.8).
    let wanted = level_of(prj, level)?.wanted.clone();
    for a in &mut anchors {
        if let Some(q) = wanted.get(&a.0) {
            a.1 = *q;
        }
        if let Some((w, by)) = moved {
            if axis_gap(w, a.1) <= w.thickness / 2.0 + 50.0 {
                a.1 = [a.1[0] + by[0], a.1[1] + by[1]];
            }
        }
    }
    let mut cabinets = cabinet_anchors(prj, level);
    // A cabinet hanging on the wall moved goes along with it (R16.20).
    if let Some((w, by)) = moved {
        for c in cabinets.iter_mut().filter(|c| enclosure_by_id(prj, c.0).is_some_and(|ci| super::wall_mounted(&prj.layout.enclosures[ci]))) {
            if axis_gap(w, c.4) <= w.thickness / 2.0 + 50.0 {
                for q in [&mut c.1, &mut c.3, &mut c.4] {
                    *q = [q[0] + by[0], q[1] + by[1]];
                }
            }
        }
    }
    let lv = level_of(prj, level)?.clone();
    let height = room_height_on(&prj.layout, level);
    // Spaces found from their point follow the walls (an area no longer closed keeps its
    // outline).
    let mut spaces = lv.spaces.clone();
    for s in &mut spaces {
        // A point left outside its room by the walls moved: another one inside where the
        // room was (R15.1).
        if let Some(q) = nodes::seed_after(s, &lv.spaces, &lv.walls) {
            if let Ok(o) = area_at(&lv.walls, q) {
                (s.seed, s.outline) = (Some(q), o);
            }
        }
    }
    join_same_areas(prj, &mut spaces);
    level_mut(prj, level)?.spaces = spaces.clone();
    let ids: Vec<u64> = spaces.iter().map(|s| s.id).collect();
    prj.layout.enclosures.retain(|e| !(e.is_room() && e.space != 0 && e.level == level && !ids.contains(&e.space)));
    for s in &spaces {
        let Ok(pts) = normalize_outline(&s.outline) else { continue };
        let (lo, _) = bounds(&s.outline);
        let local: Vec<[f32; 2]> = pts.iter().map(|q| [q[0] - lo[0], q[1] - lo[1]]).collect();
        let ri = match prj.layout.enclosures.iter().position(|e| e.space == s.id) {
            Some(ri) => ri,
            None => {
                let mut e = super::new_room(prj, &s.name, 1000.0, 1000.0, height);
                e.space = s.id;
                prj.layout.enclosures.push(e);
                prj.layout.enclosures.len() - 1
            }
        };
        let e = &mut prj.layout.enclosures[ri];
        e.kind = EnclosureKind::Room;
        e.name = s.name.clone();
        e.outdoor = s.outdoor;
        e.height = height;
        super::set_outline(e, &local)?;
        if e.level != level || e.site != Some(SitePlace { x: lo[0], z: lo[1], angle: 0.0 }) {
            set_room_level(prj, ri, Some(level), Some(SitePlace { x: lo[0], z: lo[1], angle: 0.0 }))?;
        }
        // The derived cutouts again, keeping the ids of those there were.
        let e = &prj.layout.enclosures[ri];
        let old: Vec<(String, u64)> = e.items.iter().filter(|i| i.class.starts_with(DERIVED)).map(|i| (i.class.clone(), i.id)).collect();
        let mut new = if s.outdoor { Vec::new() } else { derived_cutouts(e, lo, &lv.walls) };
        for it in &mut new {
            it.id = old.iter().find(|(c, _)| *c == it.class).map(|(_, id)| *id).unwrap_or(0);
        }
        for it in new.iter_mut().filter(|i| i.id == 0) {
            it.id = prj.new_id();
        }
        let e = &mut prj.layout.enclosures[ri];
        e.items.retain(|i| !i.class.starts_with(DERIVED));
        e.items.extend(new);
        // The thickness of the wall behind each of its walls: its outside is there.
        e.outer = room_walls(e)
            .iter()
            .map(|w| {
                let m = [(w.a[0] + w.b[0]) / 2.0 + lo[0] - w.normal[0] * 2.0, (w.a[1] + w.b[1]) / 2.0 + lo[1] - w.normal[1] * 2.0];
                let Some(bw) = lv.walls.iter().find(|bw| bw.contains(m, -0.5)) else { return super::ROOM_WALL };
                // With the facade where the room is on the inside of an outer wall.
                let r = [m[0] + w.normal[0] * 52.0, m[1] + w.normal[1] * 52.0];
                let n = bw.left();
                let room_side = ((r[0] - bw.a[0]) * n[0] + (r[1] - bw.a[1]) * n[1]).signum();
                bw.thickness + if facade_side(&lv, bw) == Some(-room_side) { bw.facade } else { 0.0 }
            })
            .collect();
    }
    rehome(prj, level, &anchors);
    let pushed = reanchor(prj, level, &anchors);
    // Where the devices pushed aside want to be, until they are there again; also those
    // whose place is in no room for now (a wall drawn across their room, its other side
    // not a room yet: they go there when it is, R16.25).
    let strayed: Vec<u64> = anchors.iter().filter(|a| !a.2 && room_of_anchor(prj, level, a).is_none()).map(|a| a.0).collect();
    let lv = level_mut(prj, level)?;
    lv.wanted = anchors.iter().filter(|a| pushed.contains(&a.0) || strayed.contains(&a.0)).map(|a| (a.0, a.1)).collect();
    recabinet(prj, level, &cabinets);
    Ok(())
}

/// The cabinets standing in the rooms of level `level`: the first of each line-up, its
/// place in the building's floor plan (x, z of its rear left corner), its angle, its
/// middle and the middle of its rear there.
fn cabinet_anchors(prj: &Project, level: u64) -> Vec<Cabinet> {
    let layout = &prj.layout;
    let mut out = Vec::new();
    for ri in rooms_on(layout, level).into_iter().filter(|&ri| layout.enclosures[ri].space != 0) {
        let Some(site) = layout.enclosures[ri].site else { continue };
        for ci in super::cabinets_in(layout, ri).into_iter().filter(|&ci| layout.enclosures[ci].room != 0) {
            if let Some(p) = super::room_place(prj, ci) {
                let f = super::footprint(prj, ri, ci);
                let mid = [(f[0][0] + f[2][0]) / 2.0 + site.x, (f[0][1] + f[2][1]) / 2.0 + site.z];
                let rear = [(f[0][0] + f[1][0]) / 2.0 + site.x, (f[0][1] + f[1][1]) / 2.0 + site.z];
                out.push((layout.enclosures[ci].id, [p.x + site.x, p.z + site.z], p.angle, mid, rear));
            }
        }
    }
    out
}

/// The cabinets of `cabinets` at their place in the building again, in the room they
/// stand in now, pushed back inside it where its walls moved in (R8.5: a cabinet never
/// stands in a wall).
/// A cabinet of [`cabinet_anchors`]: its id (rooms merged by a wall taken away shift
/// the indices, R19), rear left corner, angle, middle and
/// middle of its rear.
type Cabinet = (u64, [f32; 2], f32, [f32; 2], [f32; 2]);

/// The index of the enclosure `id` now.
fn enclosure_by_id(prj: &Project, id: u64) -> Option<usize> {
    prj.layout.enclosures.iter().position(|e| e.id == id)
}

fn recabinet(prj: &mut Project, level: u64, cabinets: &[Cabinet]) {
    for &(id, at, angle, mid, _) in cabinets {
        let Some(ci) = enclosure_by_id(prj, id) else { continue };
        // In the room its middle is in now (a wall drawn across its room, R16.25), else
        // in its own.
        let Some(room) = room_with(prj, level, mid).or_else(|| super::room_of(&prj.layout, ci)) else { continue };
        let Some(site) = prj.layout.enclosures[room].site else { continue };
        let mut place = SitePlace { x: at[0] - site.x, z: at[1] - site.z, angle };
        // Its middle in no room for now (the other side of a wall drawn across its room
        // not a room yet): it stays where it is until that is one (R17.11).
        if room_with(prj, level, mid).is_none() {
            let _ = super::set_room(prj, ci, Some(room), Some(place));
            continue;
        }
        // A cabinet on a wall stays on it, turned with it where it slants now (R16.20).
        let hung = super::wall_mounted(&prj.layout.enclosures[ci]);
        if hung {
            place = super::against_wall(prj, room, ci, place);
            place = off_wall_openings(prj, level, room, ci, place);
        }
        if super::set_room(prj, ci, Some(room), Some(place)).is_err() || hung {
            continue;
        }
        let corners: Vec<[f32; 2]> = super::lineup_of(&prj.layout, ci).into_iter().flat_map(|c| super::footprint(prj, room, c)).collect();
        let (lo, hi) = bounds(&corners);
        let (rlo, rhi) = bounds(&outline(&prj.layout.enclosures[room]));
        let shift = |lo: f32, hi: f32, min: f32, max: f32| if hi - lo > max - min { 0.0 } else if lo < min { min - lo } else if hi > max { max - hi } else { 0.0 };
        let (dx, dz) = (shift(lo[0], hi[0], rlo[0], rhi[0]), shift(lo[1], hi[1], rlo[1], rhi[1]));
        if dx.abs() > 0.01 || dz.abs() > 0.01 {
            place.x += dx;
            place.z += dz;
            let _ = super::set_room(prj, ci, Some(room), Some(place));
        }
    }
}

/// Place `place` of cabinet `ci` hanging on a wall of room `room` moved along that wall
/// out of its doors and windows (R18.6, like the devices, R8.6): beside the nearer edge,
/// 50 mm off; under a window it may stay.
pub fn off_wall_openings(prj: &mut Project, level: u64, room: usize, ci: usize, mut place: SitePlace) -> SitePlace {
    let Some(site) = prj.layout.enclosures[room].site else { return place };
    let Ok(lv) = level_of(prj, level) else { return place };
    let walls = lv.walls.clone();
    let e = &prj.layout.enclosures[ci];
    let top = e.elevation.unwrap_or(0.0) + e.height;
    for _ in 0..4 {
        let _ = super::set_room(prj, ci, Some(room), Some(place));
        let f = super::footprint(prj, room, ci).map(|q| [q[0] + site.x, q[1] + site.z]);
        let rear = [(f[0][0] + f[1][0]) / 2.0, (f[0][1] + f[1][1]) / 2.0];
        let Some(w) = walls.iter().filter(|w| !w.glass && !w.bound).find(|w| axis_gap(w, rear) <= w.thickness / 2.0 + 50.0) else { break };
        let d = w.dir();
        let along = |q: [f32; 2]| (q[0] - w.a[0]) * d[0] + (q[1] - w.a[1]) * d[1];
        let (lo, hi) = f.iter().map(|&q| along(q)).fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
        let Some(o) = w.openings.iter().find(|o| (o.opening == Opening::Door || o.sill < top) && lo < o.at + o.width && hi > o.at) else { break };
        let (before, after) = (o.at - 50.0 - hi, o.at + o.width + 50.0 - lo);
        let by = if (before.abs() <= after.abs() && o.at - 50.0 - (hi - lo) >= 0.0) || o.at + o.width + 50.0 + (hi - lo) > w.length() { before } else { after };
        place.x += d[0] * by;
        place.z += d[1] * by;
    }
    place
}

/// The side of wall `w` of level `lv` its facade is on (R15.25): 1 to its left, -1 to its
/// right, the side with no room where the other one has one; `None` for a wall with no
/// facade, between two rooms or with no room beside it.
pub fn facade_side(lv: &Level, w: &BuildingWall) -> Option<f32> {
    if w.facade <= 0.0 || w.glass {
        return None;
    }
    outer_side(lv, w)
}

/// The facade of wall `w` of level `lv` as a band on its outside (R15.25): its corners
/// along the face of the wall from its start, its end, then along the outer line back;
/// at an end where it meets the facade of another wall at an angle it goes on to where
/// their outer lines meet, so that the corner of the house is filled (R16.28). With it,
/// whether each end (start, end) meets another facade so.
pub fn facade_band(lv: &Level, w: &BuildingWall) -> Option<([[f32; 2]; 4], [bool; 2])> {
    let side = facade_side(lv, w)?;
    let (len, h, d) = (w.length(), w.thickness / 2.0, w.dir());
    let outer = w.at(0.0, side * (h + w.facade));
    let cross = |a: [f32; 2], b: [f32; 2]| a[0] * b[1] - a[1] * b[0];
    let mut ends = [(0.0, false), (len, false)];
    for (k, (u, met)) in ends.iter_mut().enumerate() {
        let tip = w.at(*u, 0.0);
        for o in lv.walls.iter().filter(|o| o.id != w.id) {
            let Some(os) = facade_side(lv, o) else { continue };
            let od = o.dir();
            let k_ = cross(d, od);
            if k_.abs() < 0.5 {
                continue;
            }
            // (The end on the other wall or at its end.)
            let t = ((tip[0] - o.a[0]) * od[0] + (tip[1] - o.a[1]) * od[1]).clamp(0.0, o.length());
            let near = o.at(t, 0.0);
            if (near[0] - tip[0]).hypot(near[1] - tip[1]) > (o.thickness + w.thickness) / 2.0 + 1.0 {
                continue;
            }
            let p2 = o.at(0.0, os * (o.thickness / 2.0 + o.facade));
            let at = cross([p2[0] - outer[0], p2[1] - outer[1]], od) / k_;
            // Out beyond this end, not far.
            let beyond = if k == 0 { -at } else { at - len };
            if beyond > -1.0 && beyond <= o.thickness + o.facade + 1.0 {
                *u = at;
                *met = true;
            }
        }
    }
    let [(u0, met0), (u1, met1)] = ends;
    let (inner, out) = (side * h, side * (h + w.facade));
    Some(([w.at(u0, inner), w.at(u1, inner), w.at(u1, out), w.at(u0, out)], [met0, met1]))
}

/// The facade of wall `w` of level `lv` as solids `height` mm high (R15.25): its band
/// ([`facade_band`]) cut at the openings of the wall like the wall ([`pieces`]), each
/// piece as its outline in the plan, from and to the height above the floor.
pub fn facade_pieces(lv: &Level, w: &BuildingWall, height: f32) -> Vec<(Vec<[f32; 2]>, f32, f32)> {
    let Some(([a, b, ..], _)) = facade_band(lv, w) else { return Vec::new() };
    let Some(side) = facade_side(lv, w) else { return Vec::new() };
    let d = w.dir();
    let u_of = |q: [f32; 2]| (q[0] - w.a[0]) * d[0] + (q[1] - w.a[1]) * d[1];
    let (start, end, len) = (u_of(a), u_of(b), w.length());
    let (inner, out) = (side * w.thickness / 2.0, side * (w.thickness / 2.0 + w.facade));
    pieces(w, height)
        .into_iter()
        .map(|(u0, u1, y0, y1)| {
            let u0 = if u0 <= 0.5 { start } else { u0 };
            let u1 = if u1 >= len - 0.5 { end } else { u1 };
            (vec![w.at(u0, inner), w.at(u1, inner), w.at(u1, out), w.at(u0, out)], y0, y1)
        })
        .collect()
}

/// The window of wall `w` that makes it a window front: from the floor over its length
/// (R17.6: the window of a wall marked [`BuildingWall::glass`]).
pub fn window_front(w: &BuildingWall) -> Option<&WallOpening> {
    w.openings.iter().find(|o| o.opening == Opening::Window && (w.glass || (o.sill <= 0.5 && o.width >= w.length() - 1000.0)))
}

/// Room left between the glass of a window front and the walls at its ends, mm.
const FRONT_MARGIN: f32 = 50.0;

/// The glass of window front `w` among `walls` (R17.6): from where the walls at its ends
/// leave it free, (start, width); `None` where too short for glass.
fn front_span(walls: &[BuildingWall], w: &BuildingWall) -> Option<(f32, f32)> {
    let len = w.length();
    let (mut lo, mut hi) = (0.0f32, len);
    for (c0, c1) in blocked_stretches(walls, w) {
        if c1 <= lo + 1.0 || c0 >= hi - 1.0 {
            continue;
        }
        if (c0 + c1) / 2.0 < len / 2.0 {
            lo = lo.max(c1);
        } else {
            hi = hi.min(c0);
        }
    }
    let (lo, hi) = (lo + FRONT_MARGIN, hi - FRONT_MARGIN);
    (hi - lo >= 300.0).then_some((lo, hi - lo))
}

/// The lengths of wall `w` among `walls` between the walls at its ends (R17.3): clear,
/// between their faces it meets first, and outside, between their far faces; its length
/// at an end with no wall.
pub fn face_lengths(walls: &[BuildingWall], w: &BuildingWall) -> (f32, f32) {
    let len = w.length();
    let (mut lo, mut hi, mut out_lo, mut out_hi) = (0.0f32, len, 0.0f32, len);
    for (c0, c1) in blocked_stretches(walls, w) {
        if (c0 + c1) / 2.0 < len / 2.0 {
            lo = lo.max(c1);
            out_lo = out_lo.min(c0);
        } else {
            hi = hi.min(c0);
            out_hi = out_hi.max(c1);
        }
    }
    ((hi - lo).max(0.0), out_hi - out_lo)
}

/// Fits the window of every window front of level `level` to its length (R17.6: a window
/// front gets longer with its glass, not with a piece of wall); a wall of an older project
/// with a window from the floor over nearly all its length becomes a window front.
fn fit_fronts(prj: &mut Project, level: u64) -> Result<(), String> {
    let walls = level_of(prj, level)?.walls.clone();
    for w in walls.iter().filter(|w| !w.bound && (w.glass || window_front(w).is_some())) {
        let span = front_span(&walls, w);
        let old = window_front(w).cloned();
        let id = match &old {
            Some(o) => o.id,
            None => prj.new_id(),
        };
        let height = old.as_ref().map_or(DOOR_SIZE.1, |o| o.height);
        if let Some(x) = level_mut(prj, level)?.walls.iter_mut().find(|x| x.id == w.id) {
            x.glass = true;
            x.openings.clear();
            if let Some((at, width)) = span {
                x.openings.push(WallOpening { id, opening: Opening::Window, at, width, height, sill: 0.0, swing: Swing::LeftIn, left: true });
            }
        }
    }
    Ok(())
}

/// What a path of a level drawn as a wall is (R17.1, R17.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallKind {
    /// A wall with its doors and windows.
    Wall,
    /// Glass from end to end.
    WindowFront,
    /// No wall: it closes a room with the walls ([`add_bound`]).
    Bound,
    /// A garden fence closing an area like a room boundary (R17.12).
    Fence,
}

impl WallKind {
    /// The kind of wall `w`.
    pub fn of(w: &BuildingWall) -> Self {
        if w.bound && w.fence {
            Self::Fence
        } else if w.bound {
            Self::Bound
        } else if w.glass || window_front(w).is_some() {
            Self::WindowFront
        } else {
            Self::Wall
        }
    }

    /// The kind named `name` (`wall`, `window_front`, `room_boundary`, `fence`).
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "wall" => Some(Self::Wall),
            "window_front" => Some(Self::WindowFront),
            "room_boundary" | "bound" => Some(Self::Bound),
            "fence" => Some(Self::Fence),
            _ => None,
        }
    }
}

/// Makes wall `id` of level `level` a wall, a window front, a room boundary (R17.1) or a
/// garden fence (R17.12):
/// it keeps its thickness, or gets `thickness` (a room boundary drawn as one: an outer
/// wall's without); a window
/// front or a room boundary loses its doors and windows, a room boundary its facade.
pub fn set_wall_kind(prj: &mut Project, level: u64, id: u64, kind: WallKind, thickness: Option<f32>) -> Result<(), String> {
    let lv = level_mut(prj, level)?;
    let w = lv.walls.iter_mut().find(|w| w.id == id).ok_or_else(|| tr_fmt!("No wall {}", id))?;
    let was = WallKind::of(w);
    if was == kind && thickness.is_none() {
        return Ok(());
    }
    match kind {
        WallKind::Bound | WallKind::Fence => {
            // (Its thickness stays: the walls ending at its faces keep the room closed.)
            (w.bound, w.glass, w.facade, w.fence) = (true, false, 0.0, kind == WallKind::Fence);
            w.openings.clear();
        }
        WallKind::Wall | WallKind::WindowFront => {
            if (w.bound && w.thickness <= BOUND) || thickness.is_some() {
                let t = thickness.unwrap_or(OUTER_WALL);
                check_wall(w.a, w.b, t)?;
                w.thickness = t;
            }
            (w.bound, w.fence) = (false, false);
            w.glass = kind == WallKind::WindowFront;
            if w.glass {
                w.facade = 0.0;
            }
            if was == WallKind::WindowFront || kind == WallKind::WindowFront {
                w.openings.clear();
            }
        }
    }
    sync(prj, level)
}

/// The item is the stand-in of a room boundary in its room (R16.10): a window over the
/// whole wall that keeps devices off it ([`super::glazed`]), never drawn.
pub fn is_bound_cutout(it: &PanelItem) -> bool {
    it.class.strip_prefix(DERIVED).is_some_and(|c| c.starts_with("bound"))
}

/// The box of a door or window of a room's wall turned with the wall, `proud` mm out of
/// both of its surfaces (placed like a model, [`super::place_triangles`]); `None` on a
/// wall along an axis, where its box ([`super::item_box`]) is the same.
pub fn turned_cutout(e: &Enclosure, it: &PanelItem, proud: f32) -> Option<Vec<crate::parts::vec3::Tri>> {
    if !e.is_room() || it.kind != ItemKind::Cutout || !it.face.is_wall() {
        return None;
    }
    let [_, u, ..] = super::face_frame(e, it.face);
    if u[0].abs() < 1e-4 || u[2].abs() < 1e-4 {
        return None;
    }
    let tris = super::plate_box([it.x, it.y, it.z - proud], [it.x + it.w, it.y + it.h, it.z + it.d + proud]);
    Some(super::place_triangles(e, it, tris))
}

/// The glass round one corner of two window fronts: its panes and its lines.
pub type GlassCorner = (Vec<[[f32; 2]; 4]>, Vec<[[f32; 2]; 2]>);

/// Glass round a corner where two window fronts of level `lv` meet (R16.8): no wall left
/// between their windows. For each such corner, the two areas from the end of each window
/// to the corner (to clear) and the lines of the glass on to the corner: its two faces and
/// its middle, of both walls, meeting there.
pub fn glass_corners(lv: &Level) -> Vec<GlassCorner> {
    let cross = |a: [f32; 2], b: [f32; 2]| a[0] * b[1] - a[1] * b[0];
    // Where the line of `w` at `off` from its axis meets that of `o` at `oo`, along `w`.
    let meet = |w: &BuildingWall, off: f32, o: &BuildingWall, oo: f32| {
        let (p1, p2, od) = (w.at(0.0, off), o.at(0.0, oo), o.dir());
        cross([p2[0] - p1[0], p2[1] - p1[1]], od) / cross(w.dir(), od)
    };
    let mut out = Vec::new();
    for c in corner_fronts(lv) {
        let (w, o) = (&lv.walls[c.w], &lv.walls[c.o]);
        let (wh, oh) = (w.thickness / 2.0, o.thickness / 2.0);
        let (ws, os) = (c.ws, c.os);
        let mut quads = Vec::new();
        let mut lines = Vec::new();
        let mut corner = [[0.0f32; 2]; 3];
        for (k, f) in [1.0f32, 0.0, -1.0].into_iter().enumerate() {
            let u = meet(w, ws * wh * f, o, os * oh * f);
            corner[k] = w.at(u, ws * wh * f);
            lines.push([w.at(c.wend, ws * wh * f), corner[k]]);
            lines.push([corner[k], o.at(c.oend, os * oh * f)]);
        }
        quads.push([w.at(c.wend, ws * wh), corner[0], corner[2], w.at(c.wend, -ws * wh)]);
        quads.push([corner[0], o.at(c.oend, os * oh), o.at(c.oend, -os * oh), corner[2]]);
        out.push((quads, lines));
    }
    out
}

/// Two window fronts of a level meeting at a corner: their indices, the end of each at the
/// corner (`wu`, `ou`), where its glass ends there (`wend`, `oend`) and its outside.
struct CornerFronts {
    w: usize,
    wu: f32,
    wend: f32,
    ws: f32,
    o: usize,
    ou: f32,
    oend: f32,
    os: f32,
}

/// The corners of level `lv` where two window fronts meet (R16.8).
fn corner_fronts(lv: &Level) -> Vec<CornerFronts> {
    let cross = |a: [f32; 2], b: [f32; 2]| a[0] * b[1] - a[1] * b[0];
    let mut out = Vec::new();
    for (i, w) in lv.walls.iter().enumerate() {
        let (Some(wf), Some(ws)) = (window_front(w), outer_side(lv, w)) else { continue };
        for (j, o) in lv.walls.iter().enumerate().skip(i + 1) {
            let (Some(of), Some(os)) = (window_front(o), outer_side(lv, o)) else { continue };
            if cross(w.dir(), o.dir()).abs() < 0.5 {
                continue;
            }
            // The ends of both at the corner: within reach of each other.
            let reach = (w.thickness + o.thickness) / 2.0 + 1.0;
            let Some((wu, ou)) = [(0.0, 0.0), (0.0, o.length()), (w.length(), 0.0), (w.length(), o.length())].into_iter().find(|&(a, b)| {
                let (p, q) = (w.at(a, 0.0), o.at(b, 0.0));
                (p[0] - q[0]).hypot(p[1] - q[1]) <= reach * std::f32::consts::SQRT_2
            }) else {
                continue;
            };
            let wend = if wu == 0.0 { wf.at } else { wf.at + wf.width };
            let oend = if ou == 0.0 { of.at } else { of.at + of.width };
            out.push(CornerFronts { w: i, wu, wend, ws, o: j, ou, oend, os });
        }
    }
    out
}

/// The stretches of the walls of level `lv` from the end of their glass to a corner of
/// glass (R17.5): (wall id, from, to) along the wall; no wall is built there below the
/// top of the glass.
pub fn glass_ends(lv: &Level) -> Vec<(u64, f32, f32)> {
    corner_fronts(lv)
        .into_iter()
        .flat_map(|c| [(lv.walls[c.w].id, c.wu.min(c.wend), c.wu.max(c.wend)), (lv.walls[c.o].id, c.ou.min(c.oend), c.ou.max(c.oend))])
        .collect()
}

/// Facade a wall gets when its facade is switched on (R16.12), mm.
pub const FACADE: f32 = 140.0;

/// The outside of wall `w` of level `lv` (R16.12): 1 to its left, -1 to its right, the side
/// with no room where the other one has one; `None` for a wall between two rooms or with
/// no room beside it.
pub fn outer_side(lv: &Level, w: &BuildingWall) -> Option<f32> {
    // At several places along it: one may lie where an inner wall ends at it.
    let indoor = |f: f32, s: f32| {
        let q = w.at(w.length() * f, s * (w.thickness / 2.0 + 50.0));
        lv.spaces.iter().any(|sp| !sp.outdoor && super::inside_outline(&sp.outline, q))
    };
    [0.5, 0.3, 0.7, 0.1, 0.9].into_iter().find_map(|f| match (indoor(f, 1.0), indoor(f, -1.0)) {
        (true, false) => Some(-1.0),
        (false, true) => Some(1.0),
        _ => None,
    })
}

/// Sets the thickness of the facade on the outside of wall `id` of level `level`
/// (R15.25); the rooms of the level follow (their outside faces lie on it).
pub fn set_facade(prj: &mut Project, level: u64, id: u64, facade: f32) -> Result<(), String> {
    let w = level_mut(prj, level)?.walls.iter_mut().find(|w| w.id == id).ok_or_else(|| tr_fmt!("No wall {}", id))?;
    // (Glass has no facade, R20.4.)
    if w.glass && facade > 0.0 {
        return Err(tr("A window front has no facade").to_string());
    }
    w.facade = facade.clamp(0.0, 1000.0);
    sync(prj, level)
}

/// The solid pieces of wall `w` that is `height` mm high: along its axis from `u0` to
/// `u1`, from `y0` to `y1` above the floor – the stretches between its openings to the
/// full height, above every opening, and below a window, penetration or entry.
pub fn pieces(w: &BuildingWall, height: f32) -> Vec<(f32, f32, f32, f32)> {
    let mut ops: Vec<&WallOpening> = w.openings.iter().collect();
    ops.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut out = Vec::new();
    let mut from = 0.0;
    for o in ops {
        let (a, b) = (o.at.max(from), (o.at + o.width).min(w.length()));
        if a > from + 0.5 {
            out.push((from, a, 0.0, height));
        }
        if b > a {
            if o.sill > 0.5 {
                out.push((a, b, 0.0, o.sill.min(height)));
            }
            if o.sill + o.height < height - 0.5 {
                out.push((a, b, o.sill + o.height, height));
            }
        }
        from = from.max(b);
    }
    if w.length() > from + 0.5 {
        out.push((from, w.length(), 0.0, height));
    }
    out
}

/// The wall and the opening a derived cutout of a room is made from (`class`).
pub fn opening_of(it: &PanelItem) -> Option<u64> {
    it.class.strip_prefix(DERIVED)?.parse().ok()
}

/// Turns the rooms of level `level` that have outlines of their own into walls and
/// spaces: a wall along every wall of a room – one wall of both rooms where two rooms
/// face each other at most [`SHARED_MAX`] apart (as thick as the space between them, at
/// least 10 mm when they touch), an outer wall [`OUTER_WALL`] thick outside the
/// room elsewhere – and their doors and windows into those walls (a door entered in both
/// rooms once). The rooms keep their devices and cabinets and become the rooms of the new
/// spaces. Gives the number of walls made.
pub fn walls_from_rooms(prj: &mut Project, level: u64) -> Result<usize, String> {
    rooms_to_walls(prj, level, false)
}

/// [`walls_from_rooms`]; with `outdoor` also the outdoor areas, closed in by room
/// boundaries round them ([`BOUND`] thick, outside them) and none shared (R17.9).
fn rooms_to_walls(prj: &mut Project, level: u64, outdoor: bool) -> Result<usize, String> {
    level_of(prj, level)?;
    let rooms: Vec<usize> = rooms_on(&prj.layout, level).into_iter().filter(|&ri| prj.layout.enclosures[ri].space == 0 && (outdoor || !prj.layout.enclosures[ri].outdoor)).collect();
    if rooms.is_empty() {
        return Err(tr("No rooms with outlines of their own on this level").to_string());
    }
    // The walls of every room in the floor plan of the building (rooms turned only by
    // right angles).
    struct Side {
        ri: usize,
        n: u16,
        a: [f32; 2],
        b: [f32; 2],
        normal: [f32; 2],
    }
    let mut sides: Vec<Side> = Vec::new();
    let poses = super::site_poses(prj);
    let bp = find_level(&prj.layout, level).map(|(bi, _)| super::buildings::building_pose(&prj.layout.buildings[bi])).unwrap_or_default();
    // A point and a direction of room `ri` in the floor plan of the building.
    let to = |ri: usize, q: [f32; 2]| {
        let v = bp.local(poses[ri].apply([q[0], 0.0, q[1]]));
        [(v[0] * 2.0).round() / 2.0, (v[2] * 2.0).round() / 2.0]
    };
    let turn = |ri: usize, d: [f32; 2]| {
        let v = bp.unturn(poses[ri].turn([d[0], 0.0, d[1]]));
        [v[0], v[2]]
    };
    for &ri in &rooms {
        let e = &prj.layout.enclosures[ri];
        let quarter = (poses[ri].angle - bp.angle).to_degrees().rem_euclid(90.0);
        if quarter > 0.01 && quarter < 89.99 {
            return Err(tr_fmt!("{} is not turned by a right angle: its walls cannot be drawn along x and z", e.name));
        }
        if room_walls(e).iter().any(|w| (w.b[0] - w.a[0]).abs() > 0.5 && (w.b[1] - w.a[1]).abs() > 0.5) {
            return Err(tr_fmt!("{} has a slanted wall: draw its walls on the level instead", e.name));
        }
        for (n, w) in room_walls(e).iter().enumerate() {
            sides.push(Side { ri, n: n as u16, a: to(ri, w.a), b: to(ri, w.b), normal: turn(ri, w.normal) });
        }
    }
    let along = |s: &Side| if (s.b[0] - s.a[0]).abs() > 0.5 { 0 } else { 1 };
    let mut made: Vec<BuildingWall> = Vec::new();
    // Per side: the stretches already made into a shared wall (from, to along its axis).
    let mut shared: Vec<Vec<(f32, f32)>> = vec![Vec::new(); sides.len()];
    for i in 0..sides.len() {
        for j in i + 1..sides.len() {
            let (s, o) = (&sides[i], &sides[j]);
            if s.ri == o.ri || prj.layout.enclosures[s.ri].outdoor || prj.layout.enclosures[o.ri].outdoor || along(s) != along(o) || s.normal[0] * o.normal[0] + s.normal[1] * o.normal[1] > -0.99 {
                continue;
            }
            let k = along(s);
            let c = 1 - k;
            // o behind s: against s's normal.
            let gap = (s.a[c] - o.a[c]) * s.normal[c];
            if !(-1.0..=SHARED_MAX).contains(&gap) {
                continue;
            }
            let (lo, hi) = (s.a[k].min(s.b[k]).max(o.a[k].min(o.b[k])), s.a[k].max(s.b[k]).min(o.a[k].max(o.b[k])));
            if hi - lo < MIN_WALL {
                continue;
            }
            let t = gap.max(10.0);
            let mid = (s.a[c] + o.a[c]) / 2.0;
            let mut a = [0.0; 2];
            let mut b = [0.0; 2];
            (a[k], b[k], a[c], b[c]) = (lo, hi, mid, mid);
            let id = prj.new_id();
            made.push(BuildingWall { id, a, b, thickness: t, openings: Vec::new(), apart: false, facade: 0.0, bound: false, glass: false, fence: false });
            shared[i].push((lo, hi));
            shared[j].push((lo, hi));
        }
    }
    // The rest of every side: an outer wall outside the room.
    for (i, s) in sides.iter().enumerate() {
        let k = along(s);
        let c = 1 - k;
        let (s0, s1) = (s.a[k].min(s.b[k]), s.a[k].max(s.b[k]));
        let mut cuts = shared[i].clone();
        cuts.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut from = s0;
        let mut free: Vec<(f32, f32)> = Vec::new();
        for (lo, hi) in cuts {
            if lo > from + 0.5 {
                free.push((from, lo));
            }
            from = from.max(hi);
        }
        if s1 > from + 0.5 {
            free.push((from, s1));
        }
        // (An outdoor area: a room boundary round it.)
        let open = prj.layout.enclosures[s.ri].outdoor;
        let t = if open { BOUND } else { OUTER_WALL };
        for (lo, hi) in free.into_iter().filter(|(lo, hi)| hi - lo >= MIN_WALL) {
            // Reaching over the corners by the thickness, so that the walls meet.
            let off = s.a[c] - s.normal[c] * t / 2.0;
            let mut a = [0.0; 2];
            let mut b = [0.0; 2];
            let ext = |v: f32| if (v - s0).abs() < 0.5 || (v - s1).abs() < 0.5 { t } else { 0.0 };
            (a[k], b[k], a[c], b[c]) = (lo - ext(lo), hi + ext(hi), off, off);
            let id = prj.new_id();
            made.push(BuildingWall { id, a, b, thickness: t, openings: Vec::new(), apart: false, facade: 0.0, bound: open, glass: false, fence: false });
        }
    }
    // The doors and windows of the rooms into the walls they are in.
    let mut openings: Vec<(usize, WallOpening)> = Vec::new();
    for s in &sides {
        let e = &prj.layout.enclosures[s.ri];
        let rw = room_walls(e)[s.n as usize];
        let (start, right) = (rw.start(), rw.right());
        for it in e.items.iter().filter(|i| i.face == Face::Wall(s.n) && i.kind == ItemKind::Cutout && !i.opening.is_cutout()) {
            // Its ends in the floor plan of the building.
            let q0 = to(s.ri, [start[0] + right[0] * it.x, start[1] + right[1] * it.x]);
            let q1 = to(s.ri, [start[0] + right[0] * (it.x + it.w), start[1] + right[1] * (it.x + it.w)]);
            let k = along(s);
            let mid = (q0[k] + q1[k]) / 2.0;
            let Some(wi) = made.iter().position(|w| {
                let (lo, hi) = w.rect();
                let c = 1 - k;
                (w.b[k] - w.a[k]).abs() > 0.5 && mid >= lo[k] - 0.5 && mid <= hi[k] + 0.5 && q0[c] >= lo[c] - 1.0 && q0[c] <= hi[c] + 1.0
            }) else {
                continue;
            };
            let w = &made[wi];
            let u0 = (q0[k] - w.a[k]) * w.dir()[k];
            let u1 = (q1[k] - w.a[k]) * w.dir()[k];
            let (at, width) = (u0.min(u1), (u1 - u0).abs());
            // Seen from the room: the side of the wall the room is on.
            let room_left = s.normal[0] * w.left()[0] + s.normal[1] * w.left()[1] > 0.0;
            let o = WallOpening { id: 0, opening: it.opening, at, width, height: it.h, sill: e.height - it.y - it.h, swing: it.swing, left: room_left };
            if openings.iter().any(|(k2, x)| *k2 == wi && x.opening == o.opening && x.at < at + width - 0.5 && at < x.at + x.width - 0.5) {
                continue;
            }
            openings.push((wi, o));
        }
    }
    for (wi, mut o) in openings {
        o.id = prj.new_id();
        made[wi].openings.push(o);
    }
    // The rooms become the rooms of spaces with their outlines in the floor plan.
    let mut spaces: Vec<Space> = Vec::new();
    for &ri in &rooms {
        let e = &prj.layout.enclosures[ri];
        let pts: Vec<[f32; 2]> = outline(e).into_iter().map(|q| to(ri, q)).collect();
        let (name, open) = (e.name.clone(), e.outdoor);
        let id = prj.new_id();
        spaces.push(Space { id, name, outline: pts, seed: None, outdoor: open });
        let e = &mut prj.layout.enclosures[ri];
        e.space = id;
        // Its doors and windows are those of the walls now.
        e.items.retain(|i| !(i.kind == ItemKind::Cutout && !i.opening.is_cutout() && matches!(i.face, Face::Wall(_))));
    }
    let lv = level_mut(prj, level)?;
    let before = lv.walls.len();
    lv.walls.extend(made);
    tidy(&mut lv.walls);
    let n = lv.walls.len().saturating_sub(before);
    // A room the walls close in as it was follows them from now on (its point inside).
    for s in &mut spaces {
        s.seed = point_inside(&s.outline).filter(|&q| area_at(&lv.walls, q).is_ok_and(|o| (polygon_area(&o) - polygon_area(&s.outline)).abs() <= 0.01 * polygon_area(&s.outline)));
    }
    lv.spaces.extend(spaces);
    sync(prj, level)?;
    Ok(n)
}

/// The area of polygon `pts`, mm².
fn polygon_area(pts: &[[f32; 2]]) -> f32 {
    let n = pts.len();
    (0..n).map(|i| pts[i][0] * pts[(i + 1) % n][1] - pts[(i + 1) % n][0] * pts[i][1]).sum::<f32>().abs() / 2.0
}

/// A point inside polygon `pts`: the middle of its bounds, else the middle of the
/// first horizontal run through it.
fn point_inside(pts: &[[f32; 2]]) -> Option<[f32; 2]> {
    let (lo, hi) = bounds(pts);
    let inside = |q: [f32; 2]| {
        let n = pts.len();
        (0..n).filter(|&i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            (a[1] > q[1]) != (b[1] > q[1]) && q[0] < a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        }).count() % 2 == 1
    };
    let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    if inside(mid) {
        return Some(mid);
    }
    (1..20).flat_map(|i| (1..20).map(move |k| [lo[0] + (hi[0] - lo[0]) * i as f32 / 20.0, lo[1] + (hi[1] - lo[1]) * k as f32 / 20.0])).find(|&q| inside(q))
}

#[cfg(test)]
mod tests;
