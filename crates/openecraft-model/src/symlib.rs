//! Project symbol library: user defined symbols (symbol editor). They are stored in
//! the project, shared as library files and placed like built-in symbols; placed
//! instances refer to them by key; a project's [`SymbolCache`] resolves them for
//! [`Project::symbol`](crate::model::Project::symbol).
//!
//! A placed user symbol can be drawn larger or smaller: its key then carries the
//! factor (`user:ema:x@0.5`, [`scaled_key`]), and the table resolves it to the symbol
//! with its graphics and connection points scaled and its texts at their size
//! ([`scale_def`]), so that imported symbols fit the drawing and their texts stay as
//! large as all others.

use openecraft_i18n::{tr, tr_fmt};
use crate::geom::{dist_to_segment, p, P, R, GRID};
use crate::model::Project;
use crate::symbols::{self, Anchor, Category, FieldKind, Func, PinDef, Prim, SymbolDef, SymbolRef, SymbolDomain, SymbolLayer};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};
pub use crate::model::symlib::{order_cmp, UserPin, UserSymbol};
pub mod ema;
mod front_view;
pub mod prim_values;
pub mod selection;

/// Keys of user symbols start with this prefix.
pub const PREFIX: &str = "user:";
/// Snap of graphics in the symbol editor (pins snap to the 4 mm grid).
pub const DRAW_SNAP: f32 = 0.5;
/// Separates the scale factor of a placed user symbol from its key.
const SCALE_MARK: char = '@';
/// Smallest and largest scale factor of a placed symbol.
pub const SCALE_RANGE: (f32, f32) = (0.1, 10.0);

/// The key of user symbol `key` drawn `factor` times its size (`user:x@0.5`): the key
/// itself for the factor 1 and for built-in symbols. The factor is limited to
/// [`SCALE_RANGE`] and kept to three decimals.
pub fn scaled_key(key: &str, factor: f32) -> String {
    let (base, _) = scale_of(key);
    let factor = if factor.is_finite() { factor.clamp(SCALE_RANGE.0, SCALE_RANGE.1) } else { 1.0 };
    let text = format!("{factor:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if !base.starts_with(PREFIX) || text == "1" {
        base.to_string()
    } else {
        format!("{base}{SCALE_MARK}{text}")
    }
}

/// The symbol a key refers to and its scale factor (1 for keys without one).
pub fn scale_of(key: &str) -> (&str, f32) {
    match key.rsplit_once(SCALE_MARK) {
        Some((base, f)) if base.starts_with(PREFIX) => match f.parse::<f32>() {
            Ok(f) if f.is_finite() && f > 0.0 => (base, f),
            _ => (key, 1.0),
        },
        _ => (key, 1.0),
    }
}

/// The symbol a placed key draws, without its variant and scale, and its scale factor:
/// `user:x` and 1.5 for `user:x#v+o@1.5` and for `user:x@1.5#v`.
pub fn placed_base(key: &str) -> (&str, f32) {
    let (unscaled, factor) = scale_of(key);
    match symbols::layers::parse_variant_key(unscaled) {
        Some((base, _, _)) => {
            let (base, inner) = scale_of(base);
            (base, factor * inner)
        }
        None => (unscaled, factor),
    }
}

/// The key a placed symbol `key` gets for `variant` and `options`, at its scale; a symbol
/// whose layers add no connection points keeps its key without a variant.
pub fn placed_key(key: &str, variant: &str, options: &[String], with_pins: bool) -> String {
    let (base, factor) = placed_base(key);
    let key = if with_pins { symbols::layers::variant_key(base, variant, options) } else { base.to_string() };
    scaled_key(&key, factor)
}

/// A symbol drawn `factor` times its size under the key `key`: the graphics, the
/// connection points and the places of its texts scale, the texts keep their size.
pub fn scale_def(def: &SymbolDef, factor: f32, key: &str) -> SymbolDef {
    let prims = scale_prims(&def.prims, factor);
    let layers: Vec<SymbolLayer> = def
        .layers
        .iter()
        .map(|l| SymbolLayer { prims: scale_prims(&l.prims, factor), pins: l.pins.iter().map(|x| symbols::layers::LayerPin { pos: x.pos * factor, step: x.step.map(|s| s * factor), ..x.clone() }).collect(), ..l.clone() })
        .collect();
    let pins: Vec<PinDef> = def.pins.iter().map(|x| PinDef { pos: x.pos * factor, ..x.clone() }).collect();
    SymbolDef { key: intern(key), bounds: bounds_with_layers(&prims, &layers, pins.iter().map(|x| x.pos)), prims, pins, layers, ..def.clone() }
}

/// Symbol `def` as `variant` with `options` under the key `key`: the graphics and the
/// connection points of its visible layers, with no layers of its own (see
/// `symbols::layers::variant_key`).
pub fn variant_def(def: &SymbolDef, key: &str, variant: &str, options: &[String]) -> SymbolDef {
    let mut prims = def.visible_prims(variant, options).into_owned();
    // The rules on the line stub (B1.13): hidden or moved by them.
    let mut pins: Vec<PinDef> = if def.rules.pins.is_empty() {
        def.pins.clone()
    } else {
        let values = def.rules.values(&def.layers, variant, options);
        def.pins.iter().enumerate().filter_map(|(i, x)| def.rules.pin_at(i, x.pos, &values).map(|pos| PinDef { pos, ..x.clone() })).collect()
    };
    pins.extend(symbols::layers::pins(&def.layers, variant, options).into_iter().map(|x| PinDef { pos: x.pos, label: intern(&x.label), internal: x.internal }));
    // The zero point of the value chosen (review R43.7), or where its rules put it (B23.7).
    let ruled = (!def.rules.zero.is_empty()).then(|| def.rules.zero_at(&def.rules.values(&def.layers, variant, options))).flatten();
    if let Some(o) = ruled.or_else(|| symbols::layers::origin(&def.layers, variant, options)) {
        let d = P { x: -o.x, y: -o.y };
        prims.iter_mut().for_each(|q| translate(q, d));
        pins.iter_mut().for_each(|x| x.pos = x.pos + d);
    }
    // The rules are applied: drawn again they would act on the elements a second time.
    SymbolDef { key: intern(key), bounds: symbols::bounds_of(&prims, pins.iter().map(|x| x.pos)), prims, pins, layers: Vec::new(), rules: Default::default(), ..def.clone() }
}

fn scale_prims(prims: &[Prim], factor: f32) -> Vec<Prim> {
    let q = |v: P| v * factor;
    prims
        .iter()
        .map(|prim| match prim {
            Prim::Image { name, data, corners } => Prim::Image { name: name.clone(), data: data.clone(), corners: corners.map(q) },
            Prim::PartPicture { source, name, data, corners } => Prim::PartPicture { source: *source, name: name.clone(), data: data.clone(), corners: corners.map(q) },
            Prim::Line { a, b, dashed } => Prim::Line { a: q(*a), b: q(*b), dashed: *dashed },
            Prim::Poly { pts, closed, fill } => Prim::Poly { pts: pts.iter().copied().map(q).collect(), closed: *closed, fill: *fill },
            Prim::Curve { pts, handles, closed, fill, style } => Prim::Curve { pts: pts.iter().copied().map(q).collect(), handles: handles.iter().map(|h| h.map(q)).collect(), closed: *closed, fill: *fill, style: *style },
            Prim::Path { pts, closed, fill, color, width, dashed } => {
                Prim::Path { pts: pts.iter().copied().map(q).collect(), closed: *closed, fill: *fill, color: *color, width: *width, dashed: *dashed }
            }
            Prim::Circle { c, r, fill, color } => Prim::Circle { c: q(*c), r: r * factor, fill: *fill, color: *color },
            Prim::Text { pos, text, size, anchor, angle, color, valign } => Prim::Text { pos: q(*pos), text: text.clone(), size: *size, anchor: *anchor, angle: *angle, color: *color, valign: *valign },
            Prim::Field { kind, pos, size, anchor, angle } => Prim::Field { kind: *kind, pos: q(*pos), size: *size, anchor: *anchor, angle: *angle },
            Prim::PropertyBlock(block) => Prim::PropertyBlock(symbols::PropertyBlock { pos: q(block.pos), ..block.clone() }),
        })
        .collect()
}

/// Bounding box of the common graphics, all layers and the pins of a symbol.
fn bounds_with_layers(prims: &[Prim], layers: &[SymbolLayer], pins: impl Iterator<Item = P>) -> R {
    let all: Vec<Prim> = prims.iter().chain(layers.iter().flat_map(|l| &l.prims)).cloned().collect();
    let pins = pins.chain(layers.iter().flat_map(|l| l.pins.iter().map(|x| x.pos)));
    symbols::bounds_of(if layers.is_empty() { prims } else { &all }, pins)
}

impl Default for UserSymbol {
    fn default() -> Self {
        UserSymbol {
            key: String::new(),
            ema_revision: None,
            source_data: None,
            plc_point: None,
            plc_channel: None,
            plc_channels: Vec::new(),
            name: "New symbol".into(),
            library: "User".into(),
            sort_key: String::new(),
            letter: "A".into(),
            class: String::new(),
            func: Func::Main { mirror: false },
            domain: SymbolDomain::Electrical,
            single_line: false,
            default_label: String::new(),
            default_function_text: String::new(),
            default_values: Default::default(),
            auto_number: false,
            show_tag: true,
            show_pin_labels: true,
            prims: Vec::new(),
            ids: Vec::new(),
            pins: Vec::new(),
            fluid_ports: Default::default(),
            pin_directions: Default::default(),
            pin_label_sides: Default::default(),
            directed_junction: false,
            bridges: Vec::new(),
            layers: Vec::new(),
            rules: Default::default(),
            wall_origin: false,
            inherited: None,
        }
    }
}

/// File format for exchanging symbols between projects.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SymbolLibrary {
    pub symbols: Vec<UserSymbol>,
}

impl SymbolLibrary {
    /// A symbol library file, or a file with a single symbol. (Every object would parse
    /// as an empty library because of the defaults, so the key decides.)
    pub fn from_json(text: &str) -> Result<SymbolLibrary, String> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if value.get("symbols").is_some() {
            serde_json::from_value(value).map_err(|e| e.to_string())
        } else {
            serde_json::from_value::<UserSymbol>(value).map(|u| SymbolLibrary { symbols: vec![u] }).map_err(|e| e.to_string())
        }
    }
}

/// Interned copy of a string: user symbols need `&'static str` like the built-in
/// definitions; equal strings share one allocation, so editing leaks nothing new.
fn intern(s: &str) -> &'static str {
    static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut names = NAMES.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    match names.get(s) {
        Some(n) => n,
        None => {
            let n: &'static str = Box::leak(s.to_string().into_boxed_str());
            names.insert(n);
            n
        }
    }
}

/// Definition of a user symbol as the editor and the netlist see it.
pub fn to_def(u: &UserSymbol) -> SymbolDef {
    SymbolDef {
        key: intern(&u.key),
        name: intern(&u.name),
        category: match u.domain {
            SymbolDomain::Electrical if u.single_line => Category::SingleLine,
            SymbolDomain::Electrical => Category::User,
            SymbolDomain::Fluid => Category::Fluid,
            SymbolDomain::Process => Category::Process,
        },
        library: intern(&u.library),
        letter: intern(&u.letter),
        func: u.func,
        plc_point: u.plc_point.filter(|_| u.func == Func::Plc),
        plc_channel: u.plc_channel.clone(),
        plc_channels: u.plc_channels.clone(),
        prims: u.prims.clone(),
        pins: u.pins.iter().map(|x| PinDef { pos: x.pos, label: intern(&x.label), internal: x.internal }).collect(),
        fluid_ports: u.fluid_ports.iter().filter(|(i, _)| **i < u.pins.len()).map(|(i, kind)| (*i, *kind)).collect(),
        pin_directions: u.pin_directions.iter().filter(|(i,_)|**i<u.pins.len()).map(|(i,mask)|(*i,*mask&15)).collect(),
        pin_label_sides: u.pin_label_sides.iter().filter(|(i, _)| **i < u.pins.len()).map(|(i, side)| (*i, *side)).collect(),
        directed_junction: u.directed_junction && u.func == Func::Junction,
        bridges: u.bridges.iter().copied().filter(|(a, b)| *a < u.pins.len() && *b < u.pins.len()).collect(),
        default_label: intern(&u.default_label),
        auto_number: u.auto_number,
        show_tag: u.show_tag && u.func.has_tag(),
        show_pin_labels: u.show_pin_labels,
        bounds: bounds_with_layers(&u.prims, &u.layers, u.pins.iter().map(|x| x.pos)),
        layers: u.layers.clone(),
        rules: u.rules.clone(),
        wall_origin: u.wall_origin,
    }
}

fn hash_point(q: P, h: &mut impl Hasher) {
    q.x.to_bits().hash(h);
    q.y.to_bits().hash(h);
}

fn hash_prim(prim: &Prim, h: &mut impl Hasher) {
    std::mem::discriminant(prim).hash(h);
    match prim {
        Prim::Curve { pts, handles, closed, fill, style } => {
            for q in pts.iter().chain(handles.iter().flatten()) {
                hash_point(*q, h);
            }
            (closed, fill, style.width.to_bits(), style.dash).hash(h);
        }
        Prim::Image { name, data, corners } => {
            for q in corners { hash_point(*q, h); }
            name.hash(h);
            data.as_str().hash(h);
        }
        Prim::PartPicture { source, name, data, corners } => {
            for q in corners { hash_point(*q, h); }
            source.hash(h);
            name.hash(h);
            data.as_str().hash(h);
        }
        Prim::Line { a, b, dashed } => {
            hash_point(*a, h);
            hash_point(*b, h);
            dashed.hash(h);
        }
        Prim::Poly { pts, closed, fill } => {
            for q in pts {
                hash_point(*q, h);
            }
            (closed, fill).hash(h);
        }
        Prim::Circle { c, r, fill, color } => {
            color.hash(h);
            hash_point(*c, h);
            r.to_bits().hash(h);
            fill.hash(h);
        }
        Prim::Path {pts,closed,fill,color,width,dashed} => {
            for point in pts {hash_point(*point,h);}
            (closed,fill,color,width.to_bits(),dashed).hash(h);
        }
        Prim::Text { pos, text, size, anchor, angle, color, valign } => {
            color.hash(h);
            valign.hash(h);
            angle.map(f32::to_bits).hash(h);
            hash_point(*pos, h);
            text.hash(h);
            size.to_bits().hash(h);
            std::mem::discriminant(anchor).hash(h);
        }
        Prim::Field { pos, size, anchor, kind, angle } => {
            angle.map(f32::to_bits).hash(h);
            hash_point(*pos, h);
            size.to_bits().hash(h);
            std::mem::discriminant(anchor).hash(h);
            kind.hash(h);
        }
        Prim::PropertyBlock(block) => {
            block.rows.hash(h);
            hash_point(block.pos, h);
            hash_point(block.step, h);
            (block.size.to_bits(), std::mem::discriminant(&block.anchor), block.angle.to_bits(), block.align, block.color).hash(h);
        }
    }
}

/// Fingerprint of a symbol list: changes whenever a symbol is added, removed or
/// edited (so that a project's symbol table is rebuilt exactly then).
pub fn fingerprint(list: &[UserSymbol]) -> u64 {
    hash_symbols(list, std::collections::hash_map::DefaultHasher::new())
}

// Reproduce pre-v1 revisions saved on the other supported pointer width.
pub fn legacy_revision(symbol: &UserSymbol, width: u32) -> u64 {
    struct LegacyHasher(std::collections::hash_map::DefaultHasher, u32);
    impl Hasher for LegacyHasher {
        fn finish(&self) -> u64 { self.0.finish() }
        fn write(&mut self, bytes: &[u8]) { self.0.write(bytes); }
        fn write_usize(&mut self, n: usize) {
            if self.1 == 32 { self.0.write_u32(n as u32); } else { self.0.write_u64(n as u64); }
        }
        fn write_isize(&mut self, n: isize) {
            if self.1 == 32 { self.0.write_i32(n as i32); } else { self.0.write_i64(n as i64); }
        }
    }
    hash_symbols(std::slice::from_ref(symbol), LegacyHasher(Default::default(), width))
}

fn hash_symbols(list: &[UserSymbol], mut h: impl Hasher) -> u64 {
    list.len().hash(&mut h);
    for u in list {
        (&u.key, &u.name, &u.library, &u.letter, &u.default_label, u.auto_number, u.show_tag, u.show_pin_labels).hash(&mut h);
        if !u.default_function_text.is_empty() { ("default_function_text", &u.default_function_text).hash(&mut h); }
        if !u.default_values.is_empty() { ("default_values", &u.default_values).hash(&mut h); }
        if !u.plc_channels.is_empty() { ("plc_channels",&u.plc_channels).hash(&mut h); }
        if let Some(point) = u.plc_point { ("plc_point", point).hash(&mut h); }
        format!("{:?}", u.func).hash(&mut h);
        std::mem::discriminant(&u.domain).hash(&mut h);
        if let Some(channel) = &u.plc_channel {
            // Keep revisions of digital definitions imported by earlier versions.
            (&channel.family, channel.input, channel.index, &channel.designation, &channel.address, &channel.function_text).hash(&mut h);
            if let Some(pin) = &channel.digital_terminal { pin.hash(&mut h); }
            if let Some(signal) = &channel.analog {
                signal.hash(&mut h);
            }
        }
        for p in &u.prims {
            hash_prim(p, &mut h);
        }
        for pin in &u.pins {
            hash_point(pin.pos, &mut h);
            pin.label.hash(&mut h);
            if pin.internal { true.hash(&mut h); }
        }
        u.bridges.hash(&mut h);
        if !u.fluid_ports.is_empty() {
            ("fluid_ports", &u.fluid_ports).hash(&mut h);
        }
        if !u.pin_directions.is_empty() {("pin_directions",&u.pin_directions).hash(&mut h);}
        if !u.pin_label_sides.is_empty() {
            ("pin_label_sides", &u.pin_label_sides).hash(&mut h);
        }
        if u.directed_junction { "directed_junction".hash(&mut h); }
        for l in &u.layers {
            ("layer", &l.key, &l.name, l.role as u8, &l.variant, &l.base, &l.more, l.replaces).hash(&mut h);
            for pin in &l.pins {
                hash_point(pin.pos, &mut h);
                (&pin.label, pin.internal).hash(&mut h);
            }
            for p in &l.prims {
                hash_prim(p, &mut h);
            }
            // What a layer of a family drawing adds (hidden elements, changes, rules of its
            // place and repetition, the steps of its connection points), only when set so
            // that earlier revisions stay; the stable ids are no edit.
            if !l.hides.is_empty() || !l.changes.is_empty() || l.repeat.is_some() || l.grow.is_some() || l.after.is_some() || !l.when.is_empty() || l.group || l.origin.is_some() {
                ("layer_more", format!("{:?}", (&l.hides, &l.changes, l.repeat, l.grow, l.after, &l.when, l.group, l.origin))).hash(&mut h);
            }
            for pin in l.pins.iter().filter(|p| p.step.is_some()) {
                ("pin_step", &pin.label, format!("{:?}", pin.step)).hash(&mut h);
            }
        }
        if u.rules != symbols::layers::ElementRules::default() {
            ("rules", format!("{:?}", u.rules)).hash(&mut h);
        }
        if u.wall_origin {
            "wall_origin".hash(&mut h);
        }
    }
    h.finish()
}

/// The drawings of the built-in families (concept v2 step 7, review R43.11): drawn element
/// by element as the symbol editor draws (`draw_family`), so that they open there as any
/// drawing of a family does; keys `user:builtin:<family>:<plan|schematic>`.
pub fn builtin_drawings() -> &'static [UserSymbol] {
    static DRAWINGS: OnceLock<Vec<UserSymbol>> = OnceLock::new();
    DRAWINGS.get_or_init(|| {
        let mut v: Vec<UserSymbol> = serde_json::from_str(include_str!("symlib/builtin_drawings.json")).unwrap_or_default();
        // Read as a drawing of the user is opened (B13.11): every line a curve with handles.
        v.iter_mut().for_each(|u| {
            curves(u);
        });
        v
    })
}

/// The drawing `key` of a built-in device family as a symbol ([`builtin_drawings`]).
pub fn family_drawing(key: &str) -> Option<&'static SymbolDef> {
    static DEFS: OnceLock<Vec<SymbolDef>> = OnceLock::new();
    DEFS.get_or_init(|| builtin_drawings().iter().map(to_def).collect()).iter().find(|d| d.key == key)
}

/// User symbol definitions by key.
type Defs = Arc<HashMap<String, Arc<SymbolDef>>>;

/// Finds the 2D front view of a part.
pub type FrontViews = Box<dyn Fn(&openecraft_parts::Part) -> Option<openecraft_parts::Shared<openecraft_parts::Model2d>>>;

/// [`SymbolCache::front_view`] for views that show parts without a project (the part
/// editor, the data portal).
pub fn front_views() -> FrontViews {
    let cache = SymbolCache::default();
    Box::new(move |part| cache.front_view(part))
}

/// The user symbols of one project by key, rebuilt when the list changes. A
/// [`Project`] carries one; clones of a project share it until their symbols differ.
#[derive(Clone, Default)]
pub struct SymbolCache(Arc<Mutex<Option<(crate::model::symlib::SymbolList, Defs, Scaled)>>>, front_view::FrontCache);

/// Most scaled symbols kept: dragging a factor looks up a new one in every frame.
pub const MAX_SCALED: usize = 64;

/// Scaled user symbols by their key, made when they are first looked up.
type Scaled = Arc<Mutex<HashMap<String, Arc<SymbolDef>>>>;

impl SymbolCache {
    /// The 2D front view of a part: its own, else the mounting panel drawing of its
    /// EPLAN macro (or its overview) fitted to the size of the part.
    pub fn front_view(&self, part: &openecraft_parts::Part) -> Option<openecraft_parts::Shared<openecraft_parts::Model2d>> {
        part.model_2d.clone().or_else(|| self.1.get(part))
    }
    /// The symbols of a project with the user symbols `list`, as a snapshot.
    pub fn table(&self, list: &crate::model::symlib::SymbolList) -> Symbols {
        if list.is_empty() {
            return Symbols::default();
        }
        let mut cache = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if cache.as_ref().is_none_or(|(have, _, _)| !have.same_snapshot(list)) {
            let defs = list.iter().map(|u| (u.key.clone(), Arc::new(to_def(u)))).collect();
            *cache = Some((list.clone(), Arc::new(defs), Scaled::default()));
        }
        Symbols { user: cache.as_ref().map(|(_, defs, _)| defs.clone()), scaled: cache.as_ref().map(|(_, _, s)| s.clone()).unwrap_or_default() }
    }
}

/// The symbols a project can place: the built-in ones and its user symbols. A cheap
/// snapshot without a borrow of the project (for loops that change the project).
#[derive(Clone, Default)]
pub struct Symbols {
    pub user: Option<Defs>,
    pub scaled: Scaled,
}

impl Symbols {
    /// Whether both tables share the same immutable definition snapshot.
    pub fn same_snapshot(&self, other: &Self) -> bool {
        match (&self.user, &other.user) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    pub fn get(&self, key: &str) -> Option<SymbolRef> {
        if let Some(d) = symbols::builtin(key) {
            return Some(SymbolRef::Builtin(d));
        }
        if !key.starts_with(PREFIX) {
            return None;
        }
        let user = self.user.as_ref();
        if let Some(d) = user.and_then(|u| u.get(key)) {
            return Some(SymbolRef::User(d.clone()));
        }
        if let Some(d) = family_drawing(key) {
            return Some(SymbolRef::Builtin(d));
        }
        // A scaled symbol (`base@factor`, also a scaled variant `base#variant@factor`) is
        // made of its unscaled definition, a variant of a symbol whose layers add connection
        // points (`base#variant+option`, also of a scaled symbol `base@factor#variant`) of
        // its symbol: each looked up through this table, so that both orders resolve.
        let (base, factor) = scale_of(key);
        if base == key {
            let (base, variant, options) = symbols::layers::parse_variant_key(key)?;
            let def = self.get(base)?;
            let mut made = self.scaled.lock().unwrap_or_else(|e| e.into_inner());
            if made.len() >= MAX_SCALED && !made.contains_key(key) {
                made.clear();
            }
            let d = made.entry(key.to_string()).or_insert_with(|| Arc::new(variant_def(&def, key, variant, &options)));
            return Some(SymbolRef::User(d.clone()));
        }
        let def = self.get(base)?;
        let mut scaled = self.scaled.lock().unwrap_or_else(|e| e.into_inner());
        if scaled.len() >= MAX_SCALED && !scaled.contains_key(key) {
            scaled.clear();
        }
        let d = scaled.entry(key.to_string()).or_insert_with(|| Arc::new(scale_def(&def, factor, key)));
        Some(SymbolRef::User(d.clone()))
    }
}

impl PartialEq for SymbolCache {
    /// Caches never make projects differ.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for SymbolCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SymbolCache")
    }
}

/// A new unique key for a symbol name, e.g. `user:motor_starter_2`.
pub fn new_key(existing: &[UserSymbol], name: &str) -> String {
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .split('_')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    let base = format!("{PREFIX}{}", if slug.is_empty() { "symbol" } else { &slug });
    let mut key = base.clone();
    let mut n = 2;
    while existing.iter().any(|u| u.key == key) {
        key = format!("{base}_{n}");
        n += 1;
    }
    key
}

/// Editable copy of a built-in (or other) symbol.
pub fn from_def(def: &SymbolDef, existing: &[UserSymbol]) -> UserSymbol {
    let name = format!("{} (copy)", def.name);
    UserSymbol {
        key: new_key(existing, &name),
        ema_revision: None,
        source_data: None,
        name,
        library: "User".into(),
        sort_key: String::new(),
        letter: def.letter.into(),
        class: existing.iter().find(|u| u.key == def.key).map(|u| u.class.clone()).unwrap_or_default(),
        func: def.func,
        single_line: def.category == Category::SingleLine,
        domain: match def.category {
            Category::Fluid => SymbolDomain::Fluid,
            Category::Process => SymbolDomain::Process,
            _ => SymbolDomain::Electrical,
        },
        plc_point: def.plc_point,
        plc_channel: def.plc_channel.clone(),
        plc_channels: def.plc_channels.clone(),
        default_label: def.default_label.into(),
        default_function_text: existing.iter().find(|u| u.key == def.key).map(|u| u.default_function_text.clone()).unwrap_or_default(),
        default_values: existing.iter().find(|u| u.key == def.key).map(|u| u.default_values.clone()).unwrap_or_default(),
        auto_number: def.auto_number,
        show_tag: def.show_tag,
        show_pin_labels: def.show_pin_labels,
        prims: def.prims.clone(),
        ids: Vec::new(),
        pins: def.pins.iter().map(|x| UserPin { pos: x.pos, label: x.label.into(), internal: x.internal }).collect(),
        fluid_ports: def.fluid_ports.clone(),
        pin_directions: def.pin_directions.clone(),
        pin_label_sides: def.pin_label_sides.clone(),
        directed_junction: def.directed_junction,
        bridges: def.bridges.clone(),
        layers: def.layers.clone(),
        rules: def.rules.clone(),
        wall_origin: def.wall_origin,
        inherited: None,
    }
}

/// Number of placed instances of a symbol, at any scale.
pub fn usage(prj: &Project, key: &str) -> usize {
    prj.pages.iter().flat_map(|pg| pg.symbols.iter()).filter(|s| scale_of(&s.sym).0 == key).count()
}

/// The key of the user symbol of `prj` that a symbol selected on page `page` is placed
/// with, if any: the first selected symbol of the page decides, and a placed key with a
/// scale (`user:di@0.5`) gives the key of its definition. A built-in symbol and a user
/// symbol that is gone from the project give `None`.
pub fn selected(prj: &Project, page: usize, selection: &BTreeSet<u64>) -> Option<String> {
    let s = prj.pages.get(page)?.symbols.iter().find(|s| selection.contains(&s.id))?;
    let key = scale_of(&s.sym).0;
    prj.symbols.iter().any(|u| u.key == key).then(|| key.to_string())
}

/// Adds or replaces symbols of a library file; returns (added, replaced). A library `list` has
/// keeps its manual order, the new symbols follow by name; a new library brings its own order.
pub fn merge(list: &mut Vec<UserSymbol>, lib: SymbolLibrary) -> (usize, usize) {
    let (mut added, mut replaced) = (0, 0);
    let own: HashSet<String> = list.iter().map(|u| u.library.clone()).collect();
    for mut u in lib.symbols {
        if own.contains(&u.library) {
            u.sort_key.clear();
        }
        if !u.key.starts_with(PREFIX) {
            u.key = new_key(list, &u.name);
        }
        match list.iter_mut().find(|x| x.key == u.key) {
            Some(x) => {
                x.replace_with(u);
                replaced += 1;
            }
            None => {
                list.push(u);
                added += 1;
            }
        }
    }
    (added, replaced)
}

/// Problems that make a symbol unusable or awkward to connect.
pub fn problems(u: &UserSymbol) -> Vec<String> {
    let mut v = Vec::new();
    if u.name.trim().is_empty() {
        v.push(tr("The symbol has no name.").into());
    }
    // The points of a layer count too (R57.5: those of the variants of a device connection box).
    if u.pins.is_empty() && u.layers.iter().all(|l| l.pins.is_empty()) && !matches!(u.func, Func::Overview | Func::Graphic) {
        v.push(tr("The symbol has no connection points.").into());
    }
    for (i, a) in u.pins.iter().enumerate() {
        if a.pos.x % GRID != 0.0 || a.pos.y % GRID != 0.0 {
            v.push(tr_fmt!("Connection point {} is not on the {} mm grid.", i + 1, GRID));
        }
        if u.pins[..i].iter().any(|b| b.pos.same(a.pos)) {
            v.push(tr_fmt!("Connection point {} lies on another one.", i + 1));
        }
    }
    if u.func.has_tag() && u.letter.trim().is_empty() {
        v.push(tr("No identifying letter for the device tag.").into());
    }
    v
}

/// Item of a symbol under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Prim(usize),
    Pin(usize),
}

/// Distance from `q` to a graphic primitive.
pub fn prim_distance(prim: &Prim, q: P) -> f32 {
    if let Prim::Curve { .. } = prim {
        return prim_distance(&prim.flat(), q);
    }
    match prim {
        Prim::Curve { .. } => f32::INFINITY,
        Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => {
            if inside(corners, q) { 0.0 } else {
                (0..4).map(|i| dist_to_segment(q, corners[i], corners[(i + 1) % 4])).fold(f32::INFINITY, f32::min)
            }
        }
        Prim::Line { a, b, .. } => dist_to_segment(q, *a, *b),
        Prim::Poly { pts, closed, fill } | Prim::Path {pts,closed,fill,..} => {
            let mut d = pts.windows(2).map(|s| dist_to_segment(q, s[0], s[1])).fold(f32::INFINITY, f32::min);
            if *closed && pts.len() > 2 {
                d = d.min(dist_to_segment(q, pts[pts.len() - 1], pts[0]));
            }
            // A filled area is drawn filled even when it is open: all of it is hit.
            if *fill && pts.len() > 2 && inside(pts, q) {
                d = 0.0;
            }
            d
        }
        Prim::Circle { c, r, fill, .. } => {
            let d = (q.dist(*c) - r).abs();
            if *fill && q.dist(*c) <= *r { 0.0 } else { d }
        }
        Prim::Text { pos, text, size, anchor, angle, valign, .. } => {
            // Measured from the line through its middle (below or above its point when
            // it hangs from it or stands on it).
            let pos = &(*pos + p(0.0, valign.below(*size)).turned(angle.unwrap_or_default()));
            let (s,c) = angle.unwrap_or_default().to_radians().sin_cos();
            let d = q - *pos;
            text_distance(*pos,text,*size,*anchor,*pos + p(c*d.x-s*d.y,s*d.x+c*d.y))
        }
        Prim::Field { pos, size, anchor, kind, angle } => {
            let sample = if matches!(kind, FieldKind::Tag | FieldKind::TagName | FieldKind::Product(_)) { "-K1" } else { "1" };
            let (s, c) = angle.unwrap_or_default().to_radians().sin_cos();
            let d = q - *pos;
            text_distance(*pos, sample, *size, *anchor, *pos + p(c * d.x - s * d.y, s * d.x + c * d.y))
        }
        Prim::PropertyBlock(block) => {
            let (sin, cos) = block.angle.to_radians().sin_cos();
            (0..block.rows.len()).map(|i| {
                let pos = block.row_pos(i, block.rows.len());
                let delta = q - pos;
                text_distance(pos, "…", block.size, block.anchor, pos + p(cos * delta.x - sin * delta.y, sin * delta.x + cos * delta.y))
            }).fold(f32::INFINITY, f32::min)
        }
    }
}

/// The width a text of `size` is drawn with: by the widths of its letters (capitals and
/// digits wide, `i`, `l`, punctuation narrow), as the font of the editor draws them.
pub fn text_width(text: &str, size: f32) -> f32 {
    let em: f32 = text
        .chars()
        .map(|c| match c {
            'i' | 'l' | 'j' | 'I' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' => 0.3,
            ' ' => 0.32,
            'm' | 'w' | 'M' | 'W' => 1.0,
            c if c.is_uppercase() => 0.8,
            c if c.is_ascii_digit() => 0.68,
            _ => 0.62,
        })
        .sum();
    // Scaled to the letter of the text heights (#813): 0.62 em was the letter before.
    em.max(0.6) * size * 1.08 * (crate::text::LETTER / 0.62)
}

fn text_distance(pos: P, text: &str, size: f32, anchor: Anchor, q: P) -> f32 {
    let w = text_width(text, size);
    let x0 = match anchor {
        Anchor::Left => pos.x,
        Anchor::Center => pos.x - w / 2.0,
        Anchor::Right => pos.x - w,
    };
    let dx = (x0 - q.x).max(q.x - (x0 + w)).max(0.0);
    let dy = ((q.y - pos.y).abs() - size * 0.625).max(0.0);
    (dx * dx + dy * dy).sqrt()
}

fn inside(pts: &[P], q: P) -> bool {
    let mut c = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[j]);
        if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
            c = !c;
        }
        j = i;
    }
    c
}

/// Pins first (they are small), then the nearest graphic within `tol`; of graphics as near (inside
/// filled shapes lying over each other) the one on top, as it is seen (review R56.2, as in 3D).
pub fn hit(u: &UserSymbol, q: P, tol: f32) -> Option<Hit> {
    if let Some(i) = u.pins.iter().position(|x| x.pos.dist(q) <= tol.max(1.0)) {
        return Some(Hit::Pin(i));
    }
    u.prims
        .iter()
        .enumerate()
        .map(|(i, prim)| (i, prim_distance(prim, q)))
        .filter(|(_, d)| *d <= tol)
        .min_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(i, _)| Hit::Prim(i))
}

/// Every element of drawing `u` the command *Convert to curve* converts (lines, polylines,
/// circles), converted the same way (B13.11): a curve with points and handles. Gives how many.
pub fn curves(u: &mut UserSymbol) -> usize {
    let mut n = 0;
    for q in u.prims.iter_mut().chain(u.layers.iter_mut().flat_map(|l| l.prims.iter_mut())) {
        if matches!(q, crate::symbols::Prim::Curve { .. }) {
            continue;
        }
        if let Some(c) = selection::to_curve(q, true) {
            *q = c;
            n += 1;
        }
    }
    n
}

/// The arcs of user symbols drawn as polylines of short pieces (in the common graphics
/// and on every layer) become curves with round points; gives how many.
pub fn round_arcs(symbols: &mut [UserSymbol]) -> usize {
    let mut n = 0;
    for u in symbols {
        for q in u.prims.iter_mut().chain(u.layers.iter_mut().flat_map(|l| l.prims.iter_mut())) {
            if let Some(c) = crate::symbols::curves::rounded(q) {
                *q = c;
                n += 1;
            }
        }
    }
    n
}

/// Moves the zero point of `u` to its point `to`: everything it draws and its connection
/// points move by `-to` (review R40.1: the zero point of a plan symbol is its point on the
/// wall).
pub fn move_origin(u: &mut UserSymbol, to: P) {
    let d = P { x: -to.x, y: -to.y };
    u.prims.iter_mut().for_each(|q| translate(q, d));
    u.pins.iter_mut().for_each(|x| x.pos = x.pos + d);
    for l in &mut u.layers {
        l.prims.iter_mut().for_each(|q| translate(q, d));
        l.pins.iter_mut().for_each(|x| x.pos = x.pos + d);
        l.origin = l.origin.map(|o| o + d);
    }
}

/// Plan symbol `u` with its zero point on the wall (review R40.1): an older one, which
/// stood [`crate::symbols::WALL_SETBACK`] mm from the wall with its top towards it, is
/// moved so that it is drawn where it was. Whether it changed.
pub fn origin_to_wall(u: &mut UserSymbol) -> bool {
    if u.wall_origin {
        return false;
    }
    move_origin(u, P { x: 0.0, y: -crate::symbols::WALL_SETBACK });
    u.wall_origin = true;
    true
}

/// Moves a primitive by `d`.
pub fn translate(prim: &mut Prim, d: P) {
    match prim {
        Prim::Curve { pts, handles, .. } => {
            for q in pts.iter_mut().chain(handles.iter_mut().flatten()) {
                *q = *q + d;
            }
        }
        Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => {
            for q in corners { *q = *q + d; }
        }
        Prim::Line { a, b, .. } => {
            *a = *a + d;
            *b = *b + d;
        }
        Prim::Poly { pts, .. } | Prim::Path {pts,..} => pts.iter_mut().for_each(|q| *q = *q + d),
        Prim::Circle { c, .. } => *c = *c + d,
        Prim::Text { pos, .. } | Prim::Field { pos, .. } => *pos = *pos + d,
        Prim::PropertyBlock(block) => block.pos = block.pos + d,
    }
}

/// Removes a pin and fixes the bridges that refer to pins after it.
pub fn remove_pin(u: &mut UserSymbol, i: usize) {
    if i >= u.pins.len() {
        return;
    }
    u.pins.remove(i);
    u.rules.pin_removed(i);
    u.fluid_ports = u.fluid_ports.iter().filter(|(pin, _)| **pin != i).map(|(pin, kind)| (if *pin > i { *pin - 1 } else { *pin }, *kind)).collect();
    u.pin_directions = u.pin_directions.iter().filter(|(pin,_)|**pin!=i).map(|(pin,mask)|(if *pin>i {*pin-1}else{*pin},*mask)).collect();
    u.pin_label_sides = u.pin_label_sides.iter().filter(|(pin, _)| **pin != i).map(|(pin, side)| (if *pin > i { *pin - 1 } else { *pin }, *side)).collect();
    u.bridges.retain(|(a, b)| *a != i && *b != i);
    for (a, b) in &mut u.bridges {
        if *a > i {
            *a -= 1;
        }
        if *b > i {
            *b -= 1;
        }
    }
}

/// Next free numeric pin designation ("1", "2", …).
pub fn next_pin_label(u: &UserSymbol) -> String {
    let max = u.pins.iter().filter_map(|x| x.label.parse::<u32>().ok()).max().unwrap_or(0);
    (max + 1).to_string()
}

pub fn snap(q: P, step: f32) -> P {
    p((q.x / step).round() * step, (q.y / step).round() * step)
}

#[cfg(test)]
mod tests;
