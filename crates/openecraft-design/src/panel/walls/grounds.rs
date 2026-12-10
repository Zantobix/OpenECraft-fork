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
    match result.and_then(|()| rooms_to_walls(prj, level, true)) {
        Ok(n) => Ok((site.len(), n)),
        Err(e) => {
            prj.layout = before;
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests;
