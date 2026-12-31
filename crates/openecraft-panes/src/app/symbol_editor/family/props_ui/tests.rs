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
            let changed = rows(ui, (&schema, kind, &l, &v), &[], &get, (&|_| None, &|_| None), Extra::default());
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

/// B10 step 2: the window reads and writes an element through `families::values`; a position is
/// shown from the zero point and stored as the family keeps it; a measure typed is stored by the
/// edit the window gives.
#[test]
fn the_window_of_a_body_reads_and_writes_through_the_values() {
    use openecraft_core::families;
    use openecraft_core::model::families::DeviceFamily;
    use openecraft_parts::bodies::{Body, Shape};
    use openecraft_parts::rules as r;
    let mut prj = Project::default();
    families::define(&mut prj, DeviceFamily { key: "t".into(), name: "T".into(), ..Default::default() }).unwrap();
    let mut b = Body::new(Shape::Cylinder { r: 5.0, len: 12.0, axis: 2 });
    b.at = [10.0, 20.0, 0.0];
    families::set_bodies(&mut prj, "t", vec![b]).unwrap();
    let values = Values::new();
    let zero = [4.0, 5.0, 0.0];
    let e = Element { prj: &prj, key: "t", target: Target::Body(0), kind: ElementKind::Body, values: &values, zero, ctx: openecraft_core::families::values::Context::Always };
    assert_eq!(e.shown(r::AT), "6; 15; 0", "from the zero point");
    assert_eq!(e.shown(values::RADIUS), "5");
    assert_eq!(origin_note(&values::origin(&prj, "t", &Target::Body(0), values::RADIUS, &values)), None, "the family's own value has no note");
    let edits = [e.change(r::AT, "1; 1; 1".into()), e.change(values::RADIUS, "7.5".into())];
    let mut se = crate::app::symbol_editor::SymbolEditor::default();
    for edit in edits {
        super::super::apply_family(&mut prj, &mut se, "t", edit).unwrap();
    }
    let b = &families::bodies_of(&prj, "t")[0];
    assert_eq!(b.at, [5.0, 6.0, 1.0], "stored as the family keeps it");
    assert!(matches!(b.shape, Shape::Cylinder { r, .. } if r == 7.5));
    // A value taken over from a base family says so.
    assert_eq!(origin_note(&Origin::Inherited("Base".into())).as_deref(), Some(tr_fmt!("Taken over from {}", "Base").as_str()));
}

#[test]
fn in_the_layer_of_a_value_the_window_writes_a_rule_and_the_base_stays() {
    // S10, B10 for Advanced: a body taken over while a value is edited is changed in the
    // layer of the value (a rule with its condition), not in its base value.
    use openecraft_core::families::{self, drawings::{add_named_parameter, NamedParameter, ParameterKind}, values as fv};
    use openecraft_core::model::families::DeviceFamily;
    use openecraft_parts::bodies::{Body, Shape};
    use openecraft_parts::rules as r;
    let mut prj = Project::default();
    families::define(&mut prj, DeviceFamily { key: "t".into(), name: "T".into(), ..Default::default() }).unwrap();
    let keys = add_named_parameter(&mut prj, "t", &NamedParameter { kind: Some(ParameterKind::AtMost), name: "IP".into(), values: vec!["IP44".into(), "IP55".into()], ..Default::default() }).unwrap();
    families::set_bodies(&mut prj, "t", vec![Body::new(Shape::Box { size: [10.0, 10.0, 10.0] })]).unwrap();
    let values = Values::new();
    let ctx = fv::layer_context(&prj, "t", &keys[0]).unwrap();
    let e = Element { prj: &prj, key: "t", target: Target::Body(0), kind: ElementKind::Body, values: &values, zero: [0.0; 3], ctx };
    assert!(!e.sets(r::SIZE));
    let edit = e.change(r::SIZE, "20; 10; 10".into());
    let mut se = crate::app::symbol_editor::SymbolEditor::default();
    super::super::apply_family(&mut prj, &mut se, "t", edit).unwrap();
    let b = &families::bodies_of(&prj, "t")[0];
    assert_eq!(b.size(), [10.0, 10.0, 10.0], "the base stays");
    assert!(b.when.is_empty() && b.changes.is_empty() && b.rules.iter().any(|x| x.field == r::SIZE && x.value == "20; 10; 10"), "{b:?}");
    let ctx = fv::layer_context(&prj, "t", &keys[0]).unwrap();
    let e = Element { prj: &prj, key: "t", target: Target::Body(0), kind: ElementKind::Body, values: &values, zero: [0.0; 3], ctx };
    assert!(e.sets(r::SIZE) && !e.sets(r::COLOR));
    assert_eq!(e.shown(r::SIZE), "20; 10; 10");
}

#[test]
fn the_place_of_a_connection_in_the_layer_of_a_value_is_a_rule_shown_as_its_point() {
    // S10, B10: the connection window edits the place through the values like the body
    // window: in the layer of a value a rule on its place, which Advanced shows as the point
    // of the connection with that value; the base place stays. Not placed yet, it shows where
    // it lies by itself.
    use openecraft_core::families::{self, drawings::{self, add_named_parameter, NamedParameter, ParameterKind}, values as fv};
    use openecraft_core::model::families::{Connection, DeviceFamily};
    use openecraft_parts::bodies::{Body, Shape};
    use openecraft_parts::rules as r;
    let mut prj = Project::default();
    families::define(&mut prj, DeviceFamily { key: "t".into(), name: "T".into(), ..Default::default() }).unwrap();
    let keys = add_named_parameter(&mut prj, "t", &NamedParameter { kind: Some(ParameterKind::AtMost), name: "IP".into(), values: vec!["IP44".into(), "IP55".into()], ..Default::default() }).unwrap();
    families::set_bodies(&mut prj, "t", vec![Body::new(Shape::Box { size: [10.0, 10.0, 10.0] })]).unwrap();
    drawings::own(&mut prj, "t").unwrap().connections = vec![Connection { name: "L".into(), ..Default::default() }];
    let values = Values::new();
    let always = Element { prj: &prj, key: "t", target: Target::Connection(0), kind: ElementKind::Connection, values: &values, zero: [0.0; 3], ctx: fv::Context::Always };
    let by_itself = families::connection_point(&prj, "t", 0).unwrap();
    assert_eq!(always.shown(r::AT), super::vector_text(&by_itself.map(f64::from)));
    let ctx = fv::layer_context(&prj, "t", &keys[1]).unwrap();
    let e = Element { prj: &prj, key: "t", target: Target::Connection(0), kind: ElementKind::Connection, values: &values, zero: [0.0; 3], ctx };
    let edit = e.change(r::AT, "1; 2; 3".into());
    let mut se = crate::app::symbol_editor::SymbolEditor::default();
    super::super::apply_family(&mut prj, &mut se, "t", edit).unwrap();
    let c = &families::connections_of(&prj, "t")[0];
    assert!(c.at.is_none() && c.moved.is_empty() && c.rules.iter().any(|x| x.field == r::AT && x.value == "1; 2; 3"), "{c:?}");
    assert_eq!(families::connection_point_with(&prj, "t", 0, std::slice::from_ref(&keys[1])), Some([1.0, 2.0, 3.0]));
    assert_eq!(super::super::bodies::connections_layered(&prj, "t")[0].moved.len(), 1);
    assert_eq!(families::connection_point(&prj, "t", 0), Some(by_itself), "the base stays");
}

#[test]
fn a_value_taken_over_names_its_built_in_family_in_the_language_shown() {
    // Seen in the body window (block 2 of P5): "Übernommen von Socket outlet".
    let note = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || origin_note(&Origin::Inherited("Socket outlet".into())));
    assert_eq!(note.as_deref(), Some("Übernommen von Steckdose"));
}

#[test]
fn a_number_not_set_yet_shows_the_least_it_may_be() {
    // Seen on the photo of the connection window (block 2c): terminals not set showed 0, which
    // they may not be.
    let p = openecraft_core::families::schema::Schema::builtin().prop(ElementKind::Connection, openecraft_parts::rules::TERMINALS).copied().unwrap();
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        let mut v = String::new();
        field(ui, &p, &["x"], 1, &mut v);
    });
    out.textures_delta.clear();
    let texts: Vec<String> = out.shapes.iter().filter_map(|c| match &c.shape {
        egui::Shape::Text(t) => Some(t.galley.text().to_string()),
        _ => None,
    }).collect();
    assert!(texts.iter().any(|t| t == "1") && !texts.iter().any(|t| t == "0"), "{texts:?}");
}

#[test]
fn a_setting_with_a_usual_value_shows_it_in_its_field_without_a_box_of_its_own() {
    // 2c of P5: the line width 0 was a box "Default width" beside the field; now the field shows
    // "default" as every setting with a usual value does, and no box is drawn.
    let p = *schema().prop(ElementKind::Drawn, "line_width").unwrap();
    assert_eq!(spec_of(&p).standard, Some(0.0));
    let ctx = egui::Context::default();
    let mut texts = Vec::new();
    for _ in 0..2 {
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(360.0, 200.0))), ..Default::default() }, |ui| {
            let mut style = openecraft_core::symbols::LineStyle::default();
            assert!(!crate::app::symbol_editor::line_rows(ui, &mut style), "nothing typed, nothing changed");
        });
        out.textures_delta.clear();
        texts = out.shapes.iter().filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        }).collect();
    }
    assert!(texts.iter().any(|t| t == fields::standard_text()), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains("Default width")), "{texts:?}");
}

/// The places in a window `width` wide where a click changes the value of the row of line
/// width of a line that has the usual width, and the value it then has.
fn line_width_clicks(width: f32) -> Vec<(egui::Pos2, String)> {
    let mut out = Vec::new();
    for y in (2..40).step_by(3) {
        for x in (0..width as i32).step_by(3) {
            let at = egui::pos2(x as f32, y as f32);
            let ctx = egui::Context::default();
            let mut v = "0".to_string();
            let screen = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 200.0)));
            let frames = [
                vec![],
                vec![egui::Event::PointerMoved(at)],
                vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }],
                vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }],
            ];
            for events in frames {
                let input = egui::RawInput { screen_rect: screen, events, ..Default::default() };
                ctx.run_ui(input, |ui| {
                    described_row(ui, ElementKind::Drawn, "line_width", &["x", "y"], &mut v);
                })
                .textures_delta
                .clear();
            }
            if v != "0" {
                out.push((at, v));
            }
        }
    }
    out
}

#[test]
fn the_arrow_up_beside_the_usual_line_width_takes_the_first_step() {
    // Seen in test version 1: ▲ beside "default" did not change the line width.
    for width in [360.0, 240.0] {
        let hits = line_width_clicks(width);
        assert!(hits.iter().any(|(_, v)| v == "0.1"), "{width}: {hits:?}");
    }
}

#[test]
fn a_formula_below_the_level_that_edits_it_shows_what_it_comes_to_read_only() {
    // Decision of the user 18.12. (question 2): Simple shows the value a formula comes to, read
    // only, with the note where it is edited; the formula is kept. The same for every field.
    let schema = Schema::builtin();
    let body = |k: &str| *schema.prop(ElementKind::Body, k).unwrap();
    let at = body(openecraft_parts::rules::AT);
    assert!(computed_here(&at, BASIC, "count * 10; 0; 5"));
    assert!(!computed_here(&at, EXPERT, "count * 10; 0; 5"), "Expert edits the formula");
    assert!(!computed_here(&at, BASIC, "10; 0; 5"), "a plain value is edited at every level");
    let values = Values::from([("count".to_string(), 3.0)]);
    assert_eq!(computed(&at, "count * 10; 0; 5", &values), "30; 0; 5");
    // Drawn in a row of Simple: the value it comes to and the note, nothing changed.
    let (l, v) = (*schema.level("basic").unwrap(), *schema.view("model").unwrap());
    let get = |k: &str| if k == openecraft_parts::rules::AT { "count * 10; 0; 5".to_string() } else { String::new() };
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 900.0))), ..Default::default() }, |ui| {
        let changed = rows(ui, (&schema, ElementKind::Body, &l, &v), &[openecraft_parts::rules::AT], &get, (&|_| None, &|_| None), Extra { values: Some(&values), ..Default::default() });
        assert!(changed.is_empty());
    });
    out.textures_delta.clear();
    let texts: Vec<String> = out.shapes.iter().filter_map(|c| match &c.shape {
        egui::Shape::Text(t) => Some(t.galley.text().to_string()),
        _ => None,
    }).collect();
    // Review R55.10: with the way to the level that edits the formula.
    assert!(texts.iter().any(|t| t == "30; 0; 5") && texts.iter().any(|t| t == tr("computed")) && texts.iter().any(|t| t == tr("Edit in Expert")), "{texts:?}");
}

#[test]
fn moved_out_by_a_formula_is_shown_read_only_in_simple() {
    // The field that led to question 2 of the user (18.12.): "Moved out by" is a row of the
    // description too, so a formula (28*surface) is shown as what it comes to in Simple and
    // edited from Advanced; "not cut away" is one as well, from Advanced on an added body.
    let schema = Schema::builtin();
    let raise = *schema.prop(ElementKind::Body, openecraft_parts::rules::RAISE).unwrap();
    assert!(computed_here(&raise, BASIC, "28*surface"));
    assert!(!computed_here(&raise, ADVANCED, "28*surface"));
    assert!(!computed_here(&raise, BASIC, "12.5"));
    let values = Values::from([("surface".to_string(), 1.0)]);
    assert_eq!(computed(&raise, "28*surface", &values), "28");
    let uncut = schema.prop(ElementKind::Body, openecraft_parts::rules::UNCUT).unwrap();
    assert_eq!(uncut.from_level, ADVANCED);
    // Since B7.3 only where older data set it.
    let (basic, _) = shown("basic", "model", ElementKind::Body, &[("shape", "box"), ("join", "union"), ("uncut", "ja")]);
    let (advanced, _) = shown("advanced", "model", ElementKind::Body, &[("shape", "box"), ("join", "union"), ("uncut", "ja")]);
    let (cut, _) = shown("advanced", "model", ElementKind::Body, &[("shape", "box"), ("join", "difference"), ("uncut", "ja")]);
    assert!(basic.contains(&openecraft_parts::rules::RAISE) && !basic.contains(&openecraft_parts::rules::UNCUT));
    assert!(advanced.contains(&openecraft_parts::rules::UNCUT) && !cut.contains(&openecraft_parts::rules::UNCUT));
    // Review R55.10: in Simple a link leads to Advanced, where the formula is edited.
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        let mut v = "28*surface".to_string();
        assert!(!field_with(ui, &raise, &[], BASIC, &mut v, &values));
    });
    out.textures_delta.clear();
    let texts: Vec<String> = out.shapes.iter().filter_map(|c| match &c.shape {
        egui::Shape::Text(t) => Some(t.galley.text().to_string()),
        _ => None,
    }).collect();
    assert!(texts.iter().any(|t| t == "28") && texts.iter().any(|t| t == tr("Edit in Advanced")), "{texts:?}");
}

#[test]
fn the_repetition_of_a_connection_offers_the_names_of_a_body() {
    // Review R55.3–5: one list of names for every kind and every level; the step of a
    // connection is a number or `piece` as the step of a body, the label fills in the number
    // of the copy, how many times can be one less than the number.
    use openecraft_parts::rules as r;
    let names = |t: &Target, k: &str| super::super::expert::value_names(&[], t, k).into_iter().map(|(n, _)| n).collect::<Vec<_>>();
    assert!(names(&Target::Connection(0), r::STEP).contains(&"piece".to_string()));
    assert!(names(&Target::Connection(0), r::LABEL).contains(&"n".to_string()));
    assert!(names(&Target::Element(openecraft_core::families::drawings::Drawing::Plan, Default::default()), r::TEXT).contains(&"n".to_string()));
    assert!(names(&Target::Connection(0), r::REPEAT).contains(&"count-1".to_string()) && names(&Target::Body(0), r::REPEAT).contains(&"count-1".to_string()));
    assert!(!names(&Target::Connection(0), r::STEP).contains(&"n".to_string()), "the number of the copy is no name of a step");
    let schema = Schema::builtin();
    let step = schema.prop(ElementKind::Connection, r::STEP).unwrap();
    let label = schema.prop(ElementKind::Connection, r::LABEL).unwrap();
    let ctx = egui::Context::default();
    let mut texts = Vec::new();
    ctx.run_ui(egui::RawInput::default(), |ui| {
        let mut v = "piece; 0; 0".to_string();
        let n = names(&Target::Connection(0), r::STEP).into_iter().map(|n| (n, String::new())).collect::<Vec<_>>();
        assert_eq!(named_field(ui, egui::Id::unique("a"), step, (&["x", "y", "z"], ADVANCED), &mut v, (&n, &[])), Some(false));
        assert_eq!(named_field(ui, egui::Id::unique("b"), step, (&["x", "y", "z"], BASIC), &mut v, (&n, &[])), None, "a formula below its level stays read only");
        let mut l = "X{n}".to_string();
        assert_eq!(named_field(ui, egui::Id::unique("c"), label, (&[], BASIC), &mut l, (&n, &[])), Some(false), "a text with names at every level");
    })
    .textures_delta
    .clear();
    let out = ctx.run_ui(egui::RawInput::default(), |ui| {
        let mut v = "piece; 0; 0".to_string();
        named_field(ui, egui::Id::unique("a"), step, (&["x", "y", "z"], ADVANCED), &mut v, (&[("piece".into(), String::new())], &[]));
    });
    out.shapes.iter().for_each(|s| {
        if let egui::Shape::Text(t) = &s.shape {
            texts.push(t.galley.text().to_string());
        }
    });
    let mut out = out;
    out.textures_delta.clear();
    // Review R56.12: no small button beside the axis; the names are offered below the field
    // while it is edited (fields::suggested).
    assert!(texts.iter().any(|t| t == "piece") && !texts.iter().any(|t| t == "⏷"), "{texts:?}");
}

#[test]
fn the_step_of_a_connection_has_a_row_for_the_3d_model_and_one_for_the_drawings() {
    // Review R56.9: the repetition of a connection tells 2D and 3D apart, as every value kept
    // per view. Review R57.3 ("hm verstehe ich nicht"): not one row with a note on the other view,
    // but two rows named for what they hold, in every view the same, each to be edited.
    use openecraft_core::families::{self, drawings, values as fv};
    use openecraft_core::model::families::{Connection, DeviceFamily};
    use openecraft_parts::bodies::{Body, Shape};
    let mut prj = Project::default();
    families::define(&mut prj, DeviceFamily { key: "t".into(), name: "T".into(), ..Default::default() }).unwrap();
    families::set_bodies(&mut prj, "t", vec![Body::new(Shape::Box { size: [10.0, 10.0, 10.0] })]).unwrap();
    drawings::own(&mut prj, "t").unwrap().connections = vec![Connection { name: "L".into(), mode: "per_piece".into(), step: Some([20.0, 0.0, 0.0]), step_2d: Some([8.0, 0.0]), ..Default::default() }];
    let values = Values::new();
    let schema = Schema::builtin();
    let texts = |view: &str| {
        let e = Element { prj: &prj, key: "t", target: Target::Connection(0), kind: ElementKind::Connection, values: &values, zero: [0.0; 3], ctx: fv::Context::Always };
        let (l, v) = (*schema.level("advanced").unwrap(), *schema.view(view).unwrap());
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| element_rows(ui, &e, (&schema, &l, &v), &[], &mut Vec::new()));
        for _ in 0..2 {
            out.textures_delta.clear();
            out = ctx.run_ui(egui::RawInput::default(), |ui| element_rows(ui, &e, (&schema, &l, &v), &[], &mut Vec::new()));
        }
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect::<Vec<_>>().join(" | ")
    };
    let (plan, model) = (texts("schematic"), texts("model"));
    for t in [&plan, &model] {
        let (a, b) = (t.find("Step on the 3D model (mm)").expect(t), t.find("Step in the drawings (mm)").expect(t));
        assert!(a < b, "{t}");
        assert!(!t.contains("only;") && !t.contains("Step (mm)"), "{t}");
        // The 3D step with its three axes, the 2D one with two.
        assert!(t[a..b].contains("20") && t[b..].contains('8') && t[b..].matches(" | z").count() == 0, "{t}");
    }
    // A change in the row for the drawings goes to the step there, in the 3D view too.
    let e = Element { prj: &prj, key: "t", target: Target::Connection(0), kind: ElementKind::Connection, values: &values, zero: [0.0; 3], ctx: fv::Context::Always };
    let (l, v) = (*schema.level("advanced").unwrap(), *schema.view("model").unwrap());
    let mut edits = Vec::new();
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput::default(), |ui| element_rows(ui, &e, (&schema, &l, &v), &[openecraft_parts::rules::MODE, openecraft_parts::rules::REPEAT, openecraft_parts::rules::STEP], &mut edits)).textures_delta.clear();
    assert!(edits.is_empty());
}

#[test]
fn the_properties_of_a_body_in_a_group_stay_inside_a_narrow_pane() {
    // Review R56.11 (photo of a pane 250 points wide): the list of the groups with its delete
    // button ran out at the right and widened every row after it (notes cut off).
    use openecraft_core::families::{self, values as fv};
    use openecraft_core::model::families::{BodyGroup, DeviceFamily};
    use openecraft_parts::bodies::{Body, Shape};
    let mut prj = Project::default();
    families::define(&mut prj, DeviceFamily { key: "t".into(), name: "T".into(), groups: vec![BodyGroup { key: "g".into(), name: "Group with a name".into(), ..Default::default() }], ..Default::default() }).unwrap();
    families::set_bodies(&mut prj, "t", vec![Body { group: "g".into(), ..Body::new(Shape::Box { size: [10.0, 10.0, 10.0] }) }]).unwrap();
    let values = Values::new();
    let schema = Schema::builtin();
    let (l, v) = (*schema.level("advanced").unwrap(), *schema.view("model").unwrap());
    let ctx = egui::Context::default();
    let mut right = 0.0;
    for _ in 0..2 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(250.0, 2000.0))), ..Default::default() };
        ctx.run_ui(input, |ui| {
            let e = Element { prj: &prj, key: "t", target: Target::Body(0), kind: ElementKind::Body, values: &values, zero: [0.0; 3], ctx: fv::Context::Always };
            element_rows(ui, &e, (&schema, &l, &v), &[], &mut Vec::new());
            right = ui.min_rect().right();
        })
        .textures_delta
        .clear();
    }
    assert!(right <= 250.5, "the rows reach {right}");
}

#[test]
fn the_help_lists_every_name_a_field_offers() {
    // Review R56.6: „woher weiß der Nutzer, was es für Variablen gibt?“ – the help lists the
    // names of the one list, each once with what it stands for.
    let names: Vec<String> = all_names().into_iter().map(|(n, what)| {
        assert!(!what.is_empty(), "{n}");
        n
    }).collect();
    for n in ["count", "count-1", "n", "width", "height", "depth", openecraft_parts::bodies::PIECE] {
        assert_eq!(names.iter().filter(|x| *x == n).count(), 1, "{n} in {names:?}");
    }
}

#[test]
fn the_rule_window_and_the_help_show_one_list_of_names() {
    // Belegprüfung nach P14 (R56.6): the list at the right of the rule window lacked count-1 and n;
    // both show `help::variable_list`.
    let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app/symbol_editor/family/expert/rule_text.rs")).unwrap();
    let start = text.find("fn rule_help(").unwrap();
    let body = &text[start..start + text[start..].find("\n}\n").unwrap()];
    assert!(body.contains("variable_list(") && !body.contains("value_names("), "rule_help makes a list of its own");
}

#[test]
fn the_fields_written_with_keys_offer_the_keys_of_the_values() {
    // Drift check after P16: the condition with keys, the values of a connection and the order
    // number pattern took names but offered none.
    let prj = Project::default();
    let names = key_names(&super::super::expert::variables(&prj, "socket.schuko"));
    assert!(names.iter().any(|(k, _)| k == "usb"), "{names:?}");
    assert!(names.iter().all(|(k, _)| !k.is_empty()));
    // A key chosen takes the place of the word typed last, in a list with commas too.
    let ctx = egui::Context::default();
    let mut text = "ip44,us".to_string();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        let (_, picked) = fields::named_line(ui, egui::Id::unique("k"), &mut text, (&names, false, ','), (90.0, "always"));
        assert!(!picked);
    });
    out.textures_delta.clear();
    assert_eq!(fields::with_name("ip44,us", "usb", false), "ip44,usb");
    assert_eq!(fields::with_name("ip44", "usb", false).replace(' ', ","), "ip44,usb");
}

#[test]
fn the_notes_of_the_rows_stay_inside_a_narrow_pane() {
    // B24.4 (P25, found with the mouse): in a narrow properties pane the note "Changed by this
    // value" did not wrap, so the rows below were laid out wider than the pane and the marks of
    // their rules and the arrow of a list were cut away at its edge.
    let schema = Schema::builtin();
    let (l, v) = (*schema.level("advanced").unwrap(), *schema.view("model").unwrap());
    let get = |_: &str| String::new();
    let note = |_: &str| Some("Changed by this value, a long note that has to wrap in a narrow pane".to_string());
    let ctx = egui::Context::default();
    let mut right = 0.0;
    for _ in 0..2 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(240.0, 2000.0))), ..Default::default() };
        ctx.run_ui(input, |ui| {
            // With the arrow back beside each field (B3.10), which goes under a vector there.
            // And with the mark of the rules beside each (its row of the title in a narrow pane).
            let mut mark = |ui: &mut egui::Ui, _: &Prop, _: &str| _ = fields::rule_mark(ui, 1, false);
            rows(ui, (&schema, ElementKind::Body, &l, &v), &[openecraft_parts::rules::SIZE, openecraft_parts::rules::AT, openecraft_parts::rules::COLOR], &get, (&note, &|_| Some("Back")), Extra { mark: Some(&mut mark), ..Default::default() });
            right = ui.min_rect().right();
        })
        .textures_delta
        .clear();
    }
    assert!(right <= 240.5, "the rows reach {right}");
}

#[test]
fn a_number_that_takes_a_formula_is_a_field_for_a_formula_from_its_level_on() {
    // B5.4 (P25, found with the mouse): "Moved out by" takes a formula from Advanced on, but its
    // field was a plain number field: "1.5*2" typed was taken as 1.5 while it was typed.
    let schema = Schema::builtin();
    let raise = *schema.prop(ElementKind::Body, openecraft_parts::rules::RAISE).unwrap();
    let names = [("count".to_string(), "the number of the device".to_string())];
    let ctx = egui::Context::default();
    for (rank, formula) in [(BASIC, false), (ADVANCED, true), (EXPERT, true)] {
        let mut value = "1.5*count".to_string();
        let mut out = None;
        ctx.run_ui(egui::RawInput::default(), |ui| out = named_field(ui, ui.make_persistent_id("raise"), &raise, (&[], rank), &mut value, (&names, &[]))).textures_delta.clear();
        assert_eq!(out.is_some(), formula, "rank {rank}");
        assert_eq!(value, "1.5*count", "the formula with its point is kept");
    }
}

#[test]
fn a_right_click_on_a_field_opens_its_menu_and_a_click_elsewhere_closes_it() {
    // O41 (Mock e38): "Add at a value ›" on the field of a property.
    let ctx = egui::Context::default();
    let schema = Schema::builtin();
    let (l, v) = (*schema.level("expert").unwrap(), *schema.view("model").unwrap());
    let get = |_: &str| "1; 2; 3".to_string();
    let frame = |events: Vec<egui::Event>, opened: &mut bool| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            let mut menu = |ui: &mut egui::Ui, p: &Prop, _: &str| {
                *opened = true;
                ui.label(p.key);
            };
            rows(ui, (&schema, ElementKind::Body, &l, &v), &[openecraft_parts::rules::AT], &get, (&|_| None, &|_| None), Extra { menu: Some(&mut menu), ..Default::default() });
        });
        out.textures_delta.clear();
    };
    let mut opened = false;
    frame(Vec::new(), &mut opened);
    assert!(!opened, "closed at first");
    let at = egui::pos2(20.0, 12.0);
    let click = |button, pressed| egui::Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() };
    frame(vec![egui::Event::PointerMoved(at), click(egui::PointerButton::Secondary, true), click(egui::PointerButton::Secondary, false)], &mut opened);
    frame(Vec::new(), &mut opened);
    assert!(opened, "opened by a right click on the row");
    let away = egui::pos2(500.0, 380.0);
    let press = |pressed| egui::Event::PointerButton { pos: away, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(vec![egui::Event::PointerMoved(away), press(true), press(false)], &mut opened);
    opened = false;
    frame(Vec::new(), &mut opened);
    assert!(!opened, "closed by a click elsewhere");
}
