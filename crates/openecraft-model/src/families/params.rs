//! The parameters of a family (building block B4 of the unification of the family editor):
//! one typed list with stable keys instead of variants, options, number, constants, required
//! and grouped options. A parameter is a choice, a yes / no or a number; it can be set at the
//! device, fixed by the family (formerly a "constant", e.g. the earth pin) or computed
//! (`piece`, `width`, `height`, `depth`). Its values bring what they bring as data (a part,
//! an accessory, a mark, values of properties, "available for"); value sets carry a part for a
//! combination, presets name one. Conditions and expressions see only these names.
//!
//! [`of_family`] reads the list from the fields of a family as they are stored today (with its
//! base families); it becomes the reader of older files once the list is the stored form.

use super::{count_range, lineage, name_of, options, presets, required_groups, together_groups, variants};
use crate::model::families::DeviceFamily;
use crate::model::Project;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The kind of a parameter (B4.1, B4.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Kind {
    /// One of its values: exactly one (one value is the default and cannot be taken away) or
    /// at most one (none or one).
    Choice { exactly_one: bool },
    /// Yes or no.
    YesNo,
    /// A whole number from `min` to `max` (the number of pieces, B4.4).
    Count { min: u32, max: u32 },
    /// A number (a computed size, a fixed number of the family).
    Number,
}

/// Who gives a parameter its value (B4.6, B4.5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Chosen at the device.
    #[default]
    Settable,
    /// Set by the family (shown with a lock; a derived family sets it anew).
    Fixed,
    /// Computed from the drawing (`piece`, `width`, `height`, `depth`).
    Computed,
}

/// What a value brings with it (B4.8).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Brings {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub part: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub accessory: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mark: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, String>,
}

/// A value of a choice.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Value {
    pub key: String,
    pub name: String,
    #[serde(skip_serializing_if = "is_default")]
    pub brings: Brings,
    /// The condition under which it can be chosen (an expression of the other parameters;
    /// empty: always).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub available_for: String,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// A parameter of a family.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Parameter {
    pub key: String,
    pub name: String,
    #[serde(flatten)]
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "is_default")]
    pub role: Role,
    /// The values of a choice; a yes / no has the value it brings as its one value (key `yes`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<Value>,
    /// The value of a device that chose nothing (a key of a value, `yes` / `no`, a number;
    /// empty: none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub default: String,
}

/// A combination of values with its part (B4.9).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ValueSet {
    pub values: BTreeMap<String, String>,
    pub part: String,
}

/// A named set of values (B4.10).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
    pub key: String,
    pub name: String,
    pub values: BTreeMap<String, String>,
}

/// The parameters of a family with its value sets and presets.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Parameters {
    pub list: Vec<Parameter>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<ValueSet>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<Preset>,
}

/// The key of the choice that took the place of the variants of a family.
pub const TYPE: &str = "type";
/// The value of a yes / no that is on.
pub const YES: &str = "yes";
/// The value of a yes / no that is off.
pub const NO: &str = "no";
/// The computed parameters (B4.5): the same name in every language.
pub const COMPUTED: [&str; 4] = ["piece", "width", "height", "depth"];

/// A stable key of a name (a group of options before it had a key of its own): lower case,
/// letters and digits, `_` between words.
pub fn key_of(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_end_matches('_').to_string()
}

impl Parameters {
    /// The parameter `key`.
    pub fn get(&self, key: &str) -> Option<&Parameter> {
        self.list.iter().find(|p| p.key == key)
    }

    /// The names conditions and expressions may use (B5.2): the keys of the parameters and of
    /// the values of the choices.
    pub fn names(&self) -> Vec<String> {
        let mut out = Vec::new();
        for p in &self.list {
            out.push(p.key.clone());
            if matches!(p.kind, Kind::Choice { .. }) {
                out.extend(p.values.iter().map(|v| v.key.clone()));
            }
        }
        out.dedup();
        out
    }
}

/// The parameters of family `key` (with its base families) read from the fields of the
/// families: the variants as the choice [`TYPE`] (exactly one) or the number as `count`; a
/// group of options that exclude each other as a choice (exactly one where it is required,
/// else at most one); any other option a yes / no; the constants fixed parameters; the
/// computed sizes last. Combinations become value sets, presets keep their values.
pub fn of_family(prj: &Project, key: &str) -> Parameters {
    let mut out = Parameters::default();
    let vs = variants(prj, key);
    let counted = count_range(prj, key);
    let os = options(prj, key);
    let together = together_groups(prj, key);
    let required = required_groups(prj, key);
    let defaults: BTreeMap<String, String> = lineage(prj, key).into_iter().rev().flat_map(|f| f.defaults.clone()).collect();
    // "Available for" of an option offered for some variants only.
    let only_for = |variants: &[String]| -> String {
        let param = if counted.is_some() { super::COUNT_PARAMETER } else { TYPE };
        variants.iter().map(|v| format!("{param} == {v}")).collect::<Vec<_>>().join(" || ")
    };
    if let Some((min, max, first)) = counted {
        let name = super::count_of(prj, key).map(|(n, _)| n).unwrap_or_default();
        out.list.push(Parameter { key: super::COUNT_PARAMETER.into(), name, kind: Kind::Count { min, max }, role: Role::Settable, values: Vec::new(), default: first.to_string() });
    } else if !vs.is_empty() {
        let values = vs.iter().map(|(of, v)| Value { key: v.key.clone(), name: name_of(of, &v.name), brings: Brings { part: v.part.clone(), properties: v.values.clone(), ..Default::default() }, available_for: String::new() }).collect();
        out.list.push(Parameter { key: TYPE.into(), name: openecraft_i18n::tr("Type").into(), kind: Kind::Choice { exactly_one: true }, role: Role::Settable, values, default: vs[0].1.key.clone() });
    }
    let value_of = |of: &DeviceFamily, o: &crate::model::families::FamilyOption| Value {
        key: o.key.clone(),
        name: name_of(of, &o.name),
        brings: Brings { part: String::new(), accessory: o.accessory.clone(), mark: o.mark.clone(), properties: o.values.clone() },
        available_for: only_for(&o.variants),
    };
    for (of, o) in &os {
        if o.group.is_empty() || together.contains(&o.group) {
            let mut v = value_of(of, o);
            v.key = YES.into();
            out.list.push(Parameter { key: o.key.clone(), name: name_of(of, &o.name), kind: Kind::YesNo, role: Role::Settable, values: vec![v], default: NO.into() });
            continue;
        }
        let k = key_of(&o.group);
        if out.list.iter().any(|p| p.key == k) {
            continue;
        }
        let exactly_one = required.contains(&o.group);
        let values: Vec<Value> = os.iter().filter(|(_, x)| x.group == o.group).map(|(of, x)| value_of(of, x)).collect();
        let default = defaults.get(&o.group).cloned().filter(|d| values.iter().any(|v| &v.key == d)).unwrap_or_else(|| if exactly_one { values[0].key.clone() } else { String::new() });
        out.list.push(Parameter { key: k, name: name_of(of, &o.group), kind: Kind::Choice { exactly_one }, role: Role::Settable, values, default });
    }
    // Constants: fixed parameters, set anew by a derived family (the nearest wins).
    let mut fixed: Vec<(String, f32)> = Vec::new();
    for f in lineage(prj, key) {
        for (k, v) in &f.constants {
            if !fixed.iter().any(|(x, _)| x == k) {
                fixed.push((k.clone(), *v));
            }
        }
    }
    fixed.sort_by(|a, b| a.0.cmp(&b.0));
    for (k, v) in fixed {
        if out.list.iter().any(|p| p.key == k) {
            continue;
        }
        let yes_no = v == 0.0 || v == 1.0;
        let default = if !yes_no { format!("{v}") } else if v == 1.0 { YES.into() } else { NO.into() };
        out.list.push(Parameter { key: k.clone(), name: super::constant_title(&k), kind: if yes_no { Kind::YesNo } else { Kind::Number }, role: Role::Fixed, values: Vec::new(), default });
    }
    for k in COMPUTED {
        out.list.push(Parameter { key: k.into(), name: k.into(), kind: Kind::Number, role: Role::Computed, values: Vec::new(), default: String::new() });
    }
    // The values of an old choice of options in the terms of the parameters.
    let values_of = |variant: &str, chosen: &[String]| -> BTreeMap<String, String> {
        let mut m = BTreeMap::new();
        if !variant.is_empty() {
            m.insert(if counted.is_some() { super::COUNT_PARAMETER.to_string() } else { TYPE.to_string() }, variant.to_string());
        }
        for o in chosen {
            let Some((_, opt)) = os.iter().find(|(_, x)| &x.key == o) else { continue };
            if opt.group.is_empty() || together.contains(&opt.group) {
                m.insert(o.clone(), YES.into());
            } else {
                m.insert(key_of(&opt.group), o.clone());
            }
        }
        m
    };
    for f in lineage(prj, key).into_iter().rev() {
        out.sets.extend(f.combinations.iter().map(|c| ValueSet { values: values_of(&c.variant, &c.options), part: c.part.clone() }));
    }
    out.presets = presets(prj, key).into_iter().map(|(of, p)| Preset { key: p.key.clone(), name: name_of(of, &p.name), values: values_of(&p.variant, &p.options) }).collect();
    out
}

#[cfg(test)]
mod tests;
