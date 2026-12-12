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

    /// What it means, for the legend (review R39.7: short; the pattern beside it says the
    /// colours).
    pub fn title(self) -> &'static str {
        match self {
            Mark::Inherited => tr_const!("taken over"),
            Mark::Changed => tr_const!("changed by the value"),
            Mark::Repeated => tr_const!("per piece"),
        }
    }

    /// What it means in a tip: where it comes from.
    pub fn tip(self) -> &'static str {
        match self {
            Mark::Inherited => tr_const!("Taken over from other layers, values or the base family"),
            Mark::Changed => tr_const!("Taken over and changed by the value edited"),
            Mark::Repeated => tr_const!("The copies of what is drawn once for each piece, from the second piece on; what is taken over is marked as taken over"),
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

    /// The stripes of the mark on a model whose bands are `period` mm wide (review R39.2:
    /// all of them diagonal the same way and as wide, only their colour tells them apart).
    pub fn stripes(self, period: f32) -> Stripes {
        let n = 3.0_f32.sqrt();
        Stripes { key: self.key(), dir: [1.0 / n; 3], period, share: 0.5, colors: (self.accent(), GREY) }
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

/// The marks a model `mesh` made with [`striped`] shows (review R39.3: the legend names
/// only those), in the order of [`Mark::ALL`].
pub fn used_in_mesh(mesh: &Mesh3d) -> Vec<Mark> {
    Mark::ALL.into_iter().filter(|m| mesh.colors.iter().any(|c| *c == m.accent() || *c == m.key())).collect()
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
        // Review R39.2: one pattern for all marks, grey and the colour of the mark taking
        // turns along the line; only the colour tells them apart.
        let mut t = 0.0;
        while t < len {
            let k = ((s0 + t) / per + 1e-4).floor();
            let next = ((k + 1.0) * per - s0).min(len);
            self.inner.line(at(t), at(next), width, if k as i64 % 2 == 0 { accent } else { grey }, false);
            t = next;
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
/// The legend of the marks `used` painted into the lower left corner of `area` (the
/// drawing area, review R39.3): a swatch and the short title of each.
pub fn painted_legend(painter: &egui::Painter, area: egui::Rect, used: &[Mark], text: egui::Color32) {
    let font = egui::FontId::proportional(11.0);
    let shown: Vec<Mark> = Mark::ALL.into_iter().filter(|m| used.contains(m)).collect();
    for (i, mark) in shown.iter().rev().enumerate() {
        let y = area.bottom() - 8.0 - 16.0 * (i as f32 + 1.0);
        let r = egui::Rect::from_min_size(egui::pos2(area.left() + 8.0, y), egui::vec2(22.0, 11.0));
        swatch(painter, r, *mark);
        painter.text(egui::pos2(r.right() + 6.0, r.center().y), egui::Align2::LEFT_CENTER, openecraft_i18n::tr(mark.title()), font.clone(), text);
    }
}

pub fn swatch(painter: &egui::Painter, rect: egui::Rect, mark: Mark) {
    let [r, g, b] = GREY;
    painter.rect_filled(rect, 1.0, egui::Color32::from_rgb(r, g, b));
    let [r, g, b] = mark.accent();
    let colour = egui::Color32::from_rgb(r, g, b);
    let painter = painter.with_clip_rect(rect);
    let step = 5.0;
    let mut x = rect.left() - rect.height();
    while x < rect.right() + rect.height() {
        // The same diagonal stripes for every mark (review R39.2).
        painter.line_segment([egui::pos2(x, rect.bottom()), egui::pos2(x + rect.height(), rect.top())], egui::Stroke::new(2.5, colour));
        x += step;
    }
}

#[cfg(test)]
mod tests;
