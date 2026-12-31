//! Installation commands: socket outlets, switches, lights and heating elements put
//! into the rooms for a protective device of the schematic (they go into the schematic
//! with a cable), devices of the schematic placed in the rooms, and the final circuits
//! read from the schematic with their cable lengths (3D routing) and voltage drops
//! ([`openecraft_core::installation`]).

use crate::builtin::common::num_in;
use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::analysis::Analysis;
use openecraft_core::families;
use openecraft_core::installation as inst;
use openecraft_core::model::families::{DeviceFamily, FamilyChoice};
use openecraft_core::model::Project;
use openecraft_core::netlist::Netlist;
use openecraft_core::panel;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Installation;

impl Plugin for Installation {
    fn info(&self) -> Info {
        info("installation", tr_const!("Installation"), tr_const!("Socket outlets, switches, lights and heating elements in the rooms and in the schematic, the final circuits of the schematic with their cable lengths and voltage drops"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

const BREAKER: &str = tr_const!("Device tag of its protective device (circuit breaker, RCBO, fuse) in the schematic");
const ROOM: &str = tr_const!("Room (location, e.g. +ROOM1)");
const X: &str = tr_const!("x in the plant in mm");
const FAMILY: &str = tr_const!("Device family key, e.g. socket.schuko");
const VARIANT: &str = tr_const!("Variant key, e.g. 2 for a double socket outlet (default: the first)");
const VALUES: &str = tr_const!("Parameter values as JSON, e.g. {\"variant\": \"2\", \"usb\": true}: the variant and each option or group of options (see device_family); over variant and options");
const OPTIONS: &str = tr_const!("Option keys separated by commas, e.g. usb or lid,usb; empty: none");
const TEXT: &str = tr_const!("Text shown at the symbol, e.g. what is connected");
const Z: &str = tr_const!("z in the plant (towards the front) in mm");

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "plan_symbols",
        help: tr_const!("Lists the symbols of installation plans (IEC 60617-11) a part can be shown with: key and name"),
        params: &[],
        run: |c, a| plan_symbols(c.project(), a),
    },
    CtxSpec {
        name: "list_breakers",
        help: tr_const!("Lists the protective devices of the mains for final circuits (up to 32 A): rated current, characteristic, phases, residual current protection and whether spare"),
        params: &[optional("spare", Kind::Bool, tr_const!("Only the spare ones (feeding nothing yet)"))],
        run: |c, a| list_breakers(c.project(), a),
    },
    CtxSpec {
        name: "list_device_families",
        help: tr_const!("Lists the device families of socket outlets, switches, lights and boxes: their variants, each a part with its schematic symbol, plan symbol and 3D model, and the options they can be fitted with; with their base family"),
        params: &[optional("query", Kind::Str, tr_const!("Text in the key or name"))],
        run: |c, a| list_device_families(c.project(), a),
    },
    CtxSpec {
        name: "device_family",
        help: tr_const!("Shows a device family: its variants and options (those of its base families too), combinations, suggested texts, parameters (the variant and each option or group of options as a typed value), its connections with the family each field comes from, every field it holds itself (own); with a variant and options the part, symbols and marks they come to"),
        params: &[param("family", Kind::Str, FAMILY), optional("variant", Kind::Str, VARIANT), optional("options", Kind::Str, OPTIONS)],
        run: |c, a| device_family(c.project(), a),
    },
    CtxSpec {
        name: "define_device_family",
        help: tr_const!("Defines a device family of the project or changes it (a built-in key gives the project's own version): key, name, base family, variants with part and symbols, options with mark, accessory and the variants they fit, combinations, suggested texts"),
        params: &[param("family", Kind::Object, tr_const!("The family as JSON: key, name, parent, variants [{key, name, part, plan_symbol, schematic_symbol, values}], options [{key, name, mark, accessory, variants, change, values}], combinations [{variant, options, part}], texts, values ({property key: value}, what every device of the family has unless its variant, an option or the device sets its own), schematic and plan (keys of user symbols with the layers of its variants and options, see define_user_symbol)"))],
        run: |c, a| c.edit(|p| define_device_family(p, a)),
    },
    CtxSpec {
        name: "use_device_families",
        help: tr_const!("Puts device families with their drawings into the project as they are (a family of the user's library the project is to use, its base families first), replacing families and symbols of the same keys"),
        params: &[param("library", Kind::Object, tr_const!("The families and drawings as JSON: families (a list, each as define_device_family takes it, the base families first) and symbols (the user symbols of their drawings)"))],
        run: |c, a| c.edit(|p| use_device_families(p, a)),
    },
    CtxSpec {
        name: "remove_device_family",
        help: tr_const!("Removes a device family of the project (a built-in one comes back as it was)"),
        params: &[param("family", Kind::Str, FAMILY)],
        run: |c, a| c.edit(|p| remove_device_family(p, a)),
    },
    CtxSpec {
        name: "set_device_variant",
        help: tr_const!("Sets the variant, options and text at the symbol of a socket outlet, switch, light or box in a room: it becomes the part they come to, the device in the schematic gets it with the accessories of the options, and its installation page is drawn again with the variant's symbol"),
        params: &[
            optional("item", Kind::Int, tr_const!("Id of the item in the room")),
            optional("device", Kind::Str, tr_const!("Device tag instead of the item id")),
            optional("variant", Kind::Str, VARIANT),
            optional("options", Kind::Str, OPTIONS),
            optional("text", Kind::Str, TEXT),
            optional("values", Kind::Object, VALUES),
        ],
        run: |c, a| c.edit(|p| set_device_variant(p, a)),
    },
    CtxSpec {
        name: "set_product_series",
        help: tr_const!("Chooses the product series (a manufacturer's range with its order number pattern) the project takes for a device family; its devices get the parts of the series where they exist. Without a series: the generic parts. Answers the products of the family per series"),
        params: &[
            param("family", Kind::Str, tr_const!("Key of the device family")),
            optional("series", Kind::Str, tr_const!("Key of the product series; empty: none")),
        ],
        run: |c, a| c.edit(|p| set_product_series(p, a)),
    },
    CtxSpec {
        name: "list_circuits",
        help: tr_const!("Lists the final circuits of the schematic with the socket outlets, switches, lights and heating elements behind their protective devices (kind, part, room), their connections and cables with the lengths of their 3D routes (estimated where not routed), currents and voltage drops"),
        params: &[
            optional("breaker", Kind::Str, tr_const!("Only the circuit of this protective device")),
            optional("unplaced", Kind::Bool, tr_const!("Only the devices not placed yet")),
            optional("estimate", Kind::Bool, tr_const!("Estimate the lengths along the installation zones instead of routing in 3D (faster)")),
        ],
        run: |c, a| list_circuits(c.project(), a),
    },
    CtxSpec {
        name: "place_installation",
        help: tr_const!("Puts a socket outlet, switch, light, heating element, junction box or device connection box for a protective device into a room at a point of the plant (a ceiling light on the ceiling there, anything else on the nearest wall at its mounting height; outside the room on the outside of its nearest wall) and into the schematic: a new device on the installation page of the circuit with a cable from the device before it or from the device given; without a protective device only into the room (data and antenna outlets, smoke alarms)"),
        params: &[
            optional("breaker", Kind::Str, BREAKER),
            param("room", Kind::Str, ROOM),
            optional("part", Kind::Str, tr_const!("Part number, e.g. GEN.SOCKET-F-UP, GEN.SW-ONOFF-UP, GEN.LAMP-CEILING-LED, GEN.JBOX-UP, GEN.SOCKET-CEE-16-5P")),
            optional("family", Kind::Str, tr_const!("Device family instead of the part: the part of its variant and options")),
            optional("variant", Kind::Str, VARIANT),
            optional("options", Kind::Str, OPTIONS),
            optional("text", Kind::Str, TEXT),
            param("x", Kind::Num, X),
            param("z", Kind::Num, Z),
            optional("from", Kind::Str, tr_const!("Device or junction box of the circuit the cable comes from (default: the device before it)")),
            optional("tag", Kind::Str, tr_const!("Device tag (default: the room, the letter code of the kind and the next number)")),
            optional("height", Kind::Num, tr_const!("Mounting height above the floor in mm (default: that of the part)")),
            optional("cable", Kind::Str, tr_const!("Cable tag (default: the next free -W)")),
            optional("cable_type", Kind::Str, tr_const!("Cable type (default: NYM-J for its cores and cross-section)")),
            optional("cable_part", Kind::Str, tr_const!("Part number of the cable")),
            optional("cores", Kind::Int, tr_const!("Number of cores of the cable (default: 3, three-phase 5)")),
            optional("cross_section", Kind::Num, tr_const!("Cross-section of the cable in mm² (default: for the protective device)")),
            optional("length", Kind::Num, tr_const!("Known length of the cable in m (taken instead of the 3D route)")),
        ],
        run: place_installation,
    },
    CtxSpec {
        name: "add_installation_plan_pages",
        help: tr_const!("Adds an installation plan page for every level with rooms that has none yet; the pages are drawn from the rooms, and what is dragged on them moves in the layout"),
        params: &[optional("building", Kind::Str, tr_const!("Building (location, e.g. +B1); without it: all buildings"))],
        run: add_plan_pages,
    },
    CtxSpec {
        name: "place_circuit_device",
        help: tr_const!("Places a socket outlet, switch, light or heating element of a circuit of the schematic in a room at a point of the plant like place_installation (one placed before moves), or makes an item placed without a device tag that device"),
        params: &[
            param("device", Kind::Str, tr_const!("Device tag in the schematic, e.g. +ROOM1-XD1")),
            optional("room", Kind::Str, ROOM),
            optional("x", Kind::Num, X),
            optional("z", Kind::Num, Z),
            optional("part", Kind::Str, tr_const!("Part for a device without one (default: the generic part of its kind)")),
            optional("item", Kind::Int, tr_const!("Id of a socket outlet, switch, light or heating element placed without a device tag to become the device (instead of room, x and z)")),
        ],
        run: place_circuit_device,
    },
    CtxSpec {
        name: "write_circuit_cables",
        help: tr_const!("Writes the lengths of the cables of the final circuits (of their 3D routes, estimated where not routed) into the cable list"),
        params: &[],
        run: write_circuit_cables,
    },
    CtxSpec {
        name: "set_plan_symbol",
        help: tr_const!("Sets the symbol of a part on installation plans (a key of plan_symbols or another symbol of the library); a part of a catalog is copied into the project first"),
        params: &[
            param("part", Kind::Str, tr_const!("Part number")),
            optional("symbol", Kind::Str, tr_const!("Symbol key, e.g. inst_thermostat; empty: the symbol of its kind")),
        ],
        run: set_plan_symbol,
    },
    CtxSpec {
        name: "list_knx_devices",
        help: tr_const!("Lists the KNX devices (a part with Bus: KNX or the fieldbus KNX) with their individual addresses, lines, parts, functions placed of the templates of their parts, bus current and power supply current"),
        params: &[],
        run: |c, _| Ok(list_knx_devices(c.project())),
    },
    CtxSpec {
        name: "number_knx_addresses",
        help: tr_const!("Numbers the individual addresses of the KNX devices of a line in schematic order: the devices without an address, with all also those of the line; power supplies get the line"),
        params: &[
            param("line", Kind::Str, tr_const!("KNX line as area.line, e.g. 1.1")),
            optional("start", Kind::Int, tr_const!("First device number (default 1); numbers other devices of the line have are skipped")),
            optional("all", Kind::Bool, tr_const!("Renumber the devices of the line that have an address too")),
        ],
        run: |c, a| c.edit(|p| number_knx_addresses(p, a)),
    },
];

fn knx_json(d: &openecraft_core::knx::Device) -> Value {
    json!({
        "tag": d.tag, "address": d.address_text, "line": d.address.map(|a| a.line_of().to_string()), "parts": d.parts, "description": d.description,
        "functions_placed": d.functions.0, "functions": d.functions.1, "bus_current_ma": d.bus_current, "bus_current_stated": d.current_known, "supply_ma": d.supply,
    })
}

fn list_knx_devices(prj: &Project) -> Value {
    Value::Array(openecraft_core::knx::devices(prj).iter().map(knx_json).collect())
}

fn number_knx_addresses(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let text = a.req("line").trim();
    let line = openecraft_core::knx::Address::parse(text).filter(|l| l.device.is_none()).ok_or_else(|| tr_fmt!("'{}' is no KNX line (area.line, e.g. 1.1)", text))?;
    let start = a.int("start").unwrap_or(1);
    let start = u8::try_from(start).ok().filter(|s| *s >= 1).ok_or_else(|| tr_fmt!("The first device number must be 1 to 255, not {}", start))?;
    let changes = openecraft_core::knx::numbering(prj, line, start, a.flag("all"));
    let mut out = Vec::new();
    for (tag, address) in changes {
        openecraft_core::tables::set_property(prj, &openecraft_core::properties::Object::Device(tag.clone()), openecraft_core::knx::ADDRESS, &address.to_string())?;
        out.push(json!({ "tag": tag, "address": address.to_string() }));
    }
    Ok(json!({ "line": line.to_string(), "numbered": out }))
}

/// The circuits of the schematic: with the 3D routing, or estimated.
fn circuits(prj: &Project, estimate: bool) -> Vec<inst::Circuit> {
    if estimate {
        let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
        let conns = openecraft_core::netlist::connections(prj, &nl, &open);
        return inst::circuits(prj, &nl, &conns, None);
    }
    let an = Analysis::build(prj);
    inst::circuits(prj, &an.netlist, &an.connections, Some(&|k: &str| an.routing.routed_length(k)))
}

fn circuit_json(prj: &Project, supply: &inst::Supply, c: &inst::Circuit, unplaced: bool) -> Value {
    let r2 = |v: f32| (v * 100.0).round() / 100.0;
    let run = inst::run(prj, supply, c);
    let devices: Vec<Value> = c
        .devices
        .iter()
        .filter(|d| !unplaced || d.placed.is_none())
        .map(|d| {
            json!({
                "device": d.tag, "kind": d.kind.key(), "text": d.text, "part": d.part.clone().unwrap_or_else(|| d.kind.default_part().to_string()), "own_part": d.part.is_some(),
                "room": d.placed.map(|(ri, _)| prj.layout.enclosures[ri].name.clone()), "item": d.placed.map(|p| p.1),
            })
        })
        .collect();
    let legs: Vec<Value> = c
        .legs
        .iter()
        .map(|l| json!({ "from": l.from, "to": l.to, "cable": l.cable, "cable_type": l.cable_type, "cross_section": l.mm2, "length": l.length.map(r2), "routed": l.routed }))
        .collect();
    json!({
        "breaker": c.breaker, "text": c.text, "rated": c.rated, "characteristic": c.characteristic, "three_phase": c.three_phase,
        "board": c.board.map(|ei| prj.layout.enclosures[ei].name.clone()), "page": c.page.map(|k| prj.pages[k].name.clone()),
        "placed": c.placed(), "devices": devices, "connections": legs,
        "length": r2(run.length), "routed": run.routed, "current": run.current.map(r2), "voltage": r2(run.voltage),
        "drop_v": run.drop.map(|d| r2(d.0)), "drop_percent": run.drop.map(|d| r2(d.1)), "feeder_drop_percent": run.upstream.map(r2),
        "total_drop_percent": run.total().map(r2), "ampacity": run.ampacity,
    })
}

fn room_arg(prj: &Project, a: &Args) -> Result<usize, String> {
    let room = a.str("room").map(str::trim).unwrap_or("");
    prj.layout.enclosures.iter().position(|e| e.is_room() && e.name == room).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No room named {}", room)))
}

/// Where device `tag` is placed: its item.
fn placed_json(prj: &Project, tag: &str) -> Result<Value, String> {
    let (ri, it) = prj.layout.find_device(tag).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No socket outlet, switch or light {}", tag)))?;
    let e = &prj.layout.enclosures[ri];
    Ok(json!({ "id": it.id, "device": tag, "part": it.part, "room": e.name, "face": panel::room_face_key(e, it.face), "x": it.x, "y": it.y }))
}

fn place_installation(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let ri = room_arg(prj, a)?;
        let at = [a.num("x").unwrap_or(0.0), a.num("z").unwrap_or(0.0)];
        let text = |k: &str| a.str(k).map(str::trim).filter(|v| !v.is_empty()).map(String::from);
        let cores = match a.int("cores") {
            Some(n) if !(1..=60).contains(&n) => return Err(tr("The number of cores must be from 1 to 60").to_string()),
            n => n.map(|n| n as usize),
        };
        let opts = inst::Options {
            from: text("from"),
            tag: text("tag"),
            cable: text("cable"),
            cable_type: text("cable_type"),
            cable_part: text("cable_part"),
            cores,
            mm2: num_in(a, "cross_section", 0.1, 1000.0)?,
            length: num_in(a, "length", 0.0, 100_000.0)?,
            height: num_in(a, "height", 0.0, 100_000.0)?,
        };
        let choice = family_choice(prj, a)?;
        let resolved = match &choice {
            Some(c) if !c.family.is_empty() => Some(families::resolve_choice(prj, c)?.part),
            _ => None,
        };
        let part = match (a.str("part").map(str::trim).filter(|p| !p.is_empty()), resolved) {
            (Some(p), Some(r)) if p != r => return Err(tr_fmt!("Part {} is not the part {} of the variant and options", p, r)),
            (_, Some(r)) => r,
            (Some(p), None) => p.to_string(),
            (None, None) => return Err(tr("Give a part or a device family").to_string()),
        };
        let part = part.as_str();
        let Some(breaker) = text("breaker") else {
            // Only into the room, with the device tag given.
            let id = inst::place_at(prj, ri, part, at, opts.height)?;
            if let Some(tag) = &opts.tag {
                inst::name_item(prj, id, tag).inspect_err(|_| prj.layout.enclosures[ri].items.retain(|i| i.id != id))?;
            }
            if let Some(c) = choice {
                inst::set_family(prj, id, c).inspect_err(|_| prj.layout.enclosures[ri].items.retain(|i| i.id != id))?;
            }
            let e = &prj.layout.enclosures[ri];
            let it = e.item(id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No socket outlet, switch or light {}", id)))?;
            let device = if it.tag.is_empty() { Value::Null } else { json!(it.tag) };
            return Ok(json!({ "id": id, "device": device, "part": it.part, "room": e.name, "face": panel::room_face_key(e, it.face), "x": it.x, "y": it.y }));
        };
        let tag = inst::add_device(prj, &breaker, part, ri, at, &opts)?;
        if let Some(c) = choice {
            if let Some(id) = prj.layout.enclosures.get(ri).and_then(|e| e.items.iter().find(|i| i.tag == tag)).map(|i| i.id) {
                inst::set_family(prj, id, c)?;
            }
        }
        let mut out = placed_json(prj, &tag)?;
        let page = prj.pages.iter().find(|pg| prj.layout.installation_pages.contains(&pg.id) && pg.symbols.iter().any(|s| s.tag == tag)).map(|pg| pg.name.clone());
        let cable = prj.cables.iter().find(|c| c.own(prj, "cable.target").is_some_and(|t| t == tag));
        out["page"] = json!(page);
        out["cable"] = json!(cable.map(|c| c.tag.clone()));
        out["from"] = json!(cable.and_then(|c| c.own(prj, "cable.source").map(|v| v.into_owned())));
        Ok(out)
    })
}

fn add_plan_pages(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let pages = inst::add_plan_pages(prj, a.str("building"), None)?;
        Ok(json!({ "pages": pages.iter().map(|i| json!({ "page": prj.pages[*i].name, "description": prj.pages[*i].description })).collect::<Vec<_>>() }))
    })
}

fn list_breakers(prj: &Project, a: &Args) -> Result<Value, String> {
    let nl = Netlist::build(prj, true);
    let list = inst::breakers(prj, &nl);
    Ok(Value::Array(
        list.into_iter()
            .filter(|b| !a.flag("spare") || b.spare)
            .map(|b| json!({ "breaker": b.tag, "text": b.text, "rated": b.rated, "characteristic": b.characteristic, "phases": b.phases, "residual_ma": b.residual, "spare": b.spare }))
            .collect(),
    ))
}

fn list_circuits(prj: &Project, a: &Args) -> Result<Value, String> {
    let only = a.str("breaker").map(str::trim);
    let list = circuits(prj, a.flag("estimate"));
    let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    let supply = inst::Supply::of(prj, &nl, &openecraft_core::netlist::connections(prj, &nl, &open));
    let out: Vec<Value> = list.iter().filter(|c| only.is_none_or(|b| c.breaker == b)).map(|c| circuit_json(prj, &supply, c, a.flag("unplaced"))).collect();
    if let (Some(b), true) = (only, out.is_empty()) {
        return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No socket outlet, switch, light or heating element behind {} in the schematic", b)));
    }
    Ok(Value::Array(out))
}

fn place_circuit_device(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let tag = a.req("device").trim().to_string();
        let list = circuits(prj, true);
        let sc = inst::circuit_of(&list, &tag).ok_or_else(|| tr_fmt!("{} is no socket outlet, switch, light or heating element of a circuit of the schematic", tag))?.clone();
        match a.int("item").and_then(|v| u64::try_from(v).ok()) {
            Some(item) => inst::link_device(prj, &sc, &tag, item)?,
            None => {
                let ri = room_arg(prj, a)?;
                inst::place_device(prj, &sc, &tag, ri, a.str("part").unwrap_or(""), [a.num("x").unwrap_or(0.0), a.num("z").unwrap_or(0.0)])?;
            }
        }
        let mut out = placed_json(prj, &tag)?;
        out["breaker"] = json!(sc.breaker);
        Ok(out)
    })
}

fn write_circuit_cables(ctx: &mut Ctx, _: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let list = circuits(prj, false);
        let n = inst::write_cables(prj, &list);
        let cables: Vec<Value> = list.iter().flat_map(|c| &c.legs).filter(|l| !l.cable.is_empty()).filter_map(|l| prj.cables.iter().find(|x| x.tag == l.cable)).map(|c| json!({ "cable": c.tag, "length": c.length, "cable_type": c.cable_type })).collect();
        Ok(json!({ "cables": n, "list": cables }))
    })
}

fn plan_symbols(prj: &Project, _: &Args) -> Result<Value, String> {
    let list: Vec<Value> = openecraft_core::parts::PLAN_SYMBOLS.iter().filter(|(k, _)| prj.symbol(k).is_some()).map(|(k, n)| json!({ "key": k, "name": tr(n) })).collect();
    Ok(json!(list))
}

fn set_plan_symbol(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let number = a.req("part");
        let symbol = a.str("symbol").unwrap_or_default().trim().to_string();
        if !symbol.is_empty() && prj.symbol(&symbol).is_none() {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown symbol: {}", symbol)));
        }
        inst::take_part(prj, number).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown part: {}", number)))?;
        let part = prj.parts.iter_mut().find(|p| p.number == number).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown part: {}", number)))?;
        part.plan_symbol = symbol;
        let part = part.clone();
        let shown = inst::kind_of(&part).map(|k| inst::plan_symbol(prj, &part, k));
        Ok(json!({ "part": part.number, "plan_symbol": part.plan_symbol, "shown": shown }))
    })
}

/// The option keys of argument `options` (`None`: not given; empty: none).
fn options_arg(a: &Args) -> Option<Vec<String>> {
    a.str("options").map(|o| o.split([',', ' ']).map(str::trim).filter(|k| !k.is_empty()).map(String::from).collect())
}

/// The parameter values given (`values`, a JSON object; `true`/`false` and numbers as
/// text).
fn values_arg(a: &Args) -> Result<Option<std::collections::BTreeMap<String, String>>, String> {
    let Some(v) = a.value("values") else { return Ok(None) };
    let map = v.as_object().ok_or_else(|| tr("The values need to be a JSON object").to_string())?;
    Ok(Some(map.iter().map(|(k, v)| (k.clone(), v.as_str().map(String::from).unwrap_or_else(|| v.to_string()))).collect()))
}

/// The family, variant, options and text given (`None`: none of them).
fn family_choice(prj: &Project, a: &Args) -> Result<Option<FamilyChoice>, String> {
    let family = a.str("family").map(|f| f.trim().to_string());
    let variant = a.str("variant").map(|v| v.trim().to_string());
    let options = options_arg(a);
    let text = a.str("text").map(|t| t.trim().to_string());
    if family.is_none() && variant.is_none() && options.is_none() && text.is_none() {
        return Ok(None);
    }
    let family = family.unwrap_or_default();
    if family.is_empty() && (variant.as_ref().is_some_and(|v| !v.is_empty()) || options.as_ref().is_some_and(|o| !o.is_empty())) {
        return Err(tr("A variant or options need a device family").to_string());
    }
    if !family.is_empty() && families::get(prj, &family).is_none() {
        return Err(tr_fmt!("Unknown device family {}", family));
    }
    let chosen = families::choice(prj, &family, &variant.unwrap_or_default(), &options.unwrap_or_default());
    Ok(Some(FamilyChoice { text: text.unwrap_or_default(), ..chosen }))
}

fn family_json(prj: &Project, f: &DeviceFamily) -> Value {
    let base = families::get(prj, &f.parent);
    json!({
        "key": f.key,
        "name": families::title(f),
        "parent": if f.parent.is_empty() { Value::Null } else { json!(f.parent) },
        "parent_name": base.map(families::title),
        "builtin": f.builtin,
        "variants": families::variants(prj, &f.key).len(),
        "options": families::options(prj, &f.key).len(),
    })
}

fn list_device_families(prj: &Project, a: &Args) -> Result<Value, String> {
    let q = a.str("query").unwrap_or_default().to_lowercase();
    let list: Vec<Value> = families::all(prj).into_iter().filter(|f| q.is_empty() || f.key.to_lowercase().contains(&q) || families::title(f).to_lowercase().contains(&q)).map(|f| family_json(prj, f)).collect();
    Ok(json!(list))
}

fn device_family(prj: &Project, a: &Args) -> Result<Value, String> {
    let key = a.req("family").trim();
    let f = families::get(prj, key).ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
    let variants: Vec<Value> = families::variants(prj, key)
        .into_iter()
        .map(|(of, v)| json!({ "key": v.key, "name": families::name_of(of, &v.name), "from": of.key, "part": v.part, "plan_symbol": v.plan_symbol, "schematic_symbol": v.schematic_symbol }))
        .collect();
    let options: Vec<Value> = families::options(prj, key)
        .into_iter()
        .map(|(of, o)| json!({ "key": o.key, "name": families::name_of(of, &o.name), "from": of.key, "mark": o.mark, "accessory": o.accessory, "variants": o.variants }))
        .collect();
    let combinations: Vec<Value> = families::combinations(prj, key).into_iter().map(|c| json!({ "variant": c.variant, "options": c.options, "part": c.part })).collect();
    let mut out = family_json(prj, f);
    out["variants"] = json!(variants);
    out["options"] = json!(options);
    out["combinations"] = json!(combinations);
    out["texts"] = json!(families::texts(prj, key));
    out["parameters"] = json!(families::params::of_device(prj, key));
    // The connections as the family has them, inherited field by field, and where each field
    // comes from (concept v2 0.6: what the symbol editor shows as "from …").
    out["connections"] = json!(families::connections_of(prj, key)
        .into_iter()
        .map(|c| {
            let from = families::connection_origin(prj, key, &c.name);
            let mut v = serde_json::to_value(&c).unwrap_or(Value::Null);
            v["from"] = json!(from);
            v
        })
        .collect::<Vec<_>>());
    // Every field the family holds itself, as the project file keeps it (measured in R40:
    // bodies, connections, constants, zero point, mounting and the rest could not be read).
    out["own"] = serde_json::to_value(f).unwrap_or(Value::Null);
    let variant = a.str("variant").unwrap_or_default().trim().to_string();
    out["resolved"] = match families::resolve(prj, key, &variant, &options_arg(a).unwrap_or_default()) {
        Ok(r) => json!({ "variant": r.variant, "options": r.options, "part": r.part, "accessories": r.accessories, "plan_symbol": r.plan_symbol, "schematic_symbol": r.schematic_symbol, "marks": r.marks }),
        Err(e) => json!({ "error": e }),
    };
    Ok(out)
}

fn define_device_family(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let v = a.value("family").cloned().unwrap_or(Value::Null);
    let f = serde_json::from_value::<super::families::WithForm>(v).map_err(|e| tr_fmt!("Not a valid device family: {}", e))?.family();
    let key = f.key.clone();
    families::define(prj, f)?;
    let f = families::get(prj, &key).ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
    Ok(family_json(prj, f))
}

fn use_device_families(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let lib = a.value("library").cloned().unwrap_or(Value::Null);
    let fams: Vec<DeviceFamily> = serde_json::from_value(lib.get("families").cloned().unwrap_or(Value::Null)).map_err(|e| tr_fmt!("Not a valid device family: {}", e))?;
    let symbols: Vec<openecraft_core::symlib::UserSymbol> = match lib.get("symbols") {
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| tr_fmt!("Not a valid symbol: {}", e))?,
        None => Vec::new(),
    };
    if fams.iter().any(|f| f.key.trim().is_empty()) {
        return Err(tr("A device family needs a key").to_string());
    }
    let keys = families::library::put(prj, fams, symbols);
    Ok(json!({ "families": keys }))
}

fn remove_device_family(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = a.req("family").trim();
    let removed = families::remove(prj, key)?;
    if !removed && families::builtin_family(key).is_none() {
        return Err(tr_fmt!("Unknown device family {}", key));
    }
    Ok(json!({ "removed": removed }))
}

fn set_device_variant(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let id = match (a.int("item"), a.str("device").map(str::trim).filter(|t| !t.is_empty())) {
        (Some(id), None) => id as u64,
        (None, Some(tag)) => match panel::rooms(&prj.layout).into_iter().find_map(|ri| prj.layout.enclosures[ri].items.iter().find(|i| i.tag == tag).map(|i| i.id)) {
            Some(id) => id,
            // A device of a family elsewhere (a circuit breaker of a distribution board).
            None if !families::of_device(prj, tag).family.is_empty() => return set_device_family(prj, tag, a),
            None => return Err(tr_fmt!("Device {} is in no room", tag)),
        },
        _ => return Err(tr("Give either the item or the device").to_string()),
    };
    let item = panel::rooms(&prj.layout).into_iter().find_map(|ri| prj.layout.enclosures[ri].item(id).cloned()).ok_or_else(|| tr_fmt!("No socket outlet, switch or light {}", id))?;
    let current = families::of_item(prj, &item);
    // What is not given stays: another variant keeps the options that fit it.
    let mut choice = current.clone();
    if let Some(v) = a.str("variant").map(str::trim) {
        let fitting = |k: &String| families::options(prj, &current.family).iter().any(|(_, o)| &o.key == k && families::fits(o, v));
        let kept: Vec<String> = choice.options().into_iter().filter(fitting).collect();
        choice = families::rechosen(prj, &choice, v, &kept);
    }
    if let Some(o) = options_arg(a) {
        choice = families::rechosen(prj, &choice, choice.variant(), &o);
    }
    if let Some(t) = a.str("text") {
        choice.text = t.trim().to_string();
    }
    if let Some(values) = values_arg(a)? {
        if choice.family.is_empty() {
            return Err(tr("A variant or options need a device family").to_string());
        }
        choice = families::with_values(prj, &choice, &values)?;
    }
    if choice.family.is_empty() && (!choice.variant().is_empty() || !choice.options().is_empty()) {
        return Err(tr("A variant or options need a device family").to_string());
    }
    let c = inst::set_family(prj, id, choice)?;
    let item = panel::rooms(&prj.layout).into_iter().find_map(|ri| prj.layout.enclosures[ri].item(c.item).cloned()).unwrap_or_default();
    Ok(json!({ "item": c.item, "device": item.tag, "old_part": c.old_part, "part": c.part, "family": item.family.family, "variant": item.family.variant(), "options": item.family.options(), "text": item.family.text, "schematic_pages": c.symbols }))
}

/// `set_device_variant` for device `tag` without an item in a room.
fn set_device_family(prj: &mut Project, tag: &str, a: &Args) -> Result<Value, String> {
    let current = families::of_device(prj, tag);
    let mut choice = current.clone();
    if let Some(v) = a.str("variant").map(str::trim) {
        let fitting = |k: &String| families::options(prj, &current.family).iter().any(|(_, o)| &o.key == k && families::fits(o, v));
        let kept: Vec<String> = choice.options().into_iter().filter(fitting).collect();
        choice = families::rechosen(prj, &choice, v, &kept);
    }
    if let Some(o) = options_arg(a) {
        choice = families::rechosen(prj, &choice, choice.variant(), &o);
    }
    if let Some(values) = values_arg(a)? {
        choice = families::with_values(prj, &choice, &values)?;
    }
    let n = families::set_device(prj, tag, choice)?;
    let c = families::of_device(prj, tag);
    let parts: Vec<&str> = prj.devices.get(tag).map(|d| d.parts.iter().map(|p| p.number.as_str()).collect()).unwrap_or_default();
    Ok(json!({ "device": tag, "family": c.family, "variant": c.variant(), "options": c.options(), "parts": parts, "symbols": n }))
}

fn set_product_series(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let family = a.str("family").unwrap_or_default().trim().to_string();
    if families::get(prj, &family).is_none() {
        return Err(tr_fmt!("Unknown device family {}", family));
    }
    let series = a.str("series").unwrap_or_default().trim().to_string();
    let n = openecraft_core::installation::set_series(prj, &family, &series)?;
    let names: Vec<String> = families::series(prj, &family).iter().map(|s| s.key.clone()).collect();
    let products: Vec<Value> = families::products(prj, &family)
        .iter()
        .map(|r| json!({ "variant": r.variant, "options": r.options, "generic": r.generic, "series": names.iter().zip(&r.series).map(|(k, (n, made))| json!({ "series": k, "number": n, "exists": made })).collect::<Vec<_>>() }))
        .collect();
    Ok(json!({ "family": family, "series": series, "changed": n, "products": products }))
}

#[cfg(test)]
mod tests;
