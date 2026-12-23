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
fn what_is_not_of_the_layer_is_grey_and_what_a_value_changes_green_without_stripes() {
    // Concept v2 F1, F2: no stripes; grey for the context, green for changed.
    for (mark, colour) in [(Mark::Inherited, GREY), (Mark::Changed, CHANGED)] {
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
fn the_faces_of_the_further_pieces_are_pale_so_that_their_edges_are_seen() {
    // Review R56.7: a further piece drawn in the mid grey of its lines hid the grey edge
    // lines around it; its faces, as the filled shapes of 2D, are pale, a change stays green.
    for m in [Mark::Repeated, Mark::Inherited] {
        assert!(m.fill().iter().zip(m.accent()).all(|(f, a)| *f >= a.saturating_add(60)), "{m:?}");
    }
    assert_eq!(Mark::Changed.fill(), Mark::Changed.accent());
    let body = openecraft_parts::bodies::Body { color: Mark::Repeated.key(), ..openecraft_parts::bodies::Body::new(openecraft_parts::bodies::Shape::Box { size: [24.0, 24.0, 24.0] }) };
    let mut mesh = openecraft_parts::bodies::mesh(&[body], &openecraft_parts::bodies::Values::new());
    striped(&mut mesh);
    assert!(mesh.colors.iter().all(|c| *c == Mark::Repeated.fill()));
    assert_eq!(used_in_mesh(&mesh), vec![Mark::Repeated]);
}

#[test]
fn the_further_pieces_have_the_lighter_contour_in_2d_as_in_3d() {
    // Review R57.2: the lines of the further pieces in 2D are the contour of their faces in 3D.
    let mut l = Lines::default();
    PatternDraw { inner: &mut l, mark: Mark::Repeated }.line(p(0.0, 0.0), p(30.0, 0.0), 0.25, Ink::Line, false);
    let contour = openecraft_ui::style::mark::contour(Mark::Repeated.fill());
    assert!(!l.0.is_empty() && l.0.iter().all(|(_, _, ink)| *ink == Ink::Color(contour)));
    assert_eq!(Mark::Repeated.line(), contour);
    assert!(contour.iter().zip(openecraft_ui::style::mark::EDGE).all(|(c, e)| *c > e + 20));
    // No colour of a body is taken for a pale face.
    for m in Mark::ALL {
        assert_ne!(free_colour(m.fill()), m.fill(), "{m:?}");
    }
}

#[test]
fn the_further_pieces_under_the_drawing_are_drawn_as_further_pieces_not_as_taken_over() {
    // Driftprüfung P16 (B19): on the 2D drawing area the further pieces were grey as "not of
    // this layer" while the legend said "further pieces" and 3D drew them pale.
    let line = |x: f32| Prim::Line { a: p(x, 0.0), b: p(x + 30.0, 0.0), dashed: false };
    let under = vec![line(0.0), line(40.0), line(80.0)];
    let mut l = Lines::default();
    let used = under_drawn(&mut l, &under, 3, 1..2, &SymbolInst::default());
    assert_eq!(used, [Mark::Inherited, Mark::Repeated]);
    let ink_at = |x: f32| l.0.iter().filter(|(a, _, _)| a.x >= x && a.x < x + 30.0).map(|(_, _, i)| *i).collect::<Vec<_>>();
    assert!(ink_at(40.0).iter().all(|i| *i == Ink::Color(Mark::Repeated.line())) && !ink_at(40.0).is_empty());
    assert!(ink_at(0.0).iter().chain(&ink_at(80.0)).all(|i| *i == Ink::Color(GREY)));
    // Without further pieces only the context is named.
    assert_eq!(under_drawn(&mut Lines::default(), &under, 3, 0..0, &SymbolInst::default()), [Mark::Inherited]);
}
