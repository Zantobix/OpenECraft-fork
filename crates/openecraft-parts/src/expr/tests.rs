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
