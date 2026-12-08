use super::*;

fn room() -> (Project, u64, Vec<u64>) {
    let mut prj = Project::default();
    let b = crate::panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let pts = [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]];
    let ids = (0..4).map(|k| add_wall(&mut prj, level, pts[k], pts[(k + 1) % 4], 240.0).unwrap()).collect();
    add_space(&mut prj, level, "+R1", Some([2000.0, 1500.0]), None, false).unwrap();
    (prj, level, ids)
}

fn walls(prj: &Project, level: u64) -> Vec<BuildingWall> {
    crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.clone()
}

#[test]
fn a_corner_dragged_takes_both_walls_with_it() {
    let (mut prj, level, _) = room();
    assert_eq!(anchors(&walls(&prj, level)).len(), 4);
    assert_eq!(move_anchor(&mut prj, level, [4000.0, 3000.0], [5000.0, 3500.0]).unwrap(), 2);
    let w = walls(&prj, level);
    assert!(w.iter().any(|x| x.b == [5000.0, 3500.0] || x.a == [5000.0, 3500.0]));
    assert_eq!(w.iter().filter(|x| same(x.a, [5000.0, 3500.0]) || same(x.b, [5000.0, 3500.0])).count(), 2);
    // The room follows: still one room, now with a slanted wall.
    assert_eq!(crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().spaces.len(), 1);
    // Not onto the other end of a wall.
    assert!(move_anchor(&mut prj, level, [5000.0, 3500.0], [4000.0, 0.0]).is_err());
    assert!(move_anchor(&mut prj, level, [123.0, 456.0], [0.0, 0.0]).is_err());
}

#[test]
fn a_door_keeps_its_place_when_the_start_of_its_wall_moves() {
    let (mut prj, level, ids) = room();
    let door = add_opening(&mut prj, level, ids[0], Opening::Door, Some(1500.0), None, None, Swing::LeftIn, true).unwrap();
    let w0 = walls(&prj, level).into_iter().find(|w| w.id == ids[0]).unwrap();
    let start = w0.a;
    let mid_before = { let (w, o) = wall_opening(&prj, level, door).unwrap(); w.at(o.at + o.width / 2.0, 0.0) };
    move_anchor(&mut prj, level, start, [start[0] - 500.0, start[1]]).unwrap();
    let (w, o) = wall_opening(&prj, level, door).unwrap();
    let mid = w.at(o.at + o.width / 2.0, 0.0);
    assert!((mid[0] - mid_before[0]).abs() < 1.0 && (mid[1] - mid_before[1]).abs() < 1.0, "{mid:?} {mid_before:?}");
}

#[test]
fn removing_a_corner_makes_one_wall_of_two() {
    let (mut prj, level, _) = room();
    remove_anchor(&mut prj, level, [4000.0, 3000.0]).unwrap();
    let w = walls(&prj, level);
    assert_eq!(w.len(), 3, "{:?}", w.iter().map(|x| (x.a, x.b)).collect::<Vec<_>>());
    assert!(w.iter().any(|x| (same(x.a, [4000.0, 0.0]) && same(x.b, [0.0, 3000.0])) || (same(x.b, [4000.0, 0.0]) && same(x.a, [0.0, 3000.0]))));
    // A triangle is left: removing another corner would leave one wall twice.
    assert!(remove_anchor(&mut prj, level, [123.0, 0.0]).is_err());
}

#[test]
fn a_fence_bounds_no_room() {
    let (mut prj, level, _) = room();
    let f = add_fence(&mut prj, level, [-2000.0, -2000.0], [6000.0, -2000.0]).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert_eq!((lv.fences.len(), lv.walls.len(), lv.spaces.len()), (1, 4, 1));
    assert_eq!(lv.fences[0].thickness, FENCE);
    remove_fence(&mut prj, level, f).unwrap();
    assert!(remove_fence(&mut prj, level, f).is_err());
}

#[test]
fn a_corner_of_walls_ending_at_the_outer_face_of_each_other_is_one_anchor() {
    // As drawn from outlines: each wall runs to the outer face of the other (R13.4).
    let mut prj = Project::default();
    let b = crate::panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let t = 365.0;
    let h = t / 2.0;
    add_wall(&mut prj, level, [-h, 0.0], [4000.0 + h, 0.0], t).unwrap();
    add_wall(&mut prj, level, [4000.0, -h], [4000.0, 3000.0], t).unwrap();
    assert_eq!(anchors(&walls(&prj, level)).len(), 3);
    assert_eq!(move_anchor(&mut prj, level, [4000.0 + h, 0.0], [4500.0 + h, -500.0]).unwrap(), 2);
    let w = walls(&prj, level);
    assert!(w.iter().any(|x| same(x.b, [4500.0 + h, -500.0])), "{:?}", w.iter().map(|x| (x.a, x.b)).collect::<Vec<_>>());
    assert!(w.iter().any(|x| same(x.a, [4500.0, -500.0 - h]) || same(x.b, [4500.0, -500.0 - h])));
}

#[test]
fn a_wall_ending_at_a_moved_corner_wall_stays_joined() {
    // R13.4: an inner wall in a T-joint at the right wall gets longer when the corner at
    // the top right goes out; the two rooms stay two.
    let (mut prj, level, _) = room();
    let inner = add_wall(&mut prj, level, [0.0, 1500.0], [4000.0, 1500.0], 115.0).unwrap();
    close_areas(&mut prj, level).unwrap();
    let rooms = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().spaces.len();
    move_anchor(&mut prj, level, [4000.0, 0.0], [5000.0, 0.0]).unwrap();
    let w = walls(&prj, level).into_iter().find(|w| w.id == inner).unwrap();
    let end = if w.a[0] > w.b[0] { w.a } else { w.b };
    assert!((end[0] - 4500.0).abs() < 1.0 && (end[1] - 1500.0).abs() < 1.0, "{end:?}");
    assert_eq!(crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().spaces.len(), rooms);
}
