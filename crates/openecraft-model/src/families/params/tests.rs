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
        let group = form(&prj.property_db.families[0]).options.iter().find(|o| o.parameter == "mounting_style").map(|o| o.group.clone()).unwrap();
        super::super::drawings::rename_group(&mut prj, "socket.schuko", &group, "Montage").unwrap();
        assert_eq!(keys(&prj, "socket.schuko"), builtin, "{lang:?} renamed");
        let c = super::super::choice(&prj, "socket.schuko", "1", &["surface".into()]);
        assert_eq!(c.values.get("mounting_style").map(String::as_str), Some("surface"));
    }
}

#[test]
fn a_new_group_gets_a_key_of_its_own_that_stays() {
    let mut prj = Project::default();
    let mut f = super::super::drawings::own_form(&mut prj, "socket.schuko").unwrap();
    for o in f.options.iter_mut().filter(|o| o.key == "usb" || o.key == "spd") {
        o.group = "Extras".into();
    }
    drop(f);
    super::super::drawings::sync(&mut prj, "socket.schuko").unwrap();
    let ks = keys(&prj, "socket.schuko");
    assert!(ks.iter().any(|k| k == "extras"), "{ks:?}");
    super::super::drawings::rename_group(&mut prj, "socket.schuko", "Extras", "Zubehör").unwrap();
    assert_eq!(keys(&prj, "socket.schuko"), ks);
}

#[test]
fn the_parameter_list_is_the_stored_form_and_reads_back_without_loss() {
    // B4: a family stores its parameters as one list; variants, options, a number, groups,
    // defaults, constants, presets and combinations of the older form become it once and read
    // back as they were (the editor and the commands still work on that form).
    let lib = crate::families::library::FamilyLibrary::from_json(include_str!("../baseline/legacy/library.json")).unwrap();
    let raw: serde_json::Value = serde_json::from_str(include_str!("../baseline/legacy/library.json")).unwrap();
    let older: Vec<DeviceFamily> = serde_json::from_value(raw["families"].clone()).unwrap();
    assert!(older.iter().all(|f| f.parameters.is_empty()) && older.iter().any(|f| !f.old.is_empty()));
    for f in &older {
        let list = from_form(&f.old);
        assert_eq!(to_form(&list), f.old, "{}", f.key);
        assert_eq!(from_form(&to_form(&list)), list, "{}", f.key);
    }
    // Opened, a library keeps the list only, and written it has no field of the older form.
    let prj = lib.to_project();
    for f in &prj.property_db.families {
        assert!(f.old.is_empty() && !f.parameters.is_empty(), "{}", f.key);
        let text = serde_json::to_string(f).unwrap();
        for old in ["\"variants\"", "\"options\"", "\"required\"", "\"together\"", "\"defaults\"", "\"constants\"", "\"combinations\"", "\"count\":{"] {
            assert!(!text.contains(old), "{} {old}", f.key);
        }
    }
    // The built-in families are stored as lists too and read back the same.
    for f in crate::families::builtin() {
        assert!(f.old.is_empty(), "{}", f.key);
        assert_eq!(from_form(&to_form(&f.parameters)), f.parameters, "{}", f.key);
    }
}

#[test]
fn a_change_through_the_older_form_is_stored_in_the_list() {
    // B4, step 3: the code that changes variants and options writes the list.
    let mut prj = Project::default();
    let k = crate::families::drawings::add_option(&mut prj, "socket.schuko", "Night light").unwrap();
    let f = crate::families::get(&prj, "socket.schuko").unwrap();
    assert!(f.old.is_empty());
    let p = f.parameters.list.iter().find(|p| p.key == k).expect("a yes / no of its own");
    assert_eq!((&p.kind, p.name.as_str()), (&Kind::YesNo, "Night light"));
    assert!(crate::families::options(&prj, "socket.schuko").iter().any(|(_, o)| o.key == k));
}

#[test]
fn a_change_on_the_list_gives_what_the_older_form_gave() {
    // B21: the code changes the list itself. Every change on the list (fixed numbers, defaults,
    // the number of pieces, renaming and taking away values) stores what the same change
    // through the form of variants and options stored, for every family of the library in the
    // older forms and every built-in family.
    let raw: serde_json::Value = serde_json::from_str(include_str!("../baseline/legacy/library.json")).unwrap();
    let older: Vec<DeviceFamily> = serde_json::from_value(raw["families"].clone()).unwrap();
    let lists: Vec<Parameters> = older.iter().map(|f| from_form(&f.old)).chain(crate::families::builtin().iter().map(|f| f.parameters.clone())).collect();
    let check = |list: &Parameters, what: &str, on_list: &dyn Fn(&mut Parameters), on_form: &dyn Fn(&mut OldForm)| {
        let mut a = list.clone();
        on_list(&mut a);
        let mut o = to_form(list);
        on_form(&mut o);
        if !what.starts_with("no ") {
            // Which choices are always chosen and which are folders is a set.
            let sorted = |mut o: OldForm| {
                o.required.sort();
                o.together.sort();
                o
            };
            assert_eq!(sorted(to_form(&a)), sorted(o.clone()), "{what}");
        }
        let b = from_form(&o);
        if what.starts_with("no ") {
            // The older form kept a value taken away in its presets (as a yes / no of its own);
            // the list forgets it there.
            assert_eq!(a.list, b.list, "{what}");
        } else {
            assert_eq!(a, b, "{what}");
        }
    };
    let mut seen = [0; 7];
    for list in &lists {
        let o = to_form(list);
        assert_eq!(list.constants(), o.constants);
        assert_eq!(list.required(), o.required);
        assert_eq!(list.defaults(), o.defaults);
        assert_eq!(list.together(), o.together);
        assert_eq!(list.count(), o.count);
        check(list, "new constant", &|p| p.set_constant("zz", 2.5), &|o| {
            o.constants.insert("zz".into(), 2.5);
        });
        for name in o.constants.keys() {
            seen[0] += 1;
            check(list, "constant", &|p| p.set_constant(name, 7.0), &|o| {
                o.constants.insert(name.clone(), 7.0);
            });
            check(list, "no constant", &|p| assert!(p.remove_constant(name)), &|o| {
                o.constants.remove(name);
            });
        }
        let groups: Vec<String> = o.options.iter().map(|x| x.group.clone()).filter(|g| !g.is_empty() && !o.together.contains(g)).chain(o.required.iter().cloned()).collect();
        for g in &groups {
            seen[1] += 1;
            let first = o.options.iter().find(|x| &x.group == g).map(|x| x.key.clone()).unwrap_or_default();
            check(list, "default", &|p| p.set_default(g, &first), &|o| {
                o.defaults.insert(g.clone(), first.clone());
            });
            check(list, "no default", &|p| p.set_default(g, ""), &|o| {
                o.defaults.remove(g);
            });
        }
        for key in o.variants.iter().map(|v| &v.key).chain(o.options.iter().map(|x| &x.key)) {
            seen[2] += 1;
            check(list, "rename", &|p| p.rename(key, "Other"), &|o| {
                o.variants.iter_mut().filter(|v| &v.key == key).for_each(|v| v.name = "Other".into());
                o.options.iter_mut().filter(|x| &x.key == key).for_each(|x| x.name = "Other".into());
            });
        }
        let forgets = |key: &str| {
            let mut p = list.clone();
            p.remove_value(key);
            p.sets.iter().map(|s| &s.values).chain(p.presets.iter().map(|p| &p.values)).all(|m| m.iter().all(|(k, v)| k != key && v != key))
        };
        for key in o.options.iter().map(|x| &x.key) {
            seen[3] += 1;
            assert!(forgets(key), "{key}");
            check(list, "no option", &|p| p.remove_value(key), &|o| o.options.retain(|x| &x.key != key));
        }
        for key in o.variants.iter().map(|v| &v.key) {
            seen[4] += 1;
            assert!(forgets(key), "{key}");
            check(list, "no variant", &|p| p.remove_value(key), &|o| o.variants.retain(|v| &v.key != key));
        }
        let folders: Vec<String> = groups.iter().chain(o.together.iter()).cloned().collect();
        for g in &folders {
            seen[6] += 1;
            let first = o.options.iter().find(|x| &x.group == g).map(|x| x.key.clone()).unwrap_or_default();
            for (now, d) in [(Some(true), first.clone()), (Some(false), String::new()), (Some(false), first.clone()), (None, String::new())] {
                check(list, "kind", &|p| p.set_group_kind(g, now, &d), &|o| {
                    o.required.retain(|x| x != g);
                    o.together.retain(|x| x != g);
                    match now {
                        Some(true) => o.required.push(g.clone()),
                        None => o.together.push(g.clone()),
                        Some(false) => {}
                    }
                    o.defaults.remove(g);
                    if !d.is_empty() && now.is_some() {
                        o.defaults.insert(g.clone(), d.clone());
                    }
                });
            }
        }
        let c = Count { name: "Pieces".into(), max: 3, min: 1, default: 2, ..Default::default() };
        check(list, "count", &|p| p.set_count(&c), &|o| o.count = Some(c.clone()));
        if o.count.is_some() {
            seen[5] += 1;
            check(list, "no count", &|p| p.remove_count(), &|o| o.count = None);
        }
    }
    assert!(seen.iter().all(|n| *n > 0), "{seen:?}");
}
