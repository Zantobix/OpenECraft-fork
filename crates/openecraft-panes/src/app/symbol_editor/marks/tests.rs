use super::*;

/// What is drawn: each line with its colour.
#[derive(Default)]
struct Lines(Vec<(P, P, Ink)>, Vec<Ink>);

impl Draw for Lines {
    fn view(&self) -> Option<(R, f32)> {
        // One pixel a millimetre: a dash is 6 mm long.
        Some((R::from_points(p(0.0, 0.0), p(100.0, 100.0)), 1.0))
    }
    fn line(&mut self, a: P, b: P, _: f32, ink: Ink, _: bool) {
        self.0.push((a, b, ink));
    }
    fn poly(&mut self, _: &[P], _: bool, _: f32, ink: Ink, _: bool) {
        self.1.push(ink);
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
    let drawn: f32 = l.0.iter().map(|(a, b, _)| b.x - a.x).sum();
    assert!((drawn - 18.0).abs() < 1e-3, "drawn {drawn}");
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
    // Review R58.12 (B19): what the variant shown inherits is drawn as it is, the further
    // pieces grey and dashed, the own elements as they are; the legend names only the marks used.
    let line = |x: f32| Prim::Line { a: p(x, 0.0), b: p(x + 30.0, 0.0), dashed: false };
    let under = vec![line(0.0), line(40.0), line(80.0)];
    let mut l = Lines::default();
    let used = under_drawn(&mut l, &under, &states_of(&[(1, State::Inherited), (1, State::Further), (1, State::Own)]), &SymbolInst::default());
    assert_eq!(used, [Mark::Repeated]);
    let ink_at = |x: f32| l.0.iter().filter(|(a, _, _)| a.x >= x && a.x < x + 30.0).map(|(_, _, i)| *i).collect::<Vec<_>>();
    assert!(ink_at(40.0).iter().all(|i| *i == Ink::Color(Mark::Repeated.line())) && ink_at(40.0).len() > 1, "dashed");
    assert!(ink_at(0.0).iter().chain(&ink_at(80.0)).all(|i| *i == Ink::Line), "as it is");
    assert_eq!(under_drawn(&mut Lines::default(), &under, &[], &SymbolInst::default()), [], "inherited: no mark");
}

#[test]
fn every_colour_of_the_rule_can_be_switched_off() {
    // Review R58.15 (R35.4, R36.2, R36.8): changes and further pieces each by their switch, the
    // same on the drawing area, the cards and the further views; what is hidden stays grey.
    let all = [State::Own, State::Inherited, State::Changed, State::Further, State::Hidden];
    assert_eq!(switched(&all, (true, true)), all);
    assert_eq!(switched(&all, (false, true)), [State::Own, State::Inherited, State::Own, State::Further, State::Hidden]);
    assert_eq!(switched(&all, (true, false)), [State::Own, State::Inherited, State::Changed, State::Inherited, State::Hidden]);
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
    assert!(se.canvas.context && !se.preview.derived && !se.preview.repeated && !se.expert.faded);
    switch_result(&mut se);
    assert!(!result_shown(&se));
    assert!(!se.canvas.context && se.preview.derived && se.preview.repeated && se.expert.faded, "as before");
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
    let line = |x: f32| Prim::Line { a: p(x, 0.0), b: p(x, 1.0), dashed: false };
    let (mut own, mut changed) = (vec![line(0.0)], vec![line(1.0)]);
    card_changes(&mut own, &mut changed, true);
    assert_eq!((own.len(), changed.len()), (1, 1), "on: green stays green");
    card_changes(&mut own, &mut changed, false);
    assert_eq!((own.len(), changed.len()), (2, 0), "off: drawn as it is, nothing lost");
}
