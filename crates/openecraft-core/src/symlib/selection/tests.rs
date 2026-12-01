use super::*;
use crate::geom::p;

fn symbol() -> UserSymbol {
    UserSymbol {
        prims: vec![
            Prim::Line { a: p(0.0, 0.0), b: p(2.0, 0.0), dashed: false },
            Prim::Line { a: p(10.0, 0.0), b: p(12.0, 0.0), dashed: false },
            Prim::Circle { c: p(1.0, 1.0), r: 0.5, fill: false, color: None },
        ],
        pins: vec![UserPin { pos: p(0.0, 4.0), label: "1".into(), internal: false }, UserPin { pos: p(12.0, 4.0), label: "2".into(), internal: false }],
        bridges: vec![(0, 1)],
        ..Default::default()
    }
}

#[test]
fn a_frame_picks_what_lies_wholly_inside() {
    let u = symbol();
    let sel = inside(&u, R { min: p(-1.0, -1.0), max: p(3.0, 5.0) });
    assert_eq!(sel, [Hit::Prim(0), Hit::Prim(2), Hit::Pin(0)]);
    let mut sel = sel;
    toggle(&mut sel, Hit::Prim(2));
    toggle(&mut sel, Hit::Prim(1));
    assert_eq!(sel, [Hit::Prim(0), Hit::Pin(0), Hit::Prim(1)]);
}

#[test]
fn a_frame_picks_texts_by_their_length() {
    use crate::symbols::Anchor;
    let mut u = symbol();
    u.prims.push(Prim::Text { pos: p(20.0, 0.0), text: "USB".into(), size: 2.0, anchor: Anchor::Left, angle: None, color: None });
    assert_eq!(inside(&u, R { min: p(19.0, -2.0), max: p(25.0, 2.0) }), [Hit::Prim(3)]);
    // Only its start inside: not picked.
    assert!(inside(&u, R { min: p(19.0, -2.0), max: p(21.0, 2.0) }).is_empty());
    // The frame of a selection takes the text in.
    let r = frame(&u, &[Hit::Prim(0), Hit::Prim(3)]).unwrap();
    assert!(r.min.x <= 0.0 && r.max.x >= 23.0, "{r:?}");
}

#[test]
fn a_selection_moves_copies_pastes_and_goes() {
    let mut u = symbol();
    let sel = [Hit::Prim(0), Hit::Pin(0)];
    shift(&mut u, &sel, p(1.0, 0.0));
    assert_eq!(u.prims[0], Prim::Line { a: p(1.0, 0.0), b: p(3.0, 0.0), dashed: false });
    assert_eq!(u.pins[0].pos, p(1.0, 4.0));
    let c = copy(&u, &sel);
    let pasted = paste(&mut u, &c, p(0.0, 8.0));
    assert_eq!(pasted, [Hit::Prim(3), Hit::Pin(2)]);
    assert_eq!(u.pins[2].label, "3");
    // A connection point is not pasted onto another one.
    assert_eq!(paste(&mut u, &c, p(11.0, 0.0)), [Hit::Prim(4)]);
    delete(&mut u, &[Hit::Pin(0), Hit::Prim(4), Hit::Prim(0)]);
    assert_eq!(u.prims.len(), 3);
    assert_eq!(u.pins.len(), 2);
    assert!(u.bridges.is_empty());
}

#[test]
fn elements_are_brought_to_the_front_or_back() {
    let mut u = symbol();
    let sel = restack(&mut u, &[Hit::Prim(0)], true);
    assert_eq!(sel, [Hit::Prim(2)]);
    assert!(matches!(u.prims[2], Prim::Line { a, .. } if a == p(0.0, 0.0)));
    let sel = restack(&mut u, &[Hit::Prim(2), Hit::Pin(1)], false);
    assert_eq!(sel, [Hit::Prim(0), Hit::Pin(1)]);
    assert!(matches!(u.prims[0], Prim::Line { a, .. } if a == p(0.0, 0.0)));
}

#[test]
fn points_line_up_with_the_others() {
    let u = symbol();
    let (q, x, y) = align(&u, p(11.8, 3.7), 0.5, &[]);
    assert_eq!((q, x, y), (p(12.0, 4.0), Some(12.0), Some(4.0)));
    // Far from every point: as it is; the skipped elements do not count.
    assert_eq!(align(&u, p(5.0, 7.0), 0.5, &[]), (p(5.0, 7.0), None, None));
    assert_eq!(align(&u, p(11.8, 20.0), 0.5, &[Hit::Prim(1), Hit::Pin(1)]).1, None);
}

#[test]
fn an_arc_goes_through_its_three_points() {
    // The lower half of a circle about (0,0) with radius 4 (y downwards): the cup of a socket outlet.
    let pts = arc_through(p(-4.0, 0.0), p(0.0, 4.0), p(4.0, 0.0), 10.0).unwrap();
    assert!(pts.first().unwrap().dist(p(-4.0, 0.0)) < 1e-4 && pts.last().unwrap().dist(p(4.0, 0.0)) < 1e-4);
    assert!(pts.iter().all(|q| (q.dist(p(0.0, 0.0)) - 4.0).abs() < 1e-3 && q.y >= -1e-3));
    assert_eq!(pts.len(), 19);
    // The other way round, through the top.
    assert!(arc_through(p(-4.0, 0.0), p(0.0, -4.0), p(4.0, 0.0), 10.0).unwrap().iter().all(|q| q.y <= 1e-3));
    assert!(arc_through(p(0.0, 0.0), p(1.0, 1.0), p(2.0, 2.0), 10.0).is_none());
}

#[test]
fn a_selection_turns_as_a_whole() {
    let mut u = symbol();
    let sel = [Hit::Prim(0), Hit::Prim(2), Hit::Pin(0)];
    let r = frame(&u, &sel).unwrap();
    assert_eq!(r.center(), p(1.0, 2.0));
    let from = copy(&u, &sel);
    let pivot = r.center();
    turn(&mut u, &sel, &from, pivot, 90.0);
    // From where it was, not adding up: a half turn brings the line onto itself reversed.
    turn(&mut u, &sel, &from, pivot, 180.0);
    assert!(matches!(u.prims[0], Prim::Line { a, b, .. } if a.dist(p(2.0, 4.0)) < 1e-4 && b.dist(p(0.0, 4.0)) < 1e-4));
    assert!(matches!(u.prims[2], Prim::Circle { c, .. } if c.dist(p(1.0, 3.0)) < 1e-4));
    // (2, 0) turned, on the 4 mm grid next to it.
    let q = u.pins[0].pos;
    assert!(q.x % 4.0 == 0.0 && q.y % 4.0 == 0.0 && q.dist(p(2.0, 0.0)) <= 2.0 + 1e-4, "{q:?}");
    assert!(frame(&u, &[]).is_none());
}
