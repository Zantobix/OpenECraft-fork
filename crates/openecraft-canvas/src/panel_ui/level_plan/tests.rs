use super::*;

fn wall(id: u64, a: [f32; 2], b: [f32; 2], t: f32) -> BuildingWall {
    BuildingWall { id, a, b, thickness: t, openings: Vec::new() }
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
    assert_eq!(straight(p(0.0, 0.0), p(4012.0, 130.0)), p(4000.0, 0.0));
    assert_eq!(straight(p(0.0, 0.0), p(30.0, -2980.0)), p(0.0, -3000.0));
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
}
