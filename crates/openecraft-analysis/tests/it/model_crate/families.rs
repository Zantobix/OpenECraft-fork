#![allow(unused_imports)]
use openecraft_core::families::*;
// uses of the module
use openecraft_core::model::*;
use openecraft_core::model::families::*;
use openecraft_core::model::panel::PanelItem;
use openecraft_core::symbols::{Func, LayerRole, Prim, SymbolLayer};
use openecraft_core::symlib::{UserPin, UserSymbol};
use openecraft_core::families::{editable, get, options, variants};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_core::installation;

fn variant(key: &str, name: &str, part: &str, plan_symbol: &str) -> Variant {
    Variant { key: key.into(), name: name.into(), part: part.into(), plan_symbol: plan_symbol.into(), schematic_symbol: String::new(), values: Default::default() }
}

fn option(key: &str, name: &str, mark: &str, variants: &[&str]) -> FamilyOption {
    FamilyOption { key: key.into(), name: name.into(), mark: mark.into(), accessory: String::new(), change: false, variants: variants.iter().map(|v| v.to_string()).collect(), values: Default::default(), group: String::new(), parameter: String::new() }
}

fn combination(variant: &str, options: &[&str], part: &str) -> Combination {
    Combination { variant: variant.into(), options: options.iter().map(|o| o.to_string()).collect(), part: part.into() }
}

/// The options of a device without their order (a device keeps them by parameter, B26).
fn set(v: Vec<String>) -> std::collections::BTreeSet<String> {
    v.into_iter().collect()
}

fn opts(o: &[&str]) -> Vec<String> {
    o.iter().map(|s| s.to_string()).collect()
}

#[test]
fn built_in_variants_are_installation_parts_with_symbols() {
    let prj = Project::default();
    for f in builtin() {
        validate(&prj, f).unwrap_or_else(|e| panic!("{}: {e}", f.key));
        let fo = f.older_form();
        let parts = fo.variants.iter().map(|v| (&v.part, &v.plan_symbol)).chain(fo.combinations.iter().map(|c| (&c.part, &c.part)));
        for (part, sym) in parts {
            let p = installation::find_part(&prj, part).unwrap_or_else(|| panic!("{part} of {} missing", f.key));
            if sym != part && !sym.is_empty() {
                assert!(prj.symbol(sym).is_some(), "{sym} of {}", f.key);
            }
            // A family of the installation (with plan symbols) is one of installation parts.
            if f.older_form().variants.iter().any(|v| !v.plan_symbol.is_empty()) {
                assert!(installation::kind_of(&p).is_some(), "{part} is no installation part");
            }
        }
        for v in f.older_form().variants.iter().filter(|v| !v.schematic_symbol.is_empty()) {
            assert!(prj.symbol(&v.schematic_symbol).is_some(), "{} of {}", v.schematic_symbol, f.key);
        }
        // Every variant is reached by itself, every combination by its options.
        for v in &f.older_form().variants {
            assert_eq!(resolve(&prj, &f.key, &v.key, &[]).map(|r| r.part), Ok(v.part.clone()), "{}", f.key);
        }
        for c in &f.older_form().combinations {
            assert_eq!(resolve(&prj, &f.key, &c.variant, &c.options).map(|r| r.part), Ok(c.part.clone()), "{}", f.key);
        }
    }
}

#[test]
fn a_family_takes_over_the_texts_variants_and_options_of_its_base() {
    let prj = Project::default();
    assert_eq!(lineage(&prj, "socket.schuko").iter().map(|f| f.key.as_str()).collect::<Vec<_>>(), ["socket.schuko", "socket"]);
    assert!(texts(&prj, "socket.cee").contains(&"Fridge".to_string()));
    let mut prj = Project::default();
    let base = openecraft_core::families::params::with_form(DeviceFamily {
        key: "user.base".into(),
        name: "Base".into(),
        ..Default::default()
    }, OldForm { variants: vec![variant("a", "A", "GEN.SOCKET-F-UP", "")], options: vec![option("spd", "Surge protection", "SPD", &[])], ..Default::default() });
    define(&mut prj, base).unwrap();
    // The child adds a variant and replaces the base's one of the same key.
    let child = openecraft_core::families::params::with_form(DeviceFamily { key: "user.child".into(), name: "Child".into(), parent: "user.base".into(), ..Default::default() }, OldForm { variants: vec![variant("a", "A2", "GEN.SOCKET-F-2X-UP", ""), variant("b", "B", "GEN.SOCKET-F-USB-UP", "")], ..Default::default() });
    define(&mut prj, child).unwrap();
    assert_eq!(variants(&prj, "user.child").len(), 2);
    assert_eq!(resolve(&prj, "user.child", "a", &[]).unwrap().part, "GEN.SOCKET-F-2X-UP");
    let r = resolve(&prj, "user.child", "b", &opts(&["spd"])).unwrap();
    assert_eq!((r.part.as_str(), r.marks.clone()), ("GEN.SOCKET-F-USB-UP", vec!["SPD".to_string()]));
    // A base cannot go while a family builds on it.
    assert!(remove(&mut prj, "user.base").is_err());
}

#[test]
fn a_variant_with_options_is_its_combination_or_its_part_with_accessories() {
    let prj = Project::default();
    let r = resolve(&prj, "socket.schuko", "", &[]).unwrap();
    assert_eq!((r.variant.as_str(), r.part.as_str(), r.marks.len()), ("1", "GEN.SOCKET-F-UP", 0));
    assert_eq!(resolve(&prj, "socket.schuko", "4", &[]).unwrap().part, "GEN.SOCKET-F-4X-UP");
    // The hinged lid is part of the degree of protection (R31.8).
    assert!(resolve(&prj, "socket.schuko", "1", &opts(&["lid"])).is_err());
    let lid = resolve(&prj, "socket.schuko", "1", &opts(&["ip44"])).unwrap();
    assert_eq!((lid.part.as_str(), lid.marks.clone()), ("GEN.SOCKET-F-IP44-LID-UP", Vec::<String>::new()));
    // Degree of protection, USB charger and surge protection fit every number of outlets:
    // the order number pattern names the part of each combination.
    assert_eq!(resolve(&prj, "socket.schuko", "2", &opts(&["ip44"])).unwrap().part, "GEN.SOCKET-F-IP44-LID-2X-UP");
    let all = resolve(&prj, "socket.schuko", "3", &opts(&["ip44", "usb", "spd"])).unwrap();
    assert_eq!((all.part.as_str(), all.marks.clone(), all.accessories.len()), ("GEN.SOCKET-F-IP44-LID-USB-SPD-3X-UP", Vec::<String>::new(), 0));
    for v in ["1", "2", "3", "4"] {
        for o in [&[][..], &["ip44"], &["ip55"], &["usb"], &["spd"], &["ip44", "usb"], &["ip55", "spd"], &["usb", "spd"], &["ip44", "usb", "spd"]] {
            let r = resolve(&prj, "socket.schuko", v, &opts(o)).unwrap();
            assert!(openecraft_core::parts::catalog().iter().any(|p| p.number == r.part), "{v} {o:?}: {}", r.part);
            // Back from the part to the variant and options.
            let c = of_part(&prj, &r.part).unwrap();
            assert_eq!((c.family.as_str(), c.variant(), set(c.options())), ("socket.schuko", v, set(opts(o))));
        }
    }
    assert!(resolve(&prj, "socket.schuko", "1", &opts(&["nope"])).is_err());
    assert!(resolve(&prj, "socket.schuko", "9", &[]).is_err());
    assert!(resolve(&prj, "nope", "", &[]).is_err());
    // An option without a combination: the variant's part and the option's accessory.
    let mut prj = Project::default();
    let mut f = derive(&prj, builtin_family("socket.schuko").unwrap());
    f.older_form_mut().options.push(FamilyOption { key: "box".into(), name: "Box".into(), mark: "BOX".into(), accessory: "GEN.JBOX-UP".into(), change: false, variants: Vec::new(), values: Default::default(), group: String::new(), parameter: String::new() });
    let key = f.key.clone();
    define(&mut prj, f).unwrap();
    let r = resolve(&prj, &key, "2", &opts(&["box"])).unwrap();
    assert_eq!((r.part.as_str(), r.accessories.clone()), ("GEN.SOCKET-F-2X-UP", vec!["GEN.JBOX-UP".to_string()]));
}

#[test]
fn a_part_knows_its_family() {
    let prj = Project::default();
    let c = of_part(&prj, "GEN.SW-2WAY-UP").unwrap();
    assert_eq!((c.family.as_str(), c.variant()), ("switch", "two_way"));
    let c = of_part(&prj, "GEN.SOCKET-F-USB-UP").unwrap();
    assert_eq!((c.variant(), c.options()), ("1", vec!["usb".to_string()]));
    assert!(of_part(&prj, "GEN.JBOX-UP").is_none());
    // A project family that has a part as a variant comes before a built-in family that
    // has it as a combination (one row per family in the installation menu).
    let mut prj = Project::default();
    let own = openecraft_core::families::params::with_form(DeviceFamily { key: "user.outdoor".into(), name: "Outdoor".into(), ..Default::default() }, OldForm { variants: vec![variant("1", "1", "GEN.SOCKET-F-LID-UP", "")], ..Default::default() });
    define(&mut prj, own).unwrap();
    assert_eq!(of_part(&prj, "GEN.SOCKET-F-LID-UP").map(|c| c.family), Some("user.outdoor".to_string()));
    assert!(of_part(&prj, "").is_none());
}

#[test]
fn wrong_definitions_are_refused() {
    let mut prj = Project::default();
    let ok = openecraft_core::families::params::with_form(DeviceFamily { key: "user.a".into(), name: "A".into(), ..Default::default() }, OldForm { variants: vec![variant("1", "1", "GEN.SOCKET-F-UP", "")], options: vec![option("x", "X", "", &["1"])], ..Default::default() });
    define(&mut prj, ok.clone()).unwrap();
    for bad in [
        DeviceFamily { key: String::new(), ..ok.clone() },
        DeviceFamily { parent: "user.a".into(), ..ok.clone() },
        DeviceFamily { parent: "nope".into(), ..ok.clone() },
        openecraft_core::families::params::with_form(ok.clone(), OldForm { variants: vec![variant("1", "1", "GEN.SOCKET-F-UP", ""), variant("1", "2", "GEN.SOCKET-F-UP", "")], ..Default::default() }),
        openecraft_core::families::params::with_form(ok.clone(), OldForm { variants: vec![variant("1", "1", "GEN.SOCKET-F-UP", "nope")], ..Default::default() }),
        openecraft_core::families::params::with_form(ok.clone(), OldForm { options: vec![option("x", "X", "", &["9"])], ..Default::default() }),
        openecraft_core::families::params::with_form(ok.clone(), OldForm { options: vec![option("x", "X", "", &[]), option("x", "Y", "", &[])], ..Default::default() }),
        openecraft_core::families::params::with_form(ok.clone(), OldForm { combinations: vec![combination("9", &[], "GEN.SOCKET-F-UP")], ..Default::default() }),
        openecraft_core::families::params::with_form(ok.clone(), OldForm { combinations: vec![combination("1", &["y"], "GEN.SOCKET-F-UP")], ..Default::default() }),
        openecraft_core::families::params::with_form(ok.clone(), OldForm { combinations: vec![combination("1", &["x"], "")], ..Default::default() }),
    ] {
        assert!(define(&mut prj, bad.clone()).is_err(), "{bad:?}");
    }
    // A base that leads back to the family.
    define(&mut prj, DeviceFamily { key: "user.b".into(), parent: "user.a".into(), ..ok.clone() }).unwrap();
    assert!(define(&mut prj, DeviceFamily { parent: "user.b".into(), ..ok.clone() }).is_err());
    assert_eq!(prj.property_db.families.len(), 2);
    // A variant without a part yet is placed with a generic part of the family (review R48 M4).
    define(&mut prj, openecraft_core::families::params::with_form(DeviceFamily { key: "user.c".into(), ..ok.clone() }, OldForm { variants: vec![variant("1", "1", "", "")], ..Default::default() })).unwrap();
    assert_eq!(resolve(&prj, "user.c", "1", &[]).unwrap().part, "user.c.1");
}

#[test]
fn project_families_go_into_property_libraries() {
    let mut prj = Project::default();
    let light = derive(&prj, builtin_family("light").unwrap());
    define(&mut prj, light).unwrap();
    let json = prj.property_db.to_json();
    let mut other = Project::default();
    assert_eq!(other.property_db.merge(openecraft_core::model::properties::Library::from_json(&json).unwrap(), 0), 1);
    assert_eq!(other.property_db.families[0].key, "user.light");
    assert!(get(&other, "user.light").is_some_and(|f| !f.builtin));
    // An item without a choice writes nothing.
    let it = PanelItem::default();
    assert!(!serde_json::to_string(&it).unwrap().contains("family"));
}

#[test]
fn a_derived_or_changed_built_in_family_keeps_the_names_and_shows_them_translated() {
    // Fund F1 (P18, B5): stored as the built-in family names them (its rules do so), shown in
    // the language shown.
    let mut prj = Project::default();
    let f = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || derive(&prj, builtin_family("socket.schuko").unwrap()));
    assert_eq!(f.older_form().count.as_ref().unwrap().name, "Count");
    assert!(!f.builtin);
    let fo = f.older_form();
    let usb = fo.options.iter().find(|o| o.key == "usb").unwrap();
    assert_eq!(usb.name, "USB charger");
    assert_eq!(openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || name_of(&f, &usb.name)), "USB-Ladegerät");
    assert_eq!(openecraft_i18n::with_lang(openecraft_i18n::Lang::Fr, || name_of(&f, &usb.name)), openecraft_i18n::translate("USB charger", openecraft_i18n::Lang::Fr));
    // A built-in family changed in the project keeps its key and can be reset.
    let mut own = editable(builtin_family("light").unwrap());
    own.older_form_mut().variants.pop();
    define(&mut prj, own).unwrap();
    assert!(overrides_builtin(&prj, "light"));
    assert_eq!(variants(&prj, "light").len(), 2);
    assert_eq!(remove(&mut prj, "light"), Ok(true));
    assert_eq!(variants(&prj, "light").len(), 3);
}

#[test]
fn a_device_of_a_distribution_board_changes_its_variant() {
    use openecraft_core::model::{DeviceData, Page, PageKind, SymbolInst};
    let mut prj = Project::default();
    prj.parts.push(openecraft_core::parts::catalog().iter().find(|p| p.number == "GEN.MCB-1P-B16").unwrap().clone());
    prj.devices.insert("-F1".into(), DeviceData { parts: vec![openecraft_core::parts::PartRef { number: "GEN.MCB-1P-B16".into(), ..Default::default() }], ..Default::default() });
    let mut page = Page::new(1, "1", "", PageKind::Schematic);
    page.symbols.push(SymbolInst { id: 1, sym: "cb1".into(), tag: "-F1".into(), pins: vec!["L1".into(), "L1'".into()], ..Default::default() });
    page.symbols.push(SymbolInst { id: 2, sym: "coil".into(), tag: "-F1".into(), ..Default::default() });
    prj.pages.push(page);
    assert_eq!(of_device(&prj, "-F1").family, "mcb");
    let c = choice(&prj, "mcb", "3p", &opts(&["aux"]));
    let n = set_device(&mut prj, "-F1", c).unwrap();
    assert_eq!(n, 1);
    let d = &prj.devices["-F1"];
    assert_eq!(d.parts.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["GEN.MCB-3P-B16", "GEN.MCB-AUX-1CO"]);
    assert_eq!((d.family.variant(), of_device(&prj, "-F1").variant()), ("3p", "3p"));
    let s = &prj.pages.last().unwrap().symbols;
    // Drawn with the drawing of the built-in family (concept v2 step 7), its pins those of cb3.
    assert_eq!(s[0].sym, "user:builtin:mcb:schematic#3p+aux");
    assert_eq!(s[0].pins.len(), prj.symbol("cb3").unwrap().pins.len());
    assert_eq!(s[1].sym, "coil", "a symbol of another kind stays");
    // Back to one pole without the auxiliary switch.
    let c = choice(&prj, "mcb", "1p", &[]);
    set_device(&mut prj, "-F1", c).unwrap();
    assert_eq!(prj.devices["-F1"].parts.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["GEN.MCB-1P-B16"]);
    assert_eq!(prj.pages.last().unwrap().symbols[0].sym, "user:builtin:mcb:schematic#1p");
    assert!(set_device(&mut prj, "-F9", FamilyChoice { family: "mcb".into(), ..Default::default() }).is_err());
}

#[test]
fn values_go_down_from_the_family_to_its_variants_options_and_devices() {
    use openecraft_core::model::DeviceData;
    use openecraft_core::properties::{self, Object, Origin};
    let mut prj = Project::default();
    let mut f = editable(get(&prj, "mcb").unwrap());
    f.values.insert("device.rated_voltage".into(), "230 V".into());
    f.values.insert("device.manufacturer_note".into(), "generic".into());
    f.older_form_mut().variants.iter_mut().find(|v| v.key == "3p").unwrap().values.insert("device.rated_voltage".into(), "400 V".into());
    f.older_form_mut().options.iter_mut().find(|o| o.key == "aux").unwrap().values.insert("device.manufacturer_note".into(), "with auxiliary switch".into());
    define(&mut prj, f).unwrap();
    // The family's own, then the variant's over it, then the options'.
    let v = values(&prj, "mcb", "1p", &[]);
    assert_eq!(v["device.rated_voltage"], ("230 V".to_string(), ValueFrom::Family("mcb".into())));
    let v = values(&prj, "mcb", "3p", &opts(&["aux"]));
    assert_eq!(v["device.rated_voltage"], ("400 V".to_string(), ValueFrom::Variant("3p".into())));
    assert_eq!(v["device.manufacturer_note"].1, ValueFrom::Option("aux".into()));
    assert_eq!(ValueFrom::Variant("3p".into()).describe(&prj, "mcb"), "Variant 3-pole");
    // A device of the family takes them, unless it sets its own.
    prj.devices.insert("-F1".into(), DeviceData { family: choice(&prj, "mcb", "3p", &[]), ..Default::default() });
    let dev = Object::Device("-F1".into());
    assert_eq!(properties::get(&prj, &dev, "device.rated_voltage"), "400 V");
    assert_eq!(properties::origin(&prj, &dev, "device.rated_voltage"), Origin::Family);
    properties::set(&mut prj, &dev, "device.rated_voltage", "24").unwrap();
    assert_eq!(properties::get(&prj, &dev, "device.rated_voltage"), "24");
    assert_eq!(properties::origin(&prj, &dev, "device.rated_voltage"), Origin::Stored);
    // A device without a family is as before.
    assert_eq!(device_value(&prj, "-F9", "device.rated_voltage"), None);
}

#[test]
fn an_order_number_pattern_names_the_product_of_a_combination() {
    let p = "0188{variant:1=03,2=10}{usb?=U}{lid?=-IP44|}";
    assert_eq!(product_number(p, "1", &[]), "018803");
    assert_eq!(product_number(p, "2", &opts(&["usb", "lid"])), "018810U-IP44");
    assert_eq!(product_number("X{variant}-{nope", "3", &[]), "X3-{nope");
    // The family's pattern names a part the project has: that part is the product.
    let mut prj = Project::default();
    let mut f = editable(get(&prj, "socket.schuko").unwrap());
    f.pattern = "GIRA-0188{variant:1=03,2=10}{usb?=U}".into();
    f.older_form_mut().options.iter_mut().for_each(|o| o.variants.clear());
    define(&mut prj, f).unwrap();
    let base = openecraft_core::parts::catalog().iter().find(|x| x.number == "GEN.SOCKET-F-2X-UP").unwrap().clone();
    prj.parts.push(openecraft_core::parts::Part { number: "GIRA-018810U".into(), ..base });
    let r = resolve(&prj, "socket.schuko", "2", &opts(&["usb"])).unwrap();
    assert_eq!((r.part.as_str(), r.number.as_deref()), ("GIRA-018810U", Some("GIRA-018810U")));
    assert!(r.accessories.is_empty(), "the product has the option");
    // No part of that number yet: the generic part, the number told.
    let r = resolve(&prj, "socket.schuko", "1", &[]).unwrap();
    assert_eq!((r.part.as_str(), r.number.as_deref()), ("GEN.SOCKET-F-UP", Some("GIRA-018803")));
}

#[test]
fn options_of_a_group_exclude_each_other() {
    let mut prj = Project::default();
    let mut f = editable(get(&prj, "socket.schuko").unwrap());
    for o in f.older_form_mut().options.iter_mut() {
        o.group = "cover".into();
        o.variants.clear();
    }
    define(&mut prj, f).unwrap();
    assert!(resolve(&prj, "socket.schuko", "1", &opts(&["ip44", "usb"])).is_err());
    // Switching one on takes the other of its group off.
    assert_eq!(switch_option(&prj, "socket.schuko", &opts(&["ip44"]), "usb", true), opts(&["usb"]));
    assert_eq!(switch_option(&prj, "socket.schuko", &opts(&["ip44"]), "ip44", false), Vec::<String>::new());
}

#[test]
fn a_product_series_chosen_for_the_project_names_the_parts_of_its_devices() {
    let mut prj = Project::default();
    // The overview: every variant alone and with each option that fits, per series.
    let rows = products(&prj, "socket.schuko");
    let single = rows.iter().find(|r| r.variant == "1" && r.options.is_empty()).unwrap();
    assert_eq!(single.generic, "GEN.SOCKET-F-UP");
    assert_eq!(single.series, vec![("GEN.SOCKET-F-UP".to_string(), true)]);
    let lid = rows.iter().find(|r| r.variant == "1" && r.options == ["ip44"]).unwrap();
    assert_eq!(lid.series[0], ("GEN.SOCKET-F-IP44-LID-UP".to_string(), true));
    // A series of the project's own: its numbers have no parts yet.
    let mut f = editable(get(&prj, "socket.schuko").unwrap());
    f.series.push(ProductSeries { key: "x".into(), name: "X".into(), manufacturer: "Maker".into(), pattern: "X-{variant}".into() });
    prj.property_db.families.push(f);
    let rows = products(&prj, "socket.schuko");
    assert_eq!(rows[0].series[1], ("X-1".to_string(), false));
    assert!(installation::set_series(&mut prj, "socket.schuko", "nope").is_err());
    assert_eq!(installation::set_series(&mut prj, "socket.schuko", "generic"), Ok(0));
    assert_eq!(chosen_series(&prj, "socket.schuko").map(|s| s.key.as_str()), Some("generic"));
    // Built-in series are named in the language shown.
    assert_eq!(openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || series_names(&prj, "switch")), vec![("generic".to_string(), "Generische Serie".to_string())]);
    // The switch's series gives the generic parts of every variant.
    assert!(products(&prj, "switch").iter().all(|r| r.series.iter().all(|(_, ok)| *ok)), "{:?}", products(&prj, "switch"));
}

#[test]
fn every_family_is_a_closed_entry_stable_under_a_repeated_save() {
    // Each family on its own (variants, options, series and drawings by key) reads back
    // as it was, and a second save writes the same text: ready to become one library
    // file per entry.
    let mut prj = Project::default();
    let light = derive(&prj, builtin_family("light").unwrap());
    define(&mut prj, light).unwrap();
    for f in builtin().iter().chain(prj.property_db.families.iter()) {
        let json = serde_json::to_string_pretty(f).unwrap();
        let mut back: openecraft_core::model::families::DeviceFamily = serde_json::from_str(&json).unwrap();
        // Built-in or not is known by the program, not stored.
        back.builtin = f.builtin;
        assert_eq!(&back, f, "{}", f.key);
        assert_eq!(serde_json::to_string_pretty(&back).unwrap(), json, "{}", f.key);
    }
}

#[test]
fn a_family_has_its_variant_and_options_as_typed_parameters() {
    let mut prj = Project::default();
    // A family of its own with a group of options that exclude each other.
    let mut f = derive(&prj, builtin_family("socket.schuko").unwrap());
    f.key = "user.socket".into();
    f.older_form_mut().options.push(FamilyOption { key: "white".into(), name: "White".into(), group: "colour".into(), ..Default::default() });
    f.older_form_mut().options.push(FamilyOption { key: "black".into(), name: "Black".into(), group: "colour".into(), ..Default::default() });
    define(&mut prj, f).unwrap();
    let ps = params::of_device(&prj, "user.socket");
    let keys: Vec<&str> = ps.iter().map(|p| p.key.as_str()).collect();
    // The number of outlets first (a number, R31.1), the product series last (R31.3).
    assert_eq!(keys, ["count", "degree_of_protection", "usb", "spd", "mounting_style", "colour", "product"]);
    assert_eq!((&ps[0].kind, ps[0].default.as_str()), (&params::Kind::Count { min: 1, max: 4 }, "1"));
    assert_eq!((&ps[2].kind, ps[2].default.as_str()), (&params::Kind::YesNo, "no"));
    let keys_of = |p: &params::Parameter| p.choices().into_iter().map(|(k, _)| k).collect::<Vec<_>>();
    assert_eq!(keys_of(&ps[1]), ["", "ip44", "ip55"]);
    // A socket outlet is always flush- or surface-mounted: no "none".
    assert_eq!(keys_of(&ps[4]), ["flush", "surface"]);
    assert_eq!(ps[4].default, "flush");
    assert_eq!(keys_of(&ps[6])[0], "");
    assert_eq!(keys_of(&ps[5]), ["", "white", "black"]);
    // Values to a choice and back.
    let values = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<std::collections::BTreeMap<_, _>>();
    let c = choice_from_values(&prj, "user.socket", &values(&[("variant", "1"), ("usb", "yes"), ("colour", "black")])).unwrap();
    assert_eq!((c.variant(), set(c.options())), ("1", set(opts(&["usb", "black"]))));
    assert_eq!(values_of(&prj, &c), values(&[("count", "1"), ("degree_of_protection", ""), ("usb", "yes"), ("spd", "no"), ("mounting_style", "flush"), ("colour", "black"), ("product", "")]));
    // The number and the mounting style by value (the parameter by its key or its name); the
    // first of a required group stays unnamed.
    let two = with_values(&prj, &c, &values(&[("count", "2"), ("Mounting style", "surface")])).unwrap();
    assert_eq!((two.variant(), set(two.options())), ("2", set(opts(&["usb", "surface", "black"]))));
    let back = with_values(&prj, &two, &values(&[("Mounting style", "flush"), ("product", "generic")])).unwrap();
    assert_eq!((set(back.options()), back.series.as_str()), (set(opts(&["usb", "black"])), "generic"));
    assert!(with_values(&prj, &c, &values(&[("count", "5")])).is_err());
    // Set by name, the others stay; another colour replaces the one before.
    let c = with_values(&prj, &FamilyChoice { text: "Cooker".into(), ..c }, &values(&[("colour", "white"), ("usb", "false")])).unwrap();
    assert_eq!((c.options(), c.text.as_str()), (opts(&["white"]), "Cooker"));
    // Nothing chosen: the defaults.
    assert_eq!(values_of(&prj, &FamilyChoice { family: "user.socket".into(), ..Default::default() })["count"], "1");
    // Unknown parameters and values are refused.
    assert!(choice_from_values(&prj, "user.socket", &values(&[("size", "2")])).is_err());
    assert!(choice_from_values(&prj, "user.socket", &values(&[("variant", "9")])).is_err());
    assert!(choice_from_values(&prj, "user.socket", &values(&[("usb", "maybe")])).is_err());
    assert!(choice_from_values(&prj, "nope", &values(&[])).is_err());
}

#[test]
fn a_base_family_is_not_placed_and_new_families_come_from_others() {
    let mut prj = Project::default();
    // The plain socket outlet groups the socket outlets: no variant, not placed.
    assert!(is_base(&prj, "socket") && !placeable(&prj, "socket"));
    // Type F and type E are placed; type F is the base of type E (review R56.13).
    assert!(placeable(&prj, "socket.schuko") && is_base(&prj, "socket.schuko"));
    assert!(placeable(&prj, "socket.type_e") && !is_base(&prj, "socket.type_e"));
    // A copy has everything of its original, named apart.
    let copy = new_from(&mut prj, "socket.schuko", false).unwrap();
    let f = get(&prj, &copy).unwrap();
    assert!(!f.builtin && f.parent == "socket" && f.older_form().options.len() == 6 && f.name.contains("(copy)"), "{f:?}");
    assert_eq!(resolve(&prj, &copy, "2", &opts(&["usb"])).unwrap().part, "GEN.SOCKET-F-USB-2X-UP");
    // One built on it inherits its variants and options, and makes it a base family.
    let child = new_from(&mut prj, "socket.schuko", true).unwrap();
    assert_ne!(child, copy);
    let f = get(&prj, &child).unwrap();
    assert!(f.older_form().variants.is_empty() && f.parent == "socket.schuko");
    assert_eq!(variants(&prj, &child).len(), 4);
    assert!(is_base(&prj, "socket.schuko") && placeable(&prj, "socket.schuko"));
    assert!(new_from(&mut prj, "nope", true).is_err());
}


#[test]
fn a_changed_built_in_family_keeps_its_place_in_the_list() {
    let mut prj = Project::default();
    let before: Vec<String> = all(&prj).iter().map(|f| f.key.clone()).collect();
    let mut f = editable(builtin_family("socket.schuko").unwrap());
    f.name = "Mine".into();
    define(&mut prj, f).unwrap();
    let after: Vec<String> = all(&prj).iter().map(|f| f.key.clone()).collect();
    assert_eq!(before, after);
    assert_eq!(all(&prj).iter().find(|f| f.key == "socket.schuko").unwrap().name, "Mine");
}

#[test]
fn a_version_of_a_built_in_family_made_from_an_older_one_offers_the_newer() {
    // R29.1: a library made before the socket outlet got its options shows them after
    // taking over the built-in family; a version made from it as it is now does not ask.
    let mut prj = Project::default();
    define(&mut prj, editable(builtin_family("socket.schuko").unwrap())).unwrap();
    assert!(!builtin_newer(&prj, "socket.schuko"));
    // An older version: only the lid, for the single outlet, and no mark.
    let mut old = editable(builtin_family("socket.schuko").unwrap());
    old.origin.clear();
    old.older_form_mut().options.truncate(1);
    old.older_form_mut().presets.clear();
    old.older_form_mut().options[0].variants = vec!["1".into()];
    define(&mut prj, old).unwrap();
    let sym = drawings::ensure(&mut prj, "socket.schuko", drawings::Drawing::Plan, &installation::current_drawing_of(drawings::Drawing::Plan)).unwrap();
    prj.symbols.iter_mut().find(|u| u.key == sym).unwrap().layers.retain(|l| l.role == openecraft_core::symbols::LayerRole::Variant);
    assert!(builtin_newer(&prj, "socket.schuko"));
    // Kept: not asked again.
    let mut kept = prj.clone();
    keep_own(&mut kept, "socket.schuko");
    assert!(!builtin_newer(&kept, "socket.schuko"));
    assert_eq!(get(&kept, "socket.schuko").unwrap().older_form().options.len(), 1);
    // Taken over: the options of the built-in family, the drawing under its key anew.
    take_builtin(&mut prj, "socket.schuko", &|which, p, v| installation::current_drawing(p, which, v)).unwrap();
    assert!(!builtin_newer(&prj, "socket.schuko"));
    let f = get(&prj, "socket.schuko").unwrap();
    assert_eq!(f.older_form().options.len(), 6);
    assert_eq!(f.plan, sym);
    let u = prj.symbols.iter().find(|u| u.key == sym).unwrap();
    assert!(u.layers.iter().any(|l| l.key == "spd" && l.variant.is_empty() && !l.prims.is_empty()));
    assert_eq!(prj.symbols.iter().filter(|u| u.key == sym).count(), 1);
}

#[test]
fn a_built_in_family_made_editable_shows_its_product_series_in_the_language_of_the_user() {
    // Fund F1 (P18): stored in English, shown translated.
    let mut prj = Project::default();
    let f = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || editable(builtin_family("socket.schuko").unwrap()));
    assert_eq!(f.series[0].name, "Generic range");
    define(&mut prj, f).unwrap();
    assert!(openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || series_names(&prj, "socket.schuko")).iter().any(|(_, n)| n == "Generische Serie"));
}

#[test]
fn socket_outlets_are_flush_or_surface_mounted_and_the_outdoor_one_is_a_preset() {
    let prj = Project::default();
    // Type F: flush-mounted unless surface-mounted, numbered as before.
    assert_eq!(resolve(&prj, "socket.schuko", "2", &opts(&["usb"])).unwrap().part, "GEN.SOCKET-F-USB-2X-UP");
    assert_eq!(resolve(&prj, "socket.schuko", "2", &opts(&["usb", "flush"])).unwrap().part, "GEN.SOCKET-F-USB-2X-UP");
    assert_eq!(resolve(&prj, "socket.schuko", "1", &opts(&["ip44", "surface"])).unwrap().part, "GEN.SOCKET-F-IP44-LID-AP");
    assert!(resolve(&prj, "socket.schuko", "1", &opts(&["flush", "surface"])).is_err());
    // The degree of protection is an option group of its own: IP44 or IP55, not both.
    assert!(resolve(&prj, "socket.schuko", "1", &opts(&["ip44", "ip55"])).is_err());
    assert_eq!(switch_option(&prj, "socket.schuko", &opts(&["ip44"]), "ip55", true), opts(&["ip55"]));
    let keys: Vec<String> = params::of_device(&prj, "socket.schuko").into_iter().map(|p| p.key).collect();
    assert_eq!(keys, ["count", "degree_of_protection", "usb", "spd", "mounting_style", "product"]);
    // The outdoor socket outlet is a preset of type F: surface-mounted with a hinged lid,
    // IP55, grey.
    let c = apply_preset(&prj, "socket.schuko", "outdoor", &choice(&prj, "socket.schuko", "2", &[])).unwrap();
    assert_eq!((c.variant(), c.options()), ("2", opts(&["ip55", "surface"])));
    assert_eq!(preset_of(&prj, &c).map(|(_, p)| p.key).as_deref(), Some("outdoor"));
    let r = resolve(&prj, "socket.schuko", "2", &opts(&["ip55", "usb", "surface"])).unwrap();
    assert_eq!((r.part.as_str(), r.marks.clone()), ("GEN.SOCKET-F-IP55-LID-USB-2X-AP", Vec::<String>::new()));
    let v = values(&prj, "socket.schuko", "1", &c.options());
    assert_eq!((v["device.ip"].0.as_str(), v["device.housing_colour"].0.as_str()), ("IP55", "Grey"));
    assert_eq!(values(&prj, "socket.schuko", "1", &opts(&["ip44"]))["device.ip"].0, "IP44");
    // Every product of it is a part of the catalog, and its parts are found back.
    let c = of_part(&prj, "GEN.SOCKET-F-IP55-LID-SPD-3X-AP").unwrap();
    assert_eq!((c.family.as_str(), c.variant()), ("socket.schuko", "3"));
    assert_eq!(set(c.options()), set(opts(&["ip55", "spd", "surface"])));
    // Type E built on type F (review R56.13): its drawing, its own parts, the same preset.
    let r = resolve(&prj, "socket.type_e", "1", &opts(&["ip44", "surface"])).unwrap();
    assert_eq!((r.part.as_str(), r.plan_symbol.as_str()), ("GEN.SOCKET-E-IP44-LID-AP", "user:builtin:socket.schuko:plan"));
    assert_eq!(presets(&prj, "socket.type_e").len(), 1);
    for k in ["socket.schuko", "socket.type_e"] {
        let missing: Vec<String> = products(&prj, k).into_iter().flat_map(|r| r.series).filter(|(_, ok)| !ok).map(|(n, _)| n).collect();
        assert!(missing.is_empty(), "{k}: {missing:?}");
    }
}

#[test]
fn a_preset_names_options_and_a_variant_of_the_family() {
    let mut prj = Project::default();
    let mut f = derive(&prj, builtin_family("socket.schuko").unwrap());
    f.older_form_mut().presets.push(Preset { key: "x".into(), name: "X".into(), variant: String::new(), options: opts(&["nope"]) });
    assert!(define(&mut prj, f.clone()).is_err());
    f.older_form_mut().presets.last_mut().unwrap().options = opts(&["usb"]);
    f.older_form_mut().presets.last_mut().unwrap().variant = "9".into();
    assert!(define(&mut prj, f.clone()).is_err());
    f.older_form_mut().presets.last_mut().unwrap().variant = "2".into();
    assert!(define(&mut prj, f.clone()).is_ok());
    let first = f.older_form().presets[0].clone();
    f.older_form_mut().presets.push(first);
    assert!(define(&mut prj, f).is_err());
}

#[test]
fn the_group_of_options_of_a_built_in_family_is_named_in_the_language_of_the_user() {
    let prj = Project::default();
    let name = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || params::of_device(&prj, "socket.schuko").into_iter().find(|p| p.key == "mounting_style").unwrap().name);
    assert_eq!(name, "Montageart");
}

#[test]
fn families_are_listed_as_a_tree_at_any_depth() {
    let prj = Project::default();
    let keys: Vec<String> = tree_order(&all(&prj)).into_iter().map(|f| f.key.clone()).collect();
    let at = |k: &str| keys.iter().position(|x| x == k).unwrap_or_else(|| panic!("{k} missing in {keys:?}"));
    assert!(at("socket") < at("socket.schuko") && at("socket.schuko") < at("socket.type_e"));
    // A family built on one built on another comes under it.
    let mut prj = prj;
    let child = new_from(&mut prj, "socket.schuko", true).unwrap();
    let grandchild = new_from(&mut prj, &child, true).unwrap();
    let keys: Vec<String> = tree_order(&all(&prj)).into_iter().map(|f| f.key.clone()).collect();
    let at = |k: &str| keys.iter().position(|x| x == k).unwrap();
    assert!(at("socket.schuko") < at(&child) && at(&child) < at(&grandchild) && at("socket.schuko") < at("socket.type_e"), "{keys:?}");
    assert_eq!(keys.len(), all(&prj).len());
}

#[test]
fn a_device_can_take_another_product_series_than_the_project() {
    let mut prj = Project::default();
    let mut f = editable(builtin_family("socket.schuko").unwrap());
    f.series.push(ProductSeries { key: "other".into(), name: "Other".into(), manufacturer: String::new(), pattern: "OTHER-{variant}".into() });
    define(&mut prj, f).unwrap();
    installation::set_series(&mut prj, "socket.schuko", "generic").unwrap();
    let c = choice(&prj, "socket.schuko", "2", &[]);
    assert_eq!(resolve_choice(&prj, &c).unwrap().number.as_deref(), Some("GEN.SOCKET-F-2X-UP"));
    let own = FamilyChoice { series: "other".into(), ..c };
    assert_eq!(resolve_choice(&prj, &own).unwrap().number.as_deref(), Some("OTHER-2"));
}

/// Review R31.11: the Insert center asks the family of every part of its list each
/// frame; the combinations of a family's order number pattern are numbered once, and a
/// part of no family is refused by the text before the first place of the pattern.
#[test]
fn the_family_of_a_part_is_found_without_numbering_the_combinations_again() {
    let prj = Project::default();
    let c = of_part(&prj, "GEN.SOCKET-F-IP55-LID-USB-2X-AP").unwrap();
    assert_eq!((c.family.as_str(), c.variant()), ("socket.schuko", "2"));
    let built = pattern_index_builds();
    let started = std::time::Instant::now();
    for _ in 0..200 {
        assert_eq!(of_part(&prj, "GEN.SOCKET-F-IP55-LID-USB-2X-AP").unwrap(), c);
        assert!(of_part(&prj, "GEN.LAMP-CEILING-LED").is_some_and(|c| c.family == "light"));
        assert!(of_part(&prj, "GEN.DATA-RJ45-2X-UP").is_none());
    }
    assert_eq!(pattern_index_builds(), built, "numbered again");
    assert!(started.elapsed() < std::time::Duration::from_secs(2), "{:?}", started.elapsed());
}

#[test]
fn a_group_of_options_that_is_a_folder_only_lets_its_options_be_chosen_together() {
    // R31.4: a folder of the layers with options that do not exclude each other.
    let mut prj = Project::default();
    let mut f = derive(&prj, builtin_family("socket.schuko").unwrap());
    f.key = "user.socket".into();
    for o in f.older_form_mut().options.iter_mut().filter(|o| o.key == "usb" || o.key == "spd") {
        o.group = "Inserts".into();
    }
    define(&mut prj, f.clone()).unwrap();
    assert!(resolve(&prj, "user.socket", "1", &opts(&["usb", "spd"])).is_err());
    assert_eq!(switch_option(&prj, "user.socket", &opts(&["usb"]), "spd", true), opts(&["spd"]));
    f.older_form_mut().together.push("Inserts".into());
    define(&mut prj, f).unwrap();
    assert_eq!(resolve(&prj, "user.socket", "1", &opts(&["usb", "spd"])).unwrap().part, "GEN.SOCKET-F-USB-SPD-UP");
    assert_eq!(switch_option(&prj, "user.socket", &opts(&["usb"]), "spd", true), opts(&["usb", "spd"]));
    // Each of them is yes or no.
    let kinds: Vec<(String, params::Kind)> = params::of_device(&prj, "user.socket").into_iter().map(|p| (p.key, p.kind)).collect();
    assert!(kinds.contains(&("usb".to_string(), params::Kind::YesNo)) && kinds.contains(&("spd".to_string(), params::Kind::YesNo)));
    assert_eq!(of_part(&prj, "GEN.SOCKET-F-USB-SPD-UP").filter(|c| c.family == "user.socket").map(|c| set(c.options())), Some(set(opts(&["usb", "spd"]))));
}

#[test]
fn a_built_in_family_made_editable_keeps_its_required_group() {
    let prj = Project::default();
    let f = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || editable(builtin_family("socket.schuko").unwrap()));
    let g = &f.older_form().options.iter().find(|o| o.key == "surface").unwrap().group.clone();
    assert_eq!(&f.older_form().required, std::slice::from_ref(g));
    let mut prj = prj;
    define(&mut prj, f).unwrap();
    // Its key is that of the built-in family in every language (B4.7), its name the stored one.
    let p = params::of_device(&prj, "socket.schuko").into_iter().find(|p| p.key == "mounting_style").unwrap();
    assert_eq!((p.default.as_str(), p.name.as_str()), ("flush", g.as_str()));
}

#[test]
fn the_values_of_a_device_are_shown_by_the_name_of_their_value() {
    // Placeholders of the texts of a symbol: `{count}`, `{Degree of protection}`.
    let prj = Project::default();
    let c = choice(&prj, "socket.schuko", "3", &opts(&["ip55", "usb"]));
    let v = shown_values(&prj, &c);
    assert_eq!((v["count"].as_str(), v["Degree of protection"].as_str(), v["usb"].as_str(), v["spd"].as_str()), ("3", "IP55 with hinged lid", "USB charger", ""));
    assert_eq!(v["Mounting style"], "Flush-mounted");
}

#[test]
fn the_3d_model_of_a_family_is_made_of_its_bodies() {
    // R31.2: no code per device: the socket outlets' bodies are data of their base family.
    let mut prj = Project::default();
    let c = |v: &str, o: &[&str]| choice(&prj, "socket.type_e", v, &opts(o));
    let v = body_values(&prj, &c("3", &["ip44"]));
    assert_eq!((v["count"], v["ip44"], v["pin"]), (3.0, 1.0, 1.0));
    // Review R56.13: every built-in family has a model of its bodies, the switch too.
    assert!(!bodies_of(&prj, "socket.schuko").is_empty() && !bodies_of(&prj, "switch").is_empty());
    let width = |m: &openecraft_parts::Mesh3d| m.vertices.iter().map(|q| q[0]).fold(0.0f32, f32::max);
    let one = model(&prj, &c("1", &[]), [80.0, 80.0, 40.0]).unwrap().1;
    let three = model(&prj, &c("3", &[]), [222.0, 80.0, 40.0]).unwrap().1;
    assert!(width(&three) > 2.5 * width(&one), "{} {}", width(&three), width(&one));
    assert!(model(&prj, &FamilyChoice { family: "socket".into(), ..Default::default() }, [80.0; 3]).is_none(), "the base socket has no bodies");
    // A group seen with a variant (`ceiling`) is there with that variant only.
    let light = |v: &str| model(&prj, &choice(&prj, "light", v, &[]), [120.0; 3]).map(|m| m.1.triangles.len());
    assert!(light("ceiling").is_some_and(|n| n > 0) && light("ceiling") != light("wall"), "{:?} {:?}", light("ceiling"), light("wall"));
    assert_eq!(body_values(&prj, &choice(&prj, "light", "wall", &[])).get("ceiling").copied().unwrap_or(0.0), 0.0);
    // A family of its own with a body: its own model; read back from JSON as it was.
    let mut f = derive(&prj, builtin_family("socket.schuko").unwrap());
    f.key = "user.box".into();
    f.bodies = Some(openecraft_parts::bodies::from_json(r#"[{"name":"box","shape":"box","size":[10,20,30],"grow":"count-1","step":[10,0,0]}]"#).unwrap());
    define(&mut prj, f).unwrap();
    let m = model(&prj, &choice(&prj, "user.box", "2", &[]), [20.0, 20.0, 30.0]).unwrap().1;
    assert!((width(&m) - 20.0).abs() < 0.01, "{}", width(&m));
    let back: openecraft_core::model::families::DeviceFamily = serde_json::from_str(&serde_json::to_string(get(&prj, "user.box").unwrap()).unwrap()).unwrap();
    assert_eq!(back.bodies.map(|b| b.len()), Some(1));
}

#[test]
fn the_insert_center_shows_the_model_of_the_family_as_it_is_now() {
    // Review R60.1: a built-in family changed in the project showed the model its part had
    // before; the part gets the models of the family's bodies, the Insert center shows those.
    let mut prj = Project::default();
    let c = choice(&prj, "socket.schuko", "1", &[]);
    assert!(part_models(&prj, &c, [80.0, 80.0, 40.0]).is_none(), "a built-in family as it is keeps the models of its part");
    let mut f = editable(get(&prj, "socket.schuko").unwrap());
    f.bodies = Some(openecraft_parts::bodies::from_json(r#"[{"name":"box","shape":"box","size":[10,20,30]}]"#).unwrap());
    define(&mut prj, f).unwrap();
    let (_, mesh) = part_models(&prj, &c, [80.0, 80.0, 40.0]).expect("changed: made of its bodies");
    let width = mesh.vertices.iter().map(|q| q[0]).fold(f32::MIN, f32::max) - mesh.vertices.iter().map(|q| q[0]).fold(f32::MAX, f32::min);
    assert!((width - 10.0).abs() < 0.01, "{width}");
}

#[test]
fn inherited_parameter_names_are_translated_and_names_of_the_user_kept() {
    let de = |t: &str| openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || translated(t));
    assert_eq!(de("Degree of protection"), "Schutzart");
    assert_eq!(de("Mounting style"), "Montageart");
    assert_eq!(de("My own group"), "My own group");
}

#[test]
fn the_insert_center_shows_the_parameters_of_a_family_in_every_language() {
    let prj = Project::default();
    let line = |lang| openecraft_i18n::with_lang(lang, || summary(&prj, "socket.schuko"));
    let en = line(openecraft_i18n::Lang::En);
    let list = params::of_device(&prj, "socket.schuko");
    assert!(en.starts_with(&format!("{} 1–4 · ", list[0].name)), "{en}");
    assert!(en.contains("Degree of protection") && en.contains(" · "), "{en}");
    assert!(!en.contains("Product series"), "{en}");
    for lang in [openecraft_i18n::Lang::De, openecraft_i18n::Lang::Fr, openecraft_i18n::Lang::Es] {
        let other = line(lang);
        assert_ne!(other, en, "translated for {lang:?}");
        assert_eq!(other.matches(" · ").count(), en.matches(" · ").count());
    }
    assert!(line(openecraft_i18n::Lang::De).contains("Schutzart"));
}

#[test]
fn the_names_of_the_built_in_bodies_are_translated_and_those_of_the_user_kept() {
    let prj = Project::default();
    let mut names: Vec<String> = bodies_of(&prj, "socket.schuko").iter().map(|b| b.name.clone()).collect();
    assert!(names.iter().any(|n| n == "Surface housing"), "{names:?}");
    // The CEE socket outlet has bodies of its own (open point of review R34).
    names.extend(bodies_of(&prj, "socket.cee").iter().map(|b| b.name.clone()));
    let catalog = openecraft_i18n::catalog_entries();
    for n in &names {
        let entry = catalog.iter().find(|e| e[0] == n.as_str()).unwrap_or_else(|| panic!("{n} is not in the catalog"));
        assert!(entry.iter().all(|t| !t.is_empty()), "{n}: all four languages");
        assert_eq!(openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || translated(n)), entry[1], "{n}");
    }
    assert_eq!(openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || translated("My own body")), "My own body");
}

#[test]
fn the_number_makes_the_variants_of_a_family() {
    // R33.2: the four numbers of a socket outlet are no data of their own any more; the
    // number makes them, each the part the pattern gives.
    let mut prj = Project::default();
    assert!(builtin_family("socket.schuko").unwrap().older_form().variants.is_empty());
    let vs: Vec<(String, String)> = variants(&prj, "socket.schuko").into_iter().map(|(_, v)| (v.key.clone(), v.part.clone())).collect();
    assert_eq!(vs, [("1", "GEN.SOCKET-F-UP"), ("2", "GEN.SOCKET-F-2X-UP"), ("3", "GEN.SOCKET-F-3X-UP"), ("4", "GEN.SOCKET-F-4X-UP")].map(|(a, b)| (a.to_string(), b.to_string())));
    assert!(variants(&prj, "socket.schuko").iter().all(|(_, v)| v.plan_symbol == "inst_socket"));
    // The smallest, largest and first number are set in the family.
    let mut f = editable(get(&prj, "socket.schuko").unwrap());
    {
        let mut fm = f.older_form_mut();
        let c = fm.count.as_mut().unwrap();
        (c.min, c.max, c.default) = (2, 3, 3);
    }
    define(&mut prj, f).unwrap();
    assert_eq!(variants(&prj, "socket.schuko").into_iter().map(|(_, v)| v.key.clone()).collect::<Vec<_>>(), ["2", "3"]);
    assert_eq!(count_range(&prj, "socket.schuko"), Some((2, 3, 3)));
    assert_eq!(initial(&prj, "socket.schuko").variant(), "3");
    // A family of before that kept its four numbers as variants: they go when it is saved.
    let mut old = editable(builtin_family("socket.schuko").unwrap());
    old.older_form_mut().count.as_mut().unwrap().plan_symbol.clear();
    old.older_form_mut().variants = ["", "2X-", "3X-", "4X-"].iter().enumerate().map(|(n, x)| Variant { key: (n + 1).to_string(), name: "Old".into(), part: format!("GEN.SOCKET-F-{x}UP"), plan_symbol: "inst_socket".into(), ..Default::default() }).collect();
    define(&mut prj, old).unwrap();
    let kept = prj.property_db.families.iter().find(|f| f.key == "socket.schuko").unwrap();
    assert!(kept.older_form().variants.is_empty());
    assert_eq!(kept.older_form().count.as_ref().unwrap().plan_symbol, "inst_socket");
}

#[test]
fn a_choice_is_exactly_one_or_at_most_one_with_a_default() {
    // R33.11: the mounting style is exactly one (default flush, not to be taken away), the
    // degree of protection at most one (default none).
    let mut prj = Project::default();
    let k = "socket.schuko";
    assert_eq!(choice_kind(&prj, k, "Mounting style"), ChoiceKind::Exactly);
    assert_eq!(choice_kind(&prj, k, "Degree of protection"), ChoiceKind::AtMost);
    assert_eq!(default_of(&prj, k, "Mounting style"), "flush");
    assert_eq!(default_of(&prj, k, "Degree of protection"), "");
    // R33.4: a second value of an exclusive choice takes the place of the first.
    let shown = toggle(&prj, k, &[], "surface");
    assert_eq!(shown_options(&prj, k, &shown), opts(&["surface"]));
    let shown = toggle(&prj, k, &shown, "flush");
    assert_eq!(shown_options(&prj, k, &shown), opts(&["flush"]));
    // Clicked again, the value of a choice always chosen stays.
    assert_eq!(shown_options(&prj, k, &toggle(&prj, k, &shown, "flush")), opts(&["flush"]));
    // At most one: IP55 takes the place of IP44, clicked again none is left.
    let shown = toggle(&prj, k, &toggle(&prj, k, &[], "ip44"), "ip55");
    assert_eq!(shown_options(&prj, k, &shown), opts(&["ip55", "flush"]));
    assert_eq!(shown_options(&prj, k, &toggle(&prj, k, &shown, "ip55")), opts(&["flush"]));
    // Yes or no stay independent of each other.
    let shown = toggle(&prj, k, &toggle(&prj, k, &[], "usb"), "spd");
    assert_eq!(shown_options(&prj, k, &shown), opts(&["usb", "spd", "flush"]));
    // Two values of an exclusive choice in the list (a project of before): the last wins.
    assert_eq!(shown_options(&prj, k, &opts(&["surface", "flush"])), opts(&["flush"]));
    // Another default: new devices take it, shown in the parameters.
    let mut f = editable(get(&prj, k).unwrap());
    f.older_form_mut().defaults.insert("Mounting style".into(), "surface".into());
    f.older_form_mut().defaults.insert("Degree of protection".into(), "ip44".into());
    define(&mut prj, f).unwrap();
    assert_eq!(default_of(&prj, k, "Mounting style"), "surface");
    let new = initial(&prj, k);
    assert_eq!(new.options(), opts(&["ip44", "surface"]));
    assert!(resolve_choice(&prj, &new).unwrap().part.ends_with("-AP"));
    // A device that chose nothing stays what it was (flush, no protection).
    let none = FamilyChoice { family: k.into(), ..Default::default() };
    assert_eq!(values_of(&prj, &none).get("mounting_style").map(String::as_str), Some("flush"));
    assert_eq!(values_of(&prj, &none).get("degree_of_protection").map(String::as_str), Some(""));
}

#[test]
fn a_family_says_what_it_is_mounted_on_and_where_its_zero_point_is() {
    // R33.16, R33.3: set in the family or taken from the base family.
    let mut prj = Project::default();
    assert_eq!(mounting_of(&prj, "socket.schuko"), Some(Mounting::Wall));
    assert_eq!(mounting_of(&prj, "light"), Some(Mounting::Ceiling));
    assert_eq!(mounting_of(&prj, "mcb"), Some(Mounting::Rail));
    let mut f = editable(get(&prj, "socket.schuko").unwrap());
    f.mounting = Mounting::Floor.key().into();
    f.zero = [0.0, 0.0, 5.0];
    define(&mut prj, f).unwrap();
    assert_eq!(mounting_of(&prj, "socket.schuko"), Some(Mounting::Floor));
    assert_eq!(zero_of(&prj, "socket.schuko"), [0.0, 0.0, 5.0]);
    // The model is drawn from the zero point.
    let c = choice(&prj, "socket.schuko", "1", &[]);
    let (_, moved) = model(&prj, &c, [80.0, 80.0, 40.0]).unwrap();
    let (_, plain) = model(&Project::default(), &c, [80.0, 80.0, 40.0]).unwrap();
    assert!((moved.bounds().1[2] - (plain.bounds().1[2] - 5.0)).abs() < 1e-3);
}

#[test]
fn the_default_of_a_choice_is_its_bottom_value_or_none() {
    // R34.3: the values of a folder build on each other from the bottom up, so the
    // default offered is the bottom value (exactly one), or none or it (at most one).
    let mut prj = Project::default();
    let k = "socket.schuko";
    assert_eq!(bottom_of(&prj, k, "Mounting style"), "flush");
    assert_eq!(default_choices(&prj, k, "Mounting style"), opts(&["flush"]));
    let bottom = bottom_of(&prj, k, "Degree of protection");
    assert_eq!(default_choices(&prj, k, "Degree of protection"), vec![String::new(), bottom.clone()]);
    assert!(default_choices(&prj, k, "no such folder").iter().all(String::is_empty));
    // A default set before to another value stays offered (nothing changes by itself).
    let mut f = editable(get(&prj, k).unwrap());
    f.older_form_mut().defaults.insert("Mounting style".into(), "surface".into());
    define(&mut prj, f).unwrap();
    assert_eq!(default_choices(&prj, k, "Mounting style"), opts(&["flush", "surface"]));
}

#[test]
fn a_family_without_a_number_shows_one_piece_whatever_its_variant() {
    // Found while taking the pictures of R34.17: the CEE socket outlet of 16 A was drawn
    // with 16 sockets, its variant read as the number.
    let prj = Project::default();
    let cee = choice(&prj, "socket.cee", "16a", &[]);
    assert_eq!(body_values(&prj, &cee).get(COUNT_PARAMETER), Some(&1.0));
    let schuko = choice(&prj, "socket.schuko", "3", &[]);
    assert_eq!(body_values(&prj, &schuko).get(COUNT_PARAMETER), Some(&3.0));
}

#[test]
fn the_connections_of_the_built_in_families_have_points_on_their_3d_models() {
    // Review R39.18: every built-in family with a 3D model of bodies has its connections
    // placed on it; the CEE socket outlet its five.
    let prj = Project::default();
    // The families whose connections come from the symbol of their part (switch, luminaire,
    // connection box, rail devices) have none of their own.
    for f in openecraft_core::families::builtin().iter().filter(|f| !openecraft_core::families::bodies_of(&prj, &f.key).is_empty()) {
        let list = openecraft_core::families::connections_of(&prj, &f.key);
        assert!(list.iter().all(|c| c.at.is_some()), "{}: {list:?}", f.key);
        assert!(!list.is_empty() || !f.key.starts_with("socket"), "{}", f.key);
    }
    let names: Vec<String> = openecraft_core::families::connections_of(&prj, "socket.cee").into_iter().map(|c| c.name).collect();
    assert_eq!(names, ["L1", "L2", "L3", "N", "PE"]);
}

#[test]
fn a_connection_of_a_family_takes_what_it_leaves_unset_from_its_base() {
    let mut prj = Project::default();
    let key = new_from(&mut prj, "socket.schuko", true).unwrap();
    // Type F has no list of its own: the base's, with its properties.
    let l = connections_of(&prj, &key).into_iter().find(|c| c.name == "L").unwrap();
    assert_eq!((l.potential.as_str(), l.direction.as_str(), l.voltage, l.section), ("L", "in", Some(230.0), Some(2.5)));
    // A list of its own sets one field; the others stay inherited.
    let own = own_connections(&mut prj, &key).unwrap();
    assert!(own.iter().all(|c| c.potential.is_empty() && c.voltage.is_none()));
    own.iter_mut().find(|c| c.name == "L").unwrap().section = Some(4.0);
    let l = connections_of(&prj, &key).into_iter().find(|c| c.name == "L").unwrap();
    assert_eq!((l.potential.as_str(), l.section), ("L", Some(4.0)));
    let from = connection_origin(&prj, &key, "L");
    assert_eq!(from.get("section").map(String::as_str), Some(key.as_str()));
    assert_eq!(from.get("potential").map(String::as_str), Some("socket"));
}

#[test]
fn a_zero_point_of_its_own_holds_for_a_value() {
    let mut prj = Project::default();
    let key = new_from(&mut prj, "socket.schuko", true).unwrap();
    // With IP44 (surface-mounted has a zero point of its own already, review R56.13).
    let flush = choice(&prj, &key, "1", &[]);
    let surface = choice(&prj, &key, "1", &opts(&["ip44"]));
    let before = zero_for(&prj, &flush);
    let mut f = editable(get(&prj, &key).unwrap());
    f.zero_at.push(ZeroAt { when: opts(&["ip44"]), zero: [1.0, 2.0, 30.0] });
    define(&mut prj, f).unwrap();
    assert_eq!(zero_for(&prj, &surface), [1.0, 2.0, 30.0]);
    assert_eq!(zero_for(&prj, &flush), before);
}

#[test]
fn the_condition_of_a_group_of_bodies_holds_for_all_its_bodies() {
    let mut prj = Project::default();
    let key = new_from(&mut prj, "socket.schuko", true).unwrap();
    let mut f = editable(get(&prj, &key).unwrap());
    let mut bodies = bodies_of(&prj, &key).to_vec();
    let n = bodies.len();
    bodies.iter_mut().take(2).for_each(|b| b.group = "cover".into());
    f.bodies = Some(bodies);
    f.groups.push(BodyGroup { key: "cover".into(), name: "Cover".into(), when: opts(&["ip55"]), parent: String::new(), rules: Vec::new() });
    define(&mut prj, f).unwrap();
    let plain = choice(&prj, &key, "1", &[]);
    let ip55 = choice(&prj, &key, "1", &opts(&["ip55"]));
    let count = |c: &FamilyChoice| {
        let v = body_values(&prj, c);
        bodies_of(&prj, &key).iter().filter(|b| openecraft_parts::bodies::present(b, &v)).count()
    };
    assert!(count(&ip55) > count(&plain));
    assert!(n >= 2);
}

#[test]
fn every_family_has_a_number_of_pieces_from_to() {
    let mut prj = Project::default();
    let plain = families_new(&mut prj);
    assert_eq!(pieces(&prj, &plain), (1, 1));
    openecraft_core::families::drawings::set_pieces(&mut prj, &plain, 1, 3).unwrap();
    assert_eq!(pieces(&prj, &plain), (1, 3));
    openecraft_core::families::drawings::set_pieces(&mut prj, &plain, 2, 3).unwrap();
    assert_eq!(pieces(&prj, &plain), (2, 3));
}

fn families_new(prj: &mut Project) -> String {
    let f = openecraft_core::families::params::with_form(DeviceFamily { key: "plain".into(), name: "Plain".into(), ..Default::default() }, OldForm { variants: vec![variant("1", "1", "", "")], ..Default::default() });
    define(prj, f).unwrap();
    "plain".into()
}

fn body_named(name: &str, x: f32) -> openecraft_parts::bodies::Body {
    openecraft_parts::bodies::Body { name: name.into(), at: [x, 0.0, 0.0], ..openecraft_parts::bodies::Body::new(openecraft_parts::bodies::Shape::Box { size: [10.0, 10.0, 10.0] }) }
}

fn base_and_child() -> Project {
    let mut prj = Project::default();
    define(&mut prj, DeviceFamily { key: "my.base".into(), name: "Base".into(), bodies: Some(vec![body_named("a", 0.0), body_named("b", 20.0)]), ..Default::default() }).unwrap();
    define(&mut prj, DeviceFamily { key: "my.child".into(), name: "Child".into(), parent: "my.base".into(), ..Default::default() }).unwrap();
    prj
}

fn names_of(prj: &Project, key: &str) -> Vec<String> {
    bodies_of(prj, key).iter().map(|b| b.name.clone()).collect()
}

#[test]
fn a_family_built_on_another_changes_its_bodies_one_by_one_and_takes_the_rest_from_the_base() {
    // Concept v2 3.6: a body changed in the family built on the base is its own, the
    // others stay those of the base, also when the base changes them later.
    let mut prj = base_and_child();
    let mut list = bodies_of(&prj, "my.child");
    list[1].color = [255, 0, 0];
    set_bodies(&mut prj, "my.child", list).unwrap();
    let f = get(&prj, "my.child").unwrap();
    assert!(f.bodies.is_none());
    assert_eq!(f.body_overrides.len(), 1);
    let mut base = bodies_of(&prj, "my.base");
    base[0].at = [5.0, 0.0, 0.0];
    set_bodies(&mut prj, "my.base", base).unwrap();
    let seen = bodies_of(&prj, "my.child");
    assert_eq!(seen[0].at, [5.0, 0.0, 0.0], "a change of the base reaches the body taken over");
    assert_eq!(seen[1].color, [255, 0, 0], "the body changed keeps its own colour");
}

#[test]
fn a_body_of_the_base_is_hidden_renamed_or_added_to_without_a_list_of_its_own() {
    let mut prj = base_and_child();
    // Hidden.
    let list = vec![body_named("b", 20.0)];
    set_bodies(&mut prj, "my.child", list).unwrap();
    assert_eq!(names_of(&prj, "my.child"), ["b"]);
    assert!(get(&prj, "my.child").unwrap().body_overrides.iter().any(|b| b.hidden && b.name == "a"));
    // Renamed and one added.
    let same = bodies_of(&prj, "my.base");
    set_bodies(&mut prj, "my.child", same).unwrap();
    assert!(get(&prj, "my.child").unwrap().body_overrides.is_empty(), "the same bodies as the base change nothing");
    let mut list = bodies_of(&prj, "my.child");
    list[1].name = "lid".into();
    list.push(body_named("c", 40.0));
    set_bodies(&mut prj, "my.child", list).unwrap();
    assert_eq!(names_of(&prj, "my.child"), ["a", "lid", "c"]);
    assert!(get(&prj, "my.child").unwrap().bodies.is_none());
    // The base moves "b": the renamed body follows nothing of it but keeps its place.
    let mut base = bodies_of(&prj, "my.base");
    base.push(body_named("d", 60.0));
    set_bodies(&mut prj, "my.base", base).unwrap();
    assert_eq!(names_of(&prj, "my.child"), ["a", "lid", "d", "c"]);
}

#[test]
fn bodies_put_in_another_order_or_a_list_of_its_own_from_before_stay_a_list_of_its_own() {
    let mut prj = base_and_child();
    let mut list = bodies_of(&prj, "my.child");
    list.swap(0, 1);
    set_bodies(&mut prj, "my.child", list).unwrap();
    let f = get(&prj, "my.child").unwrap();
    assert!(f.bodies.is_some() && f.body_overrides.is_empty());
    assert_eq!(names_of(&prj, "my.child"), ["b", "a"]);
    // A family saved before with a list of its own keeps it.
    let old: DeviceFamily = serde_json::from_str(r#"{"key":"my.old","name":"Old","parent":"my.base","bodies":[]}"#).unwrap();
    assert!(old.body_overrides.is_empty());
    define(&mut prj, old).unwrap();
    set_bodies(&mut prj, "my.old", vec![body_named("x", 0.0)]).unwrap();
    assert_eq!(get(&prj, "my.old").unwrap().bodies.as_ref().map(Vec::len), Some(1));
}

#[test]
fn a_family_of_the_user_without_products_is_placed_with_a_generic_part() {
    // Review R48 M4: nothing was placed and nothing said.
    let mut prj = Project::default();
    define(&mut prj, openecraft_core::families::params::with_form(DeviceFamily { key: "user.family1".into(), name: "Mine".into(), ..Default::default() }, OldForm { variants: vec![variant("1", "One", "", "")], ..Default::default() })).unwrap();
    let r = resolve(&prj, "user.family1", "", &[]).unwrap();
    assert_eq!(r.part, generic_part("user.family1", "1"));
    assert_eq!(of_part(&prj, &r.part).map(|c| c.family), Some("user.family1".to_string()));
    assert!(installation::family_part(&mut prj, "user.family1", &r));
    let p = prj.parts.iter().find(|p| p.number == r.part).unwrap();
    assert_eq!(p.description, "Mine");
    // A family counted by pieces alike.
    openecraft_core::families::drawings::set_pieces(&mut prj, "user.family1", 1, 3).unwrap();
    let r = resolve(&prj, "user.family1", "2", &[]).unwrap();
    assert_eq!(r.part, generic_part("user.family1", "2"));
}

/// Self-review: the product series a project takes is saved with it, also when it has no
/// family of its own, and is not part of a library file shared between projects.
#[test]
fn the_product_series_of_the_project_is_saved_with_it() {
    let mut prj = Project::default();
    choose_series(&mut prj, "socket.schuko", "generic").unwrap();
    assert!(!prj.property_db.is_empty());
    let back: Project = serde_json::from_str(&serde_json::to_string(&prj).unwrap()).unwrap();
    assert_eq!(chosen_series(&back, "socket.schuko").map(|s| s.key.as_str()), Some("generic"));
    assert!(prj.property_db.for_export().series.is_empty());
}

/// How many copies of body `b` the model has for `v` (one, or one a piece where it is repeated).
fn copies(b: &openecraft_parts::bodies::Body, v: &openecraft_parts::bodies::Values) -> usize {
    let a = b.applied(v);
    let (mode, how) = a.repeat_spec();
    if mode == openecraft_parts::repeat::Mode::PerPiece { openecraft_parts::repeat::instances(mode, how, v, [0.0; 3]).len() } else { 1 }
}

#[test]
fn a_device_of_several_poles_repeats_its_pole_by_the_number() {
    // R63.2: the number of poles a value brings (`device.poles`) is the number of pieces of a
    // family without a number, as the outlets of a socket outlet: the bodies of one pole are
    // repeated or grown by it. A circuit breaker and a residual current device are 18 mm a pole.
    let prj = Project::default();
    for (family, variant, poles, width) in [("fuse", "1p", 1.0, 27.0), ("fuse", "3p", 3.0, 81.0), ("mcb", "1p", 1.0, 18.0), ("mcb", "4p", 4.0, 72.0), ("rcd", "2p", 2.0, 36.0), ("rcd", "4p", 4.0, 72.0)] {
        let choice = FamilyChoice { family: family.into(), values: [("type".to_string(), variant.to_string())].into(), ..Default::default() };
        assert_eq!(openecraft_core::families::poles(&prj, &choice), Some(poles), "{family} {variant}");
        let v = body_values(&prj, &choice);
        assert_eq!(v.get("count").copied(), Some(poles), "{family} {variant}");
        let (lo, hi) = openecraft_parts::bodies::drawn_bounds(&bodies_of(&prj, family), &v).unwrap();
        assert!(((hi[0] - lo[0]) - width).abs() < 0.01, "{family} {variant}: {} mm wide", hi[0] - lo[0]);
    }
    // A family with a number keeps it: the number chosen, not poles.
    let socket = FamilyChoice { family: "socket.schuko".into(), values: [("count".to_string(), "3".to_string())].into(), ..Default::default() };
    assert_eq!(body_values(&prj, &socket).get("count").copied(), Some(3.0));
}

#[test]
fn every_built_in_family_has_a_model_of_its_own_device() {
    // Review R62.2: the fuse had the model of a circuit breaker (housing, front and lever). Every
    // built-in family with bodies has a model of its own: no two have the same bodies.
    use openecraft_parts::bodies::Shape;
    let prj = Project::default();
    let look = |k: &str| -> Vec<String> {
        let mut list: Vec<String> = bodies_of(&prj, k).iter().map(|b| format!("{:?}", (&b.shape, b.at))).collect();
        list.sort();
        list
    };
    let with: Vec<&str> = builtin().iter().filter(|f| f.bodies.is_some()).map(|f| f.key.as_str()).collect();
    assert!(with.len() >= 5, "{with:?}");
    for (i, a) in with.iter().enumerate() {
        for b in &with[i + 1..] {
            assert_ne!(look(a), look(b), "{a} and {b} have the same model");
        }
    }
    // The fuse is a NEOZED fuse base D02: a screw cap on a collar a pole, 27 mm wide; three of
    // them for 3 poles, on the parts of NEOZED bases. R63.2: the pole is built once and
    // repeated by the number of poles, as an outlet of a socket by the number of outlets.
    let fuse = bodies_of(&prj, "fuse");
    let caps = |values: &[(&str, &str)]| -> usize {
        let choice = FamilyChoice { family: "fuse".into(), values: values.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Default::default() };
        let v = body_values(&prj, &choice);
        fuse.iter().filter(|b| b.name.starts_with("Screw cap") && matches!(b.shape, Shape::Cylinder { axis: 2, .. }) && openecraft_parts::bodies::present(b, &v)).map(|b| copies(b, &v)).sum()
    };
    assert_eq!(fuse.iter().filter(|b| b.name.starts_with("Screw cap")).count(), 1, "one screw cap, repeated");
    assert_eq!((caps(&[("type", "1p")]), caps(&[("type", "3p")])), (1, 3));
    assert!(!fuse.iter().any(|b| b.name.contains("lever")), "no switching lever");
    for (v, part, width) in [("1p", "GEN.FUSE-D02-1P-16A", 27.0), ("3p", "GEN.FUSE-D02-3P-63A", 81.0)] {
        let choice = FamilyChoice { family: "fuse".into(), values: [("type".to_string(), v.to_string())].into(), ..Default::default() };
        let r = resolve_choice(&prj, &choice).unwrap();
        assert_eq!(r.part, part);
        let p = installation::find_part(&prj, &r.part).unwrap();
        assert_eq!(p.width, width, "{part}");
    }
}

#[test]
fn the_fuse_is_also_an_nh_fuse_base_with_knife_contacts_in_the_standard_sizes() {
    // Review P27 (Schmelzsicherung): NH00 to NH3 are a choice of the fuse family. An NH fuse
    // base has clips the knife blades of the fuse link sit in and terminal screws, no screw
    // cap; the fuse link is as long as IEC 60269-2 has it (78.5 mm NH00, 135 mm NH1, 150 mm
    // NH2 and NH3), its blades as wide (15, 20, 25, 32 mm); each size has its parts.
    use openecraft_parts::bodies::Shape;
    let prj = Project::default();
    let fuse = bodies_of(&prj, "fuse");
    let choice = |values: &[(&str, &str)]| FamilyChoice { family: "fuse".into(), values: values.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Default::default() };
    let shown = |c: &FamilyChoice, name: &str| -> usize {
        let v = body_values(&prj, c);
        fuse.iter().filter(|b| b.name.starts_with(name) && openecraft_parts::bodies::present(b, &v)).map(|b| copies(b, &v)).sum()
    };
    // R63.2: one family, a few bodies: the NEOZED pole and the NH pole (base, two contacts,
    // fuse link, grip) each once, repeated by the number of poles; the sizes NH00 to NH3 are
    // rules on the same bodies, no copies.
    assert!(fuse.len() <= 10, "{} bodies", fuse.len());
    assert!(fuse.iter().all(|b| !b.name.ends_with(" 2") && !b.name.ends_with(" 3")), "no copies of a pole");
    let neozed = choice(&[("type", "1p")]);
    assert_eq!((shown(&neozed, "Screw cap"), shown(&neozed, "NH ")), (1, 0), "NEOZED stays the default");
    for (size, length, blade, width, part1, part3) in [("nh00", 78.5, 15.0, 32.0, "GEN.FUSE-NH00-1P-160A", "GEN.FUSE-NH00-3P-160A"), ("nh1", 135.0, 20.0, 52.0, "GEN.FUSE-NH1-1P-250A", "GEN.FUSE-NH1-3P-250A"), ("nh2", 150.0, 25.0, 60.0, "GEN.FUSE-NH2-1P-400A", "GEN.FUSE-NH2-3P-400A"), ("nh3", 150.0, 32.0, 72.0, "GEN.FUSE-NH3-1P-630A", "GEN.FUSE-NH3-3P-630A")] {
        let one = choice(&[("type", "1p"), ("system", size)]);
        let three = choice(&[("type", "3p"), ("system", size)]);
        assert_eq!(shown(&one, "Screw cap"), 0, "{size}: no screw cap");
        assert_eq!((shown(&one, "NH upper contact"), shown(&three, "NH upper contact")), (1, 3), "{size}: a fuse link a pole");
        let v = body_values(&prj, &one);
        let at = |name: &str| fuse.iter().find(|b| b.name == name).map(|b| b.applied(&v)).expect(name);
        let (upper, lower, link) = (at("NH upper contact"), at("NH lower contact"), at("NH fuse link"));
        let span = upper.at[1] + upper.size()[1] - lower.at[1];
        assert!((span - length).abs() < 0.01, "{size}: fuse link {span} mm long");
        assert!((upper.size()[0] - blade).abs() < 0.01, "{size}: blade {} mm wide", upper.size()[0]);
        assert!(link.size()[1] < length);
        // Three poles side by side, a pole as wide as the base of one.
        let model = |c: &FamilyChoice| openecraft_parts::bodies::drawn_bounds(&fuse, &body_values(&prj, c)).unwrap();
        let ((lo1, hi1), (lo3, hi3)) = (model(&one), model(&three));
        assert!(((hi1[0] - lo1[0]) - width).abs() < 0.01 && ((hi3[0] - lo3[0]) - 3.0 * width).abs() < 0.01, "{size}: {} and {} mm wide", hi1[0] - lo1[0], hi3[0] - lo3[0]);
        for (c, part) in [(&one, part1), (&three, part3)] {
            let r = resolve_choice(&prj, c).unwrap();
            assert_eq!(r.part, part, "{size}");
            assert!(installation::find_part(&prj, &r.part).is_some(), "{part}");
        }
    }
}
