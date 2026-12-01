//! Layers of a symbol: the graphics of the variants and options of a device family
//! drawn over the common graphics of the symbol, like the layers of a picture.
//!
//! The common graphics (`SymbolDef::prims`) are the bottom layer. A variant layer
//! builds on another variant (`base`) or on the common graphics alone; an option layer
//! is drawn over every variant or, when it names a variant, replaces the general layer
//! of its option for that variant. The order of the list is the order of drawing
//! (bottom first), so moving a layer up draws it over the others. An option layer that
//! `replaces` is a change: it is drawn instead of the layer of the variant.

use super::Prim;
use crate::geom::P;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerRole {
    #[default]
    Variant,
    Option,
}

/// A connection point a layer adds (a variant with more poles, an option with an
/// auxiliary contact).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayerPin {
    pub pos: P,
    pub label: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub internal: bool,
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
    /// Variant layers: further variants this one is drawn over (inheriting from several).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<String>,
    /// Option layers: drawn instead of the layer of the variant (a change), not over it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub replaces: bool,
    /// Connection points the layer adds to those of the symbol.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<LayerPin>,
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
    // The variants the chosen one is drawn over, down to the common graphics (each once).
    let mut todo = vec![chosen];
    while let Some(key) = todo.pop() {
        let Some(i) = layers.iter().position(|l| l.role == LayerRole::Variant && l.key == key && !key.is_empty()) else { continue };
        if on[i] {
            continue;
        }
        on[i] = true;
        todo.push(&layers[i].base);
        todo.extend(layers[i].more.iter().map(String::as_str));
    }
    for option in options {
        let own = layers.iter().position(|l| l.role == LayerRole::Option && &l.key == option && !l.variant.is_empty() && l.variant == chosen);
        let general = || layers.iter().position(|l| l.role == LayerRole::Option && &l.key == option && l.variant.is_empty());
        if let Some(i) = own.or_else(general) {
            on[i] = true;
            // A change takes the place of the variant's own layer.
            if layers[i].replaces {
                if let Some(v) = layers.iter().position(|l| l.role == LayerRole::Variant && l.key == chosen) {
                    on[v] = false;
                }
            }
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

/// The variants layer `i` is drawn over (its base first).
pub fn bases(l: &SymbolLayer) -> Vec<String> {
    std::iter::once(&l.base).chain(&l.more).filter(|k| !k.is_empty()).cloned().collect()
}

/// Lets layer `i` inherit from the variants `keys` (none: the common graphics only):
/// only from variant layers under it (before it in the list); others, and keys that
/// would draw it again (a cycle), are left out.
pub fn set_bases(layers: &mut [SymbolLayer], i: usize, keys: &[String]) {
    let Some(me) = layers.get(i).map(|l| l.key.clone()) else { return };
    let mut ok: Vec<String> = Vec::new();
    for k in keys {
        if ok.contains(k) || *k == me || !layers[..i].iter().any(|l| l.role == LayerRole::Variant && &l.key == k) {
            continue;
        }
        // A cycle: the variant `k` is drawn over `me` already.
        let over = visible(layers, k, &[]);
        if over.iter().any(|j| layers[*j].key == me) {
            continue;
        }
        ok.push(k.clone());
    }
    let l = &mut layers[i];
    l.base = ok.first().cloned().unwrap_or_default();
    l.more = ok.into_iter().skip(1).collect();
}

/// Marks the variant in the key of a symbol with layers: `key#variant+option+option`.
pub const VARIANT_MARK: char = '#';

/// Whether a layer adds connection points: then each variant is a symbol of its own.
pub fn has_pins(layers: &[SymbolLayer]) -> bool {
    layers.iter().any(|l| !l.pins.is_empty())
}

/// The key of symbol `base` as `variant` with `options`.
pub fn variant_key(base: &str, variant: &str, options: &[String]) -> String {
    let mut k = format!("{base}{VARIANT_MARK}{variant}");
    for o in options {
        k.push('+');
        k.push_str(o);
    }
    k
}

/// The symbol, variant and options of a key made by [`variant_key`].
pub fn parse_variant_key(key: &str) -> Option<(&str, &str, Vec<String>)> {
    let (base, rest) = key.split_once(VARIANT_MARK)?;
    let mut parts = rest.split('+');
    let variant = parts.next().unwrap_or_default();
    Some((base, variant, parts.filter(|o| !o.is_empty()).map(String::from).collect()))
}

/// The connection points the layers shown for a variant and options add, in their order.
pub fn pins<'a>(layers: &'a [SymbolLayer], variant: &str, options: &[String]) -> Vec<&'a LayerPin> {
    visible(layers, variant, options).into_iter().flat_map(|i| layers[i].pins.iter()).collect()
}

/// The connection point designations of a symbol changed from `old` to `new` (another
/// variant): a connection point at the same place keeps its designation in `labels`,
/// the others get those of `new`.
pub fn repin(old: &super::SymbolDef, new: &super::SymbolDef, labels: &[String]) -> Vec<String> {
    new.pins
        .iter()
        .map(|pin| old.pins.iter().position(|o| o.pos.same(pin.pos)).and_then(|i| labels.get(i)).cloned().unwrap_or_else(|| pin.label.to_string()))
        .collect()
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

/// The variant and options a layer is seen with while it is edited: a variant layer
/// alone, an option layer over its variant (or the first one).
pub fn context(layers: &[SymbolLayer], i: usize) -> (String, Vec<String>) {
    let Some(l) = layers.get(i) else { return (String::new(), Vec::new()) };
    match l.role {
        LayerRole::Variant => (l.key.clone(), Vec::new()),
        LayerRole::Option => {
            let variant = if l.variant.is_empty() { variant_of(layers, "").map(|v| v.key.clone()).unwrap_or_default() } else { l.variant.clone() };
            (variant, vec![l.key.clone()])
        }
    }
}

/// The graphics shown under layer `i` while it is edited: the common ones and the other
/// layers visible with it.
pub fn under(base: &[Prim], layers: &[SymbolLayer], i: usize) -> Vec<Prim> {
    let (variant, options) = context(layers, i);
    let mut all = base.to_vec();
    for j in visible(layers, &variant, &options).into_iter().filter(|j| *j != i) {
        all.extend(layers[j].prims.iter().cloned());
    }
    all
}

/// The graphics shown grey around the edited graphics while variant `variant` with
/// `options` is looked at: the common graphics and the visible layers, without the edited
/// layer (`None`: the common graphics are edited).
pub fn around(base: &[Prim], layers: &[SymbolLayer], edited: Option<usize>, variant: &str, options: &[String]) -> Vec<Prim> {
    let mut all = if edited.is_some() { base.to_vec() } else { Vec::new() };
    let mut shown = visible(layers, variant, options);
    if let Some(i) = edited {
        // The edited layer counts as shown: a change replaces the variant while it is edited.
        if !shown.contains(&i) {
            shown.push(i);
            shown.sort_unstable();
        }
    }
    for j in shown.into_iter().filter(|j| Some(*j) != edited) {
        all.extend(layers[j].prims.iter().cloned());
    }
    all
}

/// A key for a new layer: the next free number for a variant, `option<n>` for an option.
pub fn new_key(layers: &[SymbolLayer], role: LayerRole) -> String {
    (1..)
        .map(|n| if role == LayerRole::Variant { n.to_string() } else { format!("option{n}") })
        .find(|k| !layers.iter().any(|l| l.role == role && &l.key == k))
        .unwrap_or_default()
}

/// Gives a variant a new key; the layers building on it and the option layers drawn for
/// it follow.
pub fn rename_variant(layers: &mut [SymbolLayer], old: &str, new: &str) {
    for l in layers.iter_mut() {
        match l.role {
            LayerRole::Variant => {
                for k in std::iter::once(&mut l.key).chain(std::iter::once(&mut l.base)).chain(l.more.iter_mut()).filter(|k| *k == old) {
                    *k = new.into();
                }
            }
            LayerRole::Option if l.variant == old => l.variant = new.into(),
            _ => {}
        }
    }
}

/// Removes layer `i`: the variants building on a removed variant build on what it built
/// on, the option layers drawn only for it go too.
pub fn remove(layers: &mut Vec<SymbolLayer>, i: usize) {
    if i >= layers.len() {
        return;
    }
    let gone = layers.remove(i);
    if gone.role == LayerRole::Variant && !layers.iter().any(|l| l.role == LayerRole::Variant && l.key == gone.key) {
        layers.retain(|l| !(l.role == LayerRole::Option && l.variant == gone.key));
        for l in layers.iter_mut().filter(|l| l.role == LayerRole::Variant) {
            if l.base == gone.key {
                l.base = gone.base.clone();
            }
            if l.more.contains(&gone.key) {
                l.more.retain(|k| *k != gone.key);
                for k in std::iter::once(&gone.base).chain(&gone.more).filter(|k| !k.is_empty()) {
                    if *k != l.base && !l.more.contains(k) && *k != l.key {
                        l.more.push(k.clone());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
