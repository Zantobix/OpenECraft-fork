use super::*;
use crate::model::symlib::UserSymbol;
use crate::model::families::{Count, OldForm, Variant};
use crate::model::DeviceData;
use crate::geom::P;
use crate::symbols::Prim;
use openecraft_parts::bodies::{Body, Join, Shape};

/// A family of an earlier version with the variants `keys` (as files of before P22 had them)
/// put into `prj` as it was read, without the checks of a new family.
fn old_family(prj: &mut Project, key: &str, parent: &str, keys: &[&str], count: bool) {
    let variants = keys.iter().map(|k| Variant { key: (*k).into(), name: format!("Size {k}"), ..Default::default() }).collect();
    let form = OldForm { variants, count: count.then(|| Count { max: 2, min: 1, default: 1, ..Default::default() }), ..Default::default() };
    let f = params::with_form(DeviceFamily { key: key.into(), name: key.into(), parent: parent.into(), pattern: if parent.is_empty() { "BOX-{variant}".into() } else { String::new() }, ..Default::default() }, form);
    prj.property_db.families.push(f);
}

#[test]
fn variants_keyed_with_a_number_are_renamed_when_opened_and_devices_follow() {
    // Decision of 25.12.2026 (P22): a number is a number of pieces; variants of the user's own
    // families keyed "1", "2" become "variant1", "variant2", the devices keep their variant
    // and their order number.
    let mut prj = Project::default();
    old_family(&mut prj, "user.box", "", &["1", "2", "big"], false);
    old_family(&mut prj, "user.box_child", "user.box", &[], false);
    let before = super::super::resolve(&prj, "user.box", "2", &[]).unwrap().part;
    for (tag, fam) in [("-X1", "user.box"), ("-X2", "user.box_child")] {
        let d = DeviceData { family: super::super::choice(&prj, fam, "2", &[]), ..Default::default() };
        prj.devices.insert(tag.into(), d);
    }
    assert!(upgrade(&mut prj) >= 2);
    let keys: Vec<String> = variants(&prj, "user.box").into_iter().map(|(_, v)| v.key).collect();
    assert_eq!(keys, ["variant1", "variant2", "big"]);
    for tag in ["-X1", "-X2"] {
        assert_eq!(prj.devices.get(tag).unwrap().family.variant(), "variant2", "{tag}");
    }
    assert_eq!(super::super::resolve(&prj, "user.box", "variant2", &[]).unwrap().part, before, "same order number");
    // The order number pattern gives the numbers of before.
    let pattern = &prj.property_db.families[0].pattern;
    assert_eq!([super::super::product_number(pattern, "variant2", &[]), super::super::product_number(pattern, "big", &[])], ["BOX-2", "BOX-big"]);
    assert_eq!(upgrade(&mut prj), 0, "a project of today stays as it is");
}

#[test]
fn numbers_of_pieces_keep_their_numbers() {
    let mut prj = Project::default();
    old_family(&mut prj, "user.strip", "", &["1", "2"], true);
    let before = prj.property_db.families.clone();
    upgrade(&mut prj);
    assert_eq!(prj.property_db.families, before);
    assert!(super::super::count_range(&prj, "user.strip").is_some());
}

#[test]
fn the_built_in_families_have_no_number_as_a_variant_key() {
    let prj = Project::default();
    for f in super::super::builtin().iter().filter(|f| count_def(&prj, &f.key).is_none()) {
        for (_, v) in variants(&prj, &f.key) {
            assert!(crate::symbols::layers::own_variant_key(&v.key), "{}: {}", f.key, v.key);
        }
    }
}

#[test]
fn every_element_the_command_converts_is_a_curve_when_opened() {
    // B13.11 (decision of 25.12.2026): the same way as "Convert to curve"; a text stays.
    let mut prj = Project::default();
    old_family(&mut prj, "user.lamp", "", &["a"], false);
    prj.property_db.families[0].plan = "user.lamp:plan".into();
    let pts = vec![P { x: 0.0, y: 0.0 }, P { x: 4.0, y: 0.0 }, P { x: 4.0, y: 4.0 }];
    let prims = vec![
        Prim::Line { a: P { x: 0.0, y: 0.0 }, b: P { x: 2.0, y: 1.0 }, dashed: crate::symbols::Dash::Dashed, color: None, width: 0.0 },
        Prim::Poly { pts: pts.clone(), closed: false, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 },
        Prim::Circle { c: P { x: 1.0, y: 1.0 }, r: 2.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 },
        Prim::Text { pos: P { x: 0.0, y: 0.0 }, text: "L".into(), size: 2.5, anchor: crate::symbols::Anchor::Left, angle: None, color: None, valign: Default::default(), width_factor: 1.0 },
    ];
    let expected: Vec<Prim> = prims.iter().map(|q| crate::symlib::selection::to_curve(q, true).unwrap_or_else(|| q.clone())).collect();
    prj.symbols.push(UserSymbol { key: "user.lamp:plan".into(), prims, ..Default::default() });
    upgrade(&mut prj);
    let u = prj.symbols.iter().find(|u| u.key == "user.lamp:plan").unwrap();
    assert_eq!(u.prims, expected);
    assert_eq!(u.prims.iter().filter(|q| matches!(q, Prim::Curve { .. })).count(), 3);
    assert_eq!(upgrade(&mut prj), 0);
    // The built-in drawings are read the same way.
    for d in crate::symlib::builtin_drawings() {
        let all = d.prims.iter().chain(d.layers.iter().flat_map(|l| &l.prims));
        assert!(all.into_iter().all(|q| matches!(q, Prim::Curve { .. }) || crate::symlib::selection::to_curve(q, true).is_none()), "{}", d.key);
    }
    // And a drawing a family without one of its own makes from the symbols of its parts
    // (mouse test of P22b).
    let mut prj = Project::default();
    old_family(&mut prj, "user.box", "", &["a", "b"], false);
    prj.symbols.push(UserSymbol { key: "user:part".into(), prims: vec![Prim::Line { a: P { x: 0.0, y: 0.0 }, b: P { x: 2.0, y: 1.0 }, dashed: Default::default(), color: None, width: 0.0 }, Prim::Circle { c: P { x: 1.0, y: 1.0 }, r: 2.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }], ..Default::default() });
    let d = crate::families::drawings::draft(&prj, "user.box", crate::families::drawings::Drawing::Schematic, &|_, _| Some("user:part".into())).unwrap();
    let all: Vec<&Prim> = d.prims.iter().chain(d.layers.iter().flat_map(|l| &l.prims)).collect();
    assert!(!all.is_empty());
    assert!(all.iter().all(|q| matches!(q, Prim::Curve { .. })), "{all:?}");
}

#[test]
fn bodies_that_used_cuts_are_put_in_the_order_that_cuts_the_same() {
    // B7.3 / U12: what a body that cuts takes is decided by the order alone; a file that set
    // "Cuts" to the bodies of its group gets an order that cuts exactly these.
    let body = |name: &str, group: &str, join: Join| Body { name: name.into(), group: group.into(), join, ..Body::new(Shape::Box { size: [10.0; 3] }) };
    let mut cutter = body("Hole", "g", Join::Difference);
    cutter.old_cuts = Some("group".into());
    let mut f = DeviceFamily { key: "user.x".into(), bodies: Some(vec![body("Frame", "", Join::Union), cutter, body("Insert", "g", Join::Union)]), ..Default::default() };
    assert!(old_cuts(&mut f));
    let list = f.bodies.clone().unwrap();
    let names: Vec<&str> = list.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["Insert", "Hole", "Frame"]);
    let hole = list.iter().position(|b| b.name == "Hole").unwrap();
    for (i, b) in list.iter().enumerate().filter(|(i, _)| *i != hole) {
        assert_eq!(openecraft_parts::bodies::cut_by((hole, &list[hole]), (i, b)), b.group == "g", "{}", b.name);
    }
    assert!(list.iter().all(|b| b.old_cuts.is_none()));
    let text = serde_json::to_string(&f).unwrap();
    assert!(!text.contains("\"cuts\""), "never written again: {text}");
    assert!(!old_cuts(&mut f));
}

#[test]
fn the_library_is_brought_into_the_form_of_today_when_opened() {
    let mut prj = Project::default();
    old_family(&mut prj, "user.box", "", &["1"], false);
    let lib = super::super::library::FamilyLibrary { families: prj.property_db.families.clone(), symbols: Vec::new() };
    let opened = lib.to_project();
    assert_eq!(variants(&opened, "user.box")[0].1.key, "variant1");
}
