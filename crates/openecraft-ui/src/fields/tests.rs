use super::*;

/// Runs `add` in a window of `width` points; gives the rectangle each call of `add` took
/// (the rows it adds one below the other).
fn rows(width: f32, add: impl Fn(&mut egui::Ui)) -> Vec<egui::Rect> {
    let ctx = egui::Context::default();
    let mut out = Vec::new();
    for _ in 0..2 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 400.0))), ..Default::default() };
        out.clear();
        ctx.run_ui(input, |ui| {
            for _ in 0..3 {
                out.push(ui.scope(|ui| add(ui)).response.rect);
            }
        })
        .textures_delta
        .clear();
    }
    out
}

#[test]
fn a_choice_of_several_values_has_the_height_of_every_row() {
    // Finding 1 of the screenshots for #277: in the properties of a text the row "Rotation"
    // lay over "At the bottom" (the vertical alignment as buttons broke onto a second row).
    // Rule: rows of fields have one height, also a choice of several values (B9.2, B9.10).
    let list: Vec<(u8, String)> = vec![(0, "At the top".into()), (1, "In the middle".into()), (2, "At the bottom".into())];
    for width in [180.0, 240.0, 600.0] {
        let choice = rows(width, |ui| {
            row(ui, "Vertical alignment", "", |ui| {
                let mut v = 2u8;
                choice(ui, "valign", &mut v, &list);
            });
        });
        let number = rows(width, |ui| {
            row(ui, "Rotation", "", |ui| number(ui, &mut 0.0, &Number::default()));
        });
        let h = choice[0].height();
        assert!((h - number[0].height()).abs() < 0.5, "{width}: {choice:?} {number:?}");
        for w in choice.windows(2) {
            assert!(w[1].top() >= w[0].bottom() - 0.5, "rows overlap at {width}: {choice:?}");
        }
    }
}

#[test]
fn a_narrow_row_puts_the_field_under_its_label() {
    // B9.7: in a narrow column every row breaks the same way.
    assert!(stacked(LABEL_WIDTH + FIELD_MIN_WIDTH - 1.0));
    assert!(!stacked(LABEL_WIDTH + FIELD_MIN_WIDTH));
    let narrow = rows(150.0, |ui| {
        row(ui, "Vertical alignment", "", |ui| ui.label("x"));
    });
    let wide = rows(500.0, |ui| {
        row(ui, "Vertical alignment", "", |ui| ui.label("x"));
    });
    assert!(narrow[0].height() > wide[0].height() * 1.5, "{narrow:?} {wide:?}");
}

#[test]
fn numbers_are_typed_with_a_comma_or_a_point() {
    // B9.8.
    assert_eq!(parse_number("1,5"), Some(1.5));
    assert_eq!(parse_number(" 1.5 "), Some(1.5));
    assert_eq!(parse_number("1.234,5"), Some(1234.5));
    assert_eq!(parse_number("-2"), Some(-2.0));
    assert_eq!(parse_number("x"), None);
    assert_eq!(parse_number("inf"), None);
}

#[test]
fn numbers_are_shown_as_the_language_writes_them() {
    let de = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || format_number(1.5, 2));
    let en = openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || format_number(1.5, 2));
    assert_eq!((de.as_str(), en.as_str()), ("1,5", "1.5"));
    assert_eq!(openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || format_number(2.0, 2)), "2");
}

#[test]
fn a_step_stops_at_the_ends() {
    // B9.4: no going back and forth between the last two values.
    let n = Number { min: Some(0.0), max: Some(1.0), decimals: 1, step: 0.5, standard: None };
    assert_eq!(n.stepped(1.0, true), 1.0);
    assert_eq!(n.stepped(0.5, true), 1.0);
    assert_eq!(n.stepped(0.0, false), 0.0);
    assert!(!n.can(1.0, true) && n.can(1.0, false));
}

#[test]
fn a_colour_is_written_as_rrggbb() {
    assert_eq!(colour_text([255, 0, 16]), "#ff0010");
}

#[test]
fn the_label_of_a_row_stands_at_the_left_of_its_column() {
    // Seen in the body window (block 2 of P5): the labels of the rows stood centred, those of
    // the window of Expert at the left.
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 200.0))), ..Default::default() }, |ui| {
        row(ui, "Name", "", |ui| ui.label("x"));
    });
    out.textures_delta.clear();
    let left = out.shapes.iter().find_map(|c| match &c.shape {
        egui::Shape::Text(t) if t.galley.text() == "Name" => Some(t.pos.x),
        _ => None,
    });
    assert!(left.is_some_and(|x| x < 20.0), "{left:?}");
}

#[test]
fn a_field_too_wide_for_its_row_with_a_mark_goes_under_its_label() {
    // Seen in the window of Expert (block 2b of P5): in a narrow pane the fields of a place ran
    // under the button "when" at the right end of the row.
    let at = |width: f32| {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 200.0))), ..Default::default() }, |ui| {
            row_marked(ui, "Name", "", 200.0, |ui| {
                ui.label("when");
            }, |ui| ui.label("field"));
        });
        out.textures_delta.clear();
        let y = |s: &str| out.shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text() == s => Some((t.pos.x, t.pos.y)),
            _ => None,
        });
        (y("Name").unwrap(), y("when").unwrap(), y("field").unwrap())
    };
    let (label, mark, field) = at(600.0);
    assert!((field.1 - label.1).abs() < 1.0 && field.0 >= LABEL_WIDTH && mark.0 > field.0, "wide: {label:?} {mark:?} {field:?}");
    let (label, mark, field) = at(330.0);
    assert!(field.1 > label.1 + 5.0 && (mark.1 - label.1).abs() < 1.0, "narrow: {label:?} {mark:?} {field:?}");
}

#[test]
fn a_label_longer_than_its_column_puts_the_field_under_it() {
    // Seen in the head of a connection point (block 2c of P5): „Interner Brückenans…“ cut.
    let long = "Internal bridge attachment of the connection point";
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 200.0))), ..Default::default() }, |ui| {
        row(ui, long, "", |ui| ui.label("field"));
        row(ui, "Name", "", |ui| ui.label("value"));
    });
    out.textures_delta.clear();
    let at = |text: &str| out.shapes.iter().find_map(|c| match &c.shape {
        egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos),
        _ => None,
    });
    let (label, field) = (at(long).expect("the whole label"), at("field").expect("the field"));
    assert!(field.y > label.y && field.x < LABEL_WIDTH, "{label:?} {field:?}");
    let (name, value) = (at("Name").expect("short label"), at("value").expect("its field"));
    assert!((value.y - name.y).abs() < 1.0 && value.x >= LABEL_WIDTH, "{name:?} {value:?}");
}

#[test]
fn a_long_label_with_a_field_under_it_leaves_no_empty_row() {
    // Seen in the head of a connection point: „Side contact directions“ stood a row above its
    // boxes.
    let ctx = egui::Context::default();
    let mut h = 0.0;
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 200.0))), ..Default::default() }, |ui| {
        h = row_height(ui);
        row_marked(ui, "Side contact directions of the point", "", 400.0, |_| {}, |ui| ui.label("boxes"));
    });
    out.textures_delta.clear();
    let at = |text: &str| out.shapes.iter().find_map(|c| match &c.shape {
        egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos.y),
        _ => None,
    });
    let (label, field) = (at("Side contact directions of the point").or_else(|| out.shapes.iter().find_map(|c| match &c.shape {
        egui::Shape::Text(t) if t.galley.text().starts_with("Side") => Some(t.pos.y),
        _ => None,
    })), at("boxes"));
    let (label, field) = (label.expect("label"), field.expect("field"));
    assert!(field > label && field - label < 1.5 * h, "{label} {field} {h}");
}

#[test]
fn a_field_wider_than_the_room_beside_its_label_stands_under_it() {
    // Seen in the zero point below Expert (block 2c of P5): the field of a place ran beyond the
    // right edge of the narrow pane.
    let at = |width: f32| {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 200.0))), ..Default::default() }, |ui| {
            row_needing(ui, "Name", "", 220.0, |ui| ui.label("field"));
        });
        out.textures_delta.clear();
        out.shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text() == "field" => Some(t.pos.x),
            _ => None,
        })
    };
    assert!(at(330.0).is_some_and(|x| x < LABEL_WIDTH), "under the label");
    assert!(at(600.0).is_some_and(|x| x >= LABEL_WIDTH), "beside the label");
}

#[test]
fn the_usual_value_of_a_number_is_shown_and_typed_as_default() {
    // 2c of P5: a setting may have the value "default" (a line width of 0); every number that
    // has one shows it in its field as the same word, typed as the word or left empty.
    let n = Number { min: Some(0.0), max: Some(5.0), decimals: 2, step: 0.01, standard: Some(0.0) };
    assert_eq!(n.text(0.0), standard_text());
    assert_ne!(n.text(0.35), standard_text());
    assert_eq!(n.parse(""), Some(0.0));
    assert_eq!(n.parse(standard_text()), Some(0.0));
    assert_eq!(n.parse("0,5"), Some(0.5));
    // A number without one keeps its 0.
    let plain = Number { standard: None, ..n };
    assert_ne!(plain.text(0.0), standard_text());
    assert_eq!(plain.parse(""), None);
}

/// Clicks at `at` in frames of `add` (a press in one frame, the release in the next) on a
/// window of 300 × 200 points.
fn click_at(ctx: &egui::Context, at: egui::Pos2, add: &mut dyn FnMut(&mut egui::Ui)) {
    let screen = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 200.0)));
    let frames: [Vec<egui::Event>; 4] = [
        vec![egui::Event::PointerMoved(at)],
        vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }],
        vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }],
        vec![],
    ];
    for events in frames {
        let input = egui::RawInput { screen_rect: screen, events, ..Default::default() };
        ctx.run_ui(input, |ui| add(ui)).textures_delta.clear();
    }
}

#[test]
fn the_arrow_up_beside_the_usual_value_leaves_it() {
    // Seen in test version 1: ▲ beside "default" (a line width of 0) did not change it.
    let spec = Number { min: Some(0.0), max: Some(5.0), decimals: 2, step: 0.1, standard: Some(0.0) };
    let ctx = egui::Context::default();
    let mut v = 0.0;
    let mut rects = [egui::Rect::NOTHING; 2];
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 200.0))), ..Default::default() };
    ctx.run_ui(input, |ui| rects = number_at(ui, &mut v, &spec).1).textures_delta.clear();
    click_at(&ctx, rects[0].center(), &mut |ui| {
        number(ui, &mut v, &spec);
    });
    assert!((v - 0.1).abs() < 1e-9, "{v}");
}

#[test]
fn the_axes_of_a_vector_wrap_instead_of_being_cut_off() {
    // Review R56.4 / R56.12 (video 2): in a narrow pane the step x / y / z ran out at the right.
    let spec = Number { decimals: 1, step: 1.0, ..Default::default() };
    let wide = rows(600.0, |ui| {
        vector(ui, &mut [1.0, 2.0, 3.0], &["x", "y", "z"], &spec);
    });
    let narrow = rows(150.0, |ui| {
        vector(ui, &mut [1.0, 2.0, 3.0], &["x", "y", "z"], &spec);
    });
    assert!(narrow[0].right() <= 150.0 + 0.5, "{narrow:?}");
    assert!(narrow[0].height() > wide[0].height() * 1.5, "narrow: on further lines {narrow:?} / {wide:?}");
}

#[test]
fn a_name_offered_below_a_field_is_taken_with_a_real_click() {
    // Review R56.12: the names are offered below the field while it is edited; a click on one
    // takes it although the field gives up its focus when the button goes down.
    let ctx = egui::Context::default();
    let names = vec![("count".to_string(), "Number of pieces".to_string()), ("width".to_string(), "Width".to_string())];
    let mut value = "2*co".to_string();
    // One frame: the texts drawn (text, place) and the rectangle of the field.
    let frame = |events: Vec<egui::Event>, value: &mut String| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 400.0))), events, ..Default::default() };
        let mut field = egui::Rect::NOTHING;
        let mut out = ctx.run_ui(input, |ui| {
            named_text(ui, value, &names, false);
            field = ui.min_rect();
        });
        out.textures_delta.clear();
        let texts: Vec<(String, egui::Pos2)> = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.pos)) } else { None }).collect();
        (texts, field)
    };
    let button = |at: egui::Pos2, pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    // Click into the field: it is edited, the names that contain "co" are offered below it.
    let (_, field) = frame(vec![], &mut value);
    let at = field.center();
    frame(vec![egui::Event::PointerMoved(at), button(at, true)], &mut value);
    let (texts, _) = frame(vec![button(at, false)], &mut value);
    let (texts, _) = if texts.iter().any(|(t, _)| t.contains("(count)")) { (texts, field) } else { frame(vec![], &mut value) };
    let offered: Vec<_> = texts.iter().filter(|(t, _)| t.contains("(count)")).collect();
    assert_eq!(offered.len(), 1, "{texts:?}");
    assert!(!texts.iter().any(|(t, _)| t.contains("(width)")), "only what contains the word typed: {texts:?}");
    let item = offered[0].1 + egui::vec2(10.0, 6.0);
    assert!(item.y > field.bottom() - 1.0, "below the field");
    // The real click: move, press (the field loses its focus), release.
    frame(vec![egui::Event::PointerMoved(item)], &mut value);
    frame(vec![egui::Event::PointerMoved(item + egui::vec2(0.2, 0.0)), button(item, true)], &mut value);
    frame(vec![button(item, false)], &mut value);
    assert_eq!(value, "2*count");
}

#[test]
fn a_name_is_typed_into_the_number_field_of_a_part() {
    // Belegprüfung nach P14 (R56.9, R55.5): `piece` could only be chosen from the list, typed
    // into the number of a step it was lost; typed and the field left (Tab), it is the part.
    let ctx = egui::Context::default();
    let names = vec![("piece".to_string(), "One piece".to_string())];
    let spec = Number { decimals: 1, step: 1.0, ..Default::default() };
    let mut part = "71".to_string();
    let id = egui::Id::unique("part");
    let frame = |events: Vec<egui::Event>, part: &mut String| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 400.0))), events, ..Default::default() };
        let mut field = egui::Rect::NOTHING;
        ctx.run_ui(input, |ui| {
            named_part(ui, id, part, &spec, &names, 48.0);
            field = ui.min_rect();
        }).textures_delta.clear();
        field
    };
    let field = frame(vec![], &mut part);
    let at = field.left_center() + egui::vec2(8.0, 0.0);
    let button = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    // A click into the number edits it as text (all of it chosen), then "piece" is typed.
    frame(vec![egui::Event::PointerMoved(at), button(true)], &mut part);
    frame(vec![button(false)], &mut part);
    frame(vec![], &mut part);
    frame(vec![egui::Event::Text("piece".into())], &mut part);
    frame(vec![], &mut part);
    // Away from the list, the field left with Tab.
    frame(vec![egui::Event::PointerMoved(egui::pos2(390.0, 390.0)), egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }], &mut part);
    frame(vec![], &mut part);
    frame(vec![], &mut part);
    assert_eq!(part, "piece");
}

#[test]
fn a_field_with_names_shows_a_strip_below_it_that_opens_the_list_of_all() {
    // Review R57.4 (picture 1: a narrow strip with ⌄ under the field): one sees that the names
    // can be chosen. A click on the strip opens the list of all names, also for a word typed that
    // none contains ("L" in a label: before no list); the name chosen follows the word.
    let ctx = egui::Context::default();
    let names = vec![("n".to_string(), "Number of the piece".to_string()), ("count".to_string(), "Number of pieces".to_string())];
    let mut value = "L".to_string();
    let id = egui::Id::unique("label");
    let frame = |events: Vec<egui::Event>, value: &mut String| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 400.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            ui.set_width(200.0);
            let typed = value.clone();
            let (_, pick) = listed(ui, id, &names, &typed, |ui| ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY)));
            if let Some(n) = pick {
                *value = with_name(&typed, &n, true);
            }
        });
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.pos)) } else { None }).collect::<Vec<_>>()
    };
    frame(vec![], &mut value);
    let strip: egui::Rect = ctx.data(|d| d.get_temp(id.with("strip"))).expect("the strip below the field");
    assert!((strip.height() - LIST_STRIP).abs() < 0.5 && strip.width() > 100.0, "{strip:?}");
    assert!(frame(vec![], &mut value).iter().all(|(t, _)| !t.contains("(n)")), "closed until clicked");
    let button = |at: egui::Pos2, pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    let at = strip.center();
    frame(vec![egui::Event::PointerMoved(at)], &mut value);
    frame(vec![button(at, true)], &mut value);
    frame(vec![button(at, false)], &mut value);
    let texts = frame(vec![], &mut value);
    let n = texts.iter().find(|(t, _)| t.contains("(n)")).unwrap_or_else(|| panic!("all names: {texts:?}"));
    assert!(texts.iter().any(|(t, _)| t.contains("(count)")));
    assert!(n.1.y >= strip.bottom() - 1.0, "below the strip");
    let item = n.1 + egui::vec2(10.0, 6.0);
    frame(vec![egui::Event::PointerMoved(item)], &mut value);
    frame(vec![button(item, true)], &mut value);
    frame(vec![button(item, false)], &mut value);
    assert_eq!(value, "L{n}");
    assert!(frame(vec![], &mut value).iter().all(|(t, _)| !t.contains("(count)")), "closed after the choice");
}

#[test]
fn the_list_of_a_field_at_the_bottom_of_the_screen_opens_above_it() {
    // Mouse proof R57.4: under "Wie oft" near the bottom of the window the list ran off the
    // screen. Where the room below is too small it opens above the field, never over it.
    let ctx = egui::Context::default();
    let names: Vec<(String, String)> = (0..6).map(|i| (format!("name{i}"), format!("Name {i}"))).collect();
    let mut value = String::new();
    let id = egui::Id::unique("low");
    let field = std::cell::Cell::new(egui::Rect::NOTHING);
    let frame = |events: Vec<egui::Event>, value: &mut String| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 400.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            ui.add_space(340.0);
            ui.set_width(200.0);
            let typed = value.clone();
            let (r, _) = listed(ui, id, &names, &typed, |ui| ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY)));
            field.set(r.rect);
        });
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.pos)) } else { None }).collect::<Vec<_>>()
    };
    frame(vec![], &mut value);
    let strip: egui::Rect = ctx.data(|d| d.get_temp(id.with("strip"))).unwrap();
    let button = |at: egui::Pos2, pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(vec![egui::Event::PointerMoved(strip.center())], &mut value);
    frame(vec![button(strip.center(), true)], &mut value);
    frame(vec![button(strip.center(), false)], &mut value);
    for _ in 0..2 {
        frame(vec![], &mut value);
    }
    let texts = frame(vec![], &mut value);
    let shown: Vec<_> = texts.iter().filter(|(t, _)| t.contains("(name")).collect();
    assert_eq!(shown.len(), 6, "{texts:?}");
    assert!(shown.iter().all(|(_, p)| p.y < field.get().top() && p.y >= 0.0), "above the field: {shown:?} {:?}", field.get());
}

#[test]
fn a_field_with_its_list_open_shows_no_tooltip_over_the_list() {
    // Mouse proof P17: the tooltip of "Sichtbar wenn" lay over the first names of the list.
    let ctx = egui::Context::default();
    let names = vec![("usb".to_string(), "USB charger".to_string()), ("flush".to_string(), "Flush".to_string())];
    let mut value = "us".to_string();
    let id = egui::Id::unique("keys");
    let hovered = std::cell::Cell::new((false, egui::Rect::NOTHING));
    let frame = |events: Vec<egui::Event>, value: &mut String| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 400.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            ui.set_width(200.0);
            let typed = value.clone();
            let (r, _) = listed(ui, id, &names, &typed, |ui| ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY)));
            hovered.set((r.hovered(), r.rect));
        });
        out.textures_delta.clear();
    };
    frame(vec![], &mut value);
    let on = hovered.get().1.center();
    frame(vec![egui::Event::PointerMoved(on)], &mut value);
    assert!(hovered.get().0, "hovered while no list is open");
    let strip: egui::Rect = ctx.data(|d| d.get_temp(id.with("strip"))).unwrap();
    let button = |at: egui::Pos2, pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(vec![egui::Event::PointerMoved(strip.center())], &mut value);
    frame(vec![button(strip.center(), true)], &mut value);
    frame(vec![button(strip.center(), false)], &mut value);
    frame(vec![egui::Event::PointerMoved(on)], &mut value);
    frame(vec![], &mut value);
    assert!(ctx.data(|d| d.get_temp::<egui::Rect>(id.with("suggested"))).is_some(), "the list is open");
    assert!(!hovered.get().0, "no tooltip while the list is open");
}

#[test]
fn a_name_chosen_after_a_word_none_contains_follows_it() {
    assert_eq!(with_name("L", "n", true), "L{n}");
    // A letter of a label is no start of a name written small, nor a letter inside it.
    assert_eq!(with_name("N", "n", true), "N{n}");
    assert_eq!(with_name("L", "mounting_style", true), "L{mounting_style}");
    // A start or a part of two letters and more gives way to the name.
    assert_eq!(with_name("c", "count", false), "count");
    assert_eq!(with_name("L{", "n", true), "L{n}");
    assert_eq!(with_name("2*co", "count", false), "2*count");
    assert_eq!(with_name("2*", "count", false), "2*count");
    // Drift check after P16: the rule, not lengths – in a text what follows an open `{` gives
    // way, a word before it stays; in a formula the start of a name is completed.
    assert_eq!(with_name("L{mou", "mounting_style", true), "L{mounting_style}");
    assert_eq!(with_name("PE{n}", "count", true), "PE{n}{count}");
    assert_eq!(with_name("cou", "count", true), "cou{count}");
    assert_eq!(with_name("5 * Cou", "count", false), "5 * count");
    assert_eq!(with_name("5 * x", "count", false), "5 * x count");
    // Mouse proof P17: "U" offered "Überspannungsschutz" (it contains "u") and stayed in front.
    assert_eq!(with_name("count* U", "Überspannungsschutz", false), "count* Überspannungsschutz");
    // The list below the field is filtered by the same part.
    assert_eq!((typed_name("L{mou", true), typed_name("cou", true), typed_name("PE{n}", true), typed_name("5 * Cou", false)), ("mou", "", "", "Cou"));
}

#[test]
fn a_name_in_a_part_can_be_emptied_and_a_number_typed_in_its_place() {
    // Review R58.6 (video 2): from `piece` to a number, the letters deleted one by one left the
    // last one ("0p", "5p"); now the part emptied is 0 in the number field, typed on there.
    let ctx = egui::Context::default();
    let names = vec![("piece".to_string(), "One piece".to_string())];
    let spec = Number { decimals: 1, step: 1.0, ..Default::default() };
    let mut part = "piece".to_string();
    let id = egui::Id::unique("emptied");
    let frame = |events: Vec<egui::Event>, part: &mut String| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 400.0))), events, ..Default::default() };
        let mut field = egui::Rect::NOTHING;
        ctx.run_ui(input, |ui| {
            named_part(ui, id, part, &spec, &names, 48.0);
            field = ui.min_rect();
        }).textures_delta.clear();
        field
    };
    let key = |k: egui::Key| egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    let field = frame(vec![], &mut part);
    let at = field.left_center() + egui::vec2(8.0, 0.0);
    let button = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(vec![egui::Event::PointerMoved(at), button(true)], &mut part);
    frame(vec![button(false)], &mut part);
    frame(vec![key(egui::Key::End)], &mut part);
    for _ in 0.."piece".len() {
        frame(vec![key(egui::Key::Backspace)], &mut part);
    }
    frame(vec![], &mut part);
    assert_eq!(part, "0", "no letter left");
    // Typed on in the number field (it has the focus): all of it replaced by 5.
    frame(vec![key(egui::Key::Backspace), egui::Event::Text("5".into())], &mut part);
    frame(vec![egui::Event::PointerMoved(egui::pos2(390.0, 390.0)), key(egui::Key::Tab)], &mut part);
    frame(vec![], &mut part);
    assert_eq!(part, "5");
}

#[test]
fn the_parts_of_a_vector_with_names_share_one_line_and_their_strips_have_no_corners_out() {
    // Review R58.1 (picture 1): x, y and z stepped downwards; the corners of the strip stood out
    // below the rounded corners of the field. Review R60.8: the strip is as wide as the field and
    // lies over its lower edge, so that the rounded corners there are the strip's.
    let ctx = egui::Context::default();
    let names = vec![("piece".to_string(), "One piece".to_string())];
    let spec = Number { decimals: 1, step: 1.0, ..Default::default() };
    let mut parts = vec!["1".to_string(), "piece".to_string(), "3".to_string()];
    let id = egui::Id::unique("vec");
    for _ in 0..3 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0))), ..Default::default() };
        ctx.run_ui(input, |ui| {
            vector_parts(ui, id, &mut parts, &["x", "y", "z"], &spec, &names);
        }).textures_delta.clear();
    }
    let strips: Vec<egui::Rect> = (0..3).map(|k| ctx.data(|d| d.get_temp(id.with(k).with("strip"))).expect("a strip")).collect();
    assert!(strips.iter().all(|r| (r.top() - strips[0].top()).abs() < 0.5), "one line: {strips:?}");
    let radius = ctx.global_style().visuals.widgets.inactive.corner_radius.sw as f32;
    let fields: Vec<f32> = (0..3).map(|k| ctx.data(|d| d.get_temp::<f32>(id.with(k).with("field_width"))).unwrap()).collect();
    for (s, w) in strips.iter().zip(&fields) {
        assert!((s.width() - w).abs() < 0.5, "as wide as the field: {s:?} {w}");
    }
    let fields: Vec<egui::Rect> = (0..3).map(|k| ctx.data(|d| d.get_temp::<egui::Rect>(id.with(k).with("field"))).unwrap()).collect();
    for (s, f) in strips.iter().zip(&fields) {
        assert!(s.top() < f.bottom() - radius / 2.0 && s.top() > f.center().y, "over the lower edge of the field, below its text: {s:?} {f:?}");
    }
}

#[test]
fn the_text_of_a_field_with_names_keeps_clear_of_the_strip() {
    // Review R61.1 ("etwas mehr Platz zwischen Text und Knopf"): the line of the text, with the
    // room of its descenders, ends above the strip over the lower edge of the field (before the
    // strip covered its descenders by 1.5 points).
    let ctx = egui::Context::default();
    let names = vec![("n".to_string(), "Number of the piece".to_string())];
    let id = egui::Id::unique("gap");
    let mut value = "L".to_string();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        listed(ui, id, &names, "", |ui| ui.add(egui::TextEdit::singleline(&mut value).desired_width(200.0)));
    });
    out.textures_delta.clear();
    let text = out.shapes.iter().find_map(|s| if let egui::Shape::Text(t) = &s.shape { (t.galley.text() == "L").then(|| egui::Rect::from_min_size(t.pos, t.galley.size())) } else { None }).expect("the text");
    let strip: egui::Rect = ctx.data(|d| d.get_temp(id.with("strip"))).unwrap();
    assert!(strip.top() - text.bottom() >= 1.0, "{text:?} {strip:?}");
}

#[test]
fn the_special_menus_are_fields_of_the_one_set_a_choice_with_tips_and_several_values() {
    // B9.1 (P25): the menus of the symbol editor are fields of the one set: a choice whose values
    // say what they mean keeps one line with a long title (where its row is narrow it ends in
    // "…"), a field of several values changes only when one is ticked.
    let list: Vec<(u8, String, String)> = vec![(1, "A very long title that does not fit into the field at all".into(), "its tip".into()), (2, "Two".into(), String::new())];
    let ctx = egui::Context::default();
    let mut field = egui::Rect::NOTHING;
    let narrow = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(140.0, 400.0))), ..Default::default() };
    ctx.run_ui(narrow, |ui| {
        let mut v = 1u8;
        let r = choice_tipped(ui, "tipped", &mut v, &list, 80.0);
        assert!(!r.changed());
        field = r.rect;
    })
    .textures_delta
    .clear();
    assert!(field.width() <= 140.0 && field.height() < 2.0 * 16.0, "one line in its row: {field:?}");
    let mut chosen = vec![2u8];
    ctx.run_ui(egui::RawInput::default(), |ui| assert!(!several(ui, "several", &mut chosen, &[(1u8, "One".into()), (2, "Two".into())], ("none", "Two"), 80.0))).textures_delta.clear();
    assert_eq!(chosen, [2]);
}

#[test]
fn a_formula_typed_into_an_empty_part_is_not_cut_at_its_first_number() {
    // B5.4 (P25, found with the mouse): "Moved out by" without a value is a text field; "1" of
    // "1.5*2" read as a number made it the number field, which took the focus away, so the rest
    // of the keys was lost and the value stayed 1.
    let ctx = egui::Context::default();
    let names = vec![("count".to_string(), "Number of pieces".to_string())];
    let spec = Number { decimals: 1, step: 1.0, ..Default::default() };
    let mut part = String::new();
    let id = egui::Id::unique("raise");
    let frame = |events: Vec<egui::Event>, part: &mut String| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 400.0))), events, ..Default::default() };
        let mut field = egui::Rect::NOTHING;
        ctx.run_ui(input, |ui| {
            named_part(ui, id, part, &spec, &names, 48.0);
            field = ui.min_rect();
        }).textures_delta.clear();
        field
    };
    let field = frame(vec![], &mut part);
    let at = field.left_center() + egui::vec2(8.0, 0.0);
    let button = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(vec![egui::Event::PointerMoved(at), button(true)], &mut part);
    frame(vec![button(false)], &mut part);
    for key in ["1", ".", "5", "*", "2"] {
        frame(vec![egui::Event::Text(key.into())], &mut part);
        frame(vec![], &mut part);
    }
    assert_eq!(part, "1.5*2");
}

#[test]
fn a_choice_never_reaches_beyond_its_column() {
    // R63.3: on a narrow card the choice "Flow alignment" ran beyond the right edge and was cut.
    let list: Vec<(u8, String)> = vec![(0, "Start".into()), (1, "Centre".into()), (2, "End".into())];
    for width in [150.0, 230.0, 260.0, 600.0] {
        let at = rows(width, |ui| {
            row(ui, "Flow alignment", "", |ui| {
                let mut v = 0u8;
                choice(ui, "align", &mut v, &list);
            });
        });
        assert!(at.iter().all(|r| r.right() <= width + 0.5), "{width}: {at:?}");
    }
}

#[test]
fn a_label_over_its_field_wraps_instead_of_being_cut() {
    // R63.3: on a narrow card "Blockausrichtung" was cut to "Blockaus…".
    let narrow = rows(80.0, |ui| {
        row(ui, "Blockausrichtung der Zeilen", "", |ui| ui.label("x"));
    });
    let wide = rows(500.0, |ui| {
        row(ui, "Blockausrichtung der Zeilen", "", |ui| ui.label("x"));
    });
    assert!(narrow[0].height() > wide[0].height() + 10.0, "the label takes more lines: {narrow:?} {wide:?}");
    assert!(narrow.iter().all(|r| r.right() <= 80.5), "{narrow:?}");
}
