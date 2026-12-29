use super::*;

fn relay() -> UserSymbol {
    let line = Prim::Line { a: p(0.0, -4.0), b: p(0.0, 4.0), dashed: Default::default(), color: None, width: 0.0 };
    UserSymbol { key: "user:relay".into(), name: "Relay".into(), prims: vec![line], pins: vec![UserPin { pos: p(0.0, -4.0), label: "1".into(), ..Default::default() }, UserPin { pos: p(0.0, 4.0), label: "2".into(), ..Default::default() }], ..Default::default() }
}

fn library() -> Project {
    let mut prj = Project::default();
    prj.symbols.push(relay());
    prj
}

#[test]
fn the_library_is_filtered_by_the_placements_in_the_project() {
    // G23 (upstream #1880).
    assert!(UsageFilter::All.shows(0) && UsageFilter::All.shows(3));
    assert!(UsageFilter::Used.shows(1) && !UsageFilter::Used.shows(0));
    assert!(UsageFilter::Unused.shows(0) && !UsageFilter::Unused.shows(2));
}

#[test]
fn the_symbol_shown_is_exported_as_svg_and_dxf_drawing_and_as_shipped_symbol() {
    // G14, G15, G24: the drawing shown is the symbol; on the start page and in 3D there is none.
    let prj = library();
    let doc = Doc::Symbol("user:relay".into());
    let u = shown_drawing(&prj, &doc, View::Schematic).expect("the symbol shown");
    assert!(shown_drawing(&prj, &Doc::None, View::Schematic).is_none());
    let (name, svg) = svg_file(&u, false);
    assert!(name.ends_with(".svg") && String::from_utf8(svg).unwrap().contains("<svg"));
    let files = symbol_dxf_files(&u, DrawingExport::default(), "Relay", &|_, _| false).expect("a DXF drawing");
    assert!(!files.content.is_empty());
    let mut form = ShipForm::default();
    assert!(form.file(&prj, "user:relay").is_err(), "a category is chosen first");
    (form.category, form.key, form.function_kind) = (Some(symbols::Category::ALL[0]), "p27_test_relay".into(), Some(openecraft_core::parts::FnKind::ALL[0]));
    let (file, bytes) = form.file(&prj, "user:relay").unwrap_or_else(|e| panic!("{e}"));
    assert!(file.ends_with(".json") && !bytes.is_empty());
}

#[test]
fn an_item_number_and_the_inputs_are_set_in_the_library_as_the_commands_set_them() {
    // G19: refused as the command set_item_number refuses it; empty takes it back.
    let mut prj = library();
    assert!(apply_number(&mut prj, "user:relay", "not a number").is_err());
    assert_eq!(prj.symbols[0].number, "");
    assert!(apply_number(&mut prj, "user:relay", "").is_ok());
    assert!(apply_number(&mut prj, "user:none", "1").is_err());
    // G16: an input of the symbol and a condition of an element over it.
    let input = openecraft_core::symlib::SymbolInput { name: "usb".into(), ..Default::default() };
    apply_inputs(&mut prj, "user:relay", &Definition { inputs: Some(vec![input]), ..Default::default() }).expect("an input");
    assert_eq!(prj.symbols[0].inputs.len(), 1);
}

#[test]
fn a_drawing_is_scaled_and_becomes_a_new_symbol_or_goes_into_the_open_one() {
    // G13: asked when there is something to ask (a size, an open symbol with elements).
    let prj = library();
    let parts = openecraft_core::dxf_geometry::SymbolParts::of(vec![Prim::Line { a: p(0.0, 0.0), b: p(10.0, 0.0), dashed: Default::default(), color: None, width: 0.0 }]);
    let open = open_with_objects(&prj, &Doc::Symbol("user:relay".into()));
    assert_eq!(open.as_deref(), Some("user:relay"));
    assert!(open_with_objects(&prj, &Doc::None).is_none());
    let mut ask = DrawingAsk::new("Plate", open, parts, "import_dxf_symbol");
    assert!(ask.asks());
    ask.scale = 2.0;
    let u = ask.into_symbol(&prj);
    assert_eq!((u.name.as_str(), u.key.is_empty()), ("Plate", false));
    let b = symbols::bounds_of(&u.prims, u.pins.iter().map(|pin| pin.pos));
    assert!(b.width() > 19.0 && b.width() < 22.0, "twice as wide: {b:?}");
}

#[test]
fn what_a_copy_for_all_placements_left_is_said() {
    // G22: the placements left drawn with the built-in symbol.
    let done = openecraft_core::ops::CopiedForAll { key: "user:x".into(), drawn: 3, locked: 1, held: 0 };
    assert_eq!(left_message(&done, None).as_deref(), Some(tr_fmt!("{} on released pages were left as they are", 1).as_str()));
    assert!(left_message(&openecraft_core::ops::CopiedForAll { locked: 0, ..done }, None).is_none());
    // The demo project places built-in symbols; each is offered once with its placements.
    let placed = placed_builtins(&openecraft_core::sample::demo_project());
    assert!(!placed.is_empty() && placed.iter().all(|(k, _, n)| *n > 0 && builtin_def(k).is_some()));
}
