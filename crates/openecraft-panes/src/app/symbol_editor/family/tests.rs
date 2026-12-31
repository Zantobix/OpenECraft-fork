use super::*;
use value_delete::{affected_by_value, delete_value_ask};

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
fn the_3d_views_draw_the_device_on_the_wall_or_the_rail_never_a_box_of_their_own() {
    // Review R37.16: the flush box and the surface box are bodies of the device like any
    // other; the views draw only the wall or the mounting rail, the place in the wall
    // follows from the zero point.
    use openecraft_core::parts::reference::Reference;
    assert_eq!(mounting_drawn(Some(families::Mounting::Rail), None), Some(Reference::Rail));
    for m in families::Mounting::ALL.into_iter().filter(|m| *m != families::Mounting::Rail) {
        assert_eq!(mounting_drawn(Some(m), None), Some(Reference::Wall), "{m:?}");
    }
    assert_eq!(mounting_drawn(None, None), None);
    assert_eq!(SEEN_THROUGH, [openecraft_core::parts::reference::WALL, openecraft_core::parts::reference::RAIL]);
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
    let kinds: Vec<_> = families::params::of_family(&prj, &k).settable().map(|p| (p.key.clone(), p.kind.clone(), p.default.clone())).collect();
    assert!(kinds.iter().any(|(key, kind, _)| key == families::COUNT_PARAMETER && matches!(kind, families::params::Kind::Count { min: 1, max: 4 })), "{kinds:?}");
    assert_eq!(kinds.iter().filter(|(_, kind, _)| matches!(kind, families::params::Kind::Choice { .. })).count(), 2, "{kinds:?}");
    assert_eq!(kinds.iter().filter(|(_, kind, _)| matches!(kind, families::params::Kind::YesNo)).count(), 1, "{kinds:?}");
    // The choice of exactly one has a default, the one of at most one none.
    let groups: Vec<_> = families::options(&prj, &k).iter().map(|(_, o)| o.group.clone()).filter(|g| !g.is_empty()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let kinds_of: Vec<_> = groups.iter().map(|g| families::choice_kind(&prj, &k, g)).collect();
    assert!(kinds_of.contains(&families::ChoiceKind::Exactly) && kinds_of.contains(&families::ChoiceKind::AtMost), "{kinds_of:?}");
    let exactly = &groups[kinds_of.iter().position(|x| *x == families::ChoiceKind::Exactly).unwrap()];
    assert!(!families::default_of(&prj, &k, exactly).is_empty());
    // Numbers are made, none is stored.
    assert!(families::get(&prj, &k).unwrap().older_form().variants.is_empty());
    assert!(families::placeable(&prj, &k));
}

#[test]
fn a_rectangle_is_listed_as_a_rectangle() {
    // Found while writing the tutorial of R33.15: a drawn rectangle was listed as a polygon.
    let rect = Prim::Poly { pts: vec![p(0.0, 0.0), p(4.0, 0.0), p(4.0, 3.0), p(0.0, 3.0)], closed: true, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 };
    assert_eq!(element_kind(&rect).1, tr("Rectangle"));
    let slanted = Prim::Poly { pts: vec![p(0.0, 0.0), p(4.0, 1.0), p(4.0, 3.0), p(0.0, 3.0)], closed: true, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 };
    assert_eq!(element_kind(&slanted).1, tr("Polygon"));
}

#[test]
fn an_element_put_under_a_number_goes_to_its_layer_and_back() {
    // R34.8: "count > 1" is a condition of an element; the layer of the number goes in at
    // the top, so the layer the element came from moves down by one.
    let el = Prim::Poly { pts: vec![p(0.0, 0.0), p(4.0, 0.0)], closed: false, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 };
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
    let el = Prim::Poly { pts: vec![p(0.0, 0.0), p(4.0, 0.0)], closed: false, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 };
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
    let el = Prim::Poly { pts: vec![p(0.0, 0.0), p(4.0, 0.0)], closed: false, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 };
    let count = SymbolLayer { key: "count>1".into(), role: LayerRole::Option, prims: vec![el.clone()], repeat: Some(openecraft_core::geom::P { x: 5.0, y: 0.0 }), ..Default::default() };
    let usb = SymbolLayer { key: "usb".into(), role: LayerRole::Option, prims: vec![el], ..Default::default() };
    let layers = vec![count, usb];
    assert_eq!(copies_seen(&layers, None, (&["3"], &[]), 3).len(), 2, "common graphics");
    assert_eq!(copies_seen(&layers, Some(1), (&["3"], &[]), 3).len(), 2, "another layer edited");
    assert!(copies_seen(&layers, None, (&["1"], &[]), 1).is_empty(), "one piece");
}

#[test]
fn the_drawing_zooms_in_further_than_before() {
    // Review R35.8: the zoom of the 2D drawing stopped at 60 pixels per millimetre.
    let mut z = 12.0;
    for _ in 0..40 {
        z = zoomed(z, 1.25);
    }
    assert_eq!(z, ZOOM.1);
    assert!(ZOOM.1 >= 400.0);
    assert_eq!(zoomed(4.0, 0.1), ZOOM.0);
}

#[test]
fn the_tabs_of_the_ribbon_are_named_as_the_views() {
    // Review R35.10: the tab of the drawings said "Draw" (German "Zeichnen") while the
    // button of the view said "2D".
    for lang in [openecraft_i18n::Lang::En, openecraft_i18n::Lang::De, openecraft_i18n::Lang::Fr, openecraft_i18n::Lang::Es] {
        openecraft_i18n::with_lang(lang, || {
            assert_eq!(tab_title(1), tr("2D"));
            assert_eq!(tab_title(2), tr("3D"));
        });
    }
}

#[test]
fn the_bottom_value_of_a_parameter_cannot_be_moved_down() {
    // Review R35.2: "Flush-mounted", the bottom value of the mounting, could still be moved
    // down (it swapped with a value of another parameter); the same for the top one up.
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    let k = "socket.schuko";
    se.doc = Doc::Family(k.into());
    let group_of = |prj: &Project, o: &str| families::options(prj, k).into_iter().find(|(_, x)| x.key == o).map(|(_, x)| x.group.clone()).unwrap();
    let group = group_of(&prj, "flush");
    let bottom = families::bottom_of(&prj, k, &group);
    let doc = Doc::Family(k.into());
    let (_, os) = members(&prj, &doc);
    let n = os.iter().position(|o| o.key == bottom).unwrap();
    let in_group: Vec<usize> = (0..os.len()).filter(|m| os[*m].group == group).collect();
    let top = *in_group.last().unwrap();
    // A copy of its own first: the built-in values are inherited by nothing here.
    apply(&mut prj, &mut se, Edit::MoveOption(os[top].key.clone(), true)).unwrap();
    let (_, os) = members(&prj, &doc);
    assert!(!can_move(&os, n, false), "the bottom one");
    assert!(can_move(&os, n, true));
    assert!(!can_move(&os, top, true), "the top one");
    let before: Vec<String> = families::options(&prj, k).into_iter().map(|(_, o)| o.key.clone()).collect();
    apply(&mut prj, &mut se, Edit::MoveOption(bottom.clone(), false)).unwrap();
    let after: Vec<String> = families::options(&prj, k).into_iter().map(|(_, o)| o.key.clone()).collect();
    assert_eq!(before, after, "nothing moved");
    assert_eq!(families::bottom_of(&prj, k, &group), bottom);
}

#[test]
fn a_choice_is_not_turned_into_values_each_yes_or_no() {
    // Review R35.3: the menu of the kind of a parameter offered "Each yes or no".
    use families::ChoiceKind::{AtMost, Exactly, Together};
    assert_eq!(kinds_offered(Exactly), [Exactly, AtMost]);
    assert_eq!(kinds_offered(AtMost), [Exactly, AtMost]);
    assert_eq!(kinds_offered(Together), [Exactly, AtMost, Together], "a folder of yes/no values keeps its kind");
}

#[test]
fn the_pieces_are_put_side_by_side_by_a_switch_instead_of_a_step() {
    // Review R35.11: a switch instead of the step: the pieces next to each other by the
    // width of the device; switched off, the step is that width, so nothing moves.
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    let k = "socket.schuko";
    se.doc = Doc::Family(k.into());
    assert!(!side_by_side(&families::bodies_of(&prj, k)), "the outlets of the socket outlet keep their step of 71 mm");
    apply(&mut prj, &mut se, Edit::SideBySide(true)).unwrap();
    let list = families::bodies_of(&prj, k).to_vec();
    assert!(side_by_side(&list));
    let shown = |prj: &Project, n: &str| bodies::model(prj, k, (n, &[]), (&Row::Base, None), bodies::Shown::Preview(Preview::default())).unwrap().bounds();
    let (lo, hi) = shown(&prj, "2");
    assert!((hi[0] - lo[0] - 160.0).abs() < 0.01, "two frames of 80 mm: {}", hi[0] - lo[0]);
    apply(&mut prj, &mut se, Edit::SideBySide(false)).unwrap();
    assert!(!side_by_side(&families::bodies_of(&prj, k)));
    assert!(families::bodies_of(&prj, k).iter().filter(|b| b.stepped()).all(|b| b.step == [80.0, 0.0, 0.0]));
    let (lo2, hi2) = shown(&prj, "2");
    assert_eq!((lo, hi), (lo2, hi2), "nothing moved");
}

#[test]
fn the_picture_of_each_value_shows_that_value_and_not_the_default() {
    // Review R35.12: the pictures of the values of a parameter are the model with that
    // value, each one different from the default.
    let prj = Project::default();
    let k = "socket.schuko";
    let doc = Doc::Family(k.into());
    let model = |with: &[String]| family_mesh(&prj, &doc, ("1", &families::shown_options(&prj, k, with)), None).unwrap();
    let default = model(&[]);
    for (_, o) in families::options(&prj, k) {
        if families::shown_options(&prj, k, &[]).contains(&o.key) {
            continue;
        }
        let m = model(&families::toggle(&prj, k, &[], &o.key));
        assert!(m.vertices != default.vertices || m.colors != default.colors, "{} is drawn as the default", o.key);
    }
}

#[test]
fn without_the_derived_colour_the_other_elements_are_drawn_as_lines() {
    // Found while checking R35.4: elements without a colour of their own stayed blue with
    // the preview without the derived colour. R38.17: marks instead of colours, each by
    // its switch.
    assert_eq!(marks_of(Preview { derived: false, repeated: false, inherited: false, ..Preview::default() }), [None, None, None]);
    assert_eq!(marks_of(Preview::default()), [Some(Mark::Changed), Some(Mark::Repeated), Some(Mark::Taken)]);
    assert_eq!(marks_of(Preview { derived: false, repeated: true, inherited: false, ..Preview::default() }), [None, Some(Mark::Repeated), None]);
}

#[test]
fn the_pieces_of_the_preview_are_its_own_and_its_legend_only_shows_while_coloured() {
    // Review R37.3: the number of pieces of the preview does not change the drawing area
    // (it keeps that of the base configuration); R37.6: the legend only while a colour is on.
    let p = Preview::default();
    assert_eq!(p.look("2", Some((1, 4))), "2", "none set: that of the base configuration");
    let p = Preview { pieces: Some(3), ..p };
    assert_eq!(p.look("2", Some((1, 4))), "3");
    assert_eq!(p.look("2", Some((1, 2))), "2", "within the range");
    assert_eq!(p.look("v1", None), "v1", "a family without a number");
    assert!(Preview::default().coloured() && Preview::default().mounting, "the marks and the mounting by default");
    assert!(!Preview { derived: false, repeated: false, inherited: false, ..Preview::default() }.coloured());
}

#[test]
fn the_drawing_area_shows_the_context_and_the_mounting_by_default() {
    // Review R37.11, R37.12: the rest of the base configuration grey beside what is edited;
    // the tools and switches of the drawing area are its own, the preview has its icons.
    let se = SymbolEditor::default();
    assert_eq!(se.canvas, Canvas { context: true, mounting: true, grid: true, before: None, follows: true, shown_variant: String::new(), unruled: false });
    assert!(!se.moving && !se.zero_pick);
}

#[test]
fn the_pictures_and_the_preview_show_the_base_configuration_with_the_value_edited() {
    // Review R37.4, R37.12: fixed pictures – the base configuration with only the value of
    // the card, whatever else was chosen; a layer of the number with enough pieces.
    let prj = Project::default();
    let k = "socket.schuko";
    let doc = Doc::Family(k.into());
    let (vs, os) = members(&prj, &doc);
    let (_, _, def) = families::count_range(&prj, k).unwrap();
    let base = families::shown_options(&prj, k, &[]);
    assert_eq!(configuration(&prj, &doc, &Row::Base, (&vs, &os), ""), (def.to_string(), base.clone()));
    let usb = os.iter().find(|o| o.key == "usb").expect("the USB charger");
    let (look, shown) = configuration(&prj, &doc, &Row::Option(usb.key.clone()), (&vs, &os), "");
    assert_eq!(look, def.to_string());
    assert!(shown.contains(&"usb".to_string()));
    assert!(base.iter().all(|o| shown.contains(o) || os.iter().any(|x| &x.key == o && !x.group.is_empty() && x.group == usb.group)), "{shown:?}");
    let (look, _) = configuration(&prj, &doc, &Row::Option("count>2".into()), (&vs, &os), "");
    assert_eq!(look, def.max(3).to_string());
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || {
        assert_eq!(row_title(&Row::Option("count>2".into()), (&vs, &os)).as_deref(), Some("Number > 2"));
        assert_eq!(row_title(&Row::Base, (&vs, &os)), None);
    });
}

#[test]
fn a_parameter_moves_among_the_own_parameters_only() {
    // Review R36.1: the arrows of a folder; an inherited parameter stays where it is.
    let m = |key: &str, group: &str, inherited: bool| Member { key: key.into(), group: group.into(), inherited, ..Default::default() };
    let os = [m("base", "", true), m("a1", "A", false), m("a2", "A", false), m("yes", "", false), m("b1", "B", false)];
    assert!(!can_move_parameter(&os, 0, true), "inherited");
    assert!(!can_move_parameter(&os, 2, false), "below it only an inherited one");
    assert!(can_move_parameter(&os, 2, true) && can_move_parameter(&os, 1, true), "any value names its folder");
    assert!(can_move_parameter(&os, 3, true) && can_move_parameter(&os, 3, false));
    assert!(!can_move_parameter(&os, 4, true), "at the top");
}

#[test]
fn the_preview_shows_the_result_split_by_where_it_comes_from() {
    // Review R36.8: the preview pane draws the other layers derived, the copies repeated per
    // piece and the variables filled in, each switched by its icon.
    let el = Prim::Line { a: openecraft_core::geom::p(0.0, 0.0), b: openecraft_core::geom::p(1.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    let text = Prim::Text { pos: openecraft_core::geom::p(0.0, 0.0), text: "{count}".into(), size: 1.0, anchor: symbols::Anchor::Left, angle: None, color: None, valign: symbols::VAlign::Middle, width_factor: 1.0 };
    let per = SymbolLayer { key: "count>1".into(), role: LayerRole::Option, prims: vec![el.clone()], repeat: Some(openecraft_core::geom::P { x: 5.0, y: 0.0 }), ..Default::default() };
    let u = UserSymbol { prims: vec![text], layers: vec![per], ..Default::default() };
    let [around, own, _, copies, around_repeated] = result_prims(&u, &Row::Base, ("3", &[]), false);
    // Review R39.8: what is taken over from a layer repeated per piece is marked as such,
    // as on the drawing area.
    assert_eq!((around.len(), around_repeated.len(), own.len(), copies.len()), (0, 1, 1, 2));
    assert!(matches!(&own[0], Prim::Text { text, .. } if text == "{count}"));
    let [_, own, _, _, _] = result_prims(&u, &Row::Base, ("3", &[]), true);
    assert!(matches!(&own[0], Prim::Text { text, .. } if text == "3"));
}

#[test]
fn the_preview_is_docked_below_what_is_in_the_panel_and_taken_out_again() {
    // Review R36.3: the preview docked at the right (below the parameters) or at the
    // left (below the structure and the properties).
    let mut right = side_tree();
    side_keep(&mut right, SidePane::Preview, true);
    side_keep(&mut right, SidePane::Preview, true);
    assert!(right.tiles.find_pane(&SidePane::Preview).is_some() && right.tiles.find_pane(&SidePane::Parameters).is_some());
    assert_eq!(right.tiles.tiles().filter(|t| matches!(t, egui_tiles::Tile::Pane(SidePane::Preview))).count(), 1);
    side_keep(&mut right, SidePane::Preview, false);
    assert!(right.tiles.find_pane(&SidePane::Preview).is_none());
    let mut left = left_tree();
    side_keep(&mut left, SidePane::Preview, true);
    assert!(left_tree_whole(&left) && left.tiles.find_pane(&SidePane::Preview).is_some());
}

#[test]
fn the_3d_preview_takes_two_thirds_of_the_height_and_shrinks_with_the_pane() {
    // Review R38.6 (R37.1 before: half): 3D the upper two thirds, the drawings the lower
    // third, also when the pane is pushed down (R37.7).
    assert_eq!(preview_split(600.0), (400.0, 200.0));
    assert_eq!(preview_split(101.0), (68.0, 33.0));
    assert_eq!(preview_split(-5.0), (0.0, 0.0));
    // A-R54 Nr. 12: dragged, the share is kept within bounds.
    assert_eq!(shown::split_at(600.0, None), (400.0, 200.0));
    assert_eq!(shown::split_at(600.0, Some(0.5)), (300.0, 300.0));
    assert_eq!(shown::split_at(600.0, Some(0.99)), (510.0, 90.0));
}

#[test]
fn dragging_the_line_of_the_panel_at_the_right_leaves_that_at_the_left() {
    // Review R38.8 (video 1): the lines between the panes of both panels had the same id,
    // so that the line between the parameters and the preview moved the one between the
    // structure and the properties as well.
    let mut left = left_tree();
    let mut right = side_tree();
    side_keep(&mut right, SidePane::Preview, true);
    let shares = |t: &egui_tiles::Tree<SidePane>| -> Vec<f32> {
        t.tiles.tiles().filter_map(|tile| match tile {
            egui_tiles::Tile::Container(egui_tiles::Container::Linear(l)) => Some(l.children.iter().map(|c| l.shares[*c]).collect::<Vec<f32>>()),
            _ => None,
        }).flatten().collect()
    };
    let before = (shares(&left), shares(&right));
    let ctx = egui::Context::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
    let frame = |events: Vec<egui::Event>, left: &mut egui_tiles::Tree<SidePane>, right: &mut egui_tiles::Tree<SidePane>| {
        let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            ui.horizontal_top(|ui| {
                for tree in [&mut *left, &mut *right] {
                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        let mut draw = |_: &mut egui::Ui, _: SidePane| {};
                        let mut behavior = SideTabs { draw: &mut draw, request: None, floating: false, layers: false };
                        ui.allocate_ui(egui::vec2(300.0, 500.0), |ui| tree_ui(ui, tree, &mut behavior));
                    });
                }
            });
        });
        out.textures_delta.clear();
    };
    frame(Vec::new(), &mut left, &mut right);
    // The line of the panel at the right: where its two parts meet.
    let line = right.tiles.tiles().find_map(|t| match t {
        egui_tiles::Tile::Container(egui_tiles::Container::Linear(l)) => right.tiles.rect(l.children[0]).map(|r| egui::pos2(r.center().x, r.bottom() + 1.0)),
        _ => None,
    }).expect("the line between parameters and preview");
    let press = |at: egui::Pos2, down: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: down, modifiers: Default::default() };
    frame(vec![egui::Event::PointerMoved(line)], &mut left, &mut right);
    frame(vec![press(line, true)], &mut left, &mut right);
    for k in 1..=6 {
        frame(vec![egui::Event::PointerMoved(line + egui::vec2(0.0, 10.0 * k as f32))], &mut left, &mut right);
    }
    frame(vec![press(line + egui::vec2(0.0, 60.0), false)], &mut left, &mut right);
    assert_ne!(shares(&right), before.1, "the line dragged moved");
    assert_eq!(shares(&left), before.0, "the other panel stayed");
}

#[test]
fn every_pane_has_a_menu_button_of_its_own() {
    // Review R37.9: the buttons of the tab bars of both panels had the same id.
    let salts: std::collections::BTreeSet<u8> = [SidePane::Parameters, SidePane::Structure, SidePane::Settings, SidePane::Preview].into_iter().map(menu_salt).collect();
    assert_eq!(salts.len(), 4);
}

/// What a drawing draws: each stroke and text with its ink.
#[derive(Default)]
struct Drawn(Vec<(&'static str, Ink, String)>);

impl Draw for Drawn {
    fn line(&mut self, _: P, _: P, _: f32, ink: Ink, _: bool) {
        self.0.push(("line", ink, String::new()));
    }
    fn poly(&mut self, _: &[P], _: bool, _: f32, ink: Ink, _: bool) {
        self.0.push(("poly", ink, String::new()));
    }
    fn circle(&mut self, _: P, _: f32, _: f32, ink: Ink, _: bool) {
        self.0.push(("circle", ink, String::new()));
    }
    fn text(&mut self, _: P, text: &str, _: f32, _: Anchor, _: VAnchor, ink: Ink) {
        self.0.push(("text", ink, text.to_string()));
    }
}

#[test]
fn the_names_of_the_connection_points_are_written_in_the_colour_of_text() {
    // Review R38.18: the ring stays red, the name was blue.
    let mut d = Drawn::default();
    pin_drawn(&mut d, p(0.0, 0.0), "PE", (0.6, 2.2), Ink::Pin);
    assert_eq!(d.0, vec![("circle", Ink::Pin, String::new()), ("text", Ink::Text, "PE".to_string())]);
}

#[test]
fn a_choice_made_in_the_drawing_is_shown_once_in_the_list() {
    // Review R38.4: chosen in the drawing or the model, the row in the list at the left is
    // scrolled into view; chosen in the list itself, the list stays where it is.
    let ctx = egui::Context::default();
    let mut answers = Vec::new();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        answers.push(to_reveal(ui, "list", "Some(2)"));
        answers.push(to_reveal(ui, "list", "Some(2)"));
        answers.push(to_reveal(ui, "list", "Some(5)"));
        seen(ui, "list", "Some(1)");
        answers.push(to_reveal(ui, "list", "Some(1)"));
        answers.push(to_reveal(ui, "other", "Some(1)"));
    });
    out.textures_delta.clear();
    assert_eq!(answers, [true, false, true, false, true]);
}

#[test]
fn what_a_value_changes_of_others_is_told_apart_from_what_it_draws() {
    // Review R38.10, R38.17: the elements of the common graphics a value changes are on its
    // layer while it is edited; they are marked as changed, in the pictures too.
    let line = Prim::Line { a: p(0.0, 0.0), b: p(5.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    let ring = Prim::Circle { c: p(0.0, 0.0), r: 1.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 };
    let change = lay::Change { element: lay::Element { layer: String::new(), id: String::new(), index: 0 }, ..Default::default() };
    let u = UserSymbol { prims: vec![line.clone()], layers: vec![SymbolLayer { key: "lid".into(), role: LayerRole::Option, prims: vec![ring.clone()], changes: vec![change], ..Default::default() }], ..Default::default() };
    let (own, changed) = own_and_changed(&u, 0);
    assert_eq!(own, [ring]);
    assert_eq!(changed.len(), 1);
    let [_, own, changed, _, _] = result_prims(&u, &Row::Option("lid".into()), ("1", &["lid".to_string()]), false);
    assert_eq!((own.len(), changed.len()), (1, 1));
}

#[test]
fn the_preview_shows_all_values_or_a_free_combination_of_them() {
    // Review R40.2 (R39.16): all values at once or any combination in the preview; a
    // choice of exactly one stays a choice, of at most one a choice with none, yes/no free.
    let prj = Project::default();
    let doc = Doc::Family("socket.schuko".into());
    let (_, os) = members(&prj, &doc);
    let k = "socket.schuko";
    let ps = preview_parameters(&prj, k, &os, "1");
    let kind_of = |key: &str| ps.iter().find(|p| p.values.iter().any(|v| v.key == key)).map(|p| p.kind);
    assert_eq!(kind_of("ip44"), Some(families::ChoiceKind::AtMost));
    assert_eq!(kind_of("flush"), Some(families::ChoiceKind::Exactly));
    assert_eq!(kind_of("usb"), Some(families::ChoiceKind::Together));
    // All: every yes/no, the top value of each choice.
    let all = all_values(&prj, k, &os, "1");
    for key in ["usb", "spd", "ip55", "surface"] {
        assert!(all.contains(&key.to_string()), "{all:?}");
    }
    assert!(!all.contains(&"ip44".to_string()) && !all.contains(&"flush".to_string()), "{all:?}");
    // Without a choice of its own the preview follows the drawing area.
    let active = vec!["flush".to_string()];
    assert_eq!(preview_values(&prj, k, &os, "1", &active, None), active);
    // A free combination: USB without surge protection, no protection, the default
    // mounting added since one is always chosen.
    let chosen = (k.to_string(), vec!["usb".to_string()]);
    assert_eq!(preview_values(&prj, k, &os, "1", &active, Some(&chosen)), vec!["usb".to_string(), "flush".to_string()]);
    // Values of another family are not taken over.
    let other = ("socket.type_e".to_string(), vec!["usb".to_string()]);
    assert_eq!(preview_values(&prj, k, &os, "1", &active, Some(&other)), active);
    // The 3D model of all values differs from that of the base configuration.
    let base = bodies::model(&prj, k, ("1", &active), (&Row::Base, None), bodies::Shown::Preview(Preview::default()));
    let every = bodies::model(&prj, k, ("1", &all), (&Row::Base, None), bodies::Shown::Preview(Preview::default()));
    assert_ne!(base.map(|m| m.triangles.len()), every.map(|m| m.triangles.len()));
}

#[test]
fn every_level_shows_the_values_chosen_with_the_value_edited_on_and_says_what_differs() {
    // B15.2, reviews R54.2, R54.4: the drawing area and the preview show the values of the
    // list "Shown values" in every level; the value edited is always on.
    let prj = Project::default();
    let k = "socket.schuko";
    let (_, os) = members(&prj, &Doc::Family(k.into()));
    let active = vec!["flush".to_string()];
    let chosen = (k.to_string(), vec!["usb".to_string()]);
    assert_eq!(shown_now(&prj, k, &os, "1", &active, Some(&chosen), (&Row::Base, true)), vec!["usb".to_string(), "flush".to_string()]);
    let edited = shown_now(&prj, k, &os, "1", &active, Some(&chosen), (&Row::Option("ip44".into()), true));
    assert!(edited.contains(&"ip44".to_string()) && edited.contains(&"usb".to_string()), "{edited:?}");
    // Nothing chosen: the base configuration with the value edited, as before.
    assert_eq!(shown_now(&prj, k, &os, "1", &active, None, (&Row::Base, true)), active);
    // A-R54.V.2: decoupled, the value edited is not added.
    assert_eq!(shown_now(&prj, k, &os, "1", &active, Some(&chosen), (&Row::Option("ip44".into()), false)), vec!["usb".to_string(), "flush".to_string()]);
    // The short form over the drawing area: only what differs from the base configuration.
    let name = |key: &str| os.iter().find(|m| m.key == key).unwrap().name.clone();
    assert_eq!(shown_summary(&os, &active, &active, None), None);
    let line = shown_summary(&os, &["usb".to_string()], &active, Some(2)).unwrap();
    assert!(line.starts_with(&name("usb")) && line.contains(&name("flush")) && line.contains('2'), "{line}");
}

#[test]
fn the_values_shown_stand_one_under_the_other_in_every_level() {
    // Review R54.5: the list grows downwards (one row per value), not as a bar side by side.
    let prj = Project::default();
    let k = "socket.schuko";
    let (_, os) = members(&prj, &Doc::Family(k.into()));
    let ctx = egui::Context::default();
    let mut rows = Vec::new();
    let mut chosen = None;
    ctx.run_ui(egui::RawInput::default(), |ui| {
        let top = ui.cursor().top();
        let _ = shown_values(ui, &prj, k, (&[], &os), ("1", &["flush".to_string()]), Some((1, 3)), &mut chosen, None);
        rows.push(ui.cursor().top() - top);
    })
    .drop_without_applying_deltas();
    let rows_of = preview_parameters(&prj, k, &os, "1").len();
    assert!(rows_of >= 3, "{rows_of}");
    // At least one row of a button height per parameter.
    assert!(rows[0] > rows_of as f32 * 18.0, "{} for {rows_of} parameters", rows[0]);
}

#[test]
fn the_values_shown_are_searched_by_parameter_and_by_value() {
    // Review R54.5: many parameters are searched (B21.10).
    let prj = Project::default();
    let k = "socket.schuko";
    let (_, os) = members(&prj, &Doc::Family(k.into()));
    let params = preview_parameters(&prj, k, &os, "1");
    assert!(params.iter().all(|p| parameter_found("", p).map(|v| v.len()) == Some(p.values.len())));
    let usb = os.iter().find(|m| m.key == "usb").unwrap();
    let found: Vec<&str> = params.iter().filter_map(|p| parameter_found("usb", p)).flatten().map(|m| m.key.as_str()).collect();
    assert_eq!(found, vec![usb.key.as_str()]);
    assert!(params.iter().all(|p| parameter_found("no such thing", p).is_none()));
    // A parameter found by its name lists all its values.
    let named = params.iter().find(|p| !p.name.is_empty() && p.values.len() > 1).expect("a parameter with values");
    assert_eq!(parameter_found(&named.name, named).map(|v| v.len()), Some(named.values.len()));
    assert!(shown_rows(&params) >= params.len());
}

#[test]
fn the_3d_view_of_a_family_with_a_number_edits_its_base_configuration_not_a_variant() {
    // Found in R39: a base with a number showed "Edited: Variant 1" in 3D.
    let prj = Project::default();
    assert_eq!(model_row(&prj, &Doc::Family("socket.schuko".into())), Row::Base);
    assert_eq!(model_row(&prj, &Doc::Family("switch".into())), Row::Variant("on_off".into()));
    assert_eq!(model_row(&prj, &Doc::None), Row::Base);
}

#[test]
fn connection_points_are_shown_from_the_zero_point_like_the_places_of_the_bodies() {
    // Found in R39: the points of the connections were in the coordinates of the bodies,
    // the places of the bodies from the zero point.
    let zero = [40.0, 40.0, 0.0];
    assert_eq!(from_zero([30.0, 25.0, -30.0], zero), [-10.0, -15.0, -30.0]);
    assert_eq!(to_bodies(from_zero([30.0, 25.0, -30.0], zero), zero), [30.0, 25.0, -30.0]);
}

#[test]
fn the_context_of_the_drawing_area_shows_the_layers_of_the_number_with_count_as_written() {
    // Review R39.17: {count} was not seen in the base configuration (one piece).
    let prj = Project::default();
    let (u, _) = drawing(&prj, &Doc::Family("socket.schuko".into()), View::Plan).unwrap();
    let around = count_layers_around(&u, None, "1", &["flush".to_string()]);
    assert!(around.iter().any(|q| matches!(q, Prim::Text { text, .. } if text.contains("{count}"))), "{around:?}");
    // Not the layer edited, and nothing a device of two pieces shows already.
    let i = u.layers.iter().position(|l| lay::count_above(&l.key).is_some()).unwrap();
    assert!(count_layers_around(&u, Some(i), "1", &[]).iter().all(|q| !matches!(q, Prim::Text { text, .. } if text.contains("{count}"))));
    assert!(count_layers_around(&u, None, "2", &[]).is_empty());
}

#[test]
fn a_double_click_on_a_grey_element_changes_it_in_the_value() {
    // Review R39.9: an element taken over is changed by a click, not only by the menu.
    let e = lay::Element { layer: String::new(), id: "e1".into(), index: 0 };
    assert_eq!(crate::app::symbol_editor::changed_by_double_click(true, Some(&e)), Some((e.clone(), true)));
    assert_eq!(crate::app::symbol_editor::changed_by_double_click(false, Some(&e)), None);
    assert_eq!(crate::app::symbol_editor::changed_by_double_click(true, None), None);
}

#[test]
fn connections_are_placed_by_themselves_and_only_moved() {
    // Review R41.15: the family page sets how many connections and their names; each has
    // a point in the schematic symbol and on the 3D model at once, to be moved.
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", false).unwrap();
    let mut f = families::editable(families::get(&prj, &k).unwrap());
    f.connections = vec![openecraft_core::model::families::Connection { name: "A".into(), ..Default::default() }, openecraft_core::model::families::Connection { name: "B".into(), ..Default::default() }];
    let mut se = SymbolEditor { doc: Doc::Family(k.clone()), row: Row::Family, ..Default::default() };
    apply(&mut prj, &mut se, Edit::Family(Box::new(f))).unwrap();
    let choice = families::choice(&prj, &k, "1", &[]);
    let pts = families::connection_points(&prj, &choice);
    assert_eq!(pts.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["A", "B"]);
    assert_ne!(pts[0].1, pts[1].1, "side by side");
    let (u, _) = drawing(&prj, &se.doc, View::Schematic).unwrap();
    for n in ["A", "B"] {
        assert!(u.pins.iter().any(|x| x.label == n), "{n} in the schematic symbol: {:?}", u.pins);
    }
    let f = families::connection_moved(&prj, &k, 1, Some([1.04, 2.0, -3.0])).unwrap();
    assert_eq!(f.connections[1].at, Some([1.0, 2.0, -3.0]));
    assert!(families::connection_moved(&prj, &k, 5, None).is_none());
}

#[test]
fn only_del_deletes_in_the_symbol_editor_not_backspace() {
    // Review R41.5.
    // A-R54 Nr. 3: on macOS Backspace deletes too.
    use egui::os::OperatingSystem as Os;
    let press = |key: egui::Key, os: Os| {
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
        let mut out = false;
        ctx.run_ui(raw, |ui| out = ui.input(|i| crate::app::symbol_editor::deletes(i, os))).textures_delta.clear();
        out
    };
    assert!(press(egui::Key::Delete, Os::Windows));
    assert!(!press(egui::Key::Backspace, Os::Windows));
    assert!(!press(egui::Key::Backspace, Os::Nix));
    assert!(press(egui::Key::Backspace, Os::Mac));
    assert!(press(egui::Key::Delete, Os::Mac));
}

#[test]
fn a_copy_with_all_bodies_deleted_has_an_empty_model() {
    // Review R41.14: after deleting every body of a copy the view showed the model of the
    // part again; an own list, even an empty one, is the model.
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", false).unwrap();
    let doc = Doc::Family(k.clone());
    let mut f = families::editable(families::get(&prj, &k).unwrap());
    f.bodies = Some(Vec::new());
    families::define(&mut prj, f).unwrap();
    assert!(own_model(&prj, &doc));
    assert!(family_mesh(&prj, &doc, ("1", &[]), None).is_none());
}

#[test]
fn the_elements_of_the_number_around_the_common_graphics_know_their_layer() {
    // Review R41.4: `{count}` shown with the common graphics is clicked and edited on the
    // layer of the number it is on.
    let text = Prim::Text { pos: P::default(), text: "{count}".into(), size: 2.0, anchor: openecraft_core::symbols::Anchor::Left, angle: None, color: None, valign: openecraft_core::symbols::VAlign::Middle, width_factor: 1.0 };
    let u = UserSymbol { layers: vec![SymbolLayer { key: "count>1".into(), role: LayerRole::Option, prims: vec![text.clone()], ..Default::default() }], ..Default::default() };
    let around = count_layers_around_indexed(&u, None, "1", &[]);
    assert_eq!(around, vec![("count>1".to_string(), 0, text)]);
    assert!(count_layers_around_indexed(&u, Some(0), "1", &[]).is_empty(), "not while the layer is edited");
}

#[test]
fn texts_offer_the_variables_of_the_family() {
    // Review R41.11.
    let prj = Project::default();
    let vars = crate::app::symbol_editor::text_variables(&prj, &Doc::Family("socket.schuko".into()));
    assert_eq!(vars[0].0, "{count}");
    assert!(vars.len() > 2, "{vars:?}");
    assert!(vars.iter().all(|(p, _)| p.starts_with('{') && p.ends_with('}')));
    // A symbol without parameters: the number and the copy, from the one list (review R55.4).
    let one = crate::app::symbol_editor::text_variables(&prj, &Doc::Symbol("x".into()));
    assert_eq!(one.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), ["{count}", "{n}"]);
}

#[test]
fn the_group_of_a_value_is_taken_over_when_its_field_is_left() {
    // Found when rebuilding a socket outlet with the mouse (R41.18): typing "Montageart"
    // moved the value to the parameters "M", "Mo", … one by one.
    assert_eq!(group_typed(true, false, "Mon".into()), (Some("Mon".into()), None));
    assert_eq!(group_typed(false, true, "Montageart ".into()), (None, Some("Montageart".into())));
    assert_eq!(group_typed(false, false, "x".into()), (None, None));
}

#[test]
fn the_connection_points_placed_by_themselves_stay_on_a_small_model() {
    // Found when rebuilding a socket outlet with the mouse (R41.18): on a box of 10 mm the
    // third point lay beside it.
    use openecraft_core::model::families::Connection;
    use openecraft_parts::bodies::{Body, Shape};
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(vec![Body::new(Shape::Box { size: [10.0, 10.0, 10.0] })]);
    f.connections = ["L", "N", "PE"].iter().map(|n| Connection { name: (*n).into(), ..Default::default() }).collect();
    families::define(&mut prj, f).unwrap();
    for i in 0..3 {
        let q = families::default_connection_point(&prj, k, i);
        assert!((1.0..=9.0).contains(&q[0]), "point {i} at {q:?}");
        assert_eq!(q[2], 10.0);
    }
    assert!(families::default_connection_point(&prj, k, 2)[0] > families::default_connection_point(&prj, k, 1)[0]);
}

#[test]
fn the_text_box_of_a_text_does_not_cover_the_row_below() {
    // Found rebuilding a socket outlet with the mouse (R41.18): beside the menu of the
    // variables the box was centred on its row and drawn over the row below it.
    let ctx = egui::Context::default();
    let mut text = "{count} St.".to_string();
    let (mut edit, mut below) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
    for _ in 0..3 {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            egui::Grid::new("props").num_columns(2).show(ui, |ui| {
                ui.label("Text");
                edit = crate::app::symbol_editor::text_with_variables(ui, &mut text, &[("{count}".into(), "pieces".into())], false).1;
                ui.end_row();
                ui.label("Position");
                below = ui.label("x 9.0").rect;
                ui.end_row();
            });
        });
        out.textures_delta.clear();
    }
    assert!(below.top() >= edit.bottom() - 0.5, "{edit:?} {below:?}");
}

#[test]
fn a_connection_point_dragged_onto_a_face_of_the_model_lies_there() {
    // Review R42.1: the 3D connection points are set freely as in 2D – dragged onto the
    // model, where they stay; where they lie by themselves is only where they start.
    let prj = Project::default();
    let k = "socket.schuko";
    let before = families::connection_point(&prj, k, 0).expect("L");
    // A ray from in front of the model straight at the wall, through the middle of the
    // first outlet (coordinates from the zero point, as the view gives them).
    let zero = families::zero_of(&prj, k);
    let ray = ([40.0 - zero[0], 40.0 - zero[1], 200.0], [0.0, 0.0, -1.0]);
    let (_, at) = bodies::picked(&prj, k, ("1", &[]), ray, (&Row::Base, bodies::Shown::expert(false)), None).expect("the front of the socket outlet");
    let own = dragged_connection(&prj, k, 0, at, &[]).expect("moved");
    let mut moved = prj.clone();
    families::define(&mut moved, own).unwrap();
    let now = families::connection_point(&moved, k, 0).unwrap();
    assert!((now[0] - 40.0).abs() < 0.1 && (now[1] - 40.0).abs() < 0.1, "{now:?}");
    assert!(now[2] > 0.0 && now != before, "on the front, not where it lay by itself: {now:?} {before:?}");
    // Dragged where it is already: nothing changes.
    assert!(dragged_connection(&moved, k, 0, now, &[]).is_none());
}

#[test]
fn a_layer_of_an_element_of_its_own_is_named_by_its_condition_and_a_named_variant_by_its_name() {
    // The walk with the mouse showed "Layer: ?2" in the mode bar and the list, and
    // "Variant Variant 1" for a new family.
    let prj = Project::default();
    let doc = Doc::Family("socket.schuko".into());
    let usb = families::options(&prj, "socket.schuko").into_iter().map(|(_, o)| o).find(|o| o.key == "usb").expect("the USB charger");
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || {
        let own = SymbolLayer { key: "?2".into(), role: LayerRole::Option, when: vec!["usb".into()], ..Default::default() };
        let title = layer_title(&prj, &doc, &own);
        assert!(!title.contains("?2"), "{title}");
        assert!(title.contains(&families::name_of(families::get(&prj, "socket.schuko").unwrap(), &usb.name)), "{title}");
        let always = SymbolLayer { key: "?1".into(), role: LayerRole::Option, repeat: Some(Default::default()), ..Default::default() };
        assert_eq!(layer_title(&prj, &doc, &always), "Always · per piece");
        assert_eq!(layer_title(&prj, &Doc::None, &SymbolLayer { key: "?3".into(), role: LayerRole::Option, ..Default::default() }), "Always");
        let vs = vec![Member { key: "1".into(), name: "Variant 1".into(), ..Default::default() }, Member { key: "2".into(), ..Default::default() }];
        assert_eq!(row_title(&Row::Variant("1".into()), (&vs, &[])).as_deref(), Some("Variant 1"));
        assert_eq!(row_title(&Row::Variant("2".into()), (&vs, &[])).as_deref(), Some("Variant 2"));
    });
}

#[test]
fn an_element_repeated_per_piece_stays_in_the_base_form_and_offers_no_layer_of_its_own() {
    // The walk with the mouse: "Per piece" in 2D put the element in a layer "Always · per
    // piece" of its own and the editor switched to it; in 3D it is a property of the body.
    let prj = Project::default();
    let doc = Doc::Family("socket.schuko".into());
    let mut u = UserSymbol { prims: vec![Prim::Line { a: p(0.0, 0.0), b: p(1.0, 0.0), dashed: Default::default(), color: None, width: 0.0 }], ids: vec!["e1".into()], ..Default::default() };
    let (at_layer, _) = lay::set_element_condition(&mut u.prims, &mut u.ids, &mut u.layers, (None, 0), &[], (lay::Repeat::PerPiece, P { x: 5.0, y: 0.0 })).unwrap();
    let i = at_layer.unwrap();
    assert!(lay::base_like(&u.layers[i]));
    let choices = element_conditions(&prj, &doc, &u, Level::Expert);
    assert!(!choices.iter().any(|(_, t)| *t == ConditionTarget::Layer(i)), "{choices:?}");
}

#[test]
fn the_zero_point_tool_sets_the_zero_point_of_the_value_edited() {
    // Review R43.7: surface-mounted another zero point than flush, set with the mouse.
    let mut prj = Project::default();
    let key = "socket.schuko";
    let surface = families::options(&prj, key).into_iter().map(|(_, o)| o.key.clone()).find(|k| k == "surface").expect("surface-mounted");
    assert_eq!(zero_value(&prj, key, &Row::Option(surface.clone())).as_deref(), Some(surface.as_str()));
    assert_eq!(zero_value(&prj, key, &Row::Base), None);
    assert_eq!(zero_value(&prj, key, &Row::Option("count>1".into())), None);
    let mut f = families::editable(families::get(&prj, key).unwrap());
    set_zero(&prj, &mut f, Some(&surface), Some([0.0, 0.0, 30.0]));
    families::define(&mut prj, f).unwrap();
    assert_eq!(zero_shown(&prj, key, Some(&surface)), [0.0, 0.0, 30.0]);
    // S10: stored as a rule on the place of the zero point, shown as the zero point of the value.
    let own = families::get(&prj, key).unwrap();
    assert!(own.zero_at.is_empty() && own.zero_rules.iter().any(|r| r.field == "at" && !r.when.is_empty()), "{:?} {:?}", own.zero_at, own.zero_rules);
    assert_eq!(families::zero_for(&prj, &families::choice(&prj, key, "1", std::slice::from_ref(&surface))), [0.0, 0.0, 30.0]);
    assert_eq!(zero_shown(&prj, key, None), families::zero_of(&prj, key));
    let mut f = families::editable(families::get(&prj, key).unwrap());
    set_zero(&prj, &mut f, Some(&surface), None);
    families::define(&mut prj, f).unwrap();
    assert_eq!(zero_shown(&prj, key, Some(&surface)), families::zero_of(&prj, key));
}

#[test]
fn a_family_lists_what_it_does_differently_from_its_base_and_takes_each_back() {
    // Concept v2 5, Mock 19: the overview names each thing of its own with an arrow back.
    let mut prj = Project::default();
    let f = openecraft_core::families::params::with_form(DeviceFamily { key: "my.socket".into(), name: "My socket".into(), parent: "socket.schuko".into(), zero: [0.0, 0.0, 5.0], ..Default::default() }, OldForm { constants: [("pin".to_string(), 1.0)].into_iter().collect(), ..Default::default() });
    families::define(&mut prj, f).unwrap();
    let own = differences(&prj, "my.socket");
    assert!(own.iter().any(|(_, o)| *o == Own::Constant("pin".into())), "{own:?}");
    assert!(own.iter().any(|(_, o)| *o == Own::Zero), "{own:?}");
    let mut f = families::get(&prj, "my.socket").unwrap().clone();
    take_back(&prj, &mut f, &Own::Constant("pin".into()));
    take_back(&prj, &mut f, &Own::Zero);
    families::define(&mut prj, f).unwrap();
    assert!(differences(&prj, "my.socket").is_empty(), "{:?}", differences(&prj, "my.socket"));
    // A body of its own list the base has as it is stays inherited; a new one is its own.
    let mut f = families::get(&prj, "my.socket").unwrap().clone();
    let mut list = families::bodies_of(&prj, "my.socket").to_vec();
    assert!(!list.is_empty());
    let mut pin = openecraft_parts::bodies::Body::new(openecraft_parts::bodies::Shape::Box { size: [2.0; 3] });
    pin.name = "Earth pin".into();
    list.push(pin.clone());
    f.bodies = Some(list.clone());
    families::define(&mut prj, f).unwrap();
    // As the editor shows its rows (the view of the stored rules).
    assert!(bodies::taken_over(&prj, "my.socket", &bodies::layered(&prj, "my.socket")[0]));
    assert!(!bodies::taken_over(&prj, "my.socket", &pin));
    // A family without a base does nothing differently.
    let root = families::lineage(&prj, "socket.schuko").into_iter().find(|x| x.parent.is_empty()).map(|x| x.key.clone()).unwrap();
    assert!(differences(&prj, &root).is_empty());
}

#[test]
fn what_a_built_in_family_does_differently_names_its_groups_in_the_language_shown() {
    // Found in P13: "Gruppe Flush-mounted hinzugefügt" – a name of a built-in family is shown
    // translated wherever it is shown, also in the list of what it does differently.
    let prj = Project::default();
    let texts = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || differences(&prj, "socket.schuko").into_iter().map(|(t, _)| t).collect::<Vec<_>>());
    assert!(texts.iter().any(|t| t == "Gruppe Unterputz hinzugefügt"), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains("Flush-mounted")), "{texts:?}");
}

#[test]
fn groups_are_made_with_the_mouse_in_2d_and_3d() {
    // Review R43.13: a group not only by MCP.
    let mut u = UserSymbol { prims: vec![Prim::Line { a: p(0.0, 0.0), b: p(1.0, 0.0), dashed: Default::default(), color: None, width: 0.0 }], ids: vec!["e1".into()], ..Default::default() };
    let (row, at) = set_condition(&mut u, None, 0, ConditionTarget::NewGroup).unwrap();
    let g = u.layers.iter().position(|l| l.group).expect("a group");
    assert_eq!((row, at, u.prims.len(), u.layers[g].prims.len()), (row_of_layer(&u.layers[g]), 0, 0, 1));
    let mut f = DeviceFamily::default();
    let taken = vec![openecraft_core::model::families::BodyGroup { key: "g1".into(), name: "Cover".into(), ..Default::default() }];
    let k = bodies::add_group(&mut f, &taken, "Lid", &["ip55".into()]);
    assert_eq!((k.as_str(), f.groups.len(), f.groups[1].when.clone()), ("g2", 2, vec!["ip55".to_string()]));
    // The filter of the list (Mock 17).
    let mut b = openecraft_parts::bodies::Body::new(openecraft_parts::bodies::Shape::Box { size: [1.0; 3] });
    b.name = "Frame".into();
    b.when = vec!["!ip55".into()];
    assert!(bodies::hidden_by(&b, "ip55"));
    assert!(!bodies::listed(&b, &[], (bodies::Filter::All, "lid"), None, false));
    assert!(bodies::listed(&b, &[], (bodies::Filter::Conditioned, "fra"), None, false));
    assert!(!bodies::listed(&b, &[], (bodies::Filter::Inherited, ""), None, false));
    // A body without a condition of its own in a group seen with a value has a condition
    // (found in the walk of f0b50302: "With a condition" left it out).
    b.when.clear();
    assert!(!bodies::listed(&b, &[], (bodies::Filter::Conditioned, ""), None, false));
    assert!(bodies::listed(&b, &["surface".into()], (bodies::Filter::Conditioned, ""), None, false));
    assert!(bodies::listed(&b, &["surface".into()], (bodies::Filter::Value, ""), Some("surface"), false));
}

#[test]
fn a_group_belongs_to_the_drawing_it_was_made_in() {
    // Decision 18.12.2026 (replaces R43.13 "for 3D and both 2D"): a group of bodies made in 3D
    // is no group of a drawing, one made in a drawing none of 3D or of the other drawing.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut se = SymbolEditor { doc: Doc::Family(k.into()), ..Default::default() };
    let plan = drawings::ensure(&mut prj, k, Drawing::Plan, &installation::current_drawing_of(Drawing::Plan)).unwrap();
    let mut f = families::editable(families::get(&prj, k).unwrap());
    let taken: Vec<_> = families::body_groups(&prj, k).into_iter().map(|(_, g)| g.clone()).collect();
    bodies::add_group(&mut f, &taken, "Lid", &["ip55".into()]);
    apply(&mut prj, &mut se, Edit::Family(Box::new(f))).unwrap();
    let layer = |prj: &Project, name: &str| prj.symbols.iter().find(|u| u.key == plan).unwrap().layers.iter().find(|l| l.group && l.name == name).cloned();
    assert!(layer(&prj, "Lid").is_none(), "a 3D group stays in 3D");
    // A group made in the drawing.
    let mut u = prj.symbols.iter().find(|u| u.key == plan).unwrap().clone();
    openecraft_core::symbols::layers::new_group(&mut u.layers, "Cover", &[]);
    apply(&mut prj, &mut se, Edit::Drawing(Drawing::Plan, Box::new(u))).unwrap();
    assert!(layer(&prj, "Cover").is_some());
    assert!(!families::body_groups(&prj, k).iter().any(|(_, g)| g.name == "Cover"), "a 2D group does not appear in 3D");
    let sch = drawings::own_drawing(&prj, k, Drawing::Schematic);
    assert!(prj.symbols.iter().find(|u| u.key == sch).is_none_or(|u| !u.layers.iter().any(|l| l.name == "Cover")));
}

#[test]
fn the_overview_of_the_conditions_shows_each_body_with_each_value() {
    // Mock 17: rows the bodies, columns the base form and each value.
    let prj = Project::default();
    let key = "socket.schuko";
    let look = families::variants(&prj, key).first().map(|(_, v)| v.key.clone()).unwrap();
    let (columns, rows) = bodies::conditions_table(&prj, key, &look);
    assert_eq!(columns.len(), families::options(&prj, key).len() + 1);
    assert!(!rows.is_empty() && rows.iter().all(|(_, c)| c.len() == columns.len()));
    // Something is there with a value only (the hinged lid, the surface housing …).
    assert!(rows.iter().any(|(_, c)| c[0] == bodies::Cell::Hidden && c[1..].contains(&bodies::Cell::Seen)), "{rows:?}");
}

#[test]
fn every_topic_of_the_help_has_a_title_a_text_and_a_picture() {
    // Review R43.8: the help planned with the editor, each topic with a picture.
    let ctx = egui::Context::default();
    let mut titles = Vec::new();
    let mut out = ctx.run_ui(Default::default(), |ui| {
        for t in HelpTopic::ALL {
            assert!(!t.text().is_empty());
            assert!(!titles.contains(&t.title()), "{t:?}");
            titles.push(t.title());
            help_picture(ui.painter(), egui::Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(420.0, 120.0)), t, true);
        }
    });
    out.textures_delta.clear();
    assert_eq!(titles.len(), HelpTopic::ALL.len());
}

/// Frames of the drawing area of the symbol editor (800 × 600) with `events`.
fn canvas_frames(se: &mut SymbolEditor, u: &mut UserSymbol, frames: Vec<Vec<egui::Event>>) {
    let ctx = egui::Context::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
    for events in std::iter::once(Vec::new()).chain(frames) {
        let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| crate::app::symbol_editor::canvas(ui, se, u, &[], None));
        out.textures_delta.clear();
    }
}

/// A drag with `button` from `from` by `by` in six steps.
fn button_drag(button: egui::PointerButton, from: egui::Pos2, by: egui::Vec2) -> Vec<Vec<egui::Event>> {
    let press = |at: egui::Pos2, down: bool| egui::Event::PointerButton { pos: at, button, pressed: down, modifiers: Default::default() };
    let mut out = vec![vec![egui::Event::PointerMoved(from)], vec![press(from, true)]];
    for k in 1..=6 {
        out.push(vec![egui::Event::PointerMoved(from + by * (k as f32 / 6.0))]);
    }
    out.push(vec![press(from + by, false)]);
    out
}

#[test]
fn the_middle_and_the_right_button_move_the_view_of_the_drawing_area() {
    // Review R44.17: the view is moved with the middle button (and the right one), also
    // with a drawing tool and over an element, which stays where it is.
    for (tool, button) in [(SymTool::Select, egui::PointerButton::Middle), (SymTool::Line, egui::PointerButton::Middle), (SymTool::Select, egui::PointerButton::Secondary)] {
        let mut se = SymbolEditor { tool, ..Default::default() };
        let mut u = UserSymbol { prims: vec![Prim::Line { a: P { x: -10.0, y: 0.0 }, b: P { x: 10.0, y: 0.0 }, dashed: Default::default(), color: None, width: 0.0 }], ..Default::default() };
        let before = u.prims.clone();
        canvas_frames(&mut se, &mut u, button_drag(button, egui::pos2(400.0, 280.0), egui::vec2(90.0, 60.0)));
        assert!((se.pan - egui::vec2(90.0, 60.0)).length() < 20.0, "{tool:?} {button:?}: moved by {:?}", se.pan);
        assert_eq!(u.prims, before, "{tool:?} {button:?}: the element stays");
    }
}

#[test]
fn a_layer_card_counts_its_elements_and_changes() {
    // Mock 44: "1 element · 1 change" on the card of a value.
    let u = UserSymbol { prims: vec![Prim::Line { a: P { x: 0.0, y: 0.0 }, b: P { x: 1.0, y: 0.0 }, dashed: Default::default(), color: None, width: 0.0 }], layers: vec![SymbolLayer { key: "ip55".into(), role: LayerRole::Option, prims: vec![Prim::Line { a: P { x: 0.0, y: 0.0 }, b: P { x: 1.0, y: 1.0 }, dashed: Default::default(), color: None, width: 0.0 }; 2], ..Default::default() }], ..Default::default() };
    let prj = Project::default();
    assert_eq!(layer_counts(&prj, &Doc::None, Some(&u), ""), (1, 0));
    assert_eq!(layer_counts(&prj, &Doc::None, Some(&u), "ip55"), (2, 0));
    assert_eq!(layer_counts(&prj, &Doc::None, Some(&u), "usb"), (0, 0));
}

#[test]
fn side_by_side_puts_the_pieces_of_the_drawings_next_to_each_other_too() {
    // Review R46.11: the switch acted on the 3D model only; an element of the plan symbol
    // repeated per piece 1 mm apart (the pieces lay on each other) moves by the width of
    // one piece.
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    let k = "socket.schuko";
    se.doc = Doc::Family(k.into());
    drawings::ensure(&mut prj, k, Drawing::Plan, &installation::current_drawing_of(Drawing::Plan)).unwrap();
    let key = drawings::drawing_of(&prj, k, Drawing::Plan);
    let u = prj.symbols.iter_mut().find(|u| u.key == key).unwrap();
    let mut l = SymbolLayer { key: "?9".into(), role: LayerRole::Option, when: vec![lay::ALWAYS.into()], ..Default::default() };
    l.prims.push(Prim::Circle { c: openecraft_core::geom::p(0.0, 0.0), r: 1.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 });
    lay::set_repeat(&mut l, lay::Repeat::PerPiece, openecraft_core::geom::P { x: 1.0, y: 0.0 });
    u.layers.push(l);
    let w = piece_width_2d(u);
    assert!(w > 1.0, "{w}");
    apply(&mut prj, &mut se, Edit::SideBySide(true)).unwrap();
    let u = prj.symbols.iter().find(|u| u.key == key).unwrap();
    let l = u.layers.iter().find(|l| l.key == "?9").unwrap();
    assert_eq!(lay::repeat_of(l), (lay::Repeat::PerPiece, openecraft_core::geom::P { x: w, y: 0.0 }));
}

#[test]
fn a_connection_point_moves_with_a_value_alone() {
    // Review R46.6: dragged while IP55 is edited, the point lies elsewhere with IP55 only.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let base = families::connection_point(&prj, k, 0).unwrap();
    let to = [base[0] + 7.0, base[1], base[2]];
    let ip55 = vec!["ip55".to_string()];
    let own = dragged_connection(&prj, k, 0, to, &ip55).expect("moved");
    families::define(&mut prj, own).unwrap();
    assert_eq!(families::connection_point(&prj, k, 0), Some(base), "without the value it stays");
    assert_eq!(families::connection_point_with(&prj, k, 0, &ip55), Some(to));
    let with = |v: &str| families::connection_points(&prj, &families::choice(&prj, k, "1", &(if v.is_empty() { vec![] } else { vec![v.into()] })));
    let name = families::connections_of(&prj, k)[0].name.clone();
    let p_with = with("ip55").into_iter().find(|(n, _)| *n == name).unwrap().1;
    let p_without = with("").into_iter().find(|(n, _)| *n == name).unwrap().1;
    assert!((p_with[0] - p_without[0] - 7.0).abs() < 1e-3, "{p_with:?} {p_without:?}");
    // Back to the place of the base form.
    let back = families::connection_moved_with(&prj, k, 0, None, &ip55).unwrap();
    families::define(&mut prj, back).unwrap();
    assert_eq!(families::connection_point_with(&prj, k, 0, &ip55), Some(base));
}

#[test]
fn the_table_of_connections_says_where_each_has_a_point_and_hides_conditions_below_expert() {
    // Mock 22, review R44.2: columns Schematic, Plan, 3D; Visible when only in Expert.
    let prj = Project::default();
    let k = "socket.schuko";
    let (vs, os) = members(&prj, &Doc::Family(k.into()));
    let texts = |expert: bool| {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            family_page(ui, &prj, &prj, k, (&vs, &os), expert, &mut Vec::new());
        });
        out.textures_delta.clear();
        let mut t = Vec::new();
        for s in &out.shapes {
            if let egui::Shape::Text(x) = &s.shape {
                t.push(x.galley.text().to_string());
            }
        }
        t
    };
    let advanced = texts(false);
    for h in ["Schematic", "Plan", "3D"] {
        assert!(advanced.iter().any(|t| t == h), "{h}: {advanced:?}");
    }
    assert!(!advanced.iter().any(|t| t == "Visible when"));
    assert!(texts(true).iter().any(|t| t == "Visible when"));
}

#[test]
fn a_constant_says_which_bodies_use_it() {
    // Mock 21: the column Used in.
    use openecraft_parts::bodies::{Body, Shape};
    let mut a = Body::new(Shape::Box { size: [1.0; 3] });
    a.name = "Frame".into();
    a.grow = "pin_gap*count".into();
    let mut b = Body::new(Shape::Box { size: [1.0; 3] });
    b.name = "Lid".into();
    b.when = vec!["pin>1".into()];
    let c = Body::new(Shape::Box { size: [1.0; 3] });
    assert_eq!(used_in(&[a.clone(), b.clone(), c.clone()], "pin_gap"), vec!["Frame".to_string()]);
    assert_eq!(used_in(&[a, b, c], "pin"), vec!["Lid".to_string()]);
}

#[test]
fn a_card_counts_its_elements_and_changes_in_words() {
    // Mock 28, 44: "6 elements · 1 change".
    assert_eq!(counts_text((6, 0)), "6 elements");
    assert_eq!(counts_text((1, 1)), "1 element · 1 change");
    assert_eq!(counts_text((3, 2)), "3 elements · 2 changes");
}

#[test]
fn the_properties_of_a_drawn_element_come_in_sections_with_rotation_and_fill_colour() {
    // Mock e46 (O31): Shape, Placement, Appearance; "Rotation" instead of "Angle"; a
    // fill colour for closed shapes, named as the description names it (block 2c: „Fill“).
    let prj = Project::default();
    let texts = |prim: Prim| {
        let mut u = UserSymbol { prims: vec![prim], ..Default::default() };
        let mut se = SymbolEditor { drawn: openecraft_parts::chosen::Chosen { first: Some(Hit::Prim(0)), more: Vec::new() }, ..Default::default() };
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            crate::app::symbol_editor::element_properties(ui, &prj, &mut se, &mut u);
        });
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect::<Vec<_>>()
    };
    let circle = texts(Prim::Circle { c: P { x: 0.0, y: 0.0 }, r: 2.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 });
    for t in ["Shape", "Placement", "Appearance", "Fill"] {
        assert!(circle.iter().any(|s| s == t), "{t}: {circle:?}");
    }
    let text = texts(Prim::Text { pos: P { x: 0.0, y: 0.0 }, text: "X".into(), size: 2.5, anchor: openecraft_core::symbols::Anchor::Left, angle: None, color: None, valign: Default::default(), width_factor: 1.0 });
    assert!(text.iter().any(|s| s == "Rotation"), "{text:?}");
    assert!(!text.iter().any(|s| s == "Angle" || s == "Fill colour"), "{text:?}");
    // R63.3 (mouse check): "Colour Colour Default", the field of a row without a label of its own.
    assert_eq!(text.iter().filter(|s| *s == "Colour").count(), 1, "{text:?}");
}

#[test]
fn the_menu_of_the_drawing_area_names_the_element_and_offers_its_values() {
    // Mock e29 (O37) and the empty place (O42).
    let texts = |se: &mut SymbolEditor| {
        let mut u = UserSymbol { prims: vec![Prim::Circle { c: P { x: 0.0, y: 0.0 }, r: 2.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }], ..Default::default() };
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| crate::app::symbol_editor::context_menu(ui, se, &mut u));
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect::<Vec<_>>()
    };
    let mut se = SymbolEditor { drawn: openecraft_parts::chosen::Chosen { first: Some(Hit::Prim(0)), more: Vec::new() }, doc: Doc::Family("socket.schuko".into()), ..Default::default() };
    se.conditions_offered = vec![("Base form".into(), ConditionTarget::Common), ("IP55".into(), ConditionTarget::Layer(0))];
    se.values_offered = vec![("ip55".into(), "IP55".into())];
    let on = texts(&mut se);
    for t in ["Circle", "Copy", "Belongs to", "Change with", "Hide with"] {
        assert!(on.iter().any(|s| s == t), "{t}: {on:?}");
    }
    assert!(on.iter().any(|s| s.ends_with('C') && s.len() <= 8 && s != "Copy"), "a key at the right: {on:?}");
    assert!(!on.iter().any(|s| s.contains("Bracket")), "brackets as signs: {on:?}");
    // Reviews R47.10, R47.11: first what is done with it, as in the structure and in 3D.
    let at = |t: &str| on.iter().position(|s| s == t).unwrap_or(usize::MAX);
    assert!(at("Duplicate") < at("Delete") && at("Delete") < at("Rotate") && at("Move down") < at("Copy"), "{on:?}");
    se.level = crate::app::symbol_editor::Level::Basic;
    assert!(!texts(&mut se).iter().any(|s| s == "Belongs to"));
    se.set_selection(Vec::new());
    let empty = texts(&mut se);
    assert!(empty.iter().any(|s| s == "Show context") && empty.iter().any(|s| s.starts_with("Grid ")), "{empty:?}");
    assert!(!empty.iter().any(|s| s == "Copy" || s == "Circle"), "{empty:?}");
}

#[test]
fn the_menus_of_a_parameter_set_its_kind_and_its_default() {
    // O39 "As default", O40 "Kind ›": the same rules as the head of the parameter.
    use families::ChoiceKind::{AtMost, Exactly, Together};
    let f = DeviceFamily { key: "x".into(), ..Default::default() };
    let os = vec![
        Member { key: "a".into(), group: "G".into(), ..Default::default() },
        Member { key: "b".into(), group: "G".into(), ..Default::default() },
    ];
    let one = with_kind(&f, &os, "G", Exactly, "");
    assert!(one.older_form().required.contains(&"G".to_string()));
    assert_eq!(one.older_form().defaults.get("G").map(String::as_str), Some("a"), "exactly one takes its first value");
    let b = with_kind(&one, &os, "G", Exactly, "b");
    assert_eq!(b.older_form().defaults.get("G").map(String::as_str), Some("b"));
    let free = with_kind(&b, &os, "G", Together, "b");
    assert!(free.older_form().together.contains(&"G".to_string()) && free.older_form().required.is_empty() && free.older_form().defaults.is_empty());
    let at_most = with_kind(&free, &os, "G", AtMost, "");
    assert!(at_most.older_form().together.is_empty() && at_most.older_form().defaults.is_empty());
}

#[test]
fn the_legend_of_the_drawing_area_names_every_mark() {
    // O13 (Mock e01, e18); R61.4: in the drawing area at its lower left, in 2D as in 3D.
    let ctx = egui::Context::default();
    // The colours are switches at their line (decision 25.12.2026, B12.8): a click on one
    // switches it off, the line stays.
    let mut se = SymbolEditor::default();
    let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 400.0));
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| crate::app::symbol_editor::marks::canvas_legend(ui, area, &mut se, &Mark::ALL, (false, true)));
    out.textures_delta.clear();
    let texts: Vec<String> = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect();
    for t in ["layer edited", "changed against what is inherited", "further pieces", "connection point", "taken over"] {
        assert!(texts.iter().any(|s| s == t), "{t}: {texts:?}");
    }
}

#[test]
fn a_layer_of_elements_repeated_per_piece_belongs_to_its_own_drawing() {
    // The walk with the mouse (B6): a line of the schematic chosen "Per piece" kept the
    // layer `?1` edited; in the plan symbol, which has no such layer, the bar read "Layer: ?1"
    // and a click on 3 pieces was taken back.
    let mut prj = Project::default();
    let k = "socket.schuko";
    let doc = Doc::Family(k.into());
    drawings::ensure(&mut prj, k, Drawing::Schematic, &installation::current_drawing_of(Drawing::Schematic)).unwrap();
    let key = drawings::drawing_of(&prj, k, Drawing::Schematic);
    let u = prj.symbols.iter_mut().find(|u| u.key == key).unwrap();
    let mut l = SymbolLayer { key: "?1".into(), role: LayerRole::Option, when: vec![lay::ALWAYS.into()], ..Default::default() };
    l.prims.push(Prim::Circle { c: openecraft_core::geom::p(0.0, 0.0), r: 1.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 });
    lay::set_repeat(&mut l, lay::Repeat::PerPiece, openecraft_core::geom::P { x: 5.0, y: 0.0 });
    u.layers.push(l);
    assert_eq!(when_layer(&prj, &doc, View::Schematic, "?1"), Some(true));
    assert_eq!(when_layer(&prj, &doc, View::Plan, "?1"), None);
}

#[test]
fn the_dialog_new_parameter_makes_a_named_choice_with_its_values_and_default() {
    // Mock 26: kind, name, values and the default asked at once.
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    apply(&mut prj, &mut se, Edit::NewFamily).unwrap();
    let Doc::Family(k) = se.doc.clone() else { panic!("no family opened") };
    let mut p = parameter_draft(NewParameter::Exactly);
    assert_eq!(p.values.len(), 2);
    assert!(!draft_complete(&p), "a name is missing");
    p.name = "Mounting".into();
    p.values = vec!["Flush".into(), "Surface".into(), "Flush".into()];
    assert!(!draft_complete(&p), "a value named twice");
    p.values[2] = "Cavity wall".into();
    p.default_value = 2;
    assert!(draft_complete(&p));
    apply(&mut prj, &mut se, Edit::AddNamedParameter(p)).unwrap();
    let values: Vec<(String, String)> = families::options(&prj, &k).into_iter().filter(|(_, o)| o.group == "Mounting").map(|(_, o)| (o.key.clone(), o.name.clone())).collect();
    assert_eq!(values.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>(), ["Flush", "Surface", "Cavity wall"]);
    assert_eq!(families::default_of(&prj, &k, "Mounting"), values[2].0);
    assert_eq!(se.row, Row::Option(values[0].0.clone()));
    // A yes/no takes the name as the name of its value.
    let mut p = parameter_draft(NewParameter::YesNo);
    p.name = "USB charger".into();
    apply(&mut prj, &mut se, Edit::AddNamedParameter(p)).unwrap();
    assert!(families::options(&prj, &k).iter().any(|(_, o)| o.name == "USB charger" && o.group.is_empty()));
}

#[test]
fn the_dialog_new_in_the_library_makes_a_named_family_on_its_own_or_built_on_another() {
    // Mock 25: a name, built on nothing or on a family.
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    apply(&mut prj, &mut se, Edit::NewNamedFamily(NewEntry { name: "Floor box".into(), ..NewEntry::new(Level::Advanced) })).unwrap();
    let Doc::Family(k) = se.doc.clone() else { panic!("no family opened") };
    assert_eq!(families::get(&prj, &k).unwrap().name, "Floor box");
    assert!(families::get(&prj, &k).unwrap().parent.is_empty());
    apply(&mut prj, &mut se, Edit::NewNamedFamily(NewEntry { name: "My socket".into(), base: "socket.schuko".into(), ..NewEntry::new(Level::Advanced) })).unwrap();
    let Doc::Family(k) = se.doc.clone() else { panic!("no family opened") };
    let f = families::get(&prj, &k).unwrap();
    assert_eq!((f.name.as_str(), f.parent.as_str()), ("My socket", "socket.schuko"));
}

#[test]
fn the_dialog_new_in_the_library_makes_only_the_drawings_ticked() {
    // A-R49.6, B18.3: a family built on another without its 3D model and its plan.
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    let e = NewEntry { name: "Bare".into(), base: "socket.schuko".into(), drawings: [false, false, true], ..NewEntry::new(Level::Advanced) };
    assert!(e.entered());
    assert!(!NewEntry::new(Level::Advanced).entered(), "nothing entered: closing loses nothing");
    apply(&mut prj, &mut se, Edit::NewNamedFamily(e)).unwrap();
    let Doc::Family(k) = se.doc.clone() else { panic!("no family opened") };
    let f = families::get(&prj, &k).unwrap();
    assert_eq!(f.bodies.as_deref().map(<[_]>::len), Some(0), "no 3D model");
    assert!(!f.plan.is_empty(), "a plan of its own, empty");
    assert!(f.schematic.is_empty(), "the schematic of the base family");
    let plan = prj.symbols.iter().find(|u| u.key == f.plan).unwrap();
    assert!(plan.prims.is_empty() && plan.layers.iter().all(|l| l.prims.is_empty()));
}

#[test]
fn deleting_or_moving_a_value_and_deleting_a_family_give_a_message() {
    // Mock e31, e51: "… deleted – Undo".
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    apply(&mut prj, &mut se, Edit::NewFamily).unwrap();
    let doc = se.doc.clone();
    let Doc::Family(k) = doc.clone() else { panic!("no family opened") };
    let mut p = parameter_draft(NewParameter::Exactly);
    p.name = "Mounting".into();
    p.values = vec!["Flush".into(), "Surface".into()];
    apply(&mut prj, &mut se, Edit::AddNamedParameter(p)).unwrap();
    let flush = families::options(&prj, &k).into_iter().find(|(_, o)| o.name == "Flush").map(|(_, o)| o.key.clone()).unwrap();
    let message = |e: &Edit| toast_of(&prj, &doc, e).unwrap_or_default();
    assert!(message(&Edit::Remove(Row::Option(flush.clone()))).contains("Flush"));
    assert!(message(&Edit::MoveOption(flush, true)).contains("Flush"));
    assert!(message(&Edit::RemoveGroup("Mounting".into())).contains("Mounting"));
    assert!(!message(&Edit::Delete).is_empty());
    assert_eq!(toast_of(&prj, &doc, &Edit::AddVariant), None);
}

#[test]
fn a_hint_card_shows_the_first_sentence_of_its_help_topic() {
    // Concept v2 0.9: the text of the card is the first sentence of the help topic.
    assert_eq!(first_sentence("The base form applies to all values. A click on a value edits it."), "The base form applies to all values.");
    assert_eq!(first_sentence("One sentence"), "One sentence");
    for t in [HelpTopic::Layers, HelpTopic::Pieces, HelpTopic::Conditions] {
        let s = first_sentence(t.text());
        assert!(s.ends_with('.') && s.len() < t.text().len(), "{s}");
    }
}

#[test]
fn the_preview_names_no_internal_key_and_translates_built_in_variants() {
    // Findings of the test version 76f4dfbb: "base configuration + ?1", "Variant Ceiling",
    // "{count}" in the preview.
    let vs = vec![Member { key: "ceiling".into(), name: "Ceiling".into(), ..Default::default() }];
    assert_eq!(row_title(&Row::Option("?1".into()), (&vs, &[])), None);
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        assert_eq!(row_title(&Row::Variant("ceiling".into()), (&vs, &[])).as_deref(), Some("Decke"));
    });
    assert!(Preview::default().filled, "the preview fills in {{count}}");
}

#[test]
fn expert_edits_no_value_as_a_layer_only_its_settings() {
    // Review R47.16 (concept v3 F14): Expert has no layers; a value stays chosen only while
    // its settings are open, a number of pieces and the base form stay as they are.
    use crate::app::symbol_editor::Level;
    let os = vec![Member { key: "ip55".into(), name: "IP55".into(), ..Default::default() }];
    let ip55 = Row::Option("ip55".into());
    assert!(layer_of_value_in_expert(Level::Expert, &ip55, false, &os));
    assert!(!layer_of_value_in_expert(Level::Expert, &ip55, true, &os), "its settings are open");
    assert!(!layer_of_value_in_expert(Level::Advanced, &ip55, false, &os), "Advanced edits layers");
    assert!(!layer_of_value_in_expert(Level::Expert, &Row::Base, false, &os));
    assert!(!layer_of_value_in_expert(Level::Expert, &Row::Option("count>1".into()), false, &os));
}

#[test]
fn delete_on_a_grey_element_of_the_base_form_hides_it_in_the_layer() {
    // Review R47.14 (concept v3 F13): in a layer, Delete on a grey element of the base form
    // hides it there; the drawing itself keeps it.
    let mut se = SymbolEditor { doc: Doc::Family("socket.schuko".into()), row: Row::Option("ip44".into()), ..Default::default() };
    se.ghost_pick = Some(lay::Element { layer: String::new(), id: String::new(), index: 0 });
    let mut u = UserSymbol { prims: vec![Prim::Circle { c: openecraft_core::geom::p(0.0, 0.0), r: 1.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }], ..Default::default() };
    crate::app::symbol_editor::delete_hit(&mut se, &mut u);
    assert_eq!(se.ghost_ask, Some(false));
    assert_eq!(u.prims.len(), 1);
}

#[test]
fn a_grey_element_clicked_in_a_value_is_changed_there_and_an_unchanged_one_goes_again() {
    // Review R47.21 ("this overriding is broken"): a grey element of the base form is
    // changed in the value by moving its copy, the base form stays; a copy left
    // unchanged and no longer chosen is no change; one deleted there hides the element.
    use openecraft_core::geom::p;
    let line = Prim::Line { a: p(0.0, 0.0), b: p(4.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    let bowl = Prim::Line { a: p(0.0, 2.0), b: p(4.0, 2.0), dashed: Default::default(), color: None, width: 0.0 };
    let mut u = UserSymbol { prims: vec![line.clone(), bowl.clone()], ids: vec!["e1".into(), "e2".into()], ..Default::default() };
    let own = Prim::Line { a: p(0.0, 5.0), b: p(1.0, 5.0), dashed: Default::default(), color: None, width: 0.0 };
    u.layers.push(SymbolLayer { key: "ip55".into(), role: LayerRole::Option, prims: vec![own], ..Default::default() });
    let e = |index: usize| lay::Element { layer: String::new(), id: String::new(), index };
    let mut se = SymbolEditor::default();
    // Both clicked: changes with their copies behind the own element; the second chosen and moved.
    u.layers[0].changes = vec![lay::Change { element: e(0), ..Default::default() }, lay::Change { element: e(1), ..Default::default() }];
    let moved = Prim::Line { a: p(0.0, 3.0), b: p(4.0, 3.0), dashed: Default::default(), color: None, width: 0.0 };
    u.layers[0].prims.extend([line.clone(), moved]);
    se.set_selection(vec![Hit::Prim(2)]);
    take_changes(&mut u, 0, 1, &[], &mut se);
    assert_eq!(u.layers[0].changes.len(), 1, "the copy left unchanged and not chosen goes");
    assert!(u.layers[0].changes[0].element.same(&e(1)));
    assert_eq!(u.layers[0].changes[0].shift, openecraft_core::geom::P { x: 0.0, y: 1.0 });
    assert_eq!(u.layers[0].prims.len(), 1);
    assert_eq!(u.prims, vec![line.clone(), bowl.clone()], "the base form stays");
    assert_eq!(se.selection(), vec![Hit::Prim(1)], "the copy moved stays chosen");
    // A copy just clicked (chosen, unchanged) stays to be edited.
    u.layers[0].changes.push(lay::Change { element: e(0), ..Default::default() });
    let copies: Vec<Prim> = u.layers[0].changes.iter().filter_map(|c| lay::element(&u.prims, &u.layers, &c.element).map(|q| lay::apply(q, c))).collect();
    u.layers[0].prims.extend(copies);
    se.set_selection(vec![Hit::Prim(2)]);
    take_changes(&mut u, 0, 1, &[], &mut se);
    assert_eq!(u.layers[0].changes.len(), 2);
    // Deleted in the value (review R47.14): hidden there, not changed any more.
    let copies: Vec<Prim> = u.layers[0].changes.iter().filter_map(|c| lay::element(&u.prims, &u.layers, &c.element).map(|q| lay::apply(q, c))).collect();
    u.layers[0].prims.extend(copies);
    u.layers[0].prims.remove(2);
    se.set_selection(Vec::new());
    take_changes(&mut u, 0, 1, &[2], &mut se);
    assert!(u.layers[0].hides.iter().any(|h| h.same(&e(0))), "{:?}", u.layers[0].hides);
    assert!(u.layers[0].changes.iter().all(|c| !c.element.same(&e(0))));
}

#[test]
fn the_structure_marks_an_element_of_the_base_form_a_value_changes_or_hides() {
    // Review R47.6: a change in 2D was not marked in the structure at the left.
    use openecraft_core::geom::p;
    let line = Prim::Line { a: p(0.0, 0.0), b: p(4.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    let mut u = UserSymbol { prims: vec![line.clone(), line], ..Default::default() };
    let e = |index: usize| lay::Element { layer: String::new(), id: String::new(), index };
    u.layers.push(SymbolLayer { key: "ip55".into(), role: LayerRole::Option, changes: vec![lay::Change { element: e(0), ..Default::default() }], ..Default::default() });
    u.layers.push(SymbolLayer { key: "spd".into(), role: LayerRole::Option, hides: vec![e(0), e(1)], ..Default::default() });
    assert_eq!(element_by_values(&u, "", 0), vec![(0, true), (1, false)]);
    assert_eq!(element_by_values(&u, "", 1), vec![(1, false)]);
    assert!(element_by_values(&u, "v2", 0).is_empty(), "an element of a variant is another one");
}

#[test]
fn the_overview_of_the_conditions_says_what_a_value_changes() {
    // Review R47.24 (Mock 19): the green cell names what the value changes of the body.
    use openecraft_core::parts::bodies::{Body, BodyChange, Shape};
    let mut b = Body::new(Shape::Box { size: [1.0; 3] });
    b.changes = vec![BodyChange { when: vec!["ip55".into()], color: Some([1, 2, 3]), ..Default::default() }, BodyChange { when: vec!["ip55".into()], at: Some([0.0; 3]), size: Some([2.0; 3]), ..Default::default() }];
    b.raise = "2*spd".into();
    assert_eq!(bodies::changed_fields(&b, "ip55"), "colour, place, size");
    assert_eq!(bodies::changed_fields(&b, "spd"), "place");
    assert_eq!(bodies::changed_fields(&b, "usb"), "");
}

#[test]
fn a_value_that_draws_changes_and_hides_nothing_is_without_effect() {
    // Review R47.25 (Mock 32): the card of a value says when it has no effect yet.
    let prj = Project::default();
    let doc = Doc::Family("socket.schuko".into());
    let mut u = UserSymbol::default();
    assert!(!without_effect(&prj, &doc, Some(&u), "ip55"), "bodies are shown with IP55");
    let none = Doc::Symbol("x".into());
    assert!(without_effect(&prj, &none, Some(&u), "usb"));
    let e = lay::Element { layer: String::new(), id: String::new(), index: 0 };
    u.layers.push(SymbolLayer { key: "usb".into(), role: LayerRole::Option, hides: vec![e], ..Default::default() });
    assert!(!without_effect(&prj, &none, Some(&u), "usb"), "hiding is an effect");
    assert!(!without_effect(&prj, &none, Some(&u), ""), "the base form is never without effect");
}

#[test]
fn a_new_family_opens_on_its_base_form_and_keeps_the_level_chosen() {
    // Review R48 M8, M23: no layer "Variant 1", the level of the dialog kept with the family.
    let mut prj = Project::default();
    let mut se = SymbolEditor { level: crate::app::symbol_editor::Level::Expert, ..SymbolEditor::default() };
    apply(&mut prj, &mut se, Edit::NewNamedFamily(NewEntry { name: "Floor box".into(), ..NewEntry::new(Level::Advanced) })).unwrap();
    let Doc::Family(k) = se.doc.clone() else { panic!("no family opened") };
    assert_eq!(se.row, Row::Base);
    assert_eq!(families::get(&prj, &k).unwrap().level, "expert");
    apply(&mut prj, &mut se, Edit::Level(crate::app::symbol_editor::Level::Basic)).unwrap();
    assert_eq!((families::get(&prj, &k).unwrap().level.as_str(), se.level), ("basic", crate::app::symbol_editor::Level::Basic));
}

#[test]
fn the_layer_from_two_pieces_on_is_made_in_advanced() {
    // Review R48 M7: the count mark had a layer only through Expert.
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    apply(&mut prj, &mut se, Edit::NewFamily).unwrap();
    let Doc::Family(k) = se.doc.clone() else { panic!("no family opened") };
    apply(&mut prj, &mut se, Edit::Pieces(1, 3)).unwrap();
    se.view = View::Schematic;
    apply(&mut prj, &mut se, Edit::CountLayer(1)).unwrap();
    assert_eq!(se.row, Row::Option(format!("{}1", lay::COUNT_ABOVE)));
    let sym = drawings::drawing_of(&prj, &k, Drawing::Schematic);
    let u = prj.symbols.iter().find(|u| u.key == sym).unwrap();
    assert!(u.layers.iter().any(|l| l.key == format!("{}1", lay::COUNT_ABOVE)));
}

#[test]
fn a_value_drawn_in_one_view_has_an_effect_in_every_view() {
    // Review R48 M12: "No effect yet" hung on the view open.
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    apply(&mut prj, &mut se, Edit::NewFamily).unwrap();
    let Doc::Family(k) = se.doc.clone() else { panic!("no family opened") };
    let keys = drawings::add_named_parameter(&mut prj, &k, &drawings::NamedParameter { kind: Some(drawings::ParameterKind::Exactly), name: "Mount".into(), values: vec!["Flush".into(), "Surface".into()], ..Default::default() }).unwrap();
    let doc = se.doc.clone();
    assert!(without_effect(&prj, &doc, None, &keys[1]));
    assert!(!without_effect(&prj, &doc, None, &keys[0]), "the default is the base form");
    let sym = drawings::ensure(&mut prj, &k, Drawing::Schematic, &|_, _| None).unwrap();
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
    let l = u.layers.iter_mut().find(|l| l.key == keys[1]).unwrap();
    l.prims.push(Prim::Line { a: Default::default(), b: P { x: 1.0, y: 0.0 }, dashed: Default::default(), color: None, width: 0.0 });
    assert!(!without_effect(&prj, &doc, None, &keys[1]));
}

#[test]
fn the_wall_follows_the_zero_point_of_the_value_edited() {
    // Review R48.10: a value with a zero point of its own takes the wall along.
    let mut u = UserSymbol { wall_origin: true, ..Default::default() };
    u.layers.push(Default::default());
    u.layers.push(Default::default());
    u.layers[1].origin = Some(P { x: 2.0, y: -6.0 });
    assert_eq!(crate::app::symbol_editor::wall_at(&u, None), 0.0);
    assert_eq!(crate::app::symbol_editor::wall_at(&u, Some(0)), 0.0);
    assert_eq!(crate::app::symbol_editor::wall_at(&u, Some(1)), -6.0);
}

#[test]
fn the_help_says_what_differs_at_the_level_shown() {
    // Review R52.11: the help said what only another level shows.
    use crate::app::symbol_editor::Level;
    assert!(HelpTopic::Conditions.at_level(Level::Advanced).is_some_and(|t| t.contains("Expert")));
    assert!(HelpTopic::Conditions.at_level(Level::Expert).is_none());
    assert!(HelpTopic::Layers.at_level(Level::Basic).is_some() && HelpTopic::Layers.at_level(Level::Expert).is_some());
    assert!(HelpTopic::Keys.at_level(Level::Basic).is_none());
}

#[test]
fn the_preview_shows_only_the_result_of_the_values_shown() {
    // Review of 995a9b41: "IP44" and "IP55" lay on top of each other in the floating preview.
    // The layer of the row edited is drawn only where the values shown draw it, and the rules
    // of the elements hide what they hide.
    let text = |t: &str| Prim::Text { pos: p(0.0, 5.0), text: t.into(), size: 1.6, anchor: openecraft_core::symbols::Anchor::Center, angle: None, color: None, valign: Default::default(), width_factor: 1.0 };
    let line = Prim::Line { a: p(0.0, 0.0), b: p(5.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    let option = |k: &str| SymbolLayer { key: k.into(), name: k.to_uppercase(), role: LayerRole::Option, prims: vec![text(&k.to_uppercase())], ..Default::default() };
    let mut u = UserSymbol { prims: vec![line.clone(), line.clone()], layers: vec![option("ip44"), option("ip55")], ..Default::default() };
    let [around, own, changed, _, _] = result_prims(&u, &Row::Option("ip55".into()), ("", &["ip44".to_string()]), false);
    assert!(around.contains(&text("IP44")) && !around.contains(&text("IP55")), "{around:?}");
    assert!(own.is_empty() && changed.is_empty(), "{own:?}");
    let [_, own, _, _, _] = result_prims(&u, &Row::Option("ip55".into()), ("", &["ip55".to_string()]), false);
    assert_eq!(own, [text("IP55")]);
    u.rules.names.insert("ip44".into(), "ip44".into());
    u.rules.list.push(lay::ElementRule { element: lay::Element { layer: String::new(), id: String::new(), index: 1 }, rule: openecraft_parts::rules::Rule::new("visible", "ip44", "no") });
    let [_, own, _, _, _] = result_prims(&u, &Row::Base, ("", &["ip44".to_string()]), false);
    assert_eq!(own.len(), 1);
    let [_, own, _, _, _] = result_prims(&u, &Row::Base, ("", &[]), false);
    assert_eq!(own.len(), 2);
}

#[test]
fn a_condition_on_the_number_is_offered_only_where_rules_are() {
    // R53.14, B3.8: "from two pieces on" is a comparison of the number, a rule and no layer; Advanced
    // does not offer it (it showed sometimes and sometimes not), Expert does.
    let prj = Project::default();
    let doc = Doc::Family("socket.schuko".into());
    let u = UserSymbol::default();
    let count = |level| element_conditions(&prj, &doc, &u, level).iter().any(|(_, t)| matches!(t, ConditionTarget::Count(_)));
    assert!(count(Level::Expert));
    assert!(!count(Level::Advanced) && !count(Level::Basic));
}

#[test]
fn switching_the_level_changes_only_the_level_of_the_family() {
    // S10: bodies, connections, the zero point and the drawings are stored with rules at
    // every level; Advanced shows a condition, the changes and the places by a value and the
    // elements of a value as layers (`bodies::layered`, `bodies::connections_layered`,
    // `families::zero_layers`, `drawing`), going up or down changes nothing.
    use openecraft_core::families::drawings::{add_named_parameter, NamedParameter, ParameterKind};
    use openecraft_parts::bodies::{Body, BodyChange, Shape};
    use crate::app::symbol_editor::Level;
    let mut prj = Project::default();
    let mut se = SymbolEditor { level: Level::Advanced, ..SymbolEditor::default() };
    apply(&mut prj, &mut se, Edit::NewFamily).unwrap();
    let Doc::Family(k) = se.doc.clone() else { panic!("no family opened") };
    let keys = add_named_parameter(&mut prj, &k, &NamedParameter { kind: Some(ParameterKind::AtMost), name: "IP".into(), values: vec!["IP44".into(), "IP55".into()], ..Default::default() }).unwrap();
    let mut frame = Body::new(Shape::Box { size: [80.0, 80.0, 10.0] });
    frame.changes.push(BodyChange { when: vec![keys[1].clone()], color: Some([255, 0, 0]), ..Default::default() });
    let mut lid = Body::new(Shape::Box { size: [10.0, 10.0, 2.0] });
    lid.when = vec![keys[0].clone()];
    families::set_bodies(&mut prj, &k, vec![frame, lid]).unwrap();
    // A connection shown with a value and placed elsewhere with another, a zero point of a value.
    apply(&mut prj, &mut se, Edit::AddConnection("L".into(), Some([1.0, 2.0, 3.0]))).unwrap();
    families::edit_connections(&mut prj, &k, |list| {
        list[0].when = vec![keys[0].clone()];
        list[0].moved.push(openecraft_core::model::families::PointAt { when: vec![keys[1].clone()], at: [4.0, 5.0, 6.0] });
    })
    .unwrap();
    let mut f = families::get(&prj, &k).unwrap().clone();
    set_zero(&prj, &mut f, Some(&keys[1]), Some([0.0, 0.0, 30.0]));
    families::define(&mut prj, f).unwrap();
    // The plan drawn as Advanced shows it: an element of its own in the layer of a value,
    // one with the base form; written back at one place (S10: the 2D drawings too).
    let (mut u, _) = drawing(&prj, &se.doc, View::Plan).unwrap();
    let line = |x: f32| Prim::Line { a: openecraft_core::geom::p(x, 0.0), b: openecraft_core::geom::p(x, 5.0), dashed: Default::default(), color: None, width: 0.0 };
    let l = layer_of(&u, &Row::Option(keys[1].clone()), "").expect("a layer of the value");
    u.layers[l].prims.push(line(7.0));
    u.prims.push(line(-7.0));
    u.name_elements();
    apply(&mut prj, &mut se, Edit::Drawing(Drawing::Plan, Box::new(u.clone()))).unwrap();
    let sym = drawings::own_drawing(&prj, &k, Drawing::Plan);
    let stored = drawings::stored(&prj, &sym).unwrap().clone();
    assert!(stored.layers.iter().all(|l| l.prims.is_empty()), "stored as rules: {:?}", stored.layers);
    assert!(stored.prims.contains(&line(7.0)) && stored.rules.list.len() == 2, "{:?}", stored.rules.list);
    let (shown, _) = drawing(&prj, &se.doc, View::Plan).unwrap();
    assert_eq!(shown.layers[l].prims, vec![line(7.0)], "Advanced shows the element in the layer of its value");
    assert_eq!(shown, u, "shown as drawn");
    let before = families::get(&prj, &k).unwrap().clone();
    assert!(before.connections[0].when.is_empty() && before.connections[0].moved.is_empty() && before.zero_at.is_empty(), "stored as rules");
    let seen = bodies::layered(&prj, &k);
    assert_eq!(seen[1].when, vec![keys[0].clone()], "Advanced shows the condition as the layer");
    assert_eq!(seen[0].changes.len(), 1);
    let points = bodies::connections_layered(&prj, &k);
    assert_eq!((points[0].when.clone(), points[0].moved.len()), (vec![keys[0].clone()], 1));
    assert_eq!(zero_shown(&prj, &k, Some(&keys[1])), [0.0, 0.0, 30.0]);
    for l in [Level::Expert, Level::Basic, Level::Expert, Level::Advanced] {
        apply(&mut prj, &mut se, Edit::Level(l)).unwrap();
        let now = families::get(&prj, &k).unwrap();
        assert_eq!(now.level, l.key());
        assert_eq!(DeviceFamily { level: before.level.clone(), ..now.clone() }, before, "{l:?}");
        assert_eq!(drawings::stored(&prj, &sym), Some(&stored), "{l:?}: the drawing as it was");
    }
}

fn texts_drawn(add: impl FnMut(&mut egui::Ui)) -> Vec<String> {
    let ctx = egui::Context::default();
    let mut add = add;
    let mut texts = Vec::new();
    for _ in 0..2 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 1400.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| add(ui));
        out.textures_delta.clear();
        texts = out.shapes.iter().filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        }).collect();
    }
    texts
}

#[test]
fn the_point_of_the_plan_symbol_is_the_line_stub_and_every_element_has_the_same_rows() {
    // 2c of P5: the point of the installation plan symbol of a family is the line stub (B1.13),
    // a kind of its own with the rows of the description; a connection point elsewhere.
    let mut se = SymbolEditor { doc: Doc::Family("socket.schuko".into()), view: View::Plan, ..Default::default() };
    assert_eq!(se.pin_kind(), openecraft_core::families::schema::ElementKind::LineStub);
    se.view = View::Schematic;
    assert_eq!(se.pin_kind(), openecraft_core::families::schema::ElementKind::Connection);
    // The rows every kind of element has come through its values: a circle and a text both
    // have "Position (mm)" (the circle's centre), a line's width shows the usual value.
    use openecraft_core::geom::p;
    let mut circle = Prim::Circle { c: p(1.0, 1.0), r: 2.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 };
    let mut text = Prim::Text { pos: p(0.0, 0.0), text: "x".into(), size: 2.0, anchor: openecraft_core::symbols::Anchor::Left, angle: None, color: None, valign: Default::default(), width_factor: 1.0 };
    let rows = |prim: &mut Prim| texts_drawn(|ui| {
        crate::app::symbol_editor::prim_rows(ui, prim, &[openecraft_parts::rules::AT, "rotation", "line_width"]);
    });
    let c = rows(&mut circle);
    let t = rows(&mut text);
    assert!(c.iter().any(|x| x == tr("Position (mm)")) && t.iter().any(|x| x == tr("Position (mm)")), "{c:?} {t:?}");
    assert!(c.iter().any(|x| x == openecraft_ui::fields::standard_text()), "the usual width: {c:?}");
    assert!(t.iter().any(|x| x == tr("Rotation")) && !c.iter().any(|x| x == tr("Rotation")), "a circle has no rotation: {c:?}");
}

#[test]
fn the_levels_of_the_editor_have_the_ranks_of_the_description() {
    // P6: what a level shows (the button New group above the structure) is read from the
    // description by the rank of the level, not by a branch per level.
    use openecraft_core::families::schema::{ADVANCED, BASIC, EXPERT};
    use crate::app::symbol_editor::Level;
    assert_eq!(Level::ALL.map(Level::rank), [BASIC, ADVANCED, EXPERT]);
}

#[test]
fn the_zero_point_chosen_in_the_structure_ends_the_choice_of_an_element() {
    // B11.2, seen on the photo of 2D: a connection point stayed chosen, the properties kept it.
    let mut se = SymbolEditor::default();
    se.set_selection(vec![Hit::Pin(0)]);
    zero_row_chosen(&mut se);
    assert!(se.selection().is_empty() && se.zero_chosen && se.zero_pick);
}

#[test]
fn the_tool_zero_point_ends_every_other_choice_and_names_itself_in_the_hint() {
    // R61.9 (P23): switched on by the ribbon or the key O an element stayed chosen, and the line
    // of hints in 2D still said "click an element to choose it".
    let mut se = SymbolEditor::default();
    se.set_selection(vec![Hit::Prim(0)]);
    se.connection_tool = true;
    zero_tool(&mut se, true);
    assert!(se.selection().is_empty() && se.zero_pick && !se.connection_tool);
    assert_eq!(tool_name(&se, false), "Zero point");
    assert_eq!(step_of(&se, false), "click a point of the drawing to set the zero point there");
    zero_tool(&mut se, false);
    assert!(!se.zero_pick && step_of(&se, false) == "click an element to choose it, drag it to move it");
}

#[test]
fn the_zero_point_of_a_drawing_chosen_says_how_it_is_set() {
    // B11.2, seen on the photo of 2D: the properties said "nothing chosen".
    let prj = Project::default();
    let mut se = SymbolEditor { doc: Doc::Family("socket.schuko".into()), view: View::Schematic, ..Default::default() };
    zero_row_chosen(&mut se);
    let ctx = egui::Context::default();
    let mut edits = Vec::new();
    let mut edited = None;
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| settings_pane(ui, &prj, &mut se, "", (&[], &[]), &[], &mut edited, &mut edits));
    out.textures_delta.clear();
    let texts: Vec<String> = out.shapes.iter().filter_map(|s| match &s.shape { egui::Shape::Text(t) => Some(t.galley.text().to_string()), _ => None }).collect();
    assert!(texts.iter().any(|t| t == "Zero point"), "{texts:?}");
}

#[test]
fn a_change_with_a_value_names_no_variant_beside_its_fields() {
    // Review R53.7 (B3.9): „as in the variant“ stood beside every field of a change in 2D, though
    // there are no variants any more; a property the value leaves alone has no note, one it
    // changes the button back.
    let el = Prim::Poly { pts: vec![p(0.0, 0.0), p(4.0, 0.0)], closed: false, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 };
    let mut l = SymbolLayer { key: "ip55".into(), role: LayerRole::Option, ..Default::default() };
    l.changes.push(lay::Change { shift: p(2.0, 0.0), ..Default::default() });
    let texts = texts_drawn(|ui| change_properties(ui, &mut l, 0, ("1", "IP55"), Some(&el), false));
    assert!(texts.iter().any(|t| t == "Moved by"), "{texts:?}");
    assert!(!texts.iter().any(|t| t.to_lowercase().contains("variant")), "{texts:?}");
}

#[test]
fn the_arrow_up_beside_the_usual_line_width_of_a_line_takes_the_first_step() {
    // Seen in test version 1: ▲ beside "default" (the line width of a line) did not change it.
    let prj = Project::default();
    let line = Prim::Line { a: P { x: 0.0, y: 0.0 }, b: P { x: 10.0, y: 0.0 }, dashed: Default::default(), color: None, width: 0.0 };
    let screen = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 900.0)));
    let frame = |ctx: &egui::Context, u: &mut UserSymbol, se: &mut SymbolEditor, events: Vec<egui::Event>| {
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: screen, events, ..Default::default() }, |ui| {
            crate::app::symbol_editor::element_properties(ui, &prj, se, u);
        });
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))) } else { None }).collect::<Vec<_>>()
    };
    let ctx = egui::Context::default();
    let mut u = UserSymbol { prims: vec![line.clone()], ..Default::default() };
    let mut se = SymbolEditor { drawn: openecraft_parts::chosen::Chosen { first: Some(Hit::Prim(0)), more: Vec::new() }, ..Default::default() };
    frame(&ctx, &mut u, &mut se, vec![]);
    let texts = frame(&ctx, &mut u, &mut se, vec![]);
    let (_, at) = texts.iter().find(|(t, _)| t == openecraft_ui::fields::standard_text()).cloned().expect("the usual width shown");
    let mut hit = false;
    'scan: for dx in (2..60).step_by(2) {
        for dy in [-4.0, -3.0, -2.0] {
            let mut u2 = UserSymbol { prims: vec![line.clone()], ..Default::default() };
            let mut se2 = SymbolEditor { drawn: openecraft_parts::chosen::Chosen { first: Some(Hit::Prim(0)), more: Vec::new() }, ..Default::default() };
            let ctx = egui::Context::default();
            let p = egui::pos2(at.right() + dx as f32, at.center().y + dy);
            frame(&ctx, &mut u2, &mut se2, vec![]);
            frame(&ctx, &mut u2, &mut se2, vec![egui::Event::PointerMoved(p)]);
            frame(&ctx, &mut u2, &mut se2, vec![egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }]);
            frame(&ctx, &mut u2, &mut se2, vec![egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }]);
            if symlib::prim_values::get(&u2.prims[0], "line_width").as_deref() == Some("0.1") {
                hit = true;
                break 'scan;
            }
        }
    }
    assert!(hit, "no arrow beside {at:?} took the line width to the first step");
}

#[test]
fn the_help_lists_the_keys_of_the_table_of_the_commands() {
    // B12: menus, keys and the list of the keys from one table.
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), key_list);
    out.textures_delta.clear();
    let on: Vec<String> = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect();
    for d in crate::app::symbol_editor::commands::COMMANDS.iter().filter(|d| d.key.is_some()) {
        assert!(on.iter().any(|s| s == d.title), "{}: {on:?}", d.title);
    }
    assert!(on.iter().any(|s| s == "]") || on.iter().any(|s| s.ends_with(']')), "{on:?}");
    // Review R56.10: the keys of the tools and the other keys too, Ctrl+Home / End among them.
    for k in openecraft_shell::symbol_commands::TOOL_KEYS {
        assert!(on.iter().any(|s| s == k.name), "{}: {on:?}", k.name);
    }
    for k in openecraft_shell::symbol_commands::OTHER_KEYS {
        assert!(on.iter().any(|s| s == k.name) && on.iter().any(|s| s == k.what), "{}: {on:?}", k.name);
    }
    assert!(on.iter().any(|s| s.contains("Home")) && on.iter().any(|s| s.contains("End")), "{on:?}");
}

#[test]
fn keys_are_named_in_the_words_of_the_language_everywhere() {
    // Review R56.10: Ctrl+Home of egui is Strg+Pos1 in German, as the other keys of the help.
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        assert_eq!(key_words("Ctrl+Home"), "Strg+Pos1");
        assert_eq!(key_words("Ctrl+Shift+End"), "Strg+Umschalt+Ende");
        assert_eq!(key_words("Ctrl+CloseBracket"), "Strg+]");
        assert!(key_rows().iter().any(|(k, _, _)| k == "Strg+Pos1"), "{:?}", key_rows());
    });
}

#[test]
fn key_tables_hold_every_key_the_editor_reads() {
    // Review R56.10: a key read by the editor and missing in the help is a key of no table.
    use openecraft_shell::symbol_commands::{COMMANDS, OTHER_KEYS, TOOL_KEYS};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let sources = ["src/app/symbol_editor.rs", "src/app/symbol_editor/family.rs", "src/app/symbol_editor/family/bodies.rs", "src/app/symbol_editor/family/expert.rs", "src/app/symbol_editor/family/structure.rs", "../../openecraft/src/app/symbol_editor.rs"];
    let mut known: Vec<String> = COMMANDS.iter().filter_map(|d| d.key.map(|k| format!("{:?}", k.logical_key))).collect();
    known.extend(TOOL_KEYS.iter().map(|k| format!("{:?}", k.key)));
    known.extend(OTHER_KEYS.iter().flat_map(|k| k.keys).map(|k| format!("{k:?}")));
    for path in sources {
        let text = std::fs::read_to_string(dir.join(path)).unwrap();
        for part in text.split("Key::").skip(1) {
            let name: String = part.chars().take_while(|c| c.is_alphanumeric()).collect();
            if name.chars().next().is_some_and(char::is_uppercase) {
                assert!(known.contains(&name), "{path}: Key::{name} is read but in no table of the keys (symbol_commands)");
            }
        }
    }
}

#[test]
fn the_help_finds_its_topics_by_any_word_in_them() {
    // Review R56.5: a search in the help.
    use crate::app::symbol_editor::Level;
    assert_eq!(HelpTopic::found("", Level::Expert).len(), HelpTopic::ALL.len());
    assert!(HelpTopic::found("arrow keys", Level::Expert).contains(&HelpTopic::Keys));
    assert!(HelpTopic::found("ZERO POINT", Level::Expert).contains(&HelpTopic::Zero));
    assert!(HelpTopic::found("qqqxyz", Level::Expert).is_empty());
}

#[test]
fn the_page_of_the_help_fills_the_width_of_its_window() {
    // Review R57.1: the window of the help dragged wider, its page is as wide (the text wrapped
    // in 440 points before, whatever the window).
    use crate::app::symbol_editor::Level;
    let used = |w: f32| {
        let ctx = egui::Context::default();
        let mut width = 0.0;
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))), ..Default::default() };
        ctx.run_ui(input, |ui| {
            ui.allocate_ui(egui::vec2(w, 800.0), |ui| {
                let mut topic = HelpTopic::Families;
                help_body(ui, &mut topic, Level::Advanced);
                width = ui.min_rect().width();
            });
        })
        .drop_without_applying_deltas();
        width
    };
    let (narrow, wide) = (used(660.0), used(1100.0));
    assert!(wide - narrow > 400.0, "660 → {narrow}, 1100 → {wide}");
}

#[test]
fn the_menu_of_a_body_offers_the_commands_of_a_2d_element() {
    // R53.16: the same commands on an element in 2D and 3D, in the same order.
    let texts = |three_d: bool| {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            crate::app::symbol_editor::element_actions(ui, three_d);
        });
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect::<Vec<_>>()
    };
    assert_eq!(texts(false), texts(true));
    assert!(texts(true).iter().any(|s| s == "Move up"));
}

#[test]
fn the_zero_point_is_marked_alike_on_the_drawing_and_the_model() {
    // B27.4: the mark only while the tool picks it or it is chosen, in 2D as in 3D.
    let mut se = crate::app::symbol_editor::SymbolEditor::default();
    assert!(!se.zero_seen());
    se.zero_pick = true;
    assert!(se.zero_seen());
    se.zero_pick = false;
    se.zero_chosen = true;
    assert!(se.zero_seen());
}

#[test]
fn every_message_stands_at_the_bottom_in_the_middle_of_the_drawing_area_in_the_colours_of_its_level() {
    // B17.4, review R47.25: one form of messages, errors of an edit included.
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 800.0));
    let canvas = egui::Rect::from_min_max(egui::pos2(200.0, 100.0), egui::pos2(800.0, 700.0));
    assert_eq!(message_place(Some(canvas), None, screen), egui::pos2(500.0, 684.0));
    assert_eq!(message_place(None, None, screen), egui::pos2(500.0, 784.0));
    // TV7 b: the legend in the lower left corner of the drawing area is not covered.
    let legend = egui::Rect::from_min_max(egui::pos2(100.0, 620.0), egui::pos2(400.0, 692.0));
    assert_eq!(message_place(Some(canvas), Some(legend), screen), egui::pos2(500.0, 612.0));
    // A legend above the place of the message does not move it.
    let high = egui::Rect::from_min_max(egui::pos2(100.0, 300.0), egui::pos2(400.0, 340.0));
    assert_eq!(message_place(Some(canvas), Some(high), screen), egui::pos2(500.0, 684.0));
    let ctx = egui::Context::default();
    message(&ctx, openecraft_core::issue::Severity::Error, "Unknown device family x".into(), false);
    let t = ctx.data(|d| d.get_temp::<Toast>(toast_id())).unwrap();
    assert_eq!((t.level, t.undo), (openecraft_core::issue::Severity::Error, false));
    toast(&ctx, "Value IP55 deleted".into(), true);
    let t = ctx.data(|d| d.get_temp::<Toast>(toast_id())).unwrap();
    assert_eq!((t.level, t.undo), (openecraft_core::issue::Severity::Info, true));
}

#[test]
fn the_help_lists_the_properties_of_the_level_shown_from_the_table() {
    // B17.1: the help comes from the tables and names nothing the level lacks.
    use openecraft_core::families::schema::{ElementKind, Schema};
    let count = |rank| properties_at(rank).iter().map(|(_, p)| p.len()).sum::<usize>();
    assert!(count(schema_rank::BASIC) < count(schema_rank::EXPERT));
    // Every property listed at Advanced is one of a kind that Advanced shows; none of
    // Expert alone.
    let schema = Schema::builtin();
    for (kind, props) in properties_at(schema_rank::ADVANCED) {
        let k = ElementKind::ALL.into_iter().find(|k| k.title() == kind).unwrap();
        for (title, _) in props {
            assert!(schema.props(k).iter().any(|p| p.title == title && p.from_level <= schema_rank::ADVANCED), "{title}");
        }
    }
}

#[test]
fn the_further_views_are_the_two_beside_the_one_edited_and_a_click_goes_there() {
    // B15.1, review R54.7: no second picture of the view edited; a click changes to the view.
    assert_eq!(View::Model.others(), [View::Plan, View::Schematic]);
    assert_eq!(View::Plan.others(), [View::Model, View::Schematic]);
    assert_eq!(View::Schematic.others(), [View::Model, View::Plan]);
    let prj = Project::default();
    let mut se = SymbolEditor { doc: Doc::Family("socket.schuko".into()), row: Row::Family, view: View::Schematic, ..Default::default() };
    go_to_view(&mut se, &prj, View::Plan);
    assert_eq!((se.view, se.row.clone()), (View::Plan, Row::Base));
    go_to_view(&mut se, &prj, View::Model);
    assert_eq!((se.view, se.row.clone()), (View::Model, model_row(&prj, &se.doc)));
    // A value edited stays edited in the other view.
    se.row = Row::Option("ip44".into());
    go_to_view(&mut se, &prj, View::Schematic);
    assert_eq!((se.view, se.row.clone()), (View::Schematic, Row::Option("ip44".into())));
}

#[test]
fn the_drawing_area_hints_at_a_connection_away_from_the_model_and_at_an_empty_model() {
    // Mock 32, part 3 (review R47.25): from the one check, a click chooses the connection.
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", false).unwrap();
    let doc = Doc::Family(k.clone());
    assert!(canvas_hints(&prj, &doc, View::Model).is_empty());
    let mut list = families::connections_of(&prj, &k);
    list[0].at = Some([500.0, 0.0, 0.0]);
    families::drawings::own(&mut prj, &k).unwrap().connections = list;
    let hints = canvas_hints(&prj, &doc, View::Model);
    assert_eq!(hints.len(), 1, "{hints:?}");
    assert_eq!((hints[0].level, hints[0].connection), (Severity::Warning, Some(0)));
    // Only where the model is drawn.
    assert!(canvas_hints(&prj, &doc, View::Schematic).is_empty());
    // A model of bodies of its own without a body says how to begin.
    families::drawings::own(&mut prj, &k).unwrap().bodies = Some(Vec::new());
    let hints = canvas_hints(&prj, &doc, View::Model);
    assert!(hints.len() == 1 && hints[0].level == Severity::Info && hints[0].connection.is_none(), "{hints:?}");
}

#[test]
fn a_card_never_widens_its_pane() {
    // Review R55.15 (photo 6): a card wider than a narrow pane widened it, and the texts of the
    // pane were cut at its right edge; a card and the head of a parameter fill the pane exactly.
    let ctx = egui::Context::default();
    for w in [120.0_f32, 150.0, 320.0] {
        let mut rects = Vec::new();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.allocate_ui(egui::vec2(w, 400.0), |ui| {
                ui.set_max_width(w);
                let left = ui.max_rect().left();
                let width = card_width(ui);
                rects.push(card_with(ui, false, width, |ui| ui.label("Base form")).0.rect.right() - left);
                let width = card_width(ui);
                rects.push(head_card(ui, width, |ui| ui.label("Degree of protection")).0.rect.right() - left);
            });
        });
        out.textures_delta.clear();
        assert!(rects.iter().all(|r| *r <= w + 0.5), "{rects:?} in {w}");
    }
}

#[test]
fn the_values_shown_choose_the_variant_too() {
    // Found in P14: in Expert there are no cards, the variant of the breaker shown could not be
    // chosen; the values shown have a row for it (a family counted by its number has none).
    let prj = Project::default();
    let k = "mcb";
    let (vs, os) = members(&prj, &Doc::Family(k.into()));
    assert!(vs.len() > 1, "{vs:?}");
    let height = |vs: &[Member]| {
        let ctx = egui::Context::default();
        let mut h = 0.0;
        let mut chosen = None;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let top = ui.cursor().top();
            let _ = shown_values(ui, &prj, k, (vs, &os), (&vs.first().map(|v| v.key.clone()).unwrap_or_default(), &[]), None, &mut chosen, None);
            h = ui.cursor().top() - top;
        })
        .drop_without_applying_deltas();
        h
    };
    assert!(height(&vs) > height(&[]) + 10.0, "a row for the variant");
}

#[test]
fn the_points_of_the_variant_shown_are_seen_around_the_base_form() {
    // Review R57.5 (test version 3): the device connection box has its points on its variants;
    // over its base form the drawing area showed none and said there were none.
    use openecraft_core::symbols::layers::{LayerPin, LayerRole, SymbolLayer};
    let pin = |x: f32, label: &str| LayerPin { pos: openecraft_core::geom::p(x, -4.0), label: label.into(), internal: false, step: None };
    let u = UserSymbol {
        layers: vec![
            SymbolLayer { key: "1".into(), role: LayerRole::Variant, pins: vec![pin(0.0, "L"), pin(4.0, "N")], ..Default::default() },
            SymbolLayer { key: "3".into(), role: LayerRole::Variant, pins: vec![pin(0.0, "L1"), pin(4.0, "L2"), pin(8.0, "L3")], ..Default::default() },
        ],
        ..Default::default()
    };
    let rings = |variant: &str| pins_under(&u, None, variant, &[]).iter().filter(|q| matches!(q, Prim::Circle { .. })).count();
    assert_eq!(rings("1"), 2);
    assert_eq!(rings("3"), 3);
}

#[test]
fn a_changed_built_in_family_shows_its_names_in_the_language_shown_and_only_what_differs() {
    // Mouse proof P17: once the socket outlet was changed (a copy in the library), its groups
    // read "Gruppe Flush-mounted hinzugefügt" in German. A name of the built-in families is
    // translated where it is shown.
    let mut prj = Project::default();
    // As the table of the connections stores a change of L: the whole list, the others by name.
    let mut f = families::editable(families::get(&prj, "socket.schuko").unwrap());
    f.connections = families::own_connection_list(&prj, "socket.schuko");
    f.connections[0].voltage = Some(400.0);
    families::define(&mut prj, f).unwrap();
    assert!(families::overrides_builtin(&prj, "socket.schuko"));
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        let own: Vec<String> = differences(&prj, "socket.schuko").into_iter().map(|(t, _)| t).collect();
        assert!(own.iter().any(|t| t.contains("Unterputz")), "{own:?}");
        assert!(own.iter().all(|t| !t.contains("Flush-mounted")), "{own:?}");
        assert!(own.iter().any(|t| t == "Anschluss L geändert") && own.iter().all(|t| !t.contains("Anschluss N") && !t.contains("Anschluss PE")), "only what differs: {own:?}");
    });
}

#[test]
fn a_connection_renamed_in_the_table_keeps_the_values_of_the_base() {
    // Mouse proof P17: L typed to Lx in the table of the connections lost its potential,
    // direction, cross section and point; renamed it takes them from L of the base.
    let prj = Project::default();
    let mut f = families::editable(families::get(&prj, "socket.schuko").unwrap());
    let ctx = egui::Context::default();
    let frame = |events: Vec<egui::Event>, f: &mut DeviceFamily| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| super::connections_section(ui, &prj, "socket.schuko", f, false));
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.pos)) } else { None }).collect::<Vec<_>>()
    };
    let texts = frame(vec![], &mut f);
    let at = texts.iter().filter(|(t, _)| t == "L").map(|(_, p)| *p).min_by(|a, b| a.x.total_cmp(&b.x)).expect("the name L") + egui::vec2(6.0, 6.0);
    let button = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(vec![egui::Event::PointerMoved(at)], &mut f);
    frame(vec![button(true)], &mut f);
    frame(vec![button(false)], &mut f);
    frame(vec![egui::Event::Key { key: egui::Key::End, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }, egui::Event::Text("x".into())], &mut f);
    let c = f.connections.iter().find(|c| c.name == "Lx").unwrap_or_else(|| panic!("{:?}", f.connections));
    assert_eq!(c.inherits(), "L");
    let mut prj = prj.clone();
    families::define(&mut prj, f.clone()).unwrap();
    let lx = families::connections_of(&prj, "socket.schuko").into_iter().find(|c| c.name == "Lx").unwrap();
    assert_eq!(lx.potential, "L", "the potential of L of the base");
}

#[test]
fn an_edit_on_a_layer_keeps_the_step_of_its_connection_points() {
    // P18: `on_layer` wrote the points of the layer back without their step (review R52.4: the
    // 2D step of a connection on a layer repeated per piece), so any edit there took it.
    let step = Some(openecraft_core::geom::P { x: 7.0, y: 0.0 });
    let pin = |label: &str, x: f32, step| lay::LayerPin { pos: openecraft_core::geom::P { x, y: 0.0 }, label: label.into(), internal: false, step };
    let mut u = UserSymbol { layers: vec![SymbolLayer { key: "1".into(), pins: vec![pin("L", 0.0, step), pin("N", 5.0, None)], ..Default::default() }], ..Default::default() };
    on_layer(Some(0), &mut u, |u| u.pins[0].pos.x = 1.0);
    assert_eq!(u.layers[0].pins, vec![pin("L", 1.0, step), pin("N", 5.0, None)]);
    // Renamed it keeps its step; one added has none.
    on_layer(Some(0), &mut u, |u| u.pins[0].label = "L1".into());
    assert_eq!(u.layers[0].pins[0].step, step);
    on_layer(Some(0), &mut u, |u| u.pins.push(openecraft_core::model::symlib::UserPin { pos: openecraft_core::geom::P { x: 9.0, y: 0.0 }, label: "PE".into(), internal: false, when: String::new() }));
    assert_eq!(u.layers[0].pins.iter().map(|p| p.step).collect::<Vec<_>>(), vec![step, None, None]);
}

#[test]
fn a_variant_says_what_it_builds_on() {
    // Review R58.10: the two-way switch builds on the on/off switch (set under Inherits from);
    // the note shows it on the card and in the settings, the on/off switch builds on nothing.
    let prj = Project::default();
    let doc = Doc::Family("switch".into());
    let (vs, _) = members(&prj, &doc);
    let name = |k: &str| families::translated(&vs.iter().find(|v| v.key == k).unwrap().name);
    assert_eq!(builds_on(&prj, &doc, "two_way", &vs), vec![name("on_off")]);
    assert_eq!(builds_on(&prj, &doc, "intermediate", &vs), vec![name("two_way")]);
    assert!(builds_on(&prj, &doc, "on_off", &vs).is_empty());
    assert!(builds_on(&prj, &Doc::None, "two_way", &vs).is_empty());
}

#[test]
fn a_body_deleted_in_a_family_built_on_another_is_hidden_there_and_shown_again() {
    // Review R58.16 (B3.11): the same rule as for a value – a body of the base family deleted in a
    // family built on it is hidden in this family only; the overview lists it on its own with
    // its arrow, the 3D drawing area says so, and taking it back shows it again.
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", true).unwrap();
    let all = families::bodies_of(&prj, &k);
    assert!(all.len() > 1);
    let gone = all[0].clone();
    families::set_bodies(&mut prj, &k, all[1..].to_vec()).unwrap();
    let f = families::get(&prj, &k).unwrap().clone();
    assert!(f.bodies.is_none(), "still the bodies of the base family");
    assert_eq!(hidden_bodies(&f), vec![(families::body_id(&gone).to_string(), gone.name.clone())]);
    let own = differences(&prj, &k);
    let back = own.iter().find(|(_, o)| matches!(o, Own::Hidden(_))).map(|(_, o)| o.clone()).expect("listed on its own");
    assert!(!own.iter().any(|(_, o)| *o == Own::Bodies), "no other body changed: {own:?}");
    let hint = hidden_hint(&prj, &k, None).expect("said on the drawing area");
    assert_eq!(hint.level, Severity::Info);
    assert!(canvas_hints(&prj, &Doc::Family(k.clone()), View::Model).contains(&hint));
    let mut f = f;
    take_back(&prj, &mut f, &back);
    *families::drawings::own(&mut prj, &k).unwrap() = f;
    assert_eq!(families::bodies_of(&prj, &k).len(), all.len(), "shown again");
    assert!(hidden_hint(&prj, &k, None).is_none());
}

#[test]
fn an_element_deleted_in_a_drawing_of_a_family_built_on_another_is_hidden_there_and_shown_again() {
    // Review R59.2: 2D as 3D (R58.16) – the plan symbol of a family built on another takes over
    // element by element; an element deleted there is hidden in this family only, the overview
    // lists it with its arrow, the drawing area says so, and the arrow shows it again. A change
    // of one element makes only that one the family's own.
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", true).unwrap();
    let doc = Doc::Family(k.clone());
    let (mut u, _) = drawing(&prj, &doc, View::Plan).unwrap();
    u.name_elements();
    let n = u.prims.len();
    assert!(n > 1);
    let mut se = SymbolEditor::default();
    let mut changed = u.clone();
    changed.prims[1] = lay::map_points(&changed.prims[1], &|p| openecraft_core::geom::P { x: p.x + 1.0, y: p.y });
    apply_family(&mut prj, &mut se, &k, Edit::Drawing(Drawing::Plan, Box::new(changed))).unwrap();
    let own = differences(&prj, &k);
    assert!(own.iter().any(|(_, o)| *o == Own::DrawingElements(Drawing::Plan)), "{own:?}");
    let rec = drawings::stored(&prj, &drawings::own_drawing(&prj, &k, Drawing::Plan)).unwrap().inherited.clone().unwrap();
    assert_eq!((rec.changed.len(), rec.whole), (1, false), "only the one element its own: {rec:?}");
    let (mut u, _) = drawing(&prj, &doc, View::Plan).unwrap();
    u.prims.remove(0);
    u.ids.remove(0);
    apply_family(&mut prj, &mut se, &k, Edit::Drawing(Drawing::Plan, Box::new(u))).unwrap();
    let own = differences(&prj, &k);
    let back = own.iter().find(|(_, o)| matches!(o, Own::HiddenElement(Drawing::Plan, _))).map(|(_, o)| o.clone()).expect("listed on its own");
    let hint = hidden_hint(&prj, &k, Some(Drawing::Plan)).expect("said on the drawing area");
    assert!(canvas_hints(&prj, &doc, View::Plan).contains(&hint));
    let edit = drawing_taken_back(&prj, &k, &back).expect("shown again by an edit of the drawing");
    apply_family(&mut prj, &mut se, &k, edit).unwrap();
    assert_eq!(drawing(&prj, &doc, View::Plan).unwrap().0.prims.len(), n, "shown again");
    assert!(hidden_hint(&prj, &k, Some(Drawing::Plan)).is_none());
}

#[test]
fn an_element_hidden_with_a_variant_is_said_and_can_be_deleted_entirely() {
    // Review R59.2 (2D as 3D, R48 B): Del on an element taken over while a variant is edited hides
    // it with the variant; the message offers Delete entirely, which takes it from every value.
    let ctx = egui::Context::default();
    let line = Prim::Line { a: P { x: 0.0, y: 0.0 }, b: P { x: 1.0, y: 0.0 }, dashed: Default::default(), color: None, width: 0.0 };
    let mut u = UserSymbol { prims: vec![line], layers: vec![SymbolLayer { key: "a".into(), name: "A".into(), role: LayerRole::Variant, ..Default::default() }], ..Default::default() };
    u.name_elements();
    u.layers[0].hides.push(lay::Element { layer: String::new(), id: "e1".into(), index: 0 });
    hidden_2d(&ctx, &mut u, &[0], "k");
    assert_eq!(u.prims.len(), 1, "hidden, not deleted");
    let t = ctx.data(|d| d.get_temp::<Toast>(egui::Id::unique("symed_toast"))).expect("said");
    assert!(t.whole.is_some(), "with Delete entirely");
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(DELETE_WHOLE), ("k".to_string(), Vec::<usize>::new())));
    hidden_2d(&ctx, &mut u, &[1], "k");
    assert!(u.prims.is_empty() && u.layers[0].hides.is_empty(), "deleted for every value: {u:?}");
}

#[test]
fn a_click_in_the_structure_on_an_element_taken_over_chooses_it_where_it_is_edited() {
    // Review P21 (R60.3): while a variant or a value is edited, a click in the structure on an
    // element of the base form (or of the variant a value is seen over, or of a base of the variant)
    // chooses it there; it does not go over to the base form. One of the layer itself or of another
    // value goes there as before.
    use openecraft_core::geom::p;
    let line = Prim::Line { a: p(0.0, 0.0), b: p(4.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    let mut u = UserSymbol { prims: vec![line.clone()], ids: vec!["e1".into()], ..Default::default() };
    u.layers.push(SymbolLayer { key: "one".into(), role: LayerRole::Variant, prims: vec![line.clone()], ids: vec!["e2".into()], ..Default::default() });
    u.layers.push(SymbolLayer { key: "two".into(), role: LayerRole::Variant, base: "one".into(), prims: vec![line.clone()], ..Default::default() });
    u.layers.push(SymbolLayer { key: "ip55".into(), role: LayerRole::Option, prims: vec![line], ..Default::default() });
    let e = structure_ghost(&u, (Some(1), None), Hit::Prim(0), "two").unwrap();
    assert_eq!((e.layer.as_str(), e.id.as_str(), e.index), ("", "e1", 0), "the base form, chosen in the variant");
    assert_eq!(structure_ghost(&u, (Some(1), Some(0)), Hit::Prim(0), "two").map(|e| e.layer), Some("one".into()), "its base variant");
    assert_eq!(structure_ghost(&u, (Some(2), Some(0)), Hit::Prim(0), "one").map(|e| e.layer), Some("one".into()), "the variant a value is seen over");
    assert!(structure_ghost(&u, (Some(1), Some(1)), Hit::Prim(0), "two").is_none(), "its own layer");
    assert!(structure_ghost(&u, (Some(1), Some(2)), Hit::Prim(0), "two").is_none(), "another value: goes over");
    assert!(structure_ghost(&u, (None, None), Hit::Prim(0), "two").is_none(), "the base form edited");
}

#[test]
fn what_a_value_or_variant_changes_and_what_a_family_changed_is_drawn_green_in_2d() {
    // Review P21 (B19.7): a copy that changes its element is green; one just made, unchanged, not;
    // in a family built on another what it changed of its base.
    use openecraft_core::geom::p;
    let line = Prim::Line { a: p(0.0, 0.0), b: p(4.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    let e = lay::Element { layer: String::new(), id: String::new(), index: 0 };
    let mut u = UserSymbol { prims: vec![line.clone()], ..Default::default() };
    u.layers.push(SymbolLayer { key: "two".into(), role: LayerRole::Variant, prims: vec![line], changes: vec![lay::Change { element: e.clone(), ..Default::default() }, lay::Change { element: e, shift: openecraft_core::geom::P { x: 1.0, y: 0.0 }, ..Default::default() }], ..Default::default() });
    let prj = Project::default();
    assert_eq!(changed_2d(&prj, &Doc::None, None, &u, (Some(0), Some(1))), vec![2], "only the copy that changes");
    assert_eq!(hidden_text(&HiddenIn::Variant("Two"), 1), "Hidden in variant Two: 1");
    assert_eq!(hidden_text(&HiddenIn::Family, 2), "Hidden in this family: 2");
    assert_eq!(hidden_text(&HiddenIn::Value, 3), "Hidden by the option: 3");
}

#[test]
fn delete_in_expert_hides_an_element_with_rules_and_deletes_one_without() {
    // Review R60.6 (B3.12, replaces A-P14): an element of the base form there with some values only
    // (it has rules) is hidden by Visible No in Expert; one without rules is deleted.
    use openecraft_core::geom::p;
    let line = |y: f32| Prim::Line { a: p(0.0, y), b: p(4.0, y), dashed: Default::default(), color: None, width: 0.0 };
    let mut u = UserSymbol { prims: vec![line(0.0), line(2.0)], ..Default::default() };
    u.rules.list.push(lay::ElementRule { element: lay::Element { layer: String::new(), id: String::new(), index: 0 }, rule: openecraft_parts::rules::Rule::new("color", "ip55", "#ff0000") });
    let mut se = SymbolEditor { doc: Doc::Family("socket.schuko".into()), row: Row::Base, level: crate::app::symbol_editor::Level::Expert, ..Default::default() };
    se.set_selection(vec![Hit::Prim(0), Hit::Prim(1)]);
    crate::app::symbol_editor::delete_hit(&mut se, &mut u);
    assert_eq!(u.prims, vec![line(0.0)], "the one without rules deleted");
    assert_eq!(se.hidden_asked.len(), 1);
    assert!(u.rules.list.iter().any(|r| r.rule.field == openecraft_parts::rules::VISIBLE && r.rule.value == "nein"));
}

#[test]
fn the_bodies_hidden_in_a_variant_are_counted_over_the_drawing_area() {
    // Mouse proof P21: a body taken over deleted in a variant was hidden, but the line "Hidden in
    // variant …" over the 3D area did not count it (it read the bodies as stored, not as shown).
    use openecraft_parts::bodies::{Body, Shape};
    let mut prj = Project::default();
    let k = "t";
    let mut f = DeviceFamily { key: k.into(), name: "T".into(), ..Default::default() };
    f.bodies = Some(vec![Body::new(Shape::Box { size: [1.0; 3] }), Body::new(Shape::Box { size: [2.0; 3] })]);
    families::define(&mut prj, f).unwrap();
    for name in ["one", "two"] {
        let v = families::drawings::add_variant(&mut prj, k, name).unwrap();
        families::drawings::rename_variant(&mut prj, k, &v, name).unwrap();
    }
    let row = Row::Variant("one".into());
    let after = bodies::deleted(&prj, k, &row, 0).unwrap();
    families::define(&mut prj, after).unwrap();
    assert_eq!(bodies::layered(&prj, k).len(), 2, "only hidden");
    assert_eq!(hidden_3d(&prj, families::get(&prj, k).unwrap(), &row), 1);
    assert_eq!(hidden_3d(&prj, families::get(&prj, k).unwrap(), &Row::Variant("two".into())), 0);
}

#[test]
fn a_variant_made_in_the_editor_is_never_taken_for_a_number_of_pieces() {
    // Found in P21: variants made in the editor got the keys "1", "2" and were taken for the
    // numbers of pieces at several places (`v.parse::<u32>()`): deleting hid nothing, nothing
    // was green. Now a variant key is never a number.
    use openecraft_parts::bodies::{Body, Shape};
    let mut prj = Project::default();
    let k = "t";
    let mut f = DeviceFamily { key: k.into(), name: "T".into(), ..Default::default() };
    f.bodies = Some(vec![Body::new(Shape::Box { size: [1.0; 3] }), Body::new(Shape::Box { size: [2.0; 3] })]);
    families::define(&mut prj, f).unwrap();
    let v = families::drawings::add_variant(&mut prj, k, "One").unwrap();
    families::drawings::add_variant(&mut prj, k, "Two").unwrap();
    assert!(lay::count(&v).is_none(), "{v}");
    let row = Row::Variant(v.clone());
    assert_eq!(bodies::hiding_value(&row), Some(v.as_str()));
    let after = bodies::deleted(&prj, k, &row, 0).unwrap();
    families::define(&mut prj, after).unwrap();
    assert_eq!(bodies::layered(&prj, k).len(), 2, "only hidden in the variant");
    assert_eq!(hidden_3d(&prj, families::get(&prj, k).unwrap(), &row), 1);
    // A number typed as its key is refused.
    assert!(families::drawings::rename_variant(&mut prj, k, &v, "3").is_err());
    assert!(families::drawings::rename_variant(&mut prj, k, &v, "one").is_ok());
}

#[test]
fn the_base_form_card_counts_a_body_hidden_with_a_value() {
    // Found in P21: a body hidden with a value (`!ip55`) was no longer counted on the card of
    // the base form ("0 elements"); it is still one of the base form.
    use openecraft_parts::bodies::{Body, Shape};
    let mut prj = Project::default();
    let k = "socket.schuko";
    let mut f = families::editable(families::get(&prj, k).unwrap());
    f.bodies = Some(vec![Body { when: vec!["!ip55".into()], ..Body::new(Shape::Box { size: [1.0; 3] }) }, Body { when: vec!["usb".into()], ..Body::new(Shape::Box { size: [1.0; 3] }) }]);
    families::define(&mut prj, f).unwrap();
    assert_eq!(layer_counts(&prj, &Doc::Family(k.into()), None, "").0, 1, "hidden with IP55, still of the base form; the USB body is not");
}

#[test]
fn a_grey_element_picked_offers_hiding_once_and_no_change_to_remove() {
    // Found in P21: the properties of a grey 2D element showed "Hide with …" twice (above and
    // with the fields) and "Remove the change" though nothing was changed yet.
    use openecraft_core::geom::p;
    let line = Prim::Line { a: p(0.0, 0.0), b: p(4.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    let mut u = UserSymbol { prims: vec![line], ids: vec!["e1".into()], ..Default::default() };
    u.layers.push(SymbolLayer { key: "ip55".into(), role: LayerRole::Option, ..Default::default() });
    let mut se = SymbolEditor { row: Row::Option("ip55".into()), view: View::Schematic, ..Default::default() };
    se.ghost_pick = Some(lay::Element { layer: String::new(), id: "e1".into(), index: 0 });
    let os = vec![Member { key: "ip55".into(), name: "IP55".into(), ..Default::default() }];
    let mut edited = Some(u);
    let texts = texts_drawn(|ui| ghost_properties(ui, &Project::default(), &mut se, (&[], &os), &mut edited, ""));
    assert_eq!(texts.iter().filter(|t| t.starts_with("Hide with")).count(), 1, "{texts:?}");
    assert!(!texts.iter().any(|t| t == "Remove the change"), "{texts:?}");
}

#[test]
fn an_empty_picture_of_a_card_is_not_shown() {
    // Review R60.11: "warum wird ... in der Vorschau auch nicht angezeigt?" – an empty tile says nothing.
    let line = Prim::Line { a: openecraft_core::geom::p(0.0, 0.0), b: openecraft_core::geom::p(1.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    assert!(empty_picture((&[], &[], &[]), &[]));
    assert!(!empty_picture((&[], &[line], &[]), &[]));
    assert!(!empty_picture((&[], &[], &[]), &[(openecraft_core::geom::p(0.0, 0.0), "L".into())]), "a connection point is something");
}

#[test]
fn coupled_further_views_follow_the_direction_of_the_view_not_its_zoom() {
    // B15.3, review R46.9: "gekoppelt folgen sie der Blickrichtung, nicht dem Zoom (jedes Bild passt
    // für sich ein)", both ways.
    let ctx = egui::Context::default();
    let (main, own) = (egui::Id::unique("main"), egui::Id::unique("own"));
    assert_eq!(couple_turn(&ctx, main, own), None, "nothing to follow yet");
    ctx.data_mut(|d| d.insert_temp(main, (0.5f32, 0.2f32, 3.0f32)));
    ctx.data_mut(|d| d.insert_temp(own, (0.0f32, 0.0f32, 7.0f32)));
    let before = couple_turn(&ctx, main, own);
    assert_eq!(ctx.data(|d| d.get_temp::<(f32, f32, f32)>(own)), Some((0.5, 0.2, 7.0)), "the direction taken over, its own zoom kept");
    ctx.data_mut(|d| d.insert_temp(own, (0.9f32, 0.1f32, 7.0f32)));
    couple_back(&ctx, main, own, before);
    assert_eq!(ctx.data(|d| d.get_temp::<(f32, f32, f32)>(main)), Some((0.9, 0.1, 3.0)), "turned there, the view turns, its zoom stays");
}

#[test]
fn the_line_of_hints_names_the_tool_what_is_edited_and_the_next_step() {
    // B13.19 (K-T4): "Die Hinweiszeile unten nennt Werkzeug, Bearbeitungskontext und Schritt";
    // the mouse is in the help (B10.8).
    let mut se = SymbolEditor { tool: SymTool::Line, ..Default::default() };
    let line = hint_line(&se, "IP55", false);
    assert!(line.contains("Line") && line.contains("IP55") && line.contains("click the first point"), "{line}");
    se.start = Some(P { x: 0.0, y: 0.0 });
    assert!(hint_line(&se, "IP55", false).contains("second point"));
    se.tool = SymTool::Arc;
    se.points = vec![P { x: 0.0, y: 0.0 }, P { x: 1.0, y: 0.0 }];
    assert!(hint_line(&se, "Base form", false).contains("arc passes through"));
    // Mausprüfung P22c: with a body chosen the next step is no longer to choose one.
    let mut chosen = SymbolEditor::default();
    chosen.set_bodies(vec![0]);
    assert!(hint_line(&chosen, "Base form", true).contains("change it in the properties"));
    // The zero point chosen in the structure: a click on the drawing sets it, the line says so.
    let zero = SymbolEditor { zero_chosen: true, ..Default::default() };
    let line = hint_line(&zero, "Base form", false);
    assert!(line.contains("Zero point") && line.contains("set the zero point"), "{line}");
    se.zero_pick = true;
    let model = hint_line(&se, "Base form", true);
    assert!(model.contains("Zero point") && model.contains("click a point of the model"), "{model}");
    assert!(!model.contains("Mouse:"), "the mouse is in the help");
    assert!(HelpTopic::Keys.notes().contains(&HINT_3D));
}

#[test]
fn lasting_explanations_of_the_panes_are_in_the_help() {
    // B10.8, review R51.15: "muss dieser Hinweis da stehen? gerne in die Hilfe."
    let level = crate::app::symbol_editor::Level::Expert;
    assert!(HelpTopic::found("Nothing chosen", level).contains(&HelpTopic::Properties));
    assert!(HelpTopic::found("Always the base form is drawn", level).contains(&HelpTopic::Layers));
    assert!(HelpTopic::found("Where they lie", level).contains(&HelpTopic::Connections));
}

#[test]
fn an_element_has_one_name_in_the_structure_the_properties_and_the_menu() {
    // P22c: an arc was "Arc" in the structure and "Free curve" in the properties and the menu.
    let arc = openecraft_core::symlib::selection::arc(P { x: 0.0, y: 0.0 }, P { x: 2.0, y: 2.0 }, P { x: 4.0, y: 0.0 }).unwrap();
    let u = UserSymbol { prims: vec![arc.clone()], ..Default::default() };
    assert_eq!(element_kind(&arc).1, "Arc");
    assert_eq!(crate::app::symbol_editor::hit_name(&u, Some(Hit::Prim(0))).as_deref(), Some("Arc"));
}

#[test]
fn the_place_without_the_rules_in_2d_is_that_of_the_element_itself() {
    // B13.7 in 2D as in 3D: an element a rule moves with the values shown is drawn as the rule
    // makes it, its own place dashed; one hidden by a rule is counted in Expert only.
    let line = Prim::Line { a: p(0.0, 0.0), b: p(5.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    let mut u = UserSymbol { prims: vec![line.clone(), line.clone()], layers: vec![SymbolLayer { key: "ip44".into(), name: "IP44".into(), role: LayerRole::Option, ..Default::default() }], ..Default::default() };
    u.rules.names.insert("ip44".into(), "ip44".into());
    let at = |index| lay::Element { layer: String::new(), id: String::new(), index };
    u.rules.list.push(lay::ElementRule { element: at(0), rule: openecraft_parts::rules::Rule::new("shift", "ip44", "2; 0") });
    u.rules.list.push(lay::ElementRule { element: at(1), rule: openecraft_parts::rules::Rule::new("visible", "ip44", "no") });
    let ip44 = ["ip44".to_string()];
    let (hidden, changed) = ruled_2d(&u, ("", &ip44), true, true);
    assert_eq!(hidden, [1]);
    assert_eq!(changed, [(0, Prim::Line { a: p(2.0, 0.0), b: p(7.0, 0.0), dashed: Default::default(), color: None, width: 0.0 })]);
    assert!(ruled_2d(&u, ("", &[]), true, true).1.is_empty(), "without the value nothing moves");
    assert!(ruled_2d(&u, ("", &ip44), true, false).0.is_empty(), "hidden counted in Expert only");
    assert_eq!(ruled_2d(&u, ("", &ip44), false, true), (Vec::new(), Vec::new()), "not while a value is edited");
}

#[test]
fn a_connection_point_has_one_name_in_the_structure_the_properties_and_the_menu() {
    // Mausprüfung P22c: the properties named it by its number, the structure by its label.
    let u = UserSymbol { pins: vec![openecraft_core::model::symlib::UserPin { pos: p(0.0, 0.0), label: "L".into(), internal: false, when: String::new() }, openecraft_core::model::symlib::UserPin { pos: p(1.0, 0.0), label: String::new(), internal: false, when: String::new() }], ..Default::default() };
    assert_eq!(crate::app::symbol_editor::hit_name(&u, Some(Hit::Pin(0))).as_deref(), Some(pin_name("L", 0).as_str()));
    assert_eq!(pin_name("L", 0), "Connection point L");
    assert_eq!(pin_name("", 1), "Connection point 2");
}

#[test]
fn what_a_value_adds_to_the_plan_symbol_is_green_in_the_base_form() {
    let u = openecraft_core::symlib::builtin_drawings().iter().find(|u| u.key == "user:builtin:socket.schuko:plan").unwrap();
    let active = vec!["usb".to_string(), "spd".to_string()];
    let around = lay::around_of(&u.prims, &u.layers, None, &["1"], &active);
    let sources: Vec<_> = around.iter().map(|(e, _)| e.clone()).collect();
    assert!(!sources.is_empty(), "the frames of USB and SPD are around the base form");
    let mut states = vec![marks::State::Inherited; sources.len()];
    added_by_values(u, &sources, &mut states);
    assert!(states.iter().all(|s| *s == marks::State::Changed), "{states:?}");
}

#[test]
fn what_the_variant_shown_draws_is_not_taken_over_in_the_base_form() {
    let element = |layer: &str| Some(lay::Element { layer: layer.into(), id: String::new(), index: 0 });
    let layer = |key: &str, role| SymbolLayer { key: key.into(), role, ..Default::default() };
    let u = UserSymbol { layers: vec![layer("two_way", LayerRole::Variant), layer("usb", LayerRole::Option)], ..Default::default() };
    let mut states = vec![marks::State::Inherited; 3];
    added_by_values(&u, &[element("two_way"), element("usb"), element("")], &mut states);
    assert!(states == [marks::State::Own, marks::State::Changed, marks::State::Inherited], "{states:?}");
    // The connection point of the variant shown, after the elements: L was blue.
    let mut states = vec![marks::State::Inherited; 2];
    added_by_values(&u, &[element("two_way")], &mut states);
    assert!(states == [marks::State::Own; 2], "{states:?}");
}

#[test]
fn delete_is_offered_for_an_element_taken_over() {
    // Found by mouse for test version 6 (review R60.6): the key hid it, the ribbon was grey.
    use crate::app::symbol_editor::Do;
    assert!(ribbon_offers(Do::Delete, false, true));
    assert!(!ribbon_offers(Do::Duplicate, false, true));
    assert!(!ribbon_offers(Do::Delete, false, false));
}

#[test]
fn a_value_taken_over_from_above_is_shown_whole_where_there_is_room() {
    // B22.2 (P25, found with the mouse): in the settings of a variant the value of a property
    // taken over from the family was cut to "Schr…" in a wide pane; it is as wide as the field
    // of a value of its own.
    let prj = Project::default();
    let mut own = std::collections::BTreeMap::new();
    let ctx = egui::Context::default();
    let mut texts = Vec::new();
    // Typed at the family after the property was added empty: the grid kept the narrow column.
    for v in ["", "", "Schraube", "Schraube", "Schraube"] {
        let above = std::collections::BTreeMap::from([("connection_kind".to_string(), (v.to_string(), families::ValueFrom::Family("switch".into())))]);
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(350.0, 600.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| values_section(ui, &prj, &mut own, &above, ("switch", "variant")));
        out.textures_delta.clear();
        texts = out.shapes.iter().filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.galley.elided)),
            _ => None,
        }).collect();
    }
    assert!(texts.iter().any(|(t, cut)| t == "Schraube" && !cut), "{texts:?}");
}

#[test]
fn deleting_a_value_lists_what_it_draws_and_changes() {
    // O36 (Mock e31): "IP55 löschen? Betroffen: …" – the elements of its layers, the bodies it
    // changes.
    let prj = Project::default();
    let affected = affected_by_value(&prj, "socket.schuko", "ip55");
    assert!(!affected.is_empty(), "IP55 changes the socket outlet");
    assert!(affected_by_value(&prj, "socket.schuko", "no_such_value").is_empty());
    // Found with the mouse (P27): the card of surge protection says "1 change", the question
    // left the changed element out.
    let spd = affected_by_value(&prj, "socket.schuko", "spd");
    assert!(spd.iter().any(|a| a.starts_with("Body ")), "{spd:?}");
    // Answered by its buttons only: the window stays without an answer.
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| assert_eq!(delete_value_ask(ui.ctx(), "IP55", &affected), None));
    // The window is drawn from its second frame on (the first one measures it).
    out.textures_delta.clear();
    out = ctx.run_ui(egui::RawInput::default(), |ui| assert_eq!(delete_value_ask(ui.ctx(), "IP55", &affected), None));
    out.textures_delta.clear();
    // Found with the mouse (P27): a count over the list said "1 elements" above a line of 2
    // elements; the lines say what is affected, nothing counts them otherwise.
    let shown: Vec<String> = out.shapes.iter().filter_map(|c| if let egui::epaint::Shape::Text(t) = &c.shape { Some(t.galley.text().to_string()) } else { None }).collect();
    assert!(affected.iter().all(|a| shown.iter().any(|t| t.contains(a.as_str()))), "{shown:?}");
    assert!(!shown.iter().any(|t| t.starts_with("Affected")), "{shown:?}");
}

#[test]
fn deleting_a_symbol_parts_name_lists_them_and_asks_first() {
    // Upstream #1370 (#2672) in the library of the family editor: a symbol no part names goes at
    // once; one parts name is deleted only after a question that lists them.
    use openecraft_core::parts::{FunctionTemplate, Part};
    let mut prj = Project::default();
    prj.symbols.push(UserSymbol { key: "user:a".into(), name: "Pump".into(), ..Default::default() });
    let ctx = egui::Context::default();
    let frame = |prj: &Project, clicked: bool| {
        let mut deleted = false;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| deleted = value_delete::delete_symbol(ui, prj, ("user:a", "Pump"), clicked));
        out.textures_delta.clear();
        let texts: Vec<String> = out.shapes.iter().filter_map(|c| if let egui::epaint::Shape::Text(t) = &c.shape { Some(t.galley.text().to_string()) } else { None }).collect();
        (deleted, texts)
    };
    assert!(frame(&prj, true).0, "no part names it");
    for n in 1..=12 {
        prj.parts.push(Part { number: format!("T.{n}"), functions: vec![FunctionTemplate { symbol: "user:a".into(), ..Default::default() }], ..Default::default() });
    }
    assert!(!frame(&prj, true).0, "asked first");
    let (deleted, texts) = frame(&prj, false);
    assert!(!deleted);
    for text in ["T.1: Function 1", "T.10: Function 1", "and 2 more parts"] {
        assert!(texts.iter().any(|t| t == text), "{text} in {texts:?}");
    }
    assert!(!texts.iter().any(|t| t.starts_with("T.11")), "{texts:?}");
}

#[test]
fn a_built_in_family_shows_and_resets_the_number_of_pieces_a_body_is_there_from() {
    // O30: a family that keeps rules (a built-in one) stores "Show from" as a rule on
    // "visible"; the field must read it from there and 1 must take it away again.
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    let k = "socket.schuko";
    se.doc = Doc::Family(k.into());
    let i = bodies::layered(&prj, k).iter().position(|b| openecraft_core::families::rules::view(&prj, k, b).when.is_empty()).unwrap();
    for n in [2, 3, 1] {
        let mut list = bodies::layered(&prj, k);
        pieces_from::set(&prj, k, &mut list[i], n);
        let mut own = families::editable(families::get(&prj, k).unwrap());
        families::put_bodies(&prj, &mut own, list);
        apply(&mut prj, &mut se, Edit::Family(Box::new(own))).unwrap();
        assert_eq!(pieces_from::shown(&prj, k, &families::bodies_of(&prj, k)[i]), n);
    }
}

#[test]
fn a_body_of_its_own_without_a_group_shows_the_number_of_pieces_it_is_there_from() {
    // O30 found with the mouse: a new body is in no group, so its condition is stored as rules
    // on "visible"; they must be read back as "from n pieces on".
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    let k = "socket.schuko";
    se.doc = Doc::Family(k.into());
    let mut list = bodies::layered(&prj, k);
    list.push(openecraft_parts::bodies::Body { id: "new".into(), ..openecraft_parts::bodies::Body::new(openecraft_parts::bodies::Shape::Box { size: [10.0; 3] }) });
    let i = list.len() - 1;
    for n in [2, 1, 3] {
        pieces_from::set(&prj, k, &mut list[i], n);
        let mut own = families::editable(families::get(&prj, k).unwrap());
        families::put_bodies(&prj, &mut own, list);
        apply(&mut prj, &mut se, Edit::Family(Box::new(own))).unwrap();
        list = bodies::layered(&prj, k);
        assert_eq!(pieces_from::shown(&prj, k, &list[i]), n);
        assert_eq!(list[i].group, "");
    }
}

#[test]
fn the_condition_beside_show_from_leaves_out_what_that_row_shows() {
    // R63.3: under "Show from 2 pieces" stood "Visible when count >= 2" again.
    let when = vec!["count>=2".to_string(), "usb".to_string()];
    assert_eq!(pieces_from::besides(&when, 4), vec!["usb".to_string()]);
    assert_eq!(pieces_from::besides(&["count >= 3".to_string()], 4), Vec::<String>::new());
    // A family of one piece has no row "Show from": the term stays.
    assert_eq!(pieces_from::besides(&when, 1), when);
}
