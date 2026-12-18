//! Checks of the device families of a project (concept v2, Mock 32): a condition that
//! names no value of the family, two values of one choice that are never chosen
//! together, a value that changes nothing, a choice of exactly one without a default and
//! a connection beside the 3D model.
//! The editor shows them for the family edited, the check `device_families` for all the
//! project's own families.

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
    let bodies: Vec<_> = families::bodies_of(prj, key).iter().map(|b| families::rules::body_view(prj, key, b)).collect();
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
    for c in families::connections_of(prj, key) {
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
    v.dedup();
    v
}

/// How far a connection may lie beside the 3D model (mm).
const OUTSIDE: f32 = 1.0;

#[cfg(test)]
mod tests;
