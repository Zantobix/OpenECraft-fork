//! Device family commands (review R39.5, R39.12): everything a family of the symbol
//! editor has, made step by step from the command line and by AI agents – a new family,
//! its settings, parameters and values, its drawings in the plan and the schematic, the
//! bodies of its 3D model with what values change of them, its connections – as in the
//! editor, without fields only one of them knows.

use crate::params::{optional, param, Args, Kind};
use crate::{Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::families::{self, drawings};
use openecraft_core::families::drawings::{Drawing, ParameterKind};
use openecraft_core::installation;
use openecraft_core::model::families::{Connection, DeviceFamily, OldForm, Variant};
use openecraft_core::model::Project;
use openecraft_core::symbols::layers::{LayerPin, LayerRole};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Families;

impl Plugin for Families {
    fn info(&self) -> Info {
        info("device_families", tr_const!("Device families"), tr_const!("Device families made and changed step by step as in the symbol editor: settings, parameters, drawings, 3D bodies and connections"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

const FAMILY: &str = tr_const!("Device family key, e.g. socket.schuko");
const DRAWING: &str = tr_const!("Which drawing: schematic or plan");

pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "new_device_family",
        help: tr_const!("Makes a new device family of the project, as the symbol editor does: empty (a first variant 1, or none for a base family), a copy of a family or one built on it that inherits its parameters, drawings and bodies; answers its key"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the new family")),
            optional("key", Kind::Str, tr_const!("Key of the new family (default: a free user.family<n>)")),
            optional("from", Kind::Str, tr_const!("Key of the family to copy or to build on")),
            optional("build_on", Kind::Bool, tr_const!("With from: build on it (inherit) instead of copying it")),
            optional("base", Kind::Bool, tr_const!("A base family without variants, for others to build on")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, new_device_family)),
    },
    CtxSpec {
        name: "set_device_family",
        help: tr_const!("Changes settings of a device family (the project's own version of a built-in one): the fields given replace those of the family, the others stay; answers the family as JSON with every field"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("fields", Kind::Object, tr_const!("Fields as JSON: name, parent (base family), mounting (wall, ceiling, floor, ground, rail, plate; several separated by commas, the first the one it is drawn on), zero ([x, y, z], the point of the bodies at the face of the wall), constants ({name: number}, values the conditions of the bodies see), texts (suggested texts), values ({property: value}), count ({name, min, max, default, plan_symbol, schematic_symbol, part}), required (choices one value of which is always chosen), together (choices whose values do not exclude each other), defaults ({choice: value}), presets, pattern, series"))],
        run: |c, a| c.edit(|p| on_drawings(p, a, set_device_family)),
    },
    CtxSpec {
        name: "set_family_preset",
        help: tr_const!("Keeps values of a device family as a preset, as Save as preset in the menu Values of the preview does: a preset of the same name is replaced; answers its key"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("name", Kind::Str, tr_const!("Name of the preset")),
            optional("values", Kind::Str, tr_const!("Keys of the values chosen, separated by commas")),
            optional("variant", Kind::Str, tr_const!("Key of the variant (default: the first)")),
            optional("key", Kind::Str, tr_const!("Key of the preset (default: made from its name); a preset of this key is replaced")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, set_family_preset)),
    },
    CtxSpec {
        name: "add_family_parameter",
        help: tr_const!("Adds a parameter to a device family as the pane Parameters does: the number of pieces, a choice of exactly one or at most one of its values, or a yes/no; answers the keys of its values"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("kind", Kind::Str, tr_const!("count (number of pieces), exactly (exactly one value), at_most (at most one value) or yes_no")),
            param("name", Kind::Str, tr_const!("Name of the parameter (the choice), of the yes/no or of the number")),
            optional("values", Kind::Str, tr_const!("Names of the values of a choice separated by commas, the first the default of exactly one")),
            optional("keys", Kind::Str, tr_const!("Keys of the values (or of the yes/no) separated by commas, as the conditions of bodies name them, e.g. ip44,ip55; default: made from the family")),
            optional("min", Kind::Int, tr_const!("Smallest number of pieces")),
            optional("max", Kind::Int, tr_const!("Largest number of pieces")),
            optional("default", Kind::Int, tr_const!("Number of pieces of a new device")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, add_family_parameter)),
    },
    CtxSpec {
        name: "set_family_value",
        help: tr_const!("Changes a value of a parameter (or a yes/no) of a device family as the pane Parameters does: its name, its key, its choice, its place, the variants it is available for, the mark at the symbol, the accessory part and the properties it sets"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("value", Kind::Str, tr_const!("Key of the value (see device_family)")),
            optional("name", Kind::Str, tr_const!("New name")),
            optional("mark", Kind::Str, tr_const!("Mark at the symbol, e.g. IP44")),
            optional("accessory", Kind::Str, tr_const!("Part number of its accessory")),
            optional("properties", Kind::Object, tr_const!("Properties it sets as JSON, {property: value}")),
            optional("key", Kind::Str, tr_const!("New key of the value (the conditions of bodies and drawings follow)")),
            optional("group", Kind::Str, tr_const!("Name of the choice it belongs to (values of one choice exclude each other); empty: a yes/no of its own")),
            optional("change", Kind::Bool, tr_const!("The value changes the drawing of the variant instead of adding to it")),
            optional("variants", Kind::Str, tr_const!("Keys of the variants it is available for, separated by commas; empty: all")),
            optional("position", Kind::Int, tr_const!("Place of the value among the values of its parameter, 0 the first")),
            optional("parameter_position", Kind::Int, tr_const!("Place of its parameter among the parameters, 0 the first (drawn first, listed at the bottom of the pane Parameters)")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, set_family_value)),
    },
    CtxSpec {
        name: "add_family_variant",
        help: tr_const!("Adds a variant to a device family as the button + Variant of the pane Parameters does (of a family with a number: one number more); answers its key"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("name", Kind::Str, tr_const!("Name of the variant")),
            optional("key", Kind::Str, tr_const!("Key of the variant (default: the next number)")),
            optional("part", Kind::Str, tr_const!("Part number of the variant, as the field Part of the pane Parameters; empty: none")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, add_family_variant)),
    },
    CtxSpec {
        name: "set_family_variant",
        help: tr_const!("Changes a variant of a device family as the pane Parameters does: its name, its key, its part, its place in the list and the variants it is drawn over"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("variant", Kind::Str, tr_const!("Key of the variant")),
            optional("name", Kind::Str, tr_const!("New name")),
            optional("key", Kind::Str, tr_const!("New key (its layers, combinations and the values fitting it follow)")),
            optional("position", Kind::Int, tr_const!("Place of the variant in the list, 0 the first")),
            optional("drawing", Kind::Str, tr_const!("With bases: which drawing, schematic or plan")),
            optional("bases", Kind::Str, tr_const!("Keys of the variants it is drawn over (inherits from) in the drawing, separated by commas; empty: none")),
            optional("part", Kind::Str, tr_const!("Part number of the variant, as the field Part of the pane Parameters; empty: none")),
            optional("schematic_symbol", Kind::Str, tr_const!("Symbol of the library by which devices of the variant drawn before are known in the schematic; empty: none")),
            optional("plan_symbol", Kind::Str, tr_const!("Symbol of the library by which devices of the variant drawn before are known on installation plans; empty: none")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, set_family_variant)),
    },
    CtxSpec {
        name: "remove_family_parameter",
        help: tr_const!("Removes a parameter of a device family with all its values: the number of pieces, a choice by its name or a yes/no or value by its key"),
        params: &[param("family", Kind::Str, FAMILY), param("parameter", Kind::Str, tr_const!("count, the name of a choice or the key of a value"))],
        run: |c, a| c.edit(|p| on_drawings(p, a, remove_family_parameter)),
    },
    CtxSpec {
        name: "family_drawing",
        help: tr_const!("Shows a drawing of a device family as JSON (as the symbol editor would make it): its common graphics and connection points and its layers of the variants, values and numbers"),
        params: &[param("family", Kind::Str, FAMILY), param("drawing", Kind::Str, DRAWING)],
        run: |c, a| family_drawing(c.project(), a),
    },
    CtxSpec {
        name: "show_family_element",
        help: tr_const!("Shows an element of the base family again that a drawing of a family built on another hides (deleted there: hidden in that family only), as its arrow in the overview does; without element it lists the hidden ones"),
        params: &[param("family", Kind::Str, FAMILY), param("drawing", Kind::Str, DRAWING), optional("element", Kind::Str, tr_const!("Name of the hidden element, e.g. e3"))],
        run: |c, a| c.edit(|p| on_drawings(p, a, show_family_element)),
    },
    CtxSpec {
        name: "draw_family",
        help: tr_const!("Draws on a layer of a drawing of a device family as the symbol editor does: adds graphics and connection points, clears it first if asked, repeats it per piece; the family gets its own drawing first"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("drawing", Kind::Str, DRAWING),
            optional("layer", Kind::Str, tr_const!("Layer: empty for the common graphics of all, a variant key, a value key, or count>1 for what is drawn from two pieces on")),
            optional("add", Kind::Object, tr_const!("What to add as JSON: prims (graphics as define_user_symbol takes them, and arcs as the arc tool draws them: {Arc: {a, m, b}} from a through m to b) and pins ([{pos: {x, y}, label}], connection points)")),
            optional("clear", Kind::Bool, tr_const!("Clear the layer first")),
            optional("repeat", Kind::Str, tr_const!("Repeat the layer per piece with this offset in mm, x,y; none: not repeated")),
            optional("zero", Kind::Str, tr_const!("Move the zero point of the drawing to this point in mm, x,y (the plan symbol: its point on the wall; its first connection point is where the lines of the plan end)")),
            optional("layer_zero", Kind::Str, tr_const!("The zero point while the layer is drawn, x,y in mm in the drawing (surface-mounted another than flush); empty: that of the drawing again")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, draw_family)),
    },
    CtxSpec {
        name: "set_family_element",
        help: tr_const!("Changes an element of a drawing of a device family as the symbol editor does: puts it under another condition (a condition as a body's, or its layer: always, a value, a number of pieces, a variant) or into a group, repeats it per piece, hides it or moves it while a value is chosen, or moves a connection point"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("drawing", Kind::Str, DRAWING),
            optional("layer", Kind::Str, tr_const!("Layer the element is on: empty for the common graphics, a variant key, a value key, or count>1")),
            optional("element", Kind::Int, tr_const!("Index of the element on its layer (see family_drawing)")),
            optional("condition", Kind::Str, tr_const!("The condition it gets, the layer it goes to: empty (always), a value key, count>1 (from two pieces on) or a variant key")),
            optional("hide_in", Kind::Str, tr_const!("Key of a value the element is not drawn with")),
            optional("change_in", Kind::Str, tr_const!("Key of a value the element is drawn changed with (moved by shift)")),
            optional("shift", Kind::Str, tr_const!("With change_in: how far it is moved then, x,y in mm")),
            optional("pin", Kind::Str, tr_const!("Name of a connection point to move instead of an element")),
            optional("at", Kind::Str, tr_const!("With pin: where the connection point goes, x,y in mm")),
            optional("when", Kind::Str, tr_const!("The condition it gets, terms separated by commas as a body's (ip55, !surface, ip44|ip55, count>=2, a constant); empty: always")),
            optional("repeat", Kind::Str, tr_const!("How it follows the number of pieces: once, per_piece, grows or after (once after the pieces)")),
            optional("offset", Kind::Str, tr_const!("With repeat: the offset per piece, x,y in mm")),
            optional("group", Kind::Str, tr_const!("Name of a group of the drawing it goes to (it takes the condition of the group)")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, set_family_element)),
    },
    CtxSpec {
        name: "add_family_body",
        help: tr_const!("Adds a body to the 3D model of a device family; answers its index"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("body", Kind::Object, tr_const!("The body as JSON: name, shape (box with size [w, h, d], cylinder with r, len, axis, extrusion with outline, depth, or pyramid with size [w, h, d]), at [x, y, z], color [r, g, b], when (values it is there with, ! before one: without it), repeat (count: once per piece), step [x, y, z], steps, shift (steps it is moved by), grow, raise, join (union, difference or intersection; difference cuts the bodies before it), uncut (true: no body cuts it)"))],
        run: |c, a| c.edit(|p| on_drawings(p, a, add_family_body)),
    },
    CtxSpec {
        name: "set_family_body",
        help: tr_const!("Changes or removes a body of the 3D model of a device family; with a value its colour, place and size there, as the editor does while the value is chosen (a change of the body by the value)"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("body", Kind::Str, tr_const!("Index or name of the body")),
            optional("fields", Kind::Object, tr_const!("Fields to change as JSON, as add_family_body takes them; with value only at, size and color")),
            optional("value", Kind::Str, tr_const!("Key of the value that changes the body")),
            optional("remove", Kind::Bool, tr_const!("Remove the body, or with value its change by the value")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, set_family_body)),
    },
    CtxSpec {
        name: "set_family_connection",
        help: tr_const!("Sets a connection of a device family: one list for the schematic symbol and the 3D model; each connection gets its point in both by itself (the schematic symbol: above its top left corner, the 3D model: top left of its front), to be moved"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("name", Kind::Str, tr_const!("Name of the connection, e.g. L, N, PE")),
            optional("at", Kind::Str, tr_const!("Point on the 3D model in mm as the bodies, x,y,z, where it is moved to; empty: where it lies by itself (top left of the front); not given: as it is")),
            optional("when", Kind::Str, tr_const!("Values it is there with, separated by commas; empty: always")),
            optional("at_with", Kind::Str, tr_const!("Values the point of at holds with, separated by commas: the point moves with them alone, at empty takes that point back; not given: the point of the connection itself")),
            optional("rename", Kind::Str, tr_const!("New name of the connection (its point in the schematic symbol is renamed with it)")),
            optional("remove", Kind::Bool, tr_const!("Remove the connection (and its point in the schematic symbol)")),
            optional("potential", Kind::Str, tr_const!("Potential or conductor: L, L1, L2, L3, N, PE, control, data; empty: as the base family")),
            optional("direction", Kind::Str, tr_const!("Direction: in, out or through (a device on a mounting rail: inputs at the top, outputs at the bottom); empty: as the base family")),
            optional("voltage", Kind::Str, tr_const!("Rated voltage in V; empty: as the base family")),
            optional("section", Kind::Str, tr_const!("Largest cross-section in mm²; empty: as the base family")),
            optional("terminals", Kind::Str, tr_const!("How many conductors its terminal takes; empty: as the base family")),
            optional("position", Kind::Int, tr_const!("Place of the connection in the list, 0 the first")),
            optional("repeat", Kind::Str, tr_const!("How it follows the number of pieces, as a body: once, per_piece (the name with {n} for the number of the piece, L{n}: L1, L2, else the number put after it), grows or after")),
            optional("times", Kind::Str, tr_const!("With repeat: how many times, a number or a formula of the values; empty: the number of pieces")),
            optional("per_piece", Kind::Bool, tr_const!("The same as repeat per_piece (true) or once (false)")),
            optional("step", Kind::Str, tr_const!("With repeat: how far each further piece lies on the 3D model, x,y,z in mm, each a number or a name such as piece (one piece of the device); empty: one piece of the device to the right")),
            optional("step_2d", Kind::Str, tr_const!("With repeat: how far each further piece lies in the drawings, x,y in mm; empty: as far as the drawing repeats per piece")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, set_family_connection)),
    },
    CtxSpec {
        name: "set_family_pieces",
        help: tr_const!("Sets the number of pieces of a device family, smallest to largest (a property of every family, 1 to 1 for one piece): the bodies and elements repeated per piece follow it"),
        params: &[param("family", Kind::Str, FAMILY), param("min", Kind::Int, tr_const!("Smallest number of pieces")), param("max", Kind::Int, tr_const!("Largest number of pieces"))],
        run: |c, a| c.edit(|p| on_drawings(p, a, set_family_pieces)),
    },
    CtxSpec {
        name: "set_family_zero",
        help: tr_const!("Sets a zero point of a device family that holds for some values (surface-mounted another than flush), or without when the zero point of all"),
        params: &[
            param("family", Kind::Str, FAMILY),
            optional("when", Kind::Str, tr_const!("Condition the zero point holds with, terms separated by commas as a body's (surface, !ip55, ip44|ip55); empty: the zero point of all")),
            optional("at", Kind::Str, tr_const!("The zero point in mm as the bodies, x,y,z")),
            optional("remove", Kind::Bool, tr_const!("Remove the zero point of this condition")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, set_family_zero)),
    },
    CtxSpec {
        name: "set_family_group",
        help: tr_const!("Makes, changes or removes a group of a device family: of bodies of the 3D model or of elements of a drawing; a condition of the group holds for all that lies in it"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("drawing", Kind::Str, tr_const!("Which: model (the 3D model), schematic or plan")),
            param("group", Kind::Str, tr_const!("Name of the group")),
            optional("when", Kind::Str, tr_const!("Condition of the group, terms separated by commas as a body's; empty: always")),
            optional("rename", Kind::Str, tr_const!("New name of the group")),
            optional("parent", Kind::Str, tr_const!("3D model: the group it lies in; empty: none")),
            optional("bodies", Kind::Str, tr_const!("3D model: indices or names of bodies put into the group, separated by commas")),
            optional("remove", Kind::Bool, tr_const!("Remove the group (what lies in it stays, without its condition)")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, set_family_group)),
    },
    CtxSpec {
        name: "set_family_rule",
        help: tr_const!("Puts a rule on a setting of an element of a device family, as level Expert does (review R48): while the condition holds the setting has the value; of the rules that hold the most exact one wins. Conditions and values are expressions: and, or, not, brackets, =, !=, <, <=, >, >=, in (a, b), + - * /, the parameters by their names (Schutzart = IP55 and Anzahl > 1), a text with {Parameter}"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("on", Kind::Str, tr_const!("What the rule is on: body, connection, group, zero, line_stub (a connection point of the plan symbol), plan or schematic (an element of that drawing)")),
            param("which", Kind::Str, tr_const!("Index or name of the body, connection or group; of an element its layer and index, layer:index (empty layer: the common graphics)")),
            optional("field", Kind::Str, tr_const!("The setting: visible, color, at, size, raise, repeat (a body); visible, label, at (a connection); visible (a group); visible, shift, text (an element)")),
            optional("when", Kind::Str, tr_const!("The condition, an expression; empty: always")),
            optional("value", Kind::Str, tr_const!("The value: yes or no, a colour #rrggbb, a number or expression, of at, size and shift x; y; z (a part left empty keeps the value), a text with {Parameter}")),
            optional("index", Kind::Int, tr_const!("Which rule of the element to replace or remove, 0 the first of all its rules; none: a new rule after the others")),
            optional("remove", Kind::Bool, tr_const!("Remove rule index")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, set_family_rule)),
    },
    CtxSpec {
        name: "family_rules",
        help: tr_const!("Lists the rules of a device family as the overview of the rules does: each with what it is on, its setting, condition and value, whether it holds and wins for the values given, and the hints (never true, never in effect, as exact as another); overview: every condition and rule as program text"),
        params: &[param("family", Kind::Str, FAMILY), optional("values", Kind::Object, tr_const!("Values of the parameters by key, as set_device_family takes them; none: those a new device has"))],
        run: |c, a| family_rules(c.project(), a),
    },
    CtxSpec {
        name: "check_family_expression",
        help: tr_const!("Reads an expression of a rule of a device family and tells what is wrong with it, or its value for the values a new device has"),
        params: &[param("family", Kind::Str, FAMILY), param("expression", Kind::Str, tr_const!("The expression, e.g. Schutzart in (IP44, IP55) and Anzahl > 1"))],
        run: |c, a| check_family_expression(c.project(), a),
    },
    CtxSpec {
        name: "make_family_rules",
        help: tr_const!("Makes rules of the layers of a device family, as Make rules of the layers in the symbol editor: the conditions and changes by a value of its bodies, connections, zero point and drawings"),
        params: &[param("family", Kind::Str, FAMILY)],
        run: |c, a| c.edit(|p| on_drawings(p, a, make_family_rules)),
    },
    CtxSpec {
        name: "leave_out_family_drawing",
        help: tr_const!("Leaves out a drawing or the 3D model of a device family: an empty one of its own instead of that of its base family"),
        params: &[param("family", Kind::Str, FAMILY), param("drawing", Kind::Str, tr_const!("schematic, plan or model"))],
        run: |c, a| c.edit(|p| on_drawings(p, a, leave_out_family_drawing)),
    },
    CtxSpec {
        name: "take_builtin_family",
        help: tr_const!("Replaces the project's own version of a built-in device family by the built-in family as it is now (its drawings drawn anew), or with keep keeps its own version as made from the built-in one as it is now"),
        params: &[param("family", Kind::Str, FAMILY), optional("keep", Kind::Bool, tr_const!("Keep the project's own version instead"))],
        run: |c, a| c.edit(|p| on_drawings(p, a, take_builtin_family)),
    },
    CtxSpec {
        name: "set_family_level",
        help: tr_const!("Sets the level the symbol editor shows a device family at: basic, advanced or expert (empty: as far as it needs)"),
        params: &[param("family", Kind::Str, FAMILY), param("level", Kind::Str, tr_const!("basic, advanced, expert or empty"))],
        run: |c, a| c.edit(|p| on_drawings(p, a, set_family_level)),
    },
    CtxSpec {
        name: "family_properties",
        help: tr_const!("Lists the properties of an element of a device family as the properties window shows them: each with its base value, the value for the values given, where the value comes from (inherited, own, a rule) and its rules"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("on", Kind::Str, tr_const!("What the rule is on: body, connection, group, zero, line_stub (a connection point of the plan symbol), plan or schematic (an element of that drawing)")),
            param("which", Kind::Str, tr_const!("Index or name of the body, connection or group; of an element its layer and index, layer:index (empty layer: the common graphics)")),
            optional("values", Kind::Object, tr_const!("Values of the parameters by key, as set_device_family takes them; none: those a new device has")),
        ],
        run: |c, a| family_properties(c.project(), a),
    },
    CtxSpec {
        name: "set_family_property",
        help: tr_const!("Sets a property of an element of a device family in an edit context, as the properties window does: always (the base value), in the layer of one value of a parameter, or under a condition (a rule); reset takes back what the context sets"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("on", Kind::Str, tr_const!("What the rule is on: body, connection, group, zero, line_stub (a connection point of the plan symbol), plan or schematic (an element of that drawing)")),
            param("which", Kind::Str, tr_const!("Index or name of the body, connection or group; of an element its layer and index, layer:index (empty layer: the common graphics)")),
            param("field", Kind::Str, tr_const!("The property, e.g. visible, color, at, size")),
            optional("value", Kind::Str, tr_const!("The value: yes or no, a colour #rrggbb, a number or expression, of at, size and shift x; y; z (a part left empty keeps the value), a text with {Parameter}")),
            optional("layer", Kind::Str, tr_const!("The layer edited, parameter=value by their keys (a yes / no parameter: parameter=yes or parameter=no); none: always")),
            optional("when", Kind::Str, tr_const!("The condition, an expression; empty: always")),
            optional("reset", Kind::Bool, tr_const!("Take back what the context sets instead of setting a value")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, set_family_property)),
    },
    CtxSpec {
        name: "family_elements",
        help: tr_const!("Lists the elements of a device family by drawing: the bodies of the 3D model in their order (a body cuts what lies before it) with key, name and group, its connections, groups and zero point, and the elements of the plan and the schematic by layer; each with the on and which the other family commands take"),
        params: &[param("family", Kind::Str, FAMILY), optional("drawing", Kind::Str, tr_const!("Only this drawing: model, plan or schematic"))],
        run: |c, a| family_elements(c.project(), a),
    },
    CtxSpec {
        name: "add_family_element",
        help: tr_const!("Adds an element to a device family: a body at the end of the 3D model or a connection; answers its on and which"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("on", Kind::Str, tr_const!("What is added: body or connection")),
            optional("name", Kind::Str, tr_const!("Name of the element")),
            optional("body", Kind::Object, tr_const!("A body: its fields as JSON, as add_family_body takes them")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, add_family_element)),
    },
    CtxSpec {
        name: "remove_family_element",
        help: tr_const!("Removes an element of a device family: a body, a connection, a group (what lies in it stays) or an element of a drawing (one taken over from the base family is hidden in this family only)"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("on", Kind::Str, tr_const!("What the element is: body, connection, group, or schematic or plan for an element of that drawing")),
            param("which", Kind::Str, tr_const!("Index, key or name of the body; index or name of the connection; key or name of the group; name of the element of a drawing (e3)")),
            optional("in", Kind::Str, tr_const!("With an element of a drawing: key of a variant or value it is hidden with only, as Del does while that is edited")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, remove_family_element)),
    },
    CtxSpec {
        name: "move_family_element",
        help: tr_const!("Moves a body of a device family to another place of the 3D model (a body cuts what lies before it) or a connection to another place of its list"),
        params: &[param("family", Kind::Str, FAMILY), param("on", Kind::Str, tr_const!("What the element is: body, connection or group")), param("which", Kind::Str, tr_const!("Index, key or name of the body; index or name of the connection; key or name of the group")), param("to", Kind::Int, tr_const!("The new place, 0 the first"))],
        run: |c, a| c.edit(|p| on_drawings(p, a, move_family_element)),
    },
    CtxSpec {
        name: "group_family_elements",
        help: tr_const!("Puts bodies of a device family into a group of the 3D model, or takes them out of their group"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("which", Kind::Str, tr_const!("Indices, keys or names of the bodies, separated by commas")),
            param("group", Kind::Str, tr_const!("Key or name of the group; empty: none")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, group_family_elements)),
    },
    CtxSpec {
        name: "set_family_parameter",
        help: tr_const!("Renames a parameter of a device family or sets its default (the value a new device has); its key stays"),
        params: &[
            param("family", Kind::Str, FAMILY),
            param("parameter", Kind::Str, tr_const!("Key or name of the parameter")),
            optional("name", Kind::Str, tr_const!("New name of the parameter")),
            optional("default", Kind::Str, tr_const!("The default by the key or name of the value")),
        ],
        run: |c, a| c.edit(|p| on_drawings(p, a, set_family_parameter)),
    },
    CtxSpec {
        name: "family_problems",
        help: tr_const!("Lists the problems of a device family as the editor and the project check show them: what keeps it from being defined, rules that cannot be read, never hold or never take effect, conditions naming no value; values without effect as hints"),
        params: &[param("family", Kind::Str, FAMILY)],
        run: |c, a| family_problems(c.project(), a),
    },
];

/// The place of body `which` (index, key or name) in `list`.
fn body_at(list: &[openecraft_core::parts::bodies::Body], which: &str) -> Option<usize> {
    which.parse::<usize>().ok().filter(|i| *i < list.len()).or_else(|| list.iter().position(|b| b.id == which)).or_else(|| list.iter().position(|b| b.name == which))
}

fn family_elements(prj: &Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let only = a.str("drawing").map(str::trim).unwrap_or_default();
    let mut out = serde_json::Map::new();
    if only.is_empty() || only == "model" {
        let bodies: Vec<Value> = families::bodies_of(prj, &key).iter().enumerate().map(|(i, b)| json!({ "on": "body", "which": i, "key": b.id, "name": b.name, "group": b.group, "join": b.join })).collect();
        let connections: Vec<Value> = families::connections_of(prj, &key).iter().enumerate().map(|(i, c)| json!({ "on": "connection", "which": i, "name": c.name })).collect();
        let groups: Vec<Value> = families::body_groups(prj, &key).into_iter().map(|(_, g)| json!({ "on": "group", "which": g.key, "name": g.name, "parent": g.parent })).collect();
        out.insert("model".into(), json!({ "bodies": bodies, "connections": connections, "groups": groups, "zero": { "on": "zero", "which": "" } }));
    }
    for (name, d) in [("plan", Drawing::Plan), ("schematic", Drawing::Schematic)] {
        if !only.is_empty() && only != name {
            continue;
        }
        let Some(u) = drawings::stored(prj, &drawings::drawing_of(prj, &key, d)) else { continue };
        let mut list: Vec<Value> = u.prims.iter().enumerate().map(|(i, p)| json!({ "on": name, "which": format!(":{i}"), "layer": "", "element": p })).collect();
        for l in &u.layers {
            list.extend(l.prims.iter().enumerate().map(|(i, p)| json!({ "on": name, "which": format!("{}:{i}", l.key), "layer": l.key, "element": p })));
        }
        out.insert(name.into(), Value::Array(list));
    }
    Ok(json!({ "family": key, "elements": out }))
}

fn add_family_element(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let name = a.str("name").map(str::trim).unwrap_or_default().to_string();
    match a.req("on").trim() {
        "body" => {
            let mut body: openecraft_core::parts::bodies::Body = match a.value("body") {
                Some(v) => serde_json::from_value(v.clone()).map_err(|e| tr_fmt!("Not a valid body: {}", e))?,
                None => openecraft_core::parts::bodies::Body::new(openecraft_core::parts::bodies::Shape::Box { size: [10.0; 3] }),
            };
            if !name.is_empty() {
                body.name = name;
            }
            let mut list = families::rules::bodies_view(prj, &key);
            list.push(body);
            families::set_bodies(prj, &key, list)?;
            let list = families::bodies_of(prj, &key);
            Ok(json!({ "on": "body", "which": list.len() - 1, "key": list.last().map(|b| b.id.clone()) }))
        }
        "connection" => {
            let m = json!({ "family": key, "name": name }).as_object().cloned().unwrap_or_default();
            set_family_connection(prj, &Args(&m))?;
            let i = families::connections_of(prj, &key).iter().position(|c| c.name == name);
            Ok(json!({ "on": "connection", "which": i }))
        }
        other => Err(tr_fmt!("Unknown kind {}", other)),
    }
}

fn remove_family_element(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let which = a.req("which").trim().to_string();
    match a.req("on").trim() {
        "body" => {
            let mut list = families::rules::bodies_view(prj, &key);
            let i = body_at(&list, &which).ok_or_else(|| tr_fmt!("Device family {} has no body {}", key, which))?;
            families::commands::run_on_bodies(&mut list, families::commands::Op::Delete, &[i], &mut Vec::new());
            families::set_bodies(prj, &key, list)?;
        }
        "connection" => {
            let list = families::connections_of(prj, &key);
            let i = which.parse::<usize>().ok().filter(|i| *i < list.len()).or_else(|| list.iter().position(|c| c.name == which)).ok_or_else(|| tr_fmt!("Device family {} has no connection {}", key, which))?;
            let m = json!({ "family": key, "name": list[i].name, "remove": true }).as_object().cloned().unwrap_or_default();
            set_family_connection(prj, &Args(&m))?;
        }
        "group" => {
            let m = json!({ "family": key, "drawing": "model", "group": which, "remove": true }).as_object().cloned().unwrap_or_default();
            set_family_group(prj, &Args(&m))?;
        }
        on @ ("schematic" | "plan") => {
            // Review R59.2: as Del in the editor – hidden with a variant or value, else deleted
            // (taken over from the base family: hidden in this family only).
            let w = if on == "plan" { Drawing::Plan } else { Drawing::Schematic };
            let sym = drawings::ensure(prj, &key, w, &installation::current_drawing_of(w))?;
            let u = prj.symbols.iter_mut().find(|u| u.key == sym).ok_or_else(|| tr_fmt!("Unknown symbol {}", sym))?;
            u.name_elements();
            let found = u.ids.iter().position(|i| *i == which).map(|index| (String::new(), index));
            let found = found.or_else(|| u.layers.iter().find_map(|l| l.ids.iter().position(|i| *i == which).filter(|_| l.role == LayerRole::Variant || openecraft_core::symbols::layers::base_like(l)).map(|index| (l.key.clone(), index))));
            let (layer, index) = found.ok_or_else(|| tr_fmt!("Device family {} has no element {}", key, which))?;
            let e = openecraft_core::symbols::layers::Element { layer, id: which.clone(), index };
            match a.str("in").map(str::trim).unwrap_or_default() {
                "" => drawings::delete_element(u, &e),
                v => {
                    let l = u.layers.iter_mut().find(|l| l.key == v && (l.role == LayerRole::Variant || l.variant.is_empty())).ok_or_else(|| tr_fmt!("Unknown value {}", v))?;
                    if !l.hides.iter().any(|h| h.same(&e)) {
                        l.hides.push(e);
                    }
                }
            }
            return family_drawing(prj, &Args(&json!({ "family": key, "drawing": on }).as_object().cloned().unwrap_or_default()));
        }
        other => return Err(tr_fmt!("Unknown kind {}", other)),
    }
    family_elements(prj, &Args(&json!({ "family": key, "drawing": "model" }).as_object().cloned().unwrap_or_default()))
}

fn move_family_element(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let which = a.req("which").trim().to_string();
    let to = usize::try_from(a.int("to").unwrap_or(0)).unwrap_or(0);
    match a.req("on").trim() {
        "body" => {
            let mut list = families::rules::bodies_view(prj, &key);
            let i = body_at(&list, &which).ok_or_else(|| tr_fmt!("Device family {} has no body {}", key, which))?;
            // One place after the other, as Move up and Move down: never into a state the
            // editor does not allow (a group torn apart, B7.6).
            families::commands::moved_to(&mut families::commands::Bodies(&mut list), i, to);
            families::set_bodies(prj, &key, list)?;
        }
        "connection" => {
            let list = families::connections_of(prj, &key);
            let i = which.parse::<usize>().ok().filter(|i| *i < list.len()).or_else(|| list.iter().position(|c| c.name == which)).ok_or_else(|| tr_fmt!("Device family {} has no connection {}", key, which))?;
            families::commands::moved_to(&mut families::commands::Connections(families::own_connections(prj, &key)?), i, to);
        }
        other => return Err(tr_fmt!("Unknown kind {}", other)),
    }
    family_elements(prj, &Args(&json!({ "family": key, "drawing": "model" }).as_object().cloned().unwrap_or_default()))
}

fn group_family_elements(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let group = a.req("group").trim().to_string();
    let gkey = if group.is_empty() {
        String::new()
    } else {
        families::body_groups(prj, &key).into_iter().find(|(_, g)| g.key == group || g.name == group).map(|(_, g)| g.key.clone()).ok_or_else(|| tr_fmt!("No group {}", group))?
    };
    let mut list = families::rules::bodies_view(prj, &key);
    for w in a.req("which").split(',').map(str::trim).filter(|w| !w.is_empty()) {
        let i = body_at(&list, w).ok_or_else(|| tr_fmt!("Device family {} has no body {}", key, w))?;
        // Over the others of the group, as the editor puts it there (B7.2).
        openecraft_core::parts::stack::into_group(&mut families::commands::Bodies(&mut list), i, &gkey);
    }
    families::set_bodies(prj, &key, list)?;
    family_elements(prj, &Args(&json!({ "family": key, "drawing": "model" }).as_object().cloned().unwrap_or_default()))
}

fn set_family_parameter(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let want = a.req("parameter").trim().to_string();
    let list = families::params::of_family(prj, &key);
    let p = list.list.iter().find(|p| p.key == want).or_else(|| list.list.iter().find(|p| p.name.eq_ignore_ascii_case(&want))).cloned().ok_or_else(|| tr_fmt!("Unknown parameter: {}", want))?;
    // The group of options the parameter is, if it is one.
    let group = families::options(prj, &key).into_iter().find(|(_, o)| !o.group.is_empty() && families::parameter_key(o) == p.key).map(|(_, o)| o.group.clone());
    if let Some(d) = a.str("default").map(str::trim) {
        let v = p.value_of(d).ok_or_else(|| tr_fmt!("{} is not a value of parameter {}", d, p.key))?;
        match (&p.kind, &group) {
            (families::params::Kind::Count { .. }, _) => own_count(prj, &key, |c| c.default = v.parse().unwrap_or(1))?,
            (families::params::Kind::Choice { .. }, Some(g)) => {
                families::params::own_mut(drawings::own(prj, &key)?).set_default(g, &v);
            }
            _ => return Err(tr_fmt!("Parameter {} has no default to set", p.key)),
        }
    }
    if let Some(n) = a.str("name").map(str::trim).filter(|n| !n.is_empty()) {
        match (&p.kind, &group) {
            (_, Some(g)) => drawings::rename_group(prj, &key, g, n)?,
            (families::params::Kind::Count { .. }, _) => own_count(prj, &key, |c| c.name = n.to_string())?,
            (families::params::Kind::YesNo, None) => {
                let own = families::params::own_mut(drawings::own(prj, &key)?);
                if !own.list.iter().any(|x| x.kind == families::params::Kind::YesNo && x.key == p.key) {
                    return Err(tr_fmt!("Parameter {} has no name to set", p.key));
                }
                own.rename(&p.key, n);
            }
            _ => return Err(tr_fmt!("Parameter {} has no name to set", p.key)),
        }
    }
    drawings::sync(prj, &key)?;
    let now = families::params::of_family(prj, &key);
    Ok(json!({ "parameter": now.get(&p.key) }))
}

/// The number of family `key` as its own, to be changed (taken from its base family first).
fn own_count(prj: &mut Project, key: &str, edit: impl FnOnce(&mut openecraft_core::model::families::Count)) -> Result<(), String> {
    drawings::own(prj, key)?;
    let mut f = families::get(prj, key).cloned().ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
    families::params::edit_count(prj, &mut f, edit);
    *drawings::own(prj, key)? = f;
    Ok(())
}

fn family_problems(prj: &Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    // B16.1: the one list of the problems of a family, as the editor and the project check
    // show it; errors and warnings are problems, the rest hints.
    let all = openecraft_core::family_checks::problems_of(prj, &key);
    let entry = |i: &openecraft_core::issue::Issue| json!({ "severity": i.severity.key(), "problem": i.message() });
    let problems: Vec<Value> = all.iter().filter(|i| i.severity != openecraft_core::issue::Severity::Info).map(entry).collect();
    let hints: Vec<Value> = all.iter().filter(|i| i.severity == openecraft_core::issue::Severity::Info).map(entry).collect();
    Ok(json!({ "family": key, "problems": problems, "hints": hints }))
}

fn rule_target(prj: &Project, key: &str, a: &Args) -> Result<families::rules::Target, String> {
    use families::rules::Target;
    let which = a.req("which").trim().to_string();
    let index = |names: Vec<String>| which.parse::<usize>().ok().filter(|i| *i < names.len()).or_else(|| names.iter().position(|n| *n == which));
    match a.req("on").trim() {
        "body" => body_at(&families::bodies_of(prj, key), &which).map(Target::Body).ok_or_else(|| tr_fmt!("Device family {} has no body {}", key, which)),
        "zero" => Ok(Target::Zero),
        "line_stub" => {
            let n = families::drawings::stored(prj, &families::drawings::drawing_of(prj, key, Drawing::Plan)).map_or(0, |u| u.pins.len());
            which.parse::<usize>().ok().or((which.is_empty()).then_some(0)).filter(|i| *i < n).map(Target::LineStub).ok_or_else(|| tr_fmt!("Device family {} has no line stub {}", key, which))
        }
        "connection" => index(families::connections_of(prj, key).into_iter().map(|c| c.name).collect()).map(Target::Connection).ok_or_else(|| tr_fmt!("Device family {} has no connection {}", key, which)),
        "group" => families::body_groups(prj, key).into_iter().find(|(_, g)| g.key == which || g.name == which).map(|(_, g)| Target::Group(g.key.clone())).ok_or_else(|| tr_fmt!("No group {}", which)),
        d @ ("plan" | "schematic") => {
            let drawing = if d == "plan" { Drawing::Plan } else { Drawing::Schematic };
            // B23.7: `which` `zero` is the zero point of the drawing.
            if which == "zero" {
                return Ok(Target::DrawingZero(drawing));
            }
            let (layer, i) = which.rsplit_once(':').unwrap_or(("", which.as_str()));
            let index = i.trim().parse::<usize>().map_err(|_| tr_fmt!("Not an element: {}", which))?;
            Ok(Target::Element(drawing, openecraft_core::symbols::layers::Element { layer: layer.trim().to_string(), id: String::new(), index }))
        }
        other => Err(tr_fmt!("Unknown kind {}", other)),
    }
}

fn set_family_rule(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let t = rule_target(prj, &key, a)?;
    let index = a.int("index").map(|i| usize::try_from(i).unwrap_or(usize::MAX));
    let rule = if a.flag("remove") {
        if index.is_none() {
            return Err(tr("Say which rule to remove (index)").into());
        }
        None
    } else {
        let field = a.str("field").map(str::trim).unwrap_or_default();
        Some(openecraft_core::parts::rules::Rule::new(field, a.str("when").unwrap_or_default().trim(), a.str("value").unwrap_or_default().trim()))
    };
    families::rules::set(prj, &key, &t, index, rule)?;
    Ok(json!({ "rules": serde_json::to_value(families::rules::of(prj, &key, &t)).unwrap_or_default() }))
}

fn rule_values(prj: &Project, key: &str, a: &Args) -> Result<openecraft_core::parts::bodies::Values, String> {
    let start = families::initial(prj, key);
    let choice = match a.value("values") {
        Some(Value::Object(m)) => {
            let given: std::collections::BTreeMap<String, String> = m.iter().map(|(k, v)| (k.clone(), v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))).collect();
            families::with_values(prj, &start, &given)?
        }
        _ => start,
    };
    Ok(families::rules::values(prj, &choice))
}

fn family_rules(prj: &Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let values = rule_values(prj, &key, a)?;
    Ok(json!({ "rules": serde_json::to_value(families::rules::list(prj, &key, &values)).unwrap_or_default(), "overview": serde_json::to_value(families::rules::program(prj, &key)).unwrap_or_default() }))
}

fn check_family_expression(prj: &Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let values = rule_values(prj, &key, a)?;
    match openecraft_core::parts::expr::parse(a.req("expression")) {
        Ok(e) => {
            let v = e.eval(&values);
            Ok(json!({ "ok": true, "value": v.text(), "holds": v.truthy(), "parameters": e.parameters(&values) }))
        }
        Err(e) => Ok(json!({ "ok": false, "error": families::rules::message(&e), "at": e.at })),
    }
}

fn family_properties(prj: &Project, a: &Args) -> Result<Value, String> {
    use families::values::{self, Origin};
    let key = known(prj, a)?;
    let t = rule_target(prj, &key, a)?;
    let v = rule_values(prj, &key, a)?;
    let list = values::rules_of(prj, &key, &t);
    let out: Vec<Value> = families::rules::fields(&t)
        .iter()
        .map(|field| {
            let origin = match values::origin(prj, &key, &t, field, &v) {
                Origin::Inherited(f) => json!({ "inherited": f }),
                Origin::Own => json!("own"),
                Origin::Rule(i) => json!({ "rule": i }),
            };
            let rules: Vec<Value> = list.iter().filter(|r| r.field == *field).map(|r| json!({ "when": r.when, "value": r.value })).collect();
            json!({ "field": field, "base": values::base(prj, &key, &t, field), "value": values::get(prj, &key, &t, field, &v), "origin": origin, "rules": rules })
        })
        .collect();
    Ok(json!({ "properties": out }))
}

fn set_family_property(prj: &mut Project, a: &Args) -> Result<Value, String> {
    use families::values::{self, Context};
    let key = known(prj, a)?;
    let t = rule_target(prj, &key, a)?;
    let field = a.req("field").trim().to_string();
    let ctx = match (a.str("layer").map(str::trim).filter(|l| !l.is_empty()), a.str("when").map(str::trim).filter(|w| !w.is_empty())) {
        (Some(l), _) => {
            let (param, value) = l.split_once('=').ok_or_else(|| tr_fmt!("Not a layer: {}", l))?;
            Context::Layer { param: param.trim().into(), value: value.trim().into() }
        }
        (None, Some(w)) => Context::When(w.into()),
        (None, None) => Context::Always,
    };
    if let Context::When(w) = &ctx {
        if let Err(e) = openecraft_core::parts::expr::parse(w) {
            return Err(families::rules::message(&e));
        }
    }
    if a.flag("reset") {
        values::reset(prj, &key, &t, &field, &ctx)?;
    } else {
        openecraft_core::family_edits::set_property(prj, &key, &t, &field, a.str("value").unwrap_or(""), &ctx)?;
    }
    family_value(prj, &key)
}

/// Make rules of the layers (review R48 B) on the command line too (P10c finding 14).
fn make_family_rules(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let made = openecraft_core::families::rules::convert_layers(prj, &key)?;
    Ok(json!({ "family": key, "rules_made": made }))
}

fn leave_out_family_drawing(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    match a.req("drawing").trim() {
        "model" => drawings::leave_out_model(prj, &key)?,
        _ => drawings::leave_out(prj, &key, which(a)?)?,
    }
    family_value(prj, &key)
}

fn take_builtin_family(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    if !families::overrides_builtin(prj, &key) {
        return Err(tr_fmt!("{} is no built-in device family of its own in the project", key));
    }
    if a.flag("keep") {
        families::keep_own(prj, &key);
    } else {
        families::take_builtin(prj, &key, &|w, p, v| installation::current_drawing(p, w, v))?;
    }
    family_value(prj, &key)
}

fn set_family_level(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let level = a.req("level").trim().to_lowercase();
    if !["", "basic", "advanced", "expert"].contains(&level.as_str()) {
        return Err(tr_fmt!("Unknown level {}", level));
    }
    drawings::own(prj, &key)?.level = level;
    family_value(prj, &key)
}

/// The family `key` as JSON with every field (nothing hidden, review R39.5).
fn family_value(prj: &Project, key: &str) -> Result<Value, String> {
    let f = families::get(prj, key).ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
    // The parameters as stored (B4) and, for clients of before, in the form of variants and
    // options.
    let mut v = older_form_json(f)?;
    v["parameters"] = serde_json::to_value(&f.parameters).map_err(|e| e.to_string())?;
    v["bodies_seen"] = serde_json::to_value(families::bodies_of(prj, key)).unwrap_or_default();
    v["connections_seen"] = serde_json::to_value(families::connections_of(prj, key)).unwrap_or_default();
    Ok(v)
}

/// Family `f` as JSON with its parameters in the form of variants and options (fields a
/// command may set as before; the family stores them as its list again when defined).
fn older_form_json(f: &DeviceFamily) -> Result<Value, String> {
    let g = WithForm { family: DeviceFamily { parameters: Default::default(), ..f.clone() }, form: families::params::form(f) };
    serde_json::to_value(&g).map_err(|e| e.to_string())
}

/// A family as the commands read and write it: its fields and, beside them, its parameters in
/// the form of variants and options (not stored: made the list when defined).
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct WithForm {
    #[serde(flatten)]
    family: DeviceFamily,
    #[serde(flatten)]
    form: OldForm,
}

impl WithForm {
    pub(crate) fn family(self) -> DeviceFamily {
        if self.form.is_empty() {
            self.family
        } else {
            families::params::with_form(self.family, self.form)
        }
    }
}

fn known(prj: &Project, a: &Args) -> Result<String, String> {
    let key = a.req("family").trim().to_string();
    families::get(prj, &key).ok_or_else(|| tr_fmt!("Unknown device family {}", key))?;
    Ok(key)
}

fn new_device_family(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let name = a.req("name").trim().to_string();
    let key = match a.str("from").map(str::trim).filter(|s| !s.is_empty()) {
        Some(from) => {
            let k = families::new_from(prj, from, a.flag("build_on"))?;
            drawings::own(prj, &k)?.name.clone_from(&name);
            match a.str("key").map(str::trim).filter(|s| !s.is_empty()) {
                Some(want) if want != k => rekey(prj, &k, want)?,
                _ => k,
            }
        }
        None => {
            let key = match a.str("key").map(str::trim).filter(|s| !s.is_empty()) {
                Some(k) if families::get(prj, k).is_some() => return Err(tr_fmt!("Device family {} is there already", k)),
                Some(k) => k.to_string(),
                None => (1..).map(|n| format!("user.family{n}")).find(|k| families::get(prj, k).is_none()).unwrap_or_default(),
            };
            let variants = if a.flag("base") { Vec::new() } else { vec![Variant { key: "1".into(), name: tr_fmt!("Variant {}", 1), ..Default::default() }] };
            families::define(prj, WithForm { family: DeviceFamily { key: key.clone(), name, ..Default::default() }, form: OldForm { variants, ..Default::default() } }.family())?;
            key
        }
    };
    family_value(prj, &key)
}

/// Family `from` under key `to` (a new family only, nothing names it yet).
fn rekey(prj: &mut Project, from: &str, to: &str) -> Result<String, String> {
    if families::get(prj, to).is_some() {
        return Err(tr_fmt!("Device family {} is there already", to));
    }
    let mut f = families::get(prj, from).cloned().ok_or_else(|| tr_fmt!("Unknown device family {}", from))?;
    families::remove(prj, from)?;
    f.key = to.to_string();
    for which in Drawing::ALL {
        let sym = match which {
            Drawing::Schematic => &mut f.schematic,
            Drawing::Plan => &mut f.plan,
        };
        if *sym == drawings::symbol_key(from, which) {
            let new = drawings::symbol_key(to, which);
            prj.symbols.iter_mut().filter(|u| u.key == *sym).for_each(|u| u.key.clone_from(&new));
            *sym = new;
        }
    }
    families::define(prj, f)?;
    Ok(to.to_string())
}

fn set_device_family(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let fields = a.value("fields").cloned().unwrap_or(Value::Null);
    let Value::Object(fields) = fields else { return Err(tr("The fields are a JSON object").into()) };
    if fields.contains_key("key") {
        return Err(tr("The key of a family is not changed").into());
    }
    let own = drawings::own(prj, &key)?.clone();
    // The list itself, or the fields of the form of variants and options.
    let mut v = if fields.contains_key("parameters") { serde_json::to_value(&own).map_err(|e| e.to_string())? } else { older_form_json(&own)? };
    for (k, x) in fields {
        v[k] = x;
    }
    let mut f = serde_json::from_value::<WithForm>(v).map_err(|e| tr_fmt!("Not a valid device family: {}", e))?.family();
    // Mountings as the editor keeps them: known keys, each once.
    if !f.mounting.is_empty() {
        let list = families::mountings(&f.mounting);
        if list.is_empty() {
            return Err(tr_fmt!("Unknown mounting {}", f.mounting));
        }
        f.mounting = families::mounting_text(&list);
    }
    families::define(prj, f)?;
    drawings::sync(prj, &key)?;
    family_value(prj, &key)
}

fn set_family_preset(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let name = a.req("name").trim().to_string();
    if name.is_empty() {
        return Err(tr("The preset needs a name").into());
    }
    let values: Vec<String> = a.str("values").unwrap_or_default().split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
    let known_values: Vec<String> = families::options(prj, &key).into_iter().map(|(_, o)| o.key.clone()).collect();
    if let Some(v) = values.iter().find(|v| !known_values.contains(v)) {
        return Err(tr_fmt!("Unknown value {}", v));
    }
    let variant = a.str("variant").unwrap_or_default().to_string();
    let wanted = a.str("key").map(str::trim).filter(|k| !k.is_empty()).map(str::to_string);
    let f = drawings::own(prj, &key)?;
    let preset = families::set_preset(f, &name, &variant, &values, wanted.as_deref());
    Ok(serde_json::json!({ "preset": preset }))
}

fn add_family_parameter(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let kind = ParameterKind::from_key(a.req("kind")).ok_or_else(|| tr_fmt!("Unknown kind of parameter {}", a.req("kind")))?;
    let list = |name: &str| -> Vec<String> { a.str(name).unwrap_or_default().split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect() };
    let number = |name: &str| a.int(name).map(|n| n.max(0) as u32);
    let p = drawings::NamedParameter { kind: Some(kind), name: a.req("name").trim().to_string(), values: list("values"), keys: list("keys"), default_value: 0, min: number("min"), max: number("max"), default: number("default") };
    let keys = drawings::add_named_parameter(prj, &key, &p)?;
    Ok(json!({ "family": key, "parameter": p.name, "values": keys }))
}

fn set_family_value(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let mut value = a.req("value").trim().to_string();
    if !families::options(prj, &key).iter().any(|(_, o)| o.key == value) {
        return Err(tr_fmt!("Device family {} has no value {}", key, value));
    }
    let name = a.str("name").map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let mark = a.str("mark").map(str::to_string);
    let accessory = a.str("accessory").map(str::to_string);
    let properties: Option<std::collections::BTreeMap<String, String>> = match a.value("properties") {
        Some(v) => Some(serde_json::from_value(v.clone()).map_err(|e| e.to_string())?),
        None => None,
    };
    let group = a.str("group").map(|s| s.trim().to_string());
    let change = a.value("change").and_then(Value::as_bool);
    let fits: Option<Vec<String>> = a.str("variants").map(|s| s.split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect());
    if let Some(v) = &fits {
        let known: Vec<String> = families::variants(prj, &key).into_iter().map(|(_, v)| v.key.clone()).collect();
        if let Some(x) = v.iter().find(|x| !known.contains(x)) {
            return Err(tr_fmt!("Device family {} has no variant {}", key, x));
        }
    }
    let new_key = a.str("key").map(str::trim).filter(|s| !s.is_empty() && *s != value).map(str::to_string);
    let edits = name.is_some() || mark.is_some() || accessory.is_some() || properties.is_some() || group.is_some() || change.is_some() || fits.is_some() || new_key.is_some() || a.int("position").is_some() || a.int("parameter_position").is_some();
    if edits && !drawings::own_form(prj, &key)?.options.iter().any(|o| o.key == value) {
        // A value of a base family: the family's own version of it first.
        let o = families::options(prj, &key).into_iter().find(|(_, o)| o.key == value).map(|(_, o)| o.clone());
        drawings::own_form(prj, &key)?.options.extend(o);
    }
    for o in drawings::own_form(prj, &key)?.options.iter_mut().filter(|o| o.key == value) {
        if let Some(n) = &name {
            o.name.clone_from(n);
        }
        if let Some(m) = &mark {
            o.mark.clone_from(m);
        }
        if let Some(x) = &accessory {
            o.accessory.clone_from(x);
        }
        if let Some(p) = &properties {
            o.values.clone_from(p);
        }
        if let Some(g) = &group {
            o.group.clone_from(g);
        }
        if let Some(c) = change {
            o.change = c;
        }
        if let Some(v) = &fits {
            o.variants.clone_from(v);
        }
    }
    if let Some(k) = new_key {
        drawings::rename_option(prj, &key, &value, &k)?;
        value = k;
    }
    if let Some(n) = a.int("position") {
        let options = families::own_options(drawings::own(prj, &key)?);
        let group = options.iter().find(|o| o.key == value).map(|o| families::translated(&o.group)).unwrap_or_default();
        let same: Vec<usize> = options.iter().enumerate().filter(|(_, o)| (!group.is_empty() && families::translated(&o.group) == group) || o.key == value).map(|(i, _)| i).collect();
        let to = same[(n.max(0) as usize).min(same.len() - 1)];
        drawings::move_option_to(prj, &key, &value, to)?;
    }
    if let Some(n) = a.int("parameter_position") {
        let options = families::own_options(drawings::own(prj, &key)?);
        let groups: Vec<&str> = options.iter().map(|x| x.group.as_str()).collect();
        let blocks = drawings::parameter_blocks(&groups);
        let target = options[blocks[(n.max(0) as usize).min(blocks.len() - 1)][0]].key.clone();
        drawings::move_parameter_to(prj, &key, &value, &target)?;
    }
    drawings::sync(prj, &key)?;
    family_value(prj, &key)
}

fn add_family_variant(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let name = a.req("name").trim().to_string();
    let mut v = drawings::add_variant(prj, &key, &name)?;
    if let Some(k) = a.str("key").map(str::trim).filter(|k| !k.is_empty() && *k != v) {
        if families::variants(prj, &key).iter().any(|(_, x)| x.key == k) {
            return Err(tr_fmt!("Device family {} has a variant {} already", key, k));
        }
        drawings::rename_variant(prj, &key, &v, k)?;
        v = k.to_string();
    }
    if let Some(part) = a.str("part").map(str::trim) {
        drawings::edit_variant(prj, &key, &v, |b| b.part = part.to_string())?;
    }
    drawings::sync(prj, &key)?;
    Ok(json!({ "family": key, "variant": v }))
}

fn set_family_variant(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let mut variant = a.req("variant").trim().to_string();
    let list = families::params::own_mut(drawings::own(prj, &key)?);
    if !list.has_variant(&variant) {
        return Err(tr_fmt!("Device family {} has no variant {}", key, variant));
    }
    if let Some(n) = a.str("name").map(str::trim).filter(|s| !s.is_empty()) {
        list.rename(&variant, n);
    }
    if let Some(k) = a.str("key").map(str::trim).filter(|s| !s.is_empty() && *s != variant) {
        drawings::rename_variant(prj, &key, &variant, k)?;
        variant = k.to_string();
    }
    for (field, set) in [("part", (|b, s| b.part = s) as fn(&mut openecraft_core::model::families::Brings, String)), ("schematic_symbol", |b, s| b.schematic_symbol = s), ("plan_symbol", |b, s| b.plan_symbol = s)] {
        if let Some(s) = a.str(field).map(str::trim) {
            drawings::edit_variant(prj, &key, &variant, |b| set(b, s.to_string()))?;
        }
    }
    if let Some(n) = a.int("position") {
        drawings::move_variant_to(prj, &key, &variant, n.max(0) as usize)?;
    }
    if let Some(b) = a.str("bases") {
        let w = which(a)?;
        let bases: Vec<String> = b.split(',').map(str::trim).filter(|x| !x.is_empty() && *x != variant).map(str::to_string).collect();
        drawings::ensure(prj, &key, w, &installation::current_drawing_of(w))?;
        drawings::set_variant_bases(prj, &key, w, &variant, &bases)?;
        // Only variants above it in the list and without a cycle are taken (as in the pane).
        let sym = drawings::own_drawing(prj, &key, w);
        let taken: Vec<String> = prj.symbols.iter().find(|u| u.key == sym).and_then(|u| u.layers.iter().find(|l| l.role == LayerRole::Variant && l.key == variant)).map(|l| std::iter::once(l.base.clone()).chain(l.more.iter().cloned()).collect()).unwrap_or_default();
        if let Some(b) = bases.iter().find(|b| !taken.contains(b)) {
            return Err(tr_fmt!("Variant {} cannot be drawn over variant {}", variant, b));
        }
    }
    drawings::sync(prj, &key)?;
    family_value(prj, &key)
}

fn remove_family_parameter(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let what = a.req("parameter").trim().to_string();
    if what == families::COUNT_PARAMETER {
        let list = families::params::own_mut(drawings::own(prj, &key)?);
        if list.count().is_none() {
            return Err(tr_fmt!("Device family {} has no parameter {}", key, what));
        }
        list.remove_count();
        if !list.list.iter().any(|p| p.key == families::params::TYPE && p.name.is_empty()) {
            list.add_variant(families::params::Value { key: "1".into(), name: tr_fmt!("Variant {}", 1), ..Default::default() });
        }
    } else if families::options(prj, &key).iter().any(|(_, o)| o.group == what && !what.is_empty()) {
        drawings::remove_group(prj, &key, &what)?;
    } else if families::options(prj, &key).iter().any(|(_, o)| o.key == what) {
        drawings::remove_option(prj, &key, &what)?;
    } else {
        return Err(tr_fmt!("Device family {} has no parameter {}", key, what));
    }
    drawings::sync(prj, &key)?;
    family_value(prj, &key)
}

fn which(a: &Args) -> Result<Drawing, String> {
    match a.req("drawing").trim() {
        "schematic" => Ok(Drawing::Schematic),
        "plan" => Ok(Drawing::Plan),
        other => Err(tr_fmt!("Unknown drawing {}", other)),
    }
}

fn family_drawing(prj: &Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let mut u = drawings::draft(prj, &key, which(a)?, &installation::current_drawing_of(which(a)?))?;
    u.name_elements(); // the names `remove_family_element` and `show_family_element` take (R59.2)
    serde_json::to_value(u).map_err(|e| e.to_string())
}

fn show_family_element(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let (key, w) = (known(prj, a)?, which(a)?);
    let hidden = drawings::inherit::hidden(prj, &key, w);
    let element = a.str("element").map(str::trim).unwrap_or_default();
    if !element.is_empty() {
        let at = hidden.iter().find(|(at, _)| at[1] == element).map(|(at, _)| at.clone()).ok_or_else(|| tr_fmt!("Device family {} hides no element {}", key, element))?;
        let u = drawings::inherit::shown_again(prj, &key, w, &at).ok_or_else(|| tr_fmt!("Device family {} hides no element {}", key, element))?;
        if let Some(x) = prj.symbols.iter_mut().find(|x| x.key == u.key) {
            *x = u;
        }
    }
    let list: Vec<Value> = drawings::inherit::hidden(prj, &key, w).into_iter().map(|(at, q)| json!({ "layer": at[0], "element": at[1], "prim": q })).collect();
    Ok(json!({ "family": key, "hidden": list }))
}

/// Review R59.2: a command on a family the one way of the editor: what a drawing of a family
/// built on another takes over is settled before and worked out after.
fn on_drawings(prj: &mut Project, a: &Args, run: fn(&mut Project, &Args) -> Result<Value, String>) -> Result<Value, String> {
    match a.str("family").map(|k| k.trim().to_string()).filter(|k| families::get(prj, k).is_some()) {
        Some(key) => drawings::inherit::editing(prj, &key, |prj| run(prj, a)),
        None => run(prj, a),
    }
}

fn draw_family(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let w = which(a)?;
    let layer = a.str("layer").unwrap_or_default().trim().to_string();
    let add = a.value("add").cloned().unwrap_or(Value::Null);
    let prims: Vec<openecraft_core::symbols::Prim> = match add.get("prims") {
        Some(Value::Array(v)) => v.iter().map(drawn_prim).collect::<Result<_, _>>()?,
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| tr_fmt!("Not a valid symbol: {}", e))?,
        None => Vec::new(),
    };
    let pins: Vec<LayerPin> = match add.get("pins") {
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| tr_fmt!("Not a valid symbol: {}", e))?,
        None => Vec::new(),
    };
    let repeat = match a.str("repeat").map(str::trim) {
        None => None,
        Some("") => Some(None),
        Some(t) => {
            let n: Vec<f32> = t.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            let [x, y] = n[..] else { return Err(tr_fmt!("Not a point: {}", t)) };
            Some(Some(openecraft_core::geom::P { x, y }))
        }
    };
    let zero = match a.str("zero").map(str::trim).filter(|t| !t.is_empty()) {
        None => None,
        Some(t) => {
            let n: Vec<f32> = t.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            let [x, y] = n[..] else { return Err(tr_fmt!("Not a point: {}", t)) };
            Some(openecraft_core::geom::P { x, y })
        }
    };
    let layer_zero = match a.str("layer_zero").map(str::trim) {
        None => None,
        Some("") => Some(None),
        Some(t) => Some(Some(point_of(t)?)),
    };
    if layer_zero.is_some() && layer.is_empty() {
        return Err(tr("A zero point of a layer needs the layer").to_string());
    }
    let sym = drawings::ensure(prj, &key, w, &installation::current_drawing_of(w))?;
    if let Some(z) = zero {
        let u = prj.symbols.iter_mut().find(|u| u.key == sym).ok_or_else(|| tr_fmt!("Unknown symbol {}", sym))?;
        openecraft_core::symlib::move_origin(u, z);
        u.wall_origin |= w == Drawing::Plan;
    }
    let is_option = families::options(prj, &key).iter().any(|(_, o)| o.key == layer);
    let count_layer = layer.starts_with(openecraft_core::symbols::layers::COUNT_ABOVE);
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).ok_or_else(|| tr_fmt!("Unknown symbol {}", sym))?;
    let target = if layer.is_empty() {
        None
    } else {
        let at = u.layers.iter().position(|l| l.key == layer && (l.role == LayerRole::Variant || l.variant.is_empty()));
        match at {
            Some(i) => Some(i),
            None if is_option || count_layer => {
                u.layers.push(openecraft_core::symbols::layers::SymbolLayer { key: layer.clone(), name: layer.clone(), role: LayerRole::Option, ..Default::default() });
                Some(u.layers.len() - 1)
            }
            None => return Err(tr_fmt!("Device family {} has no layer {}", key, layer)),
        }
    };
    match target {
        None => {
            if a.flag("clear") {
                u.prims.clear();
                u.pins.clear();
                u.ids.clear();
            }
            u.prims.extend(prims);
            u.pins.extend(pins.into_iter().map(|p| openecraft_core::symlib::UserPin { pos: p.pos, label: p.label, internal: p.internal, when: String::new() }));
        }
        Some(i) => {
            let l = &mut u.layers[i];
            if a.flag("clear") {
                l.prims.clear();
                l.pins.clear();
                l.ids.clear();
            }
            l.prims.extend(prims);
            l.pins.extend(pins);
            if let Some(r) = repeat {
                l.repeat = r;
            }
            if let Some(z) = layer_zero {
                l.origin = z;
            }
        }
    }
    drawings::sync(prj, &key)?;
    family_drawing(prj, a)
}

/// An element of `draw_family` as the tools of the symbol editor draw it: besides the
/// elements as `define_user_symbol` takes them an arc, `{"Arc": {"a", "m", "b"}}` from a
/// through m to b, made by the arc tool (review R56.13: drawn as a person would, by three
/// points, not by the handles of a curve).
fn drawn_prim(v: &Value) -> Result<openecraft_core::symbols::Prim, String> {
    if let Some(arc) = v.get("Arc") {
        let pt = |k: &str| serde_json::from_value::<openecraft_core::geom::P>(arc.get(k).cloned().unwrap_or(Value::Null)).map_err(|e| tr_fmt!("Not a valid symbol: {}", e));
        return openecraft_core::symlib::selection::arc(pt("a")?, pt("m")?, pt("b")?).ok_or_else(|| tr("The three points of the arc lie on a line").to_string());
    }
    serde_json::from_value(v.clone()).map_err(|e| tr_fmt!("Not a valid symbol: {}", e))
}

fn add_family_body(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let body: openecraft_core::parts::bodies::Body = serde_json::from_value(a.value("body").cloned().unwrap_or(Value::Null)).map_err(|e| tr_fmt!("Not a valid body: {}", e))?;
    let mut list = families::rules::bodies_view(prj, &key);
    list.push(body);
    let n = list.len() - 1;
    families::set_bodies(prj, &key, list)?;
    Ok(json!({ "family": key, "body": n }))
}

fn set_family_body(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let which = a.req("body").trim().to_string();
    let value = a.str("value").map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    if let Some(v) = &value {
        if !families::options(prj, &key).iter().any(|(_, o)| &o.key == v) {
            return Err(tr_fmt!("Device family {} has no value {}", key, v));
        }
    }
    let mut list = families::rules::bodies_view(prj, &key);
    let i = which.parse::<usize>().ok().filter(|i| *i < list.len()).or_else(|| list.iter().position(|b| b.name == which)).ok_or_else(|| tr_fmt!("Device family {} has no body {}", key, which))?;
    let fields = a.value("fields").cloned();
    match (value, a.flag("remove")) {
        (None, true) => {
            families::commands::run_on_bodies(&mut list, families::commands::Op::Delete, &[i], &mut Vec::new());
        }
        (Some(v), true) => list[i].changes.retain(|c| c.when != [v.clone()]),
        (None, false) => {
            let mut b = serde_json::to_value(&list[i]).map_err(|e| e.to_string())?;
            if let Some(Value::Object(f)) = fields {
                for (k, x) in f {
                    b[k] = x;
                }
            }
            list[i] = serde_json::from_value(b).map_err(|e| tr_fmt!("Not a valid body: {}", e))?;
        }
        (Some(v), false) => {
            // As the editor while the value is chosen (review R39.9): the body as it is
            // with the value, changed there.
            let mut edited = list[i].changed_by_value(&v);
            if let Some(Value::Object(f)) = fields {
                let num3 = |x: &Value| -> Option<[f32; 3]> { serde_json::from_value(x.clone()).ok() };
                if let Some(at) = f.get("at").and_then(num3) {
                    edited.at = at;
                }
                if let Some(size) = f.get("size").and_then(num3) {
                    edited.set_size(size);
                }
                if let Some(c) = f.get("color").and_then(|x| serde_json::from_value::<[u8; 3]>(x.clone()).ok()) {
                    edited.color = c;
                }
            }
            list[i].set_change_by(&v, &edited);
        }
    }
    families::set_bodies(prj, &key, list)?;
    family_value(prj, &key)
}

fn family_drawing_value(prj: &mut Project, key: &str, w: Drawing) -> Result<Value, String> {
    drawings::sync(prj, key)?;
    let u = drawings::draft(prj, key, w, &installation::current_drawing_of(w))?;
    serde_json::to_value(u).map_err(|e| e.to_string())
}

fn point_of(t: &str) -> Result<openecraft_core::geom::P, String> {
    let n: Vec<f32> = t.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let [x, y] = n[..] else { return Err(tr_fmt!("Not a point: {}", t)) };
    Ok(openecraft_core::geom::P { x, y })
}

/// Review R41.12: what the editor does to an element of a drawing by the mouse (its
/// condition, hidden or changed with a value, a connection point moved) by a command too.
fn set_family_element(prj: &mut Project, a: &Args) -> Result<Value, String> {
    use openecraft_core::symbols::layers as lay;
    let key = known(prj, a)?;
    let w = which(a)?;
    let sym = drawings::ensure(prj, &key, w, &installation::current_drawing_of(w))?;
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).ok_or_else(|| tr_fmt!("Unknown symbol {}", sym))?;
    let find = |u: &openecraft_core::symlib::UserSymbol, layer: &str| -> Result<Option<usize>, String> {
        if layer.is_empty() {
            return Ok(None);
        }
        u.layers.iter().position(|l| l.key == layer && (l.role == LayerRole::Variant || l.variant.is_empty())).map(Some).ok_or_else(|| tr_fmt!("Device family {} has no layer {}", key, layer))
    };
    if let Some(label) = a.str("pin").map(str::trim).filter(|t| !t.is_empty()) {
        let at = point_of(a.str("at").unwrap_or_default())?;
        let pin = u.pins.iter_mut().map(|x| (&x.label, &mut x.pos)).chain(u.layers.iter_mut().flat_map(|l| l.pins.iter_mut().map(|x| (&x.label, &mut x.pos)))).find(|(l, _)| l.as_str() == label);
        match pin {
            Some((_, pos)) => *pos = at,
            None => return Err(tr_fmt!("No connection point {}", label)),
        }
        return family_drawing_value(prj, &key, w);
    }
    let from = find(u, a.str("layer").unwrap_or_default().trim())?;
    let index = usize::try_from(a.int("element").unwrap_or(-1)).map_err(|_| tr("Which element: element is missing"))?;
    let count = |u: &openecraft_core::symlib::UserSymbol| from.map_or(u.prims.len(), |i| u.layers[i].prims.len());
    if index >= count(u) {
        return Err(tr_fmt!("No element {}", index));
    }
    u.name_elements();
    let element = lay::Element { layer: from.map(|i| u.layers[i].key.clone()).unwrap_or_default(), id: from.map_or_else(|| u.ids.get(index).cloned(), |i| u.layers[i].ids.get(index).cloned()).unwrap_or_default(), index };
    let option_layer = |u: &openecraft_core::symlib::UserSymbol, v: &str| u.layers.iter().position(|l| l.role == LayerRole::Option && l.key == v && l.variant.is_empty()).ok_or_else(|| tr_fmt!("Device family {} has no layer {}", key, v));
    if let Some(v) = a.str("hide_in").map(str::trim).filter(|t| !t.is_empty()) {
        let i = option_layer(u, v)?;
        if !u.layers[i].hides.iter().any(|h| h.same(&element)) {
            u.layers[i].hides.push(element.clone());
        }
    }
    if let Some(v) = a.str("change_in").map(str::trim).filter(|t| !t.is_empty()) {
        let i = option_layer(u, v)?;
        let shift = match a.str("shift").map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => point_of(t)?,
            None => openecraft_core::geom::P::default(),
        };
        u.layers[i].changes.retain(|c| !c.element.same(&element));
        u.layers[i].changes.push(lay::Change { element: element.clone(), shift, ..Default::default() });
    }
    if a.str("when").is_some() || a.str("repeat").is_some() || a.str("group").is_some_and(|g| !g.trim().is_empty()) {
        let mut layers = std::mem::take(&mut u.layers);
        let now = from.and_then(|i| layers.get(i));
        let when = match a.str("when") {
            Some(t) => terms(t),
            None => now.and_then(lay::condition).unwrap_or_default(),
        };
        let (r0, by0) = now.map(lay::repeat_of).unwrap_or_default();
        let r = match a.str("repeat").map(str::trim) {
            None => r0,
            Some("once") | Some("") => lay::Repeat::Once,
            Some("per_piece") => lay::Repeat::PerPiece,
            Some("grows") => lay::Repeat::Grows,
            Some("after") => lay::Repeat::After,
            Some(other) => {
                u.layers = layers;
                return Err(tr_fmt!("Unknown repeat {}", other));
            }
        };
        let by = match a.str("offset").map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => point_of(t)?,
            None if by0 != openecraft_core::geom::P::default() => by0,
            None => openecraft_core::geom::P { x: 5.0, y: 0.0 },
        };
        match a.str("group").map(str::trim).filter(|g| !g.is_empty()) {
            Some(g) => {
                let Some(to) = layers.iter().position(|l| l.group && l.name == g) else {
                    u.layers = layers;
                    return Err(tr_fmt!("No group {}", g));
                };
                if from != Some(to) {
                    lay::move_element(&mut u.prims, &mut u.ids, &mut layers, (from, index), Some(to));
                }
                lay::drop_empty(&mut layers);
            }
            None => {
                lay::set_element_condition(&mut u.prims, &mut u.ids, &mut layers, (from, index), &when, (r, by));
            }
        }
        u.layers = layers;
        return family_drawing_value(prj, &key, w);
    }
    if let Some(cond) = a.str("condition").map(str::trim) {
        let mut layers = std::mem::take(&mut u.layers);
        let before = layers.len();
        let to = if cond.is_empty() {
            None
        } else if let Some(n) = lay::count_above(cond) {
            Some(lay::count_layer(&mut layers, n))
        } else {
            match layers.iter().position(|l| l.key == cond && (l.role == LayerRole::Variant || l.variant.is_empty())) {
                Some(i) => Some(i),
                None => {
                    u.layers = layers;
                    return Err(tr_fmt!("Device family {} has no layer {}", key, cond));
                }
            }
        };
        let from = from.map(|f| if layers.len() > before { f + 1 } else { f });
        if from != to {
            lay::move_element(&mut u.prims, &mut u.ids, &mut layers, (from, index), to);
        }
        u.layers = layers;
    }
    family_drawing_value(prj, &key, w)
}

fn set_family_connection(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let name = a.req("name").trim().to_string();
    if name.is_empty() {
        return Err(tr("A connection needs a name").into());
    }
    let at = match a.str("at").map(str::trim).filter(|s| !s.is_empty()) {
        None => None,
        Some(t) => {
            let n: Vec<f32> = t.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            let [x, y, z] = n[..] else { return Err(tr_fmt!("Not a point: {}", t)) };
            Some([x, y, z])
        }
    };
    let when: Option<Vec<String>> = a.str("when").map(|w| w.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect());
    let rename = a.str("rename").map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let old = families::connections_of(prj, &key);
    // S10: edited as Advanced shows it (a condition, a point with values), stored with rules.
    let own = families::own_connection_list(prj, &key);
    let (list, done) = families::connections_edited(prj, &key, own, |list| -> Result<(), String> {
    // Deleted and placed as the commands Delete and Up or Down of the stack of the connections
    // (B7, B8), as `remove_family_element` and `move_family_element`.
    if a.flag("remove") {
        let gone: Vec<usize> = (0..list.len()).filter(|i| list[*i].name == name).collect();
        openecraft_core::parts::stack::run(&mut families::commands::Connections(&mut *list), families::commands::Op::Delete, &gone, &mut Vec::new());
    } else {
        // Review R41.15: a connection is placed by itself; `at` moves it, `at` empty puts it
        // back where it lies by itself; what is not given stays.
        match list.iter_mut().find(|c| c.name == name) {
            Some(c) => {
                let at_with: Vec<String> = a.str("at_with").map(|w| w.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()).unwrap_or_default();
                if a.str("at").is_some() && at_with.is_empty() {
                    c.at = at;
                } else if a.str("at").is_some() {
                    // Review R46.6: a point of its own with these values.
                    c.moved.retain(|m| m.when != at_with);
                    if let Some(at) = at {
                        c.moved.push(openecraft_core::model::families::PointAt { when: at_with, at });
                    }
                }
                if let Some(w) = when {
                    c.when = w;
                }
                if let Some(r) = rename {
                    c.rename(&r);
                }
                electrical(c, a)?;
            }
            None => {
                let mut c = Connection { name: rename.unwrap_or(name), at, when: when.unwrap_or_default(), ..Default::default() };
                electrical(&mut c, a)?;
                openecraft_core::parts::stack::run(&mut families::commands::Connections(&mut *list), families::commands::Op::Paste, &[], &mut vec![c]);
            }
        }
        if let Some(to) = a.int("position") {
            if let Some(i) = list.iter().position(|c| c.name == a.req("name").trim() || Some(c.name.as_str()) == a.str("rename").map(str::trim)) {
                families::commands::moved_to(&mut families::commands::Connections(&mut *list), i, usize::try_from(to).unwrap_or(0));
            }
        }
    }
    Ok(())
    });
    done?;
    drawings::own(prj, &key)?.connections = list;
    drawings::follow_connections(prj, &key, &old)?;
    family_value(prj, &key)
}

/// The electrical properties of connection `c` given in `a` (concept v2 0.6): what is
/// given empty is inherited again.
fn electrical(c: &mut Connection, a: &Args) -> Result<(), String> {
    // B6.1: how it follows the number, as a body (per_piece the older yes / no of it).
    if let Some(on) = a.value("per_piece").and_then(Value::as_bool) {
        c.mode = if on { openecraft_core::parts::repeat::Mode::PerPiece.key().to_string() } else { String::new() };
    }
    if let Some(m) = a.str("repeat").map(str::trim) {
        let mode = openecraft_core::parts::repeat::Mode::from_key(m);
        if mode.key() != m && !m.is_empty() && m != "piece" {
            return Err(tr_fmt!("Unknown way to repeat {}", m));
        }
        c.mode = if mode == openecraft_core::parts::repeat::Mode::Once { String::new() } else { mode.key().to_string() };
    }
    if let Some(t) = a.str("times") {
        c.times = t.trim().to_string();
    }
    // Review R55.5: each part a number or a name of the values (piece), as the step of a body.
    if let Some(t) = a.str("step").map(str::trim) {
        let parts: Vec<&str> = t.split(',').map(str::trim).collect();
        match parts[..] {
            [""] => {
                c.step = None;
                c.steps = Default::default();
            }
            [_, _, _] => {
                let mut step = [0.0; 3];
                openecraft_core::parts::repeat::put_step(&parts.join("; "), &mut step, &mut c.steps);
                c.step = Some(step);
            }
            _ => return Err(tr_fmt!("Not a point x,y,z: {}", t)),
        }
    }
    // Review R52.4: the step of a connection per piece in the drawings.
    if let Some(t) = a.str("step_2d").map(str::trim) {
        let n: Vec<f32> = t.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        c.step_2d = match n[..] {
            [] if t.is_empty() => None,
            [x, y] => Some([x, y]),
            _ => return Err(tr_fmt!("Not a point x,y: {}", t)),
        };
    }
    if let Some(p) = a.str("potential") {
        let p = p.trim();
        if !described_value("potential", p) {
            return Err(tr_fmt!("Unknown potential {}", p));
        }
        c.potential = p.into();
    }
    if let Some(d) = a.str("direction") {
        let d = d.trim();
        if !described_value("direction", d) {
            return Err(tr_fmt!("Unknown direction {}", d));
        }
        c.direction = d.into();
    }
    let number = |name: &str| -> Result<Option<Option<f32>>, String> {
        match a.str(name).map(str::trim) {
            None => Ok(None),
            Some("") => Ok(Some(None)),
            Some(t) => t.replace(',', ".").parse::<f32>().map(|v| Some(Some(v))).map_err(|_| tr_fmt!("Not a number: {}", t)),
        }
    };
    if let Some(v) = number("voltage")? {
        c.voltage = v;
    }
    if let Some(v) = number("section")? {
        c.section = v;
    }
    if let Some(v) = number("terminals")? {
        c.terminals = v;
    }
    Ok(())
}

/// Whether `value` is one property `field` of a connection may have, as the description of
/// the families lists it (`schema`: the potentials, the directions; empty is free), the one
/// list the windows show too.
fn described_value(field: &str, value: &str) -> bool {
    use openecraft_core::families::schema::{ElementKind, Schema};
    Schema::builtin().prop(ElementKind::Connection, field).is_some_and(|p| p.value.accepts(value))
}

fn terms(t: &str) -> Vec<String> {
    t.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

fn set_family_pieces(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let min = u32::try_from(a.int("min").unwrap_or(1)).unwrap_or(1);
    let max = u32::try_from(a.int("max").unwrap_or(1)).unwrap_or(1);
    drawings::set_pieces(prj, &key, min, max)?;
    family_value(prj, &key)
}

fn point3(t: &str) -> Result<[f32; 3], String> {
    let n: Vec<f32> = t.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let [x, y, z] = n[..] else { return Err(tr_fmt!("Not a point: {}", t)) };
    Ok([x, y, z])
}

fn set_family_zero(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = known(prj, a)?;
    let when = terms(a.str("when").unwrap_or_default());
    let at = a.str("at").map(str::trim).filter(|t| !t.is_empty()).map(point3).transpose()?;
    let mut f = drawings::own(prj, &key)?.clone();
    if when.is_empty() {
        if let Some(at) = at {
            f.zero = at;
        }
    } else if a.flag("remove") {
        families::zero_edited(prj, &mut f, |list| list.retain(|z| z.when != when));
    } else {
        // S10: the zero point for values is a rule on its place.
        let at = at.ok_or_else(|| tr("Where: at is missing"))?;
        families::zero_edited(prj, &mut f, |list| match list.iter_mut().find(|z| z.when == when) {
            Some(z) => z.zero = at,
            None => list.push(openecraft_core::model::families::ZeroAt { when, zero: at }),
        });
    }
    *drawings::own(prj, &key)? = f;
    family_value(prj, &key)
}

fn set_family_group(prj: &mut Project, a: &Args) -> Result<Value, String> {
    use openecraft_core::symbols::layers as lay;
    let key = known(prj, a)?;
    let name = a.req("group").trim().to_string();
    if name.is_empty() {
        return Err(tr("A group needs a name").into());
    }
    let when = a.str("when").map(terms);
    let rename = a.str("rename").map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
    if a.req("drawing").trim() == "model" {
        let groups = families::body_groups(prj, &key).into_iter().map(|(_, g)| g.clone()).collect::<Vec<_>>();
        let gkey = groups.iter().find(|g| g.name == name || g.key == name).map(|g| g.key.clone());
        let f = drawings::own(prj, &key)?;
        if f.groups.is_empty() {
            f.groups = groups;
        }
        if a.flag("remove") {
            let gone = gkey.ok_or_else(|| tr_fmt!("No group {}", name))?;
            f.groups.retain(|g| g.key != gone);
            if let Some(b) = f.bodies.as_mut() {
                b.iter_mut().filter(|b| b.group == gone).for_each(|b| b.group.clear());
            }
            return family_value(prj, &key);
        }
        let gk = match gkey {
            Some(k) => k,
            None => {
                let k = (1..).map(|n| format!("g{n}")).find(|k| !f.groups.iter().any(|g| &g.key == k)).unwrap_or_default();
                f.groups.push(openecraft_core::model::families::BodyGroup { key: k.clone(), name: name.clone(), ..Default::default() });
                k
            }
        };
        let parent = a.str("parent").map(str::trim).map(|p| f.groups.iter().find(|g| g.name == p || g.key == p).map(|g| g.key.clone()).unwrap_or_default());
        if let Some(g) = f.groups.iter_mut().find(|g| g.key == gk) {
            if let Some(w) = when {
                g.when = w;
            }
            if let Some(r) = rename {
                g.name = r;
            }
            if let Some(p) = parent.filter(|p| *p != gk) {
                g.parent = p;
            }
        }
        if let Some(list) = a.str("bodies") {
            let names: Vec<String> = terms(list);
            let mut bodies = families::rules::bodies_view(prj, &key);
            for n in names {
                let i = n.parse::<usize>().ok().filter(|i| *i < bodies.len()).or_else(|| bodies.iter().position(|b| b.name == n)).ok_or_else(|| tr_fmt!("No body {}", n))?;
                bodies[i].group.clone_from(&gk);
            }
            families::set_bodies(prj, &key, bodies)?;
        }
        return family_value(prj, &key);
    }
    let w = which(a)?;
    let sym = drawings::ensure(prj, &key, w, &installation::current_drawing_of(w))?;
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).ok_or_else(|| tr_fmt!("Unknown symbol {}", sym))?;
    let at = u.layers.iter().position(|l| l.group && l.name == name);
    if a.flag("remove") {
        let i = at.ok_or_else(|| tr_fmt!("No group {}", name))?;
        // What lay in it keeps its condition on a layer of its own.
        let g = u.layers[i].clone();
        u.layers[i].group = false;
        u.layers[i].name = lay::shown_condition(&g.when).join(" · ");
        lay::drop_empty(&mut u.layers);
        return family_drawing_value(prj, &key, w);
    }
    let i = at.unwrap_or_else(|| lay::new_group(&mut u.layers, &name, &[]));
    if let Some(w) = when {
        u.layers[i].when = if w.is_empty() { vec![lay::ALWAYS.to_string()] } else { w };
    }
    if let Some(r) = rename {
        u.layers[i].name = r;
    }
    family_drawing_value(prj, &key, w)
}

#[cfg(test)]
mod tests;
