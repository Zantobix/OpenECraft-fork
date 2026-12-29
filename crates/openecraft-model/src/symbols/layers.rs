//! Layers of a symbol: the graphics of the variants and options of a device family
//! drawn over the common graphics of the symbol, like the layers of a picture.
//!
//! The common graphics (`SymbolDef::prims`) are the bottom layer. A variant layer
//! builds on another variant (`base`) or on the common graphics alone; an option layer
//! is drawn over every variant or, when it names a variant, replaces the general layer
//! of its option for that variant. The order of the list is the order of drawing
//! (bottom first), so moving a layer up draws it over the others. An option layer that
//! `replaces` is a change: it is drawn instead of the layer of the variant.

use super::Prim;
pub use crate::geom::P;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerRole {
    #[default]
    Variant,
    Option,
}

/// A connection point a layer adds (a variant with more poles, an option with an
/// auxiliary contact).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayerPin {
    pub pos: P,
    pub label: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub internal: bool,
    /// On a layer repeated per piece: how far each further piece of it lies (review
    /// R52.4, the 2D step of its connection); `None`: the step of the layer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<P>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SymbolLayer {
    /// Key of the variant or the option (the same as in the device family).
    pub key: String,
    pub name: String,
    pub role: LayerRole,
    /// Option layers: the variant this layer is drawn for; empty = every variant.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub variant: String,
    /// Variant layers: the variant this one is drawn over; empty = the common graphics.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub base: String,
    /// Variant layers: further variants this one is drawn over (inheriting from several).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<String>,
    /// Option layers: drawn instead of the layer of the variant (a change), not over it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub replaces: bool,
    /// Connection points the layer adds to those of the symbol.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<LayerPin>,
    pub prims: Vec<Prim>,
    /// Names of the elements of `prims`, one each (see `UserSymbol::ids`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<String>,
    /// Option layers: elements of the common graphics or of variant layers not drawn
    /// while the option is chosen (taken away, or drawn changed on the option's layer).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hides: Vec<Element>,
    /// Option layers: elements of the common graphics or of variant layers drawn changed
    /// while the option is chosen (moved, turned, sized, another line), relative to the
    /// element as it is: a change of the element carries over.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Change>,
    /// Drawn once for each of the number of the device (a family with a number, R31.5),
    /// each copy moved by this much more than the one before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<P>,
    /// Grows with the number of the device: the points right of the origin of the symbol
    /// move by `x`, those above it by `y`, for each one more than one (a frame around
    /// all outlets).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grow: Option<P>,
    /// Drawn once after the pieces (concept v2 0.2, "after the pieces"): moved by this much
    /// for each piece more than one (a closing frame behind the last outlet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<P>,
    /// The parts of the step (of `repeat`, `grow` or `after`) written as a name instead of a
    /// number (review R55.14, as the step of a body: `piece`, the width of one piece of the
    /// drawing); `follow_steps` works the number out of it.
    #[serde(default, skip_serializing_if = "openecraft_parts::repeat::no_steps")]
    pub steps: [String; 3],
    /// The condition the layer is drawn under (concept v2 3.2: the same terms as the
    /// condition of a body, `ip55`, `!surface`, `ip44|ip55`, `count>=2`, a constant); empty:
    /// the one its key and role give ([`condition`]). A layer with a condition of its own
    /// is drawn whenever it holds, whatever the variant and the options chosen otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<String>,
    /// A group made by the user (concept v2 0.8): it keeps its name and stays when it is
    /// empty; its condition is that of all its elements.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub group: bool,
    /// The zero point of the drawing while the layer is drawn (review R43.7: surface-mounted
    /// another than flush), in the coordinates of the drawing; `None`: that of the drawing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<P>,
}

/// How an option changes an element of a variant: moved by `shift` and turned and sized
/// by `matrix` (`[a, b]` for x, `[c, d]` for y: x' = a x + b y, y' = c x + d y) about the
/// middle of the element; another line when `style` is set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Change {
    pub element: Element,
    pub matrix: [f32; 4],
    pub shift: P,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<super::LineStyle>,
    /// Filled or not, other than the element.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<bool>,
}

impl Default for Change {
    fn default() -> Self {
        Change { element: Element::default(), matrix: [1.0, 0.0, 0.0, 1.0], shift: P::default(), style: None, fill: None }
    }
}

impl Change {
    /// The place of the element is changed (moved, turned or sized).
    pub fn moves(&self) -> bool {
        self.matrix != [1.0, 0.0, 0.0, 1.0] || self.shift.x != 0.0 || self.shift.y != 0.0
    }

    /// The angle the element is turned by (degrees, as `P::turned` counts them).
    pub fn turn(&self) -> f32 {
        let [a, _, c, _] = self.matrix;
        let t = (-c).atan2(a).to_degrees();
        if t.abs() < 1e-4 { 0.0 } else { t }
    }

    /// The factor the element is sized by.
    pub fn size(&self) -> f32 {
        let [a, b, c, d] = self.matrix;
        (a * d - b * c).abs().sqrt()
    }

    /// Turns by `turn` degrees and sizes by `size` about the element's middle.
    pub fn set_turn_size(&mut self, turn: f32, size: f32) {
        let (s, c) = turn.to_radians().sin_cos();
        let round = |v: f32| (v * 1e4).round() / 1e4;
        self.matrix = [size * c, size * s, -size * s, size * c].map(round);
    }

    /// Nothing is changed any more.
    pub fn is_empty(&self) -> bool {
        !self.moves() && self.style.is_none() && self.fill.is_none()
    }
}

/// The middle an element is changed about: the middle of its bounds (a text's point).
fn middle(prim: &Prim) -> P {
    match prim {
        Prim::Text { pos, .. } | Prim::Field { pos, .. } => *pos,
        Prim::PropertyBlock(b) => b.pos,
        _ => super::bounds_of(std::slice::from_ref(prim), std::iter::empty()).center(),
    }
}

/// The points of an element that a change moves, in a fixed order (a text: its point
/// and a point along its line).
fn points_of(prim: &Prim) -> Vec<P> {
    match prim {
        Prim::Line { a, b, .. } => vec![*a, *b],
        Prim::Poly { pts, .. } | Prim::Path { pts, .. } => pts.clone(),
        Prim::Curve { pts, handles, .. } => pts.iter().copied().chain(handles.iter().flatten().copied()).collect(),
        Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => corners.to_vec(),
        Prim::Circle { c, r, .. } => vec![*c, *c + P { x: *r, y: 0.0 }],
        Prim::Text { pos, size, angle, .. } | Prim::Field { pos, size, angle, .. } => vec![*pos, *pos + P { x: *size, y: 0.0 }.turned(angle.unwrap_or_default())],
        Prim::PropertyBlock(b) => vec![b.pos, b.pos + P { x: b.size, y: 0.0 }.turned(b.angle)],
        Prim::When { draw, .. } => points_of(draw),
    }
}

/// The line of an element that has one (width and kind; a width of 0 is the usual one).
pub fn style_of(prim: &Prim) -> Option<super::LineStyle> {
    match prim.plain() {
        Prim::Line { width, dashed, .. } | Prim::Poly { width, dashed, .. } | Prim::Path { width, dashed, .. } | Prim::Circle { width, dashed, .. } => Some(super::LineStyle { width: *width, dash: *dashed }),
        Prim::Curve { style, .. } => Some(*style),
        _ => None,
    }
}

/// Gives the element `prim` the line `s`, when it has one.
pub fn set_style(prim: &mut Prim, s: super::LineStyle) {
    match prim.plain_mut() {
        Prim::Line { width, dashed, .. } | Prim::Poly { width, dashed, .. } | Prim::Path { width, dashed, .. } | Prim::Circle { width, dashed, .. } => {
            *width = s.width;
            *dashed = s.dash;
        }
        Prim::Curve { style, .. } => *style = s,
        _ => {}
    }
}

/// `prim` with the change `ch`.
pub fn apply(prim: &Prim, ch: &Change) -> Prim {
    if let Prim::When { when, draw } = prim {
        return Prim::When { when: when.clone(), draw: Box::new(apply(draw, ch)) };
    }
    let c = middle(prim);
    let [a, b, cc, d] = ch.matrix;
    let at = |q: P| {
        let v = q - c;
        c + P { x: a * v.x + b * v.y, y: cc * v.x + d * v.y } + ch.shift
    };
    let scale = (a * d - b * cc).abs().sqrt();
    // The angle the matrix turns by, as `P::turned` counts it.
    let turn = (-cc).atan2(a).to_degrees();
    let mut n = prim.clone();
    if let Some(s) = ch.style {
        set_style(&mut n, s);
    }
    if let (Some(f), Prim::Poly { fill, .. } | Prim::Path { fill, .. } | Prim::Curve { fill, .. } | Prim::Circle { fill, .. }) = (ch.fill, &mut n) {
        *fill = f;
    }
    match &mut n {
        Prim::Line { a, b, .. } => {
            *a = at(*a);
            *b = at(*b);
        }
        Prim::Poly { pts, .. } | Prim::Path { pts, .. } => pts.iter_mut().for_each(|q| *q = at(*q)),
        Prim::Curve { pts, handles, .. } => pts.iter_mut().chain(handles.iter_mut().flatten()).for_each(|q| *q = at(*q)),
        Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => corners.iter_mut().for_each(|q| *q = at(*q)),
        Prim::Circle { c: m, r, .. } => {
            *m = at(*m);
            *r *= scale;
        }
        Prim::Text { pos, size, angle, .. } | Prim::Field { pos, size, angle, .. } => {
            *pos = at(*pos);
            *size *= scale;
            let t = (angle.unwrap_or_default() + turn).rem_euclid(360.0);
            *angle = (t.abs() > 1e-3 && (t - 360.0).abs() > 1e-3).then_some(t);
        }
        Prim::PropertyBlock(bl) => {
            bl.pos = at(bl.pos);
            bl.size *= scale;
            bl.angle = (bl.angle + turn).rem_euclid(360.0);
        }
        Prim::When { .. } => {}
    }
    n
}

/// The changes several options make to one element `original`, in the order of the
/// options, as one: what they change of it is combined (one turns it, another gives it
/// a dashed line: both); where two change the same property (place, line width, line
/// type, fill), the later option wins.
pub fn merged(original: &Prim, changes: &[&Change]) -> Change {
    let base = style_of(original).unwrap_or_default();
    let mut out = Change { element: changes.first().map(|c| c.element.clone()).unwrap_or_default(), ..Default::default() };
    let mut style: Option<super::LineStyle> = None;
    for c in changes {
        if c.moves() {
            out.matrix = c.matrix;
            out.shift = c.shift;
        }
        if let Some(s) = c.style {
            let st = style.get_or_insert(base);
            if s.width != base.width {
                st.width = s.width;
            }
            if s.dash != base.dash {
                st.dash = s.dash;
            }
        }
        if c.fill.is_some() {
            out.fill = c.fill;
        }
    }
    out.style = style.filter(|s| *s != base);
    out
}

/// The change that makes `original` into `edited` (an element moved, turned or sized as a
/// whole, its line changed): the best fitting move, turn and size of its points; none
/// when they are not the same kind of element.
pub fn fit(original: &Prim, edited: &Prim) -> Option<Change> {
    let (xs, ys) = (points_of(original), points_of(edited));
    if xs.len() != ys.len() || xs.is_empty() || std::mem::discriminant(original) != std::mem::discriminant(edited) {
        return None;
    }
    let c = middle(original);
    let n = xs.len() as f32;
    let mx = xs.iter().fold(P::default(), |s, q| s + (*q - c)) * (1.0 / n);
    let my = ys.iter().fold(P::default(), |s, q| s + (*q - c)) * (1.0 / n);
    // A turn and an even size (a + b i) from the centred points.
    let (mut sa, mut sb, mut ss) = (0.0f32, 0.0f32, 0.0f32);
    for (x, y) in xs.iter().zip(&ys) {
        let (u, v) = (*x - c - mx, *y - c - my);
        sa += u.x * v.x + u.y * v.y;
        sb += u.x * v.y - u.y * v.x;
        ss += u.x * u.x + u.y * u.y;
    }
    let (a, b) = if ss > 1e-9 { (sa / ss, sb / ss) } else { (1.0, 0.0) };
    let matrix = [a, -b, b, a];
    let turned_mean = P { x: a * mx.x - b * mx.y, y: b * mx.x + a * mx.y };
    let shift = my - turned_mean;
    let round = |v: f32| (v * 1e4).round() / 1e4;
    let style = style_of(edited).filter(|s1| style_of(original).is_some_and(|s0| s0 != *s1));
    let fill_of = |p: &Prim| match p {
        Prim::Poly { fill, .. } | Prim::Path { fill, .. } | Prim::Curve { fill, .. } | Prim::Circle { fill, .. } => Some(*fill),
        _ => None,
    };
    let fill = fill_of(edited).filter(|f| fill_of(original) != Some(*f));
    Some(Change { element: Element::default(), matrix: matrix.map(round), shift: P { x: round(shift.x), y: round(shift.y) }, style, fill })
}

/// An element of a symbol with layers: element `index` of the common graphics (`layer`
/// empty) or of the variant layer `layer`, named `id` there (`UserSymbol::ids`). The name
/// is what lasts: [`name_elements`] sets the index from it after elements were deleted or
/// reordered; the index is what drawing uses.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Element {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub layer: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub index: usize,
}

impl Element {
    /// The same place: layer and index (the name aside, see [`name_elements`]).
    pub fn same(&self, o: &Element) -> bool {
        self.layer == o.layer && self.index == o.index
    }
}

/// What a drawing of a family built on another holds itself (review R59.2: a drawing inherits
/// element by element, as the bodies of the 3D model do): every other element, layer and
/// connection point is taken over from the drawing of the base family. An element is named
/// `[place, id]`: the place empty for the common graphics, else that of its layer
/// (`families::drawings::inherit::place`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Inherited {
    /// The drawing is the family's own as a whole (made so, or its elements taken over
    /// cannot be said one by one); nothing is taken over.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub whole: bool,
    /// Elements of the base drawn changed.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<[String; 2]>,
    /// Elements drawn here only.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<[String; 2]>,
    /// Elements of the base not drawn here (deleted here: hidden in this family only).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<[String; 2]>,
    /// Layers whose settings are its own, by place.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<String>,
    /// Connection points changed or added (by name) and those of the base not drawn here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden_pins: Vec<String>,
    /// The rest of the drawing (letter, function, rules, zero point on the wall) is its own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rest: bool,
}

/// The number of a name `e<n>`.
fn id_number(id: &str) -> Option<u64> {
    id.strip_prefix('e')?.parse().ok()
}

/// The size of one piece of a drawing (x, y): what is drawn for a device of one piece – the
/// common graphics `base`, the layers drawn always and the connection points `pins` – as
/// `openecraft_parts::bodies::piece_size` is for the 3D model.
pub fn piece_size(base: &[Prim], layers: &[SymbolLayer], pins: impl Iterator<Item = P>) -> P {
    let mut all: Vec<Prim> = base.to_vec();
    for l in layers.iter().filter(|l| base_like(l)) {
        all.extend(per_count(l, 1).prims);
    }
    let b = crate::symbols::bounds_of(&all, pins);
    if b.is_valid() { P { x: b.max.x - b.min.x, y: b.max.y - b.min.y } } else { P::default() }
}

/// Works the step of every layer whose step has names (`steps`, review R55.14) out with the
/// size of one piece of the drawing (`piece`), the one computation of a step of `repeat`
/// (`named_step`) that the bodies use too.
pub fn follow_steps(layers: &mut [SymbolLayer], piece: P) {
    for l in layers.iter_mut().filter(|l| !openecraft_parts::repeat::no_steps(&l.steps)) {
        let (r, by) = repeat_of(l);
        if r == Repeat::Once {
            continue;
        }
        let s = openecraft_parts::repeat::named_step([by.x, by.y, 0.0], &l.steps, &Default::default(), [piece.x, piece.y, 0.0], None);
        set_repeat(l, r, P { x: s[0], y: s[1] });
    }
}

/// Gives every element of the common graphics and of the layers of `u` a name of its own
/// (`e1`, `e2`, …, unique in the symbol; names there are kept) and points what the option
/// layers hide or change at their elements by name: an element known by its index only
/// (saved by an earlier version) takes the name of the element there, one known by name
/// takes the index of that element now, one whose element is gone is dropped. `ids` are the
/// names of the `count` elements of the common graphics (`UserSymbol::name_elements`).
pub fn name_elements(ids: &mut Vec<String>, count: usize, layers: &mut [SymbolLayer]) {
    let mut next = ids.iter().chain(layers.iter().flat_map(|l| l.ids.iter())).filter_map(|i| id_number(i)).max().unwrap_or(0) + 1;
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut name = |ids: &mut Vec<String>, n: usize| {
        ids.truncate(n);
        for id in ids.iter_mut() {
            if id.is_empty() || !seen.insert(id.clone()) {
                *id = format!("e{next}");
                next += 1;
                seen.insert(id.clone());
            }
        }
        while ids.len() < n {
            let id = format!("e{next}");
            next += 1;
            seen.insert(id.clone());
            ids.push(id);
        }
    };
    name(ids, count);
    for l in layers.iter_mut() {
        name(&mut l.ids, l.prims.len());
    }
    // The names of the elements where options can point: the common graphics, the variants.
    let mut places: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
    places.insert(String::new(), ids.clone());
    // Review R48 M1: also the layers of the base form with a condition of their own (what
    // is repeated per piece), so that a value hides or changes their elements too.
    for l in layers.iter().filter(|l| l.role == LayerRole::Variant || base_like(l)) {
        places.entry(l.key.clone()).or_insert_with(|| l.ids.clone());
    }
    let fix = |e: &mut Element| -> bool {
        let Some(ids) = places.get(&e.layer) else { return false };
        if e.id.is_empty() {
            match ids.get(e.index) {
                Some(id) => e.id.clone_from(id),
                None => return false,
            }
        }
        match ids.iter().position(|i| *i == e.id) {
            Some(i) => {
                e.index = i;
                true
            }
            None => false,
        }
    };
    for l in layers.iter_mut() {
        l.hides.retain_mut(|e| fix(e));
        l.changes.retain_mut(|c| fix(&mut c.element));
    }
}

/// The variant shown for `variant`: the layer of that key, otherwise the first variant layer.
pub fn variant_of<'a>(layers: &'a [SymbolLayer], variant: &str) -> Option<&'a SymbolLayer> {
    let mut list = layers.iter().filter(|l| l.role == LayerRole::Variant);
    let first = list.clone().next();
    list.find(|l| l.key == variant).or(first)
}

/// The key of an option layer drawn by a condition on the number of the device (the
/// variant of a family with a number): `count>1` is drawn from two on.
pub const COUNT_ABOVE: &str = "count>";

/// The placeholder of the number of the device in the texts of a symbol.
pub const COUNT_TEXT: &str = "{count}";

/// The word after the number of the layer of the stroke with the number (see [`count_above`]).
pub const COUNT_MARK: &str = "mark";

/// The number `n` of a layer of the condition "from `n + 1` pieces on" (`count>n`); a word
/// after it names a layer of its own of the same condition (`count>1 mark`: the stroke
/// with the number of a socket outlet, not repeated with the layer `count>1`, R36).
pub fn count_above(key: &str) -> Option<u32> {
    let rest = key.strip_prefix(COUNT_ABOVE)?.trim_start();
    let digits: &str = &rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())];
    digits.parse().ok()
}

/// The number a variant is (families with a number: the variants `1`, `2`, …).
pub fn count(variant: &str) -> Option<u32> {
    variant.parse().ok()
}

/// Whether `key` can be the key of a variant of its own (review P21): not a number, which is
/// always a number of pieces ([`count`]), so that the two are never taken for each other.
pub fn own_variant_key(key: &str) -> bool {
    !key.trim().is_empty() && count(key.trim()).is_none()
}

/// The texts of `prims` with the placeholders `{key}` of `values` filled in (the values
/// of the parameters of a device family: `{Degree of protection}`, `{count}`).
pub fn fill_texts(prims: &mut [Prim], values: &std::collections::BTreeMap<String, String>) {
    for q in prims {
        if let Prim::Text { text, .. } = q {
            if text.contains('{') {
                for (k, v) in values {
                    let place = format!("{{{k}}}");
                    if text.contains(&place) {
                        *text = text.replace(&place, v);
                    }
                }
            }
        }
    }
}

/// The number of `variant` (a family with a number) put into the texts of `prims` in
/// place of `{count}`: the pictures of the rows show the number they are drawn for.
pub fn fill_count(prims: &mut [Prim], variant: &str) {
    if let Some(n) = count(variant) {
        fill_texts(prims, &std::collections::BTreeMap::from([("count".to_string(), n.to_string())]));
    }
}

/// Indices of the layers drawn for a variant and options, bottom first.
pub fn visible(layers: &[SymbolLayer], variant: &str, options: &[String]) -> Vec<usize> {
    let mut on = vec![false; layers.len()];
    let chosen = variant_of(layers, variant).map(|l| l.key.as_str()).unwrap_or_default();
    // The variants the chosen one is drawn over, down to the common graphics (each once).
    let mut todo = vec![chosen];
    while let Some(key) = todo.pop() {
        let Some(i) = layers.iter().position(|l| l.role == LayerRole::Variant && l.key == key && !key.is_empty()) else { continue };
        if on[i] {
            continue;
        }
        on[i] = true;
        todo.push(&layers[i].base);
        todo.extend(layers[i].more.iter().map(String::as_str));
    }
    // Layers shown by a condition on the number (`count>1`: from two outlets on).
    let n = count(variant);
    for (i, l) in layers.iter().enumerate() {
        if let Some(min) = count_above(&l.key) {
            on[i] = l.role == LayerRole::Option && n.is_some_and(|n| n > min);
        }
    }
    for option in options.iter().filter(|o| !o.starts_with(COUNT_ABOVE)) {
        let own = layers.iter().position(|l| l.role == LayerRole::Option && &l.key == option && !l.variant.is_empty() && l.variant == chosen);
        let general = || layers.iter().position(|l| l.role == LayerRole::Option && &l.key == option && l.variant.is_empty());
        if let Some(i) = own.or_else(general) {
            on[i] = true;
            // A change takes the place of the variant's own layer.
            if layers[i].replaces {
                if let Some(v) = layers.iter().position(|l| l.role == LayerRole::Variant && l.key == chosen) {
                    on[v] = false;
                }
            }
        }
    }
    // Layers with a condition of their own (concept v2 3.2).
    if layers.iter().any(|l| !l.when.is_empty()) {
        let values = values_of(layers, variant, options);
        for (i, l) in layers.iter().enumerate().filter(|(_, l)| !l.when.is_empty()) {
            on[i] = openecraft_parts::bodies::holds(&l.when, &values);
        }
    }
    (0..layers.len()).filter(|i| on[*i]).collect()
}

/// The zero point of the drawing for a variant and options (review R43.7): that of the
/// topmost layer shown that has one of its own; `None`: the origin of the drawing.
pub fn origin(layers: &[SymbolLayer], variant: &str, options: &[String]) -> Option<P> {
    visible(layers, variant, options).into_iter().rev().find_map(|i| layers[i].origin)
}

/// What the conditions of layers see for a variant and options (concept v2 3.2): `count`
/// (the number the variant is, else 1), the variant chosen and each option (and constant
/// named among them, `name` or `name=value`) as 1.
pub fn values_of(layers: &[SymbolLayer], variant: &str, options: &[String]) -> openecraft_parts::bodies::Values {
    let mut v = openecraft_parts::bodies::Values::new();
    v.insert("count".into(), count(variant).unwrap_or(1) as f32);
    if let Some(l) = variant_of(layers, variant) {
        v.insert(l.key.clone(), 1.0);
    } else if !variant.is_empty() && count(variant).is_none() {
        v.insert(variant.to_string(), 1.0);
    }
    for o in options {
        match o.split_once('=') {
            Some((k, n)) => {
                v.insert(k.trim().to_string(), n.trim().parse().unwrap_or(0.0));
            }
            None => {
                v.insert(o.clone(), 1.0);
            }
        }
    }
    v
}

/// The condition layer `l` is drawn under, as the terms of a body's condition (concept v2
/// 3.2): its own, else `count>n` for a layer of the number, the key of an option (with the
/// variant it is drawn for), the key of a variant. `None` for a variant layer, whose
/// drawing builds on other variants and cannot be said as a condition alone.
pub fn condition(l: &SymbolLayer) -> Option<Vec<String>> {
    if !l.when.is_empty() {
        return Some(l.when.clone());
    }
    match l.role {
        LayerRole::Variant => None,
        LayerRole::Option => {
            if let Some(n) = count_above(&l.key) {
                return Some(vec![format!("count>{n}")]);
            }
            let mut out = vec![l.key.clone()];
            if !l.variant.is_empty() {
                out.push(l.variant.clone());
            }
            Some(out)
        }
    }
}

/// How the elements of a layer follow the number of the device (concept v2 0.2), the same
/// four ways as a body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Once,
    PerPiece,
    Grows,
    After,
}

/// How layer `l` follows the number, with its offset.
pub fn repeat_of(l: &SymbolLayer) -> (Repeat, P) {
    match (l.repeat, l.grow, l.after) {
        (Some(s), _, _) => (Repeat::PerPiece, s),
        (_, Some(g), _) => (Repeat::Grows, g),
        (_, _, Some(a)) => (Repeat::After, a),
        _ => (Repeat::Once, P::default()),
    }
}

/// Lets layer `l` follow the number as `r` with offset `by`.
pub fn set_repeat(l: &mut SymbolLayer, r: Repeat, by: P) {
    l.repeat = (r == Repeat::PerPiece).then_some(by);
    l.grow = (r == Repeat::Grows).then_some(by);
    l.after = (r == Repeat::After).then_some(by);
}

/// The key of a layer of a condition of its own (concept v2 3.2): `?1`, `?2`, …
pub const WHEN_LAYER: char = '?';

/// The layer of `u` drawn under condition `when` that follows the number as `r` with offset
/// `by` (concept v2 3.2: one layer for each condition and way of repeating), put in when it
/// is not there; gives its index, `None` for no condition repeated once (the common
/// graphics). A plain option layer serves its own key (`[ip55]` drawn once: layer `ip55`).
pub fn layer_for(layers: &mut Vec<SymbolLayer>, when: &[String], r: Repeat, by: P) -> Option<usize> {
    let when: Vec<String> = when.iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
    if when.is_empty() && r == Repeat::Once {
        return None;
    }
    let same_repeat = |l: &SymbolLayer| {
        let (lr, lb) = repeat_of(l);
        lr == r && (r == Repeat::Once || (lb.x - by.x).abs() < 1e-4 && (lb.y - by.y).abs() < 1e-4)
    };
    if let Some(i) = layers.iter().position(|l| !l.group && condition(l).is_some_and(|c| c == when) && l.variant.is_empty() && !l.replaces && same_repeat(l)) {
        return Some(i);
    }
    let n = (1..).find(|n| !layers.iter().any(|l| l.key == format!("{WHEN_LAYER}{n}"))).unwrap_or(1);
    let mut l = SymbolLayer { key: format!("{WHEN_LAYER}{n}"), name: when.join(" · "), role: LayerRole::Option, when: if when.is_empty() { vec![] } else { when }, ..Default::default() };
    // A layer repeated without a condition is drawn always.
    if l.when.is_empty() {
        l.when = vec![ALWAYS.into()];
    }
    set_repeat(&mut l, r, by);
    layers.push(l);
    Some(layers.len() - 1)
}

/// The term that always holds: the condition of a layer drawn always that is not the
/// common graphics (a group without a condition, an element repeated without one).
pub const ALWAYS: &str = "count>=1";

/// Condition `when` as a user sees it: without [`ALWAYS`].
pub fn shown_condition(when: &[String]) -> Vec<String> {
    when.iter().filter(|t| t.trim() != ALWAYS).cloned().collect()
}

/// Whether layer `l` only holds elements repeated without a condition of their own: in the
/// editor they belong to the base form (concept v2 0.4: repeating is a property of the
/// element, not a layer), its key `?n` is never shown.
pub fn base_like(l: &SymbolLayer) -> bool {
    l.key.starts_with(WHEN_LAYER) && !l.group && l.role == LayerRole::Option && l.variant.is_empty() && condition(l).is_some_and(|w| shown_condition(&w).is_empty())
}

/// Element `index` of layer `from` (`None`: the common graphics) put under condition `when`
/// and repeated as `r` by `by` (concept v2 3.2, 3.4): moved to the layer of that condition
/// and repetition, made when it is not there; layers of a condition of their own left
/// empty go. Gives the layer it is on now and its index there.
pub fn set_element_condition(base: &mut Vec<Prim>, ids: &mut Vec<String>, layers: &mut Vec<SymbolLayer>, (from, index): (Option<usize>, usize), when: &[String], (r, by): (Repeat, P)) -> Option<(Option<usize>, usize)> {
    let to = layer_for(layers, when, r, by);
    let at = if from == to { index } else { move_element(base, ids, layers, (from, index), to)? };
    let key = to.map(|t| layers[t].key.clone());
    drop_empty(layers);
    let to = key.and_then(|k| layers.iter().position(|l| l.key == k && (l.role == LayerRole::Option)));
    Some((to, at))
}

/// A new group of the user in `layers` (concept v2 0.8): named `name`, drawn while `when`
/// holds (empty: always); gives its index.
pub fn new_group(layers: &mut Vec<SymbolLayer>, name: &str, when: &[String]) -> usize {
    let n = (1..).find(|n| !layers.iter().any(|l| l.key == format!("{WHEN_LAYER}{n}"))).unwrap_or(1);
    let when = if when.is_empty() { vec![ALWAYS.to_string()] } else { when.to_vec() };
    layers.push(SymbolLayer { key: format!("{WHEN_LAYER}{n}"), name: name.into(), role: LayerRole::Option, when, group: true, ..Default::default() });
    layers.len() - 1
}

/// Takes layers of a condition of their own that hold no element any more out of `layers`
/// (not the groups of the user).
pub fn drop_empty(layers: &mut Vec<SymbolLayer>) {
    layers.retain(|l| !(l.key.starts_with(WHEN_LAYER) && !l.group && l.prims.is_empty() && l.pins.is_empty()));
}

/// `prim` with each of its points `f` of the point (moved, not turned or sized).
pub fn map_points(prim: &Prim, f: &dyn Fn(P) -> P) -> Prim {
    let mut n = prim.clone();
    match &mut n {
        Prim::Line { a, b, .. } => {
            *a = f(*a);
            *b = f(*b);
        }
        Prim::Poly { pts, .. } | Prim::Path { pts, .. } => pts.iter_mut().for_each(|q| *q = f(*q)),
        Prim::Curve { pts, handles, .. } => pts.iter_mut().chain(handles.iter_mut().flatten()).for_each(|q| *q = f(*q)),
        Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => corners.iter_mut().for_each(|q| *q = f(*q)),
        Prim::Circle { c, .. } => *c = f(*c),
        Prim::Text { pos, .. } | Prim::Field { pos, .. } => *pos = f(*pos),
        Prim::PropertyBlock(bl) => bl.pos = f(bl.pos),
        Prim::When { when, draw } => return Prim::When { when: when.clone(), draw: Box::new(map_points(draw, f)) },
    }
    n
}

/// Layer `l` as drawn for a device of number `n`: grown, and repeated (the copies after
/// its own elements, so that what options hide or change of it keeps its place).
pub fn per_count(l: &SymbolLayer, n: u32) -> SymbolLayer {
    use openecraft_parts::repeat::{instances, Mode};
    let mut out = l.clone();
    let values = openecraft_parts::bodies::Values::from([("count".to_string(), n as f32)]);
    let three = |p: P| [p.x, p.y, 0.0];
    if let Some(g) = l.grow {
        for c in instances(Mode::Grows, "", &values, three(g)) {
            let grow = |q: P| P { x: if q.x > 1e-4 { q.x + c.grow[0] } else { q.x }, y: if q.y > 1e-4 { q.y + c.grow[1] } else { q.y } };
            out.prims = out.prims.iter().map(|q| map_points(q, &grow)).collect();
        }
    }
    if let Some(a) = l.after {
        for c in instances(Mode::After, "", &values, three(a)) {
            let by = P { x: c.offset[0], y: c.offset[1] };
            out.prims = out.prims.iter().map(|q| map_points(q, &|x| x + by)).collect();
        }
    }
    if let Some(step) = l.repeat {
        let one = std::mem::take(&mut out.prims);
        for c in instances(Mode::PerPiece, "", &values, three(step)) {
            let by = P { x: c.offset[0], y: c.offset[1] };
            out.prims.extend(one.iter().map(|q| if c.n == 1 { q.clone() } else { map_points(q, &|x| x + by) }));
        }
    }
    out
}

/// The further pieces (from the second on) of the layers shown for `variant` and `options` that
/// are repeated per piece: what the number adds by computing, shown paler than what is edited
/// on a drawing area (review R55.9, in 2D as the further pieces of a body in 3D).
pub fn further_pieces(layers: &[SymbolLayer], variant: &str, options: &[String]) -> Vec<Prim> {
    let Some(n) = count(variant).filter(|n| *n > 1) else { return Vec::new() };
    visible(layers, variant, options)
        .into_iter()
        .filter(|j| layers[*j].repeat.is_some())
        .flat_map(|j| {
            let one = per_count(&layers[j], 1).prims.len();
            per_count(&layers[j], n).prims.into_iter().skip(one)
        })
        .collect()
}

/// The connection points of the further pieces (from the second on) of the layers shown for
/// `variant` and `options` repeated per piece, as rings with their names: seen pale with the
/// further pieces (decision A-R57: only a connection repeated itself is seen in its copies, in
/// 2D as in 3D). The copies of [`pin_copies`], the one computation of places and names (B6).
pub fn further_pins(layers: &[SymbolLayer], variant: &str, options: &[String]) -> Vec<Prim> {
    pin_copies(layers, variant, options).into_iter().filter(|c| c.piece > 1).flat_map(|c| pin_ring(c.pin.pos, &c.pin.label)).collect()
}

/// The further pieces and their connection points ([`further_pieces`], [`further_pins`]) put
/// after `under`, the context of a drawing area (review R55.9): where they are among them, to
/// be drawn as further pieces (B19, as in 3D and the legend).
pub fn further_into(under: &mut Vec<Prim>, layers: &[SymbolLayer], variant: &str, options: &[String]) -> std::ops::Range<usize> {
    let from = under.len();
    under.extend(further_pieces(layers, variant, options).into_iter().chain(further_pins(layers, variant, options)));
    from..under.len()
}

/// What each element of [`further_into`] is a copy of, in the same order (review R58.2: a further
/// piece clicked in 2D chooses what it repeats, as in 3D): the layer, a connection point or an
/// element, its index there and the piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FurtherSource {
    pub layer: usize,
    pub pin: bool,
    pub index: usize,
    pub piece: usize,
}

/// The sources of the elements [`further_into`] adds, one for each.
pub fn further_sources(layers: &[SymbolLayer], variant: &str, options: &[String]) -> Vec<FurtherSource> {
    let Some(n) = count(variant).filter(|n| *n > 1) else { return Vec::new() };
    let shown = visible(layers, variant, options);
    let mut out = Vec::new();
    for j in shown.iter().copied().filter(|j| layers[*j].repeat.is_some()) {
        let one = per_count(&layers[j], 1).prims.len();
        let all = per_count(&layers[j], n).prims.len();
        out.extend((one..all).map(|t| FurtherSource { layer: j, pin: false, index: t % one.max(1), piece: t / one.max(1) + 1 }));
    }
    for c in pin_copies(layers, variant, options).into_iter().filter(|c| c.piece > 1) {
        let index = layers[c.layer].pins.iter().position(|x| piece_name(&x.label, c.piece) == c.pin.label).unwrap_or(0);
        let rings = pin_ring(c.pin.pos, &c.pin.label).len();
        out.extend(std::iter::repeat_n(FurtherSource { layer: c.layer, pin: true, index, piece: c.piece }, rings));
    }
    out
}

/// A connection point drawn around a drawing edited: a small ring at `c` with its name
/// `label` beside it (the context, the further pieces).
pub fn pin_ring(c: P, label: &str) -> Vec<Prim> {
    let text = (!label.is_empty()).then(|| Prim::Text { pos: c + PIN_LABEL, text: label.to_string(), size: 1.6, anchor: super::Anchor::Left, angle: None, color: None, valign: super::VAlign::Middle, width_factor: 1.0 });
    std::iter::once(Prim::Circle { c, r: PIN_RING, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }).chain(text).collect()
}

const PIN_RING: f32 = 0.7;
const PIN_LABEL: P = P { x: 1.0, y: -0.9 };

/// Whether element `i` of `prims` is the name of a connection point as [`pin_ring`] draws it
/// (review R38.18, B19.5: drawn in the colour of texts whatever mark its point has).
pub fn is_pin_label(prims: &[Prim], i: usize) -> bool {
    match (i.checked_sub(1).and_then(|k| prims.get(k)), prims.get(i)) {
        (Some(Prim::Circle { c, r, fill: false, .. }), Some(Prim::Text { pos, .. })) => (*r - PIN_RING).abs() < 1e-6 && pos.same(*c + PIN_LABEL),
        _ => false,
    }
}

/// The name connection point `label` of layer `l` is shown with in the first piece: per
/// piece the name of piece 1 (L gives L1, as the model and the outputs name it), else as it is.
pub fn first_piece_name(l: &SymbolLayer, label: &str) -> String {
    if repeat_of(l).0 == Repeat::PerPiece { piece_name(label, 1) } else { label.to_string() }
}

/// Rules on the elements of a drawing (review R48, level Expert): visible, moved, its text,
/// with the names of the values the conditions read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ElementRules {
    /// What the keys of the variants and options are called in the conditions: `Name=Value`
    /// of a choice (`Schutzart=IP44`), the name of a yes / no parameter (`USB`).
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub names: std::collections::BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub list: Vec<ElementRule>,
    /// The rules on the connection points of the common graphics: the line stub of the plan
    /// symbol (B1.13), visible and where it is.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<PinRule>,
    /// The rules on the zero point of the drawing (B23.7): where it is (`at`: `x; y`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub zero: Vec<openecraft_parts::rules::Rule>,
}

impl ElementRules {
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The values the conditions see for a variant and options: those of the layers
    /// ([`values_of`]) and the names of [`ElementRules::names`].
    pub fn values(&self, layers: &[SymbolLayer], variant: &str, options: &[String]) -> openecraft_parts::bodies::Values {
        let mut v = values_of(layers, variant, options);
        for (key, name) in &self.names {
            let on = if key == variant || options.contains(key) { 1.0 } else { 0.0 };
            let e = v.entry(name.clone()).or_insert(0.0);
            *e = e.max(on);
        }
        v
    }

    /// Connection point `i` of the common graphics taken away: its rules with it, those of the
    /// points after it follow them.
    pub fn pin_removed(&mut self, i: usize) {
        self.pins.retain(|r| r.pin != i);
        self.pins.iter_mut().filter(|r| r.pin > i).for_each(|r| r.pin -= 1);
    }

    /// The rules of connection point `i` of the common graphics.
    pub fn of_pin(&self, i: usize) -> Vec<&openecraft_parts::rules::Rule> {
        self.pins.iter().filter(|r| r.pin == i).map(|r| &r.rule).collect()
    }

    /// Where connection point `i` at `pos` is for `values` as its rules say (B1.13): `None`
    /// where a rule on `visible` hides it, else its place (`at`: `x; y`, a part left out
    /// stays).
    pub fn pin_at(&self, i: usize, pos: P, values: &openecraft_parts::bodies::Values) -> Option<P> {
        use openecraft_parts::rules as r;
        let rules: Vec<openecraft_parts::rules::Rule> = self.of_pin(i).into_iter().cloned().collect();
        if rules.is_empty() {
            return Some(pos);
        }
        if !r::flag(&rules, r::VISIBLE, values, true) {
            return None;
        }
        Some(P { x: r::number(&rules, r::AT, Some(0), values, pos.x), y: r::number(&rules, r::AT, Some(1), values, pos.y) })
    }

    /// Where the zero point of the drawing is for `values` as its rules say (B23.7); `None`
    /// where no rule holds (then the zero point of the layers counts).
    pub fn zero_at(&self, values: &openecraft_parts::bodies::Values) -> Option<P> {
        use openecraft_parts::rules as r;
        r::applying(&self.zero, r::AT, None, values)?;
        Some(P { x: r::number(&self.zero, r::AT, Some(0), values, 0.0), y: r::number(&self.zero, r::AT, Some(1), values, 0.0) })
    }

    /// The rules of element `e`.
    pub fn of<'a>(&'a self, e: &Element) -> Vec<&'a openecraft_parts::rules::Rule> {
        self.list.iter().filter(|r| r.element.same(e)).map(|r| &r.rule).collect()
    }

    /// The graphics around an edited layer ([`around_of`]) as the rules make them for
    /// `values` (review R51.14): what a rule hides is left out, the rest moved or written
    /// as its rules say.
    pub fn applied_around(&self, around: Vec<(Option<Element>, Prim)>, values: &openecraft_parts::bodies::Values) -> Vec<(Option<Element>, Prim)> {
        if self.list.is_empty() {
            return around;
        }
        around
            .into_iter()
            .filter_map(|(e, q)| {
                let rules: Vec<openecraft_parts::rules::Rule> = e.as_ref().map(|e| self.of(e).into_iter().cloned().collect()).unwrap_or_default();
                if rules.is_empty() {
                    return Some((e, q));
                }
                ruled(&q, &rules, values).map(|q| (e, q))
            })
            .collect()
    }
}

/// A rule on an element of a drawing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ElementRule {
    pub element: Element,
    #[serde(flatten)]
    pub rule: openecraft_parts::rules::Rule,
}

/// A rule on a connection point of the common graphics of a drawing (B1.13).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PinRule {
    pub pin: usize,
    #[serde(flatten)]
    pub rule: openecraft_parts::rules::Rule,
}

/// Element `q` as rules `rules` make it for `values`: `None` where a rule on `visible` hides
/// it; moved by `shift` (`x; y`); a text by `text` (with `{…}` filled in).
pub fn ruled(q: &Prim, rules: &[openecraft_parts::rules::Rule], values: &openecraft_parts::bodies::Values) -> Option<Prim> {
    use openecraft_parts::rules as r;
    if !r::flag(rules, r::VISIBLE, values, true) {
        return None;
    }
    let mut out = q.clone();
    let d = P { x: r::number(rules, r::SHIFT, Some(0), values, 0.0), y: r::number(rules, r::SHIFT, Some(1), values, 0.0) };
    if d.x != 0.0 || d.y != 0.0 {
        out = map_points(&out, &|p| p + d);
    }
    if let Prim::Text { text, .. } = &mut out {
        if r::applying(rules, r::TEXT, None, values).is_some() {
            *text = r::text(rules, r::TEXT, values, text);
        }
    }
    // Review R50.11: its size (a factor along x and y, round the middle of its points) and
    // its colour by rules too.
    let f = P { x: r::number(rules, r::SIZE, Some(0), values, 1.0), y: r::number(rules, r::SIZE, Some(1), values, 1.0) };
    if f.x != 1.0 || f.y != 1.0 {
        let sum = std::cell::Cell::new((P { x: 0.0, y: 0.0 }, 0usize));
        map_points(&out, &|p| {
            let (s, n) = sum.get();
            sum.set((s + p, n + 1));
            p
        });
        let (s, n) = sum.get();
        let m = if n == 0 { P { x: 0.0, y: 0.0 } } else { P { x: s.x / n as f32, y: s.y / n as f32 } };
        out = map_points(&out, &|p| P { x: m.x + (p.x - m.x) * f.x, y: m.y + (p.y - m.y) * f.y });
    }
    if let Some(c) = r::applying(rules, r::COLOR, None, values).and_then(|x| r::color(&x.value)) {
        if let Prim::Path { color, .. } | Prim::Circle { color, .. } | Prim::Text { color, .. } = &mut out {
            *color = Some(c);
        }
    }
    Some(out)
}

/// The graphics drawn for a variant and options: the common ones and the visible layers,
/// without what the chosen options hide.
pub fn prims<'a>(base: &'a [Prim], layers: &[SymbolLayer], variant: &str, options: &[String]) -> Cow<'a, [Prim]> {
    prims_ruled(base, layers, variant, options, &ElementRules::default())
}

/// [`prims`] with the rules on the elements applied (review R48).
pub fn prims_ruled<'a>(base: &'a [Prim], layers: &[SymbolLayer], variant: &str, options: &[String], rules: &ElementRules) -> Cow<'a, [Prim]> {
    let shown = visible(layers, variant, options);
    if !rules.is_empty() {
        let values = rules.values(layers, variant, options);
        let all = if shown.is_empty() { base.iter().enumerate().map(|(index, q)| (Some(Element { layer: String::new(), id: String::new(), index }), Cow::Borrowed(q))).collect() } else { gather(base, layers, &shown, None) };
        let n = count(variant).map(|n| n.to_string());
        return Cow::Owned(
            all.into_iter()
                .filter_map(|(e, q)| {
                    let mine = e.as_ref().map(|e| rules.of(e)).unwrap_or_default();
                    let mut q = if mine.is_empty() { q.into_owned() } else { ruled(&q, &mine.into_iter().cloned().collect::<Vec<_>>(), &values)? };
                    if let (Prim::Text { text, .. }, Some(n)) = (&mut q, &n) {
                        *text = text.replace(COUNT_TEXT, n);
                    }
                    Some(q)
                })
                .collect(),
        );
    }
    if shown.is_empty() {
        return Cow::Borrowed(base);
    }
    // Layers repeated or grown by the number.
    let expanded: Vec<SymbolLayer>;
    let layers = match count(variant) {
        Some(n) if n > 1 && layers.iter().any(|l| l.repeat.is_some() || l.grow.is_some() || l.after.is_some()) => {
            expanded = layers.iter().map(|l| per_count(l, n)).collect();
            &expanded[..]
        }
        _ => layers,
    };
    let n = count(variant).map(|n| n.to_string());
    Cow::Owned(
        gather(base, layers, &shown, None)
            .into_iter()
            .map(|(_, q)| match (q.as_ref(), &n) {
                // The number of the device in its texts.
                (Prim::Text { text, .. }, Some(n)) if text.contains(COUNT_TEXT) => {
                    let mut q = q.into_owned();
                    if let Prim::Text { text, .. } = &mut q {
                        *text = text.replace(COUNT_TEXT, n);
                    }
                    q
                }
                _ => q.into_owned(),
            })
            .collect(),
    )
}

/// The elements of the common graphics and of the layers `shown` with where each is (the
/// layers of options have none: `None`), without those the layers among them (and `also`)
/// hide. Review R59.2: a variant hides and changes what it takes over as a value does.
fn gather<'a>(base: &'a [Prim], layers: &'a [SymbolLayer], shown: &[usize], also: Option<usize>) -> Vec<(Option<Element>, Cow<'a, Prim>)> {
    let hidden: Vec<&Element> = shown.iter().copied().chain(also).flat_map(|i| layers[i].hides.iter()).collect();
    // What the edited value changes is drawn on its layer while it is edited.
    let edited: Vec<&Element> = also.map(|i| layers[i].changes.iter().map(|c| &c.element).collect()).unwrap_or_default();
    let changes: Vec<&Change> = shown.iter().flat_map(|i| layers[*i].changes.iter()).collect();
    let keep = |e: &Element| !hidden.iter().any(|h| h.same(e)) && !edited.iter().any(|h| h.same(e));
    let draw = |e: &Option<Element>, q: &'a Prim| -> Cow<'a, Prim> {
        let mine: Vec<&Change> = e.as_ref().map(|e| changes.iter().copied().filter(|c| c.element.same(e)).collect()).unwrap_or_default();
        match mine.as_slice() {
            [] => Cow::Borrowed(q),
            [c] => Cow::Owned(apply(q, c)),
            several => Cow::Owned(apply(q, &merged(q, several))),
        }
    };
    let mut out: Vec<(Option<Element>, Cow<'a, Prim>)> = Vec::new();
    for (index, q) in base.iter().enumerate() {
        let at = Some(Element { layer: String::new(), id: String::new(), index });
        if at.as_ref().is_none_or(keep) {
            let d = draw(&at, q);
            out.push((at, d));
        }
    }
    for &i in shown {
        let l = &layers[i];
        for (index, q) in l.prims.iter().enumerate() {
            // A copy of an element repeated per piece is that element (review R48 M1).
            let at = (l.role == LayerRole::Variant || base_like(l)).then(|| {
                let index = if l.ids.is_empty() { index } else { index % l.ids.len() };
                Element { layer: l.key.clone(), id: l.ids.get(index).cloned().unwrap_or_default(), index }
            });
            if at.as_ref().is_none_or(keep) {
                let d = draw(&at, q);
                out.push((at, d));
            }
        }
    }
    out
}

/// The elements the layers shown for `variant` and `options` hide (a value or a variant: review
/// R59.2, as the bodies a value hides): what [`prims`] leaves out by them, each once.
pub fn hidden_by(base: &[Prim], layers: &[SymbolLayer], variant: &str, options: &[String]) -> Vec<(Element, Prim)> {
    let shown = visible(layers, variant, options);
    let mut out: Vec<(Element, Prim)> = Vec::new();
    for e in shown.iter().flat_map(|i| layers[*i].hides.iter()) {
        let drawn = e.layer.is_empty() || layers.iter().position(|l| l.key == e.layer && (l.role == LayerRole::Variant || base_like(l))).is_some_and(|j| shown.contains(&j));
        if let (true, Some(q), false) = (drawn, element(base, layers, e), out.iter().any(|(x, _)| x.same(e))) {
            out.push((e.clone(), q.clone()));
        }
    }
    out
}

/// The variants layer `i` is drawn over (its base first).
pub fn bases(l: &SymbolLayer) -> Vec<String> {
    std::iter::once(&l.base).chain(&l.more).filter(|k| !k.is_empty()).cloned().collect()
}

/// Lets layer `i` inherit from the variants `keys` (none: the common graphics only):
/// only from variant layers under it (before it in the list); others, and keys that
/// would draw it again (a cycle), are left out.
pub fn set_bases(layers: &mut [SymbolLayer], i: usize, keys: &[String]) {
    let Some(me) = layers.get(i).map(|l| l.key.clone()) else { return };
    let mut ok: Vec<String> = Vec::new();
    for k in keys {
        if ok.contains(k) || *k == me || !layers[..i].iter().any(|l| l.role == LayerRole::Variant && &l.key == k) {
            continue;
        }
        // A cycle: the variant `k` is drawn over `me` already.
        let over = visible(layers, k, &[]);
        if over.iter().any(|j| layers[*j].key == me) {
            continue;
        }
        ok.push(k.clone());
    }
    let l = &mut layers[i];
    l.base = ok.first().cloned().unwrap_or_default();
    l.more = ok.into_iter().skip(1).collect();
}

/// Marks the variant in the key of a symbol with layers: `key#variant+option+option`.
pub const VARIANT_MARK: char = '#';

/// Whether a layer adds connection points: then each variant is a symbol of its own.
pub fn has_pins(layers: &[SymbolLayer]) -> bool {
    layers.iter().any(|l| !l.pins.is_empty())
}

/// The key of symbol `base` as `variant` with `options`.
pub fn variant_key(base: &str, variant: &str, options: &[String]) -> String {
    let mut k = format!("{base}{VARIANT_MARK}{variant}");
    for o in options {
        k.push('+');
        k.push_str(o);
    }
    k
}

/// The symbol, variant and options of a key made by [`variant_key`].
pub fn parse_variant_key(key: &str) -> Option<(&str, &str, Vec<String>)> {
    let (base, rest) = key.split_once(VARIANT_MARK)?;
    let mut parts = rest.split('+');
    let variant = parts.next().unwrap_or_default();
    Some((base, variant, parts.filter(|o| !o.is_empty()).map(String::from).collect()))
}

/// The connection points the layers shown for a variant and options add, in their order;
/// those of a layer repeated per piece once for each piece, each a step further and named
/// per piece (reviews R48.9, R50.3: `L` or `L{n}` gives L1, L2 …).
pub fn pins<'a>(layers: &'a [SymbolLayer], variant: &str, options: &[String]) -> Vec<Cow<'a, LayerPin>> {
    pin_copies(layers, variant, options).into_iter().map(|c| c.pin).collect()
}

/// A connection point of a layer as a piece has it: the layer, the piece (from 1; 0 for a
/// layer not repeated per piece) and the point there with its name.
pub struct PinCopy<'a> {
    pub layer: usize,
    pub piece: usize,
    pub pin: Cow<'a, LayerPin>,
}

/// The connection points the layers shown for `variant` and `options` add with the piece
/// each is of: those of a layer repeated per piece once for each piece, each a step further
/// and named per piece. The one computation of the copies (B6) for [`pins`], [`further_pins`]
/// and the drawing area.
pub fn pin_copies<'a>(layers: &'a [SymbolLayer], variant: &str, options: &[String]) -> Vec<PinCopy<'a>> {
    let n = count(variant).unwrap_or(1).max(1) as usize;
    let mut out = Vec::new();
    for i in visible(layers, variant, options) {
        let l = &layers[i];
        match repeat_of(l) {
            (Repeat::PerPiece, step) => {
                for k in 0..n {
                    out.extend(l.pins.iter().map(|x| {
                        let step = x.step.unwrap_or(step);
                        let pin = Cow::Owned(LayerPin { pos: x.pos + P { x: step.x * k as f32, y: step.y * k as f32 }, label: piece_name(&x.label, k + 1), ..x.clone() });
                        PinCopy { layer: i, piece: k + 1, pin }
                    }));
                }
            }
            _ => out.extend(l.pins.iter().map(|x| PinCopy { layer: i, piece: 0, pin: Cow::Borrowed(x) })),
        }
    }
    out
}

/// The connection point designations of a symbol changed from `old` to `new` (another
/// variant): a connection point keeps its designation in `labels` when the old symbol
/// has one of its name (`L`, `N`, `PE`), else when one is at the same place; the others
/// get those of `new`.
pub fn repin(old: &super::SymbolDef, new: &super::SymbolDef, labels: &[String]) -> Vec<String> {
    let by_name = |pin: &super::PinDef| {
        let mut same = old.pins.iter().enumerate().filter(|(_, o)| !pin.label.is_empty() && o.label == pin.label);
        match (same.next(), same.next()) {
            (Some((i, _)), None) => Some(i),
            _ => None,
        }
    };
    new.pins
        .iter()
        .map(|pin| by_name(pin).or_else(|| old.pins.iter().position(|o| o.pos.same(pin.pos))).and_then(|i| labels.get(i)).cloned().unwrap_or_else(|| pin.label.to_string()))
        .collect()
}

/// Keys of the variants and of the options a symbol draws.
pub fn keys(layers: &[SymbolLayer], role: LayerRole) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for l in layers.iter().filter(|l| l.role == role) {
        if !out.contains(&l.key.as_str()) {
            out.push(&l.key);
        }
    }
    out
}

/// The variant and options a layer is seen with while it is edited: a variant layer
/// alone, an option layer over its variant (or the first one).
pub fn context(layers: &[SymbolLayer], i: usize) -> (String, Vec<String>) {
    let Some(l) = layers.get(i) else { return (String::new(), Vec::new()) };
    match l.role {
        LayerRole::Variant => (l.key.clone(), Vec::new()),
        LayerRole::Option => {
            let variant = if l.variant.is_empty() { variant_of(layers, "").map(|v| v.key.clone()).unwrap_or_default() } else { l.variant.clone() };
            (variant, vec![l.key.clone()])
        }
    }
}

/// The graphics shown under layer `i` while it is edited: the common ones and the other
/// layers visible with it.
pub fn under(base: &[Prim], layers: &[SymbolLayer], i: usize) -> Vec<Prim> {
    let (variant, options) = context(layers, i);
    let mut all = base.to_vec();
    for j in visible(layers, &variant, &options).into_iter().filter(|j| *j != i) {
        all.extend(layers[j].prims.iter().cloned());
    }
    all
}

/// The graphics shown grey around the edited graphics while variant `variant` with
/// `options` is looked at: the common graphics and the visible layers, without the edited
/// layer (`None`: the common graphics are edited).
pub fn around(base: &[Prim], layers: &[SymbolLayer], edited: Option<usize>, variant: &str, options: &[String]) -> Vec<Prim> {
    around_of(base, layers, edited, &[variant], options).into_iter().map(|(_, q)| q).collect()
}

/// As [`around`] for several variants at once (an option seen over all of them: their
/// union, each element once), with where each element is, so that an option can hide
/// or change it.
pub fn around_of(base: &[Prim], layers: &[SymbolLayer], edited: Option<usize>, variants: &[&str], options: &[String]) -> Vec<(Option<Element>, Prim)> {
    let mut shown: Vec<usize> = Vec::new();
    for v in variants {
        for j in visible(layers, v, options) {
            if !shown.contains(&j) {
                shown.push(j);
            }
        }
    }
    if let Some(i) = edited {
        // The edited layer counts as shown: a change replaces the variant while it is edited.
        if !shown.contains(&i) {
            shown.push(i);
        }
        // A change replaces only the variant looked at.
        if layers[i].replaces && variants.len() == 1 {
            if let Some(v) = layers.iter().position(|l| l.role == LayerRole::Variant && l.key == variants[0]) {
                shown.retain(|j| *j != v);
            }
        }
    }
    shown.sort_unstable();
    let rest: Vec<usize> = shown.into_iter().filter(|j| Some(*j) != edited).collect();
    let all = gather(base, layers, &rest, edited);
    let common = edited.is_some();
    all.into_iter().filter(|(e, _)| common || e.as_ref().is_none_or(|e| !e.layer.is_empty())).map(|(e, q)| (e, q.into_owned())).collect()
}

/// The graphics of layer `i` itself: its elements and the elements of the variants (or
/// of the common graphics) it changes, as changed.
pub fn own(base: &[Prim], layers: &[SymbolLayer], i: usize) -> Vec<Prim> {
    let l = &layers[i];
    let mut all = l.prims.clone();
    all.extend(l.changes.iter().filter_map(|c| element(base, layers, &c.element).map(|q| apply(q, c))));
    all
}

/// Keeps the elements option layers hide pointing at the same elements after element
/// `index` of `layer` (empty: the common graphics) was deleted: those after it move up,
/// those of it are dropped. Gives how many changes of other values went with it (review
/// R55.13: said when it is deleted, with Undo).
pub fn deleted(layers: &mut [SymbolLayer], layer: &str, index: usize) -> usize {
    let mut changed = 0;
    for l in layers.iter_mut() {
        l.hides.retain(|e| !(e.layer == layer && e.index == index));
        let before = l.changes.len();
        l.changes.retain(|c| !(c.element.layer == layer && c.element.index == index));
        changed += before - l.changes.len();
        l.hides.iter_mut().chain(l.changes.iter_mut().map(|c| &mut c.element)).filter(|e| e.layer == layer && e.index > index).for_each(|e| e.index -= 1);
    }
    changed
}

/// The layer of the condition "from `n + 1` pieces on" (`count>n`, review R34.8) in
/// `layers`, put in when it is not there; gives its index.
pub fn count_layer(layers: &mut Vec<SymbolLayer>, n: u32) -> usize {
    let key = format!("{COUNT_ABOVE}{n}");
    if let Some(i) = layers.iter().position(|l| l.role == LayerRole::Option && l.key == key) {
        return i;
    }
    layers.insert(0, SymbolLayer { key, name: format!("count > {n}"), role: LayerRole::Option, ..Default::default() });
    0
}

/// Element `index` of layer `from` (`None`: the common graphics) moved to layer `to`, its
/// name with it: the condition under which it is drawn changed (review R34.8, the same as
/// a body's condition in 3D). What options hid or changed of it is forgotten. Gives its
/// index on the layer it went to; `None` when there is no such element.
pub fn move_element(base: &mut Vec<Prim>, ids: &mut Vec<String>, layers: &mut [SymbolLayer], (from, index): (Option<usize>, usize), to: Option<usize>) -> Option<usize> {
    if from == to || to.is_some_and(|t| t >= layers.len()) {
        return None;
    }
    let (q, id) = match from {
        None if index < base.len() => (base.remove(index), (index < ids.len()).then(|| ids.remove(index))),
        Some(i) if i < layers.len() && index < layers[i].prims.len() => {
            let l = &mut layers[i];
            (l.prims.remove(index), (index < l.ids.len()).then(|| l.ids.remove(index)))
        }
        _ => return None,
    };
    // What pointed at it, and at the elements after it, follows.
    let key = match from {
        None => Some(String::new()),
        Some(i) if layers[i].role == LayerRole::Variant => Some(layers[i].key.clone()),
        Some(_) => None,
    };
    if let Some(key) = key {
        deleted(layers, &key, index);
    }
    let (prims, list) = match to {
        None => (base, ids),
        Some(t) => {
            let l = &mut layers[t];
            (&mut l.prims, &mut l.ids)
        }
    };
    // The names go with the elements only where every element has one.
    if list.len() == prims.len() {
        list.push(id.unwrap_or_default());
    }
    prims.push(q);
    Some(prims.len() - 1)
}

/// The element `e` of the common graphics or of a variant layer.
pub fn element<'a>(base: &'a [Prim], layers: &'a [SymbolLayer], e: &Element) -> Option<&'a Prim> {
    if e.layer.is_empty() {
        return base.get(e.index);
    }
    layers.iter().find(|l| (l.role == LayerRole::Variant || base_like(l)) && l.key == e.layer)?.prims.get(e.index)
}

/// A key for a new layer: the next free number for a variant, `option<n>` for an option.
pub fn new_key(layers: &[SymbolLayer], role: LayerRole) -> String {
    (1..)
        .map(|n| if role == LayerRole::Variant { n.to_string() } else { format!("option{n}") })
        .find(|k| !layers.iter().any(|l| l.role == role && &l.key == k))
        .unwrap_or_default()
}

/// Gives a variant a new key; the layers building on it and the option layers drawn for
/// it follow.
pub fn rename_variant(layers: &mut [SymbolLayer], old: &str, new: &str) {
    for l in layers.iter_mut() {
        match l.role {
            LayerRole::Variant => {
                for k in std::iter::once(&mut l.key).chain(std::iter::once(&mut l.base)).chain(l.more.iter_mut()).filter(|k| *k == old) {
                    *k = new.into();
                }
            }
            LayerRole::Option => {
                if l.variant == old {
                    l.variant = new.into();
                }
                l.hides.iter_mut().chain(l.changes.iter_mut().map(|c| &mut c.element)).filter(|e| e.layer == old).for_each(|e| e.layer = new.into());
            }
        }
    }
}

/// Removes layer `i`: the variants building on a removed variant build on what it built
/// on, the option layers drawn only for it go too.
pub fn remove(layers: &mut Vec<SymbolLayer>, i: usize) {
    if i >= layers.len() {
        return;
    }
    let gone = layers.remove(i);
    if gone.role == LayerRole::Variant && !layers.iter().any(|l| l.role == LayerRole::Variant && l.key == gone.key) {
        layers.retain(|l| !(l.role == LayerRole::Option && l.variant == gone.key));
        for l in layers.iter_mut() {
            l.hides.retain(|e| e.layer != gone.key);
            l.changes.retain(|c| c.element.layer != gone.key);
        }
        for l in layers.iter_mut().filter(|l| l.role == LayerRole::Variant) {
            if l.base == gone.key {
                l.base = gone.base.clone();
            }
            if l.more.contains(&gone.key) {
                l.more.retain(|k| *k != gone.key);
                for k in std::iter::once(&gone.base).chain(&gone.more).filter(|k| !k.is_empty()) {
                    if *k != l.base && !l.more.contains(k) && *k != l.key {
                        l.more.push(k.clone());
                    }
                }
            }
        }
    }
}

/// The name of piece `n` of a connection named `name` repeated per piece (review R48.9):
/// `{n}` replaced by the number, else the number put after the name.
pub fn piece_name(name: &str, n: usize) -> String {
    // Review R50.15: the number of the piece also as {piece} in the four languages.
    match PIECE_NAMES.iter().find(|p| name.contains(*p)) {
        Some(p) => name.replace(p, &n.to_string()),
        None => format!("{name}{n}"),
    }
}

/// How the number of the piece is written in a label of a connection per piece.
pub const PIECE_NAMES: [&str; 6] = ["{n}", "{piece}", "{Stück}", "{pièce}", "{pieza}", "{Stueck}"];


/// The step of what the further piece `src` repeats (A-R54.V.4): that of its connection point when
/// it has one of its own (R52.4), else that of its layer repeated per piece; `None`: not repeated.
pub fn piece_step(layers: &[SymbolLayer], src: FurtherSource) -> Option<P> {
    let l = layers.get(src.layer).filter(|l| repeat_of(l).0 == Repeat::PerPiece)?;
    let own = if src.pin { l.pins.get(src.index).and_then(|x| x.step) } else { None };
    own.or(l.repeat)
}

/// Sets the step of what the further piece `src` repeats to `step`, where [`piece_step`] finds it.
pub fn set_piece_step(layers: &mut [SymbolLayer], src: FurtherSource, step: P) {
    let Some(l) = layers.get_mut(src.layer).filter(|l| l.repeat.is_some()) else { return };
    match l.pins.get_mut(src.index).filter(|x| src.pin && x.step.is_some()) {
        Some(x) => x.step = Some(step),
        None => l.repeat = Some(step),
    }
}

/// Whether element `e` of the context of a drawing (`prims` elements of the base form, `layers`)
/// can be clicked and is chosen on its layer (review R58.14): an element of the base form or of
/// a layer that has it; the grey elements of the values shown and, on a variant, those it
/// inherits from the base form.
pub fn choosable(e: &Element, prims: usize, layers: &[SymbolLayer]) -> bool {
    (e.layer.is_empty() && e.index < prims) || layers.iter().find(|l| l.key == e.layer).is_some_and(|l| e.index < l.prims.len())
}

#[cfg(test)]
mod tests;
