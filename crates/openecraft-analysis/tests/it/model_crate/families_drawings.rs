#![allow(unused_imports)]
use openecraft_core::families::drawings::*;
// uses of the module
use openecraft_core::model::*;
use openecraft_core::model::families::*;
use openecraft_core::model::panel::PanelItem;
use openecraft_core::symbols::{Func, LayerRole, SymbolLayer};
use openecraft_core::symlib::{UserPin, UserSymbol};
use openecraft_core::families::{editable, get, options, variants};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_core::geom::p;
use openecraft_core::symbols::Prim;

fn family(prj: &mut Project) {
    openecraft_core::families::define(prj, openecraft_core::families::params::with_form(DeviceFamily {
        key: "user.box".into(),
        name: "Box".into(),
        ..Default::default()
    }, OldForm { variants: vec![Variant { key: "1".into(), name: "Single".into(), ..Default::default() }, Variant { key: "2".into(), name: "Double".into(), ..Default::default() }], options: vec![FamilyOption { key: "usb".into(), name: "USB".into(), ..Default::default() }], ..Default::default() }))
    .unwrap();
}

fn layers(prj: &Project, sym: &str) -> Vec<(String, LayerRole, String, String)> {
    prj.symbols.iter().find(|u| u.key == sym).unwrap().layers.iter().map(|l| (l.key.clone(), l.role, l.base.clone(), l.variant.clone())).collect()
}

fn v(key: &str, base: &str) -> (String, LayerRole, String, String) {
    (key.into(), LayerRole::Variant, base.into(), String::new())
}

fn o(key: &str, variant: &str) -> (String, LayerRole, String, String) {
    (key.into(), LayerRole::Option, String::new(), variant.into())
}

#[test]
fn a_family_gets_drawings_whose_layers_follow_its_variants_and_options() {
    let mut prj = Project::default();
    family(&mut prj);
    let sym = ensure(&mut prj, "user.box", Drawing::Schematic, &|_, _| None).unwrap();
    assert_eq!(sym, "user:family:user.box:schematic");
    // Review R59.1: also when the drawing is made first every variant builds on the base form only.
    assert_eq!(layers(&prj, &sym), [v("1", ""), v("2", ""), o("usb", "")]);
    // The family draws with it; a second call keeps it.
    let r = openecraft_core::families::resolve(&prj, "user.box", "2", &["usb".into()]).unwrap();
    assert_eq!(r.schematic_symbol, sym);
    assert_eq!(ensure(&mut prj, "user.box", Drawing::Schematic, &|_, _| None).unwrap(), sym);
    assert_eq!(prj.symbols.len(), 1);
    // A new variant builds on the base form only (review R58.17).
    let k = add_variant(&mut prj, "user.box", "Triple").unwrap();
    // Review P21: the key of a new variant is never a number, which is a number of pieces.
    assert_eq!(k, "variant1");
    assert_eq!(layers(&prj, &sym)[2], v("variant1", ""));
    // Building on another variant is set by hand (*Inherits from*).
    prj.symbols[0].layers[2].base = "2".into();
    rename_variant(&mut prj, "user.box", "2", "double").unwrap();
    assert_eq!(layers(&prj, &sym)[1..3], [v("double", ""), v("variant1", "double")]);
    assert!(rename_variant(&mut prj, "user.box", "variant1", "1").is_err());
    assert!(rename_variant(&mut prj, "user.box", "variant1", "7").is_err(), "a number is no key of a variant");
    move_variant(&mut prj, "user.box", "1", true).unwrap();
    assert_eq!(get(&prj, "user.box").unwrap().older_form().variants.iter().map(|v| v.key.as_str()).collect::<Vec<_>>(), ["double", "1", "variant1"]);
    assert_eq!(layers(&prj, &sym)[0].0, "double");
    // Removing a variant: what was drawn over it is drawn over what it was drawn over.
    remove_variant(&mut prj, "user.box", "double").unwrap();
    assert_eq!(layers(&prj, &sym), [v("1", ""), v("variant1", ""), o("usb", "")]);
    let k = add_option(&mut prj, "user.box", "SPD").unwrap();
    rename_option(&mut prj, "user.box", &k, "spd").unwrap();
    remove_option(&mut prj, "user.box", "usb").unwrap();
    assert_eq!(layers(&prj, &sym), [v("1", ""), v("variant1", ""), o("spd", "")]);
}

#[test]
fn a_change_starts_from_the_drawing_of_its_variant() {
    let mut prj = Project::default();
    family(&mut prj);
    let sym = ensure(&mut prj, "user.box", Drawing::Plan, &|_, _| None).unwrap();
    let line = Prim::Line { a: p(0.0, 0.0), b: p(1.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    prj.symbols[0].layers[1].prims = vec![line.clone()];
    own(&mut prj, "user.box").unwrap().older_form_mut().options[0].change = true;
    sync(&mut prj, "user.box").unwrap();
    assert!(prj.symbols[0].layers[2].replaces);
    let i = own_option_layer(&mut prj, "user.box", Drawing::Plan, "usb", "2").unwrap();
    assert_eq!(layers(&prj, &sym)[i], o("usb", "2"));
    assert_eq!(prj.symbols[0].layers[i].prims, vec![line]);
    // The layer of its own stays when the family is synchronised, and goes with its variant.
    sync(&mut prj, "user.box").unwrap();
    assert_eq!(layers(&prj, &sym).len(), 4);
    remove_variant(&mut prj, "user.box", "2").unwrap();
    assert_eq!(layers(&prj, &sym), [v("1", ""), o("usb", "")]);
}

#[test]
fn a_built_in_family_takes_its_symbols_into_layers() {
    let mut prj = Project::default();
    let sym = ensure(&mut prj, "socket.schuko", Drawing::Plan, &|_, v| Some(v.plan_symbol.clone())).unwrap();
    let u = prj.symbols.iter().find(|u| u.key == sym).unwrap();
    // One symbol for every number of outlets (R33.2: no layer per number): the common
    // graphics draw it, the stroke and the number are the layer shown from two outlets on
    // (R31.13).
    assert_eq!(u.layers.iter().filter(|l| l.role == LayerRole::Variant).count(), 0);
    assert!(!u.prims.is_empty());
    assert!(u.layers.iter().any(|l| is_count_layer(l) && l.key == "count>1 mark" && !l.prims.is_empty()));
    // The project has its own version of the family now, which draws with the symbol.
    assert!(prj.property_db.families.iter().any(|f| f.key == "socket.schuko" && f.plan == sym));
    let r = openecraft_core::families::resolve(&prj, "socket.schuko", "2", &[]).unwrap();
    assert_eq!(r.plan_symbol, sym, "the drawing holds the symbols of the variants");
    // The drawing is a symbol the project draws with, a variant at a time.
    assert!(is_drawing(&sym));
    let def = prj.symbol(&sym).expect("a user symbol of the project");
    let one = def.visible_prims("1", &[]).len();
    assert!(one > 0 && def.visible_prims("4", &[]).len() > one);
}

#[test]
fn a_draft_changes_nothing_until_it_is_made() {
    let mut prj = Project::default();
    let before = prj.clone();
    let u = draft(&prj, "socket.schuko", Drawing::Schematic, &|_, _| None).unwrap();
    assert_eq!(u.key, "user:family:socket.schuko:schematic");
    assert_eq!(u.layers.iter().filter(|l| l.role == LayerRole::Option && !is_count_layer(l)).count(), 6);
    assert_eq!(prj, before);
    ensure(&mut prj, "socket.schuko", Drawing::Schematic, &|_, _| None).unwrap();
    assert_eq!(draft(&prj, "socket.schuko", Drawing::Schematic, &|_, _| None).unwrap(), prj.symbols[0]);
}

#[test]
fn a_new_variant_of_a_family_with_a_number_is_one_number_more() {
    // R33.2: the numbers are no layers of their own; a variant more raises the largest one.
    let mut prj = Project::default();
    let k = add_variant(&mut prj, "socket.schuko", "Five").unwrap();
    assert_eq!(k, "5");
    assert_eq!(openecraft_core::families::count_range(&prj, "socket.schuko"), Some((1, 5, 1)));
    let u = draft(&prj, "socket.schuko", Drawing::Plan, &|_, v| (!v.plan_symbol.is_empty()).then(|| v.plan_symbol.clone())).unwrap();
    assert!(!u.layers.iter().any(|l| l.role == LayerRole::Variant));
}

/// The keys of the variant layers of `u` with what they build on.
fn bases(u: &UserSymbol) -> Vec<(String, String)> {
    u.layers.iter().filter(|l| l.role == LayerRole::Variant).map(|l| (l.key.clone(), l.base.clone())).collect()
}

#[test]
fn a_built_in_family_builds_its_variants_on_each_other() {
    let prj = Project::default();
    let plan = |_: &Project, v: &Variant| (!v.plan_symbol.is_empty()).then(|| v.plan_symbol.clone());
    let schematic = |_: &Project, v: &Variant| (!v.schematic_symbol.is_empty()).then(|| v.schematic_symbol.clone());
    // Socket outlets: one symbol for every number, no layer per number (R33.2).
    let u = draft(&prj, "socket.schuko", Drawing::Plan, &plan).unwrap();
    assert!(bases(&u).is_empty());
    // Circuit breakers: each pole more builds on the breaker of one pole less.
    let u = draft(&prj, "mcb", Drawing::Schematic, &schematic).unwrap();
    assert_eq!(bases(&u), [("1p", ""), ("2p", "1p"), ("3p", "2p"), ("4p", "3p")].map(|(a, b)| (a.to_string(), b.to_string())));
    // Each pole more draws what the one less draws and more (review R56.13: the drawing is
    // drawn anew, no longer a copy of the symbols cb1 to cb4).
    let shown = |v: &str| openecraft_core::symbols::layers::prims(&u.prims, &u.layers, v, &[]);
    for (less, more) in [("1p", "2p"), ("2p", "3p"), ("3p", "4p")] {
        assert!(!shown(less).is_empty() && shown(more).len() > shown(less).len(), "{more}");
        assert!(shown(less).iter().all(|q| shown(more).contains(q)), "{more}");
    }
    let u = draft(&prj, "fuse", Drawing::Schematic, &schematic).unwrap();
    assert_eq!(bases(&u)[1], ("3p".to_string(), "1p".to_string()));
}

#[test]
fn moving_a_variant_down_drops_inheriting_from_what_is_now_over_it() {
    let mut prj = Project::default();
    family(&mut prj);
    add_variant(&mut prj, "user.box", "Triple").unwrap();
    let sym = ensure(&mut prj, "user.box", Drawing::Plan, &|_, _| None).unwrap();
    // Each on the base form (R59.1); 3 moved under 2 inherits from 1 at most.
    move_variant(&mut prj, "user.box", "variant1", false).unwrap();
    assert_eq!(layers(&prj, &sym)[..3], [v("1", ""), v("variant1", ""), v("2", "")]);
    set_variant_bases(&mut prj, "user.box", Drawing::Plan, "variant1", &["2".into(), "1".into()]).unwrap();
    assert_eq!(layers(&prj, &sym)[1], v("variant1", "1"));
}

#[test]
fn each_variant_keeps_the_connection_points_of_its_symbol() {
    let prj = Project::default();
    let u = draft(&prj, "mcb", Drawing::Schematic, &|_, v| (!v.schematic_symbol.is_empty()).then(|| v.schematic_symbol.clone())).unwrap();
    let pins = |v: &str| u.pins.len() + openecraft_core::symbols::layers::pins(&u.layers, v, &[]).len();
    for (v, sym) in [("1p", "cb1"), ("2p", "cb2"), ("3p", "cb3"), ("4p", "cb4")] {
        assert_eq!(pins(v), prj.symbol(sym).unwrap().pins.len(), "{v}");
    }
}

#[test]
fn arcs_of_a_drafted_drawing_are_curves_with_handles() {
    let prj = Project::default();
    let u = draft(&prj, "socket.schuko", Drawing::Schematic, &|p, v| openecraft_core::installation::current_drawing(p, Drawing::Schematic, v)).unwrap();
    let all: Vec<&Prim> = u.prims.iter().chain(u.layers.iter().flat_map(|l| l.prims.iter())).collect();
    assert!(all.iter().any(|q| matches!(q, Prim::Curve { pts, handles, .. } if pts.len() < 8 && handles.iter().zip(pts).any(|(h, a)| !h[0].same(*a)))), "the outlet's arc");
    assert!(!all.iter().any(|q| matches!(q, Prim::Poly { pts, .. } if openecraft_core::symbols::curves::is_arc(pts))));
}

#[test]
fn a_variant_drawing_nothing_of_its_own_builds_on_the_base_form_only() {
    // Review R59.1: no variant builds on the one before by itself, also when it draws
    // nothing of its own.
    let mut prj = Project::default();
    family(&mut prj);
    let u = draft(&prj, "user.box", Drawing::Schematic, &|_, _| None).unwrap();
    let b = bases(&u);
    assert!(b.len() == 2 && b.iter().all(|(_, base)| base.is_empty()), "{b:?}");
}

#[test]
fn options_are_moved_and_their_layers_follow() {
    let mut prj = Project::default();
    ensure(&mut prj, "socket.schuko", Drawing::Plan, &|_, v| (!v.plan_symbol.is_empty()).then(|| v.plan_symbol.clone())).unwrap();
    move_option(&mut prj, "socket.schuko", "usb", true).unwrap();
    let f = get(&prj, "socket.schuko").unwrap();
    assert_eq!(f.older_form().options.iter().map(|o| o.key.as_str()).collect::<Vec<_>>(), ["ip44", "ip55", "spd", "usb", "flush", "surface"]);
    let u = prj.symbols.iter().find(|u| u.key == own_drawing(&prj, "socket.schuko", Drawing::Plan)).unwrap();
    // The layers of an option (for all variants and for each) stay together.
    let mut order: Vec<&str> = u.layers.iter().filter(|l| l.role == LayerRole::Option && !is_count_layer(l)).map(|l| l.key.as_str()).collect();
    order.dedup();
    assert_eq!(order, ["ip44", "ip55", "spd", "usb", "flush", "surface"]);
    // Dragged onto the place of another, as in the list of the editor.
    move_option_to(&mut prj, "socket.schuko", "spd", 0).unwrap();
    let f = get(&prj, "socket.schuko").unwrap();
    assert_eq!(f.older_form().options.iter().map(|o| o.key.as_str()).collect::<Vec<_>>(), ["spd", "ip44", "ip55", "usb", "flush", "surface"]);
    let u = prj.symbols.iter().find(|u| u.key == own_drawing(&prj, "socket.schuko", Drawing::Plan)).unwrap();
    // The layers of an option (for all variants and for each) stay together.
    let mut order: Vec<&str> = u.layers.iter().filter(|l| l.role == LayerRole::Option && !is_count_layer(l)).map(|l| l.key.as_str()).collect();
    order.dedup();
    assert_eq!(order, ["spd", "ip44", "ip55", "usb", "flush", "surface"]);
    assert!(move_option_to(&mut prj, "socket.schuko", "none", 0).is_err());
}

#[test]
fn the_options_of_the_socket_outlet_are_drawn_in_its_drawings_for_every_variant() {
    // R29.1: the hinged lid (with the degree of protection), the USB charger and the surge protection of the built-in
    // socket outlet of type F show in the family editor, as on the plan.
    let prj = Project::default();
    for which in Drawing::ALL {
        let u = draft(&prj, "socket.schuko", which, &openecraft_core::installation::current_drawing_of(which)).unwrap();
        let def = openecraft_core::symlib::to_def(&u);
        for v in ["1", "2", "3", "4"] {
            let plain = def.visible_prims(v, &[]).len();
            for o in ["ip44", "ip55", "usb", "spd"] {
                if which == Drawing::Plan {
                    assert!(u.layers.iter().any(|l| l.role == LayerRole::Option && l.key == o && l.variant.is_empty() && !l.prims.is_empty()), "{o} for number {v}");
                    assert!(def.visible_prims(v, &[o.to_string()]).len() > plain, "{o} of variant {v} draws nothing");
                } else {
                    assert!(u.layers.iter().any(|l| l.role == LayerRole::Option && l.key == o), "{which:?}: no layer for {o}");
                }
            }
        }
    }
}

#[test]
fn a_drawing_of_a_family_with_a_number_made_before_loses_its_layers_of_numbers() {
    // R33.2: a drawing with a layer per number (single, double …) is read with the first
    // one as the common graphics; what an option hid of it stays hidden.
    let mut prj = Project::default();
    let sym = ensure(&mut prj, "socket.schuko", Drawing::Plan, &openecraft_core::installation::current_drawing_of(Drawing::Plan)).unwrap();
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
    let drawn = u.prims.clone();
    u.prims.clear();
    u.layers.insert(0, openecraft_core::symbols::SymbolLayer { key: "1".into(), name: "Single".into(), prims: drawn.clone(), ..Default::default() });
    u.layers.insert(1, openecraft_core::symbols::SymbolLayer { key: "2".into(), name: "Double".into(), base: "1".into(), ..Default::default() });
    let usb = u.layers.iter().position(|l| l.key == "usb").unwrap();
    u.layers[usb].hides.push(openecraft_core::symbols::layers::Element { layer: "1".into(), id: String::new(), index: 0 });
    let mut v = u.clone();
    flatten_numbers(&mut v);
    assert!(!v.layers.iter().any(|l| l.role == LayerRole::Variant));
    assert_eq!(v.prims, drawn);
    let usb = v.layers.iter().find(|l| l.key == "usb").unwrap();
    assert_eq!(usb.hides, vec![openecraft_core::symbols::layers::Element { layer: String::new(), id: String::new(), index: 0 }]);
    // Shown in the editor so; synchronised, the project's drawing is so too.
    assert_eq!(draft(&prj, "socket.schuko", Drawing::Plan, &|_, _| None).unwrap().prims, drawn);
    sync(&mut prj, "socket.schuko").unwrap();
    assert!(!prj.symbols.iter().find(|u| u.key == sym).unwrap().layers.iter().any(|l| l.role == LayerRole::Variant));
}

#[test]
fn parameters_are_moved_as_a_whole_with_their_values() {
    // Review R36.1: a parameter (a folder with its values, or a yes/no) moved with its
    // arrows or dragged onto another one; its values keep their order.
    let mut prj = Project::default();
    ensure(&mut prj, "socket.schuko", Drawing::Plan, &|_, v| (!v.plan_symbol.is_empty()).then(|| v.plan_symbol.clone())).unwrap();
    let keys = |prj: &Project| get(prj, "socket.schuko").unwrap().older_form().options.iter().map(|o| o.key.clone()).collect::<Vec<_>>();
    assert_eq!(keys(&prj), ["ip44", "ip55", "usb", "spd", "flush", "surface"]);
    let groups = ["a", "a", "", "", "b", "b"];
    assert_eq!(parameter_blocks(&groups), [vec![0, 1], vec![2], vec![3], vec![4, 5]]);
    // The degree of protection one place up: over the USB charger.
    move_parameter(&mut prj, "socket.schuko", "ip55", true).unwrap();
    assert_eq!(keys(&prj), ["usb", "ip44", "ip55", "spd", "flush", "surface"]);
    // At the top nothing moves.
    move_parameter(&mut prj, "socket.schuko", "surface", true).unwrap();
    assert_eq!(keys(&prj), ["usb", "ip44", "ip55", "spd", "flush", "surface"]);
    // The mounting style dragged onto the USB charger, at the bottom.
    move_parameter_to(&mut prj, "socket.schuko", "flush", "usb").unwrap();
    assert_eq!(keys(&prj), ["flush", "surface", "usb", "ip44", "ip55", "spd"]);
    // The layers follow.
    let u = prj.symbols.iter().find(|u| u.key == own_drawing(&prj, "socket.schuko", Drawing::Plan)).unwrap();
    let mut order: Vec<&str> = u.layers.iter().filter(|l| l.role == LayerRole::Option && !is_count_layer(l)).map(|l| l.key.as_str()).collect();
    order.dedup();
    assert_eq!(order, ["flush", "surface", "usb", "ip44", "ip55", "spd"]);
    assert!(move_parameter(&mut prj, "socket.schuko", "none", true).is_err());
}

#[test]
fn the_stroke_with_the_number_is_a_layer_of_its_own_not_repeated_per_piece() {
    // R36 (decision of the user, 10.12.): the stroke with {count} of the built-in socket
    // outlets is drawn from two outlets on, by a layer of its own, so that it is not
    // repeated when the layer "Number > 1" is repeated per piece.
    let mut prj = Project::default();
    let sym = ensure(&mut prj, "socket.schuko", Drawing::Plan, &|_, v| Some(v.plan_symbol.clone())).unwrap();
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
    let mark = u.layers.iter().position(|l| l.key == "count>1 mark").expect("the layer of the mark");
    assert_eq!(openecraft_core::symbols::layers::count_above(&u.layers[mark].key), Some(1));
    assert!(u.layers[mark].prims.iter().any(|q| matches!(q, Prim::Text { text, .. } if text.contains("{count}"))));
    assert!(u.layers[mark].repeat.is_none());
    // Shown from two outlets on only.
    let one = openecraft_core::symbols::layers::visible(&u.layers, "1", &[]);
    let two = openecraft_core::symbols::layers::visible(&u.layers, "2", &[]);
    assert!(!one.contains(&mark) && two.contains(&mark));
    // A layer "Number > 1" repeated per piece leaves the mark alone.
    let n = openecraft_core::symbols::layers::count_layer(&mut u.layers, 1);
    u.layers[n].repeat = Some(openecraft_core::geom::P { x: 5.0, y: 0.0 });
    let def = openecraft_core::symlib::to_def(u);
    let texts = def.visible_prims("3", &[]).iter().filter(|q| matches!(q, Prim::Text { text, .. } if text.contains('3') || text.contains("{count}"))).count();
    assert_eq!(texts, 1);
}

#[test]
fn a_renamed_value_is_renamed_in_the_conditions_and_numbers_naming_it() {
    assert_eq!(rename_word("count+spd", "spd", "surge"), "count+surge");
    assert_eq!(rename_word("!spd|spd2", "spd", "surge"), "!surge|spd2");
    assert_eq!(rename_word("28*surface", "spd", "surge"), "28*surface");
    let mut prj = Project::default();
    family(&mut prj);
    let k = add_option(&mut prj, "user.box", "SPD").unwrap();
    let mut b = openecraft_parts::bodies::Body::new(openecraft_parts::bodies::Shape::Box { size: [1.0; 3] });
    b.when = vec![format!("!{k}")];
    b.repeat = format!("count+{k}");
    let f = own(&mut prj, "user.box").unwrap();
    f.bodies = Some(vec![b]);
    f.connections.push(openecraft_core::model::families::Connection { name: "L".into(), at: None, when: vec![k.clone()], ..Default::default() });
    rename_option(&mut prj, "user.box", &k, "spd").unwrap();
    let f = get(&prj, "user.box").unwrap();
    let b = &f.bodies.as_ref().unwrap()[0];
    assert_eq!((b.when.clone(), b.repeat.as_str(), f.connections[0].when.clone()), (vec!["!spd".to_string()], "count+spd", vec!["spd".to_string()]));
}
