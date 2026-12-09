use super::*;

fn values(pairs: &[(&str, f32)]) -> Values {
    pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

fn body(shape: Shape) -> Body {
    Body { name: String::new(), shape, at: [0.0; 3], color: white(), when: Vec::new(), join: Join::Union, repeat: String::new(), shift: String::new(), grow: String::new(), step: [0.0; 3], raise: String::new(), recolor: Vec::new() }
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
    lid.recolor = vec![Recolor { when: vec!["ip55".into()], color: [1, 2, 3] }];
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
fn a_ray_picks_the_nearest_body_that_is_not_cut_away() {
    // R33.8: a click in the 3D view chooses the body under the pointer.
    let back = Body { at: [0.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [10.0, 10.0, 10.0] }) };
    let front = Body { at: [0.0, 0.0, 10.0], ..Body::new(Shape::Box { size: [10.0, 10.0, 5.0] }) };
    let hole = Body { at: [0.0, 0.0, 12.0], join: Join::Difference, ..Body::new(Shape::Box { size: [10.0, 10.0, 10.0] }) };
    let bodies = [back.clone(), front, hole];
    let (i, at) = pick(&bodies, &Values::new(), [5.0, 5.0, 100.0], [0.0, 0.0, -1.0]).unwrap();
    assert_eq!(i, 1, "the nearest one, not the body cut away");
    assert!((at[2] - 15.0).abs() < 1e-3);
    assert_eq!(pick(&bodies, &Values::new(), [50.0, 50.0, 100.0], [0.0, 0.0, -1.0]), None);
    // The one chosen is drawn in another colour.
    let h = highlighted(&bodies, 0, [255, 0, 0]);
    assert_eq!((h[0].color, h[1].color), ([255, 0, 0], bodies[1].color));
}
