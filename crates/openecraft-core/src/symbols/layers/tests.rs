use super::*;
use crate::geom::p;

fn line(x: f32) -> Prim {
    Prim::Line { a: p(x, 0.0), b: p(x, 1.0), dashed: false }
}

fn layer(key: &str, role: LayerRole, variant: &str, base: &str, x: f32) -> SymbolLayer {
    SymbolLayer { key: key.into(), name: key.into(), role, variant: variant.into(), base: base.into(), prims: vec![line(x)] }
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
