use super::*;
use crate::builtin::testing::*;

#[test]
fn a_house_is_drawn_from_walls_with_one_door_between_its_rooms() {
    let mut s = with_project(Project::default());
    run(&mut s, "add_building", json!({ "name": "+H1" })).unwrap();
    let wall = |s: &mut crate::builtin::testing::Session, x1: f32, z1: f32, x2: f32, z2: f32, t: f32| run(s, "add_wall", json!({ "building": "+H1", "level": "1", "x1": x1, "z1": z1, "x2": x2, "z2": z2, "thickness": t })).unwrap()["id"].as_u64().unwrap();
    let o = 365.0;
    wall(&mut s, -o, -o / 2.0, 7115.0 + o, -o / 2.0, o);
    wall(&mut s, -o, 3000.0 + o / 2.0, 7115.0 + o, 3000.0 + o / 2.0, o);
    wall(&mut s, -o / 2.0, -o, -o / 2.0, 3000.0 + o, o);
    wall(&mut s, 7115.0 + o / 2.0, -o, 7115.0 + o / 2.0, 3000.0 + o, o);
    let inner = wall(&mut s, 4057.5, 0.0, 4057.5, 3000.0, 115.0);
    let wz = run(&mut s, "add_space", json!({ "building": "+H1", "level": "1", "name": "+WZ", "x": 2000, "z": 1500 })).unwrap();
    assert_eq!((wz["width"].as_f64(), wz["depth"].as_f64()), (Some(4000.0), Some(3000.0)));
    run(&mut s, "add_space", json!({ "building": "+H1", "level": "1", "name": "+KU", "x": 5000, "z": 1500 })).unwrap();
    let door = run(&mut s, "add_wall_door", json!({ "building": "+H1", "level": "1", "wall": inner, "kind": "door", "at": 1000, "opens": "right_in" })).unwrap();
    assert!(door["id"].as_u64().is_some());
    // Both rooms have it, and list_rooms shows it in each.
    for room in ["+WZ", "+KU"] {
        let r = run(&mut s, "list_rooms", json!({ "room": room })).unwrap();
        let doors: usize = r[0]["faces"].as_array().unwrap().iter().flat_map(|f| f["items"].as_array().unwrap().iter()).filter(|i| i["kind"] == "door").count();
        assert_eq!(doors, 1, "{room}: {r}");
    }
    let l = run(&mut s, "list_walls", json!({ "building": "+H1", "level": "1" })).unwrap();
    assert_eq!(l["walls"].as_array().unwrap().len(), 5);
    assert_eq!(l["spaces"].as_array().unwrap().len(), 2);
    // The wall between moves: the living room grows.
    run(&mut s, "set_wall", json!({ "building": "+H1", "level": "1", "wall": inner, "x1": 4557.5, "x2": 4557.5 })).unwrap();
    let r = run(&mut s, "list_rooms", json!({ "room": "+WZ" })).unwrap();
    assert_eq!(r[0]["size"]["width"].as_f64(), Some(4500.0));
    // Wrong input is refused.
    assert!(run(&mut s, "add_wall_door", json!({ "building": "+H1", "level": "1", "wall": inner, "kind": "hatch" })).is_err());
    assert!(run(&mut s, "add_wall_door", json!({ "building": "+H1", "level": "1", "wall": inner, "kind": "door", "side": "up" })).is_err());
    assert!(run(&mut s, "add_space", json!({ "building": "+H1", "level": "1", "name": "+OUT", "x": 50000, "z": 0 })).is_err(), "not closed in");
    run(&mut s, "remove_wall_door", json!({ "building": "+H1", "level": "1", "id": door["id"] })).unwrap();
    run(&mut s, "remove_space", json!({ "building": "+H1", "level": "1", "name": "+KU" })).unwrap();
    assert!(run(&mut s, "list_rooms", json!({ "room": "+KU" })).is_err());
}

#[test]
fn rooms_of_a_level_become_walls() {
    let mut s = with_project(Project::default());
    run(&mut s, "add_building", json!({ "name": "+H1" })).unwrap();
    run(&mut s, "add_room", json!({ "name": "+R1", "building": "+H1", "level": "1", "x": 0, "z": 0 })).unwrap();
    run(&mut s, "add_room", json!({ "name": "+R2", "building": "+H1", "level": "1", "x": 4240, "z": 0 })).unwrap();
    let v = run(&mut s, "walls_from_rooms", json!({ "building": "+H1", "level": "1" })).unwrap();
    assert!(v["made"].as_u64().unwrap() >= 5, "{v}");
    assert_eq!(v["spaces"].as_array().unwrap().len(), 2);
    assert!(v["walls"].as_array().unwrap().iter().any(|w| (w["thickness"].as_f64().unwrap() - 240.0).abs() < 0.5), "one wall between them: {v}");
}

#[test]
fn areas_closed_by_walls_become_rooms_on_request() {
    let mut s = with_project(Project::default());
    run(&mut s, "add_building", json!({ "name": "+H1" })).unwrap();
    for (x1, z1, x2, z2) in [(0, 0, 4000, 0), (4000, 0, 4000, 3000), (4000, 3000, 0, 3000), (0, 3000, 0, 0)] {
        run(&mut s, "add_wall", json!({ "building": "+H1", "level": "1", "x1": x1, "z1": z1, "x2": x2, "z2": z2, "thickness": 240 })).unwrap();
    }
    let v = run(&mut s, "close_areas", json!({ "building": "+H1", "level": "1" })).unwrap();
    assert_eq!(v["made"].as_array().unwrap().len(), 1, "{v}");
    assert_eq!(v["spaces"].as_array().unwrap().len(), 1);
}

#[test]
fn a_door_moves_and_a_wall_removed_joins_the_rooms() {
    let mut s = with_project(Project::default());
    run(&mut s, "add_building", json!({ "name": "+H1" })).unwrap();
    for (x1, z1, x2, z2) in [(0, 0, 8000, 0), (8000, 0, 8000, 3000), (8000, 3000, 0, 3000), (0, 3000, 0, 0)] {
        run(&mut s, "add_wall", json!({ "building": "+H1", "level": "1", "x1": x1, "z1": z1, "x2": x2, "z2": z2, "thickness": 240 })).unwrap();
    }
    let inner = run(&mut s, "add_wall", json!({ "building": "+H1", "level": "1", "x1": 4000, "z1": 0, "x2": 4000, "z2": 3000, "thickness": 115 })).unwrap()["id"].as_u64().unwrap();
    run(&mut s, "add_space", json!({ "building": "+H1", "level": "1", "name": "+A", "x": 2000, "z": 1500 })).unwrap();
    run(&mut s, "add_space", json!({ "building": "+H1", "level": "1", "name": "+B", "x": 6000, "z": 1500 })).unwrap();
    let door = run(&mut s, "add_wall_door", json!({ "building": "+H1", "level": "1", "wall": inner, "kind": "door", "at": 300 })).unwrap()["id"].as_u64().unwrap();
    let v = run(&mut s, "move_wall_door", json!({ "building": "+H1", "level": "1", "id": door, "at": 1200 })).unwrap();
    assert!(v.to_string().contains("1200"), "{v}");
    // Its size and way of opening (double-leaf, outwards, seen from the other side).
    run(&mut s, "set_wall_door", json!({ "building": "+H1", "level": "1", "id": door, "width": 1260, "height": 2100, "opens": "double_out", "side": "right" })).unwrap();
    let prj = s.project().unwrap();
    let lv = bld::level_by_id(&prj.layout, prj.layout.buildings[0].levels[0].id).unwrap();
    let o = lv.walls.iter().flat_map(|w| &w.openings).find(|o| o.id == door).unwrap();
    assert_eq!((o.width, o.height, o.swing, o.left, o.at), (1260.0, 2100.0, Swing::DoubleOut, false, 1200.0));
    assert!(run(&mut s, "set_wall_door", json!({ "building": "+H1", "level": "1", "id": door, "opens": "sideways" })).is_err());
    let v = run(&mut s, "set_wall", json!({ "building": "+H1", "level": "1", "wall": inner, "remove": true })).unwrap();
    assert_eq!(v["spaces"].as_array().unwrap().len(), 1, "{v}");
    assert!(v["renamed"].as_array().is_some());
}

#[test]
fn corners_are_moved_and_removed_and_fences_drawn() {
    let mut s = with_project(Project::default());
    run(&mut s, "add_building", json!({ "name": "+H1" })).unwrap();
    for (x1, z1, x2, z2) in [(0, 0, 4000, 0), (4000, 0, 4000, 3000), (4000, 3000, 0, 3000), (0, 3000, 0, 0)] {
        run(&mut s, "add_wall", json!({ "building": "+H1", "level": "1", "x1": x1, "z1": z1, "x2": x2, "z2": z2, "thickness": 240 })).unwrap();
    }
    let l = run(&mut s, "move_wall_corner", json!({ "building": "+H1", "level": "1", "x1": 4000, "z1": 3000, "x2": 4500, "z2": 3500 })).unwrap();
    assert!(l["walls"].as_array().unwrap().iter().any(|w| w["to"] == json!([4500.0, 3500.0]) || w["from"] == json!([4500.0, 3500.0])), "{l}");
    let l = run(&mut s, "remove_wall_corner", json!({ "building": "+H1", "level": "1", "x": 4500, "z": 3500 })).unwrap();
    assert_eq!(l["walls"].as_array().unwrap().len(), 3);
    // A fence on a level of a building goes onto the grounds plan (R19.16).
    let l = run(&mut s, "add_fence", json!({ "building": "+H1", "level": "1", "x1": -2000, "z1": -2000, "x2": 6000, "z2": -2000 })).unwrap();
    let f = l["id"].clone();
    assert!(l["walls"].as_array().unwrap().iter().any(|w| w["id"] == f), "{l}");
    let l = run(&mut s, "list_walls", json!({ "building": "+H1", "level": "1" })).unwrap();
    assert!(l["fences"].as_array().is_none_or(|f| f.is_empty()), "{l}");
}

#[test]
fn corners_kinds_facades_and_levels_from_the_command_line() {
    let mut s = with_project(Project::default());
    run(&mut s, "add_building", json!({ "name": "+H1" })).unwrap();
    let mut ids = Vec::new();
    for (x1, z1, x2, z2) in [(0, 0, 4000, 0), (4000, 0, 4000, 3000), (4000, 3000, 0, 3000), (0, 3000, 0, 0)] {
        ids.push(run(&mut s, "add_wall", json!({ "building": "+H1", "level": "1", "x1": x1, "z1": z1, "x2": x2, "z2": z2, "thickness": 240 })).unwrap()["id"].as_u64().unwrap());
    }
    run(&mut s, "close_areas", json!({ "building": "+H1", "level": "1" })).unwrap();
    let l = run(&mut s, "add_wall_corner", json!({ "building": "+H1", "level": "1", "x": 2000, "z": 0 })).unwrap();
    assert_eq!(l["walls"].as_array().unwrap().len(), 5, "{l}");
    run(&mut s, "set_facade", json!({ "building": "+H1", "level": "1", "wall": ids[1], "facade": 120 })).unwrap();
    assert_eq!(s.project().unwrap().layout.buildings[0].levels[0].walls.iter().find(|w| w.id == ids[1]).unwrap().facade, 120.0);
    let l = run(&mut s, "wall_to_fence", json!({ "building": "+H1", "level": "1", "wall": ids[2] })).unwrap();
    let fence = l["fences"][0]["id"].as_u64().unwrap();
    let l = run(&mut s, "fence_to_wall", json!({ "building": "+H1", "level": "1", "fence": fence, "thickness": 240 })).unwrap();
    assert!(l["fences"].as_array().is_none_or(|f| f.is_empty()), "{l}");
    let l = run(&mut s, "add_level_from", json!({ "building": "+H1", "level": "1" })).unwrap();
    assert_eq!(l["walls"].as_array().unwrap().len(), 5, "{l}");
    let b = &s.project().unwrap().layout.buildings[0];
    let (low, high) = (b.levels[0].name.clone(), b.levels[1].name.clone());
    let l = run(&mut s, "order_levels", json!({ "building": "+H1", "levels": format!("{low},{high}"), "above": 1 })).unwrap();
    let lv = l["levels"].as_array().unwrap();
    let elev = |n: &str| lv.iter().find(|x| x["name"] == json!(n)).unwrap()["elevation"].as_f64().unwrap();
    assert!(elev(&low) > elev(&high), "{l}");
}

#[test]
fn walls_are_moved_across_and_fence_ends_dragged() {
    let mut s = with_project(Project::default());
    run(&mut s, "add_building", json!({ "name": "+H1" })).unwrap();
    let mut ids = Vec::new();
    for (x1, z1, x2, z2) in [(0, 0, 4000, 0), (4000, 0, 4000, 3000), (4000, 3000, 0, 3000), (0, 3000, 0, 0)] {
        ids.push(run(&mut s, "add_wall", json!({ "building": "+H1", "level": "1", "x1": x1, "z1": z1, "x2": x2, "z2": z2, "thickness": 240 })).unwrap()["id"].as_u64().unwrap());
    }
    let l = run(&mut s, "move_wall", json!({ "building": "+H1", "level": "1", "wall": ids[1], "offset": -500 })).unwrap();
    assert_eq!(l["moved"].as_f64().unwrap().abs(), 500.0, "{l}");
    let east = l["walls"].as_array().unwrap().iter().find(|w| w["id"] == json!(ids[1])).unwrap().clone();
    assert!((east["from"][0].as_f64().unwrap() - 4000.0).abs() == 500.0, "{east}");
    // (A fence of the level the old way, R15.6.)
    let w = run(&mut s, "add_wall", json!({ "building": "+H1", "level": "1", "x1": -2000, "z1": -2000, "x2": 6000, "z2": -2000, "thickness": 240 })).unwrap()["id"].as_u64().unwrap();
    run(&mut s, "wall_to_fence", json!({ "building": "+H1", "level": "1", "wall": w })).unwrap();
    let l = run(&mut s, "move_fence_point", json!({ "building": "+H1", "level": "1", "x1": 6000, "z1": -2000, "x2": 6000, "z2": -3000 })).unwrap();
    assert_eq!(l["fences"][0]["to"], json!([6000.0, -3000.0]), "{l}");
    assert!(run(&mut s, "move_fence_point", json!({ "building": "+H1", "level": "1", "x1": 100, "z1": 100, "x2": 0, "z2": 0 })).is_err());
}

#[test]
fn room_boundaries_are_added_and_listed() {
    let mut s = with_project(Project::default());
    run(&mut s, "add_building", json!({ "name": "+H1" })).unwrap();
    run(&mut s, "add_wall", json!({ "building": "+H1", "level": "1", "x1": 0, "z1": 0, "x2": 5000, "z2": 0, "thickness": 240 })).unwrap();
    let l = run(&mut s, "add_room_boundary", json!({ "building": "+H1", "level": "1", "x1": 0, "z1": 3000, "x2": 5000, "z2": 3000 })).unwrap();
    let id = l["id"].as_u64().unwrap();
    let b = l["walls"].as_array().unwrap().iter().find(|w| w["id"] == json!(id)).unwrap().clone();
    assert_eq!(b["bound"], json!(true), "{b}");
}

#[test]
fn a_page_of_the_grounds_takes_the_floor_plans_of_the_buildings() {
    // R21.1: set_page levels= on a page of the grounds names levels of the buildings.
    let mut s = with_project(Project::default());
    run(&mut s, "add_building", json!({ "name": "+H1" })).unwrap();
    let g = run(&mut s, "add_grounds", json!({})).unwrap();
    let level = g["id"].as_u64().unwrap();
    let prj = s.project_mut().unwrap();
    let id = prj.new_id();
    prj.pages.push(openecraft_core::model::Page::new(id, "IP9", "", openecraft_core::model::PageKind::InstallationPlan(level)));
    let first = s.project().unwrap().layout.buildings[0].levels[0].name.clone();
    run(&mut s, "set_page", json!({ "page": "IP9", "levels": format!("+H1 {first}") })).unwrap();
    assert_eq!(s.project().unwrap().pages.last().unwrap().plan.levels, vec![format!("+H1 {first}")]);
    let e = run(&mut s, "set_page", json!({ "page": "IP9", "levels": first })).unwrap_err();
    assert!(e.contains("+H1"), "{e}");
}

/// The house of the first test: four outer walls, an inner wall between +WZ and +KU.
fn house_with_two_rooms(s: &mut crate::builtin::testing::Session) -> u64 {
    run(s, "add_building", json!({ "name": "+H1" })).unwrap();
    let wall = |s: &mut crate::builtin::testing::Session, x1: f32, z1: f32, x2: f32, z2: f32, t: f32| run(s, "add_wall", json!({ "building": "+H1", "level": "1", "x1": x1, "z1": z1, "x2": x2, "z2": z2, "thickness": t })).unwrap()["id"].as_u64().unwrap();
    let o = 365.0;
    wall(s, -o, -o / 2.0, 7115.0 + o, -o / 2.0, o);
    wall(s, -o, 3000.0 + o / 2.0, 7115.0 + o, 3000.0 + o / 2.0, o);
    wall(s, -o / 2.0, -o, -o / 2.0, 3000.0 + o, o);
    wall(s, 7115.0 + o / 2.0, -o, 7115.0 + o / 2.0, 3000.0 + o, o);
    let inner = wall(s, 4057.5, 0.0, 4057.5, 3000.0, 115.0);
    run(s, "add_space", json!({ "building": "+H1", "level": "1", "name": "+WZ", "x": 2000, "z": 1500 })).unwrap();
    run(s, "add_space", json!({ "building": "+H1", "level": "1", "name": "+KU", "x": 5000, "z": 1500 })).unwrap();
    inner
}

#[test]
fn what_the_editor_does_with_walls_the_command_line_does_too() {
    // R22.1: joining walls, pillars, a door onto another wall and the length of a wall of
    // a room drawn from walls, as in the editor.
    let mut s = with_project(Project::default());
    let inner = house_with_two_rooms(&mut s);
    let count = |s: &mut crate::builtin::testing::Session| run(s, "list_walls", json!({ "building": "+H1", "level": "1" })).unwrap()["walls"].as_array().unwrap().len();
    let before = count(&mut s);
    let front = run(&mut s, "list_walls", json!({ "building": "+H1", "level": "1" })).unwrap()["walls"][0]["id"].as_u64().unwrap();
    let parts = run(&mut s, "split_wall", json!({ "building": "+H1", "level": "1", "wall": front })).unwrap();
    assert!(parts["walls"].as_array().unwrap().len() > 1, "{parts}");
    assert!(count(&mut s) > before);
    let first = parts["walls"][0].as_u64().unwrap();
    let joined = run(&mut s, "join_wall", json!({ "building": "+H1", "level": "1", "wall": first })).unwrap();
    assert!(joined["joined"].as_u64().unwrap() >= 1, "{joined}");
    assert_eq!(count(&mut s), before);
    // A pillar in the living room: a short wall as thick as it is long.
    let p = run(&mut s, "add_pillar", json!({ "building": "+H1", "level": "1", "x": 1000, "z": 1000, "size": 250 })).unwrap();
    let id = p["pillar"].as_u64().unwrap();
    let w = p["walls"].as_array().unwrap().iter().find(|w| w["id"].as_u64() == Some(id)).unwrap().clone();
    assert_eq!(w["thickness"].as_f64(), Some(250.0), "{w}");
    assert!(run(&mut s, "add_pillar", json!({ "building": "+H1", "level": "1", "x": 1000, "z": 1000, "size": 0 })).is_err());
    // A door moved from the inner wall onto the back wall.
    let door = run(&mut s, "add_wall_door", json!({ "building": "+H1", "level": "1", "wall": inner, "kind": "door", "at": 1000 })).unwrap()["id"].as_u64().unwrap();
    let back = run(&mut s, "list_walls", json!({ "building": "+H1", "level": "1" })).unwrap()["walls"].as_array().unwrap().iter().find(|w| (w["from"][1].as_f64().unwrap() - 3182.5).abs() < 1.0).unwrap()["id"].as_u64().unwrap();
    let l = run(&mut s, "move_wall_door", json!({ "building": "+H1", "level": "1", "id": door, "at": 500, "wall": back })).unwrap();
    let on_back = l["walls"].as_array().unwrap().iter().find(|w| w["id"].as_u64() == Some(back)).unwrap()["openings"].as_array().map_or(0, Vec::len);
    assert_eq!(on_back, 1, "{l}");
    // The first wall of the living room 500 mm shorter: the wall of the level at its next
    // wall moves, as when the length is typed into its properties.
    let len = |s: &mut crate::builtin::testing::Session| run(s, "list_rooms", json!({ "room": "+WZ" })).unwrap()[0]["walls"][0]["length"].as_f64().unwrap();
    let was = len(&mut s);
    run(&mut s, "set_room_wall", json!({ "room": "+WZ", "wall": 1, "length": was - 500.0 })).unwrap();
    assert!((len(&mut s) - (was - 500.0)).abs() < 1.0, "{was} -> {}", len(&mut s));
    assert!(run(&mut s, "set_room_wall", json!({ "room": "+WZ", "wall": 1, "offset": 100 })).is_err());
}

#[test]
fn a_cabinet_placed_on_a_wall_by_command_keeps_out_of_its_door() {
    // R22.1: place_in_room puts a wall cabinet beside a door of the wall, as dragging it
    // in the editor does (R18.6).
    let mut s = with_project(Project::default());
    house_with_two_rooms(&mut s);
    let back = run(&mut s, "list_walls", json!({ "building": "+H1", "level": "1" })).unwrap()["walls"].as_array().unwrap().iter().find(|w| (w["from"][1].as_f64().unwrap() - 3182.5).abs() < 1.0).unwrap()["id"].as_u64().unwrap();
    run(&mut s, "add_wall_door", json!({ "building": "+H1", "level": "1", "wall": back, "kind": "door", "at": 1365, "width": 1000 })).unwrap();
    let prj = s.project_mut().unwrap();
    let id = prj.new_id();
    prj.layout.enclosures.push(panel::Enclosure { id, name: "+UV1".into(), width: 550.0, height: 1100.0, depth: 140.0, ..Default::default() });
    run(&mut s, "place_in_room", json!({ "enclosure": "+UV1", "room": "+WZ", "x": 1500, "z": 3000, "angle": 180 })).unwrap();
    let prj = s.project().unwrap();
    let ci = prj.layout.enclosures.iter().position(|e| e.name == "+UV1").unwrap();
    let ri = panel::room_of(&prj.layout, ci).unwrap();
    let site = prj.layout.enclosures[ri].site.unwrap();
    let f = panel::footprint(prj, ri, ci).map(|q| [q[0] + site.x, q[1] + site.z]);
    let (lo, hi) = f.iter().map(|q| q[0]).fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)));
    // The door runs from x = 1000 to 2000 (the wall starts at x = -365).
    assert!(hi <= 1001.0 || lo >= 1999.0, "beside the door 1000..2000: {lo}..{hi}");
}
