use super::*;

fn socket() -> Values {
    Values::from([
        ("count".to_string(), 2.0),
        ("Schutzart=IP44".to_string(), 0.0),
        ("Schutzart=IP55".to_string(), 1.0),
        ("Montageart=Unterputz".to_string(), 1.0),
        ("Montageart=Aufputz".to_string(), 0.0),
        ("USB".to_string(), 0.0),
        ("SPD".to_string(), 1.0),
    ])
}

fn yes(src: &str) -> bool {
    match parse(src) {
        Ok(e) => e.eval(&socket()).truthy(),
        Err(e) => panic!("{src}: {e:?}"),
    }
}

#[test]
fn choices_compare_by_the_name_of_the_value() {
    assert!(yes("Schutzart = IP55"));
    assert!(yes("schutzart = ip55"));
    assert!(!yes("Schutzart = IP44"));
    assert!(yes("Schutzart ≠ IP44"));
    assert!(yes("Schutzart != IP44"));
    assert!(yes("Schutzart in (IP44, IP55)"));
    assert!(yes("Schutzart ist eine von (IP44, IP55)"));
    assert!(!yes("Montageart in (Aufputz)"));
}

#[test]
fn a_value_alone_is_yes_or_no() {
    assert!(yes("IP55"));
    assert!(!yes("IP44"));
    assert!(yes("SPD"));
    assert!(!yes("USB"));
}

#[test]
fn logic_in_three_languages_and_signs() {
    assert!(yes("SPD und nicht USB"));
    assert!(yes("SPD and not USB"));
    assert!(yes("SPD et non USB"));
    assert!(yes("SPD && !USB"));
    assert!(yes("USB oder SPD"));
    assert!(yes("USB || SPD"));
    assert!(!yes("USB und SPD"));
    assert!(yes("(USB oder Schutzart = IP55) und Anzahl > 1"));
    assert!(!yes("USB oder Schutzart = IP55 und Anzahl > 2"));
}

#[test]
fn numbers_compare_and_compute() {
    assert!(yes("Anzahl > 1"));
    assert!(yes("Anzahl ≥ 2"));
    assert!(yes("count <= 2"));
    assert!(yes("Anzahl × 5 > 9"));
    assert!(yes("Anzahl * 5 + SPD = 11"));
    assert!(yes("(Anzahl + 1) * 2 = 6"));
    assert!(yes("Anzahl ÷ 2 = 1"));
    assert!(yes("-Anzahl < 0"));
    assert_eq!(number("5 * Anzahl", &socket()), Some(10.0));
    assert_eq!(number("2,5 * 2", &socket()), Some(5.0));
    assert_eq!(number("1 / 0", &socket()), Some(0.0));
}

#[test]
fn errors_name_what_and_where() {
    assert_eq!(parse("").unwrap_err().kind, ErrorKind::Empty);
    assert_eq!(parse("(Anzahl > 1").unwrap_err().kind, ErrorKind::Unclosed);
    assert_eq!(parse("Anzahl >").unwrap_err().kind, ErrorKind::UnexpectedEnd);
    let e = parse("Anzahl > 1 )").unwrap_err();
    assert_eq!((e.kind, e.at), (ErrorKind::Unexpected(")".into()), 11));
    assert_eq!(parse("Anzahl # 2").unwrap_err().kind, ErrorKind::Character('#'));
    assert_eq!(parse("\"IP44").unwrap_err().kind, ErrorKind::UnclosedText);
    assert!(!holds("Anzahl >", &socket()));
    assert_eq!(number("Anzahl +", &socket()), None);
}

#[test]
fn how_exact_counts_the_parameters_restricted() {
    let v = socket();
    let n = |s: &str| parse(s).unwrap().parameters(&v).len();
    assert_eq!(n("Schutzart = IP55"), 1);
    assert_eq!(n("IP55"), 1);
    assert_eq!(n("Schutzart in (IP44, IP55)"), 1);
    assert_eq!(n("Schutzart = IP55 und Montageart = Aufputz"), 2);
    assert_eq!(n("IP55 und Aufputz und Anzahl > 1"), 3);
    assert_eq!(n("ja"), 0);
}

#[test]
fn texts_fill_in_values_and_sums() {
    let v = socket();
    assert_eq!(fill("{Schutzart}", &v), "IP55");
    assert_eq!(fill("x{Anzahl * 2}y", &v), "x4y");
    assert_eq!(fill("{nicht da", &v), "{nicht da");
    assert_eq!(fill("{?}", &v), "{?}");
}

#[test]
fn names_with_spaces_in_braces() {
    let v = Values::from([("Number of outlets".to_string(), 3.0)]);
    assert!(parse("{Number of outlets} = 3").unwrap().eval(&v).truthy());
}

#[test]
fn old_conditions_read_as_expressions() {
    let v = Values::from([("count".to_string(), 3.0), ("ip55".to_string(), 1.0)]);
    for (src, on) in [("ip55", true), ("!ip55", false), ("count>1", true), ("count=2", false), ("28*ip55", true)] {
        assert_eq!(holds(src, &v), on, "{src}");
    }
}

#[test]
fn yes_and_no_are_read_in_the_languages_and_as_numbers() {
    assert_eq!([truth("Ja"), truth(" yes "), truth("1"), truth("nein"), truth("0"), truth("FALSE"), truth("maybe")], [Some(true), Some(true), Some(true), Some(false), Some(false), Some(false), None]);
}

#[test]
fn a_check_names_the_unknown_names_and_a_condition_where_a_number_is_wanted() {
    // B5.3: a syntax error with its place, an unknown name with the names known, the wrong kind.
    let known = ["ip44", "ip55", "usb", "protection"];
    assert!(check("ip44 || count > 1 && piece * 2 > width", &known, false).is_empty());
    assert!(check("protection == ip55", &known, false).is_empty());
    assert!(matches!(&check("ip44 ||", &known, false)[..], [Problem::Syntax(Error { kind: ErrorKind::UnexpectedEnd, .. })]));
    match &check("ip66 && usb", &known, false)[..] {
        [Problem::Unknown { name, known }] => assert!(name == "ip66" && known.contains(&"count".to_string()) && known.contains(&"usb".to_string())),
        other => panic!("{other:?}"),
    }
    assert_eq!(check("count > 1", &known, true), [Problem::NotANumber]);
    assert!(check("5 * count - 1", &known, true).is_empty());
    assert!(check("usb == yes", &known, false).is_empty());
}

#[test]
fn a_rename_changes_the_name_and_keeps_the_rest_as_written() {
    // B4.7: renaming a parameter keeps its rules valid.
    assert_eq!(rename("ip44 || (usb && count>1)", "usb", "charger"), "ip44 || (charger && count>1)");
    assert_eq!(rename("usb2 || usb || \"usb\"", "usb", "c"), "usb2 || c || \"usb\"");
    assert_eq!(rename("{Number of outlets} > 1", "Number of outlets", "count"), "count > 1");
    assert_eq!(rename("pin", "pin", "Earth pin"), "{Earth pin}");
    assert_eq!(rename("ip44 ||", "ip44", "x"), "x ||");
    assert_eq!(rename("\"ip44", "ip44", "x"), "\"ip44");
}

#[test]
fn the_old_short_form_of_a_condition_becomes_an_expression_that_holds_alike() {
    let when = |t: &[&str]| t.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(from_terms(&when(&["ip44|ip55", "!surface", "count>=2"])), "(ip44 || ip55) && !surface && count >= 2");
    assert_eq!(from_terms(&when(&["ip44|ip55"])), "ip44 || ip55");
    assert_eq!(from_terms(&when(&["count=2"])), "count == 2");
    assert_eq!(from_terms(&[]), "");
    // The values name every parameter (an unknown name is its text, and a text is true).
    for values in [[("ip44", 1.0), ("ip55", 0.0), ("surface", 0.0), ("count", 2.0)], [("ip44", 0.0), ("ip55", 0.0), ("surface", 0.0), ("count", 3.0)], [("ip44", 1.0), ("ip55", 0.0), ("surface", 1.0), ("count", 2.0)]] {
        let v: Values = values.iter().map(|(k, n)| (k.to_string(), *n)).collect();
        let w = when(&["ip44|ip55", "!surface", "count>=2"]);
        assert_eq!(holds(&from_terms(&w), &v), crate::bodies::holds(&w, &v), "{values:?}");
    }
}

#[test]
fn a_condition_written_another_way_means_the_same() {
    // Seen in test version 1: the click form wrote `! (pin)` as `!pin`, and the rule window
    // said "not applied yet" for the same rule.
    assert!(same("! (pin)", "!pin"));
    assert!(same("ip44  &&  usb", "(ip44 && usb)"));
    assert!(same("", "  "));
    assert!(!same("!pin", "pin"));
    assert!(!same("count > 1", "count > 2"));
}

/// Self-review: a list without spaces is a list, not a decimal comma.
#[test]
fn a_comma_in_a_list_separates_the_values() {
    assert!(yes("Anzahl in (1,2)"));
    assert!(yes("Anzahl in (1,2,3)"));
    assert!(yes("Anzahl ist eine von (2,3)"));
    assert!(!yes("Anzahl in (1,3)"));
    assert!(yes("Anzahl in (1,2) und Anzahl * 1,5 = 3"), "after the list a comma is a decimal comma again");
    assert!(yes("(Anzahl in (3,4)) oder 2,5 > 2"));
    assert_eq!(number("2,5 * 2", &socket()), Some(5.0));
}

#[test]
fn the_texts_of_a_condition_are_changed_and_the_rest_kept_as_written() {
    // Review R57.5: the values of a condition shown in the language of the user and back.
    let de = |t: &str| (t == "IP55 with hinged lid").then(|| "IP55 mit Klappdeckel".to_string());
    assert_eq!(retext_by("{Degree of protection} == \"IP55 with hinged lid\" && usb", de), "{Degree of protection} == \"IP55 mit Klappdeckel\" && usb");
    assert_eq!(retext_by("a == 'IP55 with hinged lid'", de), "a == \"IP55 mit Klappdeckel\"");
    assert_eq!(retext_by("a == \"IP44\"", de), "a == \"IP44\"");
    assert_eq!(retext_by("a == \"open", de), "a == \"open");
}

#[test]
fn an_expression_nested_too_deeply_is_refused_instead_of_overflowing_the_stack() {
    let deep = |open: &str, close: &str| format!("{}1{}", open.repeat(50_000), close.repeat(50_000));
    for src in [deep("(", ")"), deep("-", ""), deep("+", ""), deep("nicht ", ""), deep("!", ""), deep("1 + ", ""), deep("1 * ", ""), deep("1 und ", ""), deep("1 oder ", "")] {
        assert_eq!(parse(&src).map_err(|e| e.kind), Err(ErrorKind::TooDeep), "{}", &src[..20]);
        assert_eq!(check(&src, &[], true), vec![Problem::Syntax(parse(&src).unwrap_err())]);
    }
    let fine = format!("{}1{}", "(".repeat(MAX_DEPTH / 2), ")".repeat(MAX_DEPTH / 2));
    assert_eq!(parse(&fine).map(|e| e.eval(&socket()).num()), Ok(1.0));
    assert_eq!(parse(&format!("{}1", "-".repeat(MAX_DEPTH))).map(|e| e.eval(&socket()).num()), Ok(1.0));
    assert!(parse(&format!("{}1", "-".repeat(MAX_DEPTH + 1))).is_err());
    assert_eq!(Error { kind: ErrorKind::TooDeep, at: 0 }.template().0, "The expression is nested too deeply");
}
