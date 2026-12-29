use super::*;
use crate::geom::p;

fn line(x: f32) -> Prim {
    Prim::Line { a: p(x, 0.0), b: p(x, 1.0), dashed: Default::default(), color: None, width: 0.0 }
}

fn layer(key: &str, role: LayerRole, variant: &str, base: &str, x: f32) -> SymbolLayer {
    SymbolLayer { key: key.into(), name: key.into(), role, variant: variant.into(), base: base.into(), prims: vec![line(x)], ..Default::default() }
}

fn socket() -> Vec<SymbolLayer> {
    vec![
        layer("1", LayerRole::Variant, "", "", 1.0),
        layer("2", LayerRole::Variant, "", "1", 2.0),
        layer("3", LayerRole::Variant, "", "2", 3.0),
        layer("usb", LayerRole::Option, "", "", 10.0),
        layer("usb", LayerRole::Option, "3", "", 13.0),
        layer("lid", LayerRole::Option, "", "", 20.0),
    ]
}

fn xs(base: &[Prim], layers: &[SymbolLayer], variant: &str, options: &[&str]) -> Vec<f32> {
    let options: Vec<String> = options.iter().map(|o| o.to_string()).collect();
    prims(base, layers, variant, &options)
        .iter()
        .map(|prim| match prim {
            Prim::Line { a, .. } => a.x,
            _ => -1.0,
        })
        .collect()
}

#[test]
fn variants_build_on_lower_layers() {
    let base = [line(0.0)];
    let l = socket();
    assert_eq!(xs(&base, &l, "1", &[]), [0.0, 1.0]);
    assert_eq!(xs(&base, &l, "3", &[]), [0.0, 1.0, 2.0, 3.0]);
    // No or an unknown variant: the first one.
    assert_eq!(xs(&base, &l, "", &[]), [0.0, 1.0]);
    assert_eq!(xs(&base, &l, "9", &[]), [0.0, 1.0]);
}

#[test]
fn an_option_is_drawn_for_every_variant_unless_a_variant_has_its_own() {
    let base = [line(0.0)];
    let l = socket();
    assert_eq!(xs(&base, &l, "2", &["usb"]), [0.0, 1.0, 2.0, 10.0]);
    assert_eq!(xs(&base, &l, "3", &["usb", "lid"]), [0.0, 1.0, 2.0, 3.0, 13.0, 20.0]);
    assert_eq!(xs(&base, &l, "1", &["nothing"]), [0.0, 1.0]);
}

#[test]
fn the_order_of_the_list_is_the_order_of_drawing() {
    let base = [line(0.0)];
    let mut l = socket();
    let lid = l.remove(5);
    l.insert(0, lid);
    assert_eq!(xs(&base, &l, "2", &["lid"]), [0.0, 20.0, 1.0, 2.0]);
}

#[test]
fn a_cycle_of_variants_ends() {
    let l = vec![layer("a", LayerRole::Variant, "", "b", 1.0), layer("b", LayerRole::Variant, "", "a", 2.0)];
    assert_eq!(xs(&[], &l, "a", &[]), [1.0, 2.0]);
}

#[test]
fn without_layers_the_common_graphics_are_borrowed() {
    let base = [line(0.0)];
    assert!(matches!(prims(&base, &[], "1", &["usb".into()]), Cow::Borrowed(_)));
    assert_eq!(keys(&socket(), LayerRole::Option), ["usb", "lid"]);
    assert_eq!(keys(&socket(), LayerRole::Variant), ["1", "2", "3"]);
}

#[test]
fn a_layer_is_edited_over_what_shows_with_it() {
    let base = [line(0.0)];
    let l = socket();
    assert_eq!(context(&l, 1), ("2".to_string(), vec![]));
    assert_eq!(context(&l, 3), ("1".to_string(), vec!["usb".to_string()]));
    assert_eq!(context(&l, 4), ("3".to_string(), vec!["usb".to_string()]));
    let x = |prims: Vec<Prim>| prims.iter().map(|prim| if let Prim::Line { a, .. } = prim { a.x } else { -1.0 }).collect::<Vec<_>>();
    assert_eq!(x(under(&base, &l, 2)), [0.0, 1.0, 2.0]);
    // The option layer of variant 3 sees variant 3, not the general USB layer.
    assert_eq!(x(under(&base, &l, 4)), [0.0, 1.0, 2.0, 3.0]);
}

#[test]
fn keys_follow_renames_and_removals() {
    let mut l = socket();
    assert_eq!(new_key(&l, LayerRole::Variant), "4");
    assert_eq!(new_key(&l, LayerRole::Option), "option1");
    rename_variant(&mut l, "3", "triple");
    assert_eq!((l[2].key.as_str(), l[4].variant.as_str()), ("triple", "triple"));
    rename_variant(&mut l, "2", "double");
    assert_eq!(l[2].base, "double");
    // Removing variant 2: 3 builds on 1; removing 3 takes its own USB layer with it.
    remove(&mut l, 1);
    assert_eq!(l[1].base, "1");
    remove(&mut l, 1);
    assert_eq!(keys(&l, LayerRole::Option), ["usb", "lid"]);
    assert_eq!(l.len(), 3);
}

#[test]
fn a_change_is_drawn_instead_of_the_variant_layer() {
    let base = [line(0.0)];
    let mut l = socket();
    l.push(SymbolLayer { replaces: true, ..layer("spd", LayerRole::Option, "", "", 30.0) });
    assert_eq!(xs(&base, &l, "2", &["spd"]), [0.0, 1.0, 30.0]);
    assert_eq!(xs(&base, &l, "2", &["spd", "usb"]), [0.0, 1.0, 10.0, 30.0]);
    assert_eq!(xs(&base, &l, "2", &[]), [0.0, 1.0, 2.0]);
}

#[test]
fn around_the_edited_layer_the_shown_ones_are_grey() {
    let base = [line(0.0)];
    let l = socket();
    let x = |prims: Vec<Prim>| prims.iter().map(|prim| if let Prim::Line { a, .. } = prim { a.x } else { -1.0 }).collect::<Vec<_>>();
    // Editing variant 2 with USB on: the common graphics, variant 1 and USB.
    assert_eq!(x(around(&base, &l, Some(1), "2", &["usb".into()])), [0.0, 1.0, 10.0]);
    // Editing the common graphics: the layers of the variant and options looked at.
    assert_eq!(x(around(&base, &l, None, "3", &["usb".into()])), [1.0, 2.0, 3.0, 13.0]);
    // Editing a layer not shown with the variant (USB of variant 3 while 2 is looked at).
    assert_eq!(x(around(&base, &l, Some(4), "2", &[])), [0.0, 1.0, 2.0]);
}

#[test]
fn a_variant_can_be_drawn_over_several_and_cycles_are_refused() {
    let base = [line(0.0)];
    // Socket outlets: triple over single, quadruple over double, double alone.
    let mut l = vec![layer("1", LayerRole::Variant, "", "", 1.0), layer("2", LayerRole::Variant, "", "", 2.0), layer("3", LayerRole::Variant, "", "1", 3.0), layer("4", LayerRole::Variant, "", "2", 4.0)];
    assert_eq!(xs(&base, &l, "3", &[]), [0.0, 1.0, 3.0]);
    assert_eq!(xs(&base, &l, "4", &[]), [0.0, 2.0, 4.0]);
    // Several bases: drawn over both, each once.
    set_bases(&mut l, 3, &["2".into(), "3".into()]);
    assert_eq!(bases(&l[3]), ["2", "3"]);
    assert_eq!(xs(&base, &l, "4", &[]), [0.0, 1.0, 2.0, 3.0, 4.0]);
    // Only variants under it: 1 (the lowest) inherits from none, 3 not from 4.
    set_bases(&mut l, 0, &["4".into(), "2".into(), "9".into()]);
    assert!(bases(&l[0]).is_empty());
    set_bases(&mut l, 2, &["4".into(), "1".into()]);
    assert_eq!(bases(&l[2]), ["1"]);
    // Renaming and removing follow the further bases.
    rename_variant(&mut l, "3", "triple");
    assert_eq!(l[3].more, ["triple"]);
    remove(&mut l, 2);
    assert_eq!(bases(&l[2]), ["2", "1"]);
}

#[test]
fn an_option_hides_elements_of_the_variants_and_the_common_graphics() {
    let base = [line(0.0)];
    let mut l = socket();
    // The lid takes away the line of variant 2 and the common one.
    l[5].hides = vec![Element { layer: "2".into(), id: String::new(), index: 0 }, Element { layer: String::new(), id: String::new(), index: 0 }];
    assert_eq!(xs(&base, &l, "2", &["lid"]), [1.0, 20.0]);
    assert_eq!(xs(&base, &l, "2", &[]), [0.0, 1.0, 2.0]);
    // Seen while the lid is edited over all variants: each element once, with its place.
    let all = around_of(&base, &l, Some(5), &["1", "2", "3"], &[]);
    let at: Vec<Option<Element>> = all.iter().map(|(e, _)| e.clone()).collect();
    assert_eq!(at, [Some(Element { layer: "1".into(), id: String::new(), index: 0 }), Some(Element { layer: "3".into(), id: String::new(), index: 0 })]);
    assert_eq!(element(&base, &l, &Element { layer: "3".into(), id: String::new(), index: 0 }), Some(&line(3.0)));
    // Renaming and removing the variant follow it; deleting an element moves the others.
    rename_variant(&mut l, "2", "double");
    assert_eq!(l[5].hides[0].layer, "double");
    assert_eq!(deleted(&mut l, "", 0), 0, "a hide is no change");
    assert_eq!(l[5].hides.len(), 1);
    remove(&mut l, 1);
    assert!(l.iter().all(|x| x.hides.is_empty()));
}

#[test]
fn an_option_changes_an_element_relative_to_it() {
    let base = [line(0.0)];
    let mut l = socket();
    // The line of variant 2 (x = 2, from y 0 to 1) turned a quarter and moved in the lid.
    let original = l[1].prims[0].clone();
    let turned = Prim::Line { a: p(1.5, 0.5), b: p(2.5, 0.5), dashed: Default::default(), color: None, width: 0.0 };
    let mut ch = fit(&original, &turned).unwrap();
    assert!(ch.moves());
    ch.element = Element { layer: "2".into(), id: String::new(), index: 0 };
    assert_eq!(apply(&original, &ch), turned);
    l[5].changes = vec![ch];
    let with_lid = prims(&base, &l, "2", &["lid".into()]).into_owned();
    assert!(with_lid.contains(&turned) && !with_lid.contains(&original));
    // Without the lid the line is as it was.
    assert!(prims(&base, &l, "2", &[]).contains(&original));
    // The original moved: the changed line goes along.
    l[1].prims[0] = Prim::Line { a: p(12.0, 0.0), b: p(12.0, 1.0), dashed: Default::default(), color: None, width: 0.0 };
    assert!(prims(&base, &l, "2", &["lid".into()]).contains(&Prim::Line { a: p(11.5, 0.5), b: p(12.5, 0.5), dashed: Default::default(), color: None, width: 0.0 }));
    // While the lid is edited the changed element is not drawn grey (it is on its layer).
    let grey = around_of(&base, &l, Some(5), &["2"], &[]);
    assert!(grey.iter().all(|(e, _)| e.as_ref() != Some(&Element { layer: "2".into(), id: String::new(), index: 0 })));
    // The picture of the lid draws the changed line as its own.
    assert!(own(&base, &l, 5).contains(&Prim::Line { a: p(11.5, 0.5), b: p(12.5, 0.5), dashed: Default::default(), color: None, width: 0.0 }));
    // Review R55.13: deleting the element takes its change along and says so.
    let mut gone = l.clone();
    assert_eq!(deleted(&mut gone, "2", 0), 1);
    assert!(gone[5].changes.is_empty());
    // An element of another kind is no change of it.
    assert!(fit(&original, &Prim::Circle { c: p(0.0, 0.0), r: 1.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }).is_none());
}

#[test]
fn an_option_gives_a_line_of_a_variant_another_kind_of_line() {
    use super::super::{Dash, LineStyle};
    let original = line(2.0);
    let dotted = LineStyle { width: 0.0, dash: Dash::Dotted };
    let edited = Prim::Curve { pts: vec![p(2.0, 0.0), p(2.0, 1.0)], handles: vec![[p(2.0, 0.0); 2], [p(2.0, 1.0); 2]], closed: false, fill: false, style: dotted };
    let ch = fit(&original, &edited).unwrap();
    assert!(!ch.moves() && ch.style == Some(dotted));
    assert_eq!(apply(&original, &ch), edited);
}

#[test]
fn a_change_is_set_by_its_parts_each_on_its_own() {
    let mut ch = Change::default();
    ch.set_turn_size(90.0, 2.0);
    assert!((ch.turn() - 90.0).abs() < 1e-3 && (ch.size() - 2.0).abs() < 1e-3);
    // The line from (0,0) to (2,0) turned a quarter and doubled about its middle (1,0).
    let turned = apply(&Prim::Line { a: p(0.0, 0.0), b: p(2.0, 0.0), dashed: Default::default(), color: None, width: 0.0 }, &ch);
    let Prim::Line { a, b, .. } = turned else { panic!() };
    // Still about its middle, twice as long and upright.
    assert!(p((a.x + b.x) / 2.0, (a.y + b.y) / 2.0).dist(p(1.0, 0.0)) < 1e-3, "{a:?} {b:?}");
    assert!((a.dist(b) - 4.0).abs() < 1e-3 && (a.x - b.x).abs() < 1e-3);
    // Back to the variant's place: nothing is changed.
    ch.set_turn_size(0.0, 1.0);
    assert!(ch.is_empty());
    // A fill of its own.
    ch.fill = Some(true);
    let square = Prim::Poly { pts: vec![p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0)], closed: true, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 };
    assert!(matches!(apply(&square, &ch), Prim::Poly { fill: true, .. }));
    let filled = Prim::Poly { pts: vec![p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0)], closed: true, fill: true, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 };
    assert_eq!(fit(&square, &filled).unwrap().fill, Some(true));
}

#[test]
fn two_options_changing_one_element_combine_and_the_later_wins_a_property() {
    use super::super::{Dash, LineStyle};
    let line = Prim::Line { a: p(0.0, 0.0), b: p(2.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    let mut turn = Change::default();
    turn.set_turn_size(90.0, 1.0);
    let dashed = Change { style: Some(LineStyle { width: 0.0, dash: Dash::Dashed }), ..Default::default() };
    // Different properties: both.
    let m = merged(&line, &[&turn, &dashed]);
    assert!(m.moves() && m.style.map(|s| s.dash) == Some(Dash::Dashed));
    // The same property: the later one.
    let dotted = Change { style: Some(LineStyle { width: 0.0, dash: Dash::Dotted }), ..Default::default() };
    assert_eq!(merged(&line, &[&dashed, &dotted]).style.map(|s| s.dash), Some(Dash::Dotted));
    assert_eq!(merged(&line, &[&dotted, &dashed]).style.map(|s| s.dash), Some(Dash::Dashed));
    let move_ = Change { shift: p(1.0, 0.0), ..Default::default() };
    assert_eq!(merged(&line, &[&turn, &move_]).shift, p(1.0, 0.0));
}

#[test]
fn elements_have_names_and_options_point_at_them_by_name() {
    use crate::model::symlib::UserSymbol;
    use crate::symlib::{selection, Hit};
    let mut u = UserSymbol { prims: vec![line(0.0), line(0.5)], layers: socket(), ..Default::default() };
    u.layers[1].prims.push(line(2.5));
    // Saved by an earlier version: by index only.
    u.layers[5].hides = vec![Element { layer: "2".into(), id: String::new(), index: 1 }];
    u.layers[5].changes = vec![Change { element: Element { layer: String::new(), id: String::new(), index: 1 }, shift: p(1.0, 0.0), ..Default::default() }];
    u.name_elements();
    assert_eq!(u.ids, ["e1", "e2"]);
    assert_eq!(u.layers.iter().map(|l| l.ids.len()).sum::<usize>(), 7);
    assert_eq!((u.layers[0].ids.clone(), u.layers[1].ids.clone()), (vec!["e3".to_string()], vec!["e4".to_string(), "e5".to_string()]));
    assert_eq!((u.layers[5].hides[0].id.as_str(), u.layers[5].changes[0].element.id.as_str()), ("e5", "e2"));
    // Named again: nothing changes; a new element gets the next name.
    let before = u.clone();
    u.name_elements();
    assert_eq!(u, before);
    u.prims.push(line(0.7));
    u.name_elements();
    assert_eq!(u.ids, ["e1", "e2", "e10"]);
    // The common graphics reordered: the change follows its element.
    let sel = selection::restack(&mut u, &[Hit::Prim(1)], false);
    assert_eq!((sel, u.ids.clone()), (vec![Hit::Prim(0)], vec!["e2".to_string(), "e1".to_string(), "e10".to_string()]));
    u.name_elements();
    assert_eq!(u.layers[5].changes[0].element.index, 0);
    assert_eq!(element(&u.prims, &u.layers, &u.layers[5].changes[0].element), Some(&line(0.5)));
    // An element deleted before it: still the same element.
    selection::delete(&mut u, &[Hit::Prim(1)]);
    deleted(&mut u.layers, "", 1);
    u.name_elements();
    assert_eq!((u.ids.clone(), u.layers[5].changes[0].element.index), (vec!["e2".to_string(), "e10".to_string()], 0));
    // Its element deleted: the change goes.
    selection::delete(&mut u, &[Hit::Prim(0)]);
    u.name_elements();
    assert!(u.layers[5].changes.is_empty());
    // The lid still hides the 2.5 of variant 2.
    assert_eq!(xs(&u.prims, &u.layers, "2", &["lid"]), [0.7, 1.0, 2.0, 20.0]);
    // Doubled names (a copied layer) are made unique.
    u.layers[2].ids = u.layers[1].ids.clone();
    u.layers[2].prims.push(line(3.5));
    u.name_elements();
    let all: Vec<&String> = u.ids.iter().chain(u.layers.iter().flat_map(|l| l.ids.iter())).collect();
    assert_eq!(all.len(), all.iter().collect::<std::collections::HashSet<_>>().len(), "{all:?}");
}

#[test]
fn a_connection_point_keeps_its_designation_by_name_else_by_place() {
    let pin = |x: f32, label: &'static str| super::super::PinDef { pos: p(x, 0.0), label, internal: false };
    let def = |pins: Vec<super::super::PinDef>| super::super::SymbolDef { pins, ..crate::symbols::builtin("inst_socket").unwrap().clone() };
    let old = def(vec![pin(0.0, "L"), pin(1.0, "N"), pin(2.0, "")]);
    // N moved, a PE added, the unnamed one at its place.
    let new = def(vec![pin(0.0, "L"), pin(5.0, "N"), pin(2.0, ""), pin(3.0, "PE")]);
    let labels: Vec<String> = ["L1", "N1", "X"].iter().map(|s| s.to_string()).collect();
    assert_eq!(repin(&old, &new, &labels), ["L1", "N1", "X", "PE"]);
}

#[test]
fn a_layer_of_the_number_is_drawn_from_two_on_with_the_number_in_its_texts() {
    // R31.13: the plan symbol of a socket outlet with more than one outlet has a stroke
    // and the number beside it.
    let text = Prim::Text { pos: p(1.0, 1.0), text: COUNT_TEXT.into(), size: 1.0, anchor: crate::symbols::Anchor::Left, angle: None, color: None, valign: Default::default(), width_factor: 1.0 };
    let mut count = layer(&format!("{COUNT_ABOVE}1"), LayerRole::Option, "", "", 5.0);
    count.prims.push(text);
    let l = vec![layer("1", LayerRole::Variant, "", "", 1.0), layer("2", LayerRole::Variant, "", "1", 2.0), count];
    assert_eq!(xs(&[], &l, "1", &[]), [1.0]);
    assert_eq!(xs(&[], &l, "2", &[]), [1.0, 2.0, 5.0, -1.0]);
    let texts = |v: &str| prims(&[], &l, v, &[]).iter().filter_map(|q| if let Prim::Text { text, .. } = q { Some(text.clone()) } else { None }).collect::<Vec<_>>();
    assert_eq!(texts("3"), ["3"]);
    assert!(texts("1").is_empty());
    // Not by a variant that is no number, nor by an option of that name.
    assert_eq!(xs(&[], &l, "", &["count>1"]), [1.0]);
}

#[test]
fn a_layer_is_repeated_and_grows_with_the_number() {
    // R31.5: the parts of one outlet drawn once per outlet, a frame around all of them.
    let mut cup = layer("1", LayerRole::Variant, "", "", 0.0);
    cup.repeat = Some(p(5.0, 0.0));
    let mut frame = layer("frame", LayerRole::Option, "", "", 2.0);
    frame.grow = Some(p(5.0, 0.0));
    let l = vec![cup, frame];
    assert_eq!(xs(&[], &l, "1", &["frame"]), [0.0, 2.0]);
    assert_eq!(xs(&[], &l, "3", &["frame"]), [0.0, 5.0, 10.0, 12.0]);
    // A variant that is no number: drawn as it is.
    assert_eq!(xs(&[], &l, "", &["frame"]), [0.0, 2.0]);
    // Review R55.9: the further pieces alone (the copies the number computes), not the frame grown.
    let further = |v: &str| further_pieces(&l, v, &["frame".to_string()]).iter().map(|q| if let Prim::Line { a, .. } = q { a.x } else { -1.0 }).collect::<Vec<f32>>();
    assert_eq!(further("3"), [5.0, 10.0]);
    assert!(further("1").is_empty() && further("").is_empty());
    let moved = map_points(&Prim::Circle { c: p(1.0, 1.0), r: 2.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }, &|q| q + p(1.0, 0.0));
    assert_eq!(moved, Prim::Circle { c: p(2.0, 1.0), r: 2.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 });
}

#[test]
fn the_placeholders_of_texts_are_filled_with_values() {
    let mut q = vec![Prim::Text { pos: p(0.0, 0.0), text: "{Degree of protection} {count}x".into(), size: 1.0, anchor: crate::symbols::Anchor::Left, angle: None, color: None, valign: Default::default(), width_factor: 1.0 }];
    let values = [("Degree of protection".to_string(), "IP44".to_string()), ("count".to_string(), "2".to_string())].into_iter().collect();
    fill_texts(&mut q, &values);
    assert!(matches!(&q[0], Prim::Text { text, .. } if text == "IP44 2x"));
}

#[test]
fn the_pictures_of_a_number_show_the_number() {
    // Review R33.14: the pictures of the rows showed `{count}` instead of the number.
    let text = |t: &str| Prim::Text { pos: p(0.0, 0.0), text: t.into(), size: 2.5, anchor: crate::symbols::Anchor::Left, angle: None, color: None, valign: crate::symbols::VAlign::Middle, width_factor: 1.0 };
    let mut prims = vec![text("{count}"), text("x{count}")];
    fill_count(&mut prims, "3");
    let texts: Vec<_> = prims.iter().filter_map(|q| if let Prim::Text { text, .. } = q { Some(text.as_str()) } else { None }).collect();
    assert_eq!(texts, ["3", "x3"]);
    let mut kept = vec![text("{count}")];
    fill_count(&mut kept, "");
    assert!(matches!(&kept[0], Prim::Text { text, .. } if text == "{count}"));
}

#[test]
fn an_element_changes_its_condition_by_going_to_another_layer() {
    // R34.8: "count > 1" is a condition of an element, as of a body in 3D.
    let mut base = vec![line(0.0), line(1.0)];
    let mut ids = vec!["a".to_string(), "b".to_string()];
    let mut layers = Vec::new();
    // Something an option changes of the second element of the common graphics.
    let mut hiding = layer("usb", LayerRole::Option, "", "", 9.0);
    hiding.hides = vec![Element { layer: String::new(), id: "b".into(), index: 1 }];
    layers.push(hiding);
    let c = count_layer(&mut layers, 1);
    assert_eq!((layers[c].key.as_str(), layers[c].role), ("count>1", LayerRole::Option));
    assert_eq!(count_layer(&mut layers, 1), c, "put in once");
    let usb = layers.iter().position(|l| l.key == "usb").unwrap();
    // The first element of the common graphics from two pieces on.
    assert_eq!(move_element(&mut base, &mut ids, &mut layers, (None, 0), Some(c)), Some(0));
    assert_eq!((base.len(), ids.clone()), (1, vec!["b".to_string()]));
    assert_eq!(layers[c].prims, vec![line(0.0)]);
    // What the option hides moved up with the element after it.
    assert_eq!(layers[usb].hides[0].index, 0);
    assert_eq!(xs(&base, &layers, "1", &[]), vec![1.0], "one piece: not drawn");
    assert_eq!(xs(&base, &layers, "2", &[]), vec![1.0, 0.0], "two pieces: drawn");
    // And back: always drawn again.
    assert_eq!(move_element(&mut base, &mut ids, &mut layers, (Some(c), 0), None), Some(1));
    assert!(layers[c].prims.is_empty());
    // Nothing there, or nowhere to go.
    assert_eq!(move_element(&mut base, &mut ids, &mut layers, (None, 9), Some(c)), None);
    assert_eq!(move_element(&mut base, &mut ids, &mut layers, (None, 0), None), None);
}

#[test]
fn the_number_of_a_layer_of_the_number_is_read_with_a_word_after_it() {
    // R36: the stroke with the number of a socket outlet is a layer `count>1 mark` of its own.
    assert_eq!(count_above("count>1"), Some(1));
    assert_eq!(count_above("count> 3"), Some(3));
    assert_eq!(count_above("count>1 mark"), Some(1));
    assert_eq!(count_above("count>"), None);
    assert_eq!(count_above("usb"), None);
    let layers = vec![
        SymbolLayer { key: "count>1 mark".into(), role: LayerRole::Option, ..Default::default() },
        SymbolLayer { key: "count>2".into(), role: LayerRole::Option, ..Default::default() },
    ];
    assert_eq!(visible(&layers, "2", &[]), [0]);
    assert_eq!(visible(&layers, "3", &[]), [0, 1]);
}

#[test]
fn a_layer_with_a_condition_of_its_own_is_drawn_when_it_holds() {
    let mut layers = socket();
    let i = layer_for(&mut layers, &["usb|lid".into(), "!ip55".into()], Repeat::Once, P::default()).unwrap();
    layers[i].prims = vec![line(30.0)];
    assert!(xs(&[], &layers, "1", &["usb"]).contains(&30.0));
    assert!(xs(&[], &layers, "1", &["lid"]).contains(&30.0));
    assert!(!xs(&[], &layers, "1", &["lid", "ip55"]).contains(&30.0));
    assert!(!xs(&[], &layers, "1", &[]).contains(&30.0));
    // The same condition again: the same layer.
    assert_eq!(layer_for(&mut layers, &["usb|lid".into(), "!ip55".into()], Repeat::Once, P::default()), Some(i));
    // A plain option drawn once is its own layer; nothing repeated once is the common graphics.
    assert_eq!(layer_for(&mut layers, &["lid".into()], Repeat::Once, P::default()), Some(5));
    assert_eq!(layer_for(&mut layers, &[], Repeat::Once, P::default()), None);
}

#[test]
fn a_condition_on_the_number_and_a_constant_is_seen_by_a_layer() {
    let mut layers = socket();
    let i = layer_for(&mut layers, &["count>=3".into(), "pin".into()], Repeat::Once, P::default()).unwrap();
    layers[i].prims = vec![line(40.0)];
    assert!(!xs(&[], &layers, "2", &["pin"]).contains(&40.0));
    assert!(xs(&[], &layers, "3", &["pin=1"]).contains(&40.0));
    assert!(!xs(&[], &layers, "3", &["pin=0"]).contains(&40.0));
}

#[test]
fn every_layer_says_its_condition() {
    let layers = socket();
    assert_eq!(condition(&layers[0]), None);
    assert_eq!(condition(&layers[3]), Some(vec!["usb".to_string()]));
    assert_eq!(condition(&layers[4]), Some(vec!["usb".to_string(), "3".to_string()]));
    let count = SymbolLayer { key: "count>1".into(), role: LayerRole::Option, ..Default::default() };
    assert_eq!(condition(&count), Some(vec!["count>1".to_string()]));
}

#[test]
fn a_layer_after_the_pieces_moves_once_behind_the_last() {
    let mut layers = vec![layer("1", LayerRole::Variant, "", "", 0.0), layer("2", LayerRole::Variant, "", "1", 0.0), layer("3", LayerRole::Variant, "", "2", 0.0)];
    let i = layer_for(&mut layers, &[], Repeat::After, P { x: 10.0, y: 0.0 }).unwrap();
    layers[i].prims = vec![line(5.0)];
    assert_eq!(repeat_of(&layers[i]).0, Repeat::After);
    assert!(xs(&[], &layers, "1", &[]).contains(&5.0));
    let three = xs(&[], &layers, "3", &[]);
    assert!(three.contains(&25.0) && !three.contains(&5.0) && !three.contains(&15.0));
    drop_empty(&mut layers);
    assert_eq!(layers.len(), 4);
    layers[3].prims.clear();
    drop_empty(&mut layers);
    assert_eq!(layers.len(), 3);
}

#[test]
fn an_element_put_under_a_condition_goes_to_its_layer_and_back() {
    let mut layers = socket();
    let mut base = vec![line(1.5), line(2.5)];
    let mut ids = vec!["e1".to_string(), "e2".to_string()];
    let (to, at) = set_element_condition(&mut base, &mut ids, &mut layers, (None, 1), &["ip55".into(), "!surface".into()], (Repeat::PerPiece, P { x: 5.0, y: 0.0 })).unwrap();
    let to = to.unwrap();
    assert_eq!((layers[to].when.clone(), repeat_of(&layers[to]).0, at), (vec!["ip55".to_string(), "!surface".to_string()], Repeat::PerPiece, 0));
    assert_eq!(layers[to].ids, vec!["e2".to_string()]);
    let n = layers.len();
    // Back to always: the layer left empty goes.
    let (back, _) = set_element_condition(&mut base, &mut ids, &mut layers, (Some(to), 0), &[], (Repeat::Once, P::default())).unwrap();
    assert_eq!((back, layers.len(), base.len()), (None, n - 1, 2));
}

#[test]
fn an_element_repeated_without_a_condition_belongs_to_the_base_form() {
    let mut layers = socket();
    let mut base = vec![line(1.5), line(2.5)];
    let mut ids = vec!["e1".to_string(), "e2".to_string()];
    let (to, _) = set_element_condition(&mut base, &mut ids, &mut layers, (None, 0), &[], (Repeat::PerPiece, P { x: 5.0, y: 0.0 })).unwrap();
    assert!(base_like(&layers[to.unwrap()]));
    // With a condition, a group or a plain option it is a layer of its own.
    let (when, _) = set_element_condition(&mut base, &mut ids, &mut layers, (None, 0), &["ip55".into()], (Repeat::PerPiece, P { x: 5.0, y: 0.0 })).unwrap();
    assert!(!base_like(&layers[when.unwrap()]));
    let g = new_group(&mut layers, "Cover", &[]);
    assert!(!base_like(&layers[g]));
    assert!(layers.iter().filter(|l| !l.key.starts_with(WHEN_LAYER)).all(|l| !base_like(l)));
}

#[test]
fn a_group_keeps_its_name_and_condition_also_empty() {
    let mut layers = socket();
    let g = new_group(&mut layers, "Cover", &[]);
    assert!(layers[g].group && shown_condition(&layers[g].when).is_empty());
    layers[g].prims = vec![line(50.0)];
    assert!(xs(&[], &layers, "1", &[]).contains(&50.0));
    layers[g].when = vec!["lid".into()];
    assert!(!xs(&[], &layers, "1", &[]).contains(&50.0));
    assert!(xs(&[], &layers, "1", &["lid"]).contains(&50.0));
    layers[g].prims.clear();
    drop_empty(&mut layers);
    assert!(layers.iter().any(|l| l.name == "Cover"));
}

#[test]
fn a_value_hides_an_element_of_the_base_form_repeated_per_piece() {
    // Review R48 M1: the copies of a repeated element are that element, so a value can
    // pick, hide and change them.
    let mut layers = socket();
    let mut base = vec![line(1.5)];
    let mut ids = vec!["e1".to_string()];
    let (to, _) = set_element_condition(&mut base, &mut ids, &mut layers, (None, 0), &[], (Repeat::PerPiece, P { x: 5.0, y: 0.0 })).unwrap();
    let to = to.unwrap();
    let key = layers[to].key.clone();
    let lid = layers.iter().position(|l| l.key == "lid").unwrap();
    let around = around_of(&base, &layers, Some(lid), &["3"], &[]);
    let picked: Vec<&Element> = around.iter().filter_map(|(e, _)| e.as_ref()).filter(|e| e.layer == key).collect();
    assert!(!picked.is_empty() && picked.iter().all(|e| e.id == "e1" && e.index == 0));
    assert!(element(&base, &layers, picked[0]).is_some());
    layers[lid].hides.push(Element { layer: key.clone(), id: String::new(), index: 0 });
    name_elements(&mut ids, base.len(), &mut layers);
    assert_eq!(layers[lid].hides.len(), 1, "the hide is kept");
    assert!(xs(&base, &layers, "3", &[]).contains(&1.5));
    assert!(!xs(&base, &layers, "3", &["lid"]).iter().any(|x| [1.5, 6.5, 11.5].contains(x)));
}

#[test]
fn around_an_edited_layer_the_rules_of_the_common_graphics_hold() {
    // Review R51.14: at the level Expert an element a rule hides is not drawn around a layer
    // of the number being edited.
    use openecraft_parts::rules::{self as r, Rule};
    let base = [line(0.0), line(5.0)];
    let l = socket();
    let rules = ElementRules {
        names: [("usb".to_string(), "USB".to_string())].into(),
        list: vec![
            ElementRule { element: Element { layer: String::new(), id: String::new(), index: 1 }, rule: Rule::new(r::VISIBLE, "", "nein") },
            ElementRule { element: Element { layer: String::new(), id: String::new(), index: 1 }, rule: Rule::new(r::VISIBLE, "USB", "ja") },
        ],
        ..Default::default()
    };
    let x = |a: &[(Option<Element>, Prim)]| a.iter().map(|(_, prim)| if let Prim::Line { a, .. } = prim { a.x } else { -1.0 }).collect::<Vec<_>>();
    let around = around_of(&base, &l, Some(5), &["1"], &[]);
    assert!(x(&around).contains(&5.0), "around_of alone does not know the rules");
    let off = rules.applied_around(around.clone(), &rules.values(&l, "1", &[]));
    assert!(!x(&off).contains(&5.0), "{:?}", x(&off));
    let on = rules.applied_around(around, &rules.values(&l, "1", &["usb".into()]));
    assert!(x(&on).contains(&5.0));
}

#[test]
fn only_the_points_of_a_layer_repeated_are_seen_in_the_further_pieces() {
    // Decision A-R57: "nur blass zeigen, wenn diese auch wiederholt würden" – the further pieces
    // show the points of a layer repeated per piece, named per piece; a triple socket whose L, N,
    // PE are drawn once shows them once.
    let pin = |x: f32, label: &str| LayerPin { pos: p(x, -4.0), label: label.into(), internal: false, step: None };
    let mut cup = layer("1", LayerRole::Variant, "", "", 0.0);
    cup.repeat = Some(p(8.0, 0.0));
    cup.pins = vec![pin(0.0, "L")];
    let mut once = layer("frame", LayerRole::Option, "", "", 2.0);
    once.pins = vec![pin(20.0, "PE")];
    let l = vec![cup, once];
    let rings = |v: &str| further_pins(&l, v, &["frame".to_string()]).iter().filter_map(|q| if let Prim::Circle { c, .. } = q { Some(c.x) } else { None }).collect::<Vec<f32>>();
    assert_eq!(rings("3"), [8.0, 16.0]);
    assert!(rings("1").is_empty());
    let names: Vec<String> = further_pins(&l, "3", &[]).iter().filter_map(|q| if let Prim::Text { text, .. } = q { Some(text.clone()) } else { None }).collect();
    assert_eq!(names, ["L2", "L3"]);
    // Its own step (review R52.4).
    let mut l = l;
    l[0].pins[0].step = Some(p(0.0, 5.0));
    assert_eq!(further_pins(&l, "2", &[]).iter().filter_map(|q| if let Prim::Circle { c, .. } = q { Some((c.x, c.y)) } else { None }).collect::<Vec<_>>(), [(0.0, 1.0)]);
}

#[test]
fn the_further_points_are_the_copies_of_the_points_from_the_second_piece_on() {
    // Driftprüfung P16 (B6): one computation of the copies and their names; the first piece
    // is named as the model names it (L1), in 2D as in 3D.
    let pin = |x: f32, label: &str| LayerPin { pos: p(x, -4.0), label: label.into(), internal: false, step: None };
    let mut cup = layer("1", LayerRole::Variant, "", "", 0.0);
    cup.repeat = Some(p(8.0, 0.0));
    cup.pins = vec![pin(0.0, "L"), pin(3.0, "N{n}")];
    let mut once = layer("frame", LayerRole::Option, "", "", 2.0);
    once.pins = vec![pin(20.0, "PE")];
    let l = vec![cup, once];
    let opts = ["frame".to_string()];
    let copies: Vec<Prim> = pins(&l, "3", &opts).iter().filter(|x| !["L1", "N1", "PE"].contains(&x.label.as_str())).flat_map(|x| pin_ring(x.pos, &x.label)).collect();
    assert_eq!(further_pins(&l, "3", &opts), copies);
    assert_eq!(pin_copies(&l, "3", &opts).iter().map(|c| (c.piece, c.pin.label.clone())).collect::<Vec<_>>()[..3], [(1, "L1".to_string()), (1, "N1".to_string()), (2, "L2".to_string())]);
    assert_eq!((first_piece_name(&l[0], "L"), first_piece_name(&l[0], "N{n}"), first_piece_name(&l[1], "PE")), ("L1".into(), "N1".into(), "PE".into()));
    let mut under = vec![Prim::Circle { c: p(0.0, 0.0), r: 1.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }];
    let at = further_into(&mut under, &l, "3", &opts);
    assert_eq!((at.clone(), under[at].to_vec()), (1..under.len(), [further_pieces(&l, "3", &opts), copies].concat()));
}

#[test]
fn every_element_of_the_further_pieces_knows_what_it_repeats() {
    // Review R58.2: a further piece clicked in 2D chooses the element or point it repeats.
    let mut cup = layer("1", LayerRole::Variant, "", "", 0.0);
    cup.repeat = Some(p(10.0, 0.0));
    cup.prims = vec![Prim::Line { a: p(0.0, 0.0), b: p(0.0, 4.0), dashed: Default::default(), color: None, width: 0.0 }, Prim::Circle { c: p(0.0, 6.0), r: 1.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }];
    cup.pins = vec![LayerPin { pos: p(0.0, -2.0), label: "L".into(), internal: false, step: None }];
    let l = vec![cup];
    let mut under = Vec::new();
    let at = further_into(&mut under, &l, "3", &[]);
    let sources = further_sources(&l, "3", &[]);
    assert_eq!(sources.len(), at.len(), "one for each element");
    assert_eq!(sources[..4].iter().map(|s| (s.pin, s.index, s.piece)).collect::<Vec<_>>(), [(false, 0, 2), (false, 1, 2), (false, 0, 3), (false, 1, 3)]);
    assert!(sources[4..].iter().all(|s| s.pin && s.index == 0 && s.layer == 0));
    assert_eq!(sources.last().unwrap().piece, 3);
}

#[test]
fn dragging_a_further_piece_sets_the_step_of_what_it_repeats() {
    // Rollback check of test version 4 (8), A-R54.V.4: the step of a layer repeated per piece,
    // or that of a connection point with a step of its own.
    let mut cup = layer("1", LayerRole::Variant, "", "", 0.0);
    cup.repeat = Some(p(10.0, 0.0));
    cup.pins = vec![LayerPin { pos: p(0.0, -2.0), label: "L".into(), internal: false, step: None }, LayerPin { pos: p(0.0, -4.0), label: "N".into(), internal: false, step: Some(p(5.0, 0.0)) }];
    let mut l = vec![cup, layer("2", LayerRole::Variant, "", "", 0.0)];
    let element = FurtherSource { layer: 0, pin: false, index: 0, piece: 2 };
    let own = FurtherSource { layer: 0, pin: true, index: 1, piece: 2 };
    assert_eq!((piece_step(&l, element), piece_step(&l, own)), (Some(p(10.0, 0.0)), Some(p(5.0, 0.0))));
    assert_eq!(piece_step(&l, FurtherSource { layer: 1, ..element }), None, "not repeated");
    set_piece_step(&mut l, element, p(12.0, 0.0));
    set_piece_step(&mut l, own, p(6.0, 0.0));
    assert_eq!((l[0].repeat, l[0].pins[1].step, l[0].pins[0].step), (Some(p(12.0, 0.0)), Some(p(6.0, 0.0)), None));
    set_piece_step(&mut l, FurtherSource { layer: 0, pin: true, index: 0, piece: 3 }, p(14.0, 0.0));
    assert_eq!((l[0].repeat, l[0].pins[0].step), (Some(p(14.0, 0.0)), None), "a point without a step of its own: the layer's");
}

#[test]
fn an_inherited_element_of_the_base_form_can_be_clicked_on_a_variant() {
    // Regression of 37da7d3c5 (review R58.14): on a variant the elements it inherits from the
    // base form (layer "") are chosen there with a click, as those of a layer of a value.
    let l = socket();
    let base = |index| Element { layer: String::new(), id: String::new(), index };
    assert!(choosable(&base(0), 2, &l));
    assert!(choosable(&base(1), 2, &l));
    assert!(!choosable(&base(2), 2, &l), "no such element of the base form");
    assert!(choosable(&Element { layer: "usb".into(), id: String::new(), index: 0 }, 0, &l));
    assert!(!choosable(&Element { layer: "usb".into(), id: String::new(), index: 1 }, 0, &l));
    assert!(!choosable(&Element { layer: "none".into(), id: String::new(), index: 0 }, 5, &l));
}

#[test]
fn a_variant_hides_and_changes_what_it_takes_over_as_a_value_does() {
    // Review R59.2: 2D as 3D – deleted in a variant, an element of the base form is hidden
    // there only; changed there, only that variant draws it changed.
    let line = |x: f32| Prim::Line { a: P { x, y: 0.0 }, b: P { x, y: 5.0 }, dashed: Default::default(), color: None, width: 0.0 };
    let base = vec![line(0.0), line(1.0)];
    let e = |i| Element { layer: String::new(), id: String::new(), index: i };
    let a = SymbolLayer { key: "a".into(), role: LayerRole::Variant, hides: vec![e(0)], ..Default::default() };
    let b = SymbolLayer { key: "b".into(), role: LayerRole::Variant, changes: vec![Change { element: e(1), shift: P { x: 2.0, y: 0.0 }, ..Default::default() }], ..Default::default() };
    let c = SymbolLayer { key: "c".into(), role: LayerRole::Variant, base: "a".into(), ..Default::default() };
    let layers = vec![a, b, c];
    assert_eq!(prims(&base, &layers, "a", &[]).into_owned(), vec![line(1.0)]);
    assert_eq!(prims(&base, &layers, "b", &[]).into_owned(), vec![line(0.0), line(3.0)]);
    assert_eq!(prims(&base, &layers, "c", &[]).into_owned(), vec![line(1.0)], "built on a, it hides what a hides");
    assert_eq!(hidden_by(&base, &layers, "a", &[]), vec![(e(0), line(0.0))]);
    assert!(hidden_by(&base, &layers, "b", &[]).is_empty());
}
