//! A drawing of a family built on another inherits element by element (review R59.2: "für 2d
//! und 3d gleich"), as the bodies of its 3D model do: the rule of a list built on another
//! (`openecraft_parts::inherit`) for its common graphics, the elements of each layer and its
//! connection points. The family keeps the whole drawing as it is drawn (every reader of a
//! symbol takes it so) and what it holds itself ([`Inherited`]); the rest follows the drawing
//! of its base family ([`settle`]). Deleting an element taken over hides it in this family
//! only; changing one makes only that one its own.

use super::{own_drawing, shown_drawing, stored, Drawing};
use crate::model::symlib::{UserPin, UserSymbol};
use crate::model::Project;
use crate::symbols::layers::Inherited;
use crate::symbols::{LayerRole, Prim, SymbolLayer};
use openecraft_parts::inherit::{apply, changes, Over};

/// The place of layer `l` among the layers of a drawing (its role, key and, of an option, the
/// variant it is drawn for), by which a drawing built on another finds it.
pub fn place(l: &SymbolLayer) -> String {
    match l.role {
        LayerRole::Variant => format!("v/{}", l.key),
        LayerRole::Option => format!("o/{}/{}", l.key, l.variant),
    }
}

/// The elements `prims` with their names `ids`.
fn items(prims: &[Prim], ids: &[String]) -> Vec<(String, Prim)> {
    prims.iter().enumerate().map(|(i, q)| (ids.get(i).cloned().unwrap_or_default(), q.clone())).collect()
}

fn unzip(list: Vec<(String, Prim)>) -> (Vec<Prim>, Vec<String>) {
    let (ids, prims) = list.into_iter().unzip();
    (prims, ids)
}

/// The elements at place `at` of drawing `u` (empty: the common graphics).
fn at_place(u: &UserSymbol, at: &str) -> Vec<(String, Prim)> {
    if at.is_empty() {
        return items(&u.prims, &u.ids);
    }
    u.layers.iter().find(|l| place(l) == at).map(|l| items(&l.prims, &l.ids)).unwrap_or_default()
}

/// The settings of layer `l` without its elements; what it hides or changes by name only.
fn settings(l: &SymbolLayer) -> SymbolLayer {
    let mut s = SymbolLayer { prims: Vec::new(), ids: Vec::new(), ..l.clone() };
    s.hides.iter_mut().filter(|e| !e.id.is_empty()).for_each(|e| e.index = 0);
    s.changes.iter_mut().filter(|c| !c.element.id.is_empty()).for_each(|c| c.element.index = 0);
    s
}

/// What drawing `u` holds besides its elements, layers and connection points (its letter,
/// function, rules, zero point on the wall).
fn rest(u: &UserSymbol) -> UserSymbol {
    UserSymbol { key: String::new(), name: String::new(), library: String::new(), sort_key: String::new(), prims: Vec::new(), ids: Vec::new(), pins: Vec::new(), layers: Vec::new(), inherited: None, ..u.clone() }
}

fn named(u: &UserSymbol) -> UserSymbol {
    let mut u = u.clone();
    u.name_elements();
    u
}

/// The drawing `which` of the base family family `key` builds on, as stored; `None` for a
/// family without a base or a base without that drawing.
pub fn base_of(prj: &Project, key: &str, which: Drawing) -> Option<UserSymbol> {
    let f = super::get(prj, key)?;
    if f.parent.is_empty() || f.parent == key {
        return None;
    }
    let sym = shown_drawing(prj, &f.parent, which);
    stored(prj, &sym).filter(|_| !sym.is_empty()).cloned()
}

/// What drawing `mine` of a family holds itself over the drawing `base` of its base family,
/// element by element; [`Inherited::whole`] where that cannot be said so (the elements taken
/// over in another order, as for the bodies: `openecraft_parts::inherit::changes`).
pub fn record(base: &UserSymbol, mine: &UserSymbol) -> Inherited {
    let (b, m) = (named(base), named(mine));
    let whole = Inherited { whole: true, ..Default::default() };
    let mut out = Inherited::default();
    for at in std::iter::once(String::new()).chain(m.layers.iter().map(place)) {
        let Some(c) = changes(&at_place(&b, &at), &at_place(&m, &at), |t| t.0.clone()) else { return whole };
        let named = |list: Vec<String>| list.into_iter().map(|id| [at.clone(), id]).collect::<Vec<_>>();
        out.changed.extend(named(c.changed));
        out.added.extend(named(c.added));
        out.hidden.extend(named(c.hidden));
    }
    for l in &m.layers {
        let at = place(l);
        if !b.layers.iter().any(|x| place(x) == at && settings(x) == settings(l)) {
            out.layers.push(at);
        }
    }
    let Some(c) = changes(&b.pins, &m.pins, |x| x.label.clone()) else { return whole };
    out.pins = c.changed.into_iter().chain(c.added).collect();
    out.hidden_pins = c.hidden;
    out.rest = rest(&b) != rest(&m);
    out
}

/// The drawing `mine` of a family built on the drawing `base` again from what it holds itself,
/// `rec`: every other element, layer and connection point as the base has it now.
pub fn resolved(base: &UserSymbol, mine: &UserSymbol, rec: &Inherited) -> UserSymbol {
    if rec.whole {
        return UserSymbol { inherited: Some(rec.clone()), ..mine.clone() };
    }
    let b = named(base);
    let mut m = named(mine);
    let rec = renamed_added(&b, &mut m, rec);
    let over = |at: &str, list: &[(String, Prim)]| -> Vec<Over<String, (String, Prim)>> {
        let own = rec.changed.iter().chain(&rec.added).filter(|k| k[0] == at).filter_map(|k| list.iter().find(|t| t.0 == k[1]).map(|t| (k[1].clone(), Some(t.clone()))));
        own.chain(rec.hidden.iter().filter(|k| k[0] == at).map(|k| (k[1].clone(), None))).collect()
    };
    let mut out = if rec.rest { m.clone() } else { UserSymbol { key: m.key.clone(), name: m.name.clone(), library: m.library.clone(), sort_key: m.sort_key.clone(), ..b.clone() } };
    (out.prims, out.ids) = unzip(apply(&at_place(&b, ""), &over("", &at_place(&m, "")), |t| t.0.clone()));
    let mut layers: Vec<SymbolLayer> = m
        .layers
        .iter()
        .map(|l| {
            let at = place(l);
            let from = b.layers.iter().find(|x| place(x) == at);
            let mut n = match from {
                Some(x) if !rec.layers.contains(&at) => x.clone(),
                _ => l.clone(),
            };
            (n.prims, n.ids) = unzip(apply(&at_place(&b, &at), &over(&at, &items(&l.prims, &l.ids)), |t| t.0.clone()));
            n
        })
        .collect();
    // A layer the base gained meanwhile (the family's own values follow, `sync`).
    layers.extend(b.layers.iter().filter(|x| !m.layers.iter().any(|l| place(l) == place(x))).cloned());
    out.layers = layers;
    let pins: Vec<Over<String, UserPin>> = rec.pins.iter().filter_map(|k| m.pins.iter().find(|x| &x.label == k).map(|x| (k.clone(), Some(x.clone())))).chain(rec.hidden_pins.iter().map(|k| (k.clone(), None))).collect();
    out.pins = apply(&b.pins, &pins, |x| x.label.clone());
    out.inherited = Some(rec);
    out.name_elements();
    out
}

/// Record `rec` with the elements added in drawing `m` whose names the base `b` took meanwhile
/// renamed in `m` (they stay added, not changes of the base's new elements).
fn renamed_added(b: &UserSymbol, m: &mut UserSymbol, rec: &Inherited) -> Inherited {
    let mut rec = rec.clone();
    let all = |u: &UserSymbol| u.ids.iter().chain(u.layers.iter().flat_map(|l| l.ids.iter())).cloned().collect::<Vec<String>>();
    let taken = all(b);
    let first = taken.iter().chain(all(m).iter()).filter_map(|i| i.strip_prefix('e')?.parse::<u64>().ok()).max().unwrap_or(0) + 1;
    for (next, k) in (first..).zip(rec.added.iter_mut().filter(|k| taken.contains(&k[1]))) {
        let new = format!("e{next}");
        let ids = if k[0].is_empty() { Some(&mut m.ids) } else { m.layers.iter_mut().find(|l| place(l) == k[0]).map(|l| &mut l.ids) };
        if let Some(id) = ids.and_then(|ids| ids.iter_mut().find(|i| **i == k[1])) {
            id.clone_from(&new);
        }
        for l in &mut m.layers {
            l.hides.iter_mut().chain(l.changes.iter_mut().map(|c| &mut c.element)).filter(|e| e.id == k[1]).for_each(|e| e.id.clone_from(&new));
        }
        k[1] = new;
    }
    rec
}

/// The drawing `which` of family `key` taken from its base again where it does not hold it
/// itself (a drawing of a file from before without a record is read as it is: what equals
/// the base is taken over from now on).
fn refresh(prj: &mut Project, key: &str, which: Drawing) {
    let sym = own_drawing(prj, key, which);
    let Some(base) = base_of(prj, key, which).filter(|b| !sym.is_empty() && b.key != sym) else { return };
    let Some(i) = prj.symbols.iter().position(|u| u.key == sym) else { return };
    let mine = &prj.symbols[i];
    let rec = mine.inherited.clone().unwrap_or_else(|| record(&base, mine));
    let now = resolved(&base, mine, &rec);
    if now != prj.symbols[i] {
        prj.symbols[i] = now;
    }
}

/// Every drawing of a family built on another as its base draws it now, bases first ([`refresh`]).
pub fn settle(prj: &mut Project) {
    let keys: Vec<String> = super::super::tree_order(&prj.property_db.families.iter().collect::<Vec<_>>()).into_iter().filter(|f| !f.parent.is_empty()).map(|f| f.key.clone()).collect();
    for key in keys {
        for which in Drawing::ALL {
            refresh(prj, &key, which);
        }
    }
}

/// The elements at place `at` (empty: the common graphics, else [`place`] of a layer) of drawing
/// `mine` of family `key` changed against the drawing `which` of its base family, by their index
/// there (review P21: marked green as a body changed in the family, the one rule
/// `openecraft_parts::inherit::changed`); none for a family without a base.
pub fn changed(prj: &Project, key: &str, which: Drawing, mine: &UserSymbol, at: &str) -> Vec<usize> {
    let Some(base) = base_of(prj, key, which).filter(|b| b.key != mine.key) else { return Vec::new() };
    let list = at_place(&named(mine), at);
    let keys = openecraft_parts::inherit::changed(&at_place(&named(&base), at), &list, |t| t.0.clone());
    list.iter().enumerate().filter(|(_, t)| keys.contains(&t.0)).map(|(i, _)| i).collect()
}

/// After the drawings of family `key` were changed: what each holds itself is worked out
/// again against the drawing of its base (an element made like the base again is taken over
/// again), and the families built on it follow ([`settle`]).
pub fn edited(prj: &mut Project, key: &str) {
    for which in Drawing::ALL {
        let sym = own_drawing(prj, key, which);
        let Some(base) = base_of(prj, key, which).filter(|b| !sym.is_empty() && b.key != sym) else { continue };
        if let Some(u) = prj.symbols.iter_mut().find(|u| u.key == sym && !u.inherited.as_ref().is_some_and(|r| r.whole)) {
            u.inherited = Some(record(&base, u));
        }
    }
    settle(prj);
}

/// `change` made to the drawings of family `key` with what they take over settled before and
/// worked out after (the one way of the editor and of the commands).
pub fn editing<R>(prj: &mut Project, key: &str, change: impl FnOnce(&mut Project) -> R) -> R {
    settle(prj);
    let r = change(prj);
    edited(prj, key);
    r
}

/// The elements of the base family that drawing `which` of family `key` hides (deleted there:
/// hidden in this family only, review R59.2), each as `[place, id]` with its element.
pub fn hidden(prj: &Project, key: &str, which: Drawing) -> Vec<([String; 2], Prim)> {
    let sym = own_drawing(prj, key, which);
    let (Some(u), Some(base)) = (prj.symbols.iter().find(|u| !sym.is_empty() && u.key == sym), base_of(prj, key, which)) else { return Vec::new() };
    let Some(rec) = u.inherited.as_ref().filter(|r| !r.whole) else { return Vec::new() };
    let b = named(&base);
    rec.hidden.iter().filter_map(|k| at_place(&b, &k[0]).into_iter().find(|t| t.0 == k[1]).map(|(_, q)| (k.clone(), q))).collect()
}

/// Drawing `which` of family `key` with the element `at` of its base shown again (taken over);
/// `None` when it does not hide it.
pub fn shown_again(prj: &Project, key: &str, which: Drawing, at: &[String; 2]) -> Option<UserSymbol> {
    let sym = own_drawing(prj, key, which);
    let u = prj.symbols.iter().find(|u| !sym.is_empty() && u.key == sym)?;
    let base = base_of(prj, key, which)?;
    let mut rec = u.inherited.clone().filter(|r| !r.whole && r.hidden.contains(at))?;
    rec.hidden.retain(|k| k != at);
    Some(resolved(&base, u, &rec))
}

/// Drawing `which` of family `key` taking over its base again: its own changes and added
/// elements gone and, with `all`, what it hides shown again; `None` when nothing changes.
pub fn taken_back(prj: &Project, key: &str, which: Drawing, all: bool) -> Option<UserSymbol> {
    let sym = own_drawing(prj, key, which);
    let u = prj.symbols.iter().find(|u| !sym.is_empty() && u.key == sym)?;
    let base = base_of(prj, key, which)?;
    let rec = u.inherited.as_ref()?;
    let none = Inherited { hidden: if all { Vec::new() } else { rec.hidden.clone() }, ..Default::default() };
    (*rec != none || rec.whole).then(|| resolved(&base, u, &none))
}

#[cfg(test)]
mod tests;
