//! The reader of the forms the families had in the test versions of the family editor
//! (concept of the unification, part 8 and appendix E): run once when a library or a
//! project is opened, it writes what it finds in the form of now, so that the rest of the
//! program knows only that one. It stays in the fork until the libraries and projects of
//! the test versions are opened and saved once; it is not a part of the pull request.
//!
//! Done so far:
//! - A-R52.2: the number is `count` in every condition and formula, whatever word or name it
//!   was written with before (`Anzahl`, `Stückzahl`, `{Number of outlets}`, the name of the
//!   number of a family in any of the four languages).
//! - B7.3 (R53.13, concept part 7): what a body cuts is decided by the order of the bodies
//!   alone. The setting "Cuts" (all, the group, chosen bodies, the same condition) and the
//!   mark "not cut away" become an order: every body a cutter cut lies before it, every other
//!   one after it. The new order is taken only where the 3D model stays the same for every
//!   combination of the values; otherwise the family is left as it was.
//! - B7.2 (concept part 7): the bodies of a group lie together in the stack, at the place of
//!   its lowest member or else of its highest, where the 3D model stays the same.
//! - B7: every body has a key of its own (`Body::id`, its name where that is free); a change
//!   of a derived family that named a body of its base by its name means it by that key.
//! - B4.7: every group of options keeps the key of its parameter (`FamilyOption::parameter`),
//!   made once from its name; a copy of a built-in family keeps the keys of the built-in one
//!   in whatever language it was made.
//! - B6 (R53.6): a connection follows the number of pieces as a body does (a mode, how many
//!   times, a step per view); "once per piece" (`per_piece`, and a rule on it) becomes the
//!   mode `per_piece` (a rule "no" the mode `once`).
//! - Groups per drawing (decision 18.12.2026): a group belongs to the 3D model or to one
//!   drawing. The empty copies the editor of before made in the other ones (a group of the
//!   same name in the 3D model and both drawings) are taken away.
//! - B26: a device remembers the value of each parameter (`FamilyChoice::values`) instead
//!   of a variant and a list of options; on the way the choices of two older forms of the
//!   built-in families are brought up to date (outdoor socket outlets as a family of their
//!   own, the hinged lid as an option beside the degree of protection).

use crate::model::families::{DeviceFamily, FamilyChoice};
use crate::model::Project;
use openecraft_i18n::Lang;
use openecraft_parts::bodies::{Body, Join};
use openecraft_parts::expr;
use openecraft_parts::rules::Rule;

/// The format of the families now: 1 the forms up to the unification, 2 with the
/// number written `count` everywhere and what is cut decided by the order of the bodies,
/// 3 with the key of the parameter of each group of options and of each body kept, 4 with
/// the parameters as one list (B4) instead of variants, options, number, groups, defaults,
/// constants, presets and combinations.
pub const FORMAT: u32 = 4;

/// Whether body `b` is cut by an older setting of its own or of another body.
fn cut_by_setting(b: &Body) -> bool {
    b.cuts.is_some() || b.uncut || !b.cut_list.is_empty() || b.rules.iter().any(|r| r.field == openecraft_parts::rules::CUTS || r.field == openecraft_parts::rules::UNCUT)
}

/// `bodies` in an order in which each body that cuts takes away from exactly the bodies it
/// cut with the settings "Cuts" and "not cut away" (B7.3), those settings left out; the
/// order of before is kept as far as it can be. `None` when no order does it (two cutters
/// that want each other's bodies the other way round) or when rules change the settings.
pub fn cut_in_order(bodies: &[Body]) -> Option<Vec<Body>> {
    if bodies.iter().any(|b| b.rules.iter().any(|r| r.field == openecraft_parts::rules::CUTS || r.field == openecraft_parts::rules::UNCUT)) {
        return None;
    }
    let n = bodies.len();
    // `before[i]` holds the bodies that have to come before body i.
    let mut before: Vec<Vec<usize>> = vec![Vec::new(); n];
    let unions: Vec<usize> = (0..n).filter(|&i| bodies[i].join == Join::Union).collect();
    let others: Vec<usize> = (0..n).filter(|&i| bodies[i].join != Join::Union).collect();
    for &c in &others {
        let c_body = &bodies[c];
        for &u in &unions {
            let cut = match (c_body.join, c_body.cuts) {
                (Join::Difference, Some(_)) => openecraft_parts::bodies::cut_by(c_body, &bodies[u]),
                (Join::Difference, None) => u < c && !bodies[u].uncut,
                _ => u < c,
            };
            if cut {
                before[c].push(u);
            } else {
                before[u].push(c);
            }
        }
    }
    // A body that keeps only what is common to it and the bodies before it among the
    // cutters as before; cutters among themselves may change places (their cuts do not
    // depend on each other).
    for (k, &a) in others.iter().enumerate() {
        for &b in &others[k + 1..] {
            if bodies[a].join == Join::Intersection || bodies[b].join == Join::Intersection {
                before[b].push(a);
            }
        }
    }
    let mut done = vec![false; n];
    let mut order = Vec::with_capacity(n);
    while order.len() < n {
        let next = (0..n).find(|&i| !done[i] && before[i].iter().all(|&j| done[j]))?;
        done[next] = true;
        order.push(next);
    }
    Some(
        order
            .into_iter()
            .map(|i| {
                let mut b = bodies[i].clone();
                b.cuts = None;
                b.cut_list.clear();
                b.uncut = false;
                b
            })
            .collect(),
    )
}

/// What the 3D model of family `key` of `prj` comes to for every combination of its values
/// (every variant or number with every subset of up to ten options): bounds, volume and the
/// area of each colour, to compare two forms of a family.
fn models(prj: &Project, key: &str) -> Vec<String> {
    let variants: Vec<String> = match super::count_range(prj, key) {
        Some((min, max, _)) => (min.max(1)..=max.max(min.max(1))).map(|n| n.to_string()).collect(),
        None => super::variants(prj, key).into_iter().map(|(_, v)| v.key.clone()).collect(),
    };
    let options: Vec<String> = super::options(prj, key).into_iter().map(|(_, o)| o.key.clone()).take(10).collect();
    let mut out = Vec::new();
    for v in if variants.is_empty() { vec![String::new()] } else { variants } {
        for mask in 0u32..(1 << options.len()) {
            let chosen: Vec<String> = options.iter().enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|(_, o)| o.clone()).collect();
            let c = super::choice(prj, key, &v, &chosen);
            let Some((_, mesh)) = super::model(prj, &c, [80.0, 80.0, 40.0]) else {
                out.push("-".into());
                continue;
            };
            let (lo, hi) = mesh.bounds();
            let mut volume = 0.0f64;
            let mut area: std::collections::BTreeMap<[u8; 3], f64> = Default::default();
            for (i, t) in mesh.triangles.iter().enumerate() {
                let [a, b, cc] = t.map(|k| mesh.vertices[k as usize].map(|x| x as f64));
                let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let w = [cc[0] - a[0], cc[1] - a[1], cc[2] - a[2]];
                let nrm = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
                *area.entry(mesh.colors.get(i).copied().unwrap_or_default()).or_default() += 0.5 * (nrm[0] * nrm[0] + nrm[1] * nrm[1] + nrm[2] * nrm[2]).sqrt();
                volume += (a[0] * (b[1] * cc[2] - b[2] * cc[1]) - a[1] * (b[0] * cc[2] - b[2] * cc[0]) + a[2] * (b[0] * cc[1] - b[1] * cc[0])) / 6.0;
            }
            let areas: Vec<String> = area.iter().filter(|(_, a)| **a > 0.05).map(|(c, a)| format!("{c:?}:{:.0}", a)).collect();
            out.push(format!("{:.1?} {:.1?} {:.0} {}", lo, hi, volume, areas.join(",")));
        }
    }
    out
}

/// Family `i` of `prj` with what its bodies cut decided by their order (see the module),
/// where that keeps its 3D model; true when it changed.
fn cuts_to_order(prj: &mut Project, i: usize) -> bool {
    let f = &prj.property_db.families[i];
    let Some(list) = f.bodies.as_ref().filter(|l| l.iter().any(cut_by_setting)) else { return false };
    let Some(ordered) = cut_in_order(list) else { return false };
    let key = f.key.clone();
    let before = models(prj, &key);
    let old = std::mem::replace(prj.property_db.families[i].bodies.as_mut().expect("bodies"), ordered);
    if models(prj, &key) == before {
        true
    } else {
        prj.property_db.families[i].bodies = Some(old);
        false
    }
}

/// Family `i` of `prj` with the bodies of each group lying together in the stack (B7.2,
/// concept part 7), where that keeps its 3D model: the group at the place of its lowest
/// member, else of its highest; true when it changed. Where neither keeps the model the order
/// stays as it was (a group then lies apart until it is moved as a block).
fn groups_together(prj: &mut Project, i: usize) -> bool {
    use openecraft_parts::stack;
    let f = &prj.property_db.families[i];
    let Some(list) = f.bodies.as_ref() else { return false };
    let keys: Vec<&str> = list.iter().map(|b| b.group.as_str()).collect();
    if stack::together_already(&keys) {
        return false;
    }
    let orders = [stack::together(&keys, stack::Keep::Lowest), stack::together(&keys, stack::Keep::Highest)];
    let key = f.key.clone();
    let before = models(prj, &key);
    let old = prj.property_db.families[i].bodies.clone().expect("bodies");
    for order in orders {
        let mut list = old.clone();
        stack::permute(&mut list, &order);
        prj.property_db.families[i].bodies = Some(list);
        if models(prj, &key) == before {
            return true;
        }
    }
    prj.property_db.families[i].bodies = Some(old);
    false
}

/// Family `i` of `prj` with its groups apart (see the module): the groups of its bodies and
/// the group layers of the drawings it has of its own that hold nothing and are named as a
/// group of one of the others taken away; true when it changed.
fn groups_apart(prj: &mut Project, i: usize) -> bool {
    use super::drawings::{own_drawing, Drawing};
    use openecraft_parts::stack::copies_of_other_stacks;
    let key = prj.property_db.families[i].key.clone();
    let syms: Vec<Option<usize>> = Drawing::ALL.iter().map(|w| { let s = own_drawing(prj, &key, *w); prj.symbols.iter().position(|u| !s.is_empty() && u.key == s) }).collect();
    let layer_names = |prj: &Project, d: Option<usize>| -> Vec<String> { d.map(|d| prj.symbols[d].layers.iter().filter(|l| l.group).map(|l| l.name.clone()).collect()).unwrap_or_default() };
    let body_names: Vec<String> = prj.property_db.families[i].groups.iter().map(|g| g.name.clone()).collect();
    let mut changed = false;
    // The groups of the bodies, against those of both drawings.
    {
        let elsewhere: Vec<String> = syms.iter().flat_map(|d| layer_names(prj, *d)).collect();
        let f = &prj.property_db.families[i];
        let used = |g: &str| f.bodies.iter().flatten().any(|b| b.group == g) || f.groups.iter().any(|x| x.parent == g);
        let empty: Vec<bool> = f.groups.iter().map(|g| !used(&g.key)).collect();
        let names: Vec<&str> = body_names.iter().map(String::as_str).collect();
        let gone = copies_of_other_stacks(&names, &empty, &elsewhere.iter().map(String::as_str).collect::<Vec<_>>());
        if !gone.is_empty() {
            let f = &mut prj.property_db.families[i];
            let mut k = 0;
            f.groups.retain(|_| { k += 1; !gone.contains(&(k - 1)) });
            changed = true;
        }
    }
    // The group layers of each drawing, against the 3D model and the other drawing.
    for (n, d) in syms.iter().enumerate() {
        let Some(d) = *d else { continue };
        let mut elsewhere = body_names.clone();
        elsewhere.extend(syms.iter().enumerate().filter(|(m, _)| *m != n).flat_map(|(_, o)| layer_names(prj, *o)));
        let u = &prj.symbols[d];
        let groups: Vec<usize> = (0..u.layers.len()).filter(|&k| u.layers[k].group).collect();
        let names: Vec<&str> = groups.iter().map(|&k| u.layers[k].name.as_str()).collect();
        let empty: Vec<bool> = groups.iter().map(|&k| u.layers[k].prims.is_empty() && u.layers[k].pins.is_empty()).collect();
        let gone: Vec<usize> = copies_of_other_stacks(&names, &empty, &elsewhere.iter().map(String::as_str).collect::<Vec<_>>()).into_iter().map(|g| groups[g]).collect();
        if !gone.is_empty() {
            let mut k = 0;
            prj.symbols[d].layers.retain(|_| { k += 1; !gone.contains(&(k - 1)) });
            changed = true;
        }
    }
    changed
}

/// The names the number of family `f` (with the families of `prj` it builds on) may have
/// been written with in its conditions and formulas: the words of the number in every
/// language and the name of its number parameter in the four languages; all in lower case.
fn count_names(prj: &Project, f: &DeviceFamily) -> Vec<String> {
    let mut out: Vec<String> = expr::COUNT_WORDS.iter().filter(|w| **w != "count").map(|w| w.to_string()).collect();
    let mut names: Vec<String> = vec!["Number of pieces".into()];
    names.extend(super::params::own(f).count().map(|c| c.name));
    if !f.parent.is_empty() {
        names.extend(super::lineage(prj, &f.parent).into_iter().filter_map(|x| super::params::own(x).count().map(|c| c.name)));
    }
    for n in names.into_iter().filter(|n| !n.trim().is_empty()) {
        out.push(n.to_lowercase());
        for lang in [Lang::En, Lang::De, Lang::Fr, Lang::Es] {
            out.push(openecraft_i18n::with_lang(lang, || super::translated(&n)).to_lowercase());
        }
    }
    out.sort();
    out.dedup();
    out
}

/// `src` with every name of `names` (lower case) written `count`.
fn counted(src: &str, names: &[String]) -> String {
    expr::rename_by(src, |n| names.contains(&n.trim().to_lowercase()).then(|| "count".to_string()))
}

fn rules(list: &mut [Rule], names: &[String]) {
    for r in list {
        r.when = counted(&r.when, names);
        r.value = counted(&r.value, names);
    }
}

fn terms(list: &mut [String], names: &[String]) {
    for t in list {
        *t = counted(t, names);
    }
}

/// Family `f` written in the form of now (see the module); `prj` holds the families it
/// builds on. True when something changed.
pub fn upgrade_family(prj: &Project, f: &mut DeviceFamily) -> bool {
    let before = f.clone();
    // B4.7: every group of options keeps the key of its parameter from now on; B4: the
    // parameters are stored as one list from now on (both by `keep_parameter_keys`).
    let inherited = super::inherited_parameter_keys(prj, f);
    super::keep_parameter_keys(f, &inherited);
    // B7: every body keeps a key of its own; overrides by name are resolved once.
    super::keep_family_body_ids(prj, f);
    let names = count_names(prj, f);
    for b in f.bodies.iter_mut().flatten().chain(f.body_overrides.iter_mut()) {
        terms(&mut b.when, &names);
        for x in [&mut b.repeat, &mut b.shift, &mut b.grow, &mut b.raise] {
            *x = counted(x, &names);
        }
        for x in &mut b.steps {
            *x = counted(x, &names);
        }
        for c in &mut b.changes {
            terms(&mut c.when, &names);
        }
        rules(&mut b.rules, &names);
        one_mode_key(&mut b.rules);
    }
    for c in &mut f.connections {
        repeat_of_connection(c);
        terms(&mut c.when, &names);
        for m in &mut c.moved {
            terms(&mut m.when, &names);
        }
        rules(&mut c.rules, &names);
    }
    for g in &mut f.groups {
        terms(&mut g.when, &names);
        rules(&mut g.rules, &names);
    }
    for z in &mut f.zero_at {
        terms(&mut z.when, &names);
    }
    rules(&mut f.zero_rules, &names);
    *f != before
}

/// Connection `c` with its older "once per piece" as the mode it follows the number with
/// (B6.1), the same for a rule on it.
fn repeat_of_connection(c: &mut crate::model::families::Connection) {
    use openecraft_parts::rules as r;
    if std::mem::take(&mut c.per_piece) && c.mode.is_empty() {
        c.mode = openecraft_parts::repeat::Mode::PerPiece.key().to_string();
    }
    for x in c.rules.iter_mut().filter(|x| x.field == r::PER_PIECE) {
        x.field = r::MODE.to_string();
        let mode = if expr::truth(&x.value).unwrap_or(false) { openecraft_parts::repeat::Mode::PerPiece } else { openecraft_parts::repeat::Mode::Once };
        x.value = mode.key().to_string();
    }
}

/// Rules on how an element follows the number with the one key of each way (B6.1: `piece`,
/// the older key of a body, is `per_piece` as for a connection).
fn one_mode_key(list: &mut [openecraft_parts::rules::Rule]) {
    for x in list.iter_mut().filter(|x| x.field == openecraft_parts::rules::MODE) {
        if x.value.trim() == "piece" {
            x.value = openecraft_parts::repeat::Mode::PerPiece.key().to_string();
        }
    }
}

/// Family and options of a choice of an older form brought up to date: outdoor socket
/// outlets, once a family of their own built on type F, are type F with the options of the
/// preset (surface-mounted, hinged lid, IP55); a hinged lid, once an option of its own beside
/// the degree of protection (review R31.8), is part of IP44 or IP55 (a lid alone: IP44).
pub fn upgraded(prj: &Project, family: &str, options: &[String]) -> (String, Vec<String>) {
    let mut family = family.to_string();
    let mut options = options.to_vec();
    let in_order = |family: &str, chosen: &[String]| -> Vec<String> { super::options(prj, family).into_iter().map(|(_, o)| o.key.clone()).filter(|k| chosen.contains(k)).collect() };
    if family == "socket.outdoor" && super::get(prj, "socket.outdoor").is_none() {
        family = "socket.schuko".into();
        for k in ["lid", "ip55", "surface"] {
            if !options.iter().any(|o| o == k) {
                options.push(k.into());
            }
        }
        options = in_order(&family, &options);
    }
    let has = |k: &str| super::options(prj, &family).iter().any(|(_, o)| o.key == k);
    if options.iter().any(|o| o == "lid") && !has("lid") && has("ip44") {
        options.retain(|o| o != "lid");
        if !options.iter().any(|o| o == "ip44" || o == "ip55") {
            options.push("ip44".into());
        }
        options = in_order(&family, &options);
    }
    (family, options)
}

/// `c` in the form of now (B26): its variant and options of before as the values of the
/// parameters of its family; `None` when it has that form already.
pub fn choice_now(prj: &Project, c: &FamilyChoice) -> Option<FamilyChoice> {
    if c.old_variant.is_empty() && c.old_options.is_empty() {
        return None;
    }
    let (family, options) = upgraded(prj, &c.family, &c.old_options);
    let mut values = super::values_for(prj, &family, &c.old_variant, &options);
    values.extend(c.values.clone());
    Some(FamilyChoice { family, values, text: c.text.clone(), series: c.series.clone(), ..Default::default() })
}

/// The choices of the devices and of the items of the panel layout and of its macros (those
/// of the project and of the standards) in the form of now; true when one changed.
fn choices(prj: &mut Project) -> bool {
    let mut changed = false;
    let mut now = |prj: &Project, c: &mut FamilyChoice| {
        if let Some(n) = choice_now(prj, c) {
            *c = n;
            changed = true;
        }
    };
    let mut devices = std::mem::take(&mut prj.devices);
    for d in devices.values_mut() {
        now(prj, &mut d.family);
    }
    prj.devices = devices;
    let mut layout = std::mem::take(&mut prj.layout);
    for it in layout.enclosures.iter_mut().flat_map(|e| e.items.iter_mut()).chain(layout.macros.iter_mut().flat_map(|m| m.items.iter_mut())) {
        now(prj, &mut it.family);
    }
    prj.layout = layout;
    let mut standards = std::mem::take(&mut prj.standards);
    for it in standards.libraries.values_mut().flat_map(|l| l.macros.iter_mut()).flat_map(|m| m.items.iter_mut()) {
        now(prj, &mut it.family);
    }
    prj.standards = standards;
    changed
}

/// Every family of `prj` and the drawings of the families written in the form of now (see
/// the module), and the choices of its devices. True when something changed.
pub fn upgrade(prj: &mut Project) -> bool {
    let mut changed = false;
    for i in 0..prj.property_db.families.len() {
        let mut f = prj.property_db.families[i].clone();
        if upgrade_family(prj, &mut f) {
            prj.property_db.families[i] = f;
            changed = true;
        }
    }
    for i in 0..prj.property_db.families.len() {
        changed |= cuts_to_order(prj, i);
        changed |= groups_together(prj, i);
        changed |= groups_apart(prj, i);
    }
    // S10: the conditions and changes by a value of the bodies, connections and zero point
    // stored as rules, once (the layers of Advanced are a view of them, `rules::view`).
    for i in 0..prj.property_db.families.len() {
        changed |= super::rules::family_to_rules(prj, i) > 0;
    }
    // The drawings: the rules on their elements and the conditions of their layers, with
    // the names of the number of the family that draws with them.
    let drawn: Vec<(String, Vec<String>)> = prj
        .property_db
        .families
        .iter()
        .flat_map(|f| {
            let names = count_names(prj, f);
            [f.plan.clone(), f.schematic.clone()].into_iter().filter(|k| !k.is_empty()).map(move |k| (k, names.clone()))
        })
        .collect();
    for (key, names) in drawn {
        let Some(u) = prj.symbols.iter_mut().find(|u| u.key == key) else { continue };
        let before = (u.rules.clone(), u.layers.iter().map(|l| l.when.clone()).collect::<Vec<_>>());
        for r in &mut u.rules.list {
            r.rule.when = counted(&r.rule.when, &names);
            r.rule.value = counted(&r.rule.value, &names);
        }
        for l in &mut u.layers {
            terms(&mut l.when, &names);
        }
        changed |= before != (u.rules.clone(), u.layers.iter().map(|l| l.when.clone()).collect::<Vec<_>>());
    }
    // S10: the layers of the values of the own drawings stored as rules, once (Advanced
    // shows them as layers, `rules::view`).
    for i in 0..prj.property_db.families.len() {
        changed |= super::rules::drawings_of_family_to_rules(prj, i) > 0;
    }
    changed | choices(prj)
}

#[cfg(test)]
mod tests;
