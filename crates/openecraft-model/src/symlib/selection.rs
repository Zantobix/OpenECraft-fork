//! Several elements of a symbol at once: picked by a frame, moved, copied, pasted,
//! deleted and brought to the front or back together (the symbol editor's selection).

use super::{remove_pin, translate, Hit};
pub use openecraft_parts::stack::Op;
use crate::geom::{P, R};
use crate::model::symlib::{UserPin, UserSymbol};
use crate::symbols::layers::LayerRole;
use crate::symbols::{bounds_of, LineStyle, Prim, SymbolLayer};

/// Elements copied from a symbol.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Clip {
    pub prims: Vec<Prim>,
    pub pins: Vec<UserPin>,
}

impl Clip {
    pub fn is_empty(&self) -> bool {
        self.prims.is_empty() && self.pins.is_empty()
    }

    /// The elements as text for the clipboard of the system, so that they can be pasted
    /// in another window or another run of the program.
    pub fn to_text(&self) -> String {
        serde_json::json!({ CLIP_KEY: self }).to_string()
    }

    /// Elements from the clipboard text `s`, if it holds copied elements.
    pub fn from_text(s: &str) -> Option<Clip> {
        let v: serde_json::Value = serde_json::from_str(s).ok()?;
        serde_json::from_value(v.get(CLIP_KEY)?.clone()).ok()
    }
}

/// The key copied symbol elements carry on the clipboard.
const CLIP_KEY: &str = "openecraft_symbol_elements";

/// The elements lying wholly inside `frame`.
pub fn inside(u: &UserSymbol, frame: R) -> Vec<Hit> {
    let within = |b: R| b.min.x >= frame.min.x && b.min.y >= frame.min.y && b.max.x <= frame.max.x && b.max.y <= frame.max.y;
    let mut out: Vec<Hit> = u.prims.iter().enumerate().filter(|(_, prim)| within(extent(prim))).map(|(i, _)| Hit::Prim(i)).collect();
    out.extend(u.pins.iter().enumerate().filter(|(_, x)| within(R { min: x.pos, max: x.pos })).map(|(i, _)| Hit::Pin(i)));
    out
}

/// The space an element takes: texts, fields and attribute blocks (which `bounds_of` leaves
/// out) by their length and size; a turned one around its turned outline ([`outline`]).
fn extent(prim: &Prim) -> R {
    if let Prim::PropertyBlock(_) = prim {
        return super::prim_extent(prim);
    }
    let Some(corners) = outline(prim) else { return bounds_of(std::slice::from_ref(prim), std::iter::empty()) };
    let mut r = R::nothing();
    for q in corners {
        r.extend(q);
    }
    r
}

/// The four corners of the box a text or field takes, turned with it about its point (P22d:
/// the frame of a turned text turns with it); `None` for other elements.
pub fn outline(prim: &Prim) -> Option<[P; 4]> {
    use crate::symbols::Anchor;
    let (pos, w, size, anchor, angle) = match prim {
        Prim::Text { pos, text, size, anchor, valign, angle, width_factor, .. } => (*pos + crate::geom::p(0.0, valign.below(*size)).turned(angle.unwrap_or_default()), super::text_width(text, *size) * crate::model::width_factor(*width_factor), *size, *anchor, angle.unwrap_or_default()),
        Prim::Field { pos, size, anchor, angle, .. } => (*pos, super::text_width("-K1", *size), *size, *anchor, angle.unwrap_or_default()),
        _ => return None,
    };
    let x = match anchor {
        Anchor::Left => 0.0,
        Anchor::Center => -w / 2.0,
        Anchor::Right => -w,
    };
    // The letters are drawn 1.25 times the size high (with the space above and below).
    let h = size * 1.25;
    Some([(x, -h / 2.0), (x + w, -h / 2.0), (x + w, h / 2.0), (x, h / 2.0)].map(|(a, b)| pos + crate::geom::p(a, b).turned(angle)))
}

/// Adds `h` to the selection `sel`, or takes it out when it is in it (Ctrl + click).
pub fn toggle(sel: &mut Vec<Hit>, h: Hit) {
    openecraft_parts::chosen::toggle(sel, h);
}

/// Moves the elements `sel` by `d`.
pub fn shift(u: &mut UserSymbol, sel: &[Hit], d: P) {
    for h in sel {
        match *h {
            Hit::Prim(i) if i < u.prims.len() => translate(&mut u.prims[i], d),
            Hit::Pin(i) if i < u.pins.len() => u.pins[i].pos = u.pins[i].pos + d,
            _ => {}
        }
    }
}

/// A copy of the elements `sel`.
pub fn copy(u: &UserSymbol, sel: &[Hit]) -> Clip {
    let mut c = Clip::default();
    for h in sel {
        match *h {
            Hit::Prim(i) => c.prims.extend(u.prims.get(i).cloned()),
            Hit::Pin(i) => c.pins.extend(u.pins.get(i).cloned()),
        }
    }
    c
}

/// Deletes the elements `sel` (connection points with what refers to them).
pub fn delete(u: &mut UserSymbol, sel: &[Hit]) {
    let prims: Vec<usize> = sel.iter().filter_map(|h| if let Hit::Prim(i) = h { Some(*i) } else { None }).collect();
    let mut pins: Vec<usize> = sel.iter().filter_map(|h| if let Hit::Pin(i) = h { Some(*i) } else { None }).collect();
    pins.sort_unstable();
    pins.dedup();
    // The command Delete of the stack (B7, B8); the names of the elements stay with them.
    openecraft_parts::stack::run(&mut Drawn(u), Op::Delete, &prims, &mut Vec::new());
    for i in pins.into_iter().rev() {
        remove_pin(u, i);
    }
}

/// Pastes `c` moved by `d`; connection points on a place taken already are left out (a
/// symbol has one connection point per place). Gives the pasted elements.
pub fn paste(u: &mut UserSymbol, c: &Clip, d: P) -> Vec<Hit> {
    let mut prims: Vec<Prim> = c.prims.clone();
    prims.iter_mut().for_each(|q| translate(q, d));
    // The command Paste of the stack (B7, B8): on top, with names of their own.
    let mut out: Vec<Hit> = openecraft_parts::stack::run(&mut Drawn(u), Op::Paste, &[], &mut prims).into_iter().map(Hit::Prim).collect();
    for pin in &c.pins {
        let pos = pin.pos + d;
        if !u.pins.iter().any(|x| x.pos.same(pos)) {
            u.pins.push(UserPin { pos, label: super::next_pin_label(u), internal: pin.internal, when: String::new() });
            out.push(Hit::Pin(u.pins.len() - 1));
        }
    }
    out
}

/// Puts the new element `prim` (drawn by a tool) on top of drawing `u` through its store
/// `Drawn` (B7, B8: a name of its own, as every element put in); gives it.
pub fn put(u: &mut UserSymbol, prim: Prim) -> Hit {
    let at = u.prims.len();
    openecraft_parts::stack::Stack::insert(&mut Drawn(u), at, prim);
    Hit::Prim(at)
}

/// Where clip `c` goes into `u`: at its own place (another drawing, or one where
/// nothing lies there), else moved on by `step` until it covers none of the elements
/// already there.
pub fn paste_offset(u: &UserSymbol, c: &Clip, step: P) -> P {
    let covers = |d: P| {
        c.prims.iter().any(|q| {
            let mut q = q.clone();
            translate(&mut q, d);
            u.prims.contains(&q)
        }) || c.pins.iter().any(|x| u.pins.iter().any(|y| y.pos.same(x.pos + d)))
    };
    let mut d = P::default();
    for _ in 0..50 {
        if !covers(d) {
            break;
        }
        d = d + step;
    }
    d
}

/// Draws the graphic elements of `sel` last (`front`) or first; gives their new places (the
/// commands Bring to front and Send to back, `openecraft_parts::stack::run`).
pub fn restack(u: &mut UserSymbol, sel: &[Hit], front: bool) -> Vec<Hit> {
    let picked: Vec<usize> = sel.iter().filter_map(|h| if let Hit::Prim(i) = h { Some(*i) } else { None }).collect();
    let mut out: Vec<Hit> = openecraft_parts::stack::run(&mut Drawn(u), if front { Op::Front } else { Op::Back }, &picked, &mut Vec::new()).into_iter().map(Hit::Prim).collect();
    out.extend(sel.iter().filter(|h| matches!(h, Hit::Pin(_))).copied());
    out
}

/// The graphic elements of a drawing as a stack (B7 after the cross-check of R55: one
/// interface, two stores; this is the store of a drawing). Their names (`ids`) go with them;
/// a copy gets a name of its own and is moved on where it would lie on what is there.
pub struct Drawn<'a>(pub &'a mut UserSymbol);

impl Drawn<'_> {
    fn named(&self) -> bool {
        !self.0.ids.is_empty() && self.0.ids.len() == self.0.prims.len()
    }
}

impl openecraft_parts::stack::Stack for Drawn<'_> {
    type Item = Prim;
    fn len(&self) -> usize {
        self.0.prims.len()
    }
    // The elements of one drawing lie in no group of the stack: a group of a drawing is a
    // layer of the user, a block of its own.
    fn group(&self, _: usize) -> String {
        String::new()
    }
    fn set_group(&mut self, _: usize, _: &str) {}
    fn item(&self, i: usize) -> Prim {
        self.0.prims[i].clone()
    }
    fn insert(&mut self, at: usize, item: Prim) {
        let named = self.named();
        let at = at.min(self.0.prims.len());
        self.0.prims.insert(at, item);
        if named {
            self.0.ids.insert(at, String::new());
            let n = self.0.prims.len();
            crate::symbols::layers::name_elements(&mut self.0.ids, n, &mut self.0.layers);
        }
    }
    fn remove(&mut self, i: usize) {
        if i < self.0.ids.len() {
            self.0.ids.remove(i);
        }
        self.0.prims.remove(i);
    }
    fn reorder(&mut self, order: &[usize]) {
        if self.named() {
            openecraft_parts::stack::permute(&mut self.0.ids, order);
        }
        openecraft_parts::stack::permute(&mut self.0.prims, order);
    }
    fn beside(&self, item: Prim) -> Prim {
        let step = P { x: crate::geom::GRID, y: crate::geom::GRID };
        let mut q = item;
        for _ in 0..50 {
            if !self.0.prims.contains(&q) {
                break;
            }
            translate(&mut q, step);
        }
        q
    }
}

/// The layers of a drawing as a stack (B7 after the check of the evidence: a group of a
/// drawing is a layer, a block of its own; the same interface as its elements and the bodies
/// of a model). `slots` are the layers it is made of, bottom first.
pub struct Layers<'a> {
    layers: &'a mut Vec<SymbolLayer>,
    slots: Vec<usize>,
    /// The layers of one key are a group (those of an option, one per variant).
    keyed: bool,
}

impl<'a> Layers<'a> {
    /// Every layer of drawing `u`.
    pub fn all(u: &'a mut UserSymbol) -> Self {
        Layers { slots: (0..u.layers.len()).collect(), layers: &mut u.layers, keyed: false }
    }

    /// The layers of drawing `u` drawn over its base form.
    pub fn over(u: &'a mut UserSymbol) -> Self {
        Layers { slots: (0..u.layers.len()).filter(|j| !crate::symbols::layers::base_like(&u.layers[*j])).collect(), layers: &mut u.layers, keyed: false }
    }

    /// The layers of role `role` of a drawing (its variants or its options); `keyed`: the
    /// layers of one key are a group.
    pub fn of_role(layers: &'a mut Vec<SymbolLayer>, role: LayerRole, keyed: bool) -> Self {
        Layers { slots: (0..layers.len()).filter(|j| layers[*j].role == role).collect(), layers, keyed }
    }

    /// The place in the stack of the first layer with key `k`.
    fn place_of_key(&self, k: &str) -> Option<usize> {
        self.slots.iter().position(|j| self.layers[*j].key == k)
    }

    /// The place in the stack of layer `i` of the drawing.
    pub fn place(&self, i: usize) -> Option<usize> {
        self.slots.iter().position(|j| *j == i)
    }
}

impl openecraft_parts::stack::Stack for Layers<'_> {
    type Item = SymbolLayer;
    fn len(&self) -> usize {
        self.slots.len()
    }
    fn group(&self, i: usize) -> String {
        if self.keyed {
            self.layers[self.slots[i]].key.clone()
        } else {
            String::new()
        }
    }
    fn set_group(&mut self, _: usize, _: &str) {}
    fn item(&self, i: usize) -> SymbolLayer {
        self.layers[self.slots[i]].clone()
    }
    fn insert(&mut self, at: usize, item: SymbolLayer) {
        let real = self.slots.get(at).copied().unwrap_or_else(|| self.slots.last().map_or(self.layers.len(), |j| j + 1));
        self.layers.insert(real, item);
        for j in &mut self.slots {
            *j += usize::from(*j >= real);
        }
        self.slots.insert(at.min(self.slots.len()), real);
    }
    fn remove(&mut self, i: usize) {
        let real = self.slots.remove(i);
        self.layers.remove(real);
        for j in &mut self.slots {
            *j -= usize::from(*j > real);
        }
    }
    fn reorder(&mut self, order: &[usize]) {
        let moved: Vec<SymbolLayer> = order.iter().map(|o| self.layers[self.slots[*o]].clone()).collect();
        for (slot, l) in self.slots.iter().zip(moved) {
            self.layers[*slot] = l;
        }
    }
}

/// Layer `i` of drawing `u` one place up (`true`) or down among the layers drawn over the base
/// form (B7.2, the command Up or Down on the stack of its layers); true when it moved.
pub fn layer_moved(u: &mut UserSymbol, i: usize, up: bool) -> bool {
    let mut s = Layers::over(u);
    let Some(k) = s.place(i) else { return false };
    openecraft_parts::stack::run(&mut s, if up { Op::Up } else { Op::Down }, &[k], &mut Vec::new()) != [k]
}

/// Element `from` of drawing `u` dragged onto element `onto` by its grip in the structure and
/// put just over it, or under it (`under`) (B7.2, as a body in 3D: `stack::dropped_onto`); gives
/// its place afterwards.
pub fn element_put(u: &mut UserSymbol, from: usize, onto: usize, under: bool) -> Option<usize> {
    openecraft_parts::stack::dropped_onto(&mut Drawn(u), from, onto, under)
}

/// Layer `from` of drawing `u` put just over layer `onto` (dragged there, B7.2), or under it
/// (`under`, review R56.3), one place after the other as the command Up or Down moves it; true
/// when it moved.
pub fn layer_put(u: &mut UserSymbol, from: usize, onto: usize, under: bool) -> bool {
    if from >= u.layers.len() || onto >= u.layers.len() {
        return false;
    }
    let to = match (from < onto, under) {
        (true, false) => onto,
        (true, true) => onto - 1,
        (false, false) => onto + 1,
        (false, true) => onto,
    };
    openecraft_parts::stack::moved_to(&mut Layers::all(u), from, to) != from
}

/// Variant `v` of the layers `layers` one place up (later, `true`) or down among the variants
/// (B7.2, the command Up or Down on the stack of the variants); true when it moved.
pub fn variant_moved(layers: &mut Vec<SymbolLayer>, v: &str, up: bool) -> bool {
    let mut s = Layers::of_role(layers, LayerRole::Variant, false);
    let Some(k) = s.place_of_key(v) else { return false };
    openecraft_parts::stack::run(&mut s, if up { Op::Up } else { Op::Down }, &[k], &mut Vec::new()) != [k]
}

/// Variant `v` of the layers `layers` put at place `to` of the variants (dragged there), one
/// place after the other as the command Up or Down moves it; true when it moved.
pub fn variant_put(layers: &mut Vec<SymbolLayer>, v: &str, to: usize) -> bool {
    let mut s = Layers::of_role(layers, LayerRole::Variant, false);
    let Some(k) = s.place_of_key(v).filter(|_| to < s.slots.len()) else { return false };
    openecraft_parts::stack::moved_to(&mut s, k, to) != k
}

/// Option `o` of the layers `layers` with all its layers one place up (later: drawn over the
/// others, `true`) or down among the options (B7.2: an option is a group of the stack of the
/// options); true when it moved.
pub fn option_moved(layers: &mut Vec<SymbolLayer>, o: &str, up: bool) -> bool {
    let mut s = Layers::of_role(layers, LayerRole::Option, true);
    let keys: Vec<String> = s.slots.iter().map(|j| s.layers[*j].key.clone()).collect();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let Some(order) = openecraft_parts::stack::group_moved(&keys, o, up) else { return false };
    openecraft_parts::stack::Stack::reorder(&mut s, &order);
    true
}

/// Option `o` of the layers `layers` with all its layers put at place `to` of the options
/// (dragged there), one place after the other; true when it moved.
pub fn option_put(layers: &mut Vec<SymbolLayer>, o: &str, to: usize) -> bool {
    openecraft_parts::stack::group_moved_to(&mut Layers::of_role(layers, LayerRole::Option, true), o, to)
}

/// The frame of the elements `sel` (graphics and connection points); `None` when it
/// selects nothing.
pub fn frame(u: &UserSymbol, sel: &[Hit]) -> Option<R> {
    clip_frame(&copy(u, sel))
}

/// The frame around the copied elements `c` (see [`frame`]).
pub fn clip_frame(c: &Clip) -> Option<R> {
    if c.is_empty() {
        return None;
    }
    // Texts, fields and attribute blocks by their length, the rest as `bounds_of` has it.
    let is_text = |prim: &&Prim| matches!(prim, Prim::Text { .. } | Prim::Field { .. } | Prim::PropertyBlock(_));
    let shapes: Vec<Prim> = c.prims.iter().filter(|prim| !is_text(prim)).cloned().collect();
    // The elements themselves (`bounds_of` leaves a margin): the frame lies on their
    // edges, so that what it moves or stretches lands on the grid, not the frame.
    let mut r = if shapes.is_empty() && c.pins.is_empty() { R::nothing() } else { bounds_of(&shapes, c.pins.iter().map(|x| x.pos)).expand(-0.5) };
    for e in c.prims.iter().filter(is_text).map(extent) {
        r.extend(e.min);
        r.extend(e.max);
    }
    (r.width().is_finite() && r.height().is_finite() && r.is_valid()).then_some(r)
}

/// The elements `sel` as `from` (a copy of them, see [`copy`]) turned by `deg` degrees
/// about `pivot`: points turn, texts, fields and attribute blocks take the angle too,
/// connection points stay on the 4 mm grid.
pub fn turn(u: &mut UserSymbol, sel: &[Hit], from: &Clip, pivot: P, deg: f32) {
    let about = |q: P| pivot + (q - pivot).turned(deg);
    let angle = |a: f32| (a + deg).rem_euclid(360.0);
    let (mut prims, mut pins) = (from.prims.iter(), from.pins.iter());
    for h in sel {
        match *h {
            Hit::Prim(i) => {
                let (Some(src), Some(dst)) = (prims.next(), u.prims.get_mut(i)) else { continue };
                let mut n = src.clone();
                match n.plain_mut() {
                    Prim::When { .. } => {}
                    Prim::Line { a, b, .. } => {
                        *a = about(*a);
                        *b = about(*b);
                    }
                    Prim::Poly { pts, .. } | Prim::Path { pts, .. } => pts.iter_mut().for_each(|q| *q = about(*q)),
                    Prim::Curve { pts, handles, .. } => pts.iter_mut().chain(handles.iter_mut().flatten()).for_each(|q| *q = about(*q)),
                    Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => corners.iter_mut().for_each(|q| *q = about(*q)),
                    Prim::Circle { c, .. } => *c = about(*c),
                    Prim::Text { pos, angle: a, .. } | Prim::Field { pos, angle: a, .. } => {
                        *pos = about(*pos);
                        let t = angle(a.unwrap_or_default());
                        *a = (t != 0.0).then_some(t);
                    }
                    Prim::PropertyBlock(b) => {
                        b.pos = about(b.pos);
                        b.angle = angle(b.angle);
                    }
                }
                *dst = n;
            }
            Hit::Pin(i) => {
                let (Some(src), Some(dst)) = (pins.next(), u.pins.get_mut(i)) else { continue };
                dst.pos = super::snap(about(src.pos), crate::geom::GRID);
            }
        }
    }
}

/// The points of a graphic element other points line up with (ends, corners, centres).
pub fn key_points(prim: &Prim) -> Vec<P> {
    match prim.plain() {
        Prim::When { .. } => Vec::new(),
        Prim::Line { a, b, .. } => vec![*a, *b],
        Prim::Poly { pts, .. } | Prim::Path { pts, .. } | Prim::Curve { pts, .. } => pts.clone(),
        Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => corners.to_vec(),
        Prim::Circle { c, .. } => vec![*c],
        Prim::Text { pos, .. } | Prim::Field { pos, .. } => vec![*pos],
        Prim::PropertyBlock(b) => vec![b.pos],
    }
}

/// `q` moved onto the alignment lines of the points of the symbol within `tol` (not of the
/// elements `skip`): gives the point and the x and y of the lines it lies on.
pub fn align(u: &UserSymbol, q: P, tol: f32, skip: &[Hit]) -> (P, Option<f32>, Option<f32>) {
    let mut pts: Vec<P> = u.prims.iter().enumerate().filter(|(i, _)| !skip.contains(&Hit::Prim(*i))).flat_map(|(_, prim)| key_points(prim)).collect();
    pts.extend(u.pins.iter().enumerate().filter(|(i, _)| !skip.contains(&Hit::Pin(*i))).map(|(_, x)| x.pos));
    let near = |d: &dyn Fn(&P) -> f32| pts.iter().map(|x| (d(x).abs(), *x)).filter(|(d, _)| *d <= tol).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, x)| x);
    let x = near(&|x: &P| x.x - q.x).map(|x| x.x);
    let y = near(&|x: &P| x.y - q.y).map(|x| x.y);
    (crate::geom::p(x.unwrap_or(q.x), y.unwrap_or(q.y)), x, y)
}

/// The arc from `a` through `m` to `b` as points about `step_deg` apart; `None` when the
/// three points lie on a line.
pub fn arc_through(a: P, m: P, b: P, step_deg: f32) -> Option<Vec<P>> {
    let (c, r, t0, sweep) = circle_through(a, m, b)?;
    let n = ((sweep.abs().to_degrees() / step_deg.max(1.0)).ceil() as usize).max(2);
    Some((0..=n).map(|i| {
        let t = t0 + sweep * i as f32 / n as f32;
        crate::geom::p(c.x + r * t.cos(), c.y + r * t.sin())
    }).collect())
}

/// The circle through `a`, `m` and `b`: centre, radius, the angle of `a` and the sweep from
/// `a` to `b` that passes `m`; `None` when the points lie on a line.
fn circle_through(a: P, m: P, b: P) -> Option<(P, f32, f32, f32)> {
    let d = 2.0 * (a.x * (m.y - b.y) + m.x * (b.y - a.y) + b.x * (a.y - m.y));
    if d.abs() < 1e-6 {
        return None;
    }
    let sq = |q: P| q.x * q.x + q.y * q.y;
    let c = crate::geom::p(
        (sq(a) * (m.y - b.y) + sq(m) * (b.y - a.y) + sq(b) * (a.y - m.y)) / d,
        (sq(a) * (b.x - m.x) + sq(m) * (a.x - b.x) + sq(b) * (m.x - a.x)) / d,
    );
    let ang = |q: P| (q.y - c.y).atan2(q.x - c.x);
    let (t0, tm, t1) = (ang(a), ang(m), ang(b));
    let tau = std::f32::consts::TAU;
    let ccw = |from: f32, to: f32| (to - from).rem_euclid(tau);
    // The way from a to b that passes m.
    let sweep = if ccw(t0, tm) <= ccw(t0, t1) { ccw(t0, t1) } else { ccw(t0, t1) - tau };
    Some((c, c.dist(a), t0, sweep))
}

/// The arc from `a` through `m` to `b` as the arc tool of the symbol editor draws it: a curve
/// with round points (handles to pull), not short lines; `None` when the points lie on a line.
/// Exact for every sweep: a round point at most every quarter circle, its handles along the
/// circle (a flat arc stays round, review: the CEE arc of 126° had a corner).
pub fn arc(a: P, m: P, b: P) -> Option<Prim> {
    let (c, r, t0, sweep) = circle_through(a, m, b)?;
    let n = ((sweep.abs() / std::f32::consts::FRAC_PI_2) - 1e-3).ceil().max(1.0) as usize;
    let step = sweep / n as f32;
    let k = 4.0 / 3.0 * (step / 4.0).tan() * r;
    let at = |t: f32| crate::geom::p(c.x + r * t.cos(), c.y + r * t.sin());
    let pts: Vec<P> = (0..=n).map(|i| if i == 0 { a } else if i == n { b } else { at(t0 + step * i as f32) }).collect();
    let handles = (0..=n)
        .map(|i| {
            let t = t0 + step * i as f32;
            let q = pts[i];
            let along = crate::geom::p(-t.sin() * k, t.cos() * k);
            let before = if i == 0 { q } else { crate::geom::p(q.x - along.x, q.y - along.y) };
            let after = if i == n { q } else { crate::geom::p(q.x + along.x, q.y + along.y) };
            [before, after]
        })
        .collect();
    Some(Prim::Curve { pts, handles, closed: false, fill: false, style: crate::symbols::LineStyle::default() })
}

#[cfg(test)]
mod tests;

/// The elements `sel` as `from` (a copy of them, see [`copy`]) stretched by `sx` and `sy`
/// about `pivot` (the frame of the selection pulled by a grip): points move, circles
/// stretched unevenly become ellipses, texts take the height, connection points stay on
/// the 4 mm grid.
pub fn scale(u: &mut UserSymbol, sel: &[Hit], from: &Clip, pivot: P, (sx, sy): (f32, f32)) {
    let at = |q: P| P { x: pivot.x + (q.x - pivot.x) * sx, y: pivot.y + (q.y - pivot.y) * sy };
    let tall = sy.abs().max(0.05);
    let (mut prims, mut pins) = (from.prims.iter(), from.pins.iter());
    for h in sel {
        match *h {
            Hit::Prim(i) => {
                let (Some(src), Some(dst)) = (prims.next(), u.prims.get_mut(i)) else { continue };
                let mut n = match src {
                    Prim::Circle { c, r, fill: false, .. } if (sx.abs() - sy.abs()).abs() > 1e-4 => ellipse(*c, *r, *r),
                    other => other.clone(),
                };
                match n.plain_mut() {
                    Prim::When { .. } => {}
                    Prim::Line { a, b, .. } => {
                        *a = at(*a);
                        *b = at(*b);
                    }
                    Prim::Poly { pts, .. } | Prim::Path { pts, .. } => pts.iter_mut().for_each(|q| *q = at(*q)),
                    Prim::Curve { pts, handles, .. } => pts.iter_mut().chain(handles.iter_mut().flatten()).for_each(|q| *q = at(*q)),
                    Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => corners.iter_mut().for_each(|q| *q = at(*q)),
                    Prim::Circle { c, r, .. } => {
                        *c = at(*c);
                        *r *= sx.abs().max(sy.abs());
                    }
                    Prim::Text { pos, size, .. } | Prim::Field { pos, size, .. } => {
                        *pos = at(*pos);
                        *size = (*size * tall).max(0.3);
                    }
                    Prim::PropertyBlock(b) => {
                        b.pos = at(b.pos);
                        b.size = (b.size * tall).max(0.3);
                        b.step = b.step * tall;
                    }
                }
                *dst = n;
            }
            Hit::Pin(i) => {
                let (Some(src), Some(dst)) = (pins.next(), u.pins.get_mut(i)) else { continue };
                dst.pos = super::snap(at(src.pos), crate::geom::GRID);
            }
        }
    }
}

pub use crate::symbols::curves::ellipse;

/// `prim` as a curve, to bend it or give it a line of its own: a line and the corners of
/// a polyline stay as they are, a circle has four points; with `round` a polyline of
/// many short pieces (an arc drawn as a polyline) becomes a few round points. None for
/// what is no line.
pub fn to_curve(prim: &Prim, round: bool) -> Option<Prim> {
    let poly = |pts: &[P], closed: bool, fill: bool, style: LineStyle| {
        if round {
            crate::symbols::curves::smooth(pts, closed, fill, style)
        } else {
            Prim::Curve { handles: pts.iter().map(|q| [*q, *q]).collect(), pts: pts.to_vec(), closed, fill, style }
        }
    };
    Some(match prim {
        Prim::Curve { .. } => prim.clone(),
        Prim::Line { a, b, dashed, width, .. } => Prim::Curve { pts: vec![*a, *b], handles: vec![[*a, *a], [*b, *b]], closed: false, fill: false, style: LineStyle { width: *width, dash: *dashed } },
        Prim::Circle { c, r, fill: false, .. } => ellipse(*c, *r, *r),
        Prim::Poly { pts, closed, fill, width, dashed, .. } | Prim::Path { pts, closed, fill, width, dashed, .. } => poly(pts, *closed, *fill, LineStyle { width: *width, dash: *dashed }),
        _ => return None,
    })
}

/// Gives the elements `sel` the line `style` (a width or kind of line): each element that
/// draws a line keeps its kind, texts stay as they are.
pub fn set_style(u: &mut UserSymbol, sel: &[Hit], style: impl Fn(&mut LineStyle)) {
    for h in sel {
        if let Hit::Prim(i) = *h {
            let Some(prim) = u.prims.get_mut(i) else { continue };
            if let Some(mut s) = crate::symbols::layers::style_of(prim) {
                style(&mut s);
                crate::symbols::layers::set_style(prim, s);
            }
        }
    }
}
