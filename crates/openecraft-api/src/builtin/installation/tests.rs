use super::*;
use crate::builtin::testing::*;

/// The electrical room example and a point of the plant inside its room, `fx`, `fz`
/// of the way across it.
fn room_session() -> (Session, String, impl Fn(&Project, f32, f32) -> [f32; 2]) {
    let s = with_project(openecraft_core::sample::example("electrical_room").unwrap());
    let prj = s.project().unwrap();
    let ri = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    let name = prj.layout.enclosures[ri].name.clone();
    let at = move |prj: &Project, fx: f32, fz: f32| {
        let e = &prj.layout.enclosures[ri];
        let (lo, hi) = panel::bounds(&panel::outline(e));
        let q = panel::site_poses(prj)[ri].apply([lo[0] + (hi[0] - lo[0]) * fx, 0.0, lo[1] + (hi[1] - lo[1]) * fz]);
        [q[0], q[2]]
    };
    (s, name, at)
}

#[test]
fn devices_go_into_the_schematic_and_their_circuits() {
    let (mut s, room, at) = room_session();
    let breakers = run(&mut s, "list_breakers", json!({})).unwrap();
    let f2 = breakers.as_array().unwrap().iter().find(|b| b["breaker"].as_str().unwrap().ends_with("-F2")).unwrap().clone();
    assert_eq!((f2["rated"].as_f64(), f2["spare"].as_bool(), f2["text"].as_str()), (Some(10.0), Some(false), Some("Service socket")));
    let spare = run(&mut s, "list_breakers", json!({ "spare": true })).unwrap();
    assert!(spare.as_array().unwrap().iter().all(|b| b["spare"] == true));
    // A light in the middle of the ceiling, a socket on a wall near a corner.
    let q = at(s.project().unwrap(), 0.5, 0.5);
    let light = run(&mut s, "place_installation", json!({ "breaker": f2["breaker"], "room": room, "part": "GEN.LAMP-CEILING-LED", "x": q[0], "z": q[1] })).unwrap();
    assert_eq!(light["face"], "ceiling");
    assert!(light["device"].as_str().unwrap().ends_with("-EA1") && light["page"].is_string() && light["cable"].is_string(), "{light}");
    let q = at(s.project().unwrap(), 0.02, 0.5);
    let socket = run(&mut s, "place_installation", json!({ "breaker": f2["breaker"], "room": room, "part": "GEN.SOCKET-F-UP", "x": q[0], "z": q[1] })).unwrap();
    assert!(socket["face"].as_str().unwrap().starts_with("wall"), "{socket}");
    assert!(run(&mut s, "place_installation", json!({ "breaker": "-NOPE", "room": room, "part": "GEN.SOCKET-F-UP", "x": q[0], "z": q[1] })).is_err());
    // The circuit of -F2: both devices, their cables with lengths, the voltage drop.
    let c = run(&mut s, "list_circuits", json!({ "breaker": f2["breaker"], "estimate": true })).unwrap();
    let devices: Vec<&str> = c[0]["devices"].as_array().unwrap().iter().map(|d| d["device"].as_str().unwrap()).collect();
    assert!(devices.contains(&light["device"].as_str().unwrap()) && devices.contains(&socket["device"].as_str().unwrap()), "{c}");
    let legs = c[0]["connections"].as_array().unwrap();
    assert!(legs.iter().any(|l| l["cable"] == light["cable"] && l["length"].as_f64().unwrap() > 0.5), "{c}");
    assert!(c[0]["length"].as_f64().unwrap() > 1.0);
    assert!(c[0]["drop_percent"].as_f64().unwrap() > 0.0);
    assert_eq!(c[0]["page"], light["page"]);
    assert!(run(&mut s, "list_circuits", json!({ "breaker": "-NOPE", "estimate": true })).is_err());
    // The cable list gets the lengths.
    let w = run(&mut s, "write_circuit_cables", json!({})).unwrap();
    assert!(w["cables"].as_u64().unwrap() >= 2, "{w}");
    let prj = s.project().unwrap();
    assert!(prj.cables.iter().any(|c| c.tag == light["cable"].as_str().unwrap() && c.length > 0.0));
}

/// The electrical room example with a socket outlet `+ER1-XD7` (no part) behind a new
/// breaker -F5 of 10 A on the infeed page, and a socket outlet placed in the room
/// without a device tag.
fn with_socket_circuit() -> (Session, String, impl Fn(&Project, f32, f32) -> [f32; 2], u64) {
    use openecraft_core::geom::p;
    use openecraft_core::model::{DeviceData, PageKind, SymbolInst, Wire};
    let mut prj = openecraft_core::sample::example("electrical_room").unwrap();
    let page = prj.pages.iter().position(|pg| pg.function == "SUP" && pg.kind == PageKind::Schematic).unwrap();
    for (key, at, tag) in [("cb1", p(200.0, 80.0), "=SUP+CAB1-F5"), ("socket", p(200.0, 184.0), "+ER1-XD7")] {
        let pins = prj.symbol(key).unwrap().pins.iter().map(|x| x.label.to_string()).collect();
        let id = prj.new_id();
        prj.pages[page].symbols.push(SymbolInst { id, sym: key.into(), pos: at, tag: tag.into(), pins, ..Default::default() });
    }
    for (a, b) in [(p(200.0, 24.0), p(200.0, 76.0)), (p(200.0, 84.0), p(200.0, 180.0))] {
        let id = prj.new_id();
        prj.pages[page].wires.push(Wire { id, a, b, ..Default::default() });
    }
    prj.devices.insert("=SUP+CAB1-F5".into(), DeviceData { parts: vec![openecraft_core::parts::PartRef { number: "GEN.MCB-1P-B10".into(), ..Default::default() }], ..Default::default() });
    let (_, name, at) = room_session();
    let ri = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    let q = at(&prj, 0.5, 0.02);
    let free = inst::place(&mut prj, ri, "GEN.SOCKET-F-UP", q).unwrap();
    (with_project(prj), name, at, free)
}

#[test]
fn devices_of_schematic_circuits_are_placed() {
    let (mut s, room, at, free) = with_socket_circuit();
    let list = run(&mut s, "list_circuits", json!({ "estimate": true })).unwrap();
    let f5 = list.as_array().unwrap().iter().find(|c| c["breaker"] == "=SUP+CAB1-F5").unwrap_or_else(|| panic!("{list}")).clone();
    assert_eq!((f5["devices"][0]["device"].as_str(), f5["devices"][0]["kind"].as_str(), f5["devices"][0]["part"].as_str()), (Some("+ER1-XD7"), Some("socket"), Some("GEN.SOCKET-F-UP")));
    assert!(f5["devices"][0]["room"].is_null() && f5["page"].is_null());
    // Placed by a point of the plant.
    let q = at(s.project().unwrap(), 0.02, 0.5);
    let r = run(&mut s, "place_circuit_device", json!({ "device": "+ER1-XD7", "room": room, "x": q[0], "z": q[1] })).unwrap();
    assert!(r["face"].as_str().unwrap().starts_with("wall"), "{r}");
    assert_eq!(r["breaker"], "=SUP+CAB1-F5");
    let list = run(&mut s, "list_circuits", json!({ "breaker": "=SUP+CAB1-F5", "unplaced": true, "estimate": true })).unwrap();
    assert!(list[0]["devices"].as_array().unwrap().is_empty() && list[0]["placed"] == 1);
    // A socket outlet placed before becomes the device; the first one goes.
    let r2 = run(&mut s, "place_circuit_device", json!({ "device": "+ER1-XD7", "item": free })).unwrap();
    assert_eq!(r2["id"], free);
    let prj = s.project().unwrap();
    assert_eq!(prj.layout.enclosures.iter().flat_map(|e| e.items.iter()).filter(|it| it.tag == "+ER1-XD7").count(), 1);
    assert!(run(&mut s, "place_circuit_device", json!({ "device": "-NOPE", "room": room })).is_err());
}

/// A house built from commands: L1 to L3 feed the 1-pole breaker -F1 (16 A) and the
/// 3-pole breaker -F2 (16 A), both put into the board +MD in room +ROOM1 (placed after
/// the room, the case the chain of the connections got wrong).
fn house() -> Session {
    let mut s = new_session();
    let mut go = |name: &str, args: Value| run(&mut s, name, args).unwrap_or_else(|e| panic!("{name}: {e}"));
    for (sym, x) in [("pot_l1", 40), ("pot_l1", 100), ("pot_l2", 108), ("pot_l3", 116)] {
        go("place_symbol", json!({ "page": "1", "symbol": sym, "x": x, "y": 36 }));
    }
    go("place_symbol", json!({ "page": "1", "symbol": "cb1", "x": 40, "y": 60, "tag": "-F1" }));
    go("place_symbol", json!({ "page": "1", "symbol": "cb3", "x": 100, "y": 60, "tag": "-F2" }));
    for x in [40, 100, 108, 116] {
        go("add_wire", json!({ "page": "1", "points": [[x, 40], [x, 56]] }));
    }
    go("add_room", json!({ "name": "+ROOM1", "width": 5000, "depth": 4000, "height": 2700, "x": 0, "z": 0 }));
    go("add_enclosure", json!({ "name": "+MD", "system": "plastic", "width": 348, "height": 630, "depth": 95 }));
    go("place_in_room", json!({ "enclosure": "+MD", "room": "+ROOM1", "x": 100, "z": 0 }));
    for (tag, number) in [("-F1", "GEN.MCB-1P-B16"), ("-F2", "GEN.MCB-3P-B16")] {
        let part = openecraft_core::parts::PartRef { number: number.into(), ..Default::default() };
        s.project_mut().unwrap().devices.insert(tag.into(), openecraft_core::model::DeviceData { parts: vec![part], ..Default::default() });
        let p = openecraft_core::parts::catalog().iter().find(|p| p.number == number).unwrap().clone();
        s.project_mut().unwrap().parts.push(p);
    }
    let mut go = |name: &str, args: Value| run(&mut s, name, args).unwrap_or_else(|e| panic!("{name}: {e}"));
    // The breakers into the board, sized by their parts.
    for (tag, x) in [("-F1", 20), ("-F2", 60)] {
        let it = go("place_cabinet_device", json!({ "enclosure": "+MD", "tag": tag, "x": x, "y": 100 }));
        assert_eq!(it["tag"], tag, "{it}");
    }
    s
}

/// The connections of circuit `breaker`: from, to and cable.
fn legs(s: &mut Session, breaker: &str) -> (Vec<(String, String, String)>, Value) {
    let c = run(s, "list_circuits", json!({ "breaker": breaker, "estimate": true })).unwrap();
    let legs = c[0]["connections"].as_array().unwrap().iter().map(|l| (l["from"].as_str().unwrap().to_string(), l["to"].as_str().unwrap().to_string(), l["cable"].as_str().unwrap().to_string())).collect();
    (legs, c[0].clone())
}

#[test]
fn a_circuit_runs_from_its_breaker_through_its_devices() {
    let mut s = house();
    let it = s.project().unwrap().layout.enclosures.iter().find(|e| e.name == "+MD").unwrap().items.iter().find(|i| i.tag == "-F1").unwrap().clone();
    assert_eq!(it.part, "GEN.MCB-1P-B16");
    // Put in again: it moves.
    run(&mut s, "place_cabinet_device", json!({ "enclosure": "+MD", "tag": "-F1", "x": 20, "y": 120 })).unwrap();
    assert_eq!(s.project().unwrap().layout.enclosures.iter().flat_map(|e| &e.items).filter(|i| i.tag == "-F1").count(), 1);
    assert!(run(&mut s, "place_cabinet_device", json!({ "enclosure": "+MD", "tag": "-NOPE" })).is_err());
    assert!(run(&mut s, "place_cabinet_device", json!({ "enclosure": "+ROOM1", "tag": "-F1" })).is_err());
    let a = run(&mut s, "place_installation", json!({ "breaker": "-F1", "room": "+ROOM1", "part": "GEN.SOCKET-F-UP", "x": 2000, "z": 3990 })).unwrap();
    let b = run(&mut s, "place_installation", json!({ "breaker": "-F1", "room": "+ROOM1", "part": "GEN.SOCKET-F-UP", "x": 3000, "z": 3990 })).unwrap();
    assert_eq!((a["device"].as_str(), a["cable"].as_str(), a["from"].as_str()), (Some("+ROOM1-XD1"), Some("-W1"), Some("-F1")));
    assert_eq!((b["cable"].as_str(), b["from"].as_str()), (Some("-W2"), Some("+ROOM1-XD1")));
    let (l, c) = legs(&mut s, "-F1");
    let want = |a: &str, b: &str, w: &str| (a.to_string(), b.to_string(), w.to_string());
    assert_eq!(l, [want("-F1", "+ROOM1-XD1", "-W1"), want("+ROOM1-XD1", "+ROOM1-XD2", "-W2")], "{c}");
    assert!(c["total_drop_percent"].as_f64().is_some_and(|v| v > 0.0), "{c}");
    // Each cable its own cores: the phase conductor of -W1 from the breaker (its neutral
    // and protective conductor come from the potentials of the board), all of -W2.
    let prj = s.project().unwrap();
    let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    let conns = openecraft_core::netlist::connections(prj, &nl, &open);
    let cores = |w: &str| conns.iter().filter(|c| c.cable == w).map(|c| c.core.clone()).collect::<Vec<_>>();
    assert_eq!(cores("-W1"), ["BN"]);
    assert_eq!(cores("-W2"), ["BN", "BU", "GNYE"]);
}

#[test]
fn circuits_branch_at_junction_boxes() {
    let mut s = house();
    let put = |s: &mut Session, part: &str, x: f32, from: Value| run(s, "place_installation", json!({ "breaker": "-F1", "room": "+ROOM1", "part": part, "x": x, "z": 3990, "from": from })).unwrap();
    let jb = put(&mut s, "GEN.JBOX-UP", 1500.0, Value::Null);
    assert_eq!(jb["device"], "+ROOM1-XD1");
    let a = put(&mut s, "GEN.SOCKET-F-UP", 1000.0, jb["device"].clone());
    let b = put(&mut s, "GEN.SOCKET-F-UP", 3000.0, jb["device"].clone());
    let c = put(&mut s, "GEN.SOCKET-F-UP", 4000.0, Value::Null);
    let (l, _) = legs(&mut s, "-F1");
    let has = |x: &Value, y: &Value| l.iter().any(|(f, t, _)| f == x.as_str().unwrap() && t == y.as_str().unwrap());
    assert!(has(&json!("-F1"), &jb["device"]) && has(&jb["device"], &a["device"]) && has(&jb["device"], &b["device"]), "{l:?}");
    // Without one, from the device before it.
    assert!(has(&b["device"], &c["device"]), "{l:?}");
    assert_eq!(l.len(), 4);
    assert!(run(&mut s, "place_installation", json!({ "breaker": "-F1", "room": "+ROOM1", "part": "GEN.SOCKET-F-UP", "x": 2000, "z": 3990, "from": "-NOPE" })).is_err());
}

#[test]
fn three_phase_outlets_and_fixed_equipment() {
    let mut s = house();
    let cee = run(&mut s, "place_installation", json!({ "breaker": "-F2", "room": "+ROOM1", "part": "GEN.SOCKET-CEE-16-5P", "x": 2500, "z": 3990 })).unwrap();
    let cooker = run(&mut s, "place_installation", json!({ "breaker": "-F2", "room": "+ROOM1", "part": "GEN.CONN-BOX-COOKER-UP", "x": 4990, "z": 2000 })).unwrap();
    let (l, c) = legs(&mut s, "-F2");
    assert_eq!(l.len(), 2, "{c}");
    assert_eq!(l[0].0, "-F2");
    assert_eq!(c["three_phase"], true);
    let prj = s.project().unwrap();
    let cable = prj.cables.iter().find(|x| x.tag == cee["cable"].as_str().unwrap()).unwrap();
    assert_eq!(cable.cores, "BN BK GY BU GNYE");
    assert!(cable.cable_type.starts_with("NYM-J 5x"), "{}", cable.cable_type);
    // On the installation page: the three phase conductors from -F2.
    let page = prj.pages.iter().find(|pg| pg.symbols.iter().any(|x| x.tag == cooker["device"].as_str().unwrap())).unwrap();
    let intr: Vec<&str> = page.symbols.iter().filter(|x| x.sym == "intr").map(|x| x.label.as_str()).collect();
    assert_eq!(intr, ["L1-F2", "L2-F2", "L3-F2"]);
    // Not on a single-phase circuit.
    let e = run(&mut s, "place_installation", json!({ "breaker": "-F1", "room": "+ROOM1", "part": "GEN.SOCKET-CEE-16-5P", "x": 2500, "z": 3990 })).unwrap_err();
    assert!(e.contains("three-phase"), "{e}");
    // A three-phase sauna heater too.
    let h = run(&mut s, "place_installation", json!({ "breaker": "-F2", "room": "+ROOM1", "part": "GEN.HEATER-SAUNA-9000", "x": 10, "z": 2000 })).unwrap();
    assert!(h["device"].as_str().unwrap().contains("-EB"), "{h}");
}

#[test]
fn outlets_and_alarms_without_a_circuit_and_devices_outside() {
    let mut s = house();
    for (part, x, z, face) in [("GEN.DATA-RJ45-2X-UP", 1000, 3990, "wall"), ("GEN.TV-SAT-UP", 1500, 3990, "wall"), ("GEN.SMOKE-ALARM", 2500, 2000, "ceiling")] {
        let r = run(&mut s, "place_installation", json!({ "room": "+ROOM1", "part": part, "x": x, "z": z })).unwrap();
        assert!(r["face"].as_str().unwrap().starts_with(face) && r["device"].is_null(), "{part}: {r}");
    }
    let e = run(&mut s, "place_installation", json!({ "breaker": "-F1", "room": "+ROOM1", "part": "GEN.SMOKE-ALARM", "x": 2500, "z": 2000 })).unwrap_err();
    assert!(e.contains("mains"), "{e}");
    // Outside the room: on the outside of its nearest wall, in the schematic.
    let out = run(&mut s, "place_installation", json!({ "breaker": "-F1", "room": "+ROOM1", "part": "GEN.SOCKET-F-LID-UP", "x": 2500, "z": 4300 })).unwrap();
    assert!(out["face"].as_str().unwrap().starts_with("outside"), "{out}");
    let light = run(&mut s, "place_installation", json!({ "breaker": "-F1", "room": "+ROOM1", "part": "GEN.LAMP-CEILING-LED", "x": -300, "z": 2000 })).unwrap();
    assert!(light["face"].as_str().unwrap().starts_with("outside"), "{light}");
}

#[test]
fn devices_with_their_tags_cables_and_heights() {
    let mut s = house();
    let r = run(&mut s, "place_installation", json!({
        "breaker": "-F1", "room": "+ROOM1", "part": "GEN.SOCKET-F-UP", "x": 2000, "z": 3990,
        "tag": "+ROOM1-XD10", "cable": "-W100", "cores": 4, "cross_section": 4, "cable_part": "CAB.NYM-4X4", "length": 12.5, "height": 1100,
    })).unwrap();
    assert_eq!((r["device"].as_str(), r["cable"].as_str()), (Some("+ROOM1-XD10"), Some("-W100")));
    let prj = s.project().unwrap();
    let cable = prj.cables.iter().find(|x| x.tag == "-W100").unwrap();
    assert_eq!((cable.cores.as_str(), cable.cable_type.as_str(), cable.part.as_str(), cable.length), ("BN BK BU GNYE", "NYM-J 4x4", "CAB.NYM-4X4", 12.5));
    let poses = panel::site_poses(prj);
    let ri = prj.layout.enclosures.iter().position(|e| e.name == "+ROOM1").unwrap();
    let it = prj.layout.enclosures[ri].items.iter().find(|i| i.tag == "+ROOM1-XD10").unwrap();
    let placed = inst::placed(prj, &poses, ri, it).unwrap();
    assert!((placed.height - 1100.0).abs() < 50.0, "{}", placed.height);
    // The known length is taken and kept.
    let (_, c) = legs(&mut s, "-F1");
    assert_eq!(c["connections"][0]["length"].as_f64(), Some(12.5), "{c}");
    run(&mut s, "write_circuit_cables", json!({})).unwrap();
    assert_eq!(s.project().unwrap().cables.iter().find(|x| x.tag == "-W100").unwrap().length, 12.5);
    // Tags in use and too few cores are refused.
    for extra in [json!({ "tag": "+ROOM1-XD10" }), json!({ "cable": "-W100" }), json!({ "cores": 2 })] {
        let mut args = json!({ "breaker": "-F1", "room": "+ROOM1", "part": "GEN.SOCKET-F-UP", "x": 3000, "z": 3990 });
        args.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        assert!(run(&mut s, "place_installation", args).is_err());
    }
}

/// The house with its +ROOM1 on the ground level of a building, the level's id.
fn house_on_a_level() -> (Session, u64) {
    let mut s = house();
    let prj = s.project_mut().unwrap();
    let b = openecraft_core::panel::buildings::add_building(prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let room = prj.layout.enclosures.iter().position(|e| e.name == "+ROOM1").unwrap();
    prj.layout.enclosures[room].level = level;
    (s, level)
}

#[test]
fn installation_plan_pages_take_their_rooms() {
    let (mut s, level) = house_on_a_level();
    let id = s.project_mut().unwrap().new_id();
    s.project_mut().unwrap().pages.push(openecraft_core::model::Page::new(id, "IP1", "", openecraft_core::model::PageKind::InstallationPlan(level)));
    run(&mut s, "set_page", json!({ "page": "IP1", "rooms": "+ROOM1", "tag_parts": "location,product" })).unwrap();
    let pg = s.project().unwrap().pages.iter().find(|p| p.name == "IP1").unwrap();
    assert_eq!(pg.plan.rooms, ["+ROOM1"]);
    assert!(run(&mut s, "set_page", json!({ "page": "IP1", "rooms": "+NOWHERE" })).is_err());
    run(&mut s, "set_page", json!({ "page": "IP1", "rooms": "" })).unwrap();
    assert!(s.project().unwrap().pages.iter().find(|p| p.name == "IP1").unwrap().plan.rooms.is_empty());
}

#[test]
fn installation_plan_pages_take_legend_and_text_options() {
    let mut s = house();
    let level = s.project().unwrap().layout.enclosures.iter().find(|e| e.name == "+ROOM1").unwrap().level;
    let id = s.project_mut().unwrap().new_id();
    s.project_mut().unwrap().pages.push(openecraft_core::model::Page::new(id, "IP1", "", openecraft_core::model::PageKind::InstallationPlan(level)));
    run(&mut s, "set_page", json!({ "page": "IP1", "legend": false, "legend_at": "bottom", "room_descriptions": false, "tag_size": 2.5, "room_size": 4, "legend_size": 3 })).unwrap();
    let plan = &s.project().unwrap().pages.iter().find(|p| p.name == "IP1").unwrap().plan;
    assert!(!plan.legend && !plan.room_descriptions);
    assert_eq!((plan.legend_at, plan.tag_size, plan.room_size, plan.legend_size), (openecraft_core::model::LegendAt::Bottom, 2.5, 4.0, 3.0));
    assert!(run(&mut s, "set_page", json!({ "page": "IP1", "legend_at": "middle" })).is_err());
    assert!(run(&mut s, "set_page", json!({ "page": "IP1", "tag_size": 0.1 })).is_err());
}

#[test]
fn installation_plan_pages_take_only_rooms_of_their_level() {
    use openecraft_core::panel::buildings;
    let (mut s, level) = house_on_a_level();
    let prj = s.project_mut().unwrap();
    let bi = buildings::building_index(&prj.layout, "+H1").unwrap();
    let attic = buildings::add_level(prj, bi, Some("AT"), None, None).unwrap();
    buildings::add_room(prj, "+AT1", Some(attic)).unwrap();
    let id = prj.new_id();
    prj.pages.push(openecraft_core::model::Page::new(id, "IP1", "", openecraft_core::model::PageKind::InstallationPlan(level)));
    let err = run(&mut s, "set_page", json!({ "page": "IP1", "rooms": "+AT1" })).unwrap_err();
    assert!(err.contains("+AT1"), "{err}");
    run(&mut s, "set_page", json!({ "page": "IP1", "rooms": "+ROOM1" })).unwrap();
}

#[test]
fn a_wrong_plan_option_leaves_the_page_as_it_was() {
    let mut s = house();
    let level = s.project().unwrap().layout.enclosures.iter().find(|e| e.name == "+ROOM1").unwrap().level;
    let id = s.project_mut().unwrap().new_id();
    s.project_mut().unwrap().pages.push(openecraft_core::model::Page::new(id, "IP1", "", openecraft_core::model::PageKind::InstallationPlan(level)));
    assert!(run(&mut s, "set_page", json!({ "page": "IP1", "legend": false, "legend_at": "middle" })).is_err());
    assert!(s.project().unwrap().pages.iter().find(|p| p.name == "IP1").unwrap().plan.legend);
    // Plan options are refused on other pages.
    let first = s.project().unwrap().pages[0].name.clone();
    assert!(run(&mut s, "set_page", json!({ "page": first, "legend": false })).is_err());
}

#[test]
fn devices_are_placed_and_changed_by_their_family() {
    let (mut s, room, at) = room_session();
    let breakers = run(&mut s, "list_breakers", json!({})).unwrap();
    let f2 = breakers.as_array().unwrap().iter().find(|b| b["breaker"].as_str().unwrap().ends_with("-F2")).unwrap()["breaker"].clone();
    let fams = run(&mut s, "list_device_families", json!({ "query": "socket" })).unwrap();
    assert!(fams.as_array().unwrap().iter().any(|f| f["key"] == "socket.schuko" && f["parent"] == "socket" && f["variants"] == 4), "{fams}");
    let fam = run(&mut s, "device_family", json!({ "family": "socket.schuko", "variant": "2" })).unwrap();
    assert_eq!(fam["resolved"]["part"], "GEN.SOCKET-F-2X-UP");
    assert!(fam["texts"].as_array().unwrap().iter().any(|t| t == "Fridge"), "{fam}");
    let usb = run(&mut s, "device_family", json!({ "family": "socket.schuko", "variant": "1", "options": "usb" })).unwrap();
    assert_eq!((usb["resolved"]["part"].as_str(), usb["resolved"]["marks"].clone()), (Some("GEN.SOCKET-F-USB-UP"), json!([])));
    // Placed by family, variant and text.
    let q = at(s.project().unwrap(), 0.02, 0.5);
    let placed = run(&mut s, "place_installation", json!({ "breaker": f2, "room": room, "family": "socket.schuko", "variant": "2", "text": "Fridge", "x": q[0], "z": q[1] })).unwrap();
    assert_eq!(placed["part"], "GEN.SOCKET-F-2X-UP", "{placed}");
    let tag = placed["device"].as_str().unwrap().to_string();
    // Part and family that disagree are refused.
    assert!(run(&mut s, "place_installation", json!({ "room": room, "part": "GEN.SOCKET-F-UP", "family": "socket.schuko", "variant": "2", "x": q[0], "z": q[1] })).is_err());
    // Another variant with an option: another part, in the room and for the device of the schematic.
    let c = run(&mut s, "set_device_variant", json!({ "device": tag, "variant": "1", "options": "ip44" })).unwrap();
    assert_eq!((c["old_part"].as_str(), c["part"].as_str(), c["text"].as_str()), (Some("GEN.SOCKET-F-2X-UP"), Some("GEN.SOCKET-F-IP44-LID-UP"), Some("Fridge")), "{c}");
    let prj = s.project().unwrap();
    assert!(prj.devices[&tag].parts.iter().any(|p| p.number == "GEN.SOCKET-F-IP44-LID-UP"));
    // An unknown option: nothing changes.
    let before = s.project().unwrap().clone();
    assert!(run(&mut s, "set_device_variant", json!({ "device": tag, "options": "colour" })).is_err());
    assert!(*s.project().unwrap() == before);
    // Another number alone keeps the options that fit it: IP44 fits every number.
    let c = run(&mut s, "set_device_variant", json!({ "device": tag, "variant": "3" })).unwrap();
    assert_eq!((c["part"].as_str(), c["options"].clone()), (Some("GEN.SOCKET-F-IP44-LID-3X-UP"), json!(["ip44"])), "{c}");
    // A further placement of the device (roadmap 2.19) holds no function text of its own.
    let prj = s.project().unwrap();
    let (f, sym) = prj.pages.iter().flat_map(|pg| &pg.symbols).find(|x| x.tag == tag && !x.is_placement()).map(|x| (x.id, x.sym.clone())).unwrap();
    let prj = s.project_mut().unwrap();
    let id = prj.new_id();
    prj.pages.push(openecraft_core::model::Page::new(id, "90", "Overview", openecraft_core::model::PageKind::Overview));
    run(&mut s, "place_function", json!({ "id": f, "page": "90", "symbol": sym, "x": 100.0, "y": 100.0 })).unwrap();
    // Only the text.
    let c = run(&mut s, "set_device_variant", json!({ "device": tag, "text": "Freezer" })).unwrap();
    assert_eq!((c["part"].as_str(), c["text"].as_str()), (Some("GEN.SOCKET-F-IP44-LID-3X-UP"), Some("Freezer")));
    let prj = s.project().unwrap();
    let placements: Vec<_> = prj.pages.iter().flat_map(|pg| &pg.symbols).filter(|x| x.tag == tag && x.is_placement()).collect();
    assert!(!placements.is_empty() && placements.iter().all(|x| x.function_text.is_empty()), "the text goes to the function, not to its placements");
    // The family's parameters, and a device set by them.
    let ps = &fam["parameters"];
    assert_eq!((ps[0]["key"].as_str(), ps[0]["kind"].as_str(), ps[0]["max"].as_u64()), (Some("count"), Some("count"), Some(4)), "{ps}");
    assert_eq!(ps.as_array().unwrap().last().unwrap()["key"], "product");
    assert!(ps.as_array().unwrap().iter().any(|p| p["key"] == "usb" && p["kind"] == "yes_no"), "{ps}");
    let c = run(&mut s, "set_device_variant", json!({ "device": tag, "values": { "count": "1", "usb": true } })).unwrap();
    assert_eq!((c["part"].as_str(), c["options"].clone(), c["text"].as_str()), (Some("GEN.SOCKET-F-IP44-LID-USB-UP"), json!(["ip44", "usb"]), Some("Freezer")), "{c}");
    // The name of before still sets the number.
    let c = run(&mut s, "set_device_variant", json!({ "device": tag, "values": { "variant": "2" } })).unwrap();
    assert_eq!(c["part"].as_str(), Some("GEN.SOCKET-F-IP44-LID-USB-2X-UP"), "{c}");
    assert!(run(&mut s, "set_device_variant", json!({ "device": tag, "values": { "size": "2" } })).is_err());
    assert!(run(&mut s, "set_device_variant", json!({ "device": tag, "values": "variant=2" })).is_err());
}

#[test]
fn a_switch_is_drawn_again_with_the_symbol_of_its_variant() {
    let (mut s, room, at) = room_session();
    let breakers = run(&mut s, "list_breakers", json!({})).unwrap();
    let f2 = breakers.as_array().unwrap().iter().find(|b| b["breaker"].as_str().unwrap().ends_with("-F2")).unwrap()["breaker"].clone();
    let q = at(s.project().unwrap(), 0.02, 0.3);
    let sw = run(&mut s, "place_installation", json!({ "breaker": f2, "room": room, "part": "GEN.SW-ONOFF-UP", "x": q[0], "z": q[1] })).unwrap();
    let tag = sw["device"].as_str().unwrap().to_string();
    let c = run(&mut s, "set_device_variant", json!({ "device": tag, "variant": "intermediate" })).unwrap();
    assert_eq!((c["family"].as_str(), c["part"].as_str()), (Some("switch"), Some("GEN.SW-INTER-UP")), "{c}");
    // Its installation page is drawn again with the intermediate switch's symbol.
    assert_eq!(c["schematic_pages"], 1, "{c}");
    let prj = s.project().unwrap();
    assert!(prj.pages.iter().flat_map(|p| &p.symbols).any(|x| x.tag == tag && x.sym == "co_inter"), "intermediate switch drawn");
    // The part of the variant goes into the project parts, as that of a device placed.
    assert!(prj.parts.iter().any(|p| p.number == "GEN.SW-INTER-UP"));
    let an = openecraft_analysis::builtin_analysis(prj);
    assert!(!an.issues.iter().any(|i| i.message().contains("is not in the project parts")), "{:?}", an.issues.iter().map(|i| i.message()).collect::<Vec<_>>());
}

#[test]
fn project_device_families_are_defined_and_removed() {
    let (mut s, room, at) = room_session();
    let fam = json!({ "key": "user.outdoor", "name": "Outdoor socket", "parent": "socket",
        "variants": [{ "key": "lid", "name": "With lid", "part": "GEN.SOCKET-F-LID-UP" }],
        "options": [{ "key": "spd", "name": "Surge protection", "mark": "SPD", "accessory": "GEN.JBOX-UP" }],
        "texts": ["Terrace"] });
    let d = run(&mut s, "define_device_family", json!({ "family": fam })).unwrap();
    assert_eq!((d["key"].as_str(), d["builtin"].as_bool()), (Some("user.outdoor"), Some(false)));
    assert!(run(&mut s, "define_device_family", json!({ "family": { "key": "user.bad", "name": "Bad", "parent": "nope" } })).is_err());
    let f = run(&mut s, "device_family", json!({ "family": "user.outdoor", "options": "spd" })).unwrap();
    assert_eq!((f["resolved"]["marks"].clone(), f["resolved"]["accessories"].clone()), (json!(["SPD"]), json!(["GEN.JBOX-UP"])), "{f}");
    assert!(f["texts"].as_array().unwrap().iter().any(|t| t == "Terrace") && f["texts"].as_array().unwrap().iter().any(|t| t == "Fridge"));
    // Placed in a circuit with the option: the device gets the accessory as a part.
    let breakers = run(&mut s, "list_breakers", json!({})).unwrap();
    let f2 = breakers.as_array().unwrap().iter().find(|b| b["breaker"].as_str().unwrap().ends_with("-F2")).unwrap()["breaker"].clone();
    let q = at(s.project().unwrap(), 0.02, 0.6);
    let p = run(&mut s, "place_installation", json!({ "breaker": f2, "room": room, "family": "user.outdoor", "options": "spd", "x": q[0], "z": q[1] })).unwrap();
    assert_eq!(p["part"], "GEN.SOCKET-F-LID-UP");
    let tag = p["device"].as_str().unwrap().to_string();
    let numbers = |s: &Session| s.project().unwrap().devices[&tag].parts.iter().map(|p| p.number.clone()).collect::<Vec<_>>();
    assert_eq!(numbers(&s), ["GEN.SOCKET-F-LID-UP", "GEN.JBOX-UP"]);
    // Without the option the accessory goes again.
    run(&mut s, "set_device_variant", json!({ "device": tag, "options": "" })).unwrap();
    assert_eq!(numbers(&s), ["GEN.SOCKET-F-LID-UP"]);
    assert_eq!(run(&mut s, "remove_device_family", json!({ "family": "user.outdoor" })).unwrap()["removed"], true);
    assert!(run(&mut s, "remove_device_family", json!({ "family": "user.outdoor" })).is_err());
}

#[test]
fn a_device_connection_box_turned_three_phase_is_drawn_with_five_conductors() {
    let mut s = house();
    // 230 V on the three-phase circuit, then 400 V 3N: the symbol and the wiring follow.
    let one = run(&mut s, "place_installation", json!({ "breaker": "-F2", "room": "+ROOM1", "family": "connection_box", "variant": "230v", "x": 4990, "z": 2000 })).unwrap();
    let tag = one["device"].as_str().unwrap().to_string();
    let sym_of = |s: &Session| s.project().unwrap().pages.iter().flat_map(|p| &p.symbols).find(|x| x.tag == tag).map(|x| (x.sym.clone(), x.pins.len())).unwrap();
    let (before, pins) = sym_of(&s);
    assert_eq!(pins, 3, "{before}");
    let c = run(&mut s, "set_device_variant", json!({ "device": tag, "variant": "400v" })).unwrap();
    assert_eq!((c["part"].as_str(), c["schematic_pages"].as_u64()), (Some("GEN.CONN-BOX-COOKER-UP"), Some(1)), "{c}");
    let (after, pins) = sym_of(&s);
    assert!(after != before && pins == 5, "{after} {pins}");
    // On a single-phase circuit a three-phase variant is refused and nothing changes.
    let q = run(&mut s, "place_installation", json!({ "breaker": "-F1", "room": "+ROOM1", "family": "connection_box", "x": 10, "z": 1000 })).unwrap();
    let before = s.project().unwrap().clone();
    let e = run(&mut s, "set_device_variant", json!({ "device": q["device"], "variant": "400v" })).unwrap_err();
    assert!(e.contains("three-phase"), "{e}");
    assert!(*s.project().unwrap() == before);
}

#[test]
fn the_levels_of_the_buildings_get_their_plan_pages() {
    // The office building of the examples: levels with rooms and no plan pages yet.
    let mut s = with_project(openecraft_core::sample::example("office_building").unwrap());
    let levels = openecraft_core::installation::plan_levels(s.project().unwrap());
    assert!(levels.len() > 1 && levels.iter().all(|l| l.page.is_none()));
    let building = levels[0].building.clone();
    let before = s.project().unwrap().pages.len();
    let got = run(&mut s, "add_installation_plan_pages", json!({ "building": building })).unwrap();
    let pages = got["pages"].as_array().unwrap();
    assert_eq!(pages.len(), levels.iter().filter(|l| l.building == building).count());
    assert!(pages[0]["description"].as_str().unwrap().contains(&building));
    assert_eq!(s.project().unwrap().pages.len(), before + pages.len());
    // Again nothing is missing; a building that is not there is refused.
    assert!(run(&mut s, "add_installation_plan_pages", json!({})).unwrap()["pages"].as_array().unwrap().len() + pages.len() == levels.len());
    assert!(run(&mut s, "add_installation_plan_pages", json!({ "building": "+NONE" })).is_err());
}

#[test]
fn a_circuit_breaker_of_a_distribution_board_changes_its_poles() {
    let mut s = new_session();
    run(&mut s, "place_part", json!({"page":"1","part":"GEN.MCB-1P-B16","x":40,"y":40,"tag":"-F7"})).unwrap();
    let out = run(&mut s, "set_device_variant", json!({"device":"-F7","variant":"3p","options":"aux"})).unwrap();
    assert_eq!((out["family"].clone(), out["variant"].clone()), (json!("mcb"), json!("3p")));
    assert_eq!(out["parts"], json!(["GEN.MCB-3P-B16", "GEN.MCB-AUX-1CO"]));
    let prj = s.project().unwrap();
    let sym = prj.pages[0].symbols.iter().find(|x| x.tag == "-F7").unwrap();
    // The drawing of the built-in family (concept v2 step 7) with three poles and the auxiliary contact.
    assert_eq!(sym.sym, "user:builtin:mcb:schematic#3p+aux");
    assert!(run(&mut s, "set_device_variant", json!({"device":"-F7","variant":"9p"})).is_err());
}

#[test]
fn a_product_series_is_chosen_for_a_family() {
    let (mut s, _, _) = room_session();
    let r = run(&mut s, "set_product_series", json!({ "family": "socket.schuko", "series": "generic" })).unwrap();
    assert_eq!(r["series"], "generic");
    let lid = r["products"].as_array().unwrap().iter().find(|p| p["variant"] == "1" && p["options"] == json!(["ip44"])).unwrap();
    assert_eq!(lid["series"][0]["number"], "GEN.SOCKET-F-IP44-LID-UP");
    assert_eq!(lid["series"][0]["exists"], true);
    assert!(run(&mut s, "set_product_series", json!({ "family": "socket.schuko", "series": "none" })).is_err());
    assert!(run(&mut s, "set_product_series", json!({ "family": "nope" })).is_err());
}

#[test]
fn the_installation_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::step;
    let p = crate::Plugins::new(Vec::<String>::new());
    let (mut s, room, at) = room_session();
    let breakers = run(&mut s, "list_breakers", json!({})).unwrap();
    let f2 = breakers.as_array().unwrap().iter().find(|b| b["breaker"].as_str().unwrap().ends_with("-F2")).unwrap().clone();
    let q = at(s.project().unwrap(), 0.5, 0.5);
    let prj = s.project().unwrap().clone();
    // The glands that follow a new cable are added after the command, as a leftover: not listed in TYPED.
    let placed = step(&p, &prj, "place_installation", json!({ "breaker": f2["breaker"], "room": room, "part": "GEN.LAMP-CEILING-LED", "x": q[0], "z": q[1] }), false, &[]);
    step(&p, &placed, "write_circuit_cables", json!({}), true, &[]);
    let symbol = openecraft_core::parts::PLAN_SYMBOLS.iter().find(|(k, _)| prj.symbol(k).is_some()).unwrap().0;
    step(&p, &placed, "set_plan_symbol", json!({ "part": "GEN.LAMP-CEILING-LED", "symbol": symbol }), true, &[]);

    let (s, room, at, _) = with_socket_circuit();
    let q = at(s.project().unwrap(), 0.02, 0.5);
    let prj = s.project().unwrap().clone();
    step(&p, &prj, "place_circuit_device", json!({ "device": "+ER1-XD7", "room": room, "x": q[0], "z": q[1] }), true, &[]);

    let s = with_project(openecraft_core::sample::example("office_building").unwrap());
    let prj = s.project().unwrap().clone();
    let building = openecraft_core::installation::plan_levels(&prj)[0].building.clone();
    step(&p, &prj, "add_installation_plan_pages", json!({ "building": building }), true, &[]);
}

/// The editor puts a family of the user's library into the project through this command
/// (R32, master's write guard): with its base families and drawings, one undo step.
#[test]
fn families_of_the_library_go_into_the_project_with_their_drawings_as_one_step() {
    let mut lib = Project::default();
    let mut base = families::derive(&lib, families::builtin_family("socket.schuko").unwrap());
    base.key = "user.base".into();
    families::define(&mut lib, base).unwrap();
    let mut f = families::derive(&lib, families::get(&lib, "user.base").unwrap());
    f.key = "user.mine".into();
    f.parent = "user.base".into();
    f.plan = "user.mine.plan".into();
    lib.symbols.push(openecraft_core::symlib::UserSymbol { key: "user.mine.plan".into(), name: "Mine".into(), ..Default::default() });
    families::define(&mut lib, f).unwrap();
    let (fams, symbols) = families::library::to_adopt(&lib, "user.mine");
    assert_eq!(fams.iter().map(|f| f.key.as_str()).collect::<Vec<_>>(), ["user.base", "user.mine"], "the base first");
    let mut s = with_project(Project::default());
    let answer = run(&mut s, "use_device_families", json!({ "library": { "families": fams, "symbols": symbols } })).unwrap();
    assert_eq!(answer["families"], json!(["user.base", "user.mine"]));
    let prj = s.project().unwrap();
    assert!(families::get(prj, "user.mine").is_some() && families::get(prj, "user.base").is_some());
    assert!(prj.symbols.iter().any(|u| u.key == "user.mine.plan"), "its drawing too");
    assert!(run(&mut s, "use_device_families", json!({ "library": { "families": [{ "key": " " }] } })).is_err());
}

/// The calculations pass the direct energy meters =MD+MD-P1 and -P2 of the building services
/// example behind the fuse switch disconnectors -Q1 and -Q2: the automation cabinet behind -P1
/// and the fuses of the battery storage behind -P2 are fed through them (#644).
#[test]
fn the_calculations_pass_the_direct_energy_meters() {
    let mut s = with_project(openecraft_core::sample::example("building_services").unwrap());
    let list = |v: &Value, key: &str| -> Vec<String> { v.as_array().unwrap().iter().map(|d| d[key].as_str().unwrap().to_string()).collect() };
    let sc = run(&mut s, "short_circuit", json!({})).unwrap();
    let faults = list(&sc["devices"], "device");
    for (up, cable, downs) in [("=MD+MD-Q1", "=MD-W11", &["=CTL+CC1-F1", "=CTL+CC1-F2"][..]), ("=MD+MD-Q2", "=MD-W12", &["=ESS+ACD-Q1"])] {
        for down in downs {
            let f = &sc["devices"][faults.iter().position(|d| d == down).unwrap_or_else(|| panic!("{down} in {faults:?}"))];
            assert!(f["feeders"].as_array().unwrap().iter().any(|c| c == cable), "{f}");
            assert!(sc["selectivity"].as_array().unwrap().iter().any(|x| x["upstream"] == up && x["downstream"] == *down), "{down} behind {up}");
        }
    }
    let breakers = list(&run(&mut s, "list_breakers", json!({})).unwrap(), "breaker");
    assert!(["=CTL+CC1-F1", "=CTL+CC1-F2"].iter().all(|b| breakers.iter().any(|x| x == b)), "{breakers:?}");
    // A socket outlet behind a breaker of the automation cabinet is a circuit of the list.
    let prj = s.project().unwrap();
    let ri = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    let (lo, hi) = panel::bounds(&panel::outline(&prj.layout.enclosures[ri]));
    let q = panel::site_poses(prj)[ri].apply([lo[0] + (hi[0] - lo[0]) * 0.02, 0.0, (lo[1] + hi[1]) / 2.0]);
    let room = prj.layout.enclosures[ri].name.clone();
    let socket = run(&mut s, "place_installation", json!({ "breaker": "=CTL+CC1-F2", "room": room, "part": "GEN.SOCKET-F-UP", "x": q[0], "z": q[2] })).unwrap();
    let c = run(&mut s, "list_circuits", json!({ "breaker": "=CTL+CC1-F2", "estimate": true })).unwrap();
    assert!(c[0]["devices"].as_array().unwrap().iter().any(|d| d["device"] == socket["device"]), "{c}");
}
