//! Rules of the elements of a device family (review R48, level Expert): a setting of an
//! element (visible, colour, place, size, text …) has a list of rules "when condition →
//! value"; of those whose condition holds the most exact one wins (F-R48.1): the one that
//! restricts more parameters, or of two restricting as many the one whose condition says
//! the other's; of two as exact the upper one, with a hint. No rule holds: the value of
//! the element itself (its base value).

use crate::bodies::Values;
use crate::expr::{self, Expr, Scope};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

// Review R49.7: the hints and the order of two conditions try every case of the values
// (`cases`); asked again for every frame they made the editor slow. They depend only on
// the texts and the domain, so each answer is kept (a few hundred at most).
thread_local! {
    static CASES: RefCell<HashMap<String, Rc<Vec<Values>>>> = RefCell::new(HashMap::new());
    static ORDERS: RefCell<HashMap<String, std::cmp::Ordering>> = RefCell::new(HashMap::new());
    static HINTS: RefCell<HashMap<String, Vec<Hint>>> = RefCell::new(HashMap::new());
}

/// The most answers each memo keeps before it starts again.
const KEPT: usize = 512;

fn remembered<V: Clone>(memo: &'static std::thread::LocalKey<RefCell<HashMap<String, V>>>, key: String, make: impl FnOnce() -> V) -> V {
    if let Some(v) = memo.with(|m| m.borrow().get(&key).cloned()) {
        return v;
    }
    let v = make();
    memo.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() >= KEPT {
            m.clear();
        }
        m.insert(key, v.clone());
    });
    v
}

/// What `cases` of a domain depends on: its names and the number.
fn domain_key(domain: &Values) -> String {
    let mut out = String::new();
    for k in domain.keys() {
        out.push_str(k);
        out.push('\u{1}');
    }
    out.push_str(&format!("{}", domain.get("count").copied().unwrap_or(1.0)));
    out
}

/// A rule: while `when` holds, setting `field` of the element is `value` (an expression,
/// a text with `{…}`, a colour `#rrggbb`; of a place or size `x; y; z`, a part left empty
/// keeps the base value).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub field: String,
    pub when: String,
    pub value: String,
}

impl Rule {
    pub fn new(field: &str, when: &str, value: &str) -> Rule {
        Rule { field: field.into(), when: when.into(), value: value.into() }
    }

    /// Part `k` of a value of three parts (`x; y; z`), `None` where it is empty; a value
    /// of one part is its first.
    pub fn part(&self, k: usize) -> Option<&str> {
        self.value.split(';').nth(k).map(str::trim).filter(|s| !s.is_empty())
    }
}

/// The settings rules can be put on (the names of `Rule::field`).
pub const VISIBLE: &str = "visible";
pub const COLOR: &str = "color";
pub const AT: &str = "at";
pub const SIZE: &str = "size";
pub const RAISE: &str = "raise";
pub const REPEAT: &str = "repeat";
pub const TEXT: &str = "text";
pub const LABEL: &str = "label";
pub const SHIFT: &str = "shift";
/// How a body is joined to those before it (`union`, `difference`, `intersection`).
pub const JOIN: &str = "join";
/// The axis of a cylinder (`0` x, `1` y, `2` z).
pub const AXIS: &str = "axis";
/// How a body follows the number (`once`, `piece`, `grows`, `after`, review R50.7).
pub const MODE: &str = "mode";
/// The step of the copies along x, y, z.
pub const STEP: &str = "step";
/// The electrical settings of a connection (review R50.14) and whether it is there once
/// per piece (review R50.15).
pub const POTENTIAL: &str = "potential";
pub const DIRECTION: &str = "direction";
pub const VOLTAGE: &str = "voltage";
pub const SECTION: &str = "section";
pub const TERMINALS: &str = "terminals";
/// The older yes / no "once per piece" of a connection, read once as its [`MODE`].
pub const PER_PIECE: &str = "per_piece";
/// The step of the copies of a connection in the 2D drawings (B6.2: the step is the view's
/// own; [`STEP`] is the one of the 3D model).
pub const STEP_2D: &str = "step_2d";
/// Which bodies a body that cut cut, in rules of files of before B7.3 only (review R52.6;
/// `bodies::order_old_cuts` takes them away).
pub const CUTS: &str = "cuts";
/// The body is never cut (review R52.6).
pub const UNCUT: &str = "uncut";

/// How exact a condition is: the parameters it restricts (an empty condition: none).
pub fn exactness(when: &str, scope: &dyn Scope) -> usize {
    if when.trim().is_empty() {
        return 0;
    }
    expr::parse(when).map(|e| e.parameters(scope).len()).unwrap_or(0)
}

/// A candidate value of a setting: its place in the list, its condition, whether it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Won {
    /// Its place among the candidates.
    pub index: usize,
    /// Another candidate as exact holds too (the upper one won, review R48, F-R48.1).
    pub tie: Option<usize>,
}

/// Of the conditions `whens` (in their order) the one that wins for `values`: of those that
/// hold the most exact (see [`exactness`], then [`implies`] over `domain`), of as exact the
/// first. `None`: none holds.
pub fn winner(whens: &[&str], values: &Values, domain: &Values) -> Option<Won> {
    let held: Vec<usize> = (0..whens.len()).filter(|i| whens[*i].trim().is_empty() || expr::holds(whens[*i], values)).collect();
    let mut best: Option<usize> = None;
    let mut tie = None;
    for &i in &held {
        let Some(b) = best else {
            best = Some(i);
            continue;
        };
        match more_exact(whens[i], whens[b], domain) {
            std::cmp::Ordering::Greater => {
                best = Some(i);
                tie = None;
            }
            std::cmp::Ordering::Equal if tie.is_none() => tie = Some(i),
            _ => {}
        }
    }
    best.map(|index| Won { index, tie })
}

/// Whether condition `a` is more exact than `b` (Greater), less (Less) or as exact.
pub fn more_exact(a: &str, b: &str, domain: &Values) -> std::cmp::Ordering {
    let key = format!("{a}\u{1}{b}\u{1}{}", domain_key(domain));
    remembered(&ORDERS, key, || ordered(a, b, domain))
}

fn ordered(a: &str, b: &str, domain: &Values) -> std::cmp::Ordering {
    let (x, y) = (exactness(a, domain), exactness(b, domain));
    if x != y {
        return x.cmp(&y);
    }
    match (implies(a, b, domain), implies(b, a, domain)) {
        (true, false) => std::cmp::Ordering::Greater,
        (false, true) => std::cmp::Ordering::Less,
        // A condition that holds wherever the device is (it reads no value the device has,
        // `ip55 == 0` of a family without it) is still more exact than none.
        _ => b.trim().is_empty().cmp(&a.trim().is_empty()),
    }
}

/// The values a device of `domain` can have: every choice (`Name=Value` keys) one of its
/// values or none where none is chosen there, every other name yes or no, the number
/// (`count`) from 1 to its value in `domain` (at least 4, at most [`MAX_COUNT`]); at most
/// [`MAX_CASES`] of them.
pub fn cases(domain: &Values) -> Vec<Values> {
    shared_cases(domain).as_ref().clone()
}

fn shared_cases(domain: &Values) -> Rc<Vec<Values>> {
    remembered(&CASES, domain_key(domain), || Rc::new(made_cases(domain)))
}

fn made_cases(domain: &Values) -> Vec<Values> {
    let mut choices: Vec<(String, Vec<String>)> = Vec::new();
    let mut flags: Vec<String> = Vec::new();
    for k in domain.keys() {
        match k.split_once('=') {
            Some((p, v)) if !p.is_empty() => match choices.iter_mut().find(|(q, _)| q == p) {
                Some((_, vs)) => vs.push(v.to_string()),
                None => choices.push((p.to_string(), vec![v.to_string()])),
            },
            _ if k == "count" || k.starts_with("group:") => {}
            _ => flags.push(k.clone()),
        }
    }
    let top = domain.get("count").copied().unwrap_or(1.0).clamp(4.0, MAX_COUNT as f32) as u32;
    let mut out = vec![Values::from([("count".to_string(), 1.0)])];
    let grow = |out: &mut Vec<Values>, f: &dyn Fn(&Values) -> Vec<Values>| {
        let next: Vec<Values> = out.iter().flat_map(f).take(MAX_CASES).collect();
        *out = next;
    };
    grow(&mut out, &|v| (1..=top).map(|n| { let mut w = v.clone(); w.insert("count".into(), n as f32); w }).collect());
    for (p, vs) in &choices {
        grow(&mut out, &|v| {
            (0..=vs.len())
                .map(|pick| {
                    let mut w = v.clone();
                    for (i, x) in vs.iter().enumerate() {
                        w.insert(format!("{p}={x}"), if i + 1 == pick { 1.0 } else { 0.0 });
                    }
                    w
                })
                .collect()
        });
    }
    for f in &flags {
        grow(&mut out, &|v| [0.0, 1.0].into_iter().map(|x| { let mut w = v.clone(); w.insert(f.clone(), x); w }).collect());
    }
    out
}

/// The most values [`cases`] tries.
pub const MAX_CASES: usize = 4096;

/// The highest number (`count`) [`cases`] tries: a family has at most 64 numbers.
pub const MAX_COUNT: u32 = 64;

/// `domain` with only the parameters conditions `whens` read (and the number), so that the
/// cases tried are all of those that can make a difference to them, not the first
/// [`MAX_CASES`] of every parameter of the family.
fn narrowed(domain: &Values, whens: &[&str]) -> Values {
    let mut params = vec!["count".to_string()];
    for e in whens.iter().filter_map(|w| cond(w).ok().flatten()) {
        for p in e.names().iter().filter_map(|n| domain.parameter(n)) {
            if !params.contains(&p) {
                params.push(p);
            }
        }
    }
    domain.iter().filter(|(k, _)| params.iter().any(|p| *k == p || k.split_once('=').is_some_and(|(q, _)| q == p))).map(|(k, v)| (k.clone(), *v)).collect()
}

/// Whether condition `a` says `b` (every case of `domain` where `a` holds `b` holds), and
/// `a` says more (a case holds `b` but not `a`).
pub fn implies(a: &str, b: &str, domain: &Values) -> bool {
    let (Ok(x), Ok(y)) = (cond(a), cond(b)) else { return false };
    let mut more = false;
    for c in shared_cases(&narrowed(domain, &[a, b])).iter() {
        let (p, q) = (x.as_ref().is_none_or(|e| e.eval(c).truthy()), y.as_ref().is_none_or(|e| e.eval(c).truthy()));
        if p && !q {
            return false;
        }
        more |= q && !p;
    }
    more
}

fn cond(src: &str) -> Result<Option<Expr>, expr::Error> {
    if src.trim().is_empty() { Ok(None) } else { expr::parse(src).map(Some) }
}

/// A hint on the rules of a setting (the overview of the rules, review R48, Mock x05).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    /// Rule `i` cannot be read.
    Invalid(usize, expr::Error),
    /// The condition of rule `i` holds for no values.
    NeverTrue(usize),
    /// Rule `i` never wins: wherever it holds a more exact (or as exact upper) one does.
    NeverWins(usize),
    /// Rules `i` and `j` are as exact, hold together and set other values: `i` wins.
    Tie(usize, usize),
}

/// The hints on the rules `rules` of one setting for the values `domain` can take.
pub fn hints(rules: &[&Rule], domain: &Values) -> Vec<Hint> {
    let mut key = domain_key(domain);
    for r in rules {
        key.push_str(&format!("\u{2}{}\u{1}{}\u{1}{}", r.field, r.when, r.value));
    }
    remembered(&HINTS, key, || made_hints(rules, domain))
}

#[cfg(test)]
thread_local! {
    static MADE_HINTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn made_hints(rules: &[&Rule], domain: &Values) -> Vec<Hint> {
    #[cfg(test)]
    MADE_HINTS.with(|n| n.set(n.get() + 1));
    let mut out = Vec::new();
    let mut ok = Vec::new();
    for (i, r) in rules.iter().enumerate() {
        match cond(&r.when) {
            Err(e) => out.push(Hint::Invalid(i, e)),
            Ok(_) => ok.push(i),
        }
    }
    let whens: Vec<&str> = ok.iter().map(|i| rules[*i].when.as_str()).collect();
    let all = shared_cases(&narrowed(domain, &whens));
    let mut held = vec![false; ok.len()];
    let mut won = vec![false; ok.len()];
    let mut ties: Vec<(usize, usize)> = Vec::new();
    for c in all.iter() {
        for (k, w) in whens.iter().enumerate() {
            if w.trim().is_empty() || expr::holds(w, c) {
                held[k] = true;
            }
        }
        if let Some(w) = winner(&whens, c, domain) {
            won[w.index] = true;
            if let Some(t) = w.tie {
                let (i, j) = (ok[w.index], ok[t]);
                if rules[i].value.trim() != rules[j].value.trim() && !ties.contains(&(i, j)) {
                    ties.push((i, j));
                }
            }
        }
    }
    for (k, i) in ok.iter().enumerate() {
        if !held[k] {
            out.push(Hint::NeverTrue(*i));
        } else if !won[k] {
            out.push(Hint::NeverWins(*i));
        }
    }
    out.extend(ties.into_iter().map(|(i, j)| Hint::Tie(i, j)));
    out
}

/// The rules of `rules` on setting `field` with part `part` set (`None`: any).
pub fn on<'a>(rules: &'a [Rule], field: &str, part: Option<usize>) -> Vec<&'a Rule> {
    rules.iter().filter(|r| r.field == field && part.is_none_or(|k| r.part(k).is_some())).collect()
}

/// The rule of `rules` on `field` (with part `part` set) that wins for `values`.
pub fn applying<'a>(rules: &'a [Rule], field: &str, part: Option<usize>, values: &Values) -> Option<&'a Rule> {
    let list = on(rules, field, part);
    let whens: Vec<&str> = list.iter().map(|r| r.when.as_str()).collect();
    winner(&whens, values, values).map(|w| list[w.index])
}

/// The value of yes / no setting `field` for `values`: of the rule that wins, else `base`.
pub fn flag(rules: &[Rule], field: &str, values: &Values, base: bool) -> bool {
    applying(rules, field, None, values).map(|r| expr::holds(&r.value, values)).unwrap_or(base)
}

/// The value of number setting `field` (part `part`) for `values`, else `base`.
pub fn number(rules: &[Rule], field: &str, part: Option<usize>, values: &Values, base: f32) -> f32 {
    applying(rules, field, part, values)
        .and_then(|r| expr::number(part.map_or(r.value.as_str(), |k| r.part(k).unwrap_or("")), values))
        .map(|n| n as f32)
        .unwrap_or(base)
}

/// `base` with each part a rule of `rules` on `field` sets for `values` (`x; y; z`).
pub fn vector(rules: &[Rule], field: &str, values: &Values, base: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| number(rules, field, Some(k), values, base[k]))
}

/// The text of setting `field` for `values` (its `{…}` filled in), else `base` filled in.
pub fn text(rules: &[Rule], field: &str, values: &Values, base: &str) -> String {
    expr::fill(applying(rules, field, None, values).map_or(base, |r| r.value.as_str()), values)
}

/// A colour written `#rrggbb` or `r, g, b`.
pub fn color(src: &str) -> Option<[u8; 3]> {
    let s = src.trim();
    if let Some(h) = s.strip_prefix('#') {
        if h.len() == 6 {
            let n = u32::from_str_radix(h, 16).ok()?;
            return Some([(n >> 16) as u8, (n >> 8) as u8, n as u8]);
        }
        return None;
    }
    let parts: Vec<u8> = s.split([',', ';', ' ']).filter(|p| !p.is_empty()).map(|p| p.trim().parse::<u8>()).collect::<Result<_, _>>().ok()?;
    (parts.len() == 3).then(|| [parts[0], parts[1], parts[2]])
}

/// A colour as `#rrggbb`.
pub fn color_text(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// The colour of setting `field` for `values`, else `base`.
pub fn color_of(rules: &[Rule], values: &Values, base: [u8; 3]) -> [u8; 3] {
    applying(rules, COLOR, None, values).and_then(|r| color(&r.value)).unwrap_or(base)
}

#[cfg(test)]
mod tests;
