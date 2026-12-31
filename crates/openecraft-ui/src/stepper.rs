//! A whole number between a smallest and a largest one with small up and down arrows
//! beside it (review R33.1): the number of outlets of a socket outlet. Dragged it changes
//! slowly (one step for some 40 points), so that it does not jump to the largest one.

/// How much a dragged number changes per point.
pub const DRAG_SPEED: f64 = crate::fields::INTEGER_DRAG_SPEED;

/// `n` one step up (`up`) or down, kept between `min` and `max`.
pub fn step(n: u32, (min, max): (u32, u32), up: bool) -> u32 {
    let n = if up { n.saturating_add(1) } else { n.saturating_sub(1) };
    n.clamp(min, max.max(min))
}

/// The field of `n` with its arrows; whether it changed.
pub fn number(ui: &mut egui::Ui, n: &mut u32, range: (u32, u32)) -> bool {
    field(ui, n, range).0
}

/// [`number`], with the places of its arrows (up, down): the whole number field of the
/// field set (B9).
fn field(ui: &mut egui::Ui, n: &mut u32, (min, max): (u32, u32)) -> (bool, [egui::Rect; 2]) {
    let mut v = i64::from(*n);
    let (_, rects) = crate::fields::integer_at(ui, &mut v, Some(i64::from(min)), Some(i64::from(max.max(min))));
    let before = *n;
    *n = u32::try_from(v).unwrap_or(min);
    (*n != before, rects)
}

#[cfg(test)]
mod tests;
