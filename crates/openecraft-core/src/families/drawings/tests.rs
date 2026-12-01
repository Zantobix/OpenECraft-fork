use super::*;
use crate::geom::p;
use crate::symbols::Prim;

fn family(prj: &mut Project) {
    super::super::define(prj, DeviceFamily {
        key: "user.box".into(),
        name: "Box".into(),
        variants: vec![Variant { key: "1".into(), name: "Single".into(), ..Default::default() }, Variant { key: "2".into(), name: "Double".into(), ..Default::default() }],
        options: vec![FamilyOption { key: "usb".into(), name: "USB".into(), ..Default::default() }],
        ..Default::default()
    })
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
    assert_eq!(layers(&prj, &sym), [v("1", ""), v("2", "1"), o("usb", "")]);
    // The family draws with it; a second call keeps it.
    let r = super::super::resolve(&prj, "user.box", "2", &["usb".into()]).unwrap();
    assert_eq!(r.schematic_symbol, sym);
    assert_eq!(ensure(&mut prj, "user.box", Drawing::Schematic, &|_, _| None).unwrap(), sym);
    assert_eq!(prj.symbols.len(), 1);
    // A new variant is drawn over the one before it.
    let k = add_variant(&mut prj, "user.box", "Triple").unwrap();
    assert_eq!(k, "3");
    assert_eq!(layers(&prj, &sym)[2], v("3", "2"));
    rename_variant(&mut prj, "user.box", "2", "double").unwrap();
    assert_eq!(layers(&prj, &sym)[1..3], [v("double", "1"), v("3", "double")]);
    assert!(rename_variant(&mut prj, "user.box", "3", "1").is_err());
    move_variant(&mut prj, "user.box", "1", true).unwrap();
    assert_eq!(get(&prj, "user.box").unwrap().variants.iter().map(|v| v.key.as_str()).collect::<Vec<_>>(), ["double", "1", "3"]);
    assert_eq!(layers(&prj, &sym)[0].0, "double");
    // Removing a variant: what was drawn over it is drawn over what it was drawn over.
    remove_variant(&mut prj, "user.box", "double").unwrap();
    assert_eq!(layers(&prj, &sym), [v("1", ""), v("3", ""), o("usb", "")]);
    let k = add_option(&mut prj, "user.box", "SPD").unwrap();
    rename_option(&mut prj, "user.box", &k, "spd").unwrap();
    remove_option(&mut prj, "user.box", "usb").unwrap();
    assert_eq!(layers(&prj, &sym), [v("1", ""), v("3", ""), o("spd", "")]);
}

#[test]
fn a_change_starts_from_the_drawing_of_its_variant() {
    let mut prj = Project::default();
    family(&mut prj);
    let sym = ensure(&mut prj, "user.box", Drawing::Plan, &|_, _| None).unwrap();
    let line = Prim::Line { a: p(0.0, 0.0), b: p(1.0, 0.0), dashed: false };
    prj.symbols[0].layers[1].prims = vec![line.clone()];
    own(&mut prj, "user.box").unwrap().options[0].change = true;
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
    assert_eq!(u.layers.iter().filter(|l| l.role == LayerRole::Variant).count(), 4);
    assert!(u.layers.iter().filter(|l| l.role == LayerRole::Variant).all(|l| !l.prims.is_empty()));
    // The project has its own version of the family now, which draws with the symbol.
    assert!(prj.property_db.families.iter().any(|f| f.key == "socket.schuko" && f.plan == sym));
    let r = super::super::resolve(&prj, "socket.schuko", "2", &[]).unwrap();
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
    assert_eq!(u.layers.iter().filter(|l| l.role == LayerRole::Option).count(), 2);
    assert_eq!(prj, before);
    ensure(&mut prj, "socket.schuko", Drawing::Schematic, &|_, _| None).unwrap();
    assert_eq!(draft(&prj, "socket.schuko", Drawing::Schematic, &|_, _| None).unwrap(), prj.symbols[0]);
}

#[test]
fn a_new_variant_of_a_built_in_family_is_drawn_over_the_one_before_it() {
    let mut prj = Project::default();
    let k = add_variant(&mut prj, "socket.schuko", "Five").unwrap();
    let u = draft(&prj, "socket.schuko", Drawing::Plan, &|_, v| (!v.plan_symbol.is_empty()).then(|| v.plan_symbol.clone())).unwrap();
    let l = u.layers.iter().find(|l| l.key == k).unwrap();
    assert_eq!(l.base, "4");
    // The variants with a symbol stay drawn on their own.
    assert!(u.layers.iter().filter(|l| l.role == LayerRole::Variant && l.key != k).all(|l| l.base.is_empty()));
}

#[test]
fn moving_a_variant_down_drops_inheriting_from_what_is_now_over_it() {
    let mut prj = Project::default();
    family(&mut prj);
    add_variant(&mut prj, "user.box", "Triple").unwrap();
    let sym = ensure(&mut prj, "user.box", Drawing::Plan, &|_, _| None).unwrap();
    // 3 over 2 over 1; 3 moved under 2 inherits from 1 at most.
    move_variant(&mut prj, "user.box", "3", false).unwrap();
    assert_eq!(layers(&prj, &sym)[..3], [v("1", ""), v("3", ""), v("2", "1")]);
    set_variant_bases(&mut prj, "user.box", Drawing::Plan, "3", &["2".into(), "1".into()]).unwrap();
    assert_eq!(layers(&prj, &sym)[1], v("3", "1"));
}

#[test]
fn each_variant_keeps_the_connection_points_of_its_symbol() {
    let prj = Project::default();
    let u = draft(&prj, "mcb", Drawing::Schematic, &|_, v| (!v.schematic_symbol.is_empty()).then(|| v.schematic_symbol.clone())).unwrap();
    let pins = |v: &str| u.pins.len() + crate::symbols::layers::pins(&u.layers, v, &[]).len();
    for (v, sym) in [("1p", "cb1"), ("2p", "cb2"), ("3p", "cb3"), ("4p", "cb4")] {
        assert_eq!(pins(v), prj.symbol(sym).unwrap().pins.len(), "{v}");
    }
}
