//! The one step of a drawing area (building block B14 of the family editor, reviews R53.9,
//! R53.10): dragging, the arrow keys and the grid drawn take it from here, in 2D and in 3D.
//! It follows the zoom: the finest of 0.1 · 0.2 · 0.5 · 1 · 2 · 5 · 10 mm that is at least
//! [`PIXELS`] long on the screen; a step chosen instead replaces it.

/// The steps, finest first, as banknotes go (review R53.9).
pub const STEPS: [f32; 7] = [0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0];

/// How long a step is on the screen at least (pixels; review R52.9: not finer).
pub const PIXELS: f32 = 12.0;

/// The step when the zoom is not known yet.
pub const UNKNOWN: f32 = 1.0;

/// The step by the zoom, `px_per_mm` pixels on the screen per millimetre.
pub fn by_zoom(px_per_mm: f32) -> f32 {
    if !(px_per_mm.is_finite() && px_per_mm > 0.0) {
        return UNKNOWN;
    }
    STEPS.iter().copied().find(|s| s * px_per_mm >= PIXELS).unwrap_or(STEPS[STEPS.len() - 1])
}

/// The step: the one `fixed` chosen, else by the zoom (`None`: not known).
pub fn chosen(fixed: Option<f32>, px_per_mm: Option<f32>) -> f32 {
    fixed.filter(|s| s.is_finite() && *s > 0.0).unwrap_or_else(|| px_per_mm.map_or(UNKNOWN, by_zoom))
}

/// How near a point of another element a dragged one snaps to it (mm): 8 pixels.
pub fn reach(px_per_mm: Option<f32>) -> f32 {
    match px_per_mm.filter(|z| z.is_finite() && *z > 0.0) {
        Some(z) => (8.0 / z).clamp(0.05, 20.0),
        None => 1.5,
    }
}

/// The lines of a grid of `step` between `from` and `to` (mm), each with whether it is a
/// major one (every [`MAJOR`]th) or the axis.
pub fn lines(from: f32, to: f32, step: f32) -> impl Iterator<Item = (f32, Line)> {
    let (lo, hi) = if step > 0.0 && from.is_finite() && to.is_finite() { ((from.min(to) / step).floor() as i64, (from.max(to) / step).ceil() as i64) } else { (0, -1) };
    // Not more lines than a screen can show.
    let hi = hi.min(lo + 4000);
    (lo..=hi).map(move |i| {
        let kind = if i == 0 { Line::Axis } else if i % MAJOR == 0 { Line::Major } else { Line::Minor };
        (i as f32 * step, kind)
    })
}

/// Every how many steps a grid line is a major one.
pub const MAJOR: i64 = 10;

/// What a line of the grid is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Axis,
    Major,
    Minor,
}

/// `v` on the step `step`.
pub fn snap(v: f32, step: f32) -> f32 {
    if step > 0.0 { (v / step).round() * step } else { v }
}

/// `v` snapped while dragged: to the nearest of `targets` (points of other elements) within
/// `reach`, else onto the step (B13.5, B14.1; the same rule in 2D and 3D).
pub fn snap_to(v: f32, targets: &[f32], step: f32, reach: f32) -> f32 {
    match targets.iter().copied().filter(|t| (t - v).abs() <= reach).min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs())) {
        Some(t) => t,
        None => snap(v, step),
    }
}

/// How far the arrow keys move: one step, ten with Shift.
pub fn arrow(step: f32, shift: bool) -> f32 {
    if shift { step * 10.0 } else { step }
}

/// A move on the screen in 3D (`by`: steps to the right and up) along the axes of the model
/// that lie most along the screen's `right` and `up` (B13.1: the arrow keys in 3D as in 2D).
pub fn on_screen(right: [f32; 3], up: [f32; 3], by: (f32, f32)) -> [f32; 3] {
    let axis = |v: [f32; 3]| (0..3).max_by(|a, b| v[*a].abs().total_cmp(&v[*b].abs())).unwrap_or(0);
    let (r, u) = (axis(right), axis(up));
    let mut d = [0.0; 3];
    d[r] += by.0 * right[r].signum();
    if u != r {
        d[u] += by.1 * up[u].signum();
    }
    d
}

#[cfg(test)]
mod tests;
