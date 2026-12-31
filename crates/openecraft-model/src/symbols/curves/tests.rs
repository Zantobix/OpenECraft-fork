use super::*;
use crate::geom::p;

#[test]
fn an_arc_is_told_from_a_polyline_with_corners() {
    let arc: Vec<P> = (0..=12).map(|i| {
        let a = (i as f32 * 15.0).to_radians();
        p(9.0 * a.cos(), 9.0 * a.sin())
    }).collect();
    assert!(is_arc(&arc));
    assert!(matches!(rounded(&Prim::Poly { pts: arc, closed: false, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }), Some(Prim::Curve { .. })));
    let zigzag = [p(0.0, 0.0), p(1.0, 1.0), p(2.0, 0.0), p(3.0, 1.0), p(4.0, 0.0), p(5.0, 1.0)];
    assert!(!is_arc(&zigzag) && rounded(&Prim::Poly { pts: zigzag.to_vec(), closed: false, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }).is_none());
}

#[test]
fn a_point_turns_round_and_back_to_a_corner() {
    let mut c = Prim::Curve { pts: vec![p(0.0, 0.0), p(3.0, 3.0), p(6.0, 0.0)], handles: vec![[p(0.0, 0.0); 2], [p(3.0, 3.0); 2], [p(6.0, 0.0); 2]], closed: false, fill: false, style: LineStyle::default() };
    toggle_round(&mut c, 1);
    let Prim::Curve { handles, .. } = &c else { panic!() };
    // Along the line from the point before to the one after, a third of the way to each.
    let third = p(0.0, 0.0).dist(p(3.0, 3.0)) / 3.0;
    assert!(handles[1][0].dist(p(3.0 - third, 3.0)) < 1e-4 && handles[1][1].dist(p(3.0 + third, 3.0)) < 1e-4, "{:?}", handles[1]);
    toggle_round(&mut c, 1);
    assert!(matches!(&c, Prim::Curve { handles, .. } if handles[1] == [p(3.0, 3.0); 2]));
}

#[test]
fn an_arc_drawn_as_a_curve_is_known_as_an_arc() {
    // Review R48 M17: the tool Arc made a "free curve".
    let arc = crate::symlib::selection::arc_through(P { x: 0.0, y: 0.0 }, P { x: 10.0, y: 0.0 }, P { x: 5.0, y: 4.0 }, 5.0).unwrap();
    let Some(Prim::Curve { pts, .. }) = rounded(&Prim::Poly { pts: arc, closed: false, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }) else { panic!("no curve") };
    assert!(on_one_circle(&pts));
    assert!(!on_one_circle(&[P { x: 0.0, y: 0.0 }, P { x: 5.0, y: 5.0 }, P { x: 6.0, y: 5.0 }, P { x: 10.0, y: 0.0 }]));
}

#[test]
fn a_curve_is_named_by_the_tool_that_drew_it() {
    // R63.3: a triangle drawn with the tool Free curve was called "Arc": its three corners lie
    // on a circle as every three points do.
    let Some(Prim::Curve { pts, handles, closed, .. }) = crate::symlib::selection::arc(p(0.0, 0.0), p(5.0, 4.0), p(10.0, 0.0)) else { panic!("no arc") };
    assert!(drawn_as_arc(&pts, &handles, closed), "the tool Arc");
    let corners = [p(0.0, 0.0), p(10.0, 0.0), p(5.0, 8.0)];
    let sharp: Vec<[P; 2]> = corners.iter().map(|q| [*q, *q]).collect();
    assert!(on_one_circle(&corners));
    assert!(!drawn_as_arc(&corners, &sharp, true), "a closed triangle of corners");
    assert!(!drawn_as_arc(&corners, &sharp, false), "three corners, open");
}
