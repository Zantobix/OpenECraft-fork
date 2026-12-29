use openecraft_analysis::reports;
use openecraft_core::panel::rack::*;
use openecraft_core::panel::Face;
use crate::design_crate::panel_rack::rack;

#[test]
fn the_rack_elevation_lists_the_units_from_the_top() {
    let (mut prj, r) = rack();
    mount_in_rack(&mut prj, r, "GEN.RK-SERVER-2U", Some(10)).unwrap();
    mount_in_rack(&mut prj, r, "-KF1", None).unwrap();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let t = reports::table(&prj, &an, openecraft_core::model::ReportKind::RackElevation);
    let rows: Vec<(&str, &str, &str)> = t.rows.iter().map(|r| (r[1].as_str(), r[2].as_str(), r[3].as_str())).collect();
    assert_eq!(rows, [("42", "-KF1", "TEST.KF1-0"), ("11 – 10", "", "GEN.RK-SERVER-2U"), ("39 / 42 U", "", "")]);
}

#[test]
fn the_rack_elevation_lists_the_rear_after_the_front() {
    let (mut prj, r) = rack();
    mount_in_rack(&mut prj, r, "-KF1", Some(42)).unwrap();
    mount_in_rack_on(&mut prj, r, "GEN.RK-BLANK-1U", Some(7), Face::Rear).unwrap();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let t = reports::table(&prj, &an, openecraft_core::model::ReportKind::RackElevation);
    let rows: Vec<(&str, &str, &str)> = t.rows.iter().map(|r| (r[1].as_str(), r[3].as_str(), r[4].as_str())).collect();
    assert_eq!(rows[0].0, "42");
    assert_eq!(rows[1], ("41 / 42 U", "", "free"));
    assert_eq!((rows[2].0, rows[2].1), ("7 (rear)", "GEN.RK-BLANK-1U"));
    assert_eq!(rows[3], ("41 / 42 U", "", "free on the rear"));
    assert_eq!(rows.len(), 4);
}
