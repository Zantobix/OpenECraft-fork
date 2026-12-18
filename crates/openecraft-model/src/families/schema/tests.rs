use super::*;

#[test]
fn every_level_and_view_shows_a_subsequence_of_the_full_list() {
    // Ratchet S1 (B1.2): the properties of a kind are in every level and view a subsequence
    // of its full list, with the same titles and kinds of values.
    let s = Schema::builtin();
    for kind in ElementKind::ALL {
        let full = s.props(kind);
        assert!(!full.is_empty(), "{kind:?}");
        for level in &s.levels {
            for view in &s.views {
                let shown = s.shown(kind, level, view);
                let mut at = 0;
                for p in shown {
                    let i = full[at..].iter().position(|q| q == p).unwrap_or_else(|| panic!("{kind:?} {} {}: {} out of order", level.key, view.key, p.key));
                    at += i + 1;
                }
            }
        }
    }
}

#[test]
fn the_same_key_has_the_same_title_and_kind_of_value_in_every_kind() {
    // B1.2: visible, colour, position, size and repeat are called the same everywhere.
    let s = Schema::builtin();
    let mut seen: std::collections::BTreeMap<&str, (&str, ValueType)> = Default::default();
    for (kind, props) in &s.kinds {
        let mut keys: Vec<&str> = props.iter().map(|p| p.key).collect();
        keys.dedup();
        assert_eq!(keys.len(), props.len(), "{kind:?} has a key twice");
        for p in props {
            if let Some((title, value)) = seen.get(p.key) {
                let same_value = match (value, &p.value) {
                    (ValueType::Choice(_), ValueType::Choice(_)) => true,
                    (a, b) => std::mem::discriminant(a) == std::mem::discriminant(b),
                };
                assert!(*title == p.title && same_value, "{kind:?} {}: {} vs {}", p.key, title, p.title);
            } else {
                seen.insert(p.key, (p.title, p.value));
            }
        }
    }
}

#[test]
fn the_rows_keep_the_fixed_order_of_the_sections() {
    // B1.2: name · shape · group · visible · join · size · position · axis · appearance ·
    // repeat · electrical; what decides another property stands above it (B1.3).
    let s = Schema::builtin();
    for (kind, props) in &s.kinds {
        assert!(props.windows(2).all(|w| w[0].section <= w[1].section), "{kind:?}");
        for (i, p) in props.iter().enumerate() {
            if let Some(d) = p.depends {
                let j = props.iter().position(|q| q.key == d.key).unwrap_or_else(|| panic!("{kind:?} {} depends on a missing {}", p.key, d.key));
                assert!(j < i, "{kind:?}: {} stands above {}", p.key, d.key);
            }
        }
    }
}

#[test]
fn every_property_may_carry_rules_but_name_shape_and_group() {
    // B1.5.
    let s = Schema::builtin();
    for (kind, props) in &s.kinds {
        for p in props {
            assert_eq!(p.ruled, !["name", "shape", "group"].contains(&p.key), "{kind:?} {}", p.key);
        }
    }
}

#[test]
fn basic_shows_neither_repeat_nor_join_nor_groups() {
    // Part 5: Advanced adds layers, groups and repeat; Expert rules and expressions.
    let s = Schema::builtin();
    let (basic, advanced) = (s.level("basic").unwrap(), s.level("advanced").unwrap());
    let model = s.view("model").unwrap();
    let keys = |level| s.shown(ElementKind::Body, level, model).iter().map(|p| p.key).collect::<Vec<_>>();
    assert!(!keys(basic).iter().any(|k| ["join", "mode", "repeat", "step", "group"].contains(k)), "{:?}", keys(basic));
    assert!(["join", "mode", "repeat", "step", "group"].iter().all(|k| keys(advanced).contains(k)));
    assert_eq!(basic.contexts, [Context::Always]);
    assert!(s.levels.iter().all(|l| l.contexts.len() == l.rank as usize + 1));
}

#[test]
fn the_views_have_their_kinds_of_elements_and_axes() {
    // Part 5: in 3D bodies, in 2D drawing elements; zero point and group in every view; the
    // connection in the schematic and 3D, the line stub instead in the plan (B1.13); positions
    // with two axes in 2D, three in 3D (B2.4).
    let s = Schema::builtin();
    let level = s.level("expert").unwrap();
    for v in &s.views {
        for k in [ElementKind::Zero, ElementKind::Group] {
            assert!(!s.shown(k, level, v).is_empty(), "{} {k:?}", v.key);
        }
        let plan = v.key == "plan";
        assert_eq!(s.shown(ElementKind::Connection, level, v).is_empty(), plan, "{}", v.key);
        assert_eq!(s.shown(ElementKind::LineStub, level, v).is_empty(), !plan, "{}", v.key);
        assert_eq!(s.shown(ElementKind::Body, level, v).is_empty(), v.axes == 2, "{}", v.key);
        assert_eq!(s.shown(ElementKind::Drawn, level, v).is_empty(), v.axes == 3, "{}", v.key);
        assert_eq!(s.axes(v).len(), v.axes);
    }
}

#[test]
fn a_property_that_makes_no_sense_for_another_value_is_not_shown() {
    // B1.3: no colour on a body that cuts, no step on "Once", radius and length on a cylinder.
    let s = Schema::builtin();
    let (level, view) = (s.level("expert").unwrap(), s.view("model").unwrap());
    let keys = |values: &[(&str, &str)]| {
        let values: Vec<(String, String)> = values.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        s.shown_for(ElementKind::Body, level, view, &|k| values.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone()).unwrap_or_default()).iter().map(|p| p.key).collect::<Vec<_>>()
    };
    let cutting = keys(&[("shape", "box"), ("join", "difference"), ("mode", "once")]);
    assert!(!cutting.contains(&"color") && !cutting.contains(&"step") && cutting.contains(&"size"), "{cutting:?}");
    let cylinder = keys(&[("shape", "cylinder"), ("join", "union"), ("mode", "per_piece")]);
    assert!(cylinder.contains(&"radius") && cylinder.contains(&"length") && cylinder.contains(&"axis") && !cylinder.contains(&"size") && cylinder.contains(&"step"), "{cylinder:?}");
}

#[test]
fn a_property_added_to_the_tables_is_shown_without_more_code() {
    // Appendix B, "tables as a value": a test adds a property and a view of its own.
    let mut s = Schema::builtin();
    let extra = Prop::new("glow", "Glow", "", ValueType::Bool, Section::Appearance);
    s.kinds.iter_mut().find(|(k, _)| *k == ElementKind::Zero).unwrap().1.push(extra);
    s.views.push(View { key: "side", title: "Side", axes: 2, kinds: &[ElementKind::Zero], grid: Grid::Mm });
    let shown = s.shown(ElementKind::Zero, s.level("basic").unwrap(), s.view("side").unwrap());
    assert_eq!(shown.iter().map(|p| p.key).collect::<Vec<_>>(), ["at", "glow"]);
}

#[test]
fn values_outside_their_kind_are_refused() {
    // B2.2: a value outside the range is refused, not taken.
    let count = ValueType::Integer { min: Some(1), max: Some(4) };
    assert!(count.accepts("3") && !count.accepts("5") && !count.accepts("2.5") && !count.accepts("x"));
    let size = ValueType::Vector { unit: Unit::Mm, positive: true };
    assert!(size.accepts("80; 80; 12") && size.accepts("4; 2") && !size.accepts("0; 1; 1") && !size.accepts("1"));
    assert!(ValueType::Colour.accepts("#a0B1c2") && !ValueType::Colour.accepts("red"));
    assert!(ValueType::Bool.accepts("Ja") && ValueType::Bool.accepts("no") && !ValueType::Bool.accepts("maybe"));
    assert!(ValueType::Choice(MODES).accepts("per_piece") && !ValueType::Choice(MODES).accepts("Per piece"));
    assert!(ValueType::Expression(Expect::Number).accepts("count - 1") && !ValueType::Expression(Expect::Number).accepts("count -"));
    assert_eq!(ValueType::Integer { min: None, max: None }.comparisons().len(), 6);
}

#[test]
fn the_keys_of_the_properties_are_the_fields_of_the_rules() {
    // Appendix B: the key of a property is the field of its rules; the rules of today use the
    // same keys.
    let s = Schema::builtin();
    for field in [r::VISIBLE, r::COLOR, r::AT, r::SIZE, r::REPEAT, r::TEXT, r::LABEL, r::JOIN, r::AXIS, r::MODE, r::STEP, r::POTENTIAL, r::DIRECTION, r::VOLTAGE, r::SECTION, r::TERMINALS] {
        assert!(s.kinds.iter().any(|(_, p)| p.iter().any(|p| p.key == field)), "{field}");
    }
}

#[test]
fn a_setting_with_a_usual_value_says_so_in_the_description() {
    // 2c of P5: the line width 0 is "the usual width" – a value of the description, not a box
    // of its own in a window.
    let s = Schema::builtin();
    let w = s.prop(ElementKind::Drawn, "line_width").unwrap();
    assert_eq!(w.standard, Some("0"));
    assert!(w.is_standard("0") && w.is_standard("0.0") && !w.is_standard("0.35"));
    assert!(w.value.accepts("0"), "the usual value is a value of its kind");
    assert!(s.prop(ElementKind::Drawn, "rotation").unwrap().standard.is_none());
}

#[test]
fn not_cut_away_is_shown_only_where_older_data_set_it() {
    // B7.3 (R53.13): the order alone decides what is cut; "not cut away" stays for a family
    // the conversion could not put in order, where it is set, so that it can be taken away.
    let s = Schema::builtin();
    let (level, view) = (s.level("expert").unwrap(), s.view("model").unwrap());
    let keys = |uncut: &str| s.shown_for(ElementKind::Body, level, view, &|k| match k { "join" => "union".into(), "uncut" => uncut.into(), _ => String::new() }).iter().map(|p| p.key).collect::<Vec<_>>();
    assert!(!keys("nein").contains(&"uncut") && !keys("").contains(&"uncut"));
    assert!(keys("ja").contains(&"uncut"));
    assert!(s.shown(ElementKind::Body, level, view).iter().any(|p| p.key == "uncut" && p.kept));
}

#[test]
fn a_property_kept_for_older_data_shows_where_a_rule_sets_it_too() {
    // A kept property is seen where its base value or a rule sets it (not cut away by a rule,
    // its base value no).
    let s = Schema::builtin();
    let (level, view) = (s.level("expert").unwrap(), s.view("model").unwrap());
    let value = |k: &str| match k { "join" => "union".to_string(), "uncut" => "nein".to_string(), _ => String::new() };
    let keys = |ruled: &dyn Fn(&str) -> bool| s.shown_ruled(ElementKind::Body, level, view, &value, ruled).iter().map(|p| p.key).collect::<Vec<_>>();
    assert!(!keys(&|_| false).contains(&"uncut"));
    assert!(keys(&|k| k == "uncut").contains(&"uncut"));
}
