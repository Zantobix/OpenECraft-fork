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

/// The keys of the parameters of family `key`.
fn keys(prj: &Project, key: &str) -> Vec<String> {
    of_family(prj, key).list.into_iter().map(|p| p.key).collect()
}

#[test]
fn the_keys_of_a_copy_do_not_depend_on_the_language_it_was_copied_in() {
    // B4.7: a copy of a built-in family made in German named its group of the mounting style
    // `montageart`; keys are made once, in no language, and kept.
    use openecraft_i18n::Lang;
    let builtin = keys(&Project::default(), "socket.schuko");
    assert!(builtin.iter().any(|k| k == "mounting_style"), "{builtin:?}");
    for lang in [Lang::De, Lang::En, Lang::Fr] {
        let mut prj = Project::default();
        openecraft_i18n::with_lang(lang, || super::super::drawings::own(&mut prj, "socket.schuko").map(|_| ())).unwrap();
        assert_eq!(keys(&prj, "socket.schuko"), builtin, "{lang:?}");
        // Renamed, the group keeps its key; a device keeps its value.
        let group = prj.property_db.families[0].options.iter().find(|o| o.parameter == "mounting_style").map(|o| o.group.clone()).unwrap();
        super::super::drawings::rename_group(&mut prj, "socket.schuko", &group, "Montage").unwrap();
        assert_eq!(keys(&prj, "socket.schuko"), builtin, "{lang:?} renamed");
        let c = super::super::choice(&prj, "socket.schuko", "1", &["surface".into()]);
        assert_eq!(c.values.get("mounting_style").map(String::as_str), Some("surface"));
    }
}

#[test]
fn a_new_group_gets_a_key_of_its_own_that_stays() {
    let mut prj = Project::default();
    let f = super::super::drawings::own(&mut prj, "socket.schuko").unwrap();
    for o in f.options.iter_mut().filter(|o| o.key == "usb" || o.key == "spd") {
        o.group = "Extras".into();
    }
    super::super::drawings::sync(&mut prj, "socket.schuko").unwrap();
    let ks = keys(&prj, "socket.schuko");
    assert!(ks.iter().any(|k| k == "extras"), "{ks:?}");
    super::super::drawings::rename_group(&mut prj, "socket.schuko", "Extras", "Zubehör").unwrap();
    assert_eq!(keys(&prj, "socket.schuko"), ks);
}
