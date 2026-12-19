//! Checks of the device families of a project (concept v2, Mock 32): a condition that
//! names no value of the family, two values of one choice that are never chosen
//! together, a value that changes nothing, a choice of exactly one without a default and
//! a connection beside the 3D model.
//! The editor shows them for the family edited, the check `device_families` for all the
//! project's own families, the command `family_problems` for one: one list (building block
//! B16), with what keeps a family from being defined, rules that cannot be read and the
//! hints on rules (never true, never in effect, as exact as another).

use crate::families::{self, drawings};
use crate::issue::{Issue, Severity};
use crate::model::Project;

/// The problems of the project's own families (the built-in ones are checked by their
/// tests).
pub fn problems(prj: &Project) -> Vec<Issue> {
    prj.property_db.families.iter().flat_map(|f| problems_of(prj, &f.key)).collect()
}

/// The terms of condition `when` (`ip55`, `!usb`, `a|b`): the names they use, without `!`.
fn names(when: &[String]) -> Vec<String> {
    when.iter().flat_map(|t| t.split('|')).map(|t| t.trim().trim_start_matches('!').trim().to_string()).filter(|t| !t.is_empty()).collect()
}

/// Whether `name` is a number of pieces or a comparison (`count>1`, `count=2`).
fn counted(name: &str) -> bool {
    name.starts_with("count") || name.chars().next().is_some_and(|c| c.is_ascii_digit())
}

/// The problems of family `key`.
pub fn problems_of(prj: &Project, key: &str) -> Vec<Issue> {
    let Some(f) = families::get(prj, key) else { return Vec::new() };
    let family = families::name_of(f, &f.name);
    let options = families::options(prj, key);
    // A family the others build on may name the values of the families built on it.
    let below: Vec<&str> = families::all(prj).into_iter().filter(|d| families::lineage(prj, &d.key).iter().any(|x| x.key == key)).map(|d| d.key.as_str()).collect();
    let keys: Vec<String> = below.iter().flat_map(|d| families::options(prj, d)).map(|(_, o)| o.key.clone()).collect();
    let variants: Vec<String> = below.iter().flat_map(|d| families::variants(prj, d)).map(|(_, v)| v.key.clone()).collect();
    let constants: Vec<String> = families::lineage(prj, key).iter().flat_map(|x| families::params::own(x).constants().into_keys()).collect();
    let known = |n: &str| keys.iter().any(|k| k == n) || variants.iter().any(|v| v == n) || constants.iter().any(|c| c == n) || counted(n);
    // Read as Advanced shows them (S10): the conditions stored as rules are checked as before.
    let bodies = families::rules::bodies_view(prj, key);
    let groups: Vec<_> = families::lineage(prj, key).into_iter().flat_map(|x| x.groups.iter()).collect();
    // Every condition with the name of what it belongs to.
    let mut conditions: Vec<(String, Vec<String>)> = Vec::new();
    for b in &bodies {
        conditions.push((b.name.clone(), b.when.clone()));
        for c in &b.changes {
            conditions.push((b.name.clone(), c.when.clone()));
        }
    }
    for g in &groups {
        conditions.push((g.name.clone(), g.when.clone()));
    }
    for c in families::rules::connections_view(prj, key) {
        conditions.push((c.name.clone(), c.when.clone()));
    }
    let mut v = Vec::new();
    for (what, when) in &conditions {
        for n in names(when).iter().filter(|n| !known(n)) {
            v.push(crate::issue!(Severity::Error, None, "Family {}: {} is visible when {}, which is no value of the family", family, what, n));
        }
        // Two values of one choice in one condition (both required): never chosen together.
        let wanted: Vec<&str> = when.iter().map(|t| t.trim()).filter(|t| !t.contains('|') && !t.starts_with('!')).collect();
        for (i, a) in wanted.iter().enumerate() {
            for b in &wanted[i + 1..] {
                let group = |k: &str| options.iter().find(|(_, o)| o.key == k).map(|(_, o)| o.group.clone()).filter(|g| !g.is_empty());
                if group(a).is_some() && group(a) == group(b) && a != b {
                    let name = |k: &str| options.iter().find(|(_, o)| o.key == k).map_or_else(|| k.to_string(), |(x, o)| families::name_of(x, &o.name));
                    v.push(crate::issue!(Severity::Warning, None, "Family {}: {} is visible with {} and {} together, which are never chosen together", family, what, name(a), name(b)));
                }
            }
        }
    }
    // A value nothing is drawn for and that changes nothing.
    let layer_keys: Vec<String> = [drawings::Drawing::Schematic, drawings::Drawing::Plan]
        .into_iter()
        .filter_map(|w| drawings::stored(prj, &drawings::drawing_of(prj, key, w)))
        .flat_map(|u| u.layers.iter().flat_map(|l| std::iter::once(l.key.clone()).chain(l.when.iter().cloned())))
        .collect();
    let used: Vec<String> = conditions.iter().flat_map(|(_, w)| names(w)).chain(names(&layer_keys)).collect();
    for (x, o) in &options {
        let drawn = !o.mark.is_empty() || !o.accessory.is_empty() || !o.values.is_empty();
        if !drawn && !used.iter().any(|u| u == &o.key) {
            v.push(crate::issue!(Severity::Info, None, "Family {}: the value {} has no element and no change yet", family, families::name_of(x, &o.name)));
        }
    }
    // A choice of exactly one needs a value chosen when a device chose none.
    let required: Vec<String> = families::lineage(prj, key).into_iter().flat_map(|x| families::params::own(x).required()).collect();
    let defaults: Vec<String> = families::lineage(prj, key).into_iter().flat_map(|x| families::params::own(x).defaults().into_keys()).collect();
    for g in required.iter().filter(|g| !defaults.contains(g)) {
        if options.iter().any(|(_, o)| o.group == *g) {
            v.push(crate::issue!(Severity::Warning, None, "Family {}: the choice {} of exactly one value has no default", family, g));
        }
    }
    // A connection placed in 3D away from the model (Mock 32: "connection outside").
    let mut values = families::body_values(prj, &families::choice(prj, key, "1", &[]));
    values.insert(families::COUNT_PARAMETER.into(), 1.0);
    let mesh = openecraft_parts::bodies::mesh(&bodies, &values);
    if !mesh.vertices.is_empty() {
        let (lo, hi) = mesh.bounds();
        for (i, c) in families::connections_of(prj, key).iter().enumerate() {
            let Some(q) = c.at.and_then(|_| families::connection_point(prj, key, i)) else { continue };
            if (0..3).any(|a| q[a] < lo[a] - OUTSIDE || q[a] > hi[a] + OUTSIDE) {
                v.push(crate::issue!(Severity::Warning, None, "Family {}: the connection {} lies outside the 3D model", family, c.name));
            }
        }
    }
    // B16.2: what keeps the family from being defined, rules that cannot be read and the
    // hints on the rules of each setting, the same the rule window and the overview show.
    if let Err(e) = families::validate(prj, f) {
        v.push(crate::issue!(Severity::Error, None, "Family {}: {}", family, e));
    }
    for (t, name) in families::rules::targets(prj, key) {
        for r in families::rules::of(prj, key, &t) {
            let when = Some(&r.when).filter(|w| !w.trim().is_empty()).and_then(|w| openecraft_parts::expr::parse(w).err());
            for e in when.into_iter().chain(families::rules::value_error(&t, &r)) {
                v.push(crate::issue!(Severity::Error, None, "Family {}: a rule of {} on {}: {}", family, name, r.field, families::rules::message(&e)));
            }
        }
    }
    // The hints hold for the values of the family itself: none for a base family that is not
    // placed, and on rules taken over unchanged from the base family only there.
    let values = families::rules::values(prj, &families::choice(prj, key, "1", &[]));
    let own = |l: &families::rules::Listed| {
        let t = families::rules::targets(prj, key).into_iter().find(|(t, n)| *n == l.name && families::rules::of(prj, key, t).iter().any(|r| r.field == l.field && r.when == l.when)).map(|(t, _)| t);
        t.is_some_and(|t| f.parent.is_empty() || families::rules::of(prj, &f.parent, &t) != families::rules::of(prj, key, &t))
    };
    for l in families::rules::list(prj, key, &values).into_iter().filter(|_| families::placeable(prj, key)).filter(own) {
        for h in &l.hints {
            let i = crate::issue!(Severity::Warning, None, "Family {}: a rule of {} on {}: {}", family, l.name, l.field, h);
            let read = crate::issue!(Severity::Error, None, "Family {}: a rule of {} on {}: {}", family, l.name, l.field, h);
            if !v.contains(&i) && !v.contains(&read) {
                v.push(i);
            }
        }
    }
    v.dedup();
    v
}

/// How far a connection may lie beside the 3D model (mm).
const OUTSIDE: f32 = 1.0;

#[cfg(test)]
mod tests;
