use openecraft_analysis::checks;
use openecraft_core::model::*;
use openecraft_core::netlist::Netlist;
use openecraft_core::wirenum::*;
use crate::design_crate::wirenum::looped;

#[test]
fn the_check_accepts_different_numbers_on_the_wires_of_a_connection_only_when_numbered_per_wire() {
    let mut prj = looped();
    let (open, bridged) = (Netlist::build(&prj, false), Netlist::build(&prj, true));
    renumber(&mut prj, &open, &bridged, false);
    prj.wire_numbering.per = NumberPer::Wire;
    renumber(&mut prj, &open, &bridged, false);
    // Different numbers on the wires of one connection are what was asked for.
    let issues = checks::check_wires(&prj, &bridged, &open, &[]);
    assert!(!issues.iter().any(|i| i.message().contains("Different wire numbers")), "{:?}", issues.iter().map(|i| i.message()).collect::<Vec<_>>());
    prj.wire_numbering.per = NumberPer::Connection;
    let issues = checks::check_wires(&prj, &bridged, &open, &[]);
    assert!(issues.iter().any(|i| i.message().contains("Different wire numbers")));
}
