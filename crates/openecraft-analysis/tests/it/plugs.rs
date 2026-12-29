
use openecraft_core::model::*;
use crate::design_crate::plugs::{assign, pair_circuit, plug_part, sym};

#[test]
fn more_pins_than_the_parts_have_are_reported() {
    let mut prj = Project::default();
    pair_circuit(&mut prj);
    sym(&mut prj, "plug_pair", 140.0, 100.0, "-X10", "2");
    assign(&mut prj, "-X10", plug_part("ACME.PLUG1", 1));
    let an = openecraft_analysis::checked_analysis(&prj);
    assert!(an.issues.iter().any(|i| i.message() == "-X10: 2 pins used, the plug parts have 1"));
    // The generic function template check leaves plug pins to this one.
    assert!(!an.issues.iter().any(|i| i.message().contains("Plug pin")));
}

#[test]
fn plug_diagram_report() {
    let mut prj = Project::default();
    pair_circuit(&mut prj);
    let an = openecraft_analysis::checked_analysis(&prj);
    let t = &an.report(&prj, ReportKind::PlugDiagram).unwrap();
    assert_eq!(t.rows, vec![["-X10", "1", "=+24V", "-K1:A1", "+24V", "/1.3", ""].iter().map(|s| s.to_string()).collect::<Vec<_>>()]);
}
