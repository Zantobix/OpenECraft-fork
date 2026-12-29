//! The premade properties of the gallery.
use openecraft_core::block_format;
use openecraft_core::model::Project;
use openecraft_core::properties::{self, get};
use openecraft_core::property_gallery::{add, builtin, preview, Entry};

fn entry(key: &str) -> Option<Entry> {
    builtin().into_iter().find(|e| e.key == key)
}

fn station() -> Project {
    openecraft_core::sample::example("pump_station").unwrap()
}

#[test]
fn every_entry_is_a_format_without_errors_and_is_shown_somewhere() {
    let prj = station();
    let entries = builtin();
    for (i, e) in entries.iter().enumerate() {
        let c = block_format::check(&prj, e.class, &e.format);
        assert_eq!(c.errors, Vec::<String>::new(), "{}", e.key);
        assert!(c.cost <= block_format::EXPENSIVE_STEPS, "{}: {}", e.key, c.cost);
        assert!(entries[..i].iter().all(|x| x.key != e.key), "{} is there twice", e.key);
        // The example has no module with all its channels on one symbol and no station in its PLC hardware.
        if !["plc_channel_list", "plc_card_list", "plc_card_cpu"].contains(&e.key.as_ref()) {
            let (object, text) = preview(&prj, e).unwrap_or_else(|| panic!("{} gives nothing", e.key));
            assert!(object.exists(&prj) && !text.trim().is_empty(), "{}", e.key);
        }
    }
}

#[test]
fn an_entry_is_no_part_of_the_project_until_it_is_added_and_then_belongs_to_the_user() {
    let mut prj = station();
    let before = properties::all_defs(&prj).count();
    let table = &entry("plc_io_table").unwrap();
    let (card, text) = preview(&prj, table).unwrap();
    assert!(text.lines().count() > 3 && text.starts_with("I0.0 Pump 1 ready =P1+CAB1/3.2.2"), "{text}");
    assert_eq!(properties::all_defs(&prj).count(), before);
    assert_eq!(add(&mut prj, table, None).unwrap(), "user.plc_io_table");
    assert_eq!(get(&prj, &card, "user.plc_io_table"), text);
    // The parts keep their looks and links.
    assert!(block_format::parts(&prj, &card, "user.plc_io_table").is_some_and(|r| !r.is_empty()));
    assert_eq!(add(&mut prj, table, None).unwrap(), "user.plc_io_table_2");
    assert!(add(&mut prj, table, Some("user.plc_io_table")).is_err());
    assert_eq!(add(&mut prj, &entry("plc_io_list").unwrap(), Some("user.io")).unwrap(), "user.io");
    assert_eq!(get(&prj, &card, "user.io[1].description"), "Pump 1 ready");
    properties::undefine(&mut prj, "user.plc_io_table").unwrap();
    assert_eq!(properties::all_defs(&prj).count(), before + 2);
}

#[test]
fn a_filter_finds_an_entry_by_its_name_and_description() {
    let found = |f: &str| builtin().into_iter().filter(|e| e.matches(f)).map(|e| e.key.to_string()).collect::<Vec<_>>();
    assert_eq!(found("").len(), builtin().len());
    assert_eq!(found("Channel list"), ["plc_channel_list"]);
    assert_eq!(found("contacts"), ["device_function_list"]);
    assert!(preview(&Project::default(), &entry("plc_io_list").unwrap()).is_none());
}

#[test]
fn an_entry_a_project_could_not_take_is_refused() {
    let good = entry("wiring_list").unwrap();
    assert_eq!(good.check(), Ok(()));
    for bad in [
        Entry { key: "a b".into(), ..good.clone() },
        Entry { name: " ".into(), ..good.clone() },
        Entry { class: openecraft_core::properties::ObjectClass::Part, ..good.clone() },
        Entry { format: "each p in target".into(), ..good.clone() },
        Entry { format: "".into(), ..good.clone() },
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
}

#[test]
fn the_card_list_gives_the_cards_of_a_station() {
    use openecraft_core::model::{plc_hw::{Rack, Station}, PlcCard, SymbolInst};
    use openecraft_core::properties::Object;
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 1010, sym: "plc_in".into(), tag: "-A1".into(), ..Default::default() });
    prj.plc.stations.push(Station { id: 50, name: "PLC1".into(), tag: "-A1".into(), racks: vec![Rack { id: 61, number: "0".into(), ..Default::default() }], ..Default::default() });
    prj.plc_cards.insert("-A2".into(), PlcCard { station: 50, rack: 61, slot: "4".into(), description: "DI 8".into(), ..Default::default() });
    assert_eq!(add(&mut prj, &entry("plc_card_list").unwrap(), Some("user.cards")).unwrap(), "user.cards");
    let row = ["rack", "slot", "card", "description"].map(|part| get(&prj, &Object::Device("-A1".into()), &format!("user.cards[1].{part}")));
    assert_eq!(row, ["0", "4", "-A2", "DI 8"]);
}

#[test]
fn a_card_and_its_cpu_show_the_location_of_each_other() {
    use openecraft_core::model::{plc_hw::{Rack, Station}, PlcCard, SymbolInst};
    use openecraft_core::properties::Object;
    let mut prj = Project::default();
    for (id, tag, text) in [(1010, "-A1", "CPU"), (1011, "-A2", "DI 8 x 24 V DC")] {
        prj.pages[0].symbols.push(SymbolInst { id, sym: "plc_in".into(), tag: tag.into(), function_text: text.into(), pos: openecraft_core::geom::p(40.0 + 100.0 * (id - 1010) as f32, 80.0), ..Default::default() });
    }
    prj.plc.stations.push(Station { id: 50, name: "PLC1".into(), tag: "-A1".into(), racks: vec![Rack { id: 61, number: "0".into(), ..Default::default() }], ..Default::default() });
    prj.plc_cards.insert("-A2".into(), PlcCard { station: 50, rack: 61, slot: "4".into(), ..Default::default() });
    add(&mut prj, &entry("plc_card_list").unwrap(), Some("user.cards")).unwrap();
    add(&mut prj, &entry("plc_card_cpu").unwrap(), Some("user.cpu")).unwrap();
    let place = |id: u64| get(&prj, &Object::Function(id), "function.short_position");
    assert!(!place(1010).is_empty() && place(1010) != place(1011), "{} {}", place(1010), place(1011));
    assert_eq!(get(&prj, &Object::Device("-A1".into()), "user.cards[1].description"), "DI 8 x 24 V DC", "the function text where the card has no description");
    assert_eq!(get(&prj, &Object::Device("-A1".into()), "user.cards[1].location"), place(1011));
    assert_eq!(get(&prj, &Object::Function(1011), "user.cpu"), format!("CPU  -A1  {}", place(1010)));
}
