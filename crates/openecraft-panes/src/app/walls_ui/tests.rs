use super::*;

fn level() -> (Project, u64) {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+H1").unwrap();
    let id = prj.layout.buildings[b].levels[0].id;
    (prj, id)
}

/// A click of the pane and the edits it asks for, applied.
fn click(ui: &mut WallsUi, prj: &mut Project, level: u64, q: [f32; 2]) {
    let mut steps = Vec::new();
    ui.click(prj, level, q, &mut steps);
    for e in steps {
        if let Err(err) = e.apply(prj) {
            ui.status = err;
        }
    }
}

#[test]
fn walls_are_drawn_with_two_clicks_along_x_or_z_and_chained() {
    let (mut prj, l) = level();
    let mut ui = WallsUi { tool: Tool::Wall, thickness: 240.0, ..Default::default() };
    click(&mut ui, &mut prj, l, [12.0, 7.0]);
    // The second click a little off the line: the wall runs along x, on the grid.
    click(&mut ui, &mut prj, l, [4010.0, 120.0]);
    let lv = bld::level_by_id(&prj.layout, l).unwrap();
    assert_eq!(lv.walls.len(), 1, "{}", ui.status);
    assert_eq!((lv.walls[0].a, lv.walls[0].b, lv.walls[0].thickness), ([0.0, 0.0], [4000.0, 0.0], 240.0));
    // The next wall starts where it ended.
    assert_eq!(ui.first, Some([4000.0, 0.0]));
    ui.stop();
    assert!(!ui.picking());
}

#[test]
fn a_click_on_a_wall_puts_a_door_in_and_a_click_inside_makes_a_room() {
    let (mut prj, l) = level();
    for (a, b) in [([0.0, 0.0], [4000.0, 0.0]), ([4000.0, 0.0], [4000.0, 3000.0]), ([4000.0, 3000.0], [0.0, 3000.0]), ([0.0, 3000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, l, a, b, 240.0).unwrap();
    }
    let mut ui = WallsUi { tool: Tool::Opening(Opening::Door), ..Default::default() };
    click(&mut ui, &mut prj, l, [2000.0, 50.0]);
    let lv = bld::level_by_id(&prj.layout, l).unwrap();
    let door = lv.walls.iter().flat_map(|w| &w.openings).next().expect("a door");
    assert!((door.at + door.width / 2.0 - 2000.0).abs() < 1.0, "centred where clicked");
    click(&mut ui, &mut prj, l, [2000.0, 1500.0]);
    assert!(ui.status.contains("Click on a wall"), "inside the room: no wall there");
    let mut ui = WallsUi { tool: Tool::Room { outdoor: false }, ..Default::default() };
    click(&mut ui, &mut prj, l, [2000.0, 1500.0]);
    let room = prj.layout.enclosures.iter().find(|e| e.space != 0).expect("a room");
    assert_eq!((room.width, room.depth), (4000.0 - 240.0, 3000.0 - 240.0));
    assert_eq!(room.items.iter().filter(|i| i.opening == Opening::Door).count(), 1);
}
