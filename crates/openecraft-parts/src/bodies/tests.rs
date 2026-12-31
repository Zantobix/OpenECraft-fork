use super::*;

fn values(pairs: &[(&str, f32)]) -> Values {
    pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

fn body(shape: Shape) -> Body {
    Body { name: String::new(), id: String::new(), hidden: false, shape, at: [0.0; 3], color: white(), when: Vec::new(), join: Join::Union, repeat: String::new(), shift: String::new(), grow: String::new(), step: [0.0; 3], raise: String::new(), changes: Vec::new(), steps: Default::default(), group: String::new(), rules: Vec::new(), old_cuts: None, old_cut_list: Vec::new(), uncut: false }
}

fn x_extent(m: &Mesh3d) -> (f32, f32) {
    m.vertices.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v[0]), hi.max(v[0])))
}

#[test]
fn conditions_and_numbers_read_the_values() {
    let v = values(&[("count", 3.0), ("usb", 1.0), ("surface", 1.0)]);
    let w = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(holds(&w(&["usb", "!lid", "count>1", "count=3", "count<4"]), &v));
    assert!(!holds(&w(&["lid"]), &v));
    assert!(holds(&w(&["lid|usb"]), &v));
    assert!(!holds(&w(&["count>3"]), &v));
    assert_eq!(number("count-1", &v), 2.0);
    assert_eq!(number("count+spd-1", &v), 2.0);
    assert_eq!(number("28*surface", &v), 28.0);
    assert_eq!(number("", &v), 0.0);
}

#[test]
fn a_body_is_repeated_per_count_and_a_frame_grows_with_it() {
    let mut outlet = body(Shape::Box { size: [10.0, 10.0, 1.0] });
    outlet.repeat = "count".into();
    outlet.step = [20.0, 0.0, 0.0];
    let mut frame = body(Shape::Box { size: [15.0, 15.0, 1.0] });
    frame.grow = "count-1".into();
    frame.step = [20.0, 0.0, 0.0];
    for n in 1..=4 {
        let v = values(&[("count", n as f32)]);
        let m = mesh(std::slice::from_ref(&outlet), &v);
        assert_eq!(m.triangles.len(), 12 * n, "one box per outlet");
        assert_eq!(x_extent(&m), (0.0, 10.0 + 20.0 * (n - 1) as f32));
        assert_eq!(x_extent(&mesh(std::slice::from_ref(&frame), &v)), (0.0, 15.0 + 20.0 * (n - 1) as f32));
    }
}

#[test]
fn a_body_is_there_under_its_condition_and_coloured_by_it() {
    let mut lid = body(Shape::Box { size: [1.0; 3] });
    lid.when = vec!["ip44|ip55".into()];
    lid.changes = vec![BodyChange { when: vec!["ip55".into()], color: Some([1, 2, 3]), ..Default::default() }];
    assert!(mesh(std::slice::from_ref(&lid), &values(&[])).triangles.is_empty());
    assert_eq!(mesh(std::slice::from_ref(&lid), &values(&[("ip44", 1.0)])).colors[0], white());
    assert_eq!(mesh(std::slice::from_ref(&lid), &values(&[("ip55", 1.0)])).colors[0], [1, 2, 3]);
}

#[test]
fn a_box_cuts_and_clips_the_boxes_before_it() {
    let block = body(Shape::Box { size: [10.0, 10.0, 10.0] });
    let mut hole = body(Shape::Box { size: [2.0, 2.0, 20.0] });
    hole.at = [4.0, 4.0, -5.0];
    hole.join = Join::Difference;
    let cut = pieces(&[block.clone(), hole.clone()], &Values::new());
    assert_eq!(cut.len(), 4, "a hole through the block leaves four boxes");
    let volume: f32 = cut.iter().map(|(p, _)| if let Piece::Box { min, max, .. } = p { (0..3).map(|i| max[i] - min[i]).product() } else { 0.0 }).sum();
    assert!((volume - (1000.0 - 40.0)).abs() < 1e-3, "{volume}");
    hole.join = Join::Intersection;
    let kept = pieces(&[block, hole], &Values::new());
    assert_eq!(kept.len(), 1);
    assert!(matches!(kept[0].0, Piece::Box { min: [4.0, 4.0, 0.0], max: [6.0, 6.0, 10.0], .. }));
}

#[test]
fn bodies_are_read_from_json_with_their_defaults() {
    let b = from_json(r#"[{"shape": "cylinder", "r": 2, "len": 3}, {"shape": "extrusion", "outline": [[0,0],[4,0],[0,4]], "depth": 1, "when": ["usb"]}]"#).unwrap();
    assert_eq!(b[0].shape, Shape::Cylinder { r: 2.0, len: 3.0, axis: 2 });
    assert_eq!(b[0].color, white());
    let m = mesh(&b, &values(&[("usb", 1.0)]));
    assert!(m.triangles.len() > 8 && m.colors.len() == m.triangles.len());
    let f = front(&b, &values(&[("usb", 1.0)]), 10.0, 10.0);
    assert!(matches!(f.prims[0], Prim2d::Circle { r: 2.0, .. }));
    assert!(matches!(&f.prims[1], Prim2d::Polyline { pts, closed: true, .. } if pts.len() == 3));
}

/// Review R31.2: the socket outlets are data – one frame growing with the outlets and
/// the surge protection module, an insert per outlet, a lid with IP44 and IP55, the
/// earth pin of type E, a housing when surface-mounted.
#[test]
fn the_socket_outlet_is_built_from_its_bodies() {
    let b = socket_outlet();
    let with = |pairs: &[(&str, f32)]| mesh(b, &values(pairs));
    let one = with(&[("count", 1.0)]);
    let four = with(&[("count", 4.0)]);
    assert_eq!(x_extent(&one), (0.0, 80.0));
    assert_eq!(x_extent(&four), (0.0, 80.0 + 3.0 * 71.0));
    assert_eq!(x_extent(&with(&[("count", 2.0), ("spd", 1.0)])), (0.0, 80.0 + 2.0 * 71.0), "the module takes a position of its own");
    let depth = |m: &Mesh3d| m.vertices.iter().map(|v| v[2]).fold(0.0f32, f32::max);
    assert!(depth(&with(&[("count", 1.0), ("ip44", 1.0)])) > depth(&one), "the lid stands out");
    assert!(depth(&with(&[("count", 1.0), ("surface", 1.0)])) >= depth(&one) + 28.0, "in front of the housing");
    assert_ne!(with(&[("count", 1.0), ("pin", 1.0)]), one, "type E has its earth pin");
    let grey = with(&[("count", 1.0), ("ip55", 1.0)]);
    assert!(grey.colors.contains(&[142, 143, 144]));
    assert!(front(b, &values(&[("count", 2.0)]), 151.0, 80.0).prims.iter().filter(|p| matches!(p, Prim2d::Circle { .. })).count() >= 2);
}

#[test]
fn the_models_of_a_part_are_its_bodies_with_the_front_scaled_to_its_size() {
    let b = from_json(r#"[{"shape":"box","size":[10,20,5]}]"#).unwrap();
    let (front, mesh) = part_model(&b, &Values::new(), [40.0, 40.0, 5.0]);
    assert_eq!((front.width, front.height), (40.0, 40.0));
    assert!(matches!(front.prims[..], [Prim2d::Rect { max, .. }] if (max[0] - 40.0).abs() < 1e-3 && (max[1] - 40.0).abs() < 1e-3));
    assert!(mesh.vertices.iter().all(|v| v[0] <= 10.0 + 1e-3));
    assert_eq!(Body::new(Shape::Box { size: [1.0; 3] }), from_json(r#"[{"shape":"box","size":[1,1,1]}]"#).unwrap()[0]);
}

fn volume_of(made: &[Made]) -> f32 {
    made.iter().map(|(p, _)| p.solid().0.volume()).sum()
}

/// The area of a regular polygon of `SIDES` sides around a circle of `r` (a cylinder as cut).
fn prism_area(r: f32) -> f32 {
    let n = SIDES as f32;
    n / 2.0 * r * r * (std::f32::consts::TAU / n).sin()
}

#[test]
fn a_cylinder_cuts_a_box_exactly() {
    let block = body(Shape::Box { size: [10.0, 10.0, 4.0] });
    let mut hole = body(Shape::Cylinder { r: 2.0, len: 10.0, axis: 2 });
    hole.at = [5.0, 5.0, -3.0];
    hole.join = Join::Difference;
    let cut = pieces(&[block.clone(), hole.clone()], &Values::new());
    let expected = 400.0 - prism_area(2.0) * 4.0;
    assert!((volume_of(&cut) - expected).abs() < 1e-2, "{} != {expected}", volume_of(&cut));
    assert!(cut.iter().all(|(p, _)| matches!(p, Piece::Solid(..))));
    // The mesh holds the pieces, painted in the colour of the block.
    let m = mesh(&[block.clone(), hole.clone()], &Values::new());
    assert!(!m.triangles.is_empty() && m.colors.iter().all(|c| *c == white()));
    // Seen from the front: the outer square and the hole, no seams between the pieces.
    let f = front(&[block.clone(), hole.clone()], &Values::new(), 10.0, 10.0);
    let length: f32 = f.prims.iter().map(|q| match q { Prim2d::Polyline { pts, .. } => ((pts[1][0] - pts[0][0]).powi(2) + (pts[1][1] - pts[0][1]).powi(2)).sqrt(), _ => 0.0 }).sum();
    let around = SIDES as f32 * 2.0 * 2.0 * (std::f32::consts::PI / SIDES as f32).sin();
    assert!((length - (40.0 + around)).abs() < 1e-2, "{length}");

    hole.join = Join::Intersection;
    let kept = pieces(&[block, hole], &Values::new());
    assert!((volume_of(&kept) - prism_area(2.0) * 4.0).abs() < 1e-2);
}

#[test]
fn a_box_cuts_a_cylinder_and_an_outline_exactly() {
    let disc = body(Shape::Cylinder { r: 5.0, len: 2.0, axis: 2 });
    let mut half = body(Shape::Box { size: [10.0, 10.0, 10.0] });
    half.at = [0.0, -5.0, -1.0];
    half.join = Join::Difference;
    let cut = pieces(&[disc, half.clone()], &Values::new());
    assert!((volume_of(&cut) - prism_area(5.0) * 2.0 / 2.0).abs() < 1e-2, "half of the disc is left");

    let mut wedge = body(Shape::Extrusion { outline: vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]], depth: 2.0 });
    wedge.at = [-5.0, -5.0, 0.0];
    let kept = pieces(&[wedge, Body { join: Join::Intersection, ..half }], &Values::new());
    // The triangle (area 50) right of x = 0: a triangle of 5 by 5.
    assert!((volume_of(&kept) - 12.5 * 2.0).abs() < 1e-2, "{}", volume_of(&kept));
}

#[test]
fn a_cut_apart_from_a_body_leaves_it_as_it_is() {
    let disc = body(Shape::Cylinder { r: 1.0, len: 1.0, axis: 2 });
    let mut far = body(Shape::Box { size: [1.0; 3] });
    far.at = [10.0, 10.0, 0.0];
    far.join = Join::Difference;
    let cut = pieces(&[disc.clone(), far.clone()], &Values::new());
    assert_eq!(cut.len(), 1);
    assert!(matches!(cut[0].0, Piece::Other(..)) && cut[0].1.is_some(), "drawn as before, a circle in front");
    far.join = Join::Intersection;
    assert!(pieces(&[disc, far], &Values::new()).is_empty());
}

#[test]
fn a_ray_picks_the_nearest_body_also_through_a_cut() {
    // R33.8: a click in the 3D view chooses the body under the pointer; review R51.24: a
    // click through a hole chooses the body behind it; R51.22: the body that cuts away is
    // met while it is chosen.
    let back = Body { at: [0.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [10.0, 10.0, 10.0] }) };
    let front = Body { at: [0.0, 0.0, 10.0], ..Body::new(Shape::Box { size: [10.0, 10.0, 5.0] }) };
    let hole = Body { at: [6.0, 6.0, 10.0], join: Join::Difference, ..Body::new(Shape::Box { size: [3.0, 3.0, 6.0] }) };
    let recess = Body { at: [1.0, 1.0, 13.0], join: Join::Difference, ..Body::new(Shape::Box { size: [3.0, 3.0, 3.0] }) };
    let bodies = [back.clone(), front, hole, recess];
    let (i, at) = pick(&bodies, &Values::new(), [5.0, 5.0, 100.0], [0.0, 0.0, -1.0]).unwrap();
    assert_eq!(i, 1, "the nearest one");
    assert!((at[2] - 15.0).abs() < 1e-3);
    let (i, at) = pick(&bodies, &Values::new(), [7.5, 7.5, 100.0], [0.0, 0.0, -1.0]).unwrap();
    assert_eq!(i, 0, "through the hole the body behind it");
    assert!((at[2] - 10.0).abs() < 1e-3);
    assert_eq!(pick(&bodies, &Values::new(), [2.5, 2.5, 100.0], [0.0, 0.0, -1.0]).map(|(i, _)| i), Some(1), "the floor of a recess is of the body cut");
    assert_eq!(pick_with(&bodies, &Values::new(), [7.5, 7.5, 100.0], [0.0, 0.0, -1.0], Some(2)).map(|(i, _)| i), Some(2), "the hole chosen is met");
    assert_eq!(pick(&bodies, &Values::new(), [50.0, 50.0, 100.0], [0.0, 0.0, -1.0]), None);
    // The one chosen is drawn in another colour.
    let h = highlighted(&bodies, 0, [255, 0, 0]);
    assert_eq!((h[0].color, h[1].color), ([255, 0, 0], bodies[1].color));
}

#[test]
fn a_click_meets_the_body_whose_drawn_face_it_meets() {
    // Review R56.2 (R55.1 still seen): a body cut away entirely, whose own front lay between
    // the face of the body behind and the floor of the recess, took the click: the bodies were
    // met alone (uncut) and the one met last before the face won. A click meets the face that
    // is drawn, of the body it belongs to (the same pieces as the picture).
    let plate = Body { at: [-20.0, -20.0, 0.0], ..Body::new(Shape::Box { size: [40.0, 40.0, 10.0] }) };
    let gone = Body { at: [0.0, 0.0, 7.0], ..Body::new(Shape::Cylinder { r: 3.0, len: 1.0, axis: 2 }) };
    let recess = Body { at: [0.0, 0.0, 6.0], join: Join::Difference, ..Body::new(Shape::Cylinder { r: 5.0, len: 20.0, axis: 2 }) };
    let bodies = [plate, gone, recess];
    let (i, at) = pick(&bodies, &Values::new(), [0.0, 0.0, 100.0], [0.0, 0.0, -1.0]).unwrap();
    assert_eq!(i, 0, "the floor of the recess is of the plate, not of the body cut away");
    assert!((at[2] - 6.0).abs() < 1e-3);
    // The wall of the recess too.
    assert_eq!(pick(&bodies, &Values::new(), [4.9, 0.0, 100.0], [0.05, 0.0, -1.0]).map(|(i, _)| i), Some(0));
}

#[test]
fn a_click_snaps_to_corners_edge_middles_and_face_middles() {
    // R34.1: the points of a box: 8 corners, 12 middles of edges, 6 middles of faces.
    let b = Body::new(Shape::Box { size: [10.0, 20.0, 4.0] });
    let pts = snap_points(std::slice::from_ref(&b), &Values::new());
    assert_eq!(pts.len(), 26);
    let has = |q: [f32; 3]| pts.iter().any(|(p, i)| *i == 0 && (0..3).all(|k| (p[k] - q[k]).abs() < 1e-4));
    assert!(has([0.0, 0.0, 0.0]) && has([10.0, 20.0, 4.0]), "corners");
    assert!(has([5.0, 0.0, 0.0]), "middle of an edge");
    assert!(has([5.0, 10.0, 4.0]), "middle of the front face");
    // A body cut away gives no points; one repeated gives those of each copy.
    let mut cut = b.clone();
    cut.join = Join::Difference;
    assert!(snap_points(&[cut], &Values::new()).is_empty());
    let mut rep = b;
    (rep.repeat, rep.step) = ("count".into(), [20.0, 0.0, 0.0]);
    assert_eq!(snap_points(&[rep], &values(&[("count", 2.0)])).len(), 52);
}

#[test]
fn a_step_can_be_the_size_of_the_body() {
    // R34.11: `width` puts the copies side by side whatever the size.
    let mut b = Body::new(Shape::Box { size: [12.0, 5.0, 3.0] });
    b.repeat = "count".into();
    b.steps = ["width".into(), String::new(), "depth".into()];
    assert_eq!(b.step_for(&Values::new()), [12.0, 0.0, 3.0]);
    let m = mesh(&[b], &values(&[("count", 3.0)]));
    assert_eq!(x_extent(&m), (0.0, 36.0));
    let c = Body::new(Shape::Cylinder { r: 4.0, len: 2.0, axis: 2 });
    assert_eq!(c.size(), [8.0, 8.0, 2.0]);
}

#[test]
fn a_negative_size_reaches_the_other_way() {
    // R34.14: drawn, not lost; the editor does not let it be typed.
    let b = Body { at: [10.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [-4.0, 2.0, 2.0] }) };
    let m = mesh(&[b], &Values::new());
    assert_eq!(m.triangles.len(), 12);
    assert_eq!(x_extent(&m), (6.0, 10.0));
}

#[test]
fn conditions_and_numbers_are_checked_with_their_names() {
    // R34.10: unknown names and terms that cannot be read are told.
    let known = ["usb", "surface"];
    let w = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(check_condition(&w(&["usb", "!surface", "count>1", "usb|surface", "count<=3"]), &known).is_empty());
    assert_eq!(check_condition(&w(&["lid"]), &known), vec![Problem::Unknown("lid".into())]);
    assert_eq!(check_condition(&w(&["count>"]), &known), vec![Problem::Unreadable("count>".into())]);
    assert_eq!(check_condition(&w(&["!count>1"]), &known), vec![Problem::Unreadable("!count>1".into())]);
    assert!(check_number("count-1", &known).is_empty());
    assert!(check_number("28*surface+width", &known).is_empty());
    assert!(check_number("-count", &known).is_empty());
    assert_eq!(check_number("count+spd", &known), vec![Problem::Unknown("spd".into())]);
    assert_eq!(check_number("count-", &known), vec![Problem::Unreadable("count-".into())]);
    assert_eq!(check_number("2**count", &known), vec![Problem::Unreadable("2**count".into())]);
}

#[test]
fn the_flush_box_is_a_body_of_the_device_like_any_other() {
    // Review R37.16: the flush box (and the surface housing) belongs to the device: it is in
    // its model, the place in the wall follows from the zero point alone; seen from the
    // front it lies behind the face of the wall and is left out of the front view.
    let all = socket_outlet();
    let flush = values(&[("count", 1.0)]);
    let (front_view, device) = part_model(all, &flush, [80.0, 80.0, 40.0]);
    assert!(device.vertices.iter().any(|v| v[2] < -40.0), "the box is part of the model");
    assert!(!front_view.prims.iter().any(|q| matches!(q, Prim2d::Circle { r, .. } if *r > 29.0)), "the box is not seen from the front");
    // Surface-mounted there is no flush box: the family draws none.
    assert!(mesh(all, &values(&[("count", 1.0), ("surface", 1.0)])).vertices.iter().all(|v| v[2] >= -1e-3));
    // Files saved with the earlier flag are read as before.
    let old: Body = serde_json::from_str(r#"{"name": "Flush box", "shape": "cylinder", "r": 30, "len": 45, "axis": 2, "at": [40, 40, -45], "mounting": true}"#).unwrap();
    assert_eq!(old.name, "Flush box");
}

#[test]
fn type_e_and_type_f_differ_in_the_earth_pin_and_the_clips() {
    // R34.17: an earth pin standing out of the well (type E) instead of two earthing
    // clips (type F), large enough to be seen in the pictures.
    let all = socket_outlet();
    let reach = |v: &Values| mesh(all, v).vertices.iter().fold(f32::MIN, |m, q| m.max(q[2]));
    let f = values(&[("count", 1.0)]);
    let e = values(&[("count", 1.0), ("pin", 1.0)]);
    assert!(reach(&e) > reach(&f) + 2.0, "the pin stands out: {} / {}", reach(&e), reach(&f));
    let pin = all.iter().find(|b| b.name == "Earth pin").unwrap();
    assert!(pin.size()[0] >= 4.0 && pin.size()[2] >= 5.0, "{:?}", pin.size());
}

#[test]
fn pieces_side_by_side_are_one_piece_wide_apart() {
    // Review R35.11: instead of a step of its own, the pieces are put side by side: the
    // step along x is the width of one piece of the device (its housing: the flush box
    // inside it does not widen it).
    let mut frame = body(Shape::Box { size: [80.0, 80.0, 2.0] });
    frame.grow = "count-1".into();
    let mut insert = body(Shape::Box { size: [50.0, 50.0, 1.0] });
    insert.at = [15.0, 15.0, 2.0];
    insert.repeat = "count".into();
    let mut boxed = body(Shape::Cylinder { r: 30.0, len: 45.0, axis: 2 });
    boxed.at = [40.0, 40.0, -45.0];
    boxed.repeat = "count".into();
    let mut list = vec![frame, insert, boxed];
    for b in &mut list {
        b.steps = [PIECE.into(), String::new(), String::new()];
        assert!(b.side_by_side());
    }
    let one = piece_size(&list, &values(&[]));
    assert_eq!(one[0], 80.0, "the frame, not the flush box");
    // Review R47.13: a module a value adds beside the frame does not widen the step.
    let mut spd = body(Shape::Box { size: [20.0, 80.0, 2.0] });
    spd.at = [80.0, 0.0, 0.0];
    spd.when = vec!["spd".into()];
    let with_spd: Vec<Body> = list.iter().cloned().chain([spd]).collect();
    assert_eq!(piece_size(&with_spd, &values(&[("spd", 1.0)]))[0], 80.0);
    let m = mesh(&list, &values(&[("count", 3.0)]));
    let (lo, hi) = m.bounds();
    assert_eq!(hi[0] - lo[0], 240.0, "three frames side by side");
    assert!(check_number("piece", &[]).is_empty());
    let mut alone = list[1].clone();
    alone.steps = Default::default();
    assert!(!alone.side_by_side());
}

#[test]
fn the_colours_under_a_condition_of_files_written_before_are_changes_by_the_value() {
    // Review R38.13: `recolor` was a field no one could see; it is read as the change the
    // value makes, written as such, and shown and edited with the value.
    let old = r#"{"shape": "box", "size": [1, 1, 1], "recolor": [{"when": ["ip55"], "color": [1, 2, 3]}]}"#;
    let b: Body = serde_json::from_str(old).unwrap();
    assert_eq!(b.change_by("ip55").and_then(|c| c.color), Some([1, 2, 3]));
    assert_eq!(b.change_by("ip44"), None);
    let saved = serde_json::to_string(&b).unwrap();
    assert!(saved.contains("\"changes\"") && !saved.contains("recolor"), "{saved}");
    assert_eq!(b.color_in(&values(&[("ip55", 1.0)])), [1, 2, 3]);
    assert_eq!(b.color_in(&values(&[])), white());
}

#[test]
fn a_body_taken_over_changed_while_a_value_is_edited_is_changed_by_that_value() {
    // Review R39.5, R39.9: a colour, a place or a size set while value ip55 is edited is a
    // change of the body by ip55, as a user makes it; nothing left over when it is undone.
    let mut lid = body(Shape::Box { size: [10.0, 10.0, 2.0] });
    let mut edited = lid.changed_by_value("ip55");
    edited.color = [1, 2, 3];
    edited.at = [0.0, 0.0, 5.0];
    edited.set_size([10.0, 10.0, 4.0]);
    lid.set_change_by("ip55", &edited);
    let ch = lid.change_by("ip55").unwrap();
    assert_eq!((ch.color, ch.at, ch.size), (Some([1, 2, 3]), Some([0.0, 0.0, 5.0]), Some([10.0, 10.0, 4.0])));
    let with = lid.applied(&values(&[("ip55", 1.0)]));
    assert_eq!((with.color, with.at, with.size()), ([1, 2, 3], [0.0, 0.0, 5.0], [10.0, 10.0, 4.0]));
    assert!(with.changes.is_empty());
    assert_eq!(lid.applied(&values(&[])).size(), [10.0, 10.0, 2.0]);
    let m = mesh(std::slice::from_ref(&lid), &values(&[("ip55", 1.0)]));
    assert_eq!((m.colors[0], m.bounds().1[2]), ([1, 2, 3], 9.0));
    // Back as it was: the change goes.
    lid.set_change_by("ip55", &lid.clone());
    assert!(lid.changes.is_empty());
    // A cylinder takes the size across as its diameter, along its axis as its length.
    let mut c = body(Shape::Cylinder { r: 2.0, len: 3.0, axis: 2 });
    c.set_size([8.0, 8.0, 6.0]);
    assert_eq!(c.size(), [8.0, 8.0, 6.0]);
}

#[test]
fn the_surge_protection_module_of_the_socket_outlet_has_a_flush_box_too() {
    // Review R41.8: the frame grows by the module (count+spd), the flush boxes were only
    // one per outlet (count): the module sat on the wall without a box behind it.
    let flush = socket_outlet().iter().find(|b| b.name == "Flush box").unwrap();
    let values = Values::from([("count".to_string(), 1.0), ("spd".to_string(), 1.0)]);
    assert_eq!(number(&flush.repeat, &values), 2.0);
    let one = Values::from([("count".to_string(), 2.0)]);
    assert_eq!(number(&flush.repeat, &one), 2.0);
}

#[test]
fn a_pyramid_has_its_tip_above_the_middle_of_its_base() {
    // Review R48.17: a pyramid as a shape of its own, in 3D, in the front view and in JSON.
    let mut b = Body::new(Shape::Pyramid { size: [20.0, 10.0, 6.0] });
    b.at = [1.0, 2.0, 0.0];
    let m = mesh(std::slice::from_ref(&b), &Values::new());
    let (lo, hi) = m.bounds();
    assert_eq!((lo, hi), ([1.0, 2.0, 0.0], [21.0, 12.0, 6.0]));
    assert!(m.vertices.contains(&[11.0, 7.0, 6.0]), "the tip");
    assert_eq!(b.size(), [20.0, 10.0, 6.0]);
    let f = front(std::slice::from_ref(&b), &Values::new(), 30.0, 20.0);
    assert_eq!(f.prims.len(), 5, "the base and four edges to the tip");
    let json = serde_json::to_string(&b.shape).unwrap();
    assert!(json.contains("\"pyramid\""), "{json}");
    // Cut out of a box it leaves a hollow.
    let mut cut = b.clone();
    cut.join = Join::Difference;
    let block = Body::new(Shape::Box { size: [30.0, 20.0, 4.0] });
    assert!(!mesh(&[block, cut], &Values::new()).vertices.is_empty());
}

#[test]
fn rules_set_the_join_the_axis_the_way_it_repeats_and_its_step() {
    // Review R50.7: every setting of a body with "when".
    use crate::rules::{self as r, Rule};
    let mut b = body(Shape::Cylinder { r: 2.0, len: 4.0, axis: 2 });
    b.repeat = "count".into();
    b.step = [10.0, 0.0, 0.0];
    b.rules = vec![
        Rule::new(r::JOIN, "usb", "difference"),
        Rule::new(r::AXIS, "usb", "0"),
        Rule::new(r::MODE, "usb", "grows"),
        Rule::new(r::REPEAT, "usb", "count+1"),
        Rule::new(r::STEP, "usb", "; 5;"),
    ];
    let off = b.applied(&Values::from([("usb".to_string(), 0.0)]));
    assert_eq!((off.join, off.mode(), off.repeat.as_str(), off.step), (Join::Union, "piece", "count", [10.0, 0.0, 0.0]));
    let on = b.applied(&Values::from([("usb".to_string(), 1.0)]));
    assert_eq!(on.join, Join::Difference);
    assert!(matches!(on.shape, Shape::Cylinder { axis: 0, .. }));
    assert_eq!((on.mode(), on.grow.as_str(), on.repeat.as_str()), ("grows", "count+1", ""));
    assert_eq!(on.step, [10.0, 5.0, 0.0]);
    let mut once = b.clone();
    once.set_mode("once");
    assert_eq!(once.mode(), "once");
    once.set_mode("after");
    assert_eq!(once.shift, "count");
}

#[test]
fn a_rule_may_use_the_size_of_the_body_and_of_one_piece_instead_of_a_number() {
    // Review R51.9: `width`, `height`, `depth` and `piece` as values of a rule.
    use crate::rules::{self as r, Rule};
    let mut b = body(Shape::Box { size: [20.0, 10.0, 4.0] });
    b.repeat = "count".into();
    b.rules = vec![Rule::new(r::AT, "", "-width / 2; ;"), Rule::new(r::SIZE, "usb", ";; depth * 2"), Rule::new(r::STEP, "", "piece; ;")];
    let v = Values::from([("usb".to_string(), 1.0), ("count".to_string(), 2.0)]);
    let on = b.applied(&v);
    assert_eq!(on.at[0], -10.0);
    assert_eq!(on.size()[2], 8.0);
    assert_eq!(on.steps[0], "piece");
    assert_eq!(on.step_in(&v, [25.0, 0.0, 0.0])[0], 25.0, "the size of one piece where the copies are made");
}

fn volume_of_box_pieces(p: &[Made]) -> f32 {
    p.iter().map(|(p, _)| if let Piece::Box { min, max, .. } = p { (0..3).map(|i| max[i] - min[i]).product() } else { 0.0 }).sum()
}

#[test]
fn a_cut_takes_from_the_bodies_before_it_and_spares_the_uncut() {
    // B7.3 (review R53.13): the order alone decides; what lies after the cut stays whole.
    let mut hole = body(Shape::Box { size: [2.0, 2.0, 20.0] });
    hole.at = [4.0, 4.0, -5.0];
    hole.join = Join::Difference;
    let block = body(Shape::Box { size: [10.0, 10.0, 10.0] });
    assert!((volume_of_box_pieces(&pieces(&[hole.clone(), block.clone()], &Values::new())) - 1000.0).abs() < 1e-3);
    assert!((volume_of_box_pieces(&pieces(&[block.clone(), hole.clone()], &Values::new())) - 960.0).abs() < 1e-3);
    let mut insert = block.clone();
    insert.uncut = true;
    assert!((volume_of_box_pieces(&pieces(&[insert.clone(), hole.clone()], &Values::new())) - 1000.0).abs() < 1e-3);
    // The rule "uncut" sets it too.
    let mut ruled = block.clone();
    ruled.rules.push(crate::rules::Rule { field: crate::rules::UNCUT.into(), value: "1".into(), ..Default::default() });
    assert!((volume_of_box_pieces(&pieces(&[ruled, hole.clone()], &Values::new())) - 1000.0).abs() < 1e-3);
}

#[test]
fn the_setting_cuts_of_older_files_becomes_an_order_that_cuts_the_same() {
    // U12: a file of before B7.3 that cut by group, by chosen bodies or by condition is put
    // in an order that cuts exactly these; the setting is gone afterwards.
    let mut hole = body(Shape::Box { size: [2.0, 2.0, 20.0] });
    hole.at = [4.0, 4.0, -5.0];
    hole.join = Join::Difference;
    let mut a = body(Shape::Box { size: [10.0, 10.0, 10.0] });
    a.name = "A".into();
    let mut b = a.clone();
    b.name = "B".into();
    b.at = [20.0, 0.0, 0.0];
    let mut hole_b = hole.clone();
    hole_b.at = [24.0, 4.0, -5.0];
    let cut = |list: Vec<Body>, v: &Values| {
        let mut list = list;
        assert_eq!(order_old_cuts(&mut list), (true, true));
        assert!(list.iter().all(|x| x.old_cuts.is_none() && x.old_cut_list.is_empty() && !x.rules.iter().any(|r| r.field == crate::rules::CUTS)));
        volume_of_box_pieces(&pieces(&list, v))
    };
    // Group: only the bodies of the cut's group (A), not B.
    a.group = "frame".into();
    for h in [&mut hole, &mut hole_b] {
        h.group = "frame".into();
        h.old_cuts = Some("group".into());
    }
    assert!((cut(vec![hole.clone(), hole_b.clone(), a.clone(), b.clone()], &Values::new()) - 1960.0).abs() < 1e-3);
    // Chosen: by name (B), not A.
    for h in [&mut hole, &mut hole_b] {
        h.group.clear();
        h.old_cuts = Some("chosen".into());
        h.old_cut_list = vec!["B".into()];
    }
    a.group.clear();
    assert!((cut(vec![hole.clone(), hole_b.clone(), a.clone(), b.clone()], &Values::new()) - 1960.0).abs() < 1e-3);
    // Condition: the same terms (B).
    for h in [&mut hole, &mut hole_b] {
        h.old_cuts = Some("condition".into());
        h.old_cut_list.clear();
        h.when = vec!["flush".into()];
    }
    b.when = vec!["flush".into()];
    let v = values(&[("flush", 1.0)]);
    assert!((cut(vec![hole.clone(), hole_b.clone(), a.clone(), b.clone()], &v) - 1960.0).abs() < 1e-3);
    // All: also the bodies after it; a rule "Cuts" goes with the setting.
    hole.old_cuts = Some("all".into());
    hole.when.clear();
    hole.rules.push(crate::rules::Rule { field: crate::rules::CUTS.into(), value: "group".into(), ..Default::default() });
    assert!((cut(vec![hole.clone(), a.clone()], &Values::new()) - 960.0).abs() < 1e-3);
    // Read from a file and never written again.
    let read: Body = serde_json::from_str(r#"{"name": "H", "shape": "box", "size": [1, 1, 1], "join": "difference", "cuts": "all"}"#).unwrap();
    assert_eq!(read.old_cuts.as_deref(), Some("all"));
    assert!(!serde_json::to_string(&read).unwrap().contains("cuts"));
    // Without the setting the order stays.
    let mut plain = vec![a.clone(), hole.clone()];
    plain[1].old_cuts = None;
    plain[1].rules.clear();
    assert_eq!(order_old_cuts(&mut plain), (false, true));
}

#[test]
fn the_cee_outlet_keeps_its_lid_whole() {
    // The opening cuts the bodies before it; the lid and its hinge lie after it and are "not cut".
    let now = cee_outlet().to_vec();
    assert!(now.iter().all(|b| b.old_cuts.is_none()));
    let before: Vec<Body> = now.iter().map(|b| Body { uncut: false, ..b.clone() }).collect();
    let (a, b) = (mesh(&now, &Values::new()), mesh(&before, &Values::new()));
    assert_eq!(a.vertices, b.vertices);
    assert_eq!(a.triangles, b.triangles);
}

#[test]
fn a_body_set_to_follow_the_number_gets_the_step_its_copies_need() {
    // The same rule wherever the way is set (Advanced, Expert, the command line): copies
    // without a step would lie on each other.
    let mut alone = vec![Body::new(Shape::Box { size: [70.0, 70.0, 10.0] })];
    set_mode_of(&mut alone, 0, "per_piece");
    assert_eq!(alone[0].mode(), "piece");
    assert_eq!(alone[0].step, [70.0, 0.0, 0.0], "one width of its own");
    let mut beside = vec![Body { repeat: "count".into(), steps: [PIECE.into(), String::new(), String::new()], ..Body::new(Shape::Box { size: [70.0, 70.0, 10.0] }) }, Body::new(Shape::Box { size: [10.0; 3] })];
    set_mode_of(&mut beside, 1, "grows");
    assert!(beside[1].side_by_side() && all_side_by_side(&beside), "side by side as the others");
    let mut kept = vec![Body { step: [5.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [10.0; 3] }) }];
    set_mode_of(&mut kept, 0, "after");
    assert_eq!((kept[0].step, kept[0].shift.as_str()), ([5.0, 0.0, 0.0], "count"), "a step of its own is kept");
    set_mode_of(&mut kept, 0, "once");
    assert!(!kept[0].stepped());
}

#[test]
fn a_new_body_sits_on_the_face_of_the_body_under_it_that_faces_the_viewer() {
    // R54.3, B8.6: the face depends on the direction of the view.
    let under = Body { at: [0.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [20.0, 20.0, 10.0] }) };
    let new = Body::new(Shape::Box { size: [4.0, 4.0, 2.0] });
    // From the front (looking along -z out of the wall): on the front face z = 10.
    assert_eq!(on_facing_face(&new, &under, [0.0, 0.0, -1.0]), [8.0, 8.0, 10.0]);
    // From the right (looking along -x): on the right face x = 20.
    assert_eq!(on_facing_face(&new, &under, [-1.0, 0.2, -0.3]), [20.0, 8.0, 4.0]);
    // From below (looking along +y): under the low face y = 0.
    assert_eq!(on_facing_face(&new, &under, [0.0, 1.0, 0.1]), [8.0, -4.0, 4.0]);
}

#[test]
fn a_piece_steps_as_its_repeated_bodies_not_by_its_frame() {
    // Driftprüfung P16: a frame of 80 grown by 71 and inserts repeated by 71 step 71 a
    // piece; the size stays the frame's (the name `piece` of a step).
    let mut frame = body(Shape::Box { size: [80.0, 80.0, 8.0] });
    frame.grow = "count-1".into();
    frame.step = [71.0, 0.0, 0.0];
    let mut insert = body(Shape::Box { size: [50.0, 50.0, 4.0] });
    insert.repeat = "count".into();
    insert.step = [71.0, 0.0, 0.0];
    let one = one_piece(&[frame.clone(), insert], &values(&[("count", 3.0)]));
    assert_eq!((one.size[0], one.step), (80.0, [71.0, 0.0, 0.0]));
    // Nothing repeated: one piece to the right.
    frame.grow.clear();
    assert_eq!(one_piece(&[frame], &values(&[])).step, [80.0, 0.0, 0.0]);
}

#[test]
fn a_body_is_shown_from_a_number_of_pieces_on() {
    // O30 (concept 0.2, Mock e43): "Show from … pieces" writes the term count>=n of the condition.
    let mut when = vec!["ip55".to_string()];
    assert_eq!(shown_from(&when, "count"), 0);
    set_shown_from(&mut when, "count", 3);
    assert_eq!(when, ["ip55", "count>=3"]);
    assert_eq!(shown_from(&when, "count"), 3);
    set_shown_from(&mut when, "count", 2);
    assert_eq!(when, ["ip55", "count>=2"], "one term, replaced");
    assert_eq!(shown_from(&["count>1".to_string()], "count"), 2, "as Expert writes it too");
    set_shown_from(&mut when, "count", 1);
    assert_eq!(when, ["ip55"], "always");
    let mut values = Values::new();
    values.insert("count".into(), 2.0);
    assert!(!holds(&["count>=3".to_string()], &values));
    values.insert("count".into(), 3.0);
    assert!(holds(&["count>=3".to_string()], &values));
}
