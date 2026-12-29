use super::*;
use crate::symbols::Anchor;

fn rect(a: P, b: P) -> Prim {
    Prim::Poly { pts: vec![a, p(b.x, a.y), b, p(a.x, b.y)], closed: true, fill: false, color: None, width: 0.0, dashed: Default::default(), paint: Default::default() }
}

fn pts(prim: &Prim) -> Vec<P> {
    match prim {
        Prim::Poly { pts, .. } | Prim::Path { pts, .. } => pts.clone(),
        Prim::Image { corners, .. } => corners.to_vec(),
        Prim::Line { a, b, .. } => vec![*a, *b],
        _ => Vec::new(),
    }
}

fn close(a: P, b: P) -> bool {
    a.dist(b) < 0.01
}

/// Drags grip `grip` of `prim` to `to`.
fn pull(prim: &mut Prim, grip: Grip, to: P) {
    let g = grab(prim, grip).unwrap();
    drag(prim, &g, to);
}

#[test]
fn a_rectangle_has_corner_and_edge_grips() {
    let r = rect(p(-4.0, -2.0), p(4.0, 2.0));
    assert_eq!(frame(&r), Some(Frame { r: R::from_points(p(-4.0, -2.0), p(4.0, 2.0)), angle: 0.0 }));
    let g = grips(&r);
    assert_eq!(g.len(), 8);
    assert!(g.contains(&(Grip::Frame(1, 1), p(4.0, 2.0))));
    assert!(g.contains(&(Grip::Frame(0, -1), p(0.0, -2.0))));
    // Its corners drawn the other way round give the same rectangle.
    let back = Prim::Poly { pts: vec![p(4.0, 2.0), p(-4.0, 2.0), p(-4.0, -2.0), p(4.0, -2.0)], closed: true, fill: false, color: None, width: 0.0, dashed: Default::default(), paint: Default::default() };
    assert_eq!(frame(&back).map(|f| (f.r, f.angle)), Some((R::from_points(p(-4.0, -2.0), p(4.0, 2.0)), 0.0)));
    // An open polyline or a triangle has its points as grips.
    let open = Prim::Poly { pts: pts(&r), closed: false, fill: false, color: None, width: 0.0, dashed: Default::default(), paint: Default::default() };
    assert_eq!(frame(&open), None);
    assert_eq!(grips(&open).len(), 4);
    let tri = Prim::Poly { pts: vec![p(0.0, 0.0), p(4.0, 0.0), p(2.0, 3.0)], closed: true, fill: false, color: None, width: 0.0, dashed: Default::default(), paint: Default::default() };
    assert_eq!(grips(&tri), vec![(Grip::Point(0), p(0.0, 0.0)), (Grip::Point(1), p(4.0, 0.0)), (Grip::Point(2), p(2.0, 3.0))]);
}

#[test]
fn a_corner_drag_resizes_a_rectangle_and_keeps_the_opposite_corner() {
    let mut r = rect(p(-4.0, -2.0), p(4.0, 2.0));
    pull(&mut r, Grip::Frame(1, 1), p(6.0, 5.0));
    assert_eq!(pts(&r), vec![p(-4.0, -2.0), p(6.0, -2.0), p(6.0, 5.0), p(-4.0, 5.0)]);
    // An edge middle moves its edge alone.
    pull(&mut r, Grip::Frame(-1, 0), p(-8.0, 30.0));
    assert_eq!(frame(&r).unwrap().r, R::from_points(p(-8.0, -2.0), p(6.0, 5.0)));
    // Pulled over the opposite edge it keeps a small width.
    pull(&mut r, Grip::Frame(1, 0), p(-20.0, 0.0));
    assert!((frame(&r).unwrap().r.width() - MIN_SIZE / 2.0).abs() < 1e-4);
}

#[test]
fn a_turned_rectangle_keeps_its_fixed_edges() {
    let mut r = rect(p(-4.0, -2.0), p(4.0, 2.0));
    let t = start_turn(&r).unwrap();
    assert_eq!(t.pivot, p(0.0, 0.0));
    turn(&mut r, &t, 30.0);
    let f = frame(&r).unwrap();
    assert!((f.angle - 30.0).abs() < 1e-3);
    assert!(close(f.r.min, p(-4.0, -2.0)) && close(f.r.max, p(4.0, 2.0)));
    // The right edge middle pulled out along its side: the left edge stays.
    let left = turn_about(p(0.0, 0.0), p(-4.0, 0.0), 30.0);
    let to = turn_about(p(0.0, 0.0), p(8.0, 0.0), 30.0);
    pull(&mut r, Grip::Frame(1, 0), to);
    let f = frame(&r).unwrap();
    assert!((f.r.width() - 12.0).abs() < 1e-3 && (f.r.height() - 4.0).abs() < 1e-3);
    let g = grips(&r);
    assert!(g.iter().any(|(grip, q)| *grip == Grip::Frame(-1, 0) && close(*q, left)));
    assert!(g.iter().any(|(grip, q)| *grip == Grip::Frame(1, 0) && close(*q, to)));
    // Turned on by 60° it stands upright again: a rectangle on the page's axes.
    let t = start_turn(&r).unwrap();
    turn(&mut r, &t, 60.0);
    let f = frame(&r).unwrap();
    assert_eq!(f.angle, 0.0);
    assert!((f.r.width() - 4.0).abs() < 1e-3 && (f.r.height() - 12.0).abs() < 1e-3);
}

#[test]
fn width_and_height_of_a_rectangle_and_the_length_of_a_line() {
    let mut r = rect(p(-4.0, -2.0), p(4.0, 2.0));
    set_frame_size(&mut r, 10.0, 6.0);
    assert_eq!(frame(&r).unwrap().r, R::from_points(p(-4.0, -2.0), p(6.0, 4.0)));
    // A turned rectangle keeps its middle.
    let t = start_turn(&r).unwrap();
    turn(&mut r, &t, 45.0);
    let mid = frame(&r).unwrap().r.center();
    set_frame_size(&mut r, 2.0, 2.0);
    let f = frame(&r).unwrap();
    assert!(close(f.r.center(), mid) && (f.angle - 45.0).abs() < 1e-3 && (f.r.width() - 2.0).abs() < 1e-3);

    let mut l = Prim::Line { a: p(0.0, 0.0), b: p(3.0, 4.0), dashed: Default::default(), color: None, width: 0.0 };
    set_length(&mut l, 10.0);
    assert_eq!(pts(&l), vec![p(0.0, 0.0), p(6.0, 8.0)]);
}

#[test]
fn lines_polylines_and_circles_take_their_points() {
    let mut l = Prim::Line { a: p(0.0, 0.0), b: p(4.0, 0.0), dashed: true.into(), color: None, width: 0.0 };
    pull(&mut l, Grip::Point(0), p(-2.0, 1.0));
    pull(&mut l, Grip::Point(1), p(5.0, 3.0));
    assert_eq!(l, Prim::Line { a: p(-2.0, 1.0), b: p(5.0, 3.0), dashed: true.into(), color: None, width: 0.0 });

    let mut poly = Prim::Path { pts: vec![p(0.0, 0.0), p(4.0, 0.0), p(2.0, 3.0)], closed: false, fill: false, color: None, width: 0.35, dashed: Default::default(), paint: Default::default() };
    pull(&mut poly, Grip::Point(2), p(2.0, 6.0));
    assert_eq!(pts(&poly)[2], p(2.0, 6.0));

    let mut c = Prim::Circle { c: p(1.0, 1.0), r: 2.0, fill: false, color: None, width: 0.0, dashed: Default::default(), paint: Default::default() };
    assert_eq!(grips(&c)[0], (Grip::Radius(0), p(3.0, 1.0)));
    pull(&mut c, Grip::Radius(3), p(1.0, -4.0));
    assert_eq!(c, Prim::Circle { c: p(1.0, 1.0), r: 5.0, fill: false, color: None, width: 0.0, dashed: Default::default(), paint: Default::default() });
    assert_eq!(turn_handle(&c), None);
    assert_eq!(grab(&c, Grip::Point(0)), None);
}

#[test]
fn an_image_keeps_its_aspect_ratio() {
    let mut img = Prim::Image { name: "logo.png".into(), data: Default::default(), corners: [p(0.0, 0.0), p(4.0, 0.0), p(4.0, 2.0), p(0.0, 2.0)] };
    let g = grips(&img);
    assert_eq!(g.len(), 4, "corners only");
    pull(&mut img, Grip::Frame(1, 1), p(8.0, 2.0));
    assert_eq!(pts(&img), vec![p(0.0, 0.0), p(8.0, 0.0), p(8.0, 4.0), p(0.0, 4.0)]);
}

#[test]
fn graphics_turn_their_points_and_texts_take_an_angle() {
    let mut l = Prim::Line { a: p(-2.0, 0.0), b: p(2.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    let t = start_turn(&l).unwrap();
    turn(&mut l, &t, 45.0);
    // From where it was at the start, not adding up.
    turn(&mut l, &t, 90.0);
    let q = pts(&l);
    assert!(close(q[0], p(0.0, 2.0)) && close(q[1], p(0.0, -2.0)), "{q:?}");

    let mut text = Prim::Text { pos: p(1.0, 1.0), text: "A".into(), size: 2.0, anchor: Anchor::Center, angle: None, color: None, width_factor: 1.0, valign: crate::symbols::VAlign::Middle };
    let (pivot, base) = turn_handle(&text).unwrap();
    assert_eq!((pivot, base), (p(1.0, 1.0), p(1.0, -2.0)));
    let t = start_turn(&text).unwrap();
    turn(&mut text, &t, -90.0);
    assert!(matches!(text, Prim::Text { pos, angle: Some(a), .. } if pos == p(1.0, 1.0) && a == 270.0));
    turn(&mut text, &t, 0.0);
    assert!(matches!(text, Prim::Text { angle: None, .. }));
    assert!(grips(&text).is_empty());
}

#[test]
fn a_text_turns_about_its_middle() {
    use crate::symbols::Anchor;
    let text = Prim::Text { pos: p(0.0, 0.0), text: "USB".into(), size: 2.0, anchor: Anchor::Left, angle: None, color: None, valign: crate::symbols::VAlign::Middle, width_factor: 1.0 };
    let (pivot, _) = turn_handle(&text).unwrap();
    assert!(pivot.x > 0.0 && pivot.y.abs() < 1e-4, "the middle of the text, right of its start");
    let t = start_turn(&text).unwrap();
    let mut turned = text.clone();
    turn(&mut turned, &t, 180.0);
    let Prim::Text { pos, angle, .. } = turned else { panic!() };
    // Half a turn: the start goes to the other side of the middle.
    assert!((pos.x - 2.0 * pivot.x).abs() < 1e-3 && pos.y.abs() < 1e-3);
    assert_eq!(angle, Some(180.0));
}

#[test]
fn a_curve_has_its_points_and_handles_as_grips() {
    let c = Prim::Curve { pts: vec![p(0.0, 0.0), p(10.0, 0.0)], handles: vec![[p(0.0, 0.0), p(0.0, 5.0)], [p(10.0, 5.0), p(10.0, -5.0)]], closed: false, fill: false, style: Default::default() };
    let g = grips(&c);
    // Two points, the handles standing off them (not the one on its point, not the one
    // after the end of an open curve: it shapes nothing).
    assert_eq!(g.len(), 2 + 2);
    assert!(!handle_works(1, 1, 2, false) && !handle_works(0, 0, 2, false) && handle_works(0, 0, 2, true));
    // A point takes its handles along.
    let mut moved = c.clone();
    drag(&mut moved, &grab(&c, Grip::Point(1)).unwrap(), p(12.0, 0.0));
    assert!(matches!(&moved, Prim::Curve { handles, .. } if handles[1] == [p(12.0, 5.0), p(12.0, -5.0)]));
    // A handle of a smooth point: the other one stays opposite at its length.
    let mut bent = c.clone();
    drag(&mut bent, &grab(&c, Grip::Point(HANDLE + 2)).unwrap(), p(13.0, 0.0));
    let Prim::Curve { handles, .. } = &bent else { panic!() };
    assert_eq!(handles[1][0], p(13.0, 0.0));
    assert!(handles[1][1].dist(p(5.0, 0.0)) < 1e-4);
    // The curve is drawn through its points.
    let pts = crate::symbols::curve_points(&[p(0.0, 0.0), p(10.0, 0.0)], &[[p(0.0, 0.0), p(0.0, 5.0)], [p(10.0, 5.0), p(10.0, 5.0)]], false, 8);
    assert_eq!((pts.len(), pts[0], pts[8]), (9, p(0.0, 0.0), p(10.0, 0.0)));
    assert!(pts[4].y > 2.0, "bent towards the handles");
}

#[test]
fn the_direct_selection_takes_the_corners_of_a_rectangle() {
    let mut r = rect(p(0.0, 0.0), p(4.0, 2.0));
    assert_eq!(points(&r).len(), 4);
    // A corner pulled alone: no longer a rectangle.
    pull(&mut r, Grip::Point(2), p(6.0, 3.0));
    assert_eq!(pts(&r), vec![p(0.0, 0.0), p(4.0, 0.0), p(6.0, 3.0), p(0.0, 2.0)]);
}

#[test]
fn a_frame_grip_stretches_from_the_other_side() {
    let r = R::from_points(p(0.0, 0.0), p(4.0, 2.0));
    assert_eq!(frame_of_selection(r).len(), 8);
    // The right side pulled out by 4: twice as wide from the left side.
    assert_eq!(stretch(r, (1, 0), p(8.0, 1.0), false, false), (p(0.0, 1.0), 2.0, 1.0));
    // With Alt from the middle: the left side goes out as far.
    assert_eq!(stretch(r, (1, 0), p(6.0, 1.0), false, true), (p(2.0, 1.0), 2.0, 1.0));
    // A corner with Shift: evenly, by the larger change.
    assert_eq!(stretch(r, (1, 1), p(8.0, 3.0), true, false), (p(0.0, 0.0), 2.0, 2.0));
    // A side with Shift stretches the other way too.
    assert_eq!(stretch(r, (0, 1), p(1.0, 6.0), true, false), (p(2.0, 0.0), 3.0, 3.0));
    // Pulled onto the other side: flat at most to a twentieth, mirrored beyond.
    assert_eq!(stretch(r, (1, 0), p(0.0, 1.0), false, false).1, 0.05);
    assert_eq!(stretch(r, (1, 0), p(-4.0, 1.0), false, false).1, -1.0);
}

#[test]
fn a_handle_moved_alone_leaves_the_opposite_one() {
    let c = Prim::Curve { pts: vec![p(0.0, 0.0), p(10.0, 0.0), p(20.0, 0.0)], handles: vec![[p(0.0, 0.0), p(0.0, 0.0)], [p(8.0, -2.0), p(12.0, 2.0)], [p(20.0, 0.0), p(20.0, 0.0)]], closed: false, fill: false, style: Default::default() };
    let mut moved = c.clone();
    drag_alone(&mut moved, &grab(&c, Grip::Point(HANDLE + 3)).unwrap(), p(14.0, 5.0));
    let Prim::Curve { handles, .. } = &moved else { panic!() };
    assert_eq!(handles[1], [p(8.0, -2.0), p(14.0, 5.0)]);
}

#[test]
fn handles_are_pulled_out_of_a_corner() {
    let c = Prim::Curve { pts: vec![p(0.0, 0.0), p(10.0, 0.0), p(20.0, 0.0)], handles: vec![[p(0.0, 0.0); 2], [p(10.0, 0.0); 2], [p(20.0, 0.0); 2]], closed: false, fill: false, style: Default::default() };
    let g = pull_handles(&c, 1).unwrap();
    let mut round = c.clone();
    drag(&mut round, &g, p(13.0, 2.0));
    let Prim::Curve { handles, .. } = &round else { panic!() };
    assert_eq!(handles[1], [p(7.0, -2.0), p(13.0, 2.0)]);
    assert!(pull_handles(&Prim::Line { a: p(0.0, 0.0), b: p(1.0, 0.0), dashed: Default::default(), color: None, width: 0.0 }, 0).is_none());
}
