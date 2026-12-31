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
    // Nothing is chosen after a delete, as in 2D (B8.1, T2 of the cross-check after R55).
    assert_eq!(apply(&mut b, &BodyOp::Remove(2), Some(2)), None);
    assert_eq!(b.len(), 2);
    assert_eq!(apply(&mut b, &BodyOp::Remove(0), Some(0)), None);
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
    f.bodies = Some(vec![Body { name: "Plate".into(), at: [0.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [80.0, 80.0, 10.0] }) }]);
    f.zero = [40.0, 40.0, 0.0];
    families::define(&mut prj, f).unwrap();
    let (i, at) = picked(&prj, k, ("1", &[]), ([0.0, 0.0, 100.0], [0.0, 0.0, -1.0]), (&Row::Base, Shown::expert(false)), None).unwrap();
    assert_eq!(i, 0);
    assert!((at[0] - 40.0).abs() < 1e-3 && (at[2] - 10.0).abs() < 1e-3, "{at:?}");
    let m = model(&prj, k, ("1", &[]), (&Row::Base, Some(0)), Shown::canvas(true)).unwrap();
    assert!(m.colors.iter().all(|c| *c == CHOSEN));
    assert!((m.bounds().0[0] + 40.0).abs() < 1e-3);
}

#[test]
fn bodies_of_other_rows_are_drawn_as_they_are() {
    // Review R58.12 (B19, before R34.19 grey); review R60.3: what a value or variant inherits
    // from other rows is blue, taken over; in the base form nothing is inherited.
    let always = Body::new(Shape::Box { size: [1.0; 3] });
    let usb = Body { when: vec!["usb".into()], ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let per = Body { repeat: "count".into(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let list = [always.clone(), usb.clone(), per.clone()];
    let t = tinted(&list, &Row::Base, None, Some(Preview::default()));
    assert_eq!(t[0].color, always.color, "the common graphics edit what is always there");
    assert_eq!(t[1].color, usb.color);
    let t = tinted(&list, &Row::Option("usb".into()), Some(2), Some(Preview::default()));
    assert_eq!((t[1].color, t[2].color), (usb.color, CHOSEN));
    assert_eq!(t[0].color, crate::app::symbol_editor::marks::Mark::Taken.key(), "inherited: blue");
    assert_eq!(tinted(&list, &Row::Option("usb".into()), None, Some(Preview { inherited: false, ..Preview::default() }))[0].color, always.color, "blue switched off");
    assert!(own_body(&per, &Row::Variant("2".into())) && !own_body(&usb, &Row::Variant("2".into())));
    assert!(mentions(&["!pin".into()], "pin") && mentions(&["count>1".into()], "count") && !mentions(&["usb".into()], "us"));
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(list.to_vec());
    families::define(&mut prj, f).unwrap();
    let plain = Preview { derived: false, ..Default::default() };
    let full = model(&prj, k, ("1", &["usb".to_string()]), (&Row::Base, None), Shown::Preview(plain)).unwrap();
    assert!(full.colors.iter().all(|c| *c == always.color));
}

#[test]
fn the_previews_leave_out_the_blue_and_mark_the_copies_repeated_per_piece() {
    // Review R35.4: without the colour of what is derived, and with the copies of a body
    // repeated per piece in a colour of their own; each by itself.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let always = Body::new(Shape::Box { size: [1.0; 3] });
    let usb = Body { when: vec!["usb".into()], at: [5.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let per = Body { repeat: "count".into(), step: [3.0, 0.0, 0.0], at: [0.0, 5.0, 0.0], ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(vec![always.clone(), usb, per]);
    families::define(&mut prj, f).unwrap();
    let shown = ["usb".to_string()];
    let colours = |p: Preview| {
        let m = model(&prj, k, ("3", &shown), (&Row::Base, None), Shown::Preview(p)).unwrap();
        let mut c = m.colors.clone();
        c.dedup();
        (m.triangles.len(), c)
    };
    let (n, _) = colours(Preview { repeated: false, ..Default::default() });
    let (_, plain) = colours(Preview { derived: false, repeated: false, ..Default::default() });
    assert!(plain.iter().all(|c| *c == always.color));
    let (n2, marked) = colours(Preview { derived: false, repeated: true, ..Default::default() });
    assert_eq!(n2, n, "the same pieces, two of the three copies marked (concept v2 F1: no stripes)");
    assert!(marked.contains(&Mark::Repeated.fill()));
    let m = model(&prj, k, ("3", &shown), (&Row::Base, None), Shown::Preview(Preview { derived: false, repeated: true, ..Default::default() })).unwrap();
    // The copies right of the first piece only: x from 3 on.
    let first_x = |c: [u8; 3]| m.triangles.iter().zip(&m.colors).filter(|(_, x)| **x == c).flat_map(|(t, _)| t.iter().map(|i| m.vertices[*i as usize][0])).fold(f32::INFINITY, f32::min);
    assert!(first_x(Mark::Repeated.fill()) >= m.bounds().0[0] + 3.0 - 1e-3, "the second and the third copy");
}

#[test]
fn bodies_there_while_no_value_is_chosen_are_not_blue_in_the_common_graphics() {
    // Review R35.14: the well, the child protection, the earthing clips and the flush box
    // (`!ip44`, `!pin`, `!surface`) were blue in the common graphics with no value chosen.
    let b = |when: &[&str]| Body { when: when.iter().map(|w| w.to_string()).collect(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    assert!(own_body(&b(&["!ip44", "!ip55"]), &Row::Base));
    assert!(own_body(&b(&["!surface"]), &Row::Base));
    assert!(!own_body(&b(&["usb"]), &Row::Base), "a value");
    assert!(!own_body(&b(&["count>1"]), &Row::Base), "the number");
    assert!(!own_body(&b(&["!ip44", "spd"]), &Row::Base));
}

#[test]
fn a_dragged_body_snaps_to_the_points_of_others_else_to_the_grid() {
    // R34.13.
    assert_eq!(snap_value(10.3, &[40.0, 11.0], 1.0, 1.5), 11.0);
    assert_eq!(snap_value(17.4, &[40.0, 11.0], 1.0, 1.5), 17.0);
    assert_eq!(snap_value(-2.6, &[], 0.5, 1.5), -2.5);
}

#[test]
fn places_count_from_the_zero_point_and_the_arrows_start_at_the_middle_of_the_body() {
    // R34.12: a frame at 0 of the bodies with the zero point in the middle lies at -40;
    // moved out by 28 for a surface-mounted one, its arrows start there.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(vec![Body { raise: "28*surface".into(), ..Body::new(Shape::Box { size: [80.0, 80.0, 2.0] }) }]);
    f.zero = [40.0, 40.0, 0.0];
    f.zero_rules.clear();
    families::define(&mut prj, f).unwrap();
    // Review R41.19: the arrows start at the middle of the body, not at its corner.
    assert_eq!(anchor(&prj, k, ("1", &[]), (&Row::Base, 0)), Some([0.0, 0.0, 1.0]));
    assert_eq!(anchor(&prj, k, ("1", &["surface".to_string()]), (&Row::Base, 0)), Some([0.0, 0.0, 29.0]));
    // The snap points are given from the zero point too.
    let pts = snaps(&prj, k, ("1", &[]), None);
    assert!(pts.iter().any(|(q, _)| *q == [0.0, 0.0, 2.0]), "middle of the front");
    // The names the conditions may use: the values and the constants.
    let names = known_names(&prj, "socket.type_e");
    assert!(names.contains(&"pin".to_string()) && names.contains(&"surface".to_string()));
}

#[test]
fn the_names_of_the_built_in_bodies_are_known_and_the_hint_says_the_same_as_the_check() {
    // Review R35.7: the condition `ip44|ip55|lid` of the hinged lid was read out as
    // "… or lid" while the check said "Unknown name: lid"; the hinged lid is part of IP44
    // and IP55 since R31.8, so `lid` is gone from the built-in bodies, and a name the
    // check does not know is marked in the hint too.
    let prj = Project::default();
    for k in ["socket.schuko", "socket.type_e"] {
        let names = known_names(&prj, k);
        let known: Vec<&str> = names.iter().map(String::as_str).collect();
        for b in families::bodies_of(&prj, k) {
            assert!(openecraft_parts::bodies::check_condition(&b.when, &known).is_empty(), "{k} {}: {:?}", b.name, b.when);
            for n in [&b.repeat, &b.grow, &b.shift, &b.raise] {
                assert!(openecraft_parts::bodies::check_number(n, &known).is_empty(), "{k} {}: {n}", b.name);
            }
        }
    }
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || {
        let when = vec!["ip44|ip55|lid".to_string()];
        assert_eq!(condition_text(&prj, "socket.schuko", &when), "IP44 with hinged lid or IP55 with hinged lid or lid (unknown)");
        let names = known_names(&prj, "socket.schuko");
        let known: Vec<&str> = names.iter().map(String::as_str).collect();
        assert_eq!(openecraft_parts::bodies::check_condition(&when, &known), [openecraft_parts::bodies::Problem::Unknown("lid".into())]);
    });
}

#[test]
fn the_constants_of_the_bodies_are_named_and_the_cee_socket_outlet_has_bodies_of_its_own() {
    // Open points of review R34: the groups of the bodies were titled "pin" and "not pin",
    // and the CEE socket outlet was drawn with the bodies of the outlets with earthing clips.
    let prj = Project::default();
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        assert_eq!(condition_text(&prj, "socket.schuko", &["!pin".into()]), tr_fmt!("not {}", "Erdstift"));
        assert_eq!(condition_text(&prj, "socket.type_e", &["pin".into()]), "Erdstift");
    });
    let cee = families::bodies_of(&prj, "socket.cee");
    assert!(!cee.is_empty() && cee.iter().all(|b| !b.name.contains("Earthing")), "{:?}", cee.iter().map(|b| &b.name).collect::<Vec<_>>());
    let names = known_names(&prj, "socket.cee");
    let known: Vec<&str> = names.iter().map(String::as_str).collect();
    assert!(cee.iter().all(|b| openecraft_parts::bodies::check_condition(&b.when, &known).is_empty()));
    assert!(family_mesh(&prj, &Doc::Family("socket.cee".into()), ("16a", &[]), None).is_some_and(|m| !m.triangles.is_empty()));
}

#[test]
fn the_raw_view_draws_the_bodies_of_the_row_once_and_picks_only_them() {
    // Review R36.4: by default the 3D view shows what is edited – the bodies of the row
    // chosen, each once, not in blue; a click meets only them.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let always = Body::new(Shape::Box { size: [10.0; 3] });
    let usb = Body { when: vec!["usb".into()], at: [50.0, 0.0, 0.0], color: [10, 200, 10], ..Body::new(Shape::Box { size: [10.0; 3] }) };
    let per = Body { repeat: "count".into(), step: [20.0, 0.0, 0.0], at: [0.0, 50.0, 0.0], ..Body::new(Shape::Box { size: [10.0; 3] }) };
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(vec![always.clone(), usb.clone(), per]);
    families::define(&mut prj, f).unwrap();
    let shown = ["usb".to_string()];
    let row = Row::Option("usb".into());
    let one = openecraft_parts::bodies::mesh(std::slice::from_ref(&always), &openecraft_parts::bodies::Values::new()).triangles.len();
    let raw = model(&prj, k, ("3", &shown), (&row, None), Shown::canvas(false)).unwrap();
    assert_eq!(raw.triangles.len(), one, "only the USB body");
    assert!(raw.colors.iter().all(|c| *c == usb.color), "not blue");
    // The result: all bodies, the repeated one three times.
    let all = model(&prj, k, ("3", &shown), (&row, None), Shown::Preview(Preview { derived: false, ..Preview::default() })).unwrap();
    assert_eq!(all.triangles.len(), 5 * one);
    // Review R37.11: with the context the rest of the base configuration, each body once,
    // not to be chosen; R38.9, R38.17: grey and yellow striped, so that its edges are seen;
    // the value edited in its colours.
    let context = model(&prj, k, ("3", &shown), (&row, None), Shown::canvas(true)).unwrap();
    assert_eq!(context.colors.iter().filter(|c| **c == usb.color).count(), one);
    assert!(context.colors.contains(&Mark::Taken.fill()) && !context.colors.contains(&always.color), "inherited: blue (review R60.3)");
    // Review R55.9: the body repeated per piece (y from 50) with its further pieces, 20 mm
    // apart, pale (the mark of the further pieces).
    let zero = families::zero_of(&prj, k);
    let per_x = context.vertices.iter().filter(|v| v[1] + zero[1] > 49.0).map(|v| v[0] + zero[0]).fold(f32::NEG_INFINITY, f32::max);
    assert!((per_x - 50.0).abs() < 1e-3, "the further pieces too: {per_x}");
    // The variant row (the number): the repeated body with its pieces, the further ones grey,
    // in the context as well (B19, review R58.12).
    let raw = model(&prj, k, ("3", &shown), (&Row::Variant("3".into()), None), Shown::canvas(false)).unwrap();
    assert_eq!(raw.triangles.len(), 3 * one);
    assert!(raw.colors.contains(&Mark::Repeated.fill()) && context.colors.contains(&Mark::Repeated.fill()));
    // The body chosen is drawn too; a click through the body always there meets nothing
    // while it is not drawn.
    let ray = ([5.0, 5.0, 100.0], [0.0, 0.0, -1.0]);
    let zero = families::zero_of(&prj, k);
    let ray = ([ray.0[0] - zero[0], ray.0[1] - zero[1], ray.0[2] - zero[2]], ray.1);
    assert_eq!(picked(&prj, k, ("3", &shown), ray, (&row, Shown::canvas(true)), None).map(|(i, _)| i), Some(0));
    assert_eq!(picked(&prj, k, ("3", &shown), ray, (&row, Shown::canvas(false)), None), None);
    assert_eq!(picked(&prj, k, ("3", &shown), ray, (&row, Shown::canvas(false)), Some(0)).map(|(i, _)| i), Some(0));
    // Review R55.9: a click on a further piece chooses the body repeated.
    let copy = ([45.0 - zero[0], 55.0 - zero[1], 100.0 - zero[2]], [0.0, 0.0, -1.0]);
    assert_eq!(picked(&prj, k, ("3", &shown), copy, (&row, Shown::canvas(true)), None).map(|(i, _)| i), Some(2));
    assert_eq!(picked(&prj, k, ("3", &shown), copy, (&Row::Base, Shown::expert(false)), None).map(|(i, _)| i), Some(2));
    assert!(snaps(&prj, k, ("3", &shown), Some((&row, None))).iter().all(|(_, i)| *i == 1));
}

/// The texts a piece of interface shows.
fn texts_of(add: impl FnMut(&mut egui::Ui)) -> Vec<String> {
    let ctx = egui::Context::default();
    let mut add = add;
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| add(ui));
    out.textures_delta.clear();
    out.shapes.iter().filter_map(|c| match &c.shape {
        egui::Shape::Text(t) => Some(t.galley.text().to_string()),
        _ => None,
    }).collect()
}

#[test]
fn the_fields_of_a_place_a_size_and_a_step_name_their_axes() {
    // Review R38.12: three numbers side by side, which is which?
    let texts = texts_of(|ui| {
        triple(ui, &mut [1.0, 2.0, 3.0], true);
    });
    // B9.3: the name of each axis before its field (the one field of a number, B9.1).
    let all = texts.concat();
    let at = |c: char| all.find(c).unwrap_or(usize::MAX);
    assert!(at('x') < at('1') && at('1') < at('y') && at('y') < at('2') && at('2') < at('z') && at('z') < at('3'), "{all}");
    let step = super::super::props_ui::schema().prop(openecraft_core::families::schema::ElementKind::Body, openecraft_parts::rules::STEP).unwrap();
    let names = super::super::expert::value_names(&[], &openecraft_core::families::rules::Target::Body(0), openecraft_parts::rules::STEP);
    let texts = texts_of(|ui| {
        let mut v = "4; 0; 0".to_string();
        super::super::props_ui::named_field(ui, egui::Id::unique("step"), step, (&["x", "y", "z"], openecraft_core::families::schema::ADVANCED), &mut v, (&names, &[]));
    });
    let all = texts.concat();
    // The vector field of the field set (B9.3): the name of the axis before its number, the
    // number as the language writes it.
    assert!(all.starts_with("x4") && all.contains("y0") && all.contains("z0"), "{texts:?}");
}

#[test]
fn bodies_a_value_changes_are_chosen_and_marked_as_changed() {
    // Review R38.10: with a value edited only the bodies it adds could be chosen; those it
    // moves out, grows or colours are changed by it too.
    let frame = Body { raise: "28*surface".into(), ..Body::new(Shape::Box { size: [10.0, 10.0, 2.0] }) };
    let lid = Body { changes: vec![openecraft_parts::bodies::BodyChange { when: vec!["ip55".into()], color: Some([1, 2, 3]), ..Default::default() }], at: [20.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [10.0, 10.0, 2.0] }) };
    let housing = Body { when: vec!["surface".into()], at: [40.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [10.0, 10.0, 2.0] }) };
    let surface = Row::Option("surface".into());
    assert!(changed_body(&frame, &surface) && !changed_body(&housing, &surface) && !changed_body(&lid, &surface));
    assert!(changed_body(&lid, &Row::Option("ip55".into())) && !changed_body(&frame, &Row::Option("ip5".into())));
    assert!(!changed_body(&frame, &Row::Base));
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(vec![frame, lid, housing]);
    families::define(&mut prj, f).unwrap();
    let shown = ["surface".to_string()];
    let m = model(&prj, k, ("1", &shown), (&surface, None), Shown::canvas(false)).unwrap();
    assert!(m.colors.contains(&Mark::Changed.fill()), "the frame hatched");
    assert!(!m.colors.contains(&Mark::Hidden.fill()), "no context");
    // Picked and snapped to like the bodies of the value.
    let (list, _) = drawn_bodies(&families::bodies_of(&prj, k), (&surface, None), true);
    assert_eq!(list.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 2]);
}

#[test]
fn what_a_value_changes_of_a_body_taken_over_is_shown_and_listed() {
    // Reviews R38.13 and R39.9: the body taken over is edited with the value, its change
    // listed with the value and taken back there.
    let prj = Project::default();
    let mut b = Body::new(Shape::Box { size: [1.0; 3] });
    let mut edited = b.changed_by_value("ip55");
    let mut changed = false;
    let ctx = egui::Context::default();
    let texts = |out: &egui::FullOutput| -> Vec<String> {
        out.shapes.iter().filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        }).collect()
    };
    // S10, B10: in the layer of the value the window shows the rows of the value's context.
    let mut edits = Vec::new();
    let row = Row::Option("ip55".into());
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        body_settings(ui, &prj, ("socket.schuko", &row), 0, ("1", &[]), crate::app::symbol_editor::Level::Advanced, &mut edits);
    });
    out.textures_delta.clear();
    assert!(edits.is_empty(), "nothing changes by looking");
    assert!(texts(&out).iter().any(|t| t.starts_with("Taken over")), "{:?}", texts(&out));
    edited.color = [9, 9, 9];
    edited.set_size([2.0; 3]);
    b.set_change_by("ip55", &edited);
    assert_eq!(b.changes.len(), 1);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        changed |= changes_list(ui, &prj, ("socket.schuko", &[]), &mut b);
    });
    out.textures_delta.clear();
    assert!(texts(&out).iter().any(|t| t == "With values"), "the change is listed: {:?}", texts(&out));
}

#[test]
fn the_context_repeated_per_piece_is_drawn_as_it_is_with_its_further_pieces_grey() {
    // Review R58.12 (B19, before R41.7, R41.10 grey): what is inherited is drawn as it is, its
    // further pieces grey and dashed, on the drawing area as in the preview.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let per = Body { repeat: "count".into(), step: [20.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [10.0; 3] }) };
    let usb = Body { when: vec!["usb".into()], at: [0.0, 30.0, 0.0], ..Body::new(Shape::Box { size: [10.0; 3] }) };
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(vec![per, usb]);
    families::define(&mut prj, f).unwrap();
    let m = model(&prj, k, ("2", &["usb".to_string()]), (&Row::Option("usb".into()), None), Shown::canvas(true)).unwrap();
    assert!(!m.colors.contains(&Mark::Hidden.fill()) && m.colors.contains(&Mark::Repeated.fill()));
    // In the preview with the copies marked: the first piece as it is, the second a copy.
    let pv = Preview { derived: true, repeated: true, ..Preview::default() };
    let m = model(&prj, k, ("2", &["usb".to_string()]), (&Row::Option("usb".into()), None), Shown::Preview(pv)).unwrap();
    assert!(!m.colors.contains(&Mark::Hidden.fill()) && m.colors.contains(&Mark::Repeated.fill()));
}

#[test]
fn a_copy_whose_bodies_are_all_deleted_has_none_and_does_not_take_its_bases_again() {
    // Review R39.13: deleting the last body brought all those of the base family back.
    let mut prj = Project::default();
    let copy = families::derive(&prj, families::get(&prj, "socket.schuko").unwrap());
    let k = copy.key.clone();
    prj.property_db.families.push(copy);
    let n = families::bodies_of(&prj, &k).len();
    assert!(n > 1, "taken over from the base family");
    families::own_bodies(&mut prj, &k).unwrap().truncate(1);
    assert_eq!(families::bodies_of(&prj, &k).len(), 1);
    families::own_bodies(&mut prj, &k).unwrap().clear();
    assert!(families::bodies_of(&prj, &k).is_empty(), "none, not those of the base again");
    let saved = serde_json::to_string(families::get(&prj, &k).unwrap()).unwrap();
    let back: openecraft_core::model::families::DeviceFamily = serde_json::from_str(&saved).unwrap();
    assert_eq!(back.bodies, Some(Vec::new()), "kept as none when saved");
}

#[test]
fn a_family_may_be_mounted_on_several_and_is_drawn_on_the_first() {
    // Review R39.21: a luminaire for the wall and the ceiling.
    let list = families::mountings("ceiling, wall,ceiling,nothing");
    assert_eq!(list, [families::Mounting::Ceiling, families::Mounting::Wall]);
    assert_eq!(families::mounting_text(&list), "ceiling,wall");
    let prj = Project::default();
    assert_eq!(families::mountings_of(&prj, "light"), [families::Mounting::Ceiling, families::Mounting::Wall]);
    assert_eq!(families::mounting_of(&prj, "light"), Some(families::Mounting::Ceiling));
}

#[test]
fn the_connections_are_one_list_placed_in_3d_with_their_conditions() {
    // Reviews R39.1, R39.20: the names of the schematic's connection points, a point on the
    // 3D model each; an own list is all of them (R39.18), made from the base's.
    use openecraft_core::model::families::Connection;
    let mut prj = Project::default();
    let copy = families::derive(&prj, families::get(&prj, "socket.schuko").unwrap());
    let k = copy.key.clone();
    prj.property_db.families.push(copy);
    let base: Vec<Connection> = families::connections_of(&prj, &k);
    let own = families::own_connections(&mut prj, &k).unwrap();
    assert_eq!(own.len(), 3);
    // Concept v2 0.6: a list of its own keeps only the names, every field inherited.
    assert!(own.iter().all(|c| c.at.is_none()));
    own[0].at = Some([1.0, 2.0, 3.0]);
    own.push(Connection { name: "USB".into(), at: Some([0.0; 3]), when: vec!["usb".into()], ..Default::default() });
    let pe = base[2].at.unwrap();
    let choice = families::choice(&prj, &k, "1", &[]);
    let zero = families::zero_of(&prj, &k);
    let points = families::connection_points(&prj, &choice);
    let at = |q: [f32; 3]| [q[0] - zero[0], q[1] - zero[1], q[2] - zero[2]];
    // A point not set is that of the base family.
    let n = base[1].at.unwrap();
    assert_eq!(points, [("L".to_string(), at([1.0, 2.0, 3.0])), ("N".to_string(), at(n)), ("PE".to_string(), at(pe))], "not chosen left out");
    let names: Vec<String> = families::connections_of(&prj, &k).into_iter().map(|c| c.name).collect();
    // A connection removed stays removed.
    families::own_connections(&mut prj, &k).unwrap().retain(|c| c.name != "N");
    let after: Vec<String> = families::connections_of(&prj, &k).into_iter().map(|c| c.name).collect();
    assert_eq!(after, ["L", "PE", "USB"]);
    assert_eq!(names, ["L", "N", "PE", "USB"]);
}

#[test]
fn the_key_delete_removes_the_body_chosen_or_leaves_it_out_with_the_value() {
    // Review R39.14: type E takes its bodies from type F.
    let prj = Project::default();
    let k = "socket.type_e";
    let n = families::bodies_of(&prj, k).len();
    // Inherited from the base family, body by body (concept v2 3.6): hidden, not a list of
    // its own.
    let seen = |own: &DeviceFamily| families::with_body_overrides(&families::bodies_of(&prj, &own.parent), &own.body_overrides);
    let own = deleted(&prj, k, &Row::Base, 0).unwrap();
    assert!(own.bodies.is_none() && own.body_overrides.iter().any(|b| b.hidden), "{:?}", own.body_overrides);
    assert_eq!(seen(&own).len(), n - 1);
    let own = deleted(&prj, k, &Row::Option("usb".into()), 0).unwrap();
    let list = seen(&own);
    assert_eq!(list.len(), n);
    let view = openecraft_core::families::rules::view(&prj, k, &list[0]);
    assert!(view.when.contains(&"!usb".to_string()), "{:?}", list[0]);
    assert!(deleted(&prj, k, &Row::Base, n).is_none());
}

#[test]
fn of_two_bodies_of_the_same_name_the_one_deleted_goes() {
    // Review R50.1: deleting the upper earthing clip took the lower one away; two clips of the
    // same name in type F, taken over by type E.
    let mut prj = Project::default();
    let clip = |y: f32| Body { name: "Earthing clip".into(), at: [36.0, y, 4.0], ..Body::new(Shape::Box { size: [8.0, 3.0, 4.0] }) };
    families::set_bodies(&mut prj, "socket.schuko", vec![clip(21.0), clip(56.0)]).unwrap();
    let k = "socket.type_e";
    let list = families::bodies_of(&prj, k);
    let clips: Vec<usize> = list.iter().enumerate().filter(|(_, b)| b.name == "Earthing clip").map(|(i, _)| i).collect();
    assert_eq!(clips.len(), 2);
    for (gone, stays) in [(clips[1], clips[0]), (clips[0], clips[1])] {
        let own = deleted(&prj, k, &Row::Base, gone).unwrap();
        let seen = families::with_body_overrides(&families::bodies_of(&prj, &own.parent), &own.body_overrides);
        let left: Vec<&Body> = seen.iter().filter(|b| b.name == "Earthing clip").collect();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].at, list[stays].at, "the other clip stays");
    }
}

#[test]
fn a_body_made_while_a_value_is_edited_belongs_to_that_value_alone() {
    // Review R41.21: a body set in an option was one of the common graphics as well (the
    // option showed it as taken over, the base had it too).
    let row = Row::Option("spd".into());
    let mut list: Vec<Body> = Vec::new();
    let at = apply(&mut list, &BodyOp::AddWhen(NewBody::Box, condition_of_row(&row)), None).unwrap();
    assert_eq!(list[at].when, vec!["spd".to_string()]);
    assert!(own_body(&list[at], &row), "the option's own body");
    assert!(!own_body(&list[at], &Row::Base), "not in the common graphics");
    assert!(condition_of_row(&Row::Base).is_empty());
    assert_eq!(condition_of_row(&Row::Option("count>1".into())), vec!["count>1".to_string()]);
    assert_eq!(condition_of_row(&Row::Variant("2".into())), vec!["count=2".to_string()]);
}

#[test]
fn a_body_put_after_the_pieces_is_moved_on_by_the_number() {
    // Review R41.20: a surge protection module made by the user sits after the outlets,
    // not between the copies.
    let mut list = vec![Body::new(Shape::Box { size: [71.0, 71.0, 10.0] })];
    apply(&mut list, &BodyOp::Repeat(0, Repeat::After), Some(0));
    assert_eq!(repeat_of(&list[0]), Repeat::After);
    assert_eq!((list[0].shift.as_str(), list[0].repeat.as_str(), list[0].step), ("count", "", [71.0, 0.0, 0.0]));
    let two = openecraft_parts::bodies::Values::from([("count".to_string(), 2.0)]);
    let (lo, _) = openecraft_parts::bodies::mesh(&list, &two).bounds();
    assert_eq!(lo[0], 142.0, "after two pieces");
    apply(&mut list, &BodyOp::Repeat(0, Repeat::Once), Some(0));
    assert!(list[0].shift.is_empty());
}

#[test]
fn a_body_repeated_once_more_for_a_value_is_not_changed_by_it() {
    // Review R42.2: the flush box of the socket outlet is repeated `count+spd` times; with
    // the surge protection edited it was hatched as changed, though no value changes it.
    let k = "socket.schuko";
    let prj = Project::default();
    let all = families::bodies_of(&prj, k);
    let flush = all.iter().find(|b| b.repeat == "count+spd").expect("the flush box of the built-in socket outlet");
    let frame = all.iter().find(|b| b.grow == "count+spd-1" && b.when.is_empty()).expect("the frame");
    let spd = Row::Option("spd".into());
    assert!(!changed_body(flush, &spd), "repeated once more, not changed");
    assert!(changed_body(frame, &spd), "the frame grows with the value: changed");
    let tinted = tinted(std::slice::from_ref(flush), &spd, None, Some(Preview::default()));
    assert_eq!(tinted[0].color, crate::app::symbol_editor::marks::Mark::Taken.key(), "inherited (blue), as the other bodies the value leaves alone");
}

#[test]
fn the_marks_of_a_row_say_how_it_repeats_and_with_which_value_it_changes() {
    // Review R44.8: the labels of the structure ("grows", "IP55").
    let prj = Project::default();
    let mut b = Body { grow: "count-1".into(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    b.changes.push(openecraft_parts::bodies::BodyChange { when: vec!["ip55".into()], color: Some([1, 2, 3]), ..Default::default() });
    let marks = row_marks(&prj, "none", &b, crate::app::symbol_editor::family::structure::Shown::ALL);
    assert_eq!(marks.iter().map(|(_, t)| *t).collect::<Vec<_>>(), vec![Tag::Repeat, Tag::Changed]);
    assert!(marks[1].0.contains("ip55"), "{marks:?}");
    // Review R47.28 (concept v3 F16): only the value, without "with".
    assert!(!marks[1].0.starts_with("with "), "{marks:?}");
}

#[test]
fn two_values_changing_one_field_are_shown_with_the_one_that_wins() {
    // Review R44.10, concept v2 3.5: the first change that holds wins; the hint says so.
    let prj = Project::default();
    let mut b = Body::new(Shape::Box { size: [1.0; 3] });
    for v in ["ip55", "surface"] {
        b.changes.push(openecraft_parts::bodies::BodyChange { when: vec![v.into()], color: Some([1, 2, 3]), ..Default::default() });
    }
    assert_eq!(field_changes(&b, Field::Colour).len(), 2);
    assert!(field_changes(&b, Field::Size).is_empty());
    let hint = conflict_text(&prj, "none", &b, Field::Colour).unwrap();
    assert!(hint.find("ip55") < hint.find("surface"), "{hint}");
    assert!(conflict_text(&prj, "none", &b, Field::Place).is_none());
    // Mock 13: Change the order lets the other win.
    assert!(swap_first_changes(&mut b, Field::Colour));
    let hint = conflict_text(&prj, "none", &b, Field::Colour).unwrap();
    assert!(hint.find("surface") < hint.find("ip55"), "{hint}");
    assert!(!swap_first_changes(&mut b, Field::Size));
}

#[test]
fn a_new_body_is_placed_as_before_the_redesign() {
    // Review R47.17 (concept v3 F18, replaces R46.1): a new body starts at the origin of
    // the model, as before the redesign, not at the zero point of the family.
    let mut list = Vec::new();
    let i = apply(&mut list, &BodyOp::Add(NewBody::Box), None).unwrap();
    assert_eq!(list[i].at, [0.0; 3]);
    let j = apply(&mut list, &BodyOp::AddWhen(NewBody::Cylinder, vec!["ip55".into()]), Some(i)).unwrap();
    assert_eq!(list[j].at, [0.0; 3]);
}

#[test]
fn a_body_goes_into_a_group_and_out_of_it_by_its_menu() {
    // Review R46.10: right click › Into group.
    let mut list = vec![Body::new(Shape::Box { size: [1.0; 3] })];
    assert_eq!(apply(&mut list, &BodyOp::IntoGroup(0, "g1".into()), None), Some(0));
    assert_eq!(list[0].group, "g1");
    apply(&mut list, &BodyOp::IntoGroup(0, String::new()), Some(0));
    assert!(list[0].group.is_empty());
}

#[test]
fn the_properties_of_a_body_name_no_layer_it_applies_in() {
    // Review R47.15 (concept v3 F13): no chip "Applies in …" in any level; a body of a
    // value in Advanced shows its condition with a lock and Edit in Expert.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let lid = Body { name: "Hinged lid".into(), when: vec!["ip44".into()], ..Body::new(Shape::Box { size: [60.0, 60.0, 8.0] }) };
    families::set_bodies(&mut prj, k, vec![Body::new(Shape::Box { size: [80.0, 80.0, 8.0] }), lid]).unwrap();
    let list = layered(&prj, k);
    let conditioned = list.iter().position(|b| !b.when.is_empty()).expect("a body with a condition");
    let plain = list.iter().position(|b| b.when.is_empty()).expect("a body of the base form");
    let texts = |i: usize, level: crate::app::symbol_editor::Level| {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            body_settings(ui, &prj, (k, &Row::Base), i, ("1", &[]), level, &mut Vec::new());
        });
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect::<Vec<_>>()
    };
    for level in crate::app::symbol_editor::Level::ALL {
        for i in [plain, conditioned] {
            assert!(!texts(i, level).iter().any(|t| t.starts_with("Applies in")), "{level:?}: {:?}", texts(i, level));
        }
    }
    let with = texts(conditioned, crate::app::symbol_editor::Level::Advanced);
    assert!(with.iter().any(|t| t == "Edit in Expert"), "{with:?}");
}

#[test]
fn the_menu_of_a_body_names_it_and_sets_when_it_is_seen() {
    // Mock e29 (O37): its name at the top, Visible when (Expert), Change with, Hide with,
    // Repeat and Join.
    let b = Body { name: "Frame".into(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let texts = |expert: bool| {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            body_menu(ui, (0, &b), &[], &[("ip55".into(), "IP55".into())], if expert { openecraft_core::families::schema::EXPERT } else { openecraft_core::families::schema::BASIC });
        });
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect::<Vec<_>>()
    };
    let all = texts(true);
    for t in ["Frame", "Visible when", "Change with", "Hide with", "Repeat", "Combination", "Into group"] {
        assert!(all.iter().any(|s| s == t), "{t}: {all:?}");
    }
    assert!(!texts(false).iter().any(|s| s == "Visible when" || s == "Belongs to"));
    // R48.14: Advanced has the same command under the name of 2D.
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        body_menu(ui, (0, &b), &[], &[("ip55".into(), "IP55".into())], openecraft_core::families::schema::ADVANCED);
    });
    out.textures_delta.clear();
    assert!(out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "Belongs to")));
    let mut list = vec![b.clone()];
    apply(&mut list, &BodyOp::HideWith(0, "ip55".into()), Some(0));
    apply(&mut list, &BodyOp::HideWith(0, "ip55".into()), Some(0));
    assert_eq!(list[0].when, ["!ip55"]);
    assert!(hidden_by(&list[0], "ip55"));
    apply(&mut list, &BodyOp::When(0, vec!["ip55".into()]), Some(0));
    assert_eq!(list[0].when, ["ip55"]);
    assert_eq!(apply(&mut list, &BodyOp::ChangeWith(0, "ip55".into()), None), Some(0));
    assert_eq!(list[0].when, ["ip55"], "a change with a value leaves the body as it is");
}

#[test]
fn the_menu_of_a_group_repeats_all_its_bodies() {
    // O43: Repeat for the group.
    let one = |g: &str| Body { group: g.into(), ..Body::new(Shape::Box { size: [2.0; 3] }) };
    let mut list = vec![one("g1"), one(""), one("g1")];
    apply(&mut list, &BodyOp::RepeatGroup("g1".into(), Repeat::PerCount), None);
    assert_eq!([repeat_of(&list[0]), repeat_of(&list[1]), repeat_of(&list[2])], [Repeat::PerCount, Repeat::Once, Repeat::PerCount]);
    apply(&mut list, &BodyOp::RepeatGroup(String::new(), Repeat::Grows), None);
    assert_eq!(repeat_of(&list[1]), Repeat::Once, "no group: nothing");
}

#[test]
fn a_luminaire_for_the_ceiling_or_the_wall_is_on_the_wall_only_in_its_variant_wall() {
    // Review R46.8: no wall behind a luminaire on the ceiling.
    use openecraft_core::families::Mounting;
    let prj = Project::default();
    assert_eq!(families::mounting_with(&prj, "light", "wall"), Some(Mounting::Wall));
    assert_eq!(families::mounting_with(&prj, "light", "ceiling"), Some(Mounting::Ceiling));
    assert_eq!(families::mounting_with(&prj, "light", "recessed"), Some(Mounting::Ceiling), "the first: drawn on the ceiling");
    assert_eq!(families::mounting_with(&prj, "switch", "on_off"), Some(Mounting::Wall));
}

#[test]
fn with_at_a_field_in_expert_adds_a_change_of_that_field_with_the_value() {
    // Review R47.18: "with …" at every field of a body in Expert; the change starts from
    // what the field is and sets only that field.
    let mut b = Body { color: [1, 2, 3], at: [4.0, 5.0, 6.0], ..Body::new(Shape::Box { size: [7.0, 8.0, 9.0] }) };
    field_with(&mut b, Field::Colour, "ip55");
    field_with(&mut b, Field::Place, "spd");
    field_with(&mut b, Field::Size, "ip44");
    assert_eq!(b.changes.len(), 3);
    assert_eq!((b.changes[0].when.clone(), b.changes[0].color, b.changes[0].at), (vec!["ip55".to_string()], Some([1, 2, 3]), None));
    assert_eq!((b.changes[1].when.clone(), b.changes[1].at, b.changes[1].size), (vec!["spd".to_string()], Some([4.0, 5.0, 6.0]), None));
    assert_eq!(b.changes[2].size, Some(b.size()));
    assert_eq!(field_changes(&b, Field::Size), vec![vec!["ip44".to_string()]]);
}

#[test]
fn a_body_that_cuts_away_is_seen_through_with_dashed_edges_on_the_drawing_area() {
    // Review R47.12: "Cut away" strongly transparent, its edges dashed; the preview keeps
    // the cut as it is.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    let plate = Body { name: "Plate".into(), at: [0.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [80.0, 80.0, 10.0] }) };
    let hole = Body { name: "Hole".into(), at: [30.0, 30.0, 0.0], join: Join::Difference, ..Body::new(Shape::Box { size: [20.0, 20.0, 10.0] }) };
    f.bodies = Some(vec![plate, hole]);
    f.zero = [0.0, 0.0, 0.0];
    families::define(&mut prj, f).unwrap();
    let m = model(&prj, k, ("1", &[]), (&Row::Base, Some(1)), Shown::canvas(true)).unwrap();
    assert!(m.colors.contains(&CUT), "the cut drawn in its colour");
    // Review R51.23: only while it is chosen.
    assert!(!model(&prj, k, ("1", &[]), (&Row::Base, Some(0)), Shown::canvas(true)).unwrap().colors.contains(&CUT));
    assert!(cut_boxes(&prj, k, ("1", &[]), (&Row::Base, None), true).is_empty());
    let boxes = cut_boxes(&prj, k, ("1", &[]), (&Row::Base, Some(1)), true);
    assert_eq!(boxes, vec![([30.0, 30.0, 0.0], [50.0, 50.0, 10.0])]);
    assert_eq!(openecraft_canvas::panel_ui::mesh_view::box_edges(boxes[0]).len(), 12);
    let preview = model(&prj, k, ("1", &[]), (&Row::Base, None), Shown::Preview(Preview::default())).unwrap();
    assert!(!preview.colors.contains(&CUT));
    assert_ne!(crate::app::symbol_editor::marks::free_colour(CUT), CUT, "a colour of the user is never taken for it");
}

#[test]
fn delete_in_the_menu_while_a_value_is_edited_hides_a_body_taken_over_with_it() {
    // Review R47.14: as the key Delete, the menu Delete hides a body of the base form with
    // the value edited and keeps it in the base form; the message offers Undo (R47.25).
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(vec![Body { name: "Plate".into(), ..Body::new(Shape::Box { size: [80.0, 80.0, 10.0] }) }]);
    families::define(&mut prj, f).unwrap();
    let ctx = egui::Context::default();
    let mut edits = Vec::new();
    let (mut body, mut point) = (vec![0], None);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| structure(ui, &prj, (k, &Row::Option("ip55".into()), crate::app::symbol_editor::Level::Basic), (&mut body, &mut point, Some(BodyOp::Remove(0))), None, &mut edits));
    out.textures_delta.clear();
    let Some(Edit::Family(own)) = edits.first() else { panic!("no edit: {}", edits.len()) };
    let list = own.bodies.clone().unwrap_or_default();
    assert_eq!(list.len(), 1, "kept in the base form");
    // S10: stored as rules, shown as the layer.
    assert!(list[0].when.is_empty());
    assert_eq!(openecraft_core::families::rules::view(&prj, k, &list[0]).when, vec!["!ip55".to_string()]);
    assert!(ctx.data(|d| d.get_temp::<crate::app::symbol_editor::family::Toast>(egui::Id::unique("symed_toast"))).is_some());
}

#[test]
fn a_condition_of_two_values_of_one_parameter_is_never_true_and_offered_as_either() {
    // Review R47.25 (Mock 32): IP44 and IP55 are never chosen together; "Either" makes
    // them one term ip44|ip55. A value with a value of another parameter is fine.
    let prj = Project::default();
    let k = "socket.schuko";
    let mut when = vec!["ip44".to_string(), "spd".to_string(), "ip55".to_string()];
    assert_eq!(never_true(&prj, k, &when), Some((0, 2)));
    either(&mut when, 0, 2);
    assert_eq!(when, vec!["ip44|ip55".to_string(), "spd".to_string()]);
    assert_eq!(never_true(&prj, k, &when), None);
    assert_eq!(never_true(&prj, k, &["ip44".into(), "spd".into()]), None);
}

#[test]
fn a_copy_made_in_a_value_is_that_values_alone_and_not_repeated_per_piece() {
    // Review R48.15 (R47.13 again): a surge protection module made by duplicating the frame
    // repeated per piece while SPD is edited was repeated with it and widened each piece.
    let mut list = vec![Body { name: "Frame".into(), repeat: "count".into(), steps: ["piece".into(), String::new(), String::new()], ..Body::new(Shape::Box { size: [80.0, 80.0, 10.0] }) }];
    let j = apply(&mut list, &BodyOp::DuplicateWhen(0, vec!["spd".into()]), Some(0)).unwrap();
    list[j].at[0] = 90.0;
    assert_eq!((list[j].when.clone(), list[j].repeat.as_str(), repeat_of(&list[j])), (vec!["spd".to_string()], "", Repeat::Once));
    let values = openecraft_parts::bodies::Values::from([("count".to_string(), 3.0), ("spd".to_string(), 1.0)]);
    assert_eq!(openecraft_parts::bodies::piece_size(&list, &values)[0], 80.0);
    let mesh = openecraft_parts::bodies::mesh(&list, &values);
    let (lo, hi) = mesh.bounds();
    assert_eq!((lo[0], hi[0]), (0.0, 240.0), "three frames side by side, the module over the second one");
    // Without a value edited a copy stays a copy.
    assert_eq!(apply(&mut list, &BodyOp::DuplicateWhen(0, Vec::new()), Some(0)), Some(1));
    assert_eq!(list[1].repeat, "count");
}

#[test]
fn values_of_a_choice_of_one_do_not_override_each_other() {
    // Review R48 M9: "the colour with IP55 overrides the colour with IP44" although only
    // one of them can be chosen.
    let mut prj = Project::default();
    families::define(&mut prj, openecraft_core::model::families::DeviceFamily { key: "t".into(), name: "T".into(), ..Default::default() }).unwrap();
    let keys = drawings::add_named_parameter(&mut prj, "t", &drawings::NamedParameter { kind: Some(drawings::ParameterKind::AtMost), name: "Schutzart".into(), values: vec!["IP44".into(), "IP55".into()], ..Default::default() }).unwrap();
    let mut b = Body::new(Shape::Box { size: [1.0; 3] });
    for v in &keys {
        b.changes.push(openecraft_parts::bodies::BodyChange { when: vec![v.clone()], color: Some([1, 2, 3]), ..Default::default() });
    }
    assert!(conflict_text(&prj, "t", &b, Field::Colour).is_none());
    // With a value of another parameter they can hold together.
    b.changes.push(openecraft_parts::bodies::BodyChange { when: vec!["surface".into()], color: Some([3, 2, 1]), ..Default::default() });
    assert!(conflict_text(&prj, "t", &b, Field::Colour).is_some());
}

#[test]
fn a_body_repeated_per_piece_joins_the_bodies_side_by_side() {
    // Review R48 M13: Pieces side by side went off after Per piece in 3D.
    let mut frame = Body::new(Shape::Box { size: [80.0, 80.0, 10.0] });
    frame.repeat = "count".into();
    frame.steps = [openecraft_parts::bodies::PIECE.into(), String::new(), String::new()];
    let lid = Body::new(Shape::Box { size: [50.0, 50.0, 5.0] });
    let mut list = vec![lid, frame];
    apply(&mut list, &BodyOp::Repeat(0, Repeat::PerCount), Some(0));
    assert_eq!(list[0].steps[0], openecraft_parts::bodies::PIECE);
    assert!(crate::app::symbol_editor::family::side_by_side(&list));
    // Alone it moves by its own width.
    let mut alone = vec![Body::new(Shape::Box { size: [50.0, 50.0, 5.0] })];
    apply(&mut alone, &BodyOp::Repeat(0, Repeat::PerCount), Some(0));
    assert_eq!(alone[0].step[0], 50.0);
}

#[test]
fn a_body_copied_is_pasted_after_the_chosen_one_and_in_a_value_is_that_values() {
    // Review R48.19: Ctrl + C, X, V in the 3D view.
    let a = Body { name: "A".into(), repeat: "count".into(), ..Body::new(Shape::Box { size: [1.0, 1.0, 1.0] }) };
    let mut list = vec![a.clone(), Body { name: "B".into(), ..a.clone() }];
    assert_eq!(apply(&mut list, &BodyOp::Paste(Box::new(pasted(&a, &[]))), Some(0)), Some(1));
    assert_eq!(list.len(), 3);
    assert_eq!(list[1].name, "A");
    assert_eq!(list[1].repeat, "count");
    let p = pasted(&a, &["lid".to_string()]);
    assert_eq!(p.when, vec!["lid".to_string()]);
    assert!(p.repeat.is_empty(), "a value's alone, not repeated per piece");
    assert_eq!(apply(&mut list, &BodyOp::Paste(Box::new(p)), None), Some(3));
}

#[test]
fn a_body_hidden_with_a_value_can_be_deleted_entirely() {
    // Review R48 B: Del hides a body taken over while a value is edited; the message offers
    // Delete entirely, for every value.
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", false).unwrap();
    let n = families::bodies_of(&prj, &k).len();
    assert!(n > 0);
    let f = deleted_whole(&prj, &k, 0).unwrap();
    families::define(&mut prj, f).unwrap();
    assert_eq!(families::bodies_of(&prj, &k).len(), n - 1);
    assert!(deleted_whole(&prj, &k, n - 1).is_none());
    let ctx = egui::Context::default();
    assert_eq!(super::super::del_choice(&ctx), None);
    super::super::remember_del_choice(&ctx, true);
    assert_eq!(super::super::del_choice(&ctx), Some(true));
}

#[test]
fn a_body_dragged_in_expert_changes_the_rule_on_its_place_in_effect() {
    // Review R48 B.
    let mut b = Body::new(Shape::Box { size: [1.0; 3] });
    b.rules = vec![openecraft_parts::rules::Rule::new(openecraft_parts::rules::AT, "USB", "1; 2; 3")];
    let mut v = openecraft_parts::bodies::Values::new();
    v.insert("USB".into(), 0.0);
    assert_eq!(place_rule(&b, &v), None);
    v.insert("USB".into(), 1.0);
    assert_eq!(place_rule(&b, &v), Some(0));
    set_place_rule(&mut b, 0, [4.0, 5.0, 6.0]);
    assert_eq!(b.applied(&v).at, [4.0, 5.0, 6.0]);
    assert_eq!(b.at, [0.0; 3]);
}

#[test]
fn the_drawing_area_of_expert_shows_the_pieces_side_by_side_and_the_unseen_pale() {
    // Review R49.8: "Pieces side by side" seemed to do nothing, the drawing area showed one
    // piece; at the level Expert it shows the number of the preview with its copies.
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    let k = "socket.schuko";
    se.doc = Doc::Family(k.into());
    super::super::apply(&mut prj, &mut se, Edit::SideBySide(true)).unwrap();
    let width = |m: &openecraft_parts::Mesh3d| { let (lo, hi) = m.bounds(); hi[0] - lo[0] };
    let two = model(&prj, k, ("2", &[]), (&Row::Base, None), Shown::expert(false)).unwrap();
    assert!((width(&two) - 160.0).abs() < 0.01, "two frames of 80 mm: {}", width(&two));
    let one = model(&prj, k, ("1", &[]), (&Row::Base, None), Shown::expert(false)).unwrap();
    assert!((width(&one) - 80.0).abs() < 0.01);
    // The bodies hidden with these values (the hinged lid without a degree of protection)
    // are drawn pale with "Show the unseen pale".
    let pale = model(&prj, k, ("1", &[]), (&Row::Base, None), Shown::expert(true)).unwrap();
    assert!(pale.triangles.len() > one.triangles.len());
    // Review R58.9: every level says how many are hidden and shows them pale on request.
    assert!(unseen(&prj, k, ("1", &[])) > 0);
    let plain = model(&prj, k, ("1", &[]), (&Row::Base, None), Shown::canvas(true)).unwrap();
    let faded = model(&prj, k, ("1", &[]), (&Row::Base, None), Shown::Canvas { context: true, faded: true, marks: Default::default() }).unwrap();
    assert_eq!(faded.triangles.len(), pale.triangles.len());
    assert!(faded.triangles.len() > plain.triangles.len());
}

#[test]
fn a_body_cut_comes_back_from_the_text_on_the_clipboard() {
    // Review R50.6: Ctrl + V after Ctrl + X did nothing in 3D (no text on the clipboard of
    // the system, so it sent no paste).
    let prj = Project::default();
    let b = families::bodies_of(&prj, "socket.schuko")[3].clone();
    let text = clip_text(&b);
    assert_eq!(from_clip(&text), Some(b));
    assert_eq!(from_clip("Frame"), None);
}

#[test]
fn a_body_that_cuts_away_on_a_layer_cuts_only_with_its_value() {
    // Review R51.26: in Advanced a body cut away with "surface-mounted" does not cut the
    // bodies seen with "flush-mounted".
    use openecraft_core::families::drawings::{add_named_parameter, NamedParameter, ParameterKind};
    let mut prj = Project::default();
    families::define(&mut prj, openecraft_core::model::families::DeviceFamily { key: "t".into(), name: "T".into(), ..Default::default() }).unwrap();
    let keys = add_named_parameter(&mut prj, "t", &NamedParameter { kind: Some(ParameterKind::Exactly), name: "Mounting".into(), values: vec!["surface".into(), "flush".into()], ..Default::default() }).unwrap();
    let block = Body { name: "Block".into(), when: vec![keys[1].clone()], ..Body::new(Shape::Box { size: [40.0, 40.0, 20.0] }) };
    let cut = Body { name: "Cut".into(), at: [10.0, 10.0, 10.0], join: Join::Difference, when: vec![keys[0].clone()], ..Body::new(Shape::Box { size: [10.0, 10.0, 20.0] }) };
    families::set_bodies(&mut prj, "t", vec![block.clone(), cut]).unwrap();
    let row = Row::Option(keys[1].clone());
    let (look, shown) = (String::new(), families::shown_options(&prj, "t", std::slice::from_ref(&keys[1])));
    assert!(!shown.contains(&keys[0]), "{shown:?}");
    let with = model(&prj, "t", (&look, &shown), (&row, None), Shown::canvas(true)).unwrap();
    families::set_bodies(&mut prj, "t", vec![block]).unwrap();
    let without = model(&prj, "t", (&look, &shown), (&row, None), Shown::canvas(true)).unwrap();
    assert_eq!(with.vertices.len(), without.vertices.len(), "the cut of the other value cuts nothing");
}

#[test]
fn a_click_meets_what_is_seen_where_a_body_of_another_layer_cuts() {
    // Review R55.1: a body of a value cuts a hole through the front body of the base form; on
    // the drawing area of the base form a click through the hole meets the body behind it,
    // not the front one as if it were not cut.
    use openecraft_core::families::drawings::{add_named_parameter, NamedParameter, ParameterKind};
    let mut prj = Project::default();
    families::define(&mut prj, openecraft_core::model::families::DeviceFamily { key: "t".into(), name: "T".into(), ..Default::default() }).unwrap();
    let keys = add_named_parameter(&mut prj, "t", &NamedParameter { kind: Some(ParameterKind::AtMost), name: "Hole".into(), values: vec!["hole".into()], ..Default::default() }).unwrap();
    let back = Body { name: "Back".into(), ..Body::new(Shape::Box { size: [40.0, 40.0, 10.0] }) };
    let front = Body { name: "Front".into(), at: [0.0, 0.0, 10.0], ..Body::new(Shape::Box { size: [40.0, 40.0, 10.0] }) };
    let hole = Body { name: "Hole".into(), at: [15.0, 15.0, 5.0], join: Join::Difference, when: vec![keys[0].clone()], ..Body::new(Shape::Box { size: [10.0, 10.0, 30.0] }) };
    families::set_bodies(&mut prj, "t", vec![back, front, hole]).unwrap();
    let shown = families::shown_options(&prj, "t", std::slice::from_ref(&keys[0]));
    let zero = families::zero_of(&prj, "t");
    let ray = |x: f32| ([x - zero[0], 20.0 - zero[1], 100.0 - zero[2]], [0.0, 0.0, -1.0]);
    for context in [false, true] {
        let how = (&Row::Base, Shown::canvas(context));
        assert_eq!(picked(&prj, "t", ("1", &shown), ray(20.0), how, None).map(|(i, _)| i), Some(0), "through the hole: the back");
        assert_eq!(picked(&prj, "t", ("1", &shown), ray(5.0), how, None).map(|(i, _)| i), Some(1), "beside it: the front");
    }
}

#[test]
fn a_drag_gets_finer_the_closer_the_view() {
    // Review R51.29.
    assert_eq!(drag_grid(None, None), (1.0, 1.5));
    // Review R52.9: coarser, a step is at least 12 pixels; R53.9: 0.1 · 0.2 · 0.5 · 1 · 2 · 5 · 10.
    assert_eq!(drag_grid(None, Some(0.02)).0, 0.5);
    assert_eq!(drag_grid(None, Some(0.2)).0, 5.0);
    assert_eq!(drag_grid(None, Some(1.0)).0, 10.0);
    assert!(drag_grid(None, Some(0.02)).1 < drag_grid(None, Some(0.5)).1);
}

#[test]
fn the_3d_view_takes_its_step_from_the_source_of_2d() {
    // B14.1: the same zoom gives the same step in 2D and 3D, a step chosen holds in both.
    let mut se = crate::app::symbol_editor::SymbolEditor::default();
    for zoom in [3.0f32, 8.0, 12.0, 40.0, 200.0, 400.0] {
        se.zoom = zoom;
        assert_eq!(drag_grid(se.snap, Some(1.0 / zoom)).0, se.step(), "zoom {zoom}");
    }
    se.snap = Some(2.0);
    assert_eq!(drag_grid(se.snap, Some(0.01)).0, 2.0);
    assert_eq!(se.step(), 2.0);
}

#[test]
fn a_group_is_deleted_and_its_bodies_stay() {
    // Review R51.25.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.groups.clear();
    let key = add_group(&mut f, &[], "G", &[]);
    f.bodies = Some(vec![Body { group: key.clone(), ..Body::new(Shape::Box { size: [1.0; 3] }) }, Body::new(Shape::Box { size: [2.0; 3] })]);
    families::define(&mut prj, f).unwrap();
    let own = without_group(&prj, k, &key).unwrap();
    families::define(&mut prj, own).unwrap();
    assert!(families::body_groups(&prj, k).is_empty());
    let list = families::bodies_of(&prj, k);
    assert_eq!(list.len(), 2);
    assert!(list.iter().all(|b| b.group.is_empty()));
}

#[test]
fn the_zero_point_of_a_value_places_the_model_at_the_wall() {
    // Review R51.28 (R48.10): with a zero point of its own for a value the model is drawn
    // from it, so that it moves against the wall.
    use openecraft_core::families::drawings::{add_named_parameter, NamedParameter, ParameterKind};
    let mut prj = Project::default();
    families::define(&mut prj, openecraft_core::model::families::DeviceFamily { key: "t".into(), name: "T".into(), ..Default::default() }).unwrap();
    let keys = add_named_parameter(&mut prj, "t", &NamedParameter { kind: Some(ParameterKind::Exactly), name: "Mounting".into(), values: vec!["surface".into(), "flush".into()], ..Default::default() }).unwrap();
    families::set_bodies(&mut prj, "t", vec![Body::new(Shape::Box { size: [40.0, 40.0, 20.0] })]).unwrap();
    let mut f = families::editable(families::get(&prj, "t").unwrap());
    f.zero_at.push(openecraft_core::model::families::ZeroAt { when: vec![keys[1].clone()], zero: [0.0, 0.0, 15.0] });
    families::define(&mut prj, f).unwrap();
    let surface = families::shown_options(&prj, "t", std::slice::from_ref(&keys[0]));
    let flush = families::shown_options(&prj, "t", std::slice::from_ref(&keys[1]));
    assert_eq!(shown_zero(&prj, "t", ("", &flush)), [0.0, 0.0, 15.0]);
    let z = |shown: &[String]| model(&prj, "t", ("", shown), (&Row::Base, None), Shown::canvas(true)).unwrap().bounds().0[2];
    assert!((z(&surface) - z(&flush) - 15.0).abs() < 1e-3, "{} {}", z(&surface), z(&flush));
}

#[test]
fn a_cut_reaches_the_flush_box_of_a_layer_before_it_on_canvas_and_in_the_preview() {
    // Review R52.6 (picture 122), B7.3: the opening cut away, the flush box of the layer
    // "flush" before it in the list is cut on the drawing area and in the preview alike;
    // the insert, "not cut away", stays whole.
    use openecraft_core::families::drawings::{add_named_parameter, NamedParameter, ParameterKind};
    let mut prj = Project::default();
    families::define(&mut prj, openecraft_core::model::families::DeviceFamily { key: "t".into(), name: "T".into(), ..Default::default() }).unwrap();
    let keys = add_named_parameter(&mut prj, "t", &NamedParameter { kind: Some(ParameterKind::Exactly), name: "Mounting".into(), values: vec!["surface".into(), "flush".into()], ..Default::default() }).unwrap();
    let frame = Body { name: "Frame".into(), ..Body::new(Shape::Box { size: [80.0, 80.0, 2.0] }) };
    let opening = Body { name: "Opening".into(), at: [12.0, 12.0, -50.0], join: Join::Difference, ..Body::new(Shape::Box { size: [56.0, 56.0, 60.0] }) };
    let insert = Body { name: "Socket insert".into(), at: [14.0, 14.0, 4.0], uncut: true, ..Body::new(Shape::Box { size: [52.0, 52.0, 1.0] }) };
    let flush = Body { name: "Flush box".into(), when: vec![keys[1].clone()], at: [40.0, 40.0, -45.0], ..Body::new(Shape::Cylinder { r: 30.0, len: 45.0, axis: 2 }) };
    families::set_bodies(&mut prj, "t", vec![frame.clone(), flush.clone(), insert.clone(), opening.clone()]).unwrap();
    let row = Row::Option(keys[1].clone());
    let shown = families::shown_options(&prj, "t", std::slice::from_ref(&keys[1]));
    let canvas = |prj: &Project, context| model(prj, "t", ("", &shown), (&row, None), Shown::canvas(context)).unwrap();
    let preview = |prj: &Project| model(prj, "t", ("", &shown), (&row, None), Shown::Preview(Preview::default())).unwrap();
    let cut = (canvas(&prj, true), preview(&prj));
    assert_eq!(cut.0.vertices.len(), cut.1.vertices.len(), "drawing area and preview the same");
    // Without the opening the flush box and the frame are whole: the cut changed them.
    families::set_bodies(&mut prj, "t", vec![frame.clone(), insert.clone(), flush.clone()]).unwrap();
    assert_ne!(preview(&prj).vertices.len(), cut.1.vertices.len(), "the flush box before the opening is cut");
    // The layer alone on the drawing area: the opening of the base cuts it there too.
    families::set_bodies(&mut prj, "t", vec![frame.clone(), flush.clone(), insert.clone(), opening.clone()]).unwrap();
    let alone = canvas(&prj, false);
    families::set_bodies(&mut prj, "t", vec![flush.clone()]).unwrap();
    assert_ne!(alone.vertices.len(), canvas(&prj, false).vertices.len(), "the flush box of the layer is cut on the drawing area");
    // The insert "not cut away" is kept whole: the opening would take it away.
    let with = |uncut| {
        let mut p = Project::default();
        families::define(&mut p, openecraft_core::model::families::DeviceFamily { key: "t".into(), name: "T".into(), ..Default::default() }).unwrap();
        families::set_bodies(&mut p, "t", vec![Body { uncut, ..insert.clone() }, opening.clone()]).unwrap();
        model(&p, "t", ("", &[]), (&Row::Base, None), Shown::Preview(Preview::default())).map_or(0, |m| m.triangles.len())
    };
    assert_eq!((with(true) > 0, with(false)), (true, 0));
}

#[test]
fn the_body_window_shows_the_rows_of_the_description_by_level() {
    // Block 2 of P5 (points a–c): the name of a built-in body in the language shown, the join
    // only from Advanced (`schema::offers`, decision of 18.12.2026), the rows of the field set.
    use crate::app::symbol_editor::Level;
    let prj = Project::default();
    let k = "socket.schuko";
    let i = layered(&prj, k).iter().position(|b| b.name == "Frame").expect("the frame");
    let texts = |level: Level| texts_of(|ui| body_settings(ui, &prj, (k, &Row::Base), i, ("1", &[]), level, &mut Vec::new()));
    let basic = texts(Level::Basic);
    assert!(basic.iter().any(|t| t == "Name") && !basic.iter().any(|t| t == "Combination"), "{basic:?}");
    let advanced = texts(Level::Advanced);
    assert!(advanced.iter().any(|t| t == "Combination") && advanced.iter().any(|t| t == "Repeat"), "{advanced:?}");
    let german = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || texts(Level::Advanced));
    assert!(german.iter().any(|t| t == "Rahmen"), "{german:?}");
}

#[test]
fn the_electrical_rows_are_those_of_the_description_with_their_origin() {
    // Block 2c of P5: potential a choice of the description, voltage only of a live
    // potential, the origin of each field, an own value with the button back to the base.
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || {
        let mut prj = Project::default();
        let k = families::new_from(&mut prj, "socket.schuko", true).unwrap();
        let pe = families::connections_of(&prj, &k).iter().position(|c| c.potential == "PE").unwrap();
        let texts = texts_of(|ui| electrical_settings(ui, &prj, &k, pe, &mut Vec::new()));
        assert!(texts.iter().any(|t| t == "Potential") && !texts.iter().any(|t| t == "Voltage (V)"), "{texts:?}");
        assert!(texts.iter().any(|t| t.starts_with("Taken over from")), "{texts:?}");
        let l = families::connections_of(&prj, &k).iter().position(|c| c.potential == "L").unwrap();
        openecraft_core::families::values::set(&mut prj, &k, &openecraft_core::families::rules::Target::Connection(l), "voltage", "400", &openecraft_core::families::values::Context::Always).unwrap();
        let texts = texts_of(|ui| electrical_settings(ui, &prj, &k, l, &mut Vec::new()));
        assert!(texts.iter().any(|t| t == "Voltage (V)") && texts.iter().any(|t| t == "own value"), "{texts:?}");
    });
}

#[test]
fn a_place_with_two_values_and_the_zero_point_are_rows_of_the_description() {
    // Block 2c of P5: the place of a connection in any context through the rows of the
    // description (no grid of its own for a condition of two values), the zero point at every
    // level the same.
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || {
        let mut prj = Project::default();
        let k = families::new_from(&mut prj, "socket.schuko", true).unwrap();
        let keys: Vec<String> = openecraft_core::families::params::of_family(&prj, &k).list.iter().flat_map(|p| p.values.iter().map(|v| v.key.clone())).take(2).collect();
        assert_eq!(keys.len(), 2, "two values of the family");
        let texts = texts_of(|ui| connection_settings(ui, &prj, &k, 0, &keys, &mut Vec::new()));
        assert!(texts.iter().any(|t| t == "Position (mm)") && !texts.iter().any(|t| t == "Place (mm)"), "{texts:?}");
        for level in [Level::Basic, Level::Advanced] {
            let texts = texts_of(|ui| zero_settings(ui, &prj, &k, &[], level, &mut Vec::new()));
            assert!(texts.iter().any(|t| t == "Zero point") && texts.iter().any(|t| t == "Position (mm)"), "{texts:?}");
        }
        let mut edits = Vec::new();
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| zero_settings(ui, &prj, &k, std::slice::from_ref(&keys[0]), Level::Advanced, &mut edits)).textures_delta.clear();
        assert!(edits.is_empty(), "nothing changed by drawing");
    });
}

#[test]
fn the_head_of_an_element_of_a_drawing_is_rows_named_as_the_description() {
    // Block 2c of P5: chips „Designation“ and „Position x 8“ were a grid of their own; now rows
    // of the field set with the names of the description, the same in every editor.
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || {
        use crate::app::symbol_editor as se;
        let mut q = openecraft_core::geom::p(8.0, 2.0);
        let (mut angle, mut size, mut anchor) = (Some(90.0), 3.5, openecraft_core::symbols::Anchor::Left);
        let texts = texts_of(|ui| {
            se::position_row(ui, openecraft_core::families::schema::ElementKind::Connection, &mut q);
            se::rotation_row(ui, &mut angle);
            se::points_size(ui, &mut size);
            se::anchor_edit(ui, &mut anchor);
        });
        for t in ["Position (mm)", "Rotation", "Text size", "Alignment", "Left"] {
            assert!(texts.iter().any(|x| x == t), "{t} in {texts:?}");
        }
        assert!(!texts.iter().any(|x| x.starts_with("x 8") || x == "Designation"), "{texts:?}");
        let german = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || texts_of(|ui| se::position_row(ui, openecraft_core::families::schema::ElementKind::Drawn, &mut q)));
        assert!(german.iter().any(|x| x == "Position (mm)") && german.iter().any(|x| x == "8"), "{german:?}");
    });
}

#[test]
fn a_group_is_a_block_of_the_stack_moved_and_dragged_as_one() {
    // B7.2, R53.13: a body goes past a whole group and leaves its own at the edge; a group
    // moves as a block; a body dragged onto another lands over it, in its group.
    let named = |n: &str, g: &str| Body { name: n.into(), group: g.into(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let names = |b: &[Body]| b.iter().map(|x| format!("{}{}", x.name, if x.group.is_empty() { "" } else { "*" })).collect::<Vec<_>>().join(" ");
    let mut b = vec![named("A", ""), named("B", "g"), named("C", "g"), named("D", "")];
    assert_eq!(apply(&mut b, &BodyOp::Move(0, true), Some(0)), Some(2));
    assert_eq!(names(&b), "B* C* A D", "past the whole group");
    assert_eq!(apply(&mut b, &BodyOp::Move(1, true), Some(1)), Some(1));
    assert_eq!(names(&b), "B* C A D", "at the edge out of the group, in its place");
    assert_eq!(apply(&mut b, &BodyOp::IntoGroup(3, "g".into()), Some(3)), Some(1));
    assert_eq!(names(&b), "B* D* C A", "into a group: over the others of it");
    assert_eq!(apply(&mut b, &BodyOp::MoveGroup("g".into(), true), Some(0)), Some(1));
    assert_eq!(names(&b), "C B* D* A", "the group as a block");
    assert_eq!(apply(&mut b, &BodyOp::Drop(structure::Dragged::Group("g".into()), 3, false), Some(1)), Some(2));
    assert_eq!(names(&b), "C A B* D*", "dragged over A");
    assert_eq!(apply(&mut b, &BodyOp::Drop(structure::Dragged::Row(None, 0), 2, false), None), Some(2));
    assert_eq!(names(&b), "A B* C* D*", "a body dragged onto one of a group comes into it");
}

#[test]
fn a_section_by_condition_moves_as_a_block_like_a_group() {
    // Review R55.2: the automatic sections (by condition) are moved as the groups made by hand,
    // by their menu and their grip.
    let named = |n: &str, g: &str| Body { name: n.into(), group: g.into(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let names = |b: &[Body]| b.iter().map(|x| format!("{}{}", x.name, if x.group.is_empty() { "" } else { "*" })).collect::<Vec<_>>().join(" ");
    let mut b = vec![named("A", ""), named("B", "g"), named("C", "g"), named("D", ""), named("E", "")];
    // The section {A, D}: up, together over E.
    assert_eq!(apply(&mut b, &BodyOp::MoveBlock(vec![0, 3], true), Some(0)), Some(3));
    assert_eq!(names(&b), "B* C* E A D");
    // Down again: past E, then past the whole group.
    apply(&mut b, &BodyOp::MoveBlock(vec![3, 4], false), None);
    assert_eq!(names(&b), "B* C* A D E");
    apply(&mut b, &BodyOp::MoveBlock(vec![2, 3], false), None);
    assert_eq!(names(&b), "A D B* C* E");
    // Dragged onto E: over it.
    assert_eq!(apply(&mut b, &BodyOp::Drop(structure::Dragged::Block(vec![0, 1]), 4, false), Some(1)), Some(4));
    assert_eq!(names(&b), "B* C* E A D");
}

#[test]
fn a_level_without_conditions_lists_the_base_form_and_what_is_there_only_with_a_value() {
    // Seen on the photo of 3D in Basic: sections by condition („not surface-mounted“, „surge
    // protection“) and marks of repeating, though Basic knows the base form only (B7.5, B10.2).
    // What a level lists comes from the description (`Level::offers`, the level of a property).
    use crate::app::symbol_editor::Level;
    let prj = Project::default();
    let k = "socket.schuko";
    let run = |level: Level| {
        texts_of(|ui| {
            let (mut body, mut point) = (Vec::new(), None);
            let mut edits = Vec::new();
            structure(ui, &prj, (k, &Row::Base, level), (&mut body, &mut point, None), None, &mut edits);
        })
    };
    let (basic, advanced) = (run(Level::Basic), run(Level::Advanced));
    let rest = crate::app::symbol_editor::family::structure::with_a_value();
    assert!(basic.contains(&rest) && !advanced.contains(&rest), "{basic:?}");
    for t in ["per piece", "With a condition"] {
        assert!(advanced.iter().any(|x| x == t) && !basic.iter().any(|x| x == t), "{t}: {basic:?}");
    }
    // The sections of Advanced named by their condition are not in Basic.
    let by_condition: Vec<&String> = advanced.iter().filter(|t| !basic.contains(t)).collect();
    assert!(by_condition.len() >= 2, "{by_condition:?}");
    assert!(basic.iter().any(|t| t == "Base form"));
}

#[test]
fn a_connection_chosen_on_the_model_comes_into_view_like_a_body() {
    // R53.8, seen in test version 1: the row of a connection point chosen on the 3D model
    // stayed out of view; the list remembers bodies and points apart.
    let keys = [chosen_key(Some(0), None), chosen_key(None, Some(0)), chosen_key(None, Some(1)), chosen_key(None, None)];
    for (i, a) in keys.iter().enumerate() {
        assert!(keys[i + 1..].iter().all(|b| a != b), "{keys:?}");
    }
    let ctx = egui::Context::default();
    let mut answers = Vec::new();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        answers.push(to_reveal(ui, "symed_bodies", &chosen_key(Some(0), None)));
        answers.push(to_reveal(ui, "symed_bodies", &chosen_key(None, Some(0))));
        answers.push(to_reveal(ui, "symed_bodies", &chosen_key(None, Some(0))));
    });
    out.textures_delta.clear();
    assert_eq!(answers, [true, true, false]);
}

#[test]
fn a_body_dropped_on_a_condition_gets_it_with_the_others_chosen() {
    // R48.14: dragged onto the head of a condition in the structure of 3D, as onto a layer
    // in 2D; the bodies chosen go along when the one dragged is one of them.
    let named = |n: &str| Body { name: n.into(), id: n.into(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let when = vec!["led".to_string()];
    assert_eq!(BodyOp::onto_condition(2, &[0, 1], &when), BodyOp::When(2, when.clone()), "one not chosen goes alone");
    let BodyOp::Many(ops) = BodyOp::onto_condition(1, &[0, 1], &when) else { panic!("the chosen go together") };
    let mut b = vec![named("a"), named("b"), named("c")];
    let mut chosen = apply_many(&mut b, &ops, Some(0));
    chosen.sort_unstable();
    assert_eq!(chosen, vec![0, 1], "they stay chosen");
    assert!(b[0].when == when && b[1].when == when && b[2].when.is_empty());
    // Onto the base form: the condition is taken away.
    let mut b2 = b.clone();
    apply(&mut b2, &BodyOp::onto_condition(0, &[], &[]), None);
    assert!(b2[0].when.is_empty());
}

#[test]
fn a_command_on_several_bodies_works_on_each_and_chooses_what_it_gave() {
    // B13.8: the commands of the table work on every body chosen; the places stay right.
    use crate::app::symbol_editor::Do;
    let named = |n: &str| Body { name: n.into(), id: n.into(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let names = |b: &[Body]| b.iter().map(|b| b.name.clone()).collect::<Vec<_>>();
    let start = vec![named("a"), named("b"), named("c"), named("d")];
    // Duplicated: each copy after its original, the copies chosen.
    let mut b = start.clone();
    let Some(BodyOp::Many(ops)) = BodyOp::of_all(Do::Duplicate, &[1, 3]) else { panic!() };
    let chosen = apply_many(&mut b, &ops, Some(1));
    assert_eq!(names(&b), ["a", "b", "b", "c", "d", "d"]);
    let mut chosen = chosen;
    chosen.sort_unstable();
    assert_eq!(chosen, vec![2, 5]);
    assert!(b.iter().all(|x| !x.id.starts_with(MARK)), "no mark is left in a key");
    // Moved up together: both one place, still chosen.
    let mut b = start.clone();
    let Some(BodyOp::Many(ops)) = BodyOp::of_all(Do::Up, &[0, 1]) else { panic!() };
    let mut chosen = apply_many(&mut b, &ops, Some(0));
    chosen.sort_unstable();
    assert_eq!(names(&b), ["c", "a", "b", "d"]);
    assert_eq!(chosen, vec![1, 2]);
    // Down together.
    let mut b = start.clone();
    let Some(BodyOp::Many(ops)) = BodyOp::of_all(Do::Down, &[2, 3]) else { panic!() };
    apply_many(&mut b, &ops, Some(2));
    assert_eq!(names(&b), ["a", "c", "d", "b"]);
    // Deleted: all of them.
    let mut b = start.clone();
    let Some(BodyOp::Many(ops)) = BodyOp::of_all(Do::Delete, &[0, 2]) else { panic!() };
    assert!(apply_many(&mut b, &ops, Some(0)).is_empty());
    assert_eq!(names(&b), ["b", "d"]);
    // One body: the plain command.
    assert_eq!(BodyOp::of_all(Do::Turn, &[2]), Some(BodyOp::Turn(2)));
    assert_eq!(BodyOp::of_all(Do::Turn, &[]), None);
}

#[test]
fn several_bodies_chosen_are_deleted_moved_and_copied_together() {
    // B13.8, B13.1: Del, a drag, the arrow keys and the clipboard take every body chosen.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    let at = |x: f32| Body { at: [x, 0.0, 0.0], ..Body::new(Shape::Box { size: [10.0, 10.0, 10.0] }) };
    f.bodies = Some(vec![at(0.0), at(20.0), at(40.0)]);
    families::define(&mut prj, f).unwrap();
    let shown: Vec<String> = Vec::new();
    let own = shifted(&prj, k, ("", &shown), (&Row::Base, false), &[0, 2], [0.0, 0.0, 5.0]).unwrap();
    let list = own.bodies.clone().unwrap();
    assert_eq!((list[0].at, list[1].at, list[2].at), ([0.0, 0.0, 5.0], [20.0, 0.0, 0.0], [40.0, 0.0, 5.0]));
    // Dragged by one: the others keep their distance to it.
    let mut starts = Vec::new();
    let moves = dragged(&prj, k, ("", &shown), (&Row::Base, false), (2, &[0, 2]), &mut starts, None, |axis, start, _| if axis == 0 { start + 3.0 } else { start });
    assert_eq!(moves, vec![(2, [43.0, 0.0, 0.0]), (0, [3.0, 0.0, 0.0])]);
    assert_eq!(starts.len(), 2, "the places at the start are kept for the whole drag");
    let own = deleted_all(&prj, k, &Row::Base, &[0, 2]).unwrap();
    assert_eq!(own.bodies.unwrap().len(), 1);
    let both = families::bodies_of(&prj, k)[..2].to_vec();
    assert_eq!(from_clip_all(&clip_text_all(&both)), Some(both.clone()));
    assert_eq!(from_clip_all(&clip_text_all(&both[..1])), Some(both[..1].to_vec()));
    assert_eq!(all_drawn(&prj, k, None), vec![0, 1, 2]);
}

#[test]
fn the_model_of_the_largest_family_comes_from_the_cache_and_follows_every_change() {
    // B15.7 (reviews R31.11, R49.7): measured at the largest built-in family; the second
    // frame takes the model from the cache, a change of the family makes it anew.
    let mut prj = Project::default();
    let k = families::all(&prj).into_iter().map(|f| f.key.clone()).max_by_key(|k| families::bodies_of(&prj, k).len()).unwrap();
    let asked = ("1", &[] as &[String]);
    let how = Shown::Preview(Preview::default());
    let t = std::time::Instant::now();
    let first = made_model(&prj, &k, asked, (&Row::Base, None), how);
    let made = t.elapsed();
    let _ = model(&prj, &k, asked, (&Row::Base, None), how);
    let t = std::time::Instant::now();
    let again = model(&prj, &k, asked, (&Row::Base, None), how);
    let kept = t.elapsed();
    assert_eq!(first.as_ref().map(|m| m.triangles.len()), again.as_ref().map(|m| m.triangles.len()));
    assert!(kept * 4 < made + std::time::Duration::from_millis(1), "{k}: made {made:?}, from the cache {kept:?}");
    // Only the first body left: another model, not the one kept.
    let mut list = families::bodies_of(&prj, &k);
    list.truncate(1);
    let mut f = families::editable(families::get(&prj, &k).unwrap());
    families::put_bodies(&prj, &mut f, list);
    *families::drawings::own(&mut prj, &k).unwrap() = f;
    let changed = model(&prj, &k, asked, (&Row::Base, None), how);
    assert_ne!(first.map(|m| m.triangles.len()), changed.map(|m| m.triangles.len()));
}

#[test]
fn a_body_the_same_with_every_value_is_deleted_without_asking() {
    // Review R55.13 (video 2): a body made just now was hidden and the question to delete it
    // entirely came; only a body that holds with other values (or is taken over) is hidden
    // first and asked about.
    let prj = Project::default();
    let k = "socket.schuko";
    let made = Body { name: "Box".into(), ..Body::new(Shape::Box { size: [10.0; 3] }) };
    assert!(!hidden_first(&prj, k, &made));
    let base_rule = Body { rules: vec![openecraft_parts::rules::Rule::new(openecraft_parts::rules::AT, "", "1; 2; 3")], ..made.clone() };
    assert!(!hidden_first(&prj, k, &base_rule), "a rule without a condition holds with every value");
    let by_value = Body { rules: vec![openecraft_parts::rules::Rule::new(openecraft_parts::rules::VISIBLE, "usb", "nein")], ..made.clone() };
    assert!(hidden_first(&prj, k, &by_value));
    let with_condition = Body { when: vec!["usb".into()], ..made.clone() };
    assert!(hidden_first(&prj, k, &with_condition));
}

#[test]
fn a_new_body_sits_in_the_middle_of_the_face_seen_of_the_chosen_body_or_the_model() {
    // Review R55.12 (video 2): a new box was not in the middle; the middle is that of the face
    // of the chosen body where it is drawn (a rule on its place), else of the whole model.
    let plate = Body { name: "Plate".into(), ..Body::new(Shape::Box { size: [80.0, 80.0, 10.0] }) };
    let new = Body::new(Shape::Box { size: [10.0; 3] });
    let front = [0.0, 0.0, -1.0];
    let values = openecraft_parts::bodies::Values::new();
    let list = vec![plate.clone(), new.clone()];
    let side = facing_bounds(&list, (None, 1), &Row::Base, false, &values).unwrap();
    assert_eq!(openecraft_parts::bodies::on_facing_side(&new, side, front), [35.0, 35.0, 10.0], "nothing chosen: the model");
    // Chosen, and moved by a rule on its place (Expert): the face where it is drawn.
    let moved = Body { rules: vec![openecraft_parts::rules::Rule::new(openecraft_parts::rules::AT, "", "100; 0; 0")], ..plate.clone() };
    let list = vec![moved, new.clone()];
    let side = facing_bounds(&list, (Some(0), 1), &Row::Base, true, &values).unwrap();
    assert_eq!(openecraft_parts::bodies::on_facing_side(&new, side, front), [135.0, 35.0, 10.0]);
    assert_eq!(facing_bounds(std::slice::from_ref(&new), (None, 0), &Row::Base, false, &values), None, "nothing else: where it is");
}

/// The structure of the 3D model of family `k` drawn in a frame of the size of the pane with
/// `events`; gives the edits and where each text was drawn (its middle).
fn structure_frame(ctx: &egui::Context, prj: &Project, k: &str, (chosen, time): (&mut Vec<usize>, f64), events: Vec<egui::Event>) -> (Vec<Edit>, Vec<(String, egui::Pos2)>) {
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(360.0, 700.0))), events, time: Some(time), ..Default::default() };
    let mut edits = Vec::new();
    let mut point = None;
    let mut out = ctx.run_ui(input, |ui| structure(ui, prj, (k, &Row::Base, crate::app::symbol_editor::Level::Advanced), (chosen, &mut point, None), None, &mut edits));
    out.textures_delta.clear();
    let texts = out.shapes.iter().filter_map(|c| match &c.shape {
        egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos + t.galley.rect.center().to_vec2())),
        _ => None,
    }).collect();
    (edits, texts)
}

#[test]
fn a_body_dragged_by_its_grip_in_the_structure_moves_in_the_stack() {
    // Seen in the tutorial of test version 2: the line where it lands is drawn, released
    // nothing moved. The real way: press on the grip, move, release over another row.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(["A", "B", "C", "D"].map(|n| Body { name: n.into(), ..Body::new(Shape::Box { size: [1.0; 3] }) }).to_vec());
    families::define(&mut prj, f).unwrap();
    let names = |prj: &Project| layered(prj, k).iter().map(|b| b.name.clone()).collect::<Vec<_>>().join(" ");
    let ctx = egui::Context::default();
    let mut chosen = Vec::new();
    let mut time = 0.0;
    let mut frame = |prj: &mut Project, events: Vec<egui::Event>| {
        time += 0.1;
        let (edits, texts) = structure_frame(&ctx, prj, k, (&mut chosen, time), events);
        for e in edits {
            if let Edit::Family(own) = e {
                families::define(prj, DeviceFamily { builtin: false, ..*own }).unwrap();
            }
        }
        texts
    };
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    let mut texts = Vec::new();
    for _ in 0..3 {
        texts = frame(&mut prj, Vec::new());
    }
    let row = |name: &str| texts.iter().find(|(t, _)| t == name).map(|(_, p)| *p).unwrap_or_else(|| panic!("{name} not drawn: {texts:?}"));
    let (a, d) = (row("A"), row("D"));
    assert!(d.y < a.y, "the top of the stack first");
    // The grip of A: at the right of its row, where a press starts dragging a body.
    let mut grip = None;
    for x in (200..360).rev().step_by(2) {
        let at = egui::pos2(x as f32, a.y);
        frame(&mut prj, vec![egui::Event::PointerMoved(at)]);
        frame(&mut prj, vec![button(at, true)]);
        frame(&mut prj, vec![egui::Event::PointerMoved(at + egui::vec2(0.0, 1.0))]);
        frame(&mut prj, vec![egui::Event::PointerMoved(at + egui::vec2(0.0, 6.0))]);
        let dragging = egui::DragAndDrop::has_payload_of_type::<structure::Dragged>(&ctx);
        frame(&mut prj, vec![egui::Event::PointerMoved(at), button(at, false)]);
        frame(&mut prj, Vec::new());
        if dragging {
            grip = Some(at);
            break;
        }
    }
    let grip = grip.expect("the grip of A starts a drag");
    assert_eq!(names(&prj), "A B C D", "released where it was taken up: nothing moves");
    // Dragged onto D (the top of the stack) and released there: A comes over D.
    let to = egui::pos2(grip.x - 60.0, d.y);
    frame(&mut prj, vec![egui::Event::PointerMoved(grip)]);
    frame(&mut prj, vec![button(grip, true)]);
    for k in 1..=5 {
        frame(&mut prj, vec![egui::Event::PointerMoved(grip.lerp(to, k as f32 / 5.0))]);
    }
    frame(&mut prj, vec![button(to, false)]);
    frame(&mut prj, Vec::new());
    assert_eq!(names(&prj), "B C D A", "dropped over D");
    // As fast as a hand: one move between the press and the release.
    let texts = frame(&mut prj, Vec::new());
    let at = |name: &str| texts.iter().find(|(t, _)| t == name).map(|(_, p)| *p).unwrap();
    let (from, to) = (egui::pos2(grip.x, at("B").y), egui::pos2(grip.x - 60.0, at("A").y));
    frame(&mut prj, vec![egui::Event::PointerMoved(from)]);
    frame(&mut prj, vec![button(from, true)]);
    frame(&mut prj, vec![egui::Event::PointerMoved(to)]);
    frame(&mut prj, vec![button(to, false)]);
    frame(&mut prj, Vec::new());
    assert_eq!(names(&prj), "C D A B", "dropped over A");
    // Press, move and release in one frame (what a tool that sends the events at once does):
    // egui sees no drag, nothing moves.
    let texts = frame(&mut prj, Vec::new());
    let at = |name: &str| texts.iter().find(|(t, _)| t == name).map(|(_, p)| *p).unwrap();
    let (from, to) = (egui::pos2(grip.x, at("C").y), egui::pos2(grip.x - 60.0, at("B").y));
    frame(&mut prj, vec![egui::Event::PointerMoved(from)]);
    frame(&mut prj, vec![button(from, true), egui::Event::PointerMoved(to), button(to, false)]);
    frame(&mut prj, Vec::new());
    assert_eq!(names(&prj), "C D A B", "no drag seen");
}

#[test]
fn a_group_dragged_with_the_real_mouse_lands_where_its_line_is_drawn() {
    // Review R56.3 (video 1, real mouse): the grip of a group dragged onto the head of another
    // section and released at its right (beside its title, where the grips are) did nothing:
    // only the title took the drop. And nothing could go under the last row. The line where it
    // lands is drawn at the top or the bottom of a row by the half the pointer is in; released
    // there it lands there, over the head and the rows alike.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    let named = |n: &str, g: &str| Body { name: n.into(), group: g.into(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    f.bodies = Some(vec![named("A", "g"), named("B", "g"), named("C", ""), named("D", "")]);
    f.groups = vec![openecraft_core::model::families::BodyGroup { key: "g".into(), name: "G".into(), ..Default::default() }];
    families::define(&mut prj, f).unwrap();
    let names = |prj: &Project| layered(prj, k).iter().map(|b| b.name.clone()).collect::<Vec<_>>().join(" ");
    let ctx = egui::Context::default();
    let mut chosen = Vec::new();
    let mut time = 0.0;
    let mut frame = |prj: &mut Project, events: Vec<egui::Event>| {
        time += 0.1;
        let (edits, texts) = structure_frame(&ctx, prj, k, (&mut chosen, time), events);
        for e in edits {
            if let Edit::Family(own) = e {
                families::define(prj, DeviceFamily { builtin: false, ..*own }).unwrap();
            }
        }
        texts
    };
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    let mut texts = Vec::new();
    for _ in 0..3 {
        texts = frame(&mut prj, Vec::new());
    }
    // Pressed at `from`, moved there in several frames as a hand does, released at `to`.
    let mut drag = |prj: &mut Project, from: egui::Pos2, to: egui::Pos2| {
        frame(prj, vec![egui::Event::PointerMoved(from)]);
        frame(prj, vec![button(from, true)]);
        for k in 1..=8 {
            frame(prj, vec![egui::Event::PointerMoved(from.lerp(to, k as f32 / 8.0))]);
        }
        frame(prj, vec![button(to, false)]);
        frame(prj, Vec::new())
    };
    let at = |texts: &[(String, egui::Pos2)], name: &str| texts.iter().find(|(t, _)| t.starts_with(name)).map(|(_, p)| *p).unwrap_or_else(|| panic!("{name} not drawn: {texts:?}"));
    // The grips stand at the right edge of the pane (360 points wide).
    let grip_x = 352.0;
    let (base, group) = (at(&texts, "Base form"), at(&texts, "G"));
    assert!(base.y < group.y, "the base form (C, D) lies over the group: {texts:?}");
    // The group by its grip onto the head of the base form, released at its right (not on the
    // title), in the upper half: over the base form.
    let texts = drag(&mut prj, egui::pos2(grip_x, group.y), egui::pos2(grip_x - 20.0, base.y - 3.0));
    assert_eq!(names(&prj), "C D A B", "the group over the base form");
    // D (the bottom row of the base form now, last in the list) released in the lower half of
    // C: under C, the bottom of the stack.
    let (c, d) = (at(&texts, "C"), at(&texts, "D"));
    drag(&mut prj, egui::pos2(grip_x, d.y), egui::pos2(grip_x - 20.0, c.y + 5.0));
    assert_eq!(names(&prj), "D C A B", "under the last row");
}

#[test]
fn a_line_is_drawn_only_where_a_drop_changes_something() {
    // Belegprüfung nach P14 (R56.3): the line was drawn where letting go did nothing – a group
    // on its own rows, a group on the lower half of the open head of another group.
    let named = |n: &str, g: &str| Body { name: n.into(), group: g.into(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let bodies = vec![named("A", "g"), named("B", "g"), named("C", ""), named("D", "")];
    let group = || super::super::structure::Dragged::Group("g".into());
    let changes = |b: &[Body], op: Option<&BodyOp>| op.is_some_and(|op| super::super::structure::changed(b, |b| {
        moved_in_stack(b, op, None);
    }));
    for (onto, under) in [(0, false), (0, true), (1, false), (1, true)] {
        assert!(!changes(&bodies, Some(&BodyOp::Drop(group(), onto, under))), "on its own row {onto} {under}");
    }
    assert!(changes(&bodies, Some(&BodyOp::Drop(group(), 3, false))), "over D the group moves");
    // The lower half of an open head: a body is put as the first in the group, a group not.
    let drop = |what, under| super::super::structure::Drop { what, under };
    assert_eq!(on_head(drop(group(), true), &[3, 2], true), None);
    let row = on_head(drop(super::super::structure::Dragged::Row(None, 3), true), &[1, 0], true);
    assert_eq!(row, Some(BodyOp::Drop(super::super::structure::Dragged::Row(None, 3), 1, false)));
    assert!(changes(&bodies, row.as_ref()));
}

#[test]
fn a_body_taken_over_from_the_base_family_has_a_grip() {
    // Mouse proof R48.14: the bodies of the socket outlet type F come from its base family; their
    // rows had no grip, so none could be dragged onto a condition or a group. As every change, the
    // drop makes them the family's own.
    use crate::app::symbol_editor::Level;
    let prj = Project::default();
    let k = "socket.schuko";
    assert!(families::get(&prj, k).is_some_and(|f| f.bodies.is_none()), "taken over");
    let ctx = egui::Context::default();
    let right = std::cell::Cell::new(0.0);
    let frame = |pos: Option<egui::Pos2>| {
        let mut input = egui::RawInput::default();
        input.events.extend(pos.map(egui::Event::PointerMoved));
        let mut out = ctx.run_ui(input, |ui| {
            right.set(ui.max_rect().right());
            let (mut body, mut point, mut edits) = (Vec::new(), None, Vec::new());
            structure(ui, &prj, (k, &Row::Base, Level::Basic), (&mut body, &mut point, None), None, &mut edits);
        });
        out.textures_delta.clear();
        out.platform_output.cursor_icon
    };
    frame(None);
    let grips = (0..300).filter(|n| frame(Some(egui::pos2(right.get() - 6.0, *n as f32 * 4.0))) == egui::CursorIcon::Grab).count();
    assert!(grips > 0, "no grip at the right of the rows");
}

#[test]
fn bodies_taken_over_have_the_grips_of_bodies_of_its_own() {
    // Driftprüfung P16 (R48.14): the rows of bodies taken over had a grip, the head of their
    // section by condition not. Taken over or its own, the structure has the same grips.
    use crate::app::symbol_editor::Level;
    let k = "socket.schuko";
    let (taken, mut own) = (Project::default(), Project::default());
    families::own_bodies(&mut own, k).unwrap();
    let bands = |prj: &Project| {
        let ctx = egui::Context::default();
        let right = std::cell::Cell::new(0.0);
        let frame = |pos: Option<egui::Pos2>| {
            let mut input = egui::RawInput::default();
            input.events.extend(pos.map(egui::Event::PointerMoved));
            let mut out = ctx.run_ui(input, |ui| {
                right.set(ui.max_rect().right());
                let (mut body, mut point, mut edits) = (Vec::new(), None, Vec::new());
                structure(ui, prj, (k, &Row::Base, Level::Basic), (&mut body, &mut point, None), None, &mut edits);
            });
            out.textures_delta.clear();
            out.platform_output.cursor_icon == egui::CursorIcon::Grab
        };
        frame(None);
        let grab: Vec<bool> = (0..400).map(|n| frame(Some(egui::pos2(right.get() - 6.0, n as f32 * 2.0)))).collect();
        grab.windows(2).filter(|w| w[1] && !w[0]).count()
    };
    assert_eq!(bands(&taken), bands(&own));
}

#[test]
fn every_drawing_path_follows_the_one_rule_table() {
    // Building block B19 (review R58.12): one table of states; the drawing area in 3D (with and
    // without context, Expert with the unseen pale), the previews and their marks, and the 2D
    // marks all take the colour of a state from it.
    use openecraft_ui::style::mark::{look, State, RULE_TABLE};
    for (s, l) in RULE_TABLE {
        let m = marks::mark_of(s);
        assert_eq!(m.map(|m| m.fill()), l.fill, "{s:?}: fill");
        assert_eq!(m.map(|m| m.line()), l.line, "{s:?}: line");
        assert_eq!(m.is_some_and(|m| m.dashed()), l.dashed, "{s:?}: dashed");
    }
    let mut prj = Project::default();
    let k = "socket.schuko";
    let always = Body { color: [10, 20, 30], ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let usb = Body { color: [40, 50, 60], when: vec!["usb".into()], at: [5.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let frame = Body { color: [70, 80, 90], raise: "2*usb".into(), at: [10.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let per = Body { color: [100, 110, 120], repeat: "count".into(), step: [3.0, 0.0, 0.0], at: [0.0, 5.0, 0.0], ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(vec![always.clone(), usb.clone(), frame.clone(), per.clone()]);
    families::define(&mut prj, f).unwrap();
    let row = Row::Option("usb".into());
    let shown = ["usb".to_string()];
    let fill = |s: State| look(s).fill.unwrap();
    // The state of each body as the rule names it.
    assert_eq!(body_state(&always, &row), State::Inherited);
    assert_eq!(body_state(&usb, &row), State::Own);
    assert_eq!(body_state(&frame, &row), State::Changed);
    for how in [Shown::canvas(true), Shown::Preview(Preview::default())] {
        let m = model(&prj, k, ("2", &shown), (&row, None), how).unwrap();
        assert!(m.colors.contains(&fill(State::Inherited)) && !m.colors.contains(&always.color), "{how:?}: inherited blue (R60.3)");
        assert!(m.colors.contains(&usb.color), "{how:?}: own as it is");
        assert!(m.colors.contains(&fill(State::Changed)) && !m.colors.contains(&frame.color), "{how:?}: changed green");
        assert!(!m.colors.contains(&per.color) && m.colors.contains(&fill(State::Further)), "{how:?}: the first piece blue (inherited), the further grey");
        assert!(!m.colors.contains(&fill(State::Hidden)), "{how:?}: nothing hidden");
    }
    // Expert with the unseen pale: what the variant shown does not have is grey (hidden).
    let m = model(&prj, k, ("1", &[]), (&Row::Base, None), Shown::expert(true)).unwrap();
    assert!(m.colors.contains(&fill(State::Hidden)) && m.colors.contains(&always.color));
    let m = model(&prj, k, ("1", &[]), (&Row::Base, None), Shown::expert(false)).unwrap();
    assert!(!m.colors.contains(&fill(State::Hidden)));
    // The marks of the pictures of the cards are those of the table.
    assert_eq!(super::super::marks_of(Preview::default()), [marks::mark_of(State::Changed), marks::mark_of(State::Further), marks::mark_of(State::Inherited)]);
}

#[test]
fn deleting_in_a_variant_hides_what_is_taken_over_and_deletes_its_own() {
    // Review R58.16 (R47.14, F-R48.9 again): in a variant as in a value a body of the base form
    // is only hidden there; a body of the variant itself is deleted; a number hides nothing.
    assert_eq!(hiding_value(&Row::Variant("wall".into())), Some("wall"));
    assert_eq!(hiding_value(&Row::Option("usb".into())), Some("usb"));
    assert_eq!(hiding_value(&Row::Variant("3".into())), None);
    assert_eq!(hiding_value(&Row::Base), None);
    let mut prj = Project::default();
    let k = "socket.schuko";
    let base = Body::new(Shape::Box { size: [1.0; 3] });
    let own = Body { when: vec!["wall".into()], ..Body::new(Shape::Box { size: [2.0; 3] }) };
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(vec![base, own]);
    families::define(&mut prj, f).unwrap();
    let row = Row::Variant("wall".into());
    let after = deleted_all(&prj, k, &row, &[0, 1]).unwrap();
    families::define(&mut prj, after).unwrap();
    let list = layered(&prj, k);
    assert_eq!(list.len(), 1, "the own body deleted");
    assert_eq!(list[0].when, ["!wall"], "the base body only hidden in the variant");
}

#[test]
fn the_drawing_area_in_3d_follows_the_switches_of_the_marks() {
    // Review R58.15: without *Mark changes* and *Mark repeated* the model of the drawing area
    // shows the bodies in their own colours, as the preview does.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let frame = Body { color: [70, 80, 90], raise: "2*usb".into(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let per = Body { color: [100, 110, 120], repeat: "count".into(), step: [3.0, 0.0, 0.0], at: [0.0, 5.0, 0.0], ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(vec![frame.clone(), per.clone()]);
    families::define(&mut prj, f).unwrap();
    let row = Row::Option("usb".into());
    let off = Preview { derived: false, repeated: false, ..Preview::default() };
    let m = model(&prj, k, ("2", &["usb".to_string()]), (&row, None), Shown::Canvas { context: true, faded: false, marks: off }).unwrap();
    assert!(m.colors.contains(&frame.color) && !m.colors.contains(&Mark::Changed.fill()));
    assert!(!m.colors.contains(&Mark::Repeated.fill()));
    let m = model(&prj, k, ("2", &["usb".to_string()]), (&row, None), Shown::canvas(true)).unwrap();
    assert!(m.colors.contains(&Mark::Changed.fill()) && m.colors.contains(&Mark::Repeated.fill()));
}

#[test]
fn a_body_hidden_by_del_in_a_family_built_on_another_is_deleted_entirely_there() {
    // Review R58.16 (mouse check of P19b): in Expert Del hides a body of the base family by its
    // rule Visible No; Delete entirely then leaves it out of this family only.
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", true).unwrap();
    let mut list = layered(&prj, &k).to_vec();
    let n = list.len();
    list[0].rules = crate::app::symbol_editor::family::expert::with_visible_base(&list[0].rules, "nein");
    let mut f = families::editable(families::get(&prj, &k).unwrap());
    families::put_bodies(&prj, &mut f, list);
    families::define(&mut prj, f).unwrap();
    assert_eq!(families::bodies_of(&prj, &k).len(), n);
    let own = deleted_whole_all(&prj, &k, &[0]).expect("deleted");
    families::define(&mut prj, own).unwrap();
    assert_eq!(families::bodies_of(&prj, &k).len(), n - 1, "left out of this family");
    assert_eq!(families::bodies_of(&prj, "socket.schuko").len(), n, "the base keeps it");
}

#[test]
fn what_a_variant_changes_of_a_body_it_takes_over_is_green() {
    use openecraft_ui::style::mark::State;
    // Review P21 (B19.7 for every kind of inheritance): a body the variant edited changes is
    // marked as a value's is; a variant of the number only repeats, which is no change.
    let frame = Body { shift: "wall ? 5 : 0".into(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let own = Body { when: vec!["wall".into()], ..Body::new(Shape::Box { size: [1.0; 3] }) };
    assert!(changed_body(&frame, &Row::Variant("wall".into())));
    assert!(!changed_body(&own, &Row::Variant("wall".into())), "its own body");
    assert!(!changed_body(&frame, &Row::Variant("2".into())));
    assert_eq!(body_state(&frame, &Row::Variant("wall".into())), State::Changed);
}

#[test]
fn the_effect_of_a_value_is_what_it_adds_changes_or_hides_however() {
    // Reviews R60.9, R60.10 (auxiliary switch): a body in a group with the condition of the value
    // is an effect of the value as much as one with the condition itself; the card counts it and
    // the value is not "without effect".
    let mut prj = Project::default();
    let k = "socket.schuko";
    let aux = Body { name: "Aux".into(), group: "g".into(), ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let coloured = Body { name: "Frame".into(), changes: vec![openecraft_parts::bodies::BodyChange { when: vec!["usb".into()], color: Some([1, 2, 3]), ..Default::default() }], ..Body::new(Shape::Box { size: [2.0; 3] }) };
    let gone = Body { name: "Lid".into(), when: vec!["!usb".into()], ..Body::new(Shape::Box { size: [3.0; 3] }) };
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(vec![aux, coloured, gone, Body::new(Shape::Box { size: [4.0; 3] })]);
    f.groups = vec![openecraft_core::model::families::BodyGroup { key: "g".into(), name: "G".into(), when: vec!["usb".into()], ..Default::default() }];
    families::define(&mut prj, f).unwrap();
    assert_eq!(effects(&prj, k, ("", &[]), "usb"), vec![Effect::Added, Effect::Changed, Effect::Hidden, Effect::None]);
    let doc = Doc::Family(k.into());
    assert_eq!(crate::app::symbol_editor::family::layer_counts(&prj, &doc, None, "usb"), (1, 2));
    assert!(!crate::app::symbol_editor::family::without_effect(&prj, &doc, None, "usb"));
    // Edited, the value draws the body of the group as its own and the changed one green.
    let (added, changed) = row_effects(&prj, k, ("", &[]), &Row::Option("usb".into()));
    assert_eq!((added, changed), (vec![0], vec![1]));
}

#[test]
fn in_the_base_form_what_the_number_shown_changes_is_green() {
    // Review R60.2 (socket outlet, number 2): the long frame grows with the number shown and is
    // marked as changed; the boxes repeated per piece are not changed (R42.2).
    let mut prj = Project::default();
    let k = "socket.schuko";
    let frame = Body { name: "Frame".into(), grow: "count-1".into(), step: [71.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [80.0, 80.0, 10.0] }) };
    let flush = Body { name: "Box".into(), repeat: "count".into(), step: [71.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [60.0; 3] }) };
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(vec![frame, flush]);
    families::define(&mut prj, f).unwrap();
    assert_eq!(row_effects(&prj, k, ("2", &[]), &Row::Base).1, vec![0]);
    assert!(row_effects(&prj, k, ("1", &[]), &Row::Base).1.is_empty(), "one piece: as the base form");
}

#[test]
fn a_body_changed_in_a_family_built_on_another_is_green_and_marked() {
    use openecraft_ui::style::mark::{look, State};
    // Review P21: green wherever something is changed against what is inherited, also in a family
    // built on another; a body only taken over or added is not changed.
    let mut prj = Project::default();
    let base = "user.p21base";
    let body = |n: &str, s: f32| Body { name: n.into(), ..Body::new(Shape::Box { size: [s; 3] }) };
    families::define(&mut prj, DeviceFamily { key: base.into(), name: "Base".into(), bodies: Some(vec![body("A", 1.0), body("B", 2.0)]), ..Default::default() }).unwrap();
    families::define(&mut prj, DeviceFamily { key: "user.p21child".into(), name: "Child".into(), parent: base.into(), ..Default::default() }).unwrap();
    let k = "user.p21child";
    assert!(changed_in_family(&prj, k).is_empty(), "taken over as it is");
    let mut list = layered(&prj, k);
    list[1].shape = Shape::Box { size: [5.0; 3] };
    list.push(body("C", 3.0));
    let mut own = families::editable(families::get(&prj, k).unwrap());
    families::put_bodies(&prj, &mut own, list);
    families::define(&mut prj, own).unwrap();
    assert_eq!(changed_in_family(&prj, k), vec![1]);
    assert_eq!(row_effects(&prj, k, ("", &[]), &Row::Base).1, vec![1]);
    let m = model(&prj, k, ("", &[]), (&Row::Base, None), Shown::canvas(true)).unwrap();
    assert!(m.colors.contains(&look(State::Changed).fill.unwrap()), "green on the drawing area");
}

#[test]
fn a_click_on_a_body_taken_over_only_chooses_it() {
    // Review P21 (R47.21, R58.14): in a variant, a value and a family built on another a click on
    // a body it takes over chooses it there; nothing of the family changes until it is edited.
    let prj = Project::default();
    let before = families::get(&prj, "socket.schuko").cloned();
    let mut se = crate::app::symbol_editor::SymbolEditor { row: Row::Variant("wall".into()), ..Default::default() };
    se.bodies.click(0, false);
    assert_eq!((se.bodies.first, se.row.clone()), (Some(0), Row::Variant("wall".into())));
    assert_eq!(families::get(&prj, "socket.schuko").cloned(), before);
}

#[test]
fn deleting_in_a_value_or_variant_deletes_only_what_is_there_alone() {
    // Review R60.6 (B3.12, U1): in a value or a variant, a body that holds elsewhere too (`v||w`, a
    // base body repeated per piece) is only hidden there; one there with the value alone (also by
    // the condition of its group) is deleted.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let either = Body { name: "Either".into(), when: vec!["usb|spd".into()], ..Body::new(Shape::Box { size: [1.0; 3] }) };
    let grouped = Body { name: "Aux".into(), group: "g".into(), ..Body::new(Shape::Box { size: [2.0; 3] }) };
    let per = Body { name: "Per".into(), repeat: "count".into(), ..Body::new(Shape::Box { size: [3.0; 3] }) };
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(vec![either.clone(), grouped.clone(), per.clone()]);
    f.groups = vec![openecraft_core::model::families::BodyGroup { key: "g".into(), name: "G".into(), when: vec!["usb".into()], ..Default::default() }];
    families::define(&mut prj, f).unwrap();
    let usb = Row::Option("usb".into());
    assert!(!only_here(&prj, k, &either, &usb), "also with the surge protection");
    assert!(only_here(&prj, k, &grouped, &usb), "by its group with the value alone");
    assert!(!only_here(&prj, k, &per, &Row::Variant("ip44".into())), "the base form in every variant");
    assert!(only_here(&prj, k, &per, &Row::Base));
    let after = deleted_all(&prj, k, &usb, &[0, 1]).unwrap();
    families::define(&mut prj, after).unwrap();
    let list = layered(&prj, k);
    assert_eq!(list.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Either", "Per"]);
    assert_eq!(list[0].when, ["usb|spd", "!usb"], "hidden with the value only");
}

#[test]
fn what_is_set_on_a_body_while_a_variant_is_edited_is_its_change_and_green() {
    // Mouse proof P21 (R60.5): a field of a body of the base form changed while a variant was
    // edited changed the body for every variant and was not green; set in the variant's layer, it
    // holds with the variant only and is green there.
    let mut prj = Project::default();
    let k = "t";
    let mut f = openecraft_core::model::families::DeviceFamily { key: k.into(), name: "T".into(), ..Default::default() };
    f.bodies = Some(vec![Body::new(Shape::Box { size: [1.0; 3] })]);
    families::define(&mut prj, f).unwrap();
    for name in ["one", "two"] {
        let v = families::drawings::add_variant(&mut prj, k, name).unwrap();
        families::drawings::rename_variant(&mut prj, k, &v, name).unwrap();
    }
    let v = "one".to_string();
    let ctx = openecraft_core::families::values::layer_context(&prj, k, &v).expect("a variant is a layer");
    let before = layered(&prj, k)[0].size();
    openecraft_core::families::values::set(&mut prj, k, &openecraft_core::families::rules::body_target(0), openecraft_parts::rules::SIZE, "7; 8; 9", &ctx).unwrap();
    let (_, changed) = row_effects(&prj, k, (&v, &[]), &Row::Variant(v.clone()));
    assert!(changed.contains(&0), "{changed:?}");
    let other = families::variants(&prj, k).into_iter().map(|(_, x)| x.key).find(|x| x != &v && x.parse::<u32>().is_err());
    if let Some(o) = other {
        let b = layered(&prj, k)[0].applied(&values_for(&prj, k, &o, &[]));
        assert_eq!(b.size(), before, "another variant keeps it");
    }
}

#[test]
fn the_place_without_the_rules_is_a_dashed_box_where_a_value_moves_a_body() {
    // B13.7: "Wahlweise zeigt ein gestrichelter Umriss die Lage ohne die Änderung einer Regel."
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    let plate = Body { name: "Plate".into(), ..Body::new(Shape::Box { size: [80.0, 80.0, 10.0] }) };
    let lid = Body { name: "Lid".into(), at: [10.0, 0.0, 10.0], changes: vec![openecraft_parts::bodies::BodyChange { when: vec!["ip55".into()], at: Some([30.0, 0.0, 10.0]), ..Default::default() }], ..Body::new(Shape::Box { size: [20.0, 20.0, 2.0] }) };
    let tinted = Body { name: "Tinted".into(), changes: vec![openecraft_parts::bodies::BodyChange { when: vec!["ip55".into()], color: Some([1, 2, 3]), ..Default::default() }], ..Body::new(Shape::Box { size: [5.0, 5.0, 5.0] }) };
    f.bodies = Some(vec![plate, lid, tinted]);
    f.zero = [0.0, 0.0, 0.0];
    families::define(&mut prj, f).unwrap();
    assert!(unruled_boxes(&prj, k, ("1", &[])).is_empty(), "without the value nothing is moved");
    let moved = unruled_boxes(&prj, k, ("1", &["ip55".to_string()]));
    assert_eq!(moved, vec![([10.0, 0.0, 10.0], [30.0, 20.0, 12.0])], "the lid where it is without the value; a colour moves nothing");
}

#[test]
fn a_body_made_in_a_variant_belongs_to_that_variant_alone() {
    // Found by mouse for test version 6: it went into the base form and showed in every variant.
    let row = Row::Variant("two_way".into());
    assert_eq!(condition_of_new(&row), vec!["two_way".to_string()]);
    assert!(condition_of_new(&Row::Base).is_empty());
    assert_eq!(condition_of_new(&Row::Variant("2".into())), vec!["count=2".to_string()]);
}

#[test]
fn a_condition_names_a_variant_by_its_name_not_by_its_key() {
    let prj = openecraft_core::model::Project::default();
    let key = families::all(&prj).into_iter().find(|f| families::variants(&prj, &f.key).iter().any(|(_, v)| v.key == "two_way")).unwrap().key.clone();
    let text = condition_text(&prj, &key, &["!two_way".to_string()]);
    assert!(!text.contains("two_way"), "{text}");
}

#[test]
fn a_body_hidden_in_another_variant_is_orange_where_it_is_drawn_as_it_is() {
    // Review R61.8: on the drawing area a body drawn as it is and hidden in another variant or
    // value is orange after the legend; the one chosen and one of another mark keep theirs; off
    // with its switch.
    let plain = || Body::new(Shape::Box { size: [1.0; 3] });
    let list = vec![plain(), plain(), Body { color: Mark::Changed.key(), ..plain() }, plain()];
    let mut marked = list.clone();
    marked[1].color = CHOSEN;
    elsewhere_marked(&mut marked, &[0, 1, 2], Preview::default());
    assert_eq!(marked[0].color, Mark::Elsewhere.key());
    assert_eq!(marked[1].color, CHOSEN);
    assert_eq!(marked[2].color, Mark::Changed.key());
    assert_eq!(marked[3].color, list[3].color, "not hidden elsewhere");
    let mut off = list.clone();
    elsewhere_marked(&mut off, &[0], Preview { elsewhere: false, ..Preview::default() });
    assert_eq!(off[0].color, list[0].color);
}

#[test]
fn the_kind_of_a_body_gives_its_symbol_and_name_alike_in_the_ribbon_the_structure_and_the_window() {
    // B1.15 (P25): the ribbon, the structure and the window each had a table of the shapes, and
    // the window called an extrusion "Profile"; the kind gives both from one table.
    let schema = openecraft_core::families::schema::Schema::builtin();
    let Some(openecraft_core::families::schema::ValueType::Choice(window)) = schema.prop(openecraft_core::families::schema::ElementKind::Body, "shape").map(|p| p.value) else { panic!("the shape is a choice") };
    for k in NewBody::ALL {
        let mut b: Vec<Body> = Vec::new();
        apply(&mut b, &BodyOp::Add(k), None);
        assert_eq!(NewBody::of(&b[0].shape), k, "added as chosen");
        assert!(kind_text(&b[0]).starts_with(k.title()), "{}", kind_text(&b[0]));
        assert!(window.iter().any(|(_, t)| tr(t) == k.title()), "the window names {:?} as the ribbon", k);
    }
    let icons: std::collections::BTreeSet<_> = NewBody::ALL.iter().map(|k| format!("{:?}", k.icon())).collect();
    assert_eq!(icons.len(), 4, "a symbol of its own for each kind");
}

#[test]
fn a_body_taken_over_moved_or_turned_in_a_variant_is_changed_in_that_variant_only() {
    // R59.2, R60.5: dragged (or moved by the arrows) in a variant, a body taken over was moved
    // for every variant.
    let prj = Project::default();
    let k = "switch";
    let row = Row::Variant("on_off".into());
    let list = layered(&prj, k);
    let i = list.iter().position(|b| !own_body(b, &row)).unwrap();
    let was = list[i].at;
    let to = [was[0], was[1] + 7.0, was[2]];
    let own = placed(&prj, k, ("on_off", &[]), (&row, false), &[(i, to)]).unwrap();
    let mut after = Project::default();
    after.property_db.families.push(own);
    let b = &layered(&after, k)[i];
    assert_eq!(b.at, was, "the body of every variant stays");
    assert_eq!(b.changed_by_value("on_off").at, to);
    assert_eq!(place_of(b, &row, false, &Default::default()), to);
    assert!(changed_body(b, &row), "green");
    let mut turned = vec![Body::new(Shape::Box { size: [10.0, 4.0, 2.0] })];
    apply_in(&mut turned, &BodyOp::Turn(0), Some(0), &row);
    assert_eq!(turned[0].size(), [10.0, 4.0, 2.0]);
    assert_eq!(turned[0].changed_by_value("on_off").size(), [4.0, 10.0, 2.0]);
    // TV7 e: a cylinder and a freely drawn outline turned or mirrored in one variant change only
    // there, the base form stays.
    let outline = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [2.0, 6.0]];
    for (shape, op) in [(Shape::Cylinder { r: 2.0, len: 10.0, axis: 0 }, BodyOp::Turn(0)), (Shape::Extrusion { outline: outline.clone(), depth: 3.0 }, BodyOp::Turn(0)), (Shape::Extrusion { outline, depth: 3.0 }, BodyOp::Mirror(0))] {
        let mut list = vec![Body::new(shape.clone())];
        apply_in(&mut list, &op, Some(0), &row);
        assert_eq!(list[0].shape, shape, "{op:?}: the base form stays");
        let mut alone = vec![Body::new(shape.clone())];
        apply(&mut alone, &op, Some(0));
        let changed = list[0].changed_by_value("on_off");
        assert_eq!((changed.shape, changed.at), (alone[0].shape.clone(), alone[0].at), "{op:?}: changed in the variant");
    }
}

#[test]
fn show_them_again_in_3d_takes_the_hiding_of_a_value_off_every_body() {
    // TV7 a: the line over the 3D drawing area shows the bodies a value hides again, as in 2D.
    let body = |when: &[&str]| Body { when: when.iter().map(|t| t.to_string()).collect(), ..Body::new(Shape::Box { size: [2.0; 3] }) };
    let mut list = vec![body(&["!ip55"]), body(&["!ip55", "count>1"]), body(&["!usb"])];
    assert_eq!(apply_in(&mut list, &BodyOp::ShowAgainWith("ip55".into()), None, &Row::Option("ip55".into())), None);
    let left: Vec<Vec<String>> = list.iter().map(|b| b.when.clone()).collect();
    assert_eq!(left, vec![vec![], vec!["count>1".to_string()], vec!["!usb".to_string()]]);
}

#[test]
fn the_views_of_the_editor_show_a_device_of_several_poles_with_each_pole() {
    // R63.2: the 3D view and the pictures of the fuse family showed one pole for "3-polig".
    let prj = Project::default();
    assert_eq!(values_for(&prj, "fuse", "3p", &[]).get("count"), Some(&3.0));
    assert_eq!(values_for(&prj, "fuse", "1p", &[]).get("count"), Some(&1.0));
    let doc = Doc::Family("fuse".into());
    let width = |v: &str| {
        let (lo, hi) = family_mesh(&prj, &doc, (v, &[]), None).unwrap().bounds();
        hi[0] - lo[0]
    };
    assert!(width("3p") > 2.5 * width("1p"), "three poles side by side: {} against {}", width("3p"), width("1p"));
}

#[test]
fn the_copies_of_a_body_placed_by_a_rule_stand_on_their_own_pieces() {
    // R63.2 (mouse check): the fuse links of an NH1 fuse base of three poles stood on one
    // another, their rule of the place put every copy back on the first pole.
    let prj = Project::default();
    let shown = families::shown_options(&prj, "fuse", &["nh1".to_string()]);
    let values = values_for(&prj, "fuse", "3p", &shown);
    assert_eq!(values.get("count"), Some(&3.0));
    let all = layered(&prj, "fuse");
    let split = repeated_split(&all, &values, None, false);
    let link = all.iter().position(|b| b.name == "NH fuse link").unwrap();
    let places: Vec<f32> = split
        .iter()
        .filter(|(i, _)| *i == link)
        .flat_map(|(_, b)| {
            // As the mesh makes it: with its rules applied.
            let b = b.applied(&values);
            let (mode, how) = b.repeat_spec();
            let at = b.at[0];
            openecraft_parts::repeat::instances(mode, how, &values, b.step).into_iter().map(move |d| at + d.offset[0])
        })
        .collect();
    assert_eq!(places, vec![2.0, 54.0, 106.0], "one fuse link a pole, 52 mm apart");
}
