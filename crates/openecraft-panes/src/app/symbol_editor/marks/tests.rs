use super::*;

/// What is drawn: each line with its colour.
#[derive(Default)]
struct Lines(Vec<(P, P, Ink)>, Vec<Ink>, Vec<Vec<P>>);

impl Draw for Lines {
    fn view(&self) -> Option<(R, f32)> {
        // One pixel a millimetre: a dash is 6 mm long.
        Some((R::from_points(p(0.0, 0.0), p(100.0, 100.0)), 1.0))
    }
    fn line(&mut self, a: P, b: P, _: f32, ink: Ink, _: bool) {
        self.0.push((a, b, ink));
    }
    fn poly(&mut self, pts: &[P], _: bool, _: f32, ink: Ink, _: bool) {
        self.1.push(ink);
        self.2.push(pts.to_vec());
    }
    fn circle(&mut self, _: P, _: f32, _: f32, ink: Ink, _: bool) {
        self.1.push(ink);
    }
    fn text(&mut self, _: P, _: &str, _: f32, _: Anchor, _: VAnchor, ink: Ink) {
        self.1.push(ink);
    }
}

#[test]
fn what_is_hidden_is_grey_and_what_a_value_changes_green_without_stripes() {
    // Concept v2 F1, F2: no stripes; review R58.4: grey with light lines, green for changed.
    for (mark, colour) in [(Mark::Hidden, openecraft_ui::style::mark::GREY_LINE), (Mark::Changed, CHANGED)] {
        let mut l = Lines::default();
        let mut d = PatternDraw { inner: &mut l, mark };
        d.line(p(0.0, 0.0), p(30.0, 0.0), 0.25, Ink::Line, false);
        d.text(p(0.0, 0.0), "L", 2.0, Anchor::Left, VAnchor::Middle, Ink::Text);
        assert_eq!(l.0, vec![(p(0.0, 0.0), p(30.0, 0.0), Ink::Color(colour))]);
        assert_eq!(l.1, [Ink::Color(colour)]);
    }
    assert_ne!(MODE, CHANGED);
}

#[test]
fn the_further_pieces_are_dashed_also_along_a_curve_of_short_pieces() {
    let pts: Vec<P> = (0..=30).map(|i| p(i as f32, 0.0)).collect();
    let mut l = Lines::default();
    PatternDraw { inner: &mut l, mark: Mark::Repeated }.poly(&pts, false, 0.25, Ink::Line, false);
    let drawn: f32 = l.2.iter().map(|run| run.last().unwrap().x - run[0].x).chain(l.0.iter().map(|(a, b, _)| b.x - a.x)).sum();
    assert!((drawn - 18.0).abs() < 1e-3, "drawn {drawn}");
}

#[test]
fn a_marked_curve_of_pieces_shorter_than_a_pixel_is_drawn_as_one_polyline() {
    // A flattened curve: each piece alone would be dropped by the screen (the straight parts of
    // the actuator of the switch were gone when it was orange).
    let pts: Vec<P> = (0..=16).map(|i| p(i as f32 * 0.05, 0.0)).collect();
    for mark in [Mark::Elsewhere, Mark::Changed, Mark::Taken, Mark::Hidden] {
        let mut l = Lines::default();
        PatternDraw { inner: &mut l, mark }.poly(&pts, false, 0.25, Ink::Line, false);
        assert!(l.0.is_empty());
        assert_eq!(l.2, vec![pts.clone()]);
    }
    // Dashed: every dash is one polyline, however short the pieces it is made of.
    let pts: Vec<P> = (0..=240).map(|i| p(i as f32 * 0.05, 0.0)).collect();
    let mut l = Lines::default();
    PatternDraw { inner: &mut l, mark: Mark::Repeated }.poly(&pts, false, 0.25, Ink::Line, false);
    assert!(l.0.is_empty());
    assert_eq!(l.2.len(), 1);
    assert!((l.2[0].last().unwrap().x - 6.0).abs() < 1e-3);
}

#[test]
fn the_marks_of_a_model_are_plain_colours_and_no_colour_of_a_body_is_taken_for_one() {
    for m in Mark::ALL {
        assert_ne!(free_colour(m.key()), m.key());
    }
    assert_eq!(free_colour([10, 20, 30]), [10, 20, 30]);
    let body = openecraft_parts::bodies::Body { color: Mark::Changed.key(), ..openecraft_parts::bodies::Body::new(openecraft_parts::bodies::Shape::Box { size: [24.0, 24.0, 24.0] }) };
    let mut mesh = openecraft_parts::bodies::mesh(&[body], &openecraft_parts::bodies::Values::new());
    striped(&mut mesh);
    assert!(mesh.colors.iter().all(|c| *c == CHANGED));
    assert_eq!(used_in_mesh(&mesh), vec![Mark::Changed]);
}

#[test]
fn the_grey_marks_are_dark_faces_with_light_lines_the_same_in_2d_and_3d() {
    // Review R58.4: "das Grau ist mir zu schwach. bitte so wie es doch schon mit dem Dunkelgrau
    // war, nur eben helle Kanten" – dark faces, light lines and edges; a change stays green.
    for m in [Mark::Repeated, Mark::Hidden] {
        assert!(m.line().iter().zip(m.fill()).all(|(l, f)| *l >= f.saturating_add(70)), "{m:?}");
        assert!(m.fill().iter().all(|f| *f < 110), "dark: {m:?}");
        assert_eq!(openecraft_ui::style::mark::contour(m.fill()), m.line(), "2D lines = 3D edges");
    }
    assert_eq!(Mark::Changed.fill(), Mark::Changed.line());
    let body = openecraft_parts::bodies::Body { color: Mark::Repeated.key(), ..openecraft_parts::bodies::Body::new(openecraft_parts::bodies::Shape::Box { size: [24.0, 24.0, 24.0] }) };
    let mut mesh = openecraft_parts::bodies::mesh(&[body], &openecraft_parts::bodies::Values::new());
    striped(&mut mesh);
    assert!(mesh.colors.iter().all(|c| *c == Mark::Repeated.fill()));
    assert_eq!(used_in_mesh(&mesh), vec![Mark::Repeated]);
    // No colour of a body is taken for a grey face.
    for m in Mark::ALL {
        assert_ne!(free_colour(m.fill()), m.fill(), "{m:?}");
    }
}

#[test]
fn the_context_of_a_drawing_is_drawn_after_the_rule_of_its_states() {
    // Review R58.12 (B19): the further pieces grey and dashed, the own elements as they are;
    // review R60.3: what the variant shown inherits blue, "taken over"; the legend names only the
    // marks used.
    let line = |x: f32| Prim::Line { a: p(x, 0.0), b: p(x + 30.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    let under = vec![line(0.0), line(40.0), line(80.0)];
    let mut l = Lines::default();
    let used = under_drawn(&mut l, &under, &states_of(&[(1, State::Inherited), (1, State::Further), (1, State::Own)]), &SymbolInst::default());
    assert_eq!(used, [Mark::Taken, Mark::Repeated]);
    let ink_at = |x: f32| l.0.iter().filter(|(a, _, _)| a.x >= x && a.x < x + 30.0).map(|(_, _, i)| *i).collect::<Vec<_>>();
    assert!(ink_at(40.0).iter().all(|i| *i == Ink::Color(Mark::Repeated.line())) && ink_at(40.0).len() > 1, "dashed");
    assert!(ink_at(0.0).iter().all(|i| *i == Ink::Color(openecraft_ui::style::mark::TAKEN)), "inherited blue");
    assert!(ink_at(80.0).iter().all(|i| *i == Ink::Line), "own as it is");
    assert_eq!(under_drawn(&mut Lines::default(), &under, &[], &SymbolInst::default()), [Mark::Taken], "without a state: inherited");
}

#[test]
fn every_colour_of_the_rule_can_be_switched_off() {
    // Review R58.15 (R35.4, R36.2, R36.8): changes and further pieces each by their switch, the
    // same on the drawing area, the cards and the further views; what is hidden stays grey.
    use crate::app::symbol_editor::family::Preview;
    let all = [State::Own, State::Inherited, State::Changed, State::Further, State::Hidden];
    let on = Preview::default();
    assert_eq!(switched(&all, on), all);
    assert_eq!(switched(&all, Preview { derived: false, ..on }), [State::Own, State::Inherited, State::Own, State::Further, State::Hidden]);
    assert_eq!(switched(&all, Preview { repeated: false, ..on }), [State::Own, State::Inherited, State::Changed, State::Own, State::Hidden]);
    // Review R60.3: blue, too, has its switch.
    assert_eq!(switched(&all, Preview { inherited: false, ..on }), [State::Own, State::Own, State::Changed, State::Further, State::Hidden]);
}

#[test]
fn result_shows_only_what_applies_and_gives_the_switches_back() {
    // A-R54.V.3 (rollback check of test version 4 (3)): Result shows the context, no marks and
    // nothing pale; off, the switches are as before; a switch changed meanwhile ends it.
    let mut se = crate::app::symbol_editor::SymbolEditor::default();
    se.canvas.context = false;
    se.expert.faded = true;
    assert!(!result_shown(&se));
    switch_result(&mut se);
    assert!(result_shown(&se));
    assert!(se.canvas.context && !se.preview.derived && !se.preview.repeated && !se.expert.faded && !se.preview.inherited);
    switch_result(&mut se);
    assert!(!result_shown(&se));
    assert!(!se.canvas.context && se.preview.derived && se.preview.repeated && se.expert.faded && se.preview.inherited, "as before");
    switch_result(&mut se);
    se.preview.derived = true;
    assert!(!result_shown(&se), "a mark switched on again ends Result");
    switch_result(&mut se);
    assert!(result_shown(&se) && !se.preview.derived);
}

#[test]
fn the_display_can_stop_following_the_editing_and_keeps_the_variant_shown() {
    // A-R54.V.2 (rollback check of test version 4 (4)): off, the variant shown now stays shown,
    // a message says so; on again, what is edited is shown.
    let ctx = egui::Context::default();
    let mut se = crate::app::symbol_editor::SymbolEditor { look: "wall".into(), ..Default::default() };
    assert!(se.canvas.follows);
    switch_follows(&ctx, &mut se);
    assert!(!se.canvas.follows);
    assert_eq!(se.canvas.shown_variant, "wall");
    switch_follows(&ctx, &mut se);
    assert!(se.canvas.follows);
}

#[test]
fn a_card_shows_no_green_with_mark_changes_off() {
    // R58.15: the switch holds for the cards as for the drawing area and the further views.
    let line = |x: f32| Prim::Line { a: p(x, 0.0), b: p(x, 1.0), dashed: Default::default(), color: None, width: 0.0 };
    use crate::app::symbol_editor::family::Preview;
    let (mut ghost, mut own, mut changed) = (vec![line(2.0)], vec![line(0.0)], vec![line(1.0)]);
    card_changes(&mut ghost, &mut own, &mut changed, Preview::default());
    assert_eq!((ghost.len(), own.len(), changed.len()), (1, 1, 1), "on: green stays green, blue blue");
    card_changes(&mut ghost, &mut own, &mut changed, Preview { derived: false, ..Preview::default() });
    assert_eq!((ghost.len(), own.len(), changed.len()), (1, 2, 0), "off: drawn as it is, nothing lost");
    card_changes(&mut ghost, &mut own, &mut changed, Preview { inherited: false, ..Preview::default() });
    assert_eq!((ghost.len(), own.len()), (0, 3), "R60.3: blue off too");
}

#[test]
fn the_legend_and_the_drawing_read_one_table_and_inherited_is_blue() {
    // Review R60.3 (user's decision): what is inherited is blue again, "taken over", as the legend
    // says; the legend, 2D and 3D read the one table (B19.7).
    use openecraft_ui::style::mark;
    assert_eq!(mark::look(State::Inherited).line, Some(mark::TAKEN));
    assert_eq!(mark::look(State::Inherited).fill, Some(mark::TAKEN));
    assert_eq!(mark_of(State::Inherited), Some(Mark::Taken));
    assert_eq!(mark_of(State::Own), None);
    for m in Mark::ALL {
        let l = mark::look(m.state());
        assert_eq!((Some(m.line()), Some(m.fill())), (l.line, l.fill), "{m:?}: legend = drawing");
        assert_eq!(mark_of(m.state()), Some(m));
    }
    // 3D: a body inherited by a variant gets the key of the mark, drawn in its fill.
    let body = openecraft_parts::bodies::Body { color: Mark::Taken.key(), ..openecraft_parts::bodies::Body::new(openecraft_parts::bodies::Shape::Box { size: [10.0, 10.0, 10.0] }) };
    let mut mesh = openecraft_parts::bodies::mesh(&[body], &openecraft_parts::bodies::Values::new());
    striped(&mut mesh);
    assert!(mesh.colors.iter().all(|c| *c == mark::TAKEN));
    assert_eq!(used_in_mesh(&mesh), vec![Mark::Taken]);
}

#[test]
fn what_is_chosen_is_magenta_in_2d_and_3d() {
    // B19.4 (abgleich P22: 2D magenta, 3D orange): one colour of what is chosen, the highlight
    // of the drawings, for the bodies and the connection points of the model too.
    let [r, g, b] = openecraft_ui::style::mark::CHOSEN;
    assert_eq!(crate::app::symbol_editor::family::bodies::CHOSEN, [r, g, b]);
    assert_eq!(openecraft_canvas::panel_ui::mesh_view::CHOSEN_RING, egui::Color32::from_rgb(r, g, b));
}

#[test]
fn the_name_of_a_connection_point_is_in_the_colour_of_texts_whatever_its_mark() {
    // Review R38.18, B19.5 (mouse test P22b): the ring of an inherited connection point is
    // blue, its name stays in the colour of texts.
    let under = openecraft_core::symbols::layers::pin_ring(p(10.0, 10.0), "PE");
    let mut l = Lines::default();
    under_drawn(&mut l, &under, &[State::Inherited, State::Inherited], &SymbolInst::default());
    assert_eq!(l.1, [Ink::Color(openecraft_ui::style::mark::TAKEN), Ink::Text], "the ring blue, the name as a text");
    let text = Prim::Text { pos: p(11.0, 9.1), text: "USB".into(), size: 1.6, anchor: Anchor::Left, angle: None, color: None, valign: Default::default(), width_factor: 1.0 };
    let mut l = Lines::default();
    under_drawn(&mut l, &[text], &[State::Inherited], &SymbolInst::default());
    assert_eq!(l.1, [Ink::Color(openecraft_ui::style::mark::TAKEN)], "another text keeps the mark");
}

#[test]
fn what_is_chosen_is_magenta_in_2d_as_in_3d() {
    // B19.4 (mouse test P22b): the drawing area of 2D drew what is chosen in the orange of the
    // page editor.
    for dark in [false, true] {
        assert_eq!(palette(dark).selected, ink(openecraft_ui::style::mark::CHOSEN));
    }
}

#[test]
fn every_view_of_the_symbol_editor_has_the_background_of_the_design() {
    // R63.1: the plan symbol stood on the white sheet of the pages in the dark design, the 3D
    // view beside it was dark. The sheet chosen for the pages changes nothing here.
    use openecraft_canvas::env::{set_sheet, sheet, Sheet};
    let before = sheet();
    for s in Sheet::ALL {
        set_sheet(s);
        for dark in [false, true] {
            let pal = palette(dark);
            assert_eq!(pal.paper, openecraft_canvas::panel_ui::mesh_view::background(dark), "{s:?} dark {dark}");
            assert_eq!(pal.dark, dark, "the lines are seen on the ground of the design");
        }
    }
    set_sheet(before);
}

#[test]
fn the_switches_of_the_display_are_small_icons_at_the_drawing_area() {
    // B12.8, B15.3 (decision 25.12.2026): Show context, Show mounting, Fill in variables (R61.3),
    // Place without the rules (B13.7), Result, Display follows editing and Further views are
    // icons at the drawing area, the same in 2D and 3D; a click switches them. R61.2: one that
    // cannot do anything there is not shown.
    use super::super::SymbolEditor;
    let mut se = SymbolEditor { doc: super::super::family::Doc::Family("socket.schuko".into()), ..Default::default() };
    let all = Offer { context: true, mounting: true, unruled: true, filled: true };
    let names: Vec<&str> = canvas_switches(&se, all).iter().map(|(_, s)| s.name).collect();
    assert_eq!(names, ["Show context", "Show mounting", "Fill in variables", "Place without the rules", "Result", "Display follows editing", "Further views"]);
    let offer = Offer { mounting: false, unruled: false, filled: false, ..all };
    let names: Vec<&str> = canvas_switches(&se, offer).iter().map(|(_, s)| s.name).collect();
    assert_eq!(names, ["Show context", "Result", "Display follows editing", "Further views"], "not shown where they cannot act");
    let icons: Vec<_> = canvas_switches(&se, all).iter().map(|(_, s)| s.icon).collect();
    assert!(icons.iter().enumerate().all(|(i, a)| !icons[..i].contains(a)), "each its own icon");
    let ctx = egui::Context::default();
    let before = (se.canvas.context, se.canvas.unruled, se.preview_window, se.preview.filled);
    for t in [Toggle::Context, Toggle::Unruled, Toggle::FurtherViews, Toggle::Filled] {
        toggle(&ctx, &mut se, t);
    }
    assert_eq!((se.canvas.context, se.canvas.unruled, se.preview_window, se.preview.filled), (!before.0, !before.1, !before.2, !before.3), "Fill in variables is the setting of the further views");
    toggle(&ctx, &mut se, Toggle::Result);
    assert!(result_shown(&se) && canvas_switches(&se, all)[4].1.on);
    toggle(&ctx, &mut se, Toggle::Result);
    assert!(!result_shown(&se));
}

#[test]
fn a_colour_is_switched_at_its_line_of_the_legend_which_stays_while_it_is_off() {
    // Decision 25.12.2026: the colours (Mark changes, Mark inherited, Mark repeated, Show pale) at
    // their line of the legend; a colour switched off keeps its line, to be switched on again.
    use super::super::SymbolEditor;
    let mut se = SymbolEditor::default();
    assert_eq!(legend_rows(&se, &[Mark::Changed], false), [Mark::Changed]);
    for m in [Mark::Changed, Mark::Taken, Mark::Repeated] {
        assert!(mark_on(&se, m));
        switch_mark(&mut se, m);
        assert!(!mark_on(&se, m), "{m:?}");
    }
    assert!(!se.preview.derived && !se.preview.inherited && !se.preview.repeated);
    assert_eq!(legend_rows(&se, &[], false), [Mark::Changed, Mark::Taken, Mark::Repeated], "off, their lines stay");
    // What is hidden: a line only where the values hide something.
    assert!(!se.expert.faded);
    assert!(!legend_rows(&se, &[], false).contains(&Mark::Hidden));
    assert!(legend_rows(&se, &[], true).contains(&Mark::Hidden));
    switch_mark(&mut se, Mark::Hidden);
    assert!(se.expert.faded && mark_on(&se, Mark::Hidden));
}

#[test]
fn the_legend_stands_in_the_lower_left_corner_of_the_drawing_area() {
    // Review R61.4: one place in 2D and 3D, inside the drawing area at its lower left.
    let area = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(600.0, 400.0));
    let rects = legend_rects(area, &[80.0, 120.0, 60.0], 18.0);
    assert_eq!(rects.len(), 3);
    assert!(rects.iter().all(|r| area.contains_rect(*r) && r.left() == area.left() + 8.0));
    assert_eq!(rects[2].bottom(), area.bottom() - 8.0);
    assert!(rects.windows(2).all(|w| w[0].bottom() == w[1].top()), "one under the other");
}

#[test]
fn what_is_hidden_in_another_variant_has_a_line_of_the_legend_with_its_switch() {
    // Review R61.8: what is drawn here and hidden in another variant or value is marked on the
    // drawing area after the legend (orange, the one table), its line switches it as the others.
    use super::super::SymbolEditor;
    use openecraft_ui::style::mark;
    assert_eq!(mark_of(State::Elsewhere), Some(Mark::Elsewhere));
    assert_eq!(mark::look(State::Elsewhere).line, Some(mark::ELSEWHERE));
    for m in Mark::ALL.into_iter().filter(|m| *m != Mark::Elsewhere) {
        assert_ne!(m.fill(), Mark::Elsewhere.fill(), "{m:?}");
        assert_ne!(m.key(), Mark::Elsewhere.key(), "{m:?}");
    }
    let mut se = SymbolEditor::default();
    assert!(mark_on(&se, Mark::Elsewhere), "on at first");
    assert!(!canvas_marks_2d(&se).contains(&Mark::Elsewhere), "a line only where something is hidden elsewhere");
    se.elsewhere_2d = vec![0];
    assert!(canvas_marks_2d(&se).contains(&Mark::Elsewhere));
    switch_mark(&mut se, Mark::Elsewhere);
    assert!(!se.preview.elsewhere && legend_rows(&se, &[], false).contains(&Mark::Elsewhere), "off, its line stays");
    assert_eq!(switched(&[State::Elsewhere], se.preview), [State::Own]);
    switch_mark(&mut se, Mark::Elsewhere);
    // Result takes it off as every other colour and gives it back.
    switch_result(&mut se);
    assert!(result_shown(&se) && !se.preview.elsewhere);
    switch_result(&mut se);
    assert!(se.preview.elsewhere);
}

#[test]
fn an_own_element_hidden_in_another_variant_is_orange_unless_it_is_changed() {
    // Review R61.8: the 2D drawing area marks an element of the layer edited that another variant
    // or value hides, as 3D does; green wins.
    assert_eq!(own_state(false, false), State::Own);
    assert_eq!(own_state(false, true), State::Elsewhere);
    assert_eq!(own_state(true, true), State::Changed);
}
