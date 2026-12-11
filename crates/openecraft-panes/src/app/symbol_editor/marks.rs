//! The marks of the symbol editor (review R38.14, R38.17): what a row takes over, what a
//! value changes and what is repeated per piece are shown by patterns, never by a plain
//! colour a body or an element could have itself. The same pattern everywhere: the
//! pictures of the cards, the preview and the drawing area, in 2D and in 3D.

use openecraft_core::geom::{p, P, R};
use openecraft_core::model::SymbolInst;
use openecraft_core::render::{self, Draw, Ink, VAnchor};
use openecraft_core::symbols::Prim;
use openecraft_core::symbols::Anchor;
use openecraft_i18n::tr_const;
use openecraft_parts::{Mesh3d, Stripes};

/// A mark of the symbol editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Taken over: what the row edited does not draw itself (other layers, the base
    /// configuration, base families): grey and yellow striped.
    Inherited,
    /// Changed by the value edited (an element it changes, a body it colours, moves or
    /// grows): grey hatched in violet.
    Changed,
    /// Repeated per piece: the copies of what is drawn once for each piece, grey and
    /// turquoise striped across.
    Repeated,
}

/// The grey of the marks (that of the context of the drawing area, R37.11).
pub const GREY: [u8; 3] = [128, 130, 134];

impl Mark {
    pub const ALL: [Mark; 3] = [Mark::Inherited, Mark::Changed, Mark::Repeated];

    /// The colour of the pattern beside [`GREY`].
    pub fn accent(self) -> [u8; 3] {
        match self {
            Mark::Inherited => [222, 178, 0],
            Mark::Changed => [156, 88, 214],
            Mark::Repeated => [0, 172, 182],
        }
    }

    /// What it means, for the legend.
    pub fn title(self) -> &'static str {
        match self {
            Mark::Inherited => tr_const!("grey and yellow striped: taken over (other layers, values or the base family)"),
            Mark::Changed => tr_const!("grey hatched in violet: changed by the value"),
            Mark::Repeated => tr_const!("grey and turquoise striped across: repeated per piece"),
        }
    }

    /// The colour of a body in a mesh that is to get this mark (no body of the user has
    /// it: [`free_colour`]).
    pub fn key(self) -> [u8; 3] {
        match self {
            Mark::Inherited => [1, 254, 3],
            Mark::Changed => [3, 1, 254],
            Mark::Repeated => [254, 3, 1],
        }
    }

    /// The stripes of the mark on a model whose bands are `period` mm wide: diagonal
    /// on every face, the hatching the other way and thin, the copies across.
    pub fn stripes(self, period: f32) -> Stripes {
        let (dir, share): ([f32; 3], f32) = match self {
            Mark::Inherited => ([1.0, 1.0, 1.0], 0.5),
            Mark::Changed => ([1.0, -1.0, 1.0], 0.3),
            Mark::Repeated => ([1.0, 0.0, 0.3], 0.5),
        };
        let n = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        let dir = dir.map(|x| x / n);
        Stripes { key: self.key(), dir, period, share, colors: (self.accent(), GREY) }
    }
}

/// Colour `c` of a body, moved off the colours of the marks so that it is never taken
/// for one.
pub fn free_colour(c: [u8; 3]) -> [u8; 3] {
    if Mark::ALL.iter().any(|m| m.key() == c) {
        [c[0].saturating_add(1).max(2), c[1], c[2]]
    } else {
        c
    }
}

/// Lays the patterns of the marks over the triangles of their colours in `mesh` (bands
/// a twelfth of the size of the model wide, at least 2 mm).
pub fn striped(mesh: &mut Mesh3d) {
    if !mesh.colors.iter().any(|c| Mark::ALL.iter().any(|m| m.key() == *c)) {
        return;
    }
    let (lo, hi) = mesh.bounds();
    let span = (0..3).map(|k| hi[k] - lo[k]).fold(0.0_f32, f32::max);
    let period = (span / 12.0).max(2.0);
    mesh.striped(&Mark::ALL.map(|m| m.stripes(period)));
}

/// Draws through `inner` with the pattern of `mark`: lines broken into grey and coloured
/// pieces (hatched: grey with short slanted strokes), texts grey. The pieces are some
/// pixels long whatever the zoom.
pub struct PatternDraw<'a> {
    pub inner: &'a mut dyn Draw,
    pub mark: Mark,
}

impl PatternDraw<'_> {
    /// The length of a piece of the pattern in mm (6 pixels of the screen).
    fn period(&self) -> f32 {
        let px = self.inner.view().map_or(4.0, |(_, px)| px).max(0.01);
        (6.0 / px).clamp(0.05, 50.0)
    }

    /// The piece of a path from `a` to `b` that starts `s0` along the path: the pattern
    /// runs on from one piece to the next, so that a curve of short pieces keeps it.
    fn piece(&mut self, a: P, b: P, s0: f32, width: f32) {
        let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
        let (grey, accent) = (Ink::Color(GREY), Ink::Color(self.mark.accent()));
        if len <= 1e-6 {
            return;
        }
        let per = self.period();
        let at = |t: f32| p(a.x + (b.x - a.x) * t / len, a.y + (b.y - a.y) * t / len);
        match self.mark {
            Mark::Changed => {
                // Grey, with short strokes slanted across (a hatching).
                self.inner.line(a, b, width, grey, false);
                let (ux, uy) = ((b.x - a.x) / len, (b.y - a.y) / len);
                let h = per * 0.45;
                let mut t = ((s0 - per * 0.5) / per).ceil() * per + per * 0.5 - s0;
                while t < len {
                    let c = at(t);
                    let (dx, dy) = ((ux - uy) * h, (uy + ux) * h);
                    self.inner.line(p(c.x - dx, c.y - dy), p(c.x + dx, c.y + dy), width, accent, false);
                    t += per;
                }
            }
            Mark::Inherited | Mark::Repeated => {
                let mut t = 0.0;
                while t < len {
                    let k = ((s0 + t) / per + 1e-4).floor();
                    let next = ((k + 1.0) * per - s0).min(len);
                    self.inner.line(at(t), at(next), width, if k as i64 % 2 == 0 { accent } else { grey }, false);
                    t = next;
                }
            }
        }
    }

    /// The pieces of a path through `pts`, the pattern running on along it.
    fn path(&mut self, pts: &[P], width: f32) {
        let mut s = 0.0;
        for w in pts.windows(2) {
            self.piece(w[0], w[1], s, width);
            s += ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt();
        }
    }
}

impl Draw for PatternDraw<'_> {
    fn view(&self) -> Option<(R, f32)> {
        self.inner.view()
    }
    fn line(&mut self, a: P, b: P, width: f32, _: Ink, _: bool) {
        self.piece(a, b, 0.0, width);
    }
    fn poly(&mut self, pts: &[P], closed: bool, width: f32, _: Ink, fill: bool) {
        if fill {
            let mut faint = GREY;
            faint.iter_mut().for_each(|c| *c = c.saturating_add(70));
            self.inner.poly(pts, closed, 0.0, Ink::Color(faint), true);
        }
        if closed && pts.len() > 2 {
            let mut ring = pts.to_vec();
            ring.push(pts[0]);
            self.path(&ring, width);
        } else {
            self.path(pts, width);
        }
    }
    fn circle(&mut self, c: P, r: f32, width: f32, ink: Ink, fill: bool) {
        let n = 32;
        let pts: Vec<P> = (0..n).map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            p(c.x + r * a.cos(), c.y + r * a.sin())
        }).collect();
        self.poly(&pts, true, width, ink, fill);
    }
    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, _: Ink) {
        self.inner.text(pos, text, size, h, v, Ink::Color(GREY));
    }
}

/// Draws `prims` through `d`, with the pattern of `mark` or (none) as they are.
pub fn drawn(d: &mut dyn Draw, prims: &[Prim], mark: Option<Mark>) {
    match mark {
        Some(mark) => render::draw_prims(&mut PatternDraw { inner: d, mark }, prims, &SymbolInst::default(), Ink::Line),
        None => render::draw_prims(d, prims, &SymbolInst::default(), Ink::Line),
    }
}

/// A small field painted with the pattern of `mark` in `rect` (the legend).
pub fn swatch(painter: &egui::Painter, rect: egui::Rect, mark: Mark) {
    let [r, g, b] = GREY;
    painter.rect_filled(rect, 1.0, egui::Color32::from_rgb(r, g, b));
    let [r, g, b] = mark.accent();
    let colour = egui::Color32::from_rgb(r, g, b);
    let painter = painter.with_clip_rect(rect);
    let step = 5.0;
    let mut x = rect.left() - rect.height();
    while x < rect.right() + rect.height() {
        let (a, b, w) = match mark {
            Mark::Inherited => (egui::pos2(x, rect.bottom()), egui::pos2(x + rect.height(), rect.top()), 2.5),
            Mark::Changed => (egui::pos2(x, rect.top()), egui::pos2(x + rect.height(), rect.bottom()), 1.2),
            Mark::Repeated => (egui::pos2(x + rect.height() * 0.5, rect.top()), egui::pos2(x + rect.height() * 0.5, rect.bottom()), 2.5),
        };
        painter.line_segment([a, b], egui::Stroke::new(w, colour));
        x += step;
    }
}

#[cfg(test)]
mod tests;
