use super::*;

#[test]
fn an_element_hidden_in_a_variant_says_so_in_its_properties_and_is_shown_there_again() {
    // Review R61.8: the curve of the on/off switch the push button hides; its properties name
    // the variant at every level, with the way to it, and "Show there again" takes the hiding back.
    let prj = Project::default();
    let doc = Doc::Family("switch".into());
    let mut u = drawings::draft(&prj, "switch", Drawing::Plan, &installation::current_drawing_of(Drawing::Plan)).unwrap();
    let on_off = u.layers.iter().position(|l| l.role == LayerRole::Variant && l.key == "on_off");
    let (layer, k, list) = std::iter::once(None)
        .chain(on_off.map(Some))
        .flat_map(|layer| {
            let n = layer.map_or(u.prims.len(), |i| u.layers[i].prims.len());
            (0..n).map(move |k| (layer, k))
        })
        .map(|(layer, k)| (layer, k, hidden_list_2d(&prj, &doc, &u, layer, k)))
        .find(|(_, _, list)| !list.is_empty())
        .expect("an element hidden in a variant");
    assert!(list.iter().any(|(_, h)| matches!(&h.row, Row::Variant(v) if v == "push")), "{list:?}");
    show_again_2d(&mut u, layer, k, list[0].0);
    assert!(hidden_list_2d(&prj, &doc, &u, layer, k).len() < list.len(), "shown there again");
}

#[test]
fn only_a_term_not_value_hides_a_body_in_a_value_or_variant() {
    // Review R61.8: "!usb" hides the body with the value; a number, a choice of either or a
    // condition that must hold are no hiding (they stay a condition).
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", false).unwrap();
    let when: Vec<String> = ["!usb", "usb", "count>1", "!a|!b"].iter().map(|t| t.to_string()).collect();
    let terms = hiding_terms(&prj, &k, &when);
    assert_eq!(terms.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [0]);
    assert_eq!(terms[0].1.row, Row::Option("usb".into()));
}

#[test]
fn a_grey_element_picked_says_where_it_is_hidden_too() {
    // Mouse proof P24 (R61.8): the curve of the on/off switch picked grey while the push button is
    // edited had no "Hidden in", and "Hide with Push button" was offered though it is hidden there.
    let prj = Project::default();
    let doc = Doc::Family("switch".into());
    let mut u = drawings::draft(&prj, "switch", Drawing::Schematic, &installation::current_drawing_of(Drawing::Schematic)).unwrap();
    let push = u.layers.iter().position(|l| l.key == "push");
    let e = u.layers.iter().flat_map(|l| l.hides.iter()).find(|h| u.layers.iter().position(|l| l.key == "push").is_some_and(|j| u.layers[j].hides.contains(h))).cloned().expect("an element the push button hides");
    let ctx = egui::Context::default();
    let mut here = false;
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| here = ghost_hidden(ui, &prj, &doc, &mut u, &e, push));
    out.textures_delta.clear();
    let texts: Vec<String> = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect();
    assert!(here, "hidden in the layer edited");
    assert!(texts.iter().any(|t| t == "Hidden in") && texts.iter().any(|t| t == "Show there again"), "{texts:?}");
}

#[test]
fn what_is_hidden_in_another_variant_is_found_for_the_drawing_area_in_2d_and_3d() {
    // Review R61.8: the drawing area marks what is hidden in another variant or value, read as its
    // "Hidden in": in 2D the curve of the on/off switch the push button hides, in 3D a body a value
    // hides with "!v".
    let prj = Project::default();
    let doc = Doc::Family("switch".into());
    let u = drawings::draft(&prj, "switch", Drawing::Plan, &installation::current_drawing_of(Drawing::Plan)).unwrap();
    let on_off = u.layers.iter().position(|l| l.role == LayerRole::Variant && l.key == "on_off");
    let found: Vec<(Option<usize>, usize)> = std::iter::once(None).chain(on_off.map(Some)).flat_map(|l| hidden_elsewhere_2d(&prj, &doc, &u, l).into_iter().map(move |k| (l, k))).collect();
    assert!(!found.is_empty(), "an element hidden in a variant");
    for (l, k) in &found {
        assert!(!hidden_list_2d(&prj, &doc, &u, *l, *k).is_empty());
    }
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", false).unwrap();
    let hid = hidden_elsewhere_3d(&prj, &k);
    let stored = families::bodies_of(&prj, &k);
    for (i, b) in stored.iter().enumerate() {
        let hides = !hiding_terms(&prj, &k, &openecraft_core::families::rules::view(&prj, &k, b).when).is_empty();
        assert_eq!(hid.contains(&i), hides, "body {i}");
    }
}
