use super::*;
use openecraft_core::families::schema::{Unit, ADVANCED, BASIC, EXPERT};

fn shown(level: &str, view: &str, kind: ElementKind, values: &[(&str, &str)]) -> (Vec<&'static str>, Vec<egui::Rect>) {
    let schema = Schema::builtin();
    let (l, v) = (*schema.level(level).unwrap(), *schema.view(view).unwrap());
    let get = |k: &str| values.iter().find(|(x, _)| *x == k).map_or_else(String::new, |(_, v)| v.to_string());
    let ctx = egui::Context::default();
    let mut keys = Vec::new();
    let mut rects = Vec::new();
    for _ in 0..2 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(360.0, 2000.0))), ..Default::default() };
        ctx.run_ui(input, |ui| {
            let before = ui.cursor().top();
            let changed = rows(ui, (&schema, kind, &l, &v), &get);
            assert!(changed.is_empty(), "nothing typed, nothing changed");
            rects = vec![egui::Rect::from_min_max(egui::pos2(0.0, before), ui.cursor().left_top())];
        })
        .textures_delta
        .clear();
        keys = schema.shown_for(kind, &l, &v, &get).iter().map(|p| p.key).collect();
    }
    (keys, rects)
}

#[test]
fn the_window_shows_what_the_level_and_the_view_offer() {
    // B10: one window for every level, its rows from the description; a higher level shows
    // more, never less.
    let (basic, _) = shown("basic", "model", ElementKind::Body, &[("shape", "box")]);
    let (advanced, _) = shown("advanced", "model", ElementKind::Body, &[("shape", "box")]);
    let (expert, _) = shown("expert", "model", ElementKind::Body, &[("shape", "box")]);
    assert!(basic.len() < advanced.len() && advanced.len() <= expert.len());
    assert!(basic.iter().all(|k| advanced.contains(k)) && advanced.iter().all(|k| expert.contains(k)));
    // A property that depends on another shows only for its values: a box has a size, a
    // cylinder a radius.
    assert!(basic.contains(&openecraft_parts::rules::SIZE) && !basic.contains(&"radius"));
    let (cylinder, _) = shown("basic", "model", ElementKind::Body, &[("shape", "cylinder")]);
    assert!(cylinder.contains(&"radius") && !cylinder.contains(&openecraft_parts::rules::SIZE));
    // A text of a drawing has its alignments, a line none.
    let (text, _) = shown("basic", "plan", ElementKind::Drawn, &[("shape", "text")]);
    assert!(text.contains(&"valign") && text.contains(&"rotation"));
    let (line, _) = shown("basic", "plan", ElementKind::Drawn, &[("shape", "line")]);
    assert!(!line.contains(&"valign"));
}

#[test]
fn every_row_has_the_height_of_a_row() {
    // B9/B10, finding 1 of the screenshots for #277: the rows of a text (rotation, vertical
    // alignment) do not overlap; the window is as high as its rows and section titles.
    let (keys, rects) = shown("expert", "plan", ElementKind::Drawn, &[("shape", "text")]);
    let height = rects[0].height();
    let row = egui::Style::default().spacing.interact_size.y;
    assert!(height >= keys.len() as f32 * row, "{height} for {} rows", keys.len());
}

#[test]
fn a_value_is_shown_in_the_field_of_its_kind() {
    let n = number_spec(&ValueType::Number { unit: Unit::Mm, min: Some(0.0), max: None, decimals: 2 });
    assert_eq!((n.min, n.decimals, n.step), (Some(0.0), 2, 0.1));
    assert_eq!(number_spec(&ValueType::Integer { min: Some(1), max: Some(4) }).max, Some(4.0));
    assert_eq!(number_spec(&ValueType::Vector { unit: Unit::Mm, positive: true }).min, Some(0.001));
    assert_eq!(vector_of("10; 2.5", 3), vec![10.0, 2.5, 0.0]);
    assert_eq!(vector_of("1;2;3", 2), vec![1.0, 2.0]);
    assert_eq!(vector_text(&[10.0, 2.5, 0.0]), "10; 2.5; 0");
    assert_eq!(vector_of(&vector_text(&[1.25, -3.0]), 2), vec![1.25, -3.0]);
}

#[test]
fn an_expression_is_offered_from_its_level_only() {
    // B2.6: a size given by the parameters (`count * 10`) is shown as an expression in
    // Expert; below it the field of the number stays.
    let schema = Schema::builtin();
    let size = schema.prop(ElementKind::Body, openecraft_parts::rules::SIZE).unwrap();
    assert!(as_expression(size, EXPERT, "count * 10; 5; 5"));
    assert!(!as_expression(size, ADVANCED, "count * 10; 5; 5"));
    assert!(!as_expression(size, EXPERT, "10; 5; 5"));
    assert!(!as_expression(size, BASIC, ""));
}
