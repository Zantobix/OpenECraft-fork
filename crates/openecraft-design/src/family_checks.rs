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

/// The connections of family `key` that lie away from its 3D model, with how far (mm), the
/// farthest of their copies (Mock 32: "connection outside"): the point and the model as the
/// editor and a placed device show them for the base configuration (rules on the place,
/// repeats and the zero point included), so that the check and the drawing area agree. The
/// list of the problems and the hints on the drawing area read it.
pub fn outside(prj: &Project, key: &str) -> Vec<(usize, f32)> {
    let base = families::choice(prj, key, "1", &[]);
    let values = families::body_values(prj, &base);
    let mut mesh = openecraft_parts::bodies::mesh(&families::bodies_of(prj, key), &values);
    if mesh.vertices.is_empty() {
        return Vec::new();
    }
    families::shift_to_zero(&mut mesh, families::zero_in(prj, key, &values));
    let (lo, hi) = mesh.bounds();
    let mut far: Vec<(usize, f32)> = Vec::new();
    for (i, _, q) in families::connection_points_indexed(prj, &base) {
        let off = (0..3).map(|a| (lo[a] - q[a]).max(q[a] - hi[a]).max(0.0)).fold(0.0, f32::max);
        if off > OUTSIDE {
            match far.iter_mut().find(|(j, _)| *j == i) {
                Some(x) => x.1 = x.1.max(off),
                None => far.push((i, off)),
            }
        }
    }
    far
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
    let list = families::connections_of(prj, key);
    for (i, off) in outside(prj, key) {
        v.push(crate::issue!(Severity::Warning, None, "Family {}: the connection {} lies {} mm outside the 3D model", family, list[i].name, format!("{off:.0}")));
    }
    // B16.2 (cross-check after review R60): what a drawing of the family reads (the values and
    // variants its layers are drawn for) that the family does not supply, and a connection
    // without its point in the schematic symbol.
    for which in [drawings::Drawing::Schematic, drawings::Drawing::Plan] {
        let sym = drawings::own_drawing(prj, key, which);
        let Some(u) = prj.symbols.iter().find(|u| !sym.is_empty() && u.key == sym) else { continue };
        let read: Vec<String> = u.layers.iter().flat_map(|l| std::iter::once(&l.key).chain([&l.variant, &l.base]).chain(&l.more)).filter(|n| !n.is_empty()).cloned().collect();
        let mut missing: Vec<String> = names(&read).into_iter().filter(|n| !known(n)).collect();
        missing.dedup();
        for n in missing {
            v.push(match which {
                drawings::Drawing::Schematic => crate::issue!(Severity::Warning, None, "Family {}: the schematic symbol reads {}, which the family does not supply", family, n),
                drawings::Drawing::Plan => crate::issue!(Severity::Warning, None, "Family {}: the installation plan symbol reads {}, which the family does not supply", family, n),
            });
        }
        if which != drawings::Drawing::Schematic {
            continue;
        }
        let labels: Vec<&str> = u.pins.iter().map(|x| x.label.as_str()).chain(u.layers.iter().flat_map(|l| l.pins.iter().map(|x| x.label.as_str()))).collect();
        for c in list.iter().filter(|c| !labels.contains(&c.name.as_str())) {
            v.push(crate::issue!(Severity::Info, None, "Family {}: the connection {} has no point in the schematic symbol", family, c.name));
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

/// What the editor offers beside a problem of a family to remedy it (Mock 32, review R47.25):
/// the place where it is mended.
#[derive(Clone, Debug, PartialEq)]
pub enum Fix {
    /// The connection (its place in the list of the family) to move onto the model.
    Connection(usize),
    /// The value (key of the option) to give an element or a change.
    Value(String),
    /// The choice (its group) to give a default: in the parameters of the overview.
    Default(String),
}

/// The remedy of problem `issue` of family `key`, as [`problems_of`] reported it.
pub fn fix_of(prj: &Project, key: &str, issue: &Issue) -> Option<Fix> {
    let crate::issue::IssueText::Template { key: template, args } = &issue.text else { return None };
    let what = args.get(1)?;
    match *template {
        "Family {}: the connection {} lies {} mm outside the 3D model" => families::connections_of(prj, key).iter().position(|c| &c.name == what).map(Fix::Connection),
        "Family {}: the value {} has no element and no change yet" => families::options(prj, key).into_iter().find(|(x, o)| &families::name_of(x, &o.name) == what).map(|(_, o)| Fix::Value(o.key.clone())),
        "Family {}: the choice {} of exactly one value has no default" => Some(Fix::Default(what.clone())),
        _ => None,
    }
}

/// How far a connection may lie beside the 3D model (mm).
const OUTSIDE: f32 = 1.0;

#[cfg(test)]
mod tests;
