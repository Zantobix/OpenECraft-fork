use super::*;
use crate::families::drawings::{add_named_parameter, NamedParameter, ParameterKind};
use crate::model::families::{Connection, DeviceFamily};
use openecraft_parts::bodies::{Body, Shape};

/// A family with Schutzart (none, IP44, IP55), USB and 1 to 3 pieces, one box.
fn family() -> (Project, Vec<String>) {
    let mut prj = Project::default();
    super::super::define(&mut prj, DeviceFamily { key: "t".into(), name: "T".into(), ..Default::default() }).unwrap();
    let keys = add_named_parameter(&mut prj, "t", &NamedParameter { kind: Some(ParameterKind::AtMost), name: "Schutzart".into(), values: vec!["IP44".into(), "IP55".into()], ..Default::default() }).unwrap();
    add_named_parameter(&mut prj, "t", &NamedParameter { kind: Some(ParameterKind::YesNo), name: "USB".into(), ..Default::default() }).unwrap();
    drawings::set_pieces(&mut prj, "t", 1, 3).unwrap();
    let mut b = Body::new(Shape::Box { size: [80.0, 80.0, 10.0] });
    b.name = "frame".into();
    super::super::set_bodies(&mut prj, "t", vec![b]).unwrap();
    (prj, keys)
}

fn choice(prj: &Project, n: &str, options: &[&str]) -> FamilyChoice {
    super::super::choice(prj, "t", n, &options.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

#[test]
fn conditions_read_the_parameters_by_their_names() {
    let (prj, keys) = family();
    let v = values(&prj, &choice(&prj, "2", &[&keys[1]]));
    assert!(openecraft_parts::expr::holds("Schutzart = IP55 und Anzahl = 2 und nicht USB", &v), "{v:?}");
    assert!(!openecraft_parts::expr::holds("Schutzart = IP44", &v));
    assert!(openecraft_parts::expr::holds("IP55", &v));
}

#[test]
fn a_rule_set_on_a_body_changes_its_colour_and_is_listed() {
    let (mut prj, keys) = family();
    set(&mut prj, "t", &Target::Body(0), None, Some(Rule::new(rules::COLOR, "Schutzart = IP55", "#ff0000"))).unwrap();
    set(&mut prj, "t", &Target::Body(0), None, Some(Rule::new(rules::VISIBLE, "Anzahl > 2", "nein"))).unwrap();
    let ip55 = values(&prj, &choice(&prj, "1", &[&keys[1]]));
    let b = bodies_of(&prj, "t").remove(0);
    assert_eq!(b.applied(&ip55).color, [255, 0, 0]);
    assert!(openecraft_parts::bodies::present(&b, &ip55));
    assert!(!openecraft_parts::bodies::present(&b, &values(&prj, &choice(&prj, "3", &[]))));
    let l = list(&prj, "t", &ip55);
    assert_eq!(l.len(), 2);
    assert!(l[0].wins && l[0].field == "visible" || l[1].wins && l[1].field == "color", "{l:?}");
    // Removing rule 0 leaves the other.
    set(&mut prj, "t", &Target::Body(0), Some(0), None).unwrap();
    assert_eq!(of(&prj, "t", &Target::Body(0)).len(), 1);
}

#[test]
fn a_rule_that_cannot_be_read_or_has_no_field_is_refused() {
    let (mut prj, _) = family();
    let e = set(&mut prj, "t", &Target::Body(0), None, Some(Rule::new(rules::COLOR, "Schutzart = (", "#ff0000"))).unwrap_err();
    assert!(e.contains('('), "{e}");
    assert!(set(&mut prj, "t", &Target::Group("x".into()), None, Some(Rule::new(rules::COLOR, "", "#ff0000"))).is_err());
}

#[test]
fn connections_per_piece_with_a_label_by_rule() {
    let (mut prj, keys) = family();
    let list = super::super::own_connections(&mut prj, "t").unwrap();
    list.push(Connection { name: "L{n}".into(), mode: "per_piece".into(), ..Default::default() });
    list.push(Connection { name: "PE".into(), rules: vec![Rule::new(rules::LABEL, "Schutzart = IP55", "PE {Schutzart}"), Rule::new(rules::VISIBLE, "USB", "nein")], ..Default::default() });
    let names = |c: &FamilyChoice| super::super::connection_points(&prj, c).into_iter().map(|(n, _)| n).collect::<Vec<_>>();
    assert_eq!(names(&choice(&prj, "3", &[&keys[1]])), ["L1", "L2", "L3", "PE IP55"]);
    let usb: String = super::super::options(&prj, "t").into_iter().find(|(_, o)| o.name == "USB").map(|(_, o)| o.key.clone()).unwrap();
    assert_eq!(names(&choice(&prj, "1", &[&usb])), ["L1"]);
    let pts = super::super::connection_points(&prj, &choice(&prj, "2", &[]));
    assert!((pts[1].1[0] - pts[0].1[0] - 80.0).abs() < 1e-3, "{pts:?}");
}

#[test]
fn connections_per_piece_lie_a_step_of_their_own_further() {
    // Review R51.12: per piece with a step as a body has, also by a rule (`piece` the size
    // of one piece).
    let (mut prj, _) = family();
    let list = super::super::own_connections(&mut prj, "t").unwrap();
    list.push(Connection { name: "L{n}".into(), mode: "per_piece".into(), step: Some([0.0, -20.0, 0.0]), ..Default::default() });
    list.push(Connection { name: "N{n}".into(), mode: "per_piece".into(), rules: vec![Rule::new(rules::STEP, "Anzahl > 2", "piece / 2; ;")], ..Default::default() });
    let pts = super::super::connection_points(&prj, &choice(&prj, "3", &[]));
    let at = |n: &str| pts.iter().find(|(x, _)| x == n).map(|(_, q)| *q).unwrap();
    assert!((at("L2")[1] - at("L1")[1] + 20.0).abs() < 1e-3 && (at("L2")[0] - at("L1")[0]).abs() < 1e-3, "{pts:?}");
    assert!((at("N3")[0] - at("N2")[0] - 40.0).abs() < 1e-3, "{pts:?}");
    let two = super::super::connection_points(&prj, &choice(&prj, "2", &[]));
    let n = |k: &str| two.iter().find(|(x, _)| x == k).map(|(_, q)| *q).unwrap();
    assert!((n("N2")[0] - n("N1")[0] - 80.0).abs() < 1e-3, "without the rule one piece further");
}

#[test]
fn connections_per_piece_are_points_per_piece_in_the_schematic_too() {
    // Review R50.3, R50.15: in 2D as in 3D, the label with the number of the piece.
    let (mut prj, _) = family();
    let sym = drawings::ensure(&mut prj, "t", Drawing::Schematic, &|_, _| None).unwrap();
    let list = super::super::own_connections(&mut prj, "t").unwrap();
    list.push(Connection { name: "L{Stück}".into(), mode: "per_piece".into(), ..Default::default() });
    list.push(Connection { name: "PE".into(), ..Default::default() });
    drawings::sync(&mut prj, "t").unwrap();
    let u = drawings::stored(&prj, &sym).unwrap();
    let labels = |n: &str| -> Vec<String> { u.pins.iter().map(|x| x.label.clone()).chain(crate::symbols::layers::pins(&u.layers, n, &[]).iter().map(|x| x.label.clone())).collect() };
    assert_eq!(labels("3"), ["PE", "L1", "L2", "L3"]);
    assert_eq!(labels("1"), ["PE", "L1"]);
    // Not per piece any more: one point again.
    super::super::own_connections(&mut prj, "t").unwrap()[0].mode = String::new();
    drawings::sync(&mut prj, "t").unwrap();
    let u = drawings::stored(&prj, &sym).unwrap();
    assert_eq!(u.pins.len() + crate::symbols::layers::pins(&u.layers, "3", &[]).len(), 2);
}

#[test]
fn elements_of_a_drawing_hidden_moved_and_texts_filled_by_rules() {
    use crate::geom::p;
    use crate::symbols::Prim;
    let (mut prj, keys) = family();
    let sym = drawings::ensure(&mut prj, "t", Drawing::Plan, &|_, _| None).unwrap();
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
    u.prims = vec![Prim::Line { a: p(0.0, 0.0), b: p(1.0, 0.0), dashed: Default::default(), color: None, width: 0.0 }, Prim::Text { pos: p(0.0, 0.0), text: "-".into(), size: 2.0, anchor: crate::symbols::Anchor::Left, angle: None, color: None, valign: Default::default(), width_factor: 1.0 }];
    let line = Element { layer: String::new(), id: String::new(), index: 0 };
    let text = Element { index: 1, ..line.clone() };
    set(&mut prj, "t", &Target::Element(Drawing::Plan, line.clone()), None, Some(Rule::new(rules::VISIBLE, "Schutzart = IP44", "nein"))).unwrap();
    set(&mut prj, "t", &Target::Element(Drawing::Plan, line), None, Some(Rule::new(rules::SHIFT, "Anzahl > 1", "5; 0"))).unwrap();
    set(&mut prj, "t", &Target::Element(Drawing::Plan, text), None, Some(Rule::new(rules::TEXT, "Schutzart in (IP44, IP55)", "{Schutzart}"))).unwrap();
    let def = crate::symlib::to_def(prj.symbols.iter().find(|u| u.key == sym).unwrap());
    let shown = |variant: &str, o: &[String]| def.visible_prims(variant, o).into_owned();
    let ip44 = shown("1", &[keys[0].clone()]);
    assert_eq!(ip44.len(), 1);
    assert!(matches!(&ip44[0], Prim::Text { text, .. } if text == "IP44"), "{ip44:?}");
    let two = shown("2", &[]);
    assert!(matches!(&two[0], Prim::Line { a, .. } if a.x == 5.0), "{two:?}");
    assert!(matches!(&two[1], Prim::Text { text, .. } if text == "-"));
}

#[test]
fn the_layers_of_advanced_read_as_rules() {
    let (mut prj, keys) = family();
    let mut b = bodies_of(&prj, "t").remove(0);
    b.when = vec![format!("{}|{}", keys[0], keys[1])];
    let mut edited = b.clone();
    edited.color = [1, 2, 3];
    b.set_change_by(&keys[1], &edited);
    // Stored in the older form (S10: given through `set_bodies` it would be rules at once).
    drawings::own(&mut prj, "t").unwrap().bodies = Some(vec![b]);
    let got = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || from_layers(&prj, "t"));
    // Review R52.1: written with `==`.
    assert_eq!(got[0].1, Rule::new(rules::VISIBLE, "(Schutzart == IP44 || Schutzart == IP55)", "ja"));
    assert_eq!(got[1].1, Rule::new(rules::COLOR, "Schutzart == IP55", "#010203"));
    let v = domain(&prj, "t");
    assert!(has_layer(&got[1].1, &v));
    assert!(!has_layer(&got[0].1, &v));
    // Review R49: „not value“ and the „none“ of a choice of at most one go back to layers.
    assert!(has_layer(&Rule::new(rules::VISIBLE, "nicht (Schutzart = IP44)", "ja"), &v));
    assert!(has_layer(&Rule::new(rules::VISIBLE, "nicht (Schutzart = IP44) und nicht (Schutzart = IP55)", "ja"), &v));
    assert!(!has_layer(&Rule::new(rules::VISIBLE, "nicht (Schutzart = IP44) oder nicht (Schutzart = IP55)", "ja"), &v));
}

#[test]
fn a_change_with_a_value_works_on_a_body_drawn_with_another_value() {
    // Review R48 M5: the lid drawn with IP55, orange and larger when surface-mounted.
    let (mut prj, keys) = family();
    let mount = add_named_parameter(&mut prj, "t", &NamedParameter { kind: Some(ParameterKind::Exactly), name: "Montageart".into(), values: vec!["Unterputz".into(), "Aufputz".into()], ..Default::default() }).unwrap();
    let mut lid = Body::new(Shape::Box { size: [50.0, 50.0, 5.0] });
    lid.when = vec![keys[1].clone()];
    lid.changes.push(openecraft_parts::bodies::BodyChange { when: vec![mount[1].clone()], color: Some([255, 128, 0]), size: Some([66.0, 66.0, 5.0]), at: None, shape: None });
    let mut all = bodies_of(&prj, "t");
    all.push(lid);
    super::super::set_bodies(&mut prj, "t", all).unwrap();
    let v = values(&prj, &choice(&prj, "1", &[&keys[1], &mount[1]]));
    let b = bodies_of(&prj, "t").remove(1);
    assert!(openecraft_parts::bodies::present(&b, &v));
    let a = b.applied(&v);
    assert_eq!((a.color, a.size()[0]), ([255, 128, 0], 66.0));
}

#[test]
fn the_overview_lists_bodies_changes_drawings_and_the_number() {
    // Review R48 M11: only the bodies were listed, without their changes and the drawings.
    let (mut prj, keys) = family();
    let mut all = bodies_of(&prj, "t");
    all[0].when = vec![keys[1].clone()];
    all[0].changes.push(openecraft_parts::bodies::BodyChange { when: vec![keys[0].clone()], color: Some([255, 0, 0]), ..Default::default() });
    super::super::set_bodies(&mut prj, "t", all).unwrap();
    let sym = drawings::ensure(&mut prj, "t", Drawing::Schematic, &|_, _| None).unwrap();
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
    let n = crate::symbols::layers::count_layer(&mut u.layers, 1);
    u.layers[n].prims.push(crate::symbols::Prim::Line { a: Default::default(), b: crate::geom::P { x: 1.0, y: 0.0 }, dashed: Default::default(), color: None, width: 0.0 });
    u.name_elements();
    set(&mut prj, "t", &Target::Body(0), None, Some(Rule::new(rules::COLOR, "Anzahl > 2", "#00ff00"))).unwrap();
    let lines = program(&prj, "t");
    let text: Vec<String> = lines.iter().map(|l| format!("{} | {}", l.heading, l.text)).collect();
    assert!(text.iter().any(|t| t.contains("frame") && t.contains("IP55")), "{text:?}");
    assert!(text.iter().any(|t| t.contains("frame") && t.contains("#ff0000") && t.contains("IP44")), "{text:?}");
    assert!(text.iter().any(|t| t.contains("element") && t.contains("> 1")), "{text:?}");
    assert!(lines.iter().any(|l| l.rule && l.text.contains("#00ff00")), "{text:?}");
}

#[test]
fn layers_made_rules_show_the_same_device() {
    // Review R48 B: Advanced -> Expert turns the conditions and changes into rules.
    let (mut prj, keys) = family();
    let usb = names(&prj, "t").into_iter().find(|(_, n)| n == "USB").map(|(k, _)| k).unwrap();
    let mut list = bodies_of(&prj, "t");
    let mut lid = Body::new(Shape::Box { size: [10.0, 10.0, 2.0] });
    lid.when = vec![usb.clone()];
    list.push(lid);
    list[0].changes.push(openecraft_parts::bodies::BodyChange { when: vec![keys[1].clone()], color: Some([255, 0, 0]), ..Default::default() });
    super::super::set_bodies(&mut prj, "t", list).unwrap();
    let cases = [vec![], vec![usb.clone()], vec![keys[1].clone()], vec![usb.clone(), keys[1].clone()]];
    let look = |prj: &Project| -> Vec<(bool, [u8; 3], bool)> {
        cases
            .iter()
            .map(|o| {
                let v = values(prj, &super::super::choice(prj, "t", "1", o));
                let b = bodies_of(prj, "t");
                (openecraft_parts::bodies::present(&b[0], &v), b[0].applied(&v).color, openecraft_parts::bodies::present(&b[1], &v))
            })
            .collect()
    };
    let before = look(&prj);
    // S10: given as Advanced shows them, they are stored with rules at once.
    let b = bodies_of(&prj, "t");
    assert!(b[1].when.is_empty() && b[0].changes.is_empty());
    assert_eq!(b[1].rules.len() + b[0].rules.len(), 3);
    assert_eq!(convert_layers(&mut prj, "t").unwrap(), 0);
    assert!(before[1].2 && !before[0].2, "{before:?}");
    // Review R51.17–R51.19: the rules of one value are layers again.
    assert_eq!(rules_to_layers(&mut prj, "t").unwrap(), 3);
    let b = bodies_of(&prj, "t");
    assert_eq!(b[1].when, vec![usb.clone()]);
    assert!(b[1].rules.is_empty() && b[0].rules.is_empty());
    assert_eq!(b[0].changes[0].when, vec![keys[1].clone()]);
    assert_eq!(look(&prj), before);
    assert_eq!(convert_layers(&mut prj, "t").unwrap(), 3);
    assert_eq!(look(&prj), before);
    // A rule with a comparison stays a rule.
    let mut list = bodies_of(&prj, "t");
    list[0].rules.push(Rule::new(rules::COLOR, "Anzahl > 1", "#00ff00"));
    super::super::set_bodies(&mut prj, "t", list).unwrap();
    let shown = view(&prj, "t", &bodies_of(&prj, "t")[0]);
    assert_eq!((shown.rules.len(), shown.changes.len()), (1, 1));
}

#[test]
fn a_body_is_stored_with_rules_and_shown_as_layers() {
    // S10, B3.5: the layer is a view of the rules; shown and stored again unchanged it is
    // the same, changed in the view its change is stored as a rule.
    let (mut prj, keys) = family();
    let mut list = bodies_of(&prj, "t");
    let mut lid = Body::new(Shape::Box { size: [10.0, 10.0, 2.0] });
    lid.when = vec![keys[0].clone()];
    lid.changes.push(openecraft_parts::bodies::BodyChange { when: vec![keys[1].clone()], at: Some([1.0, 2.0, 3.0]), ..Default::default() });
    list.push(lid);
    super::super::set_bodies(&mut prj, "t", list).unwrap();
    let kept = bodies_of(&prj, "t");
    assert!(kept.iter().all(|b| b.when.is_empty() && b.changes.is_empty()), "{kept:?}");
    let shown = view(&prj, "t", &kept[1]);
    assert_eq!(shown.when, vec![keys[0].clone()]);
    assert_eq!(shown.changes.len(), 1);
    assert!(shown.rules.is_empty());
    assert_eq!(stored(&prj, "t", &shown, Some(&kept[1])), kept[1]);
    let mut moved = shown.clone();
    moved.changes[0].at = Some([4.0, 5.0, 6.0]);
    let again = stored(&prj, "t", &moved, Some(&kept[1]));
    assert!(again.when.is_empty() && again.changes.is_empty());
    assert_eq!(view(&prj, "t", &again), moved);
    // Written through the view, the family keeps the rules.
    let mut list: Vec<Body> = bodies_of(&prj, "t").iter().map(|b| view(&prj, "t", b)).collect();
    list[1] = moved.clone();
    super::super::set_bodies(&mut prj, "t", list).unwrap();
    let b = &bodies_of(&prj, "t")[1];
    assert!(b.when.is_empty() && b.changes.is_empty() && b.rules.iter().any(|r| r.value == "4; 5; 6"), "{b:?}");
}

#[test]
fn the_layers_of_a_drawing_become_rules_on_its_elements() {
    // Review R50.2 (A-R49.10): in Expert also the layers of the drawings are rules.
    let (mut prj, keys) = family();
    let sym = drawings::ensure(&mut prj, "t", Drawing::Schematic, &|_, _| None).unwrap();
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
    let line = |x: f32| crate::symbols::Prim::Line { a: Default::default(), b: crate::geom::P { x, y: 0.0 }, dashed: Default::default(), color: None, width: 0.0 };
    u.prims.push(line(1.0));
    let l = u.layers.iter_mut().find(|l| l.key == keys[0]).unwrap();
    l.prims.push(line(2.0));
    l.hides.push(Element { layer: String::new(), id: String::new(), index: 0 });
    u.name_elements();
    let drawn = |prj: &Project, on: bool| -> usize {
        let u = drawings::stored(prj, &sym).unwrap();
        let options: Vec<String> = if on { vec![keys[0].clone()] } else { Vec::new() };
        crate::symbols::layers::prims_ruled(&u.prims, &u.layers, "", &options, &u.rules).len()
    };
    let before = (drawn(&prj, false), drawn(&prj, true));
    assert_eq!(before, (1, 1), "the line of the base hidden, that of the layer drawn");
    assert_eq!(convert_layers(&mut prj, "t").unwrap(), 3);
    let u = drawings::stored(&prj, &sym).unwrap();
    assert!(u.layers.iter().all(|l| l.key != keys[0] || (l.prims.is_empty() && l.hides.is_empty())), "nothing left on the layer of the value");
    assert_eq!(u.prims.len(), 2);
    assert_eq!((drawn(&prj, false), drawn(&prj, true)), before);
    // And back (review R51.17): the element on the layer of the value, the hide there too.
    assert_eq!(rules_to_layers(&mut prj, "t").unwrap(), 3);
    let u = drawings::stored(&prj, &sym).unwrap();
    let l = u.layers.iter().find(|l| l.key == keys[0] && l.variant.is_empty()).unwrap();
    assert_eq!((l.prims.len(), l.hides.len(), u.prims.len()), (1, 1, 1));
    assert!(u.rules.is_empty());
    assert_eq!((drawn(&prj, false), drawn(&prj, true)), before);
}

#[test]
fn names_and_values_with_spaces_are_written_so_that_conditions_read_them() {
    let mut prj = Project::default();
    super::super::define(&mut prj, DeviceFamily { key: "t".into(), name: "T".into(), ..Default::default() }).unwrap();
    let keys = add_named_parameter(&mut prj, "t", &NamedParameter { kind: Some(ParameterKind::AtMost), name: "Schutzart".into(), values: vec!["IP44 mit Deckel".into(), "IP55".into()], ..Default::default() }).unwrap();
    add_named_parameter(&mut prj, "t", &NamedParameter { kind: Some(ParameterKind::YesNo), name: "USB-Ladegerät".into(), ..Default::default() }).unwrap();
    let usb = names(&prj, "t").into_iter().find(|(_, n)| n == "USB-Ladegerät").map(|(k, _)| k).unwrap();
    let w = layer_condition(&prj, "t", &[keys[0].clone(), usb.clone()]);
    assert_eq!(written_name("Schutzart"), "Schutzart");
    assert!(openecraft_parts::expr::parse(&w).is_ok(), "{w}");
    let v = values(&prj, &super::super::choice(&prj, "t", "1", &[keys[0].clone(), usb]));
    assert!(openecraft_parts::expr::holds(&w, &v), "{w} {v:?}");
    let v = values(&prj, &super::super::choice(&prj, "t", "1", &[keys[1].clone()]));
    assert!(!openecraft_parts::expr::holds(&w, &v));
}

#[test]
fn the_zero_point_and_the_electrical_settings_of_a_connection_by_rules() {
    // Reviews R50.13, R50.14.
    let (mut prj, keys) = family();
    set(&mut prj, "t", &Target::Zero, None, Some(Rule::new(rules::AT, "Schutzart = IP55", "; ; 12"))).unwrap();
    let ip55 = values(&prj, &choice(&prj, "1", &[&keys[1]]));
    let plain = values(&prj, &choice(&prj, "1", &[]));
    assert_eq!(super::super::zero_in(&prj, "t", &ip55)[2], 12.0);
    assert_eq!(super::super::zero_in(&prj, "t", &plain)[2], 0.0);
    assert!(targets(&prj, "t").iter().any(|(t, _)| *t == Target::Zero));
    let list = super::super::own_connections(&mut prj, "t").unwrap();
    list.push(Connection { name: "L".into(), potential: "L".into(), rules: vec![Rule::new(rules::POTENTIAL, "Schutzart = IP55", "L1"), Rule::new(rules::SECTION, "USB", "2.5")], ..Default::default() });
    let c = super::super::connections_of(&prj, "t")[0].clone();
    assert_eq!(super::super::connection_in(&c, &ip55).potential, "L1");
    assert_eq!(super::super::connection_in(&c, &plain).potential, "L");
    assert_eq!(super::super::connection_in(&c, &plain).section, None);
}

#[test]
fn an_element_moves_to_the_layer_of_a_value_and_back_with_its_rules() {
    // Review R48.14: an element of the base form used with a value.
    let (mut prj, keys) = family();
    let sym = drawings::ensure(&mut prj, "t", Drawing::Schematic, &|_, _| None).unwrap();
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
    let line = |x: f32| crate::symbols::Prim::Line { a: Default::default(), b: crate::geom::P { x, y: 0.0 }, dashed: Default::default(), color: None, width: 0.0 };
    u.prims.extend([line(1.0), line(2.0)]);
    u.name_elements();
    let second = Element { layer: String::new(), id: String::new(), index: 1 };
    set(&mut prj, "t", &Target::Element(Drawing::Schematic, second.clone()), None, Some(Rule::new(rules::SHIFT, "USB", "2; 0"))).unwrap();
    let first = Element { layer: String::new(), id: String::new(), index: 0 };
    let moved = drawings::move_element(&mut prj, "t", Drawing::Schematic, &first, &keys[0]).unwrap();
    let u = drawings::stored(&prj, &sym).unwrap();
    assert_eq!((u.prims.len(), moved.layer.as_str(), moved.index), (1, keys[0].as_str(), 0));
    assert_eq!(u.rules.list[0].element.index, 0, "the rule follows the element that moved up");
    let back = drawings::move_element(&mut prj, "t", Drawing::Schematic, &moved, "").unwrap();
    assert_eq!((back.layer.as_str(), back.index), ("", 1));
}

#[test]
fn connections_and_the_zero_point_are_stored_with_rules_and_shown_as_layers() {
    // S10: the same mechanism as for the bodies (`Layered`): a condition and a point with a
    // value of a connection, a zero point with a value, are rules; Advanced shows them as
    // before and writes them back as rules; what they place stays the same.
    use crate::model::families::{Connection, PointAt, ZeroAt};
    let (mut prj, keys) = family();
    let usb = super::super::params::of_family(&prj, "t").list.iter().find(|p| p.name == "USB").map(|p| p.key.clone()).unwrap();
    let c = Connection { name: "L".into(), at: Some([1.0, 2.0, 3.0]), when: vec![usb.clone()], moved: vec![PointAt { when: vec![keys[1].clone()], at: [7.0, 8.0, 9.0] }], ..Default::default() };
    drawings::own(&mut prj, "t").unwrap().connections = vec![c.clone()];
    drawings::own(&mut prj, "t").unwrap().zero_at = vec![ZeroAt { when: vec![keys[1].clone()], zero: [0.0, 0.0, 30.0] }];
    let ip55 = choice(&prj, "1", &[&keys[1], &usb]);
    let before = (super::super::connection_points(&prj, &ip55), super::super::zero_for(&prj, &ip55), super::super::connection_points(&prj, &choice(&prj, "1", &[])));
    // Stored once as rules (as a project is opened).
    let i = prj.property_db.families.iter().position(|f| f.key == "t").unwrap();
    assert_eq!(family_to_rules(&mut prj, i), 4);
    let f = super::super::get(&prj, "t").unwrap();
    assert!(f.connections[0].when.is_empty() && f.connections[0].moved.is_empty() && f.zero_at.is_empty(), "{f:?}");
    assert_eq!(f.zero_rules.len(), 1);
    assert_eq!(before, (super::super::connection_points(&prj, &ip55), super::super::zero_for(&prj, &ip55), super::super::connection_points(&prj, &choice(&prj, "1", &[]))));
    // Shown as Advanced shows it: as before.
    assert_eq!(connections_view(&prj, "t"), vec![c.clone()]);
    assert_eq!(super::super::zero_layers(&prj, "t"), vec![ZeroAt { when: vec![keys[1].clone()], zero: [0.0, 0.0, 30.0] }]);
    // Written back unchanged it stays byte for byte; a point moved in the view is a rule.
    let stored_once = super::super::get(&prj, "t").unwrap().connections.clone();
    let (same, ()) = super::super::connections_edited(&prj, "t", stored_once.clone(), |_| ());
    assert_eq!(same, stored_once);
    super::super::edit_connections(&mut prj, "t", |list| list[0].moved[0].at = [4.0, 5.0, 6.0]).unwrap();
    let c = &super::super::get(&prj, "t").unwrap().connections[0];
    assert!(c.moved.is_empty() && c.rules.iter().any(|r| r.field == rules::AT && r.value == "4; 5; 6"), "{c:?}");
    // The zero point of a value taken away in the view takes its rule away.
    let mut f = super::super::get(&prj, "t").unwrap().clone();
    super::super::zero_edited(&prj, &mut f, |list| list.clear());
    assert!(f.zero_at.is_empty() && f.zero_rules.is_empty(), "{:?}", f.zero_rules);
}

#[test]
fn a_drawing_is_stored_with_rules_once_opened_and_shown_as_layers() {
    // S10: the reader makes the layers of the values of the own drawings rules (as those of
    // the bodies); the view shows them as they were. A layer after one that stays (here a
    // layer of a variant with elements) stays too, so that the drawing keeps its order.
    let (mut prj, keys) = family();
    let sym = drawings::ensure(&mut prj, "t", Drawing::Plan, &|_, _| None).unwrap();
    let line = |x: f32| crate::symbols::Prim::Line { a: Default::default(), b: crate::geom::P { x, y: 0.0 }, dashed: Default::default(), color: None, width: 0.0 };
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
    u.prims.push(line(1.0));
    u.layers.iter_mut().find(|l| l.key == keys[0] && l.variant.is_empty()).unwrap().prims.push(line(2.0));
    u.name_elements();
    let laid = u.clone();
    let i = prj.property_db.families.iter().position(|f| f.key == "t").unwrap();
    assert!(drawings_of_family_to_rules(&mut prj, i) > 0);
    let u = drawings::stored(&prj, &sym).unwrap().clone();
    assert!(u.layers.iter().all(|l| l.prims.is_empty()), "{:?}", u.layers);
    assert_eq!((u.prims.len(), u.rules.list.len()), (2, 2));
    let shown = drawing_view(&prj, "t", Drawing::Plan).unwrap();
    assert_eq!(shown.layers, laid.layers, "shown as drawn");
    assert_eq!(stored(&prj, "t", &shown, Some(&u)), u, "unchanged, stored as it was");
    // A layer of a variant with an element before it: nothing moves.
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
    *u = laid.clone();
    u.layers.insert(0, crate::symbols::SymbolLayer { key: "v".into(), role: crate::symbols::LayerRole::Variant, prims: vec![line(3.0)], ids: vec!["e9".into()], ..Default::default() });
    let before = u.clone();
    assert_eq!(drawings_of_family_to_rules(&mut prj, 0), 0);
    assert_eq!(drawings::stored(&prj, &sym), Some(&before));
}

#[test]
fn a_key_the_family_does_not_know_is_written_so_that_it_stays_no_where_it_is_missing() {
    // B25: the bodies of the built-in socket read the values of the families built on it
    // (`ip55`, `surface`); a device without them had them as no in the older form.
    let (prj, keys) = family();
    let w = layer_condition(&prj, "t", &["surface".into(), "!spd".into(), keys[1].clone()]);
    assert!(w.starts_with("surface != 0") && w.contains("spd == 0"), "{w}");
    let v = values(&prj, &choice(&prj, "1", &[&keys[1]]));
    assert!(!openecraft_parts::expr::holds(&w, &v), "{w}");
    assert_eq!(layer_terms(&prj, "t", &w), Some(vec!["surface".to_string(), "!spd".to_string(), keys[1].clone()]));
    assert_eq!(layer_of_condition(&prj, "t", "surface != 0").as_deref(), Some("surface"));
}

#[test]
fn a_value_of_the_kind_of_its_setting_is_no_problem_any_other_is_read_as_an_expression() {
    // Found with the built-in families in the stored form: their colours by a value
    // (`#8e8f90`) are colours, not expressions that cannot be read.
    let t = Target::Body(0);
    assert!(value_error(&t, &Rule::new(rules::COLOR, "ip55", "#8e8f90")).is_none());
    assert!(value_error(&t, &Rule::new(rules::RAISE, "", "count * 2")).is_none());
    assert!(value_error(&t, &Rule::new(rules::RAISE, "", "count * ")).is_some());
    assert!(value_error(&Target::Element(Drawing::Plan, Element::default()), &Rule::new(rules::TEXT, "", "Kitchen {")).is_none());
}

#[test]
fn advanced_lists_as_rules_only_those_its_layers_cannot_show() {
    // Seen in the body window (block 2 of P5): the colour of the frame of the built-in socket
    // with IP55, stored as a rule, was listed as a locked rule beside the mark of its layer.
    let prj = Project::default();
    let k = "socket.schuko";
    let i = bodies_of(&prj, k).iter().position(|b| b.name == "Frame").unwrap();
    assert!(!of(&prj, k, &Target::Body(i)).is_empty());
    assert!(left_in_view(&prj, k, &Target::Body(i)).is_empty(), "{:?}", left_in_view(&prj, k, &Target::Body(i)));
}

#[test]
fn a_key_the_family_reads_but_has_not_is_named_by_the_family_that_has_it() {
    // B23: a base socket whose body reads `ip55` of the families building on it (written `ip55 != 0`).
    let mut prj = Project::default();
    let mut lid = Body::new(Shape::Box { size: [60.0, 60.0, 8.0] });
    lid.when = vec!["ip55".into()];
    super::super::set_bodies(&mut prj, "socket", vec![lid]).unwrap();
    let names = foreign_names(&prj, "socket");
    assert!(names.get("ip55").is_some_and(|n| !n.is_empty() && n != "ip55"), "{names:?}");
    assert!(!foreign_names(&prj, "socket.schuko").contains_key("ip55"), "the socket outlet has it itself");
}

#[test]
fn the_line_stub_of_the_plan_symbol_is_a_target_with_rules_of_its_own() {
    // B1.13, P8: hidden and moved by its rules, stored with the drawing, listed and
    // following when a point before it is taken away.
    use crate::geom::p;
    use crate::model::symlib::UserPin;
    let (mut prj, keys) = family();
    let sym = drawings::ensure(&mut prj, "t", Drawing::Plan, &|_, _| None).unwrap();
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
    u.pins = vec![UserPin { pos: p(0.0, 0.0), label: "a".into(), internal: false, when: String::new() }, UserPin { pos: p(0.0, 4.0), label: "b".into(), internal: false, when: String::new() }];
    let stub = Target::LineStub(1);
    assert_eq!(stub.kind(), super::super::schema::ElementKind::LineStub);
    assert!(set(&mut prj, "t", &stub, None, Some(Rule::new(rules::TEXT, "", "x"))).is_err(), "only visible and its place");
    set(&mut prj, "t", &stub, None, Some(Rule::new(rules::VISIBLE, "Schutzart = IP44", "nein"))).unwrap();
    set(&mut prj, "t", &stub, None, Some(Rule::new(rules::AT, "USB", "6; 4"))).unwrap();
    assert!(set(&mut prj, "t", &Target::LineStub(5), None, Some(Rule::new(rules::VISIBLE, "", "nein"))).is_err());
    assert_eq!(of(&prj, "t", &stub).len(), 2);
    assert!(of(&prj, "t", &Target::LineStub(0)).is_empty());
    assert!(targets(&prj, "t").iter().any(|(t, _)| *t == stub));
    assert!(list(&prj, "t", &values(&prj, &choice(&prj, "1", &[]))).iter().any(|l| l.kind == "line_stub" && l.of == "1"));
    let def = crate::symlib::to_def(prj.symbols.iter().find(|u| u.key == sym).unwrap());
    let at = |o: &[String]| crate::symlib::variant_def(&def, "v", "1", o).pins.iter().map(|x| (x.pos.x, x.pos.y)).collect::<Vec<_>>();
    assert_eq!(at(&[]), [(0.0, 0.0), (0.0, 4.0)]);
    assert_eq!(at(&[keys[0].clone()]), [(0.0, 0.0)], "hidden with IP44");
    let usb: String = super::super::options(&prj, "t").into_iter().find(|(_, o)| o.name == "USB").map(|(_, o)| o.key.clone()).unwrap();
    assert_eq!(at(&[usb]), [(0.0, 0.0), (6.0, 4.0)], "moved with USB");
    // The point before it taken away: the rules stay with it.
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
    crate::symlib::remove_pin(u, 0);
    assert_eq!(of(&prj, "t", &Target::LineStub(0)).len(), 2);
}

#[test]
fn the_zero_point_of_a_drawing_is_a_target_with_rules_of_its_own() {
    // B23.7 (found with the mouse in P22c): rules at the zero point in 2D as in 3D, stored
    // with the drawing, listed, and the drawing drawn from where they put it.
    use crate::geom::p;
    use crate::model::symlib::UserPin;
    let (mut prj, _) = family();
    let sym = drawings::ensure(&mut prj, "t", Drawing::Plan, &|_, _| None).unwrap();
    prj.symbols.iter_mut().find(|u| u.key == sym).unwrap().pins = vec![UserPin { pos: p(0.0, 0.0), label: "a".into(), internal: false, when: String::new() }];
    let zero = Target::DrawingZero(Drawing::Plan);
    assert_eq!(zero.kind(), super::super::schema::ElementKind::Zero);
    assert!(set(&mut prj, "t", &zero, None, Some(Rule::new(rules::VISIBLE, "", "nein"))).is_err(), "only its place");
    set(&mut prj, "t", &zero, None, Some(Rule::new(rules::AT, "USB", "2; 3"))).unwrap();
    assert_eq!(of(&prj, "t", &zero).len(), 1);
    assert!(of(&prj, "t", &Target::DrawingZero(Drawing::Schematic)).is_empty());
    assert!(targets(&prj, "t").iter().any(|(t, _)| *t == zero));
    assert!(list(&prj, "t", &values(&prj, &choice(&prj, "1", &[]))).iter().any(|l| l.kind == "plan" && l.of == "zero"));
    let def = crate::symlib::to_def(prj.symbols.iter().find(|u| u.key == sym).unwrap());
    let at = |o: &[String]| crate::symlib::variant_def(&def, "v", "1", o).pins.iter().map(|x| (x.pos.x, x.pos.y)).collect::<Vec<_>>();
    assert_eq!(at(&[]), [(0.0, 0.0)]);
    let usb: String = super::super::options(&prj, "t").into_iter().find(|(_, o)| o.name == "USB").map(|(_, o)| o.key.clone()).unwrap();
    assert_eq!(at(&[usb]), [(-2.0, -3.0)], "drawn from the zero point the rule puts at 2; 3");
}

#[test]
fn an_element_without_rules_is_named_by_its_id() {
    // Found with the mouse (P22d): the window of the first rule of an element said
    // "Rules for  › Visible".
    let prj = Project::default();
    let e = crate::symbols::layers::Element { id: "e5".into(), index: 4, ..Default::default() };
    assert_eq!(target_name(&prj, "socket.schuko", &Target::Element(Drawing::Plan, e)), "e5");
    let e = crate::symbols::layers::Element { index: 2, ..Default::default() };
    assert_eq!(target_name(&prj, "socket.schuko", &Target::Element(Drawing::Plan, e)), "3");
    assert_eq!(target_name(&prj, "socket.schuko", &Target::Zero), openecraft_i18n::tr("Zero point"));
}
