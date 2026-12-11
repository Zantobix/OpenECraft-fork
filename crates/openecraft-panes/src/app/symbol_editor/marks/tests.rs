use super::*;

/// What is drawn: each line with its colour.
#[derive(Default)]
struct Lines(Vec<(P, P, Ink)>, Vec<Ink>);

impl Draw for Lines {
    fn view(&self) -> Option<(R, f32)> {
        // One pixel a millimetre: a piece of a pattern is 6 mm long.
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
fn a_line_taken_over_is_grey_and_yellow_in_turn() {
    // Review R38.14, R38.17: no plain colour, a pattern no element can have itself.
    let mut l = Lines::default();
    let mut d = PatternDraw { inner: &mut l, mark: Mark::Inherited };
    d.line(p(0.0, 0.0), p(30.0, 0.0), 0.25, Ink::Line, false);
    d.text(p(0.0, 0.0), "L", 2.0, Anchor::Left, VAnchor::Middle, Ink::Text);
    let inks: Vec<Ink> = l.0.iter().map(|(_, _, i)| *i).collect();
    assert_eq!(inks.len(), 5);
    assert_eq!(inks, [0, 1, 0, 1, 0].map(|k| Ink::Color(if k == 0 { Mark::Inherited.accent() } else { GREY })));
    // The pieces follow on without a gap.
    assert!(l.0.windows(2).all(|w| w[0].1 == w[1].0));
    assert_eq!(l.1, [Ink::Color(GREY)]);
}

#[test]
fn a_line_changed_by_the_value_is_grey_hatched_in_violet() {
    let mut l = Lines::default();
    let mut d = PatternDraw { inner: &mut l, mark: Mark::Changed };
    d.line(p(0.0, 0.0), p(30.0, 0.0), 0.25, Ink::Line, false);
    assert_eq!(l.0[0], (p(0.0, 0.0), p(30.0, 0.0), Ink::Color(GREY)));
    let strokes: Vec<_> = l.0[1..].to_vec();
    assert_eq!(strokes.len(), 5);
    // Slanted across the line.
    assert!(strokes.iter().all(|(a, b, ink)| *ink == Ink::Color(Mark::Changed.accent()) && (b.y - a.y).abs() > 1.0 && (b.x - a.x).abs() > 1.0));
}

#[test]
fn the_marks_of_a_model_are_stripes_and_no_colour_of_a_body_is_taken_for_one() {
    for m in Mark::ALL {
        assert_ne!(free_colour(m.key()), m.key());
        assert!(Mark::ALL.iter().all(|x| x.key() != m.accent() && x.key() != GREY));
    }
    assert_eq!(free_colour([10, 20, 30]), [10, 20, 30]);
    // A box of 24 mm marked as taken over: grey and yellow, none of the colour of the mark.
    let body = openecraft_parts::bodies::Body { color: Mark::Inherited.key(), ..openecraft_parts::bodies::Body::new(openecraft_parts::bodies::Shape::Box { size: [24.0, 24.0, 24.0] }) };
    let mut mesh = openecraft_parts::bodies::mesh(&[body], &openecraft_parts::bodies::Values::new());
    striped(&mut mesh);
    assert!(mesh.colors.contains(&Mark::Inherited.accent()) && mesh.colors.contains(&GREY));
    assert!(!mesh.colors.contains(&Mark::Inherited.key()));
}

#[test]
fn a_curve_of_short_pieces_keeps_its_pattern() {
    // Review R38.17: an arc is drawn as many short lines, each shorter than a piece of the
    // pattern; it was yellow all along, as every line started the pattern anew.
    let pts: Vec<P> = (0..=30).map(|i| p(i as f32, 0.0)).collect();
    let mut l = Lines::default();
    PatternDraw { inner: &mut l, mark: Mark::Inherited }.poly(&pts, false, 0.25, Ink::Line, false);
    let grey: f32 = l.0.iter().filter(|(_, _, i)| *i == Ink::Color(GREY)).map(|(a, b, _)| b.x - a.x).sum();
    assert!((grey - 12.0).abs() < 1e-3, "grey {grey}");
    let mut l = Lines::default();
    PatternDraw { inner: &mut l, mark: Mark::Changed }.poly(&pts, false, 0.25, Ink::Line, false);
    let strokes = l.0.iter().filter(|(_, _, i)| *i == Ink::Color(Mark::Changed.accent())).count();
    assert_eq!(strokes, 5);
}
