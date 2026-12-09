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
