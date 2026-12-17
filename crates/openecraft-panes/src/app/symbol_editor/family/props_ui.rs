//! The rows of the properties of an element drawn from the description of the families
//! (building block B10 of the unification: one window for every level, made from
//! `families::schema` and the fields of `openecraft_ui::fields`). The kind of a value gives
//! its field; the level gives which properties are shown and whether a value may be an
//! expression; a property that depends on another shows only for its values.

use openecraft_core::families::schema::{ElementKind, Level, Prop, Schema, Section, ValueType, View};
use openecraft_i18n::tr;
use openecraft_ui::fields;

/// The number field of a kind of value: its range, decimals and step.
pub fn number_spec(v: &ValueType) -> fields::Number {
    match *v {
        ValueType::Integer { min, max } => fields::Number { min: min.map(|n| n as f64), max: max.map(|n| n as f64), decimals: 0, step: 1.0 },
        ValueType::Number { min, max, decimals, .. } => fields::Number { min, max, decimals: decimals as usize, step: 10f64.powi(1 - i32::from(decimals.max(1))) },
        ValueType::Vector { positive, .. } => fields::Number { min: positive.then_some(0.001), max: None, decimals: 1, step: 1.0 },
        _ => fields::Number::default(),
    }
}

/// The numbers of a vector written `x; y; z`, as many as `axes` (missing ones 0).
pub fn vector_of(text: &str, axes: usize) -> Vec<f64> {
    let mut out: Vec<f64> = text.split(';').map(|t| t.trim().parse().unwrap_or(0.0)).take(axes).collect();
    out.resize(axes, 0.0);
    out
}

/// A vector written as the values store it (`x; y; z`).
pub fn vector_text(values: &[f64]) -> String {
    values.iter().map(|v| format!("{}", (v * 1000.0).round() / 1000.0)).collect::<Vec<_>>().join("; ")
}

/// Whether property `p` shows its value in an expression field at a level of rank `rank`: a
/// value of the kind of an expression, or a value that is no plain value of its kind where
/// expressions are allowed (B2.6).
pub fn as_expression(p: &Prop, rank: u8, value: &str) -> bool {
    matches!(p.value, ValueType::Expression(_)) || (p.expression_from.is_some_and(|r| rank >= r) && !value.trim().is_empty() && !p.value.accepts(value))
}

/// The field of property `p` with value `value` (as the values store it); whether it changed.
pub fn field(ui: &mut egui::Ui, p: &Prop, axes: &[&str], rank: u8, value: &mut String) -> bool {
    if as_expression(p, rank, value) {
        return fields::expression(ui, value, None);
    }
    let spec = number_spec(&p.value);
    let before = value.clone();
    match p.value {
        ValueType::Integer { min, max } => {
            let mut n: i64 = value.trim().parse().unwrap_or(0);
            if fields::integer(ui, &mut n, min, max) {
                *value = n.to_string();
            }
        }
        ValueType::Number { .. } => {
            let mut n: f64 = value.trim().parse().unwrap_or(0.0);
            if fields::number(ui, &mut n, &spec) {
                *value = format!("{n}");
            }
        }
        ValueType::Vector { .. } => {
            let mut v = vector_of(value, axes.len());
            if fields::vector(ui, &mut v, axes, &spec) {
                *value = vector_text(&v);
            }
        }
        ValueType::Choice(list) => {
            let shown: Vec<(String, String)> = list.iter().map(|(k, t)| (k.to_string(), tr(t).to_string())).collect();
            let mut v = value.clone();
            if fields::choice(ui, p.key, &mut v, &shown) {
                *value = v;
            }
        }
        ValueType::Bool => {
            let mut on = openecraft_parts::expr::truth(value).unwrap_or(false);
            if fields::yes_no(ui, &mut on) {
                *value = if on { "true" } else { "false" }.into();
            }
        }
        ValueType::Colour => {
            let hex = value.trim().trim_start_matches('#');
            let byte = |i: usize| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0);
            let mut c = [byte(0), byte(2), byte(4)];
            if fields::colour(ui, &mut c) {
                *value = fields::colour_text(c);
            }
        }
        ValueType::Text { .. } | ValueType::GroupRef | ValueType::Outline | ValueType::Expression(_) => {
            fields::text(ui, value);
        }
    }
    *value != before
}

/// The rows of the properties of an element of kind `kind` at level `level` in view `view`,
/// section by section, each with the value `get` gives; answers the properties changed with
/// their new values.
pub fn rows(ui: &mut egui::Ui, (schema, kind, level, view): (&Schema, ElementKind, &Level, &View), get: &dyn Fn(&str) -> String) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    let axes = schema.axes(view);
    let mut section: Option<Section> = None;
    for p in schema.shown_for(kind, level, view, get) {
        if section != Some(p.section) {
            section = Some(p.section);
            ui.label(egui::RichText::new(tr(p.section.title())).strong());
        }
        let mut value = get(p.key);
        let changed = fields::row(ui, tr(p.title), tr(p.tip), |ui| field(ui, p, axes, level.rank, &mut value));
        // A value outside its kind is refused, not taken (B2.2).
        if changed && (p.value.accepts(&value) || as_expression(p, level.rank, &value)) {
            out.push((p.key, value));
        }
    }
    out
}

#[cfg(test)]
mod tests;
