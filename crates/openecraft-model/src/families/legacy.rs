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

use crate::model::families::DeviceFamily;
use crate::model::Project;
use openecraft_i18n::Lang;
use openecraft_parts::expr;
use openecraft_parts::rules::Rule;

/// The format of the families now: 1 the forms up to the unification, 2 with the
/// number written `count` everywhere.
pub const FORMAT: u32 = 2;

/// The names the number of family `f` (with the families of `prj` it builds on) may have
/// been written with in its conditions and formulas: the words of the number in every
/// language and the name of its number parameter in the four languages; all in lower case.
fn count_names(prj: &Project, f: &DeviceFamily) -> Vec<String> {
    let mut out: Vec<String> = expr::COUNT_WORDS.iter().filter(|w| **w != "count").map(|w| w.to_string()).collect();
    let mut names: Vec<String> = vec!["Number of pieces".into()];
    names.extend(f.count.iter().map(|c| c.name.clone()));
    if !f.parent.is_empty() {
        names.extend(super::lineage(prj, &f.parent).into_iter().filter_map(|x| x.count.as_ref().map(|c| c.name.clone())));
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
    }
    for c in &mut f.connections {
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

/// Every family of `prj` and the drawings of the families written in the form of now (see
/// the module). True when something changed.
pub fn upgrade(prj: &mut Project) -> bool {
    let mut changed = false;
    for i in 0..prj.property_db.families.len() {
        let mut f = prj.property_db.families[i].clone();
        if upgrade_family(prj, &mut f) {
            prj.property_db.families[i] = f;
            changed = true;
        }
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
    changed
}

#[cfg(test)]
mod tests;
