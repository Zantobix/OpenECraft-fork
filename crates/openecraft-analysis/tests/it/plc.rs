use openecraft_core::plc::*;
use openecraft_core::sample::demo_project;

use openecraft_core::model::*;
use crate::design_crate::plc::{nl, place};

#[test]
fn addresses_used_on_two_cards_are_reported() {
    let mut prj = demo_project();
    let s = prj.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()).find(|s| s.label == "I0.2").unwrap();
    s.tag = "-A3".into();
    s.label = "I0.0".into();
    let msgs: Vec<String> = openecraft_analysis::checked_analysis(&prj).issues.into_iter().map(|i| i.message()).collect();
    assert!(msgs.iter().any(|m| m == "PLC address I0.0 used on several cards: -A1, -A3"), "{msgs:#?}");
}

#[test]
fn addresses_used_twice_on_one_card_are_reported() {
    let mut prj = demo_project();
    let s = prj.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()).find(|s| s.label == "I0.2").unwrap();
    s.label = "I0.0".into();
    let msgs: Vec<String> = openecraft_analysis::checked_analysis(&prj).issues.into_iter().map(|i| i.message()).collect();
    assert!(msgs.iter().any(|m| m == "PLC address I0.0 used 2 times on card -A1"), "{msgs:#?}");
    // Analog words too.
    let mut prj = Project::default();
    let card = place(&mut prj, "plc_ai", None).tag;
    place(&mut prj, "plc_ai", Some(&card));
    prj.pages[0].symbols[1].label = "IW0".into();
    let dup = duplicate_addresses(&prj, &nl(&prj));
    assert_eq!(dup.len(), 1);
    assert_eq!((dup[0].0.as_str(), dup[0].1.len()), ("IW0", 2));
}

/// Roadmap 2.30 PR 4 (E-10-036): two points with one symbolic address in an address space.
#[test]
fn symbolic_addresses_used_twice_are_reported() {
    let mut prj = demo_project();
    let ids: Vec<u64> = ["I0.0", "I0.2"].iter().map(|a| prj.pages.iter().flat_map(|p| &p.symbols).find(|s| s.label == *a).unwrap().id).collect();
    prj.put_function_value(ids[0], "plc.symbolic", "Start");
    assert!(duplicate_symbols(&prj, &nl(&prj)).is_empty());
    prj.put_function_value(ids[1], "plc.symbolic", "start");
    let msgs: Vec<String> = openecraft_analysis::checked_analysis(&prj).issues.into_iter().map(|i| i.message()).collect();
    assert!(msgs.iter().any(|m| m == "Symbolic address Start used by 2 points: I0.0, I0.2"), "{msgs:#?}");
}
