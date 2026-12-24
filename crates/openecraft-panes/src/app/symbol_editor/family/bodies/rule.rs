//! What a body is to the variant shown and how it is drawn after the rule of the symbol editor
//! (building block B19, reviews R58.12, R58.15), and what deleting it does there (R58.16).
use super::*;

/// What body `b` is to the variant shown while row `row` is edited (B19).
pub fn body_state(b: &Body, row: &Row) -> marks::State {
    [(changed_body(b, row), marks::State::Changed), (own_body(b, row), marks::State::Own)].into_iter().find(|(c, _)| *c).map_or(marks::State::Inherited, |(_, s)| s)
}

/// Body `b` in the colour of `mark` (its changes of colour left out; those of its place
/// and size stay, review R39.9).
pub(super) fn marked_as(b: &mut Body, mark: Mark) {
    b.color = mark.key();
    b.changes.iter_mut().for_each(|c| c.color = None);
}

/// `bodies` as a 3D view of row `row` draws them – the same rule on the drawing area and in the
/// preview (B19): with `marks` those the value edited changes green, the others in their own
/// colours, inherited too (review R58.12); the one `chosen` in [`CHOSEN`]. No colour of a body is
/// taken for a mark ([`free_colour`]).
pub fn tinted(bodies: &[Body], row: &Row, chosen: Option<usize>, marks: bool) -> Vec<Body> {
    bodies
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let mut b = b.clone();
            b.color = free_colour(b.color);
            b.changes.iter_mut().for_each(|c| c.color = c.color.map(free_colour));
            if Some(i) == chosen {
                b.color = CHOSEN;
                b.changes.iter_mut().for_each(|c| c.color = None);
            } else if let Some(mark) = marks::mark_of(body_state(&b, row)).filter(|_| marks) {
                marked_as(&mut b, mark); // B19, review R58.12: inherited as it is, changed green
            }
            b
        })
        .collect()
}

/// The value or variant a body taken over is hidden with when it is deleted while row `row`
/// is edited (reviews R47.14, R58.16: one rule for every value and variant; a number has none).
pub fn hiding_value(row: &Row) -> Option<&str> {
    match row {
        Row::Option(v) | Row::Variant(v) if !v.starts_with(lay::COUNT_ABOVE) && v.parse::<u32>().is_err() => Some(v),
        _ => None,
    }
}

impl Shown {
    /// The drawing area with its marks switched as those of the preview (B19, review R58.15).
    pub fn canvas(context: bool) -> Shown {
        Shown::Canvas { context, marks: Preview::default() }
    }

    pub fn expert(faded: bool) -> Shown {
        Shown::Expert { faded, marks: Preview::default() }
    }
}

/// [`repeated_marked`] with the index in `bodies` of the body each one shows; `keep`: the
/// further pieces of a body marked otherwise keep its mark (the drawing area, reviews R41.7,
/// R55.9: taken over wins). The steps are numbers then, as with all bodies together (a step
/// The further pieces of `split` in the colours of their bodies of `list` where the switch
/// *Mark repeated* of `p` is off (review R58.15: every colour of the rule can be switched off).
pub(super) fn switched_copies(split: Vec<(usize, Body)>, list: &[Body], p: Preview) -> Vec<(usize, Body)> {
    split.into_iter().map(|(i, b)| if p.repeated || b.color != Mark::Repeated.key() { (i, b) } else { (i, Body { color: list[i].color, changes: list[i].changes.clone(), ..b }) }).collect()
}
