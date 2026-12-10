use super::*;

fn wall(id: u64, a: [f32; 2], b: [f32; 2]) -> BuildingWall {
    BuildingWall { id, a, b, thickness: 240.0, openings: Vec::new(), apart: false, facade: 0.0, bound: false, glass: false, fence: false }
}

#[test]
fn corners_and_tees_are_nodes() {
    let walls = [wall(1, [0.0, 0.0], [4000.0, 0.0]), wall(2, [4000.0, 0.0], [4000.0, 3000.0]), wall(3, [2000.0, 0.0], [2000.0, 3000.0])];
    let n = nodes(&walls);
    assert!(n.contains(&Node::Corner(vec![(1, false), (2, true)])), "{n:?}");
    assert!(n.contains(&Node::Tee((3, true), 1)), "{n:?}");
}

#[test]
fn ends_come_apart_are_joined_again_along_their_walls() {
    let before = [wall(1, [0.0, 0.0], [4000.0, 0.0]), wall(2, [4000.0, 0.0], [2000.0, 3000.0]), wall(3, [2000.0, 1000.0], [2000.0, 0.0])];
    let n = nodes(&before);
    let mut after = before.clone();
    // Wall 1 moved down by 500 mm alone: the slanted wall and the tee are left behind.
    (after[0].a, after[0].b) = ([0.0, -500.0], [4000.0, -500.0]);
    assert!(!joined(&n, &after));
    rejoin(&n, &mut after, &[]);
    assert!(joined(&n, &after), "{after:?}");
    // The slanted wall slid along itself: same direction, its end on the axis of wall 1.
    let (d0, d1) = (before[1].dir(), after[1].dir());
    assert!((d0[0] - d1[0]).abs() < 1e-3 && (d0[1] - d1[1]).abs() < 1e-3, "{d1:?}");
    assert!((after[1].a[1] + 500.0).abs() < 0.1, "{:?}", after[1]);
    assert!((after[0].b[0] - after[1].a[0]).abs() < 0.1, "the moved wall ends there too: {:?}", after[0]);
    assert!((after[2].b[1] + 500.0).abs() < 0.1, "{:?}", after[2]);
}

#[test]
fn a_short_wall_in_a_sharp_corner_leaves_the_room_closed() {
    // Points of the boundary close by must not part where they fall either side of a
    // step of a grid (4818.1245 and 4818.125).
    let p = [([2013.0314, -1156.6649], [6000.0, 0.0]), ([6000.0, 0.0], [6000.0, 3000.0]), ([6000.0, 3000.0], [2002.8204, 4998.59]), ([2000.0, 5000.0], [1974.0065, 5042.7007]), ([1974.0065, 5042.7007], [2013.0314, -1156.6649])];
    let ws: Vec<BuildingWall> = p.iter().enumerate().map(|(i, &(a, b))| wall(i as u64 + 1, a, b)).collect();
    for q in [[3500.0, 1500.0], [3000.0, 2500.0], [4000.0, 1000.0]] {
        assert_eq!(area_at(&ws, q).map(|o| o.len()), Ok(4), "{q:?}");
    }
}

#[test]
fn the_ends_of_a_short_wall_are_two_nodes() {
    // A wall 205 mm long: its far end is no end of the corner at its near one.
    let ws = [wall(1, [0.0, 2064.7], [6000.0, 2064.7]), wall(2, [6000.0, 2064.7], [6000.0, 2270.1]), wall(3, [6000.0, 2270.1], [1164.6, 4687.8])];
    let n = nodes(&ws);
    assert!(n.contains(&Node::Corner(vec![(1, false), (2, true)])), "{n:?}");
    assert!(n.contains(&Node::Corner(vec![(2, false), (3, true)])), "{n:?}");
}

#[test]
fn walls_at_a_slight_angle_leave_the_room_closed_and_without_a_slit() {
    // Bends of 5° and of 2.6°: the room is found and has no slit into the wedge between the
    // ends of the walls. (The bend of 2.6° counts as straight: a room takes bends under 3°
    // for walls crossing, R16.24.)
    let p = [([0.0, 859.36304], [3501.724, 3106.091]), ([3501.7246, 3106.0913], [5624.3135, 4819.5557]), ([5624.3135, 4819.5557], [3957.792, 4743.066]), ([3957.792, 4743.066], [0.0, 4743.066]), ([0.0, 4743.066], [0.0, 859.36304])];
    let ws: Vec<BuildingWall> = p.iter().enumerate().map(|(i, &(a, b))| wall(i as u64 + 1, a, b)).collect();
    for q in [[2000.0, 4000.0], [1000.0, 3000.0], [3000.0, 4000.0]] {
        assert_eq!(area_at(&ws, q).map(|o| o.len()), Ok(4), "{q:?}");
    }
}


#[test]
fn a_wall_ending_on_the_face_of_another_ending_on_its_axis_fills_the_corner() {
    // R16.5 (picture 1 of 10.12.): the stretch of wall with the door moved off the others
    // ends on the axes of the walls below it, which end on its face: a step at each corner.
    let mut ws = vec![wall(1, [3620.0, 4000.0], [5660.0, 4000.0]), wall(2, [3620.0, 4000.0 + 120.0], [3620.0, 8000.0]), wall(3, [5660.0, 4000.0 + 120.0], [5660.0, 8000.0])];
    for w in &mut ws {
        w.thickness = 240.0;
    }
    fill_corners(&mut ws);
    let mut shapes = footprints(&ws);
    shapes.extend(joints(&ws));
    for q in [[3520.0, 3900.0], [3520.0, 4060.0], [5760.0, 3900.0], [5760.0, 4060.0]] {
        assert!(shapes.iter().any(|c| in_quad(c, q, 0.0)), "{q:?} {ws:?}");
    }
    // A corner of walls drawn on to each other's outer face stays as it is.
    let mut l = vec![wall(1, [-365.0, -182.5], [5000.0, -182.5]), wall(2, [-182.5, -365.0], [-182.5, 5000.0])];
    for w in &mut l {
        w.thickness = 365.0;
    }
    let before = l.clone();
    fill_corners(&mut l);
    assert_eq!(l, before);
}
