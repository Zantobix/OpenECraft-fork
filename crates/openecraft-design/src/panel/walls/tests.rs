use super::*;
use crate::panel::buildings::add_building;

/// A building with one level: two rooms side by side, 4 × 3 m and 3 × 3 m, inside walls
/// of 365 mm outside and 115 mm between them.
fn house() -> (Project, u64, [u64; 7]) {
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let (o, i) = (OUTER_WALL, INNER_WALL);
    // Inside faces: x 0 … 4000 | 4115 … 7115, z 0 … 3000.
    let (x1, x2) = (4000.0 + i / 2.0, 7115.0);
    let w = [
        add_wall(&mut prj, level, [-o, -o / 2.0], [x2 + o, -o / 2.0], o).unwrap(),
        add_wall(&mut prj, level, [-o, 3000.0 + o / 2.0], [x2 + o, 3000.0 + o / 2.0], o).unwrap(),
        add_wall(&mut prj, level, [-o / 2.0, -o], [-o / 2.0, 3000.0 + o], o).unwrap(),
        add_wall(&mut prj, level, [x2 + o / 2.0, -o], [x2 + o / 2.0, 3000.0 + o], o).unwrap(),
        add_wall(&mut prj, level, [x1, 0.0], [x1, 3000.0], i).unwrap(),
        0,
        0,
    ];
    (prj, level, w)
}

#[test]
fn walls_are_checked() {
    let (mut prj, level, _) = house();
    // At any angle (R7.6).
    assert!(add_wall(&mut prj, level, [-3000.0, -3000.0], [-2000.0, -2000.0], 100.0).is_ok(), "at an angle");
    assert!(add_wall(&mut prj, level, [0.0, 0.0], [10.0, 0.0], 100.0).is_err(), "too short");
    assert!(add_wall(&mut prj, level, [0.0, 0.0], [1000.0, 0.0], 5.0).is_err(), "too thin");
    assert!(add_wall(&mut prj, 999_999, [0.0, 0.0], [1000.0, 0.0], 100.0).is_err(), "no such level");
}

#[test]
fn a_click_inside_the_walls_finds_the_room() {
    let (prj, level, _) = house();
    let walls = &crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls;
    let a = area_at(walls, [2000.0, 1500.0]).unwrap();
    let (lo, hi) = bounds(&a);
    assert_eq!((lo, hi), ([0.0, 0.0], [4000.0, 3000.0]), "{a:?}");
    assert_eq!(a.len(), 4);
    let b = area_at(walls, [5000.0, 1500.0]).unwrap();
    assert_eq!(bounds(&b), ([4115.0, 0.0], [7115.0, 3000.0]));
    assert!(area_at(walls, [4057.0, 1500.0]).is_err(), "in a wall");
    assert!(area_at(walls, [20_000.0, 1500.0]).is_err(), "outside: not closed");
}

#[test]
fn spaces_become_rooms_and_a_door_belongs_to_both() {
    let (mut prj, level, w) = house();
    let r1 = add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let r2 = add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    assert!(add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).is_err(), "the name is taken");
    for ri in [r1, r2] {
        let e = &prj.layout.enclosures[ri];
        assert!(e.is_room() && e.space != 0 && e.level == level);
    }
    assert_eq!((prj.layout.enclosures[r1].width, prj.layout.enclosures[r1].depth), (4000.0, 3000.0));
    // One door in the wall between: a cutout of the wall of both rooms.
    let door = add_opening(&mut prj, level, w[4], Opening::Door, Some(1000.0), Some((900.0, 2100.0)), None, Swing::LeftIn, true).unwrap();
    let cut = |prj: &Project, ri: usize| prj.layout.enclosures[ri].items.iter().filter(|i| opening_of(i) == Some(door)).cloned().collect::<Vec<_>>();
    let (a, b) = (cut(&prj, r1), cut(&prj, r2));
    assert_eq!((a.len(), b.len()), (1, 1), "the door is in both rooms");
    assert_eq!((a[0].w, a[0].h, a[0].d), (900.0, 2100.0, INNER_WALL));
    // Seen from the other side it opens the other way.
    assert_ne!(a[0].swing, b[0].swing);
    assert!(a[0].swing == mirrored(b[0].swing));
    // The cutouts keep their ids when the rooms are made again.
    let ids = (a[0].id, b[0].id);
    sync(&mut prj, level).unwrap();
    assert_eq!((cut(&prj, r1)[0].id, cut(&prj, r2)[0].id), ids);
    // Removed: gone from both.
    remove_opening(&mut prj, level, door).unwrap();
    assert!(cut(&prj, r1).is_empty() && cut(&prj, r2).is_empty());
}

#[test]
fn rooms_follow_their_walls() {
    let (mut prj, level, w) = house();
    let r1 = add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    // The wall between moves 500 mm to the right: the room is 500 mm wider.
    let x = 4000.0 + INNER_WALL / 2.0 + 500.0;
    set_wall(&mut prj, level, w[4], Some([x, 0.0]), Some([x, 3000.0]), None, false).unwrap();
    assert_eq!(prj.layout.enclosures[r1].width, 4500.0);
    // A device in the room stays in it.
    let id = prj.new_id();
    prj.layout.enclosures[r1].items.push(PanelItem { id, kind: ItemKind::Device, face: Face::Wall(0), x: 100.0, w: 80.0, h: 80.0, ..Default::default() });
    sync(&mut prj, level).unwrap();
    assert!(prj.layout.enclosures[r1].item(id).is_some());
    // Its space removed: the room goes.
    let space = prj.layout.enclosures[r1].space;
    remove_space(&mut prj, level, space).unwrap();
    assert!(!prj.layout.enclosures.iter().any(|e| e.space == space));
}

#[test]
fn openings_are_checked() {
    let (mut prj, level, w) = house();
    assert!(add_opening(&mut prj, level, w[4], Opening::Door, Some(2500.0), Some((900.0, 2100.0)), None, Swing::LeftIn, true).is_err(), "beyond the end");
    add_opening(&mut prj, level, w[4], Opening::Door, Some(1000.0), Some((900.0, 2100.0)), None, Swing::LeftIn, true).unwrap();
    assert!(add_opening(&mut prj, level, w[4], Opening::Window, Some(1500.0), None, None, Swing::LeftIn, true).is_err(), "overlapping");
    assert!(add_opening(&mut prj, level, 4242, Opening::Door, None, None, None, Swing::LeftIn, true).is_err(), "no such wall");
}

#[test]
fn rooms_with_outlines_of_their_own_become_walls_and_spaces() {
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    // Two rooms 240 mm apart, a door in each into the space between at the same place
    // (the old way: entered twice), a socket outlet in the first.
    for (name, x) in [("+R1", 0.0), ("+R2", 4240.0)] {
        let ri = crate::panel::buildings::add_room(&mut prj, name, Some(level)).unwrap();
        crate::panel::buildings::set_room_level(&mut prj, ri, Some(level), Some(SitePlace { x, z: 0.0, angle: 0.0 })).unwrap();
    }
    let r1 = prj.layout.enclosures.iter().position(|e| e.name == "+R1").unwrap();
    let r2 = prj.layout.enclosures.iter().position(|e| e.name == "+R2").unwrap();
    let right = room_walls(&prj.layout.enclosures[r1]).iter().position(|w| w.normal[0] < -0.9).unwrap() as u16;
    let left = room_walls(&prj.layout.enclosures[r2]).iter().position(|w| w.normal[0] > 0.9).unwrap() as u16;
    crate::panel::add_opening(&mut prj, r1, Opening::Door, Face::Wall(right), Some(1000.0), Some((900.0, 2100.0)), None).unwrap();
    crate::panel::add_opening(&mut prj, r2, Opening::Door, Face::Wall(left), Some(1100.0), Some((900.0, 2100.0)), None).unwrap();
    let id = prj.new_id();
    prj.layout.enclosures[r1].items.push(PanelItem { id, kind: ItemKind::Device, tag: "+R1-XD1".into(), face: Face::Wall(0), x: 100.0, w: 80.0, h: 80.0, ..Default::default() });
    let n = walls_from_rooms(&mut prj, level).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(lv.spaces.len(), 2);
    assert_eq!(lv.walls.len(), n);
    let between: Vec<&BuildingWall> = lv.walls.iter().filter(|w| (w.thickness - 240.0).abs() < 0.5).collect();
    assert_eq!(between.len(), 1, "one wall between both rooms: {:?}", lv.walls);
    assert_eq!(between[0].openings.len(), 1, "the door entered twice is one door");
    // The outer walls in line with each other are one: round both rooms four of them.
    assert_eq!(lv.walls.iter().filter(|w| w.thickness == OUTER_WALL).count(), 4, "{:?}", lv.walls);
    // The rooms are those of the spaces now, with their device; the door in both.
    let (e1, e2) = (&prj.layout.enclosures[r1], &prj.layout.enclosures[r2]);
    assert!(e1.space != 0 && e2.space != 0);
    assert!(e1.item(id).is_some(), "the device stays");
    let doors = |e: &Enclosure| e.items.iter().filter(|i| i.opening == Opening::Door).count();
    assert_eq!((doors(e1), doors(e2)), (1, 1));
    assert!(walls_from_rooms(&mut prj, level).is_err(), "nothing left to turn into walls");
}

#[test]
fn rooms_turned_into_walls_follow_a_wall_moved() {
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (name, x) in [("+R1", 0.0), ("+R2", 4240.0)] {
        let ri = crate::panel::buildings::add_room(&mut prj, name, Some(level)).unwrap();
        crate::panel::buildings::set_room_level(&mut prj, ri, Some(level), Some(SitePlace { x, z: 0.0, angle: 0.0 })).unwrap();
    }
    let r1 = prj.layout.enclosures.iter().position(|e| e.name == "+R1").unwrap();
    let width = prj.layout.enclosures[r1].width;
    walls_from_rooms(&mut prj, level).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert!(lv.spaces.iter().all(|s| s.seed.is_some()), "{:?}", lv.spaces);
    let w = lv.walls.iter().find(|w| (w.thickness - 240.0).abs() < 0.5).unwrap().clone();
    // 500 mm towards +x: the first room gets wider, the second narrower.
    let to_right = if w.left()[0] > 0.0 { 500.0 } else { -500.0 };
    move_wall(&mut prj, level, w.id, to_right).unwrap();
    assert!((prj.layout.enclosures[r1].width - (width + 500.0)).abs() < 0.5, "{}", prj.layout.enclosures[r1].width);
}

#[test]
fn walls_and_spaces_round_trip_and_are_left_out_when_empty() {
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    add_opening(&mut prj, level, w[0], Opening::Window, Some(1000.0), None, None, Swing::LeftIn, false).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().clone();
    let back: Level = serde_json::from_str(&serde_json::to_string(&lv).unwrap()).unwrap();
    assert_eq!(back, lv);
    let json = serde_json::to_string(&Level::default()).unwrap();
    assert!(!json.contains("walls") && !json.contains("spaces"));
}

#[test]
fn a_wall_is_solid_round_its_openings() {
    let w = BuildingWall { id: 1, a: [0.0, 0.0], b: [4000.0, 0.0], thickness: 240.0, openings: vec![
        WallOpening { id: 2, opening: Opening::Door, at: 500.0, width: 1000.0, height: 2100.0, sill: 0.0, swing: Swing::LeftIn, left: true },
        WallOpening { id: 3, opening: Opening::Window, at: 2500.0, width: 1000.0, height: 1200.0, sill: 900.0, swing: Swing::LeftIn, left: true },
    ], apart: false, facade: 0.0, bound: false, glass: false, fence: false };
    let p = pieces(&w, 2600.0);
    assert_eq!(p, vec![(0.0, 500.0, 0.0, 2600.0), (500.0, 1500.0, 2100.0, 2600.0), (1500.0, 2500.0, 0.0, 2600.0), (2500.0, 3500.0, 0.0, 900.0), (2500.0, 3500.0, 2100.0, 2600.0), (3500.0, 4000.0, 0.0, 2600.0)]);
}

#[test]
fn rooms_of_spaces_have_no_walls_of_their_own_in_3d() {
    let (mut prj, level, _) = house();
    let ri = add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let c = crate::panel::components(&prj.layout.enclosures[ri]);
    assert!(c.iter().all(|c| !matches!(c.role, crate::panel::Role::RoomWall(Face::Wall(_)))), "the walls of the level instead");
    assert!(c.iter().any(|c| c.role == crate::panel::Role::RoomWall(Face::Roof)), "the ceiling stays");
}

#[test]
fn a_moved_wall_drags_the_walls_ending_at_it() {
    let (mut prj, level, w) = house();
    let r1 = add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    // The front wall (along x at z 3182.5) 500 mm further to the front.
    let front = w[1];
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let f = lv.walls.iter().find(|x| x.id == front).unwrap().clone();
    let to_front = if f.left()[1] > 0.0 { 500.0 } else { -500.0 };
    move_wall(&mut prj, level, front, to_front).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert!((lv.walls.iter().find(|x| x.id == front).unwrap().a[1] - (f.a[1] + 500.0)).abs() < 0.01);
    // The side walls and the inner wall reach it still: the room is 500 mm deeper.
    let inner = lv.walls.iter().find(|x| x.id == w[4]).unwrap();
    assert!((inner.b[1] - 3500.0).abs() < 0.01, "{inner:?}");
    assert_eq!(prj.layout.enclosures[r1].depth, 3500.0);
}

#[test]
fn a_side_of_a_wall_is_a_wall_of_the_room_there() {
    let (mut prj, level, w) = house();
    let r1 = add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let r2 = add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let inner = lv.walls.iter().find(|x| x.id == w[4]).unwrap().clone();
    // Its left side (towards -x for a wall from z 0 to z 3000 … whichever) and the other.
    let rooms: Vec<usize> = [true, false].iter().filter_map(|&l| room_face_of(&prj, level, inner.id, l, 1500.0).map(|r| r.0)).collect();
    assert_eq!(rooms.len(), 2);
    assert!(rooms.contains(&r1) && rooms.contains(&r2));
}

fn wall(id: u64, a: [f32; 2], b: [f32; 2], t: f32) -> BuildingWall {
    BuildingWall { id, a, b, thickness: t, openings: Vec::new(), apart: false, facade: 0.0, bound: false, glass: false, fence: false }
}

#[test]
fn walls_in_line_become_one_with_their_openings() {
    // Two pieces touching, the second drawn the other way round with a door, and a third
    // in line behind a crossing wall (T-joint).
    let mut door = wall(2, [6000.0, 0.0], [3000.0, 0.0], 240.0);
    door.openings.push(WallOpening { id: 9, opening: Opening::Door, at: 500.0, width: 900.0, height: 2100.0, sill: 0.0, swing: Swing::LeftIn, left: true });
    let mut w = vec![wall(1, [0.0, 0.0], [3000.0, 0.0], 240.0), door, wall(3, [6240.0, 0.0], [9000.0, 0.0], 240.0), wall(4, [6120.0, -3000.0], [6120.0, 3000.0], 240.0)];
    tidy(&mut w);
    assert_eq!(w.len(), 2, "{w:?}");
    let line = w.iter().find(|x| x.id == 1).unwrap();
    assert_eq!((line.a, line.b), ([0.0, 0.0], [9000.0, 0.0]));
    // The door 500 … 1400 mm from the end at x 6000 of the second piece: 4600 … 5500 now,
    // on the other side of the wall (its direction turned).
    let o = &line.openings[0];
    assert_eq!((o.id, o.at, o.width, o.left), (9, 4600.0, 900.0, false));
    // Not in line, not as thick or with a gap between: they stay.
    let mut w = vec![wall(1, [0.0, 0.0], [3000.0, 0.0], 240.0), wall(2, [3000.0, 0.0], [5000.0, 0.0], 365.0), wall(3, [5500.0, 0.0], [7000.0, 0.0], 365.0), wall(4, [0.0, 10.0], [-2000.0, 10.0], 240.0)];
    tidy(&mut w);
    assert_eq!(w.len(), 4, "{w:?}");
    // A short piece lying in the walls round it goes.
    let mut w = vec![wall(1, [0.0, 0.0], [5000.0, 0.0], 365.0), wall(2, [1000.0, 50.0], [1240.0, 50.0], 200.0)];
    tidy(&mut w);
    assert_eq!(w.len(), 1);
}

#[test]
fn a_wall_drawn_on_from_another_in_line_joins_it() {
    let (mut prj, level, w) = house();
    let front = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == w[0]).unwrap().clone();
    let id = add_wall(&mut prj, level, front.b, [front.b[0] + 2000.0, front.b[1]], OUTER_WALL).unwrap();
    assert_eq!(id, w[0], "the front wall, longer");
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(lv.walls.len(), 5);
    assert!((lv.walls.iter().find(|x| x.id == w[0]).unwrap().length() - (front.length() + 2000.0)).abs() < 0.5);
}

#[test]
fn areas_closed_by_walls_become_rooms() {
    let (mut prj, level, _) = house();
    let made = close_areas(&mut prj, level).unwrap();
    assert_eq!(made.len(), 2, "both rooms of the house");
    assert!(made.iter().all(|&k| prj.layout.enclosures[k].name.starts_with("+ROOM")));
    assert!(close_areas(&mut prj, level).unwrap().is_empty(), "nothing left");
    // An area open on one side stays without a room.
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    add_wall(&mut prj, level, [0.0, 0.0], [3000.0, 0.0], 240.0).unwrap();
    add_wall(&mut prj, level, [3000.0, 0.0], [3000.0, 3000.0], 240.0).unwrap();
    add_wall(&mut prj, level, [3000.0, 3000.0], [0.0, 3000.0], 240.0).unwrap();
    assert!(close_areas(&mut prj, level).unwrap().is_empty());
    add_wall(&mut prj, level, [0.0, 3000.0], [0.0, 0.0], 240.0).unwrap();
    assert_eq!(close_areas(&mut prj, level).unwrap().len(), 1);
}

#[test]
fn two_rooms_on_one_area_become_one_with_the_devices_of_both() {
    let (mut prj, level, w) = house();
    let wz = add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let ku = add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    let id = prj.new_id();
    prj.layout.enclosures[ku].items.push(PanelItem { id, kind: ItemKind::Device, tag: "+KU-X1".into(), face: Face::Wall(0), x: 100.0, w: 80.0, h: 80.0, ..Default::default() });
    let wz_id = prj.layout.enclosures[wz].id;
    // The wall between them goes: one area, one room, with the socket outlet of the other.
    set_wall(&mut prj, level, w[4], None, None, None, true).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(lv.spaces.len(), 1, "{:?}", lv.spaces);
    let rooms: Vec<&Enclosure> = prj.layout.enclosures.iter().filter(|e| e.is_room() && e.level == level).collect();
    assert_eq!(rooms.len(), 1);
    assert_eq!((rooms[0].id, rooms[0].name.as_str()), (wz_id, "+WZ"));
    assert!(rooms[0].item(id).is_some(), "the device of the room that went");
}

#[test]
fn a_wall_stops_before_a_room_would_vanish_and_its_rooms_follow() {
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let ku = add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    let inner = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == w[4]).unwrap().clone();
    // 5 m towards the kitchen (3 m wide): it stops 600 mm before the outer wall.
    let towards = if inner.left()[0] > 0.0 { 5000.0 } else { -5000.0 };
    let id = prj.new_id();
    let ku_ri = prj.layout.enclosures.iter().position(|e| e.name == "+KU").unwrap();
    let along = (0u16..4).find(|&n| crate::panel::side(&prj.layout.enclosures[ku_ri], Face::Wall(n)).is_some_and(|w| w.normal[1].abs() > 0.9)).unwrap();
    prj.layout.enclosures[ku_ri].items.push(PanelItem { id, kind: ItemKind::Device, tag: "+KU-X1".into(), face: Face::Wall(along), x: 2500.0, w: 80.0, h: 80.0, ..Default::default() });
    let done = move_wall(&mut prj, level, w[4], towards).unwrap();
    assert!(done.abs() < 5000.0 && done.abs() > 2000.0, "{done}");
    let ku_room = prj.layout.enclosures.iter().find(|e| e.name == "+KU").unwrap();
    assert!((ku_room.width - MIN_ROOM).abs() < 1.0, "{}", ku_room.width);
    // A device far along a wall of the kitchen that got shorter is on it still.
    let it = ku_room.item(id).unwrap();
    assert!(it.x + it.w <= ku_room.width + 0.5, "{} on a wall {} long", it.x, ku_room.width);
    let _ = ku;
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(lv.spaces.len(), 2, "both rooms are still there");
}

#[test]
fn a_door_moves_along_its_wall() {
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let door = add_opening(&mut prj, level, w[4], Opening::Door, Some(500.0), None, None, Swing::LeftIn, true).unwrap();
    let win = add_opening(&mut prj, level, w[4], Opening::Window, Some(2000.0), Some((600.0, 600.0)), None, Swing::LeftIn, true).unwrap();
    move_opening(&mut prj, level, door, 900.0).unwrap();
    let at = |prj: &Project, id: u64| crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().flat_map(|w| &w.openings).find(|o| o.id == id).unwrap().at;
    assert_eq!(at(&prj, door), 900.0);
    // Not onto the window, not off the wall.
    assert!(move_opening(&mut prj, level, door, 1600.0).is_err());
    move_opening(&mut prj, level, win, 99999.0).unwrap();
    assert!((at(&prj, win) - 2400.0).abs() < 0.5, "at the end of the 3 m wall");
}

#[test]
fn doors_and_windows_keep_off_the_walls_that_join_theirs() {
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    // The inner wall joins the front wall at x 4000 … 4115.
    assert!(add_opening(&mut prj, level, w[0], Opening::Door, Some(3800.0 + 365.0), Some((900.0, 2100.0)), None, Swing::LeftIn, true).is_err(), "into the inner wall");
    let door = add_opening(&mut prj, level, w[0], Opening::Door, Some(1500.0), Some((900.0, 2100.0)), None, Swing::LeftIn, true).unwrap();
    assert!(move_opening(&mut prj, level, door, 3700.0 + 365.0).is_err(), "not dragged into it either");
    // Its size, sill, way of opening and side.
    set_opening(&mut prj, level, door, None, Some((1400.0, 2200.0)), None, Some(Swing::DoubleOut), Some(false)).unwrap();
    let (_, o) = wall_opening(&prj, level, door).unwrap();
    assert_eq!((o.width, o.height, o.sill, o.swing, o.left), (1400.0, 2200.0, 0.0, Swing::DoubleOut, false));
    assert_eq!(Swing::DoubleIn.leaves(0.0, 1000.0), vec![(0.0, 500.0), (1000.0, 500.0)]);
    // Too wide for the room left of the inner wall: refused, nothing changes.
    assert!(set_opening(&mut prj, level, door, None, Some((3000.0, 2200.0)), None, None, None).is_err());
    assert_eq!(wall_opening(&prj, level, door).unwrap().1.width, 1400.0);
}

#[test]
fn doors_and_windows_move_with_the_stretch_of_wall_they_are_in() {
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    // A front wall z 0 from x 0 to 10000 with an inner wall at x 6000; the right outer
    // wall at x 10000 is moved 2 m further out.
    let front = add_wall(&mut prj, level, [0.0, 0.0], [10000.0, 0.0], 240.0).unwrap();
    let right = add_wall(&mut prj, level, [10000.0, 0.0], [10000.0, 4000.0], 240.0).unwrap();
    add_wall(&mut prj, level, [10000.0, 4000.0], [0.0, 4000.0], 240.0).unwrap();
    add_wall(&mut prj, level, [0.0, 4000.0], [0.0, 0.0], 240.0).unwrap();
    add_wall(&mut prj, level, [6000.0, 0.0], [6000.0, 4000.0], 115.0).unwrap();
    // A window in the middle of the stretch right of the inner wall (centre 8000), one left.
    let w1 = add_opening(&mut prj, level, front, Opening::Window, Some(7500.0), Some((1000.0, 1200.0)), None, Swing::LeftIn, true).unwrap();
    let w2 = add_opening(&mut prj, level, front, Opening::Window, Some(2500.0), Some((1000.0, 1200.0)), None, Swing::LeftIn, true).unwrap();
    let r = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|w| w.id == right).unwrap().clone();
    move_wall(&mut prj, level, right, if r.left()[0] > 0.0 { 2000.0 } else { -2000.0 }).unwrap();
    let mid = |prj: &Project, id: u64| { let (w, o) = wall_opening(prj, level, id).unwrap(); w.at(o.at + o.width / 2.0, 0.0)[0] };
    assert!((mid(&prj, w1) - 9000.0).abs() < 11.0, "in the middle of the stretch 6000 … 12000 still: {}", mid(&prj, w1));
    assert!((mid(&prj, w2) - 3000.0).abs() < 1.0, "left of the inner wall it stays: {}", mid(&prj, w2));
}

/// Where a device on a wall of room `name` is in the building's floor plan.
fn device_at(prj: &Project, name: &str, id: u64) -> [f32; 2] {
    let e = prj.layout.enclosures.iter().find(|e| e.name == name).unwrap();
    let it = e.item(id).unwrap();
    let w = crate::panel::side(e, it.face).unwrap();
    let (st, r, site) = (w.start(), w.right(), e.site.unwrap());
    let along = it.x + it.w / 2.0;
    [st[0] + r[0] * along + site.x, st[1] + r[1] * along + site.z]
}

#[test]
fn devices_stay_where_they_were_when_a_wall_between_rooms_goes() {
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let ku = add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    let along = (0u16..4).find(|&n| crate::panel::side(&prj.layout.enclosures[ku], Face::Wall(n)).is_some_and(|w| w.normal[1].abs() > 0.9)).unwrap();
    let id = prj.new_id();
    prj.layout.enclosures[ku].items.push(PanelItem { id, kind: ItemKind::Device, tag: "+KU-X1".into(), face: Face::Wall(along), x: 1000.0, w: 80.0, h: 80.0, ..Default::default() });
    let before = device_at(&prj, "+KU", id);
    set_wall(&mut prj, level, w[4], None, None, None, true).unwrap();
    let after = device_at(&prj, "+WZ", id);
    assert!((before[0] - after[0]).abs() < 1.0 && (before[1] - after[1]).abs() < 1.0, "{before:?} → {after:?}");
}

#[test]
fn devices_stay_when_a_door_moves_step_aside_and_come_back() {
    let (mut prj, level, w) = house();
    let wz = add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    let door = add_opening(&mut prj, level, w[4], Opening::Door, Some(500.0), None, None, Swing::LeftIn, true).unwrap();
    // A switch on the inner wall of the living room, 1 m beside the door.
    let face = (0u16..4).find(|&n| crate::panel::side(&prj.layout.enclosures[wz], Face::Wall(n)).is_some_and(|s| s.normal[0].abs() > 0.9 && s.start()[0] > 3000.0)).unwrap();
    let cut = prj.layout.enclosures[wz].items.iter().find(|i| i.kind == ItemKind::Cutout && i.face == Face::Wall(face)).unwrap().clone();
    let id = prj.new_id();
    prj.layout.enclosures[wz].items.push(PanelItem { id, kind: ItemKind::Device, tag: "+WZ-S1".into(), face: Face::Wall(face), x: cut.x + cut.w + 1000.0, y: 1200.0, w: 80.0, h: 80.0, ..Default::default() });
    let spot = |prj: &Project| {
        let e = prj.layout.enclosures.iter().find(|e| e.name == "+WZ").unwrap();
        let c = e.items.iter().find(|i| i.kind == ItemKind::Cutout && i.face == Face::Wall(face)).unwrap();
        let it = e.item(id).unwrap();
        (it.x, it.x + it.w > c.x && it.x < c.x + c.w)
    };
    let (x0, _) = spot(&prj);
    // A little way: the switch stays where it is (R10.8).
    move_opening(&mut prj, level, door, 700.0).unwrap();
    assert!((spot(&prj).0 - x0).abs() < 1.0, "stays: {x0} → {}", spot(&prj).0);
    // Onto it: it steps aside, never into the gap.
    let q = wall_anchors(&prj, level).into_iter().find(|a| a.0 == id).unwrap().1;
    let (wall, o) = wall_opening(&prj, level, door).unwrap();
    let u = (q[0] - wall.a[0]) * wall.dir()[0] + (q[1] - wall.a[1]) * wall.dir()[1];
    move_opening(&mut prj, level, door, ((u - o.width / 2.0) / 10.0).round() * 10.0).unwrap();
    let (x1, inside) = spot(&prj);
    assert!(!inside && (x1 - x0).abs() > 10.0, "aside: {x0} → {x1}");
    // The door back: the switch at its own place again.
    move_opening(&mut prj, level, door, 500.0).unwrap();
    assert!((spot(&prj).0 - x0).abs() < 1.0, "back: {x0} → {}", spot(&prj).0);
}

/// Five rooms as walls_from_rooms makes them: inner walls ending at the faces of the wall
/// across them (not at its axis).
fn upper_floor() -> (Project, u64, u64) {
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let o = OUTER_WALL;
    for (a, z) in [([-o, -o / 2.0], [10000.0 + o, -o / 2.0]), ([-o / 2.0, -o], [-o / 2.0, 9000.0 + o]), ([10000.0 + o / 2.0, -o], [10000.0 + o / 2.0, 9000.0 + o]), ([-o, 9000.0 + o / 2.0], [10000.0 + o, 9000.0 + o / 2.0])] {
        add_wall(&mut prj, level, a, z, o).unwrap();
    }
    let across = add_wall(&mut prj, level, [0.0, 5120.0], [10000.0, 5120.0], 240.0).unwrap();
    add_wall(&mut prj, level, [5120.0, 0.0], [5120.0, 5000.0], 240.0).unwrap();
    add_wall(&mut prj, level, [3620.0, 5240.0], [3620.0, 9000.0], 240.0).unwrap();
    add_wall(&mut prj, level, [6860.0, 5240.0], [6860.0, 9000.0], 240.0).unwrap();
    for (n, at) in [("+SZ", [2500.0, 2500.0]), ("+KI1", [7500.0, 2500.0]), ("+FLO", [1700.0, 7000.0]), ("+BAD", [5200.0, 7000.0]), ("+KI2", [8500.0, 7000.0])] {
        add_space(&mut prj, level, n, Some(at), None, false).unwrap();
    }
    (prj, level, across)
}

#[test]
fn a_wall_set_aside_takes_the_walls_ending_at_its_faces_along() {
    let (mut prj, level, across) = upper_floor();
    set_wall(&mut prj, level, across, Some([0.0, 5162.0]), Some([10000.0, 5162.0]), None, false).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(lv.spaces.len(), 5, "no room lost: {:?}", lv.spaces.iter().map(|s| &s.name).collect::<Vec<_>>());
}

#[test]
fn the_length_of_a_wall_of_a_room_moves_the_wall_of_the_level() {
    let (mut prj, level, _) = upper_floor();
    let ri = prj.layout.enclosures.iter().position(|e| e.name == "+SZ").unwrap();
    // The wall of +SZ along x at its top (z 0): 5000 → 5042 mm moves the wall at its end.
    let n = (0..4).find(|&n| { let w = crate::panel::walls(&prj.layout.enclosures[ri])[n]; w.normal[1].abs() > 0.9 && w.length() > 4000.0 }).unwrap();
    let len = crate::panel::walls(&prj.layout.enclosures[ri])[n].length();
    let done = set_room_wall_length(&mut prj, ri, n, len + 42.0).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(lv.spaces.len(), 5);
    let sz = prj.layout.enclosures.iter().find(|e| e.name == "+SZ").unwrap();
    assert!((crate::panel::walls(sz)[n].length() - done).abs() < 1.0 && (done - 5042.0).abs() < 1.0, "{done}");
}

#[test]
fn a_wall_moved_stops_before_its_end_would_come_into_a_door() {
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    // A door in the front wall (outer, along x) right of the inner wall at x 4057.5.
    let front = w[0];
    let (fw, _) = (crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == front).unwrap().clone(), ());
    let door_at = 4057.5 - fw.a[0] + 500.0;
    add_opening(&mut prj, level, front, Opening::Door, Some(door_at), Some((900.0, 2100.0)), None, Swing::LeftIn, true).unwrap();
    let inner = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == w[4]).unwrap().clone();
    let right = if inner.left()[0] > 0.0 { 1.0 } else { -1.0 };
    // 900 mm to the right would put its end into the door (500 … 1400 mm right of it).
    let done = move_wall(&mut prj, level, w[4], right * 900.0).unwrap();
    assert!(done.abs() < 500.0 - 115.0 / 2.0 + 1.0, "stops before the door: {done}");
    // Farther, beyond the door, it may go.
    let (mut prj2, level2, w2) = house();
    add_space(&mut prj2, level2, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    add_opening(&mut prj2, level2, w2[0], Opening::Door, Some(door_at), Some((900.0, 2100.0)), None, Swing::LeftIn, true).unwrap();
    let done = move_wall(&mut prj2, level2, w2[4], right * 1600.0).unwrap();
    assert!((done.abs() - 1600.0).abs() < 1.0, "{done}");
}

#[test]
fn a_door_goes_over_onto_another_wall() {
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let door = add_opening(&mut prj, level, w[4], Opening::Door, Some(500.0), None, None, Swing::LeftIn, true).unwrap();
    opening_to_wall(&mut prj, level, door, w[2], 1000.0).unwrap();
    let (on, o) = wall_opening(&prj, level, door).unwrap();
    assert_eq!((on.id, o.at), (w[2], 1000.0));
    assert!(crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == w[4]).unwrap().openings.is_empty());
    // Not where another wall joins it.
    assert!(opening_to_wall(&mut prj, level, door, w[0], 4057.5 + 365.0 - 400.0).is_err());
}

#[test]
fn the_clear_widths_beside_a_wall_are_its_rooms() {
    let (mut prj, level, w) = house();
    let inner = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == w[4]).unwrap().clone();
    let (l, r) = clear_widths(&prj, level, w[4]).unwrap();
    // The living room 4000 wide on the side x < 4057.5, the kitchen 3000 on the other.
    let (west, east) = if inner.left()[0] < 0.0 { (l, r) } else { (r, l) };
    assert!((west.unwrap() - 4000.0).abs() < 1.0 && (east.unwrap() - 3000.0).abs() < 1.0, "{west:?} {east:?}");
    // Set by dimension: the living room 4500 wide.
    let off = if inner.left()[0] < 0.0 { west.unwrap() - 4500.0 } else { 4500.0 - west.unwrap() };
    move_wall(&mut prj, level, w[4], off).unwrap();
    let (l, r) = clear_widths(&prj, level, w[4]).unwrap();
    let west = if inner.left()[0] < 0.0 { l } else { r };
    assert!((west.unwrap() - 4500.0).abs() < 1.0, "{west:?}");
}

#[test]
fn an_outdoor_area_belongs_to_the_site_and_reaches_the_ground_level() {
    let (mut prj, level, _) = house();
    let ga = add_space(&mut prj, level, "+GA", None, Some(vec![[0.0, -3500.0], [6000.0, -3500.0], [6000.0, -400.0], [0.0, -400.0]]), true).unwrap();
    let e = &prj.layout.enclosures[ga];
    assert!(e.outdoor && e.level == 0, "on no building");
    assert!(crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().spaces.iter().all(|s| s.name != "+GA"));
    // Its corners where they were drawn, in the plant.
    let (lo, hi) = crate::panel::bounds(&crate::panel::outline(e).into_iter().map(|q| { let v = crate::panel::site_poses(&prj)[ga].apply([q[0], 0.0, q[1]]); [v[0], v[2]] }).collect::<Vec<_>>());
    assert!((lo[1] + 3500.0).abs() < 1.0 && (hi[0] - 6000.0).abs() < 1.0, "{lo:?} {hi:?}");
    assert!(crate::panel::buildings::outdoor_for(&prj.layout, level).contains(&ga), "the ground level reaches it");
    assert!(crate::panel::buildings::rooms_with_outdoor(&prj.layout, level).contains(&ga));
}

#[test]
fn walls_ending_at_a_wall_follow_its_faces_when_it_gets_thinner_or_thicker() {
    let (mut prj, level, across) = upper_floor();
    for t in [115.0, 365.0, 240.0] {
        set_wall(&mut prj, level, across, None, None, Some(t), false).unwrap();
        let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
        assert_eq!(lv.spaces.len(), 5, "{t} mm: {:?}", lv.spaces.iter().map(|s| &s.name).collect::<Vec<_>>());
        // The inner walls below and above end at its faces.
        let w = lv.walls.iter().find(|w| w.id == across).unwrap();
        let face = (5120.0 - t / 2.0, 5120.0 + t / 2.0);
        for o in lv.walls.iter().filter(|o| o.dir()[1].abs() > 0.9 && o.thickness < 300.0) {
            let near = [o.a[1], o.b[1]].into_iter().any(|z| (z - face.0).abs() < 1.0 || (z - face.1).abs() < 1.0);
            assert!(near, "{t}: wall {:?}–{:?} off the faces of {:?}", o.a, o.b, (w.a, w.thickness));
        }
    }
}

#[test]
fn a_wall_crossing_another_stops_before_its_window() {
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    // A wall along z crossing one along x at x 2000; a window in that one from x 2500.
    let across = add_wall(&mut prj, level, [0.0, 3000.0], [6000.0, 3000.0], 240.0).unwrap();
    let w = add_wall(&mut prj, level, [2000.0, 0.0], [2000.0, 6000.0], 240.0).unwrap();
    assert_ne!(w, across, "the id of the new wall, not of the one it crosses");
    add_opening(&mut prj, level, across, Opening::Window, Some(2500.0), Some((1000.0, 1200.0)), None, Swing::LeftIn, true).unwrap();
    let wall = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == w).unwrap().clone();
    let right = if wall.left()[0] > 0.0 { 1.0 } else { -1.0 };
    let done = move_wall(&mut prj, level, w, right * 1000.0).unwrap();
    assert!(done.abs() <= 500.0 - 120.0 + 1.0, "stops before the window: {done}");
}

#[test]
fn a_wall_is_split_at_the_walls_across_it_and_stays_apart() {
    let (mut prj, level, across) = upper_floor();
    // The long inner wall z 5120 has three walls across it (one above, two below).
    let parts = split_wall(&mut prj, level, across).unwrap();
    assert_eq!(parts.len(), 4, "{parts:?}");
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert!(parts.iter().all(|p| lv.walls.iter().any(|w| w.id == *p && w.apart)), "kept apart");
    assert_eq!(lv.spaces.len(), 5, "the rooms stay");
    // A change to one of them does not join them again.
    set_wall(&mut prj, level, parts[0], None, None, Some(240.0), false).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(lv.walls.iter().filter(|w| parts.contains(&w.id)).count(), 4);
}

#[test]
fn a_device_on_the_outside_of_a_wall_is_on_its_outer_face() {
    let (mut prj, level, w) = house();
    let wz = add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let id = crate::installation::place_at(&mut prj, wz, "GEN.SOCKET-F-OUT-AP", [1500.0, -500.0], Some(600.0)).unwrap();
    let e = &prj.layout.enclosures[wz];
    let it = e.item(id).unwrap();
    assert!(matches!(it.face, Face::Outside(_)));
    let pl = crate::installation::placed(&prj, &crate::panel::site_poses(&prj), wz, it).unwrap();
    let (lo, _) = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == w[0]).unwrap().rect();
    // The outer face of the front wall (365 mm), not in the wall.
    assert!((pl.at[1] - lo[1]).abs() < 1.0, "{:?} against {:?}", pl.at, lo);
}

#[test]
fn a_cabinet_keeps_its_place_and_out_of_a_moved_wall() {
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let ku = add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    let cab = Enclosure { id: prj.new_id(), name: "+UV1".into(), width: 550.0, height: 1100.0, depth: 140.0, ..Default::default() };
    prj.layout.enclosures.push(cab);
    let ci = prj.layout.enclosures.len() - 1;
    // In the kitchen on the inner wall (its rear at x 0 of the kitchen, its front to +x).
    let on_wall = crate::panel::against_wall(&prj, ku, ci, SitePlace { x: 0.0, z: 1275.0, angle: 90.0 });
    crate::panel::set_room(&mut prj, ci, Some(ku), Some(on_wall)).unwrap();
    let at = |prj: &Project| { let ri = crate::panel::room_of(&prj.layout, ci).unwrap(); let p = crate::panel::room_place(prj, ci).unwrap(); let s = prj.layout.enclosures[ri].site.unwrap(); (p.x + s.x, p.z + s.z) };
    let before = at(&prj);
    // The inner wall 500 mm into the kitchen: the cabinet goes along, in the kitchen still.
    let inner = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == w[4]).unwrap().clone();
    let to_kitchen = if inner.left()[0] > 0.0 { 500.0 } else { -500.0 };
    move_wall(&mut prj, level, w[4], to_kitchen).unwrap();
    let after = at(&prj);
    let ri = crate::panel::room_of(&prj.layout, ci).unwrap();
    let corners = crate::panel::footprint(&prj, ri, ci);
    let (lo, _) = crate::panel::bounds(&corners);
    assert!(lo[0] >= -0.5, "inside the kitchen, not in the wall: {corners:?}");
    assert!((after.1 - before.1).abs() < 1.0, "same place along the wall: {before:?} → {after:?}");
    // A wall moved away from it: hanging on it, it goes along (R16.20) …
    move_wall(&mut prj, level, w[4], -to_kitchen * 2.0).unwrap();
    assert!((at(&prj).0 - after.0 + to_kitchen * 2.0).abs() < 1.0, "{:?} {after:?}", at(&prj));
    // … standing on a plinth, it stays where it was in the building.
    prj.layout.enclosures[ci].build.plinth = 100.0;
    let stood = at(&prj);
    move_wall(&mut prj, level, w[4], to_kitchen).unwrap();
    assert!((at(&prj).0 - stood.0).abs() < 1.0);
}

#[test]
fn taking_away_the_wall_between_two_rooms_keeps_their_cabinet() {
    // R19: the rooms become one, the indices of the enclosures after them shift.
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let ku = add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    let id = prj.new_id();
    prj.layout.enclosures.push(Enclosure { id, name: "+UV1".into(), width: 550.0, height: 1100.0, depth: 140.0, ..Default::default() });
    let ci = prj.layout.enclosures.len() - 1;
    let on_wall = crate::panel::against_wall(&prj, ku, ci, SitePlace { x: 1000.0, z: 0.0, angle: 0.0 });
    crate::panel::set_room(&mut prj, ci, Some(ku), Some(on_wall)).unwrap();
    let rooms = crate::panel::rooms(&prj.layout).len();
    set_wall(&mut prj, level, w[4], None, None, None, true).unwrap();
    assert_eq!(crate::panel::rooms(&prj.layout).len(), rooms - 1, "one room now");
    let ci = prj.layout.enclosures.iter().position(|e| e.id == id).expect("the cabinet is still there");
    assert!(crate::panel::room_of(&prj.layout, ci).is_some(), "in the room");
}

#[test]
fn a_cabinet_on_a_wall_turned_aslant_turns_with_it() {
    // R16.20: the end of the inner wall at the rear moved 600 mm along it.
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let ku = add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    let cab = Enclosure { id: prj.new_id(), name: "+UV1".into(), width: 550.0, height: 1100.0, depth: 140.0, ..Default::default() };
    prj.layout.enclosures.push(cab);
    let ci = prj.layout.enclosures.len() - 1;
    let on_wall = crate::panel::against_wall(&prj, ku, ci, SitePlace { x: 0.0, z: 1275.0, angle: 90.0 });
    crate::panel::set_room(&mut prj, ci, Some(ku), Some(on_wall)).unwrap();
    let x1 = 4000.0 + INNER_WALL / 2.0;
    move_anchor(&mut prj, level, [x1, 3000.0], [x1 + 600.0, 3000.0]).unwrap();
    let wall = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == w[4]).unwrap().clone();
    let ri = crate::panel::room_of(&prj.layout, ci).unwrap();
    let site = prj.layout.enclosures[ri].site.unwrap();
    let f = crate::panel::footprint(&prj, ri, ci).map(|q| [q[0] + site.x, q[1] + site.z]);
    // Its rear along the face of the wall, its front off it by its depth.
    let d = wall.dir();
    let off = |q: [f32; 2]| ((q[0] - wall.a[0]) * -d[1] + (q[1] - wall.a[1]) * d[0]).abs();
    let face = wall.thickness / 2.0;
    assert!((off(f[0]) - face).abs() < 2.0 && (off(f[1]) - face).abs() < 2.0, "rear on the wall: {f:?} {wall:?}");
    assert!((off(f[2]) - face - 140.0).abs() < 2.0, "front off it: {f:?}");
}

#[test]
fn a_device_never_hangs_in_a_door_but_may_sit_above_it() {
    let (mut prj, level, w) = house();
    let wz = add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    // A door in the front wall (inside face z 0) from x 1000 to 1900.
    let (fw, _) = (crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == w[0]).unwrap().clone(), ());
    let start = 1000.0 - fw.a[0].min(fw.b[0]);
    add_opening(&mut prj, level, w[0], Opening::Door, Some(start), Some((900.0, 2100.0)), None, Swing::LeftIn, true).unwrap();
    let low = crate::installation::place_at(&mut prj, wz, "GEN.SOCKET-F-UP", [3000.0, 100.0], Some(300.0)).unwrap();
    let high = crate::installation::place_at(&mut prj, wz, "GEN.SOCKET-F-UP", [3000.0, 100.0], Some(2300.0)).unwrap();
    let x_of = |prj: &Project, id: u64| { let e = &prj.layout.enclosures[wz]; let it = e.item(id).unwrap(); crate::installation::placed(prj, &crate::panel::site_poses(prj), wz, it).unwrap().at[0] };
    // R18.1: the preview while dragging shows it beside the door, where it goes.
    let (_, pv) = crate::installation::move_preview(&prj, wz, low, [1450.0, 100.0]).unwrap();
    assert!(!(1000.0..=1900.0).contains(&pv.at[0]), "preview not in the door: {}", pv.at[0]);
    // Both dragged into the middle of the door.
    crate::installation::move_item(&mut prj, wz, low, [1450.0, 100.0]).unwrap();
    crate::installation::move_item(&mut prj, wz, high, [1450.0, 100.0]).unwrap();
    let xl = x_of(&prj, low);
    assert!(!(1000.0..=1900.0).contains(&xl), "not in the door: {xl}");
    assert!((xl - pv.at[0]).abs() < 1.0, "where the preview showed: {xl} {}", pv.at[0]);
    assert!((x_of(&prj, high) - 1450.0).abs() < 60.0, "above it it stays: {}", x_of(&prj, high));
}

#[test]
fn a_device_let_go_on_the_wall_itself_goes_onto_its_face() {
    let (mut prj, level, _) = house();
    let wz = add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let it = crate::installation::place_at(&mut prj, wz, "GEN.SOCKET-F-UP", [2000.0, 100.0], Some(300.0)).unwrap();
    // Into the middle of the front wall (its inside face at z 0): no longer refused.
    let at = [2500.0, -OUTER_WALL * 0.4];
    let (_, pv) = crate::installation::move_preview(&prj, wz, it, at).expect("a preview on the wall");
    assert!((pv.at[0] - 2500.0).abs() < 60.0, "along: {:?}", pv.at);
    crate::installation::move_item(&mut prj, wz, it, at).unwrap();
    let e = &prj.layout.enclosures[wz];
    let now = crate::installation::placed(&prj, &crate::panel::site_poses(&prj), wz, e.item(it).unwrap()).unwrap();
    assert!((now.at[0] - pv.at[0]).abs() < 1.0 && now.at[1].abs() < 60.0, "on the inside face: {:?}", now.at);
}

/// A room of five walls, one of them at an angle (from x 6000 z 3000 to x 2000 z 5000).
fn slanted_house() -> (Project, u64, u64) {
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let t = 240.0;
    add_wall(&mut prj, level, [0.0, 0.0], [6000.0, 0.0], t).unwrap();
    add_wall(&mut prj, level, [6000.0, 0.0], [6000.0, 3000.0], t).unwrap();
    let slant = add_wall(&mut prj, level, [6000.0, 3000.0], [2000.0, 5000.0], t).unwrap();
    add_wall(&mut prj, level, [2000.0, 5000.0], [0.0, 5000.0], t).unwrap();
    add_wall(&mut prj, level, [0.0, 5000.0], [0.0, 0.0], t).unwrap();
    (prj, level, slant)
}

#[test]
fn a_wall_at_an_angle_closes_a_room_with_a_slanted_side() {
    let (mut prj, level, slant) = slanted_house();
    let ri = add_space(&mut prj, level, "+WZ", Some([2000.0, 2000.0]), None, false).unwrap();
    let e = &prj.layout.enclosures[ri];
    let ws = crate::panel::walls(e);
    assert_eq!(ws.len(), 5, "{:?}", crate::panel::outline(e));
    let sw = ws.iter().find(|w| { let d = w.dir(); d[0].abs() > 0.1 && d[1].abs() > 0.1 }).expect("a slanted wall of the room");
    // Its inner face: the axis 4472 mm long less what the walls at its ends take.
    assert!(sw.length() > 4000.0 && sw.length() < 4472.0, "{}", sw.length());
    // A door in the slanted wall is a door of the room.
    add_opening(&mut prj, level, slant, Opening::Door, Some(1500.0), None, None, Swing::LeftIn, true).unwrap();
    let e = &prj.layout.enclosures[ri];
    assert!(e.items.iter().any(|i| i.kind == ItemKind::Cutout && i.opening == Opening::Door), "{:?}", e.items.iter().map(|i| (i.kind, i.face)).collect::<Vec<_>>());
    // A socket outlet on it.
    let id = crate::installation::place_at(&mut prj, ri, "GEN.SOCKET-F-UP", [4000.0, 3800.0], Some(300.0)).unwrap();
    let it = prj.layout.enclosures[ri].item(id).unwrap();
    let w = crate::panel::side(&prj.layout.enclosures[ri], it.face).unwrap();
    let d = w.dir();
    assert!(d[0].abs() > 0.1 && d[1].abs() > 0.1, "on the slanted wall: {:?}", it.face);
}

#[test]
fn the_outline_of_a_slanted_wall_stops_at_the_walls_it_meets() {
    let (prj, level, slant) = slanted_house();
    let lv = level_of(&prj, level).unwrap();
    let si = lv.walls.iter().position(|w| w.id == slant).unwrap();
    let c = lv.walls[si].corners();
    // A corner piece at each of its ends, so that the faces meet in a mitre.
    let shapes = footprints(&lv.walls);
    assert_eq!(shapes.len(), 2 * lv.walls.len(), "a corner piece at every corner");
    // Its faces: the inner one runs into the walls at its ends, so a shorter piece
    // shows; the outer one meets the corner pieces' outlines at the mitres.
    let lens: Vec<f32> = [(c[0], c[1]), (c[2], c[3])]
        .iter()
        .map(|&(a, b)| uncovered_by(a, b, &shapes, si).iter().map(|(p, q)| (q[0] - p[0]).hypot(q[1] - p[1])).sum())
        .collect();
    let full = lv.walls[si].length();
    assert!(lens.iter().any(|&l| l > 3500.0 && l < full - 100.0), "{lens:?} of {full}");
    // The outer corner is closed: a point just outside both faces' meeting is covered.
    let tip = shapes[lv.walls.len()..].iter().flat_map(|c| c.iter()).copied().fold([0.0f32, 0.0], |m, q| if q[0] + q[1] > m[0] + m[1] { q } else { m });
    assert!(tip[0] + tip[1] > 6000.0 + 3000.0 + 120.0, "{tip:?}");
}

#[test]
fn a_slanted_wall_takes_a_new_end_and_the_room_follows() {
    let (mut prj, level, slant) = slanted_house();
    let ri = add_space(&mut prj, level, "+WZ", Some([2000.0, 2000.0]), None, false).unwrap();
    // Given length and angle: the end at the corner with the wall along z moves there.
    let w = level_of(&prj, level).unwrap().walls.iter().find(|w| w.id == slant).unwrap().clone();
    let len = w.length();
    let r = 150f32.to_radians();
    let to = [w.a[0] + len * r.cos(), w.a[1] + len * r.sin()];
    set_wall(&mut prj, level, slant, None, Some(to), None, false).unwrap();
    let w = level_of(&prj, level).unwrap().walls.iter().find(|w| w.id == slant).unwrap().clone();
    assert!((w.length() - len).abs() < 1.0 && w.slanted(), "{w:?}");
    assert!(!crate::panel::walls(&prj.layout.enclosures[ri]).is_empty());
}

#[test]
fn three_walls_close_a_triangular_room() {
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [6000.0, 0.0]), ([6000.0, 0.0], [3000.0, 4000.0]), ([3000.0, 4000.0], [0.0, 0.0])] {
        add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    let ri = add_space(&mut prj, level, "+DR", Some([3000.0, 1000.0]), None, false).unwrap();
    let e = &prj.layout.enclosures[ri];
    assert_eq!(crate::panel::outline(e).len(), 3, "{:?}", e.outline);
    assert_eq!(crate::panel::walls(e).len(), 3);
}

fn wall_by(prj: &Project, level: u64, f: impl Fn(&BuildingWall) -> bool) -> BuildingWall {
    level_of(prj, level).unwrap().walls.iter().find(|w| f(w)).unwrap().clone()
}

#[test]
fn a_slanted_wall_keeps_its_angle_when_a_wall_it_ends_at_moves() {
    let (mut prj, level, slant) = slanted_house();
    let before = wall_by(&prj, level, |w| w.id == slant).dir();
    let right = wall_by(&prj, level, |w| (w.a[0] - 6000.0).abs() < 1.0 && (w.b[0] - 6000.0).abs() < 1.0);
    let off = if right.left()[0] > 0.0 { 1000.0 } else { -1000.0 };
    assert!((move_wall(&mut prj, level, right.id, off).unwrap() - off).abs() < 0.5);
    let s = wall_by(&prj, level, |w| w.id == slant);
    let d = s.dir();
    assert!((d[0] - before[0]).abs() < 0.001 && (d[1] - before[1]).abs() < 0.001, "the same angle: {d:?} {before:?}");
    // It still ends at the moved wall (x 7000), now 500 mm further up.
    let end = if s.a[0] > s.b[0] { s.a } else { s.b };
    assert!((end[0] - 7000.0).abs() < 1.0 && (end[1] - 2500.0).abs() < 1.0, "{end:?}");
    // The moved wall ends at that corner too: it does not stand out beyond the slanted wall.
    let m = wall_by(&prj, level, |w| w.id == right.id);
    assert!((m.a[1].max(m.b[1]) - 2500.0).abs() < 1.0, "{m:?}");
    // And the slanted wall moved: the walls at its ends keep their angles too.
    let t = wall_by(&prj, level, |w| w.id == slant);
    let k = if t.left()[1] > 0.0 { 500.0 } else { -500.0 };
    move_wall(&mut prj, level, slant, k).unwrap();
    let r = wall_by(&prj, level, |w| (w.a[0] - 7000.0).abs() < 1.0 && (w.b[0] - 7000.0).abs() < 1.0);
    assert!(r.dir()[0].abs() < 0.001, "the wall along z stays along z: {r:?}");
    let low = wall_by(&prj, level, |w| (w.a[1] - w.b[1]).abs() < 1.0 && w.a[1] > 4000.0);
    assert!(low.dir()[1].abs() < 0.001, "the wall along x stays along x: {low:?}");
}

#[test]
fn a_wall_turned_lengthens_the_walls_at_its_ends_and_keeps_their_angles() {
    let (mut prj, level, slant) = slanted_house();
    let before = wall_by(&prj, level, |w| w.id == slant).dir();
    let right = wall_by(&prj, level, |w| (w.a[0] - 6000.0).abs() < 1.0 && (w.b[0] - 6000.0).abs() < 1.0);
    // Turned about its end at z 0 so that its other end comes 500 mm further out.
    let (a, b) = if right.a[1] < right.b[1] { (right.a, right.b) } else { (right.b, right.a) };
    let to = [b[0] + 500.0, b[1]];
    let (na, nb) = if right.a == a { (None, Some(to)) } else { (Some(to), None) };
    set_wall(&mut prj, level, right.id, na, nb, None, false).unwrap();
    let s = wall_by(&prj, level, |w| w.id == slant);
    let d = s.dir();
    assert!((d[0] - before[0]).abs() < 0.001 && (d[1] - before[1]).abs() < 0.001, "the slanted wall keeps its angle: {d:?}");
    let end = if s.a[0] > s.b[0] { s.a } else { s.b };
    // On the turned wall's axis (from x 6000 z 0 to x 6500 z 3000).
    let t = wall_by(&prj, level, |w| w.id == right.id);
    let rel = [end[0] - t.a[0], end[1] - t.a[1]];
    assert!((rel[0] * t.left()[0] + rel[1] * t.left()[1]).abs() < 1.0, "{end:?} {t:?}");
    assert!(end[0] > 6000.0, "longer: {end:?}");
    let _ = a;
}

#[test]
fn a_wall_split_at_a_wall_crossing_it_ends_at_its_faces_and_joins_again() {
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    add_wall(&mut prj, level, [0.0, 3000.0], [6000.0, 3000.0], 240.0).unwrap();
    let v = add_wall(&mut prj, level, [2000.0, 0.0], [2000.0, 6000.0], 240.0).unwrap();
    let parts = split_wall(&mut prj, level, v).unwrap();
    assert_eq!(parts.len(), 2);
    let mut zs: Vec<[f32; 2]> = parts.iter().map(|p| { let w = wall_by(&prj, level, |w| w.id == *p); [w.a[1].min(w.b[1]), w.a[1].max(w.b[1])] }).collect();
    zs.sort_by(|a, b| a[0].total_cmp(&b[0]));
    assert_eq!(zs, vec![[0.0, 2880.0], [3120.0, 6000.0]], "ends at the faces of the wall across");
    // Moved away and back: joined again (R10.13).
    let w0 = wall_by(&prj, level, |w| w.id == parts[0]);
    let k = if w0.left()[0] > 0.0 { 1.0 } else { -1.0 };
    move_wall(&mut prj, level, parts[0], 500.0 * k).unwrap();
    assert_eq!(level_of(&prj, level).unwrap().walls.len(), 3, "apart while out of line");
    move_wall(&mut prj, level, parts[0], -500.0 * k).unwrap();
    let lv = level_of(&prj, level).unwrap();
    assert_eq!(lv.walls.len(), 2, "joined again: {:?}", lv.walls);
    // Split again and joined by the command.
    let parts = split_wall(&mut prj, level, v).unwrap();
    assert_eq!(parts.len(), 2);
    assert_eq!(join_wall(&mut prj, level, parts[1]).unwrap(), 1);
    let lv = level_of(&prj, level).unwrap();
    assert_eq!(lv.walls.len(), 2);
    assert!(lv.walls.iter().all(|w| !w.apart));
}

#[test]
fn a_wall_moved_stops_before_a_neighbour_would_shrink_to_nothing_or_turn_over() {
    // R11.2: the short wall under the slanted one moved down far; the slanted wall slides
    // along itself and would carry its end past the wall at x 0.
    let (mut prj, level, slant) = slanted_house();
    let low = wall_by(&prj, level, |w| (w.a[1] - 5000.0).abs() < 1.0 && (w.b[1] - 5000.0).abs() < 1.0);
    let dirs: Vec<(u64, [f32; 2])> =
        prj.layout.buildings[0].levels[0].walls.iter().map(|w| (w.id, w.dir())).collect();
    let off = if low.left()[1] > 0.0 { 3000.0 } else { -3000.0 };
    let done = move_wall(&mut prj, level, low.id, off).unwrap();
    assert!(done.abs() > 100.0 && done.abs() < 1000.0, "stopped short: {done}");
    for (id, d) in dirs {
        let w = wall_by(&prj, level, |w| w.id == id);
        assert!(w.length() >= MIN_WALL - 0.5, "{w:?}");
        assert!(w.dir()[0] * d[0] + w.dir()[1] * d[1] > 0.99, "no wall turns over: {w:?}");
    }
    let s = wall_by(&prj, level, |w| w.id == slant);
    assert!(s.a[0].min(s.b[0]) > -1.0, "the slanted wall stays right of x 0: {s:?}");
}

/// R11.13 (video 4): rooms above and below a wall split at the walls across it; a vertical
/// wall through it and one ending at it from below.
fn split_plan() -> (Project, u64) {
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, c, t) in [
        ([0.0, 0.0], [10000.0, 0.0], 365.0),
        ([10000.0, 0.0], [10000.0, 9000.0], 365.0),
        ([10000.0, 9000.0], [0.0, 9000.0], 365.0),
        ([0.0, 9000.0], [0.0, 0.0], 365.0),
        ([0.0, 5000.0], [10000.0, 5000.0], 115.0),
        ([6000.0, 0.0], [6000.0, 9000.0], 115.0),
        ([3500.0, 5000.0], [3500.0, 9000.0], 115.0),
    ] {
        add_wall(&mut prj, level, a, c, t).unwrap();
    }
    for (name, q) in [("+A", [3000.0, 2500.0]), ("+B", [8000.0, 2500.0]), ("+C", [1500.0, 7000.0]), ("+D", [4700.0, 7000.0]), ("+E", [8000.0, 7000.0])] {
        add_space(&mut prj, level, name, Some(q), None, false).unwrap();
    }
    (prj, level)
}

fn rooms(prj: &Project, level: u64) -> Vec<String> {
    let mut v: Vec<String> = level_of(prj, level).unwrap().spaces.iter().map(|s| s.name.clone()).collect();
    v.sort();
    v
}

#[test]
fn rooms_stay_when_pieces_of_a_split_wall_and_the_walls_at_them_move() {
    let (mut prj, level) = split_plan();
    let all = rooms(&prj, level);
    assert_eq!(all.len(), 5, "{all:?}");
    let h = wall_by(&prj, level, |w| (w.a[1] - 5000.0).abs() < 1.0 && (w.b[1] - 5000.0).abs() < 1.0);
    split_wall(&mut prj, level, h.id).unwrap();
    // The piece between x 3500 and 6000 up, the wall at x 3500 to the left, the piece down.
    let mid = |prj: &Project| wall_by(prj, level, |w| w.dir()[1].abs() < 0.01 && (w.a[0] + w.b[0]) / 2.0 > 3500.0 && (w.a[0] + w.b[0]) / 2.0 < 6000.0 && w.a[1] > 3000.0 && w.a[1] < 7000.0);
    let m = mid(&prj);
    let up = if m.left()[1] < 0.0 { 500.0 } else { -500.0 };
    move_wall(&mut prj, level, m.id, up).unwrap();
    assert_eq!(rooms(&prj, level), all, "after the piece went up");
    let v = wall_by(&prj, level, |w| (w.a[0] - 3500.0).abs() < 1.0 && (w.b[0] - 3500.0).abs() < 1.0);
    let left = if v.left()[0] < 0.0 { 400.0 } else { -400.0 };
    move_wall(&mut prj, level, v.id, left).unwrap();
    assert_eq!(rooms(&prj, level), all, "after the wall at it went left");
    let m = mid(&prj);
    move_wall(&mut prj, level, m.id, -up * 2.0).unwrap();
    assert_eq!(rooms(&prj, level), all, "after the piece went down");
    // Joined again and split once more: still all rooms.
    let m = mid(&prj);
    join_wall(&mut prj, level, m.id).unwrap();
    let v = wall_by(&prj, level, |w| (w.a[0] - 6000.0).abs() < 1.0 && (w.b[0] - 6000.0).abs() < 1.0);
    split_wall(&mut prj, level, v.id).unwrap();
    let low = wall_by(&prj, level, |w| (w.a[0] - 6000.0).abs() < 1.0 && w.a[1].max(w.b[1]) > 8000.0);
    move_wall(&mut prj, level, low.id, 600.0).unwrap();
    assert_eq!(rooms(&prj, level), all, "after a piece of the split wall across moved");
}

#[test]
fn a_door_goes_into_the_corner_of_a_slanted_wall_up_to_where_the_walls_meet() {
    // R11.29, R12.14: the slanted wall meets the wall along x at a shallow angle; the
    // corner piece there reaches some 500 mm along it. A door goes into that corner up to
    // where the other wall covers both faces of the slanted one, not into the other wall.
    let (mut prj, level, slant) = slanted_house();
    let len = wall_by(&prj, level, |w| w.id == slant).length();
    let door = add_opening(&mut prj, level, slant, Opening::Door, Some(1500.0), Some((900.0, 2010.0)), None, Swing::LeftIn, true).unwrap();
    let walls = level_of(&prj, level).unwrap().walls.clone();
    let w = wall_by(&prj, level, |w| w.id == slant);
    let (joined, blocked) = (joined_stretches(&walls, &w), blocked_stretches(&walls, &w));
    assert_eq!((joined.len(), blocked.len()), (2, 2), "{joined:?} {blocked:?}");
    let end = joined.iter().copied().find(|s| s.1 > len - 600.0 && s.0 < len - 300.0).expect("the corner at the end");
    let core = blocked.iter().copied().find(|s| s.1 > len - 600.0).expect("blocked at the end");
    assert!(core.0 > end.0 + 50.0, "blocked {core:?} narrower than the joint {end:?}");
    // Into the corner piece, up to the blocked part: allowed; into it: not.
    assert!(move_opening(&mut prj, level, door, core.0 - 905.0).is_ok(), "into the corner");
    assert!(core.0 - 5.0 > end.0, "the door reaches into the corner piece");
    assert!(move_opening(&mut prj, level, door, core.0 - 800.0).is_err(), "not into the other wall");
}

#[test]
fn a_slanted_wall_moved_out_keeps_the_short_wall_at_its_end() {
    for sense in [1.0, -1.0] {
        slanted_wall_moved(sense);
    }
}

fn slanted_wall_moved(sense: f32) {
    // R12.1: a room with a slanted corner (the garden house of the video); moving the
    // slanted wall outwards shortens the short wall below it but never takes it away, and
    // no wall sticks out beyond a corner.
    let mut prj = Project::default();
    let b = crate::panel::buildings::add_building(&mut prj, "+GH").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let pts = [[0.0, 0.0], [4000.0, 0.0], [4000.0, 2000.0], [1500.0, 3300.0], [0.0, 3300.0]];
    let mut ids = Vec::new();
    for k in 0..5 {
        ids.push(add_wall(&mut prj, level, pts[k], pts[(k + 1) % 5], 240.0).unwrap());
    }
    add_space(&mut prj, level, "+GH", Some([2000.0, 1500.0]), None, false).unwrap();
    let slanted = ids[2];
    let w = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == slanted).unwrap().clone();
    // Outwards: away from the middle of the room.
    let out = sense * if w.left()[0] + w.left()[1] > 0.0 { 1.0 } else { -1.0 };
    for step in (0..250).map(|_| 10.0).chain((0..20).map(|_| -40.0)).chain((0..60).map(|_| 25.0)) {
        let _ = move_wall(&mut prj, level, slanted, out * step);
        let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
        assert_eq!(lv.walls.len(), 5, "after {step}: {:?}", lv.walls.iter().map(|w| (w.a, w.b)).collect::<Vec<_>>());
        for x in &lv.walls {
            assert!(x.length() >= MIN_WALL - 0.5, "after {step}: {:?}", (x.a, x.b));
        }
        // Every end meets another wall's end (closed chain, no spike).
        for x in &lv.walls {
            for e in [x.a, x.b] {
                let meets = lv.walls.iter().filter(|o| o.id != x.id).any(|o| [o.a, o.b].iter().any(|q| (q[0] - e[0]).hypot(q[1] - e[1]) < 1.0));
                assert!(meets, "after {step}: end {e:?} of {:?} open; {:?}", (x.a, x.b), lv.walls.iter().map(|w| (w.a, w.b)).collect::<Vec<_>>());
            }
        }
    }
}

#[test]
fn a_device_on_a_moved_wall_goes_with_it() {
    // R12.1: XD2 on the right wall of the garden house stays on it when the wall is
    // dragged out, it does not jump onto the wall at the top.
    let mut prj = Project::default();
    let b = crate::panel::buildings::add_building(&mut prj, "+GH").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let pts = [[0.0, 0.0], [4000.0, 0.0], [4000.0, 2000.0], [1500.0, 3300.0], [0.0, 3300.0]];
    let mut ids = Vec::new();
    for k in 0..5 {
        ids.push(add_wall(&mut prj, level, pts[k], pts[(k + 1) % 5], 240.0).unwrap());
    }
    let gh = add_space(&mut prj, level, "+GH", Some([2000.0, 1500.0]), None, false).unwrap();
    let id = crate::installation::place_at(&mut prj, gh, "GEN.SOCKET-F-UP", [3880.0, 400.0], Some(300.0)).unwrap();
    let right = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == ids[1]).unwrap().clone();
    let out = if right.left()[0] > 0.0 { 1.0 } else { -1.0 };
    for _ in 0..40 {
        move_wall(&mut prj, level, ids[1], out * 50.0).unwrap();
    }
    let ri = prj.layout.enclosures.iter().position(|e| e.name == "+GH").unwrap();
    let it = prj.layout.enclosures[ri].item(id).unwrap();
    let pl = crate::installation::placed(&prj, &crate::panel::site_poses(&prj), ri, it).unwrap();
    assert!((pl.at[0] - 5880.0).abs() < 2.0 && (pl.at[1] - 400.0).abs() < 2.0, "{:?}", pl.at);
}

#[test]
fn a_device_outside_sits_on_the_facade_of_its_wall() {
    // R15.25: the facade adds to the wall on its outside only.
    let (mut prj, level, w) = house();
    let wz = add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    let id = crate::installation::place_at(&mut prj, wz, "GEN.SOCKET-F-OUT-AP", [1500.0, -500.0], Some(600.0)).unwrap();
    set_facade(&mut prj, level, w[0], 160.0).unwrap();
    set_facade(&mut prj, level, w[4], 50.0).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let front = lv.walls.iter().find(|x| x.id == w[0]).unwrap();
    // The room lies at larger z than the front wall: its left side (z down) is outside.
    assert_eq!(facade_side(lv, front), Some(-front.left()[1].signum()));
    // A wall between two rooms has no facade side.
    assert_eq!(facade_side(lv, lv.walls.iter().find(|x| x.id == w[4]).unwrap()), None);
    let (lo, _) = front.rect();
    let e = &prj.layout.enclosures[wz];
    let pl = crate::installation::placed(&prj, &crate::panel::site_poses(&prj), wz, e.item(id).unwrap()).unwrap();
    assert!((pl.at[1] - (lo[1] - 160.0)).abs() < 1.0, "{:?} against {:?}", pl.at, lo);
}

#[test]
fn a_wall_drawn_across_a_room_leaves_its_devices_where_they_are() {
    // R16.25: the devices on the far side of a new wall stayed in the old room, pushed
    // onto its walls; now they keep their place and go into the new room.
    let (mut prj, level, _) = house();
    let wz = add_space(&mut prj, level, "+WZ", Some([1000.0, 1500.0]), None, false).unwrap();
    let wz_id = prj.layout.enclosures[wz].id;
    let near = crate::installation::place_at(&mut prj, wz, "GEN.SOCKET-F-UP", [1000.0, 100.0], Some(300.0)).unwrap();
    let far = crate::installation::place_at(&mut prj, wz, "GEN.SOCKET-F-UP", [3000.0, 100.0], Some(300.0)).unwrap();
    let back = crate::installation::place_at(&mut prj, wz, "GEN.SOCKET-F-UP", [3200.0, 2900.0], Some(300.0)).unwrap();
    let at = |prj: &Project, id: u64| {
        let ri = prj.layout.enclosures.iter().position(|e| e.is_room() && e.item(id).is_some()).unwrap();
        let pl = crate::installation::placed(prj, &crate::panel::site_poses(prj), ri, prj.layout.enclosures[ri].item(id).unwrap()).unwrap();
        (ri, pl.at)
    };
    let before: Vec<[f32; 2]> = [near, far, back].iter().map(|&id| at(&prj, id).1).collect();
    add_wall(&mut prj, level, [2000.0, 0.0], [2000.0, 3000.0], INNER_WALL).unwrap();
    // (The new room, and the one beside it that was no room yet.)
    assert!(!close_areas(&mut prj, level).unwrap().is_empty());
    for (k, &id) in [near, far, back].iter().enumerate() {
        let (ri, q) = at(&prj, id);
        assert!((q[0] - before[k][0]).abs() < 1.0 && (q[1] - before[k][1]).abs() < 1.0, "{k}: {q:?} was {:?}", before[k]);
        // In the room on its side of the new wall.
        let right = before[k][0] > 2000.0;
        let e = &prj.layout.enclosures[ri];
        let x = e.site.unwrap().x;
        assert_eq!(x > 1900.0, right, "{k}: in {}", e.name);
    }
    assert!(prj.layout.enclosures.iter().any(|e| e.id == wz_id));
}

#[test]
fn a_wall_drawn_across_a_room_leaves_its_cabinet_where_it_is() {
    // R17.11: the devices stayed, but the UV moved.
    for x in [1000.0, 3000.0] {
        let (mut prj, level, _) = house();
        let wz = add_space(&mut prj, level, "+WZ", Some([1000.0, 1500.0]), None, false).unwrap();
        let cab = Enclosure { id: prj.new_id(), name: "+UV1".into(), width: 550.0, height: 1100.0, depth: 140.0, ..Default::default() };
        prj.layout.enclosures.push(cab);
        let ci = prj.layout.enclosures.len() - 1;
        // On the rear wall, its front to -z.
        let on_wall = crate::panel::against_wall(&prj, wz, ci, SitePlace { x, z: 2930.0, angle: 180.0 });
        crate::panel::set_room(&mut prj, ci, Some(wz), Some(on_wall)).unwrap();
        let at = |prj: &Project| {
            let ri = crate::panel::room_of(&prj.layout, ci).unwrap();
            let s = prj.layout.enclosures[ri].site.unwrap();
            let f = crate::panel::footprint(prj, ri, ci).map(|q| [q[0] + s.x, q[1] + s.z]);
            (ri, f)
        };
        let (_, before) = at(&prj);
        add_wall(&mut prj, level, [2000.0, 0.0], [2000.0, 3000.0], INNER_WALL).unwrap();
        close_areas(&mut prj, level).unwrap();
        let (ri, after) = at(&prj);
        for k in 0..4 {
            assert!((after[k][0] - before[k][0]).abs() < 1.0 && (after[k][1] - before[k][1]).abs() < 1.0, "{x}: {after:?} was {before:?}");
        }
        assert_eq!(prj.layout.enclosures[ri].site.unwrap().x > 1900.0, x > 2000.0, "{x}");
    }
}

#[test]
fn a_stretch_of_wall_moved_off_the_others_leaves_no_step_at_its_corners() {
    // R16.5 (picture 1 of 10.12.): the stretch with the door between the two walls of the
    // WC split off and moved into the living room: a step at both its corners.
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let o = OUTER_WALL;
    for (a, z, t) in [([-o, -o / 2.0], [10000.0 + o, -o / 2.0], o), ([-o / 2.0, -o], [-o / 2.0, 9000.0 + o], o), ([10000.0 + o / 2.0, -o], [10000.0 + o / 2.0, 9000.0 + o], o), ([-o, 9000.0 + o / 2.0], [10000.0 + o, 9000.0 + o / 2.0], o), ([0.0, 5120.0], [10000.0, 5120.0], 240.0), ([3620.0, 5240.0], [3620.0, 9000.0], 240.0), ([5660.0, 5240.0], [5660.0, 9000.0], 240.0)] {
        add_wall(&mut prj, level, a, z, t).unwrap();
    }
    for (n, q) in [("+WZ", [2000.0, 2000.0]), ("+DI", [1000.0, 7000.0]), ("+WC", [4500.0, 7000.0]), ("+HWR", [8000.0, 7000.0])] {
        add_space(&mut prj, level, n, Some(q), None, false).unwrap();
    }
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let id = lv.walls.iter().find(|w| w.a[1] == 5120.0 && w.thickness == 240.0).unwrap().id;
    let parts = split_wall(&mut prj, level, id).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let mid = *parts.iter().find(|&&p| lv.walls.iter().any(|w| w.id == p && (w.a[0] - 3620.0).abs() < 1.0 && (w.b[0] - 5660.0).abs() < 1.0)).expect("the stretch of the WC");
    for off in [500.0, -700.0, 1000.0, -1500.0] {
        let mut p = prj.clone();
        let _ = move_wall(&mut p, level, mid, off);
        let ws = crate::panel::buildings::level_by_id(&p.layout, level).unwrap().walls.clone();
        let w = ws.iter().find(|w| w.id == mid).unwrap().clone();
        let mut shapes = footprints(&ws);
        shapes.extend(joints(&ws));
        // Round each end of the stretch (on the axes of the walls of the WC): wall, no step.
        for e in [[3620.0, w.a[1]], [5660.0, w.a[1]]] {
            for (dx, dz) in [(-100.0, -100.0), (100.0, -100.0), (-100.0, 100.0), (100.0, 100.0)] {
                let q = [e[0] + dx, e[1] + dz];
                let inside_room = crate::panel::buildings::level_by_id(&p.layout, level).unwrap().spaces.iter().any(|s| crate::panel::inside_outline(&s.outline, q));
                // (A room reaching into the corner hid the corner piece under its floor.)
                assert!(!inside_room && shapes.iter().any(|c| in_quad(c, q, 0.0)), "by {off}: {q:?} is no wall (in a room: {inside_room}): {ws:?}");
            }
        }
    }
}

#[test]
fn a_wall_is_never_placed_in_a_door_or_window() {
    // R16.26: a door in the front wall (inside face z 0) from x 1000 to 1900.
    let (mut prj, level, w) = house();
    let fw = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == w[0]).unwrap().clone();
    let start = 1000.0 - fw.a[0].min(fw.b[0]);
    add_opening(&mut prj, level, w[0], Opening::Door, Some(start), Some((900.0, 2100.0)), None, Swing::LeftIn, true).unwrap();
    // Ending at the face of the wall in the door, or on its axis, or crossing it there.
    for (a, b) in [([1450.0, 0.0], [1450.0, 2000.0]), ([1450.0, -182.5], [1450.0, 2000.0]), ([1450.0, -1000.0], [1450.0, 2000.0]), ([1950.0, 0.0], [1950.0, 2000.0])] {
        assert!(add_wall(&mut prj, level, a, b, 115.0).is_err(), "{a:?} {b:?}");
    }
    // Beside it, clear of it.
    assert!(add_wall(&mut prj, level, [2100.0, 0.0], [2100.0, 2000.0], 115.0).is_ok());
}

#[test]
fn no_device_goes_on_a_window_front() {
    // R16.3: the front wall of the living room glazed from x 100 to 3900, from the floor.
    let (mut prj, level, w) = house();
    let wz = add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let fw = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == w[0]).unwrap().clone();
    let start = 100.0 - fw.a[0].min(fw.b[0]);
    add_opening(&mut prj, level, w[0], Opening::Window, Some(start), Some((3800.0, 2100.0)), Some(0.0), Swing::LeftIn, true).unwrap();
    let e = &prj.layout.enclosures[wz];
    assert!(crate::panel::room_faces(e).into_iter().any(|f| crate::panel::glazed(e, f)), "the front is a window front");
    // A socket put down right in front of it goes onto another wall.
    let id = crate::installation::place_at(&mut prj, wz, "GEN.SOCKET-F-UP", [600.0, 100.0], Some(300.0)).unwrap();
    let e = &prj.layout.enclosures[wz];
    let it = e.item(id).unwrap();
    assert!(!crate::panel::glazed(e, it.face), "{:?}", it.face);
    let at = crate::installation::placed(&prj, &crate::panel::site_poses(&prj), wz, it).unwrap().at;
    assert!(at[1] > 50.0, "not on the window front: {at:?}");
}

#[test]
fn only_outer_walls_have_an_outside_for_a_facade() {
    // R16.12: the facade is offered on the walls round the house, not between its rooms.
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let wall = |id: u64| lv.walls.iter().find(|x| x.id == id).unwrap();
    for id in &w[..4] {
        assert!(outer_side(lv, wall(*id)).is_some(), "{id}");
    }
    assert!(outer_side(lv, wall(w[4])).is_none());
    // Switched on it gets a facade, on its outside.
    set_facade(&mut prj, level, w[0], FACADE).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let front = lv.walls.iter().find(|x| x.id == w[0]).unwrap();
    assert_eq!(facade_side(lv, front), outer_side(lv, front));
}

#[test]
fn facades_meeting_at_a_corner_of_the_house_fill_it() {
    // R16.28: the front (outer face z -365) and the left wall (outer face x -365), both
    // with 140 mm of facade: their bands reach the corner x -505, z -505.
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    set_facade(&mut prj, level, w[0], FACADE).unwrap();
    set_facade(&mut prj, level, w[2], FACADE).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let corner = [-OUTER_WALL - FACADE, -OUTER_WALL - FACADE];
    for id in [w[0], w[2]] {
        let (c, met) = facade_band(lv, lv.walls.iter().find(|x| x.id == id).unwrap()).unwrap();
        assert_eq!(met.iter().filter(|m| **m).count(), 1, "{id}: {c:?}");
        assert!(c.iter().any(|q| (q[0] - corner[0]).abs() < 0.5 && (q[1] - corner[1]).abs() < 0.5), "{id}: {c:?}");
    }
    // Without a facade beside it, the band ends with the wall.
    let (c, met) = facade_band(lv, lv.walls.iter().find(|x| x.id == w[0]).unwrap()).unwrap();
    let right = c.iter().map(|q| q[0]).fold(f32::MIN, f32::max);
    assert!(!met[0] || !met[1]);
    assert!((right - (7115.0 + OUTER_WALL)).abs() < 0.5, "{c:?}");
}

#[test]
fn two_window_fronts_meeting_at_a_corner_have_glass_round_it() {
    // R16.8: one room, its axes 4000 × 3000 from 0 / 0, its front and left wall glazed
    // from the floor.
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let t = OUTER_WALL;
    let front = add_wall(&mut prj, level, [0.0, 0.0], [4000.0, 0.0], t).unwrap();
    add_wall(&mut prj, level, [4000.0, 0.0], [4000.0, 3000.0], t).unwrap();
    add_wall(&mut prj, level, [4000.0, 3000.0], [0.0, 3000.0], t).unwrap();
    let left = add_wall(&mut prj, level, [0.0, 3000.0], [0.0, 0.0], t).unwrap();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    add_opening(&mut prj, level, front, Opening::Window, Some(300.0), Some((3400.0, 2100.0)), Some(0.0), Swing::LeftIn, true).unwrap();
    assert!(glass_corners(crate::panel::buildings::level_by_id(&prj.layout, level).unwrap()).is_empty(), "one front alone");
    add_opening(&mut prj, level, left, Opening::Window, Some(300.0), Some((2400.0, 2100.0)), Some(0.0), Swing::LeftIn, true).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let glass = glass_corners(lv);
    assert_eq!(glass.len(), 1, "{glass:?}");
    let (quads, lines) = &glass[0];
    assert_eq!((quads.len(), lines.len()), (2, 6));
    // The outer faces meet at the outer corner, the middles at the axes, the inner faces
    // at the corner of the room.
    let near = |q: [f32; 2], x: f32, z: f32| (q[0] - x).abs() < 0.5 && (q[1] - z).abs() < 0.5;
    for (x, z) in [(-t / 2.0, -t / 2.0), (0.0, 0.0), (t / 2.0, t / 2.0)] {
        assert!(lines.iter().any(|l| near(l[1], x, z)), "{x} {z}: {lines:?}");
    }
}

#[test]
fn rooms_stay_when_an_outer_wall_is_removed() {
    // R16.22: the front wall gone, the rooms stay as they were (grey on the plan) while the
    // other walls still span them.
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    let before = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().spaces.clone();
    // R17.7: an outer wall removed leaves a room boundary; removed too, the rooms stay.
    set_wall(&mut prj, level, w[0], None, None, None, true).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert!(lv.walls.iter().find(|x| x.id == w[0]).is_some_and(|x| x.bound && (x.thickness - BOUND).abs() < 0.1), "a thin room boundary in its place");
    // R18: on the middle line of the wall, the rooms grow by half of it and stay closed.
    assert_eq!(lv.spaces.len(), 2, "{:?}", lv.spaces);
    for (a, b) in before.iter().zip(&lv.spaces) {
        let (ba, bb) = (bounds(&a.outline), bounds(&b.outline));
        let grew = (bb.1[0] - bb.0[0]) * (bb.1[1] - bb.0[1]) - (ba.1[0] - ba.0[0]) * (ba.1[1] - ba.0[1]);
        assert!(grew > 1000.0, "{} grew {grew} mm²: {ba:?} → {bb:?}", a.name);
    }
    set_wall(&mut prj, level, w[0], None, None, None, true).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert!(lv.walls.iter().all(|x| x.id != w[0]), "gone");
    assert_eq!(lv.spaces.len(), 2, "{:?}", lv.spaces);
    assert_eq!(crate::panel::rooms(&prj.layout).len(), 2);
}

#[test]
fn a_shelter_of_two_walls_is_closed_by_room_boundaries() {
    // R16.10: a carport, walls at the rear (z 0) and the left (x 0), open to the front
    // and the right: two room boundaries close it into a room.
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let t = 240.0;
    add_wall(&mut prj, level, [0.0, 0.0], [5000.0, 0.0], t).unwrap();
    add_wall(&mut prj, level, [0.0, 0.0], [0.0, 3000.0], t).unwrap();
    assert!(close_areas(&mut prj, level).unwrap().is_empty(), "open");
    let front = add_bound(&mut prj, level, [0.0, 3000.0], [5000.0, 3000.0]).unwrap();
    add_bound(&mut prj, level, [5000.0, 3000.0], [5000.0, 0.0]).unwrap();
    let made = close_areas(&mut prj, level).unwrap();
    assert_eq!(made.len(), 1, "a room");
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(lv.walls.iter().filter(|w| w.bound).count(), 2, "not joined with the walls");
    // No door or window in a boundary, no device on it.
    assert!(add_opening(&mut prj, level, front, Opening::Door, None, None, None, Swing::LeftIn, true).is_err());
    let ri = made[0];
    // Their stand-ins in the room (never drawn) are known as such, its other items not.
    let e = &prj.layout.enclosures[ri];
    assert_eq!(e.items.iter().filter(|i| is_bound_cutout(i)).count(), 2);
    assert!(e.items.iter().filter(|i| i.kind != ItemKind::Cutout).all(|i| !is_bound_cutout(i)));
    // Far from the walls: no wall there to set it on.
    assert!(crate::installation::place_at(&mut prj, ri, "GEN.SOCKET-F-UP", [2500.0, 2950.0], Some(300.0)).is_err());
    // Near the boundary and the left wall: on the wall.
    let id = crate::installation::place_at(&mut prj, ri, "GEN.SOCKET-F-UP", [500.0, 2950.0], Some(300.0)).unwrap();
    let e = &prj.layout.enclosures[ri];
    let at = crate::installation::placed(&prj, &crate::panel::site_poses(&prj), ri, e.item(id).unwrap()).unwrap().at;
    assert!(at[0] < 400.0, "on the left wall, not on the boundary: {at:?}");
}

#[test]
fn a_door_in_a_slanted_wall_is_turned_with_it() {
    let (mut prj, level, slant) = slanted_house();
    let ri = add_space(&mut prj, level, "+WZ", Some([2000.0, 2000.0]), None, false).unwrap();
    add_opening(&mut prj, level, slant, Opening::Door, Some(1500.0), None, None, Swing::LeftIn, true).unwrap();
    let e = &prj.layout.enclosures[ri];
    let it = e.items.iter().find(|i| i.kind == ItemKind::Cutout && i.opening == Opening::Door).unwrap();
    let tris = turned_cutout(e, it, 0.5).expect("turned on a slanted wall");
    // Every corner lies in the door's own box on its face, not in a box along the axes.
    for q in tris.iter().flatten() {
        let [x, y, z] = crate::panel::point_on_face(e, it.face, *q);
        assert!(x > it.x - 0.1 && x < it.x + it.w + 0.1 && y > it.y - 0.1 && y < it.y + it.h + 0.1, "{x} {y}");
        assert!(z > it.z - 0.6 && z < it.z + it.d + 0.6, "{z}");
    }
    // Its box along the axes is wider than the door (what was drawn before).
    let (lo, hi) = crate::panel::item_box(e, it);
    assert!((hi[0] - lo[0]) * (hi[2] - lo[2]) > 2.0 * it.w * it.d);
    // A door in a wall along an axis keeps its box.
    let straight = e.items.iter().find(|i| i.kind == ItemKind::Cutout && crate::panel::side(e, i.face).map(|w| { let d = w.dir(); d[0].abs() < 1e-3 || d[1].abs() < 1e-3 }).unwrap_or(false));
    if let Some(s) = straight {
        assert!(turned_cutout(e, s, 0.5).is_none());
    }
}

#[test]
fn the_facade_is_built_round_the_corner_and_open_at_the_windows() {
    // R15.25: the front with a window and 140 mm of facade, the left wall with one too.
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    set_facade(&mut prj, level, w[0], FACADE).unwrap();
    set_facade(&mut prj, level, w[2], FACADE).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let front = lv.walls.iter().find(|x| x.id == w[0]).unwrap();
    let ps = facade_pieces(lv, front, 2600.0);
    assert_eq!(ps.len(), pieces(front, 2600.0).len());
    // One piece reaches the corner of the house, all lie outside the wall.
    let corner = [-OUTER_WALL - FACADE, -OUTER_WALL - FACADE];
    assert!(ps.iter().flat_map(|(q, ..)| q).any(|q| (q[0] - corner[0]).abs() < 0.5 && (q[1] - corner[1]).abs() < 0.5), "{ps:?}");
    assert!(ps.iter().flat_map(|(q, ..)| q).all(|q| q[1] <= -OUTER_WALL + 0.5), "{ps:?}");
    // An inner wall has none.
    let inner = lv.walls.iter().find(|x| facade_side(lv, x).is_none()).unwrap();
    assert!(facade_pieces(lv, inner, 2600.0).is_empty());
}

#[test]
fn an_outer_wall_with_an_inner_wall_ending_at_its_middle_is_outer() {
    // R16.12: the front wall of two rooms whose inner wall ends at its middle had no
    // facade to switch on.
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let front = add_wall(&mut prj, level, [0.0, 0.0], [8000.0, 0.0], OUTER_WALL).unwrap();
    add_wall(&mut prj, level, [8000.0, 0.0], [8000.0, 4000.0], OUTER_WALL).unwrap();
    add_wall(&mut prj, level, [8000.0, 4000.0], [0.0, 4000.0], OUTER_WALL).unwrap();
    add_wall(&mut prj, level, [0.0, 4000.0], [0.0, 0.0], OUTER_WALL).unwrap();
    add_wall(&mut prj, level, [4000.0, 0.0], [4000.0, 4000.0], 240.0).unwrap();
    add_space(&mut prj, level, "+A", Some([2000.0, 2000.0]), None, false).unwrap();
    add_space(&mut prj, level, "+B", Some([6000.0, 2000.0]), None, false).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let w = lv.walls.iter().find(|w| w.id == front).unwrap();
    let side = outer_side(lv, w).expect("an outer wall");
    // Its outside is in front of it (z below 0).
    assert!(w.at(4000.0, side * 300.0)[1] < 0.0);
}

#[test]
fn the_glass_of_a_window_front_follows_its_length() {
    // R17.6: a window front made longer gets more glass, not a piece of wall; it takes
    // no other door or window.
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let t = OUTER_WALL;
    let front = add_window_front(&mut prj, level, [0.0, 0.0], [4000.0, 0.0], t).unwrap();
    let glass = |prj: &Project| {
        let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
        let w = lv.walls.iter().find(|w| w.id == front).unwrap();
        (w.length(), window_front(w).map(|o| (o.at, o.width)))
    };
    let (len, g) = glass(&prj);
    let (at, width) = g.expect("glazed");
    assert!((at - 50.0).abs() < 0.5 && (width - (len - 100.0)).abs() < 0.5, "{at} {width}");
    set_wall(&mut prj, level, front, None, Some([6000.0, 0.0]), None, false).unwrap();
    let (len, g) = glass(&prj);
    assert!((len - 6000.0).abs() < 0.5);
    assert!((g.unwrap().1 - 5900.0).abs() < 0.5, "{g:?}");
    assert!(add_opening(&mut prj, level, front, Opening::Door, None, None, None, Swing::LeftIn, true).is_err());
    // A wall again: no glass.
    set_wall_kind(&mut prj, level, front, WallKind::Wall, None).unwrap();
    assert_eq!(glass(&prj).1, None);
}

#[test]
fn a_wall_becomes_a_room_boundary_and_back() {
    // R17.1: the kind of a path changes; the room it closes stays.
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let before = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().spaces[0].outline.clone();
    set_wall_kind(&mut prj, level, w[0], WallKind::Bound, None).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let x = lv.walls.iter().find(|x| x.id == w[0]).unwrap();
    assert_eq!(WallKind::of(x), WallKind::Bound);
    assert!(x.openings.is_empty());
    assert_eq!(bounds(&lv.spaces[0].outline), bounds(&before));
    set_wall_kind(&mut prj, level, w[0], WallKind::Wall, None).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(WallKind::of(lv.walls.iter().find(|x| x.id == w[0]).unwrap()), WallKind::Wall);
    assert_eq!(bounds(&lv.spaces[0].outline), bounds(&before));
}

#[test]
fn no_wall_is_left_at_a_corner_of_glass() {
    // R17.5: where two window fronts meet, the stretch of each from its glass to the corner
    // is glass too (no wall built there below the top of the glass).
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let t = OUTER_WALL;
    let front = add_window_front(&mut prj, level, [0.0, 0.0], [4000.0, 0.0], t).unwrap();
    add_wall(&mut prj, level, [4000.0, 0.0], [4000.0, 3000.0], t).unwrap();
    add_wall(&mut prj, level, [4000.0, 3000.0], [0.0, 3000.0], t).unwrap();
    let left = add_window_front(&mut prj, level, [0.0, 3000.0], [0.0, 0.0], t).unwrap();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let ends = glass_ends(lv);
    assert_eq!(ends.len(), 2, "{ends:?}");
    for id in [front, left] {
        let &(_, a, b) = ends.iter().find(|e| e.0 == id).unwrap();
        let w = lv.walls.iter().find(|w| w.id == id).unwrap();
        let g = window_front(w).unwrap();
        // From its end at the corner to its glass.
        assert!(a.abs() < 0.5 || (b - w.length()).abs() < 0.5, "{a} {b}");
        assert!((a - (g.at + g.width)).abs() < 0.5 || (b - g.at).abs() < 0.5, "{a} {b} {g:?}");
    }
}

#[test]
fn a_stretch_of_a_wall_split_at_the_walls_across_moves_with_the_wall_in_line() {
    // R17.4 (video of 10.12.): the stretch with the door dragged, the stretch in line with it
    // stayed behind: a step at the T-joint. Now the whole straight wall goes; alone only
    // with move_stretch.
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let o = OUTER_WALL;
    for (a, z, t) in [([-o, -o / 2.0], [10000.0 + o, -o / 2.0], o), ([-o / 2.0, -o], [-o / 2.0, 9000.0 + o], o), ([10000.0 + o / 2.0, -o], [10000.0 + o / 2.0, 9000.0 + o], o), ([-o, 9000.0 + o / 2.0], [10000.0 + o, 9000.0 + o / 2.0], o), ([0.0, 5120.0], [10000.0, 5120.0], 240.0), ([3620.0, 5240.0], [3620.0, 9000.0], 240.0), ([5660.0, 5240.0], [5660.0, 9000.0], 240.0)] {
        add_wall(&mut prj, level, a, z, t).unwrap();
    }
    for (n, q) in [("+WZ", [2000.0, 2000.0]), ("+DI", [1000.0, 7000.0]), ("+WC", [4500.0, 7000.0]), ("+HWR", [8000.0, 7000.0])] {
        add_space(&mut prj, level, n, Some(q), None, false).unwrap();
    }
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let id = lv.walls.iter().find(|w| w.a[1] == 5120.0 && w.thickness == 240.0).unwrap().id;
    let parts = split_wall(&mut prj, level, id).unwrap();
    assert_eq!(parts.len(), 3);
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let mid = *parts.iter().find(|&&p| lv.walls.iter().any(|w| w.id == p && (w.a[0] - 3620.0).abs() < 1.0)).unwrap();
    let mut p = prj.clone();
    let done = move_wall(&mut p, level, mid, -500.0).unwrap();
    assert!((done + 500.0).abs() < 0.5, "{done}");
    let lv = crate::panel::buildings::level_by_id(&p.layout, level).unwrap();
    let zs: Vec<f32> = lv.walls.iter().filter(|w| w.thickness == 240.0 && (w.a[1] - w.b[1]).abs() < 0.5).map(|w| w.a[1]).collect();
    assert_eq!(zs.len(), 3, "still three stretches: {:?}", lv.walls);
    assert!(zs.iter().all(|z| (z - zs[0]).abs() < 0.5 && ((z - 5120.0).abs() - 500.0).abs() < 0.5), "in line: {zs:?}");
    assert_eq!(lv.spaces.len(), 4);
    // Alone: the others stay.
    let mut p = prj.clone();
    move_stretch(&mut p, level, mid, -500.0).unwrap();
    let lv = crate::panel::buildings::level_by_id(&p.layout, level).unwrap();
    let zs: Vec<f32> = lv.walls.iter().filter(|w| w.thickness == 240.0 && (w.a[1] - w.b[1]).abs() < 0.5).map(|w| w.a[1]).collect();
    assert!(zs.iter().any(|z| (z - 5120.0).abs() < 0.5) && zs.iter().any(|z| ((z - 5120.0).abs() - 500.0).abs() < 0.5), "{zs:?}");
}

#[test]
fn only_the_stretch_between_the_walls_across_it_is_chosen_and_moved() {
    // R18.3: a click on a long wall chooses the piece between the walls across it under the
    // pointer; moving it moves that piece only, the rest of the wall stays.
    let (mut prj, level) = split_plan();
    let all = rooms(&prj, level);
    let h = wall_by(&prj, level, |w| (w.a[1] - 5000.0).abs() < 1.0 && (w.b[1] - 5000.0).abs() < 1.0);
    let lv = level_of(&prj, level).unwrap();
    let (u0, u1) = stretch_at(&lv.walls, h.id, [4500.0, 5000.0]).unwrap();
    assert!(u1 - u0 < h.length() - 1.0, "a part, not the whole wall: {u0}..{u1} of {}", h.length());
    let p0 = h.at(u0, 0.0)[0].min(h.at(u1, 0.0)[0]);
    let p1 = h.at(u0, 0.0)[0].max(h.at(u1, 0.0)[0]);
    assert!(p0 <= 4500.0 && p1 >= 4500.0, "{p0}..{p1} holds the point");
    let parts = split_wall(&mut prj, level, h.id).unwrap();
    let lv = level_of(&prj, level).unwrap();
    let piece = lv.walls.iter().filter(|w| parts.contains(&w.id)).min_by(|a, b| mid_dist([4500.0, 5000.0], a).total_cmp(&mid_dist([4500.0, 5000.0], b))).unwrap().clone();
    let others: Vec<_> = lv.walls.iter().filter(|w| parts.contains(&w.id) && w.id != piece.id).map(|w| (w.a, w.b)).collect();
    move_wall(&mut prj, level, piece.id, 300.0).unwrap();
    let lv = level_of(&prj, level).unwrap();
    for (a, b) in others {
        assert!(lv.walls.iter().any(|w| (w.a[1] - a[1]).abs() < 1.0 && (w.b[1] - b[1]).abs() < 1.0 && (w.a[1] - 5000.0).abs() < 1.0), "the other pieces stay at y 5000");
    }
    assert_eq!(rooms(&prj, level), all);
}

#[test]
fn a_stretch_between_walls_ending_on_it_from_one_side_moves_and_its_neighbours_stay() {
    // R19.11 (video 2): the walls across it end on it from below (a T-joint each), a third
    // from above beside them; the piece between the two below moves up or down, the pieces
    // beside it stay straight where they are and the walls across it close the step.
    for by in [-400.0, 400.0] {
        let mut prj = Project::default();
        let b = add_building(&mut prj, "+H1").unwrap();
        let level = prj.layout.buildings[b].levels[0].id;
        for (a, c, t) in [
            ([0.0, 0.0], [10000.0, 0.0], 365.0),
            ([10000.0, 0.0], [10000.0, 9000.0], 365.0),
            ([10000.0, 9000.0], [0.0, 9000.0], 365.0),
            ([0.0, 9000.0], [0.0, 0.0], 365.0),
            ([0.0, 5000.0], [10000.0, 5000.0], 240.0),
            ([6120.0, 0.0], [6120.0, 5000.0], 240.0),
            ([3620.0, 5000.0], [3620.0, 9000.0], 240.0),
            ([5660.0, 5000.0], [5660.0, 9000.0], 240.0),
        ] {
            add_wall(&mut prj, level, a, c, t).unwrap();
        }
        for (name, q) in [("+WZ", [2000.0, 2500.0]), ("+KU", [8000.0, 2500.0]), ("+DI", [1500.0, 7000.0]), ("+WC", [4600.0, 7000.0]), ("+HWR", [8000.0, 7000.0])] {
            add_space(&mut prj, level, name, Some(q), None, false).unwrap();
        }
        let all = rooms(&prj, level);
        let h = wall_by(&prj, level, |w| (w.a[1] - 5000.0).abs() < 1.0 && (w.b[1] - 5000.0).abs() < 1.0);
        let parts = split_wall(&mut prj, level, h.id).unwrap();
        let lv = level_of(&prj, level).unwrap();
        let piece = lv.walls.iter().filter(|w| parts.contains(&w.id)).min_by(|a, b| mid_dist([4600.0, 5000.0], a).total_cmp(&mid_dist([4600.0, 5000.0], b))).unwrap().clone();
        let moved = move_stretch(&mut prj, level, piece.id, by).unwrap();
        assert!((moved.abs() - 400.0).abs() < 1.0, "moved {moved} for {by}");
        let lv = level_of(&prj, level).unwrap();
        for w in &lv.walls {
            let d = w.dir();
            assert!(d[0].abs() > 0.999 || d[1].abs() > 0.999, "no wall slanted ({by}): {:?} {:?}", w.a, w.b);
        }
        let z = 5000.0 + piece.left()[1] * moved;
        let at = |x: f32, z: f32| lv.walls.iter().any(|w| (w.a[1] - z).abs() < 1.0 && (w.b[1] - z).abs() < 1.0 && w.a[0].min(w.b[0]) <= x && w.a[0].max(w.b[0]) >= x);
        assert!(at(4600.0, z), "the piece at z {z} ({by}): {:?}", lv.walls.iter().map(|w| (w.a, w.b)).collect::<Vec<_>>());
        assert!(at(2000.0, 5000.0) && at(5900.0, 5000.0) && at(8000.0, 5000.0), "the pieces beside it stay at z 5000 ({by})");
        assert!(!at(4600.0, 5000.0), "nothing left where the piece was ({by})");
        assert_eq!(rooms(&prj, level), all);
    }
}

#[test]
fn a_stretch_whose_walls_across_end_on_its_faces_moves_as_far_as_asked() {
    // R19.11 (GUI, 11.12.): in the house of the test project the walls across end on the
    // faces of the wall (not its axis); the piece over the WC stopped after 171 mm upwards.
    for by in [-300.0, 400.0, 1000.0] {
        let mut prj = Project::default();
        let b = add_building(&mut prj, "+H1").unwrap();
        let level = prj.layout.buildings[b].levels[0].id;
        for (a, c, t) in [
            ([0.0, 0.0], [10000.0, 0.0], 365.0),
            ([10000.0, 0.0], [10000.0, 9000.0], 365.0),
            ([10000.0, 9000.0], [0.0, 9000.0], 365.0),
            ([0.0, 9000.0], [0.0, 0.0], 365.0),
            ([0.0, 5120.0], [10000.0, 5120.0], 240.0),
            ([6120.0, 0.0], [6120.0, 5240.0], 240.0),
            ([3620.0, 5000.0], [3620.0, 9000.0], 240.0),
            ([5660.0, 5000.0], [5660.0, 9000.0], 240.0),
        ] {
            add_wall(&mut prj, level, a, c, t).unwrap();
        }
        for (name, q) in [("+WZ", [2000.0, 2500.0]), ("+KU", [8000.0, 2500.0]), ("+DI", [1500.0, 7000.0]), ("+WC", [4600.0, 7000.0]), ("+HWR", [8000.0, 7000.0])] {
            add_space(&mut prj, level, name, Some(q), None, false).unwrap();
        }
        let h = wall_by(&prj, level, |w| (w.a[1] - 5120.0).abs() < 1.0 && (w.b[1] - 5120.0).abs() < 1.0);
        let parts = split_wall(&mut prj, level, h.id).unwrap();
        let lv = level_of(&prj, level).unwrap();
        let piece = lv.walls.iter().filter(|w| parts.contains(&w.id)).min_by(|a, b| mid_dist([4600.0, 5120.0], a).total_cmp(&mid_dist([4600.0, 5120.0], b))).unwrap().clone();
        let all = rooms(&prj, level);
        let moved = move_stretch(&mut prj, level, piece.id, by * piece.left()[1]).unwrap();
        assert!((moved.abs() - by.abs()).abs() < 1.0, "moved {moved} for {by}");
        let lv = level_of(&prj, level).unwrap();
        for w in &lv.walls {
            let d = w.dir();
            assert!(d[0].abs() > 0.999 || d[1].abs() > 0.999, "no wall slanted ({by}): {:?} {:?}", w.a, w.b);
        }
        // The walls across reach the piece where it is now.
        let z = 5120.0 + piece.left()[1] * moved;
        for x in [3620.0, 5660.0] {
            assert!(lv.walls.iter().any(|w| (w.a[0] - x).abs() < 1.0 && (w.b[0] - x).abs() < 1.0 && w.a[1].min(w.b[1]) <= z + 1.0), "the wall at x {x} reaches z {z} ({by})");
        }
        assert_eq!(rooms(&prj, level), all);
    }
}

#[test]
fn a_stretch_moved_out_comes_back_in_without_stubs() {
    // R20.7/R20.8 (video 2): the piece over the WC moved out into the living room and then
    // back in past its old line: it comes the whole way, no short pieces of it stay where
    // its ends reached into the walls across, and nothing of it stands out beyond them.
    for back in [1000.0, 1400.0] {
        let mut prj = Project::default();
        let b = add_building(&mut prj, "+H1").unwrap();
        let level = prj.layout.buildings[b].levels[0].id;
        for (a, c, t) in [
            ([0.0, 0.0], [10000.0, 0.0], 365.0),
            ([10000.0, 0.0], [10000.0, 9000.0], 365.0),
            ([10000.0, 9000.0], [0.0, 9000.0], 365.0),
            ([0.0, 9000.0], [0.0, 0.0], 365.0),
            ([0.0, 5120.0], [10000.0, 5120.0], 240.0),
            ([6120.0, 0.0], [6120.0, 5240.0], 240.0),
            ([3620.0, 5000.0], [3620.0, 9000.0], 240.0),
            ([5660.0, 5000.0], [5660.0, 9000.0], 240.0),
        ] {
            add_wall(&mut prj, level, a, c, t).unwrap();
        }
        for (name, q) in [("+WZ", [2000.0, 2500.0]), ("+KU", [8000.0, 2500.0]), ("+DI", [1500.0, 7000.0]), ("+WC", [4600.0, 7000.0]), ("+HWR", [8000.0, 7000.0])] {
            add_space(&mut prj, level, name, Some(q), None, false).unwrap();
        }
        let all = rooms(&prj, level);
        // As the editor does it: split at the walls across, move the piece under the pointer.
        let piece_at = |prj: &mut Project, q: [f32; 2]| {
            let lv = level_of(prj, level).unwrap();
            let id = lv.walls.iter().min_by(|a, b| mid_dist(q, a).total_cmp(&mid_dist(q, b))).unwrap().id;
            let parts = split_wall(prj, level, id).unwrap_or_default();
            let lv = level_of(prj, level).unwrap();
            lv.walls.iter().filter(|w| parts.contains(&w.id) || w.id == id).min_by(|a, b| mid_dist(q, a).total_cmp(&mid_dist(q, b))).unwrap().clone()
        };
        let piece = piece_at(&mut prj, [4600.0, 5120.0]);
        assert!((move_stretch(&mut prj, level, piece.id, -1000.0 * piece.left()[1]).unwrap().abs() - 1000.0).abs() < 1.0);
        let piece = piece_at(&mut prj, [4600.0, 4120.0]);
        let moved = move_stretch(&mut prj, level, piece.id, back * piece.left()[1]).unwrap();
        assert!((moved.abs() - back).abs() < 1.0, "back {moved} of {back}");
        let lv = level_of(&prj, level).unwrap();
        for w in &lv.walls {
            assert!(w.length() > 300.0, "no stub ({back}): {:?} {:?}", w.a, w.b);
        }
        let z = 4120.0 + back;
        let at = lv.walls.iter().find(|w| (w.a[1] - z).abs() < 1.0 && (w.b[1] - z).abs() < 1.0 && w.a[0].min(w.b[0]) <= 4600.0 && w.a[0].max(w.b[0]) >= 4600.0);
        let at = at.unwrap_or_else(|| panic!("the piece at z {z}: {:?}", lv.walls.iter().map(|w| (w.a, w.b)).collect::<Vec<_>>()));
        if back > 1000.0 {
            assert!(at.a[0].min(at.b[0]) >= 3619.0 && at.a[0].max(at.b[0]) <= 5661.0, "not beyond the walls across: {:?} {:?}", at.a, at.b);
        }
        assert_eq!(super::nodes::loose_ends(&lv.walls, None), 0);
        assert_eq!(rooms(&prj, level), all);
    }
}

fn mid_dist(q: [f32; 2], w: &BuildingWall) -> f32 {
    let m = [(w.a[0] + w.b[0]) / 2.0, (w.a[1] + w.b[1]) / 2.0];
    (q[0] - m[0]).hypot(q[1] - m[1])
}

#[test]
fn two_window_fronts_at_a_corner_move_and_stay_where_they_were_put() {
    // R18.5: a wall made a window front moves as a wall does, also at a corner of glass.
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    set_wall_kind(&mut prj, level, w[2], WallKind::WindowFront, None).unwrap();
    set_wall_kind(&mut prj, level, w[0], WallKind::WindowFront, None).unwrap();
    let x_of = |prj: &Project| {
        let lv = level_of(prj, level).unwrap();
        let v: Vec<_> = lv.walls.iter().filter(|x| x.glass && x.dir()[1].abs() > 0.99).map(|x| (x.id, x.a, x.b)).collect();
        v
    };
    let y_of = |prj: &Project| {
        let lv = level_of(prj, level).unwrap();
        let v: Vec<_> = lv.walls.iter().filter(|x| x.glass && x.dir()[0].abs() > 0.99).map(|x| (x.id, x.a, x.b)).collect();
        v
    };

    let left = x_of(&prj)[0];
    let lw = level_of(&prj, level).unwrap().walls.iter().find(|x| x.id == left.0).unwrap().clone();
    let out = if lw.left()[0] < 0.0 { 600.0 } else { -600.0 };
    move_wall(&mut prj, level, left.0, out).unwrap();

    let v = x_of(&prj);
    assert_eq!(v.len(), 1, "{v:?}");
    assert!((v[0].1[0] - (left.1[0] - 600.0)).abs() < 1.0, "{v:?}");
    let bottom = y_of(&prj)[0];
    let bw = level_of(&prj, level).unwrap().walls.iter().find(|x| x.id == bottom.0).unwrap().clone();
    let down = if bw.left()[1] < 0.0 { 400.0 } else { -400.0 };
    move_wall(&mut prj, level, bottom.0, down).unwrap();

    let v = y_of(&prj);
    assert!((v[0].1[1] - (bottom.1[1] - 400.0)).abs() < 1.0, "{v:?}");
    let v = x_of(&prj);
    assert!((v[0].1[0] - (left.1[0] - 600.0)).abs() < 1.0, "the other stays: {v:?}");
    // Inwards: the window front at its end gets shorter, its glass with it.
    move_wall(&mut prj, level, left.0, -out * 2.0).unwrap();
    let v = x_of(&prj);
    assert!((v[0].1[0] - (left.1[0] + 600.0)).abs() < 1.0, "inwards: {v:?}");
    move_wall(&mut prj, level, bottom.0, -down * 2.0).unwrap();
    let v = y_of(&prj);
    assert!((v[0].1[1] - (bottom.1[1] + 400.0)).abs() < 1.0, "inwards: {v:?}");
}

#[test]
fn a_cabinet_on_an_outer_wall_goes_along_with_it_and_out_of_its_doors() {
    // R18.6: a distribution board on a wall moves with the wall like the devices on it,
    // and keeps out of a door or window of it.
    let (mut prj, level, w) = house();
    let wz = add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let cab = Enclosure { id: prj.new_id(), name: "+UV1".into(), width: 550.0, height: 1100.0, depth: 140.0, ..Default::default() };
    prj.layout.enclosures.push(cab);
    let ci = prj.layout.enclosures.len() - 1;
    let on_wall = crate::panel::against_wall(&prj, wz, ci, SitePlace { x: 1500.0, z: 3000.0, angle: 180.0 });
    crate::panel::set_room(&mut prj, ci, Some(wz), Some(on_wall)).unwrap();
    let at = |prj: &Project| { let ri = crate::panel::room_of(&prj.layout, ci).unwrap(); let p = crate::panel::room_place(prj, ci).unwrap(); let s = prj.layout.enclosures[ri].site.unwrap(); (p.x + s.x, p.z + s.z) };
    let before = at(&prj);
    let top = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|x| x.id == w[1]).unwrap().clone();
    let out = if top.left()[1] > 0.0 { 400.0 } else { -400.0 };
    move_wall(&mut prj, level, w[1], out).unwrap();
    let after = at(&prj);
    assert!((after.1 - before.1 - 400.0).abs() < 1.0 && (after.0 - before.0).abs() < 1.0, "out with the wall: {before:?} → {after:?}");
    move_wall(&mut prj, level, w[1], -out * 2.0).unwrap();
    let back = at(&prj);
    assert!((back.1 - before.1 + 400.0).abs() < 1.0, "in with the wall: {before:?} → {back:?}");
    // A door put where it hangs: it goes beside it.
    add_opening(&mut prj, level, w[1], Opening::Door, Some(before.0 + OUTER_WALL - 500.0), Some((1000.0, 2010.0)), None, Swing::LeftIn, true).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let wall = lv.walls.iter().find(|x| x.id == w[1]).unwrap();
    let ri = crate::panel::room_of(&prj.layout, ci).unwrap();
    let site = prj.layout.enclosures[ri].site.unwrap();
    let f = crate::panel::footprint(&prj, ri, ci).map(|q| [q[0] + site.x, q[1] + site.z]);
    let along = |q: [f32; 2]| (q[0] - wall.a[0]) * wall.dir()[0] + (q[1] - wall.a[1]) * wall.dir()[1];
    let (lo, hi) = f.iter().map(|&q| along(q)).fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
    for o in &wall.openings {
        assert!(hi <= o.at + 1.0 || lo >= o.at + o.width - 1.0, "beside the door {}..{}: {lo}..{hi}", o.at, o.at + o.width);
    }
}

#[test]
fn a_garden_fence_takes_gates_and_no_windows() {
    // R18.11: the gate is to a fence what the door is to a wall.
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let fence = add_fence_path(&mut prj, level, [0.0, 0.0], [6000.0, 0.0]).unwrap();
    let gate = add_opening(&mut prj, level, fence, Opening::Door, None, None, None, Swing::default(), true).unwrap();
    let lv = level_of(&prj, level).unwrap();
    let o = lv.walls.iter().find(|w| w.id == fence).unwrap().openings.iter().find(|o| o.id == gate).unwrap().clone();
    assert_eq!((o.width, o.height), GATE_SIZE);
    assert!((o.at - 2500.0).abs() < 0.5, "in the middle: {}", o.at);
    assert!(add_opening(&mut prj, level, fence, Opening::Window, None, None, None, Swing::default(), true).is_err());
    move_opening(&mut prj, level, gate, 4000.0).unwrap();
    assert!((wall_opening(&prj, level, gate).unwrap().1.at - 4000.0).abs() < 0.5);
    remove_opening(&mut prj, level, gate).unwrap();
    // A room boundary still takes none.
    let bound = add_bound(&mut prj, level, [0.0, 3000.0], [6000.0, 3000.0]).unwrap();
    assert!(add_opening(&mut prj, level, bound, Opening::Door, None, None, None, Swing::default(), true).is_err());
}

#[test]
fn a_window_front_moves_far_into_the_room_beside_another_one() {
    // R19.12: the glass of the window front at its corner (as long as that one was) held it
    // back after 403 mm; it is fitted to the shorter front instead.
    let mut prj = Project::default();
    let b = add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    add_wall(&mut prj, level, [0.0, 0.0], [8000.0, 0.0], 365.0).unwrap();
    add_wall(&mut prj, level, [8000.0, 0.0], [8000.0, 7000.0], 365.0).unwrap();
    let back = add_wall(&mut prj, level, [8000.0, 7000.0], [0.0, 7000.0], 365.0).unwrap();
    let left = add_wall(&mut prj, level, [0.0, 7000.0], [0.0, 0.0], 365.0).unwrap();
    set_wall_kind(&mut prj, level, left, WallKind::WindowFront, None).unwrap();
    set_wall_kind(&mut prj, level, back, WallKind::WindowFront, None).unwrap();
    add_space(&mut prj, level, "+WZ", Some([4000.0, 3500.0]), None, false).unwrap();
    let wall = level_of(&prj, level).unwrap().walls.iter().find(|x| x.id == left).unwrap().clone();
    let inward = if wall.left()[0] > 0.0 { 2000.0 } else { -2000.0 };
    assert!((move_wall(&mut prj, level, left, inward).unwrap() - inward).abs() < 1.0, "the whole way");
    let lv = level_of(&prj, level).unwrap();
    for w in lv.walls.iter().filter(|w| w.glass) {
        assert!(w.openings.iter().all(|o| o.at >= 0.0 && o.at + o.width <= w.length() + 0.5), "glass fitted: {:?}", w);
    }
    assert!(lv.walls.iter().any(|w| w.id == left && (w.a[0] - 2000.0).abs() < 1.0), "at x 2000");
}

#[test]
fn a_window_front_has_no_facade() {
    // R20.4: glass gets no facade; a wall made a window front loses its own.
    let (mut prj, level, w) = house();
    add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    set_facade(&mut prj, level, w[2], FACADE).unwrap();
    set_wall_kind(&mut prj, level, w[2], WallKind::WindowFront, None).unwrap();
    let lv = level_of(&prj, level).unwrap();
    let front = lv.walls.iter().find(|x| x.glass).unwrap().clone();
    assert!(front.facade <= 0.0);
    assert!(facade_side(lv, &front).is_none());
    assert!(set_facade(&mut prj, level, front.id, FACADE).is_err());
}

/// What is wrong with the walls of a level after a drag (R20.8): a stub, an end joined to
/// nothing, two walls on each other, a step between two walls in line, a room lost.
fn artefacts(prj: &Project, level: u64, rooms: usize) -> Vec<String> {
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    let walls: Vec<&BuildingWall> = lv.walls.iter().filter(|w| !w.bound && !w.fence).collect();
    let mut out = Vec::new();
    let seg = |q: [f32; 2], w: &BuildingWall| {
        let (d, l) = (w.dir(), w.length());
        let t = ((q[0] - w.a[0]) * d[0] + (q[1] - w.a[1]) * d[1]).clamp(0.0, l);
        (q[0] - w.a[0] - d[0] * t).hypot(q[1] - w.a[1] - d[1] * t)
    };
    for w in &walls {
        if w.length() < 20.0 {
            out.push(format!("stub {} {:?}-{:?}", w.id, w.a, w.b));
        }
        for e in [w.a, w.b] {
            if !walls.iter().any(|x| x.id != w.id && seg(e, x) <= (x.thickness + w.thickness) / 2.0 + 1.0) {
                out.push(format!("loose end of {} at {e:?}", w.id));
            }
        }
        for x in walls.iter().filter(|x| x.id > w.id) {
            let (d, n) = (w.dir(), w.left());
            if (x.dir()[0] * d[0] + x.dir()[1] * d[1]).abs() < 0.999 {
                continue;
            }
            let across = (x.a[0] - w.a[0]) * n[0] + (x.a[1] - w.a[1]) * n[1];
            let u = |q: [f32; 2]| (q[0] - w.a[0]) * d[0] + (q[1] - w.a[1]) * d[1];
            let (lo, hi) = (u(x.a).min(u(x.b)), u(x.a).max(u(x.b)));
            let overlap = hi.min(w.length()) - lo.max(0.0);
            if across.abs() < (w.thickness + x.thickness) / 2.0 - 1.0 && overlap > 1.0 {
                out.push(format!("walls {} and {} on each other", w.id, x.id));
            }
            let touch = [w.a, w.b].iter().any(|&p| [x.a, x.b].iter().any(|&q| (p[0] - q[0]).hypot(p[1] - q[1]) < w.thickness.max(x.thickness)));
            if touch && across.abs() > 1.0 && across.abs() < w.thickness.max(x.thickness) && (w.thickness - x.thickness).abs() < 0.5 && overlap <= 1.0 {
                out.push(format!("step between {} and {} ({across:.0} mm)", w.id, x.id));
            }
        }
    }
    let now = prj.layout.enclosures.iter().filter(|e| e.level == level && e.space != 0).count();
    if now != rooms {
        out.push(format!("{now} rooms instead of {rooms}"));
    }
    out
}

#[test]
fn walls_dragged_at_random_leave_no_artefacts() {
    // R20.8 and the drags before it (R12.7, R15.1, R16.15–R16.19): walls, stretches and
    // anchor points of a house of four rooms dragged at random, each drag checked.
    let mut seen = Vec::new();
    for seed in 0..40u64 {
        let (mut prj, level, w) = house();
        add_wall(&mut prj, level, [0.0, 1500.0], [4000.0, 1500.0], INNER_WALL).unwrap();
        for (n, at) in [("+WZ", [2000.0, 700.0]), ("+KU", [5500.0, 1500.0]), ("+BA", [2000.0, 2300.0])] {
            add_space(&mut prj, level, n, Some(at), None, false).unwrap();
        }
        let _ = add_opening(&mut prj, level, w[4], Opening::Door, Some(500.0), None, None, Swing::LeftIn, false);
        let rooms = prj.layout.enclosures.iter().filter(|e| e.level == level && e.space != 0).count();
        assert!(artefacts(&prj, level, rooms).is_empty(), "{:?}", artefacts(&prj, level, rooms));
        let mut r = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut next = |n: u64| {
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (r >> 33) % n
        };
        for step in 0..25 {
            let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
            let ids: Vec<u64> = lv.walls.iter().filter(|w| !w.bound).map(|w| w.id).collect();
            let anchors = anchors(&lv.walls);
            let prev: Vec<String> = lv.walls.iter().map(|w| format!("{} {:?}-{:?}", w.id, w.a, w.b)).collect();
            let off = next(1601) as f32 - 800.0;
            let what = match next(3) {
                0 => {
                    let id = ids[next(ids.len() as u64) as usize];
                    let _ = move_wall(&mut prj, level, id, off);
                    format!("move_wall {id} {off}")
                }
                1 => {
                    let id = ids[next(ids.len() as u64) as usize];
                    let _ = move_stretch(&mut prj, level, id, off);
                    format!("move_stretch {id} {off}")
                }
                _ => {
                    let at = anchors[next(anchors.len() as u64) as usize];
                    let to = [at[0] + off, at[1] + next(1201) as f32 - 600.0];
                    let _ = move_anchor(&mut prj, level, at, to);
                    format!("move_anchor {at:?} {to:?}")
                }
            };
            let found = artefacts(&prj, level, rooms);
            if !found.is_empty() {
                let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
                let dump: Vec<String> = lv.walls.iter().map(|w| format!("{} {:?}-{:?} t{}", w.id, w.a, w.b, w.thickness)).collect();
                seen.push(format!("seed {seed} step {step} {what}: {found:?}\n  {}\n before:\n  {}", dump.join("\n  "), prev.join("\n  ")));
                break;
            }
        }
    }
    assert!(seen.is_empty(), "{} of 40:\n{}", seen.len(), seen.join("\n"));
}
