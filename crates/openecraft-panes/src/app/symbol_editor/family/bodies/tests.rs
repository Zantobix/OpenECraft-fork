use super::*;

#[test]
fn bodies_are_added_after_the_one_chosen_moved_duplicated_and_removed() {
    let mut b: Vec<Body> = Vec::new();
    assert_eq!(apply(&mut b, &BodyOp::Add(NewBody::Box), None), Some(0));
    assert_eq!(apply(&mut b, &BodyOp::Add(NewBody::Cylinder), Some(0)), Some(1));
    assert!(matches!(b[1].shape, Shape::Cylinder { .. }));
    assert_eq!(apply(&mut b, &BodyOp::Move(1, false), Some(1)), Some(0));
    assert!(matches!(b[0].shape, Shape::Cylinder { .. }));
    assert_eq!(apply(&mut b, &BodyOp::Move(1, true), Some(1)), Some(1), "the top one stays");
    assert_eq!(apply(&mut b, &BodyOp::Duplicate(0), Some(0)), Some(1));
    assert_eq!((b.len(), &b[0], &b[1]), (3, &b[1].clone(), &b[0].clone()));
    assert_eq!(apply(&mut b, &BodyOp::Remove(2), Some(2)), Some(1));
    assert_eq!(apply(&mut b, &BodyOp::Remove(0), Some(0)), Some(0));
    assert_eq!(apply(&mut b, &BodyOp::Remove(0), Some(0)), None);
    assert!(b.is_empty());
}

#[test]
fn the_ribbon_adds_an_extrusion_and_sets_the_join_and_the_repeat_of_the_chosen_body() {
    let mut b: Vec<Body> = Vec::new();
    assert_eq!(apply(&mut b, &BodyOp::Add(NewBody::Extrusion), None), Some(0));
    assert!(matches!(&b[0].shape, Shape::Extrusion { outline, .. } if outline.len() == 4));
    assert_eq!(apply(&mut b, &BodyOp::Join(0, Join::Difference), Some(0)), Some(0));
    assert_eq!(b[0].join, Join::Difference);
    assert_eq!(repeat_of(&b[0]), Repeat::Once);
    apply(&mut b, &BodyOp::Repeat(0, Repeat::PerCount), Some(0));
    assert_eq!((b[0].repeat.as_str(), b[0].grow.as_str(), b[0].step), ("count", "", [10.0, 0.0, 0.0]), "a step of one width");
    b[0].step = [71.0, 0.0, 0.0];
    apply(&mut b, &BodyOp::Repeat(0, Repeat::Grows), Some(0));
    assert_eq!((b[0].repeat.as_str(), b[0].grow.as_str(), b[0].step), ("", "count-1", [71.0, 0.0, 0.0]), "a step of its own is kept");
    assert_eq!(repeat_of(&b[0]), Repeat::Grows);
    apply(&mut b, &BodyOp::Repeat(0, Repeat::Once), Some(0));
    assert_eq!(repeat_of(&b[0]), Repeat::Once);
    assert_eq!(apply(&mut b, &BodyOp::Join(5, Join::Union), Some(0)), Some(0), "no such body: nothing changes");
}

#[test]
fn the_bodies_are_grouped_by_their_condition_and_named_in_words() {
    // R33.7: always there first, then each condition once.
    let b = |when: &[&str]| Body { when: when.iter().map(|w| w.to_string()).collect(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let list = [b(&[]), b(&["usb"]), b(&[]), b(&["usb"]), b(&["!ip44"])];
    let g = groups(&list);
    assert_eq!(g.iter().map(|(_, l)| l.clone()).collect::<Vec<_>>(), [vec![0, 2], vec![1, 3], vec![4]]);
    let prj = Project::default();
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || {
        assert_eq!(condition_text(&prj, "socket.schuko", &["usb".into()]), "USB charger");
        assert_eq!(condition_text(&prj, "socket.schuko", &["ip44|ip55".into(), "!spd".into()]), "IP44 with hinged lid or IP55 with hinged lid · not Surge protection");
        assert_eq!(kind_text(&Body { repeat: "count".into(), join: Join::Difference, ..Body::new(Shape::Box { size: [1.0; 3] }) }), "Box · per piece · cut away");
    });
}

#[test]
fn a_click_on_the_model_picks_the_body_from_the_zero_point() {
    // R33.8, R33.3: the model is drawn from the zero point, the ray is given in its
    // coordinates.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = vec![Body { name: "Plate".into(), at: [0.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [80.0, 80.0, 10.0] }) }];
    f.zero = [40.0, 40.0, 0.0];
    families::define(&mut prj, f).unwrap();
    let (i, at) = picked(&prj, k, ("1", &[]), ([0.0, 0.0, 100.0], [0.0, 0.0, -1.0])).unwrap();
    assert_eq!(i, 0);
    assert!((at[0] - 40.0).abs() < 1e-3 && (at[2] - 10.0).abs() < 1e-3, "{at:?}");
    let m = model(&prj, k, ("1", &[]), (&Row::Base, Some(0), false, true)).unwrap();
    assert!(m.colors.iter().all(|c| *c == CHOSEN));
    assert!((m.bounds().0[0] + 40.0).abs() < 1e-3);
}

#[test]
fn bodies_of_other_rows_are_drawn_derived_unless_the_preview_is_full() {
    // R34.19: as the grey (blue) elements of a drawing; the full preview draws all as they are.
    let always = Body::new(Shape::Box { size: [1.0; 3] });
    let usb = Body { when: vec!["usb".into()], ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let per = Body { repeat: "count".into(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let list = [always.clone(), usb.clone(), per.clone()];
    let t = tinted(&list, &Row::Base, None);
    assert_eq!(t[0].color, always.color, "the common graphics edit what is always there");
    assert_ne!(t[1].color, usb.color);
    let t = tinted(&list, &Row::Option("usb".into()), Some(2));
    assert_eq!((t[1].color, t[2].color), (usb.color, CHOSEN));
    assert_ne!(t[0].color, always.color);
    assert!(own_body(&per, &Row::Variant("2".into())) && !own_body(&usb, &Row::Variant("2".into())));
    assert!(mentions(&["!pin".into()], "pin") && mentions(&["count>1".into()], "count") && !mentions(&["usb".into()], "us"));
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = list.to_vec();
    families::define(&mut prj, f).unwrap();
    let full = model(&prj, k, ("1", &["usb".to_string()]), (&Row::Base, None, true, true)).unwrap();
    assert!(full.colors.iter().all(|c| *c == always.color));
}

#[test]
fn a_dragged_body_snaps_to_the_points_of_others_else_to_the_grid() {
    // R34.13.
    assert_eq!(snap_value(10.3, &[40.0, 11.0], 1.0, 1.5), 11.0);
    assert_eq!(snap_value(17.4, &[40.0, 11.0], 1.0, 1.5), 17.0);
    assert_eq!(snap_value(-2.6, &[], 0.5, 1.5), -2.5);
}

#[test]
fn places_count_from_the_zero_point_and_the_arrows_start_where_the_body_lies() {
    // R34.12: a frame at 0 of the bodies with the zero point in the middle lies at -40;
    // moved out by 28 for a surface-mounted one, its arrows start there.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = vec![Body { raise: "28*surface".into(), ..Body::new(Shape::Box { size: [80.0, 80.0, 2.0] }) }];
    f.zero = [40.0, 40.0, 0.0];
    families::define(&mut prj, f).unwrap();
    assert_eq!(anchor(&prj, k, ("1", &[]), 0), Some([-40.0, -40.0, 0.0]));
    assert_eq!(anchor(&prj, k, ("1", &["surface".to_string()]), 0), Some([-40.0, -40.0, 28.0]));
    // The snap points are given from the zero point too.
    let pts = snaps(&prj, k, ("1", &[]), true);
    assert!(pts.iter().any(|(q, _)| *q == [0.0, 0.0, 2.0]), "middle of the front");
    // The names the conditions may use: the values and the constants.
    let names = known_names(&prj, "socket.type_e");
    assert!(names.contains(&"pin".to_string()) && names.contains(&"surface".to_string()));
}
