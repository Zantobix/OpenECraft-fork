use super::super::{add_wall, close_areas, set_wall_kind, WallKind, BOUND};
use super::*;
use crate::panel::buildings::{add_building, is_grounds_level, level_by_id, outdoor_for};

/// A house (+H1, one level) and an outdoor area +GA in front of it, drawn as a room of
/// the site of its own (the old way): 6 × 3.1 m.
fn site() -> (Project, u64, usize) {
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let ga = super::super::add_space(&mut prj, level, "+GA", None, Some(vec![[0.0, -3500.0], [6000.0, -3500.0], [6000.0, -400.0], [0.0, -400.0]]), true).unwrap();
    (prj, level, ga)
}

fn corners(prj: &Project, ri: usize) -> ([f32; 2], [f32; 2]) {
    let p = crate::panel::site_poses(prj)[ri];
    crate::panel::bounds(&crate::panel::outline(&prj.layout.enclosures[ri]).into_iter().map(|q| { let v = p.apply([q[0], 0.0, q[1]]); [v[0], v[2]] }).collect::<Vec<_>>())
}

#[test]
fn an_outdoor_area_goes_into_the_grounds_where_it_is() {
    let (mut prj, level, ga) = site();
    let id = prj.layout.enclosures[ga].id;
    let before = corners(&prj, ga);
    let (rooms, walls) = rooms_into_grounds(&mut prj).unwrap();
    assert_eq!((rooms, walls), (1, 4));
    let g = add_grounds(&mut prj);
    assert!(is_grounds_level(&prj.layout, g) && prj.layout.buildings.iter().filter(|b| b.grounds).count() == 1, "made once");
    let ga = prj.layout.enclosures.iter().position(|e| e.id == id).unwrap();
    let e = &prj.layout.enclosures[ga];
    assert!(e.outdoor && e.level == g && e.space != 0, "an outdoor area of the grounds");
    let after = corners(&prj, ga);
    assert!((0..2).all(|k| (after.0[k] - before.0[k]).abs() < 1.0 && (after.1[k] - before.1[k]).abs() < 1.0), "{after:?} was {before:?}");
    // Closed in by room boundaries, no walls; the house still reaches it.
    let lv = level_by_id(&prj.layout, g).unwrap();
    assert!(lv.walls.iter().all(|w| w.bound && (w.thickness - BOUND).abs() < 0.1), "{:?}", lv.walls);
    assert!(outdoor_for(&prj.layout, level).contains(&ga));
    assert!(rooms_into_grounds(&mut prj).is_err(), "nothing left to take");
}

#[test]
fn a_side_of_an_outdoor_area_becomes_a_fence_and_the_area_stays() {
    // R17.12: no fence could be chosen for a side of +GA.
    let (mut prj, _, ga) = site();
    let id = prj.layout.enclosures[ga].id;
    rooms_into_grounds(&mut prj).unwrap();
    let g = add_grounds(&mut prj);
    let w = level_by_id(&prj.layout, g).unwrap().walls[0].id;
    set_wall_kind(&mut prj, g, w, WallKind::Fence, None).unwrap();
    let lv = level_by_id(&prj.layout, g).unwrap();
    let f = lv.walls.iter().find(|x| x.id == w).unwrap();
    assert_eq!(WallKind::of(f), WallKind::Fence);
    assert_eq!(lv.spaces.len(), 1, "still closed in");
    assert!(prj.layout.enclosures.iter().any(|e| e.id == id));
    // And back to a room boundary.
    set_wall_kind(&mut prj, g, w, WallKind::Bound, None).unwrap();
    assert_eq!(WallKind::of(level_by_id(&prj.layout, g).unwrap().walls.iter().find(|x| x.id == w).unwrap()), WallKind::Bound);
}

#[test]
fn an_area_closed_in_on_the_grounds_is_an_outdoor_area() {
    let mut prj = Project::default();
    let g = add_grounds(&mut prj);
    let pts = [[0.0, 0.0], [8000.0, 0.0], [8000.0, 5000.0], [0.0, 5000.0]];
    for k in 0..4 {
        super::super::add_fence_path(&mut prj, g, pts[k], pts[(k + 1) % 4]).unwrap();
    }
    let made = close_areas(&mut prj, g).unwrap();
    assert_eq!(made.len(), 1);
    let e = &prj.layout.enclosures[made[0]];
    assert!(e.outdoor && e.name.starts_with("+OUT"), "{}", e.name);
    // A wall across it (a garden shed's) splits it.
    add_wall(&mut prj, g, [4000.0, 0.0], [4000.0, 5000.0], 115.0).unwrap();
    close_areas(&mut prj, g).unwrap();
    assert_eq!(level_by_id(&prj.layout, g).unwrap().spaces.len(), 2);
}
