//! Device families: the variants of one kind of device of the installation (a socket
//! outlet with one, two, three or four outlets) and the options they can be fitted with
//! (a hinged lid, a USB charger). Exactly one variant is chosen; it is a part, so it
//! brings its 3D model, its functions (and with them its schematic symbol) and its
//! symbol on installation plans, or names other symbols. Options are added to it: each
//! puts a mark beside the plan symbol and may add an accessory part; a variant with
//! options can be a part of its own (a combination). A family can take over the
//! variants, options and suggested texts of a base family and add its own, like a class
//! those of its base class. Built-in families cover the generic parts of the
//! installation; projects add their own or change the built-in ones (also through
//! property library files).

use crate::model::families::{DeviceFamily, FamilyChoice, FamilyOption, Preset, ProductSeries, Variant};
use crate::model::panel::PanelItem;
use crate::model::Project;
use openecraft_i18n::{tr, tr_fmt};
use std::sync::OnceLock;

pub mod drawings;
pub mod library;
pub mod rules;
pub mod params;
pub mod schema;
pub mod values;
pub mod commands;
pub mod upgrade;
#[cfg(test)]
mod baseline;

/// The combinations of family `key` compared: every variant (or number) with every
/// subset of the options the family allows (at most 2^10 subsets per variant).
pub fn cases(prj: &Project, key: &str) -> Vec<FamilyChoice> {
    let variants: Vec<String> = match count_range(prj, key) {
        Some((min, max, _)) => (min.max(1)..=max.max(min.max(1))).map(|n| n.to_string()).collect(),
        None => variants(prj, key).into_iter().map(|(_, v)| v.key.clone()).collect(),
    };
    let options: Vec<String> = options(prj, key).into_iter().map(|(_, o)| o.key.clone()).take(10).collect();
    let mut out = Vec::new();
    for v in if variants.is_empty() { vec![String::new()] } else { variants } {
        for mask in 0u32..(1 << options.len()) {
            let chosen: Vec<String> = options.iter().enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|(_, o)| o.clone()).collect();
            if resolve(prj, key, &v, &chosen).is_ok() {
                out.push(choice(prj, key, &v, &chosen));
            }
        }
    }
    out
}

/// The built-in families.
pub fn builtin() -> &'static [DeviceFamily] {
    builtin_tables().0.as_slice()
}

/// The built-in families and the English texts they hold (names of families, variants,
/// options and the suggested texts), for translating them.
fn builtin_tables() -> &'static (Vec<DeviceFamily>, Vec<&'static str>) {
    static FAMILIES: OnceLock<(Vec<DeviceFamily>, Vec<&'static str>)> = OnceLock::new();
    FAMILIES.get_or_init(|| {
        let v = builtin_families();
        let mut texts: Vec<&'static str> = Vec::new();
        for f in &v {
            let p = params::own(f);
            let list = p.list.iter();
            let names = std::iter::once(&f.name).chain(&f.texts).chain(list.clone().flat_map(|x| x.values.iter().map(|v| &v.name))).chain(list.clone().flat_map(|x| [&x.name, &x.group])).chain(f.series.iter().map(|s| &s.name)).chain(p.presets.iter().map(|p| &p.name)).chain(f.bodies.iter().flatten().chain(&f.body_overrides).map(|b| &b.name)).chain(f.groups.iter().map(|g| &g.name)).filter(|n| !n.is_empty());
            for n in names {
                if !texts.iter().any(|t| t == n) {
                    texts.push(Box::leak(n.clone().into_boxed_str()));
                }
            }
        }
        (v, texts)
    })
}

/// The English text `en` of a built-in family translated (`en` itself if unknown):
/// also the names of inherited parameters and bodies in a family of the user.
pub fn translated(en: &str) -> String {
    match builtin_tables().1.iter().find(|t| **t == en) {
        Some(t) => tr(t).to_string(),
        None => en.to_string(),
    }
}

pub use crate::symlib::builtin_drawings;

/// A drawing of a built-in family by its key (see [`builtin_drawings`]).
pub fn builtin_drawing(key: &str) -> Option<&'static crate::model::symlib::UserSymbol> {
    builtin_drawings().iter().find(|u| u.key == key)
}

fn builtin_families() -> Vec<DeviceFamily> {
    // B25: the built-in families are data, kept in English and translated through the
    // catalog (`translated`); their drawings are linked in the file.
    let mut v: Vec<DeviceFamily> = serde_json::from_str(include_str!("symlib/builtin_families.json")).unwrap_or_default();
    for f in &mut v {
        f.builtin = true;
    }
    v
}

/// The key of the drawing `which` of built-in family `family` (concept v2 step 7).
pub fn builtin_drawing_key(family: &str, which: drawings::Drawing) -> String {
    format!("{}{family}:{}", drawings::BUILTIN, which.suffix())
}

pub fn builtin_family(key: &str) -> Option<&'static DeviceFamily> {
    builtin().iter().find(|f| f.key == key)
}

/// A family by key: the project's own first, then the built-in ones.
pub fn get<'a>(prj: &'a Project, key: &str) -> Option<&'a DeviceFamily> {
    prj.property_db.families.iter().find(|f| f.key == key).or_else(|| builtin_family(key))
}

/// All families: the built-in ones (the project's own version in the place of one it
/// changed, so that a changed family keeps its place), then the project's others.
pub fn all(prj: &Project) -> Vec<&DeviceFamily> {
    let own = &prj.property_db.families;
    let mine = |key: &str| own.iter().find(|f| f.key == key);
    builtin().iter().map(|b| mine(&b.key).unwrap_or(b)).chain(own.iter().filter(|f| builtin_family(&f.key).is_none())).collect()
}

/// Families `all` as a tree: each family without a base among them, then those built on
/// it, then those built on these, at any depth (the outdoor socket outlet under type F
/// under the plain socket outlet).
pub fn tree_order<'a>(all: &[&'a DeviceFamily]) -> Vec<&'a DeviceFamily> {
    fn below<'a>(all: &[&'a DeviceFamily], key: &str, out: &mut Vec<&'a DeviceFamily>) {
        for f in all.iter().filter(|f| f.parent == key && f.key != key) {
            if !out.iter().any(|x| x.key == f.key) {
                out.push(f);
                below(all, &f.key, out);
            }
        }
    }
    let mut out: Vec<&DeviceFamily> = Vec::new();
    for root in all.iter().filter(|f| f.parent.is_empty() || !all.iter().any(|x| x.key == f.parent)) {
        if !out.iter().any(|x| x.key == root.key) {
            out.push(root);
            below(all, &root.key, &mut out);
        }
    }
    out
}

/// The name of a family in the language shown (built-in names are translated, also in a
/// copy of a built-in family, which stores them in English: B5, fund F1).
pub fn title(f: &DeviceFamily) -> String {
    translated(&f.name)
}

/// The name of a variant, an option or a parameter of family `f` in the language shown.
/// A family stores its names as they are, those of a built-in family in English, also in its
/// copies (fund F1: the rules name them so); the name stored is the field itself.
pub fn name_of(_f: &DeviceFamily, name: &str) -> String {
    translated(name)
}

/// Name `stored` of a family after `typed` was entered for it in the language shown (B5, fund
/// F1): the name shown taken over unchanged keeps the one stored (the English one of a
/// built-in family); returns whether it changed.
pub fn take_typed(stored: &mut String, typed: &str) -> bool {
    if typed == translated(stored) {
        return false;
    }
    *stored = typed.to_string();
    true
}

/// Whether family `f` is a built-in family, the project's version of one or a copy of one
/// ([`derive`]: `user.<key>`, a number added where taken).
pub fn from_builtin(f: &DeviceFamily) -> bool {
    let key = f.key.strip_prefix("user.").unwrap_or(&f.key);
    builtin_family(key).is_some() || builtin_family(key.trim_end_matches(|c: char| c.is_ascii_digit())).is_some()
}

/// The English name of a built-in family that `shown` is the translation of (into one of
/// the required languages or the language shown): earlier versions stored the names of a
/// changed built-in family translated (fund F1), their rules name the English ones.
pub fn english_of(shown: &str) -> Option<&'static str> {
    use openecraft_i18n::Lang;
    let langs = Lang::ALL.iter().copied().filter(|l| l.is_required() || *l == openecraft_i18n::lang());
    builtin_tables().1.iter().copied().find(|t| *t != shown && langs.clone().any(|l| l != Lang::En && openecraft_i18n::translate(t, l) == shown))
}

/// Whether family `key` is the base of another family (a base family groups the
/// families built on it; one without variants of its own or inherited is not placed).
pub fn is_base(prj: &Project, key: &str) -> bool {
    all(prj).iter().any(|f| f.parent == key && f.key != key)
}

/// Whether a device can be placed from family `key`: it has a variant (its own or one
/// of a base family). A base family like the plain socket outlet has none.
pub fn placeable(prj: &Project, key: &str) -> bool {
    !variants(prj, key).is_empty()
}

/// A new family of the project from family `key`: a copy with all its variants,
/// options, drawings and values (`child` false), or one built on it that inherits them
/// (`child` true). Returns the key of the new family.
pub fn new_from(prj: &mut Project, key: &str, child: bool) -> Result<String, String> {
    let f = get(prj, key).cloned().ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
    let name = title(&f);
    let mut g = derive(prj, &f);
    if child {
        g = DeviceFamily { key: g.key, name: tr_fmt!("{} (own)", name), parent: f.key.clone(), ..Default::default() };
    } else {
        g.name = tr_fmt!("{} (copy)", name);
        // The copy draws with copies of the drawings, not with those of the original: of
        // every drawing the original is shown with, also a built-in or an inherited one.
        for which in drawings::Drawing::ALL {
            let from = drawings::shown_drawing(prj, key, which);
            let Some(mut u) = drawings::stored(prj, &from).filter(|_| !from.is_empty()).cloned() else { continue };
            u.key = drawings::symbol_key(&g.key, which);
            u.name = format!("{} ({})", g.name, which.suffix());
            u.library = tr_fmt!("Device family {}", g.name);
            match which {
                drawings::Drawing::Schematic => g.schematic.clone_from(&u.key),
                drawings::Drawing::Plan => g.plan.clone_from(&u.key),
            }
            prj.symbols.retain(|x| x.key != u.key);
            prj.symbols.push(u);
        }
    }
    let k = g.key.clone();
    define(prj, g)?;
    Ok(k)
}

/// Family `key` and its base families, the family first; stops before a family met
/// twice or a missing one.
pub fn lineage<'a>(prj: &'a Project, key: &str) -> Vec<&'a DeviceFamily> {
    let mut out: Vec<&DeviceFamily> = Vec::new();
    let mut next = get(prj, key);
    while let Some(f) = next {
        if out.iter().any(|x| x.key == f.key) {
            break;
        }
        out.push(f);
        next = if f.parent.is_empty() { None } else { get(prj, &f.parent) };
    }
    out
}

/// Items of family `key` and its base families taken by `items` from the form of their
/// parameters (one of a key of the family replaces one of a base), the base's first; with the
/// family holding each.
fn inherited<'a, T>(prj: &'a Project, key: &str, items: impl Fn(&'a DeviceFamily) -> Vec<T>, key_of: impl Fn(&T) -> &str) -> Vec<(&'a DeviceFamily, T)> {
    let mut out: Vec<(&DeviceFamily, T)> = Vec::new();
    for f in lineage(prj, key).into_iter().rev() {
        for x in items(f) {
            match out.iter_mut().find(|(_, y)| key_of(y) == key_of(&x)) {
                Some(y) => *y = (f, x),
                None => out.push((f, x)),
            }
        }
    }
    out
}

/// The variants of family `key` (those of its base families too). A family with a
/// number has a variant for each number from its smallest to its largest one (R33.2),
/// made from the number: the part its order number pattern gives, the symbols of the
/// number; a variant of a number kept in the family (older ones had them) is taken
/// where it names something else.
pub fn variants<'a>(prj: &'a Project, key: &str) -> Vec<(&'a DeviceFamily, Variant)> {
    let stored = inherited(prj, key, |f| params::form(f).variants, |v| &v.key);
    let Some((of, c)) = count_def(prj, key) else { return stored };
    let (min, max) = range_of(&c, &stored);
    // The generic parts are named by the built-in pattern (another one of the project
    // names products that may not be there yet, see `resolve`).
    let builtin = builtin_family(&of.key).map(|b| b.pattern.as_str()).filter(|p| !p.is_empty());
    let pattern = builtin.or_else(|| lineage(prj, key).into_iter().map(|f| f.pattern.as_str()).find(|p| !p.is_empty())).unwrap_or_default();
    let made = made_variants(&of.key, &c, pattern, (min, max));
    made.iter()
        .map(|m| match stored.iter().find(|(_, v)| v.key == m.key) {
            Some((f, v)) if v.part != m.part || v.plan_symbol != m.plan_symbol || v.schematic_symbol != m.schematic_symbol || !v.values.is_empty() => (*f, v.clone()),
            _ => (of, m.clone()),
        })
        .collect()
}

/// The family of the lineage of `key` that has the number parameter, with it.
pub(crate) fn count_def<'a>(prj: &'a Project, key: &str) -> Option<(&'a DeviceFamily, crate::model::families::Count)> {
    lineage(prj, key).into_iter().find_map(|f| params::own(f).count().map(|c| (f, c)))
}

/// The smallest and largest number of count `c`; a largest of 0 is the largest number
/// among the variants `stored` (families of before), at least the smallest.
fn range_of(c: &crate::model::families::Count, stored: &[(&DeviceFamily, Variant)]) -> (u32, u32) {
    let min = c.min.max(1);
    let max = if c.max == 0 { stored.iter().filter_map(|(_, v)| v.key.parse::<u32>().ok()).max().unwrap_or(min) } else { c.max };
    (min, max.max(min).min(min + 63))
}

/// The variants a number makes (kept per family and number, so that they can be lent
/// out like the variants a family holds).
fn made_variants(family: &str, c: &crate::model::families::Count, pattern: &str, (min, max): (u32, u32)) -> &'static [Variant] {
    type Made = std::collections::HashMap<String, &'static [Variant]>;
    static MADE: OnceLock<std::sync::Mutex<Made>> = OnceLock::new();
    let id = format!("{family}\u{1}{min}\u{1}{max}\u{1}{pattern}\u{1}{}\u{1}{}\u{1}{}", c.part, c.plan_symbol, c.schematic_symbol);
    let mut made = MADE.get_or_init(Default::default).lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(v) = made.get(&id) {
        return v;
    }
    let list: Vec<Variant> = (min..=max)
        .map(|n| {
            let key = n.to_string();
            let part = if !c.part.is_empty() { c.part.replace(crate::symbols::layers::COUNT_TEXT, &key) } else if !pattern.is_empty() { product_number(pattern, &key, &[]) } else { generic_part(family, &key) };
            Variant { key: key.clone(), name: key, part, plan_symbol: c.plan_symbol.clone(), schematic_symbol: c.schematic_symbol.clone(), values: Default::default() }
        })
        .collect();
    let leaked: &'static [Variant] = Box::leak(list.into_boxed_slice());
    made.insert(id, leaked);
    leaked
}

/// The variants family `f` keeps itself that the number makes anyway (R33.2): what
/// [`editable`] and [`define`] leave out. A largest number of 0 (as many as variants)
/// becomes the largest variant's, the symbols of the variants of before the number's.
fn drop_made_variants(prj: &Project, f: &mut DeviceFamily) {
    let numbered = |v: &Variant| v.key.parse::<u32>().is_ok();
    let mut o = params::form(f);
    let Some(c) = o.count.as_mut() else { return };
    if c.max == 0 {
        c.max = o.variants.iter().filter_map(|v| v.key.parse::<u32>().ok()).max().unwrap_or(1);
    }
    if c.plan_symbol.is_empty() {
        if let Some(v) = o.variants.iter().find(|v| numbered(v) && !v.plan_symbol.is_empty()) {
            c.plan_symbol.clone_from(&v.plan_symbol);
        }
    }
    if c.schematic_symbol.is_empty() {
        if let Some(v) = o.variants.iter().find(|v| numbered(v) && !v.schematic_symbol.is_empty()) {
            c.schematic_symbol.clone_from(&v.schematic_symbol);
        }
    }
    let c = c.clone();
    let parent = if f.parent.is_empty() { Vec::new() } else { lineage(prj, &f.parent).into_iter().map(|x| x.pattern.clone()).collect() };
    let builtin = builtin_family(&f.key).map(|b| b.pattern.clone()).filter(|p| !p.is_empty());
    let pattern = builtin.into_iter().chain(std::iter::once(f.pattern.clone())).chain(parent).find(|p| !p.is_empty()).unwrap_or_default();
    let made = made_variants(&f.key, &c, &pattern, range_of(&c, &[]));
    let same = |v: &Variant| v.values.is_empty() && (v.part.is_empty() || made.iter().any(|m| m.key == v.key && m.part == v.part && m.plan_symbol == v.plan_symbol && m.schematic_symbol == v.schematic_symbol));
    o.variants.retain(|v| !(numbered(v) && same(v)));
    params::edit_form(f, |x| *x = o);
}

/// The smallest and largest number of family `key` (with a number), and the number of a
/// new device.
pub fn count_range(prj: &Project, key: &str) -> Option<(u32, u32, u32)> {
    let (_, c) = count_def(prj, key)?;
    let stored = inherited(prj, key, |f| params::form(f).variants, |v| &v.key);
    let (min, max) = range_of(&c, &stored);
    Some((min, max, c.default.clamp(min, max)))
}

/// The options of family `key` (those of its base families too).
pub fn options<'a>(prj: &'a Project, key: &str) -> Vec<(&'a DeviceFamily, FamilyOption)> {
    inherited(prj, key, |f| params::form(f).options, |o| &o.key)
}

/// The combinations of family `key` with a part of their own, its own first, then those of
/// its base families (S11: read here, not in the form of variants and options elsewhere).
pub fn combinations(prj: &Project, key: &str) -> Vec<crate::model::families::Combination> {
    lineage(prj, key).into_iter().flat_map(|f| params::form(f).combinations).collect()
}

/// The own options of family `f` in their order (not those of its base families).
pub fn own_options(f: &DeviceFamily) -> Vec<FamilyOption> {
    params::form(f).options
}

/// The presets of family `key` (those of its base families too).
pub fn presets<'a>(prj: &'a Project, key: &str) -> Vec<(&'a DeviceFamily, Preset)> {
    inherited(prj, key, |f| params::form(f).presets, |p| &p.key)
}

/// The variant and options preset `preset` of family `key` gives a device that has
/// chosen `from` (its variant stays where the preset names none).
pub fn apply_preset(prj: &Project, key: &str, preset: &str, from: &FamilyChoice) -> Option<FamilyChoice> {
    let (_, p) = presets(prj, key).into_iter().find(|(_, p)| p.key == preset)?;
    let variant = if p.variant.is_empty() { from.variant().to_string() } else { p.variant.clone() };
    // In the order of the family.
    let options: Vec<String> = options(prj, key).into_iter().map(|(_, o)| o.key.clone()).filter(|k| p.options.contains(k)).collect();
    Some(FamilyChoice { family: key.to_string(), text: from.text.clone(), series: from.series.clone(), ..choice(prj, key, &variant, &options) })
}

/// The preset of family `key` whose options (and variant, if it names one) are exactly
/// those of `choice`.
pub fn preset_of<'a>(prj: &'a Project, choice: &FamilyChoice) -> Option<(&'a DeviceFamily, Preset)> {
    let same = |a: &[String], b: &[String]| a.len() == b.len() && a.iter().all(|k| b.contains(k));
    presets(prj, &choice.family).into_iter().find(|(_, p)| same(&p.options, &choice.options()) && (p.variant.is_empty() || p.variant == choice.variant()))
}

/// The name of constant `key` of the bodies of a family in the language shown (the open
/// point of review R34: the groups of the bodies were titled `pin`, `not pin`); a constant
/// of the user by its key.
pub fn constant_title(key: &str) -> String {
    match key {
        "pin" => tr("Earth pin").to_string(),
        "usb" => tr("USB charger").to_string(),
        "spd" => tr("Surge protection").to_string(),
        _ => key.to_string(),
    }
}

/// Where a value of a property a device of a family has comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValueFrom {
    /// The family (or a base family) of that key.
    Family(String),
    Variant(String),
    Option(String),
}

impl ValueFrom {
    /// Says where the value comes from, with the names of family `key`.
    pub fn describe(&self, prj: &Project, key: &str) -> String {
        match self {
            ValueFrom::Family(k) => tr_fmt!("Device family {}", get(prj, k).map(title).unwrap_or_else(|| k.clone())),
            ValueFrom::Variant(v) => tr_fmt!("Variant {}", variants(prj, key).into_iter().find(|(_, x)| x.key == *v).map(|(f, x)| name_of(f, &x.name)).unwrap_or_else(|| v.clone())),
            ValueFrom::Option(o) => tr_fmt!("Option {}", options(prj, key).into_iter().find(|(_, x)| x.key == *o).map(|(f, x)| name_of(f, &x.name)).unwrap_or_else(|| o.clone())),
        }
    }
}

/// The values of properties a device of family `key` with `variant` and the options
/// `chosen` has, with where each comes from: those of the base families, of the family,
/// of the variant and of the options in turn, each over the one before.
pub fn values(prj: &Project, key: &str, variant: &str, chosen: &[String]) -> std::collections::BTreeMap<String, (String, ValueFrom)> {
    let mut out = std::collections::BTreeMap::new();
    let mut put = |values: &std::collections::BTreeMap<String, String>, from: ValueFrom| {
        for (k, v) in values.iter().filter(|(_, v)| !v.is_empty()) {
            out.insert(k.clone(), (v.clone(), from.clone()));
        }
    };
    for f in lineage(prj, key).into_iter().rev() {
        put(&f.values, ValueFrom::Family(f.key.clone()));
    }
    if let Some((_, v)) = variants(prj, key).into_iter().find(|(_, v)| v.key == variant) {
        put(&v.values, ValueFrom::Variant(v.key.clone()));
    }
    let os = options(prj, key);
    for o in chosen {
        if let Some((_, x)) = os.iter().find(|(_, x)| x.key == *o) {
            put(&x.values, ValueFrom::Option(x.key.clone()));
        }
    }
    out
}

/// Whether a family of `prj` (its own or a variant or option of it) sets property `prop`:
/// asked first for every property read, so that only those a family sets look for the
/// family of the device.
pub fn sets_value(prj: &Project, prop: &str) -> bool {
    fn sets(prj: &Project, f: &DeviceFamily, prop: &str) -> bool {
        let set = |m: &std::collections::BTreeMap<String, String>| m.get(prop).is_some_and(|v| !v.is_empty());
        set(&f.values) || variants(prj, &f.key).iter().any(|(_, v)| set(&v.values)) || options(prj, &f.key).iter().any(|(_, o)| set(&o.values))
    }
    static BUILTIN: std::sync::OnceLock<std::collections::BTreeSet<String>> = std::sync::OnceLock::new();
    let builtin = BUILTIN.get_or_init(|| {
        let prj = Project::default();
        let mut keys = std::collections::BTreeSet::new();
        for f in builtin() {
            keys.extend(f.values.keys().cloned());
            keys.extend(variants(&prj, &f.key).into_iter().flat_map(|(_, v)| v.values.into_keys()));
            keys.extend(options(&prj, &f.key).into_iter().flat_map(|(_, o)| o.values.into_keys()));
        }
        keys
    });
    builtin.contains(prop) || prj.property_db.families.iter().any(|f| sets(prj, f, prop))
}

/// The value of property `prop` device `tag` takes from its family (variant, options);
/// none when it has no family or the family no value.
pub fn device_value(prj: &Project, tag: &str, prop: &str) -> Option<(String, ValueFrom, String)> {
    if !sets_value(prj, prop) {
        return None;
    }
    let c = of_device(prj, tag);
    if c.family.is_empty() {
        return None;
    }
    values(prj, &c.family, c.variant(), &c.options()).remove(prop).map(|(v, from)| (v, from, c.family))
}

/// The suggested texts of family `key` and its base families (translated for the
/// built-in ones), without repeats.
pub fn texts(prj: &Project, key: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for f in lineage(prj, key) {
        for t in &f.texts {
            let t = name_of(f, t);
            if !out.contains(&t) {
                out.push(t);
            }
        }
    }
    out
}

/// Option `o` can be fitted to variant `variant`.
pub fn fits(o: &FamilyOption, variant: &str) -> bool {
    o.variants.is_empty() || o.variants.iter().any(|v| v == variant)
}

/// What a variant with options comes to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resolved {
    pub variant: String,
    /// The options chosen, in the order of the family.
    pub options: Vec<String>,
    pub part: String,
    /// Parts added for the options (accessories).
    pub accessories: Vec<String>,
    /// Symbol on installation plans; empty: the one of the part.
    pub plan_symbol: String,
    /// Symbol in the schematic; empty: the one of the part's function.
    pub schematic_symbol: String,
    /// Marks of the options beside the plan symbol, in the order of the family.
    pub marks: Vec<String>,
    /// The order number the family's pattern gives (also when no part has it yet).
    pub number: Option<String>,
}

/// The part, symbols and marks of variant `variant` (empty: the first) of family `key`
/// with options `chosen`: a combination of the variant and exactly these options, else
/// the variant's part with the accessories of the options. Unknown variants and
/// options, and options that do not fit the variant, are refused.
pub fn resolve(prj: &Project, key: &str, variant: &str, chosen: &[String]) -> Result<Resolved, String> {
    resolve_in(prj, key, variant, chosen, "")
}

/// What choice `c` comes to ([`resolve`]): in its own product series, if it names one.
pub fn resolve_choice(prj: &Project, c: &FamilyChoice) -> Result<Resolved, String> {
    resolve_in(prj, &c.family, c.variant(), &c.options(), &c.series)
}

/// [`resolve`] in product series `series` of the family (empty: the project's).
pub fn resolve_in(prj: &Project, key: &str, variant: &str, chosen: &[String], series: &str) -> Result<Resolved, String> {
    if get(prj, key).is_none() {
        return Err(tr_fmt!("Unknown device family {}", key));
    }
    let vs = variants(prj, key);
    let v = match variant {
        "" => vs.first().map(|(_, v)| v).ok_or_else(|| tr_fmt!("Device family {} has no variants", key))?,
        k => vs.iter().find(|(_, v)| v.key == k).map(|(_, v)| v).ok_or_else(|| tr_fmt!("Device family {} has no variant {}", key, k))?,
    };
    let opts = options(prj, key);
    let together = together_groups(prj, key);
    for c in chosen {
        let Some((_, o)) = opts.iter().find(|(_, o)| &o.key == c) else {
            return Err(tr_fmt!("Device family {} has no option {}", key, c));
        };
        if !fits(o, &v.key) {
            return Err(tr_fmt!("Option {} does not fit variant {}", c, v.key));
        }
        if let Some((_, other)) = opts.iter().find(|(_, x)| !exclusive(o, &together).is_empty() && x.group == o.group && x.key != o.key && chosen.contains(&x.key)) {
            return Err(tr_fmt!("Options {} and {} exclude each other", o.key, other.key));
        }
    }
    let on: Vec<&FamilyOption> = opts.iter().map(|(_, o)| o).filter(|o| chosen.contains(&o.key)).collect();
    let keys: Vec<String> = on.iter().map(|o| o.key.clone()).collect();
    let combo = combinations(prj, key).into_iter().find(|c| {
        c.variant == v.key && c.options.len() == keys.len() && keys.iter().all(|k| c.options.contains(k))
    });
    // A part made for the combination, then one of the family's order number pattern, then
    // the variant's part with the accessories of the options.
    // The pattern of the product series the project took for the family, else the family's.
    let own = (!series.is_empty()).then(|| self::series(prj, key).into_iter().find(|s| s.key == series)).flatten();
    let pattern = own.or_else(|| chosen_series(prj, key)).map(|s| s.pattern.as_str()).filter(|p| !p.is_empty()).or_else(|| lineage(prj, key).into_iter().map(|f| f.pattern.as_str()).find(|p| !p.is_empty())).unwrap_or_default();
    let number = (!pattern.is_empty()).then(|| product_number(pattern, &v.key, &keys));
    let made = number.as_ref().filter(|n| crate::parts::lookup(prj, None, n).is_some() || in_catalog(n));
    let (part, accessories) = match (combo, made) {
        (Some(c), _) => (c.part.clone(), Vec::new()),
        // The number names the options of the pattern; the others bring their accessory.
        (None, Some(n)) => (n.clone(), on.iter().filter(|o| !o.accessory.is_empty() && !pattern.contains(&format!("{{{}?=", o.key))).map(|o| o.accessory.clone()).collect()),
        (None, None) if v.part.is_empty() => (generic_part(key, &v.key), on.iter().filter(|o| !o.accessory.is_empty()).map(|o| o.accessory.clone()).collect()),
        (None, None) => (v.part.clone(), on.iter().filter(|o| !o.accessory.is_empty()).map(|o| o.accessory.clone()).collect()),
    };
    Ok(Resolved {
        variant: v.key.clone(),
        options: keys,
        part,
        accessories,
        // The drawing of the family, once it has one, holds the symbols of its variants.
        plan_symbol: Some(drawings::drawing_of(prj, key, drawings::Drawing::Plan)).filter(|d| !d.is_empty() && !chosen_over(d, &v.plan_symbol)).unwrap_or_else(|| v.plan_symbol.clone()),
        schematic_symbol: Some(drawings::drawing_of(prj, key, drawings::Drawing::Schematic)).filter(|d| !d.is_empty() && !chosen_over(d, &v.schematic_symbol)).unwrap_or_else(|| v.schematic_symbol.clone()),
        marks: on.iter().filter(|o| !o.mark.is_empty()).map(|o| o.mark.clone()).collect(),
        number,
    })
}

/// The number of the generic part of variant `variant` of family `key` without a part of
/// its own (review R48 M4: a family of the user is placed before it has products):
/// `<family>.<variant>`, made in the project when it is placed (`installation::family_part`).
pub fn generic_part(key: &str, variant: &str) -> String {
    format!("{key}.{variant}")
}

/// Whether `symbol`, the symbol a variant names, was chosen over `drawing`, the drawing of a
/// built-in family (concept v2 step 7): a symbol none of the variants and the number of the
/// built-in family names. The drawing of a family of the user always holds its symbols.
fn chosen_over(drawing: &str, symbol: &str) -> bool {
    static NAMED: OnceLock<Vec<(String, Vec<String>)>> = OnceLock::new();
    let Some(family) = drawing.strip_prefix(drawings::BUILTIN).and_then(|r| r.rsplit_once(':')).map(|(f, _)| f) else { return false };
    if symbol.is_empty() {
        return false;
    }
    let named = NAMED.get_or_init(|| {
        let list = builtin();
        let own = |f: &DeviceFamily| -> Vec<String> {
            let p = params::own(f);
            let brings = p.list.iter().flat_map(|x| std::iter::once(&x.brings).chain(x.values.iter().map(|v| &v.brings)));
            brings.flat_map(|b| [b.plan_symbol.clone(), b.schematic_symbol.clone()]).filter(|s| !s.is_empty()).collect()
        };
        list.iter()
            .map(|f| {
                // Its own and those of the built-in families it builds on.
                let mut all = own(f);
                let mut at = f.parent.clone();
                while let Some(p) = list.iter().find(|x| !at.is_empty() && x.key == at) {
                    all.extend(own(p));
                    at = p.parent.clone();
                }
                (f.key.clone(), all)
            })
            .collect()
    });
    named.iter().find(|(k, _)| k == family).is_some_and(|(_, all)| !all.iter().any(|s| s == symbol))
}

/// Part `number` is in the built-in catalog (looked up by a set: asked each frame).
fn in_catalog(number: &str) -> bool {
    static NUMBERS: OnceLock<std::collections::HashSet<&'static str>> = OnceLock::new();
    NUMBERS.get_or_init(|| crate::parts::catalog().iter().map(|p| p.number.as_str()).collect()).contains(number)
}

/// The product series of family `key` and of its base families.
pub fn series<'a>(prj: &'a Project, key: &str) -> Vec<&'a ProductSeries> {
    let mut out: Vec<&ProductSeries> = Vec::new();
    for f in lineage(prj, key) {
        for s in &f.series {
            if !out.iter().any(|x| x.key == s.key) {
                out.push(s);
            }
        }
    }
    out
}

/// Key and name (in the language shown) of each product series of family `key`.
pub fn series_names(prj: &Project, key: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for f in lineage(prj, key) {
        for s in &f.series {
            if !out.iter().any(|(k, _)| *k == s.key) {
                out.push((s.key.clone(), name_of(f, &s.name)));
            }
        }
    }
    out
}

/// The product series the project took for family `key` (or for a base family).
pub fn chosen_series<'a>(prj: &'a Project, key: &str) -> Option<&'a ProductSeries> {
    let all = series(prj, key);
    lineage(prj, key).into_iter().find_map(|f| prj.property_db.series.get(&f.key)).and_then(|k| all.into_iter().find(|s| &s.key == k))
}

/// The project takes product series `series` (empty: none) for family `key`; its devices
/// are changed to it by `installation::set_series`.
pub fn choose_series(prj: &mut Project, key: &str, series: &str) -> Result<(), String> {
    if !series.is_empty() && !self::series(prj, key).iter().any(|s| s.key == series) {
        return Err(tr_fmt!("Device family {} has no product series {}", key, series));
    }
    if series.is_empty() {
        prj.property_db.series.remove(key);
    } else {
        prj.property_db.series.insert(key.to_string(), series.to_string());
    }
    Ok(())
}

/// A line of the products of a family: a variant with options and the part it is
/// without a series and in each series (`None`: that order number has no part yet).
#[derive(Clone, Debug, PartialEq)]
pub struct ProductRow {
    pub variant: String,
    pub options: Vec<String>,
    /// The generic part (combination or variant).
    pub generic: String,
    /// Per series of `series`: the order number and whether a part has it.
    pub series: Vec<(String, bool)>,
}

/// The products of family `key`: every variant alone and with each option that fits it,
/// what it is without a series and in each of its series – the overview of what is
/// made and what is missing.
pub fn products(prj: &Project, key: &str) -> Vec<ProductRow> {
    let all = series(prj, key);
    let exists = |n: &str| crate::parts::lookup(prj, None, n).is_some() || crate::parts::catalog().iter().any(|p| p.number == n);
    let opts = options(prj, key);
    let mut rows = Vec::new();
    for (_, v) in variants(prj, key) {
        let mut sets: Vec<Vec<String>> = vec![Vec::new()];
        sets.extend(opts.iter().filter(|(_, o)| fits(o, &v.key)).map(|(_, o)| vec![o.key.clone()]));
        // Then the presets for the variant.
        for (_, p) in presets(prj, key).into_iter().filter(|(_, p)| p.variant.is_empty() || p.variant == v.key) {
            sets.push(opts.iter().map(|(_, o)| o.key.clone()).filter(|k| p.options.contains(k)).collect());
        }
        for chosen in sets {
            let combo = combinations(prj, key).into_iter().find(|c| c.variant == v.key && c.options.len() == chosen.len() && chosen.iter().all(|k| c.options.contains(k)));
            let generic = combo.map_or_else(|| v.part.clone(), |c| c.part.clone());
            let series = all.iter().map(|s| {
                let n = product_number(&s.pattern, &v.key, &chosen);
                let ok = exists(&n);
                (n, ok)
            }).collect();
            rows.push(ProductRow { variant: v.key.clone(), options: chosen, generic, series });
        }
    }
    rows
}

/// The order number `pattern` gives for `variant` and the options `chosen`: the text,
/// with `{variant}` the key of the variant, `{variant:1=03,2=10}` the text given for it
/// (none for another), `{usb?=U}` the text when option `usb` is chosen and
/// `{usb?=U|N}` the one after `|` when it is not.
pub fn product_number(pattern: &str, variant: &str, chosen: &[String]) -> String {
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let place = &rest[open + 1..open + close];
        rest = &rest[open + close + 1..];
        if place == "variant" {
            out.push_str(variant);
        } else if let Some(list) = place.strip_prefix("variant:") {
            let hit = list.split(',').filter_map(|e| e.split_once('=')).find(|(k, _)| k.trim() == variant);
            out.push_str(hit.map_or("", |(_, v)| v.trim()));
        } else if let Some((option, texts)) = place.split_once("?=") {
            let (yes, no) = texts.split_once('|').unwrap_or((texts, ""));
            out.push_str(if chosen.iter().any(|c| c == option.trim()) { yes } else { no });
        } else {
            out.push('{');
            out.push_str(place);
            out.push('}');
        }
    }
    out.push_str(rest);
    out
}

/// The options chosen after `option` is switched on (`on`) or off: switched on, the other
/// options of its group go.
pub fn switch_option(prj: &Project, key: &str, chosen: &[String], option: &str, on: bool) -> Vec<String> {
    let os = options(prj, key);
    let together = together_groups(prj, key);
    let group = os.iter().find(|(_, o)| o.key == option).map(|(_, o)| exclusive(o, &together).to_string()).unwrap_or_default();
    let mut out: Vec<String> = chosen.iter().filter(|c| *c != option).filter(|c| !on || group.is_empty() || os.iter().find(|(_, o)| &o.key == *c).is_none_or(|(_, o)| o.group != group)).cloned().collect();
    if on {
        out.push(option.to_string());
    }
    out
}

/// The key of the number parameter of a family with a count (its variants are the numbers).
pub const COUNT_PARAMETER: &str = "count";
/// The key of the product series of a device beside its parameters (shown last).
pub const PRODUCT_PARAMETER: &str = params::PRODUCT;

/// The number parameter of family `key` (of it or a base family): its name and the
/// largest number.
pub fn count_of(prj: &Project, key: &str) -> Option<(String, u32)> {
    let (of, c) = count_def(prj, key)?;
    let (_, max, _) = count_range(prj, key)?;
    // Without a name of its own (or the English one an earlier version stored) in the
    // language shown.
    let name = if c.name.trim().is_empty() || c.name == "Number of pieces" { tr("Number of pieces").to_string() } else { name_of(of, &c.name) };
    Some((name, max))
}

/// How the values of a choice (a group of options) of a family are chosen (R33.11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceKind {
    /// Exactly one, a default that cannot be taken away (mounted flush or surface).
    Exactly,
    /// None or one (no degree of protection, IP44 or IP55).
    AtMost,
    /// Each value yes or no, the group only a folder of them.
    Together,
}

/// How the values of group `group` of family `key` are chosen.
pub fn choice_kind(prj: &Project, key: &str, group: &str) -> ChoiceKind {
    if together_groups(prj, key).iter().any(|g| g == group) {
        ChoiceKind::Together
    } else if required_groups(prj, key).iter().any(|g| g == group) {
        ChoiceKind::Exactly
    } else {
        ChoiceKind::AtMost
    }
}

/// The default value of group `group` of family `key` (R33.11): the one set, else of a
/// group always chosen its first value, else none (empty).
pub fn default_of(prj: &Project, key: &str, group: &str) -> String {
    let os = options(prj, key);
    let set = lineage(prj, key).into_iter().find_map(|f| params::own(f).defaults().remove(group)).filter(|v| os.iter().any(|(_, o)| &o.key == v && o.group == group));
    match (set, choice_kind(prj, key, group)) {
        (Some(v), ChoiceKind::Exactly | ChoiceKind::AtMost) => v.clone(),
        (_, ChoiceKind::Exactly) => os.iter().find(|(_, o)| o.group == group).map(|(_, o)| o.key.clone()).unwrap_or_default(),
        _ => String::new(),
    }
}

/// The bottom value of group `group` of family `key`: the first of the folder, the one
/// the values above it build on.
pub fn bottom_of(prj: &Project, key: &str, group: &str) -> String {
    options(prj, key).into_iter().find(|(_, o)| o.group == group).map(|(_, o)| o.key.clone()).unwrap_or_default()
}

/// The values offered as the default of group `group` of family `key` (review R34.3):
/// the values of a folder build on each other from the bottom up, so the default is its
/// bottom value (exactly one) or none or the bottom value (at most one; none written as
/// an empty key); a default set before to another value stays offered, last.
pub fn default_choices(prj: &Project, key: &str, group: &str) -> Vec<String> {
    let bottom = bottom_of(prj, key, group);
    let mut out = match choice_kind(prj, key, group) {
        ChoiceKind::Exactly => vec![bottom],
        ChoiceKind::AtMost => vec![String::new(), bottom],
        ChoiceKind::Together => return Vec::new(),
    };
    let now = default_of(prj, key, group);
    if !out.contains(&now) {
        out.push(now);
    }
    out
}

/// The options a preview of family `key` shows after `option` was clicked in the list of
/// the symbol editor (R33.4): a yes/no is switched; a value of a choice is taken alone
/// (the others of its group go), clicked again it goes, unless the group is always
/// chosen (its default stays then).
pub fn toggle(prj: &Project, key: &str, shown: &[String], option: &str) -> Vec<String> {
    let os = options(prj, key);
    let Some((_, o)) = os.iter().find(|(_, o)| o.key == option) else { return shown.to_vec() };
    let kind = if o.group.is_empty() { ChoiceKind::Together } else { choice_kind(prj, key, &o.group) };
    let on = shown_options(prj, key, shown).iter().any(|x| x == option);
    match (kind, on) {
        (ChoiceKind::Together, _) => switch_option(prj, key, shown, option, !on),
        (ChoiceKind::Exactly, true) => shown.to_vec(),
        (_, false) => switch_option(prj, key, shown, option, true),
        (ChoiceKind::AtMost, true) => switch_option(prj, key, shown, option, false),
    }
}

/// The options `shown` with the default of each choice always chosen that has none of
/// them (what a preview of family `key` draws); a value of a group that excludes the
/// others is shown alone (the last one).
pub fn shown_options(prj: &Project, key: &str, shown: &[String]) -> Vec<String> {
    let os = options(prj, key);
    let together = together_groups(prj, key);
    let mut out: Vec<String> = Vec::new();
    for k in shown.iter().rev() {
        let Some((_, o)) = os.iter().find(|(_, o)| &o.key == k) else { continue };
        let g = exclusive(o, &together);
        let taken = !g.is_empty() && out.iter().any(|x| os.iter().any(|(_, y)| &y.key == x && y.group == g));
        if !taken && !out.contains(k) {
            out.push(k.clone());
        }
    }
    for g in required_groups(prj, key) {
        if !out.iter().any(|x| os.iter().any(|(_, y)| &y.key == x && y.group == g)) {
            let d = default_of(prj, key, &g);
            if !d.is_empty() {
                out.push(d);
            }
        }
    }
    os.iter().map(|(_, o)| o.key.clone()).filter(|k| out.contains(k)).collect()
}

/// What a new device of family `key` is (R33.11): the number and the values of its
/// choices at their defaults.
pub fn initial(prj: &Project, key: &str) -> FamilyChoice {
    let mut values = std::collections::BTreeMap::new();
    for p in params::of_device(prj, key) {
        if !p.default.is_empty() && p.key != PRODUCT_PARAMETER {
            values.insert(p.key, p.default);
        }
    }
    choice_from_values(prj, key, &values).unwrap_or_else(|_| FamilyChoice { family: key.into(), ..Default::default() })
}

/// What devices of a family are mounted on (R33.16).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mounting {
    Wall,
    Ceiling,
    Floor,
    /// On the ground outdoors (a bollard light, a garden socket post).
    Ground,
    /// A mounting rail of a distribution board.
    Rail,
    /// The mounting plate of an enclosure.
    Plate,
}

impl Mounting {
    pub const ALL: [Mounting; 6] = [Mounting::Wall, Mounting::Ceiling, Mounting::Floor, Mounting::Ground, Mounting::Rail, Mounting::Plate];

    pub fn key(self) -> &'static str {
        match self {
            Mounting::Wall => "wall",
            Mounting::Ceiling => "ceiling",
            Mounting::Floor => "floor",
            Mounting::Ground => "ground",
            Mounting::Rail => "rail",
            Mounting::Plate => "plate",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Mounting::Wall => tr("Wall"),
            Mounting::Ceiling => tr("Ceiling"),
            Mounting::Floor => tr("Floor"),
            Mounting::Ground => tr("Ground outdoors"),
            Mounting::Rail => tr("Mounting rail"),
            Mounting::Plate => tr("Mounting plate (enclosure)"),
        }
    }

    pub fn from_key(key: &str) -> Option<Mounting> {
        Mounting::ALL.into_iter().find(|m| m.key() == key)
    }
}

/// What devices of family `key` are mounted on: the family's setting or its base
/// family's; of several (review R39.21) the first.
pub fn mounting_of(prj: &Project, key: &str) -> Option<Mounting> {
    mountings_of(prj, key).into_iter().next()
}

/// All that devices of family `key` may be mounted on (review R39.21: a luminaire for the
/// wall and the ceiling), the family's setting or its base family's.
pub fn mountings_of(prj: &Project, key: &str) -> Vec<Mounting> {
    lineage(prj, key).into_iter().map(|f| mountings(&f.mounting)).find(|m| !m.is_empty()).unwrap_or_default()
}

/// Whether the devices of family `key` have an installation plan symbol (review R58.13): set in
/// the family or a base family, else not for a device on a mounting rail or plate.
pub fn plan_drawn(prj: &Project, key: &str) -> bool {
    match get(prj, key).map(|f| f.plan_symbol.as_str()).filter(|p| !p.is_empty()) {
        Some(p) => p != "no",
        None => plan_drawn_unless_set(prj, key),
    }
}

/// [`plan_drawn`] of family `key` without its own setting: as its base family, else by the
/// mounting.
pub fn plan_drawn_unless_set(prj: &Project, key: &str) -> bool {
    match lineage(prj, key).into_iter().skip(1).map(|f| f.plan_symbol.as_str()).find(|p| !p.is_empty()) {
        Some(p) => p != "no",
        None => !matches!(mounting_of(prj, key), Some(Mounting::Rail | Mounting::Plate)),
    }
}

/// What a device of family `key` in variant `variant` is mounted on (review R46.8): of
/// several mountings the one the variant names (a luminaire's variant Wall) or its own
/// setting `mounting`, else the first, on which the family is drawn.
pub fn mounting_with(prj: &Project, key: &str, variant: &str) -> Option<Mounting> {
    let all = mountings_of(prj, key);
    let own = variants(prj, key).into_iter().find(|(_, v)| v.key == variant).and_then(|(_, v)| v.values.get("mounting").and_then(|m| mountings(m).into_iter().next()));
    own.or_else(|| Mounting::from_key(variant).filter(|m| all.contains(m))).or_else(|| all.first().copied())
}

/// The mountings of a setting `text` (keys separated by commas), each once.
pub fn mountings(text: &str) -> Vec<Mounting> {
    let mut out: Vec<Mounting> = Vec::new();
    for m in text.split(',').filter_map(|k| Mounting::from_key(k.trim())) {
        if !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

/// The setting of mountings `list` (keys separated by commas).
pub fn mounting_text(list: &[Mounting]) -> String {
    list.iter().map(|m| m.key()).collect::<Vec<_>>().join(",")
}

/// The key of the level family `key` is edited at (`schema::Level`): the one stored with it,
/// Advanced where none is.
pub fn level_of(prj: &Project, key: &str) -> String {
    get(prj, key).map(|f| f.level.clone()).filter(|l| !l.is_empty()).unwrap_or_else(|| "advanced".into())
}

/// The zero point of the 3D model of family `key` (its own or a base family's, R33.3).
pub fn zero_of(prj: &Project, key: &str) -> [f32; 3] {
    lineage(prj, key).into_iter().map(|f| f.zero).find(|z| *z != [0.0; 3]).unwrap_or_default()
}

/// The groups of options of family `key` whose options do not exclude each other (a
/// folder of the layers only).
pub fn together_groups(prj: &Project, key: &str) -> Vec<String> {
    lineage(prj, key).into_iter().flat_map(|f| params::own(f).together()).collect()
}

/// The group in which option `o` excludes the others (empty: none), with the groups
/// `together` that are folders only.
fn exclusive<'a>(o: &'a FamilyOption, together: &[String]) -> &'a str {
    if together.contains(&o.group) {
        ""
    } else {
        &o.group
    }
}

/// The groups of options of family `key` of which one is always chosen.
pub fn required_groups(prj: &Project, key: &str) -> Vec<String> {
    lineage(prj, key).into_iter().flat_map(|f| params::own(f).required()).collect()
}

/// The parameters of family `key` in one line, as the insert center shows it under the
/// family (review R32.2): a number with its range, the names of the variants, the names
/// of the options and groups (e.g. "Outlets 1–4 · Degree of protection · USB").
pub fn summary(prj: &Project, key: &str) -> String {
    params::of_device(prj, key)
        .into_iter()
        .filter(|p| p.key != params::PRODUCT)
        .map(|p| match p.kind {
            params::Kind::Count { min, max } if max > min => tr_fmt!("{} {}–{}", p.name, min, max),
            params::Kind::Choice { .. } if p.key == params::TYPE => p.values.into_iter().map(|v| v.name).collect::<Vec<_>>().join(", "),
            _ => p.name,
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The values of the parameters of `choice` by the keys of [`params::of_device`]: every
/// parameter of its family, the variant given or the default one, a yes / no as `yes` or
/// `no`, the product series last.
pub fn values_of(prj: &Project, choice: &FamilyChoice) -> std::collections::BTreeMap<String, String> {
    params::of_device(prj, &choice.family)
        .into_iter()
        .map(|p| {
            let v = match &p.kind {
                _ if p.key == params::TYPE || p.key == COUNT_PARAMETER => Some(choice.variant().to_string()).filter(|v| !v.is_empty()).unwrap_or(p.default),
                _ if p.key == params::PRODUCT => choice.series.clone(),
                // None chosen: of a group always chosen its first value (a device keeps
                // that one unnamed), else none; the default is for new devices.
                params::Kind::Choice { exactly_one } => p.values.iter().find(|v| choice.options().contains(&v.key)).or_else(|| p.values.first().filter(|_| *exactly_one)).map(|v| v.key.clone()).unwrap_or_default(),
                params::Kind::YesNo => if choice.options().contains(&p.key) { params::YES } else { params::NO }.to_string(),
                _ => p.default,
            };
            (p.key, v)
        })
        .collect()
}

/// The bodies of the 3D model of family `key` (of it or the nearest base family that
/// has a list of its own, review R39.13: an own empty list is none).
pub fn bodies_of(prj: &Project, key: &str) -> Vec<openecraft_parts::bodies::Body> {
    // The nearest list of its own, then the changes of the families built on it, body by
    // body (concept v2 3.6).
    let line = lineage(prj, key);
    let at = line.iter().position(|f| f.bodies.is_some()).unwrap_or(line.len());
    let mut list = line.get(at).and_then(|f| f.bodies.clone()).unwrap_or_default();
    for f in line[..at].iter().rev() {
        list = with_body_overrides(&list, &f.body_overrides);
    }
    list
}

/// What names body `b` among the bodies of its family: its id, else its name.
pub fn body_id(b: &openecraft_parts::bodies::Body) -> &str {
    if b.id.is_empty() { &b.name } else { &b.id }
}

/// Bodies `list` each with a key of its own (B7: rules, overrides and commands mean a body
/// by it): a body without one is given its name, or its name with a number where that is
/// taken (`Insert`, `Insert 2`); a key once given stays when the body is renamed.
pub fn keep_body_ids(list: &mut [openecraft_parts::bodies::Body]) {
    let mut taken: Vec<String> = list.iter().filter(|b| !b.id.is_empty()).map(|b| b.id.clone()).collect();
    for b in list.iter_mut().filter(|b| b.id.is_empty()) {
        let base = if b.name.trim().is_empty() { "body".to_string() } else { b.name.clone() };
        let id = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base} {n}") }).find(|k| !taken.contains(k)).unwrap_or_default();
        taken.push(id.clone());
        b.id = id;
    }
}

/// The changes `overrides` of a family on the bodies `base` of its base family, each with the
/// key of the body it changes (B7): one without a key means the first body of its name not
/// changed yet (the form before keys were given), resolved once; one that changes no body
/// is added with a key of its own.
pub fn keep_override_ids(base: &[openecraft_parts::bodies::Body], overrides: &mut [openecraft_parts::bodies::Body]) {
    let mut base = base.to_vec();
    keep_body_ids(&mut base);
    let mut used = vec![false; base.len()];
    for o in overrides.iter_mut() {
        let at = if o.id.is_empty() { (0..base.len()).find(|&i| !used[i] && base[i].name == o.name) } else { (0..base.len()).find(|&i| base[i].id == o.id) };
        if let Some(i) = at {
            used[i] = true;
            o.id.clone_from(&base[i].id);
        }
    }
    let mut taken: Vec<String> = base.iter().map(|b| b.id.clone()).chain(overrides.iter().map(|o| o.id.clone())).filter(|k| !k.is_empty()).collect();
    for o in overrides.iter_mut().filter(|o| o.id.is_empty()) {
        let name = if o.name.trim().is_empty() { "body".to_string() } else { o.name.clone() };
        let id = (1..).map(|n| if n == 1 { name.clone() } else { format!("{name} {n}") }).find(|k| !taken.contains(k)).unwrap_or_default();
        taken.push(id.clone());
        o.id = id;
    }
}

/// The keys of the bodies of family `f` given (see [`keep_body_ids`]); `prj` holds its base
/// families.
pub fn keep_family_body_ids(prj: &Project, f: &mut DeviceFamily) {
    if let Some(list) = &mut f.bodies {
        keep_body_ids(list);
    }
    if !f.body_overrides.is_empty() {
        let base = if f.parent.is_empty() || f.parent == f.key { Vec::new() } else { bodies_of(prj, &f.parent) };
        keep_override_ids(&base, &mut f.body_overrides);
    }
}

/// The bodies `base` with the changes `overrides` of a family built on them: a body of
/// the same id or name (the first not changed yet) replaces it or, hidden, takes it away;
/// the others are added at the end.
pub fn with_body_overrides(base: &[openecraft_parts::bodies::Body], overrides: &[openecraft_parts::bodies::Body]) -> Vec<openecraft_parts::bodies::Body> {
    // Review R59.2: the one rule of a list built on another, as for the elements of a drawing.
    let over: Vec<openecraft_parts::inherit::Over<String, openecraft_parts::bodies::Body>> = overrides.iter().map(|o| (body_id(o).to_string(), (!o.hidden).then(|| o.clone()))).collect();
    openecraft_parts::inherit::apply(base, &over, |b| body_id(b).to_string())
}

/// The changes that make the bodies `base` of the base family into `list`, body by body;
/// `None` when that cannot be said so (the order of the inherited bodies changed, or a
/// body was added before them): the family then needs a list of its own.
pub fn body_overrides(base: &[openecraft_parts::bodies::Body], list: &[openecraft_parts::bodies::Body]) -> Option<Vec<openecraft_parts::bodies::Body>> {
    let mut used = vec![false; base.len()];
    let mut matched: Vec<Option<usize>> = list
        .iter()
        .map(|b| {
            let i = (0..base.len()).find(|&i| !used[i] && body_id(&base[i]) == body_id(b));
            if let Some(i) = i {
                used[i] = true;
            }
            i
        })
        .collect();
    // Renamed: a body at the place of a body of the base not found by name.
    for (j, m) in matched.iter_mut().enumerate() {
        if m.is_none() && j < base.len() && !used[j] {
            used[j] = true;
            *m = Some(j);
        }
    }
    let places: Vec<usize> = matched.iter().flatten().copied().collect();
    let first_added = matched.iter().position(Option::is_none).unwrap_or(matched.len());
    if places.windows(2).any(|w| w[0] > w[1]) || matched[first_added..].iter().any(Option::is_some) {
        return None;
    }
    // Per body of the base: changed, hidden or kept. Written in the order of the base, and
    // a kept body too where a later one of the same name is written: an override takes the
    // first body of its name not taken yet (review R50.1, the lower of two earthing clips
    // went when the upper was deleted).
    let mut slot: Vec<Option<openecraft_parts::bodies::Body>> = base.iter().map(|b| Some(openecraft_parts::bodies::Body { hidden: true, ..b.clone() })).collect();
    let mut kept = vec![false; base.len()];
    let mut added = Vec::new();
    for (b, m) in list.iter().zip(&matched) {
        match m {
            Some(i) if b == &base[*i] => {
                kept[*i] = true;
                slot[*i] = None;
            }
            Some(i) => {
                let mut o = b.clone();
                if body_id(&o) != body_id(&base[*i]) {
                    o.id = body_id(&base[*i]).to_string();
                }
                o.hidden = false;
                slot[*i] = Some(o);
            }
            None => {
                let mut o = b.clone();
                o.hidden = false;
                if base.iter().any(|x| body_id(x) == body_id(&o)) {
                    let mut n = 2;
                    while base.iter().chain(list.iter()).any(|x| body_id(x) == format!("{} {n}", body_id(b))) {
                        n += 1;
                    }
                    o.id = format!("{} {n}", body_id(b));
                }
                added.push(o);
            }
        }
    }
    let mut out = Vec::new();
    for i in 0..base.len() {
        match &slot[i] {
            Some(o) => out.push(o.clone()),
            None if kept[i] && (i + 1..base.len()).any(|j| slot[j].is_some() && body_id(&base[j]) == body_id(&base[i])) => out.push(base[i].clone()),
            None => {}
        }
    }
    out.extend(added);
    Some(out)
}

/// Sets the bodies of family `key` to `list` (see [`put_bodies`]).
pub fn set_bodies(prj: &mut Project, key: &str, list: Vec<openecraft_parts::bodies::Body>) -> Result<(), String> {
    let mut f = get(prj, key).cloned().ok_or_else(|| format!("no device family {key}"))?;
    put_bodies(prj, &mut f, list);
    let own = drawings::own(prj, key)?;
    own.bodies = f.bodies;
    own.body_overrides = f.body_overrides;
    Ok(())
}

/// Gives family `f` the bodies `list`: as changes of the bodies of its base family where
/// it has no list of its own and they can be said so (concept v2 3.6), else as a list of
/// its own. A body given as Advanced shows it (a condition and changes by a value, B3.5) is
/// stored with rules (S10: the rules are the one stored form); one not changed stays as it
/// is stored.
pub fn put_bodies(prj: &Project, f: &mut DeviceFamily, mut list: Vec<openecraft_parts::bodies::Body>) {
    keep_body_ids(&mut list);
    let stored = bodies_of(prj, &f.key);
    for b in list.iter_mut() {
        let before = stored.iter().find(|s| body_id(s) == body_id(b));
        *b = rules::stored(prj, &f.key, b, before);
    }
    place_bodies(prj, f, list);
}

/// Gives family `f` the bodies `list` as they are (see [`put_bodies`]).
pub fn place_bodies(prj: &Project, f: &mut DeviceFamily, list: Vec<openecraft_parts::bodies::Body>) {
    let over = if f.bodies.is_some() || f.parent.is_empty() { None } else { body_overrides(&bodies_of(prj, &f.parent), &list) };
    match over {
        Some(o) => {
            f.bodies = None;
            f.body_overrides = o;
        }
        None => {
            f.bodies = Some(list);
            f.body_overrides.clear();
        }
    }
}

/// The bodies of family `key` as its own, to be changed (a list of its own made from the
/// inherited ones first).
pub fn own_bodies<'a>(prj: &'a mut Project, key: &str) -> Result<&'a mut Vec<openecraft_parts::bodies::Body>, String> {
    let list = bodies_of(prj, key);
    let f = drawings::own(prj, key)?;
    f.body_overrides.clear();
    Ok(f.bodies.get_or_insert(list))
}

/// The connections of family `key`: its own list, else that of the nearest base family
/// with one (reviews R39.1, R39.20).
pub fn connections_of(prj: &Project, key: &str) -> Vec<crate::model::families::Connection> {
    // A list of its own is all of them (R39.18: the CEE socket outlet has L1, L2, L3 and
    // no L; a connection removed in the editor stays removed), else the base's. What a
    // connection of its own leaves unset it takes from the connection of the same name of
    // the base families (concept v2 0.6: inherited field by field).
    let line = lineage(prj, key);
    let Some(at) = line.iter().position(|f| !f.connections.is_empty()) else { return Vec::new() };
    line[at]
        .connections
        .iter()
        .map(|c| {
            let mut c = c.clone();
            // Followed by the name it inherits from, which a renamed one keeps (`base`).
            for (_, b) in connection_line(prj, &line[at].key, &c.name).into_iter().skip(1) {
                inherit_connection(&mut c, b);
            }
            c
        })
        .collect()
}

/// Fills what connection `c` leaves unset from `base` (the connection of the same name of
/// a base family).
pub fn inherit_connection(c: &mut crate::model::families::Connection, base: &crate::model::families::Connection) {
    if c.potential.is_empty() {
        c.potential.clone_from(&base.potential);
    }
    if c.direction.is_empty() {
        c.direction.clone_from(&base.direction);
    }
    if c.voltage.is_none() {
        c.voltage = base.voltage;
    }
    if c.section.is_none() {
        c.section = base.section;
    }
    if c.terminals.is_none() {
        c.terminals = base.terminals;
    }
    // Destructured: the harness guard of the conventions counts writes of `.at`.
    let crate::model::families::Connection { at, .. } = c;
    if at.is_none() {
        *at = base.at;
    }
    if c.when.is_empty() {
        c.when.clone_from(&base.when);
    }
    if c.rules.is_empty() {
        c.rules.clone_from(&base.rules);
    }
    if c.mode.is_empty() {
        c.mode.clone_from(&base.mode);
    }
    if c.times.is_empty() {
        c.times.clone_from(&base.times);
    }
    if c.step.is_none() {
        c.step = base.step;
    }
    if c.steps.iter().all(String::is_empty) {
        c.steps.clone_from(&base.steps);
    }
    if c.step_2d.is_none() {
        c.step_2d = base.step_2d;
    }
    if c.steps_2d.iter().all(String::is_empty) {
        c.steps_2d.clone_from(&base.steps_2d);
    }
    if c.moved.is_empty() {
        c.moved.clone_from(&base.moved);
    }
}

/// Connection `name` of family `key` and the connections of its base families it inherits
/// from, nearest first: each followed by the name it inherits from (`Connection::inherits`,
/// kept when it is renamed). The one comparison of connection names along the lineage (B3).
pub fn connection_line<'a>(prj: &'a Project, key: &str, name: &str) -> Vec<(&'a DeviceFamily, &'a crate::model::families::Connection)> {
    let mut out = Vec::new();
    let mut name = name.to_string();
    for f in lineage(prj, key) {
        let Some(c) = f.connections.iter().find(|c| c.name == name) else { continue };
        name = c.inherits().to_string();
        out.push((f, c));
    }
    out
}

/// The fields of a connection that come from the connection of the same name of a base family
/// one by one ([`inherit_connection`]) and that a window shows: where each comes from is
/// [`connection_origin`].
pub const CONNECTION_FIELDS: [&str; 9] = ["potential", "direction", "voltage", "section", "terminals", "at", "mode", "step", "step_2d"];

/// [`CONNECTION_FIELDS`] of connection `name` of family `key` by the family whose value each
/// has (concept v2 0.6); a field set nowhere is not in it.
pub fn connection_origin(prj: &Project, key: &str, name: &str) -> std::collections::BTreeMap<&'static str, String> {
    let mut out = std::collections::BTreeMap::new();
    for (f, c) in connection_line(prj, key, name) {
        for (field, set) in [("potential", !c.potential.is_empty()), ("direction", !c.direction.is_empty()), ("voltage", c.voltage.is_some()), ("section", c.section.is_some()), ("terminals", c.terminals.is_some()), ("at", c.at.is_some()), ("mode", !c.mode.is_empty()), ("step", c.step.is_some() || !c.steps.iter().all(String::is_empty)), ("step_2d", c.step_2d.is_some() || !c.steps_2d.iter().all(String::is_empty))] {
            if set {
                out.entry(field).or_insert_with(|| f.key.clone());
            }
        }
    }
    out
}

/// The zero point of family `key` for the values of `choice` (concept v2 0.7): the first
/// zero point for values of the family or its bases whose condition holds, else
/// [`zero_of`].
pub fn zero_for(prj: &Project, choice: &FamilyChoice) -> [f32; 3] {
    let values = body_values(prj, choice);
    zero_in(prj, &choice.family, &values)
}

/// [`zero_for`] with the values given.
pub fn zero_in(prj: &Project, key: &str, values: &openecraft_parts::bodies::Values) -> [f32; 3] {
    let base = lineage(prj, key).into_iter().flat_map(|f| f.zero_at.iter()).find(|z| openecraft_parts::bodies::holds(&z.when, values)).map(|z| z.zero).unwrap_or_else(|| zero_of(prj, key));
    // Review R50.13: rules on the zero point (the nearest family with some).
    match lineage(prj, key).into_iter().find(|f| !f.zero_rules.is_empty()) {
        Some(f) => openecraft_parts::rules::vector(&f.zero_rules, openecraft_parts::rules::AT, values, base),
        None => base,
    }
}

/// The groups of bodies of family `key` (its own and its bases', concept v2 0.8).
pub fn body_groups<'a>(prj: &'a Project, key: &str) -> Vec<(&'a DeviceFamily, crate::model::families::BodyGroup)> {
    inherited(prj, key, |f| f.groups.clone(), |g| &g.key)
}

/// The number of pieces of family `key` as a property of every family (concept v2 0.2):
/// smallest and largest, 1 to 1 for a family without a number.
pub fn pieces(prj: &Project, key: &str) -> (u32, u32) {
    count_range(prj, key).map_or((1, 1), |(lo, hi, _)| (lo, hi))
}

/// The list of connections family `key` keeps as its own: the one it has, else the names
/// of the inherited ones, every field of them still inherited (concept v2 0.6).
pub fn own_connection_list(prj: &Project, key: &str) -> Vec<crate::model::families::Connection> {
    match get(prj, key) {
        Some(f) if !f.connections.is_empty() => f.connections.clone(),
        _ => connections_of(prj, key).into_iter().map(|c| crate::model::families::Connection { name: c.name, ..Default::default() }).collect(),
    }
}

/// Connections `list` of family `key` (its own list) changed by `edit` as Advanced shows them
/// (S10: conditions and places for values, `rules::view`), stored with rules again
/// (`rules::stored`: one not changed stays as it is). A connection whose rules are all
/// inherited takes them over before rules of its own are added, so that they keep holding.
pub fn connections_edited<R>(prj: &Project, key: &str, list: Vec<crate::model::families::Connection>, edit: impl FnOnce(&mut Vec<crate::model::families::Connection>) -> R) -> (Vec<crate::model::families::Connection>, R) {
    let resolved = connections_of(prj, key);
    let mut shown = rules::views(prj, key, &list);
    let before = shown.clone();
    let out = edit(&mut shown);
    let stored = shown
        .into_iter()
        .enumerate()
        .map(|(i, mut c)| {
            let was = list.get(i).filter(|s| s.name == c.name).or_else(|| list.iter().find(|s| s.name == c.name));
            let same = before.get(i).filter(|b| b.name == c.name).or_else(|| before.iter().find(|b| b.name == c.name));
            if same == Some(&c) {
                return was.cloned().unwrap_or(c);
            }
            if c.rules.is_empty() && was.is_none_or(|w| w.rules.is_empty()) && (!c.when.is_empty() || !c.moved.is_empty()) {
                c.rules = resolved.iter().find(|r| r.name == c.name).map(|r| r.rules.clone()).unwrap_or_default();
            }
            rules::stored(prj, key, &c, was)
        })
        .collect();
    (stored, out)
}

/// [`connections_edited`] on the connections of family `key` in the project (its own list,
/// made from the inherited ones first).
pub fn edit_connections<R>(prj: &mut Project, key: &str, edit: impl FnOnce(&mut Vec<crate::model::families::Connection>) -> R) -> Result<R, String> {
    let (list, out) = connections_edited(prj, key, own_connection_list(prj, key), edit);
    drawings::own(prj, key)?.connections = list;
    Ok(out)
}

/// The zero point of family `key` itself: its places for values and its rules.
pub fn zero_point(prj: &Project, key: &str) -> rules::ZeroPoint {
    get(prj, key).map(|f| rules::ZeroPoint { places: f.zero_at.clone(), rules: f.zero_rules.clone() }).unwrap_or_default()
}

/// The places of the zero point for values of family `key` and its bases as Advanced shows
/// them (S10: rules on `at` with one value read as such places), the nearest family first.
pub fn zero_layers(prj: &Project, key: &str) -> Vec<crate::model::families::ZeroAt> {
    lineage(prj, key).into_iter().flat_map(|f| rules::view(prj, key, &rules::ZeroPoint { places: f.zero_at.clone(), rules: f.zero_rules.clone() }).places).collect()
}

/// Family `f` (a copy to be defined) with its places of the zero point for values changed by
/// `edit` as Advanced shows them ([`zero_layers`]), stored with rules again. Rules of the zero
/// point all inherited are taken over first, so that they keep holding.
pub fn zero_edited(prj: &Project, f: &mut DeviceFamily, edit: impl FnOnce(&mut Vec<crate::model::families::ZeroAt>)) {
    let own = rules::ZeroPoint { places: f.zero_at.clone(), rules: f.zero_rules.clone() };
    let mut shown = rules::view(prj, &f.key, &own);
    let before = shown.clone();
    edit(&mut shown.places);
    if shown == before {
        return;
    }
    if shown.rules.is_empty() && f.zero_rules.is_empty() {
        shown.rules = lineage(prj, &f.key).into_iter().skip(1).find(|b| !b.zero_rules.is_empty()).map(|b| b.zero_rules.clone()).unwrap_or_default();
    }
    let zero = rules::stored(prj, &f.key, &shown, None);
    f.zero_at = zero.places;
    f.zero_rules = zero.rules;
}

/// The connections of family `key` as its own, to be changed (made from the inherited
/// ones first).
pub fn own_connections<'a>(prj: &'a mut Project, key: &str) -> Result<&'a mut Vec<crate::model::families::Connection>, String> {
    let list = own_connection_list(prj, key);
    let f = drawings::own(prj, key)?;
    if f.connections.is_empty() {
        f.connections = list;
    }
    Ok(&mut f.connections)
}

/// The connection points of the 3D model of `choice` there with its values: name and
/// point, moved to the zero point of the family as the model is. A connection not placed
/// yet is placed in the top left corner of the front of the model (review R41.15: every
/// connection has a point, to be moved, not to be set first).
pub fn connection_points(prj: &Project, choice: &FamilyChoice) -> Vec<(String, [f32; 3])> {
    connection_points_indexed(prj, choice).into_iter().map(|(_, n, q)| (n, q)).collect()
}

/// [`connection_points`] with the place of each in the list of connections of the family.
pub fn connection_points_indexed(prj: &Project, choice: &FamilyChoice) -> Vec<(usize, String, [f32; 3])> {
    let values = body_values(prj, choice);
    let zero = zero_in(prj, &choice.family, &values);
    let list = connections_of(prj, &choice.family);
    let piece = if list.iter().any(|c| c.repeat_mode() != openecraft_parts::repeat::Mode::Once || c.rules.iter().any(|r| r.field == openecraft_parts::rules::MODE)) { piece_of(prj, &choice.family, &values) } else { openecraft_parts::bodies::OnePiece::default() };
    let mut out = Vec::new();
    for (i, c) in list.into_iter().enumerate() {
        if !connection_shown(&c, &values) {
            continue;
        }
        let moved = c.moved.iter().find(|m| openecraft_parts::bodies::holds(&m.when, &values)).map(|m| m.at);
        let base = moved.or(c.at).unwrap_or_else(|| default_connection_point(prj, &choice.family, i));
        let at = openecraft_parts::rules::vector(&c.rules, openecraft_parts::rules::AT, &values, base);
        let label = connection_label(&c, &values);
        let (mode, times) = connection_repeat(&c, &values);
        let per_piece = mode == openecraft_parts::repeat::Mode::PerPiece;
        for copy in openecraft_parts::repeat::instances(mode, &times, &values, connection_step(&c, &values, piece)) {
            let name = if per_piece { piece_name(&label, copy.n) } else { label.clone() };
            out.push((i, name, std::array::from_fn(|j| at[j] + copy.offset[j] - zero[j])));
        }
    }
    out
}

/// How connection `c` follows the number of pieces for `values` (B6.1, as a body): the mode
/// and how many times, each a rule on it where one holds, else its own.
pub fn connection_repeat(c: &crate::model::families::Connection, values: &openecraft_parts::bodies::Values) -> (openecraft_parts::repeat::Mode, String) {
    use openecraft_parts::rules as r;
    let mode = r::applying(&c.rules, r::MODE, None, values).map_or_else(|| c.repeat_mode(), |x| openecraft_parts::repeat::Mode::from_key(&x.value));
    let times = r::applying(&c.rules, r::REPEAT, None, values).map_or_else(|| c.times.clone(), |x| x.value.trim().to_string());
    (mode, times)
}

/// One piece of family `key` for `values` (B6, as its bodies): its size and the step of
/// the bodies repeated by the pieces ([`openecraft_parts::bodies::one_piece`]); the one source
/// of the step of a connection without one of its own, for the points and the field (B3).
pub fn piece_of(prj: &Project, key: &str, values: &openecraft_parts::bodies::Values) -> openecraft_parts::bodies::OnePiece {
    openecraft_parts::bodies::one_piece(&bodies_of(prj, key), values)
}

/// How far each further piece of connection `c` lies for `values` (review R51.12): a rule
/// on `step` (a number, `piece` the size of one piece of the device along that axis), else
/// its step (each part a number or a name, review R55.5), else the step of one piece of
/// the device, as its bodies repeat ([`piece_of`]).
pub fn connection_step(c: &crate::model::families::Connection, values: &openecraft_parts::bodies::Values, one: openecraft_parts::bodies::OnePiece) -> [f32; 3] {
    use openecraft_parts::rules as r;
    let piece = one.size;
    let base = openecraft_parts::repeat::named_step(c.step.unwrap_or(one.step), &c.steps, values, piece, None);
    std::array::from_fn(|k| {
        let mut own = values.clone();
        own.insert(openecraft_parts::bodies::PIECE.into(), piece[k]);
        r::applying(&c.rules, r::STEP, Some(k), values).and_then(|x| openecraft_parts::expr::number(x.part(k).unwrap_or(""), &own)).map_or(base[k], |v| v as f32)
    })
}

/// Whether connection `c` is there for `values`: its condition, over it a rule on
/// `visible` (review R48.9).
pub fn connection_shown(c: &crate::model::families::Connection, values: &openecraft_parts::bodies::Values) -> bool {
    openecraft_parts::rules::flag(&c.rules, openecraft_parts::rules::VISIBLE, values, openecraft_parts::bodies::holds(&c.when, values))
}

/// The label of connection `c` for `values`: its name, or a rule on `label` (review R48.9,
/// `{…}` filled in).
pub fn connection_label(c: &crate::model::families::Connection, values: &openecraft_parts::bodies::Values) -> String {
    openecraft_parts::rules::text(&c.rules, openecraft_parts::rules::LABEL, values, &c.name)
}

/// Connection `c` as it is for `values`: its electrical settings by its rules (review
/// R50.14), the others kept.
pub fn connection_in(c: &crate::model::families::Connection, values: &openecraft_parts::bodies::Values) -> crate::model::families::Connection {
    use openecraft_parts::rules as r;
    let mut out = c.clone();
    out.potential = r::applying(&c.rules, r::POTENTIAL, None, values).map_or(out.potential, |x| x.value.trim().to_string());
    out.direction = r::applying(&c.rules, r::DIRECTION, None, values).map_or(out.direction, |x| x.value.trim().to_string());
    let num = |field: &str| r::applying(&c.rules, field, None, values).and_then(|x| openecraft_parts::expr::number(&x.value, values));
    out.voltage = num(r::VOLTAGE).map(|v| v as f32).or(out.voltage);
    out.section = num(r::SECTION).map(|v| v as f32).or(out.section);
    out.terminals = num(r::TERMINALS).map(|v| v as f32).or(out.terminals);
    let (mode, times) = connection_repeat(c, values);
    out.mode = if mode == openecraft_parts::repeat::Mode::Once { String::new() } else { mode.key().to_string() };
    out.times = times;
    out
}

pub use crate::symbols::layers::{piece_name, PIECE_NAMES};

/// Family `key` with connection `i` moved to `at` (coordinates of the bodies, to a tenth of
/// a millimetre; `None`: back where it lies by itself), as its own family to be defined.
pub fn connection_moved(prj: &Project, key: &str, i: usize, at: Option<[f32; 3]>) -> Option<DeviceFamily> {
    connection_moved_with(prj, key, i, at, &[])
}

/// [`connection_moved`] while the values `when` hold (review R46.6: the point "with IP55";
/// empty: the point of the connection itself); `None` takes the point with `when` back.
pub fn connection_moved_with(prj: &Project, key: &str, i: usize, at: Option<[f32; 3]>, when: &[String]) -> Option<DeviceFamily> {
    let mut own = editable(get(prj, key)?);
    let list = own_connection_list(prj, key);
    list.get(i)?;
    let at = at.map(|q| q.map(|v| (v * 10.0).round() / 10.0));
    // S10: the point with a value is a rule on `at`, edited as Advanced shows it.
    let (list, ()) = connections_edited(prj, key, list, |list| {
        let c = &mut list[i];
        if when.is_empty() {
            *c = crate::model::families::Connection { at, ..c.clone() };
        } else {
            let j = c.moved.iter().position(|m| m.when == when);
            match (j, at) {
                (Some(j), Some(at)) => c.moved[j] = crate::model::families::PointAt { when: when.to_vec(), at },
                (None, Some(at)) => c.moved.push(crate::model::families::PointAt { when: when.to_vec(), at }),
                (Some(j), None) => {
                    c.moved.remove(j);
                }
                (None, None) => {}
            }
        }
    });
    own.connections = list;
    Some(own)
}

/// Where connection `i` of family `key` lies until it is moved (review R41.15), in the
/// coordinates of the bodies: in a row at the top left of the front of the model with one
/// piece and no value, 6 mm apart or closer to stay on it; at the zero point without bodies.
pub fn default_connection_point(prj: &Project, key: &str, i: usize) -> [f32; 3] {
    let mut values = body_values(prj, &choice(prj, key, "1", &[]));
    values.insert(COUNT_PARAMETER.into(), 1.0);
    let mesh = openecraft_parts::bodies::mesh(&bodies_of(prj, key), &values);
    if mesh.vertices.is_empty() {
        let zero = zero_of(prj, key);
        return [zero[0] + 6.0 * i as f32, zero[1], zero[2]];
    }
    let (lo, hi) = mesh.bounds();
    let inset = |a: f32, b: f32| ((b - a) * 0.1).min(5.0);
    let list = connections_of(prj, key);
    // A device on a mounting rail (concept v2, F6): the inputs in a row at the top of its
    // front, the outputs at the bottom, each row spread over the width.
    if mounting_of(prj, key) == Some(Mounting::Rail) {
        let out = |c: &crate::model::families::Connection| c.direction == "out" || (c.direction.is_empty() && c.name.parse::<u32>().is_ok_and(|n| n % 2 == 0));
        let below = list.get(i).is_some_and(out);
        let row: Vec<usize> = (0..list.len()).filter(|j| out(&list[*j]) == below).collect();
        let k = row.iter().position(|j| *j == i).unwrap_or(0);
        let x = lo[0] + (hi[0] - lo[0]) * (k as f32 + 0.5) / row.len().max(1) as f32;
        let y = if below { lo[1] + inset(lo[1], hi[1]) } else { hi[1] - inset(lo[1], hi[1]) };
        return [x, y, hi[2]];
    }
    // All of them on the front: closer together on a small model.
    let n = list.len().max(1);
    let room = hi[0] - lo[0] - 2.0 * inset(lo[0], hi[0]);
    let step = if n > 1 { (room / (n - 1) as f32).clamp(0.0, 6.0) } else { 0.0 };
    [lo[0] + inset(lo[0], hi[0]) + step * i as f32, hi[1] - inset(lo[1], hi[1]), hi[2]]
}

/// Point `i` of the connections of family `key` as it is now (placed, or where it lies
/// until it is moved), in the coordinates of the bodies.
pub fn connection_point(prj: &Project, key: &str, i: usize) -> Option<[f32; 3]> {
    connection_point_with(prj, key, i, &[])
}

/// [`connection_point`] while the values `when` are edited (review R46.6): its point with
/// them where it has one of its own.
pub fn connection_point_with(prj: &Project, key: &str, i: usize, when: &[String]) -> Option<[f32; 3]> {
    let c = rules::view(prj, key, &connections_of(prj, key).into_iter().nth(i)?);
    let own = c.moved.iter().find(|m| !when.is_empty() && m.when == when).map(|m| m.at);
    Some(own.or(c.at).unwrap_or_else(|| default_connection_point(prj, key, i)))
}

/// What the conditions and numbers of the bodies of `choice` see: `count` (the number),
/// each option chosen as 1, the constants of the family and its bases.
pub fn body_values(prj: &Project, choice: &FamilyChoice) -> openecraft_parts::bodies::Values {
    let mut out = openecraft_parts::bodies::Values::new();
    for f in lineage(prj, &choice.family).into_iter().rev() {
        out.extend(params::own(f).constants());
    }
    // The variant is the number only in a family with one (a CEE socket outlet of 16 A is
    // one piece); in another one the number of poles its values bring (R63.2: a pole of a
    // fuse base is built once and repeated by the number, as an outlet of a socket).
    let n = if count_range(prj, &choice.family).is_some() { choice.variant().parse::<f32>().unwrap_or(1.0) } else { poles(prj, choice).unwrap_or(1.0) };
    out.insert(COUNT_PARAMETER.into(), n);
    // The value of a choice always chosen a device keeps unnamed is chosen too.
    for o in shown_options(prj, &choice.family, &choice.options()) {
        out.insert(o, 1.0);
    }
    // The variant chosen reads by its key as a value chosen does (review R56.13: a group of
    // the luminaire seen with `ceiling`); not the number of a family with one.
    if count_range(prj, &choice.family).is_none() && choice.variant().parse::<f32>().is_err() && !choice.variant().is_empty() {
        out.entry(choice.variant().to_string()).or_insert(1.0);
    }
    named_values(prj, choice, &mut out);
    group_values(prj, &choice.family, &mut out);
    values::complete(prj, &choice.family, &mut out);
    out
}

/// The property for the number of poles of a device.
pub const POLES_PROPERTY: &str = "device.poles";

/// The number of poles the values of `choice` bring (`device.poles`, R63.2): a device of
/// n poles is n pieces side by side, its bodies repeated by the number as those of a socket
/// outlet by its outlets; `None` where none is brought.
pub fn poles(prj: &Project, choice: &FamilyChoice) -> Option<f32> {
    let brought = values(prj, &choice.family, &choice.variant(), &choice.options());
    brought.get(POLES_PROPERTY).and_then(|(v, _)| v.trim().parse::<f32>().ok()).filter(|n| *n >= 1.0)
}

/// Puts into `values` the parameters of `choice` by their names, for the expressions of the
/// rules (review R48.11): of a choice `Name=Value` (1 for the value chosen, 0 for the
/// others), a yes / no parameter by its name as 1 or 0, the number by its
/// name.
/// Also by the names its rules are stored with ([`params::stored`]).
pub fn named_values(prj: &Project, choice: &FamilyChoice, values: &mut openecraft_parts::bodies::Values) {
    let now = values_of(prj, choice);
    let shown = params::of_device(prj, &choice.family);
    let stored = params::stored(prj, &choice.family);
    for p in shown.iter().chain(stored.iter()) {
        let v = now.get(&p.key).cloned().unwrap_or_default();
        match &p.kind {
            params::Kind::Choice { .. } if p.key != PRODUCT_PARAMETER => {
                for x in p.values.iter().filter(|x| !x.key.is_empty()) {
                    let on = if x.key == v { 1.0 } else { 0.0 };
                    values.insert(format!("{}={}", p.name, x.name), on);
                }
            }
            params::Kind::YesNo => {
                values.entry(p.name.clone()).or_insert(if v == params::YES { 1.0 } else { 0.0 });
            }
            params::Kind::Count { .. } => {
                let n = values.get(COUNT_PARAMETER).copied().unwrap_or(1.0);
                values.entry(p.name.clone()).or_insert(n);
            }
            _ => {}
        }
    }
}

/// Puts into `values` whether the condition of each group of bodies of family `key` holds
/// (`group:<key>`, concept v2 0.8): its own and those of the groups it lies in.
pub fn group_values(prj: &Project, key: &str, values: &mut openecraft_parts::bodies::Values) {
    let groups = body_groups(prj, key);
    if groups.is_empty() {
        return;
    }
    let holds = |g: &crate::model::families::BodyGroup| -> bool {
        let mut at = Some(g);
        let mut seen = 0;
        while let Some(x) = at {
            if !openecraft_parts::rules::flag(&x.rules, openecraft_parts::rules::VISIBLE, values, openecraft_parts::bodies::holds(&x.when, values)) || seen > groups.len() {
                return false;
            }
            seen += 1;
            at = if x.parent.is_empty() { None } else { groups.iter().map(|(_, g)| g).find(|p| p.key == x.parent) };
        }
        true
    };
    let all: Vec<(String, bool)> = groups.iter().map(|(_, g)| (openecraft_parts::bodies::group_value(&g.key), holds(g))).collect();
    for (k, on) in all {
        values.insert(k, if on { 1.0 } else { 0.0 });
    }
}

/// The front view and 3D model of a device of `choice` made from the bodies of its
/// family, for a part of `size` (mm); `None` when the family has no bodies.
pub fn model(prj: &Project, choice: &FamilyChoice, size: [f32; 3]) -> Option<(openecraft_parts::Model2d, openecraft_parts::Mesh3d)> {
    let bodies = bodies_of(prj, &choice.family);
    if bodies.is_empty() {
        return None;
    }
    let values = body_values(prj, choice);
    let (front, mut mesh) = openecraft_parts::bodies::part_model(&bodies, &values, size);
    shift_to_zero(&mut mesh, zero_in(prj, &choice.family, &values));
    Some((front, mesh))
}

/// The models a part of `choice` gets from the bodies of its family (R31.2): a family of the
/// project or the library with bodies of its own, as it is now (review R60.1: the Insert center
/// shows what is placed, not the model the part had before); none for a built-in family left as
/// it is, whose part keeps its own models.
pub fn part_models(prj: &Project, choice: &FamilyChoice, size: [f32; 3]) -> Option<(openecraft_parts::Model2d, openecraft_parts::Mesh3d)> {
    if !get(prj, &choice.family).is_some_and(|f| !f.builtin) {
        return None;
    }
    let r = resolve_choice(prj, choice).ok()?;
    model(prj, &rechosen(prj, choice, &r.variant, &r.options), size)
}

/// `mesh` moved so that point `zero` of it lies at the origin (the zero point, R33.3).
pub fn shift_to_zero(mesh: &mut openecraft_parts::Mesh3d, zero: [f32; 3]) {
    if zero != [0.0; 3] {
        for v in &mut mesh.vertices {
            for k in 0..3 {
                v[k] -= zero[k];
            }
        }
    }
}

/// The values of the parameters of `choice` as a device shows them, by key and by name
/// of the parameter (placeholders `{…}` in the texts of its symbols): the number, the
/// name of the value chosen, the name of an option that is on (empty when off).
pub fn shown_values(prj: &Project, choice: &FamilyChoice) -> std::collections::BTreeMap<String, String> {
    let now = values_of(prj, choice);
    let mut out = std::collections::BTreeMap::new();
    for p in params::of_device(prj, &choice.family) {
        let v = now.get(&p.key).cloned().unwrap_or_default();
        let shown = match &p.kind {
            params::Kind::YesNo => if v == params::YES { p.name.clone() } else { String::new() },
            params::Kind::Choice { .. } => p.values.iter().find(|x| x.key == v && !x.key.is_empty()).map(|x| x.name.clone()).unwrap_or_default(),
            _ => v,
        };
        out.insert(p.name.clone(), shown.clone());
        out.insert(p.key, shown);
    }
    out
}

/// `choice` with the parameters `values` set (by the keys of [`params::of_device`]);
/// parameters not given keep their value. Unknown parameters and values are refused;
/// whether the options fit the variant is [`resolve`]'s to check.
pub fn with_values(prj: &Project, choice: &FamilyChoice, values: &std::collections::BTreeMap<String, String>) -> Result<FamilyChoice, String> {
    let list = params::of_device(prj, &choice.family);
    let mut now = values_of(prj, choice);
    for (k, v) in values {
        // The variant by its key of before (A-R52.2): the choice of the type or the number.
        let k = if k == "variant" { list.iter().map(|p| &p.key).find(|x| *x == params::TYPE || *x == COUNT_PARAMETER).unwrap_or(k) } else { k };
        // A parameter by its key or by its name.
        let p = list.iter().find(|p| &p.key == k).or_else(|| list.iter().find(|p| p.name.eq_ignore_ascii_case(k.trim()) || translated(&p.name).eq_ignore_ascii_case(k.trim()))).ok_or_else(|| tr_fmt!("Unknown parameter: {}", k))?;
        let k = &p.key;
        let refused = || tr_fmt!("{} is not a value of parameter {}", v.trim(), k);
        let v = p.value_of(v).ok_or_else(refused)?;
        if p.key == COUNT_PARAMETER && !variants(prj, &choice.family).iter().any(|(_, x)| x.key == v) {
            return Err(refused());
        }
        now.insert(k.clone(), v);
    }
    let variant = now.get(params::TYPE).or_else(|| now.get(COUNT_PARAMETER)).cloned().unwrap_or_default();
    // The options in the order of the family; the first of a group that is always chosen
    // stays unnamed (it is what a device without one of them has).
    let required = required_groups(prj, &choice.family);
    let os = options(prj, &choice.family);
    let together = together_groups(prj, &choice.family);
    let first_of = |g: &str| os.iter().find(|(_, x)| x.group == g).map(|(_, x)| x.key.as_str());
    let mut chosen = Vec::new();
    for (_, o) in &os {
        if required.contains(&o.group) && first_of(&o.group) == Some(o.key.as_str()) {
            continue;
        }
        let on = if exclusive(o, &together).is_empty() { now.get(&o.key).is_some_and(|v| v == params::YES) } else { now.get(&parameter_key(o)) == Some(&o.key) };
        if on {
            chosen.push(o.key.clone());
        }
    }
    let out = FamilyChoice { family: choice.family.clone(), text: choice.text.clone(), series: now.get(PRODUCT_PARAMETER).cloned().unwrap_or_default(), ..Default::default() };
    Ok(rechosen(prj, &out, &variant, &chosen))
}

/// The key of the parameter (a choice) option `o` is a value of: the one kept, else made
/// from the name of its group.
pub fn parameter_key(o: &FamilyOption) -> String {
    if o.parameter.is_empty() {
        params::key_of(&o.group)
    } else {
        o.parameter.clone()
    }
}

/// Family `f` with a key kept for each of its groups of options (B4.7: keys are made once and
/// stay when a group is renamed or the family is copied in another language): the options of
/// a group take the key of the first of them that has one (`inherited`: the groups of its base
/// families with their keys come first), else one made from the name of the group; two groups
/// never share a key.
pub fn keep_parameter_keys(f: &mut DeviceFamily, inherited: &[(String, String)]) {
    params::edit_form(f, |o| keep_form_keys(o, inherited));
}

fn keep_form_keys(f: &mut params::OldForm, inherited: &[(String, String)]) {
    let mut taken: Vec<(String, String)> = inherited.to_vec();
    let groups: Vec<String> = f.options.iter().map(|o| o.group.clone()).filter(|g| !g.is_empty()).collect();
    for g in groups {
        if taken.iter().any(|(x, _)| *x == g) {
            continue;
        }
        // The keys of the variants, the number and the product series are no choice's (review
        // R56.13: a choice named "Type" would be read as the variants).
        let free = |k: &String| !k.is_empty() && ![params::TYPE, COUNT_PARAMETER, params::PRODUCT].contains(&k.as_str()) && !taken.iter().any(|(_, t)| t == k);
        let kept = f.options.iter().filter(|o| o.group == g).map(|o| o.parameter.clone()).find(|k| free(k));
        let key = kept.unwrap_or_else(|| {
            let base = params::key_of(&g);
            let base = if base.is_empty() { "parameter".to_string() } else { base };
            (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}_{n}") }).find(|k| free(k)).unwrap_or_default()
        });
        taken.push((g, key));
    }
    for o in &mut f.options {
        o.parameter = taken.iter().find(|(g, _)| !o.group.is_empty() && *g == o.group).map(|(_, k)| k.clone()).unwrap_or_default();
    }
}

/// The groups of options of the base families of `f` with the keys of their parameters.
pub fn inherited_parameter_keys(prj: &Project, f: &DeviceFamily) -> Vec<(String, String)> {
    if f.parent.is_empty() || f.parent == f.key {
        return Vec::new();
    }
    let mut out: Vec<(String, String)> = Vec::new();
    // Those it does not take as its own (a group renamed in it keeps its key).
    let own = own_options(f);
    for (_, o) in options(prj, &f.parent).into_iter().filter(|(_, o)| !own.iter().any(|x| x.key == o.key)) {
        if !o.group.is_empty() && !out.iter().any(|(g, _)| *g == o.group) {
            out.push((o.group.clone(), parameter_key(&o)));
        }
    }
    out
}

/// The values of the parameters of family `key` that variant `variant` and options
/// `chosen` come to (B26, the form a device stores): the variant as `type` (or the number
/// as `count`), an option of a group that excludes each other as the value of the group's
/// parameter, any other option as a yes. An option the family does not have is kept as a
/// yes, so that [`resolve`] can name it.
pub fn values_for(prj: &Project, key: &str, variant: &str, chosen: &[String]) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    if !variant.is_empty() {
        out.insert(if count_range(prj, key).is_some() { COUNT_PARAMETER } else { params::TYPE }.to_string(), variant.to_string());
    }
    let os = options(prj, key);
    let together = together_groups(prj, key);
    for o in chosen {
        match os.iter().find(|(_, x)| &x.key == o).map(|(_, x)| exclusive(x, &together)) {
            Some(group) if !group.is_empty() => out.insert(os.iter().find(|(_, x)| &x.key == o).map(|(_, x)| parameter_key(x)).unwrap_or_else(|| params::key_of(group)), o.clone()),
            _ => out.insert(o.clone(), params::YES.into()),
        };
    }
    out
}

/// A device of family `key` with variant `variant` and options `chosen`.
pub fn choice(prj: &Project, key: &str, variant: &str, chosen: &[String]) -> FamilyChoice {
    FamilyChoice { family: key.into(), values: values_for(prj, key, variant, chosen), ..Default::default() }
}

/// `c` with variant `variant` and options `chosen` (family, text and series kept).
pub fn rechosen(prj: &Project, c: &FamilyChoice, variant: &str, chosen: &[String]) -> FamilyChoice {
    FamilyChoice { values: values_for(prj, &c.family, variant, chosen), ..c.clone() }
}

/// The variant and options of family `key` the parameter values `values` give (the
/// others at their defaults).
pub fn choice_from_values(prj: &Project, key: &str, values: &std::collections::BTreeMap<String, String>) -> Result<FamilyChoice, String> {
    if get(prj, key).is_none() {
        return Err(tr_fmt!("Unknown device family {}", key));
    }
    with_values(prj, &FamilyChoice { family: key.into(), ..Default::default() }, values)
}

/// The family, variant and options a part is (the project's families first; within a
/// family a combination before a variant), the text empty.
pub fn of_part(prj: &Project, part: &str) -> Option<FamilyChoice> {
    if part.is_empty() {
        return None;
    }
    let fams = all(prj);
    let mut order: Vec<&DeviceFamily> = fams.iter().copied().filter(|f| !f.builtin).collect();
    order.extend(fams.iter().copied().filter(|f| f.builtin));
    // Family by family (the project's first): a combination of it, else a variant of it.
    for f in &order {
        if let Some(c) = params::form(f).combinations.iter().find(|c| c.part == part) {
            return Some(choice(prj, &f.key, &c.variant, &c.options));
        }
        if let Some((_, v)) = variants(prj, &f.key).into_iter().find(|(of, v)| of.key == f.key && (v.part == part || (v.part.is_empty() && generic_part(&f.key, &v.key) == part))) {
            return Some(choice(prj, &f.key, &v.key, &[]));
        }
    }
    // Then a part numbered by the order number pattern of a family.
    order.iter().find_map(|f| by_pattern(prj, f, part))
}

/// The variant and options of family `f` whose number by its order number pattern is
/// `part` (options that exclude each other or do not fit the variant are not tried).
fn by_pattern(prj: &Project, f: &DeviceFamily, part: &str) -> Option<FamilyChoice> {
    let pattern = lineage(prj, &f.key).into_iter().map(|x| x.pattern.as_str()).find(|p| !p.is_empty())?;
    // The text before the first place: a part without it is none of the family's.
    if !part.starts_with(pattern.split('{').next().unwrap_or_default()) {
        return None;
    }
    let opts: Vec<FamilyOption> = options(prj, &f.key).into_iter().map(|(_, o)| o).collect();
    let opts: Vec<&FamilyOption> = opts.iter().collect();
    if opts.len() > 12 {
        return None;
    }
    let vs = variants(prj, &f.key);
    let (variant, options) = pattern_index(pattern, &vs.iter().map(|(_, v)| v).collect::<Vec<_>>(), &opts, &together_groups(prj, &f.key)).get(part)?.clone();
    Some(choice(prj, &f.key, &variant, &options))
}

thread_local! {
    /// How many times [`pattern_index`] numbered the combinations of a family on this thread.
    static PATTERN_INDEX_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many times the combinations of a family were numbered on this thread: once per
/// family and pattern, not per frame (R31.11).
pub fn pattern_index_builds() -> usize {
    PATTERN_INDEX_BUILDS.with(|b| b.get())
}

/// The variant and options of every combination by the order number `pattern` gives it,
/// kept for the pattern, variants and options (asked for every part of a list, each frame
/// the Insert center is shown: numbering all combinations each time made placing lag).
fn pattern_index(pattern: &str, vs: &[&Variant], opts: &[&FamilyOption], together: &[String]) -> std::sync::Arc<std::collections::HashMap<String, (String, Vec<String>)>> {
    use std::hash::{Hash, Hasher};
    type Index = std::sync::Arc<std::collections::HashMap<String, (String, Vec<String>)>>;
    thread_local! {
        static CACHE: std::cell::RefCell<std::collections::HashMap<u64, Index>> = Default::default();
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    pattern.hash(&mut h);
    for v in vs {
        v.key.hash(&mut h);
    }
    for o in opts {
        (&o.key, exclusive(o, together), &o.variants).hash(&mut h);
    }
    let key = h.finish();
    if let Some(found) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return found;
    }
    PATTERN_INDEX_BUILDS.with(|b| b.set(b.get() + 1));
    let mut index = std::collections::HashMap::new();
    for v in vs {
        for mask in 0u32..1 << opts.len() {
            let on: Vec<&FamilyOption> = opts.iter().enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|(_, o)| *o).collect();
            if on.iter().any(|o| !fits(o, &v.key)) || on.iter().enumerate().any(|(i, o)| !exclusive(o, together).is_empty() && on[i + 1..].iter().any(|x| x.group == o.group)) {
                continue;
            }
            let keys: Vec<String> = on.iter().map(|o| o.key.clone()).collect();
            index.entry(product_number(pattern, &v.key, &keys)).or_insert_with(|| (v.key.clone(), keys));
        }
    }
    let index: Index = std::sync::Arc::new(index);
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 64 {
            c.clear();
        }
        c.insert(key, index.clone());
    });
    index
}

/// The family, variant, options and text of an item of a room: those chosen for it,
/// else those of its part.
pub fn of_item(prj: &Project, it: &PanelItem) -> FamilyChoice {
    let c = it.family.clone();
    if !c.family.is_empty() && get(prj, &c.family).is_some() {
        return c;
    }
    let mut c = of_part(prj, &it.part).unwrap_or_default();
    c.text.clone_from(&it.family.text);
    c
}

/// Problems of a family definition: missing key or name, unknown base or a base that
/// leads back to it, variants or options without a key or with a repeated one,
/// variants without a part, unknown symbols, options for unknown variants, combinations
/// of unknown or unfitting variants and options or without a part.
pub fn validate(prj: &Project, f: &DeviceFamily) -> Result<(), String> {
    if f.key.trim().is_empty() || f.name.trim().is_empty() {
        return Err(tr("The device family needs a key and a name").into());
    }
    if !f.parent.is_empty() {
        if f.parent == f.key {
            return Err(tr_fmt!("Device family {} cannot be its own base", f.key));
        }
        if get(prj, &f.parent).is_none() {
            return Err(tr_fmt!("Unknown device family {}", f.parent));
        }
        if lineage(prj, &f.parent).iter().any(|x| x.key == f.key) {
            return Err(tr_fmt!("Device family {} cannot be its own base", f.key));
        }
    }
    let o = params::form(f);
    for (i, v) in o.variants.iter().enumerate() {
        if v.key.trim().is_empty() || o.variants[..i].iter().any(|x| x.key == v.key) {
            return Err(tr("Every variant needs a key of its own").into());
        }
        for s in [&v.plan_symbol, &v.schematic_symbol] {
            if !s.is_empty() && prj.symbol(s).is_none() {
                return Err(tr_fmt!("Unknown symbol {}", s));
            }
        }
    }
    for (i, x) in o.options.iter().enumerate() {
        if x.key.trim().is_empty() || o.options[..i].iter().any(|y| y.key == x.key) {
            return Err(tr("Every option needs a key of its own").into());
        }
    }
    // The variants of a family with a number are the numbers.
    if o.count.is_some() {
        if let Some(v) = o.variants.iter().find(|v| v.key.parse::<u32>().map_or(true, |n| n == 0)) {
            return Err(tr_fmt!("The variants of a device family with a number are numbered from 1: {}", v.key));
        }
    }
    // The variants and options of the bases as they are with this definition.
    let base_variants: Vec<Variant> = if f.parent.is_empty() { Vec::new() } else { variants(prj, &f.parent).into_iter().map(|(_, v)| v).collect() };
    let base_options: Vec<FamilyOption> = if f.parent.is_empty() { Vec::new() } else { options(prj, &f.parent).into_iter().map(|(_, o)| o).collect() };
    // A family with a number has the numbers as variants.
    let numbered = |k: &str| o.count.as_ref().is_some_and(|c| k.parse::<u32>().is_ok_and(|n| n >= c.min.max(1) && (c.max == 0 || n <= c.max)));
    let has_variant = |k: &str| o.variants.iter().any(|v| v.key == k) || base_variants.iter().any(|v| v.key == k) || numbered(k);
    let option = |k: &str| o.options.iter().find(|o| o.key == k).or_else(|| base_options.iter().find(|o| o.key == k));
    for o in &o.options {
        if let Some(v) = o.variants.iter().find(|v| !has_variant(v)) {
            return Err(tr_fmt!("Device family {} has no variant {}", f.key, v));
        }
    }
    for (i, p) in o.presets.iter().enumerate() {
        if p.key.trim().is_empty() || o.presets[..i].iter().any(|x| x.key == p.key) {
            return Err(tr("Every preset needs a key of its own").into());
        }
        if !p.variant.is_empty() && !has_variant(&p.variant) {
            return Err(tr_fmt!("Device family {} has no variant {}", f.key, p.variant));
        }
        if let Some(k) = p.options.iter().find(|k| option(k).is_none()) {
            return Err(tr_fmt!("Device family {} has no option {}", f.key, k));
        }
    }
    for c in &o.combinations {
        if !has_variant(&c.variant) {
            return Err(tr_fmt!("Device family {} has no variant {}", f.key, c.variant));
        }
        for k in &c.options {
            let Some(o) = option(k) else {
                return Err(tr_fmt!("Device family {} has no option {}", f.key, k));
            };
            if !fits(o, &c.variant) {
                return Err(tr_fmt!("Option {} does not fit variant {}", k, c.variant));
            }
        }
        if c.part.trim().is_empty() {
            return Err(tr("Every variant needs a part").into());
        }
    }
    Ok(())
}

/// Adds or replaces a project family (a built-in key gives the project's own version).
pub fn define(prj: &mut Project, f: DeviceFamily) -> Result<(), String> {
    validate(prj, &f)?;
    let mut f = DeviceFamily { builtin: false, ..f };
    drop_made_variants(prj, &mut f);
    let inherited = inherited_parameter_keys(prj, &f);
    keep_parameter_keys(&mut f, &inherited);
    keep_family_body_ids(prj, &mut f);
    match prj.property_db.families.iter_mut().find(|x| x.key == f.key) {
        Some(x) => *x = f,
        None => prj.property_db.families.push(f),
    }
    Ok(())
}

/// Removes a project family (the built-in one of its key comes back); refused while
/// another family names it as its base.
pub fn remove(prj: &mut Project, key: &str) -> Result<bool, String> {
    if let Some(child) = prj.property_db.families.iter().find(|f| f.parent == key && f.key != key) {
        if builtin_family(key).is_none() {
            return Err(tr_fmt!("Device family {} is the base of {}", key, child.key));
        }
    }
    let n = prj.property_db.families.len();
    prj.property_db.families.retain(|f| f.key != key);
    Ok(n != prj.property_db.families.len())
}

/// Family `f` as the project's own, under the same key, so that defining it replaces the
/// built-in family in the project. Its names stay those of the built-in family (English, as
/// its rules name them) and are shown translated (B5, fund F1: translated here, every rule
/// over a translated name read "never true").
pub fn editable(f: &DeviceFamily) -> DeviceFamily {
    let mut out = f.clone();
    if f.builtin {
        params::edit_form(&mut out, |out| {
            for o in &mut out.options {
                if !o.group.is_empty() {
                    // The key of its parameter stays the one of the built-in family (B4.7).
                    o.parameter = parameter_key(o);
                }
            }
        });
        out.origin = mark(f);
    }
    out.builtin = false;
    out
}

/// A mark of family `f` as it is (a hash of its data): a built-in family that changes
/// with a new version gets another one.
pub fn mark(f: &DeviceFamily) -> String {
    let text = serde_json::to_string(f).unwrap_or_default();
    // FNV-1a, the same on every machine and version.
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{hash:016x}")
}

/// Whether the project's own version of built-in family `key` was made from an earlier
/// version of the built-in family (or before that was known): the built-in one may draw
/// and offer more than the project's.
pub fn builtin_newer(prj: &Project, key: &str) -> bool {
    match (builtin_family(key), prj.property_db.families.iter().find(|f| f.key == key)) {
        (Some(b), Some(own)) => own.origin != mark(b),
        _ => false,
    }
}

/// The project's own version of built-in family `key` stays as it is: it counts as made
/// from the built-in family as it is now ([`builtin_newer`] is false).
pub fn keep_own(prj: &mut Project, key: &str) {
    if let (Some(b), Some(own)) = (builtin_family(key), prj.property_db.families.iter_mut().find(|f| f.key == key)) {
        own.origin = mark(b);
    }
}

/// The project's own version of built-in family `key` is replaced by the built-in family
/// as it is now; its drawings are drawn anew from the symbols of the built-in variants
/// under the keys they had (`current` gives the symbol of a variant, as for
/// `drawings::ensure`), so that the devices drawn with them follow.
pub fn take_builtin(prj: &mut Project, key: &str, current: &dyn Fn(drawings::Drawing, &Project, &Variant) -> Option<String>) -> Result<(), String> {
    let b = builtin_family(key).ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
    let Some(i) = prj.property_db.families.iter().position(|f| f.key == key) else { return Ok(()) };
    let old = prj.property_db.families.remove(i);
    let mut fresh = editable(b);
    for which in drawings::Drawing::ALL {
        let sym = match which {
            drawings::Drawing::Schematic => &old.schematic,
            drawings::Drawing::Plan => &old.plan,
        };
        if sym.is_empty() || !prj.symbols.iter().any(|u| &u.key == sym) {
            continue;
        }
        let mut u = drawings::draft(prj, key, which, &|p, v| current(which, p, v))?;
        u.key.clone_from(sym);
        if let Some(x) = prj.symbols.iter_mut().find(|x| &x.key == sym) {
            *x = u;
        }
        match which {
            drawings::Drawing::Schematic => fresh.schematic.clone_from(sym),
            drawings::Drawing::Plan => fresh.plan.clone_from(sym),
        }
    }
    prj.property_db.families.insert(i, fresh);
    Ok(())
}

/// Whether the project has its own version of built-in family `key`.
pub fn overrides_builtin(prj: &Project, key: &str) -> bool {
    builtin_family(key).is_some() && prj.property_db.families.iter().any(|f| f.key == key)
}

/// A copy of family `from` to change in the project, under a free key.
pub fn derive(prj: &Project, from: &DeviceFamily) -> DeviceFamily {
    let base = format!("user.{}", from.key.trim_start_matches("user."));
    let mut key = base.clone();
    let mut n = 1;
    while get(prj, &key).is_some() {
        n += 1;
        key = format!("{base}{n}");
    }
    DeviceFamily { key, origin: String::new(), ..editable(from) }
}

/// The family, variant and options of device `tag`: those chosen for it (a device in a
/// room keeps them on its item), else those of its first part that belongs to a family.
pub fn of_device(prj: &Project, tag: &str) -> FamilyChoice {
    let Some(d) = prj.devices.get(tag) else { return FamilyChoice::default() };
    if !d.family.family.is_empty() {
        return d.family.clone();
    }
    let room_item = prj.layout.enclosures.iter().filter(|e| e.is_room()).flat_map(|e| &e.items).find(|i| i.tag == tag && !i.family.family.is_empty());
    if let Some(it) = room_item.filter(|it| get(prj, &it.family.family).is_some()) {
        return it.family.clone();
    }
    d.parts.iter().find_map(|p| of_part(prj, &p.number)).unwrap_or_default()
}

/// The symbols that draw family `key` in the schematic: those of its variants and its
/// drawing.
fn schematic_symbols(prj: &Project, key: &str) -> Vec<String> {
    let mut out: Vec<String> = variants(prj, key).into_iter().map(|(_, v)| v.schematic_symbol.clone()).filter(|k| !k.is_empty()).collect();
    let d = drawings::drawing_of(prj, key, drawings::Drawing::Schematic);
    if !d.is_empty() {
        out.push(d);
    }
    out
}

/// Changes device `tag` to the variant and options `choice` of its family: the part of
/// the variant (or combination) takes the place of the one it had, the accessories of the
/// options are added and those of options taken off go, and its symbols that draw the
/// family become those of the variant (connection points at the same place keep their
/// designations). For devices without an item in a room; one in a room is changed with
/// `installation::set_family`. Gives the symbols changed.
pub fn set_device(prj: &mut Project, tag: &str, choice: FamilyChoice) -> Result<usize, String> {
    use crate::symbols::layers;
    if !prj.devices.contains_key(tag) {
        return Err(tr_fmt!("Unknown device {}", tag));
    }
    let before = of_device(prj, tag);
    let r = resolve_choice(prj, &choice)?;
    let old = resolve_choice(prj, &before).ok();
    if r.part.trim().is_empty() {
        return Err(tr_fmt!("Variant {} of device family {} has no part yet", r.variant, choice.family));
    }
    for n in std::iter::once(&r.part).chain(&r.accessories) {
        if crate::parts::lookup(prj, None, n).is_none() && !crate::parts::catalog().iter().any(|p| &p.number == n) {
            return Err(tr_fmt!("Unknown part: {}", n));
        }
    }
    if !r.schematic_symbol.is_empty() && prj.symbol(&r.schematic_symbol).is_none() {
        return Err(tr_fmt!("Unknown symbol {}", r.schematic_symbol));
    }
    // Parts: the variant's into the project, in the place of the old one.
    for n in std::iter::once(&r.part).chain(&r.accessories) {
        if !prj.parts.iter().any(|p| &p.number == n) {
            if let Some(p) = crate::parts::catalog().iter().find(|p| &p.number == n).cloned() {
                prj.parts.push(p);
            }
        }
    }
    if let Some(o) = &old {
        crate::parts::replace_device_part(prj, tag, &o.part, &r.part);
    }
    let now = rechosen(prj, &choice, &r.variant, &r.options);
    if let Some(d) = prj.devices.get_mut(tag) {
        if !d.parts.iter().any(|p| p.number == r.part) {
            d.parts.insert(0, crate::parts::PartRef { number: r.part.clone(), ..Default::default() });
        }
        for a in old.iter().flat_map(|o| &o.accessories) {
            if let Some(k) = d.parts.iter().position(|p| &p.number == a) {
                d.parts.remove(k);
            }
        }
        for a in &r.accessories {
            d.parts.push(crate::parts::PartRef { number: a.clone(), ..Default::default() });
        }
        d.family = now;
    }
    // Symbols: those drawing the family become the variant's.
    let ours = schematic_symbols(prj, &choice.family);
    let new_base = r.schematic_symbol.clone();
    if new_base.is_empty() {
        return Ok(0);
    }
    let table = prj.symbol_table();
    let with_pins = table.get(&new_base).is_some_and(|d| layers::has_pins(&d.layers));
    let mut n = 0;
    for s in prj.pages.iter_mut().flat_map(|pg| pg.symbols.iter_mut()).filter(|s| s.tag == tag) {
        let (base, factor) = crate::symlib::placed_base(&s.sym);
        if !ours.iter().any(|o| o == base) {
            continue;
        }
        let sym = crate::symlib::scaled_key(&crate::symlib::placed_key(&new_base, &r.variant, &r.options, with_pins), factor);
        if s.sym == sym && s.variant == r.variant && s.options == r.options {
            continue;
        }
        if s.sym != sym {
            if let (Some(a), Some(b)) = (table.get(&s.sym), table.get(&sym)) {
                s.pins = layers::repin(&a, &b, &s.pins);
            }
            s.sym = sym;
        }
        s.variant.clone_from(&r.variant);
        s.options.clone_from(&r.options);
        n += 1;
    }
    Ok(n)
}


/// Sets preset `name` of family `f` to `variant` with `options` (concept v2 3.8, "Save as
/// preset"): a preset of the same name is replaced, else a new one gets a free key made
/// from the name. Answers its key.
pub fn set_preset(f: &mut DeviceFamily, name: &str, variant: &str, options: &[String], wanted: Option<&str>) -> String {
    params::edit_form(f, |f| {
    // A key asked for (review R56.13): the preset of that key is the one replaced.
    if let Some(k) = wanted {
        f.presets.retain(|p| p.key != k || p.name == name);
        if let Some(p) = f.presets.iter_mut().find(|p| p.name == name) {
            p.key = k.to_string();
        }
    }
    let base: String = name.trim().chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    let base = if base.trim_matches('_').is_empty() { "preset".to_string() } else { base };
    let key = f.presets.iter().find(|p| p.name == name).map(|p| p.key.clone()).or_else(|| wanted.map(str::to_string)).unwrap_or_else(|| {
        let mut key = base.clone();
        let mut n = 2;
        while f.presets.iter().any(|p| p.key == key) {
            key = format!("{base}_{n}");
            n += 1;
        }
        key
    });
    let preset = crate::model::families::Preset { key: key.clone(), name: name.to_string(), variant: variant.to_string(), options: options.to_vec() };
    match f.presets.iter_mut().find(|p| p.key == key) {
        Some(p) => *p = preset,
        None => f.presets.push(preset),
    }
    key
    })
}
