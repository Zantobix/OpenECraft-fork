use super::*;

#[test]
fn looking_at_a_family_changes_nothing() {
    // Found in the test of 407eb2af: the editor showed "not saved" right after opening,
    // because the elements of the drawing were named while it was drawn.
    let prj = Project::default();
    for view in [View::Plan, View::Schematic] {
        let (orig, have) = drawing(&prj, &Doc::Family("socket.schuko".into()), view).unwrap();
        assert!(!have);
        let mut u = orig.clone();
        u.name_elements();
        assert_eq!(u, orig, "{view:?}");
    }
}

#[test]
fn a_surface_mounted_value_is_not_shown_in_a_flush_box() {
    // Review R33: Surface-mounted chosen, the 3D view said "Mounted on: flush box"
    // because the part of the number is the flush one.
    let flush_part = Some("Socket outlet, flush-mounted");
    assert!(!flush_mounted(&["surface".to_string()], flush_part));
    assert!(flush_mounted(&["flush".to_string()], None));
    assert!(flush_mounted(&[], flush_part));
    assert!(!flush_mounted(&[], Some("Socket outlet")));
}

#[test]
fn a_zero_point_picked_on_the_front_keeps_the_depth() {
    // Found while taking the pictures of R33.3: the click hits the front of the device,
    // the model went into the wall and was hidden.
    assert_eq!(picked_zero([0.0, 0.0, 0.0], [110.54, 53.61, 40.0]), [110.5, 53.6, 0.0]);
    assert_eq!(picked_zero([1.0, 2.0, -5.0], [3.0, 4.0, 40.0]), [3.0, 4.0, -5.0]);
}

#[test]
fn a_new_family_gets_a_number_a_choice_of_each_kind_and_a_yes_no() {
    // Review R33.15: the tutorial builds a family from scratch; its first variant `1`
    // becomes the number.
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    apply(&mut prj, &mut se, Edit::NewFamily).unwrap();
    let Doc::Family(k) = se.doc.clone() else { panic!("no family opened") };
    for kind in [NewParameter::Count, NewParameter::Exactly, NewParameter::AtMost, NewParameter::YesNo] {
        apply(&mut prj, &mut se, Edit::AddParameter(kind)).unwrap();
    }
    let kinds: Vec<_> = families::parameters(&prj, &k).into_iter().map(|p| (p.key.clone(), p.kind, p.default)).collect();
    assert!(kinds.iter().any(|(key, kind, _)| key == families::COUNT_PARAMETER && matches!(kind, families::ParamKind::Count { min: 1, max: 4 })), "{kinds:?}");
    assert_eq!(kinds.iter().filter(|(_, kind, _)| matches!(kind, families::ParamKind::Choice { .. })).count(), 2, "{kinds:?}");
    assert_eq!(kinds.iter().filter(|(_, kind, _)| matches!(kind, families::ParamKind::Bool)).count(), 1, "{kinds:?}");
    // The choice of exactly one has a default, the one of at most one none.
    let groups: Vec<_> = families::options(&prj, &k).iter().map(|(_, o)| o.group.clone()).filter(|g| !g.is_empty()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let kinds_of: Vec<_> = groups.iter().map(|g| families::choice_kind(&prj, &k, g)).collect();
    assert!(kinds_of.contains(&families::ChoiceKind::Exactly) && kinds_of.contains(&families::ChoiceKind::AtMost), "{kinds_of:?}");
    let exactly = &groups[kinds_of.iter().position(|x| *x == families::ChoiceKind::Exactly).unwrap()];
    assert!(!families::default_of(&prj, &k, exactly).is_empty());
    // Numbers are made, none is stored.
    assert!(families::get(&prj, &k).unwrap().variants.is_empty());
    assert!(families::placeable(&prj, &k));
}

#[test]
fn a_rectangle_is_listed_as_a_rectangle() {
    // Found while writing the tutorial of R33.15: a drawn rectangle was listed as a polygon.
    let rect = Prim::Poly { pts: vec![p(0.0, 0.0), p(4.0, 0.0), p(4.0, 3.0), p(0.0, 3.0)], closed: true, fill: false };
    assert_eq!(element_kind(&rect).1, tr("Rectangle"));
    let slanted = Prim::Poly { pts: vec![p(0.0, 0.0), p(4.0, 1.0), p(4.0, 3.0), p(0.0, 3.0)], closed: true, fill: false };
    assert_eq!(element_kind(&slanted).1, tr("Polygon"));
}

#[test]
fn an_element_put_under_a_number_goes_to_its_layer_and_back() {
    // R34.8: "count > 1" is a condition of an element; the layer of the number goes in at
    // the top, so the layer the element came from moves down by one.
    let el = Prim::Poly { pts: vec![p(0.0, 0.0), p(4.0, 0.0)], closed: false, fill: false };
    let mut u = UserSymbol::default();
    u.layers.push(SymbolLayer { key: "usb".into(), role: LayerRole::Option, prims: vec![el.clone()], ids: vec!["e1".into()], ..Default::default() });
    let (row, at) = set_condition(&mut u, Some(0), 0, ConditionTarget::Count(1)).unwrap();
    assert_eq!(at, 0);
    assert_eq!(u.layers[0].key, "count>1");
    assert_eq!(u.layers[0].prims, vec![el.clone()]);
    assert!(u.layers[1].prims.is_empty(), "taken from the layer of the value");
    assert_eq!(row, row_of_layer(&u.layers[0]));
    // Back to always: the common graphics.
    let (row, at) = set_condition(&mut u, Some(0), 0, ConditionTarget::Common).unwrap();
    assert_eq!((row, at), (Row::Base, 0));
    assert_eq!(u.prims, vec![el]);
}

#[test]
fn the_default_follows_the_bottom_value_when_the_values_are_reordered() {
    // R34.3: the values build on each other from the bottom up, the bottom one is the default.
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    apply(&mut prj, &mut se, Edit::NewFamily).unwrap();
    let Doc::Family(k) = se.doc.clone() else { panic!("no family opened") };
    apply(&mut prj, &mut se, Edit::AddParameter(NewParameter::Exactly)).unwrap();
    let group = families::options(&prj, &k).into_iter().map(|(_, o)| o.group.clone()).find(|g| !g.is_empty()).unwrap();
    let bottom = families::bottom_of(&prj, &k, &group);
    assert_eq!(families::default_of(&prj, &k, &group), bottom);
    apply(&mut prj, &mut se, Edit::MoveOption(bottom.clone(), true)).unwrap();
    let now = families::bottom_of(&prj, &k, &group);
    assert_ne!(now, bottom, "the values were reordered");
    assert_eq!(families::default_of(&prj, &k, &group), now);
    assert_eq!(families::default_choices(&prj, &k, &group), vec![now]);
}

#[test]
fn layers_are_repeated_per_piece_and_offset_in_each_drawing_on_its_own() {
    // R34.6: the offset is set per drawing, and which layers are repeated is chosen there.
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    apply(&mut prj, &mut se, Edit::NewFamily).unwrap();
    let Doc::Family(k) = se.doc.clone() else { panic!("no family opened") };
    apply(&mut prj, &mut se, Edit::AddParameter(NewParameter::Count)).unwrap();
    apply(&mut prj, &mut se, Edit::AddParameter(NewParameter::YesNo)).unwrap();
    let o = families::options(&prj, &k).into_iter().map(|(_, o)| o.key.clone()).find(|_| true).unwrap();
    let repeat = |prj: &Project, which: Drawing| {
        let sym = drawings::drawing_of(prj, &k, which);
        prj.symbols.iter().find(|u| u.key == sym).and_then(|u| u.layers.iter().find(|l| l.key == o)).and_then(|l| l.repeat)
    };
    apply(&mut prj, &mut se, Edit::RepeatLayer(Drawing::Plan, o.clone(), true)).unwrap();
    assert_eq!(repeat(&prj, Drawing::Plan).map(|r| (r.x, r.y)), Some((5.0, 0.0)));
    apply(&mut prj, &mut se, Edit::CountStep2d(Drawing::Plan, [0.0, 7.0])).unwrap();
    assert_eq!(repeat(&prj, Drawing::Plan).map(|r| (r.x, r.y)), Some((0.0, 7.0)));
    assert_eq!(repeat(&prj, Drawing::Schematic), None, "the other drawing keeps its own");
    apply(&mut prj, &mut se, Edit::RepeatLayer(Drawing::Plan, o.clone(), false)).unwrap();
    assert_eq!(repeat(&prj, Drawing::Plan), None);
}

#[test]
fn the_copies_of_a_layer_repeated_per_piece_are_seen_while_it_is_edited() {
    // Found while taking the pictures of R34.6: with three pieces shown, the edited layer
    // was drawn once; its copies are drawn derived beside it.
    let el = Prim::Poly { pts: vec![p(0.0, 0.0), p(4.0, 0.0)], closed: false, fill: false };
    let mut l = SymbolLayer { key: "count>1".into(), role: LayerRole::Option, prims: vec![el], ..Default::default() };
    assert!(repeat_copies(&l, 3).is_empty(), "not repeated");
    l.repeat = Some(openecraft_core::geom::P { x: 5.0, y: 0.0 });
    let copies = repeat_copies(&l, 3);
    assert_eq!(copies.len(), 2);
    let Prim::Poly { pts, .. } = &copies[1] else { panic!("{copies:?}") };
    assert_eq!((pts[0].x, pts[1].x), (10.0, 14.0));
    assert!(repeat_copies(&l, 1).is_empty());
}

#[test]
fn the_copies_of_a_repeated_layer_are_seen_while_another_one_is_edited() {
    // Found while taking the pictures of R34.16: the common graphics with three pieces
    // shown drew the layer repeated per piece once.
    let el = Prim::Poly { pts: vec![p(0.0, 0.0), p(4.0, 0.0)], closed: false, fill: false };
    let count = SymbolLayer { key: "count>1".into(), role: LayerRole::Option, prims: vec![el.clone()], repeat: Some(openecraft_core::geom::P { x: 5.0, y: 0.0 }), ..Default::default() };
    let usb = SymbolLayer { key: "usb".into(), role: LayerRole::Option, prims: vec![el], ..Default::default() };
    let layers = vec![count, usb];
    assert_eq!(copies_seen(&layers, None, (&["3"], &[]), 3).len(), 2, "common graphics");
    assert_eq!(copies_seen(&layers, Some(1), (&["3"], &[]), 3).len(), 2, "another layer edited");
    assert!(copies_seen(&layers, None, (&["1"], &[]), 1).is_empty(), "one piece");
}
