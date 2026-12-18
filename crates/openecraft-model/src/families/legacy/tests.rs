use super::*;
use crate::model::families::{Count, DeviceFamily, OldForm};
use openecraft_parts::bodies::Body;

fn family() -> DeviceFamily {
    let body = Body {
        name: "Insert".into(),
        repeat: "Anzahl".into(),
        shift: "{Anzahl der Steckdosen} - 1".into(),
        when: vec!["Stückzahl>1".into(), "usb".into()],
        rules: vec![Rule::new(openecraft_parts::rules::VISIBLE, "{anzahl der steckdosen} > 2 && usb", "ja"), Rule::new(openecraft_parts::rules::REPEAT, "", "nombre")],
        ..Body::new(openecraft_parts::bodies::Shape::Box { size: [1.0; 3] })
    };
    DeviceFamily {
        key: "user.socket".into(),
        name: "Socket".into(),
        old: OldForm { count: Some(Count { name: "Anzahl der Steckdosen".into(), max: 4, ..Default::default() }), ..Default::default() },
        bodies: Some(vec![body]),
        ..Default::default()
    }
}

#[test]
fn the_number_is_count_in_every_condition_and_formula_once_opened() {
    // A-R52.2 (decision of the user 17.12.: at once): the words and names of the number of
    // before are written `count` when a family is opened; other names stay.
    let prj = Project::default();
    let mut f = family();
    assert!(upgrade_family(&prj, &mut f));
    let b = &f.bodies.as_ref().unwrap()[0];
    assert_eq!((b.repeat.as_str(), b.shift.as_str()), ("count", "count - 1"));
    assert_eq!(b.when, ["count>1", "usb"]);
    assert_eq!((b.rules[0].when.as_str(), b.rules[1].value.as_str()), ("count > 2 && usb", "count"));
    // A second time: nothing more to do.
    assert!(!upgrade_family(&prj, &mut f));
}

#[test]
fn a_project_and_a_library_are_read_in_the_form_of_now() {
    let lib = super::super::library::FamilyLibrary { families: vec![family()], symbols: Vec::new() };
    let prj = lib.to_project();
    assert_eq!(prj.property_db.families[0].bodies.as_ref().unwrap()[0].repeat, "count");
    let mut p = Project::default();
    p.property_db.families.push(family());
    let p = Project::from_json(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(p.property_db.families[0].bodies.as_ref().unwrap()[0].repeat, "count");
}

#[test]
fn the_built_in_families_are_in_the_form_of_now() {
    let prj = Project::default();
    for f in super::super::builtin() {
        let mut x = f.clone();
        assert!(!upgrade_family(&prj, &mut x), "{}", f.key);
    }
}

fn body(name: &str, join: Join) -> Body {
    Body { name: name.into(), join, ..Body::new(openecraft_parts::bodies::Shape::Box { size: [1.0; 3] }) }
}

#[test]
fn what_a_body_cuts_becomes_the_order_of_the_bodies() {
    // B7.3 (R53.13): a cutter takes from everything before it; what it did not cut (not cut
    // away, another group, not chosen) comes after it.
    let mut keep = body("Lid", Join::Union);
    keep.uncut = true;
    let mut cutter = body("Opening", Join::Difference);
    cutter.cuts = Some(openecraft_parts::bodies::Cuts::All);
    let list = vec![body("Frame", Join::Union), keep, cutter, body("Base", Join::Union)];
    let names: Vec<String> = cut_in_order(&list).unwrap().iter().map(|b| b.name.clone()).collect();
    assert_eq!(names, ["Frame", "Base", "Opening", "Lid"]);
    assert!(cut_in_order(&list).unwrap().iter().all(|b| !cut_by_setting(b)));
    // Chosen bodies only.
    let mut chosen = body("Hole", Join::Difference);
    chosen.cuts = Some(openecraft_parts::bodies::Cuts::Chosen);
    chosen.cut_list = vec!["Cover".into()];
    let names: Vec<String> = cut_in_order(&[body("Cover", Join::Union), body("Insert", Join::Union), chosen]).unwrap().iter().map(|b| b.name.clone()).collect();
    assert_eq!(names, ["Cover", "Hole", "Insert"]);
    // Two cutters that want it the other way round: no order.
    let mut a = body("A", Join::Difference);
    a.cuts = Some(openecraft_parts::bodies::Cuts::Chosen);
    a.cut_list = vec!["X".into()];
    let mut b = body("B", Join::Difference);
    b.cuts = Some(openecraft_parts::bodies::Cuts::Chosen);
    b.cut_list = vec!["Y".into()];
    assert!(cut_in_order(&[body("X", Join::Union), body("Y", Join::Union), b, a]).is_none());
}

#[test]
fn a_family_is_put_in_order_where_its_3d_model_stays_the_same() {
    // B7.3: the order is taken where the model of every combination stays; the library of
    // the older forms has a family whose cutters want the bodies in a ring (Hole cuts only
    // Frame, Slot only Housing): no order does it, it is left as it was.
    let mut keep = body("Lid", Join::Union);
    keep.uncut = true;
    keep.at = [0.0, 0.0, 0.5];
    let mut cutter = body("Opening", Join::Difference);
    cutter.cuts = Some(openecraft_parts::bodies::Cuts::All);
    cutter.at = [0.25, 0.25, 0.0];
    let mut f = DeviceFamily { key: "user.box".into(), name: "Box".into(), bodies: Some(vec![body("Frame", Join::Union), keep, cutter]), ..Default::default() };
    f.bodies.as_mut().unwrap().push(Body { at: [0.5, 0.0, 0.0], ..body("Base", Join::Union) });
    let lib = super::super::library::FamilyLibrary { families: vec![f], symbols: Vec::new() };
    let prj = lib.to_project();
    let names: Vec<&str> = prj.property_db.families[0].bodies.as_ref().unwrap().iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["Frame", "Base", "Opening", "Lid"]);
    let lib = super::super::library::FamilyLibrary::from_json(include_str!("../baseline/legacy/library.json")).unwrap();
    let ring = lib.families.iter().find(|f| f.key == "legacy.box").unwrap().bodies.clone();
    assert!(cut_in_order(ring.as_ref().unwrap()).is_none());
    // Left in its order; only the keys of the bodies are given (B7).
    let mut ring = ring;
    super::super::keep_body_ids(ring.as_mut().unwrap());
    // S10: their conditions and changes by a value as rules.
    let prj = lib.to_project();
    for b in ring.iter_mut().flatten() {
        super::super::rules::Layered::to_rules(b, &prj, "legacy.box");
    }
    // B7.2: its groups lie together, at the place of their highest member (the lowest would
    // change the model).
    let keys: Vec<String> = ring.iter().flatten().map(|b| b.group.clone()).collect();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    openecraft_parts::stack::permute(ring.as_mut().unwrap(), &openecraft_parts::stack::together(&keys, openecraft_parts::stack::Keep::Highest));
    assert_eq!(lib.to_project().property_db.families.iter().find(|f| f.key == "legacy.box").unwrap().bodies, ring);
}

#[test]
fn a_device_remembers_the_value_of_each_parameter_once_its_project_is_opened() {
    // B26: the variant and the options a device had become the values of the parameters of
    // its family; written again as values only.
    let mut prj = Project::default();
    let old = FamilyChoice { family: "socket.schuko".into(), old_variant: "2".into(), old_options: vec!["surface".into(), "usb".into(), "ip44".into()], text: "Garden".into(), ..Default::default() };
    prj.devices.insert("-X1".into(), crate::model::DeviceData { family: old.clone(), ..Default::default() });
    // Not read yet: it still reads and writes as it was (nothing is lost on the way).
    assert_eq!((old.variant(), old.options()), ("2", vec!["surface".to_string(), "usb".into(), "ip44".into()]));
    let text = serde_json::to_string(&prj).unwrap();
    let prj = Project::from_json(&text).unwrap();
    let c = &prj.devices["-X1"].family;
    assert!(c.old_variant.is_empty() && c.old_options.is_empty());
    let params = crate::families::params::of_device(&prj, "socket.schuko");
    for k in c.values.keys() {
        assert!(params.iter().any(|p| &p.key == k), "{k} is no parameter of the family");
    }
    assert_eq!(c.variant(), "2");
    assert_eq!(c.values.get("usb").map(String::as_str), Some("yes"));
    assert!(c.has("surface") && c.has("ip44") && c.has("usb") && !c.has("ip55"));
    assert_eq!(c.text, "Garden");
    assert_eq!(crate::families::resolve_choice(&prj, c).unwrap().part, crate::families::resolve(&prj, "socket.schuko", "2", &["surface".into(), "usb".into(), "ip44".into()]).unwrap().part);
    let written = serde_json::to_string(c).unwrap();
    assert!(written.contains("\"values\"") && !written.contains("\"variant\"") && !written.contains("\"options\""), "{written}");
}

#[test]
fn every_body_has_a_key_and_an_override_by_name_is_resolved_once() {
    // B7: two bodies of one name get keys of their own; a change of a derived family that
    // named a body by its name of before means the first of that name, by its key.
    let mut prj = Project::default();
    let clip = |name: &str, x: f32| Body { name: name.into(), at: [x, 0.0, 0.0], ..Body::new(openecraft_parts::bodies::Shape::Box { size: [1.0; 3] }) };
    let base = DeviceFamily { key: "user.base".into(), name: "Base".into(), bodies: Some(vec![clip("Clip", 0.0), clip("Clip", 5.0)]), ..Default::default() };
    let child = DeviceFamily { key: "user.child".into(), name: "Child".into(), parent: "user.base".into(), body_overrides: vec![Body { hidden: true, ..clip("Clip", 0.0) }, clip("Extra", 9.0)], ..Default::default() };
    prj.property_db.families = vec![child, base];
    assert!(upgrade(&mut prj));
    let ids = |k: &str| super::super::bodies_of(&prj, k).into_iter().map(|b| b.id).collect::<Vec<_>>();
    assert_eq!(ids("user.base"), ["Clip", "Clip 2"]);
    assert_eq!(ids("user.child"), ["Clip 2", "Extra"], "the first clip is the one hidden");
    // Renamed in the base, the change still meets the same body.
    prj.property_db.families[1].bodies.as_mut().unwrap()[0].name = "Upper clip".into();
    assert_eq!(super::super::bodies_of(&prj, "user.child").into_iter().map(|b| b.name).collect::<Vec<_>>(), ["Clip", "Extra"]);
    // Read again, nothing changes.
    assert!(!upgrade(&mut prj));
}

#[test]
fn the_conditions_of_the_bodies_are_rules_once_opened() {
    // S10: opened, the conditions and changes by a value of the bodies are stored as rules
    // (Advanced shows them as layers); opened again nothing changes.
    let lib = super::super::library::FamilyLibrary::from_json(include_str!("../baseline/legacy/library.json")).unwrap();
    let layered = |f: &DeviceFamily| f.bodies.iter().flatten().chain(f.body_overrides.iter()).any(|b| (!b.when.is_empty() && b.group.is_empty()) || !b.changes.is_empty());
    assert!(lib.families.iter().any(layered), "the library has bodies with layers");
    let prj = lib.to_project();
    for f in &prj.property_db.families {
        let readable = |t: &[String]| openecraft_parts::expr::parse(&super::super::rules::layer_condition(&prj, &f.key, t)).is_ok();
        for b in f.bodies.iter().flatten().chain(f.body_overrides.iter()) {
            // What rules on the same setting override stays (they won over it before).
            let ruled = |field: &str| b.rules.iter().any(|r| r.field == field);
            assert!(b.when.is_empty() || !b.group.is_empty() || !readable(&b.when) || ruled("visible"), "{}: {:?}", f.key, b.when);
            assert!(b.changes.iter().all(|c| !readable(&c.when) || (c.color.is_some() && ruled("color")) || (c.at.is_some() && ruled("at")) || (c.size.is_some() && ruled("size"))), "{}: {:?}", f.key, b.changes);
        }
    }
    let mut again = prj.clone();
    upgrade(&mut again);
    assert_eq!(again.property_db.families, prj.property_db.families);
}

#[test]
fn the_bodies_of_a_group_lie_together_once_opened_where_the_model_stays() {
    // B7.2 (concept part 7): a group is a block of the stack. Apart bodies that touch nothing
    // come together at the place of the lowest; where a cutter between them would cut one
    // differently, the group lies together at the place of its highest member.
    let big = |name: &str, join: Join| Body { shape: openecraft_parts::bodies::Shape::Box { size: [10.0; 3] }, ..body(name, join) };
    let grouped = |name: &str, x: f32| Body { group: "g".into(), at: [x, 0.0, 0.0], ..big(name, Join::Union) };
    let f = DeviceFamily { key: "user.apart".into(), name: "Apart".into(), bodies: Some(vec![grouped("A", 0.0), Body { at: [50.0, 0.0, 0.0], ..big("X", Join::Union) }, grouped("B", 100.0)]), ..Default::default() };
    let prj = super::super::library::FamilyLibrary { families: vec![f], symbols: Vec::new() }.to_project();
    let names: Vec<&str> = prj.property_db.families[0].bodies.as_ref().unwrap().iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["A", "B", "X"]);
    // A cutter between them that takes from A (under it) but not from B (over it).
    let hole = Body { at: [2.5, 2.5, 0.0], shape: openecraft_parts::bodies::Shape::Box { size: [5.0, 5.0, 90.0] }, ..body("Hole", Join::Difference) };
    let f = DeviceFamily { key: "user.cut".into(), name: "Cut".into(), bodies: Some(vec![grouped("A", 0.0), hole, Body { at: [2.5, 2.5, 5.0], ..grouped("B", 0.0) }]), ..Default::default() };
    let prj = super::super::library::FamilyLibrary { families: vec![f], symbols: Vec::new() }.to_project();
    let names: Vec<&str> = prj.property_db.families[0].bodies.as_ref().unwrap().iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["A", "Hole", "B"], "left as it was: no block keeps the model");
}

#[test]
fn once_per_piece_of_before_is_the_way_a_connection_follows_the_number() {
    // B6.1 (review R53.6): the yes / no "once per piece" of a connection and a rule on it are
    // read once as the mode of the block Repeat, as for a body; a body's `piece` is
    // `per_piece` too, so that every way has one key.
    use crate::model::families::Connection;
    use openecraft_parts::rules as r;
    let prj = Project::default();
    let mut f = family();
    f.connections = vec![
        Connection { name: "L{n}".into(), per_piece: true, ..Default::default() },
        Connection { name: "N".into(), rules: vec![Rule::new(r::PER_PIECE, "count > 1", "ja"), Rule::new(r::PER_PIECE, "usb", "nein")], ..Default::default() },
    ];
    f.bodies.as_mut().unwrap()[0].rules.push(Rule::new(r::MODE, "usb", "piece"));
    assert!(upgrade_family(&prj, &mut f));
    assert_eq!((f.connections[0].mode.as_str(), f.connections[0].per_piece), ("per_piece", false));
    let n = &f.connections[1];
    assert!(n.mode.is_empty());
    assert_eq!(n.rules.iter().map(|x| (x.field.as_str(), x.value.as_str())).collect::<Vec<_>>(), [(r::MODE, "per_piece"), (r::MODE, "once")]);
    assert_eq!(f.bodies.as_ref().unwrap()[0].rules.last().map(|x| x.value.as_str()), Some("per_piece"));
    // Written in the form of now only: the older yes / no is not written again.
    let text = serde_json::to_string(&f).unwrap();
    assert!(!text.contains("per_piece\":"), "{text}");
    assert!(!upgrade_family(&prj, &mut f));
}

#[test]
fn a_group_copied_into_the_other_drawings_is_taken_away_once_opened() {
    // Groups per drawing (decision 18.12.2026): the editor of before made a group of 2D in 3D
    // too (and the other way round); the empty copies go, the group with its elements stays.
    use crate::model::families::BodyGroup;
    use crate::model::symlib::UserSymbol;
    use crate::symbols::layers::SymbolLayer;
    let layer = |name: &str, filled: bool| SymbolLayer { key: format!("when{name}"), name: name.into(), group: true, prims: if filled { vec![crate::symbols::Prim::Line { a: crate::geom::P { x: 0.0, y: 0.0 }, b: crate::geom::P { x: 1.0, y: 0.0 }, dashed: false }] } else { Vec::new() }, ..Default::default() };
    let f = DeviceFamily {
        key: "user.grouped".into(),
        name: "Grouped".into(),
        plan: "user:grouped_plan".into(),
        schematic: "user:grouped_sch".into(),
        bodies: Some(vec![Body { group: "g2".into(), ..body("Cover", Join::Union) }]),
        groups: vec![BodyGroup { key: "g1".into(), name: "Frame".into(), ..Default::default() }, BodyGroup { key: "g2".into(), name: "Lid".into(), ..Default::default() }, BodyGroup { key: "g3".into(), name: "Mine".into(), ..Default::default() }],
        ..Default::default()
    };
    let plan = UserSymbol { key: "user:grouped_plan".into(), layers: vec![layer("Frame", true), layer("Lid", false)], ..Default::default() };
    let sch = UserSymbol { key: "user:grouped_sch".into(), layers: vec![layer("Frame", false), layer("Lid", false)], ..Default::default() };
    let mut prj = Project::default();
    prj.property_db.families.push(f);
    prj.symbols.extend([plan, sch]);
    let i = prj.property_db.families.len() - 1;
    assert!(groups_apart(&mut prj, i));
    let f = prj.property_db.families.last().unwrap();
    // "Frame" lives in the plan symbol, "Lid" in 3D, "Mine" is an empty group of 3D alone.
    assert_eq!(f.groups.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Lid", "Mine"]);
    let names = |k: &str| prj.symbols.iter().find(|u| u.key == k).unwrap().layers.iter().map(|l| l.name.clone()).collect::<Vec<_>>();
    assert_eq!(names("user:grouped_plan"), ["Frame"]);
    assert!(names("user:grouped_sch").is_empty());
    assert!(!groups_apart(&mut prj, i), "once");
}
