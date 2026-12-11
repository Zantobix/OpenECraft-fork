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
    // Not onto the other end of a wall: it stops before (R15.1: as far as it goes).
    let _ = move_anchor(&mut prj, level, [5000.0, 3500.0], [4000.0, 0.0]);
    let w = walls(&prj, level);
    assert!(w.iter().all(|x| x.length() >= crate::panel::rooms::MIN_WALL - 0.01), "{w:?}");
    assert_eq!(crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().spaces.len(), 1);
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
    // The other wall's end goes with it, and the end dragged stands out no further than the
    // outer face of the other wall (R15.1, R20.8: no spike).
    let top = w.iter().find(|x| same(x.b, [4500.0 + h, -500.0])).unwrap();
    let side = w.iter().find(|x| x.id != top.id).unwrap();
    let (f, e) = (side.dir(), top.b);
    let off = ((e[0] - side.a[0]) * f[1] - (e[1] - side.a[1]) * f[0]).abs();
    assert!(off <= h + 1.0, "the end dragged {off} mm from the axis of the other wall");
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

/// A level for [`walls_dragged_at_random_stay_joined_and_closed`]: five walls round a room,
/// one of them slanted (`inner` false), or a house of three rooms with walls inside
/// ending at others (T-joints).
fn random_plan(inner: bool) -> (Project, u64) {
    let mut prj = Project::default();
    let b = crate::panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    if inner {
        for (a, z, t) in [([0.0, 0.0], [8000.0, 0.0], 365.0), ([8000.0, 0.0], [8000.0, 6000.0], 365.0), ([8000.0, 6000.0], [0.0, 6000.0], 365.0), ([0.0, 6000.0], [0.0, 0.0], 365.0), ([4000.0, 0.0], [4000.0, 6000.0], 115.0), ([0.0, 3000.0], [4000.0, 3000.0], 115.0)] {
            add_wall(&mut prj, level, a, z, t).unwrap();
        }
        for (name, q) in [("+A", [2000.0, 1500.0]), ("+B", [2000.0, 4500.0]), ("+C", [6000.0, 3000.0])] {
            add_space(&mut prj, level, name, Some(q), None, false).unwrap();
        }
    } else {
        let pts = [[0.0, 0.0], [6000.0, 0.0], [6000.0, 3000.0], [2000.0, 5000.0], [0.0, 5000.0]];
        for k in 0..5 {
            add_wall(&mut prj, level, pts[k], pts[(k + 1) % 5], 240.0).unwrap();
        }
        add_space(&mut prj, level, "+R1", Some([2000.0, 2000.0]), None, false).unwrap();
    }
    (prj, level)
}

#[test]
fn walls_dragged_at_random_stay_joined_and_closed() {
    // R15.1: walls and corners dragged about, slanted ones among them: no end of a wall
    // comes loose, no room opens or goes, no corner piece stands out as a spike.
    let mut seed: u64 = 12345;
    let mut rnd = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f32) / (1u64 << 31) as f32
    };
    for run in 0..60 {
        let (mut prj, level) = random_plan(run % 2 == 1);
        let rooms = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().spaces.len();
        let mut done = Vec::new();
        for _ in 0..10 {
            let ws = walls(&prj, level);
            if rnd() < 0.5 {
                let w = &ws[(rnd() * ws.len() as f32) as usize % ws.len()];
                let off = (rnd() - 0.5) * 3000.0;
                done.push(format!("move_wall {:?} {:?} by {off}", w.a, w.b));
                let _ = move_wall(&mut prj, level, w.id, off);
            } else {
                let an = anchors(&ws);
                let at = an[(rnd() * an.len() as f32) as usize % an.len()];
                let to = [at[0] + (rnd() - 0.5) * 3000.0, at[1] + (rnd() - 0.5) * 3000.0];
                done.push(format!("move_anchor {at:?} to {to:?}"));
                let _ = move_anchor(&mut prj, level, at, to);
            }
            let ws = walls(&prj, level);
            let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
            assert_eq!(super::nodes::loose_ends(&ws, None), 0, "run {run}: {done:?} {ws:?}");
            assert_eq!(lv.spaces.len(), rooms, "run {run}: {done:?} {ws:?}");
            for s in &lv.spaces {
                assert!(s.seed.is_some_and(|q| area_at(&ws, q).is_ok()), "run {run}: {done:?} {ws:?} {s:?}");
            }
            // A corner piece reaches no further from its corner than twice the walls' thickness.
            let t = ws.iter().map(|w| w.thickness).fold(0.0, f32::max);
            for c in joints(&ws) {
                let reach = c.iter().map(|p| c.iter().map(|q| (p[0] - q[0]).hypot(p[1] - q[1])).fold(0.0, f32::max)).fold(0.0, f32::max);
                assert!(reach <= 2.5 * t, "run {run}: {done:?} {c:?}");
            }
        }
    }
}

/// Steps of [`walls_dragged_at_random_stay_joined_and_closed`] replayed on `plan`: a corner
/// dragged (`None`) or the wall from `from` to `to` moved by the offset.
fn replay(prj: &mut Project, level: u64, steps: &[([f32; 2], [f32; 2], Option<f32>)]) {
    for &(from, to, off) in steps {
        match off {
            None => drop(move_anchor(prj, level, from, to)),
            Some(off) => {
                let ws = walls(prj, level);
                let same = |p: [f32; 2], q: [f32; 2]| (p[0] - q[0]).hypot(p[1] - q[1]) < 0.01;
                let w = ws.iter().find(|w| same(w.a, from) && same(w.b, to)).unwrap();
                drop(move_wall(prj, level, w.id, off));
            }
        }
    }
}

#[test]
fn an_end_at_a_corner_beside_a_short_wall_gets_no_long_piece() {
    // R15.1: the end of a wall at a corner with a short one reached into the wall beyond
    // it, which drew a long piece at a small angle there.
    let (mut prj, level) = random_plan(false);
    replay(&mut prj, level, &[([6000.0, 0.0], [6000.0, 3000.0], Some(-38.51366)), ([0.0, 5000.0], [1122.3672, 5444.905], None), ([2000.0, 5000.0], [1799.3021, 5891.9346], None), ([5961.487, 3019.2566], [1799.3021, 5891.9346], Some(-676.9191)), ([5961.487, 2196.7634], [4918.463, 797.0419], None), ([5961.4863, 0.0], [4918.463, 797.0419], Some(414.04062)), ([3864.8135, 2123.2952], [2707.991, 1299.066], None)]);
    let ws = walls(&prj, level);
    for c in joints(&ws) {
        let reach = c.iter().map(|p| c.iter().map(|q| (p[0] - q[0]).hypot(p[1] - q[1])).fold(0.0, f32::max)).fold(0.0, f32::max);
        assert!(reach <= 2.5 * 240.0, "{c:?} {ws:?}");
    }
}

#[test]
fn dragging_a_corner_joins_no_two_rooms() {
    // R15.1: an inner wall's end dragged off the outer wall it ended at made one room of
    // two (and a room a wall moved over went).
    let (mut prj, level) = random_plan(true);
    replay(&mut prj, level, &[([8000.0, 0.0], [6716.633, -329.11374], None), ([6716.633, -329.11374], [5633.783, -791.00757], None), ([0.0, 3000.0], [4000.0, 3000.0], Some(289.39462)), ([0.0, 0.0], [704.1462, 792.6017], None), ([4000.0, 2710.6055], [3568.0996, 1260.6172], None), ([5633.783, -791.00757], [6608.536, 307.57532], None), ([6608.536, 307.57532], [7913.8584, 1541.1415], None), ([7913.8584, 1541.1415], [8577.895, 2319.2065], None), ([4000.0, 1134.7898], [2777.724, 1431.2025], None), ([2777.724, 1431.2025], [2373.817, 1786.1866], None)]);
    let ws = walls(&prj, level);
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(lv.spaces.len(), 3, "{ws:?}");
    let areas: Vec<Vec<[f32; 2]>> = lv.spaces.iter().map(|s| area_at(&ws, s.seed.unwrap()).unwrap()).collect();
    for (i, s) in lv.spaces.iter().enumerate() {
        assert!(areas.iter().enumerate().all(|(k, a)| k == i || !crate::panel::inside_outline(a, s.seed.unwrap())), "{ws:?}");
    }
}

#[test]
fn an_anchor_added_to_a_wall_can_be_dragged_and_removed_again() {
    // R15.6: a point added on a wall parts it in two in line; dragged, it bends the wall;
    // removed, the wall is one again.
    let (mut prj, level) = random_plan(false);
    let before = walls(&prj, level).len();
    add_anchor(&mut prj, level, [3000.0, 10.0]).unwrap();
    assert_eq!(walls(&prj, level).len(), before + 1);
    assert!(anchors(&walls(&prj, level)).iter().any(|p| (p[0] - 3000.0).abs() < 0.5 && p[1].abs() < 0.5));
    move_anchor(&mut prj, level, [3000.0, 0.0], [3000.0, -500.0]).unwrap();
    let ws = walls(&prj, level);
    assert_eq!(ws.len(), before + 1, "kept bent: {ws:?}");
    assert_eq!(crate::panel::buildings::level_by_id(&prj.layout, level).unwrap().spaces.len(), 1);
    remove_anchor(&mut prj, level, [3000.0, -500.0]).unwrap();
    assert_eq!(walls(&prj, level).len(), before);
    assert!(add_anchor(&mut prj, level, [20.0, 0.0]).is_err(), "too near the end");
    assert!(add_anchor(&mut prj, level, [3000.0, 1000.0]).is_err(), "no wall there");
}

#[test]
fn a_wall_becomes_a_fence_and_back() {
    // R15.6: the kind of a drawn path is changed afterwards.
    let (mut prj, level) = random_plan(false);
    let id = walls(&prj, level)[0].id;
    wall_to_fence(&mut prj, level, id).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert!(lv.walls.iter().all(|w| w.id != id) && lv.fences.iter().any(|f| f.id == id));
    fence_to_wall(&mut prj, level, id, 240.0).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert!(lv.walls.iter().any(|w| w.id == id && w.thickness == 240.0) && lv.fences.is_empty());
    assert_eq!(lv.spaces.len(), 1);
}

#[test]
fn a_pillar_in_a_room_leaves_the_room() {
    // R15.8: a pillar (a square piece of wall) standing free in a room.
    let (mut prj, level) = random_plan(false);
    let id = crate::panel::walls::add_wall(&mut prj, level, [2850.0, 2000.0], [3150.0, 2000.0], 300.0).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert!(lv.walls.iter().any(|w| w.id == id));
    assert_eq!(lv.spaces.len(), 1);
    assert!(area_at(&lv.walls, lv.spaces[0].seed.unwrap()).is_ok());
    assert!(lv.walls.iter().filter(|w| w.id != id).count() == 5, "no wall merged with it");
}

/// A garden house as in the review of 10.12.: five walls, one slanted, a door and a wide
/// window in the slanted one.
fn garden_house() -> (Project, u64, Vec<u64>) {
    let mut prj = Project::default();
    let b = crate::panel::buildings::add_building(&mut prj, "+H2").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let pts = [[0.0, 0.0], [4760.0, 0.0], [4760.0, 2700.0], [3500.0, 3760.0], [0.0, 3760.0]];
    let ids: Vec<u64> = (0..5).map(|k| add_wall(&mut prj, level, pts[k], pts[(k + 1) % 5], 240.0).unwrap()).collect();
    add_space(&mut prj, level, "+GH", Some([2000.0, 2000.0]), None, false).unwrap();
    add_opening(&mut prj, level, ids[0], Opening::Door, Some(1500.0), None, None, Swing::LeftIn, true).unwrap();
    add_opening(&mut prj, level, ids[2], Opening::Window, Some(100.0), Some((1400.0, 2000.0)), Some(0.0), Swing::LeftIn, true).unwrap();
    (prj, level, ids)
}

#[test]
fn a_wall_beside_a_wide_window_moved_far_does_not_panic() {
    // R16.18: the window's stretch got narrower than the window, and a clamp with its
    // bounds the wrong way round brought the editor down.
    let (mut prj, level, ids) = garden_house();
    for (k, off) in [(1, -1671.8837), (3, -1367.3966), (4, -1733.576)] {
        let mut p = prj.clone();
        let _ = move_wall(&mut p, level, ids[k], off);
        let _ = move_wall(&mut p, level, ids[k], -off);
    }
    let _ = move_wall(&mut prj, level, ids[1], -3000.0);
}

#[test]
fn walls_edited_at_random_never_panic() {
    // R16.18: walls moved, corners dragged, added and removed, walls drawn across and
    // removed, at random: nothing panics.
    let runs: u64 = std::env::var("FUZZ_RUNS").ok().and_then(|v| v.parse().ok()).unwrap_or(40);
    let mut seed: u64 = std::env::var("FUZZ_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(7);
    let mut rnd = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f32) / (1u64 << 31) as f32
    };
    let mut found = 0;
    for run in 0..runs {
        let (mut prj, level, _) = garden_house();
        let mut done = Vec::new();
        for _ in 0..15 {
            let ws = walls(&prj, level);
            if ws.is_empty() { break; }
            let w = ws[(rnd() * ws.len() as f32) as usize % ws.len()].clone();
            let an = anchors(&ws);
            let r = rnd();
            let snapshot = prj.clone();
            let step = if r < 0.3 {
                let off = (rnd() - 0.5) * 4000.0;
                format!("move_wall {} {off}", w.id)
            } else if r < 0.6 && !an.is_empty() {
                let at = an[(rnd() * an.len() as f32) as usize % an.len()];
                let to = [at[0] + (rnd() - 0.5) * 5000.0, at[1] + (rnd() - 0.5) * 5000.0];
                format!("move_anchor {at:?} {to:?}")
            } else if r < 0.7 {
                let t = rnd();
                format!("add_anchor {:?}", [w.a[0] + (w.b[0] - w.a[0]) * t, w.a[1] + (w.b[1] - w.a[1]) * t])
            } else if r < 0.78 && !an.is_empty() {
                format!("remove_anchor {:?}", an[(rnd() * an.len() as f32) as usize % an.len()])
            } else if r < 0.9 {
                let a = [rnd() * 5000.0 - 200.0, rnd() * 4000.0 - 200.0];
                let z = [rnd() * 5000.0 - 200.0, rnd() * 4000.0 - 200.0];
                format!("add_wall {a:?} {z:?}")
            } else if r < 0.95 {
                format!("remove_wall {}", w.id)
            } else {
                format!("wall_to_fence {}", w.id)
            };
            done.push(step.clone());
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut p = snapshot.clone();
                let s: Vec<&str> = step.split(' ').collect();
                let num = |t: &str| t.trim_matches(|c| c == '[' || c == ']' || c == ',').parse::<f32>().unwrap();
                let pt = |i: usize| [num(s[i]), num(s[i + 1])];
                match s[0] {
                    "move_wall" => drop(move_wall(&mut p, level, s[1].parse().unwrap(), num(s[2]))),
                    "move_anchor" => drop(move_anchor(&mut p, level, pt(1), pt(3))),
                    "add_anchor" => drop(add_anchor(&mut p, level, pt(1))),
                    "remove_anchor" => drop(remove_anchor(&mut p, level, pt(1))),
                    "add_wall" => { if add_wall(&mut p, level, pt(1), pt(3), 115.0).is_ok() { let _ = close_areas(&mut p, level); } }
                    "remove_wall" => drop(set_wall(&mut p, level, s[1].parse().unwrap(), None, None, None, true)),
                    _ => drop(wall_to_fence(&mut p, level, s[1].parse().unwrap())),
                }
                let ws = walls(&p, level);
                let _ = joints(&ws);
                let _ = footprints(&ws);
                p
            }));
            match res {
                Ok(p) => prj = p,
                Err(e) => {
                    let msg = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                    eprintln!("panic in run {run}: {msg}\n  steps {done:?}");
                    found += 1;
                    break;
                }
            }
        }
    }
    assert_eq!(found, 0);
}

#[test]
fn every_area_closed_by_a_wall_drawn_across_is_a_room() {
    // R16.24: a wall drawn across a room sometimes made no new room on its far side.
    let mut seed: u64 = 99;
    let mut rnd = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f32) / (1u64 << 31) as f32
    };
    for run in 0..80 {
        let (mut prj, level, _) = garden_house();
        for _ in 0..2 {
            let ws = walls(&prj, level);
            let (i, j) = ((rnd() * ws.len() as f32) as usize % ws.len(), (rnd() * ws.len() as f32) as usize % ws.len());
            if i == j {
                continue;
            }
            let (s, t) = (0.15 + rnd() * 0.7, 0.15 + rnd() * 0.7);
            // Its ends anywhere on the walls, not only on their axes (where the pen catches them).
            let a = ws[i].at(ws[i].length() * s, (rnd() - 0.5) * ws[i].thickness);
            let b = ws[j].at(ws[j].length() * t, (rnd() - 0.5) * ws[j].thickness);
            if add_wall(&mut prj, level, a, b, 115.0).is_err() {
                continue;
            }
            if let Err(e) = close_areas(&mut prj, level) {
                let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
                panic!("run {run}: {e}\nwalls {:?}\nspaces {:?}", walls(&prj, level).iter().map(|w| (w.a, w.b, w.thickness)).collect::<Vec<_>>(), lv.spaces.iter().map(|s| (&s.name, &s.seed, &s.outline)).collect::<Vec<_>>());
            }
            let ws = walls(&prj, level);
            let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
            for w in &ws {
                for side in [1.0, -1.0] {
                    let q = w.at(w.length() / 2.0, side * (w.thickness / 2.0 + 60.0));
                    // (Slivers under 1 m² between walls nearly in line are no rooms.)
                    // (A sliver joined to a room by a gap at the end of a wall is part of it.)
                    let Ok(area) = area_at(&ws, q) else { continue };
                    if polygon_area(&area) >= 1.0e6 && !ws.iter().any(|o| o.contains(q, 0.0)) {
                        assert!(lv.spaces.iter().any(|s| crate::panel::inside_outline(&s.outline, q) || (polygon_area(&s.outline) - polygon_area(&area)).abs() < 1.0e3), "run {run}: {q:?} of {:?} in no room; walls {:?} {:?}", w, ws.iter().map(|w| (w.a, w.b, w.thickness)).collect::<Vec<_>>(), lv.spaces.iter().map(|s| &s.outline).collect::<Vec<_>>());
                    }
                }
            }
        }
    }
}


#[test]
fn the_corners_of_a_fence_are_dragged_with_both_pieces() {
    // R16.27: a garden fence could not be changed once drawn.
    let (mut prj, level, _) = room();
    add_fence(&mut prj, level, [-2000.0, -2000.0], [6000.0, -2000.0]).unwrap();
    add_fence(&mut prj, level, [6000.0, -2000.0], [6000.0, 5000.0]).unwrap();
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(fence_points(&lv.fences).len(), 3);
    assert_eq!(move_fence_point(&mut prj, level, [6000.0, -2000.0], [7000.0, -2500.0]).unwrap(), 2);
    let lv = crate::panel::buildings::level_by_id(&prj.layout, level).unwrap();
    assert_eq!(lv.fences[0].b, [7000.0, -2500.0]);
    assert_eq!(lv.fences[1].a, [7000.0, -2500.0]);
    // Not onto its other end.
    assert!(move_fence_point(&mut prj, level, [7000.0, -2500.0], [6010.0, 4990.0]).is_err());
    assert!(move_fence_point(&mut prj, level, [1.0, 2.0], [3.0, 4.0]).is_err());
}

#[test]
fn a_window_front_turns_upright_at_a_corner_dragged() {
    // R20.2 (video 1): the slanted window front of a garden house is turned to 90° by
    // dragging its corner; it gets shorter, its glass with it, and is not stopped.
    let mut prj = Project::default();
    let b = crate::panel::buildings::add_building(&mut prj, "+H2").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let pts = [[0.0, 0.0], [4000.0, 0.0], [4000.0, 2000.0], [2500.0, 3500.0], [0.0, 3500.0]];
    let ids: Vec<u64> = (0..5).map(|k| add_wall(&mut prj, level, pts[k], pts[(k + 1) % 5], 240.0).unwrap()).collect();
    add_space(&mut prj, level, "+GH", Some([2000.0, 1500.0]), None, false).unwrap();
    crate::panel::walls::set_wall_kind(&mut prj, level, ids[2], crate::panel::walls::WallKind::WindowFront, None).unwrap();
    move_anchor(&mut prj, level, [2500.0, 3500.0], [4000.0, 3500.0]).unwrap();
    let w = walls(&prj, level);
    let front = w.iter().find(|x| x.glass).expect("the window front");
    assert!(front.dir()[0].abs() < 0.01, "upright: {:?} {:?}", front.a, front.b);
    assert!((front.length() - 1500.0).abs() < 1.0, "{}", front.length());
    assert!(front.openings.iter().all(|o| o.at >= -0.5 && o.at + o.width <= front.length() + 0.5), "its glass fits: {:?}", front.openings);
}

#[test]
fn the_angle_at_a_corner_is_that_of_the_two_walls_meeting_there() {
    // A wall ending at the outer face of the other (the ends are not one point, R20.1).
    let t = 365.0;
    let top = BuildingWall { id: 1, a: [0.0, 0.0], b: [10000.0 + t / 2.0, 0.0], thickness: t, openings: Vec::new(), apart: false, facade: 0.0, bound: false, glass: false, fence: false };
    let side = BuildingWall { id: 2, a: [10000.0, -t / 2.0], b: [10000.0, 5000.0], thickness: t, ..top.clone() };
    let (c, t0, t1) = corner_angle(&[top.clone(), side.clone()], top.b).expect("two walls meet");
    assert!((c[0] - 10000.0).abs() < 0.5 && c[1].abs() < 0.5, "{c:?}");
    assert!(((t1 - t0).abs().to_degrees() - 90.0).abs() < 0.1, "{t0} {t1}");
    // From a point a little off the ends too (walls are trimmed to the faces after a drag).
    assert!(corner_angle(&[top.clone(), side.clone()], [top.b[0] - 120.0, top.b[1] + 60.0]).is_some());
    // Ends farther apart than joined (as after a drag): the two walls ending nearest still.
    let apart = BuildingWall { a: [10000.0, -t * 1.2], ..side.clone() };
    let (_, t0, t1) = corner_angle(&[top.clone(), apart], top.b).expect("the two nearest walls");
    assert!(((t1 - t0).abs().to_degrees() - 90.0).abs() < 0.1, "{t0} {t1}");
    // Turned: the side wall slanted, the angle follows.
    let slanted = BuildingWall { b: [10000.0 + 5000.0, 5000.0], ..side };
    let (_, t0, t1) = corner_angle(&[top.clone(), slanted], top.b).unwrap();
    let mut d = (t1 - t0).to_degrees().abs();
    if d > 180.0 {
        d = 360.0 - d;
    }
    // Back along the top wall and out at about 46 degrees: 134 degrees between them.
    let want = 180.0 - (5000.0f32 + t / 2.0).atan2(5000.0).to_degrees();
    assert!((d - want).abs() < 0.5, "{d} {want}");
    // A free end has none.
    assert!(corner_angle(std::slice::from_ref(&top), top.a).is_none());
}
