//! The rules of a device family (review R48, level Expert): every setting of a body, a
//! connection, a group of bodies and an element of a drawing can have rules "when
//! condition → value" (`openecraft_parts::rules`). Here: where they are, how they are set
//! and listed, the values their conditions read, the hints on them, and how the layers of
//! Advanced are read as rules.

use super::drawings::{self, Drawing};
use super::{body_values, bodies_of, body_groups, connections_of, params};
use crate::model::families::FamilyChoice;
use crate::model::Project;
use crate::symbols::layers::{Element, ElementRule, PinRule};
use openecraft_i18n::tr_fmt;
use openecraft_parts::bodies::Values;
use openecraft_parts::rules::{self, Rule};

/// What a rule is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// Body `i` of the 3D model.
    Body(usize),
    /// Connection `i`.
    Connection(usize),
    /// The group of bodies of this key.
    Group(String),
    /// An element of a drawing.
    Element(Drawing, Element),
    /// The zero point of the 3D model (review R50.13).
    Zero,
    /// Connection point `i` of the plan symbol: its line stub (B1.13).
    LineStub(usize),
    /// The zero point of a drawing (B23.7: rules at the zero point in 2D as in 3D).
    DrawingZero(Drawing),
}

/// The target of body `i` of the 3D model.
pub fn body_target(i: usize) -> Target {
    Target::Body(i)
}

/// The target of connection `i`.
pub fn connection_target(i: usize) -> Target {
    Target::Connection(i)
}

/// The target of the zero point.
pub fn zero_target() -> Target {
    Target::Zero
}

/// The target of element `index` of layer `layer` (empty: the base form) of drawing `d`.
pub fn element_target(d: Drawing, layer: &str, index: usize) -> Target {
    Target::Element(d, Element { layer: layer.to_string(), id: String::new(), index })
}

/// The target of the zero point of drawing `d` (B23.7).
pub fn drawing_zero_target(d: Drawing) -> Target {
    Target::DrawingZero(d)
}

impl Target {
    /// Whether a position of this target is shown from the zero point (all but the zero point).
    pub fn placed_from_zero(&self) -> bool {
        !matches!(self, Target::Zero)
    }

    /// The place of the element in the list of its kind (a body, a connection); none for the
    /// others.
    pub fn index(&self) -> Option<usize> {
        match self {
            Target::Body(i) | Target::Connection(i) | Target::LineStub(i) => Some(*i),
            _ => None,
        }
    }

    /// The drawing an element or the zero point of a drawing is in (its base value is the
    /// drawing's own); none for the others.
    pub fn of_drawing(&self) -> Option<Drawing> {
        match self {
            Target::Element(d, _) | Target::DrawingZero(d) => Some(*d),
            _ => None,
        }
    }

    /// The kind of element of the description (`schema`) this target is.
    pub fn kind(&self) -> super::schema::ElementKind {
        use super::schema::ElementKind;
        match self {
            Target::Body(_) => ElementKind::Body,
            Target::Connection(_) => ElementKind::Connection,
            Target::Group(_) => ElementKind::Group,
            Target::Element(..) => ElementKind::Drawn,
            Target::Zero | Target::DrawingZero(_) => ElementKind::Zero,
            Target::LineStub(_) => ElementKind::LineStub,
        }
    }
}

/// Why the value of rule `r` on target `t` cannot be read: a value of the kind its setting
/// has in the description (a colour `#8e8f90`, a text) is read as it is, any other as an
/// expression.
pub fn value_error(t: &Target, r: &Rule) -> Option<openecraft_parts::expr::Error> {
    let v = r.value.trim();
    if v.is_empty() || super::schema::Schema::builtin().prop(t.kind(), &r.field).is_some_and(|p| p.value.accepts(v)) {
        return None;
    }
    openecraft_parts::expr::parse(v).err()
}

/// The settings a rule can be put on for each kind of target.
pub fn fields(t: &Target) -> &'static [&'static str] {
    match t {
        Target::Body(_) => &[rules::VISIBLE, rules::JOIN, rules::UNCUT, rules::COLOR, rules::SIZE, rules::AXIS, rules::AT, rules::RAISE, rules::MODE, rules::REPEAT, rules::STEP],
        Target::Connection(_) => &[rules::VISIBLE, rules::LABEL, rules::AT, rules::MODE, rules::REPEAT, rules::STEP, rules::POTENTIAL, rules::DIRECTION, rules::VOLTAGE, rules::SECTION, rules::TERMINALS],
        Target::Group(_) => &[rules::VISIBLE],
        Target::Element(..) => &[rules::VISIBLE, rules::SHIFT, rules::SIZE, rules::COLOR, rules::TEXT],
        Target::Zero | Target::DrawingZero(_) => &[rules::AT],
        Target::LineStub(_) => &[rules::VISIBLE, rules::AT],
    }
}

/// The values of the parameters a device of family `key` starts with, with every name
/// the conditions can read (the domain of the hints).
pub fn domain(prj: &Project, key: &str) -> Values {
    body_values(prj, &super::initial(prj, key))
}

/// The values the rules of family `key` see for `choice`.
pub fn values(prj: &Project, choice: &FamilyChoice) -> Values {
    body_values(prj, choice)
}

/// What the keys of the variants and options of family `key` are called in the conditions
/// (`ElementRules::names` of its drawings): `Name=Value` of a choice, the name of a yes / no
/// parameter; by the names stored, as the conditions have them (fund F1: in German the rules
/// of a built-in socket outlet were not shown as layers).
pub fn names(prj: &Project, key: &str) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    let stored = params::stored(prj, key);
    let list = if stored.is_empty() { params::of_family(prj, key).list } else { stored };
    for p in list.into_iter().filter(|p| p.role == params::Role::Settable && p.key != super::PRODUCT_PARAMETER) {
        match &p.kind {
            params::Kind::Choice { .. } => {
                for v in p.values.iter().filter(|v| !v.key.is_empty()) {
                    out.insert(v.key.clone(), format!("{}={}", p.name, v.name));
                }
            }
            params::Kind::YesNo => {
                out.insert(p.key.clone(), p.name.clone());
            }
            _ => {}
        }
    }
    out
}

/// The keys the rules of family `key` read that are no parameter or value of it (a key of a
/// family building on it, such as `ip55` of the base socket, written `ip55 != 0`), each with
/// the name of the value or yes / no parameter of the family that has it (B23: a condition
/// is shown by names, never by keys); a key no family has keeps its key as name.
pub fn foreign_names(prj: &Project, key: &str) -> std::collections::BTreeMap<String, String> {
    let own: std::collections::BTreeSet<String> = params::of_family(prj, key).list.iter().flat_map(|p| std::iter::once(p.key.clone()).chain(std::iter::once(p.name.clone())).chain(p.values.iter().flat_map(|v| [v.key.clone(), v.name.clone()]))).map(|n| n.to_lowercase()).collect();
    let mut read = std::collections::BTreeSet::new();
    for (t, _) in targets(prj, key) {
        for r in of(prj, key, &t) {
            if let Ok(e) = openecraft_parts::expr::parse(&r.when) {
                read.extend(e.names());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    for n in read.into_iter().filter(|n| !own.contains(&n.to_lowercase()) && !openecraft_parts::expr::COUNT_WORDS.contains(&n.to_lowercase().as_str()) && n != super::COUNT_PARAMETER) {
        let named = super::all(prj).into_iter().flat_map(|f| params::of_family(prj, &f.key).list).find_map(|p| match &p.kind {
            params::Kind::YesNo if p.key == n => Some(p.name.clone()),
            _ => p.values.iter().find(|v| v.key == n).map(|v| v.name.clone()),
        });
        // Only a key some family has: an unknown name is no condition on a value.
        if let Some(name) = named {
            out.insert(n, name);
        }
    }
    out
}

/// The rules on target `t` of family `key`.
pub fn of(prj: &Project, key: &str, t: &Target) -> Vec<Rule> {
    match t {
        Target::Body(i) => bodies_of(prj, key).get(*i).map(|b| b.rules.clone()).unwrap_or_default(),
        Target::Connection(i) => connections_of(prj, key).get(*i).map(|c| c.rules.clone()).unwrap_or_default(),
        Target::Group(g) => body_groups(prj, key).into_iter().find(|(_, x)| &x.key == g).map(|(_, x)| x.rules.clone()).unwrap_or_default(),
        Target::Element(d, e) => drawings::stored(prj, &drawings::drawing_of(prj, key, *d)).map(|u| u.rules.of(e).into_iter().cloned().collect()).unwrap_or_default(),
        Target::Zero => super::lineage(prj, key).into_iter().find(|f| !f.zero_rules.is_empty()).map(|f| f.zero_rules.clone()).unwrap_or_default(),
        Target::LineStub(i) => drawings::stored(prj, &drawings::drawing_of(prj, key, Drawing::Plan)).map(|u| u.rules.of_pin(*i).into_iter().cloned().collect()).unwrap_or_default(),
        Target::DrawingZero(d) => drawings::stored(prj, &drawings::drawing_of(prj, key, *d)).map(|u| u.rules.zero.clone()).unwrap_or_default(),
    }
}

/// Puts rule `rule` on target `t` of family `key`: in place of rule `index` of its rules
/// (counted among all its rules) or, without one, after the last; `None` takes rule `index`
/// away. A rule whose condition cannot be read is refused with the message.
pub fn set(prj: &mut Project, key: &str, t: &Target, index: Option<usize>, rule: Option<Rule>) -> Result<(), String> {
    if let Some(r) = &rule {
        if !fields(t).contains(&r.field.as_str()) {
            return Err(tr_fmt!("No rule can be put on {}", r.field));
        }
        if !r.when.trim().is_empty() {
            if let Err(e) = openecraft_parts::expr::parse(&r.when) {
                return Err(message(&e));
            }
        }
    }
    change(prj, key, t, |list: &mut Vec<Rule>| -> Result<(), String> {
        match (index, rule) {
            (Some(i), Some(r)) if i < list.len() => list[i] = r,
            (Some(i), None) if i < list.len() => {
                list.remove(i);
            }
            (None, Some(r)) => list.push(r),
            (Some(i), _) => return Err(tr_fmt!("There is no rule {}", i)),
            (None, None) => {}
        }
        Ok(())
    })
}

/// Puts `rules` in place of all rules of target `t` of family `key` (an order changed, a
/// rule turned round). A rule that cannot be put on `t` or whose condition cannot be read
/// is refused with the message.
pub fn put(prj: &mut Project, key: &str, t: &Target, rules: Vec<Rule>) -> Result<(), String> {
    for r in &rules {
        if !fields(t).contains(&r.field.as_str()) {
            return Err(tr_fmt!("No rule can be put on {}", r.field));
        }
        if !r.when.trim().is_empty() {
            if let Err(e) = openecraft_parts::expr::parse(&r.when) {
                return Err(message(&e));
            }
        }
    }
    change(prj, key, t, |list: &mut Vec<Rule>| {
        *list = rules;
        Ok(())
    })
}

/// The rules of target `t` of family `key` changed by `edit`, in its own copy of the family.
fn change(prj: &mut Project, key: &str, t: &Target, edit: impl FnOnce(&mut Vec<Rule>) -> Result<(), String>) -> Result<(), String> {
    match t {
        Target::Body(i) => {
            let mut list = bodies_of(prj, key);
            let b = list.get_mut(*i).ok_or_else(|| tr_fmt!("Device family {} has no body {}", key, i))?;
            edit(&mut b.rules)?;
            super::set_bodies(prj, key, list)
        }
        Target::Connection(i) => {
            let list = super::own_connections(prj, key)?;
            let c = list.get_mut(*i).ok_or_else(|| tr_fmt!("Device family {} has no connection {}", key, i))?;
            edit(&mut c.rules)
        }
        Target::Group(g) => {
            let groups: Vec<_> = body_groups(prj, key).into_iter().map(|(_, x)| x.clone()).collect();
            let f = drawings::own(prj, key)?;
            if f.groups.is_empty() {
                f.groups = groups;
            }
            let x = f.groups.iter_mut().find(|x| &x.key == g || &x.name == g).ok_or_else(|| tr_fmt!("No group {}", g))?;
            edit(&mut x.rules)
        }
        Target::Element(d, e) => {
            let sym = drawings::ensure(prj, key, *d, &|_, _| None)?;
            let names = names(prj, key);
            let u = prj.symbols.iter_mut().find(|u| u.key == sym).ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
            u.rules.names = names;
            let mut mine: Vec<Rule> = u.rules.of(e).into_iter().cloned().collect();
            edit(&mut mine)?;
            u.rules.list.retain(|r| !r.element.same(e));
            u.rules.list.extend(mine.into_iter().map(|rule| ElementRule { element: e.clone(), rule }));
            Ok(())
        }
        Target::Zero => {
            let inherited = of(prj, key, t);
            let f = drawings::own(prj, key)?;
            if f.zero_rules.is_empty() {
                f.zero_rules = inherited;
            }
            edit(&mut f.zero_rules)
        }
        Target::LineStub(i) => {
            let sym = drawings::ensure(prj, key, Drawing::Plan, &|_, _| None)?;
            let names = names(prj, key);
            let u = prj.symbols.iter_mut().find(|u| u.key == sym).ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
            if *i >= u.pins.len() {
                return Err(tr_fmt!("Device family {} has no line stub {}", key, i));
            }
            u.rules.names = names;
            let mut mine: Vec<Rule> = u.rules.of_pin(*i).into_iter().cloned().collect();
            edit(&mut mine)?;
            u.rules.pins.retain(|r| r.pin != *i);
            u.rules.pins.extend(mine.into_iter().map(|rule| PinRule { pin: *i, rule }));
            Ok(())
        }
        Target::DrawingZero(d) => {
            let sym = drawings::ensure(prj, key, *d, &|_, _| None)?;
            let names = names(prj, key);
            let u = prj.symbols.iter_mut().find(|u| u.key == sym).ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
            u.rules.names = names;
            edit(&mut u.rules.zero)
        }
    }
}

/// The message of an expression that cannot be read, translated.
pub fn message(e: &openecraft_parts::expr::Error) -> String {
    let (template, arg) = e.template();
    let what = if arg.is_empty() { openecraft_i18n::tr(template).to_string() } else { openecraft_i18n::tr(template).replacen("{}", &arg, 1) };
    tr_fmt!("{} (at character {})", what, e.at + 1)
}

/// A rule of a family listed (the overview of the rules, review R48, Mock x05).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Listed {
    /// What it is on: `body`, `connection`, `group`, `schematic`, `plan`.
    pub kind: &'static str,
    /// The body's or connection's index, the group's key, the element's `layer:index`.
    pub of: String,
    /// The name of what it is on.
    pub name: String,
    /// Its place among the rules of that target.
    pub index: usize,
    pub field: String,
    pub when: String,
    pub value: String,
    /// Its condition holds for the values asked for, and it wins there.
    pub holds: bool,
    pub wins: bool,
    /// The hints on it, translated.
    pub hints: Vec<String>,
}

/// Every target of family `key` with rules, with its name.
/// The name of target `t` of family `key` as [`targets`] lists it; an element of a drawing
/// without rules yet by its id (P22d: the window of its first rule had no name).
pub fn target_name(prj: &Project, key: &str, t: &Target) -> String {
    if let Some((_, n)) = targets(prj, key).into_iter().find(|(x, _)| x == t) {
        return n;
    }
    match t {
        Target::Element(_, e) if e.id.is_empty() => format!("{}", e.index + 1),
        Target::Element(_, e) => e.id.clone(),
        _ => String::new(),
    }
}

pub fn targets(prj: &Project, key: &str) -> Vec<(Target, String)> {
    let mut out: Vec<(Target, String)> = Vec::new();
    for (i, b) in bodies_of(prj, key).iter().enumerate() {
        out.push((Target::Body(i), if b.name.is_empty() { tr_fmt!("Body {}", i + 1) } else { b.name.clone() }));
    }
    for (i, c) in connections_of(prj, key).iter().enumerate() {
        out.push((Target::Connection(i), c.name.clone()));
    }
    for (_, g) in body_groups(prj, key) {
        out.push((Target::Group(g.key.clone()), g.name.clone()));
    }
    out.push((Target::Zero, openecraft_i18n::tr("Zero point").to_string()));
    if let Some(u) = drawings::stored(prj, &drawings::drawing_of(prj, key, Drawing::Plan)) {
        for i in 0..u.pins.len() {
            out.push((Target::LineStub(i), openecraft_i18n::tr("Line stub").to_string()));
        }
    }
    for d in Drawing::ALL {
        if let Some(u) = drawings::stored(prj, &drawings::drawing_of(prj, key, d)) {
            out.push((Target::DrawingZero(d), openecraft_i18n::tr("Zero point").to_string()));
            let mut seen: Vec<Element> = Vec::new();
            for r in &u.rules.list {
                if !seen.iter().any(|e| e.same(&r.element)) {
                    seen.push(r.element.clone());
                    let id = if r.element.id.is_empty() { format!("{}", r.element.index + 1) } else { r.element.id.clone() };
                    out.push((Target::Element(d, r.element.clone()), id));
                }
            }
        }
    }
    out
}

/// Every rule of family `key` with whether it holds and wins for `values`, and the hints on
/// the rules of each setting (for all values the family can have).
pub fn list(prj: &Project, key: &str, values: &Values) -> Vec<Listed> {
    let dom = domain(prj, key);
    let mut out = Vec::new();
    for (t, name) in targets(prj, key) {
        let all = of(prj, key, &t);
        if all.is_empty() {
            continue;
        }
        let (kind, of) = match &t {
            Target::Body(i) => ("body", i.to_string()),
            Target::Connection(i) => ("connection", i.to_string()),
            Target::Group(g) => ("group", g.clone()),
            Target::Element(d, e) => (d.suffix(), format!("{}:{}", e.layer, e.index)),
            Target::Zero => ("zero", String::new()),
            Target::LineStub(i) => ("line_stub", i.to_string()),
            Target::DrawingZero(d) => (d.suffix(), "zero".to_string()),
        };
        for field in fields(&t) {
            let mine: Vec<(usize, &Rule)> = all.iter().enumerate().filter(|(_, r)| r.field == *field).collect();
            if mine.is_empty() {
                continue;
            }
            let list: Vec<&Rule> = mine.iter().map(|(_, r)| *r).collect();
            let hints = rules::hints(&list, &dom);
            let whens: Vec<&str> = list.iter().map(|r| r.when.as_str()).collect();
            let won = rules::winner(&whens, values, values);
            for (k, (i, r)) in mine.iter().enumerate() {
                out.push(Listed {
                    kind,
                    of: of.clone(),
                    name: name.clone(),
                    index: *i,
                    field: r.field.clone(),
                    when: r.when.clone(),
                    value: r.value.clone(),
                    holds: r.when.trim().is_empty() || openecraft_parts::expr::holds(&r.when, values),
                    wins: won.is_some_and(|w| w.index == k),
                    hints: hints.iter().filter_map(|h| hint_text(h, k, &list)).collect(),
                });
            }
        }
    }
    out
}

/// The text of hint `h` for rule `k` of `list`, if it is about it.
pub fn hint_text(h: &rules::Hint, k: usize, list: &[&Rule]) -> Option<String> {
    match h {
        rules::Hint::Invalid(i, e) if *i == k => Some(message(e)),
        rules::Hint::NeverTrue(i) if *i == k => Some(openecraft_i18n::tr("Never true: no values make the condition hold").to_string()),
        rules::Hint::NeverWins(i) if *i == k => Some(openecraft_i18n::tr("Never in effect: a more exact rule always holds with it").to_string()),
        rules::Hint::Tie(i, j) if *i == k || *j == k => Some(tr_fmt!("As exact as the rule \"{}\" and holding with it: the upper one wins", list[if *i == k { *j } else { *i }].when)),
        _ => None,
    }
}

/// Whether `s` can be written in a condition as it is: a word of letters, digits, `_` and `.`.
fn plain_word(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.') && !s.chars().next().is_some_and(|c| c.is_ascii_digit())
}

/// Name `n` of a parameter as a condition writes it: in braces when it has spaces or signs
/// (`{Number of outlets}`).
pub fn written_name(n: &str) -> String {
    if plain_word(n) { n.to_string() } else { format!("{{{n}}}") }
}

/// Value `v` of a choice as a condition writes it: in quotes when it has spaces or signs.
pub fn written_text(v: &str) -> String {
    if plain_word(v) { v.to_string() } else { format!("\"{v}\"") }
}

/// The condition of a layer (its terms, each `a|b`, `!a`) written as the condition of a
/// rule, with the names of the parameters (`Schutzart = IP55 and not USB`).
pub fn layer_condition(prj: &Project, key: &str, terms: &[String]) -> String {
    layer_condition_in(&names(prj, key), &known(prj, key), terms)
}

/// The keys of the parameters of family `key` (with those it builds on): names its
/// devices always have a value for.
fn known(prj: &Project, key: &str) -> std::collections::BTreeSet<String> {
    params::of_family(prj, key).list.into_iter().map(|p| p.key).collect()
}

/// A key of an older condition the family does not know (a value of a family built on it,
/// `ip55` of the sockets): such a key was no where a device lacks it, a name a rule does not
/// know is a text, which is yes. Written compared with 0, it stays no there.
fn unknown_key(names: &std::collections::BTreeMap<String, String>, known: &std::collections::BTreeSet<String>, k: &str) -> bool {
    !names.contains_key(k)
        && !known.contains(k)
        && !openecraft_parts::expr::COUNT_WORDS.contains(&k.to_lowercase().as_str())
        && !k.is_empty()
        && k.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && k.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// [`layer_condition`] with the names of the values `names` (those of a drawing's rules) and
/// the keys of the parameters `known`.
fn layer_condition_in(names: &std::collections::BTreeMap<String, String>, known: &std::collections::BTreeSet<String>, terms: &[String]) -> String {
    let words = logic_words();
    terms
        .iter()
        .map(|t| {
            let one = |x: &str| {
                let x = x.trim();
                let (not, k) = x.strip_prefix('!').map_or((false, x), |k| (true, k));
                if unknown_key(names, known, k) {
                    return format!("{k} {} 0", if not { "==" } else { "!=" });
                }
                let n = names.get(k).map(|n| match n.split_once('=') { Some((p, v)) => format!("{} == {}", written_name(p), written_text(v)), None => written_name(n) }).unwrap_or_else(|| k.to_string());
                if not { format!("{} ({n})", words.2) } else { n }
            };
            let alts: Vec<String> = t.split('|').map(one).collect();
            if alts.len() > 1 { format!("({})", alts.join(&format!(" {} ", words.1))) } else { alts.join("") }
        })
        .collect::<Vec<_>>()
        .join(&format!(" {} ", words.0))
}

/// The layers of Advanced read as rules (review R48, Mock x08: switched to Expert nothing
/// is lost): the condition of a body as a rule on `visible`, a change of a body by a value
/// as rules on its fields; as `Listed` with kind `layer`, not stored.
pub fn from_layers(prj: &Project, key: &str) -> Vec<(Target, Rule)> {
    let mut out = Vec::new();
    let when = |terms: &[String]| layer_condition(prj, key, terms);
    for (i, b) in bodies_of(prj, key).iter().enumerate() {
        if !b.when.is_empty() {
            out.push((Target::Body(i), Rule::new(rules::VISIBLE, &when(&b.when), "ja")));
        }
        for c in &b.changes {
            let w = when(&c.when);
            if let Some(col) = c.color {
                out.push((Target::Body(i), Rule::new(rules::COLOR, &w, &rules::color_text(col))));
            }
            if let Some(at) = c.at {
                out.push((Target::Body(i), Rule::new(rules::AT, &w, &format!("{}; {}; {}", at[0], at[1], at[2]))));
            }
            if let Some(s) = c.size {
                out.push((Target::Body(i), Rule::new(rules::SIZE, &w, &format!("{}; {}; {}", s[0], s[1], s[2]))));
            }
        }
    }
    for (i, c) in connections_of(prj, key).iter().enumerate() {
        if !c.when.is_empty() {
            out.push((Target::Connection(i), Rule::new(rules::VISIBLE, &when(&c.when), "ja")));
        }
        for m in &c.moved {
            out.push((Target::Connection(i), Rule::new(rules::AT, &when(&m.when), &format!("{}; {}; {}", m.at[0], m.at[1], m.at[2]))));
        }
    }
    out
}

/// The conditions and changes by a value of family `key` made rules (review R48 B, the
/// stored form, S10): of its bodies, connections and zero point ([`family_to_rules`]) and the
/// layers of its drawings. Gives how many rules were made.
pub fn convert_layers(prj: &mut Project, key: &str) -> Result<usize, String> {
    let mut made = 0;
    // Inherited bodies too (they become the family's own).
    let mut list = bodies_of(prj, key);
    for b in list.iter_mut() {
        made += b.to_rules(prj, key);
    }
    if made > 0 {
        super::set_bodies(prj, key, list)?;
    }
    drawings::own(prj, key)?;
    if let Some(i) = prj.property_db.families.iter().position(|f| f.key == key) {
        made += family_to_rules(prj, i);
    }
    for d in Drawing::ALL {
        made += drawing_to_rules(prj, key, d)?;
    }
    Ok(made)
}

/// The own bodies, connections and zero point of family `i` of `prj` with their conditions
/// and changes by a value made rules ([`Layered::to_rules`]; S10: the stored form, done once
/// when a project or library is opened). Gives how many rules were made.
pub fn family_to_rules(prj: &mut Project, i: usize) -> usize {
    let Some(f) = prj.property_db.families.get(i) else { return 0 };
    let key = f.key.clone();
    let mut f = f.clone();
    let mut made = 0;
    for b in f.bodies.iter_mut().flatten().chain(f.body_overrides.iter_mut()) {
        made += b.to_rules(prj, &key);
    }
    for c in f.connections.iter_mut() {
        made += c.to_rules(prj, &key);
    }
    if !f.zero_at.is_empty() {
        // The rules of the nearest base family with some hold until it has its own: taken
        // over first, so that its own do not hide them.
        let rules = if f.zero_rules.is_empty() { of(prj, &key, &Target::Zero) } else { f.zero_rules.clone() };
        let mut zero = ZeroPoint { places: std::mem::take(&mut f.zero_at), rules };
        let n = zero.to_rules(prj, &key);
        f.zero_at = zero.places;
        if n > 0 {
            f.zero_rules = zero.rules;
            made += n;
        }
    }
    if made > 0 {
        prj.property_db.families[i] = f;
    }
    made
}

/// What of a family has conditions and changes by a value that Advanced shows as layers
/// (B3.5, S10): a body, a connection, the zero point. The rules are the one stored form; a
/// layer is a view of the rules with one condition of values. One mechanism for all of them:
/// [`view`] shows it, [`stored`] writes a view back.
pub trait Layered: Clone + PartialEq {
    /// Its conditions and changes by a value made rules (a condition that cannot be read
    /// stays); how many rules were made.
    fn to_rules(&mut self, prj: &Project, key: &str) -> usize;
    /// Its rules with one condition of values made its conditions and changes again; how
    /// many rules.
    fn to_layers(&mut self, prj: &Project, key: &str) -> usize;
}

/// `x` as Advanced shows it ([`Layered::to_layers`]); nothing is stored.
pub fn view<T: Layered>(prj: &Project, key: &str, x: &T) -> T {
    let mut x = x.clone();
    x.to_layers(prj, key);
    x
}

/// The rules on target `t` of family `key` Advanced cannot show as layers: those left in
/// [`view`] (bodies, connections, the zero point), all of a group or a drawn element.
pub fn left_in_view(prj: &Project, key: &str, t: &Target) -> Vec<Rule> {
    match t {
        Target::Body(i) => bodies_of(prj, key).get(*i).map(|b| view(prj, key, b).rules).unwrap_or_default(),
        Target::Connection(i) => connections_of(prj, key).get(*i).map(|c| view(prj, key, c).rules).unwrap_or_default(),
        Target::Zero => view(prj, key, &ZeroPoint { places: Vec::new(), rules: of(prj, key, t) }).rules,
        _ => of(prj, key, t),
    }
}

/// [`view`] of each of `list`.
pub fn views<T: Layered>(prj: &Project, key: &str, list: &[T]) -> Vec<T> {
    list.iter().map(|x| view(prj, key, x)).collect()
}

/// What is stored for `view` (as [`view`] shows it) whose stored form was `stored`: `stored`
/// itself while the view is not changed (nothing moves between the rules, inheritance and
/// overrides do not grow), else the view with its conditions and changes made rules.
pub fn stored<T: Layered>(prj: &Project, key: &str, view_of: &T, stored: Option<&T>) -> T {
    if let Some(s) = stored.filter(|s| *s == view_of || view(prj, key, *s) == *view_of) {
        return s.clone();
    }
    let mut x = view_of.clone();
    x.to_rules(prj, key);
    x
}

/// The bodies of family `key` as Advanced shows them ([`view`]); the commands change them so
/// and `set_bodies` stores them with rules again.
pub fn bodies_view(prj: &Project, key: &str) -> Vec<openecraft_parts::bodies::Body> {
    views(prj, key, &bodies_of(prj, key))
}

/// The connections of family `key` as Advanced shows them ([`view`]).
pub fn connections_view(prj: &Project, key: &str) -> Vec<crate::model::families::Connection> {
    views(prj, key, &connections_of(prj, key))
}

/// Whether the older form of setting `field` can be made rules beside `list`: the older form
/// is the base the rules on the setting override, so it moves only where there are none yet
/// (else the most exact rule would win over a rule that overrode it before).
fn free(list: &[Rule], field: &str) -> bool {
    !list.iter().any(|r| r.field == field)
}

/// A condition `when` made rules on `visible` at the front of `list` (hidden by default,
/// shown when it holds); stays where it cannot be read or rules on `visible` override it.
/// How many rules.
fn condition_to_rules(prj: &Project, key: &str, when: &mut Vec<String>, list: &mut Vec<Rule>) -> usize {
    let w = layer_condition(prj, key, when);
    if when.is_empty() || openecraft_parts::expr::parse(&w).is_err() || !free(list, rules::VISIBLE) {
        return 0;
    }
    list.insert(0, Rule::new(rules::VISIBLE, "", "nein"));
    list.insert(1, Rule::new(rules::VISIBLE, &w, "ja"));
    when.clear();
    2
}

/// The rules on `visible` of `list` that show it with one condition of values made condition
/// `when` (empty before) again. How many rules.
fn rules_to_condition(prj: &Project, key: &str, when: &mut Vec<String>, list: &mut Vec<Rule>) -> usize {
    if !when.is_empty() {
        return 0;
    }
    let Some((k, idx)) = visible_layer(prj, key, list) else { return 0 };
    *when = k;
    *list = list.iter().enumerate().filter(|(i, _)| !idx.contains(i)).map(|(_, r)| r.clone()).collect();
    2
}

/// Places with a condition of values (`moved` of a connection, `zero_at` of the zero point)
/// made rules on `at` at the end of `list`; those that cannot be read are given back, all of
/// them where rules on `at` override them.
fn points_to_rules<P>(prj: &Project, key: &str, points: Vec<P>, of: impl Fn(&P) -> (&[String], [f32; 3]), list: &mut Vec<Rule>) -> (Vec<P>, usize) {
    if !free(list, rules::AT) {
        return (points, 0);
    }
    let mut kept = Vec::new();
    let mut made = 0;
    for p in points {
        let (when, at) = of(&p);
        let w = layer_condition(prj, key, when);
        if openecraft_parts::expr::parse(&w).is_err() {
            kept.push(p);
            continue;
        }
        list.push(Rule::new(rules::AT, &w, &format!("{}; {}; {}", at[0], at[1], at[2])));
        made += 1;
    }
    (kept, made)
}

/// The rules on `at` of `list` with one condition of values made places with that condition
/// (the other way of [`points_to_rules`]): the condition's terms and the place, in the order
/// of the rules; the first rule of a condition only.
fn rules_to_points(prj: &Project, key: &str, list: &mut Vec<Rule>) -> Vec<(Vec<String>, [f32; 3])> {
    let mut out: Vec<(Vec<String>, [f32; 3])> = Vec::new();
    let mut keep = Vec::new();
    for r in std::mem::take(list) {
        let point = (r.field == rules::AT && !r.when.trim().is_empty()).then(|| Some((layer_terms(prj, key, &r.when)?, three(&r.value)?))).flatten();
        match point {
            Some((k, at)) if !out.iter().any(|(x, _)| *x == k) => out.push((k, at)),
            _ => keep.push(r),
        }
    }
    *list = keep;
    out
}

impl Layered for openecraft_parts::bodies::Body {
    /// Its condition as rules on `visible` (a body in a group keeps its condition: the
    /// group's holds with it), each change by a value as rules on its colour, place and size
    /// (one of its shape, which no rule says, stays a change).
    fn to_rules(&mut self, prj: &Project, key: &str) -> usize {
        let readable = |w: &str| openecraft_parts::expr::parse(w).is_ok();
        let mut made = 0;
        if self.group.is_empty() {
            made += condition_to_rules(prj, key, &mut self.when, &mut self.rules);
        }
        let before = self.rules.clone();
        let overridden = |c: &openecraft_parts::bodies::BodyChange| (c.color.is_some() && !free(&before, rules::COLOR)) || (c.at.is_some() && !free(&before, rules::AT)) || (c.size.is_some() && !free(&before, rules::SIZE));
        let (kept, moved): (Vec<_>, Vec<_>) = std::mem::take(&mut self.changes).into_iter().partition(|c| !readable(&layer_condition(prj, key, &c.when)) || overridden(c) || c.shape.is_some());
        self.changes = kept;
        for c in moved {
            let w = layer_condition(prj, key, &c.when);
            if let Some(col) = c.color {
                self.rules.push(Rule::new(rules::COLOR, &w, &rules::color_text(col)));
                made += 1;
            }
            if let Some(at) = c.at {
                self.rules.push(Rule::new(rules::AT, &w, &format!("{}; {}; {}", at[0], at[1], at[2])));
                made += 1;
            }
            if let Some(s) = c.size {
                self.rules.push(Rule::new(rules::SIZE, &w, &format!("{}; {}; {}", s[0], s[1], s[2])));
                made += 1;
            }
        }
        made
    }

    fn to_layers(&mut self, prj: &Project, key: &str) -> usize {
        let mut made = 0;
        if self.group.is_empty() {
            made += rules_to_condition(prj, key, &mut self.when, &mut self.rules);
        }
        let mut keep = Vec::new();
        for r in std::mem::take(&mut self.rules) {
            let k = (!r.when.trim().is_empty()).then(|| layer_terms(prj, key, &r.when)).flatten();
            let field = r.field.as_str();
            let ok = match (&k, field) {
                (Some(_), rules::COLOR) => rules::color(&r.value).is_some(),
                (Some(_), rules::AT | rules::SIZE) => three(&r.value).is_some(),
                _ => false,
            };
            if !ok {
                keep.push(r);
                continue;
            }
            let k = k.unwrap_or_default();
            let i = match self.changes.iter().position(|c| c.when == k) {
                Some(i) => i,
                None => {
                    self.changes.push(openecraft_parts::bodies::BodyChange { when: k.clone(), ..Default::default() });
                    self.changes.len() - 1
                }
            };
            let c = &mut self.changes[i];
            match field {
                rules::COLOR => c.color = rules::color(&r.value),
                rules::AT => c.at = three(&r.value),
                _ => c.size = three(&r.value),
            }
            made += 1;
        }
        self.rules = keep;
        made
    }
}

impl Layered for crate::model::families::Connection {
    /// Its condition as rules on `visible`, each place with a value as a rule on `at`.
    fn to_rules(&mut self, prj: &Project, key: &str) -> usize {
        let mut made = condition_to_rules(prj, key, &mut self.when, &mut self.rules);
        let (kept, n) = points_to_rules(prj, key, std::mem::take(&mut self.moved), |m| (&m.when, m.at), &mut self.rules);
        self.moved = kept;
        made += n;
        made
    }

    fn to_layers(&mut self, prj: &Project, key: &str) -> usize {
        let mut made = rules_to_condition(prj, key, &mut self.when, &mut self.rules);
        for (when, at) in rules_to_points(prj, key, &mut self.rules) {
            if !self.moved.iter().any(|m| m.when == when) {
                self.moved.push(crate::model::families::PointAt { when, at });
            }
            made += 1;
        }
        made
    }
}

/// The zero point of a family with what changes it (review R50.13, concept v2 0.7): its
/// places for values (`zero_at`) and its rules (`zero_rules`), its base place aside.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ZeroPoint {
    pub places: Vec<crate::model::families::ZeroAt>,
    pub rules: Vec<Rule>,
}

impl Layered for ZeroPoint {
    /// Each place for a value as a rule on `at`.
    fn to_rules(&mut self, prj: &Project, key: &str) -> usize {
        let (kept, made) = points_to_rules(prj, key, std::mem::take(&mut self.places), |z| (&z.when, z.zero), &mut self.rules);
        self.places = kept;
        made
    }

    fn to_layers(&mut self, prj: &Project, key: &str) -> usize {
        let mut made = 0;
        for (when, zero) in rules_to_points(prj, key, &mut self.rules) {
            if !self.places.iter().any(|z| z.when == when) {
                self.places.push(crate::model::families::ZeroAt { when, zero });
            }
            made += 1;
        }
        made
    }
}

/// The terms of the layer condition rule condition `w` is (review R51.18): each term one
/// value, `!value` or values joined by „or“, the terms joined by „and“, as
/// [`layer_condition`] writes them (or written otherwise to the same); `None` for any other
/// condition.
pub fn layer_terms(prj: &Project, key: &str, w: &str) -> Option<Vec<String>> {
    terms_of(prj, key, w, false)
}

/// [`layer_terms`]; with `counts` also the terms "from n pieces on" (`count>=n`, O30), which a
/// condition of a body keeps.
fn terms_of(prj: &Project, key: &str, w: &str, counts: bool) -> Option<Vec<String>> {
    use openecraft_parts::expr::{parse, Cmp, Expr};
    let e = parse(w.trim()).ok()?;
    let mut names = names(prj, key);
    let keys: Vec<String> = names.keys().cloned().collect();
    // Keys written compared with 0 (`unknown_key`, a rule of a base family that does not
    // know them): read back so, whether the family knows them or not.
    let raw = std::cell::RefCell::new(Vec::new());
    let seen = |x: &str| parse(x).ok().map(|e| format!("{e:?}"));
    let atom = |e: &Expr| -> Option<String> {
        let want = format!("{e:?}");
        keys.iter().find(|k| seen(&layer_condition(prj, key, std::slice::from_ref(*k))).as_deref() == Some(want.as_str())).cloned().or_else(|| match e {
            Expr::Name(n) if !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-') => Some(n.clone()),
            // A key the family does not know (`unknown_key`).
            Expr::Cmp(a, Cmp::Ne, b) if matches!(**b, Expr::Num(z) if z == 0.0) => match &**a {
                Expr::Name(n) => {
                    raw.borrow_mut().push(n.clone());
                    Some(n.clone())
                }
                _ => None,
            },
            Expr::Cmp(a, op @ (Cmp::Ge | Cmp::Gt), b) if counts => match (&**a, &**b) {
                (Expr::Name(n), Expr::Num(z)) if n == super::COUNT_PARAMETER && z.fract() == 0.0 && *z >= 1.0 => Some(format!("{n}{}{z}", if *op == Cmp::Ge { ">=" } else { ">" })),
                _ => None,
            },
            _ => None,
        })
    };
    fn ors(e: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::Or(a, b) => {
                ors(a, out);
                ors(b, out);
            }
            _ => out.push(e.clone()),
        }
    }
    fn ands(e: &Expr, out: &mut Vec<Expr>) {
        match e {
            Expr::And(a, b) => {
                ands(a, out);
                ands(b, out);
            }
            _ => out.push(e.clone()),
        }
    }
    let mut parts = Vec::new();
    ands(&e, &mut parts);
    let mut terms = Vec::new();
    for p in parts {
        let term = match &p {
            Expr::Not(x) => format!("!{}", atom(x)?),
            Expr::Cmp(a, Cmp::Eq, b) if matches!(**b, Expr::Num(z) if z == 0.0) && matches!(**a, Expr::Name(_)) => format!("!{}", atom(&Expr::Cmp(a.clone(), Cmp::Ne, b.clone()))?),
            _ => {
                let mut alts = Vec::new();
                ors(&p, &mut alts);
                alts.iter().map(atom).collect::<Option<Vec<_>>>()?.join("|")
            }
        };
        terms.push(term);
    }
    // Written back it must be the same condition.
    let mut known = known(prj, key);
    for n in raw.borrow().iter() {
        names.remove(n);
        known.remove(n);
    }
    (seen(&layer_condition_in(&names, &known, &terms)) == Some(format!("{e:?}"))).then_some(terms)
}

/// The key of the one layer of a value whose condition rule condition `w` is.
pub fn layer_of_condition(prj: &Project, key: &str, w: &str) -> Option<String> {
    match layer_terms(prj, key, w)?.as_slice() {
        [k] if !k.starts_with('!') && !k.contains('|') => Some(k.clone()),
        _ => None,
    }
}

fn three(v: &str) -> Option<[f32; 3]> {
    let p: Vec<f32> = v.split(';').filter_map(|x| x.trim().replace(',', ".").parse().ok()).collect();
    (p.len() == 3).then(|| [p[0], p[1], p[2]])
}

/// The visible rules of a target as one layer (`Some(key)`): hidden by default, shown with
/// one value; the indexes of the two rules.
fn visible_layer(prj: &Project, key: &str, list: &[Rule]) -> Option<(Vec<String>, [usize; 2])> {
    let vis: Vec<usize> = (0..list.len()).filter(|&i| list[i].field == rules::VISIBLE).collect();
    let [a, b] = vis[..] else { return None };
    let (base, cond) = if list[a].when.trim().is_empty() { (a, b) } else { (b, a) };
    let yes = |r: &Rule| openecraft_parts::expr::holds(&r.value, &Values::new());
    (list[base].when.trim().is_empty() && !yes(&list[base]) && yes(&list[cond]))
        .then(|| terms_of(prj, key, &list[cond].when, true).map(|k| (k, [base, cond])))
        .flatten()
}

/// The rules of family `key` with one condition on one value made layers again (review
/// R51.17–R51.19, the other way of [`convert_layers`]; the hint which rules stay rules when
/// the level goes down reads it on a copy): bodies, connections and the zero point
/// ([`Layered::to_layers`]), the elements of the common graphics of the drawings shown or
/// hidden by one value. Other rules stay (read only in Advanced). Gives how many rules
/// became layers.
pub fn rules_to_layers(prj: &mut Project, key: &str) -> Result<usize, String> {
    let mut made = 0;
    let mut list = bodies_of(prj, key);
    for b in list.iter_mut() {
        made += b.to_layers(prj, key);
    }
    if made > 0 {
        // Stored as layers on purpose (the other way of `convert_layers`), not through
        // `set_bodies`, which keeps the rules.
        let mut f = super::get(prj, key).cloned().ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
        super::place_bodies(prj, &mut f, list);
        let own = drawings::own(prj, key)?;
        own.bodies = f.bodies;
        own.body_overrides = f.body_overrides;
    }
    let mut list = super::own_connection_list(prj, key);
    let n: usize = list.iter_mut().map(|c| c.to_layers(prj, key)).sum();
    if n > 0 {
        drawings::own(prj, key)?.connections = list;
        made += n;
    }
    let mut zero = super::zero_point(prj, key);
    let n = zero.to_layers(prj, key);
    if n > 0 {
        let f = drawings::own(prj, key)?;
        f.zero_at = zero.places;
        f.zero_rules = zero.rules;
        made += n;
    }
    for d in Drawing::ALL {
        let sym = drawings::own_drawing(prj, key, d);
        if !sym.is_empty() {
            made += put_drawing(prj, key, &sym, |prj, u| u.to_layers(prj, key))?;
        }
    }
    Ok(made)
}

/// Drawing `d` of family `key` with the layers of its values made rules ([`Layered::to_rules`]):
/// made the family's own first (in sync with its values) when there is something to make
/// rules. Gives how many rules were made.
fn drawing_to_rules(prj: &mut Project, key: &str, d: Drawing) -> Result<usize, String> {
    let Some(u) = drawings::stored(prj, &drawings::drawing_of(prj, key, d)) else { return Ok(0) };
    if u.clone().to_rules(prj, key) == 0 {
        return Ok(0);
    }
    let sym = drawings::ensure(prj, key, d, &|_, _| None)?;
    put_drawing(prj, key, &sym, |prj, u| u.to_rules(prj, key))
}

/// The own drawing `sym` of family `key` changed by `change` (on a copy, stored when it made
/// something); how many.
fn put_drawing(prj: &mut Project, key: &str, sym: &str, change: impl FnOnce(&Project, &mut crate::model::symlib::UserSymbol) -> usize) -> Result<usize, String> {
    let Some(mut u) = drawings::stored(prj, sym).cloned() else { return Ok(0) };
    let n = change(prj, &mut u);
    if n > 0 {
        let x = prj.symbols.iter_mut().find(|x| x.key == sym).ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
        *x = u;
    }
    Ok(n)
}

/// The own drawings of family `i` of `prj` with the layers of their values made rules (S10:
/// the stored form, done once when a project or library is opened, like
/// [`family_to_rules`]). Gives how many rules were made.
pub fn drawings_of_family_to_rules(prj: &mut Project, i: usize) -> usize {
    let Some(f) = prj.property_db.families.get(i).filter(|f| !f.builtin) else { return 0 };
    let key = f.key.clone();
    let mut made = 0;
    for d in Drawing::ALL {
        let sym = drawings::own_drawing(prj, &key, d);
        if !sym.is_empty() {
            made += put_drawing(prj, &key, &sym, |prj, u| u.to_rules(prj, &key)).unwrap_or(0);
        }
    }
    made
}

/// Drawing `d` of family `key` as Advanced shows it ([`view`]): the drawing the family draws
/// with, the layers of its values following them.
pub fn drawing_view(prj: &Project, key: &str, d: Drawing) -> Option<crate::model::symlib::UserSymbol> {
    drawings::stored(prj, &drawings::drawing_of(prj, key, d)).map(|u| view(prj, key, u))
}

impl Layered for crate::model::symlib::UserSymbol {
    /// The elements of a layer of a value moved to the common graphics (or to the layer of
    /// the base form repeated as it is) with rules on `visible` (hidden by default, shown
    /// when it holds), what a layer hides with a rule hiding it when it holds; a layer left
    /// empty goes (review R50.2, A-R49.10). What a layer changes otherwise stays a layer; so
    /// does an element or a hidden element with rules on `visible` of its own (`free`).
    fn to_rules(&mut self, prj: &Project, key: &str) -> usize {
        drawing_rules(prj, key, self)
    }

    /// The elements of the common graphics shown with one value by their rules moved to the
    /// layer of that value, what a rule hides with one value hidden by its layer; the layers
    /// follow the values of the family (`drawings::sync_symbol_layers`).
    fn to_layers(&mut self, prj: &Project, key: &str) -> usize {
        drawings::sync_symbol_layers(prj, key, self);
        drawing_layers(prj, key, self)
    }
}

/// [`Layered::to_layers`] of a drawing, its layers in sync.
fn drawing_layers(prj: &Project, key: &str, u: &mut crate::model::symlib::UserSymbol) -> usize {
    // Elements of the common graphics with their rules.
    let mut moves: Vec<(usize, String)> = Vec::new();
    let mut hides: Vec<(Element, String, usize)> = Vec::new();
    let mut seen: Vec<Element> = Vec::new();
    for r in &u.rules.list {
        let e = &r.element;
        if seen.iter().any(|x| x.same(e)) {
            continue;
        }
        seen.push(e.clone());
        let mine: Vec<(usize, Rule)> = u.rules.list.iter().enumerate().filter(|(_, r)| r.element.same(e)).map(|(i, r)| (i, r.rule.clone())).collect();
        let only: Vec<Rule> = mine.iter().map(|(_, r)| r.clone()).collect();
        if e.layer.is_empty() && only.len() == 2 && e.index < u.prims.len() {
            if let Some((k, _)) = visible_layer(prj, key, &only) {
                if let [k] = k.as_slice() {
                    if !k.starts_with('!') && !k.contains('|') && value_layer(u, k).is_some() {
                        moves.push((e.index, k.clone()));
                        continue;
                    }
                }
            }
        }
        for (i, r) in &mine {
            if r.field == rules::VISIBLE && !r.when.trim().is_empty() && !openecraft_parts::expr::holds(&r.value, &Values::new()) && only.iter().filter(|x| x.field == rules::VISIBLE).count() == 1 {
                if let Some(k) = layer_of_condition(prj, key, &r.when).filter(|k| value_layer(u, k).is_some()) {
                    hides.push((e.clone(), k, *i));
                }
            }
        }
    }
    let made = moves.len() * 2 + hides.len();
    // Hides in the order of their rules; the rules taken away from the last on.
    hides.sort_by_key(|h| h.2);
    for (e, k, _) in &hides {
        if let Some(l) = value_layer(u, k) {
            u.layers[l].hides.push(e.clone());
        }
    }
    let mut gone: Vec<usize> = hides.iter().map(|h| h.2).collect();
    gone.sort_unstable();
    for i in gone.into_iter().rev() {
        u.rules.list.remove(i);
    }
    // Moved from the first element on, each to the end of its layer, so that a drawing made
    // rules and shown again is the same.
    moves.sort_by_key(|m| m.0);
    for (n, (index, k)) in moves.into_iter().enumerate() {
        let Ok(now) = drawings::move_in(u, &Element { layer: String::new(), id: String::new(), index: index - n }, &k) else { continue };
        u.rules.list.retain(|r| !(r.element.same(&now) && r.rule.field == rules::VISIBLE));
    }
    // Without rules no names of values for them (as `drawings::sync` keeps it).
    if made > 0 && u.rules.list.is_empty() {
        u.rules.names.clear();
    }
    made
}

/// The layer of value `k` (for every variant) of drawing `u`.
fn value_layer(u: &crate::model::symlib::UserSymbol, k: &str) -> Option<usize> {
    u.layers.iter().position(|l| l.role == crate::symbols::LayerRole::Option && l.key == k && l.variant.is_empty())
}

/// The condition of layer `l` of a drawing of family `key` as a rule's (`None`: a layer that
/// stays – of a variant, of the number, drawn instead of another or repeated otherwise
/// than the place it would go to).
fn drawing_condition(names: &std::collections::BTreeMap<String, String>, known: &std::collections::BTreeSet<String>, l: &crate::symbols::SymbolLayer) -> Option<String> {
    use crate::symbols::layers as lay;
    if drawings::is_count_layer(l) || lay::base_like(l) || l.group || l.replaces || l.origin.is_some() || l.role != crate::symbols::LayerRole::Option || !l.variant.is_empty() {
        return None;
    }
    // A condition of its own is the one it is drawn under (`symbols::layers::condition`).
    let terms = if l.key.starts_with(lay::WHEN_LAYER) || !l.when.is_empty() { lay::shown_condition(&l.when) } else { vec![l.key.clone()] };
    let w = layer_condition_in(names, known, &terms);
    (!terms.is_empty() && openecraft_parts::expr::parse(&w).is_ok()).then_some(w)
}

/// [`Layered::to_rules`] of a drawing.
fn drawing_rules(prj: &Project, key: &str, u: &mut crate::model::symlib::UserSymbol) -> usize {
    use crate::symbols::layers as lay;
    // The names the rules of the drawing read; those it has kept (its conditions read them).
    let mut names = names(prj, key);
    names.extend(u.rules.names.iter().map(|(k, n)| (k.clone(), n.clone())));
    let known = known(prj, key);
    // A layer stays as it is where rules point at it (`free`): rules of their own on its
    // elements (they do not apply to the elements of the layers of values and would, moved,
    // change them) or on `visible` of what it hides.
    let free = |l: &crate::symbols::SymbolLayer| {
        let on = |e: &Element, visible: bool| u.rules.list.iter().any(|r| r.element.same(e) && (!visible || r.rule.field == rules::VISIBLE));
        !(0..l.prims.len()).any(|j| on(&Element { layer: l.key.clone(), id: String::new(), index: j }, false)) && !l.hides.iter().any(|h| on(h, true))
    };
    // The elements made rules are drawn with the common graphics, before every layer: a
    // layer is made rules only where each layer with elements before it is too, so that the
    // drawing keeps its order.
    let mut plan: Vec<(usize, String)> = Vec::new();
    for (i, l) in u.layers.iter().enumerate() {
        let repeat = lay::repeat_of(l);
        let placed = repeat.0 == lay::Repeat::Once || l.prims.is_empty() || u.layers.iter().any(|x| lay::base_like(x) && lay::repeat_of(x) == repeat);
        let w = (!l.prims.is_empty() || !l.hides.is_empty()).then(|| drawing_condition(&names, &known, l).filter(|_| free(l) && placed)).flatten();
        match w {
            Some(w) => plan.push((i, w)),
            None if !l.prims.is_empty() => break,
            None => {}
        }
    }
    if plan.is_empty() {
        return 0;
    }
    let mut made = 0;
    let mut renamed: Vec<(Element, Element)> = Vec::new();
    let mut added: Vec<ElementRule> = Vec::new();
    for (i, w) in &plan {
        let repeat = lay::repeat_of(&u.layers[*i]);
        // Where its elements go: the common graphics, or the layer of the base form that is
        // repeated as it is.
        let to = if repeat.0 == lay::Repeat::Once { Some(None) } else { u.layers.iter().position(|x| lay::base_like(x) && lay::repeat_of(x) == repeat).map(Some) };
        if let Some(to) = to {
            let l = &mut u.layers[*i];
            let from_key = l.key.clone();
            let prims = std::mem::take(&mut l.prims);
            let ids = std::mem::take(&mut l.ids);
            for (j, q) in prims.into_iter().enumerate() {
                let id = ids.get(j).cloned().unwrap_or_default();
                let from = Element { layer: from_key.clone(), id: id.clone(), index: j };
                let (layer, index) = match to {
                    None => {
                        u.prims.push(q);
                        u.ids.push(id.clone());
                        (String::new(), u.prims.len() - 1)
                    }
                    Some(t) => {
                        let target = &mut u.layers[t];
                        target.prims.push(q);
                        target.ids.push(id.clone());
                        (target.key.clone(), target.prims.len() - 1)
                    }
                };
                let e = Element { layer, id: id.clone(), index };
                renamed.push((from, e.clone()));
                added.push(ElementRule { element: e.clone(), rule: Rule::new(rules::VISIBLE, "", "nein") });
                added.push(ElementRule { element: e, rule: Rule::new(rules::VISIBLE, w, "ja") });
                made += 2;
            }
        }
        let l = &mut u.layers[*i];
        for h in std::mem::take(&mut l.hides) {
            added.push(ElementRule { element: h, rule: Rule::new(rules::VISIBLE, w, "nein") });
            made += 1;
        }
    }
    u.rules.names = names;
    // Rules and what other layers point at follow the elements moved.
    for r in u.rules.list.iter_mut() {
        if let Some((_, to)) = renamed.iter().find(|(from, _)| from.same(&r.element)) {
            r.element = to.clone();
        }
    }
    for l in u.layers.iter_mut() {
        for h in l.hides.iter_mut().chain(l.changes.iter_mut().map(|c| &mut c.element)) {
            if let Some((_, to)) = renamed.iter().find(|(from, _)| from.same(h)) {
                *h = to.clone();
            }
        }
    }
    u.rules.list.extend(added);
    u.layers.retain(|l| !(l.prims.is_empty() && l.hides.is_empty() && l.changes.is_empty() && l.pins.is_empty() && drawing_condition_free(l)));
    made
}

/// Whether layer `l` is one [`drawing_rules`] empties and takes away (not a layer of a
/// variant, of the number or of the base form).
fn drawing_condition_free(l: &crate::symbols::SymbolLayer) -> bool {
    use crate::symbols::layers as lay;
    !drawings::is_count_layer(l) && !lay::base_like(l) && l.role == crate::symbols::LayerRole::Option && !l.group
}

/// A line of the overview of the conditions and rules of a family as program text (reviews
/// R48 M11 and B: everything with a condition, the 3D model, both drawings, the
/// connections, the number of pieces): under the heading of what it is on, the setting
/// and when; `rule` for a rule of Expert (else made by a layer or a value of Advanced), with
/// its hints.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ProgramLine {
    pub heading: String,
    pub text: String,
    pub rule: bool,
    pub hints: Vec<String>,
}

/// The setting `field` of a rule as a user reads it.
pub fn field_title(field: &str) -> String {
    let t = match field {
        rules::VISIBLE => openecraft_i18n::tr_const!("visible"),
        rules::COLOR => openecraft_i18n::tr_const!("colour"),
        rules::AT => openecraft_i18n::tr_const!("place"),
        rules::SIZE => openecraft_i18n::tr_const!("size"),
        rules::RAISE => openecraft_i18n::tr_const!("raised by"),
        rules::REPEAT => openecraft_i18n::tr_const!("repeated"),
        rules::TEXT => openecraft_i18n::tr_const!("text"),
        rules::LABEL => openecraft_i18n::tr_const!("label"),
        rules::SHIFT => openecraft_i18n::tr_const!("moved by"),
        rules::JOIN => openecraft_i18n::tr_const!("join"),
        rules::UNCUT => openecraft_i18n::tr_const!("not cut away"),
        rules::AXIS => openecraft_i18n::tr_const!("axis"),
        rules::MODE => openecraft_i18n::tr_const!("repeat"),
        rules::STEP => openecraft_i18n::tr_const!("step"),
        rules::PER_PIECE => openecraft_i18n::tr_const!("once per piece"),
        rules::POTENTIAL => openecraft_i18n::tr_const!("potential"),
        rules::DIRECTION => openecraft_i18n::tr_const!("direction"),
        rules::VOLTAGE => openecraft_i18n::tr_const!("voltage"),
        rules::SECTION => openecraft_i18n::tr_const!("cross-section"),
        rules::TERMINALS => openecraft_i18n::tr_const!("conductors per terminal"),
        _ => return field.to_string(),
    };
    openecraft_i18n::tr(t).to_string()
}

/// A condition of Advanced (`when` terms by key) as an expression with the names of the
/// values, in the words of the editor's language.
pub fn condition_words(prj: &Project, key: &str, terms: &[String]) -> String {
    let names = names(prj, key);
    let words = logic_names();
    let count = super::count_of(prj, key).map_or_else(|| openecraft_i18n::tr("Number").to_string(), |(n, _)| n);
    terms
        .iter()
        .map(|t| {
            let one = |x: &str| {
                let x = x.trim();
                let (not, k) = x.strip_prefix('!').map_or((false, x), |k| (true, k));
                let n = match k.strip_prefix("count") {
                    Some(rest) => {
                        let r = rest.trim();
                        let i = r.find(|c: char| c.is_ascii_digit()).unwrap_or(r.len());
                        format!("{count} {} {}", r[..i].trim(), &r[i..]).trim().to_string()
                    }
                    None => names.get(k).map(|n| match n.split_once('=') { Some((p, v)) => format!("{} = {}", super::translated(p), super::translated(v)), None => super::translated(n) }).unwrap_or_else(|| k.to_string()),
                };
                if not { format!("{} ({n})", words.2) } else { n }
            };
            let alts: Vec<String> = t.split('|').map(one).collect();
            if alts.len() > 1 { format!("({})", alts.join(&format!(" {} ", words.1))) } else { alts.join("") }
        })
        .collect::<Vec<_>>()
        .join(&format!(" {} ", words.0))
}

/// The overview of family `key` as program text ([`ProgramLine`]): the layers and values of
/// Advanced read as rules ([`from_layers`]), the elements of the drawings on layers of a
/// value, of the number or of a condition of their own, what values hide or change of them,
/// and the rules of Expert with their hints.
pub fn program(prj: &Project, key: &str) -> Vec<ProgramLine> {
    let dom = domain(prj, key);
    let names: Vec<(Target, String)> = targets(prj, key);
    let heading = |t: &Target| -> String {
        let name = names.iter().find(|(x, _)| x == t).map(|(_, n)| n.clone()).unwrap_or_default();
        match t {
            Target::Body(_) => tr_fmt!("Body {}", name),
            Target::Connection(_) => tr_fmt!("Connection point {}", name),
            Target::Group(_) => tr_fmt!("Group {}", name),
            Target::Element(d, _) => element_heading(*d, &name),
            Target::Zero | Target::LineStub(_) => name,
            Target::DrawingZero(d) => element_heading(*d, &name),
        }
    };
    let line = |field: &str, value: &str, when: &str| -> String {
        let when = if when.trim().is_empty() { openecraft_i18n::tr("always").to_string() } else { when.to_string() };
        if field == rules::VISIBLE && openecraft_parts::expr::holds(value, &Values::new()) {
            tr_fmt!("visible when {}", when)
        } else {
            tr_fmt!("{} = {} when {}", field_title(field), value, when)
        }
    };
    let mut out: Vec<ProgramLine> = Vec::new();
    for (t, r) in from_layers(prj, key) {
        out.push(ProgramLine { heading: heading(&t), text: line(&r.field, &r.value, &r.when), rule: false, hints: Vec::new() });
    }
    // The drawings: what is on a layer with a condition, what values hide or change.
    for d in Drawing::ALL {
        let Some(u) = drawings::stored(prj, &drawings::drawing_of(prj, key, d)) else { continue };
        let id_of = |layer: &str, i: usize| -> String {
            let ids = if layer.is_empty() { &u.ids } else { u.layers.iter().find(|l| l.key == layer).map_or(&u.ids, |l| &l.ids) };
            ids.get(i).cloned().unwrap_or_else(|| format!("{}", i + 1))
        };
        for l in &u.layers {
            let cond = if drawings::is_count_layer(l) {
                crate::symbols::layers::count_above(&l.key).map(|n| condition_words(prj, key, &[format!("count>{n}")]))
            } else if crate::symbols::layers::base_like(l) {
                None
            } else if l.key.starts_with(crate::symbols::layers::WHEN_LAYER) {
                Some(condition_words(prj, key, &crate::symbols::layers::shown_condition(&l.when)))
            } else if l.role == crate::symbols::LayerRole::Option {
                Some(condition_words(prj, key, std::slice::from_ref(&l.key)))
            } else {
                Some(condition_words(prj, key, &[format!("variant={}", l.key)]))
            };
            let Some(cond) = cond else { continue };
            for i in 0..l.prims.len() {
                out.push(ProgramLine { heading: element_heading(d, &id_of(&l.key, i)), text: tr_fmt!("visible when {}", cond), rule: false, hints: Vec::new() });
            }
            for h in &l.hides {
                out.push(ProgramLine { heading: element_heading(d, &id_of(&h.layer, h.index)), text: tr_fmt!("hidden when {}", cond), rule: false, hints: Vec::new() });
            }
            for c in &l.changes {
                out.push(ProgramLine { heading: element_heading(d, &id_of(&c.element.layer, c.element.index)), text: tr_fmt!("changed when {}", cond), rule: false, hints: Vec::new() });
            }
        }
    }
    // The rules of Expert, setting by setting, with their hints.
    for (t, _) in &names {
        let all = of(prj, key, t);
        for field in fields(t) {
            let list: Vec<&Rule> = all.iter().filter(|r| r.field == *field).collect();
            if list.is_empty() {
                continue;
            }
            let hints = rules::hints(&list, &dom);
            for (k, r) in list.iter().enumerate() {
                out.push(ProgramLine { heading: heading(t), text: line(&r.field, &r.value, &r.when), rule: true, hints: hints.iter().filter_map(|h| hint_text(h, k, &list)).collect() });
            }
        }
    }
    // Under each heading together, in the order the headings first come.
    let mut order: Vec<String> = Vec::new();
    for l in &out {
        if !order.contains(&l.heading) {
            order.push(l.heading.clone());
        }
    }
    let mut sorted = Vec::with_capacity(out.len());
    for h in order {
        sorted.extend(out.iter().filter(|l| l.heading == h).cloned());
    }
    sorted
}

/// The heading of element `id` of drawing `d` in the overview.
fn element_heading(d: Drawing, id: &str) -> String {
    match d {
        Drawing::Schematic => tr_fmt!("Schematic symbol, element {}", id),
        Drawing::Plan => tr_fmt!("Plan symbol, element {}", id),
    }
}

/// And, or and not as conditions are written (the expressions also read the words of
/// English, German and French, `openecraft_parts::expr`).
pub fn logic_words() -> (&'static str, &'static str, &'static str) {
    // Review R50.5: conditions are written as in C (`&&`, `||`, `!`); the words of the
    // languages are still read.
    ("&&", "||", "!")
}

/// The words of the logic in the editor's language, for conditions shown as a sentence or
/// as blocks.
pub fn logic_names() -> (&'static str, &'static str, &'static str) {
    match openecraft_i18n::lang().code() {
        "de" => ("und", "oder", "nicht"),
        "fr" => ("et", "ou", "non"),
        "es" => ("y", "o", "no"),
        _ => ("and", "or", "not"),
    }
}

/// Whether rule `r` can be shown as a layer of Advanced (review R48, F-R48.4): its condition
/// is one value of one parameter (`Schutzart = IP55`, `IP55`, `USB`); others are shown read
/// only there.
pub fn has_layer(r: &Rule, values: &Values) -> bool {
    let Ok(e) = openecraft_parts::expr::parse(&r.when) else { return false };
    use openecraft_parts::expr::{Cmp, Expr};
    fn one(e: &Expr) -> bool {
        match e {
            Expr::Name(_) => true,
            Expr::Cmp(a, Cmp::Eq, b) => matches!((&**a, &**b), (Expr::Name(_), Expr::Name(_) | Expr::Text(_))),
            _ => false,
        }
    }
    // „not value“ and the „none“ of a choice of at most one (not a and not b) are layers too.
    fn nots(e: &Expr) -> bool {
        match e {
            Expr::Not(x) => one(x),
            Expr::And(a, b) => nots(a) && nots(b),
            _ => false,
        }
    }
    (one(&e) || nots(&e)) && e.parameters(values).len() == 1
}

#[cfg(test)]
mod tests;
