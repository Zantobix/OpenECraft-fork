//! The rules of a device family (review R48, level Expert): every setting of a body, a
//! connection, a group of bodies and an element of a drawing can have rules "when
//! condition → value" (`openecraft_parts::rules`). Here: where they are, how they are set
//! and listed, the values their conditions read, the hints on them, and how the layers of
//! Advanced are read as rules.

use super::drawings::{self, Drawing};
use super::{body_values, bodies_of, body_groups, connections_of, params};
use crate::model::families::FamilyChoice;
use crate::model::Project;
use crate::symbols::layers::{Element, ElementRule};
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
}

/// The target of body `i` of the 3D model.
pub fn body_target(i: usize) -> Target {
    Target::Body(i)
}

impl Target {
    /// Whether a position of this target is shown from the zero point (all but the zero point).
    pub fn placed_from_zero(&self) -> bool {
        !matches!(self, Target::Zero)
    }
}

/// The settings a rule can be put on for each kind of target.
pub fn fields(t: &Target) -> &'static [&'static str] {
    match t {
        Target::Body(_) => &[rules::VISIBLE, rules::JOIN, rules::CUTS, rules::UNCUT, rules::COLOR, rules::SIZE, rules::AXIS, rules::AT, rules::RAISE, rules::MODE, rules::REPEAT, rules::STEP],
        Target::Connection(_) => &[rules::VISIBLE, rules::LABEL, rules::AT, rules::PER_PIECE, rules::STEP, rules::POTENTIAL, rules::DIRECTION, rules::VOLTAGE, rules::SECTION, rules::TERMINALS],
        Target::Group(_) => &[rules::VISIBLE],
        Target::Element(..) => &[rules::VISIBLE, rules::SHIFT, rules::SIZE, rules::COLOR, rules::TEXT],
        Target::Zero => &[rules::AT],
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
/// parameter.
pub fn names(prj: &Project, key: &str) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    for p in params::of_family(prj, key).list.into_iter().filter(|p| p.role == params::Role::Settable) {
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

/// The rules on target `t` of family `key`.
pub fn of(prj: &Project, key: &str, t: &Target) -> Vec<Rule> {
    match t {
        Target::Body(i) => bodies_of(prj, key).get(*i).map(|b| b.rules.clone()).unwrap_or_default(),
        Target::Connection(i) => connections_of(prj, key).get(*i).map(|c| c.rules.clone()).unwrap_or_default(),
        Target::Group(g) => body_groups(prj, key).into_iter().find(|(_, x)| &x.key == g).map(|(_, x)| x.rules.clone()).unwrap_or_default(),
        Target::Element(d, e) => drawings::stored(prj, &drawings::drawing_of(prj, key, *d)).map(|u| u.rules.of(e).into_iter().cloned().collect()).unwrap_or_default(),
        Target::Zero => super::lineage(prj, key).into_iter().find(|f| !f.zero_rules.is_empty()).map(|f| f.zero_rules.clone()).unwrap_or_default(),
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
    for d in Drawing::ALL {
        if let Some(u) = drawings::stored(prj, &drawings::drawing_of(prj, key, d)) {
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
    let names = names(prj, key);
    let words = logic_words();
    terms
        .iter()
        .map(|t| {
            let one = |x: &str| {
                let x = x.trim();
                let (not, k) = x.strip_prefix('!').map_or((false, x), |k| (true, k));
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

/// The conditions and changes of the bodies and connections of family `key` made rules
/// (review R48 B: switched from Advanced to Expert the layers become rules): the condition of
/// a body or connection as rules on `visible` (hidden by default, shown when it holds), each
/// change of a body by a value as rules on its colour, place and size; a body in a group keeps
/// its condition (the group's holds with it). Gives how many rules were made.
pub fn convert_layers(prj: &mut Project, key: &str) -> Result<usize, String> {
    let mut made = 0;
    let mut list = bodies_of(prj, key);
    for b in list.iter_mut() {
        made += body_to_rules(prj, key, b);
    }
    if made > 0 {
        super::set_bodies(prj, key, list)?;
    }
    made += convert_others(prj, key)?;
    Ok(made)
}

/// The condition and the changes by a value of body `b` of family `key` made rules (the
/// stored form, S10): its condition as rules on `visible` (hidden by default, shown when it
/// holds; a body in a group keeps its condition), each change by a value as rules on its
/// colour, place and size; a condition that cannot be read stays. Gives how many rules were
/// made.
pub fn body_to_rules(prj: &Project, key: &str, b: &mut openecraft_parts::bodies::Body) -> usize {
    let readable = |w: &str| openecraft_parts::expr::parse(w).is_ok();
    let mut made = 0;
    let w = layer_condition(prj, key, &b.when);
    if !b.when.is_empty() && b.group.is_empty() && readable(&w) {
        b.rules.insert(0, Rule::new(rules::VISIBLE, "", "nein"));
        b.rules.insert(1, Rule::new(rules::VISIBLE, &w, "ja"));
        b.when.clear();
        made += 2;
    }
    let (kept, moved): (Vec<_>, Vec<_>) = std::mem::take(&mut b.changes).into_iter().partition(|c| !readable(&layer_condition(prj, key, &c.when)));
    b.changes = kept;
    for c in moved {
        let w = layer_condition(prj, key, &c.when);
        if let Some(col) = c.color {
            b.rules.push(Rule::new(rules::COLOR, &w, &rules::color_text(col)));
            made += 1;
        }
        if let Some(at) = c.at {
            b.rules.push(Rule::new(rules::AT, &w, &format!("{}; {}; {}", at[0], at[1], at[2])));
            made += 1;
        }
        if let Some(s) = c.size {
            b.rules.push(Rule::new(rules::SIZE, &w, &format!("{}; {}; {}", s[0], s[1], s[2])));
            made += 1;
        }
    }
    made
}

/// Body `b` of family `key` as Advanced shows it (B3.5: the layer is a view of the rules):
/// rules on `visible` that show it with one condition of values as its condition, rules on
/// its colour, place and size with such a condition as its changes by the value; the other
/// rules stay rules. Nothing is stored; [`body_stored`] writes a view back.
pub fn body_view(prj: &Project, key: &str, b: &openecraft_parts::bodies::Body) -> openecraft_parts::bodies::Body {
    let mut b = b.clone();
    body_to_layers(prj, key, &mut b);
    b
}

/// The bodies of family `key` as Advanced shows them ([`body_view`]); the commands change
/// them so and `set_bodies` stores them with rules again.
pub fn bodies_view(prj: &Project, key: &str) -> Vec<openecraft_parts::bodies::Body> {
    bodies_of(prj, key).iter().map(|b| body_view(prj, key, b)).collect()
}

/// What is stored for body `view` (as [`body_view`] shows it) whose stored form was
/// `stored`: `stored` itself while the view is not changed (nothing moves between the
/// rules), else the view with its condition and changes made rules ([`body_to_rules`]).
pub fn body_stored(prj: &Project, key: &str, view: &openecraft_parts::bodies::Body, stored: Option<&openecraft_parts::bodies::Body>) -> openecraft_parts::bodies::Body {
    if let Some(s) = stored.filter(|s| *s == view || body_view(prj, key, s) == *view) {
        return s.clone();
    }
    let mut b = view.clone();
    body_to_rules(prj, key, &mut b);
    b
}

/// The rules of body `b` with one condition of values made its condition and changes (see
/// [`body_view`]); how many rules.
fn body_to_layers(prj: &Project, key: &str, b: &mut openecraft_parts::bodies::Body) -> usize {
    let mut made = 0;
    if b.group.is_empty() && b.when.is_empty() {
        if let Some((k, idx)) = visible_layer(prj, key, &b.rules) {
            b.when = k;
            b.rules = b.rules.iter().enumerate().filter(|(i, _)| !idx.contains(i)).map(|(_, r)| r.clone()).collect();
            made += 2;
        }
    }
    let mut keep = Vec::new();
    for r in std::mem::take(&mut b.rules) {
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
        let i = match b.changes.iter().position(|c| c.when == k) {
            Some(i) => i,
            None => {
                b.changes.push(openecraft_parts::bodies::BodyChange { when: k.clone(), ..Default::default() });
                b.changes.len() - 1
            }
        };
        let c = &mut b.changes[i];
        match field {
            rules::COLOR => c.color = rules::color(&r.value),
            rules::AT => c.at = three(&r.value),
            _ => c.size = three(&r.value),
        }
        made += 1;
    }
    b.rules = keep;
    made
}

/// [`convert_layers`] of what is not a body: connections, the zero point, the drawings (still
/// done when the level goes up to Expert, until they are views of their rules like the bodies;
/// S10).
pub fn convert_others(prj: &mut Project, key: &str) -> Result<usize, String> {
    let readable = |w: &str| openecraft_parts::expr::parse(w).is_ok();
    let mut made = 0;
    let conditions: Vec<(usize, String)> = connections_of(prj, key).iter().enumerate().filter(|(_, c)| !c.when.is_empty()).map(|(i, c)| (i, layer_condition(prj, key, &c.when))).filter(|(_, w)| readable(w)).collect();
    if !conditions.is_empty() {
        let own = super::own_connections(prj, key)?;
        for (i, w) in conditions {
            if let Some(c) = own.get_mut(i) {
                c.rules.insert(0, Rule::new(rules::VISIBLE, "", "nein"));
                c.rules.insert(1, Rule::new(rules::VISIBLE, &w, "ja"));
                c.when.clear();
                made += 2;
            }
        }
    }
    // The zero points of values (review R50.13): rules on the zero point.
    let zeros: Vec<(String, [f32; 3])> = super::lineage(prj, key).iter().flat_map(|f| f.zero_at.iter()).map(|z| (layer_condition(prj, key, &z.when), z.zero)).collect();
    if !zeros.is_empty() && zeros.iter().all(|(w, _)| readable(w)) {
        let base = of(prj, key, &Target::Zero);
        let f = drawings::own(prj, key)?;
        f.zero_rules = base;
        for (w, z) in zeros {
            f.zero_rules.push(Rule::new(rules::AT, &w, &format!("{}; {}; {}", z[0], z[1], z[2])));
            made += 1;
        }
        // Inherited ones are overridden by the rules, the own ones go.
        f.zero_at.clear();
    }
    for d in Drawing::ALL {
        made += convert_drawing(prj, key, d)?;
    }
    Ok(made)
}

/// The terms of the layer condition rule condition `w` is (review R51.18): each term one
/// value, `!value` or values joined by „or“, the terms joined by „and“, as
/// [`layer_condition`] writes them (or written otherwise to the same); `None` for any other
/// condition.
pub fn layer_terms(prj: &Project, key: &str, w: &str) -> Option<Vec<String>> {
    use openecraft_parts::expr::{parse, Expr};
    let e = parse(w.trim()).ok()?;
    let keys: Vec<String> = names(prj, key).into_keys().collect();
    let seen = |x: &str| parse(x).ok().map(|e| format!("{e:?}"));
    let atom = |e: &Expr| -> Option<String> {
        let want = format!("{e:?}");
        keys.iter().find(|k| seen(&layer_condition(prj, key, std::slice::from_ref(*k))).as_deref() == Some(want.as_str())).cloned().or_else(|| match e {
            Expr::Name(n) if !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-') => Some(n.clone()),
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
            _ => {
                let mut alts = Vec::new();
                ors(&p, &mut alts);
                alts.iter().map(atom).collect::<Option<Vec<_>>>()?.join("|")
            }
        };
        terms.push(term);
    }
    // Written back it must be the same condition.
    (seen(&layer_condition(prj, key, &terms)) == Some(format!("{e:?}"))).then_some(terms)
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
        .then(|| layer_terms(prj, key, &list[cond].when).map(|k| (k, [base, cond])))
        .flatten()
}

/// The rules of family `key` with one condition on one value made layers again (review
/// R51.17–R51.19, the other way of [`convert_layers`]: switched down to Advanced): rules on
/// `visible` of bodies, connections and elements of the common graphics of the drawings
/// become their layer, rules on the colour, place and size of a body and the place of a
/// connection or the zero point changes by the value. Other rules stay (read only in
/// Advanced). Gives how many rules became layers.
pub fn rules_to_layers(prj: &mut Project, key: &str) -> Result<usize, String> {
    let mut made = 0;
    let mut list = bodies_of(prj, key);
    for b in list.iter_mut() {
        made += body_to_layers(prj, key, b);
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
    made += others_to_layers(prj, key)?;
    Ok(made)
}

/// [`rules_to_layers`] of what is not a body: connections, the zero point, the drawings (see
/// [`convert_others`]).
pub fn others_to_layers(prj: &mut Project, key: &str) -> Result<usize, String> {
    let mut made = 0;
    type Moves = Vec<(usize, Vec<String>, [f32; 3])>;
    type Shown = Option<(Vec<String>, [usize; 2])>;
    let plan: Vec<(usize, Shown, Moves)> = connections_of(prj, key)
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let vis = if c.when.is_empty() { visible_layer(prj, key, &c.rules) } else { None };
            let moved = c.rules.iter().enumerate().filter(|(_, r)| r.field == rules::AT && !r.when.trim().is_empty()).filter_map(|(j, r)| Some((j, layer_terms(prj, key, &r.when)?, three(&r.value)?))).collect();
            (i, vis, moved)
        })
        .filter(|(_, v, m): &(usize, Option<_>, Vec<_>)| v.is_some() || !m.is_empty())
        .collect();
    if !plan.is_empty() {
        let own = super::own_connections(prj, key)?;
        for (i, vis, moved) in plan {
            let Some(c) = own.get_mut(i) else { continue };
            let mut gone: Vec<usize> = Vec::new();
            if let Some((k, idx)) = vis {
                c.when = k;
                gone.extend(idx);
            }
            for (j, k, at) in moved {
                c.moved.push(crate::model::families::PointAt { when: k, at });
                gone.push(j);
            }
            made += gone.len();
            c.rules = c.rules.iter().enumerate().filter(|(j, _)| !gone.contains(j)).map(|(_, r)| r.clone()).collect();
        }
    }
    let zeros: Vec<(usize, Vec<String>, [f32; 3])> = of(prj, key, &Target::Zero).iter().enumerate().filter(|(_, r)| r.field == rules::AT && !r.when.trim().is_empty()).filter_map(|(j, r)| Some((j, layer_terms(prj, key, &r.when)?, three(&r.value)?))).collect();
    if !zeros.is_empty() {
        let rest: Vec<Rule> = of(prj, key, &Target::Zero).into_iter().enumerate().filter(|(j, _)| !zeros.iter().any(|z| z.0 == *j)).map(|(_, r)| r).collect();
        let f = drawings::own(prj, key)?;
        for (_, k, z) in &zeros {
            f.zero_at.push(crate::model::families::ZeroAt { when: k.clone(), zero: *z });
        }
        f.zero_rules = if rest.iter().all(|r| r.when.trim().is_empty()) { Vec::new() } else { rest };
        made += zeros.len();
    }
    for d in Drawing::ALL {
        made += layers_of_drawing(prj, key, d)?;
    }
    Ok(made)
}

/// The elements of the common graphics of drawing `d` of family `key` shown with one value
/// by their rules moved to the layer of that value, what a rule hides with one value hidden
/// by its layer (see [`rules_to_layers`]).
fn layers_of_drawing(prj: &mut Project, key: &str, d: Drawing) -> Result<usize, String> {
    let sym = drawings::own_drawing(prj, key, d);
    let Some(u) = (!sym.is_empty()).then(|| drawings::stored(prj, &sym)).flatten() else { return Ok(0) };
    // Elements of the common graphics with their rules.
    let mut moves: Vec<(usize, String)> = Vec::new();
    let mut hides: Vec<(Element, String, usize)> = Vec::new();
    let mut elements: Vec<Element> = u.rules.list.iter().map(|r| r.element.clone()).collect();
    elements.dedup_by(|a, b| a.same(b));
    let mut seen: Vec<Element> = Vec::new();
    for e in elements {
        if seen.iter().any(|x| x.same(&e)) {
            continue;
        }
        seen.push(e.clone());
        let mine: Vec<(usize, Rule)> = u.rules.list.iter().enumerate().filter(|(_, r)| r.element.same(&e)).map(|(i, r)| (i, r.rule.clone())).collect();
        let only: Vec<Rule> = mine.iter().map(|(_, r)| r.clone()).collect();
        if e.layer.is_empty() && only.len() == 2 {
            if let Some((k, _)) = visible_layer(prj, key, &only) {
                if let [k] = k.as_slice() {
                    if !k.starts_with('!') && !k.contains('|') {
                        moves.push((e.index, k.clone()));
                        continue;
                    }
                }
            }
        }
        for (i, r) in &mine {
            if r.field == rules::VISIBLE && !r.when.trim().is_empty() && !openecraft_parts::expr::holds(&r.value, &Values::new()) && only.iter().filter(|x| x.field == rules::VISIBLE).count() == 1 {
                if let Some(k) = layer_of_condition(prj, key, &r.when) {
                    hides.push((e.clone(), k, *i));
                }
            }
        }
    }
    if moves.is_empty() && hides.is_empty() {
        return Ok(0);
    }
    // The layers of the values are there again.
    drawings::sync(prj, key)?;
    let mut made = 0;
    // Hides first (by the index of their rule, from the last on).
    hides.sort_by_key(|h| std::cmp::Reverse(h.2));
    for (e, k, i) in hides {
        let Some(u) = prj.symbols.iter_mut().find(|u| u.key == sym) else { break };
        let Some(l) = u.layers.iter_mut().find(|l| l.role == crate::symbols::LayerRole::Option && l.key == k && l.variant.is_empty()) else { continue };
        l.hides.push(e);
        u.rules.list.remove(i);
        made += 1;
    }
    // Moved from the last element on, so that the indexes of the others stay.
    moves.sort_by_key(|m| std::cmp::Reverse(m.0));
    for (index, k) in moves {
        let has = prj.symbols.iter().find(|u| u.key == sym).is_some_and(|u| u.layers.iter().any(|l| l.key == k && l.role == crate::symbols::LayerRole::Option));
        if !has {
            continue;
        }
        let now = drawings::move_element(prj, key, d, &Element { layer: String::new(), id: String::new(), index }, &k)?;
        if let Some(u) = prj.symbols.iter_mut().find(|u| u.key == sym) {
            let before = u.rules.list.len();
            u.rules.list.retain(|r| !(r.element.same(&now) && r.rule.field == rules::VISIBLE));
            made += before - u.rules.list.len();
        }
    }
    Ok(made)
}

/// The condition of layer `l` of a drawing of family `key` as a rule's (`None`: a layer that
/// stays – of a variant, of the number, drawn instead of another or repeated otherwise
/// than the place it would go to).
fn drawing_condition(prj: &Project, key: &str, l: &crate::symbols::SymbolLayer) -> Option<String> {
    use crate::symbols::layers as lay;
    if drawings::is_count_layer(l) || lay::base_like(l) || l.group || l.replaces || l.role != crate::symbols::LayerRole::Option || !l.variant.is_empty() {
        return None;
    }
    let terms = if l.key.starts_with(lay::WHEN_LAYER) { lay::shown_condition(&l.when) } else { vec![l.key.clone()] };
    let w = layer_condition(prj, key, &terms);
    (!terms.is_empty() && openecraft_parts::expr::parse(&w).is_ok()).then_some(w)
}

/// The layers of a value of drawing `d` of family `key` made rules (review R50.2, A-R49.10):
/// the elements of a layer move to the common graphics (or to the layer of the base form
/// repeated as it is) with rules on `visible` (hidden by default, shown when it holds), what
/// a layer hides gets a rule hiding it when it holds; a layer left empty goes. What a layer
/// changes otherwise stays a layer. Gives how many rules were made.
fn convert_drawing(prj: &mut Project, key: &str, d: Drawing) -> Result<usize, String> {
    use crate::symbols::layers as lay;
    let Some(u) = drawings::stored(prj, &drawings::drawing_of(prj, key, d)) else { return Ok(0) };
    let plan: Vec<(usize, String)> = u.layers.iter().enumerate().filter(|(_, l)| !l.prims.is_empty() || !l.hides.is_empty()).filter_map(|(i, l)| drawing_condition(prj, key, l).map(|w| (i, w))).collect();
    if plan.is_empty() {
        return Ok(0);
    }
    let sym = drawings::ensure(prj, key, d, &|_, _| None)?;
    // Planned again on the family's own drawing (made in sync with its values).
    let Some(u) = drawings::stored(prj, &sym) else { return Ok(0) };
    let plan: Vec<(usize, String)> = u.layers.iter().enumerate().filter(|(_, l)| !l.prims.is_empty() || !l.hides.is_empty()).filter_map(|(i, l)| drawing_condition(prj, key, l).map(|w| (i, w))).collect();
    let names = names(prj, key);
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
    u.rules.names = names;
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
                renamed.push((Element { layer: from_key.clone(), id, index: j }, e.clone()));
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
    Ok(made)
}

/// Whether layer `l` is one [`convert_drawing`] empties and takes away (not a layer of a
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
        rules::CUTS => openecraft_i18n::tr_const!("cuts"),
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
                    None => names.get(k).map(|n| match n.split_once('=') { Some((p, v)) => format!("{p} = {v}"), None => n.clone() }).unwrap_or_else(|| k.to_string()),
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
            Target::Zero => name,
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
