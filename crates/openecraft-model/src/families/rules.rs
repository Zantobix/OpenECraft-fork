//! The rules of a device family (review R48, level Expert): every setting of a body, a
//! connection, a group of bodies and an element of a drawing can have rules "when
//! condition → value" (`openecraft_parts::rules`). Here: where they are, how they are set
//! and listed, the values their conditions read, the hints on them, and how the layers of
//! Advanced are read as rules.

use super::drawings::{self, Drawing};
use super::{body_values, bodies_of, body_groups, connections_of, parameters, ParamKind, COUNT_PARAMETER, PRODUCT_PARAMETER, VARIANT_PARAMETER};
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

/// The settings a rule can be put on for each kind of target.
pub fn fields(t: &Target) -> &'static [&'static str] {
    match t {
        Target::Body(_) => &[rules::VISIBLE, rules::JOIN, rules::COLOR, rules::SIZE, rules::AXIS, rules::AT, rules::RAISE, rules::MODE, rules::REPEAT, rules::STEP],
        Target::Connection(_) => &[rules::VISIBLE, rules::LABEL, rules::AT, rules::PER_PIECE, rules::POTENTIAL, rules::DIRECTION, rules::VOLTAGE, rules::SECTION, rules::TERMINALS],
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
    for p in parameters(prj, key) {
        match &p.kind {
            ParamKind::Choice { values } if p.key != PRODUCT_PARAMETER => {
                for (k, n) in values.iter().filter(|(k, _)| !k.is_empty()) {
                    out.insert(k.clone(), format!("{}={}", p.name, n));
                }
            }
            ParamKind::Bool => {
                out.insert(p.key.clone(), p.name.clone());
            }
            _ => {}
        }
    }
    let _ = (COUNT_PARAMETER, VARIANT_PARAMETER);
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
                let n = names.get(k).map(|n| match n.split_once('=') { Some((p, v)) => format!("{} = {}", written_name(p), written_text(v)), None => written_name(n) }).unwrap_or_else(|| k.to_string());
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
    let readable = |w: &str| openecraft_parts::expr::parse(w).is_ok();
    let mut list = bodies_of(prj, key);
    let mut made = 0;
    for b in list.iter_mut() {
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
    }
    if made > 0 {
        super::set_bodies(prj, key, list)?;
    }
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
            Target::Connection(_) => tr_fmt!("Connection {}", name),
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
