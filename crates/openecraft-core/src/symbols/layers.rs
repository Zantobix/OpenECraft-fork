//! Layers of a symbol: the graphics of the variants and options of a device family
//! drawn over the common graphics of the symbol, like the layers of a picture.
//!
//! The common graphics (`SymbolDef::prims`) are the bottom layer. A variant layer
//! builds on another variant (`base`) or on the common graphics alone; an option layer
//! is drawn over every variant or, when it names a variant, replaces the general layer
//! of its option for that variant. The order of the list is the order of drawing
//! (bottom first), so moving a layer up draws it over the others.

use super::Prim;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerRole {
    #[default]
    Variant,
    Option,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SymbolLayer {
    /// Key of the variant or the option (the same as in the device family).
    pub key: String,
    pub name: String,
    pub role: LayerRole,
    /// Option layers: the variant this layer is drawn for; empty = every variant.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub variant: String,
    /// Variant layers: the variant this one is drawn over; empty = the common graphics.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub base: String,
    pub prims: Vec<Prim>,
}

/// The variant shown for `variant`: the layer of that key, otherwise the first variant layer.
pub fn variant_of<'a>(layers: &'a [SymbolLayer], variant: &str) -> Option<&'a SymbolLayer> {
    let mut list = layers.iter().filter(|l| l.role == LayerRole::Variant);
    let first = list.clone().next();
    list.find(|l| l.key == variant).or(first)
}

/// Indices of the layers drawn for a variant and options, bottom first.
pub fn visible(layers: &[SymbolLayer], variant: &str, options: &[String]) -> Vec<usize> {
    let mut on = vec![false; layers.len()];
    let chosen = variant_of(layers, variant).map(|l| l.key.as_str()).unwrap_or_default();
    // The chain of variants from the chosen one down to the common graphics.
    let mut key = chosen;
    let mut seen = 0;
    while !key.is_empty() && seen <= layers.len() {
        let Some(i) = layers.iter().position(|l| l.role == LayerRole::Variant && l.key == key) else { break };
        if on[i] {
            break;
        }
        on[i] = true;
        key = &layers[i].base;
        seen += 1;
    }
    for option in options {
        let own = layers.iter().position(|l| l.role == LayerRole::Option && &l.key == option && !l.variant.is_empty() && l.variant == chosen);
        let general = || layers.iter().position(|l| l.role == LayerRole::Option && &l.key == option && l.variant.is_empty());
        if let Some(i) = own.or_else(general) {
            on[i] = true;
        }
    }
    (0..layers.len()).filter(|i| on[*i]).collect()
}

/// The graphics drawn for a variant and options: the common ones and the visible layers.
pub fn prims<'a>(base: &'a [Prim], layers: &[SymbolLayer], variant: &str, options: &[String]) -> Cow<'a, [Prim]> {
    let shown = visible(layers, variant, options);
    if shown.is_empty() {
        return Cow::Borrowed(base);
    }
    let mut all = base.to_vec();
    for i in shown {
        all.extend(layers[i].prims.iter().cloned());
    }
    Cow::Owned(all)
}

/// Keys of the variants and of the options a symbol draws.
pub fn keys(layers: &[SymbolLayer], role: LayerRole) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for l in layers.iter().filter(|l| l.role == role) {
        if !out.contains(&l.key.as_str()) {
            out.push(&l.key);
        }
    }
    out
}

#[cfg(test)]
mod tests;
