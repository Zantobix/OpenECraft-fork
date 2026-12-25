use super::*;
use crate::builtin::testing::*;

#[test]
fn a_family_is_made_from_nothing_step_by_step_as_in_the_editor() {
    // Review R39.12: a socket outlet made only through commands, nothing copied.
    let mut s = with_project(Project::default());
    let f = run(&mut s, "new_device_family", json!({ "name": "Socket MCP", "key": "user.socket_mcp" })).unwrap();
    assert_eq!(f["key"], "user.socket_mcp");
    let f = run(&mut s, "set_device_family", json!({ "family": "user.socket_mcp", "fields": { "mounting": "wall, ceiling", "constants": { "pin": 1.0 } } })).unwrap();
    assert_eq!((f["mounting"].as_str(), f["constants"]["pin"].as_f64()), (Some("wall,ceiling"), Some(1.0)));
    assert!(run(&mut s, "set_device_family", json!({ "family": "user.socket_mcp", "fields": { "mounting": "sky" } })).is_err());
    let c = run(&mut s, "add_family_parameter", json!({ "family": "user.socket_mcp", "kind": "count", "name": "Outlets", "min": 1, "max": 4 })).unwrap();
    assert_eq!(c["values"], json!([]));
    let ip = run(&mut s, "add_family_parameter", json!({ "family": "user.socket_mcp", "kind": "at_most", "name": "Protection", "values": "IP44, IP55 with lid", "keys": "ip44,ip55" })).unwrap();
    assert_eq!(ip["values"], json!(["ip44", "ip55"]));
    let m = run(&mut s, "add_family_parameter", json!({ "family": "user.socket_mcp", "kind": "exactly", "name": "Mounting type", "values": "Flush,Surface,Pattress", "keys": "flush,surface,pattress" })).unwrap();
    assert_eq!(m["values"], json!(["flush", "surface", "pattress"]));
    let usb = run(&mut s, "add_family_parameter", json!({ "family": "user.socket_mcp", "kind": "yes_no", "name": "USB", "keys": "usb" })).unwrap();
    assert_eq!(usb["values"], json!(["usb"]));
    let f = run(&mut s, "set_family_value", json!({ "family": "user.socket_mcp", "value": "ip55", "mark": "IP55" })).unwrap();
    assert!(f["options"].as_array().unwrap().iter().any(|o| o["key"] == "ip55" && o["mark"] == "IP55"), "{f}");
    let f = run(&mut s, "device_family", json!({ "family": "user.socket_mcp" })).unwrap();
    assert!(f.to_string().contains("Mounting type"), "{f}");
    let prj = s.project().unwrap();
    assert_eq!(families::get(prj, "user.socket_mcp").unwrap().older_form().defaults.get("Mounting type").map(String::as_str), Some("flush"));
    // Drawings: common graphics with connection points, a layer per piece.
    let d = run(&mut s, "draw_family", json!({ "family": "user.socket_mcp", "drawing": "schematic", "add": { "prims": [{ "Circle": { "c": { "x": 0.0, "y": 0.0 }, "r": 3.0, "fill": false } }], "pins": [{ "pos": { "x": -4.0, "y": 0.0 }, "label": "L" }] } })).unwrap();
    assert_eq!(d["prims"].as_array().map(Vec::len), Some(1), "{d}");
    let d = run(&mut s, "draw_family", json!({ "family": "user.socket_mcp", "drawing": "plan", "layer": "usb", "add": { "prims": [{ "Line": { "a": { "x": 0.0, "y": 0.0 }, "b": { "x": 2.0, "y": 0.0 }, "dashed": false } }] } })).unwrap();
    assert!(d["layers"].as_array().unwrap().iter().any(|l| l["key"] == "usb" && l["prims"].as_array().map(Vec::len) == Some(1)), "{d}");
    assert!(run(&mut s, "draw_family", json!({ "family": "user.socket_mcp", "drawing": "plan", "layer": "nothing" })).is_err());
    // Bodies, one changed by a value, connections in 3D.
    let b = run(&mut s, "add_family_body", json!({ "family": "user.socket_mcp", "body": { "name": "Frame", "shape": "box", "size": [80.0, 80.0, 10.0], "color": [240, 240, 240] } })).unwrap();
    assert_eq!(b["body"], 0);
    run(&mut s, "add_family_body", json!({ "family": "user.socket_mcp", "body": { "name": "Lid", "shape": "box", "size": [70.0, 70.0, 5.0], "when": ["ip44|ip55"] } })).unwrap();
    let f = run(&mut s, "set_family_body", json!({ "family": "user.socket_mcp", "body": "Frame", "value": "ip55", "fields": { "color": [120, 120, 120] } })).unwrap();
    // S10: stored as a rule with the condition of the value.
    let colour = |f: &Value| f["bodies"][0]["rules"].as_array().is_some_and(|l| l.iter().any(|r| r["field"] == "color" && r["value"] == "#787878"));
    assert!(colour(&f) && f["bodies"][0].get("changes").is_none(), "{f}");
    let f = run(&mut s, "set_family_body", json!({ "family": "user.socket_mcp", "body": "0", "value": "ip55", "remove": true })).unwrap();
    assert!(!colour(&f) && f["bodies"][0].get("changes").is_none(), "{f}");
    let f = run(&mut s, "set_family_connection", json!({ "family": "user.socket_mcp", "name": "L", "at": "-10,0,5" })).unwrap();
    assert_eq!(f["connections"][0]["at"], json!([-10.0, 0.0, 5.0]));
    let f = run(&mut s, "remove_family_parameter", json!({ "family": "user.socket_mcp", "parameter": "Protection" })).unwrap();
    assert!(!f["options"].as_array().unwrap().iter().any(|o| o["key"] == "ip44"), "{f}");
    let f = run(&mut s, "remove_family_parameter", json!({ "family": "user.socket_mcp", "parameter": "count" })).unwrap();
    assert!(f.get("count").is_none());
}

#[test]
fn a_family_built_on_another_takes_its_bodies_and_hides_one_body_by_body() {
    // Concept v2 3.6: a body of the base removed is hidden in the family, the others stay
    // inherited (no list of its own).
    let mut s = with_project(Project::default());
    let f = run(&mut s, "new_device_family", json!({ "name": "Mine", "from": "socket.schuko", "build_on": true })).unwrap();
    let key = f["key"].as_str().unwrap().to_string();
    assert_eq!(f["parent"], "socket.schuko");
    assert!(f.get("bodies").is_none() && !f["bodies_seen"].as_array().unwrap().is_empty(), "inherited: {f}");
    let n = f["bodies_seen"].as_array().unwrap().len();
    let f = run(&mut s, "set_family_body", json!({ "family": key, "body": "0", "remove": true })).unwrap();
    assert_eq!(f["bodies_seen"].as_array().map(Vec::len), Some(n - 1), "{f}");
    assert!(f.get("bodies").is_none(), "{f}");
    assert!(f["body_overrides"].as_array().is_some_and(|o| o.len() == 1 && o[0]["hidden"] == true), "{f}");
}

#[test]
fn a_family_built_on_one_with_drawings_starts_with_them() {
    // Review R39.10: built on a family, the 2D drawings of the base were missing.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "Base", "key": "user.base_drawn", "base": true })).unwrap();
    run(&mut s, "draw_family", json!({ "family": "user.base_drawn", "drawing": "schematic", "add": { "prims": [{ "Circle": { "c": { "x": 0.0, "y": 0.0 }, "r": 3.0, "fill": false } }], "pins": [{ "pos": { "x": -4.0, "y": 0.0 }, "label": "L" }] } })).unwrap();
    let f = run(&mut s, "new_device_family", json!({ "name": "Child", "from": "user.base_drawn", "build_on": true })).unwrap();
    let d = run(&mut s, "family_drawing", json!({ "family": f["key"], "drawing": "schematic" })).unwrap();
    assert_eq!((d["prims"].as_array().map(Vec::len), d["pins"].as_array().map(Vec::len)), (Some(1), Some(1)), "{d}");
}

#[test]
fn the_zero_point_of_a_plan_symbol_is_its_point_on_the_wall_and_set_by_command() {
    // Review R40.1: the zero point of a plan symbol lies on the wall, its connection point
    // is where the lines of the plan end; both set over MCP as in the editor.
    let mut s = with_project(Project::default());
    let d = run(&mut s, "family_drawing", json!({ "family": "socket.schuko", "drawing": "plan" })).unwrap();
    assert_eq!(d["wall_origin"], json!(true), "{d}");
    // The connection point of the library symbol (4 mm above its middle) is now at the zero point.
    assert_eq!(d["pins"][0]["pos"], json!({ "x": 0.0, "y": 0.0 }), "{d}");
    // The zero point moved 1 mm down: the connection point lies 1 mm above it, towards the wall.
    let d = run(&mut s, "draw_family", json!({ "family": "socket.schuko", "drawing": "plan", "zero": "0,1" })).unwrap();
    assert_eq!(d["pins"][0]["pos"], json!({ "x": 0.0, "y": -1.0 }), "{d}");
    assert_eq!(d["wall_origin"], json!(true));
    assert!(run(&mut s, "draw_family", json!({ "family": "socket.schuko", "drawing": "plan", "zero": "1" })).is_err());
    // Review R43.7: surface-mounted has a zero point of its own, also in the drawing.
    let d = run(&mut s, "draw_family", json!({ "family": "socket.schuko", "drawing": "plan", "layer": "surface", "layer_zero": "0,3" })).unwrap();
    let surface = |d: &Value| d["layers"].as_array().unwrap().iter().find(|l| l["key"] == "surface").unwrap()["origin"].clone();
    assert_eq!(surface(&d), json!({ "x": 0.0, "y": 3.0 }), "{d}");
    let d = run(&mut s, "draw_family", json!({ "family": "socket.schuko", "drawing": "plan", "layer": "surface", "layer_zero": "" })).unwrap();
    assert_eq!(surface(&d), Value::Null, "{d}");
    assert!(run(&mut s, "draw_family", json!({ "family": "socket.schuko", "drawing": "plan", "layer_zero": "0,3" })).is_err());
}

#[test]
fn elements_get_conditions_and_connections_are_placed_by_themselves() {
    // Reviews R41.12, R41.15: what the editor does to an element and a connection point
    // with the mouse is a command too.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "Socket", "key": "user.s" })).unwrap();
    run(&mut s, "add_family_parameter", json!({ "family": "user.s", "kind": "yes_no", "name": "USB", "keys": "usb" })).unwrap();
    run(&mut s, "draw_family", json!({ "family": "user.s", "drawing": "plan", "add": { "prims": [{ "Line": { "a": { "x": 0.0, "y": 0.0 }, "b": { "x": 2.0, "y": 0.0 }, "dashed": false } }, { "Circle": { "c": { "x": 0.0, "y": 4.0 }, "r": 1.0, "fill": false } }] } })).unwrap();
    // The circle only with USB.
    let d = run(&mut s, "set_family_element", json!({ "family": "user.s", "drawing": "plan", "element": 1, "condition": "usb" })).unwrap();
    assert_eq!(d["prims"].as_array().map(Vec::len), Some(1), "{d}");
    assert!(d["layers"].as_array().unwrap().iter().any(|l| l["key"] == "usb" && l["prims"].as_array().map(Vec::len) == Some(1)), "{d}");
    // The line hidden with USB.
    let d = run(&mut s, "set_family_element", json!({ "family": "user.s", "drawing": "plan", "element": 0, "hide_in": "usb" })).unwrap();
    assert!(d["layers"].as_array().unwrap().iter().any(|l| l["key"] == "usb" && l["hides"].as_array().map(Vec::len) == Some(1)), "{d}");
    // The plan symbol has its point where the lines end.
    assert!(d["pins"].as_array().is_some_and(|p| !p.is_empty()), "{d}");
    // A connection is placed in the schematic symbol and in 3D by itself, then moved.
    run(&mut s, "set_family_connection", json!({ "family": "user.s", "name": "L" })).unwrap();
    let d = run(&mut s, "family_drawing", json!({ "family": "user.s", "drawing": "schematic" })).unwrap();
    assert!(d["pins"].as_array().unwrap().iter().any(|p| p["label"] == "L"), "{d}");
    run(&mut s, "draw_family", json!({ "family": "user.s", "drawing": "schematic", "add": {} })).unwrap();
    let d = run(&mut s, "set_family_element", json!({ "family": "user.s", "drawing": "schematic", "pin": "L", "at": "8,4" })).unwrap();
    assert!(d["pins"].as_array().unwrap().iter().any(|p| p["label"] == "L" && p["pos"]["x"] == 8.0), "{d}");
    // Renamed and removed with the connection.
    run(&mut s, "set_family_connection", json!({ "family": "user.s", "name": "L", "rename": "L1" })).unwrap();
    let d = run(&mut s, "family_drawing", json!({ "family": "user.s", "drawing": "schematic" })).unwrap();
    assert!(d["pins"].as_array().unwrap().iter().any(|p| p["label"] == "L1" && p["pos"]["x"] == 8.0), "{d}");
    run(&mut s, "set_family_connection", json!({ "family": "user.s", "name": "L1", "remove": true })).unwrap();
    let d = run(&mut s, "family_drawing", json!({ "family": "user.s", "drawing": "schematic" })).unwrap();
    assert!(!d["pins"].as_array().unwrap().iter().any(|p| p["label"] == "L1"), "{d}");
}

#[test]
fn values_and_variants_are_ordered_renamed_and_grouped_by_command_as_in_the_pane() {
    // The fields of a value and of a variant the pane Parameters changes (mcp_abdeckung, R41.18).
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "Socket MCP", "key": "user.socket_mcp" })).unwrap();
    run(&mut s, "add_family_parameter", json!({ "family": "user.socket_mcp", "kind": "exactly", "name": "Mounting type", "values": "Flush,Surface", "keys": "flush,surface" })).unwrap();
    run(&mut s, "add_family_parameter", json!({ "family": "user.socket_mcp", "kind": "at_most", "name": "Protection", "values": "IP44,IP55", "keys": "ip44,ip55" })).unwrap();
    run(&mut s, "add_family_body", json!({ "family": "user.socket_mcp", "body": { "name": "Lid", "shape": "box", "size": [70.0, 70.0, 5.0], "when": ["ip55"] } })).unwrap();
    let keys = |f: &Value| f["options"].as_array().unwrap().iter().map(|o| o["key"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    // The key follows into the conditions of the bodies.
    let f = run(&mut s, "set_family_value", json!({ "family": "user.socket_mcp", "value": "ip55", "key": "ip55_lid" })).unwrap();
    assert_eq!(keys(&f), ["flush", "surface", "ip44", "ip55_lid"]);
    // S10: the condition is a rule on the name of the value, which stays.
    assert_eq!(f["bodies"][0]["rules"][1]["when"], json!("Protection == IP55"), "{f}");
    // Place inside the parameter and of the parameter.
    let f = run(&mut s, "set_family_value", json!({ "family": "user.socket_mcp", "value": "surface", "position": 0 })).unwrap();
    assert_eq!(keys(&f), ["surface", "flush", "ip44", "ip55_lid"]);
    let f = run(&mut s, "set_family_value", json!({ "family": "user.socket_mcp", "value": "ip44", "parameter_position": 0 })).unwrap();
    assert_eq!(keys(&f), ["ip44", "ip55_lid", "surface", "flush"]);
    // Group, change and the variants it is available for.
    run(&mut s, "set_device_family", json!({ "family": "user.socket_mcp", "fields": { "variants": [{ "key": "1", "name": "Single" }, { "key": "2", "name": "Double" }] } })).unwrap();
    let f = run(&mut s, "set_family_value", json!({ "family": "user.socket_mcp", "value": "ip44", "group": "", "change": true, "variants": "2" })).unwrap();
    let o = f["options"].as_array().unwrap().iter().find(|o| o["key"] == "ip44").unwrap().clone();
    assert_eq!((o.get("group"), o["change"].as_bool(), o["variants"].clone()), (None, Some(true), json!(["2"])), "{o}");
    assert!(run(&mut s, "set_family_value", json!({ "family": "user.socket_mcp", "value": "ip44", "variants": "9" })).is_err());
    assert!(run(&mut s, "set_family_value", json!({ "family": "user.socket_mcp", "value": "ip44", "key": "flush" })).is_err());
    // Variants: drawn over another, renamed (the values fitting it follow), moved.
    run(&mut s, "set_family_variant", json!({ "family": "user.socket_mcp", "variant": "2", "drawing": "plan", "bases": "1" })).unwrap();
    let d = run(&mut s, "family_drawing", json!({ "family": "user.socket_mcp", "drawing": "plan" })).unwrap();
    assert!(d["layers"].as_array().unwrap().iter().any(|l| l["key"] == "2" && l["base"] == "1"), "{d}");
    assert!(run(&mut s, "set_family_variant", json!({ "family": "user.socket_mcp", "variant": "1", "drawing": "plan", "bases": "2" })).is_err());
    let f = run(&mut s, "set_family_variant", json!({ "family": "user.socket_mcp", "variant": "2", "key": "double", "name": "Twin", "position": 0 })).unwrap();
    assert_eq!((f["variants"][0]["key"].as_str(), f["variants"][0]["name"].as_str()), (Some("double"), Some("Twin")), "{f}");
    assert!(f["options"].as_array().unwrap().iter().any(|o| o["key"] == "ip44" && o["variants"] == json!(["double"])), "{f}");
    let d = run(&mut s, "family_drawing", json!({ "family": "user.socket_mcp", "drawing": "plan" })).unwrap();
    // Moved above the variant it was drawn over: it is drawn alone (only variants above are bases).
    assert!(d["layers"].as_array().unwrap().iter().any(|l| l["key"] == "double" && l.get("base").is_none()), "{d}");
    assert!(run(&mut s, "set_family_variant", json!({ "family": "user.socket_mcp", "variant": "9" })).is_err());
    assert!(run(&mut s, "set_family_variant", json!({ "family": "user.socket_mcp", "variant": "1", "bases": "double" })).is_err(), "bases without a drawing");
}

#[test]
fn concept_v2_settings_are_commands_too() {
    // Concept v2: the number of pieces, electrical properties of connections, a zero point
    // for a value, conditions and repetition of elements, groups in 2D and 3D.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "V2", "key": "user.v2" })).unwrap();
    let f = run(&mut s, "set_family_pieces", json!({ "family": "user.v2", "min": 1, "max": 3 })).unwrap();
    assert_eq!(f["count"]["max"], 3, "{f}");
    let f = run(&mut s, "set_family_connection", json!({ "family": "user.v2", "name": "L", "potential": "L", "direction": "in", "voltage": "230", "section": "2,5" })).unwrap();
    let l = &f["connections"][0];
    assert_eq!((l["potential"].as_str(), l["direction"].as_str(), l["voltage"].as_f64(), l["section"].as_f64()), (Some("L"), Some("in"), Some(230.0), Some(2.5)), "{f}");
    assert!(run(&mut s, "set_family_connection", json!({ "family": "user.v2", "name": "L", "potential": "X9" })).is_err());
    // The potentials and directions are those of the description the windows show (`schema`).
    assert!(run(&mut s, "set_family_connection", json!({ "family": "user.v2", "name": "L", "direction": "sideways" })).is_err());
    for p in openecraft_core::families::schema::POTENTIALS.iter().map(|(k, _)| *k).filter(|k| !k.is_empty()) {
        let f = run(&mut s, "set_family_connection", json!({ "family": "user.v2", "name": "L", "potential": p })).unwrap();
        assert_eq!(f["connections"][0]["potential"].as_str(), Some(p), "{f}");
    }
    run(&mut s, "set_family_connection", json!({ "family": "user.v2", "name": "L", "potential": "L" })).unwrap();
    run(&mut s, "set_family_connection", json!({ "family": "user.v2", "name": "N", "position": 0 })).unwrap();
    let f = run(&mut s, "device_family", json!({ "family": "user.v2" })).unwrap();
    assert!(f.to_string().contains("\"N\""), "{f}");
    let f = run(&mut s, "set_family_zero", json!({ "family": "user.v2", "when": "surface", "at": "0,0,28" })).unwrap();
    // S10: stored as a rule on the place of the zero point, shown as the zero point of the value.
    assert!(f.get("zero_at").is_none(), "{f}");
    assert_eq!((f["zero_rules"][0]["field"].as_str(), f["zero_rules"][0]["value"].as_str()), (Some("at"), Some("0; 0; 28")), "{f}");
    assert_eq!(families::zero_layers(s.project().unwrap(), "user.v2")[0].zero, [0.0, 0.0, 28.0]);
    let f = run(&mut s, "set_family_zero", json!({ "family": "user.v2", "when": "surface", "remove": true })).unwrap();
    assert!(f.get("zero_at").is_none() && f.get("zero_rules").is_none(), "{f}");
    run(&mut s, "draw_family", json!({ "family": "user.v2", "drawing": "plan", "add": { "prims": [{ "Line": { "a": { "x": 0.0, "y": 0.0 }, "b": { "x": 2.0, "y": 0.0 }, "dashed": false } }] } })).unwrap();
    let d = run(&mut s, "set_family_element", json!({ "family": "user.v2", "drawing": "plan", "element": 0, "when": "ip44|ip55,!surface", "repeat": "per_piece", "offset": "6,0" })).unwrap();
    let l = d["layers"].as_array().unwrap().iter().find(|l| l["when"] == json!(["ip44|ip55", "!surface"])).unwrap_or_else(|| panic!("{d}"));
    assert_eq!(l["repeat"], json!({ "x": 6.0, "y": 0.0 }), "{d}");
    let key = l["key"].as_str().unwrap().to_string();
    let d = run(&mut s, "set_family_group", json!({ "family": "user.v2", "drawing": "plan", "group": "Cover", "when": "lid" })).unwrap();
    assert!(d["layers"].as_array().unwrap().iter().any(|l| l["name"] == "Cover" && l["group"] == true), "{d}");
    let d = run(&mut s, "set_family_element", json!({ "family": "user.v2", "drawing": "plan", "layer": key, "element": 0, "group": "Cover" })).unwrap();
    assert!(d["layers"].as_array().unwrap().iter().any(|l| l["name"] == "Cover" && l["prims"].as_array().map(Vec::len) == Some(1)), "{d}");
    run(&mut s, "add_family_body", json!({ "family": "user.v2", "body": { "name": "Box", "shape": "box", "size": [10.0, 10.0, 10.0] } })).unwrap();
    let f = run(&mut s, "set_family_group", json!({ "family": "user.v2", "drawing": "model", "group": "Lid", "when": "ip55", "bodies": "Box" })).unwrap();
    assert_eq!((f["groups"][0]["when"].clone(), f["bodies"][0]["group"].clone()), (json!(["ip55"]), json!("g1")), "{f}");
    let f = run(&mut s, "set_family_group", json!({ "family": "user.v2", "drawing": "model", "group": "Lid", "remove": true })).unwrap();
    assert!(f.get("groups").is_none() && f["bodies"][0].get("group").is_none(), "{f}");
}

#[test]
fn device_family_lists_the_connections_inherited_with_where_each_field_comes_from() {
    // Found when rebuilding the CEE socket outlet over MCP: a family built on another showed
    // no connections, so the inherited ones could not be read nor removed.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "B", "key": "user.b", "base": true })).unwrap();
    run(&mut s, "set_family_connection", json!({ "family": "user.b", "name": "L", "potential": "L", "voltage": "230" })).unwrap();
    run(&mut s, "new_device_family", json!({ "name": "C", "key": "user.c", "from": "user.b", "build_on": true })).unwrap();
    let f = run(&mut s, "device_family", json!({ "family": "user.c" })).unwrap();
    let l = &f["connections"][0];
    assert_eq!((l["name"].as_str(), l["voltage"].as_f64(), l["from"]["voltage"].as_str()), (Some("L"), Some(230.0), Some("user.b")), "{f}");
    run(&mut s, "set_family_connection", json!({ "family": "user.c", "name": "L", "voltage": "400" })).unwrap();
    let f = run(&mut s, "device_family", json!({ "family": "user.c" })).unwrap();
    assert_eq!((f["connections"][0]["voltage"].as_f64(), f["connections"][0]["from"]["voltage"].as_str()), (Some(400.0), Some("user.c")), "{f}");
}

#[test]
fn values_are_kept_as_a_preset_and_a_preset_of_the_same_name_replaced() {
    // Review R44.15, concept v2 3.8: Save as preset, the same as a command.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "Socket", "key": "user.socket" })).unwrap();
    run(&mut s, "add_family_parameter", json!({ "family": "user.socket", "kind": "at_most", "name": "Protection", "values": "IP44,IP55", "keys": "ip44,ip55" })).unwrap();
    run(&mut s, "add_family_parameter", json!({ "family": "user.socket", "kind": "yes_no", "name": "USB", "keys": "usb" })).unwrap();
    let p = run(&mut s, "set_family_preset", json!({ "family": "user.socket", "name": "Outside", "values": "ip55,usb" })).unwrap();
    assert_eq!(p["preset"], "outside");
    run(&mut s, "set_family_preset", json!({ "family": "user.socket", "name": "Outside", "values": "ip44" })).unwrap();
    let f = families::get(s.project().unwrap(), "user.socket").unwrap();
    assert_eq!(f.older_form().presets.len(), 1);
    assert_eq!(f.older_form().presets[0].options, vec!["ip44".to_string()]);
    assert!(run(&mut s, "set_family_preset", json!({ "family": "user.socket", "name": "Wrong", "values": "ip99" })).is_err());
    assert!(run(&mut s, "set_family_preset", json!({ "family": "user.socket", "name": " " })).is_err());
}

#[test]
fn a_connection_point_is_moved_with_a_value_alone() {
    // Review R46.6: at_with gives the point a place of its own with the values.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "S", "key": "user.s" })).unwrap();
    run(&mut s, "set_family_connection", json!({ "family": "user.s", "name": "L", "at": "1,2,3" })).unwrap();
    let f = run(&mut s, "set_family_connection", json!({ "family": "user.s", "name": "L", "at": "5,2,3", "at_with": "ip55" })).unwrap();
    let c = &families::connections_of(s.project().unwrap(), "user.s")[0];
    assert_eq!(c.at, Some([1.0, 2.0, 3.0]), "{f}");
    // S10: stored as a rule on its place, shown as the point with the value.
    assert!(c.moved.is_empty() && c.rules.iter().any(|r| r.field == "at" && r.value == "5; 2; 3"), "{c:?}");
    assert_eq!(families::rules::view(s.project().unwrap(), "user.s", c).moved, vec![openecraft_core::model::families::PointAt { when: vec!["ip55".into()], at: [5.0, 2.0, 3.0] }]);
    run(&mut s, "set_family_connection", json!({ "family": "user.s", "name": "L", "at": "", "at_with": "ip55", "terminals": "2" })).unwrap();
    let c = &families::connections_of(s.project().unwrap(), "user.s")[0];
    assert!(c.moved.is_empty() && c.rules.is_empty(), "{c:?}");
    assert_eq!(c.terminals, Some(2.0), "Mock 47: terminals");
}

#[test]
fn rules_with_expressions_are_set_listed_and_checked_by_commands() {
    // Review R48: level Expert as commands.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "Rules", "key": "user.rules" })).unwrap();
    run(&mut s, "add_family_parameter", json!({ "family": "user.rules", "kind": "at_most", "name": "Schutzart", "values": "IP44, IP55", "keys": "ip44,ip55" })).unwrap();
    run(&mut s, "set_family_pieces", json!({ "family": "user.rules", "min": 1, "max": 3 })).unwrap();
    run(&mut s, "add_family_body", json!({ "family": "user.rules", "body": { "name": "Frame", "shape": "box", "size": [80.0, 80.0, 10.0] } })).unwrap();
    let r = run(&mut s, "set_family_rule", json!({ "family": "user.rules", "on": "body", "which": "Frame", "field": "color", "when": "Schutzart = IP55", "value": "#ff0000" })).unwrap();
    assert_eq!(r["rules"][0]["when"], "Schutzart = IP55", "{r}");
    run(&mut s, "set_family_rule", json!({ "family": "user.rules", "on": "body", "which": "0", "field": "color", "when": "Schutzart = IP55 und Anzahl > 1", "value": "#00ff00" })).unwrap();
    let e = run(&mut s, "set_family_rule", json!({ "family": "user.rules", "on": "body", "which": "0", "field": "color", "when": "Anzahl >", "value": "#00ff00" })).unwrap_err();
    assert!(e.contains("too early") || e.contains("früh"), "{e}");
    let l = run(&mut s, "family_rules", json!({ "family": "user.rules", "values": { "Schutzart": "ip55", "count": "2" } })).unwrap();
    let wins: Vec<bool> = l["rules"].as_array().unwrap().iter().map(|r| r["wins"].as_bool().unwrap()).collect();
    assert_eq!(wins, [false, true], "{l}");
    // Review R48 M11: the overview as program text.
    assert!(l["overview"].as_array().unwrap().iter().any(|x| x["text"].as_str().unwrap().contains("#00ff00")), "{l}");
    let c = run(&mut s, "check_family_expression", json!({ "family": "user.rules", "expression": "(Anzahl + 1) * 2" })).unwrap();
    assert_eq!(c["value"], "4", "{c}");
    let c = run(&mut s, "check_family_expression", json!({ "family": "user.rules", "expression": "Schutzart in (IP44" })).unwrap();
    assert_eq!(c["ok"], false);
    let r = run(&mut s, "set_family_rule", json!({ "family": "user.rules", "on": "body", "which": "0", "index": 0, "remove": true })).unwrap();
    assert_eq!(r["rules"].as_array().map(Vec::len), Some(1));
    // B1.13, P8: the line stub of the plan symbol is a target of its own.
    assert!(run(&mut s, "set_family_rule", json!({ "family": "user.rules", "on": "line_stub", "which": "0", "field": "visible", "when": "Schutzart = IP55", "value": "nein" })).is_err(), "no plan point yet");
    run(&mut s, "draw_family", json!({ "family": "user.rules", "drawing": "plan", "add": { "pins": [{ "pos": { "x": 0.0, "y": 4.0 }, "label": "" }] } })).unwrap();
    let r = run(&mut s, "set_family_rule", json!({ "family": "user.rules", "on": "line_stub", "which": "0", "field": "visible", "when": "Schutzart = IP55", "value": "nein" })).unwrap();
    assert_eq!(r["rules"][0]["value"], "nein", "{r}");
    let f = run(&mut s, "set_family_level", json!({ "family": "user.rules", "level": "expert" })).unwrap();
    assert_eq!(f["level"], "expert");
    assert!(run(&mut s, "set_family_level", json!({ "family": "user.rules", "level": "guru" })).is_err());
    let f = run(&mut s, "set_family_connection", json!({ "family": "user.rules", "name": "L{n}", "per_piece": true })).unwrap();
    // B6.1: the older yes / no is written as the way it follows the number.
    assert_eq!(f["connections"][0]["mode"], "per_piece", "{f}");
}

#[test]
fn a_body_that_cuts_takes_from_the_bodies_before_it_and_a_body_is_kept_whole_over_the_commands() {
    // B7.3: what a cut takes is the order alone; "Cuts" of older data is read once and put in
    // order, never written. "not cut away" stays a field of the body.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "Cut", "key": "user.cut_mcp" })).unwrap();
    run(&mut s, "add_family_body", json!({ "family": "user.cut_mcp", "body": { "name": "Box", "shape": "box", "size": [20.0, 20.0, 10.0] } })).unwrap();
    run(&mut s, "add_family_body", json!({ "family": "user.cut_mcp", "body": { "name": "Opening", "shape": "box", "size": [10.0, 10.0, 30.0], "join": "difference", "cuts": "chosen", "cut_list": ["Box"] } })).unwrap();
    let f = run(&mut s, "set_family_body", json!({ "family": "user.cut_mcp", "body": "Box", "fields": { "uncut": true } })).unwrap();
    assert_eq!((f["bodies"][1]["cuts"].as_str(), f["bodies"][1]["cut_list"].as_array(), f["bodies"][0]["uncut"].as_bool()), (None, None, Some(true)), "{f}");
}

#[test]
fn every_property_is_read_and_set_by_two_general_commands() {
    // B3 and appendix C test 5 (S6): a property of an element is read with family_properties
    // and set with set_family_property, always, in a layer or under a condition.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "P", "key": "user.p" })).unwrap();
    run(&mut s, "add_family_parameter", json!({ "family": "user.p", "kind": "at_most", "name": "Schutzart", "values": "IP44, IP55", "keys": "ip44,ip55" })).unwrap();
    run(&mut s, "add_family_body", json!({ "family": "user.p", "body": { "name": "Frame", "shape": "box", "size": [80.0, 80.0, 10.0] } })).unwrap();
    let at = json!({ "family": "user.p", "on": "body", "which": "Frame" });
    let with = |extra: Value| {
        let mut x = at.clone();
        x.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        x
    };
    run(&mut s, "set_family_property", with(json!({ "field": "at", "value": "1; 2; 3" }))).unwrap();
    let param = families::params::of_family(s.project().unwrap(), "user.p").list.iter().find(|p| p.values.iter().any(|v| v.key == "ip55")).unwrap().key.clone();
    run(&mut s, "set_family_property", with(json!({ "field": "color", "value": "#ff0000", "layer": format!("{param}=ip55") }))).unwrap();
    let p = run(&mut s, "family_properties", with(json!({ "values": { "Schutzart": "ip55" } }))).unwrap();
    let field = |p: &Value, f: &str| p["properties"].as_array().unwrap().iter().find(|x| x["field"] == f).cloned().unwrap();
    assert_eq!(field(&p, "at")["base"], "1; 2; 3", "{p}");
    assert_eq!(field(&p, "color")["value"], "#ff0000", "{p}");
    assert_eq!(field(&p, "color")["origin"]["rule"], 0, "{p}");
    run(&mut s, "set_family_property", with(json!({ "field": "color", "layer": format!("{param}=ip55"), "reset": true }))).unwrap();
    let p = run(&mut s, "family_properties", with(json!({ "values": { "Schutzart": "ip55" } }))).unwrap();
    assert_eq!(field(&p, "color")["origin"], "own", "{p}");
    assert!(run(&mut s, "set_family_property", with(json!({ "field": "color", "value": "#ff0000", "when": "Anzahl >" }))).is_err());
}

#[test]
fn the_elements_of_a_family_are_listed_added_moved_grouped_and_removed_by_a_few_commands() {
    // P3: a few general commands on the elements instead of one per kind and field.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "Box", "key": "user.box", "from": "socket.schuko" })).unwrap();
    let e = run(&mut s, "family_elements", json!({ "family": "user.box", "drawing": "model" })).unwrap();
    let bodies = e["elements"]["model"]["bodies"].as_array().unwrap().clone();
    assert!(!bodies.is_empty() && bodies.iter().all(|b| !b["key"].as_str().unwrap_or_default().is_empty()), "{e}");
    let added = run(&mut s, "add_family_element", json!({ "family": "user.box", "on": "body", "name": "Cover" })).unwrap();
    assert_eq!(added["which"], json!(bodies.len()));
    let e = run(&mut s, "move_family_element", json!({ "family": "user.box", "on": "body", "which": "Cover", "to": 0 })).unwrap();
    assert_eq!(e["elements"]["model"]["bodies"][0]["name"], "Cover");
    run(&mut s, "set_family_group", json!({ "family": "user.box", "drawing": "model", "group": "Top" })).unwrap();
    let e = run(&mut s, "group_family_elements", json!({ "family": "user.box", "which": "Cover", "group": "Top" })).unwrap();
    assert!(!e["elements"]["model"]["bodies"][0]["group"].as_str().unwrap_or_default().is_empty(), "{e}");
    let e = run(&mut s, "remove_family_element", json!({ "family": "user.box", "on": "body", "which": "Cover" })).unwrap();
    assert_eq!(e["elements"]["model"]["bodies"].as_array().map(Vec::len), Some(bodies.len()));
    // A parameter renamed keeps its key; its default is set by value.
    let p = run(&mut s, "set_family_parameter", json!({ "family": "user.box", "parameter": "mounting_style", "name": "Montage", "default": "surface" })).unwrap();
    assert_eq!((p["parameter"]["key"].as_str(), p["parameter"]["name"].as_str(), p["parameter"]["default"].as_str()), (Some("mounting_style"), Some("Montage"), Some("surface")));
    // B16.1: the one list of the editor and the project check; no errors.
    let problems = run(&mut s, "family_problems", json!({ "family": "user.box" })).unwrap();
    let listed = openecraft_core::family_checks::problems_of(s.project().unwrap(), "user.box");
    assert_eq!(problems["problems"].as_array().unwrap().len() + problems["hints"].as_array().unwrap().len(), listed.len(), "{problems}");
    assert!(problems["problems"].as_array().unwrap().iter().all(|p| p["severity"] != "error"), "{problems}");
}

#[test]
fn a_connection_repeats_as_a_body_by_command_too() {
    // B6.1 (review R53.6): how a connection follows the number, how many times and its step
    // are the parameters of a body; per_piece stays as the older yes / no of it.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "R", "key": "user.r" })).unwrap();
    let f = run(&mut s, "set_family_connection", json!({ "family": "user.r", "name": "L{n}", "repeat": "per_piece", "times": "count - 1", "step": "0,-20,0" })).unwrap();
    let l = &f["connections"][0];
    assert_eq!((l["mode"].as_str(), l["times"].as_str(), l["step"][1].as_f64()), (Some("per_piece"), Some("count - 1"), Some(-20.0)), "{f}");
    assert!(l.get("per_piece").is_none(), "{f}");
    let f = run(&mut s, "set_family_connection", json!({ "family": "user.r", "name": "L{n}", "repeat": "once" })).unwrap();
    assert!(f["connections"][0].get("mode").is_none(), "{f}");
    let f = run(&mut s, "set_family_connection", json!({ "family": "user.r", "name": "L{n}", "per_piece": true })).unwrap();
    assert_eq!(f["connections"][0]["mode"].as_str(), Some("per_piece"), "{f}");
    assert!(run(&mut s, "set_family_connection", json!({ "family": "user.r", "name": "L{n}", "repeat": "sometimes" })).is_err());
    assert!(run(&mut s, "set_family_connection", json!({ "family": "user.r", "name": "L{n}", "step": "1,2" })).is_err());
}

#[test]
fn rules_of_the_layers_leaving_out_and_the_built_in_family_are_commands_too() {
    // P10c finding 14: what the symbol editor changes has a command; review R55.5: the step
    // of a connection by a name.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "R", "key": "user.r" })).unwrap();
    let f = run(&mut s, "set_family_connection", json!({ "family": "user.r", "name": "L{n}", "repeat": "per_piece", "step": "piece,0,2" })).unwrap();
    assert_eq!(f["connections"][0]["steps"][0].as_str(), Some("piece"), "{f}");
    run(&mut s, "add_family_parameter", json!({ "family": "user.r", "kind": "yes_no", "name": "USB", "keys": "usb" })).unwrap();
    run(&mut s, "add_family_body", json!({ "family": "user.r", "body": { "name": "B", "shape": "box", "size": [10.0, 10.0, 10.0], "when": ["usb"] } })).unwrap();
    let r = run(&mut s, "make_family_rules", json!({ "family": "user.r" })).unwrap();
    // S10: what a command gives as Advanced shows it is stored with rules at once, nothing left.
    assert_eq!(r["rules_made"].as_u64(), Some(0), "{r}");
    let prj = s.project().unwrap();
    assert!(families::bodies_of(prj, "user.r").iter().all(|b| b.when.is_empty()), "the condition is a rule now");
    run(&mut s, "leave_out_family_drawing", json!({ "family": "user.r", "drawing": "model" })).unwrap();
    assert!(families::bodies_of(s.project().unwrap(), "user.r").is_empty());
    run(&mut s, "leave_out_family_drawing", json!({ "family": "user.r", "drawing": "plan" })).unwrap();
    assert!(run(&mut s, "leave_out_family_drawing", json!({ "family": "user.r", "drawing": "sky" })).is_err());
    // A built-in family changed in the project goes back to the built-in one, or is kept.
    let k = "socket.schuko";
    run(&mut s, "set_family_level", json!({ "family": k, "level": "expert" })).unwrap();
    assert!(families::overrides_builtin(s.project().unwrap(), k));
    run(&mut s, "take_builtin_family", json!({ "family": k, "keep": true })).unwrap();
    assert!(families::overrides_builtin(s.project().unwrap(), k));
    run(&mut s, "take_builtin_family", json!({ "family": k })).unwrap();
    assert_ne!(families::get(s.project().unwrap(), k).unwrap().level, "expert");
    assert!(run(&mut s, "take_builtin_family", json!({ "family": "user.r" })).is_err());
}

/// T4 of the cross-check after R55 (B7.6): after every command on the elements of the
/// command line and the MCP server the family is in a valid state: a group lies together, a
/// body is in a group the family has. Each body of a model with a group of two in the middle
/// is moved to each place, put into the group and taken out of it, and removed.
#[test]
fn every_command_on_the_elements_leaves_a_valid_state() {
    let fresh = || {
        let mut s = with_project(Project::default());
        run(&mut s, "new_device_family", json!({ "name": "Box", "key": "user.box" })).unwrap();
        for n in ["A", "B", "C", "D"] {
            run(&mut s, "add_family_element", json!({ "family": "user.box", "on": "body", "name": n })).unwrap();
        }
        run(&mut s, "set_family_group", json!({ "family": "user.box", "drawing": "model", "group": "G" })).unwrap();
        run(&mut s, "group_family_elements", json!({ "family": "user.box", "which": "B, C", "group": "G" })).unwrap();
        for n in ["X", "Y", "Z"] {
            run(&mut s, "add_family_element", json!({ "family": "user.box", "on": "connection", "name": n })).unwrap();
        }
        s
    };
    let s = fresh();
    assert!(openecraft_core::families::commands::invariants(s.project().unwrap(), "user.box").is_empty());
    let mut calls: Vec<(&str, Value)> = Vec::new();
    for n in ["A", "B", "C", "D"] {
        for to in 0..4 {
            calls.push(("move_family_element", json!({ "family": "user.box", "on": "body", "which": n, "to": to })));
        }
        calls.push(("group_family_elements", json!({ "family": "user.box", "which": n, "group": "G" })));
        calls.push(("group_family_elements", json!({ "family": "user.box", "which": n, "group": "" })));
        calls.push(("remove_family_element", json!({ "family": "user.box", "on": "body", "which": n })));
    }
    calls.push(("group_family_elements", json!({ "family": "user.box", "which": "A, D", "group": "G" })));
    // The connections lie in no group: a connection moved to a place lands there (B7, the
    // command Up or Down of the stack one place after the other).
    for n in ["X", "Y", "Z"] {
        for to in 0..3 {
            calls.push(("move_family_element", json!({ "family": "user.box", "on": "connection", "which": n, "to": to })));
        }
        calls.push(("remove_family_element", json!({ "family": "user.box", "on": "connection", "which": n })));
        // The other ways to the connections and bodies (check of the evidence after P11d,
        // finding (a) 4): deleting and placing a connection by `set_family_connection`.
        calls.push(("set_family_connection", json!({ "family": "user.box", "name": n, "remove": true })));
        for to in 0..3 {
            calls.push(("set_family_connection", json!({ "family": "user.box", "name": n, "position": to })));
        }
    }
    for n in ["A", "B", "C", "D"] {
        calls.push(("set_family_body", json!({ "family": "user.box", "body": n, "remove": true })));
    }
    let mut failed = Vec::new();
    for (name, args) in calls {
        let mut s = fresh();
        run(&mut s, name, args.clone()).unwrap();
        let wrong = openecraft_core::families::commands::invariants(s.project().unwrap(), "user.box");
        if !wrong.is_empty() {
            failed.push(format!("{name} {args}: {wrong:?}"));
        }
        let placed = match name {
            "set_family_connection" => args["position"].as_u64().zip(args["name"].as_str()),
            _ => args["to"].as_u64().zip(args["which"].as_str()).filter(|_| args["on"].as_str() == Some("connection")),
        };
        if let Some((to, n)) = placed {
            let names: Vec<String> = openecraft_core::families::connections_of(s.project().unwrap(), "user.box").iter().map(|c| c.name.clone()).collect();
            if names.iter().position(|x| x == n) != usize::try_from(to).ok() || names.len() != 3 {
                failed.push(format!("{name} {args}: connections {names:?}"));
            }
        }
    }
    assert!(failed.is_empty(), "{} commands leave an invalid state:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn an_arc_is_drawn_by_three_points_as_the_arc_tool_does() {
    // Review R56.13: the built-in families drawn as a person would, an arc by three points.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "Arc", "key": "user.arc" })).unwrap();
    let arc = json!({ "Arc": { "a": { "x": -2.0, "y": 0.0 }, "m": { "x": 0.0, "y": 2.0 }, "b": { "x": 2.0, "y": 0.0 } } });
    let d = run(&mut s, "draw_family", json!({ "family": "user.arc", "drawing": "plan", "add": { "prims": [arc] } })).unwrap();
    let want = openecraft_core::symlib::selection::arc(openecraft_core::geom::p(-2.0, 0.0), openecraft_core::geom::p(0.0, 2.0), openecraft_core::geom::p(2.0, 0.0)).unwrap();
    assert_eq!(d["prims"][0], serde_json::to_value(&want).unwrap(), "{d}");
    assert!(d["prims"][0].get("Curve").is_some(), "{d}");
    let line = json!({ "Arc": { "a": { "x": 0.0, "y": 0.0 }, "m": { "x": 1.0, "y": 1.0 }, "b": { "x": 2.0, "y": 2.0 } } });
    assert!(run(&mut s, "draw_family", json!({ "family": "user.arc", "drawing": "plan", "add": { "prims": [line] } })).is_err());
}

#[test]
fn variants_presets_and_parameters_keep_the_keys_and_parts_they_are_given() {
    // Review R56.13: the built-in families made anew by command keep the keys devices store
    // (variants, presets, parameters) and the parts of the variants.
    let mut s = with_project(Project::default());
    // A base family starts without the variant „Variant 1“ of a new family.
    run(&mut s, "new_device_family", json!({ "name": "Switch", "key": "user.sw", "base": true })).unwrap();
    let v = run(&mut s, "add_family_variant", json!({ "family": "user.sw", "name": "On / off", "key": "on_off", "part": "GEN.SW-1" })).unwrap();
    assert_eq!(v["variant"], "on_off");
    run(&mut s, "add_family_variant", json!({ "family": "user.sw", "name": "Two-way", "key": "two_way" })).unwrap();
    assert!(run(&mut s, "add_family_variant", json!({ "family": "user.sw", "name": "Again", "key": "two_way" })).is_err(), "a key taken already");
    run(&mut s, "set_family_variant", json!({ "family": "user.sw", "variant": "two_way", "part": "GEN.SW-2" })).unwrap();
    let form = families::params::of_family(s.project().unwrap(), "user.sw");
    let ty = form.list.iter().find(|p| p.key == families::params::TYPE).unwrap();
    let parts: Vec<(String, String)> = ty.values.iter().map(|x| (x.key.clone(), x.brings.part.clone())).collect();
    assert_eq!(parts, vec![("on_off".to_string(), "GEN.SW-1".to_string()), ("two_way".to_string(), "GEN.SW-2".to_string())]);
    // A parameter made with a name takes its key from the name, never a reserved one.
    run(&mut s, "add_family_parameter", json!({ "family": "user.sw", "kind": "exactly", "name": "Mounting style", "values": "Flush,Surface", "keys": "flush,surface" })).unwrap();
    run(&mut s, "add_family_parameter", json!({ "family": "user.sw", "kind": "exactly", "name": "Type", "values": "A,B", "keys": "a,b" })).unwrap();
    let keys: Vec<String> = families::params::of_family(s.project().unwrap(), "user.sw").list.iter().map(|p| p.key.clone()).collect();
    assert!(keys.contains(&"mounting_style".to_string()), "{keys:?}");
    assert_eq!(keys.iter().filter(|k| *k == families::params::TYPE).count(), 1, "{keys:?}");
    // A preset with a key of its own replaces the preset of that key.
    run(&mut s, "set_family_preset", json!({ "family": "user.sw", "name": "Outdoor socket outlet", "key": "outdoor", "values": "surface" })).unwrap();
    run(&mut s, "set_family_preset", json!({ "family": "user.sw", "name": "Outdoor", "key": "outdoor", "values": "flush" })).unwrap();
    let f = families::get(s.project().unwrap(), "user.sw").unwrap();
    let presets: Vec<(String, String)> = f.older_form().presets.iter().map(|p| (p.key.clone(), p.name.clone())).collect();
    assert_eq!(presets, vec![("outdoor".to_string(), "Outdoor".to_string())]);
}

#[test]
fn an_element_deleted_in_a_family_built_on_another_is_hidden_there_and_shown_again() {
    // Review R59.2: 2D as 3D – the drawing of a family built on another takes over element by
    // element; deleted there, an element of the base is hidden in that family only, and the
    // command shows it again as the arrow of the overview does.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "Base", "key": "user.b2", "base": true })).unwrap();
    let circle = |r: f64| json!({ "Circle": { "c": { "x": 0.0, "y": 0.0 }, "r": r, "fill": false } });
    run(&mut s, "draw_family", json!({ "family": "user.b2", "drawing": "schematic", "add": { "prims": [circle(3.0), circle(5.0)] } })).unwrap();
    run(&mut s, "new_device_family", json!({ "name": "Child", "key": "user.c2", "from": "user.b2", "build_on": true })).unwrap();
    let d = run(&mut s, "family_drawing", json!({ "family": "user.c2", "drawing": "schematic" })).unwrap();
    let first = d["ids"][0].as_str().unwrap().to_string();
    run(&mut s, "remove_family_element", json!({ "family": "user.c2", "on": "schematic", "which": first })).unwrap();
    let count = |s: &mut _, k: &str| run(s, "family_drawing", json!({ "family": k, "drawing": "schematic" })).unwrap()["prims"].as_array().map_or(0, Vec::len);
    assert_eq!((count(&mut s, "user.b2"), count(&mut s, "user.c2")), (2, 1));
    let h = run(&mut s, "show_family_element", json!({ "family": "user.c2", "drawing": "schematic" })).unwrap();
    assert_eq!(h["hidden"][0]["element"], first.as_str(), "{h}");
    // A change of the base reaches the element it takes over.
    run(&mut s, "draw_family", json!({ "family": "user.b2", "drawing": "schematic", "add": { "prims": [circle(7.0)] } })).unwrap();
    assert_eq!(count(&mut s, "user.c2"), 2);
    let h = run(&mut s, "show_family_element", json!({ "family": "user.c2", "drawing": "schematic", "element": first })).unwrap();
    assert_eq!(h["hidden"], json!([]), "{h}");
    assert_eq!(count(&mut s, "user.c2"), 3);
}

#[test]
fn an_element_taken_over_is_hidden_with_a_variant_only() {
    // Review R59.2: in a variant as with a value – deleted there, the element of the base form
    // is hidden with it only.
    let mut s = with_project(Project::default());
    run(&mut s, "new_device_family", json!({ "name": "V", "key": "user.v2" })).unwrap();
    run(&mut s, "add_family_variant", json!({ "family": "user.v2", "name": "One" })).unwrap();
    run(&mut s, "add_family_variant", json!({ "family": "user.v2", "name": "Two" })).unwrap();
    let line = json!({ "Line": { "a": { "x": 0.0, "y": 0.0 }, "b": { "x": 2.0, "y": 0.0 }, "dashed": false } });
    let d = run(&mut s, "draw_family", json!({ "family": "user.v2", "drawing": "plan", "add": { "prims": [line] } })).unwrap();
    let id = d["ids"][0].as_str().unwrap().to_string();
    let variants: Vec<String> = d["layers"].as_array().unwrap().iter().filter(|l| l["role"] != "option").map(|l| l["key"].as_str().unwrap().to_string()).collect();
    run(&mut s, "remove_family_element", json!({ "family": "user.v2", "on": "plan", "which": id, "in": variants[1] })).unwrap();
    let prj = s.project().unwrap();
    let u = drawings::stored(prj, &drawings::own_drawing(prj, "user.v2", Drawing::Plan)).unwrap();
    assert_eq!(openecraft_core::symbols::layers::prims(&u.prims, &u.layers, &variants[0], &[]).len(), 1);
    assert!(openecraft_core::symbols::layers::prims(&u.prims, &u.layers, &variants[1], &[]).is_empty());
}
