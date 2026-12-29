use super::*;
use crate::families::drawings::{self, add_named_parameter, NamedParameter, ParameterKind};
use crate::model::families::DeviceFamily;
use openecraft_parts::bodies::Body;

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

fn device(prj: &Project, options: &[&str]) -> FamilyChoice {
    super::super::choice(prj, "t", "1", &options.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

#[test]
fn the_values_of_a_device_name_every_parameter() {
    // Found in P1: a name the values do not know is its text, and a text holds.
    let (prj, keys) = family();
    let v = of_device(&prj, &device(&prj, &[]));
    for k in &keys {
        assert_eq!(v.get(k), Some(&0.0), "{k} in {v:?}");
    }
    assert!(!openecraft_parts::expr::holds(&keys[0], &v));
    assert!(!openecraft_parts::expr::holds("USB", &v));
    assert!(!openecraft_parts::expr::holds("Schutzart == IP44", &v));
    let v = of_device(&prj, &device(&prj, &[&keys[0]]));
    assert!(openecraft_parts::expr::holds(&keys[0], &v) && openecraft_parts::expr::holds("Schutzart == IP44", &v));
    // The size of a body is still given by the body (not a 0 of the values).
    assert!(!v.contains_key("width"));
}

#[test]
fn one_way_to_read_and_write_a_property_in_every_context() {
    let (mut prj, keys) = family();
    let t = Target::Body(0);
    let red = "#ff0000";
    assert_eq!(origin(&prj, "t", &t, r::COLOR, &of_device(&prj, &device(&prj, &[]))), Origin::Own);
    // Always: the base value itself, no rule.
    set(&mut prj, "t", &t, r::AT, "1; 2; 3", &Context::Always).unwrap();
    assert_eq!(base(&prj, "t", &t, r::AT).as_deref(), Some("1; 2; 3"));
    assert!(fr::of(&prj, "t", &t).is_empty());
    // A layer: a rule with the condition of that value; set again it is the same rule.
    let param = params::of_family(&prj, "t").list.iter().find(|p| p.values.iter().any(|v| v.key == keys[1])).unwrap().key.clone();
    let ip55 = Context::Layer { param, value: keys[1].clone() };
    set(&mut prj, "t", &t, r::COLOR, red, &ip55).unwrap();
    set(&mut prj, "t", &t, r::COLOR, red, &ip55).unwrap();
    assert_eq!(fr::of(&prj, "t", &t).len(), 1);
    let on = of_device(&prj, &device(&prj, &[&keys[1]]));
    let off = of_device(&prj, &device(&prj, &[&keys[0]]));
    assert_eq!(get(&prj, "t", &t, r::COLOR, &on).as_deref(), Some(red));
    assert_eq!(get(&prj, "t", &t, r::COLOR, &off), base(&prj, "t", &t, r::COLOR));
    assert_eq!(origin(&prj, "t", &t, r::COLOR, &on), Origin::Rule(0));
    assert_eq!(origin(&prj, "t", &t, r::COLOR, &off), Origin::Own);
    // The rule is the layer of IP55, the view says so.
    assert_eq!(layers(&prj, "t").len(), 1);
    assert!(only_expert(&prj, "t").is_empty());
    // A comparison is a rule only Expert edits (B3.8).
    set(&mut prj, "t", &t, r::RAISE, "5", &Context::When("Anzahl > 1".into())).unwrap();
    assert_eq!(only_expert(&prj, "t").len(), 1);
    // Reset takes the rule of the context away.
    reset(&mut prj, "t", &t, r::COLOR, &ip55).unwrap();
    assert_eq!(get(&prj, "t", &t, r::COLOR, &on), base(&prj, "t", &t, r::COLOR));
    // A field no rule can be put on is refused.
    assert!(set(&mut prj, "t", &t, r::LABEL, "x", &Context::Always).is_err());
}

#[test]
fn an_older_layer_reads_as_a_rule() {
    let (mut prj, keys) = family();
    let mut list = super::super::bodies_of(&prj, "t");
    list[0].changes.push(openecraft_parts::bodies::BodyChange { when: vec![keys[1].clone()], color: Some([255, 0, 0]), ..Default::default() });
    super::super::set_bodies(&mut prj, "t", list).unwrap();
    let on = of_device(&prj, &device(&prj, &[&keys[1]]));
    assert_eq!(get(&prj, "t", &Target::Body(0), r::COLOR, &on).as_deref(), Some("#ff0000"));
    assert_eq!(layers(&prj, "t").len(), 1);
}

#[test]
fn a_body_of_the_base_family_is_inherited() {
    let (mut prj, _) = family();
    let child = super::super::new_from(&mut prj, "t", true).unwrap();
    let v = of_device(&prj, &super::super::choice(&prj, &child, "1", &[]));
    assert_eq!(origin(&prj, &child, &Target::Body(0), r::COLOR, &v), Origin::Inherited("T".into()));
}

/// B10: one window shows every property of the description: each one a body of each shape
/// shows is read by `base` and written by `set` in the context Always, with or without rules.
#[test]
fn every_property_a_body_shows_is_read_and_written_the_one_way() {
    use crate::families::schema::{ElementKind, Schema};
    let schema = Schema::builtin();
    let (expert, model) = (schema.level("expert").unwrap(), schema.view("model").unwrap());
    let shapes = [
        Shape::Box { size: [10.0, 20.0, 30.0] },
        Shape::Pyramid { size: [10.0, 20.0, 30.0] },
        Shape::Cylinder { r: 5.0, len: 12.0, axis: 2 },
        Shape::Extrusion { outline: vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]], depth: 7.0 },
    ];
    for shape in shapes {
        let (mut prj, _) = family();
        let mut b = Body::new(shape);
        b.name = "part".into();
        super::super::set_bodies(&mut prj, "t", vec![b]).unwrap();
        let t = Target::Body(0);
        let get = |prj: &Project, k: &str| base(prj, "t", &t, k).unwrap_or_default();
        for p in schema.shown_for(ElementKind::Body, expert, model, &|k| get(&prj, k)) {
            // The outline is drawn, not typed; the group is chosen from the groups.
            if matches!(p.key, "outline" | "group") {
                continue;
            }
            let now = base(&prj, "t", &t, p.key);
            assert!(now.is_some(), "{} of a {} body is not read", p.key, get(&prj, SHAPE));
            if p.key == SHAPE || p.key == r::VISIBLE {
                continue;
            }
            let new = match p.key {
                NAME => "lid".to_string(),
                r::MODE => "grows".into(),
                r::AXIS => "0".into(),
                r::JOIN => "difference".into(),
                r::COLOR => "#102030".into(),
                r::AT | r::SIZE | r::STEP => "1; 2; 3".into(),
                r::REPEAT | r::RAISE => "count".into(),
                r::UNCUT => "ja".into(),
                _ => "4".into(),
            };
            set(&mut prj, "t", &t, p.key, &new, &Context::Always).unwrap_or_else(|e| panic!("{}: {e}", p.key));
            let read = get(&prj, p.key);
            let read = if p.key == r::COLOR { r::color(&read).map(r::color_text).unwrap_or(read) } else { read };
            let want = if p.key == r::COLOR { r::color("#102030").map(r::color_text).unwrap() } else { new.clone() };
            assert_eq!(read, want, "{} of a {} body", p.key, get(&prj, SHAPE));
        }
    }
    // A measure that is no number, or not above zero, is refused and changes nothing.
    let (mut prj, _) = family();
    super::super::set_bodies(&mut prj, "t", vec![Body::new(Shape::Cylinder { r: 5.0, len: 12.0, axis: 2 })]).unwrap();
    let before = prj.clone();
    assert!(set(&mut prj, "t", &Target::Body(0), RADIUS, "-1", &Context::Always).is_err());
    assert!(set(&mut prj, "t", &Target::Body(0), NAME, "x", &Context::When("USB".into())).is_err(), "a name has no rules");
    assert!(prj == before);
}

#[test]
fn a_value_is_set_and_read_in_the_layer_of_a_value() {
    // S10, B10 for Advanced: the layer of a value is a context; what is set there is a rule
    // with its condition, read back in that context and shown as the change by the value.
    let (mut prj, keys) = family();
    let ctx = layer_context(&prj, "t", &keys[1]).expect("a value of a choice is a layer");
    let usb = params::of_family(&prj, "t").list.iter().find(|p| p.kind == Kind::YesNo).unwrap().key.clone();
    assert!(matches!(layer_context(&prj, "t", &format!("!{usb}")), Some(Context::Layer { value, .. }) if value == params::NO));
    assert_eq!(layer_context(&prj, "t", "nothing"), None);
    let t = fr::body_target(0);
    assert_eq!(in_context(&prj, "t", &t, r::COLOR, &ctx), None);
    set(&mut prj, "t", &t, r::COLOR, "#ff0000", &ctx).unwrap();
    assert_eq!(in_context(&prj, "t", &t, r::COLOR, &ctx).as_deref(), Some("#ff0000"));
    assert_eq!(in_context(&prj, "t", &t, r::COLOR, &Context::Always), base(&prj, "t", &t, r::COLOR));
    let view = fr::view(&prj, "t", &super::super::bodies_of(&prj, "t")[0]);
    assert_eq!(view.change_by(&keys[1]).and_then(|c| c.color), Some([255, 0, 0]));
}

#[test]
fn how_many_times_is_the_formula_of_the_way_a_body_follows_the_number_and_a_cut_cuts_by_order() {
    // Block 2 of P5: one row "How many times" for each way (as a rule on it sets it); cutting
    // away takes from the bodies before it (B7.3), no setting "Cuts" is made.
    let (mut prj, _) = family();
    let t = Target::Body(0);
    set(&mut prj, "t", &t, r::MODE, "grows", &Context::Always).unwrap();
    assert_eq!(base(&prj, "t", &t, r::REPEAT).as_deref(), Some("count-1"));
    // With the step its copies need (block 2b: the same as Advanced and Expert).
    assert!(super::super::bodies_of(&prj, "t")[0].step_for(&Values::new()) != [0.0; 3]);
    set(&mut prj, "t", &t, r::REPEAT, "count-2", &Context::Always).unwrap();
    let b = super::super::bodies_of(&prj, "t")[0].clone();
    assert_eq!((b.grow.as_str(), b.repeat.as_str(), b.mode()), ("count-2", "", "grows"));
    set(&mut prj, "t", &t, r::JOIN, "difference", &Context::Always).unwrap();
    let b = super::super::bodies_of(&prj, "t")[0].clone();
    assert_eq!((b.join, b.old_cuts), (openecraft_parts::bodies::Join::Difference, None));
}

#[test]
fn a_field_of_a_connection_is_taken_over_one_by_one_and_taken_back() {
    // Block 2c of P5 (concept v2 0.6, Mock 19): the electrical fields of a connection come
    // from the base family field by field; one set here is its own value until taken back.
    let mut prj = Project::default();
    let k = super::super::new_from(&mut prj, "socket.schuko", true).unwrap();
    let t = Target::Connection(0);
    let values = Values::new();
    assert!(matches!(origin(&prj, &k, &t, r::POTENTIAL, &values), Origin::Inherited(_)));
    assert!(!over_base(&prj, &k, &t, r::POTENTIAL));
    let before = get(&prj, &k, &t, r::POTENTIAL, &values);
    set(&mut prj, &k, &t, r::POTENTIAL, "control", &Context::Always).unwrap();
    assert_eq!(get(&prj, &k, &t, r::POTENTIAL, &values).as_deref(), Some("control"));
    assert_eq!(origin(&prj, &k, &t, r::POTENTIAL, &values), Origin::Own);
    assert!(over_base(&prj, &k, &t, r::POTENTIAL));
    // The other fields stay taken over.
    assert!(matches!(origin(&prj, &k, &t, r::DIRECTION, &values), Origin::Inherited(_)), "{:?}", origin(&prj, &k, &t, r::DIRECTION, &values));
    assert!(back_to_base(&mut prj, &k, &t, r::POTENTIAL).unwrap());
    assert_eq!(get(&prj, &k, &t, r::POTENTIAL, &values), before);
    assert!(matches!(origin(&prj, &k, &t, r::POTENTIAL, &values), Origin::Inherited(_)));
    assert!(!back_to_base(&mut prj, &k, &t, r::POTENTIAL).unwrap());
}

#[test]
fn a_renamed_connection_with_a_value_of_its_own_can_go_back_to_the_base() {
    // Driftprüfung P16: the base families are searched along the name a renamed connection
    // inherits from (L renamed L1 still has the value of L), so its own value can be taken back.
    let mut prj = Project::default();
    let k = super::super::new_from(&mut prj, "socket.schuko", true).unwrap();
    let t = Target::Connection(0);
    let values = Values::new();
    let old = super::super::connections_of(&prj, &k)[0].name.clone();
    let before = get(&prj, &k, &t, r::POTENTIAL, &values);
    super::super::drawings::rename_connection(&mut prj, &k, &old, "L1").unwrap();
    assert_eq!(super::super::connections_of(&prj, &k)[0].name, "L1");
    assert!(!over_base(&prj, &k, &t, r::POTENTIAL));
    set(&mut prj, &k, &t, r::POTENTIAL, "control", &Context::Always).unwrap();
    assert!(over_base(&prj, &k, &t, r::POTENTIAL));
    assert!(back_to_base(&mut prj, &k, &t, r::POTENTIAL).unwrap());
    assert_eq!(get(&prj, &k, &t, r::POTENTIAL, &values), before);
    assert_eq!(super::super::connection_line(&prj, &k, "L1").len(), 2);
}

#[test]
fn every_condition_is_a_context_and_the_zero_point_has_a_base_value() {
    // Block 2c of P5: no field of its own for a condition of two values or a comparison; the
    // place of the zero point set always is the family's own zero point, not a rule.
    let (mut prj, keys) = family();
    assert_eq!(context_of(&prj, "t", &[]), Context::Always);
    assert!(matches!(context_of(&prj, "t", std::slice::from_ref(&keys[1])), Context::Layer { .. }));
    let two = context_of(&prj, "t", &[keys[0].clone(), keys[1].clone()]);
    let Context::When(w) = &two else { panic!("{two:?}") };
    assert_eq!(*w, fr::layer_condition(&prj, "t", &[keys[0].clone(), keys[1].clone()]));
    super::super::own_connections(&mut prj, "t").unwrap().push(crate::model::families::Connection { name: "L".into(), ..Default::default() });
    let t = Target::Connection(0);
    set(&mut prj, "t", &t, r::AT, "1; 2; 3", &two).unwrap();
    assert_eq!(in_context(&prj, "t", &t, r::AT, &two).as_deref(), Some("1; 2; 3"));
    assert_ne!(in_context(&prj, "t", &t, r::AT, &Context::Always).as_deref(), Some("1; 2; 3"));
    set(&mut prj, "t", &fr::zero_target(), r::AT, "0; 0; 28", &Context::Always).unwrap();
    assert_eq!(super::super::zero_of(&prj, "t"), [0.0, 0.0, 28.0]);
    assert!(fr::of(&prj, "t", &fr::zero_target()).is_empty());
}

#[test]
fn the_geometry_of_an_element_of_a_drawing_goes_through_the_values() {
    // 2c of P5: position, rotation, line and look of an element of a drawing are base values of
    // the values (as for bodies), set and read by the key of the description; a property the
    // element has not is no base value.
    use crate::families::drawings::Drawing;
    use crate::geom::p;
    use crate::symbols::{layers::Element, Prim};
    let (mut prj, _) = family();
    let sym = drawings::ensure(&mut prj, "t", Drawing::Plan, &|_, _| None).unwrap();
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
    u.prims = vec![Prim::Line { a: p(0.0, 0.0), b: p(4.0, 0.0), dashed: Default::default(), color: None, width: 0.0 }, Prim::Text { pos: p(1.0, 1.0), text: "x".into(), size: 2.0, anchor: crate::symbols::Anchor::Left, angle: None, color: None, valign: Default::default(), width_factor: 1.0 }];
    let line = Target::Element(Drawing::Plan, Element { index: 0, ..Default::default() });
    let text = Target::Element(Drawing::Plan, Element { index: 1, ..Default::default() });
    assert_eq!(base(&prj, "t", &line, r::AT).as_deref(), Some("0; 0"));
    assert_eq!(base(&prj, "t", &line, "line_width").as_deref(), Some("0"));
    set(&mut prj, "t", &line, r::AT, "2; 3", &Context::Always).unwrap();
    set(&mut prj, "t", &line, "line_width", "0.5", &Context::Always).unwrap();
    set(&mut prj, "t", &text, "rotation", "90", &Context::Always).unwrap();
    set(&mut prj, "t", &text, r::COLOR, "#ff0000", &Context::Always).unwrap();
    assert_eq!(base(&prj, "t", &line, r::AT).as_deref(), Some("2; 3"));
    assert_eq!(base(&prj, "t", &line, "line_width").as_deref(), Some("0.5"));
    assert_eq!(base(&prj, "t", &text, "rotation").as_deref(), Some("90"));
    assert_eq!(base(&prj, "t", &text, r::COLOR).as_deref(), Some("#ff0000"));
    assert!(fr::of(&prj, "t", &text).is_empty(), "the colour of the text itself, no rule");
    assert!(base(&prj, "t", &line, r::TEXT).is_none() && base(&prj, "t", &text, "fill").is_none());
}

#[test]
fn a_connection_repeats_as_a_body_with_a_step_for_each_view() {
    // B6.1, B6.2 (review R53.6): mode, how many times and the step of a connection are read
    // and written the one way; the step of a 2D drawing is kept apart from the one in 3D.
    let (mut prj, _) = family();
    super::super::own_connections(&mut prj, "t").unwrap().push(crate::model::families::Connection { name: "L".into(), ..Default::default() });
    let t = Target::Connection(0);
    assert_eq!(base(&prj, "t", &t, r::MODE).as_deref(), Some("once"));
    // Without a step of its own: one piece (the box, 80 mm) to the right.
    assert_eq!(base(&prj, "t", &t, r::STEP).as_deref(), Some("80; 0; 0"));
    set(&mut prj, "t", &t, r::MODE, "per_piece", &Context::Always).unwrap();
    set(&mut prj, "t", &t, r::REPEAT, "count - 1", &Context::Always).unwrap();
    assert_eq!(stored_key(&t, r::STEP, "schematic"), r::STEP_2D);
    assert_eq!(stored_key(&t, r::STEP, "model"), r::STEP);
    assert_eq!(stored_key(&Target::Body(0), r::STEP, "schematic"), r::STEP);
    set(&mut prj, "t", &t, stored_key(&t, r::STEP, "schematic"), "0; -6; 0", &Context::Always).unwrap();
    let c = &super::super::connections_of(&prj, "t")[0];
    assert_eq!((c.repeat_mode(), c.times.as_str(), c.step_2d, c.step), (openecraft_parts::repeat::Mode::PerPiece, "count - 1", Some([0.0, -6.0]), None));
    assert_eq!(base(&prj, "t", &t, r::STEP_2D).as_deref(), Some("0; -6"));
    // Once again: the mode is not written.
    set(&mut prj, "t", &t, r::MODE, "once", &Context::Always).unwrap();
    assert!(super::super::connections_of(&prj, "t")[0].mode.is_empty());
}

#[test]
fn the_step_of_a_connection_in_a_drawing_takes_the_name_of_a_piece_as_in_3d() {
    // Review R56.9: „der 2D-Schritt bietet nur Zahlen, keine Stücknamen“ – `piece` in 2D is
    // the step of the layer repeated per piece, worked out where its point is placed.
    let (mut prj, _) = family();
    super::super::own_connections(&mut prj, "t").unwrap().push(crate::model::families::Connection { name: "L".into(), ..Default::default() });
    let t = Target::Connection(0);
    set(&mut prj, "t", &t, r::MODE, "per_piece", &Context::Always).unwrap();
    set(&mut prj, "t", &t, r::STEP_2D, "piece; 4", &Context::Always).unwrap();
    let c = super::super::connections_of(&prj, "t")[0].clone();
    assert_eq!((c.step_2d, c.steps_2d[0].as_str(), c.steps_2d[1].as_str()), (Some([0.0, 4.0]), "piece", ""));
    assert_eq!(base(&prj, "t", &t, r::STEP_2D).as_deref(), Some("piece; 4"));
    // Placed: `piece` is the step of the layer repeated per piece, the same as a point
    // without a step of its own (N) moves by.
    use crate::model::symlib::{UserPin, UserSymbol};
    use crate::symbols::layers as lay;
    let mut u = UserSymbol { pins: vec![UserPin { pos: lay::P { x: 0.0, y: 0.0 }, label: "L".into(), internal: false, when: String::new() }, UserPin { pos: lay::P { x: 2.0, y: 0.0 }, label: "N".into(), internal: false, when: String::new() }], ..Default::default() };
    let n = crate::model::families::Connection { name: "N".into(), mode: "per_piece".into(), ..Default::default() };
    super::super::drawings::pins_per_piece(&mut u, &[c, n]);
    let pins = lay::pins(&u.layers, "2", &[]);
    let at = |name: &str| pins.iter().find(|x| x.label == name).map(|x| (x.pos.x, x.pos.y)).unwrap();
    let piece = at("N2").0 - at("N1").0;
    assert!(piece > 0.0);
    assert_eq!(at("L2"), (piece, 4.0));
}

#[test]
fn the_group_and_a_step_by_a_name_of_a_body_are_read_and_written_the_one_way() {
    // B1, B10: every level and the window of Expert draw the group and the step from the
    // description; a part of the step may be a name (the width of one piece).
    let (mut prj, _) = family();
    let t = Target::Body(0);
    assert_eq!(base(&prj, "t", &t, GROUP).as_deref(), Some(""));
    set(&mut prj, "t", &t, GROUP, "g1", &Context::Always).unwrap();
    set(&mut prj, "t", &t, r::STEP, "piece; 0; 2.5", &Context::Always).unwrap();
    let b = &super::super::bodies_of(&prj, "t")[0];
    assert_eq!((b.group.as_str(), b.steps[0].as_str(), b.step[2]), ("g1", "piece", 2.5));
    assert_eq!(base(&prj, "t", &t, r::STEP).as_deref(), Some("piece; 0; 2.5"));
    set(&mut prj, "t", &t, r::STEP, "80; 0; 0", &Context::Always).unwrap();
    let b = &super::super::bodies_of(&prj, "t")[0];
    assert_eq!((b.step[0], b.steps[0].as_str()), (80.0, ""));
}

#[test]
fn not_cut_away_and_moved_out_by_are_read_and_written_the_one_way() {
    // Both are rows of the description now: every level reads and writes them through values.
    let (mut prj, _) = family();
    let t = Target::Body(0);
    assert_eq!(base(&prj, "t", &t, r::UNCUT).as_deref(), Some("nein"));
    set(&mut prj, "t", &t, r::UNCUT, "true", &Context::Always).unwrap();
    set(&mut prj, "t", &t, r::RAISE, "28*surface", &Context::Always).unwrap();
    let b = &super::super::bodies_of(&prj, "t")[0];
    assert!(b.uncut);
    assert_eq!(b.raise, "28*surface");
}

#[test]
fn a_connection_names_its_step_as_a_body_and_offers_no_growing() {
    // Review R55.5: the step of a connection is a number or a name of the values, `piece` the
    // size of one piece, read and written as the step of a body; a point has no length to grow.
    let (mut prj, _) = family();
    super::super::own_connections(&mut prj, "t").unwrap().push(crate::model::families::Connection { name: "L".into(), ..Default::default() });
    let t = Target::Connection(0);
    set(&mut prj, "t", &t, r::STEP, "2*piece; 0; 3", &Context::Always).unwrap();
    assert_eq!(base(&prj, "t", &t, r::STEP).as_deref(), Some("2*piece; 0; 3"));
    let c = super::super::connections_of(&prj, "t")[0].clone();
    assert_eq!(super::super::connection_step(&c, &Values::new(), openecraft_parts::bodies::OnePiece { size: [80.0, 10.0, 5.0], step: [80.0, 0.0, 0.0] }), [160.0, 0.0, 3.0]);
    set(&mut prj, "t", &t, r::STEP, "12; 0; 0", &Context::Always).unwrap();
    let c = super::super::connections_of(&prj, "t")[0].clone();
    assert_eq!((c.step, c.steps.iter().all(String::is_empty)), (Some([12.0, 0.0, 0.0]), true));
    let modes = |k| match crate::families::schema::Schema::builtin().prop(k, r::MODE).unwrap().value {
        crate::families::schema::ValueType::Choice(list) => list.iter().map(|(m, _)| *m).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    assert_eq!(modes(crate::families::schema::ElementKind::Connection), ["once", "per_piece", "after"]);
    assert!(modes(crate::families::schema::ElementKind::Body).contains(&"grows"));
}

/// One element of each kind (each shape of a body and of a drawn element, a connection, a line
/// stub, the zero point, a group) of a family, with the target of its rules.
fn every_element() -> (Project, Vec<(crate::families::schema::ElementKind, Target)>) {
    use crate::families::drawings::Drawing;
    use crate::families::schema::ElementKind;
    use crate::geom::p;
    use crate::symbols::{layers::Element, Prim};
    let (mut prj, _) = family();
    let shapes = [
        Shape::Box { size: [10.0, 20.0, 30.0] },
        Shape::Pyramid { size: [10.0, 20.0, 30.0] },
        Shape::Cylinder { r: 5.0, len: 12.0, axis: 2 },
        Shape::Extrusion { outline: vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]], depth: 7.0 },
    ];
    let mut bodies = Vec::new();
    for (i, s) in shapes.into_iter().enumerate() {
        let mut b = Body::new(s);
        b.name = format!("part{i}");
        bodies.push(b);
    }
    super::super::set_bodies(&mut prj, "t", bodies).unwrap();
    let mut f = super::super::editable(super::super::get(&prj, "t").unwrap());
    f.groups.push(crate::model::families::BodyGroup { key: "g1".into(), name: "Frame".into(), ..Default::default() });
    super::super::define(&mut prj, f).unwrap();
    let mut list = super::super::bodies_of(&prj, "t");
    list[0].group = "g1".into();
    super::super::set_bodies(&mut prj, "t", list).unwrap();
    super::super::own_connections(&mut prj, "t").unwrap().push(crate::model::families::Connection { name: "L".into(), ..Default::default() });
    let mut out: Vec<(ElementKind, Target)> = (0..4).map(|i| (ElementKind::Body, Target::Body(i))).collect();
    for d in Drawing::ALL {
        let sym = drawings::ensure(&mut prj, "t", d, &|_, _| None).unwrap();
        let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
        u.prims = vec![
            Prim::Line { a: p(0.0, 0.0), b: p(4.0, 0.0), dashed: Default::default(), color: None, width: 0.0 },
            Prim::Curve { pts: vec![p(0.0, 0.0), p(4.0, 4.0)], handles: vec![[p(1.0, 0.0), p(3.0, 4.0)]], closed: false, fill: false, style: Default::default() },
            Prim::Path { pts: vec![p(0.0, 0.0), p(4.0, 0.0), p(4.0, 2.0), p(0.0, 2.0)], closed: true, fill: false, color: None, width: 0.0, dashed: Default::default(), paint: Default::default() },
            Prim::Circle { c: p(2.0, 2.0), r: 1.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 },
            Prim::Text { pos: p(1.0, 1.0), text: "x".into(), size: 2.0, anchor: crate::symbols::Anchor::Left, angle: None, color: None, valign: Default::default(), width_factor: 1.0 },
        ];
        if d == Drawing::Plan {
            u.pins.push(crate::model::symlib::UserPin { pos: p(0.0, 5.0), label: "1".into(), internal: false, when: String::new() });
        }
        out.extend((0..5).map(|index| (ElementKind::Drawn, Target::Element(d, Element { index, ..Default::default() }))));
    }
    out.push((ElementKind::Connection, Target::Connection(0)));
    out.push((ElementKind::LineStub, Target::LineStub(0)));
    out.push((ElementKind::Zero, Target::Zero));
    out.push((ElementKind::Group, Target::Group("g1".into())));
    (prj, out)
}

/// Whether two values of a property are the same: numbers by their value, yes / no by their
/// truth, colours by the colour.
fn same_value(a: &str, b: &str) -> bool {
    let parts = |s: &str| s.split(';').map(|x| x.trim().replace(',', ".")).collect::<Vec<_>>();
    let (pa, pb) = (parts(a), parts(b));
    if pa.len() == pb.len() && pa.iter().zip(&pb).all(|(x, y)| x == y || matches!((x.parse::<f64>(), y.parse::<f64>()), (Ok(m), Ok(n)) if (m - n).abs() < 1e-4)) {
        return true;
    }
    if let (Some(x), Some(y)) = (r::color(a), r::color(b)) {
        return x == y;
    }
    matches!((openecraft_parts::expr::truth(a), openecraft_parts::expr::truth(b)), (Some(x), Some(y)) if x == y)
}

/// T1 of the cross-check after R55 (B3): every property of every kind of element of the
/// description is read and written the one way. The loop runs over the schema, with no list
/// of exceptions: a value of each kind set always is the base value (`base`), the value of the
/// context always (`in_context`) and the value a device without rules sees (`get`).
#[test]
fn every_property_of_every_element_goes_round_the_one_way() {
    use crate::families::schema::Schema;
    let schema = Schema::builtin();
    let (prj, elements) = every_element();
    let values = of_device(&prj, &device(&prj, &[]));
    let mut failed = Vec::new();
    for (kind, t) in &elements {
        let axes = if matches!(t, Target::Element(..) | Target::LineStub(_)) { 2 } else { 3 };
        for p in schema.props(*kind) {
            if let Some(d) = p.depends {
                let other = base(&prj, "t", t, d.key).unwrap_or_default();
                if !d.holds(&other) {
                    continue;
                }
            }
            // An exception is an entry of the one list (S8), counted below.
            if crate::families::schema::excepted(*kind, p.key) {
                continue;
            }
            let what = format!("{kind:?} {t:?} {}", p.key);
            let Some(now) = base(&prj, "t", t, p.key) else {
                failed.push(format!("{what}: not read"));
                continue;
            };
            let new = p.value.example(&now, axes);
            let mut after = prj.clone();
            if let Err(e) = set(&mut after, "t", t, p.key, &new, &Context::Always) {
                failed.push(format!("{what}: {new} refused ({e})"));
                continue;
            }
            for (how, read) in [("base", base(&after, "t", t, p.key)), ("in_context", in_context(&after, "t", t, p.key, &Context::Always)), ("get", get(&after, "t", t, p.key, &values))] {
                if !read.as_deref().is_some_and(|x| same_value(x, &new)) {
                    failed.push(format!("{what}: set {new}, {how} reads {read:?}"));
                }
            }
        }
    }
    assert!(failed.is_empty(), "{} properties not read and written the one way:\n{}", failed.len(), failed.join("\n"));
    // S8: the exceptions only get fewer (6 on 19.12.2026, T1 of the cross-check).
    assert!(crate::families::schema::EXCEPTIONS.len() <= 6, "the list of exceptions grew");
}

#[test]
fn a_body_made_in_a_layer_reads_hidden_as_its_base_value() {
    // Cross-check after R55, 1.3 a: a body made in a layer is kept as `visible "" nein` and
    // `visible <value> ja`; its base value is no, in every window and over the command line,
    // and set always it changes what is read (before: yes, whatever was set).
    let (mut prj, keys) = family();
    let t = Target::Body(0);
    let mut list = super::super::bodies_of(&prj, "t");
    list[0].rules = vec![Rule::new(r::VISIBLE, "", "nein"), Rule::new(r::VISIBLE, &keys[1], "ja")];
    super::super::set_bodies(&mut prj, "t", list).unwrap();
    assert_eq!(base(&prj, "t", &t, r::VISIBLE).as_deref(), Some("nein"));
    assert_eq!(in_context(&prj, "t", &t, r::VISIBLE, &Context::Always).as_deref(), Some("nein"));
    set(&mut prj, "t", &t, r::VISIBLE, "ja", &Context::Always).unwrap();
    assert_eq!(base(&prj, "t", &t, r::VISIBLE).as_deref(), Some("ja"));
    assert_eq!(fr::of(&prj, "t", &t).len(), 1, "yes is the body's own value: no rule without condition");
    // A part left empty keeps its value; terminals keep what was entered.
    set(&mut prj, "t", &t, r::AT, "1; 2; 3", &Context::Always).unwrap();
    set(&mut prj, "t", &t, r::AT, "5; ; 7", &Context::Always).unwrap();
    assert_eq!(base(&prj, "t", &t, r::AT).as_deref(), Some("5; 2; 7"));
    super::super::own_connections(&mut prj, "t").unwrap().push(crate::model::families::Connection { name: "L".into(), ..Default::default() });
    set(&mut prj, "t", &Target::Connection(0), r::TERMINALS, "2,5", &Context::Always).unwrap();
    assert_eq!(base(&prj, "t", &Target::Connection(0), r::TERMINALS).as_deref(), Some("2.5"));
}

#[test]
fn the_step_of_a_point_of_a_drawing_has_no_rules_of_the_model() {
    // Found in P14 (review R56.9): "when" at the step of a point of a drawing opened the rules
    // of the step on the 3D model; the drawing's step is its own (B6.2).
    let t = Target::Connection(0);
    assert!(!ruled_in_drawing(&t, r::STEP));
    assert!(ruled_in_drawing(&t, r::LABEL) && ruled_in_drawing(&t, r::AT));
    assert!(ruled_in_drawing(&Target::Body(0), r::STEP));
}

#[test]
fn a_connection_renamed_keeps_what_it_takes_from_its_base() {
    // Belegprüfung nach P14: L renamed L1 in a copy of type F lost its place, potential,
    // voltage and cross-section (they were inherited by the name of the connection).
    for child in [false, true] {
        let mut prj = Project::default();
        let key = super::super::new_from(&mut prj, "socket.schuko", child).unwrap();
        let before = super::super::connections_of(&prj, &key).into_iter().find(|c| c.name == "L").unwrap();
        let i = super::super::connections_of(&prj, &key).iter().position(|c| c.name == "L").unwrap();
        set(&mut prj, &key, &Target::Connection(i), r::LABEL, "L1", &Context::Always).unwrap();
        let list = super::super::connections_of(&prj, &key);
        let after = list.iter().find(|c| c.name == "L1").unwrap_or_else(|| panic!("{list:?}"));
        assert_eq!(crate::model::families::Connection { name: "L".into(), base: String::new(), ..after.clone() }, before, "child {child}");
        let from = super::super::connection_origin(&prj, &key, "L1");
        assert_eq!(from.get("potential").map(String::as_str), Some("socket"), "child {child}");
        // Renamed back, nothing of its own is left over.
        set(&mut prj, &key, &Target::Connection(i), r::LABEL, "L", &Context::Always).unwrap();
        assert_eq!(super::super::connections_of(&prj, &key)[i], before, "child {child}");
    }
}

#[test]
fn the_step_of_a_connection_shown_is_the_step_its_copies_are_put_by() {
    // Driftprüfung P16 (B3, B6): the field showed 139 (the box round all bodies without the
    // values), the points lay 80 apart (one frame), the sockets 71. One source: the step of
    // the bodies repeated per piece; on the built-in Schuko socket outlet with three
    // pieces L2 lies one insert to the right of L1.
    let mut prj = Project::default();
    let k = super::super::new_from(&mut prj, "socket.schuko", true).unwrap();
    let t = Target::Connection(0);
    set(&mut prj, &k, &t, r::MODE, "per_piece", &Context::Always).unwrap();
    let shown = base(&prj, &k, &t, r::STEP).unwrap();
    assert_eq!(shown, "71; 0; 0");
    let mut choice = super::super::initial(&prj, &k);
    choice.values.insert("count".into(), "3".into());
    let points = super::super::connection_points(&prj, &choice);
    let at = |n: &str| points.iter().find(|(m, _)| m == n).unwrap_or_else(|| panic!("{n} in {points:?}")).1;
    assert!((at("L2")[0] - at("L1")[0] - 71.0).abs() < 1e-3, "{points:?}");
}

#[test]
fn a_connection_renamed_in_a_changed_built_in_family_can_go_back_to_the_base() {
    // Mouse proof P17: L of the socket outlet (changed, so a copy under the built-in key)
    // renamed Lx with 400 V of its own showed no "back to the value of the base family".
    let mut prj = Project::default();
    let mut f = super::super::editable(super::super::get(&prj, "socket.schuko").unwrap());
    f.connections = super::super::own_connection_list(&prj, "socket.schuko");
    f.connections[0].rename("Lx");
    f.connections[0].voltage = Some(400.0);
    // Visible with a value only, as in the mouse proof.
    f.connections[0].when = vec!["usb".into()];
    super::super::define(&mut prj, f).unwrap();
    let t = Target::Connection(0);
    assert!(over_base(&prj, "socket.schuko", &t, r::VOLTAGE), "{:?}", super::super::connection_line(&prj, "socket.schuko", "Lx").iter().map(|(f, _)| &f.key).collect::<Vec<_>>());
    // P18: taken back, the field says where its value comes from again.
    assert!(back_to_base(&mut prj, "socket.schuko", &t, r::VOLTAGE).unwrap());
    let values: Values = [("usb".to_string(), 1.0)].into_iter().collect();
    let line: Vec<_> = super::super::connection_line(&prj, "socket.schuko", "Lx").iter().map(|(f, c)| (f.key.clone(), c.voltage)).collect();
    assert!(matches!(origin(&prj, "socket.schuko", &t, r::VOLTAGE, &values), Origin::Inherited(_)), "{:?} {:?} {:?}", origin(&prj, "socket.schuko", &t, r::VOLTAGE, &values), get(&prj, "socket.schuko", &t, r::VOLTAGE, &values), line);
}

#[test]
fn a_value_taken_back_says_where_it_comes_from_again() {
    // P18: after "back to the value of the base family" the voltage of L had no "Taken over
    // from …" beneath it (a changed built-in family, as in the mouse proof of P17).
    for renamed in [false, true] {
        let mut prj = Project::default();
        let k = "socket.schuko";
        let t = Target::Connection(0);
        let values = Values::new();
        let before = origin(&prj, k, &t, r::VOLTAGE, &values);
        assert!(matches!(before, Origin::Inherited(_)), "{before:?}");
        if renamed {
            let old = super::super::connections_of(&prj, k)[0].name.clone();
            super::super::drawings::rename_connection(&mut prj, k, &old, "Lx").unwrap();
            // Visible with a value only, as in the mouse proof.
            super::super::own_connections(&mut prj, k).unwrap()[0].when = vec!["usb".into()];
        }
        let values: Values = [("usb".to_string(), 1.0)].into_iter().collect();
        let mode = origin(&prj, k, &t, r::MODE, &values);
        assert!(matches!(mode, Origin::Inherited(_)), "{mode:?}");
        set(&mut prj, k, &t, r::VOLTAGE, "400", &Context::Always).unwrap();
        assert_eq!(origin(&prj, k, &t, r::VOLTAGE, &values), Origin::Own);
        // Mouse proof P18: the other fields stay taken over (the repeat read as its own).
        assert_eq!(origin(&prj, k, &t, r::MODE, &values), mode, "{renamed}");
        assert!(over_base(&prj, k, &t, r::VOLTAGE), "{renamed}");
        assert!(back_to_base(&mut prj, k, &t, r::VOLTAGE).unwrap());
        let line: Vec<_> = super::super::connection_line(&prj, k, &super::super::connections_of(&prj, k)[0].name).iter().map(|(f, c)| (f.key.clone(), c.voltage)).collect();
        assert_eq!(origin(&prj, k, &t, r::VOLTAGE, &values), before, "{renamed} {line:?}");
        assert_eq!(origin(&prj, k, &t, r::MODE, &values), mode, "{renamed}");
    }
}

#[test]
fn the_2d_step_of_a_connection_moves_its_further_pieces_at_once() {
    // Review R58.3: "Step in the drawings" changed, the points of the further pieces in the
    // schematic follow at once (they are made from the step when the drawings are synced).
    use crate::families::drawings::Drawing;
    use crate::symbols::layers as lay;
    let (mut prj, _) = family();
    drawings::ensure(&mut prj, "t", Drawing::Schematic, &|_, _| None).unwrap();
    super::super::own_connections(&mut prj, "t").unwrap().push(crate::model::families::Connection { name: "L".into(), ..Default::default() });
    let t = Target::Connection(0);
    set(&mut prj, "t", &t, r::MODE, "per_piece", &Context::Always).unwrap();
    let step = |prj: &Project| {
        let u = drawings::stored(prj, &drawings::drawing_of(prj, "t", Drawing::Schematic)).unwrap();
        let pins = lay::pins(&u.layers, "2", &[]);
        let at = |n: &str| pins.iter().find(|x| x.label == n).map(|x| x.pos.x).unwrap();
        at("L2") - at("L1")
    };
    for x in ["14", "16"] {
        set(&mut prj, "t", &t, r::STEP_2D, &format!("{x}; 0"), &Context::Always).unwrap();
        assert!((step(&prj) - x.parse::<f32>().unwrap()).abs() < 1e-3, "{x}: {}", step(&prj));
    }
}
