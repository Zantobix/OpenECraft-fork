use super::*;

fn part(n: &str) -> Part {
    crate::default_catalog().into_iter().find(|p| p.number == n).unwrap_or_else(|| panic!("{n}"))
}

#[test]
fn a_part_is_shown_on_the_rail_in_the_flush_box_or_on_the_wall_it_is_mounted_on() {
    assert_eq!(reference(&part("GEN.SOCKET-F-UP")), Some(Reference::FlushBox));
    assert_eq!(reference(&part("GEN.SOCKET-F-AP")), Some(Reference::Wall));
    assert_eq!(reference(&part("GEN.SOCKET-F-IP55-AP")), Some(Reference::Wall));
    assert_eq!(reference(&part("GEN.MCB-1P-B16")), Some(Reference::Rail));
}

#[test]
fn the_rail_lies_where_the_panel_layout_seats_the_device_and_the_origin_is_marked() {
    let p = part("GEN.MCB-1P-B16");
    let mesh = p.model_3d.clone().unwrap();
    let m = with_reference(&p, &mesh, Reference::Rail);
    let rail: Vec<[f32; 3]> = m.triangles.iter().zip(&m.colors).filter(|(_, c)| **c == RAIL).flat_map(|(t, _)| t.iter().map(|&i| m.vertices[i as usize])).collect();
    let (ymin, ymax) = rail.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v[1]), b.max(v[1])));
    let (zmin, zmax) = rail.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v[2]), b.max(v[2])));
    let ([_, y0, _], [_, y1, _]) = mesh.bounds();
    let mount = p.effective_rail_mount();
    assert!(((ymin + ymax) / 2.0 - ((y0 + y1) / 2.0 - mount.center_offset)).abs() < 0.01);
    assert!((ymax - ymin - 35.0).abs() < 0.01 && (zmax - zmin - 7.5).abs() < 0.01);
    assert!((zmax - mount.clip_on).abs() < 0.01);
    for c in AXES {
        assert!(m.colors.contains(&c));
    }
    // The model itself is kept.
    assert_eq!(&m.vertices[..mesh.vertices.len()], &mesh.vertices[..]);
}

#[test]
fn a_double_socket_outlet_sits_on_two_flush_boxes_behind_the_wall() {
    let p = part("GEN.SOCKET-F-2X-UP");
    let mesh = p.model_3d.clone().unwrap();
    let m = with_reference(&p, &mesh, Reference::FlushBox);
    // Only what the reference adds: the model of the part has a flush box of its own as a
    // body of the device (review R37.16).
    let n = mesh.triangles.len();
    let boxes: Vec<[f32; 3]> = m.triangles[n..].iter().zip(&m.colors[n..]).filter(|(_, c)| **c == FLUSH_BOX).flat_map(|(t, _)| t.iter().map(|&i| m.vertices[i as usize])).collect();
    assert!(!boxes.is_empty());
    assert!(boxes.iter().all(|v| v[2] <= 0.0 && v[2] >= -45.0));
    // Two boxes 71 mm apart: some of their points left, some right of the middle.
    let mid = p.width / 2.0;
    assert!(boxes.iter().any(|v| v[0] < mid - 30.0) && boxes.iter().any(|v| v[0] > mid + 30.0));
    let wall = with_reference(&p, &mesh, Reference::Wall);
    assert!(wall.colors.contains(&WALL) && !wall.colors[n..].contains(&FLUSH_BOX));
}

#[test]
fn the_reference_can_leave_out_its_flush_boxes_and_axes() {
    // R34.15 / R34.20: a model with a flush box of its own, the axes drawn by the view.
    let p = part("GEN.SOCKET-F-2X-UP");
    let mesh = p.model_3d.clone().unwrap();
    let m = with_reference_drawn(&p, &mesh, Reference::FlushBox, false, false);
    assert!(m.colors.contains(&WALL));
    assert!(!m.colors[mesh.triangles.len()..].contains(&FLUSH_BOX));
    assert!(AXES.iter().all(|c| !m.colors.contains(c)));
}

#[test]
fn the_wall_round_a_small_model_is_small() {
    // Review R41.17: a first body of 10 mm stood on 130 mm of wall 20 mm thick.
    assert_eq!(wall_around(80.0), (60.0, 20.0));
    assert_eq!(wall_around(10.0), (7.5, 2.5));
    let mut cube = Mesh3d::default();
    cube.add_box([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
    let drawn = with_reference_drawn(&Part::default(), &cube, Reference::Wall, false, false);
    let (lo, hi) = drawn.bounds();
    assert!(hi[0] - lo[0] < 30.0, "{lo:?} {hi:?}");
    assert!(lo[2] > -3.0);
}
