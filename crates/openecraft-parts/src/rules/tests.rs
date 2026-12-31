use super::*;

fn socket(prot: &str, mount: &str, count: f32) -> Values {
    let mut v = Values::from([("count".to_string(), count), ("USB".to_string(), 0.0)]);
    for x in ["IP44", "IP55"] {
        v.insert(format!("Schutzart={x}"), if x == prot { 1.0 } else { 0.0 });
    }
    for x in ["Unterputz", "Aufputz"] {
        v.insert(format!("Montageart={x}"), if x == mount { 1.0 } else { 0.0 });
    }
    v
}

fn colors() -> Vec<Rule> {
    vec![
        Rule::new(COLOR, "Schutzart = IP55", "#444444"),
        Rule::new(COLOR, "Schutzart = IP55 und Montageart = Aufputz", "#ff8800"),
        Rule::new(COLOR, "Schutzart in (IP44, IP55)", "#888888"),
    ]
}

#[test]
fn the_most_exact_rule_wins_whatever_its_place() {
    let base = [255, 255, 255];
    assert_eq!(color_of(&colors(), &socket("IP55", "Aufputz", 1.0), base), [0xff, 0x88, 0]);
    assert_eq!(color_of(&colors(), &socket("IP55", "Unterputz", 1.0), base), [0x44; 3]);
    // "one of IP44, IP55" restricts as many parameters but says less than "= IP55".
    assert_eq!(color_of(&colors(), &socket("IP44", "Unterputz", 1.0), base), [0x88; 3]);
    assert_eq!(color_of(&colors(), &socket("", "Unterputz", 1.0), base), base);
}

#[test]
fn of_two_as_exact_the_upper_wins_with_a_hint() {
    let rules = vec![Rule::new(COLOR, "Schutzart = IP55", "#111111"), Rule::new(COLOR, "Montageart = Aufputz", "#222222")];
    let v = socket("IP55", "Aufputz", 1.0);
    assert_eq!(color_of(&rules, &v, [0; 3]), [0x11; 3]);
    let list: Vec<&Rule> = rules.iter().collect();
    assert!(hints(&list, &v).contains(&Hint::Tie(0, 1)));
}

#[test]
fn hints_name_rules_never_true_never_winning_and_unreadable() {
    let rules = [
        Rule::new(COLOR, "Schutzart = IP44 und Schutzart = IP55", "#000000"),
        Rule::new(COLOR, "Schutzart = IP55", "#111111"),
        Rule::new(COLOR, "IP55", "#111111"),
        Rule::new(COLOR, "Anzahl >", "#000000"),
    ];
    let list: Vec<&Rule> = rules.iter().collect();
    let h = hints(&list, &socket("IP55", "Aufputz", 2.0));
    assert!(h.contains(&Hint::NeverTrue(0)), "{h:?}");
    assert!(h.contains(&Hint::NeverWins(2)), "{h:?}");
    assert!(h.iter().find(|x| matches!(x, Hint::Invalid(3, _))).is_some(), "{h:?}");
    // The same value: no contradiction.
    assert!(!h.iter().any(|x| matches!(x, Hint::Tie(..))), "{h:?}");
}

#[test]
fn parts_of_a_place_and_numbers_from_expressions() {
    let rules = vec![Rule::new(AT, "Montageart = Aufputz", "; ; 5 * Anzahl"), Rule::new(SIZE, "Anzahl > 1", "80 * Anzahl")];
    assert_eq!(vector(&rules, AT, &socket("", "Aufputz", 2.0), [1.0, 2.0, 3.0]), [1.0, 2.0, 10.0]);
    assert_eq!(vector(&rules, AT, &socket("", "Unterputz", 2.0), [1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]);
    assert_eq!(number(&rules, SIZE, None, &socket("", "Aufputz", 3.0), 80.0), 240.0);
}

#[test]
fn visible_and_texts() {
    let rules = vec![Rule::new(VISIBLE, "USB", "ja"), Rule::new(TEXT, "Schutzart in (IP44, IP55)", "{Schutzart}")];
    assert!(!flag(&rules[..0], VISIBLE, &socket("", "Aufputz", 1.0), false));
    assert!(flag(&rules, VISIBLE, &socket("", "Aufputz", 1.0), true));
    assert_eq!(text(&rules, TEXT, &socket("IP44", "Aufputz", 1.0), ""), "IP44");
    assert_eq!(text(&rules, TEXT, &socket("", "Aufputz", 1.0), "–"), "–");
}

#[test]
fn colours_read_and_written() {
    assert_eq!(color("#ff8800"), Some([255, 136, 0]));
    assert_eq!(color("1, 2, 3"), Some([1, 2, 3]));
    assert_eq!(color("rot"), None);
    assert_eq!(color_text([255, 136, 0]), "#ff8800");
}

#[test]
fn the_hints_asked_again_in_the_next_frame_are_not_worked_out_again() {
    // Review R49.7: the hints tried every case of the values in every frame; the mouse lagged.
    let domain = Values::from([("Schutzart=IP44".to_string(), 0.0), ("Schutzart=IP55".to_string(), 1.0), ("USB".to_string(), 0.0), ("count".to_string(), 2.0)]);
    let (a, b) = (Rule::new(COLOR, "Schutzart = IP55", "#444444"), Rule::new(COLOR, "Schutzart = IP44 und Schutzart = IP55", "#888888"));
    let before = MADE_HINTS.with(|n| n.get());
    let first = hints(&[&a, &b], &domain);
    let again = hints(&[&a, &b], &domain);
    assert_eq!(first, again);
    assert!(first.contains(&Hint::NeverTrue(1)), "{first:?}");
    assert_eq!(MADE_HINTS.with(|n| n.get()) - before, 1);
    // Another rule is worked out anew.
    let c = Rule::new(COLOR, "USB", "#000000");
    let _ = hints(&[&a, &c], &domain);
    assert_eq!(MADE_HINTS.with(|n| n.get()) - before, 2);
}

#[test]
fn a_condition_that_always_holds_beats_none_whatever_its_place() {
    // B25: a key of a family built on another (`spd`) is unknown to a device without it;
    // the rule reading it holds there all the same and is more exact than the rule for all.
    let v = socket("IP44", "Flush", 1.0);
    for list in [vec![Rule::new(VISIBLE, "", "nein"), Rule::new(VISIBLE, "spd == 0", "ja")], vec![Rule::new(VISIBLE, "spd == 0", "ja"), Rule::new(VISIBLE, "", "nein")]] {
        assert!(flag(&list, VISIBLE, &v, false), "{list:?}");
    }
    let list = [Rule::new(VISIBLE, "", "ja"), Rule::new(VISIBLE, "spd != 0", "nein")];
    assert!(flag(&list, VISIBLE, &v, false));
}

/// Self-review: a family with many parameters (more cases than [`MAX_CASES`]) still finds
/// the more exact of two rules on its last parameters, and a number above 12 is tried.
#[test]
fn many_parameters_and_a_high_number_are_tried_in_full() {
    let mut domain = socket("IP55", "Aufputz", 20.0);
    for i in 0..10 {
        domain.insert(format!("Flag{i}"), 0.0);
    }
    for x in ["A", "B", "C", "D"] {
        domain.insert(format!("Farbe={x}"), 0.0);
        domain.insert(format!("Größe={x}"), 0.0);
    }
    // Cut at 4096 cases of all parameters, only the number 1 was left.
    assert!(!implies("Anzahl > 10", "Flag9", &domain));
    assert!(implies("Anzahl > 10 und Flag9", "Flag9", &domain));
    assert_eq!(more_exact("Anzahl > 3 und Flag9", "Anzahl > 3 oder Flag9", &domain), std::cmp::Ordering::Greater);
    let rules = [Rule::new(COLOR, "Anzahl > 12", "#111111"), Rule::new(COLOR, "Anzahl = 5 und Farbe = A und Flag0", "#222222")];
    let list: Vec<&Rule> = rules.iter().collect();
    let h = hints(&list, &domain);
    assert!(!h.contains(&Hint::NeverTrue(0)), "{h:?}");
    assert!(!h.contains(&Hint::NeverTrue(1)), "{h:?}");
}
