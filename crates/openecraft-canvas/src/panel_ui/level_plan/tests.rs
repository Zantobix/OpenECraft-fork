use super::*;

fn wall(id: u64, a: [f32; 2], b: [f32; 2], t: f32) -> BuildingWall {
    BuildingWall { id, a, b, thickness: t, openings: Vec::new(), apart: false, facade: 0.0, bound: false, glass: false, fence: false }
}

#[test]
fn the_wall_under_the_pointer_and_its_side() {
    let walls = [wall(1, [0.0, 0.0], [4000.0, 0.0], 240.0), wall(2, [0.0, 0.0], [0.0, 3000.0], 115.0)];
    let (id, u, left) = wall_at(&walls, p(1000.0, 100.0), 10.0).unwrap();
    assert_eq!((id, u), (1, 1000.0));
    let (_, _, other) = wall_at(&walls, p(1000.0, -100.0), 10.0).unwrap();
    assert_ne!(left, other, "the two sides of the wall");
    assert_eq!(wall_at(&walls, p(2000.0, 1500.0), 10.0), None);
    assert_eq!(wall_at(&walls, p(30.0, 2000.0), 10.0).map(|h| h.0), Some(2));
}

#[test]
fn new_walls_run_along_x_or_z_on_the_grid() {
    let none = Guides::default();
    assert_eq!(straight(p(0.0, 0.0), p(4012.0, 130.0), &none, 10.0), p(4000.0, 0.0));
    assert_eq!(straight(p(0.0, 0.0), p(30.0, -2980.0), &none, 10.0), p(0.0, -3000.0));
}

#[test]
fn wall_ends_catch_on_the_walls_of_this_level_and_the_one_below() {
    // A wall of the level below along z at x 5000, 365 mm thick.
    let g = Guides::of([wall(1, [5000.0, 0.0], [5000.0, 4000.0], 365.0)].iter(), true, None);
    // Its axis and its faces catch, close enough; farther off the grid.
    assert_eq!(straight(p(0.0, 0.0), p(4990.0, 20.0), &g, 30.0), p(5000.0, 0.0));
    assert_eq!(straight(p(0.0, 0.0), p(4810.0, 20.0), &g, 30.0), p(4817.5, 0.0));
    assert_eq!(straight(p(0.0, 0.0), p(4730.0, 20.0), &g, 30.0), p(4750.0, 0.0));
    assert_eq!(g.snap(1, 3990.0, 30.0), 4000.0, "its end");
}

#[test]
fn the_level_below_is_the_highest_lower_one() {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+H1").unwrap();
    let ground = prj.layout.buildings[b].levels[0].id;
    let upper = bld::add_level(&mut prj, b, Some("OG"), None, None).unwrap();
    assert_eq!(level_below(&prj, b, upper).map(|l| l.id), Some(ground));
    assert!(level_below(&prj, b, ground).is_none());
}

#[test]
fn a_level_with_walls_is_shown_from_its_walls() {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [4000.0, 0.0]), ([4000.0, 0.0], [4000.0, 3000.0]), ([4000.0, 3000.0], [0.0, 3000.0]), ([0.0, 3000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    let ri = walls::add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    assert_eq!(wall_level(&prj, ri), Some((level, b)));
    let old = bld::add_room(&mut prj, "+OLD", None).unwrap();
    assert_eq!(wall_level(&prj, old), None, "a room outside the buildings");
    // R19.1: the room shown first when the project opens shows its floor plan.
    let mut ui_state = PanelUi { enclosure: ri, ..Default::default() };
    ui_state.enclosure_index(&prj);
    assert!(ui_state.view == super::super::View::Plan, "the floor plan, not the view of a wall");
}

#[test]
fn an_outdoor_area_shows_the_plan_of_its_level_before_any_wall() {
    // R19.2: chosen in the tree it showed the old view of a room.
    let mut prj = Project::default();
    let level = walls::grounds::add_grounds(&mut prj);
    let b = bld::grounds(&prj.layout).unwrap();
    let ga = walls::add_space(&mut prj, level, "+GA", None, Some(vec![[0.0, 0.0], [6000.0, 0.0], [6000.0, 3000.0], [0.0, 3000.0]]), true).unwrap();
    assert_eq!(wall_level(&prj, ga), Some((level, b)), "the plan of its level");
}

/// A frame of the floor plan of `ri` on level `level` with input `events`.
fn frame(ctx: &egui::Context, ui_state: &mut PanelUi, prj: &mut Project, ri: usize, level: u64, b: usize, events: Vec<egui::Event>) {
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), events, ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| ui_state.level_view(ui, prj, ri, level, b));
    out.textures_delta.clear();
}

#[test]
fn a_wall_clicked_stays_selected_and_del_removes_it() {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [4000.0, 0.0]), ([4000.0, 0.0], [4000.0, 3000.0]), ([4000.0, 3000.0], [0.0, 3000.0]), ([0.0, 3000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    let ri = walls::add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let ctx = egui::Context::default();
    let mut ui = PanelUi { fit_pending: false, zoom: 0.1, offset: vec2(100.0, 100.0), ..Default::default() };
    // The front wall (z 0) at x 2000 mm is at (300, 100) on screen.
    let at = Pos2::new(300.0, 100.0);
    let button = |pressed| egui::Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    for events in [vec![egui::Event::PointerMoved(at)], vec![button(true)], vec![button(false)], vec![], vec![egui::Event::PointerMoved(Pos2::new(500.0, 400.0))], vec![]] {
        frame(&ctx, &mut ui, &mut prj, ri, level, b, events);
    }
    let front = bld::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|w| w.a[1] == 0.0 && w.b[1] == 0.0).unwrap().id;
    assert_eq!(ui.level_wall, Some(front), "still selected frames later");
    let del = egui::Event::Key { key: Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    // Del leaves a room boundary in place of the outer wall (R17.7), a second Del removes it.
    frame(&ctx, &mut ui, &mut prj, ri, level, b, vec![del.clone()]);
    let lv = bld::level_by_id(&prj.layout, level).unwrap();
    assert!(lv.walls.iter().find(|w| w.id == front).is_some_and(|w| w.bound), "a room boundary");
    frame(&ctx, &mut ui, &mut prj, ri, level, b, vec![del]);
    let lv = bld::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(lv.walls.len(), 3, "the wall is gone");
    assert_eq!(ui.level_wall, None);
}

#[test]
fn an_empty_level_opens_alone_and_its_first_room_follows() {
    let mut prj = Project::default();
    let old = bld::add_room(&mut prj, "+OLD", None).unwrap();
    let b = bld::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let ctx = egui::Context::default();
    let mut ui = PanelUi { enclosure: old, ..Default::default() };
    ui.open_level(&prj, level);
    let mut shown = false;
    let mut out = ctx.run_ui(egui::RawInput::default(), |eui| shown = ui.level_canvas(eui, &mut prj));
    out.textures_delta.clear();
    assert!(shown, "the empty level is drawn");
    // Four walls closing an area: a room of the level, chosen, and the plan is its.
    for (a, z) in [([0.0, 0.0], [4000.0, 0.0]), ([4000.0, 0.0], [4000.0, 3000.0]), ([4000.0, 3000.0], [0.0, 3000.0]), ([0.0, 3000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    ui.enclosure = walls::close_areas(&mut prj, level).unwrap()[0];
    let mut out = ctx.run_ui(egui::RawInput::default(), |eui| shown = ui.level_canvas(eui, &mut prj));
    out.textures_delta.clear();
    assert!(!shown && ui.level_open.is_none(), "its room shows it from now on");
    assert_eq!(wall_level(&prj, ui.enclosure), Some((level, b)));
}

#[test]
fn a_door_is_dragged_along_its_wall() {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let mut front = 0;
    for (k, (a, z)) in [([0.0, 0.0], [4000.0, 0.0]), ([4000.0, 0.0], [4000.0, 3000.0]), ([4000.0, 3000.0], [0.0, 3000.0]), ([0.0, 3000.0], [0.0, 0.0])].into_iter().enumerate() {
        let id = walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
        if k == 0 {
            front = id;
        }
    }
    let ri = walls::add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let door = walls::add_opening(&mut prj, level, front, Opening::Door, Some(1000.0), None, None, Swing::LeftIn, false).unwrap();
    let width = bld::level_by_id(&prj.layout, level).unwrap().walls[0].openings[0].width;
    let ctx = egui::Context::default();
    let mut ui = PanelUi { fit_pending: false, zoom: 0.1, offset: vec2(100.0, 100.0), ..Default::default() };
    // The middle of the door on screen, then 400 mm (40 px) along the wall.
    let x0 = 100.0 + (1000.0 + width / 2.0) * 0.1;
    let at = |x: f32| Pos2::new(x, 100.0);
    let button = |x: f32, pressed| egui::Event::PointerButton { pos: at(x), button: PointerButton::Primary, pressed, modifiers: Default::default() };
    let mut events = vec![vec![egui::Event::PointerMoved(at(x0))], vec![button(x0, true)]];
    for k in 1..=8 {
        events.push(vec![egui::Event::PointerMoved(at(x0 + 5.0 * k as f32))]);
    }
    events.push(vec![button(x0 + 40.0, false)]);
    events.push(vec![]);
    for e in events {
        frame(&ctx, &mut ui, &mut prj, ri, level, b, e);
    }
    let o = bld::level_by_id(&prj.layout, level).unwrap().walls.iter().flat_map(|w| &w.openings).find(|o| o.id == door).unwrap().clone();
    assert!((o.at - 1400.0).abs() < 11.0, "moved along the wall: {}", o.at);
}

#[test]
fn removing_the_wall_between_two_rooms_joins_them_and_the_plan_goes_on() {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [8000.0, 0.0]), ([8000.0, 0.0], [8000.0, 3000.0]), ([8000.0, 3000.0], [0.0, 3000.0]), ([0.0, 3000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    walls::add_wall(&mut prj, level, [4000.0, 0.0], [4000.0, 3000.0], 115.0).unwrap();
    walls::add_space(&mut prj, level, "+A", Some([2000.0, 1500.0]), None, false).unwrap();
    let ri = walls::add_space(&mut prj, level, "+B", Some([6000.0, 1500.0]), None, false).unwrap();
    let ctx = egui::Context::default();
    let mut ui = PanelUi { fit_pending: false, zoom: 0.1, offset: vec2(100.0, 100.0), enclosure: ri, ..Default::default() };
    // The inner wall at x 4000, z 1500 is at (500, 250) on screen.
    let at = Pos2::new(500.0, 250.0);
    let button = |pressed| egui::Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    let del = egui::Event::Key { key: Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    for events in [vec![egui::Event::PointerMoved(at)], vec![button(true)], vec![button(false)], vec![], vec![del], vec![], vec![]] {
        frame(&ctx, &mut ui, &mut prj, ri, level, b, events);
    }
    let rooms: Vec<&str> = prj.layout.enclosures.iter().filter(|e| e.is_room()).map(|e| e.name.as_str()).collect();
    assert_eq!(rooms, ["+A"], "one room on the one area");
}

#[test]
fn a_part_of_the_installation_menu_is_placed_with_a_click_into_a_room() {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [4000.0, 0.0]), ([4000.0, 0.0], [4000.0, 3000.0]), ([4000.0, 3000.0], [0.0, 3000.0]), ([0.0, 3000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    let ri = walls::add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let ctx = egui::Context::default();
    let mut ui = PanelUi { fit_pending: false, zoom: 0.1, offset: vec2(100.0, 100.0), tool: Tool::Accessory("GEN.SOCKET-F-UP".into()), ..Default::default() };
    // 200 mm in front of the wall at z 0, in the middle of it.
    let at = Pos2::new(100.0 + 2000.0 * 0.1, 100.0 + 200.0 * 0.1);
    let button = |pressed| egui::Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    for e in [vec![egui::Event::PointerMoved(at)], vec![button(true)], vec![button(false)], vec![]] {
        frame(&ctx, &mut ui, &mut prj, ri, level, b, e);
    }
    let e = &prj.layout.enclosures[ri];
    let it = e.items.iter().find(|i| i.part == "GEN.SOCKET-F-UP").unwrap_or_else(|| panic!("placed: {}", ui.status));
    let w = panel::side(e, it.face).expect("on a wall");
    assert!(w.normal[1].abs() > 0.9, "on the wall at z 0");
}

#[test]
fn a_device_clicked_in_the_floor_plan_is_selected_with_its_room() {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [4000.0, 0.0]), ([4000.0, 0.0], [4000.0, 3000.0]), ([4000.0, 3000.0], [0.0, 3000.0]), ([0.0, 3000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    let ri = walls::add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let id = openecraft_core::installation::place(&mut prj, ri, "GEN.SOCKET-F-UP", [2000.0, 300.0]).unwrap();
    let ctx = egui::Context::default();
    let mut ui = PanelUi { fit_pending: false, zoom: 0.1, offset: vec2(100.0, 100.0), enclosure: usize::MAX, ..Default::default() };
    // The wall's face at z 120 is 12 px below the axis; the symbol stands in front of it.
    let at = Pos2::new(100.0 + 2000.0 * 0.1, 100.0 + 120.0 * 0.1 + 5.0);
    let button = |pressed| egui::Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    for e in [vec![egui::Event::PointerMoved(at)], vec![button(true)], vec![button(false)], vec![]] {
        frame(&ctx, &mut ui, &mut prj, ri, level, b, e);
    }
    assert!(ui.selection.contains(&id), "selected");
    assert_eq!(ui.enclosure, ri, "its room's properties");
}

#[test]
fn walls_are_filled_opaque_so_their_corners_keep_one_shade() {
    let (ground, line) = (egui::Color32::from_rgb(200, 200, 200), egui::Color32::from_rgb(0, 0, 0));
    let c = opaque(ground, line, 0.5);
    assert_eq!(c.a(), 255);
    assert_eq!((c.r(), c.g(), c.b()), (100, 100, 100));
    assert_eq!(opaque(ground, line, 0.0), ground);
}

#[test]
fn a_door_is_picked_by_its_leaf_and_swing() {
    use openecraft_core::model::panel::WallOpening;
    let mut w = wall(1, [0.0, 0.0], [4000.0, 0.0], 240.0);
    // A door 1000 mm wide from 1000, opening to the left side of the wall.
    w.openings.push(WallOpening { id: 7, opening: Opening::Door, at: 1000.0, width: 1000.0, height: 2000.0, sill: 0.0, swing: Swing::LeftIn, left: true });
    let n = w.left();
    let at = |u: f32, off: f32| p(u * w.dir()[0] + off * n[0], u * w.dir()[1] + off * n[1]);
    assert_eq!(door_at(std::slice::from_ref(&w), at(1500.0, 600.0)).map(|d| d.0), Some(7), "in its swing");
    assert_eq!(door_at(std::slice::from_ref(&w), at(1500.0, -600.0)), None, "on the other side");
    assert_eq!(door_at(std::slice::from_ref(&w), at(2500.0, 600.0)), None, "beside it");
}

#[test]
fn a_wall_drawn_catches_on_the_end_of_another_at_any_angle() {
    let walls = [wall(1, [0.0, 0.0], [4000.0, 0.0], 240.0), wall(2, [5000.0, 2500.0], [2000.0, 4000.0], 240.0)];
    let g = Guides::of(walls.iter(), true, None);
    assert_eq!(g.end_near(p(2010.0, 3990.0), 20.0), Some(p(2000.0, 4000.0)));
    assert_eq!(g.end_near(p(3990.0, 5.0), 20.0), Some(p(4000.0, 0.0)));
    assert_eq!(g.end_near(p(3000.0, 1000.0), 20.0), None);
    let mut ui = PanelUi::default();
    assert!(ui.catch_end(&g, p(2010.0, 3990.0), 20.0).is_some());
    ui.ends_free = true;
    assert_eq!(ui.catch_end(&g, p(2010.0, 3990.0), 20.0), None, "switched off");
}

#[test]
fn a_tag_is_never_placed_over_a_wall() {
    // A slanted wall from (0, 100) to (100, 0), 10 px thick.
    let wall = vec![Pos2::new(-3.5, 96.5), Pos2::new(96.5, -3.5), Pos2::new(103.5, 3.5), Pos2::new(3.5, 103.5)];
    assert!(rect_hits_polygon(Rect::from_min_size(Pos2::new(40.0, 40.0), vec2(30.0, 12.0)), &wall), "across the wall");
    assert!(!rect_hits_polygon(Rect::from_min_size(Pos2::new(5.0, 5.0), vec2(30.0, 12.0)), &wall), "beside it");
    // A thin wall running through a long tag: no corner of either inside the other.
    let thin = vec![Pos2::new(49.0, -50.0), Pos2::new(51.0, -50.0), Pos2::new(51.0, 50.0), Pos2::new(49.0, 50.0)];
    assert!(rect_hits_polygon(Rect::from_min_size(Pos2::new(0.0, 0.0), vec2(100.0, 12.0)), &thin));
}

#[test]
fn the_face_of_a_wall_has_no_line_where_another_wall_ends_at_it() {
    // R11.12: a wall 240 mm thick along x, its face at z 120; a wall ending at that face
    // from below (x 1000 to 1115) covers the face there, as one running through would.
    let rects = [([0.0, -120.0], [4000.0, 120.0]), ([1000.0, 120.0], [1115.0, 3000.0])];
    let parts = uncovered([0.0, 120.0], [4000.0, 120.0], &rects, 0);
    assert_eq!(parts.len(), 2, "{parts:?}");
    assert!((parts[0].1[0] - 1000.0).abs() < 0.01 && (parts[1].0[0] - 1115.0).abs() < 0.01, "{parts:?}");
}

#[test]
fn a_device_stays_where_it_was_when_a_wall_is_dragged_over_it_and_back() {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [4000.0, 0.0]), ([4000.0, 0.0], [4000.0, 3000.0]), ([4000.0, 3000.0], [0.0, 3000.0]), ([0.0, 3000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    let ri = walls::add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    let id = openecraft_core::installation::place(&mut prj, ri, "GEN.SOCKET-F-UP", [3800.0, 1000.0]).unwrap();
    // Where the device is in the building: on which wall, how far down it.
    let spot = |prj: &Project| {
        let (ri, _) = openecraft_core::installation::find_item(prj, &id.to_string()).unwrap();
        let e = &prj.layout.enclosures[ri];
        let it = e.item(id).unwrap();
        let w = panel::side(e, it.face).unwrap();
        let site = e.site.unwrap();
        let along = it.x + it.w / 2.0;
        ([w.start()[0] + w.right()[0] * along + site.x, w.start()[1] + w.right()[1] * along + site.z], w.normal)
    };
    let (before, normal) = spot(&prj);
    let ctx = egui::Context::default();
    let mut ui = PanelUi { fit_pending: false, zoom: 0.1, offset: vec2(100.0, 100.0), ..Default::default() };
    // The front wall at x 2000 mm, dragged 1500 mm into the room (over the device) and
    // back, step by step (R11.6).
    let at = |y: f32| Pos2::new(300.0, y);
    let button = |y: f32, pressed| egui::Event::PointerButton { pos: at(y), button: PointerButton::Primary, pressed, modifiers: Default::default() };
    let mut events = vec![vec![egui::Event::PointerMoved(at(100.0))], vec![button(100.0, true)]];
    for k in (1..=15).chain((0..15).rev()) {
        events.push(vec![egui::Event::PointerMoved(at(100.0 + 10.0 * k as f32))]);
    }
    events.push(vec![button(100.0, false)]);
    events.push(vec![]);
    for e in events {
        frame(&ctx, &mut ui, &mut prj, ri, level, b, e);
    }
    let (after, n) = spot(&prj);
    assert!((after[0] - before[0]).abs() < 5.0 && (after[1] - before[1]).abs() < 5.0 && n == normal, "{before:?} -> {after:?}");
}

#[test]
fn walls_are_drawn_at_any_angle_and_in_steps_of_15_degrees_with_shift() {
    let none = Guides::default();
    // Free (R11.23): the angle as pointed, the length on 10 mm.
    let b = aimed(p(0.0, 0.0), p(3000.0, 1004.0), &none, 10.0, false);
    assert!((b.y / b.x - 1004.0 / 3000.0).abs() < 1e-3, "{b:?}");
    // Close to an axis: along it.
    assert_eq!(aimed(p(0.0, 0.0), p(4012.0, 130.0), &none, 10.0, false), p(4000.0, 0.0));
    // Shift: in steps of 15°.
    let b = aimed(p(0.0, 0.0), p(3000.0, 1004.0), &none, 10.0, true);
    assert!((b.y.atan2(b.x).to_degrees() - 15.0).abs() < 0.01, "{b:?}");
}

#[test]
fn the_pen_shows_length_angle_and_offsets_and_picks_corners() {
    let t = measure_label(p(0.0, 0.0), p(3000.0, 4000.0));
    assert!(t.contains("5.000") && t.contains("53.1") && t.contains("3000") && t.contains("4000"), "{t}");
    let corners = walls::anchors(&[wall(1, [0.0, 0.0], [4000.0, 0.0], 240.0), wall(2, [4000.0, 0.0], [4000.0, 3000.0], 240.0)]);
    assert_eq!(corners.len(), 3);
    assert_eq!(anchor_at(&corners, p(3990.0, 8.0), 20.0), Some(p(4000.0, 0.0)));
    assert_eq!(anchor_at(&corners, p(2000.0, 0.0), 20.0), None);
    assert_eq!(fence_at(&[wall(7, [0.0, -2000.0], [5000.0, -2000.0], 50.0)], p(2500.0, -1990.0), 20.0), Some(7));
}

#[test]
fn a_window_front_is_glazed_over_its_free_length() {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let pts = [[0.0, 0.0], [5000.0, 0.0], [5000.0, 4000.0], [0.0, 4000.0]];
    let mut ids = Vec::new();
    for k in 0..4 {
        ids.push(walls::add_wall(&mut prj, level, pts[k], pts[(k + 1) % 4], 240.0).unwrap());
    }
    walls::set_wall_kind(&mut prj, level, ids[0], walls::WallKind::WindowFront, None).unwrap();
    let w = bld::level_by_id(&prj.layout, level).unwrap().walls.iter().find(|w| w.id == ids[0]).unwrap().clone();
    assert_eq!(w.openings.len(), 1);
    let o = &w.openings[0];
    assert_eq!((o.opening, o.sill), (Opening::Window, 0.0));
    assert!(o.width > 4000.0 && o.width < 5000.0 - 240.0, "{}", o.width);
}

#[test]
fn a_wall_is_removed_at_once_and_an_outer_one_leaves_a_room_boundary() {
    // R17.10: no question first; R17.7: an outer wall of a room leaves a room boundary.
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let pts = [[0.0, 0.0], [5000.0, 0.0], [5000.0, 4000.0], [0.0, 4000.0]];
    let mut ids = Vec::new();
    for k in 0..4 {
        ids.push(walls::add_wall(&mut prj, level, pts[k], pts[(k + 1) % 4], 240.0).unwrap());
    }
    walls::add_space(&mut prj, level, "+WZ", Some([2500.0, 2000.0]), None, false).unwrap();
    let mut ui = PanelUi { level_wall: Some(ids[0]), ..Default::default() };
    ui.remove_wall(&mut prj, level, ids[0]);
    let lv = bld::level_by_id(&prj.layout, level).unwrap();
    assert!(lv.walls.iter().find(|w| w.id == ids[0]).is_some_and(|w| w.bound), "a room boundary");
    ui.remove_wall(&mut prj, level, ids[0]);
    let lv = bld::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(lv.walls.len(), 3);
    assert_eq!(lv.spaces.len(), 1, "the room stays");
    // A wall with no room beside it goes at once.
    let lone = walls::add_wall(&mut prj, level, [10000.0, 0.0], [14000.0, 0.0], 240.0).unwrap();
    ui.remove_wall(&mut prj, level, lone);
    assert!(bld::level_by_id(&prj.layout, level).unwrap().walls.iter().all(|w| w.id != lone));
}

#[test]
fn the_next_wall_is_set_by_dimension_of_the_kind_drawn() {
    // R15.10: 2500 mm at 90° from the end of the last piece, a window front glazed.
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let mut ui = PanelUi { pen_kind: PenKind::WindowFront, ..Default::default() };
    ui.set_next_wall(&mut prj, level, p(0.0, 0.0), 2500.0, 90.0);
    let lv = bld::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(lv.walls.len(), 1);
    let w = &lv.walls[0];
    assert!((w.b[1] - 2500.0).abs() < 0.5 && w.b[0].abs() < 0.5, "{w:?}");
    assert!(walls::window_front(w).is_some(), "glazed");
    assert_eq!(ui.wall_points, vec![p(w.b[0], w.b[1])]);
    assert_eq!(ui.pen_undo.len(), 1, "taken back with Backspace");
}

#[test]
fn points_catch_on_the_grid_and_in_line_only_where_switched_on() {
    // R18.8: the catch on the lines of the grid and the one in line with the walls.
    let walls = [wall(1, [5030.0, 0.0], [5030.0, 4000.0], 240.0)];
    let both = Guides::of(walls.iter(), true, Some(1000.0));
    assert_eq!(both.near(0, 5035.0, 20.0), Some(5030.0), "in line with the axis");
    assert_eq!(both.near(0, 2990.0, 20.0), Some(3000.0), "on the grid");
    let grid = Guides::of(walls.iter(), false, Some(1000.0));
    assert_eq!(grid.near(0, 5035.0, 20.0), None, "not in line with it when off");
    let none = Guides::of(walls.iter(), false, None);
    assert_eq!(none.near(0, 2990.0, 20.0), None, "not on the grid when off");
    // Free in steps of the fine grid then.
    assert_eq!(none.snap(0, 2990.0, 20.0), 3000.0);
    assert_eq!(none.end_near(p(5030.0, 10.0), 20.0), Some(p(5030.0, 0.0)), "wall ends stay");
}

#[test]
fn the_ground_floor_shows_the_outdoor_areas_of_the_grounds_but_not_old_ones() {
    // R19.15: shown on the level of a building again, framed (R19.13); R18.13: not one
    // drawn the old way, outside the grounds plan.
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+H1").unwrap();
    let eg = prj.layout.buildings[b].levels[0].id;
    let old = walls::add_space(&mut prj, eg, "+OLD", None, Some(vec![[0.0, -3000.0], [4000.0, -3000.0], [4000.0, -500.0], [0.0, -500.0]]), true).unwrap();
    let g = walls::grounds::add_grounds(&mut prj);
    let ga = walls::add_space(&mut prj, g, "+GA", None, Some(vec![[0.0, 6000.0], [6000.0, 6000.0], [6000.0, 9000.0], [0.0, 9000.0]]), true).unwrap();
    let shown = plan_rooms(&prj.layout, eg);
    assert!(shown.contains(&ga) && !shown.contains(&old), "{shown:?}");
    let upper = bld::add_level(&mut prj, b, Some("OG"), None, None).unwrap();
    assert!(!plan_rooms(&prj.layout, upper).contains(&ga), "only on the ground floor");
}
