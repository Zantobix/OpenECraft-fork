use super::*;
use crate::geom::p;

fn symbol() -> UserSymbol {
    UserSymbol {
        prims: vec![
            Prim::Line { a: p(0.0, 0.0), b: p(2.0, 0.0), dashed: Default::default(), color: None, width: 0.0 },
            Prim::Line { a: p(10.0, 0.0), b: p(12.0, 0.0), dashed: Default::default(), color: None, width: 0.0 },
            Prim::Circle { c: p(1.0, 1.0), r: 0.5, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 },
        ],
        pins: vec![UserPin { pos: p(0.0, 4.0), label: "1".into(), internal: false, when: String::new() }, UserPin { pos: p(12.0, 4.0), label: "2".into(), internal: false, when: String::new() }],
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
    u.prims.push(Prim::Text { pos: p(20.0, 0.0), text: "USB".into(), size: 2.0, anchor: Anchor::Left, angle: None, color: None, valign: crate::symbols::VAlign::Middle, width_factor: 1.0 });
    assert_eq!(inside(&u, R { min: p(19.0, -2.0), max: p(26.0, 2.0) }), [Hit::Prim(3)]);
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
    assert_eq!(u.prims[0], Prim::Line { a: p(1.0, 0.0), b: p(3.0, 0.0), dashed: Default::default(), color: None, width: 0.0 });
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

#[test]
fn a_selection_is_stretched_from_a_point() {
    let mut u = symbol();
    let sel = [Hit::Prim(0), Hit::Prim(2)];
    let from = copy(&u, &sel);
    // Twice as wide from the left end of the line, height kept.
    scale(&mut u, &sel, &from, p(0.0, 0.0), (2.0, 1.0));
    assert_eq!(u.prims[0], Prim::Line { a: p(0.0, 0.0), b: p(4.0, 0.0), dashed: Default::default(), color: None, width: 0.0 });
    // The circle stretched unevenly becomes an ellipse through its stretched ends.
    let Prim::Curve { pts, closed, .. } = &u.prims[2] else { panic!("{:?}", u.prims[2]) };
    assert!(closed);
    assert!(pts[0].dist(p(3.0, 1.0)) < 1e-4 && pts[2].dist(p(1.0, 1.0)) < 1e-4, "{pts:?}");
    // Stretched evenly it stays a circle.
    let mut v = symbol();
    let from = copy(&v, &[Hit::Prim(2)]);
    scale(&mut v, &[Hit::Prim(2)], &from, p(1.0, 1.0), (2.0, 2.0));
    assert_eq!(v.prims[2], Prim::Circle { c: p(1.0, 1.0), r: 1.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 });
}

#[test]
fn an_ellipse_is_a_curve_of_four_points() {
    let Prim::Curve { pts, handles, closed, .. } = ellipse(p(0.0, 0.0), 4.0, 2.0) else { panic!() };
    assert!(closed && pts.len() == 4 && handles.len() == 4);
    let line = crate::symbols::curve_points(&pts, &handles, true, 16);
    // Every point of it lies on the ellipse (within a hair).
    assert!(line.iter().all(|q| ((q.x / 4.0).powi(2) + (q.y / 2.0).powi(2) - 1.0).abs() < 2e-3));
}

#[test]
fn a_polyline_arc_becomes_a_curve_of_few_round_points() {
    let arc = arc_through(p(-4.0, 0.0), p(0.0, 4.0), p(4.0, 0.0), 5.0).unwrap();
    assert!(arc.len() > 20);
    let Some(Prim::Curve { pts, handles, .. }) = to_curve(&Prim::Poly { pts: arc.clone(), closed: false, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }, true) else { panic!() };
    assert!(pts.len() < 8, "{}", pts.len());
    assert_eq!((pts[0], *pts.last().unwrap()), (arc[0], *arc.last().unwrap()));
    // Round inside: the drawn curve stays on the circle.
    let line = crate::symbols::curve_points(&pts, &handles, false, 16);
    assert!(line.iter().all(|q| (q.dist(p(0.0, 0.0)) - 4.0).abs() < 0.1));
    // Without rounding the points stay as they are.
    let Some(Prim::Curve { pts, .. }) = to_curve(&Prim::Poly { pts: arc.clone(), closed: false, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }, false) else { panic!() };
    assert_eq!(pts, arc);
}

#[test]
fn a_line_of_its_own_keeps_the_kind_of_the_element() {
    use crate::symbols::Dash;
    let mut u = symbol();
    set_style(&mut u, &[Hit::Prim(0)], |s| {
        s.width = 0.5;
        s.dash = Dash::Dotted;
    });
    assert!(matches!(&u.prims[0], Prim::Line { a, b, width, dashed, .. } if (*a, *b) == (p(0.0, 0.0), p(2.0, 0.0)) && *width == 0.5 && *dashed == Dash::Dotted));
}

#[test]
fn copied_elements_go_through_the_clipboard_as_text() {
    let u = symbol();
    let c = copy(&u, &[Hit::Prim(0), Hit::Pin(1)]);
    assert_eq!(Clip::from_text(&c.to_text()), Some(c));
    // Other text on the clipboard is no copy of elements.
    assert_eq!(Clip::from_text("hello"), None);
    assert_eq!(Clip::from_text("{\"a\": 1}"), None);
}


#[test]
fn a_large_arc_becomes_few_round_points_too() {
    // Half a circle of radius 9 in steps of 15° (as the socket outlet's schematic symbol).
    let arc: Vec<P> = (0..=12).map(|i| {
        let a = (i as f32 * 15.0).to_radians();
        crate::geom::p(8.0 + 9.0 * a.cos(), 2.0 + 9.0 * a.sin())
    }).collect();
    let Some(Prim::Curve { pts, handles, .. }) = to_curve(&Prim::Poly { pts: arc, closed: false, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }, true) else { panic!() };
    assert!(pts.len() <= 5, "{}", pts.len());
    let line = crate::symbols::curve_points(&pts, &handles, false, 16);
    assert!(line.iter().all(|q| (q.dist(crate::geom::p(8.0, 2.0)) - 9.0).abs() < 0.15));
}

#[test]
fn a_text_hanging_from_its_point_is_framed_below_it() {
    use crate::symbols::{Anchor, VAlign};
    let mut u = UserSymbol::default();
    u.prims.push(Prim::Text { pos: crate::geom::p(0.0, 0.0), text: "AB".into(), size: 2.0, anchor: Anchor::Left, angle: None, color: None, valign: VAlign::Top, width_factor: 1.0 });
    let r = frame(&u, &[Hit::Prim(0)]).unwrap();
    assert!(r.min.y >= -0.6 && r.max.y >= 1.9, "{r:?}");
    // Found where it is drawn, not around its point above it.
    assert_eq!(super::super::hit(&u, crate::geom::p(1.0, 1.5), 0.2), Some(Hit::Prim(0)));
}

#[test]
fn pasted_elements_keep_their_place_unless_they_would_cover_the_original() {
    let line = Prim::Line { a: p(0.0, 0.0), b: p(4.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    let c = Clip { prims: vec![line.clone()], pins: Vec::new() };
    // Another drawing: at the place it was copied from.
    let mut other = UserSymbol::default();
    assert_eq!(paste_offset(&other, &c, p(4.0, 4.0)), P::default());
    // The same drawing: moved on, and again past the first copy.
    other.prims.push(line);
    assert_eq!(paste_offset(&other, &c, p(4.0, 4.0)), p(4.0, 4.0));
    paste(&mut other, &c, p(4.0, 4.0));
    assert_eq!(paste_offset(&other, &c, p(4.0, 4.0)), p(8.0, 8.0));
}

/// B7 after the check of the evidence: the layers of a drawing are a stack like its elements
/// and the bodies of a model; Up, Down and a drag go through `openecraft_parts::stack`.
#[test]
fn the_layers_of_a_drawing_move_as_a_stack() {
    let layer = |k: &str| SymbolLayer { key: k.into(), ..Default::default() };
    let keys = |u: &UserSymbol| u.layers.iter().map(|l| l.key.clone()).collect::<Vec<_>>();
    let mut u = UserSymbol { layers: vec![layer("a"), layer("b"), layer("c")], ..Default::default() };
    assert!(layer_moved(&mut u, 0, true));
    assert_eq!(keys(&u), ["b", "a", "c"]);
    assert!(!layer_moved(&mut u, 2, true), "the top layer stays");
    assert!(layer_put(&mut u, 0, 2, false), "dragged onto the top one: over it");
    assert_eq!(keys(&u), ["a", "c", "b"]);
    assert!(layer_put(&mut u, 2, 0, false));
    assert_eq!(keys(&u), ["a", "b", "c"]);
    assert!(!layer_put(&mut u, 1, 0, false), "already over it");
    // Every command of the stack keeps the layers it is not made of where they are.
    let mut s = Layers::all(&mut u);
    let out = openecraft_parts::stack::run(&mut s, Op::Duplicate, &[1], &mut Vec::new());
    assert_eq!(out, [2]);
    openecraft_parts::stack::run(&mut s, Op::Delete, &[0], &mut Vec::new());
    assert_eq!(keys(&u), ["b", "b", "c"]);
}

/// Pasting is the command Paste of the stack (check of the evidence after P11d, finding (a) 6):
/// the graphic elements pasted come out as `stack::run` puts them into the store `Drawn`, with
/// names of their own, beside the connection points.
#[test]
fn pasting_takes_the_way_of_the_stack() {
    let mut u = symbol();
    u.ids = vec!["e0".into(), "e1".into(), "e2".into()];
    let c = copy(&u, &[Hit::Prim(1), Hit::Pin(1)]);
    let d = p(0.0, 20.0);
    let mut want = u.clone();
    let mut moved: Vec<Prim> = c.prims.clone();
    for q in &mut moved {
        translate(q, d);
    }
    let put = openecraft_parts::stack::run(&mut Drawn(&mut want), Op::Paste, &[], &mut moved);
    let got = paste(&mut u, &c, d);
    assert_eq!((&u.prims, &u.ids), (&want.prims, &want.ids), "pasted beside the stack");
    assert_eq!(got.iter().filter(|h| matches!(h, Hit::Prim(_))).count(), put.len());
    assert_eq!(u.pins.len(), 3, "the connection point goes along");
}

/// The variants and the options of a drawing are stacks of its layers (B7, B8): a variant moves
/// one place or to a place as the command Up or Down moves it, an option with all its layers
/// (one per variant) as a group; the layers of the other role stay where they are.
#[test]
fn the_variants_and_options_of_a_drawing_move_as_stacks() {
    let layer = |k: &str, role: LayerRole| SymbolLayer { key: k.into(), role, ..Default::default() };
    let keys = |l: &[SymbolLayer]| l.iter().map(|l| l.key.clone()).collect::<Vec<_>>();
    let (v, o) = (LayerRole::Variant, LayerRole::Option);
    let mut l = vec![layer("v1", v), layer("v2", v), layer("v3", v), layer("o1", o), layer("o2", o), layer("o2", o), layer("o3", o)];
    assert!(variant_moved(&mut l, "v1", true));
    assert_eq!(keys(&l), ["v2", "v1", "v3", "o1", "o2", "o2", "o3"]);
    assert!(!variant_moved(&mut l, "v3", true), "the last variant stays");
    assert!(variant_put(&mut l, "v3", 0));
    assert_eq!(keys(&l), ["v3", "v2", "v1", "o1", "o2", "o2", "o3"]);
    assert!(!variant_put(&mut l, "v3", 5), "no such place");
    assert!(option_moved(&mut l, "o1", true), "past the whole option o2");
    assert_eq!(keys(&l), ["v3", "v2", "v1", "o2", "o2", "o1", "o3"]);
    assert!(option_put(&mut l, "o3", 0));
    assert_eq!(keys(&l), ["v3", "v2", "v1", "o3", "o2", "o2", "o1"]);
    assert!(!option_moved(&mut l, "o1", true), "the last option stays");
}

#[test]
fn an_arc_of_any_sweep_stays_on_its_circle() {
    // Belegprüfung nach P14: the CEE arc through (0,0), (8,8), (32,0) (126°) came out as two
    // straight lines (the middle point a corner); every arc of the tool is round.
    for (a, m, b) in [(p(0.0, 0.0), p(8.0, 8.0), p(32.0, 0.0)), (p(-4.0, 0.0), p(0.0, 4.0), p(4.0, 0.0)), (p(0.0, 0.0), p(5.0, 1.0), p(10.0, 0.0)), (p(4.0, 0.0), p(0.0, 4.0), p(0.0, -4.0))] {
        let Some(Prim::Curve { pts, handles, .. }) = arc(a, m, b) else { panic!() };
        let ring = arc_through(a, m, b, 1.0).unwrap();
        let mid = ring[ring.len() / 2];
        let c = {
            // The centre: as far from a, m and b.
            let d = 2.0 * (a.x * (m.y - b.y) + m.x * (b.y - a.y) + b.x * (a.y - m.y));
            let sq = |q: crate::geom::P| q.x * q.x + q.y * q.y;
            p((sq(a) * (m.y - b.y) + sq(m) * (b.y - a.y) + sq(b) * (a.y - m.y)) / d, (sq(a) * (b.x - m.x) + sq(m) * (a.x - b.x) + sq(b) * (m.x - a.x)) / d)
        };
        let r = c.dist(a);
        let line = crate::symbols::curve_points(&pts, &handles, false, 16);
        assert!(line.iter().all(|q| (q.dist(c) - r).abs() < 0.01 * r), "{a:?} {m:?} {b:?}: {pts:?} {handles:?}");
        assert!(line.iter().any(|q| q.dist(mid) < 0.06 * r) && line.iter().any(|q| q.dist(m) < 0.06 * r));
    }
}

#[test]
fn a_turned_text_is_framed_along_its_letters() {
    use crate::symbols::Anchor;
    // P22d: a text turned by 90° runs upwards from its point; its box turns with it.
    let mut u = symbol();
    u.prims.push(Prim::Text { pos: p(20.0, 10.0), text: "Lampe".into(), size: 2.0, anchor: Anchor::Left, angle: Some(90.0), color: None, valign: crate::symbols::VAlign::Middle, width_factor: 1.0 });
    let c = outline(&u.prims[3]).unwrap();
    let w = super::super::text_width("Lampe", 2.0);
    assert!((c[1].y - (10.0 - w)).abs() < 1e-3 && (c[1].x - 18.75).abs() < 1e-3, "{c:?}");
    let r = frame(&u, &[Hit::Prim(3)]).unwrap();
    assert!(r.min.y <= 10.0 - w + 1e-3 && r.max.y >= 10.0 - 1e-3 && r.width() < 3.0, "the frame stands upright: {r:?}");
    assert_eq!(inside(&u, R { min: p(18.0, 10.0 - w - 1.0), max: p(22.0, 11.0) }), [Hit::Prim(3)]);
}

#[test]
fn the_frame_of_attribute_blocks_lies_around_their_texts() {
    // Mouse finding P27 (G17): the texts of an I/O point were framed at the origin, not where
    // they stand.
    use crate::symbols::{Anchor, BlockAlign, BlockRow, PropertyBlock};
    let mut u = UserSymbol::default();
    let block = |x: f32| Prim::PropertyBlock(PropertyBlock { rows: vec![BlockRow::Property("io_address[1]".into())], pos: p(x, 20.0), step: p(0.0, 3.0), size: 2.5, anchor: Anchor::Left, angle: 0.0, align: BlockAlign::Start, color: None });
    let hits = vec![put(&mut u, block(30.0)), put(&mut u, block(42.0))];
    let r = frame(&u, &hits).expect("a frame");
    assert!(r.min.x >= 29.0 && r.max.x > 42.0, "{r:?}");
    assert!(r.min.y > 15.0 && r.max.y < 25.0, "{r:?}");
}

#[test]
fn the_frame_of_a_narrowed_text_is_narrow_too() {
    // Mouse finding P27 (G11): a text with width factor 0.5 was drawn half as wide, its frame
    // kept the whole width.
    let text = |w: f32| Prim::Text { pos: p(0.0, 0.0), text: "Text".into(), size: 5.0, anchor: crate::symbols::Anchor::Left, valign: Default::default(), angle: None, color: None, width_factor: w };
    let width = |w: f32| {
        let mut u = UserSymbol::default();
        let h = put(&mut u, text(w));
        frame(&u, &[h]).expect("a frame").width()
    };
    assert!((width(0.5) - width(1.0) / 2.0).abs() < 0.01, "{} {}", width(0.5), width(1.0));
}
