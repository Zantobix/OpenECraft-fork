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
    assert!(!side_by_side(families::bodies_of(&prj, k)), "the outlets of the socket outlet keep their step of 71 mm");
    apply(&mut prj, &mut se, Edit::SideBySide(true)).unwrap();
    let list = families::bodies_of(&prj, k).to_vec();
    assert!(side_by_side(&list));
    let shown = |prj: &Project, n: &str| bodies::model(prj, k, (n, &[]), (&Row::Base, None, Preview::default(), false)).unwrap().bounds();
    let (lo, hi) = shown(&prj, "2");
    assert!((hi[0] - lo[0] - 160.0).abs() < 0.01, "two frames of 80 mm: {}", hi[0] - lo[0]);
    apply(&mut prj, &mut se, Edit::SideBySide(false)).unwrap();
    assert!(!side_by_side(families::bodies_of(&prj, k)));
    assert!(families::bodies_of(&prj, k).iter().filter(|b| b.stepped()).all(|b| b.step == [80.0, 0.0, 0.0]));
    let (lo2, hi2) = shown(&prj, "2");
    assert_eq!((lo, hi), (lo2, hi2), "nothing moved");
}

#[test]
fn the_wall_stays_when_the_flush_box_is_chosen() {
    // Review R35.13: with the flush box chosen and "Mounted on" switched on, the wall was
    // left out; it stays, with an opening for the box.
    use openecraft_core::parts::reference::Reference;
    assert_eq!(reference_kept(Some(Reference::Wall), true), Some(Reference::FlushBox));
    assert_eq!(reference_kept(Some(Reference::FlushBox), true), Some(Reference::FlushBox));
    assert_eq!(reference_kept(Some(Reference::Wall), false), Some(Reference::Wall));
    assert_eq!(reference_kept(Some(Reference::Rail), true), Some(Reference::Rail));
    assert_eq!(reference_kept(None, true), None);
}

#[test]
fn the_picture_of_each_value_shows_that_value_and_not_the_default() {
    // Review R35.12: the pictures of the values of a parameter are the model with that
    // value, each one different from the default.
    let prj = Project::default();
    let k = "socket.schuko";
    let doc = Doc::Family(k.into());
    let model = |with: &[String]| family_mesh(&prj, &doc, "1", &families::shown_options(&prj, k, with)).unwrap();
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
    // the preview without the derived colour.
    use crate::app::symbol_editor::derived_ink;
    assert_eq!(derived_ink(Preview { derived: false, ..Preview::default() }), (None, Ink::Line));
    assert_eq!(derived_ink(Preview::default()), (Some(Ink::Ghost), Ink::Ghost));
}

#[test]
fn all_previews_set_back_the_combination_before() {
    // Review R36.2: "All previews" keeps what was switched before and sets it back when
    // pressed again; the derived colour is named as what it does (on: blue).
    let mut p = Preview { derived: false, repeated: true, ..Preview::default() };
    p.toggle_all();
    assert!(p.all());
    p.toggle_all();
    assert_eq!((p.derived, p.repeated, p.filled), (false, true, false));
    // All on before: pressed it switches all off.
    let mut p = Preview { derived: true, repeated: true, filled: true, ..Preview::default() };
    p.toggle_all();
    assert_eq!((p.derived, p.repeated, p.filled), (false, false, false));
    assert!(Preview::default().derived, "blue by default");
}

#[test]
fn the_editor_shows_what_is_edited_unless_the_result_is_asked_for() {
    // Review R36.4: the raw view by default; the button shows the result in the editor.
    let p = Preview { repeated: true, filled: true, ..Preview::default() };
    assert_eq!(p.in_editor(false), Preview::RAW);
    assert_eq!(p.in_editor(true), p);
    assert_eq!(derived_ink_of_raw(), (None, Ink::Line));
    let se = SymbolEditor::default();
    assert!(!se.result && !se.moving);
}

fn derived_ink_of_raw() -> (Option<Ink>, Ink) {
    crate::app::symbol_editor::derived_ink(Preview::RAW)
}

#[test]
fn the_tool_move_is_taken_by_its_key_and_left_by_v_or_escape() {
    // Review R36.9: a click only chooses a body; the arrows come with the tool Move.
    assert!(tool_after_key(false, false, true));
    assert!(!tool_after_key(true, true, false));
    assert!(tool_after_key(true, false, false));
    assert!(!tool_after_key(false, false, false));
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
    let el = Prim::Line { a: openecraft_core::geom::p(0.0, 0.0), b: openecraft_core::geom::p(1.0, 0.0), dashed: false };
    let text = Prim::Text { pos: openecraft_core::geom::p(0.0, 0.0), text: "{count}".into(), size: 1.0, anchor: symbols::Anchor::Left, angle: None, color: None, valign: symbols::VAlign::Middle };
    let per = SymbolLayer { key: "count>1".into(), role: LayerRole::Option, prims: vec![el.clone()], repeat: Some(openecraft_core::geom::P { x: 5.0, y: 0.0 }), ..Default::default() };
    let u = UserSymbol { prims: vec![text], layers: vec![per], ..Default::default() };
    let [around, own, copies] = result_prims(&u, &Row::Base, ("3", &[]), false);
    assert_eq!((around.len(), own.len(), copies.len()), (1, 1, 2));
    assert!(matches!(&own[0], Prim::Text { text, .. } if text == "{count}"));
    let [_, own, _] = result_prims(&u, &Row::Base, ("3", &[]), true);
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
fn the_3d_preview_leaves_room_for_the_pictures_of_a_docked_pane() {
    assert_eq!(preview_height(300.0, 1000.0), 210.0);
    assert_eq!(preview_height(300.0, 150.0), 150.0);
    assert_eq!(preview_height(300.0, 20.0), 90.0);
    assert_eq!(preview_height(900.0, 1000.0), 420.0);
}
