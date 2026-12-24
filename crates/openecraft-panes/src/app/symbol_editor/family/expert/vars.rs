//! The parameters of a family as the variables its rules read (Mock R48-1): the names stored, as
//! the conditions use them, and those shown.

use super::*;

/// The kind of a parameter as a variable.
#[derive(Clone, Debug, PartialEq)]
pub enum VarKind {
    /// One of the values; `at_most`: none may be chosen too.
    Choice { at_most: bool },
    /// Yes or no.
    Flag,
    /// A number from–to.
    Number { min: u32, max: u32 },
}

/// A parameter of a family as the rules read it (Mock R48-1).
#[derive(Clone, Debug, PartialEq)]
pub struct Var {
    /// Its key among the parameters of the family.
    pub key: String,
    /// The name the conditions use (stored).
    pub name: String,
    /// The name shown (translated where built in).
    pub shown: String,
    /// A name it had before, still read (decision A-R52: the number was written with the
    /// name of the parameter, `{Anzahl der Steckdosen}`; now always `count`).
    pub before: Vec<String>,
    pub kind: VarKind,
    /// The names of its values (of a choice).
    pub values: Vec<String>,
    /// The keys of its values, in the order of `values`.
    pub keys: Vec<String>,
    /// The names of its values as the family stores them (those of a built-in family and its
    /// copies in English: B5, fund F1), in the order of `values`.
    pub stored: Vec<String>,
    /// Its default (a value name, a number, yes or no; empty: none).
    pub default: String,
}

/// The parameters of family `key` as variables (the product series left out).
pub fn variables(prj: &Project, key: &str) -> Vec<Var> {
    let stored = families::params::stored(prj, key);
    families::params::of_family(prj, key)
        .settable()
        .cloned()
        .map(|p| {
            use families::params::Kind;
            let (kind, values, keys) = match &p.kind {
                Kind::Choice { exactly_one } => (VarKind::Choice { at_most: !exactly_one }, p.values.iter().map(|v| v.name.clone()).collect(), p.values.iter().map(|v| v.key.clone()).collect()),
                Kind::YesNo => (VarKind::Flag, Vec::new(), vec![p.key.clone()]),
                Kind::Count { min, max } => (VarKind::Number { min: *min, max: *max }, Vec::new(), Vec::new()),
                Kind::Number => (VarKind::Number { min: 0, max: 0 }, Vec::new(), Vec::new()),
            };
            let default = match &p.kind {
                Kind::Choice { .. } => p.values.iter().find(|v| v.key == p.default && !v.key.is_empty()).map(|v| v.name.clone()).unwrap_or_default(),
                Kind::YesNo => if p.default == families::params::YES { tr("Yes").to_string() } else { tr("No").to_string() },
                _ => p.default.clone(),
            };
            // Decision A-R52: the number is `count` in every expression and language.
            if p.key == families::COUNT_PARAMETER {
                return Var { key: p.key.clone(), shown: "count".into(), name: "count".into(), before: vec![p.name.clone(), families::translated(&p.name)], kind, stored: values.clone(), values, keys, default };
            }
            // The names the conditions use are those stored (fund F1: a copy of a built-in family
            // keeps the English ones, shown translated).
            let st = stored.iter().find(|s| s.key == p.key);
            let stored_values = keys.iter().zip(&values).map(|(k, n)| st.and_then(|q| q.values.iter().find(|x| &x.key == k)).map_or_else(|| n.clone(), |x| x.name.clone())).collect();
            let name = st.map_or_else(|| p.name.clone(), |q| q.name.clone());
            Var { key: p.key.clone(), shown: families::translated(&p.name), before: stored.iter().filter(|s| s.key == p.key && s.name != p.name).map(|s| s.name.clone()).collect(), name, kind, values, keys, stored: stored_values, default }
        })
        .collect()
}

/// The variables of the conditions of family `key`: its parameters, and the keys its rules
/// read that a family building on it has (B23: `ip55 != 0` taken over from the base socket),
/// as yes / no by the name of that value, in the language shown.
pub fn condition_vars(prj: &Project, key: &str) -> Vec<Var> {
    use families::params::{Kind, Role, YES};
    let mut vars = variables(prj, key);
    // R53.1, B4.6: a constant is a fixed parameter; the conditions read it by its key, the
    // building blocks offer it like any other parameter (`!(pin)`: the earth pin not there).
    for p in families::params::of_family(prj, key).list.iter().filter(|p| p.role == Role::Fixed) {
        let (kind, keys, default) = match p.kind {
            Kind::YesNo => (VarKind::Flag, vec![p.key.clone()], if p.default == YES { tr("Yes").to_string() } else { tr("No").to_string() }),
            _ => (VarKind::Number { min: 0, max: 0 }, Vec::new(), p.default.clone()),
        };
        vars.push(Var { key: p.key.clone(), shown: families::constant_title(&p.key), name: p.key.clone(), before: Vec::new(), kind, values: Vec::new(), keys, stored: Vec::new(), default });
    }
    for (k, name) in fr::foreign_names(prj, key) {
        if vars.iter().any(|v| v.key == k) {
            continue;
        }
        vars.push(Var { key: k.clone(), shown: families::translated(&name), name: k, before: Vec::new(), kind: VarKind::Flag, values: Vec::new(), keys: Vec::new(), stored: Vec::new(), default: String::new() });
    }
    vars
}
