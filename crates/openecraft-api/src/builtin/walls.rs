//! Wall commands: the walls of a level with their thickness, the doors, windows,
//! penetrations and building entries in them, and the spaces – rooms and outdoor areas
//! found from the walls round a point or drawn as polygons – whose rooms follow the
//! walls ([`openecraft_core::panel::walls`]).

use crate::params::{optional, param, Args, Kind};
use crate::{Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::model::Project;
use openecraft_core::panel::buildings as bld;
use openecraft_core::panel::{self, walls, Opening, OpeningExt, Swing};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Walls;

impl Plugin for Walls {
    fn info(&self) -> Info {
        info("walls", tr_const!("Walls"), tr_const!("Walls of the levels with their thickness, doors and windows in them, and the rooms and outdoor areas they close in"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, COMMANDS)
    }
}

const BUILDING: &str = tr_const!("Building (location, e.g. +B1)");
const LEVEL: &str = tr_const!("Level: its name or number (1 = the lowest)");
const OPENS: &str = tr_const!("Doors: left_in (default), right_in, left_out, right_out, double_in, double_out, slide_left or slide_right, seen from the side given by side");
const X: &str = tr_const!("x in the floor plan of the building in mm");
const Z: &str = tr_const!("z in the floor plan of the building (towards the front) in mm");
const WALL: &str = tr_const!("Id of the wall (as listed by list_walls)");

pub static COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_walls",
        help: tr_const!("Lists the walls of a level with their axis, thickness and the doors and windows in them, and its spaces (rooms and outdoor areas)"),
        params: &[param("building", Kind::Str, BUILDING), param("level", Kind::Str, LEVEL)],
        run: |c, a| list_walls(c.project(), a),
    },
    CtxSpec {
        name: "add_wall",
        help: tr_const!("Adds a wall to a level: its axis from x1 / z1 to x2 / z2 (at any angle) and its thickness; the rooms of the level follow"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("x1", Kind::Num, X),
            param("z1", Kind::Num, Z),
            param("x2", Kind::Num, X),
            param("z2", Kind::Num, Z),
            optional("thickness", Kind::Num, tr_const!("Thickness in mm (default: 365, an outer wall)")),
        ],
        run: |c, a| c.edit(|prj| add_wall(prj, a)),
    },
    CtxSpec {
        name: "set_wall",
        help: tr_const!("Moves the ends of a wall, changes its thickness or removes it with its doors and windows; the rooms of the level follow"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("wall", Kind::Int, WALL),
            optional("x1", Kind::Num, X),
            optional("z1", Kind::Num, Z),
            optional("x2", Kind::Num, X),
            optional("z2", Kind::Num, Z),
            optional("thickness", Kind::Num, tr_const!("Thickness in mm")),
            optional("remove", Kind::Bool, tr_const!("Remove the wall")),
        ],
        run: |c, a| c.edit(|prj| set_wall(prj, a)),
    },
    CtxSpec {
        name: "add_wall_door",
        help: tr_const!("Adds a door, window, wall penetration or building entry to a wall of a level: it is there once for the rooms on both sides"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("wall", Kind::Int, WALL),
            param("kind", Kind::Str, tr_const!("door, window, penetration or entry; gate (a door) in a garden fence")),
            optional("at", Kind::Num, tr_const!("Left edge from the start of the wall (x1 / z1) along it in mm; centred without")),
            optional("width", Kind::Num, tr_const!("Width in mm")),
            optional("height", Kind::Num, tr_const!("Height in mm")),
            optional("sill", Kind::Num, tr_const!("Windows, wall penetrations and building entries: height of the bottom edge above the floor in mm")),
            optional("opens", Kind::Str, OPENS),
            optional("side", Kind::Str, tr_const!("The side of the wall the way of opening is seen from: left (default, to the left looking from its start to its end) or right")),
        ],
        run: |c, a| c.edit(|prj| add_wall_door(prj, a)),
    },
    CtxSpec {
        name: "remove_wall_door",
        help: tr_const!("Removes a door, window, wall penetration or building entry from the walls of a level"),
        params: &[param("building", Kind::Str, BUILDING), param("level", Kind::Str, LEVEL), param("id", Kind::Int, tr_const!("Id of the door or window (as listed by list_walls)"))],
        run: |c, a| c.edit(|prj| remove_wall_door(prj, a)),
    },
    CtxSpec {
        name: "move_wall_door",
        help: tr_const!("Moves a door, window, wall penetration or building entry along its wall, or onto another wall: its start mm from the start of the wall"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("id", Kind::Int, tr_const!("Id of the door or window (as listed by list_walls)")),
            param("at", Kind::Num, tr_const!("Start of the opening along the wall, mm from its first end")),
            optional("wall", Kind::Int, tr_const!("Another wall to move it onto (its id as listed by list_walls); at is then along that wall")),
        ],
        run: |c, a| c.edit(|prj| move_wall_door(prj, a)),
    },
    CtxSpec {
        name: "split_wall",
        help: tr_const!("Splits a wall where walls across it end at it or cross it; the parts stay apart, not joined in line again"),
        params: &[param("building", Kind::Str, BUILDING), param("level", Kind::Str, LEVEL), param("wall", Kind::Int, WALL)],
        run: |c, a| c.edit(|prj| split_wall(prj, a)),
    },
    CtxSpec {
        name: "join_wall",
        help: tr_const!("Joins a wall again with the walls in line with it that it touches (or reaches through walls across it), undoing split_wall; gives how many it joined"),
        params: &[param("building", Kind::Str, BUILDING), param("level", Kind::Str, LEVEL), param("wall", Kind::Int, WALL)],
        run: |c, a| c.edit(|prj| join_wall(prj, a)),
    },
    CtxSpec {
        name: "add_pillar",
        help: tr_const!("Sets a square pillar on a level, centred at x / z: a short wall as thick as it is long"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("x", Kind::Num, X),
            param("z", Kind::Num, Z),
            optional("size", Kind::Num, tr_const!("Side of the pillar in mm (default 300)")),
        ],
        run: |c, a| c.edit(|prj| add_pillar(prj, a)),
    },
    CtxSpec {
        name: "set_wall_door",
        help: tr_const!("Changes a door, window, wall penetration or building entry: its place along the wall, width, height, sill, way of opening and side; what is not given stays"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("id", Kind::Int, tr_const!("Id of the door or window (as listed by list_walls)")),
            optional("at", Kind::Num, tr_const!("Start of the opening along the wall, mm from its first end")),
            optional("width", Kind::Num, tr_const!("Width in mm")),
            optional("height", Kind::Num, tr_const!("Height in mm")),
            optional("sill", Kind::Num, tr_const!("Windows, wall penetrations and building entries: height of the bottom edge above the floor in mm")),
            optional("opens", Kind::Str, OPENS),
            optional("side", Kind::Str, tr_const!("The side of the wall the way of opening is seen from: left (default, to the left looking from its start to its end) or right")),
        ],
        run: |c, a| c.edit(|prj| set_wall_door(prj, a)),
    },
    CtxSpec {
        name: "add_space",
        help: tr_const!("Makes a room or an outdoor area of a level: the area the walls close in round a point (it follows them when they move), or a polygon of corners"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("name", Kind::Str, tr_const!("Location identifier, e.g. +KIT")),
            optional("x", Kind::Num, X),
            optional("z", Kind::Num, Z),
            optional("corners", Kind::Str, tr_const!("Corners as x,z pairs in mm separated by semicolons (instead of x and z)")),
            optional("outdoor", Kind::Bool, tr_const!("An outdoor area (terrace, garden, carport): no walls, no ceiling")),
        ],
        run: |c, a| c.edit(|prj| add_space(prj, a)),
    },
    CtxSpec {
        name: "remove_space",
        help: tr_const!("Removes a room or outdoor area made from walls, with what is in it"),
        params: &[param("building", Kind::Str, BUILDING), param("level", Kind::Str, LEVEL), param("name", Kind::Str, tr_const!("Location identifier, e.g. +KIT"))],
        run: |c, a| c.edit(|prj| remove_space(prj, a)),
    },
    CtxSpec {
        name: "walls_from_rooms",
        help: tr_const!("Turns the rooms of a level that have outlines of their own into walls and spaces: one wall between neighbouring rooms, outer walls outside, the doors and windows into the walls (a door entered in both rooms once); devices and cabinets stay"),
        params: &[param("building", Kind::Str, BUILDING), param("level", Kind::Str, LEVEL)],
        run: |c, a| c.edit(|prj| walls_from_rooms(prj, a)),
    },
    CtxSpec {
        name: "close_areas",
        help: tr_const!("Makes a room of every area of a level that its walls close in and no room covers yet (named +ROOM…, following the walls)"),
        params: &[param("building", Kind::Str, BUILDING), param("level", Kind::Str, LEVEL)],
        run: |c, a| c.edit(|prj| close_areas(prj, a)),
    },
    CtxSpec {
        name: "move_wall_corner",
        help: tr_const!("Moves a corner of the walls of a level (the end point of the walls ending there, an anchor point of the pen tool) to x2 / z2: those walls get that end there; the rooms follow"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("x1", Kind::Num, X),
            param("z1", Kind::Num, Z),
            param("x2", Kind::Num, X),
            param("z2", Kind::Num, Z),
        ],
        run: |c, a| c.edit(|prj| move_wall_corner(prj, a)),
    },
    CtxSpec {
        name: "move_wall",
        help: tr_const!("Moves a wall of a level across itself by offset mm (positive: to its left side, from its start to its end); the walls ending at it follow and the rooms with them; it stops before a wall parallel to it or a door or window in the way"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("wall", Kind::Int, tr_const!("Id of the wall (as listed by list_walls)")),
            param("offset", Kind::Num, tr_const!("Distance to move the wall across itself, mm")),
            optional("alone", Kind::Bool, tr_const!("Move only this stretch: the walls in line with it, joined end to end, stay (else they go with it)")),
        ],
        run: |c, a| c.edit(|prj| move_wall(prj, a)),
    },
    CtxSpec {
        name: "move_fence_point",
        help: tr_const!("Moves the end of the garden fences of a level at x1 / z1 to x2 / z2: every fence piece ending there follows"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("x1", Kind::Num, X),
            param("z1", Kind::Num, Z),
            param("x2", Kind::Num, X),
            param("z2", Kind::Num, Z),
        ],
        run: |c, a| c.edit(|prj| move_fence_point(prj, a)),
    },
    CtxSpec {
        name: "remove_wall_corner",
        help: tr_const!("Removes the corner at x / z where two walls meet: they become one wall between their other ends, with their doors and windows where they fit"),
        params: &[param("building", Kind::Str, BUILDING), param("level", Kind::Str, LEVEL), param("x", Kind::Num, X), param("z", Kind::Num, Z)],
        run: |c, a| c.edit(|prj| remove_wall_corner(prj, a)),
    },
    CtxSpec {
        name: "add_fence",
        help: tr_const!("Adds a garden fence to a level from x1 / z1 to x2 / z2 (50 mm thick, 1.2 m high); on a level of a building it goes onto the grounds plan (the place taken over), where it closes in outdoor areas like a room boundary"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("x1", Kind::Num, X),
            param("z1", Kind::Num, Z),
            param("x2", Kind::Num, X),
            param("z2", Kind::Num, Z),
        ],
        run: |c, a| c.edit(|prj| add_fence(prj, a)),
    },
    CtxSpec {
        name: "add_room_boundary",
        help: tr_const!("Adds a room boundary to a level from x1 / z1 to x2 / z2: no wall, a line that closes a room with the walls (the open side of a shelter); nothing is built or mounted on it, it is removed like a wall"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("x1", Kind::Num, X),
            param("z1", Kind::Num, Z),
            param("x2", Kind::Num, X),
            param("z2", Kind::Num, Z),
        ],
        run: |c, a| c.edit(|prj| add_room_boundary(prj, a)),
    },
    CtxSpec {
        name: "add_window_front",
        help: tr_const!("Adds a window front to a level from x1 / z1 to x2 / z2: a wall glazed from end to end, its glass follows its length"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("x1", Kind::Num, X),
            param("z1", Kind::Num, Z),
            param("x2", Kind::Num, X),
            param("z2", Kind::Num, Z),
            optional("thickness", Kind::Num, tr_const!("Thickness of the wall in mm (default 365)")),
        ],
        run: |c, a| c.edit(|prj| add_window_front(prj, a)),
    },
    CtxSpec {
        name: "add_grounds",
        help: tr_const!("Makes the grounds plan, where there is none yet: a level of its own for the outdoor areas of the site, drawn from garden fences, room boundaries and walls; gives its building and level"),
        params: &[],
        run: |c, _| c.edit(add_grounds),
    },
    CtxSpec {
        name: "rooms_into_grounds",
        help: tr_const!("Takes the rooms and outdoor areas of the site outside the buildings into the grounds plan where they stand: their sides become walls, an outdoor area's room boundaries; the garden fences on the levels of the buildings go there too"),
        params: &[],
        run: |c, _| c.edit(rooms_into_grounds),
    },
    CtxSpec {
        name: "set_wall_kind",
        help: tr_const!("Makes a wall of a level a wall, a window front (glass from end to end), a room boundary (no wall) or a garden fence closing in an area; a window front, a room boundary or a fence loses its doors and windows"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("wall", Kind::Int, tr_const!("Id of the wall (as listed by list_walls)")),
            param("kind", Kind::Str, tr_const!("wall, window_front, room_boundary or fence")),
            optional("thickness", Kind::Num, tr_const!("Thickness of the wall in mm (default: as it is)")),
        ],
        run: |c, a| c.edit(|prj| set_wall_kind(prj, a)),
    },
    CtxSpec {
        name: "remove_fence",
        help: tr_const!("Removes a garden fence of a level"),
        params: &[param("building", Kind::Str, BUILDING), param("level", Kind::Str, LEVEL), param("fence", Kind::Int, tr_const!("Id of the fence (as listed by list_walls)"))],
        run: |c, a| c.edit(|prj| remove_fence(prj, a)),
    },
    CtxSpec {
        name: "add_wall_corner",
        help: tr_const!("Adds a corner (an anchor point of the pen tool) to the wall at x / z: it is parted there into two walls in line, kept apart, whose common end can then be moved with move_wall_corner"),
        params: &[param("building", Kind::Str, BUILDING), param("level", Kind::Str, LEVEL), param("x", Kind::Num, X), param("z", Kind::Num, Z)],
        run: |c, a| c.edit(|prj| add_wall_corner(prj, a)),
    },
    CtxSpec {
        name: "wall_to_fence",
        help: tr_const!("Turns a wall of a level into a garden fence along its axis (its doors and windows go); the rooms it closed in open"),
        params: &[param("building", Kind::Str, BUILDING), param("level", Kind::Str, LEVEL), param("wall", Kind::Int, tr_const!("Id of the wall (as listed by list_walls)"))],
        run: |c, a| c.edit(|prj| wall_to_fence(prj, a)),
    },
    CtxSpec {
        name: "fence_to_wall",
        help: tr_const!("Turns a garden fence of a level into a wall along its axis; areas it then closes in become rooms"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("fence", Kind::Int, tr_const!("Id of the fence (as listed by list_walls)")),
            optional("thickness", Kind::Num, tr_const!("Thickness of the wall in mm (default 365)")),
        ],
        run: |c, a| c.edit(|prj| fence_to_wall(prj, a)),
    },
    CtxSpec {
        name: "set_facade",
        help: tr_const!("Sets the thickness of the facade (insulation, cladding) on the outside of a wall, the side with no room; devices outside sit on it (0 removes it)"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("level", Kind::Str, LEVEL),
            param("wall", Kind::Int, tr_const!("Id of the wall (as listed by list_walls)")),
            param("facade", Kind::Num, tr_const!("Thickness of the facade in mm")),
        ],
        run: |c, a| c.edit(|prj| set_facade(prj, a)),
    },
    CtxSpec {
        name: "add_level_from",
        help: tr_const!("Adds a level on top of a building with the walls and fences of one of its levels (without doors and windows) and the rooms they close in"),
        params: &[param("building", Kind::Str, BUILDING), param("level", Kind::Str, tr_const!("The level whose walls the new one takes: its name or number (1 = the lowest)"))],
        run: |c, a| c.edit(|prj| add_level_from(prj, a)),
    },
    CtxSpec {
        name: "order_levels",
        help: tr_const!("Orders the levels of a building round its ground level: the levels given from the top down, the first `above` of them stacked on the ground level, the rest below it; their heights stay and the rooms move with them"),
        params: &[
            param("building", Kind::Str, BUILDING),
            param("levels", Kind::Str, tr_const!("Every level of the building once, from the top down, separated by commas (names or numbers)")),
            param("above", Kind::Int, tr_const!("How many of them stand above the ground level")),
        ],
        run: |c, a| c.edit(|prj| order_levels(prj, a)),
    },
];

/// The level of the arguments `building` and `level`.
fn level_arg(prj: &Project, a: &Args) -> Result<u64, String> {
    let key = a.req("building");
    let bi = bld::building_index(&prj.layout, key).ok_or_else(|| tr_fmt!("No building named {}", key))?;
    let b = &prj.layout.buildings[bi];
    let l = a.req("level");
    bld::level_index(b, l).map(|li| b.levels[li].id).ok_or_else(|| tr_fmt!("No level {} in {}", l, b.name))
}

fn wall_id(a: &Args, key: &str) -> Result<u64, String> {
    a.int(key).filter(|v| *v > 0).map(|v| v as u64).ok_or_else(|| tr_fmt!("{} must be a positive number", key))
}

fn walls_json(prj: &Project, level: u64) -> Value {
    let Some(lv) = bld::level_by_id(&prj.layout, level) else { return Value::Null };
    let walls: Vec<Value> = lv
        .walls
        .iter()
        .map(|w| {
            let openings: Vec<Value> = w.openings.iter().map(|o| json!({ "id": o.id, "kind": o.opening.key(), "at": o.at, "width": o.width, "height": o.height, "sill": o.sill, "opens": o.swing.key(), "side": if o.left { "left" } else { "right" } })).collect();
            json!({ "id": w.id, "from": w.a, "to": w.b, "thickness": w.thickness, "length": w.length(), "openings": openings, "bound": w.bound, "glass": w.glass, "fence": w.fence })
        })
        .collect();
    let spaces: Vec<Value> = lv.spaces.iter().map(|s| json!({ "name": s.name, "corners": s.outline, "outdoor": s.outdoor, "follows_walls": s.seed.is_some() })).collect();
    let fences: Vec<Value> = lv.fences.iter().map(|f| json!({ "id": f.id, "from": f.a, "to": f.b, "length": f.length() })).collect();
    json!({ "walls": walls, "fences": fences, "spaces": spaces })
}

fn list_walls(prj: &Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    Ok(walls_json(prj, level))
}

fn add_wall(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let p = |x: &str, z: &str| [a.num(x).unwrap_or(0.0), a.num(z).unwrap_or(0.0)];
    let id = walls::add_wall(prj, level, p("x1", "z1"), p("x2", "z2"), a.num("thickness").unwrap_or(walls::OUTER_WALL))?;
    Ok(json!({ "id": id }))
}

fn set_wall(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let id = wall_id(a, "wall")?;
    let lv = bld::level_by_id(&prj.layout, level).ok_or_else(|| tr("No such level").to_string())?;
    let w = lv.walls.iter().find(|w| w.id == id).ok_or_else(|| tr_fmt!("No wall {}", id))?;
    let end = |x: &str, z: &str, old: [f32; 2]| (a.num(x).is_some() || a.num(z).is_some()).then(|| [a.num(x).unwrap_or(old[0]), a.num(z).unwrap_or(old[1])]);
    let (na, nb) = (end("x1", "z1", w.a), end("x2", "z2", w.b));
    walls::set_wall(prj, level, id, na, nb, a.num("thickness"), a.flag("remove"))?;
    // Two rooms joined: the devices of the one that went take the location of the other.
    let renamed: Vec<Value> = openecraft_core::installation::retag_orphans(prj).into_iter().map(|(o, n)| json!({ "from": o, "to": n })).collect();
    let mut v = walls_json(prj, level);
    v["renamed"] = json!(renamed);
    Ok(v)
}

fn move_wall_corner(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let p = |x: &str, z: &str| [a.num(x).unwrap_or(0.0), a.num(z).unwrap_or(0.0)];
    walls::move_anchor(prj, level, p("x1", "z1"), p("x2", "z2"))?;
    Ok(walls_json(prj, level))
}

fn move_wall(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let mover = if a.flag("alone") { walls::move_stretch } else { walls::move_wall };
    let done = mover(prj, level, wall_id(a, "wall")?, a.num("offset").unwrap_or_default())?;
    let mut v = walls_json(prj, level);
    v["moved"] = json!(done);
    Ok(v)
}

fn move_fence_point(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let p = |x: &str, z: &str| [a.num(x).unwrap_or(0.0), a.num(z).unwrap_or(0.0)];
    walls::move_fence_point(prj, level, p("x1", "z1"), p("x2", "z2"))?;
    Ok(walls_json(prj, level))
}

fn remove_wall_corner(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    walls::remove_anchor(prj, level, [a.num("x").unwrap_or(0.0), a.num("z").unwrap_or(0.0)])?;
    Ok(walls_json(prj, level))
}

fn add_fence(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let p = |x: &str, z: &str| [a.num(x).unwrap_or(0.0), a.num(z).unwrap_or(0.0)];
    // (On the grounds a path closing in outdoor areas, R17.12.)
    if bld::is_grounds_level(&prj.layout, level) {
        let id = walls::add_fence_path(prj, level, p("x1", "z1"), p("x2", "z2"))?;
        let mut v = walls_json(prj, level);
        v["id"] = json!(id);
        return Ok(v);
    }
    // On a level of a building: onto the grounds, where fences close in outdoor areas (R19.16).
    let (g, id) = walls::grounds::fence_into_grounds(prj, level, p("x1", "z1"), p("x2", "z2"))?;
    let mut v = walls_json(prj, g);
    v["id"] = json!(id);
    Ok(v)
}

fn add_grounds(prj: &mut Project) -> Result<Value, String> {
    let level = walls::grounds::add_grounds(prj);
    let bi = bld::grounds(&prj.layout).ok_or_else(|| tr("No grounds plan").to_string())?;
    let b = &prj.layout.buildings[bi];
    Ok(json!({ "building": b.name, "level": b.levels[0].name, "id": level }))
}

fn rooms_into_grounds(prj: &mut Project) -> Result<Value, String> {
    // (The garden fences on the levels of buildings too, R19.16.)
    let fences = walls::grounds::fences_into_grounds(prj);
    let (rooms, walls) = match walls::grounds::rooms_into_grounds(prj) {
        Err(_) if fences > 0 => (0, 0),
        r => r?,
    };
    let mut v = add_grounds(prj)?;
    v["rooms"] = json!(rooms);
    v["walls"] = json!(walls);
    v["fences"] = json!(fences);
    Ok(v)
}

fn add_room_boundary(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let p = |x: &str, z: &str| [a.num(x).unwrap_or(0.0), a.num(z).unwrap_or(0.0)];
    let id = walls::add_bound(prj, level, p("x1", "z1"), p("x2", "z2"))?;
    let mut v = walls_json(prj, level);
    v["id"] = json!(id);
    Ok(v)
}

fn add_window_front(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let p = |x: &str, z: &str| [a.num(x).unwrap_or(0.0), a.num(z).unwrap_or(0.0)];
    let id = walls::add_window_front(prj, level, p("x1", "z1"), p("x2", "z2"), a.num("thickness").unwrap_or(walls::OUTER_WALL))?;
    let mut v = walls_json(prj, level);
    v["id"] = json!(id);
    Ok(v)
}

fn set_wall_kind(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let name = a.str("kind").unwrap_or_default();
    let kind = walls::WallKind::parse(name).ok_or_else(|| tr_fmt!("Unknown kind of wall {}", name))?;
    walls::set_wall_kind(prj, level, wall_id(a, "wall")?, kind, a.num("thickness"))?;
    Ok(walls_json(prj, level))
}

fn remove_fence(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    walls::remove_fence(prj, level, wall_id(a, "fence")?)?;
    Ok(walls_json(prj, level))
}

fn move_wall_door(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let (id, at) = (wall_id(a, "id")?, a.num("at").unwrap_or_default());
    match a.int("wall") {
        Some(_) => walls::opening_to_wall(prj, level, id, wall_id(a, "wall")?, at.max(0.0))?,
        None => walls::move_opening(prj, level, id, at)?,
    }
    Ok(walls_json(prj, level))
}

fn join_wall(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let joined = walls::join_wall(prj, level, wall_id(a, "wall")?)?;
    let mut v = walls_json(prj, level);
    v["joined"] = json!(joined);
    Ok(v)
}

fn add_pillar(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let t = a.num("size").unwrap_or(walls::PILLAR);
    if t.is_nan() || t <= 0.0 {
        return Err(tr("size must be more than 0").to_string());
    }
    let (x, z) = (a.num("x").unwrap_or(0.0), a.num("z").unwrap_or(0.0));
    let id = walls::add_wall(prj, level, [x - t / 2.0, z], [x + t / 2.0, z], t)?;
    let mut v = walls_json(prj, level);
    v["pillar"] = json!(id);
    Ok(v)
}

fn split_wall(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let parts = walls::split_wall(prj, level, wall_id(a, "wall")?)?;
    Ok(json!({ "walls": parts }))
}

fn set_wall_door(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let id = wall_id(a, "id")?;
    let (_, o) = walls::wall_opening(prj, level, id)?;
    let size = (a.num("width").is_some() || a.num("height").is_some()).then(|| (a.num("width").unwrap_or(o.width), a.num("height").unwrap_or(o.height)));
    let swing = a.str("opens").map(|k| Swing::from_key(k).ok_or_else(|| tr_fmt!("Unknown way of opening: {}", k))).transpose()?;
    let left = side_arg(a)?;
    walls::set_opening(prj, level, id, a.num("at"), size, a.num("sill"), swing, left)?;
    Ok(walls_json(prj, level))
}

/// The side of a wall given by `side` (left or right), if given.
fn side_arg(a: &Args) -> Result<Option<bool>, String> {
    match a.str("side").map(str::trim) {
        None => Ok(None),
        Some("left") => Ok(Some(true)),
        Some("right") => Ok(Some(false)),
        Some(s) => Err(tr_fmt!("Unknown side: {} (left or right)", s)),
    }
}

fn add_wall_door(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let wall = wall_id(a, "wall")?;
    // (A gate is the door of a garden fence, R18.11.)
    let kind = if a.req("kind") == "gate" { "door" } else { a.req("kind") };
    let opening = Opening::from_key(kind).filter(|o| !o.is_cutout()).ok_or_else(|| tr_fmt!("Unknown kind: {}", kind))?;
    let default = opening.size();
    let size = (a.num("width").is_some() || a.num("height").is_some()).then(|| (a.num("width").unwrap_or(default.0), a.num("height").unwrap_or(default.1)));
    let swing = a.str("opens").map(|k| Swing::from_key(k).ok_or_else(|| tr_fmt!("Unknown way of opening: {}", k))).transpose()?.unwrap_or_default();
    let left = side_arg(a)?.unwrap_or(true);
    let id = walls::add_opening(prj, level, wall, opening, a.num("at"), size, a.num("sill"), swing, left)?;
    Ok(json!({ "id": id }))
}

fn remove_wall_door(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    walls::remove_opening(prj, level, wall_id(a, "id")?)?;
    Ok(walls_json(prj, level))
}

/// `0,0; 6000,0; …` → corners.
fn corners(text: &str) -> Result<Vec<[f32; 2]>, String> {
    text.split(';')
        .filter(|c| !c.trim().is_empty())
        .map(|c| {
            let (x, z) = c.split_once(',').ok_or_else(|| tr_fmt!("Not a corner: {}", c.trim()))?;
            match (x.trim().parse::<f32>(), z.trim().parse::<f32>()) {
                (Ok(x), Ok(z)) => Ok([x, z]),
                _ => Err(tr_fmt!("Not a corner: {}", c.trim())),
            }
        })
        .collect()
}

fn add_space(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let outline = a.str("corners").map(corners).transpose()?;
    let at = match (a.num("x"), a.num("z")) {
        (Some(x), Some(z)) => Some([x, z]),
        _ => None,
    };
    let ri = walls::add_space(prj, level, a.req("name"), at, outline, a.flag("outdoor"))?;
    let e = &prj.layout.enclosures[ri];
    Ok(json!({ "room": e.name, "corners": panel::outline(e), "width": e.width, "depth": e.depth }))
}

fn remove_space(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let name = a.req("name").trim().to_string();
    let lv = bld::level_by_id(&prj.layout, level).ok_or_else(|| tr("No such level").to_string())?;
    let id = lv.spaces.iter().find(|s| s.name == name).map(|s| s.id).ok_or_else(|| tr_fmt!("No room named {} drawn from walls on this level", name))?;
    walls::remove_space(prj, level, id)?;
    Ok(walls_json(prj, level))
}

fn walls_from_rooms(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let n = walls::walls_from_rooms(prj, level)?;
    let mut v = walls_json(prj, level);
    v["made"] = json!(n);
    Ok(v)
}

fn close_areas(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    let made: Vec<String> = walls::close_areas(prj, level)?.into_iter().map(|k| prj.layout.enclosures[k].name.clone()).collect();
    // The devices that went into a new room take its location (R16.25).
    let renamed: Vec<Value> = openecraft_core::installation::retag_orphans(prj).into_iter().map(|(o, n)| json!({ "from": o, "to": n })).collect();
    let mut v = walls_json(prj, level);
    v["made"] = json!(made);
    v["renamed"] = json!(renamed);
    Ok(v)
}

#[cfg(test)]
mod tests;

fn add_wall_corner(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    walls::add_anchor(prj, level, [a.num("x").unwrap_or(0.0), a.num("z").unwrap_or(0.0)])?;
    Ok(walls_json(prj, level))
}

fn wall_to_fence(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    walls::wall_to_fence(prj, level, wall_id(a, "wall")?)?;
    Ok(walls_json(prj, level))
}

fn fence_to_wall(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    walls::fence_to_wall(prj, level, wall_id(a, "fence")?, a.num("thickness").unwrap_or(walls::OUTER_WALL))?;
    Ok(walls_json(prj, level))
}

fn set_facade(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let level = level_arg(prj, a)?;
    walls::set_facade(prj, level, wall_id(a, "wall")?, a.num("facade").unwrap_or(0.0))?;
    Ok(walls_json(prj, level))
}

fn add_level_from(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let from = level_arg(prj, a)?;
    let bi = bld::building_index(&prj.layout, a.req("building")).ok_or_else(|| tr_fmt!("No building named {}", a.req("building")))?;
    let id = bld::add_level_from(prj, bi, from)?;
    Ok(walls_json(prj, id))
}

fn order_levels(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = a.req("building");
    let bi = bld::building_index(&prj.layout, key).ok_or_else(|| tr_fmt!("No building named {}", key))?;
    let b = &prj.layout.buildings[bi];
    let ids = a.req("levels").split(',').map(|l| bld::level_index(b, l.trim()).map(|li| b.levels[li].id).ok_or_else(|| tr_fmt!("No level {} in {}", l.trim(), b.name))).collect::<Result<Vec<u64>, String>>()?;
    let above = a.int("above").unwrap_or(0).max(0) as usize;
    bld::restack_levels(prj, bi, &ids, above)?;
    let b = &prj.layout.buildings[bi];
    Ok(json!({ "levels": b.levels.iter().map(|l| json!({ "id": l.id, "name": l.name, "elevation": l.elevation })).collect::<Vec<_>>() }))
}
