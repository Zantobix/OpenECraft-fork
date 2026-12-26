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
