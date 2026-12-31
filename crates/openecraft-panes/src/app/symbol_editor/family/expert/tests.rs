use super::*;

fn socket() -> (Project, String) {
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", false).unwrap();
    (prj, k)
}

#[test]
fn the_parameters_are_variables_of_their_kind() {
    // Review R49 (Mock R48-1): name, kind and values, default.
    let (prj, k) = socket();
    let vars = variables(&prj, &k);
    let protection = vars.iter().find(|v| v.name == "Degree of protection").unwrap();
    assert_eq!(protection.kind, VarKind::Choice { at_most: true });
    assert_eq!(protection.values.len(), 2);
    let usb = vars.iter().find(|v| v.name == "USB charger").unwrap();
    assert_eq!(usb.kind, VarKind::Flag);
    assert!(matches!(vars.iter().find(|v| v.key == "count").unwrap().kind, VarKind::Number { min: 1, max: 4 }));
    assert!(var_of(&vars, "anzahl").is_some(), "a word of the number names the number");
    assert_eq!(compares(&usb.kind), vec![Compare::Is]);
    assert!(compares(&protection.kind).contains(&Compare::Set));
    assert!(!compares(&VarKind::Choice { at_most: false }).contains(&Compare::Set));
}

#[test]
fn a_condition_is_made_of_blocks_and_written_again() {
    // Review R49 (Mock R48-3): the conditions as building blocks, "or" inside "and" a group.
    let (prj, k) = socket();
    let vars = variables(&prj, &k);
    let when = "{Mounting style} = \"Surface-mounted\" and ({USB charger} or count >= 2)";
    let (all, lines) = blocks_of(&vars, when).unwrap();
    assert!(all);
    assert_eq!(lines.len(), 2);
    assert!(matches!(&lines[1], Line::Group(false, bs) if bs.len() == 2));
    let d = Draft { target: Target::Body(0), index: None, field: pr::COLOR.into(), all, lines, when: String::new(), value: String::new(), title: String::new(), text: false };
    let written = d.written(&vars);
    assert_eq!(blocks_of(&vars, &written).map(|(a, l)| (a, l.len())), Some((true, 2)));
    let mut values = fr::domain(&prj, &k);
    values.insert("Mounting style=Surface-mounted".into(), 1.0);
    values.insert("Mounting style=Flush-mounted".into(), 0.0);
    values.insert("USB charger".into(), 1.0);
    assert!(expr::holds(&written, &values), "{written}");
    // One of the values, none of them, set, not set.
    let b = Block { var: "Degree of protection".into(), cmp: Compare::OneOf, values: vec!["IP44 with hinged lid".into(), "IP55 with hinged lid".into()], number: String::new() };
    let text = block_text(&vars, &b).unwrap();
    assert_eq!(blocks_of(&vars, &text).unwrap().1, vec![Line::One(b.clone())]);
    let none = Block { cmp: Compare::NoneOf, ..b.clone() };
    assert_eq!(blocks_of(&vars, &block_text(&vars, &none).unwrap()).unwrap().1, vec![Line::One(none)]);
    let set = Block { cmp: Compare::Set, values: Vec::new(), ..b };
    assert_eq!(blocks_of(&vars, &block_text(&vars, &set).unwrap()).unwrap().1, vec![Line::One(set)]);
    // What the blocks cannot say is edited as an expression only.
    assert!(blocks_of(&vars, "count * 2 > 3").is_none());
}

#[test]
fn groups_nest_as_deep_as_the_brackets_and_are_written_as_in_c() {
    // Review R50.5, R50.8: and / or nested freely, written with &&, || and !.
    let (prj, k) = socket();
    let vars = variables(&prj, &k);
    let when = "{Mounting style} = \"Surface-mounted\" && ({USB charger} || (count >= 2 && !{Surge protection}))";
    let (all, lines) = blocks_of(&vars, when).unwrap();
    assert!(all);
    let Line::Group(false, inner) = &lines[1] else { panic!("{lines:?}") };
    assert!(matches!(&inner[1], Line::Group(true, deep) if deep.len() == 2), "{inner:?}");
    let d = Draft { target: Target::Body(0), index: None, field: pr::COLOR.into(), all, lines: lines.clone(), when: String::new(), value: String::new(), title: String::new(), text: false };
    let written = d.written(&vars);
    assert!(written.contains("&&") && written.contains("||") && written.contains('!'), "{written}");
    assert!(!written.contains(" and ") && !written.contains(" or "), "{written}");
    assert_eq!(blocks_of(&vars, &written), Some((true, lines)));
    // The words are still read.
    assert!(blocks_of(&vars, "{USB charger} and not {Surge protection}").is_some());
}

#[test]
fn a_condition_reads_as_a_sentence() {
    let (prj, k) = socket();
    let vars = variables(&prj, &k);
    assert_eq!(condition_words(&vars, ""), tr("always"));
    let s = condition_words(&vars, "not {USB charger}");
    assert!(s.contains("USB charger") && s.contains(tr("No")), "{s}");
    let s = condition_words(&vars, "{Degree of protection}");
    assert!(s.contains(tr("is set")), "{s}");
    // Found in P14: the names and values of a built-in family in the language shown.
    let s = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || condition_words(&variables(&prj, &k), "{Degree of protection} == \"IP55 with hinged lid\""));
    assert!(s.contains("Schutzart") && s.contains("IP55 mit Klappdeckel") && !s.contains("hinged"), "{s}");
}

#[test]
fn the_most_exact_rule_applies_and_visible_has_a_base_value() {
    // F-R48.1: the most exact rule that holds wins, of two as exact the upper one.
    let (prj, k) = socket();
    let domain = fr::domain(&prj, &k);
    let rules = vec![Rule::new(pr::COLOR, "{USB charger}", "#111111"), Rule::new(pr::COLOR, "{USB charger} and {Surge protection}", "#222222"), Rule::new(pr::VISIBLE, "", "nein"), Rule::new(pr::VISIBLE, "{USB charger}", "ja")];
    let mut v = domain.clone();
    v.insert("USB charger".into(), 1.0);
    assert_eq!(effect(&rules, pr::COLOR, &v, &domain), Some(0));
    v.insert("Surge protection".into(), 1.0);
    assert_eq!(effect(&rules, pr::COLOR, &v, &domain), Some(1));
    // The rule without a condition on visible is its base value, not a rule of the list.
    assert_eq!(effect(&rules, pr::VISIBLE, &v, &domain), Some(3));
    let shown = with_visible_base(&rules, "ja");
    assert!(!shown.iter().any(|r| r.field == pr::VISIBLE && r.when.is_empty()));
    assert_eq!(with_visible_base(&shown, "nein")[0], Rule::new(pr::VISIBLE, "", "nein"));
}

#[test]
fn the_one_rule_on_visible_is_turned_round() {
    // Mock R48-4: "base value No, when USB → Yes" is "base value Yes, when not USB → No".
    let rules = vec![Rule::new(pr::VISIBLE, "", "nein"), Rule::new(pr::VISIBLE, "{USB charger}", "ja")];
    let turned = turned(&rules).unwrap();
    assert!(!turned.iter().any(|r| r.field == pr::VISIBLE && r.when.trim().is_empty()), "base value yes: no rule for it");
    let r = turned.iter().find(|r| r.field == pr::VISIBLE).unwrap();
    assert_eq!(r.value, "nein");
    let mut v = Values::new();
    for usb in [0.0, 1.0] {
        v.insert("USB charger".into(), usb);
        let before = expr::holds(&rules[1].when, &v);
        assert_eq!(expr::holds(&r.when, &v), !before);
    }
    assert_eq!(super::turned(&turned).map(|t| t.len()), Some(2), "and back");
    assert!(super::turned(&[]).is_none());
}

#[test]
fn values_are_shown_by_the_kind_of_their_setting() {
    // Review R51.1, R51.10: a colour is shown as its swatch and written as #rrggbb.
    assert_eq!(colour_name([118, 120, 121]), "#767879");
    assert_eq!(value_text(Kind::Colour, "#f5f5f5"), "#f5f5f5");
    assert_eq!(value_text(Kind::Triple(["x", "y", "z"]), ";;8"), "z 8");
    assert_eq!(value_text(Kind::Pair, "; -11"), "y −11");
    assert_eq!(value_text(Kind::Flag, "nein"), tr("No"));
    assert_eq!(first_value(Kind::Flag, "ja"), "nein");
    assert!(settings_of(&Target::Body(0), true).iter().any(|s| s.field == pr::REPEAT));
    // Review R50.7: every setting of a body a line with "when", also how it repeats.
    let all: Vec<&str> = settings_of(&Target::Body(0), false).iter().map(|s| s.field).collect();
    assert_eq!(all, [pr::VISIBLE, pr::JOIN, pr::UNCUT, pr::COLOR, pr::SIZE, pr::AXIS, pr::AT, pr::RAISE, pr::MODE, pr::REPEAT, pr::STEP]);
    assert_eq!(value_text(Kind::Choice(modes_of(&Target::Body(0))), "per_piece"), tr("Per piece"));
    assert_eq!(settings_of(&Target::Group("g".into()), false).len(), 1);
}

#[test]
fn rules_are_put_in_a_new_order_and_shown_in_the_overview() {
    // Review R49: dragging puts all rules of a target at once; the overview lists them.
    let (mut prj, k) = socket();
    let mut se = SymbolEditor { doc: Doc::Family(k.clone()), ..Default::default() };
    let t = Target::Body(2);
    let a = Rule::new(pr::COLOR, "{USB charger}", "#787878");
    let b = Rule::new(pr::COLOR, "{Surge protection}", "#a5a5a5");
    apply(&mut prj, &mut se, Edit::Rules(t.clone(), vec![a.clone(), b.clone()])).unwrap();
    // S10: what a value changed of the body before is a rule after them.
    let now = fr::of(&prj, &k, &t);
    assert_eq!(now[..2], [a.clone(), b.clone()]);
    let mut turned = vec![b, a];
    turned.extend(now[2..].iter().cloned());
    apply(&mut prj, &mut se, Edit::Rules(t.clone(), turned.clone())).unwrap();
    assert_eq!(fr::of(&prj, &k, &t), turned);
    assert!(apply(&mut prj, &mut se, Edit::Rules(t.clone(), vec![Rule::new(pr::COLOR, "(", "#000000")])).is_err());
    assert_eq!(rule_count(&prj, &k, &t), turned.len());
    let lines = overview_lines(&prj, &k);
    let frame: Vec<&OverviewLine> = lines.iter().filter(|l| l.target == t).collect();
    assert_eq!(frame.len(), turned.len() + 1, "the rules and otherwise");
    assert!(frame[turned.len()].when.is_none());
    // The base value of the colour is set where the body is.
    let mut edits = Vec::new();
    set_base(&prj, &k, &t, pr::COLOR, "#ff0000", &mut edits);
    for e in edits {
        apply(&mut prj, &mut se, e).unwrap();
    }
    assert_eq!(families::bodies_of(&prj, &k)[2].color, [255, 0, 0]);
    assert_eq!(base_value(&prj, &k, &t, pr::COLOR, None), "#ff0000");
}

#[test]
fn a_body_hidden_by_its_rules_is_grey_and_rules_without_a_layer_are_named() {
    let (mut prj, k) = socket();
    let mut se = SymbolEditor { doc: Doc::Family(k.clone()), ..Default::default() };
    let t = Target::Body(2);
    apply(&mut prj, &mut se, Edit::Rules(t.clone(), vec![Rule::new(pr::VISIBLE, "{USB charger} and {Surge protection}", "nein")])).unwrap();
    let mut v = fr::domain(&prj, &k);
    assert!(seen_with(&prj, &k, &t, &v));
    v.insert("USB charger".into(), 1.0);
    v.insert("Surge protection".into(), 1.0);
    assert!(!seen_with(&prj, &k, &t, &v));
}

#[test]
fn the_levels_are_supersets_up_without_a_question_down_read_only() {
    // Review R50.2: switched up the layers are rules at once, switched down they stay rules
    // (seen read only), nothing is asked.
    let (mut prj, k) = socket();
    let mut se = SymbolEditor { doc: Doc::Family(k.clone()), level: Level::Advanced, ..Default::default() };
    // S10 and B25: the built-in families are stored with rules; Advanced shows them as layers.
    let shown = |prj: &Project| crate::app::symbol_editor::family::bodies::layered(prj, &k).iter().filter(|b| !b.when.is_empty() || !b.changes.is_empty()).count();
    let layered = shown(&prj);
    assert!(layered > 0);
    let bodies = families::bodies_of(&prj, &k);
    apply(&mut prj, &mut se, Edit::Level(Level::Expert)).unwrap();
    assert_eq!(se.level, Level::Expert);
    // The level changes only the level: the bodies stay as stored, as rules.
    assert_eq!(families::bodies_of(&prj, &k), bodies);
    assert!(fr::from_layers(&prj, &k).is_empty(), "no layers in the stored form");
    let rules: usize = fr::targets(&prj, &k).iter().map(|(t, _)| rule_count(&prj, &k, t)).sum();
    assert!(rules >= layered, "{rules} rules for {layered} layers");
    apply(&mut prj, &mut se, Edit::Level(Level::Advanced)).unwrap();
    assert_eq!(se.level, Level::Advanced);
    // Review R51.17–R51.19: down the rules of one value are layers again.
    assert_eq!(shown(&prj), layered, "the layers are back");
    assert!(without_layer(&prj, &k).is_empty(), "the socket has no rule without a layer");
}

#[test]
fn once_per_piece_set_in_expert_repeats_the_point_in_the_schematic() {
    // Review R50.3: the base value of Once per piece moves the point to the layer per piece;
    // B6.1: set as the way it follows the number, through the values as at the other levels.
    use openecraft_core::families::drawings::{self, Drawing};
    let (mut prj, k) = socket();
    // The copy draws with the schematic of its base until it is set (as in the editor).
    let mut se = SymbolEditor { doc: Doc::Family(k.clone()), level: Level::Expert, ..Default::default() };
    let mut edits = Vec::new();
    set_base(&prj, &k, &Target::Connection(0), pr::MODE, "per_piece", &mut edits);
    assert!(!edits.is_empty());
    for e in edits {
        apply(&mut prj, &mut se, e).unwrap();
    }
    let sym = drawings::drawing_of(&prj, &k, Drawing::Schematic);
    let u = drawings::stored(&prj, &sym).unwrap();
    let name = families::connections_of(&prj, &k)[0].name.clone();
    let points = |n: &str| u.pins.iter().map(|x| x.label.clone()).chain(openecraft_core::symbols::layers::pins(&u.layers, n, &[]).iter().map(|x| x.label.clone())).filter(|l| l.starts_with(&name)).count();
    assert_eq!(points("3"), 3, "a point per piece");
    assert_eq!(points("1"), 1);
}

#[test]
fn each_join_switches_on_its_own_and_brackets_come_and_go() {
    // Review R51.7: and / or per join in the click form, brackets put and taken away.
    let (prj, k) = socket();
    let vars = variables(&prj, &k);
    let (mut all, mut lines) = blocks_of(&vars, "{USB charger} && {Surge protection} && count >= 2").unwrap();
    switch_join(&mut all, &mut lines, 2);
    let written = lines_text(&vars, all, &lines, false).unwrap();
    assert_eq!(written, "{USB charger} && ({Surge protection} || count >= 2)");
    unwrap_group(&mut lines, 1);
    assert_eq!(lines.len(), 3);
    let (mut all, mut lines) = blocks_of(&vars, "{USB charger} && count >= 2").unwrap();
    switch_join(&mut all, &mut lines, 1);
    assert_eq!(lines_text(&vars, all, &lines, false).unwrap(), "{USB charger} || count >= 2");
}

#[test]
fn conditions_are_shown_and_written_in_ascii_with_count() {
    // Reviews R51.6, R51.8: <=, >=, != as one writes them; the number is `count`.
    let (prj, k) = socket();
    let vars = variables(&prj, &k);
    let b = Block { var: vars.iter().find(|v| v.key == "count").unwrap().name.clone(), cmp: Compare::AtMost, values: Vec::new(), number: "2".into() };
    assert_eq!(block_text(&vars, &b).unwrap(), "count <= 2");
    assert_eq!(Compare::IsNot.short(), "!=");
    assert!(condition_words(&vars, "count >= 2").contains(">="));
    assert!(!condition_words(&vars, "count != 2").contains('≠'));
    // The names a value may use instead of a number (review R51.9).
    let names: Vec<String> = value_names(&vars, &Target::Body(0), pr::STEP).into_iter().map(|(n, _)| n).collect();
    assert!(["count", "width", "piece"].iter().all(|n| names.iter().any(|x| x == n)), "{names:?}");
    assert!(!value_names(&vars, &Target::Connection(0), pr::AT).iter().any(|(n, _)| n == "width"));
}

#[test]
fn equal_is_written_with_two_signs_and_one_is_still_read() {
    // Review R52.1: `==` as in C; a condition with `=` stays readable.
    let (prj, k) = socket();
    let vars = variables(&prj, &k);
    let b = Block { var: vars.iter().find(|v| v.key == "count").unwrap().name.clone(), cmp: Compare::Is, values: Vec::new(), number: "2".into() };
    assert_eq!(block_text(&vars, &b).unwrap(), "count == 2");
    assert_eq!(blocks_of(&vars, "count = 2").unwrap().1, vec![Line::One(b.clone())]);
    assert_eq!(blocks_of(&vars, "count == 2").unwrap().1, vec![Line::One(b)]);
}

#[test]
fn a_negated_group_of_the_text_can_be_clicked() {
    // Review R52.2 (picture 118): `!( … )` is a group that must not hold.
    let (prj, k) = socket();
    let vars = variables(&prj, &k);
    let when = "!({Degree of protection} == \"IP44 with hinged lid\") && !({USB charger} || count > 1)";
    let (all, lines) = blocks_of(&vars, when).expect("clickable");
    assert!(all);
    assert!(matches!(&lines[0], Line::Not(_, one) if one.len() == 1), "{lines:?}");
    assert!(matches!(&lines[1], Line::Not(false, two) if two.len() == 2), "{lines:?}");
    let d = Draft { target: Target::Body(0), index: None, field: pr::COLOR.into(), all, lines: lines.clone(), when: String::new(), value: String::new(), title: String::new(), text: false };
    let written = d.written(&vars);
    assert_eq!(blocks_of(&vars, &written), Some((true, lines)), "{written}");
    let mut values = fr::domain(&prj, &k);
    values.insert("USB charger".into(), 0.0);
    assert!(expr::holds(&written, &values), "{written}");
    values.insert("USB charger".into(), 1.0);
    assert!(!expr::holds(&written, &values), "{written}");
}

/// The texts drawn by `add` with their left edge, in a pane 700 points wide.
fn texts_at(add: impl FnMut(&mut egui::Ui)) -> Vec<(String, f32)> {
    let ctx = egui::Context::default();
    let mut add = add;
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 900.0))), ..Default::default() }, |ui| add(ui));
    out.textures_delta.clear();
    out.shapes.iter().filter_map(|c| match &c.shape {
        egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos.x)),
        _ => None,
    }).collect()
}

#[test]
fn the_window_of_expert_draws_the_rows_of_the_field_set_with_the_names_of_the_other_levels() {
    // Seen in the photos of the body window (part 11): in Expert the column of the labels was
    // narrower (German labels cut), "Place" instead of "Position", W/H/D instead of x/y/z,
    // numbers with a point in German, fields of different widths.
    let (prj, k) = socket();
    let t = Target::Body(0);
    let values = bodies::values_for(&prj, &k, "", &[]);
    for lang in [openecraft_i18n::Lang::En, openecraft_i18n::Lang::De] {
        openecraft_i18n::with_lang(lang, || {
            let texts = texts_at(|ui| {
                let mut st = ExpertState::default();
                let mut edits = Vec::new();
                properties(ui, &prj, &k, &t, ("", ""), &values, None, &[], &mut st, &mut edits);
            });
            let at = |s: &str| texts.iter().find(|(x, _)| x == s).map(|(_, x)| *x);
            let position = tr("Position (mm)");
            assert!(at(position).is_some(), "{lang:?}: {texts:?}");
            assert!(at(tr("Place (mm)")).is_none() && at("W").is_none(), "{lang:?}: {texts:?}");
            // The fields start after the column of the labels, as at the other levels.
            let first_axis = texts.iter().filter(|(s, _)| s == "x").map(|(_, x)| *x).fold(f32::MAX, f32::min);
            assert!(first_axis >= openecraft_ui::fields::LABEL_WIDTH, "{lang:?}: {first_axis}");
            assert!(texts.iter().all(|(s, _)| !s.ends_with(".0")), "{lang:?}: numbers as the language writes them, {texts:?}");
        });
    }
}

#[test]
fn every_setting_of_expert_the_description_has_is_named_as_there() {
    let schema = openecraft_core::families::schema::Schema::builtin();
    for t in [Target::Body(0), Target::Connection(0), Target::Zero, Target::Group("g".into())] {
        for s in settings_of(&t, true) {
            if let Some(p) = described(&t, s.field) {
                // A property kept per view is named by the view at every level (review R57.3).
                let per_view = openecraft_core::families::values::stored_key(&t, s.field, "model") != openecraft_core::families::values::stored_key(&t, s.field, "schematic");
                assert_eq!(s.title, if per_view { tr(super::super::props_ui::VIEW_ROWS[0].1) } else { tr(p.title) }, "{t:?} {}", s.field);
                assert!(schema.prop(t.kind(), s.field).is_some());
            }
        }
    }
    assert_eq!(settings_of(&Target::Body(0), false).iter().find(|s| s.field == pr::AT).map(|s| s.title.clone()), Some(tr("Position (mm)").to_string()));
}

#[test]
fn a_number_of_a_value_is_written_as_the_language_writes_it() {
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        assert_eq!(number_text("2.5"), "2,5");
        assert_eq!(number_text("-11"), "−11");
        assert_eq!(value_text(Kind::Triple(["x", "y", "z"]), "80; 2.4; width"), "x 80 y 2,4 z width");
    });
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || assert_eq!(number_text("80.0"), "80"));
}

#[test]
fn a_plain_number_of_expert_is_the_number_field_of_the_description() {
    // Seen in the photos of block 2c: in Expert the cross-section of a connection was a text
    // „2.5“ and the terminals an empty text, at the other levels number fields „2,5“ and „1“.
    let (prj, k) = socket();
    let t = Target::Connection(0);
    let values = bodies::values_for(&prj, &k, "", &[]);
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        let texts = texts_at(|ui| {
            let mut st = ExpertState::default();
            properties(ui, &prj, &k, &t, ("", ""), &values, None, &[], &mut st, &mut Vec::new());
        });
        assert!(texts.iter().all(|(s, _)| s != "2.5"), "{texts:?}");
        assert!(texts.iter().any(|(s, _)| s == "1"), "terminals not set yet show the least they may be: {texts:?}");
    });
}

#[test]
fn a_key_compared_with_zero_is_read_as_the_name_of_its_value() {
    // B23, seen in Expert (part 12): a rule taken over from the base socket showed
    // `ip55 != 0`; it is the value IP55 chosen, said by its name in the language shown.
    let (prj, k) = socket();
    let vars = condition_vars(&prj, &k);
    let ip55 = vars.iter().find_map(|v| v.keys.iter().position(|x| x == "ip55").map(|i| v.values[i].clone())).or_else(|| vars.iter().find(|v| v.key == "ip55").map(|v| v.shown.clone()));
    let Some(_) = ip55 else { panic!("ip55 is a value of the socket or of a family on it: {:?}", vars.iter().map(|v| &v.key).collect::<Vec<_>>()) };
    for lang in [openecraft_i18n::Lang::En, openecraft_i18n::Lang::De] {
        openecraft_i18n::with_lang(lang, || {
            for w in ["ip55 != 0", "ip55 == 0", "ip55"] {
                let t = condition_words(&vars, w);
                assert!(!t.contains("ip55") && !t.contains(" 0"), "{lang:?} {w}: {t}");
            }
            assert_ne!(condition_words(&vars, "ip55 != 0"), condition_words(&vars, "ip55 == 0"));
        });
    }
}

#[test]
fn a_rule_on_a_constant_can_be_clicked() {
    // R53.1, seen in test version 1: `! (pin)` at the earth clip of a socket built on the
    // built-in one stayed text; the earth pin is a parameter of the building blocks too.
    let (prj, k) = socket();
    let vars = condition_vars(&prj, &k);
    let pin = vars.iter().find(|v| v.key == "pin").expect("the earth pin is a variable");
    assert_eq!((&pin.kind, pin.name.as_str()), (&VarKind::Flag, "pin"));
    for w in ["! (pin)", "!(pin)", "pin"] {
        assert!(blocks_of(&vars, w).is_some(), "{w}");
    }
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        let t = condition_words(&condition_vars(&prj, &k), "! (pin)");
        assert!(t.contains("Erdstift") && !t.contains("(pin)"), "{t}");
    });
}

#[test]
fn a_rule_clicked_again_with_the_same_meaning_is_no_change() {
    // Seen in test version 1: `! (pin)` came back from the click form as `!pin`, and the window
    // said "not applied yet"; the same meaning is the same rule (one rule for every setting).
    let mine = vec![(0, Rule::new(pr::VISIBLE, "! (pin)", "nein"))];
    let d = Draft { target: Target::Body(0), index: Some(0), field: pr::VISIBLE.into(), all: true, lines: Vec::new(), when: "!pin".into(), value: "nein".into(), title: String::new(), text: false };
    assert!(!draft_changed(&mine, &d));
    assert!(draft_changed(&mine, &Draft { when: "pin".into(), ..d.clone() }));
    assert!(draft_changed(&mine, &Draft { value: "ja".into(), ..d.clone() }));
    assert!(draft_changed(&mine, &Draft { index: None, ..d }));
}

#[test]
fn a_connection_repeats_in_expert_with_the_rows_of_a_body() {
    // B6.1 (review R53.6): no box "Once per piece" and no "Step 3D" of its own: the block
    // Repeat of the description, with the keys of its choice.
    let (prj, k) = socket();
    let t = Target::Connection(0);
    let fields: Vec<&str> = settings_of(&t, true).iter().map(|s| s.field).collect();
    assert!(fields.contains(&pr::MODE) && fields.contains(&pr::REPEAT) && fields.contains(&pr::STEP), "{fields:?}");
    assert!(!fields.contains(&pr::PER_PIECE), "{fields:?}");
    let schema = openecraft_core::families::schema::Schema::builtin();
    let Some(openecraft_core::families::schema::ValueType::Choice(list)) = schema.prop(t.kind(), pr::MODE).map(|p| p.value) else { panic!("a choice") };
    assert_eq!(modes_of(&t).iter().map(|(k, _)| *k).collect::<Vec<_>>(), list.iter().map(|(k, _)| *k).collect::<Vec<_>>());
    assert_eq!(base_value(&prj, &k, &t, pr::MODE, None), "once");
    // A step with an empty part keeps that part of the step of now.
    assert_eq!(families::values::overlay("80; 0; 0", "; -20; "), "80; -20; 0");
    let before = base_value(&prj, &k, &t, pr::STEP, None);
    let mut edits = Vec::new();
    set_base(&prj, &k, &t, pr::STEP, "; -20; ", &mut edits);
    assert!(matches!(&edits[..], [Edit::Property(_, f, _, _)] if f == pr::STEP), "one change of the step, the one way");
    let mut se = SymbolEditor { doc: Doc::Family(k.clone()), ..Default::default() };
    let mut prj = prj;
    for e in edits {
        apply(&mut prj, &mut se, e).unwrap();
    }
    assert_eq!(base_value(&prj, &k, &t, pr::STEP, None), families::values::overlay(&before, "; -20; "));
}

#[test]
fn the_body_window_of_expert_draws_the_rows_of_the_description() {
    // B1, B10 (rest of P5): no list of its own – the rows of the description in its order, a
    // cylinder with radius and length instead of a size, the group a row of its own below the
    // name (no choice above), and "when" only at the rows with rules.
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", false).unwrap();
    let mut list = families::bodies_of(&prj, &k).to_vec();
    list[0].shape = openecraft_parts::bodies::Shape::Cylinder { r: 5.0, len: 10.0, axis: 2 };
    families::set_bodies(&mut prj, &k, list).unwrap();
    let t = Target::Body(0);
    let values = bodies::values_for(&prj, &k, "", &[]);
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || {
        let texts = texts_at(|ui| {
            let mut st = ExpertState::default();
            let mut edits = Vec::new();
            properties(ui, &prj, &k, &t, ("", ""), &values, None, &[], &mut st, &mut edits);
        });
        let row = |s: &str| texts.iter().position(|(x, _)| x == s);
        for title in ["Name", "Group", "Radius", "Length", "Position (mm)", "Axis"] {
            assert!(row(title).is_some(), "{title}: {texts:?}");
        }
        assert!(row("Size (mm)").is_none(), "{texts:?}");
        assert!(row("Name") < row("Group") && row("Group") < row("Radius") && row("Radius") < row("Position (mm)"), "{texts:?}");
        // Review R61.5: the mark of the rules beside the field is a small sign, no word "when".
        let whens = texts.iter().filter(|(x, _)| x == tr("when")).count();
        assert_eq!(whens, 0, "{texts:?}");
    });
}

#[test]
fn the_parameters_of_expert_stay_inside_a_narrow_pane() {
    // Review R55.15 (photo 6): in a narrow pane the note of the base form and the columns of
    // the table were cut at the right; texts wrap in the width of their pane.
    let (prj, k) = socket();
    let ctx = egui::Context::default();
    for w in [220.0_f32, 260.0, 320.0] {
        let mut right = 0.0_f32;
        for _ in 0..3 {
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 900.0))), ..Default::default() }, |ui| {
                ui.allocate_ui(egui::vec2(w, 900.0), |ui| {
                    ui.set_max_width(w);
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        let mut se = SymbolEditor::default();
                        parameter_table(ui, &prj, &k, &mut se);
                        base_form_note(ui);
                    });
                });
            });
            out.textures_delta.clear();
            right = out.shapes.iter().filter_map(|c| match &c.shape {
                egui::Shape::Text(t) if c.clip_rect.max.x > w + 1.0 || t.pos.x + t.galley.size().x > w + 1.0 => Some(t.pos.x + t.galley.size().x.min(c.clip_rect.max.x - t.pos.x)),
                _ => None,
            }).fold(0.0, f32::max);
        }
        assert!(right <= w + 1.0, "a text reaches {right} in a pane of {w}");
    }
}

#[test]
fn the_rules_of_a_built_in_family_hold_in_every_language() {
    // Found in P14: in German the parameters of the built-in socket outlet are named in German,
    // its rules with the English names: no rule held ("never true"), none was counted.
    let prj = Project::default();
    let k = "socket.schuko".to_string();
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        let lines = overview_lines(&prj, &k);
        assert!(lines.iter().any(|l| l.when.is_some()), "{lines:?}");
        assert!(lines.iter().all(|l| l.hint.is_none()), "{lines:?}");
        let vars = variables(&prj, &k);
        let degree = vars.iter().find(|v| v.shown == "Schutzart").expect("Schutzart");
        assert!(used_in(&prj, &k, degree) > 0);
    });
}

#[test]
fn a_condition_written_as_text_has_the_names_and_values_of_the_language_shown() {
    // Review R57.5 (test version 3): the rule window showed `{Degree of protection} == "IP55 with
    // hinged lid"` in German. Written and read in the language shown, kept as stored.
    let (prj, k) = socket();
    let stored = "{Degree of protection} == \"IP55 with hinged lid\" && count > 1";
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        let vars = condition_vars(&prj, &k);
        let shown = shown_condition(&vars, stored);
        assert_eq!(shown, "Schutzart == \"IP55 mit Klappdeckel\" && count > 1");
        assert_eq!(stored_condition(&vars, &shown), stored);
        // Typed in German: stored in the words of the family.
        assert_eq!(stored_condition(&vars, "{USB-Ladegerät} || schutzart == \"IP55 mit Klappdeckel\""), "{USB charger} || {Degree of protection} == \"IP55 with hinged lid\"");
    });
    // TV7 d: the line "as text" under the building blocks in the language shown too.
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        let vars = condition_vars(&prj, &k);
        assert_eq!(as_text(&vars, stored), "Schutzart == \"IP55 mit Klappdeckel\" && count > 1");
        assert_eq!(as_text(&vars, " "), "immer");
    });
    // In English as it is.
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || assert_eq!(shown_condition(&condition_vars(&prj, &k), stored), stored));
    // The built-in family itself, unchanged, as the editor opens it.
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        let vars = condition_vars(&Project::default(), "socket.schuko");
        assert_eq!(shown_condition(&vars, stored), "Schutzart == \"IP55 mit Klappdeckel\" && count > 1");
    });
}

#[test]
fn the_help_beside_a_rule_fits_its_column_in_every_language() {
    // Mouse proof R57.1: in German the tables of the help ran out of the rule window, its
    // buttons were cut off.
    for lang in [openecraft_i18n::Lang::En, openecraft_i18n::Lang::De, openecraft_i18n::Lang::Fr, openecraft_i18n::Lang::Es] {
        openecraft_i18n::with_lang(lang, || {
            let ctx = egui::Context::default();
            let mut wide = 0.0;
            // A grid lays out with the widths of the frame before.
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 1000.0))), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    ui.horizontal_top(|ui| {
                        let r = ui.vertical(|ui| {
                            ui.set_width(RULE_HELP_WIDTH);
                            rule_help(ui);
                        });
                        wide = r.response.rect.width();
                    });
                });
                out.textures_delta.clear();
            }
            assert!(wide <= RULE_HELP_WIDTH + 1.0, "{lang:?}: {wide}");
        });
    }
}

#[test]
fn a_connection_in_expert_has_the_step_on_the_3d_model_and_in_the_drawings() {
    // Mouse proof R57.3: Expert showed one row "Step (mm)" for a connection. As at the other
    // levels: the step on the 3D model with its rules, the step in the drawings under it.
    let (prj, k) = socket();
    let t = Target::Connection(0);
    let values = bodies::values_for(&prj, &k, "", &[]);
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || {
        let texts = texts_at(|ui| {
            let mut st = ExpertState::default();
            properties(ui, &prj, &k, &t, ("", ""), &values, None, &[], &mut st, &mut Vec::new());
        });
        let row = |s: &str| texts.iter().position(|(x, _)| x == s);
        assert!(row("Step (mm)").is_none(), "{texts:?}");
        let (model, drawings) = (row("Step on the 3D model (mm)"), row("Step in the drawings (mm)"));
        assert!(model.is_some() && drawings.is_some() && model < drawings, "{texts:?}");
    });
}

#[test]
fn every_formula_field_shows_the_names_of_the_language_shown() {
    // Drift check after P16 (B5): the formulas (how many times, a step) and the list of names
    // offered took the stored English names; now as the conditions, written back as stored.
    let (prj, k) = socket();
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        let vars = variables(&prj, &k);
        let shown = shown_formula(&vars, Kind::Formula, "count + {USB charger}");
        assert_eq!(shown, "count + {USB-Ladegerät}");
        assert_eq!(stored_formula(&vars, Kind::Formula, &shown), "count + {USB charger}");
        assert_eq!(shown_formula(&vars, Kind::Pair, "71*{USB charger}; 0"), "71*{USB-Ladegerät}; 0");
        // The list of names offers the shown name; chosen, it is stored in the family's words.
        let names = value_names(&vars, &Target::Body(0), openecraft_parts::rules::REPEAT);
        assert!(names.iter().any(|(n, _)| n == "{USB-Ladegerät}"), "{names:?}");
        assert_eq!(stored_formula(&vars, Kind::Formula, "count + {USB-Ladegerät}"), "count + {USB charger}");
        // A yes / no parameter written by its key is shown by its name (mouse proof P17: `count+spd-1`).
        assert_eq!(shown_formula(&vars, Kind::Formula, "count+usb-1"), "count+{USB-Ladegerät}-1");
        assert_eq!(stored_formula(&vars, Kind::Formula, "count+{USB-Ladegerät}-1"), "count+{USB charger}-1");
        // A text keeps its keys.
        assert_eq!(shown_formula(&vars, Kind::Text, "{usb}"), "{usb}");
    });
}

#[test]
fn the_label_of_a_connection_point_offers_the_parameters_of_the_family() {
    // Drift check after P16 (B9): the 2D rows called the list of names without the parameters
    // of the family; the label of a point offered less than in Expert.
    let prj = Project::default();
    let vars = super::super::props_ui::doc_variables(&prj, &super::super::Doc::Family("socket.schuko".into()));
    let names = super::super::props_ui::names_of(&vars, openecraft_core::families::schema::ElementKind::Connection, openecraft_parts::rules::LABEL, true);
    assert!(names.iter().any(|(n, _)| n == "degree_of_protection"), "{names:?}");
    assert!(super::super::props_ui::doc_variables(&prj, &super::super::Doc::Symbol("x".into())).is_empty());
}

/// The names of family `f` translated into German as earlier versions stored a built-in family
/// changed under the German interface (fund F1).
fn stored_translated(f: &DeviceFamily) -> DeviceFamily {
    let mut out = families::editable(f);
    let de = |n: &mut String| *n = families::translated(n);
    families::params::edit_form(&mut out, |o| {
        o.variants.iter_mut().for_each(|v| de(&mut v.name));
        for x in &mut o.options {
            de(&mut x.name);
            de(&mut x.group);
        }
        o.required.iter_mut().chain(o.together.iter_mut()).for_each(de);
        if let Some(c) = &mut o.count {
            de(&mut c.name);
        }
    });
    out
}

#[test]
fn a_built_in_family_changed_or_copied_in_german_keeps_its_rules() {
    // Fund F1 (P18): changed or copied under the German interface, the names were stored
    // translated and every rule over the degree of protection read "never true".
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        let key = "socket.schuko";
        let original = Project::default();
        let mut changed = original.clone();
        let f = families::editable(families::get(&changed, key).unwrap());
        families::define(&mut changed, f).unwrap();
        let mut copied = original.clone();
        let copy = families::new_from(&mut copied, key, false).unwrap();
        let mut old = original.clone();
        let f = stored_translated(families::get(&old, key).unwrap());
        families::define(&mut old, f).unwrap();
        // Stored as the built-in family (English), shown in German.
        let f = families::get(&changed, key).unwrap();
        assert!(families::params::form(f).options.iter().any(|o| o.group == "Degree of protection"));
        assert!(variables(&changed, key).iter().any(|v| v.shown == "Schutzart"));
        let held = |prj: &Project, k: &str| {
            let mut out = Vec::new();
            for opts in [vec![], vec!["ip44"], vec!["ip55"], vec!["usb"], vec!["surface"], vec!["ip44", "surface"]] {
                for variant in ["1", "2", "3"] {
                    let chosen: Vec<String> = opts.iter().map(|s| s.to_string()).collect();
                    let values = families::body_values(prj, &families::choice(prj, k, variant, &chosen));
                    for (t, _) in fr::targets(prj, k) {
                        for r in fr::of(prj, k, &t).into_iter().filter(|r| !r.when.trim().is_empty()) {
                            out.push((format!("{variant} {opts:?} {}", r.when), expr::holds(&r.when, &values)));
                        }
                    }
                }
            }
            out
        };
        let want = held(&original, key);
        assert!(want.iter().any(|(w, on)| w.contains("protection") && *on), "a rule over the degree of protection holds");
        let n = without_layer(&original, key).len();
        // B18.5: the picture counts what becomes layers again and what stays a rule.
        let (layers, kept) = level_counts(&original, key, n);
        assert_eq!(kept, n);
        assert!(layers + kept > 0 && layers > 0, "some rules become layer cards again");
        let en = openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || without_layer(&original, key).len());
        assert_eq!(n, en, "as many rules shown as layers as in English");
        for (prj, k) in [(&changed, key), (&copied, copy.as_str()), (&old, key)] {
            assert_eq!(held(prj, k), want, "{k}");
            assert_eq!(without_layer(prj, k).len(), n, "{k}");
        }
    });
}

#[test]
fn the_tooltip_of_when_names_the_rules_in_the_language_shown() {
    // Rollback check of test version 4 (5), P19b mouse check: the tooltip of "when 1" named the
    // rule with the stored English names (`{Degree of protection} == "IP55 with hinged lid"`) in
    // German; now as the rule window writes it.
    let r = Rule::new("step", "{Degree of protection} == \"IP55 with hinged lid\"", "60; 0; 0");
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        let tip = when_tip(&condition_vars(&Project::default(), "socket.schuko"), &[(0, &r)]);
        assert!(tip.starts_with("wenn Schutzart == \"IP55 mit Klappdeckel\" → 60; 0; 0\n"), "{tip}");
        assert!(!tip.contains("hinged"), "{tip}");
    });
    assert!(when_tip(&[], &[]).contains(tr("No rules yet: a click opens the window of the rules of this setting")));
}

#[test]
fn every_rule_of_the_built_in_families_can_be_clicked() {
    // B23.3 (mouse test P22b): what can be written can be clicked; the rules of a family built
    // on another (socket outlet type E on type F) too.
    let prj = Project::default();
    let mut n = 0;
    for f in families::builtin() {
        let vars = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || variables(&prj, &f.key));
        for (t, _) in fr::targets(&prj, &f.key) {
            for r in fr::of(&prj, &f.key, &t).iter().filter(|r| !r.when.trim().is_empty()) {
                assert!(openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || blocks_of(&vars, &r.when)).is_some(), "{} {:?}: {} with {:?}", f.key, t, r.when, vars.iter().map(|v| (&v.name, &v.values)).collect::<Vec<_>>());
                n += 1;
            }
        }
    }
    assert!(n > 10, "{n} rules");
    // Clicked and written again, the condition says the same: with the names stored.
    let vars = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || variables(&prj, "socket.schuko"));
    let when = "{Degree of protection} == \"IP55 with hinged lid\"";
    let (all, lines) = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || blocks_of(&vars, when)).unwrap();
    let d = Draft { target: Target::Body(0), index: None, field: pr::COLOR.into(), all, lines, when: String::new(), value: String::new(), title: String::new(), text: false };
    assert_eq!(d.written(&vars), when);
}

#[test]
fn the_room_of_a_colour_field_holds_its_text_so_that_now_does_not_overlap_it() {
    // Mausprüfung P22c (B10.9): "#e0e2e4" and the "now" beside it were drawn over each other,
    // the row gave the colour field less room than its coloured field and its text take.
    let ctx = egui::Context::default();
    let (mut need, mut drawn) = (0.0, 0.0);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        need = field_width(ui, &Target::Body(0), pr::COLOR, Kind::Colour);
        drawn = ui.horizontal(|ui| openecraft_ui::fields::colour(ui, &mut [0xe0, 0xe2, 0xe4])).response.rect.width();
    });
    out.textures_delta.clear();
    assert!(need >= drawn, "{need} < {drawn}");
}

#[test]
fn advanced_reaches_the_rule_window_with_one_condition() {
    // B23.6 (found with the mouse in P22c): Advanced shows "when" at the element and opens
    // the same rule window, for one condition only; a rule of Expert is read there.
    let (prj, k) = socket();
    let t = Target::Body(0);
    assert!(one_condition(&Draft::of(&prj, &k, &t, None, &Rule::new(pr::COLOR, "{USB charger}", "#111111"))));
    assert!(!one_condition(&Draft::of(&prj, &k, &t, None, &Rule::new(pr::COLOR, "{USB charger} and {Surge protection}", "#222222"))));
    let mut st = ExpertState { draft: Some(Draft::of(&prj, &k, &t, None, &Rule::new(pr::COLOR, "", "#111111"))), ..Default::default() };
    let (ctx, mut edits) = (egui::Context::default(), Vec::new());
    for _ in 0..2 {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| rule_window(ui.ctx(), &prj, &k, &fr::domain(&prj, &k), &mut st, &mut edits, true));
        out.textures_delta.clear();
    }
    let d = st.draft.expect("the window stays open");
    assert_eq!(d.lines.len(), 1, "a new rule starts with its one condition");
    assert!(one_condition(&d) && !d.when.trim().is_empty());
    assert!(edits.is_empty());
}

#[test]
fn the_overview_of_the_rules_is_one_table() {
    // B22.4, U16 (decision 25.12.2026): the overview is a table only, its rules in colour in
    // the cells; filtered by parameter and element.
    let (mut prj, k) = socket();
    let mut se = SymbolEditor { doc: Doc::Family(k.clone()), ..Default::default() };
    let t = Target::Body(2);
    apply(&mut prj, &mut se, Edit::Rules(t.clone(), vec![Rule::new(pr::COLOR, "{USB charger}", "#787878")])).unwrap();
    let vars = condition_vars(&prj, &k);
    let (shown, columns, lines) = overview_rows(&prj, &k, &vars, ("USB charger", "")).expect("a table");
    assert!(!shown.is_empty());
    assert_eq!(columns, [tr("No"), tr("Yes")]);
    let colour = lines.iter().find(|l| l.target == t && l.field == pr::COLOR).expect("the colour of the body");
    assert_eq!(colour.cells.iter().map(|(_, ruled)| *ruled).collect::<Vec<_>>(), [false, true], "the rule marked where it sets the value");
    assert_eq!(colour.cells[1].0, value_text(Kind::Colour, "#787878"));
    let only = fr::targets(&prj, &k).into_iter().find(|(x, _)| *x == t).map(|(_, n)| families::translated(&n)).unwrap();
    let (_, _, filtered) = overview_rows(&prj, &k, &vars, ("USB charger", &only)).unwrap();
    assert!(!filtered.is_empty() && filtered.iter().all(|l| l.target == t));
}

#[test]
fn the_mark_of_rules_is_a_yellow_box_with_their_number() {
    // B10.3: with rules the mark is a filled yellow box (the colour of the words of rules)
    // with dark text, in the properties and in the structure alike; without, a pale outline.
    for dark in [false, true] {
        let c = colours(dark);
        let weak = Color32::GRAY;
        let (fill, text, line) = mark_look(&c, 2, false, weak);
        assert_eq!((fill, line.color), (c.when, c.when));
        assert_ne!(text, c.when, "readable on the yellow");
        let (fill, text, _) = mark_look(&c, 0, false, weak);
        assert_eq!((fill, text), (Color32::TRANSPARENT, weak));
        assert_eq!(mark_look(&c, 2, true, weak).2.color, c.on_fg, "edited in the window");
    }
}

#[test]
fn the_table_of_the_rules_reads_a_choice_by_its_stored_names() {
    // Found with the mouse (P22d): the columns of a choice of a built-in family (stored in
    // English, shown translated) all showed the base value.
    let (prj, k) = socket();
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        let vars = condition_vars(&prj, &k);
        let (_, columns, lines) = overview_rows(&prj, &k, &vars, ("Degree of protection", "")).expect("a table");
        assert_eq!(columns.len(), 3);
        assert!(columns.iter().any(|c| c.contains("Klappdeckel")), "{columns:?}");
        assert!(lines.iter().any(|l| l.cells.iter().any(|(_, ruled)| *ruled)), "a value set by a rule: {lines:?}");
    });
}

#[test]
fn the_steps_of_a_condition_are_undone_with_ctrl_z_and_done_again() {
    // Review R61.7: each change of the rule in its window (a condition added, a value chosen)
    // is a step of Ctrl+Z / Ctrl+Y; the keys typed into the condition are one step.
    let (prj, k) = socket();
    let t = Target::Body(0);
    let first = Draft::of(&prj, &k, &t, None, &Rule::new(pr::COLOR, "", "#111111"));
    let mut st = ExpertState { draft: Some(first.clone()), ..Default::default() };
    let second = Draft::of(&prj, &k, &t, None, &Rule::new(pr::COLOR, "{USB charger}", "#111111"));
    st.draft = Some(second.clone());
    st.note_step(first.clone(), false);
    let third = Draft { value: "#222222".into(), ..second.clone() };
    st.draft = Some(third.clone());
    st.note_step(second.clone(), false);
    assert_eq!(st.steps.len(), 2);
    assert!(st.undo_draft());
    assert_eq!(st.draft.as_ref(), Some(&second));
    assert!(st.undo_draft());
    assert_eq!(st.draft.as_ref(), Some(&first));
    assert!(!st.undo_draft(), "no step left: the library's undo goes on");
    assert_eq!(st.draft.as_ref(), Some(&first), "and the window keeps its rule");
    assert!(st.redo_draft() && st.redo_draft());
    assert_eq!(st.draft.as_ref(), Some(&third));
    // Typing: the keys until the field is left are one step.
    let mut typed = third.clone();
    for c in ["{", "{U", "{US"] {
        let before = st.draft.clone().unwrap();
        typed.when = c.to_string();
        st.draft = Some(typed.clone());
        st.note_step(before, true);
    }
    assert_eq!(st.steps.len(), 3, "{:?}", st.steps.len());
    assert!(st.undo_draft());
    assert_eq!(st.draft.as_ref(), Some(&third));
}

#[test]
fn an_applied_rule_is_undone_with_the_library_and_the_window_follows() {
    // Review R61.7: a rule applied (or deleted) is a step of the library; after its undo the
    // window shows the rule as the family has it then.
    let (mut prj, k) = socket();
    let mut se = SymbolEditor { doc: Doc::Family(k.clone()), ..Default::default() };
    let t = Target::Body(0);
    let mut history = openecraft_core::history::History::new(&prj);
    apply(&mut prj, &mut se, Edit::Rule(t.clone(), None, Some(Rule::new(pr::COLOR, "{USB charger}", "#333333")))).unwrap();
    assert!(history.track_ops(&prj, Vec::new(), "edit_library"));
    let i = fr::of(&prj, &k, &t).iter().position(|r| r.value == "#333333").expect("applied");
    let mut st = ExpertState { draft: Some(Draft::of(&prj, &k, &t, Some(i), &fr::of(&prj, &k, &t)[i])), ..Default::default() };
    assert!(history.undo(&mut prj).is_none());
    st.follow_library(&prj, &k);
    assert!(fr::of(&prj, &k, &t).iter().all(|r| r.value != "#333333"), "the rule is gone");
    assert_eq!(st.draft.as_ref().and_then(|d| d.index), None, "the window keeps it as a rule not applied");
    assert!(history.redo(&mut prj).is_none());
    st.follow_library(&prj, &k);
    assert_eq!(st.draft.as_ref().and_then(|d| d.index), Some(i), "done again, it is the applied rule");
}

#[test]
fn the_mark_of_the_rules_stands_beside_each_field_and_the_rest_get_rows() {
    // Review R61.5 (decision of the user 26.12.2026): no row of buttons "Visible · when, …";
    // a mark beside each field, the settings without a field of their own as rows with it.
    let (prj, k) = socket();
    let t = Target::Body(0);
    let ctx = egui::Context::default();
    let st = ExpertState { draft: Some(Draft::of(&prj, &k, &t, None, &Rule::new(pr::COLOR, "", "#111111"))), ..Default::default() };
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        marks_frame(ui.ctx(), &st);
        assert_eq!(editing_field(ui.ctx()), Some((t.clone(), pr::COLOR.to_string())), "the marks know the field edited");
        field_mark(ui, &prj, &k, &t, pr::COLOR, None);
        let marked = ui.ctx().data(|d| d.get_temp::<Vec<(Target, String)>>(egui::Id::unique(MARKED))).unwrap_or_default();
        assert_eq!(marked, vec![(t.clone(), pr::COLOR.to_string())]);
        rule_rows(ui, &prj, &k, &t, None);
        assert!(ui.ctx().data(|d| d.get_temp::<Vec<(Target, String)>>(egui::Id::unique(MARKED))).is_none_or(|m| m.is_empty()), "the rows forget the marks of the element");
    });
    out.textures_delta.clear();
    assert!(rule_request(&ctx).is_none(), "nothing clicked, no window asked for");
}

#[test]
fn a_new_rule_begun_stays_a_draft_when_the_mark_of_another_field_is_clicked() {
    // B23.5 (P25, found with the mouse): the rule window opened from the mark of another field
    // threw away a new rule begun and not applied; it stays as the draft of its setting and
    // comes back when that setting is opened again.
    let (prj, k) = socket();
    let t = Target::Body(0);
    let fresh = Draft::of(&prj, &k, &t, None, &Rule::new(pr::COLOR, "", "#111111"));
    let mut st = ExpertState::default();
    st.open(fresh.clone());
    let begun = Draft::of(&prj, &k, &t, None, &Rule::new(pr::COLOR, "{USB charger}", "#111111"));
    st.draft = Some(begun.clone());
    st.note_step(fresh.clone(), false);
    let other = Draft::of(&prj, &k, &t, None, &Rule::new(pr::RAISE, "", "0"));
    st.open(other.clone());
    assert_eq!(st.draft.as_ref(), Some(&other));
    assert_eq!(st.kept, vec![begun.clone()], "the rule begun is kept");
    assert!(st.steps.is_empty(), "the steps of the other rule are not undone here");
    st.open(fresh.clone());
    assert_eq!(st.draft.as_ref(), Some(&begun), "and comes back with its setting");
    assert!(st.kept.is_empty());
    // A rule opened and not changed is not kept; the mark of the field edited keeps the rule.
    st.open(begun.clone());
    assert_eq!(st.draft.as_ref(), Some(&begun));
    st.open(other.clone());
    assert!(st.kept.is_empty(), "{:?}", st.kept.len());
}

#[test]
fn a_rule_of_one_value_on_a_setting_without_layers_says_so() {
    // P25 (found with the mouse): "moved out by 12 when Variant == Blind" has no layer because
    // the layers keep colour, place and size only; the dialog said "a comparison or an expression".
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "switch", false).unwrap();
    let t = Target::Body(1);
    let mut rules = fr::of(&prj, &k, &t);
    rules.push(Rule::new(pr::RAISE, &fr::layer_condition(&prj, &k, &["blind".to_string()]), "12"));
    fr::put(&mut prj, &k, &t, rules).unwrap();
    let list = without_layer(&prj, &k);
    let found = list.iter().find(|(_, _, r, _)| r.field == pr::RAISE).expect("the rule stays a rule");
    assert_eq!(found.3, tr("a setting the layers do not keep"));
}

#[test]
fn the_number_is_listed_by_its_name_shown_with_the_name_of_the_expressions() {
    // R63.3: the parameter "count" stood in English in the German parameters and the overview
    // of the rules; the expressions keep `count` (decision A-R51.2), the list says what it is.
    let prj = Project::default();
    let k = "socket.schuko".to_string();
    let label = |lang| openecraft_i18n::with_lang(lang, || variables(&prj, &k).into_iter().find(|v| v.key == families::COUNT_PARAMETER).map(|v| (v.label(), v.shown)).unwrap());
    let (de, shown) = label(openecraft_i18n::Lang::De);
    assert_eq!(shown, "count", "the name of the expressions");
    assert_eq!(de, format!("{} (count)", openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || openecraft_i18n::tr("Count").to_string())));
    let other = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || variables(&prj, &k).into_iter().find(|v| v.key != families::COUNT_PARAMETER).unwrap());
    assert_eq!(other.label(), other.shown, "another parameter by its name shown");
}
