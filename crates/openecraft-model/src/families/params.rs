//! The parameters of a family (building block B4 of the unification of the family editor):
//! one typed list with stable keys instead of variants, options, number, constants, required
//! and grouped options. A parameter is a choice, a yes / no or a number; it can be set at the
//! device, fixed by the family (formerly a "constant", e.g. the earth pin) or computed
//! (`piece`, `width`, `height`, `depth`). Its values bring what they bring as data (a part,
//! an accessory, a mark, values of properties, "available for"); value sets carry a part for a
//! combination, presets name one. Conditions and expressions see only these names.
//!
//! The list is the stored form of a family (`DeviceFamily::parameters`, its own parameters; those
//! of its base families come first). [`of_family`] gives the list of a family with its base
//! families. The code that still works on variants and options reads them through [`form`] and
//! changes them through [`edit_form`]: both convert without loss ([`to_form`], [`from_form`]).

use super::{count_range, lineage, name_of, options, presets, required_groups, together_groups, variants};
use crate::model::families::{Combination, Count, DeviceFamily, FamilyOption, Variant};
use crate::model::Project;
use std::collections::BTreeMap;

pub use crate::model::families::{Brings, Kind, OldForm, Parameter, ParameterPreset as Preset, Parameters, Role, Value, ValueSet};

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
    let defaults: BTreeMap<String, String> = lineage(prj, key).into_iter().rev().flat_map(|f| form(f).defaults).collect();
    // "Available for" of an option offered for some variants only.
    let only_for = |variants: &[String]| -> String {
        let param = if counted.is_some() { super::COUNT_PARAMETER } else { TYPE };
        variants.iter().map(|v| format!("{param} == {v}")).collect::<Vec<_>>().join(" || ")
    };
    if let Some((min, max, first)) = counted {
        let name = super::count_of(prj, key).map(|(n, _)| n).unwrap_or_default();
        out.list.push(Parameter { key: super::COUNT_PARAMETER.into(), name, kind: Kind::Count { min, max }, role: Role::Settable, values: Vec::new(), default: first.to_string(), ..Default::default() });
    } else if !vs.is_empty() {
        let values = vs.iter().map(|(of, v)| Value { key: v.key.clone(), name: name_of(of, &v.name), brings: Brings { part: v.part.clone(), properties: v.values.clone(), ..Default::default() }, available_for: String::new() }).collect();
        out.list.push(Parameter { key: TYPE.into(), name: openecraft_i18n::tr("Variant").into(), kind: Kind::Choice { exactly_one: true }, role: Role::Settable, values, default: vs[0].1.key.clone(), ..Default::default() });
    }
    let value_of = |of: &DeviceFamily, o: &crate::model::families::FamilyOption| Value {
        key: o.key.clone(),
        name: name_of(of, &o.name),
        brings: Brings { accessory: o.accessory.clone(), mark: o.mark.clone(), properties: o.values.clone(), ..Default::default() },
        available_for: only_for(&o.variants),
    };
    for (of, o) in &os {
        if o.group.is_empty() || together.contains(&o.group) {
            let mut v = value_of(of, o);
            v.key = YES.into();
            out.list.push(Parameter { key: o.key.clone(), name: name_of(of, &o.name), kind: Kind::YesNo, role: Role::Settable, values: vec![v], default: NO.into(), ..Default::default() });
            continue;
        }
        let k = super::parameter_key(o);
        if out.list.iter().any(|p| p.key == k) {
            continue;
        }
        let exactly_one = required.contains(&o.group);
        let values: Vec<Value> = os.iter().filter(|(_, x)| x.group == o.group).map(|(of, x)| value_of(of, x)).collect();
        let default = defaults.get(&o.group).cloned().filter(|d| values.iter().any(|v| &v.key == d)).unwrap_or_else(|| if exactly_one { values[0].key.clone() } else { String::new() });
        out.list.push(Parameter { key: k, name: name_of(of, &o.group), kind: Kind::Choice { exactly_one }, role: Role::Settable, values, default, ..Default::default() });
    }
    // Constants: fixed parameters, set anew by a derived family (the nearest wins).
    let mut fixed: Vec<(String, f32)> = Vec::new();
    for f in lineage(prj, key) {
        for (k, v) in form(f).constants {
            if !fixed.iter().any(|(x, _)| *x == k) {
                fixed.push((k, v));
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
        out.list.push(Parameter { key: k.clone(), name: super::constant_title(&k), kind: if yes_no { Kind::YesNo } else { Kind::Number }, role: Role::Fixed, values: Vec::new(), default, ..Default::default() });
    }
    for k in COMPUTED {
        out.list.push(Parameter { key: k.into(), name: k.into(), kind: Kind::Number, role: Role::Computed, values: Vec::new(), default: String::new(), ..Default::default() });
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
        out.sets.extend(form(f).combinations.iter().map(|c| ValueSet { values: values_of(&c.variant, &c.options), part: c.part.clone() }));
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
        out.push(Parameter { key: PRODUCT.into(), name: openecraft_i18n::tr("Product series").into(), kind: Kind::Choice { exactly_one: true }, role: Role::Settable, values, default: String::new(), ..Default::default() });
    }
    out
}

/// [`of_device`] with the names the rules of family `key` are stored with, where they differ
/// from those shown: the English ones of a built-in family and its copies while another
/// language is shown (found in P14: in German no rule of the built-in socket outlets held),
/// and of a copy stored with translated names by an earlier version (fund F1) the English
/// names its rules were made with; else none.
pub fn stored(prj: &Project, key: &str) -> Vec<Parameter> {
    let lineage = lineage(prj, key);
    if openecraft_i18n::lang() == openecraft_i18n::Lang::En && lineage.iter().all(|f| f.builtin) {
        return Vec::new();
    }
    let mut out = openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || of_device(prj, key));
    if lineage.iter().any(|f| !f.builtin && super::from_builtin(f)) {
        let english = |n: &mut String| {
            if let Some(e) = super::english_of(n) {
                *n = e.to_string();
            }
        };
        for p in &mut out {
            english(&mut p.name);
            p.values.iter_mut().for_each(|v| english(&mut v.name));
        }
    }
    let shown = of_device(prj, key);
    if out == shown {
        return Vec::new();
    }
    out
}

/// The parameters of family `f` in the form of variants and options (its own, not those of its
/// base families).
pub fn form(f: &DeviceFamily) -> OldForm {
    to_form(&f.parameters)
}

/// Changes the parameters of family `f` through their form of variants and options: what
/// `edit` leaves is stored as the list again.
pub fn edit_form<R>(f: &mut DeviceFamily, edit: impl FnOnce(&mut OldForm) -> R) -> R {
    let mut o = form(f);
    let out = edit(&mut o);
    f.parameters = from_form(&o);
    out
}

/// Family `f` with the parameters given in the form of variants and options `o`.
pub fn with_form(f: DeviceFamily, o: OldForm) -> DeviceFamily {
    DeviceFamily { parameters: from_form(&o), ..f }
}

/// The own parameter list of family `f` (B21: the code works on the list).
pub fn own(f: &DeviceFamily) -> std::borrow::Cow<'_, Parameters> {
    std::borrow::Cow::Borrowed(&f.parameters)
}

/// The own parameter list of family `f` open for changes.
pub fn own_mut(f: &mut DeviceFamily) -> &mut Parameters {
    &mut f.parameters
}

/// Whether `p` is a choice among options (not the type).
fn is_group(p: &Parameter) -> bool {
    p.role == Role::Settable && matches!(p.kind, Kind::Choice { .. }) && !(p.key == TYPE && p.name.is_empty())
}

/// Changes the number of pieces of family `f` by `edit`: its own, else the one of its base
/// families (taken as its own), else a new one.
pub fn edit_count(prj: &Project, f: &mut DeviceFamily, edit: impl FnOnce(&mut Count)) {
    let mut c = own(f).count().or_else(|| lineage(prj, &f.key).into_iter().find_map(|x| own(x).count())).unwrap_or_default();
    edit(&mut c);
    own_mut(f).set_count(&c);
}

impl Parameters {
    /// The numbers the family fixes (formerly its constants), by name.
    pub fn constants(&self) -> BTreeMap<String, f32> {
        self.list.iter().filter(|p| p.role == Role::Fixed).map(|p| (p.key.clone(), p.default.parse().unwrap_or(0.0))).collect()
    }

    /// Fixes number `name` to `value`: a new one is placed among the fixed numbers by its name.
    pub fn set_constant(&mut self, name: &str, value: f32) {
        if let Some(p) = self.list.iter_mut().find(|p| p.role == Role::Fixed && p.key == name) {
            p.default = format!("{value}");
            return;
        }
        let at = self.list.iter().position(|p| p.role == Role::Fixed && p.key.as_str() > name).unwrap_or(self.list.len());
        self.list.insert(at, Parameter { key: name.into(), kind: Kind::Number, role: Role::Fixed, default: format!("{value}"), ..Default::default() });
    }

    /// Takes the fixed number `name` away; answers whether there was one.
    pub fn remove_constant(&mut self, name: &str) -> bool {
        let n = self.list.len();
        self.list.retain(|p| !(p.role == Role::Fixed && p.key == name));
        n != self.list.len()
    }

    /// The choices among options (not the type) by name.
    fn groups(&self) -> impl Iterator<Item = &Parameter> {
        self.list.iter().filter(|p| is_group(p))
    }

    /// The names of the choices of which one value is always chosen.
    pub fn required(&self) -> Vec<String> {
        self.groups().filter(|p| p.kind == Kind::Choice { exactly_one: true }).map(|p| p.name.clone()).collect()
    }

    /// The value of a device that chose nothing, by the name of the choice.
    pub fn defaults(&self) -> BTreeMap<String, String> {
        self.groups().filter(|p| !p.default.is_empty()).map(|p| (p.name.clone(), p.default.clone())).collect()
    }

    /// Sets the value of a device that chose nothing of choice `group` (by its name) to `value`
    /// (empty: none); a choice the family has no values of itself (that of a base family)
    /// stays as a choice without values while it has one.
    pub fn set_default(&mut self, group: &str, value: &str) {
        match self.list.iter().position(|p| p.role == Role::Settable && matches!(p.kind, Kind::Choice { .. }) && p.key != TYPE && p.name == group) {
            Some(i) => {
                self.list[i].default = value.into();
                let p = &self.list[i];
                if p.values.is_empty() && p.default.is_empty() && p.kind == (Kind::Choice { exactly_one: false }) {
                    self.list.remove(i);
                }
            }
            None if !value.is_empty() => {
                let at = self.list.iter().position(|p| p.role != Role::Settable || (p.kind == Kind::YesNo && p.values.is_empty())).unwrap_or(self.list.len());
                self.list.insert(at, Parameter { key: key_of(group), name: group.into(), kind: Kind::Choice { exactly_one: false }, default: value.into(), ..Default::default() });
            }
            None => {}
        }
    }

    /// The folders of yes / no parameters (groups of options that do not exclude each other).
    pub fn together(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for p in self.list.iter().filter(|p| p.kind == Kind::YesNo && p.role == Role::Settable && !p.group.is_empty()) {
            if !out.contains(&p.group) {
                out.push(p.group.clone());
            }
        }
        out
    }

    /// The number of pieces as a parameter.
    pub fn count(&self) -> Option<Count> {
        self.list.iter().find_map(|x| match x.kind {
            Kind::Count { min, max } if x.role == Role::Settable => Some(Count { name: x.name.clone(), max, min, default: x.default.parse().unwrap_or(0), plan_symbol: x.brings.plan_symbol.clone(), schematic_symbol: x.brings.schematic_symbol.clone(), part: x.brings.part.clone() }),
            _ => None,
        })
    }

    /// Sets the number of pieces to `c`: the parameter with the values of the type (numbers
    /// with values of their own) takes the place of the choice of the type.
    pub fn set_count(&mut self, c: &Count) {
        let default = if c.default == 0 { String::new() } else { c.default.to_string() };
        let brings = Brings { part: c.part.clone(), plan_symbol: c.plan_symbol.clone(), schematic_symbol: c.schematic_symbol.clone(), ..Default::default() };
        let at = self.list.iter().position(|p| p.role == Role::Settable && (matches!(p.kind, Kind::Count { .. }) || (p.key == TYPE && p.name.is_empty())));
        let values = at.map(|i| std::mem::take(&mut self.list[i].values)).unwrap_or_default();
        let p = Parameter { key: super::COUNT_PARAMETER.into(), name: c.name.clone(), kind: Kind::Count { min: c.min, max: c.max }, role: Role::Settable, values, default, brings, ..Default::default() };
        match at {
            Some(i) => self.list[i] = p,
            None => self.list.insert(0, p),
        }
        self.retarget(TYPE, super::COUNT_PARAMETER);
    }

    /// Takes the number of pieces away: its values become those of the choice of the type.
    pub fn remove_count(&mut self) {
        let Some(i) = self.list.iter().position(|p| p.role == Role::Settable && matches!(p.kind, Kind::Count { .. })) else { return };
        let values = std::mem::take(&mut self.list[i].values);
        if values.is_empty() {
            self.list.remove(i);
        } else {
            self.list[i] = Parameter { key: TYPE.into(), kind: Kind::Choice { exactly_one: true }, values, ..Default::default() };
        }
        self.retarget(super::COUNT_PARAMETER, TYPE);
    }

    /// "available for" of the values and the value sets and presets that name parameter `from`
    /// name `to` (the type became the number or back).
    fn retarget(&mut self, from: &str, to: &str) {
        for v in self.list.iter_mut().flat_map(|p| p.values.iter_mut()) {
            v.available_for = openecraft_parts::expr::rename(&v.available_for, from, to);
        }
        for m in self.sets.iter_mut().map(|s| &mut s.values).chain(self.presets.iter_mut().map(|p| &mut p.values)) {
            if let Some(v) = m.remove(from) {
                m.insert(to.into(), v);
            }
        }
    }

    /// The place of a new parameter set at the device: after those with values, before the
    /// choices and folders of base families, the fixed and the computed ones.
    fn settable_end(&self) -> usize {
        self.list.iter().rposition(|p| p.role == Role::Settable && !p.values.is_empty()).map_or(0, |i| i + 1)
    }

    /// Adds a variant: a value of the number of pieces, else of the choice of the type (made
    /// first when there is none).
    pub fn add_variant(&mut self, v: Value) {
        let at = self.list.iter().position(|p| p.role == Role::Settable && (matches!(p.kind, Kind::Count { .. }) || (p.key == TYPE && p.name.is_empty())));
        match at {
            Some(i) => self.list[i].values.push(v),
            None => self.list.insert(0, Parameter { key: TYPE.into(), kind: Kind::Choice { exactly_one: true }, values: vec![v], ..Default::default() }),
        }
    }

    /// Adds a yes / no `key` named `name` with no folder.
    pub fn add_yes_no(&mut self, key: &str, name: &str) {
        let at = self.settable_end();
        self.list.insert(at, Parameter { key: key.into(), name: name.into(), kind: Kind::YesNo, values: vec![Value { key: YES.into(), ..Default::default() }], ..Default::default() });
    }

    /// Adds a choice named `group` with values `values` (keys and names): of exactly one or at
    /// most one, with its default (empty: none).
    pub fn add_choice(&mut self, group: &str, values: &[(String, String)], exactly_one: bool, default: &str) {
        let at = self.settable_end();
        let values = values.iter().map(|(k, n)| Value { key: k.clone(), name: n.clone(), ..Default::default() }).collect();
        self.list.insert(at, Parameter { name: group.into(), kind: Kind::Choice { exactly_one }, values, default: default.into(), ..Default::default() });
    }

    /// Moves the yes / no `key` into the choice `group` as one of its values (made in its place
    /// when there is none), or into the folder `group`.
    pub fn move_into(&mut self, key: &str, group: &str) {
        let Some(i) = self.list.iter().position(|p| p.kind == Kind::YesNo && p.role == Role::Settable && p.key == key) else { return };
        if group.is_empty() || self.together().iter().any(|g| g == group) {
            self.list[i].group = group.into();
            self.list.retain(|p| !(p.kind == Kind::YesNo && p.key.is_empty() && p.values.is_empty() && p.group == group));
            return;
        }
        let p = self.list.remove(i);
        let mut v = p.values.into_iter().next().unwrap_or_default();
        v.key = p.key;
        v.name = p.name;
        match self.list.iter().position(|x| is_group(x) && x.name == group) {
            Some(j) => self.list[j].values.push(v),
            None => self.list.insert(i, Parameter { name: group.into(), kind: Kind::Choice { exactly_one: false }, values: vec![v], ..Default::default() }),
        }
    }

    /// The parameter of the variants: the number of pieces or the choice of the type.
    fn variants_param(&self) -> &'static str {
        if self.list.iter().any(|p| p.role == Role::Settable && matches!(p.kind, Kind::Count { .. })) {
            super::COUNT_PARAMETER
        } else {
            TYPE
        }
    }

    /// "available for" of every value with each variant it names mapped by `to` (`None`:
    /// taken away).
    fn map_fits(&mut self, to: impl Fn(&str) -> Option<String>) {
        let param = self.variants_param();
        for v in self.list.iter_mut().flat_map(|p| p.values.iter_mut()).filter(|v| !v.available_for.is_empty()) {
            v.available_for = fits_of(&v.available_for).iter().filter_map(|x| to(x)).map(|x| format!("{param} == {x}")).collect::<Vec<_>>().join(" || ");
        }
    }

    /// The place of variant `v` in its parameter (the number or the type).
    pub fn variant_place(&self, v: &str) -> Option<usize> {
        let param = self.variants_param();
        self.list.iter().find(|p| p.key == param && p.role == Role::Settable && !matches!(p.kind, Kind::YesNo))?.values.iter().position(|x| x.key == v)
    }

    /// Puts variant `v` at place `to` of its parameter (at the end when beyond it); answers
    /// whether there was one.
    pub fn place_variant(&mut self, v: &str, to: usize) -> bool {
        let param = self.variants_param();
        let Some(p) = self.list.iter_mut().find(|p| p.key == param && p.role == Role::Settable && !matches!(p.kind, Kind::YesNo)) else { return false };
        let Some(i) = p.values.iter().position(|x| x.key == v) else { return false };
        let x = p.values.remove(i);
        let to = to.min(p.values.len());
        p.values.insert(to, x);
        true
    }

    /// Moves value or yes / no `key` (not a variant) one place up (later) or down inside its
    /// parameter: a value among the values of its choice, a yes / no among those of its folder
    /// (or those without one); at the end nothing moves. Answers whether there was one.
    pub fn move_value(&mut self, key: &str, up: bool) -> bool {
        let param = self.variants_param();
        let choice = self.list.iter().position(|p| p.role == Role::Settable && matches!(p.kind, Kind::Choice { .. }) && !(p.key == param || (p.key == TYPE && p.name.is_empty())) && p.values.iter().any(|v| v.key == key));
        if let Some(i) = choice {
            let values = &mut self.list[i].values;
            let at = values.iter().position(|v| v.key == key).unwrap_or(0);
            let to = if up { at + 1 } else { at.wrapping_sub(1) };
            if to < values.len() {
                values.swap(at, to);
            }
            return true;
        }
        let Some(i) = self.list.iter().position(|p| p.role == Role::Settable && p.kind == Kind::YesNo && p.key == key) else { return false };
        let group = self.list[i].group.clone();
        let same = |p: &Parameter| p.role == Role::Settable && p.kind == Kind::YesNo && !p.key.is_empty() && p.group == group;
        let to = if up { (i + 1..self.list.len()).find(|j| same(&self.list[*j])) } else { (0..i).rev().find(|j| same(&self.list[*j])) };
        if let Some(j) = to {
            self.list.swap(i, j);
        }
        true
    }

    /// Whether `v` is one of its own variants (a value of the type or of the number).
    pub fn has_variant(&self, v: &str) -> bool {
        let param = self.variants_param();
        self.list.iter().filter(|p| p.key == param && p.role == Role::Settable && !matches!(p.kind, Kind::YesNo)).any(|p| p.values.iter().any(|x| x.key == v))
    }

    /// Takes variant `v` away with the value sets of it and from the values fitting it;
    /// answers whether there was one.
    pub fn remove_variant(&mut self, v: &str) -> bool {
        let param = self.variants_param();
        let Some(p) = self.list.iter_mut().find(|p| p.key == param && p.role == Role::Settable && !matches!(p.kind, Kind::YesNo)) else { return false };
        let n = p.values.len();
        p.values.retain(|x| x.key != v);
        if n == p.values.len() {
            return false;
        }
        if p.values.is_empty() && p.kind == (Kind::Choice { exactly_one: true }) {
            self.list.retain(|p| !(p.key == TYPE && p.name.is_empty() && p.role == Role::Settable));
        }
        self.sets.retain(|s| s.values.get(param).map(String::as_str) != Some(v));
        self.map_fits(|x| (x != v).then(|| x.to_string()));
        true
    }

    /// Gives variant `old` the key `new` (value sets and the values fitting it follow);
    /// answers whether there was one.
    pub fn rekey_variant(&mut self, old: &str, new: &str) -> bool {
        let param = self.variants_param();
        if !self.list.iter().filter(|p| p.key == param && p.role == Role::Settable).flat_map(|p| &p.values).any(|x| x.key == old) {
            return false;
        }
        self.follow_variant(old, new);
        true
    }

    /// Variant `old` named `new` wherever this list names it: its value, the default, the
    /// value sets, the presets and "available for" (also where it only names a variant of a
    /// base family).
    pub fn follow_variant(&mut self, old: &str, new: &str) {
        let param = self.variants_param();
        for p in self.list.iter_mut().filter(|p| p.key == param && p.role == Role::Settable) {
            p.values.iter_mut().filter(|x| x.key == old).for_each(|x| x.key = new.into());
            if p.default == old {
                p.default = new.into();
            }
        }
        let sets = self.sets.iter_mut().map(|s| &mut s.values).chain(self.presets.iter_mut().map(|p| &mut p.values));
        for s in sets.filter_map(|v| v.get_mut(param)).filter(|x| *x == old) {
            *s = new.into();
        }
        self.map_fits(|x| Some(if x == old { new.to_string() } else { x.to_string() }));
    }

    /// Gives the value or the yes / no `old` (not a variant) the key `new` (defaults, value sets
    /// and presets follow); answers whether there was one.
    pub fn rekey_value(&mut self, old: &str, new: &str) -> bool {
        let mut found = false;
        for p in self.list.iter_mut().filter(|p| p.role == Role::Settable) {
            match p.kind {
                Kind::YesNo if p.key == old => {
                    p.key = new.into();
                    found = true;
                }
                Kind::Choice { .. } if !(p.key == TYPE && p.name.is_empty()) => {
                    for v in p.values.iter_mut().filter(|v| v.key == old) {
                        v.key = new.into();
                        found = true;
                    }
                    if p.default == old {
                        p.default = new.into();
                    }
                }
                _ => {}
            }
        }
        for m in self.sets.iter_mut().map(|s| &mut s.values).chain(self.presets.iter_mut().map(|p| &mut p.values)) {
            if let Some(v) = m.remove(old) {
                m.insert(new.into(), v);
            }
            m.values_mut().filter(|v| *v == old).for_each(|v| *v = new.into());
        }
        found
    }

    /// Makes the choice or the folder `group` (names compared as shown) a choice of exactly one
    /// (`Some(true)`), of at most one (`Some(false)`) or a folder of yes / no (`None`), with
    /// default `default` (empty: none; a folder has none).
    pub fn set_group_kind(&mut self, group: &str, exactly_one: Option<bool>, default: &str) {
        let same = |g: &str| !g.is_empty() && super::translated(g) == super::translated(group);
        let default = if exactly_one.is_some() { default } else { "" };
        // Value sets and presets by their variant and options, named anew at the end.
        let chosen: Vec<(String, Vec<String>)> = self.sets.iter().map(|s| &s.values).chain(self.presets.iter().map(|p| &p.values)).map(form_choice).collect();
        match exactly_one {
            None => {
                // A choice becomes a yes / no for each of its values.
                while let Some(i) = self.list.iter().position(|p| is_group(p) && same(&p.name)) {
                    let p = self.list.remove(i);
                    let members = p.values.into_iter().map(|v| Parameter {
                        key: v.key,
                        name: v.name,
                        kind: Kind::YesNo,
                        values: vec![Value { key: YES.into(), name: String::new(), brings: v.brings, available_for: v.available_for }],
                        group: p.name.clone(),
                        group_key: p.key.clone(),
                        ..Default::default()
                    });
                    let members: Vec<Parameter> = members.collect();
                    if members.is_empty() {
                        self.list.insert(i, Parameter { kind: Kind::YesNo, group: p.name.clone(), ..Default::default() });
                    } else {
                        self.list.splice(i..i, members);
                    }
                }
                // A folder of a base family: its place in this one.
                if !self.list.iter().any(|p| p.kind == Kind::YesNo && same(&p.group)) {
                    let at = self.list.iter().position(|p| p.role != Role::Settable).unwrap_or(self.list.len());
                    self.list.insert(at, Parameter { kind: Kind::YesNo, group: group.into(), ..Default::default() });
                }
            }
            Some(exactly_one) => {
                // A folder becomes a choice at the place of its first value.
                if let Some(i) = self.list.iter().position(|p| p.kind == Kind::YesNo && p.role == Role::Settable && same(&p.group)) {
                    let name = self.list[i].group.clone();
                    let key = self.list[i].group_key.clone();
                    let mut values = Vec::new();
                    self.list.retain(|p| {
                        let member = p.kind == Kind::YesNo && p.role == Role::Settable && same(&p.group);
                        if member && !p.key.is_empty() {
                            let v = p.values.first().cloned().unwrap_or_default();
                            values.push(Value { key: p.key.clone(), name: p.name.clone(), ..v });
                        }
                        !member
                    });
                    self.list.insert(i.min(self.list.len()), Parameter { key, name, kind: Kind::Choice { exactly_one }, values, ..Default::default() });
                }
                for p in self.list.iter_mut().filter(|p| is_group(p) && same(&p.name)) {
                    p.kind = Kind::Choice { exactly_one };
                    p.default = default.into();
                }
                if !self.list.iter().any(|p| is_group(p) && same(&p.name)) && (exactly_one || !default.is_empty()) {
                    self.set_default(group, default);
                    if let Some(p) = self.list.iter_mut().find(|p| is_group(p) && same(&p.name)) {
                        p.kind = Kind::Choice { exactly_one };
                    }
                }
            }
        }
        // A choice left without values, not always chosen and without default, is none.
        self.list.retain(|p| !(is_group(p) && same(&p.name) && p.values.is_empty() && p.default.is_empty() && p.kind == Kind::Choice { exactly_one: false }));
        let param = OldForm { count: (self.variants_param() != TYPE).then(Count::default), ..Default::default() };
        let mut chosen = chosen.into_iter();
        for m in self.sets.iter_mut().map(|s| &mut s.values).chain(self.presets.iter_mut().map(|p| &mut p.values)) {
            if let Some((variant, options)) = chosen.next() {
                *m = form_values(&param, &self.list, &variant, &options);
            }
        }
    }

    /// Takes the choice or the folder `group` (by name) away with all its values.
    pub fn remove_group(&mut self, group: &str) {
        let keys: Vec<String> = self.list.iter().filter(|p| (is_group(p) && p.name == group) || (p.kind == Kind::YesNo && p.group == group)).flat_map(|p| if p.kind == Kind::YesNo { vec![p.key.clone()] } else { p.values.iter().map(|v| v.key.clone()).collect() }).collect();
        for k in keys.iter().filter(|k| !k.is_empty()) {
            self.remove_value(k);
        }
        self.list.retain(|p| !((is_group(p) && p.name == group) || (p.kind == Kind::YesNo && p.group == group)));
    }

    /// Renames the value `key` (a variant, a value of a choice) or the yes / no `key`.
    pub fn rename(&mut self, key: &str, name: &str) {
        for p in &mut self.list {
            if p.kind == Kind::YesNo && p.key == key {
                p.name = name.into();
            } else if matches!(p.kind, Kind::Choice { .. } | Kind::Count { .. }) {
                p.values.iter_mut().filter(|v| v.key == key).for_each(|v| v.name = name.into());
            }
        }
    }

    /// Takes the value `key` of a choice, a variant or the yes / no `key` away; a choice left
    /// without values goes too unless one of it is always chosen or it has a default (those of
    /// a base family), a folder stays; the value sets with it go, presets forget it.
    pub fn remove_value(&mut self, key: &str) {
        let mut folders = Vec::new();
        self.list.retain(|p| {
            let gone = p.kind == Kind::YesNo && p.role == Role::Settable && p.key == key;
            if gone && !p.group.is_empty() {
                folders.push(p.group.clone());
            }
            !gone
        });
        for p in &mut self.list {
            if matches!(p.kind, Kind::Choice { .. } | Kind::Count { .. }) {
                p.values.retain(|v| v.key != key);
            }
        }
        self.list.retain(|p| !(p.role == Role::Settable && matches!(p.kind, Kind::Choice { .. }) && p.values.is_empty() && p.default.is_empty() && (p.kind == Kind::Choice { exactly_one: false } || (p.key == TYPE && p.name.is_empty()))));
        self.sets.retain(|s| !s.values.iter().any(|(k, v)| k == key || v == key));
        for p in &mut self.presets {
            p.values.retain(|k, v| k != key && v != key);
        }
        for g in folders {
            if !self.list.iter().any(|p| p.kind == Kind::YesNo && p.group == g) {
                self.list.push(Parameter { kind: Kind::YesNo, group: g, ..Default::default() });
            }
        }
    }
}

impl DeviceFamily {
    /// Its own parameters in the form of variants and options ([`form`]).
    pub fn older_form(&self) -> OldForm {
        form(self)
    }

    /// Its own parameters in the form of variants and options, stored as the list again when
    /// the result is dropped ([`FormMut`]).
    pub fn older_form_mut(&mut self) -> FormMut<'_> {
        FormMut::new(self)
    }
}

/// A family's parameters in the form of variants and options, open for changes: stored as the
/// list again when it is dropped ([`edit_form`] for code that changes them field by field).
pub struct FormMut<'a> {
    family: &'a mut DeviceFamily,
    form: OldForm,
}

impl<'a> FormMut<'a> {
    pub fn new(family: &'a mut DeviceFamily) -> Self {
        let form = form(family);
        Self { family, form }
    }

    /// The family itself (its fields beside the parameters).
    pub fn family(&mut self) -> &mut DeviceFamily {
        self.family
    }
}

impl std::ops::Deref for FormMut<'_> {
    type Target = OldForm;
    fn deref(&self) -> &OldForm {
        &self.form
    }
}

impl std::ops::DerefMut for FormMut<'_> {
    fn deref_mut(&mut self) -> &mut OldForm {
        &mut self.form
    }
}

impl Drop for FormMut<'_> {
    fn drop(&mut self) {
        let form = std::mem::take(&mut self.form);
        edit_form(self.family, |o| *o = form);
    }
}

/// The parameter a variant, a number or an option lies in, by the name of the variants or
/// the number (`available_for` of an option for some variants).
fn variant_param(o: &OldForm) -> &'static str {
    if o.count.is_some() {
        super::COUNT_PARAMETER
    } else {
        TYPE
    }
}

fn variant_value(v: &Variant) -> Value {
    let brings = Brings { part: v.part.clone(), plan_symbol: v.plan_symbol.clone(), schematic_symbol: v.schematic_symbol.clone(), properties: v.values.clone(), ..Default::default() };
    Value { key: v.key.clone(), name: v.name.clone(), brings, available_for: String::new() }
}

fn option_value(o: &FamilyOption, key: &str, param: &str) -> Value {
    let brings = Brings { accessory: o.accessory.clone(), mark: o.mark.clone(), properties: o.values.clone(), replaces: o.change, ..Default::default() };
    let available_for = o.variants.iter().map(|v| format!("{param} == {v}")).collect::<Vec<_>>().join(" || ");
    Value { key: key.into(), name: o.name.clone(), brings, available_for }
}

/// The variants an option fits, read from its `available_for` (`type == 1 || type == 2`).
fn fits_of(available_for: &str) -> Vec<String> {
    available_for.split("||").filter_map(|t| t.split_once("==").map(|(_, v)| v.trim().to_string())).filter(|v| !v.is_empty()).collect()
}

/// The values of a preset or a combination of `o` by the keys of the parameters: the variant
/// as `type` (or `count`), an option of a group of `o` as the value of the group's
/// parameter, any other as a yes.
fn form_values(o: &OldForm, list: &[Parameter], variant: &str, options: &[String]) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    if !variant.is_empty() {
        m.insert(variant_param(o).to_string(), variant.to_string());
    }
    for k in options {
        match list.iter().find(|p| matches!(p.kind, Kind::Choice { .. }) && p.key != TYPE && !p.key.is_empty() && p.values.iter().any(|v| &v.key == k)) {
            Some(p) if !m.contains_key(&p.key) => m.insert(p.key.clone(), k.clone()),
            _ => m.insert(k.clone(), YES.into()),
        };
    }
    m
}

/// The variant and options of values made by [`form_values`].
fn form_choice(values: &BTreeMap<String, String>) -> (String, Vec<String>) {
    let mut variant = String::new();
    let mut options = Vec::new();
    for (k, v) in values {
        if v == YES {
            options.push(k.clone());
        } else if k == TYPE || k == super::COUNT_PARAMETER {
            variant.clone_from(v);
        } else if !v.is_empty() && v != NO {
            options.push(v.clone());
        }
    }
    (variant, options)
}

/// The parameter list of the form of variants and options `o`: the variants as the choice
/// [`TYPE`] (or the values of the number `count`), a group of options that exclude each other
/// as a choice, any other option as a yes / no (in its folder), the constants as fixed
/// numbers. A group always chosen or with a default of which `o` has no option of its own
/// (it lies in a base family) is a choice without values, likewise a folder.
pub fn from_form(o: &OldForm) -> Parameters {
    let mut list: Vec<Parameter> = Vec::new();
    let param = variant_param(o);
    let values: Vec<Value> = o.variants.iter().map(variant_value).collect();
    if let Some(c) = &o.count {
        let brings = Brings { part: c.part.clone(), plan_symbol: c.plan_symbol.clone(), schematic_symbol: c.schematic_symbol.clone(), ..Default::default() };
        let default = if c.default == 0 { String::new() } else { c.default.to_string() };
        list.push(Parameter { key: param.into(), name: c.name.clone(), kind: Kind::Count { min: c.min, max: c.max }, role: Role::Settable, values, default, brings, group: String::new(), group_key: String::new() });
    } else if !values.is_empty() {
        list.push(Parameter { key: TYPE.into(), name: String::new(), kind: Kind::Choice { exactly_one: true }, role: Role::Settable, values, default: String::new(), brings: Brings::default(), group: String::new(), group_key: String::new() });
    }
    let choice = |key: &str, group: &str| Parameter {
        key: key.into(),
        name: group.into(),
        kind: Kind::Choice { exactly_one: o.required.iter().any(|g| g == group) },
        role: Role::Settable,
        values: Vec::new(),
        default: o.defaults.get(group).cloned().unwrap_or_default(),
        brings: Brings::default(),
        group: String::new(),
        group_key: String::new(),
    };
    for x in &o.options {
        if x.group.is_empty() || o.together.contains(&x.group) {
            let (group, group_key) = if x.group.is_empty() { (String::new(), String::new()) } else { (x.group.clone(), x.parameter.clone()) };
            // Its one value has the name of the parameter.
            let value = Value { name: String::new(), ..option_value(x, YES, param) };
            list.push(Parameter { key: x.key.clone(), name: x.name.clone(), kind: Kind::YesNo, role: Role::Settable, values: vec![value], default: String::new(), brings: Brings::default(), group, group_key });
            continue;
        }
        let at = match list.iter().position(|p| matches!(p.kind, Kind::Choice { .. }) && p.key != TYPE && p.name == x.group) {
            Some(i) => i,
            None => {
                list.push(choice(&x.parameter, &x.group));
                list.len() - 1
            }
        };
        if list[at].key.is_empty() {
            list[at].key.clone_from(&x.parameter);
        }
        list[at].values.push(option_value(x, &x.key, param));
    }
    // Groups of a base family always chosen, with a default, or a folder.
    let choices: Vec<String> = o.required.iter().chain(o.defaults.keys()).filter(|g| !o.together.contains(g)).cloned().collect();
    for g in choices {
        if !list.iter().any(|p| matches!(p.kind, Kind::Choice { .. }) && p.key != TYPE && p.name == g) {
            list.push(choice(&key_of(&g), &g));
        }
    }
    for g in &o.together {
        if !list.iter().any(|p| p.kind == Kind::YesNo && &p.group == g) {
            list.push(Parameter { key: String::new(), name: String::new(), kind: Kind::YesNo, role: Role::Settable, values: Vec::new(), default: String::new(), brings: Brings::default(), group: g.clone(), group_key: String::new() });
        }
    }
    for (k, v) in &o.constants {
        list.push(Parameter { key: k.clone(), name: String::new(), kind: Kind::Number, role: Role::Fixed, values: Vec::new(), default: format!("{v}"), brings: Brings::default(), group: String::new(), group_key: String::new() });
    }
    let sets = o.combinations.iter().map(|c| ValueSet { values: form_values(o, &list, &c.variant, &c.options), part: c.part.clone() }).collect();
    let presets = o.presets.iter().map(|p| Preset { key: p.key.clone(), name: p.name.clone(), values: form_values(o, &list, &p.variant, &p.options) }).collect();
    Parameters { list, sets, presets }
}

/// The form of variants and options of parameter list `p` ([`from_form`] read back).
pub fn to_form(p: &Parameters) -> OldForm {
    let mut o = OldForm::default();
    let variant = |v: &Value| Variant { key: v.key.clone(), name: v.name.clone(), part: v.brings.part.clone(), plan_symbol: v.brings.plan_symbol.clone(), schematic_symbol: v.brings.schematic_symbol.clone(), values: v.brings.properties.clone() };
    let option = |key: &str, v: &Value, group: &str, parameter: &str| FamilyOption {
        key: key.into(),
        name: v.name.clone(),
        mark: v.brings.mark.clone(),
        accessory: v.brings.accessory.clone(),
        variants: fits_of(&v.available_for),
        change: v.brings.replaces,
        values: v.brings.properties.clone(),
        group: group.into(),
        parameter: parameter.into(),
    };
    for x in &p.list {
        match (&x.kind, x.role) {
            (_, Role::Computed) => {}
            (_, Role::Fixed) => {
                o.constants.insert(x.key.clone(), x.default.parse().unwrap_or(0.0));
            }
            (Kind::Count { min, max }, _) => {
                o.count = Some(Count { name: x.name.clone(), max: *max, min: *min, default: x.default.parse().unwrap_or(0), plan_symbol: x.brings.plan_symbol.clone(), schematic_symbol: x.brings.schematic_symbol.clone(), part: x.brings.part.clone() });
                o.variants.extend(x.values.iter().map(variant));
            }
            (Kind::Choice { .. }, _) if x.key == TYPE && x.name.is_empty() => o.variants.extend(x.values.iter().map(variant)),
            (Kind::Choice { exactly_one }, _) => {
                if *exactly_one {
                    o.required.push(x.name.clone());
                }
                if !x.default.is_empty() {
                    o.defaults.insert(x.name.clone(), x.default.clone());
                }
                o.options.extend(x.values.iter().map(|v| option(&v.key, v, &x.name, &x.key)));
            }
            (Kind::YesNo, _) => {
                if !x.group.is_empty() && !o.together.contains(&x.group) {
                    o.together.push(x.group.clone());
                }
                if let Some(v) = x.values.first() {
                    let mut opt = option(&x.key, v, &x.group, &x.group_key);
                    opt.name.clone_from(&x.name);
                    o.options.push(opt);
                }
            }
            (Kind::Number, _) => {}
        }
    }
    o.combinations = p.sets.iter().map(|s| {
        let (variant, options) = form_choice(&s.values);
        Combination { variant, options, part: s.part.clone() }
    }).collect();
    o.presets = p.presets.iter().map(|x| {
        let (variant, options) = form_choice(&x.values);
        crate::model::families::Preset { key: x.key.clone(), name: x.name.clone(), variant, options }
    }).collect();
    o
}

#[cfg(test)]
mod tests;
