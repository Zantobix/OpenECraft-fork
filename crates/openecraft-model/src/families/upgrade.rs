//! What families and their drawings of earlier versions hold in another form, brought into
//! the form of today when a project or the library is opened (and the built-in drawings when
//! they are read): variants keyed with a number get a key that is no number, every element
//! the command *Convert to curve* converts is a curve with handles (B13.11), and the bodies
//! of a family that used the setting "Cuts" are put in the order that cuts the same (B7.3).

use super::{count_def, lineage, params, variants};
use crate::model::families::DeviceFamily;
use crate::model::Project;

/// Brings the families of `prj` and their drawings into the form of today; gives how many
/// things changed (0 for a project of today: it is then left as it is).
pub fn upgrade(prj: &mut Project) -> usize {
    let mut n = number_keys(prj);
    let drawings: Vec<String> = prj.property_db.families.iter().flat_map(|f| [f.schematic.clone(), f.plan.clone()]).filter(|k| !k.is_empty()).collect();
    for u in prj.symbols.iter_mut().filter(|u| drawings.contains(&u.key)) {
        n += crate::symlib::curves(u);
    }
    for f in &mut prj.property_db.families {
        n += usize::from(old_cuts(f));
    }
    n
}

/// The bodies of family `f` that used the setting "Cuts" put in order (B7.3,
/// [`openecraft_parts::bodies::order_old_cuts`]); whether there was one.
pub fn old_cuts(f: &mut DeviceFamily) -> bool {
    let mut found = false;
    if let Some(list) = f.bodies.as_mut() {
        found |= openecraft_parts::bodies::order_old_cuts(list).0;
    }
    // What a family changes of the bodies of its base family keeps its place there: the
    // setting alone goes.
    for b in &mut f.body_overrides {
        found |= b.old_cuts.take().is_some() | !std::mem::take(&mut b.old_cut_list).is_empty();
        let before = b.rules.len();
        b.rules.retain(|r| r.field != openecraft_parts::rules::CUTS);
        found |= b.rules.len() != before;
    }
    found
}

/// Variants of the families of the project keyed with a number ("1", "2"), which is a number
/// of pieces (P22), keyed `variant1`, `variant2`; everything naming them follows: the
/// families built on them, their drawings, order number patterns and the devices of the
/// project. A family with a number of pieces keeps its numbers. Gives how many were renamed.
fn number_keys(prj: &mut Project) -> usize {
    let mut n = 0;
    for i in 0..prj.property_db.families.len() {
        let key = prj.property_db.families[i].key.clone();
        if count_def(prj, &key).is_some() {
            continue;
        }
        let own = params::own(&prj.property_db.families[i]);
        let numbers: Vec<String> = own.list.iter().filter(|p| p.key == params::TYPE && p.role == params::Role::Settable).flat_map(|p| &p.values).map(|v| v.key.clone()).filter(|k| !k.trim().is_empty() && !crate::symbols::layers::own_variant_key(k)).collect();
        if numbers.is_empty() {
            continue;
        }
        let mut taken: Vec<String> = variants(prj, &key).into_iter().map(|(_, v)| v.key).collect();
        let renames: Vec<(String, String)> = numbers
            .into_iter()
            .map(|old| {
                let new = (1..).map(|m| if m == 1 { format!("variant{}", old.trim()) } else { format!("variant{}_{m}", old.trim()) }).find(|k| !taken.contains(k)).unwrap_or_default();
                taken.push(new.clone());
                (old, new)
            })
            .collect();
        n += renames.len();
        rename(prj, &key, &renames);
    }
    n
}

/// Variants `renames` (old key, new key) of family `key` renamed wherever they are named.
fn rename(prj: &mut Project, key: &str, renames: &[(String, String)]) {
    // The families built on it (and itself), with the keys of all their variants for the
    // order number patterns, which put the key in the number.
    let built: Vec<String> = prj.property_db.families.iter().map(|f| f.key.clone()).filter(|k| lineage(prj, k).iter().any(|f| f.key == key)).collect();
    let keys: Vec<String> = built.iter().flat_map(|k| variants(prj, k)).map(|(_, v)| v.key).collect();
    for f in prj.property_db.families.iter_mut().filter(|f| built.contains(&f.key)) {
        for (old, new) in renames {
            // A generic part made for the variant keeps its number.
            if f.key == key {
                let generic = super::generic_part(key, old);
                let p = params::own_mut(f);
                for v in p.list.iter_mut().filter(|p| p.key == params::TYPE).flat_map(|p| p.values.iter_mut()).filter(|v| v.key == *old && v.brings.part.is_empty()) {
                    v.brings.part.clone_from(&generic);
                }
            }
            params::own_mut(f).follow_variant(old, new);
        }
        f.pattern = pattern_with(&f.pattern, renames, &keys);
        for s in &mut f.series {
            s.pattern = pattern_with(&s.pattern, renames, &keys);
        }
    }
    let drawings: Vec<String> = prj.property_db.families.iter().filter(|f| built.contains(&f.key)).flat_map(|f| [f.schematic.clone(), f.plan.clone()]).filter(|k| !k.is_empty()).collect();
    for u in prj.symbols.iter_mut().filter(|u| drawings.contains(&u.key)) {
        for (old, new) in renames {
            crate::symbols::layers::rename_variant(&mut u.layers, old, new);
        }
    }
    let rooms = prj.layout.enclosures.iter_mut().filter(|e| e.is_room()).flat_map(|e| e.items.iter_mut()).map(|i| &mut i.family);
    for c in prj.devices.values_mut().map(|d| &mut d.family).chain(rooms).filter(|c| built.contains(&c.family)) {
        if let Some(v) = c.values.get_mut(params::TYPE) {
            if let Some((_, new)) = renames.iter().find(|(old, _)| old == v) {
                v.clone_from(new);
            }
        }
    }
}

/// Order number pattern `pattern` giving the same numbers with the variants `renames`
/// renamed: `{variant}` (the key itself) becomes the list of the old keys of all variants
/// `keys`, a list `{variant:1=03}` names the new keys.
fn pattern_with(pattern: &str, renames: &[(String, String)], keys: &[String]) -> String {
    if !pattern.contains("{variant") {
        return pattern.to_string();
    }
    let new_of = |k: &str| renames.iter().find(|(old, _)| old == k.trim()).map_or_else(|| k.trim().to_string(), |(_, new)| new.clone());
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let place = &rest[open + 1..open + close];
        rest = &rest[open + close + 1..];
        let list: Option<Vec<(String, String)>> = if place == "variant" {
            let old: Vec<&str> = keys.iter().map(|k| renames.iter().find(|(_, new)| new == k).map_or(k.as_str(), |(old, _)| old.as_str())).collect();
            Some(old.iter().map(|k| (new_of(k), k.to_string())).collect())
        } else {
            place.strip_prefix("variant:").map(|l| l.split(',').filter_map(|e| e.split_once('=')).map(|(k, v)| (new_of(k), v.trim().to_string())).collect())
        };
        match list {
            Some(l) => {
                out.push_str("{variant:");
                out.push_str(&l.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(","));
                out.push('}');
            }
            None => {
                out.push('{');
                out.push_str(place);
                out.push('}');
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests;
