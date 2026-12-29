//! The drawings of a device family: a user symbol for the schematic and one for the
//! installation plan, each with the common graphics of the family and a layer per
//! variant and option (`symbols::layers`). Changes to the variants and options of a
//! family are made here, so that its family and its drawings stay in step.

pub mod inherit;

use super::{editable, get, options, variants};
use crate::model::families::{DeviceFamily, FamilyOption, Variant};
use crate::model::symlib::{UserPin, UserSymbol};
use crate::model::Project;
use crate::symbols::{Func, LayerRole, Prim, SymbolLayer};
use crate::symbols::layers::LayerPin;
use crate::model::families::Connection;
use openecraft_i18n::{tr, tr_fmt};

/// The two drawings of a family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawing {
    Schematic,
    Plan,
}

impl Drawing {
    pub const ALL: [Drawing; 2] = [Drawing::Schematic, Drawing::Plan];

    pub fn suffix(self) -> &'static str {
        match self {
            Drawing::Schematic => "schematic",
            Drawing::Plan => "plan",
        }
    }
}

/// The start of the keys of the drawings of families (user symbols: `user:`).
const DRAWING: &str = "user:family:";

/// Key of the user symbol of a drawing of family `family`.
pub fn symbol_key(family: &str, which: Drawing) -> String {
    format!("{DRAWING}{family}:{}", which.suffix())
}

/// Key prefix of the drawings of the built-in families (concept v2 step 7).
pub const BUILTIN: &str = "user:builtin:";

/// Whether the user symbol `key` is a drawing of a family (not a symbol of its own), also
/// one of a built-in family.
pub fn is_drawing(key: &str) -> bool {
    key.starts_with(DRAWING) || key.starts_with(BUILTIN)
}

/// Key of the user symbol holding a drawing of the family or its base families; empty
/// when none has one.
pub fn drawing_of(prj: &Project, family: &str, which: Drawing) -> String {
    super::lineage(prj, family)
        .into_iter()
        .map(|f| match which {
            Drawing::Schematic => &f.schematic,
            Drawing::Plan => &f.plan,
        })
        .find(|k| !k.is_empty() && stored(prj, k).is_some())
        .cloned()
        .unwrap_or_default()
}

/// The user symbol `key` of the project, else the drawing of a built-in family with that
/// key ([`super::builtin_drawings`]).
pub fn stored<'a>(prj: &'a Project, key: &str) -> Option<&'a UserSymbol> {
    prj.symbols.iter().find(|u| u.key == key).or_else(|| super::builtin_drawing(key))
}

/// The project's own version of family `key` (a built-in one is copied into the project).
pub fn own<'a>(prj: &'a mut Project, key: &str) -> Result<&'a mut DeviceFamily, String> {
    if !prj.property_db.families.iter().any(|f| f.key == key) {
        let f = get(prj, key).ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
        let copy = editable(f);
        prj.property_db.families.push(copy);
    }
    prj.property_db.families.iter_mut().find(|f| f.key == key).ok_or_else(|| tr_fmt!("Unknown device family {}", key))
}

/// The parameters of the project's own version of family `key` in the form of variants and
/// options, stored as the list again when dropped ([`own`], [`super::params::FormMut`]).
pub fn own_form<'a>(prj: &'a mut Project, key: &str) -> Result<super::params::FormMut<'a>, String> {
    own(prj, key).map(super::params::FormMut::new)
}

/// The key of the drawing family `key` is shown with in the editor: its own, else (review
/// R39.10) the drawing of a base family, else the built-in drawing of the built-in family it
/// builds on, also one that is not drawn with it (the schematic of a socket outlet, concept
/// v2 step 7); empty: none. A copy of the family takes this one (`new_from`).
pub fn shown_drawing(prj: &Project, key: &str, which: Drawing) -> String {
    let have = own_drawing(prj, key, which);
    if !have.is_empty() && stored(prj, &have).is_some() {
        return have;
    }
    match drawing_of(prj, key, which) {
        d if d.is_empty() => super::lineage(prj, key).into_iter().map(|f| super::builtin_drawing_key(&f.key, which)).find(|k| super::builtin_drawing(k).is_some()).unwrap_or_default(),
        d => d,
    }
}

/// The drawing `which` of family `key` as it is or, when it has none of its own yet, as
/// [`ensure`] would make it: the layers of its variants start as the symbols they have now
/// (`current` gives the one of a variant), the connection points are those of the first
/// of them. Nothing in the project changes.
pub fn draft(prj: &Project, key: &str, which: Drawing, current: &dyn Fn(&Project, &Variant) -> Option<String>) -> Result<UserSymbol, String> {
    let f = get(prj, key).ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
    let have = own_drawing(prj, key, which);
    let counted = super::count_def(prj, key).is_some();
    if let Some(u) = prj.symbols.iter().find(|u| !have.is_empty() && u.key == have) {
        let mut u = u.clone();
        if counted {
            flatten_numbers(&mut u);
        }
        place_pins(&mut u, which, &super::connections_of(prj, key));
        return Ok(u);
    }
    let name = super::title(f);
    let inherited = shown_drawing(prj, key, which);
    if let Some(base) = stored(prj, &inherited).filter(|_| !inherited.is_empty()) {
        let mut u = base.clone();
        u.key = symbol_key(key, which);
        u.name = format!("{name} ({})", which.suffix());
        u.library = tr_fmt!("Device family {}", name);
        // Review R59.2: the drawing of a base family is taken over element by element; its own
        // built-in drawing is the family's whole.
        u.inherited = (inherited != super::builtin_drawing_key(key, which) && inherit::base_of(prj, key, which).is_some()).then(Default::default);
        if counted {
            flatten_numbers(&mut u);
        }
        place_pins(&mut u, which, &super::connections_of(prj, key));
        return Ok(u);
    }
    let mut u = UserSymbol {
        key: symbol_key(key, which),
        name: format!("{name} ({})", which.suffix()),
        library: tr_fmt!("Device family {}", name),
        func: Func::Main { mirror: false },
        ..Default::default()
    };
    let (mut vs, os) = members(prj, key);
    // A family with a number draws every number alike (R33.2): its first variant is the
    // drawing, the number shows what differs (layers `count>1`, repeated layers).
    if counted {
        vs.truncate(1);
    }
    let defs: Vec<Option<crate::symbols::SymbolRef>> = vs.iter().map(|v| current(prj, v).and_then(|k| prj.symbol(&k))).collect();
    // The connection points all variants with a symbol share are those of the symbol;
    // the others go with the variants that have them.
    let shared: Vec<crate::symbols::PinDef> = match defs.iter().flatten().next() {
        Some(first) => first.pins.iter().filter(|p| defs.iter().flatten().all(|d| d.pins.iter().any(|q| q.pos.same(p.pos)))).cloned().collect(),
        None => Vec::new(),
    };
    if let Some(def) = defs.iter().flatten().next() {
        u.letter = def.letter.into();
        u.func = def.func;
        u.show_tag = def.show_tag;
        u.pins = shared.iter().map(|x| UserPin { pos: x.pos, label: x.label.into(), internal: x.internal, when: String::new() }).collect();
    }
    // What the symbols of all variants draw alike is the common graphics; each variant draws
    // the rest of its symbol on its layer over it. Review R59.1: also when the drawing is made
    // first, a variant builds on the base form only ("Inherits from" is set by hand).
    let full: Vec<Option<Vec<Prim>>> = defs.iter().map(|d| d.as_ref().map(|d| d.visible_prims("", &[]).into_owned())).collect();
    let drawn: Vec<&Vec<Prim>> = full.iter().flatten().collect();
    if drawn.len() >= 2 {
        u.prims = drawn[0].iter().filter(|q| drawn.iter().all(|w| w.contains(q))).cloned().collect();
        u.prims.dedup();
    }
    let pins_of = defs.iter().map(|d| d.iter().flat_map(|d| d.pins.iter()).filter(|p| !shared.iter().any(|q| q.pos.same(p.pos))).map(|p| crate::symbols::layers::LayerPin { pos: p.pos, label: p.label.into(), internal: p.internal, step: None }).collect::<Vec<_>>());
    for ((v, f), pins) in vs.iter().zip(&full).zip(pins_of) {
        let prims = f.as_ref().map(|f| without(f, &u.prims)).unwrap_or_default();
        u.layers.push(SymbolLayer { key: v.key.clone(), name: v.name.clone(), prims, pins, ..Default::default() });
    }
    // The graphics the symbol of a variant has for an option (a built-in socket outlet
    // for its hinged lid) are the option's layer for that variant.
    for (v, d) in vs.iter().zip(&defs) {
        for l in d.iter().flat_map(|d| d.layers.iter()).filter(|l| l.role == LayerRole::Option && os.iter().any(|o| o.key == l.key)) {
            u.layers.push(SymbolLayer { key: l.key.clone(), role: LayerRole::Option, variant: v.key.clone(), prims: l.prims.clone(), pins: l.pins.clone(), ..Default::default() });
        }
    }
    // Layers shown by the number (`count>1`: the stroke and the number of a socket outlet
    // with more than one outlet) are taken once, for all variants.
    for l in defs.iter().flatten().flat_map(|d| d.layers.iter()).filter(|l| is_count_layer(l)) {
        if !u.layers.iter().any(|x| x.role == LayerRole::Option && x.key == l.key) {
            u.layers.push(SymbolLayer { key: l.key.clone(), name: l.name.clone(), role: LayerRole::Option, prims: l.prims.clone(), pins: l.pins.clone(), ..Default::default() });
        }
    }
    // Arcs drawn as polylines of many short pieces are drawn as curves with round points,
    // so that their handles can be pulled.
    let round = |prims: &mut Vec<Prim>| prims.iter_mut().for_each(|q| *q = crate::symbols::curves::rounded(q).unwrap_or_else(|| q.clone()));
    round(&mut u.prims);
    u.layers.iter_mut().for_each(|l| round(&mut l.prims));
    // B13.11: and every element Convert to curve converts, as in the drawings stored, which
    // are converted when opened.
    crate::symlib::curves(&mut u);
    if counted {
        flatten_numbers(&mut u);
        vs.clear();
    }
    sync_layers(&mut u.layers, &vs, &os);
    // A new plan drawing has its zero point on the wall (review R40.1); one made from the
    // symbols of the library, which stand 4 mm from it, is moved there.
    if which == Drawing::Plan {
        if defs.iter().flatten().next().is_some_and(|d| d.wall_origin) {
            u.wall_origin = true;
        } else {
            crate::symlib::origin_to_wall(&mut u);
        }
    }
    place_pins(&mut u, which, &super::connections_of(prj, key));
    Ok(u)
}

/// Drawing `u` of a family with a number without layers of variants (R33.2): what its
/// first variant draws (with the variants it builds on) becomes the common graphics, its
/// layers of options those of every number; the other variants go with what options
/// drew for them alone. What options hide or change of the first variant points at the
/// common graphics then.
pub fn flatten_numbers(u: &mut UserSymbol) {
    let Some(first) = u.layers.iter().position(|l| l.role == LayerRole::Variant) else { return };
    // The first variant and those it is drawn over, the lowest first.
    let mut chain: Vec<usize> = Vec::new();
    let mut todo = vec![first];
    while let Some(i) = todo.pop() {
        if chain.contains(&i) {
            continue;
        }
        chain.insert(0, i);
        let l = &u.layers[i];
        for b in std::iter::once(&l.base).chain(&l.more) {
            if let Some(j) = u.layers.iter().position(|x| x.role == LayerRole::Variant && &x.key == b && !b.is_empty()) {
                todo.push(j);
            }
        }
    }
    let mut moved: Vec<(String, usize)> = Vec::new();
    for &i in &chain {
        let l = u.layers[i].clone();
        moved.push((l.key.clone(), u.prims.len()));
        let ids = (0..l.prims.len()).map(|n| l.ids.get(n).cloned().unwrap_or_default());
        if !u.ids.is_empty() || l.ids.iter().any(|x| !x.is_empty()) {
            u.ids.resize(u.prims.len(), String::new());
            u.ids.extend(ids);
        }
        u.prims.extend(l.prims);
        u.pins.extend(l.pins.into_iter().map(|x| UserPin { pos: x.pos, label: x.label, internal: x.internal, when: String::new() }));
    }
    let first_key = u.layers[first].key.clone();
    let gone: Vec<String> = u.layers.iter().filter(|l| l.role == LayerRole::Variant).map(|l| l.key.clone()).filter(|k| !moved.iter().any(|(m, _)| m == k)).collect();
    let fix = |e: &mut crate::symbols::layers::Element| -> bool {
        if let Some((_, at)) = moved.iter().find(|(k, _)| *k == e.layer) {
            e.layer.clear();
            e.index += at;
            true
        } else {
            !gone.contains(&e.layer)
        }
    };
    let general_has = |layers: &[SymbolLayer], key: &str| layers.iter().any(|l| l.role == LayerRole::Option && l.key == key && l.variant.is_empty() && !(l.prims.is_empty() && l.pins.is_empty() && l.hides.is_empty() && l.changes.is_empty()));
    let old = std::mem::take(&mut u.layers);
    for mut l in old.iter().cloned() {
        match l.role {
            LayerRole::Variant => continue,
            LayerRole::Option if !l.variant.is_empty() => {
                // An option's layer for the first variant is the option's own one now,
                // unless it has one of its own already.
                if l.variant != first_key || general_has(&old, &l.key) {
                    continue;
                }
                l.variant.clear();
            }
            LayerRole::Option => {
                if old.iter().any(|x| x.role == LayerRole::Option && x.key == l.key && x.variant == first_key && !x.prims.is_empty()) && !general_has(&old, &l.key) {
                    continue;
                }
            }
        }
        l.hides.retain_mut(|e| fix(e));
        l.changes.retain_mut(|c| fix(&mut c.element));
        u.layers.push(l);
    }
}

/// The elements of `all` without those of `drop` (each taken once).
fn without(all: &[Prim], drop: &[Prim]) -> Vec<Prim> {
    let mut out = all.to_vec();
    for d in drop {
        if let Some(i) = out.iter().position(|q| q == d) {
            out.remove(i);
        }
    }
    out
}

/// Deletes element `e` of drawing `u` (named by its id where it has one) from its layer, with
/// what the values hide or change of it.
pub fn delete_element(u: &mut UserSymbol, e: &crate::symbols::layers::Element) {
    let at = |ids: &[String], n: usize| if e.id.is_empty() { (e.index < n).then_some(e.index) } else { ids.iter().position(|i| *i == e.id) };
    let index = if e.layer.is_empty() {
        let i = at(&u.ids, u.prims.len());
        if let Some(i) = i {
            u.prims.remove(i);
            if i < u.ids.len() {
                u.ids.remove(i);
            }
        }
        i
    } else {
        u.layers.iter_mut().find(|l| l.key == e.layer && (l.role == LayerRole::Variant || crate::symbols::layers::base_like(l))).and_then(|l| {
            let i = at(&l.ids, l.prims.len())?;
            l.prims.remove(i);
            if i < l.ids.len() {
                l.ids.remove(i);
            }
            Some(i)
        })
    };
    if let Some(i) = index {
        crate::symbols::layers::deleted(&mut u.layers, &e.layer, i);
    }
}

/// Gives family `key` its own drawing `which` (a user symbol, see [`draft`]) unless it has
/// one; gives the key of the symbol.
pub fn ensure(prj: &mut Project, key: &str, which: Drawing, current: &dyn Fn(&Project, &Variant) -> Option<String>) -> Result<String, String> {
    let u = draft(prj, key, which, current)?;
    let sym = u.key.clone();
    own(prj, key)?;
    if !prj.symbols.iter().any(|x| x.key == sym) {
        prj.symbols.push(u);
    }
    let f = own(prj, key)?;
    match which {
        Drawing::Schematic => f.schematic = sym.clone(),
        Drawing::Plan => f.plan = sym.clone(),
    }
    sync(prj, key)?;
    Ok(sym)
}

/// Gives family `key` its own empty drawing `which` instead of the one of its base family
/// (building block B18.3: a drawing not made in the dialog New in the library).
pub fn leave_out(prj: &mut Project, key: &str, which: Drawing) -> Result<(), String> {
    let sym = ensure(prj, key, which, &|_, _| None)?;
    if let Some(u) = prj.symbols.iter_mut().find(|u| u.key == sym) {
        u.prims.clear();
        u.ids.clear();
        u.pins.clear();
        u.layers.iter_mut().for_each(|l| {
            l.prims.clear();
            l.pins.clear();
        });
        u.rules = Default::default();
        // Its own (empty) drawing as a whole: nothing of the base family's is taken over.
        u.inherited = Some(crate::symbols::layers::Inherited { whole: true, ..Default::default() });
    }
    Ok(())
}

/// Gives family `key` no 3D model of its own nor of its base family (an empty list of bodies).
pub fn leave_out_model(prj: &mut Project, key: &str) -> Result<(), String> {
    own(prj, key)?.bodies = Some(Vec::new());
    own(prj, key)?.body_overrides.clear();
    Ok(())
}

/// The variants and options of family `key` with those of its base families.
fn members(prj: &Project, key: &str) -> (Vec<Variant>, Vec<FamilyOption>) {
    (variants(prj, key).into_iter().map(|(_, v)| v.clone()).collect(), options(prj, key).into_iter().map(|(_, o)| o.clone()).collect())
}

/// The layers of the drawings of family `key` follow its variants and options (see
/// [`sync_layers`]).
pub fn sync(prj: &mut Project, key: &str) -> Result<(), String> {
    if let Some(i) = prj.property_db.families.iter().position(|f| f.key == key) {
        let inherited = super::inherited_parameter_keys(prj, &prj.property_db.families[i]);
        super::keep_parameter_keys(&mut prj.property_db.families[i], &inherited);
    }
    let (mut vs, os) = members(prj, key);
    let counted = super::count_def(prj, key).is_some();
    if counted {
        vs.clear();
    }
    let list = super::connections_of(prj, key);
    let names = super::rules::names(prj, key);
    let keys: Vec<(Drawing, String)> = Drawing::ALL.iter().map(|w| (*w, own_drawing(prj, key, *w))).filter(|(_, k)| !k.is_empty()).collect();
    for (which, sym) in keys {
        if let Some(u) = prj.symbols.iter_mut().find(|u| u.key == sym) {
            if counted {
                flatten_numbers(u);
            }
            // The names the conditions of the rules read follow the parameters (review R48).
            if !u.rules.list.is_empty() || !u.rules.pins.is_empty() {
                u.rules.names.clone_from(&names);
            }
            sync_layers(&mut u.layers, &vs, &os);
            place_pins(u, which, &list);
            if counted && which == Drawing::Schematic {
                pins_per_piece(u, &list);
            }
        }
    }
    Ok(())
}

/// The layers of drawing `u` of family `key` follow its variants and options as [`sync`]
/// makes those of its stored drawings (the layers of the values a view of the rules shows
/// its elements on, `rules::view`).
pub fn sync_symbol_layers(prj: &Project, key: &str, u: &mut UserSymbol) {
    let (mut vs, os) = members(prj, key);
    if super::count_def(prj, key).is_some() {
        vs.clear();
    }
    sync_layers(&mut u.layers, &vs, &os);
}

/// The connection points of drawing `u` for the connections `list` of its family (review
/// R41.15: they are placed, not drawn with a tool, and only moved): the schematic symbol
/// gets a point for each connection it lacks – on the layer of the value the connection is
/// there with, else with the common graphics – in a row above the top left corner of what
/// is drawn, on the 4 mm grid; the plan symbol always has its point where the lines of the
/// plan end (at the zero point, when it has none).
pub fn place_pins(u: &mut UserSymbol, which: Drawing, list: &[Connection]) {
    let has = |u: &UserSymbol, label: &str| u.pins.iter().any(|x| x.label == label) || u.layers.iter().any(|l| l.pins.iter().any(|x| x.label == label));
    match which {
        Drawing::Plan => {
            if u.pins.is_empty() && u.layers.iter().all(|l| l.pins.is_empty()) {
                u.pins.push(UserPin { pos: Default::default(), label: "1".into(), internal: false, when: String::new() });
            }
        }
        Drawing::Schematic => {
            let missing: Vec<&Connection> = list.iter().filter(|c| !c.name.is_empty() && !has(u, &c.name)).collect();
            if missing.is_empty() {
                return;
            }
            let all: Vec<Prim> = u.prims.iter().chain(u.layers.iter().flat_map(|l| l.prims.iter())).cloned().collect();
            let pins: Vec<_> = u.pins.iter().map(|x| x.pos).chain(u.layers.iter().flat_map(|l| l.pins.iter().map(|x| x.pos))).collect();
            let b = crate::symbols::bounds_of(&all, pins.into_iter());
            let grid = |v: f32| (v / 4.0).floor() * 4.0;
            let (x0, y0) = if b.min.x.is_finite() && b.min.y.is_finite() && b.min.x <= b.max.x { (grid(b.min.x), grid(b.min.y) - 4.0) } else { (0.0, -4.0) };
            for (n, c) in missing.into_iter().enumerate() {
                let mut pos = b.min;
                (pos.x, pos.y) = (x0 + 4.0 * n as f32, y0);
                let layer = match c.when.as_slice() {
                    [one] => u.layers.iter().position(|l| l.role == LayerRole::Option && &l.key == one && l.variant.is_empty()),
                    _ => None,
                };
                match layer {
                    Some(i) => u.layers[i].pins.push(LayerPin { pos, label: c.name.clone(), internal: false, step: None }),
                    None => u.pins.push(UserPin { pos, label: c.name.clone(), internal: false, when: String::new() }),
                }
            }
        }
    }
}

/// How far a piece of the schematic of family `key` lies from the one before (its layer
/// repeated per piece), else 8 mm to the right: the step of a connection repeated in 2D where
/// it has none of its own.
pub fn piece_step_2d(prj: &Project, key: &str) -> [f32; 2] {
    use crate::symbols::layers as lay;
    stored(prj, &drawing_of(prj, key, Drawing::Schematic)).and_then(|u| u.layers.iter().map(lay::repeat_of).find(|(r, _)| *r == lay::Repeat::PerPiece)).map_or([8.0, 0.0], |(_, p)| [p.x, p.y])
}

/// The points of the connections once per piece on the layer of the base form repeated per
/// piece, the others not (reviews R48.9, R50.3: in 2D as in 3D, each piece a point, named
/// per piece). A layer per piece is made with the width of what is drawn and a gap as its step when
/// there is none.
pub fn pins_per_piece(u: &mut UserSymbol, list: &[Connection]) {
    use crate::symbols::layers as lay;
    let per_piece = |label: &str| list.iter().any(|c| c.repeat_mode() == openecraft_parts::repeat::Mode::PerPiece && c.name == label);
    let repeated = |l: &SymbolLayer| lay::base_like(l) && lay::repeat_of(l).0 == lay::Repeat::PerPiece;
    // Back to the common graphics: a point on a layer per piece whose connection is not.
    let mut back = Vec::new();
    for l in u.layers.iter_mut().filter(|l| repeated(l)) {
        let (stay, go): (Vec<LayerPin>, Vec<LayerPin>) = std::mem::take(&mut l.pins).into_iter().partition(|x| per_piece(&x.label) || !list.iter().any(|c| c.name == x.label));
        l.pins = stay;
        back.extend(go);
    }
    u.pins.extend(back.into_iter().map(|x| UserPin { pos: x.pos, label: x.label, internal: x.internal, when: String::new() }));
    if u.pins.iter().any(|x| per_piece(&x.label)) {
        into_piece_layer(u, &per_piece);
    }
    // Review R52.4: each connection per piece with its own 2D step; review R58.3: also when its
    // point is on the layer already (the step changed).
    // Review R56.9: a step with names worked out with the step of the layer as one piece.
    for l in u.layers.iter_mut().filter(|l| repeated(l)) {
        let piece = lay::repeat_of(l).1;
        for x in &mut l.pins {
            x.step = list.iter().find(|c| c.repeat_mode() == openecraft_parts::repeat::Mode::PerPiece && c.name == x.label).and_then(|c| {
                let [sx, sy] = c.step_2d?;
                let s = openecraft_parts::repeat::named_step([sx, sy, 0.0], &c.steps_2d, &Default::default(), [piece.x, piece.y, 0.0], None);
                Some(lay::P { x: s[0], y: s[1] })
            });
        }
    }
}

/// The points of `u` whose connection is repeated per piece (`per_piece`) moved onto the layer of
/// the base form repeated per piece, made with the width of what is drawn and a gap as its step
/// when there is none.
fn into_piece_layer(u: &mut UserSymbol, per_piece: &dyn Fn(&str) -> bool) {
    use crate::symbols::layers as lay;
    let repeated = |l: &SymbolLayer| lay::base_like(l) && lay::repeat_of(l).0 == lay::Repeat::PerPiece;
    let at = match u.layers.iter().position(repeated) {
        Some(i) => i,
        None => {
            let all: Vec<Prim> = u.prims.iter().chain(u.layers.iter().flat_map(|l| l.prims.iter())).cloned().collect();
            let b = crate::symbols::bounds_of(&all, u.pins.iter().map(|x| x.pos));
            let width = if b.min.x.is_finite() && b.max.x > b.min.x { ((b.max.x - b.min.x) / 4.0).ceil() * 4.0 + 4.0 } else { 8.0 };
            match lay::layer_for(&mut u.layers, &[], lay::Repeat::PerPiece, lay::P { x: width, y: 0.0 }) {
                Some(i) => i,
                None => return,
            }
        }
    };
    let (go, stay): (Vec<UserPin>, Vec<UserPin>) = std::mem::take(&mut u.pins).into_iter().partition(|x| per_piece(&x.label));
    u.pins = stay;
    u.layers[at].pins.extend(go.into_iter().map(|x| LayerPin { pos: x.pos, label: x.label, internal: x.internal, step: None }));
}

/// The connection points of the drawings of family `key` after its connections changed
/// from `old` (review R41.15): a connection renamed renames its point (same place in the
/// list), one removed takes its point along, a new one is placed ([`place_pins`]).
pub fn follow_connections(prj: &mut Project, key: &str, old: &[Connection]) -> Result<(), String> {
    let new = super::connections_of(prj, key);
    // Every drawing of the family, the plan too (review R48 M6).
    let syms: Vec<String> = Drawing::ALL.iter().map(|w| own_drawing(prj, key, *w)).filter(|k| !k.is_empty()).collect();
    for u in prj.symbols.iter_mut().filter(|u| syms.contains(&u.key)) {
        let renamed: Vec<(String, String)> = if old.len() == new.len() { old.iter().zip(&new).filter(|(a, b)| a.name != b.name).map(|(a, b)| (a.name.clone(), b.name.clone())).collect() } else { Vec::new() };
        let gone: Vec<&str> = old.iter().filter(|c| !new.iter().any(|n| n.name == c.name) && !renamed.iter().any(|(a, _)| *a == c.name)).map(|c| c.name.as_str()).collect();
        let rename = |label: &mut String| {
            if let Some((_, to)) = renamed.iter().find(|(a, _)| a == label) {
                label.clone_from(to);
            }
        };
        u.pins.iter_mut().for_each(|x| rename(&mut x.label));
        u.layers.iter_mut().flat_map(|l| l.pins.iter_mut()).for_each(|x| rename(&mut x.label));
        for i in (0..u.pins.len()).rev().filter(|i| gone.contains(&u.pins[*i].label.as_str())) {
            u.rules.pin_removed(i);
        }
        u.pins.retain(|x| !gone.contains(&x.label.as_str()));
        u.layers.iter_mut().for_each(|l| l.pins.retain(|x| !gone.contains(&x.label.as_str())));
    }
    sync(prj, key)
}

/// Connection `old` of family `key` renamed to `new` where it is drawn (review R48 M3): in
/// the list of the family and on the points of all its drawings, so that a name typed at a
/// point of the schematic or the plan renames the connection everywhere.
pub fn rename_connection(prj: &mut Project, key: &str, old: &str, new: &str) -> Result<(), String> {
    if old == new {
        return Ok(());
    }
    let before = super::connections_of(prj, key);
    if !before.iter().any(|c| c.name == old) || before.iter().any(|c| c.name == new) {
        return sync(prj, key);
    }
    let list = super::own_connections(prj, key)?;
    match list.iter_mut().find(|c| c.name == old) {
        Some(c) => c.rename(new),
        None => list.push(Connection { name: new.to_string(), base: old.to_string(), ..Default::default() }),
    }
    follow_connections(prj, key, &before)
}

/// Layers that follow variants `vs` and options `os`: a layer for each (a new one over the base
/// form only, review R58.17), none for one that is gone, the variants in their order, the names
/// and the kind of the options; the layers of an option for one variant stay.
pub fn sync_layers(layers: &mut Vec<SymbolLayer>, vs: &[Variant], os: &[FamilyOption]) {
    let old = std::mem::take(layers);
    for (n, v) in vs.iter().enumerate() {
        let mut l = old.iter().find(|l| l.role == LayerRole::Variant && l.key == v.key).cloned().unwrap_or_else(|| SymbolLayer {
            key: v.key.clone(),
            // Review R58.17: a new variant builds on the base form only; building on another
            // variant is set by hand in its properties (one kind of inheritance, seen there).
            ..Default::default()
        });
        l.name.clone_from(&v.name);
        // A variant inherits only from the variants under it (before it in the list).
        let under = |k: &String| vs[..n].iter().any(|x| &x.key == k);
        if !l.base.is_empty() && !under(&l.base) {
            l.base.clear();
        }
        l.more.retain(under);
        if l.base.is_empty() && !l.more.is_empty() {
            l.base = l.more.remove(0);
        }
        layers.push(l);
    }
    for o in os {
        let mut own: Vec<SymbolLayer> = old.iter().filter(|l| l.role == LayerRole::Option && l.key == o.key && (l.variant.is_empty() || vs.iter().any(|v| v.key == l.variant))).cloned().collect();
        if !own.iter().any(|l| l.variant.is_empty()) {
            own.insert(0, SymbolLayer { key: o.key.clone(), role: LayerRole::Option, ..Default::default() });
        }
        for l in &mut own {
            l.name.clone_from(&o.name);
            l.replaces = o.change;
        }
        layers.extend(own);
    }
    // The layers shown by the number, those of a condition of their own and the groups of
    // the user stay as they are (concept v2 3.2, 0.8).
    layers.extend(old.into_iter().filter(|l| is_count_layer(l) || is_when_layer(l)));
}

/// Whether layer `l` has a condition of its own or is a group of the user (concept v2 3.2,
/// 0.8) rather than the layer of a variant or an option.
pub fn is_when_layer(l: &SymbolLayer) -> bool {
    l.key.starts_with(crate::symbols::layers::WHEN_LAYER) || l.group
}

/// Whether layer `l` is shown by the number of a family (`count>1`, see
/// `symbols::layers::COUNT_ABOVE`) rather than by an option.
pub fn is_count_layer(l: &SymbolLayer) -> bool {
    l.role == LayerRole::Option && l.key.starts_with(crate::symbols::layers::COUNT_ABOVE)
}

/// The drawing of family `key` itself (not one of its base family).
pub fn own_drawing(prj: &Project, key: &str, which: Drawing) -> String {
    prj.property_db.families.iter().find(|f| f.key == key).map(|f| match which {
        Drawing::Schematic => f.schematic.clone(),
        Drawing::Plan => f.plan.clone(),
    }).unwrap_or_default()
}

/// A key not used by the variants (options) of family `key`: `variant<n>` for a variant,
/// `option<n>` for an option; never a number, which is a number of pieces (review P21).
fn free_key(prj: &Project, key: &str, option: bool) -> String {
    let used: Vec<String> = if option { options(prj, key).into_iter().map(|(_, o)| o.key.clone()).collect() } else { variants(prj, key).into_iter().map(|(_, v)| v.key.clone()).collect() };
    (1..).map(|n| if option { format!("option{n}") } else { format!("variant{n}") }).find(|k| !used.contains(k)).unwrap_or_default()
}

/// Adds a variant named `name` to family `key`; gives its key.
/// Changes what variant `v` of family `key` brings (review R56.13): its part (the field Part
/// of the pane Parameters) or the symbols by which devices drawn before are known.
pub fn edit_variant(prj: &mut Project, key: &str, v: &str, edit: impl FnOnce(&mut crate::model::families::Brings)) -> Result<(), String> {
    let list = super::params::own_mut(own(prj, key)?);
    let x = list.list.iter_mut().find(|p| p.key == super::params::TYPE).and_then(|p| p.values.iter_mut().find(|x| x.key == v)).ok_or_else(|| tr_fmt!("Device family {} has no variant {}", key, v))?;
    edit(&mut x.brings);
    Ok(())
}

pub fn add_variant(prj: &mut Project, key: &str, name: &str) -> Result<String, String> {
    // Of a family with a number: one number more (R33.2).
    if let Some((_, max, _)) = super::count_range(prj, key) {
        let list = super::params::own_mut(own(prj, key)?);
        let mut c = list.count().unwrap_or_default();
        c.max = max + 1;
        list.set_count(&c);
        return Ok((max + 1).to_string());
    }
    let k = free_key(prj, key, false);
    super::params::own_mut(own(prj, key)?).add_variant(super::params::Value { key: k.clone(), name: name.into(), ..Default::default() });
    sync(prj, key)?;
    Ok(k)
}

/// Adds an option named `name` to family `key`; gives its key.
pub fn add_option(prj: &mut Project, key: &str, name: &str) -> Result<String, String> {
    let k = free_key(prj, key, true);
    super::params::own_mut(own(prj, key)?).add_yes_no(&k, name);
    sync(prj, key)?;
    Ok(k)
}

/// The kinds of parameter of a family (R33.11), added by [`add_parameter`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParameterKind {
    /// A number (the outlets of a socket outlet).
    Count,
    /// A choice of exactly one value, with a default.
    Exactly,
    /// A choice of none or one value.
    AtMost,
    /// Yes or no.
    YesNo,
}

impl ParameterKind {
    pub const ALL: [ParameterKind; 4] = [ParameterKind::Count, ParameterKind::Exactly, ParameterKind::AtMost, ParameterKind::YesNo];

    /// Its key in commands: `count`, `exactly`, `at_most`, `yes_no`.
    pub fn key(self) -> &'static str {
        match self {
            ParameterKind::Count => "count",
            ParameterKind::Exactly => "exactly",
            ParameterKind::AtMost => "at_most",
            ParameterKind::YesNo => "yes_no",
        }
    }

    pub fn from_key(key: &str) -> Option<ParameterKind> {
        ParameterKind::ALL.into_iter().find(|k| k.key() == key.trim())
    }
}

/// Sets the number of pieces of family `key` (concept v2 0.2: a property of every family,
/// 1 to 1 without a number): a family without a number gets one when more than one piece
/// is allowed; the default stays within the range.
pub fn set_pieces(prj: &mut Project, key: &str, min: u32, max: u32) -> Result<(), String> {
    let min = min.max(1);
    let max = max.max(min);
    if super::count_range(prj, key).is_none() {
        if max == 1 {
            return Ok(());
        }
        add_parameter(prj, key, ParameterKind::Count)?;
    }
    let c = super::count_def(prj, key).map(|(_, c)| c.clone()).ok_or_else(|| tr("The family has no number").to_string())?;
    let list = super::params::own_mut(own(prj, key)?);
    let mut c = list.count().unwrap_or(c);
    c.min = if min == 1 { 0 } else { min };
    c.max = max;
    if c.default != 0 {
        c.default = c.default.clamp(min, max);
    }
    list.set_count(&c);
    sync(prj, key)
}

/// Adds a parameter of kind `kind` to family `key` (R33.11, the pane Parameters and the
/// command `add_family_parameter` alike): a number, a choice with its first values
/// (exactly one: two of them and the first the default; at most one: one) or a yes/no;
/// gives the key of its first value.
pub fn add_parameter(prj: &mut Project, key: &str, kind: ParameterKind) -> Result<Option<String>, String> {
    if kind == ParameterKind::Count {
        if super::count_range(prj, key).is_some() {
            return Err(tr("The family has a number already").into());
        }
        // Variants named by numbers (a new family's first one, `1`) become the numbers.
        let numbers: Vec<u32> = variants(prj, key).iter().filter_map(|(_, v)| v.key.parse().ok()).collect();
        if numbers.len() != variants(prj, key).len() {
            return Err(tr("A family with variants of its own cannot have a number: delete its variants first").into());
        }
        let max = numbers.iter().copied().max().unwrap_or(0).max(4);
        let list = super::params::own_mut(own(prj, key)?);
        // No name: shown as "Number of pieces" in the language of whoever looks (a name
        // stored here kept the language of the one who made it, e.g. an MCP server).
        list.set_count(&crate::model::families::Count { max, ..Default::default() });
        // Made from the number from now on; one with a part of its own stays.
        for p in list.list.iter_mut().filter(|p| matches!(p.kind, super::params::Kind::Count { .. })) {
            p.values.retain(|v| !v.brings.part.is_empty());
        }
        sync(prj, key)?;
        return Ok(None);
    }
    if kind == ParameterKind::YesNo {
        let n = options(prj, key).len() + 1;
        return add_option(prj, key, &tr_fmt!("Option {}", n)).map(Some);
    }
    let used: Vec<String> = options(prj, key).into_iter().map(|(_, o)| o.group.clone()).collect();
    let group = (1..).map(|n| tr_fmt!("Parameter {}", n)).find(|g| !used.contains(g)).unwrap_or_default();
    let n = if kind == ParameterKind::Exactly { 2 } else { 1 };
    let used: Vec<String> = options(prj, key).into_iter().map(|(_, o)| o.key.clone()).collect();
    let keys: Vec<String> = (1..).map(|n| format!("option{n}")).filter(|k| !used.contains(k)).take(n).collect();
    let values: Vec<(String, String)> = keys.iter().zip(1..).map(|(k, i)| (k.clone(), tr_fmt!("Value {}", i))).collect();
    let exactly = kind == ParameterKind::Exactly;
    super::params::own_mut(own(prj, key)?).add_choice(&group, &values, exactly, if exactly { &keys[0] } else { "" });
    sync(prj, key)?;
    Ok(keys.into_iter().next())
}

/// A parameter as the dialog New parameter and the command `add_family_parameter` make
/// it: its kind and name, the names of its values (none: those `add_parameter` makes) with
/// the keys wanted for them, the value chosen by default (an index into `values`) and, for
/// a number, its smallest, largest and default number.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NamedParameter {
    pub kind: Option<ParameterKind>,
    pub name: String,
    pub values: Vec<String>,
    pub keys: Vec<String>,
    pub default_value: usize,
    pub min: Option<u32>,
    pub max: Option<u32>,
    pub default: Option<u32>,
}

/// Adds parameter `p` to family `key` (`add_parameter`, then named and given its values);
/// gives the keys of its values.
pub fn add_named_parameter(prj: &mut Project, key: &str, p: &NamedParameter) -> Result<Vec<String>, String> {
    let kind = p.kind.ok_or_else(|| tr("Choose the kind of the parameter").to_string())?;
    let name = p.name.trim().to_string();
    let names: Vec<String> = p.values.iter().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect();
    let wanted: Vec<String> = p.keys.iter().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect();
    let first = add_parameter(prj, key, kind)?;
    let mut keys: Vec<String> = Vec::new();
    match (kind, first) {
        (ParameterKind::Count, _) => {
            let list = super::params::own_mut(own(prj, key)?);
            if let Some(mut c) = list.count() {
                c.name.clone_from(&name);
                if let Some(n) = p.min {
                    c.min = n;
                }
                if let Some(n) = p.max {
                    c.max = n;
                }
                if let Some(n) = p.default {
                    c.default = n;
                }
                list.set_count(&c);
            }
        }
        (ParameterKind::YesNo, Some(o)) => {
            if !name.is_empty() {
                super::params::own_mut(own(prj, key)?).rename(&o, &name);
            }
            keys.push(match wanted.first() {
                Some(k) => rename_option(prj, key, &o, k).map(|()| k.clone())?,
                None => o,
            });
        }
        (_, Some(o)) => {
            let group = options(prj, key).into_iter().find(|(_, x)| x.key == o).map(|(_, x)| x.group.clone()).unwrap_or_default();
            let named = !name.is_empty();
            let name = if name.is_empty() { group.clone() } else { name };
            rename_group(prj, key, &group, &name)?;
            if named {
                // Made with a name, it takes its key from that name (review R56.13: `mounting_style`),
                // not from the name it had for a moment; the key stays when it is renamed later.
                let list = super::params::own_mut(own(prj, key)?);
                let want = super::params::key_of(&name);
                let reserved = [super::params::TYPE, super::COUNT_PARAMETER, super::params::PRODUCT];
                if !reserved.contains(&want.as_str()) && !list.list.iter().any(|x| x.key == want) {
                    if let Some(x) = list.list.iter_mut().find(|x| x.name == name) {
                        x.key = want;
                    }
                }
            }
            let made: Vec<String> = options(prj, key).into_iter().filter(|(_, x)| x.group == name).map(|(_, x)| x.key.clone()).collect();
            for (i, n) in names.iter().enumerate() {
                let k = match made.get(i) {
                    Some(k) => {
                        super::params::own_mut(own(prj, key)?).rename(k, n);
                        k.clone()
                    }
                    None => add_value(prj, key, &name, n)?,
                };
                keys.push(match wanted.get(i) {
                    Some(w) if *w != k => rename_option(prj, key, &k, w).map(|()| w.clone())?,
                    _ => k,
                });
            }
            // Values asked for fewer than made: the others go.
            for k in made.iter().skip(names.len().max(1)) {
                remove_option(prj, key, k)?;
            }
            if names.is_empty() {
                keys = made.into_iter().take(1).collect();
            }
            let list = super::params::own_mut(own(prj, key)?);
            if let (true, Some(k)) = (list.defaults().contains_key(&name), keys.get(p.default_value).or(keys.first())) {
                list.set_default(&name, k);
            }
        }
        (_, None) => {}
    }
    sync(prj, key)?;
    Ok(keys)
}

/// Adds a value named `name` to the choice `group` of family `key` (the button + of a
/// folder of the pane Parameters); gives its key.
pub fn add_value(prj: &mut Project, key: &str, group: &str, name: &str) -> Result<String, String> {
    let o = add_option(prj, key, name)?;
    super::params::own_mut(own(prj, key)?).move_into(&o, group);
    sync(prj, key)?;
    Ok(o)
}

/// Removes the choice `group` of family `key` with all its values.
pub fn remove_group(prj: &mut Project, key: &str, group: &str) -> Result<(), String> {
    let keys: Vec<String> = options(prj, key).into_iter().filter(|(_, o)| o.group == group).map(|(_, o)| o.key.clone()).collect();
    if keys.is_empty() {
        return Err(tr_fmt!("Device family {} has no parameter {}", key, group));
    }
    let list = super::params::own_mut(own(prj, key)?);
    if let Some(o) = keys.iter().find(|k| !list.list.iter().any(|p| &p.key == *k || p.values.iter().any(|v| &v.key == *k))) {
        return Err(tr_fmt!("Device family {} has no option {}", key, o));
    }
    list.remove_group(group);
    sync(prj, key)
}

/// Gives the choice `old` of family `key` the name `new` (its values, whether it is always
/// chosen and its default follow; inherited values become the family's own).
pub fn rename_group(prj: &mut Project, key: &str, old: &str, new: &str) -> Result<(), String> {
    let new = new.trim().to_string();
    if new.is_empty() || options(prj, key).iter().any(|(_, o)| o.group == new) {
        return Err(tr_fmt!("A parameter named {} is there already", new));
    }
    let inherited: Vec<FamilyOption> = options(prj, key).into_iter().filter(|(of, o)| of.key != key && o.group == old).map(|(_, o)| o.clone()).collect();
    let mut f = own_form(prj, key)?;
    for o in inherited {
        if !f.options.iter().any(|x| x.key == o.key) {
            f.options.push(o);
        }
    }
    // The key of the parameter stays (B4.7).
    f.options.iter_mut().filter(|o| o.group == old).for_each(|o| {
        o.parameter = super::parameter_key(o);
        o.group.clone_from(&new);
    });
    let o = &mut *f;
    for g in o.required.iter_mut().chain(o.together.iter_mut()) {
        if g == old {
            g.clone_from(&new);
        }
    }
    if let Some(d) = f.defaults.remove(old) {
        f.defaults.insert(new, d);
    }
    drop(f);
    sync(prj, key)
}

/// Removes variant `v` of family `key` with its layers; the variants drawn over it are
/// drawn over what it was drawn over, the combinations with it go.
pub fn remove_variant(prj: &mut Project, key: &str, v: &str) -> Result<(), String> {
    if !super::params::own_mut(own(prj, key)?).remove_variant(v) {
        return Err(tr_fmt!("Device family {} has no variant {}", key, v));
    }
    for sym in Drawing::ALL.map(|w| own_drawing(prj, key, w)) {
        if let Some(u) = prj.symbols.iter_mut().find(|u| !sym.is_empty() && u.key == sym) {
            if let Some(i) = u.layers.iter().position(|l| l.role == LayerRole::Variant && l.key == v) {
                crate::symbols::layers::remove(&mut u.layers, i);
            }
        }
    }
    sync(prj, key)
}

/// Removes option `o` of family `key` with its layers and the combinations with it.
pub fn remove_option(prj: &mut Project, key: &str, o: &str) -> Result<(), String> {
    let list = super::params::own_mut(own(prj, key)?);
    let variant = list.list.iter().any(|p| p.role == super::params::Role::Settable && (matches!(p.kind, super::params::Kind::Count { .. }) || (p.key == super::params::TYPE && p.name.is_empty())) && p.values.iter().any(|v| v.key == o));
    let there = list.list.iter().any(|p| p.role == super::params::Role::Settable && ((p.kind == super::params::Kind::YesNo && p.key == o) || (matches!(p.kind, super::params::Kind::Choice { .. }) && p.values.iter().any(|v| v.key == o))));
    if variant || !there {
        return Err(tr_fmt!("Device family {} has no option {}", key, o));
    }
    list.remove_value(o);
    sync(prj, key)
}

/// Moves variant `v` of family `key` one place up (towards the end of the list: drawn
/// later) or down.
pub fn move_variant(prj: &mut Project, key: &str, v: &str, up: bool) -> Result<(), String> {
    let list = super::params::own_mut(own(prj, key)?);
    let i = list.variant_place(v).ok_or_else(|| tr_fmt!("Device family {} has no variant {}", key, v))?;
    if let Some(j) = if up { Some(i + 1) } else { i.checked_sub(1) } {
        list.place_variant(v, j);
    }
    sync(prj, key)
}

/// Moves option `o` of family `key` one place up (later: drawn over the others, and
/// winning where two options change the same property of an element) or down.
pub fn move_option(prj: &mut Project, key: &str, o: &str, up: bool) -> Result<(), String> {
    // Only inside its parameter (review R35.2): the next value of the same one above or
    // below; at the end of the parameter nothing moves.
    if !super::params::own_mut(own(prj, key)?).move_value(o, up) {
        return Err(tr_fmt!("Device family {} has no option {}", key, o));
    }
    sync(prj, key)
}


/// Moves option `o` of family `key` to place `to` of its list (dragged onto another).
pub fn move_option_to(prj: &mut Project, key: &str, o: &str, to: usize) -> Result<(), String> {
    let mut f = own_form(prj, key)?;
    let i = f.options.iter().position(|x| x.key == o).ok_or_else(|| tr_fmt!("Device family {} has no option {}", key, o))?;
    let x = f.options.remove(i);
    let to = to.min(f.options.len());
    f.options.insert(to, x);
    drop(f);
    sync(prj, key)
}

/// The parameters of options of groups `groups` (review R36.1): the values of a group
/// (compared translated) or a value of its own (yes or no), each as the indices of its
/// values in their order, the parameters in the order of the place of their last value
/// (the editor lists the last one at the top).
pub fn parameter_blocks(groups: &[&str]) -> Vec<Vec<usize>> {
    let name = |i: usize| if groups[i].is_empty() { format!("\u{0}{i}") } else { super::translated(groups[i]) };
    let mut blocks: Vec<(String, Vec<usize>)> = Vec::new();
    for i in 0..groups.len() {
        let n = name(i);
        match blocks.iter_mut().find(|(k, _)| *k == n) {
            Some((_, b)) => b.push(i),
            None => blocks.push((n, vec![i])),
        }
    }
    let mut out: Vec<Vec<usize>> = blocks.into_iter().map(|(_, b)| b).collect();
    out.sort_by_key(|b| b.last().copied());
    out
}

/// The own options of family `key` reordered by `change` of their parameters
/// ([`parameter_blocks`]); option `o` names the parameter moved.
fn reorder_parameters(prj: &mut Project, key: &str, o: &str, change: impl FnOnce(&mut Vec<Vec<usize>>, usize)) -> Result<(), String> {
    let mut f = own_form(prj, key)?;
    let groups: Vec<&str> = f.options.iter().map(|x| x.group.as_str()).collect();
    let mut blocks = parameter_blocks(&groups);
    let at = blocks.iter().position(|b| b.iter().any(|i| f.options[*i].key == o)).ok_or_else(|| tr_fmt!("Device family {} has no option {}", key, o))?;
    change(&mut blocks, at);
    let options = std::mem::take(&mut f.options);
    f.options = blocks.into_iter().flatten().map(|i| options[i].clone()).collect();
    drop(f);
    sync(prj, key)
}

/// Moves the parameter of option `o` of family `key` with all its values one place up
/// (later: drawn over the others) or down (review R36.1); at the end nothing moves.
pub fn move_parameter(prj: &mut Project, key: &str, o: &str, up: bool) -> Result<(), String> {
    reorder_parameters(prj, key, o, |blocks, at| {
        let to = if up { at + 1 } else { at.wrapping_sub(1) };
        if to < blocks.len() {
            blocks.swap(at, to);
        }
    })
}

/// Moves the parameter of option `o` of family `key` with all its values to the place of
/// the parameter of option `target` (dragged onto it, review R36.1).
pub fn move_parameter_to(prj: &mut Project, key: &str, o: &str, target: &str) -> Result<(), String> {
    let f = own_form(prj, key)?;
    let groups: Vec<&str> = f.options.iter().map(|x| x.group.as_str()).collect();
    let to = parameter_blocks(&groups).iter().position(|b| b.iter().any(|i| f.options[*i].key == target)).ok_or_else(|| tr_fmt!("Device family {} has no option {}", key, target))?;
    drop(f);
    reorder_parameters(prj, key, o, |blocks, at| {
        let b = blocks.remove(at);
        blocks.insert(to.min(blocks.len()), b);
    })
}

/// Moves variant `v` of family `key` to place `to` of its list (dragged onto another).
pub fn move_variant_to(prj: &mut Project, key: &str, v: &str, to: usize) -> Result<(), String> {
    if !super::params::own_mut(own(prj, key)?).place_variant(v, to) {
        return Err(tr_fmt!("Device family {} has no variant {}", key, v));
    }
    sync(prj, key)
}

/// Gives variant `old` of family `key` the key `new`: its layers, the layers drawn over
/// it, its combinations and the options fitting it follow.
pub fn rename_variant(prj: &mut Project, key: &str, old: &str, new: &str) -> Result<(), String> {
    let new = new.trim();
    if new.is_empty() || variants(prj, key).iter().any(|(_, v)| v.key == new) {
        return Err(tr_fmt!("Variant {} exists already", new));
    }
    if !crate::symbols::layers::own_variant_key(new) {
        return Err(tr_fmt!("The key {} is a number: it would be taken for a number of pieces", new));
    }
    if !super::params::own_mut(own(prj, key)?).rekey_variant(old, new) {
        return Err(tr_fmt!("Device family {} has no variant {}", key, old));
    }
    for sym in Drawing::ALL.map(|w| own_drawing(prj, key, w)) {
        if let Some(u) = prj.symbols.iter_mut().find(|u| !sym.is_empty() && u.key == sym) {
            crate::symbols::layers::rename_variant(&mut u.layers, old, new);
        }
    }
    sync(prj, key)
}

/// Gives option `old` of family `key` the key `new`, with its layers and combinations.
pub fn rename_option(prj: &mut Project, key: &str, old: &str, new: &str) -> Result<(), String> {
    let new = new.trim();
    if new.is_empty() || options(prj, key).iter().any(|(_, o)| o.key == new) {
        return Err(tr_fmt!("Option {} exists already", new));
    }
    let f = own(prj, key)?;
    if !super::params::own_mut(f).rekey_value(old, new) {
        return Err(tr_fmt!("Device family {} has no option {}", key, old));
    }
    // The conditions and numbers naming it follow (bodies, their changes, connections,
    // presets, defaults), so that nothing loses its value.
    let w = |t: &mut String| *t = rename_word(t, old, new);
    for b in f.bodies.iter_mut().flatten() {
        b.when.iter_mut().for_each(w);
        b.changes.iter_mut().flat_map(|c| c.when.iter_mut()).for_each(w);
        [&mut b.repeat, &mut b.shift, &mut b.grow, &mut b.raise].into_iter().for_each(w);
        b.steps.iter_mut().for_each(w);
    }
    for c in &mut f.connections {
        c.when.iter_mut().for_each(w);
    }
    for sym in Drawing::ALL.map(|w| own_drawing(prj, key, w)) {
        if let Some(u) = prj.symbols.iter_mut().find(|u| !sym.is_empty() && u.key == sym) {
            for l in u.layers.iter_mut().filter(|l| l.role == LayerRole::Option && l.key == old) {
                l.key = new.into();
            }
        }
    }
    sync(prj, key)
}

/// `text` (a condition or a number of the values) with the word `old` replaced by `new`.
pub fn rename_word(text: &str, old: &str, new: &str) -> String {
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(|c: char| word(c)) {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(|c: char| !word(c)).unwrap_or(rest.len());
        out.push_str(if &rest[..end] == old { new } else { &rest[..end] });
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Lets variant `v` of family `key` be drawn over the variants `bases` in drawing `which`
/// (see `symbols::layers::set_bases`).
pub fn set_variant_bases(prj: &mut Project, key: &str, which: Drawing, v: &str, bases: &[String]) -> Result<(), String> {
    let sym = own_drawing(prj, key, which);
    let u = prj.symbols.iter_mut().find(|u| !sym.is_empty() && u.key == sym).ok_or_else(|| tr_fmt!("Device family {} has no drawing", key))?;
    let i = u.layers.iter().position(|l| l.role == LayerRole::Variant && l.key == v).ok_or_else(|| tr_fmt!("Device family {} has no variant {}", key, v))?;
    crate::symbols::layers::set_bases(&mut u.layers, i, bases);
    Ok(())
}

/// Gives option `o` of family `key` a layer of its own for variant `v` in drawing
/// `which` (a copy of the general one), unless it has one; gives its index.
pub fn own_option_layer(prj: &mut Project, key: &str, which: Drawing, o: &str, v: &str) -> Result<usize, String> {
    let sym = own_drawing(prj, key, which);
    let u = prj.symbols.iter_mut().find(|u| !sym.is_empty() && u.key == sym).ok_or_else(|| tr_fmt!("Device family {} has no drawing", key))?;
    if let Some(i) = u.layers.iter().position(|l| l.role == LayerRole::Option && l.key == o && l.variant == v) {
        return Ok(i);
    }
    let general = u.layers.iter().position(|l| l.role == LayerRole::Option && l.key == o && l.variant.is_empty()).ok_or_else(|| tr_fmt!("Device family {} has no option {}", key, o))?;
    let mut l = u.layers[general].clone();
    l.variant = v.into();
    // A change starts from the drawing of the variant it replaces.
    if l.replaces && l.prims.is_empty() {
        if let Some(var) = u.layers.iter().find(|x| x.role == LayerRole::Variant && x.key == v) {
            l.prims.clone_from(&var.prims);
        }
    }
    u.layers.insert(general + 1, l);
    Ok(general + 1)
}

#[cfg(test)]
mod tests;

/// Element `from` of drawing `which` of family `key` moved to the layer `to` (empty: the
/// common graphics), at its end (review R48.14: an element drawn with the base form used
/// with a value, or back). What points at elements follows: the rules, what layers hide or
/// change. Gives the element where it is now.
pub fn move_element(prj: &mut Project, key: &str, which: Drawing, from: &crate::symbols::layers::Element, to: &str) -> Result<crate::symbols::layers::Element, String> {
    if from.layer == to {
        return Ok(from.clone());
    }
    let sym = ensure(prj, key, which, &|_, _| None)?;
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).ok_or_else(|| format!("no drawing {sym}"))?;
    move_in(u, from, to)
}

/// Element `from` of drawing `u` moved to the layer `to` (empty: the common graphics), at its
/// end; what points at elements follows (see [`move_element`]). Gives the element where it is
/// now.
pub fn move_in(u: &mut UserSymbol, from: &crate::symbols::layers::Element, to: &str) -> Result<crate::symbols::layers::Element, String> {
    use crate::symbols::layers::Element;
    if from.layer == to {
        return Ok(from.clone());
    }
    if !to.is_empty() && !u.layers.iter().any(|l| l.key == to) {
        return Err(format!("no layer {to}"));
    }
    let (q, id) = match u.layers.iter_mut().find(|l| l.key == from.layer) {
        Some(l) if from.index < l.prims.len() => (l.prims.remove(from.index), if from.index < l.ids.len() { l.ids.remove(from.index) } else { String::new() }),
        None if from.layer.is_empty() && from.index < u.prims.len() => (u.prims.remove(from.index), if from.index < u.ids.len() { u.ids.remove(from.index) } else { String::new() }),
        _ => return Err(format!("no element {} on layer {}", from.index, from.layer)),
    };
    let index = match u.layers.iter_mut().find(|l| l.key == to) {
        Some(l) => {
            l.prims.push(q);
            l.ids.push(id.clone());
            l.prims.len() - 1
        }
        None => {
            u.prims.push(q);
            u.ids.push(id.clone());
            u.prims.len() - 1
        }
    };
    let now = Element { layer: to.to_string(), id, index };
    let follow = |e: &mut Element| {
        if e.same(from) {
            *e = now.clone();
        } else if e.layer == from.layer && e.index > from.index {
            e.index -= 1;
        }
    };
    u.rules.list.iter_mut().for_each(|r| follow(&mut r.element));
    for l in u.layers.iter_mut() {
        l.hides.iter_mut().for_each(follow);
        l.changes.iter_mut().for_each(|c| follow(&mut c.element));
    }
    Ok(now)
}
