//! The grounds (R17.9): the outdoor areas of the site on a level of their own, drawn from
//! walls, garden fences and room boundaries like the levels of a building.

use super::super::buildings::{grounds, grounds_level};
use super::{level_of, rooms_to_walls};
use crate::model::panel::{Building, Level};
use crate::model::Project;
use openecraft_i18n::tr;

/// The location identifier of the grounds.
pub const GROUNDS: &str = "+AU";

/// The level of the grounds, made (with the building that holds it, at the origin of the
/// plant) where there is none yet.
pub fn add_grounds(prj: &mut Project) -> u64 {
    if let Some(level) = grounds_level(&prj.layout) {
        return level;
    }
    let mut name = GROUNDS.to_string();
    let mut n = 1;
    while prj.layout.buildings.iter().any(|b| b.name == name) || prj.layout.enclosures.iter().any(|e| e.name == name) {
        n += 1;
        name = format!("{GROUNDS}{n}");
    }
    let id = prj.new_id().max(1);
    let level = prj.new_id().max(1);
    let lv = Level { id: level, name: "AU".into(), elevation: 0.0, height: super::super::buildings::LEVEL_HEIGHT, ..Default::default() };
    prj.layout.buildings.push(Building { id, name, description: tr("Grounds").to_string(), levels: vec![lv], grounds: true, ..Default::default() });
    level
}

/// The rooms and outdoor areas of the site outside the buildings (drawn as rooms of
/// their own) into the grounds: onto its level ([`add_grounds`]) where they stand, their
/// walls made walls of the level, an outdoor area closed in by room boundaries
/// ([`super::walls_from_rooms`]). Gives the number of rooms taken and of walls made.
pub fn rooms_into_grounds(prj: &mut Project) -> Result<(usize, usize), String> {
    let poses = super::super::site_poses(prj);
    let site: Vec<usize> = super::super::rooms(&prj.layout).into_iter().filter(|&ri| prj.layout.enclosures[ri].level == 0 && prj.layout.enclosures[ri].space == 0).collect();
    if site.is_empty() {
        return Err(tr("No rooms or outdoor areas of the site outside the buildings").to_string());
    }
    let before = prj.layout.clone();
    let level = add_grounds(prj);
    level_of(prj, level)?;
    let bi = grounds(&prj.layout).unwrap_or_default();
    let pose = super::super::buildings::building_pose(&prj.layout.buildings[bi]);
    for &ri in &site {
        let p = poses[ri];
        let at = pose.local(p.at);
        let angle = (p.angle - pose.angle).to_degrees().rem_euclid(360.0);
        let place = crate::model::panel::SitePlace { x: at[0].round(), z: at[2].round(), angle };
        prj.layout.enclosures[ri].site = Some(place);
    }
    // (Nothing changed where they cannot be taken.)
    let result = site.iter().try_for_each(|&ri| {
        let place = prj.layout.enclosures[ri].site;
        super::super::buildings::set_room_level(prj, ri, Some(level), place)
    });
    match result.and_then(|()| rooms_to_walls(prj, level, true)).and_then(|n| fences_onto_bounds(prj, level).map(|()| n)) {
        Ok(n) => Ok((site.len(), n)),
        Err(e) => {
            prj.layout = before;
            Err(e)
        }
    }
}

/// A garden fence along a room boundary of level `level` (within a few centimetres, over
/// nearly all of it: one taken over from the ground floor beside the boundary of the
/// outdoor area taken over, R19.16) makes that boundary a fence: one path, not two.
fn fences_onto_bounds(prj: &mut Project, level: u64) -> Result<(), String> {
    let lv = super::level_mut(prj, level)?;
    let along = |w: &crate::model::panel::BuildingWall, q: [f32; 2]| (q[0] - w.a[0]) * w.dir()[0] + (q[1] - w.a[1]) * w.dir()[1];
    let across = |w: &crate::model::panel::BuildingWall, q: [f32; 2]| ((q[0] - w.a[0]) * w.left()[0] + (q[1] - w.a[1]) * w.left()[1]).abs();
    let mut gone = Vec::new();
    for f in lv.walls.iter().filter(|f| f.bound && f.fence) {
        let twin = lv.walls.iter().position(|b| {
            if !b.bound || b.fence || gone.contains(&b.id) || (b.dir()[0] * f.dir()[0] + b.dir()[1] * f.dir()[1]).abs() < 0.999 || across(b, f.a) > 30.0 || across(b, f.b) > 30.0 {
                return false;
            }
            let (u, v) = (along(b, f.a), along(b, f.b));
            let overlap = u.max(v).min(b.length()) - u.min(v).max(0.0);
            overlap >= 0.9 * b.length().min(f.length())
        });
        if let Some(k) = twin {
            gone.push(lv.walls[k].id);
            gone.push(f.id);
        }
    }
    if gone.is_empty() {
        return Ok(());
    }
    // (The boundary stays, a fence now; the fence beside it goes.)
    let fences: Vec<u64> = lv.walls.iter().filter(|w| w.fence && gone.contains(&w.id)).map(|w| w.id).collect();
    lv.walls.retain(|w| !fences.contains(&w.id));
    for w in lv.walls.iter_mut().filter(|w| gone.contains(&w.id)) {
        w.fence = true;
        w.thickness = super::FENCE;
    }
    super::sync(prj, level)
}

/// A garden fence from `a` to `b` on level `level` of a building (its plan) put on the
/// grounds instead, where fences close in outdoor areas (R19.9, R19.16): the level of the
/// grounds ([`add_grounds`]) and the id of the fence there.
pub fn fence_into_grounds(prj: &mut Project, level: u64, a: [f32; 2], b: [f32; 2]) -> Result<(u64, u64), String> {
    let (bi, _) = super::find_level(&prj.layout, level).ok_or_else(|| tr("No such level").to_string())?;
    let from = super::super::buildings::building_pose(&prj.layout.buildings[bi]);
    let g = add_grounds(prj);
    let gi = grounds(&prj.layout).unwrap_or_default();
    let to = super::super::buildings::building_pose(&prj.layout.buildings[gi]);
    let moved = |p: [f32; 2]| {
        let q = to.local(from.apply([p[0], 0.0, p[1]]));
        [q[0].round(), q[2].round()]
    };
    let id = super::add_fence_path(prj, g, moved(a), moved(b))?;
    Ok((g, id))
}

/// The garden fences on the levels of the buildings (drawn there before R17.12) onto the
/// grounds ([`fence_into_grounds`]); one that cannot go there stays. Gives how many went.
pub fn fences_into_grounds(prj: &mut Project) -> usize {
    let old: Vec<(u64, u64, [f32; 2], [f32; 2])> = prj.layout.buildings.iter().filter(|b| !b.grounds).flat_map(|b| b.levels.iter().flat_map(|l| l.fences.iter().map(|f| (l.id, f.id, f.a, f.b)))).collect();
    let mut n = 0;
    for (level, id, a, b) in old {
        if fence_into_grounds(prj, level, a, b).is_ok() && super::remove_fence(prj, level, id).is_ok() {
            n += 1;
        }
    }
    // (What they close in an outdoor area, as when drawn there.)
    if let (true, Some(g)) = (n > 0, grounds_level(&prj.layout)) {
        let _ = fences_onto_bounds(prj, g);
        let _ = super::close_areas(prj, g);
    }
    n
}

#[cfg(test)]
mod tests;
