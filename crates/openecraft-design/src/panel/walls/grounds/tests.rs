use super::super::{add_wall, close_areas, move_wall, set_wall_kind, WallKind, BOUND};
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

#[test]
fn an_outdoor_area_follows_a_corner_of_its_boundaries_without_a_gap() {
    // R18.12: after moving a corner, the outline of +GA and its boundaries lay apart.
    let (mut prj, _, ga) = site();
    let id = prj.layout.enclosures[ga].id;
    rooms_into_grounds(&mut prj).unwrap();
    let g = add_grounds(&mut prj);
    let corner = super::super::anchors::anchors(&level_by_id(&prj.layout, g).unwrap().walls).into_iter().max_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1]))).unwrap();
    super::super::anchors::move_anchor(&mut prj, g, corner, [corner[0] + 700.0, corner[1] + 400.0]).unwrap();
    let lv = level_by_id(&prj.layout, g).unwrap().clone();
    let ga = prj.layout.enclosures.iter().position(|e| e.id == id).unwrap();
    let p = crate::panel::site_poses(&prj)[ga];
    let bp = crate::panel::buildings::building_pose(&prj.layout.buildings[prj.layout.buildings.iter().position(|b| b.grounds).unwrap()]);
    for q in crate::panel::outline(&prj.layout.enclosures[ga]) {
        let v = bp.local(p.apply([q[0], 0.0, q[1]]));
        let d = lv.walls.iter().map(|w| openecraft_core_dist(w.a, w.b, [v[0], v[2]])).fold(f32::MAX, f32::min);
        assert!(d <= BOUND, "corner {v:?} of the outline lies {d} mm from the boundaries {:?}", lv.walls.iter().map(|w| (w.a, w.b)).collect::<Vec<_>>());
    }
}

fn openecraft_core_dist(a: [f32; 2], b: [f32; 2], q: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let t = (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    ((a[0] + t * dx - q[0]).powi(2) + (a[1] + t * dy - q[1]).powi(2)).sqrt()
}

#[test]
fn garden_fences_of_a_building_level_go_onto_the_grounds_where_they_are() {
    // R19.16: a fence drawn on the ground floor before stayed there, beside the outdoor
    // area moved onto the grounds; R19.9: there it closes in an area like a boundary.
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    prj.layout.buildings[b].site.x = 2000.0;
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [4000.0, 0.0]), ([4000.0, 0.0], [4000.0, -3000.0]), ([4000.0, -3000.0], [0.0, -3000.0]), ([0.0, -3000.0], [0.0, 0.0])] {
        super::super::add_fence(&mut prj, level, a, z).unwrap();
    }
    assert_eq!(fences_into_grounds(&mut prj), 4);
    assert!(level_by_id(&prj.layout, level).unwrap().fences.is_empty(), "gone from the ground floor");
    let g = grounds_level(&prj.layout).unwrap();
    let lv = level_by_id(&prj.layout, g).unwrap();
    assert!(lv.walls.iter().all(|w| w.bound && w.fence) && !lv.walls.is_empty(), "fences of the grounds: {:?}", lv.walls);
    // Where they were on the site (the house 2 m along x).
    let xs: Vec<f32> = lv.walls.iter().flat_map(|w| [w.a[0], w.b[0]]).collect();
    assert!(xs.iter().all(|x| (x - 2000.0).abs() < 1.0 || (x - 6000.0).abs() < 1.0), "{xs:?}");
    // The area they close in is an outdoor area of its own.
    assert!(prj.layout.enclosures.iter().any(|e| e.is_room() && e.level == g), "an area closed in");
    assert_eq!(fences_into_grounds(&mut prj), 0, "nothing left");
}

#[test]
fn a_fence_on_the_side_of_an_outdoor_area_taken_over_is_one_path() {
    // R19.16: the fence of the old ground floor and the boundary of the outdoor area taken
    // over lie on the same line: one fence, not two paths on each other.
    let (mut prj, level, _) = site();
    for (a, b) in [([0.0, -400.0], [0.0, -3500.0]), ([0.0, -3500.0], [6000.0, -3500.0]), ([6000.0, -3500.0], [6000.0, -400.0])] {
        let (_, id) = fence_into_grounds(&mut prj, level, a, b).unwrap();
        assert!(id != 0);
    }
    rooms_into_grounds(&mut prj).unwrap();
    let g = grounds_level(&prj.layout).unwrap();
    let lv = level_by_id(&prj.layout, g).unwrap();
    // (Within a few centimetres of the line: the boundary lies half its thickness out.)
    let along_z = |z: f32| lv.walls.iter().filter(|w| (w.a[1] - z).abs() < 30.0 && (w.b[1] - z).abs() < 30.0).map(|w| (w.fence, w.bound)).collect::<Vec<_>>();
    let along_x = |x: f32| lv.walls.iter().filter(|w| (w.a[0] - x).abs() < 30.0 && (w.b[0] - x).abs() < 30.0).map(|w| (w.fence, w.bound)).collect::<Vec<_>>();
    assert_eq!(along_z(-3500.0), vec![(true, true)], "{:?}", lv.walls);
    assert_eq!((along_x(0.0), along_x(6000.0)), (vec![(true, true)], vec![(true, true)]), "{:?}", lv.walls);
    assert_eq!(along_z(-400.0), vec![(false, true)], "the open side a boundary");
    assert!(prj.layout.enclosures.iter().any(|e| e.outdoor && e.level == g), "still an outdoor area");
}

#[test]
fn old_fences_taken_over_after_their_outdoor_area_become_its_boundaries() {
    // R19.16 the other way round (as when the grounds plan is opened): the outdoor area
    // first, then the fences of the ground floor beside its boundaries.
    let (mut prj, level, _) = site();
    for (a, b) in [([0.0, -400.0], [0.0, -3500.0]), ([0.0, -3500.0], [6000.0, -3500.0]), ([6000.0, -3500.0], [6000.0, -400.0])] {
        super::super::add_fence(&mut prj, level, a, b).unwrap();
    }
    rooms_into_grounds(&mut prj).unwrap();
    assert_eq!(fences_into_grounds(&mut prj), 3);
    let g = grounds_level(&prj.layout).unwrap();
    let lv = level_by_id(&prj.layout, g).unwrap();
    assert_eq!(lv.walls.len(), 4, "{:?}", lv.walls);
    assert_eq!(lv.walls.iter().filter(|w| w.fence).count(), 3);
    assert!(prj.layout.enclosures.iter().any(|e| e.outdoor && e.level == g));
}

#[test]
fn an_outdoor_area_follows_its_fence_dragged() {
    // R20.5: the fence of an outdoor area moved (a corner, then the whole fence): the area
    // follows it, as a room follows its walls.
    let (mut prj, level, _) = site();
    for (a, b) in [([0.0, -400.0], [0.0, -3500.0]), ([0.0, -3500.0], [6000.0, -3500.0]), ([6000.0, -3500.0], [6000.0, -400.0])] {
        super::super::add_fence(&mut prj, level, a, b).unwrap();
    }
    rooms_into_grounds(&mut prj).unwrap();
    fences_into_grounds(&mut prj);
    let g = grounds_level(&prj.layout).unwrap();
    let depth = |prj: &Project| {
        let lv = level_by_id(&prj.layout, g).unwrap();
        let s = lv.spaces.iter().find(|s| s.outdoor).unwrap();
        let (lo, hi) = crate::panel::bounds(&s.outline);
        hi[1] - lo[1]
    };
    // An area taken over without a point of its own (as in the test project) follows too.
    let lv = prj.layout.buildings.iter_mut().flat_map(|b| b.levels.iter_mut()).find(|l| l.id == g).unwrap();
    lv.spaces.iter_mut().for_each(|s| s.seed = None);
    let before = depth(&prj);
    let lv = level_by_id(&prj.layout, g).unwrap();
    let far = lv.walls.iter().find(|w| w.fence && (w.a[1] + 3500.0).abs() < 40.0 && (w.b[1] + 3500.0).abs() < 40.0).unwrap().clone();
    let by = -1000.0 * far.left()[1].signum();
    move_wall(&mut prj, g, far.id, by).unwrap();
    assert!((depth(&prj) - before - 1000.0).abs() < 50.0, "{} -> {}", before, depth(&prj));
}
