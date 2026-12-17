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
/// The key of the product series a device is made of: not a parameter of the family (the
/// project chooses the series), but set at the device beside them and listed last.
pub const PRODUCT: &str = "product";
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

impl Parameter {
    /// The values a device can take of it as (key, name), in the order of the family: of a
    /// choice its values (at most one: none first, with an empty key), of a number every
    /// whole number of its range, of a yes / no no and yes. A number of the family has none.
    pub fn choices(&self) -> Vec<(String, String)> {
        match &self.kind {
            Kind::Choice { exactly_one } => {
                let none = (!exactly_one).then(|| (String::new(), openecraft_i18n::tr("None").to_string()));
                none.into_iter().chain(self.values.iter().map(|v| (v.key.clone(), v.name.clone()))).collect()
            }
            Kind::Count { min, max } => (*min..=*max).map(|n| (n.to_string(), n.to_string())).collect(),
            Kind::YesNo => vec![(NO.into(), openecraft_i18n::tr("No").into()), (YES.into(), openecraft_i18n::tr("Yes").into())],
            Kind::Number => Vec::new(),
        }
    }

    /// `text` as a value of it (B2: one way to read a value typed or given by a command): a
    /// key of a value or its name, a yes / no as `yes`, `no`, `true`, `false`, `1`, `0`, `on`,
    /// `off`, a number of its range; `None` when it is none of them.
    pub fn value_of(&self, text: &str) -> Option<String> {
        let t = text.trim();
        match &self.kind {
            Kind::YesNo => match t.to_lowercase().as_str() {
                "yes" | "true" | "1" | "on" => Some(YES.into()),
                "no" | "false" | "0" | "off" | "" => Some(NO.into()),
                _ => None,
            },
            Kind::Count { min, max } => t.parse::<u32>().ok().filter(|n| (*min..=*max).contains(n)).map(|n| n.to_string()),
            Kind::Number => t.parse::<f32>().ok().map(|_| t.to_string()),
            Kind::Choice { .. } => {
                let list = self.choices();
                list.iter().find(|(k, _)| k == t).or_else(|| list.iter().find(|(k, n)| !k.is_empty() && n.eq_ignore_ascii_case(t))).map(|(k, _)| k.clone())
            }
        }
    }
}

impl Parameters {
    /// The parameters set at a device (not fixed by the family, not computed).
    pub fn settable(&self) -> impl Iterator<Item = &Parameter> {
        self.list.iter().filter(|p| p.role == Role::Settable)
    }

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
        out.list.push(Parameter { key: TYPE.into(), name: openecraft_i18n::tr("Variant").into(), kind: Kind::Choice { exactly_one: true }, role: Role::Settable, values, default: vs[0].1.key.clone() });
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
        let k = super::parameter_key(o);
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
                m.insert(super::parameter_key(opt), o.clone());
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

/// What a device of family `key` is set by (the Insert center, the properties of a device,
/// the command line): the parameters set at the device, then the product series as a choice
/// [`PRODUCT`] when the family has series (none: as the project chose).
pub fn of_device(prj: &Project, key: &str) -> Vec<Parameter> {
    let mut out: Vec<Parameter> = of_family(prj, key).settable().cloned().collect();
    let series = super::series_names(prj, key);
    if !series.is_empty() {
        let mut values = vec![Value { key: String::new(), name: openecraft_i18n::tr("As in the project").into(), ..Default::default() }];
        values.extend(series.into_iter().map(|(k, name)| Value { key: k, name, ..Default::default() }));
        out.push(Parameter { key: PRODUCT.into(), name: openecraft_i18n::tr("Product series").into(), kind: Kind::Choice { exactly_one: true }, role: Role::Settable, values, default: String::new() });
    }
    out
}

#[cfg(test)]
mod tests;
