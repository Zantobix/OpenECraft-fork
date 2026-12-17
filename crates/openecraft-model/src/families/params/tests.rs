use super::*;

#[test]
fn the_earth_pin_is_a_parameter_like_any_other() {
    // R53.1, B4.6: the constant `pin` is a fixed yes / no in the same list; the base family
    // has it off, the derived type E sets it on.
    let prj = Project::default();
    let f = of_family(&prj, "socket.schuko");
    let e = of_family(&prj, "socket.type_e");
    for (p, on) in [(f.get("pin"), NO), (e.get("pin"), YES)] {
        let p = p.expect("pin is a parameter");
        assert_eq!((&p.kind, p.role, p.default.as_str()), (&Kind::YesNo, Role::Fixed, on));
    }
    assert!(f.names().contains(&"pin".to_string()));
}

#[test]
fn options_become_choices_and_yes_no_with_stable_keys() {
    // B4.1, B4.2, B4.7: a group of options that exclude each other is one choice, required:
    // exactly one with its default, else at most one; any other option a yes / no.
    let prj = Project::default();
    let f = of_family(&prj, "socket.schuko");
    let mounting = f.get("mounting_style").expect("mounting style");
    assert_eq!((&mounting.kind, mounting.default.as_str()), (&Kind::Choice { exactly_one: true }, "flush"));
    assert_eq!(mounting.values.iter().map(|v| v.key.as_str()).collect::<Vec<_>>(), ["flush", "surface"]);
    let protection = f.get("degree_of_protection").expect("degree of protection");
    assert_eq!((&protection.kind, protection.default.as_str()), (&Kind::Choice { exactly_one: false }, ""));
    assert_eq!(protection.values[1].brings.properties.get("device.ip").map(String::as_str), Some("IP55"));
    assert_eq!(f.get("usb").map(|p| &p.kind), Some(&Kind::YesNo));
    assert_eq!(f.get("count").map(|p| &p.kind), Some(&Kind::Count { min: 1, max: 4 }));
    for k in COMPUTED {
        assert_eq!(f.get(k).map(|p| p.role), Some(Role::Computed), "{k}");
    }
    let outdoor = f.presets.iter().find(|p| p.key == "outdoor").expect("preset");
    assert_eq!(outdoor.values, BTreeMap::from([("degree_of_protection".to_string(), "ip55".to_string()), ("mounting_style".to_string(), "surface".to_string())]));
}

#[test]
fn variants_become_one_choice_with_the_parts_they_bring() {
    let prj = Project::default();
    let s = of_family(&prj, "switch");
    let t = s.get(TYPE).expect("type");
    assert_eq!(t.kind, Kind::Choice { exactly_one: true });
    assert!(t.values.len() >= 2 && t.values.iter().all(|v| !v.brings.part.is_empty()));
    assert_eq!(t.default, t.values[0].key);
}

#[test]
fn the_list_is_stored_and_read_back_unchanged() {
    let prj = Project::default();
    for f in crate::families::builtin() {
        let p = of_family(&prj, &f.key);
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Parameters>(&text).unwrap(), p, "{}", f.key);
    }
}

#[test]
fn every_name_the_built_in_families_use_is_a_parameter_or_a_value() {
    // B5.2: conditions and expressions see only the parameters. A base family draws with
    // what the families built on it bring (its inputs), so the families placed are checked.
    let prj = Project::default();
    for f in crate::families::builtin().iter().filter(|f| !crate::families::is_base(&prj, &f.key)) {
        let names = of_family(&prj, &f.key).names();
        let known: Vec<&str> = names.iter().map(String::as_str).collect();
        for b in crate::families::bodies_of(&prj, &f.key) {
            let when = openecraft_parts::expr::from_terms(&b.when);
            if !when.is_empty() {
                assert!(openecraft_parts::expr::check(&when, &known, false).is_empty(), "{} {}: {when}", f.key, b.name);
            }
            for n in [&b.repeat, &b.grow, &b.shift, &b.raise] {
                if !n.is_empty() {
                    assert!(openecraft_parts::expr::check(n, &known, true).is_empty(), "{} {}: {n}", f.key, b.name);
                }
            }
        }
    }
}

#[test]
fn a_key_of_a_name_is_stable_and_plain() {
    assert_eq!(key_of(" Degree of protection "), "degree_of_protection");
    assert_eq!(key_of("Montage-Art (UP/AP)"), "montage_art_up_ap");
}
