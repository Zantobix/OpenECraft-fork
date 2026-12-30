//! What the 2D drawing area draws beside the elements themselves: the elements as they are seen
//! (B13.7: rules applied, variables filled in), the element being drawn, the frames of the
//! selection and the alignment lines.

use super::*;

/// B13.7: the elements of drawing `u` as the drawing area shows them: each element a rule
/// changes as the rule makes it (`se.unruled_2d`), the variables of the texts filled in (with
/// *Fill in variables*); a click and a drag meet them there, they edit the element itself.
pub fn seen_prims(se: &SymbolEditor, u: &UserSymbol) -> Vec<Prim> {
    let mut out = u.prims.clone();
    for (i, q) in &se.unruled_2d {
        if let Some(x) = out.get_mut(*i) {
            *x = q.clone();
        }
    }
    filled(se, &mut out);
    out
}

/// The variables of the texts of `prims` filled in as the drawing area shows them (B13.7).
pub fn filled(se: &SymbolEditor, prims: &mut [Prim]) {
    if se.preview.filled && !se.variables.is_empty() {
        symbols::layers::fill_texts(prims, &se.variables);
    }
}

/// Drawing `u` with its texts filled in as shown, in their own places: the frame of a chosen text
/// is as wide as what it shows (P23).
pub fn as_filled<'a>(se: &SymbolEditor, u: &'a UserSymbol) -> std::borrow::Cow<'a, UserSymbol> {
    if !se.preview.filled || se.variables.is_empty() {
        return std::borrow::Cow::Borrowed(u);
    }
    let mut v = u.clone();
    filled(se, &mut v.prims);
    std::borrow::Cow::Owned(v)
}

/// [`symlib::hit`] on the elements as they are seen ([`seen_prims`]).
pub fn hit_seen(se: &SymbolEditor, u: &UserSymbol, q: P, tol: f32) -> Option<Hit> {
    if se.unruled_2d.is_empty() && (se.variables.is_empty() || !se.preview.filled) {
        return symlib::hit(u, q, tol);
    }
    let seen = UserSymbol { prims: seen_prims(se, u), pins: u.pins.clone(), ..Default::default() };
    symlib::hit(&seen, q, tol)
}

/// P22d: one turned text (or field) chosen, not being turned as a group: the corners of the box
/// along its letters, turned with it.
pub fn turned_text(se: &SymbolEditor, u: &UserSymbol) -> Option<[P; 4]> {
    let sel = se.selection();
    let ([Hit::Prim(i)], None) = (sel.as_slice(), &se.group_turn) else { return None };
    as_filled(se, u).prims.get(*i).filter(|q| matches!(q, Prim::Text { angle: Some(a), .. } | Prim::Field { angle: Some(a), .. } if a.rem_euclid(360.0) > 0.01)).and_then(symlib::selection::outline)
}

/// P22d: one turned text chosen is framed along its letters, turned with it; whether it was.
pub fn turned_text_framed(se: &SymbolEditor, u: &UserSymbol, painter: &egui::Painter, pal: &Palette, to_screen: &impl Fn(P) -> Pos2) -> bool {
    let Some(c) = turned_text(se, u) else { return false };
    painter.add(egui::Shape::dashed_line(&[c[0], c[1], c[2], c[3], c[0]].map(to_screen), Stroke::new(1.0, pal.selected), 5.0, 3.0));
    true
}

/// The grips of the turned box `c` of a text (R61.9: its handles turn with it): its corners and
/// the middles of its sides, named by their place in the box before its angle; and the point the
/// turning handle grows from, the middle of its top side.
pub fn turned_grips(c: [P; 4]) -> (Vec<(openecraft_core::grips::Grip, P)>, P) {
    let at = |x: f32, y: f32| {
        let top = c[0] + (c[1] - c[0]) * x;
        top + (c[3] + (c[2] - c[3]) * x - top) * y
    };
    let grips = (-1..=1i8).flat_map(|y| (-1..=1i8).map(move |x| (x, y))).filter(|g| *g != (0, 0)).map(|(x, y)| (openecraft_core::grips::Grip::Frame(x, y), at(f32::from(x + 1) / 2.0, f32::from(y + 1) / 2.0))).collect();
    (grips, at(0.5, 0.0))
}

/// One turned text of `from` (the selection `sel` as it was) stretched by its grip `grip` pulled
/// to `to` in its own box, turned with it (R61.9): it takes the height as the frame of a selection
/// gives it; whether it was such a text.
pub fn scale_turned(u: &mut UserSymbol, sel: &[Hit], from: &symlib::selection::Clip, (grip, to): ((i8, i8), P), (keep, centre): (bool, bool)) -> bool {
    let ([Hit::Prim(i)], [prim]) = (sel, from.prims.as_slice()) else { return false };
    let (Some(c), Prim::Text { angle: Some(a), .. } | Prim::Field { angle: Some(a), .. }) = (symlib::selection::outline(prim), prim) else { return false };
    let (m, a) = ((c[0] + c[2]) * 0.5, *a);
    let mut r = openecraft_core::geom::R::nothing();
    c.iter().for_each(|q| r.extend(openecraft_core::graphics::turn_about(m, *q, -a)));
    let (pivot, sx, sy) = symbol_grips::stretch(r, grip, openecraft_core::graphics::turn_about(m, to, -a), keep, centre);
    let mut n = prim.clone();
    if let Prim::Text { pos, size, .. } | Prim::Field { pos, size, .. } = &mut n {
        let l = openecraft_core::graphics::turn_about(m, *pos, -a);
        *pos = openecraft_core::graphics::turn_about(m, P { x: pivot.x + (l.x - pivot.x) * sx, y: pivot.y + (l.y - pivot.y) * sy }, a);
        *size = (*size * sy.abs().max(0.05)).max(0.3);
    }
    if let Some(dst) = u.prims.get_mut(*i) {
        *dst = n;
    }
    true
}

/// The corners of a frame drawn from `a` to `q`: with Shift (`shift`) a square, with Alt
/// (`alt`) `a` is its middle.
pub fn boxed(a: P, q: P, (shift, alt): (bool, bool)) -> (P, P) {
    let mut d = q - a;
    if shift {
        let m = d.x.abs().max(d.y.abs());
        d = p(m.copysign(d.x), m.copysign(d.y));
    }
    if alt {
        (a - d, a + d)
    } else {
        (a, a + d)
    }
}

/// The element being drawn, the selection frame and the alignment lines.
pub fn previews(se: &SymbolEditor, painter: &egui::Painter, pal: &Palette, (origin, rect, ptr, snapped): (Pos2, egui::Rect, Option<P>, Option<P>), modifiers: (bool, bool), to_screen: impl Fn(P) -> Pos2) {
    let mut g = EguiDraw { painter, origin, zoom: se.zoom, pal, force: Some(Ink::Ghost), mirror: None, textures: None, links: Vec::new() };
    if let (Some(a), Some(q)) = (se.start, snapped) {
        match se.tool {
            SymTool::Line => g.line(a, q, 0.25, Ink::Ghost, false),
            SymTool::Rect => {
                let (lo, hi) = boxed(a, q, modifiers);
                g.rect(lo, hi, 0.25, Ink::Ghost, false);
            }
            SymTool::Ellipse => {
                let (lo, hi) = boxed(a, q, modifiers);
                if let Prim::Curve { pts, handles, .. } = symlib::selection::ellipse((lo + hi) * 0.5, (hi.x - lo.x).abs() / 2.0, (hi.y - lo.y).abs() / 2.0) {
                    g.poly(&symbols::curve_points(&pts, &handles, true, 16), true, 0.25, Ink::Ghost, false);
                }
            }
            _ => {}
        }
    }
    if let Some(q) = snapped {
        match (se.tool, se.points.as_slice()) {
            (SymTool::Arc | SymTool::HalfCircle, [a]) => g.line(*a, q, 0.25, Ink::Ghost, false),
            (SymTool::HalfCircle, [a, b]) => {
                if let Some(Prim::Curve { pts, handles, .. }) = half_circle(*a, *b, q) {
                    g.poly(&symbols::curve_points(&pts, &handles, false, 16), false, 0.25, Ink::Ghost, false);
                }
            }
            (SymTool::Arc, [a, b]) => {
                if let Some(pts) = symlib::selection::arc_through(*a, q, *b, 5.0) {
                    g.poly(&pts, false, 0.25, Ink::Ghost, false);
                }
            }
            (SymTool::Polyline, [_, ..]) => {
                let mut pts = se.points.clone();
                let mut handles = se.handles.clone();
                if !se.pulling {
                    pts.push(q);
                    handles.push([q, q]);
                }
                g.poly(&openecraft_core::symbols::curve_points(&pts, &handles, false, 16), false, 0.25, Ink::Ghost, false);
                let n = pts.len();
                for (i, (a, h)) in pts.iter().zip(&handles).enumerate() {
                    painter.rect_stroke(egui::Rect::from_center_size(to_screen(*a), vec2(5.0, 5.0)), 0.0, Stroke::new(1.0, pal.ghost), egui::StrokeKind::Inside);
                    // (No handle before the first point: it shapes nothing.)
                    for (_, end) in h.iter().enumerate().filter(|(k, e)| !e.same(*a) && !(i == 0 && *k == 0)) {
                        g.line(*a, *end, 0.1, Ink::Ghost, false);
                        painter.circle_stroke(to_screen(*end), 3.0, Stroke::new(1.0, pal.ghost));
                    }
                }
                // Over the first point: a click closes the curve.
                if n >= 3 && se.points[0].dist(q) < 6.0 / se.zoom {
                    painter.circle_stroke(to_screen(se.points[0]), 7.0, Stroke::new(1.5, pal.selected));
                }
            }
            _ => {}
        }
    }
    if let (Some(a), Some(q)) = (se.band, ptr) {
        let r = egui::Rect::from_two_pos(to_screen(a), to_screen(q));
        painter.rect(r, 0.0, pal.selected.gamma_multiply(0.08), Stroke::new(1.0, pal.selected), egui::StrokeKind::Inside);
    }
    let guide = Stroke::new(1.0, pal.selected.gamma_multiply(0.6));
    if let Some(x) = se.guide.0 {
        let sx = to_screen(p(x, 0.0)).x;
        painter.add(egui::Shape::dashed_line(&[pos2(sx, rect.top()), pos2(sx, rect.bottom())], guide, 4.0, 4.0));
    }
    if let Some(y) = se.guide.1 {
        let sy = to_screen(p(0.0, y)).y;
        painter.add(egui::Shape::dashed_line(&[pos2(rect.left(), sy), pos2(rect.right(), sy)], guide, 4.0, 4.0));
    }
}

/// G9 (upstream's tool Semicircle): the arc over the diameter from `a` to `b` on the side of
/// `q`; none for a diameter of no length.
/// The semicircle tool: a click puts a point; after the two ends and the side the semicircle is
/// drawn with the pen.
pub fn half_circle_click(se: &mut SymbolEditor, u: &mut UserSymbol, q: P) {
    se.points.push(q);
    if se.points.len() == 3 {
        if let Some(arc) = half_circle(se.points[0], se.points[1], se.points[2]) {
            se.drawn.first = Some(symlib::selection::put(u, se.pen.draw(arc)));
            se.drawn.more.clear();
        }
        se.points.clear();
    }
}

pub fn half_circle(a: P, b: P, q: P) -> Option<Prim> {
    let (m, d) = ((a + b) * 0.5, b - a);
    let r = d.len() / 2.0;
    if r < 1e-4 {
        return None;
    }
    let n = p(-d.y, d.x) * (1.0 / d.len());
    let side = if (q.x - m.x) * n.x + (q.y - m.y) * n.y < 0.0 { -1.0 } else { 1.0 };
    symlib::selection::arc(a, m + n * (side * r), b)
}
