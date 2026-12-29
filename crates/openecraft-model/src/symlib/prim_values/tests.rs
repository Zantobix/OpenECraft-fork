use super::*;

#[test]
fn the_geometry_of_an_element_is_read_and_written_as_values_of_the_description() {
    // 2c of P5: the position, rotation, size of text and alignment of an element of a drawing
    // are values of the description, the same for every kind of element.
    let mut t = Prim::Text { pos: P { x: 1.0, y: 2.0 }, text: "L".into(), size: 2.5, anchor: Anchor::Left, angle: None, color: None, valign: VAlign::Middle, width_factor: 1.0 };
    assert_eq!(get(&t, r::AT).as_deref(), Some("1; 2"));
    assert!(set(&mut t, r::AT, "4; -1") && get(&t, r::AT).as_deref() == Some("4; -1"));
    assert!(set(&mut t, "rotation", "90") && get(&t, "rotation").as_deref() == Some("90"));
    assert!(set(&mut t, "align", "right") && get(&t, "align").as_deref() == Some("right"));
    assert!(set(&mut t, "text_size", "10") && get(&t, "text_size").as_deref() == Some("10"));
    assert!(!set(&mut t, "align", "sideways"), "a value outside its kind is refused");
    assert!(get(&t, "fill").is_none() && !set(&mut t, "fill", "true"), "a text has no fill");
    // A line moved by its first point keeps its length.
    let mut l = Prim::Line { a: P { x: 0.0, y: 0.0 }, b: P { x: 5.0, y: 0.0 }, dashed: Default::default(), color: None, width: 0.0 };
    assert!(set(&mut l, r::AT, "1; 1"));
    assert!(matches!(l, Prim::Line { a, b, .. } if (a.x, a.y, b.x, b.y) == (1.0, 1.0, 6.0, 1.0)));
}

#[test]
fn a_line_width_of_zero_is_the_usual_width_and_a_line_keeps_what_it_can() {
    let mut l = Prim::Line { a: P { x: 0.0, y: 0.0 }, b: P { x: 5.0, y: 0.0 }, dashed: Default::default(), color: None, width: 0.0 };
    assert_eq!(get(&l, "line_width").as_deref(), Some("0"));
    // Dashed or another width: still a line, with that style (lines have a width and a dash of their own).
    assert!(set(&mut l, "line_style", "dashed") && matches!(l, Prim::Line { dashed: crate::symbols::Dash::Dashed, .. }));
    assert!(set(&mut l, "line_width", "0.5"));
    assert!(matches!(&l, Prim::Line { width, dashed, .. } if *width == 0.5 && *dashed == Dash::Dashed));
    assert_eq!(get(&l, "line_width").as_deref(), Some("0.5"));
    assert!(set(&mut l, "line_width", "0") && get(&l, "line_width").as_deref() == Some("0"));
}
