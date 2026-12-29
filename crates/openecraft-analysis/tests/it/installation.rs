use openecraft_core::installation::*;

use openecraft_core::issue::Severity;
use openecraft_core::model::Project;
use crate::design_crate::installation::{before_wall, f2, room};

/// The problems (not infos) of the check that name one of `tags`.
fn problems_of(prj: &Project, tags: &[&String]) -> Vec<String> {
    let an = openecraft_analysis::checked_analysis(prj);
    an.issues.iter().filter(|i| i.severity != Severity::Info).map(|i| i.message()).filter(|m| tags.iter().any(|t| m.contains(t.as_str()))).collect()
}

#[test]
fn an_intermediate_switch_at_the_end_keeps_its_travellers_open() {
    let (mut prj, ri) = room();
    let f2 = f2(&prj);
    let a = { let q = before_wall(&prj, ri, 2, 200.0); add_device(&mut prj, &f2, "GEN.SW-2WAY-UP", ri, q, &Options::default()) }.unwrap();
    let opts = Options { from: Some(a.clone()), ..Default::default() };
    let k = { let q = before_wall(&prj, ri, 3, 200.0); add_device(&mut prj, &f2, "GEN.SW-INTER-UP", ri, q, &opts) }.unwrap();
    let s = prj.pages.iter().flat_map(|pg| &pg.symbols).find(|s| s.tag == k).unwrap();
    assert!(!s.values.contains_key(openecraft_core::netlist::UNUSED_PINS));
    assert!(problems_of(&prj, &[&k]).iter().any(|m| m.contains("Open connection point")));
}
