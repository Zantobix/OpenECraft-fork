//! The marks of the symbol editor (concept v2 0.10, F1, F2): what does not belong to the
//! layer edited is grey and pale, what a value changes is green, the further pieces are
//! grey and dashed; no stripes. The same everywhere: the pictures of the cards, the
//! preview and the drawing area, in 2D and in 3D. Violet is the layer edited (its bar and
//! frame, `MODE`).

use openecraft_core::geom::{p, P, R};
use openecraft_core::model::SymbolInst;
use openecraft_core::render::{self, Draw, Ink, VAnchor};
use openecraft_core::symbols::Prim;
use openecraft_core::symbols::Anchor;
use openecraft_i18n::tr_const;
use openecraft_parts::Mesh3d;

/// A mark of the symbol editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Not of the layer edited (the base form, other values): grey and pale.
    Inherited,
    /// Changed by the value edited (an element it changes, a body it colours, moves or
    /// grows): green.
    Changed,
    /// Repeated per piece: the copies of what is drawn once for each piece, grey dashed.
    Repeated,
}

use openecraft_ui::style::mark;

/// The grey of the context (concept v2 6.1), from the colour table.
pub const GREY: [u8; 3] = mark::CONTEXT;

/// The green of what a value changes (concept v2 0.10, F2).
pub const CHANGED: [u8; 3] = mark::CHANGED;

/// The blue of what a family takes over from its base family: the chain at a field, a
/// row or a value (concept v2 0.6, Mock 19).
pub const TAKEN: [u8; 3] = mark::TAKEN;

/// The violet of the layer edited: its bar, the frame of the drawing area, its card
/// (concept v2 0.10, F2).
pub const MODE: [u8; 3] = mark::EDITED;

impl Mark {
    pub const ALL: [Mark; 3] = [Mark::Inherited, Mark::Changed, Mark::Repeated];

    /// The colour it is drawn in.
    pub fn accent(self) -> [u8; 3] {
        match self {
            Mark::Inherited => GREY,
            Mark::Changed => CHANGED,
            Mark::Repeated => mark::REPEATED,
        }
    }

    /// What it means, for the legend (review R39.7: short; the pattern beside it says the
    /// colours).
    pub fn title(self) -> &'static str {
        match self {
            Mark::Inherited => tr_const!("not of this layer"),
            Mark::Changed => tr_const!("changed by the value"),
            Mark::Repeated => tr_const!("further pieces"),
        }
    }

    /// What it means in a tip: where it comes from.
    pub fn tip(self) -> &'static str {
        match self {
            Mark::Inherited => tr_const!("Grey and pale: the base form and other values, seen around what is edited"),
            Mark::Changed => tr_const!("Green: changed by the value edited (colour, place, size)"),
            Mark::Repeated => tr_const!("Grey and dashed: the further pieces of what is repeated per piece"),
        }
    }

    /// The colour of a filled shape or a face of a body with this mark, the same in 2D and
    /// 3D: the marks drawn pale (not of this layer, further pieces) lighter than their lines,
    /// so that the edges stay seen around them as a light contour (review R56.7); a change
    /// keeps its green.
    pub fn fill(self) -> [u8; 3] {
        match self {
            Mark::Changed => self.accent(),
            _ => mark::pale(self.accent()),
        }
    }

    /// The colour of its lines in 2D: the further pieces with the lighter contour of their
    /// faces in 3D (review R57.2), the others in their colour.
    pub fn line(self) -> [u8; 3] {
        match self {
            Mark::Repeated => mark::contour(self.fill()),
            _ => self.accent(),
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
}

/// Colour `c` of a body, moved off the colours of the marks so that it is never taken
/// for one.
pub fn free_colour(c: [u8; 3]) -> [u8; 3] {
    if Mark::ALL.iter().any(|m| m.key() == c || m.fill() == c) || c == super::family::bodies::CUT {
        [c[0].saturating_add(1).max(2), c[1], c[2]]
    } else {
        c
    }
}

/// The marks a model `mesh` made with [`striped`] shows (review R39.3: the legend names
/// only those), in the order of [`Mark::ALL`].
pub fn used_in_mesh(mesh: &Mesh3d) -> Vec<Mark> {
    Mark::ALL.into_iter().filter(|m| mesh.colors.iter().any(|c| *c == m.fill() || *c == m.key())).collect()
}

/// Gives the triangles of the colours of the marks in `mesh` the colour each is drawn in
/// (concept v2 F1: no stripes).
pub fn striped(mesh: &mut Mesh3d) {
    for c in &mut mesh.colors {
        if let Some(m) = Mark::ALL.iter().find(|m| m.key() == *c) {
            *c = m.fill();
        }
    }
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

    /// A line from `a` to `b` in the colour of the mark; the further pieces dashed.
    fn piece(&mut self, a: P, b: P, s0: f32, width: f32) {
        let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
        let ink = Ink::Color(self.mark.line());
        if len <= 1e-6 {
            return;
        }
        if self.mark != Mark::Repeated {
            self.inner.line(a, b, width, ink, false);
            return;
        }
        let per = self.period();
        let at = |t: f32| p(a.x + (b.x - a.x) * t / len, a.y + (b.y - a.y) * t / len);
        // Dashes that run on along a path of short pieces.
        let mut t = 0.0;
        while t < len {
            let k = ((s0 + t) / per + 1e-4).floor();
            let next = ((k + 1.0) * per - s0).min(len);
            if k as i64 % 2 == 0 {
                self.inner.line(at(t), at(next), width, ink, false);
            }
            t = next;
        }
    }

    /// The pieces of a path through `pts`, the dashes running on along it.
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
            self.inner.poly(pts, closed, 0.0, Ink::Color(self.mark.fill()), true);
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
        self.inner.text(pos, text, size, h, v, Ink::Color(self.mark.line()));
    }
}

/// Draws `prims` through `d`, with the pattern of `mark` or (none) as they are.
pub fn drawn(d: &mut dyn Draw, prims: &[Prim], mark: Option<Mark>) {
    match mark {
        Some(mark) => render::draw_prims(&mut PatternDraw { inner: d, mark }, prims, &SymbolInst::default(), Ink::Line),
        None => render::draw_prims(d, prims, &SymbolInst::default(), Ink::Line),
    }
}

/// Draws the elements `under` the drawing edited (the context) through `d`: before `peers`
/// as not of this layer, the further pieces among them (`further`) as such (B19: grey with a
/// lighter contour, as in 3D and the legend), from `peers` on as they are. The marks it used.
pub fn under_drawn(d: &mut dyn Draw, under: &[Prim], peers: usize, further: std::ops::Range<usize>, inst: &SymbolInst) -> Vec<Mark> {
    let peers = peers.min(under.len());
    let further = further.start.min(peers)..further.end.clamp(further.start.min(peers), peers);
    for (part, mark) in [(&under[..further.start], Mark::Inherited), (&under[further.clone()], Mark::Repeated), (&under[further.end..peers], Mark::Inherited)] {
        render::draw_prims(&mut PatternDraw { inner: d, mark }, part, inst, Ink::Line);
    }
    render::draw_prims(d, &under[peers..], inst, Ink::Line);
    [(peers > further.len()).then_some(Mark::Inherited), (!further.is_empty()).then_some(Mark::Repeated)].into_iter().flatten().collect()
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

/// Colour `c` of the marks for drawing on screen.
pub fn ink(c: [u8; 3]) -> egui::Color32 {
    openecraft_ui::style::rgb(c)
}

pub fn swatch(painter: &egui::Painter, rect: egui::Rect, mark: Mark) {
    let colour = ink(mark.line());
    let y = rect.center().y;
    if mark == Mark::Repeated {
        let mut x = rect.left();
        while x < rect.right() {
            painter.line_segment([egui::pos2(x, y), egui::pos2((x + 4.0).min(rect.right()), y)], egui::Stroke::new(2.5, colour));
            x += 7.0;
        }
    } else {
        painter.rect_filled(rect.shrink2(egui::vec2(0.0, 2.0)), 2.0, colour);
    }
}

#[cfg(test)]
mod tests;
