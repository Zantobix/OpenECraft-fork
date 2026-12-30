//! The description of the elements of a family (building blocks B1 and B2 of the unification
//! of the family editor): the kinds of elements, the properties each kind has with the kind of
//! value of each (their fields, ranges, comparisons and help come from it), and the levels and
//! views as lists. The windows, the rule window, the commands of the command line and the help
//! are drawn from these tables; a property, a level or a view more is an entry, not code.
//!
//! The tables are values handed to who draws them ([`Schema`]), so that a test can add a
//! property or a view of its own and see it everywhere.

use openecraft_i18n::tr_const;
use openecraft_parts::rules as r;

/// The kinds of elements of a drawing (B1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ElementKind {
    /// A body of the 3D model.
    Body,
    /// An element of a 2D drawing: line, curve, rectangle, ellipse, text.
    Drawn,
    /// A connection point (the same connection of the family in the schematic and the 3D
    /// model, by its name).
    Connection,
    /// The line stub of the installation plan symbol (B1.13): where the dashed line of the
    /// plan starts. It is no connection of the family; it refers to the connections.
    LineStub,
    /// The zero point: where the device touches what it is mounted on.
    Zero,
    /// A named block of the structure.
    Group,
}

impl ElementKind {
    pub const ALL: [ElementKind; 6] = [ElementKind::Body, ElementKind::Drawn, ElementKind::Connection, ElementKind::LineStub, ElementKind::Zero, ElementKind::Group];

    /// The name of the kind (to translate where it is shown).
    pub fn title(self) -> &'static str {
        match self {
            ElementKind::Body => tr_const!("3D body"),
            ElementKind::Drawn => tr_const!("Drawing element"),
            ElementKind::Connection => tr_const!("Connection point"),
            ElementKind::LineStub => tr_const!("Line stub"),
            ElementKind::Zero => tr_const!("Zero point"),
            ElementKind::Group => tr_const!("Group"),
        }
    }
}

/// What a number counts in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    None,
    Mm,
    Degree,
    Point,
    Volt,
    SquareMm,
}

impl Unit {
    /// The sign after the number (not translated).
    pub fn sign(self) -> &'static str {
        match self {
            Unit::None => "",
            Unit::Mm => "mm",
            Unit::Degree => "°",
            Unit::Point => "pt",
            Unit::Volt => "V",
            Unit::SquareMm => "mm²",
        }
    }
}

/// What an expression stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expect {
    /// Yes or no (a condition).
    Condition,
    /// A number.
    Number,
}

/// The kinds of values (B2.1): from it follow the field, the range, the step, the format of
/// the number, the comparisons offered in the rule window and the line of the help.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ValueType {
    /// A whole number from `min` to `max` (`None`: open).
    Integer { min: Option<i64>, max: Option<i64> },
    /// A number with its unit, range and decimals shown.
    Number { unit: Unit, min: Option<f64>, max: Option<f64>, decimals: u8 },
    /// A number per axis (two in 2D, three in 3D: the view says, B2.4); `positive`: each
    /// greater than zero (a size).
    Vector { unit: Unit, positive: bool },
    /// One of the keys listed (stored as the key, shown by its title, B2.7).
    Choice(&'static [(&'static str, &'static str)]),
    /// Yes or no.
    Bool,
    /// A colour (`#rrggbb` beside a small field of the colour, B2.3).
    Colour,
    /// A text; `placeholders`: with `{count}`, `{n}` and the keys of the parameters (B2.5).
    Text { placeholders: bool },
    /// An expression of the parameters (B5).
    Expression(Expect),
    /// A group of the family (its key).
    GroupRef,
    /// Points of an outline.
    Outline,
}

impl ValueType {
    /// Whether `value` is a value of this kind (B2.2: a value outside is refused, not taken).
    /// Numbers in the dot notation; a vector as `x; y` or `x; y; z`.
    pub fn accepts(&self, value: &str) -> bool {
        let v = value.trim();
        let num = |t: &str| t.trim().parse::<f64>().ok().filter(|n| n.is_finite());
        match *self {
            ValueType::Integer { min, max } => v.parse::<i64>().is_ok_and(|n| min.is_none_or(|m| n >= m) && max.is_none_or(|m| n <= m)),
            ValueType::Number { min, max, .. } => num(v).is_some_and(|n| min.is_none_or(|m| n >= m) && max.is_none_or(|m| n <= m)),
            ValueType::Vector { positive, .. } => {
                let parts: Vec<Option<f64>> = v.split(';').map(num).collect();
                (2..=3).contains(&parts.len()) && parts.iter().all(|n| n.is_some_and(|n| !positive || n > 0.0))
            }
            ValueType::Choice(list) => list.iter().any(|(k, _)| *k == v),
            ValueType::Bool => openecraft_parts::expr::truth(v).is_some(),
            ValueType::Colour => v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit()),
            ValueType::Text { .. } | ValueType::GroupRef | ValueType::Outline => true,
            ValueType::Expression(_) => openecraft_parts::expr::parse(v).is_ok(),
        }
    }

    /// A value of this kind other than `now`, with `axes` parts for a vector (B2: the example
    /// follows from the kind of value; the tests of the one way run every property with it).
    pub fn example(&self, now: &str, axes: usize) -> String {
        let pick = |list: &[&str]| list.iter().find(|k| **k != now.trim()).map(|k| k.to_string()).unwrap_or_default();
        match *self {
            ValueType::Integer { min, max } => {
                let n = min.unwrap_or(0) + 2;
                max.map_or(n, |m| n.min(m)).to_string()
            }
            ValueType::Number { min, max, .. } => {
                let n = min.unwrap_or(0.0).max(0.0) + 1.5;
                max.map_or(n, |m| n.min(m)).to_string()
            }
            ValueType::Vector { .. } => ["4", "5", "6"][..axes.min(3)].join("; "),
            ValueType::Choice(list) => pick(&list.iter().map(|(k, _)| *k).collect::<Vec<_>>()),
            ValueType::Bool => if openecraft_parts::expr::truth(now).unwrap_or(false) { "nein".into() } else { "ja".into() },
            ValueType::Colour => "#102030".into(),
            ValueType::Text { .. } => "changed".into(),
            ValueType::Expression(Expect::Condition) => "count > 1".into(),
            ValueType::Expression(_) => "count".into(),
            ValueType::GroupRef => pick(&["g1", ""]),
            ValueType::Outline => "0; 0; 20; 0; 0; 20".into(),
        }
    }

    /// The comparisons the rule window offers for a parameter of this kind (B2.1).
    pub fn comparisons(&self) -> &'static [&'static str] {
        match self {
            ValueType::Integer { .. } | ValueType::Number { .. } => &["==", "!=", "<", "<=", ">", ">="],
            ValueType::Choice(_) | ValueType::Colour | ValueType::Text { .. } | ValueType::GroupRef => &["==", "!="],
            ValueType::Bool => &["", "!"],
            ValueType::Vector { .. } | ValueType::Expression(_) | ValueType::Outline => &[],
        }
    }

    /// The line of the help (to translate where it is shown).
    pub fn help(&self) -> &'static str {
        match self {
            ValueType::Integer { .. } => tr_const!("A whole number"),
            ValueType::Number { .. } => tr_const!("A number with a dot as decimal sign"),
            ValueType::Vector { .. } => tr_const!("A number per axis"),
            ValueType::Choice(_) => tr_const!("One of the values offered"),
            ValueType::Bool => tr_const!("Yes / no"),
            ValueType::Colour => tr_const!("A colour, chosen with the colour picker"),
            ValueType::Text { placeholders: true } => tr_const!("A text; {count}, {n} and the names of the parameters are filled in"),
            ValueType::Text { placeholders: false } => tr_const!("A text"),
            ValueType::Expression(Expect::Condition) => tr_const!("A condition of the parameters, e.g. ip44 || count > 1"),
            ValueType::Expression(Expect::Number) => tr_const!("A number or a sum of the parameters, e.g. count - 1"),
            ValueType::GroupRef => tr_const!("A group of the family"),
            ValueType::Outline => tr_const!("The points of the outline"),
        }
    }
}

/// The sections of the window, in their order (B1.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Section {
    /// Name, shape or kind, group.
    Identity,
    /// Visible, join.
    Presence,
    /// Size, position, axis or rotation.
    Geometry,
    /// Colour, line, fill, text.
    Appearance,
    /// Kind, how often, step.
    Repeat,
    /// The electrical values of a connection.
    Electrical,
}

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Section::Identity => tr_const!("Name"),
            Section::Presence => tr_const!("Visible"),
            Section::Geometry => tr_const!("Size"),
            Section::Appearance => tr_const!("Appearance"),
            Section::Repeat => tr_const!("Repeat"),
            Section::Electrical => tr_const!("Electrical"),
        }
    }
}

/// A property shown only while another property has one of some values (B1.3): no colour
/// on a body that cuts, no step on "Once", radius and length on a cylinder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Depends {
    pub key: &'static str,
    pub any_of: &'static [&'static str],
    /// Shown while the other property has none of them.
    pub not: bool,
}

impl Depends {
    /// Whether it holds for the value `value` of the other property.
    pub fn holds(&self, value: &str) -> bool {
        self.any_of.contains(&value) != self.not
    }
}

/// The ranks of the levels (the keys of [`Schema::levels`]).
pub const BASIC: u8 = 0;
pub const ADVANCED: u8 = 1;
pub const EXPERT: u8 = 2;

/// A property of a kind of element (B1): its key is the field of its rules, of the files and
/// of the commands of the command line at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    pub key: &'static str,
    pub title: &'static str,
    pub tip: &'static str,
    pub value: ValueType,
    pub section: Section,
    /// The rank of the first level that shows it.
    pub from_level: u8,
    /// The views that show it (empty: every view of the kind).
    pub views: &'static [&'static str],
    /// Whether it may carry rules (B1.5: all but name, shape and group).
    pub ruled: bool,
    /// The rank of the first level where its value may be an expression (B2.6; `None`:
    /// never).
    pub expression_from: Option<u8>,
    pub depends: Option<Depends>,
    /// The value that stands for "the usual one" (a line width of 0: the width of symbol
    /// lines): every field shows it as "default" and can go back to it, the same for every
    /// property that has one (no box of its own).
    pub standard: Option<&'static str>,
    /// Kept for older data only (B7.3: what a body cuts is decided by the order alone): shown
    /// where it is set, so that it can be taken away, never offered for a new element.
    pub kept: bool,
}

/// Whether a value of a property is set: not empty and not a no.
pub fn is_set(value: &str) -> bool {
    !matches!(value.trim().to_lowercase().as_str(), "" | "nein" | "no" | "false" | "0")
}

impl Prop {
    pub const fn new(key: &'static str, title: &'static str, tip: &'static str, value: ValueType, section: Section) -> Prop {
        Prop { key, title, tip, value, section, from_level: BASIC, views: &[], ruled: true, expression_from: None, depends: None, standard: None, kept: false }
    }

    const fn standard(mut self, value: &'static str) -> Prop {
        self.standard = Some(value);
        self
    }

    /// Whether `value` is the usual value of the property ([`Prop::standard`]).
    pub fn is_standard(&self, value: &str) -> bool {
        self.standard.is_some_and(|s| s == value.trim() || (value.trim().parse::<f64>().ok().is_some_and(|v| s.parse::<f64>().is_ok_and(|n| n == v))))
    }

    const fn level(mut self, rank: u8) -> Prop {
        self.from_level = rank;
        self
    }

    const fn kept(mut self) -> Prop {
        self.kept = true;
        self
    }

    const fn fixed(mut self) -> Prop {
        self.ruled = false;
        self
    }

    const fn expression(mut self, rank: u8) -> Prop {
        self.expression_from = Some(rank);
        self
    }

    pub const fn only(mut self, views: &'static [&'static str]) -> Prop {
        self.views = views;
        self
    }

    const fn when(mut self, key: &'static str, any_of: &'static [&'static str]) -> Prop {
        self.depends = Some(Depends { key, any_of, not: false });
        self
    }

    const fn unless(mut self, key: &'static str, any_of: &'static [&'static str]) -> Prop {
        self.depends = Some(Depends { key, any_of, not: true });
        self
    }
}

/// The edit contexts a level offers (B3.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    /// The base value: always.
    Always,
    /// A layer: one value of a parameter.
    Layer,
    /// Any rule, also a comparison of a number (`count > 1`, B3.8: no layer, so only where
    /// rules are offered).
    Rule,
}

/// Whether the level of key `level` offers context `c` (an unknown level: the first).
pub fn offers(level: &str, c: Context) -> bool {
    LEVELS.iter().find(|l| l.key == level).unwrap_or(&LEVELS[0]).contexts.contains(&c)
}

/// A level of the editor (a filter, part 5 of the concept).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub key: &'static str,
    pub rank: u8,
    pub title: &'static str,
    pub contexts: &'static [Context],
}

/// How a view snaps (B14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grid {
    /// The step in mm after the zoom.
    Mm,
}

/// A view of a family (a filter): its axes, the kinds of elements it has and its grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub key: &'static str,
    pub title: &'static str,
    pub axes: usize,
    pub kinds: &'static [ElementKind],
    pub grid: Grid,
}

/// The shapes of a body (B1.15: the one table of their names, in the window, the structure and the ribbon).
pub const SHAPES: &[(&str, &str)] = &[("box", tr_const!("Box")), ("cylinder", tr_const!("Cylinder")), ("extrusion", tr_const!("Extrusion")), ("pyramid", tr_const!("Pyramid"))];
const DRAWN: &[(&str, &str)] = &[("line", tr_const!("Line")), ("curve", tr_const!("Curve")), ("rect", tr_const!("Rectangle")), ("ellipse", tr_const!("Ellipse")), ("text", tr_const!("Text"))];
/// The three joins of a body with the same texts at every level and in every place (B1.7):
/// the properties, the windows of Expert and the menu of the structure.
pub const JOINS: &[(&str, &str)] = &[("union", tr_const!("Unite")), ("difference", tr_const!("Cut away")), ("intersection", tr_const!("Keep the common part"))];
const AXES: &[(&str, &str)] = &[("0", "x"), ("1", "y"), ("2", "z")];
const STYLES: &[(&str, &str)] = &[("solid", tr_const!("Solid")), ("dashed", tr_const!("Dashed")), ("dotted", tr_const!("Dotted")), ("dash_dot", tr_const!("Dash-dot"))];
const ACROSS: &[(&str, &str)] = &[("left", tr_const!("Left")), ("center", tr_const!("Centre")), ("right", tr_const!("Right"))];
const DOWN: &[(&str, &str)] = &[("top", tr_const!("At the top")), ("middle", tr_const!("In the middle")), ("bottom", tr_const!("At the bottom"))];
const MODES: &[(&str, &str)] = &[("once", tr_const!("Once")), ("per_piece", tr_const!("Per piece")), ("grows", tr_const!("Grows with")), ("after", tr_const!("After the pieces"))];
/// How a point follows the number (review R55.5): it has no length to grow by the step, so
/// "Grows with" is no choice there (a connection grown stays where it is, as once).
const POINT_MODES: &[(&str, &str)] = &[("once", tr_const!("Once")), ("per_piece", tr_const!("Per piece")), ("after", tr_const!("After the pieces"))];
/// The potentials a connection can have (concept v2 0.3, Mock 47), as the command
/// `set_family_connection` takes them.
pub const POTENTIALS: &[(&str, &str)] = &[("", tr_const!("free")), ("L", "L"), ("L1", "L1"), ("L2", "L2"), ("L3", "L3"), ("N", "N"), ("PE", "PE"), ("control", tr_const!("Control circuit")), ("data", tr_const!("Data"))];
/// The potentials that have a voltage.
const LIVE: &[&str] = &["L", "L1", "L2", "L3", "N", "control"];
const DIRECTIONS: &[(&str, &str)] = &[("", tr_const!("free")), ("in", tr_const!("Input")), ("out", tr_const!("Output")), ("through", tr_const!("Through"))];

const LENGTH: ValueType = ValueType::Number { unit: Unit::Mm, min: Some(0.001), max: None, decimals: 1 };
const SIZE: ValueType = ValueType::Vector { unit: Unit::Mm, positive: true };
const PLACE: ValueType = ValueType::Vector { unit: Unit::Mm, positive: false };
const TEXT: ValueType = ValueType::Text { placeholders: false };

const NAME: Prop = Prop::new("name", tr_const!("Name"), tr_const!("The name of the element in the structure"), TEXT, Section::Identity).fixed();
const GROUP: Prop = Prop::new("group", tr_const!("Group"), tr_const!("The group the element belongs to"), ValueType::GroupRef, Section::Identity).fixed().level(ADVANCED);
const VISIBLE: Prop = Prop::new(r::VISIBLE, tr_const!("Visible"), tr_const!("Whether the element is there"), ValueType::Bool, Section::Presence);
const POSITION: Prop = Prop::new(r::AT, tr_const!("Position (mm)"), tr_const!("From the zero point"), PLACE, Section::Geometry);
const COLOUR: Prop = Prop::new(r::COLOR, tr_const!("Colour"), tr_const!("The colour of the element"), ValueType::Colour, Section::Appearance);
const MODE: Prop = Prop::new(r::MODE, tr_const!("Repeat"), tr_const!("How the element follows the number of pieces"), ValueType::Choice(MODES), Section::Repeat).level(ADVANCED);
const HOW_OFTEN: Prop = Prop::new(r::REPEAT, tr_const!("How many times"), tr_const!("How many times, e.g. count: once per outlet, each moved by the step"), ValueType::Expression(Expect::Number), Section::Repeat).level(ADVANCED).expression(ADVANCED).unless(r::MODE, &["once"]);
const STEP: Prop = Prop::new(r::STEP, tr_const!("Step (mm)"), tr_const!("How far each copy is moved, per view"), PLACE, Section::Repeat).level(ADVANCED).expression(ADVANCED).unless(r::MODE, &["once"]);

const BODY: &[Prop] = &[
    NAME,
    Prop::new("shape", tr_const!("Shape"), tr_const!("Box, cylinder, extrusion or pyramid"), ValueType::Choice(SHAPES), Section::Identity).fixed(),
    GROUP,
    VISIBLE,
    Prop::new(r::JOIN, tr_const!("Combination"), tr_const!("Add the body, cut it away from the bodies below it, or keep the common part"), ValueType::Choice(JOINS), Section::Presence).level(ADVANCED),
    Prop::new(r::UNCUT, tr_const!("not cut away"), tr_const!("No body cuts this body, e.g. the insert in an opening"), ValueType::Bool, Section::Presence).level(ADVANCED).when(r::JOIN, &["union"]).kept(),
    Prop::new(r::SIZE, tr_const!("Size (mm)"), tr_const!("The size along x, y and z"), SIZE, Section::Geometry).expression(EXPERT).when("shape", &["box", "pyramid"]),
    Prop::new("radius", tr_const!("Radius"), tr_const!("The radius of the cylinder"), LENGTH, Section::Geometry).expression(EXPERT).when("shape", &["cylinder"]),
    Prop::new("length", tr_const!("Length"), tr_const!("The length of the cylinder along its axis"), LENGTH, Section::Geometry).expression(EXPERT).when("shape", &["cylinder"]),
    Prop::new("outline", tr_const!("Outline"), tr_const!("The cross-section of the profile"), ValueType::Outline, Section::Geometry).when("shape", &["extrusion"]),
    Prop::new("depth", tr_const!("Depth"), tr_const!("The length of the profile"), LENGTH, Section::Geometry).expression(EXPERT).when("shape", &["extrusion"]),
    POSITION.expression(EXPERT),
    // A number in Simple; a formula of the values (28*surface: in front of the housing of a
    // surface-mounted device) from Advanced, shown read only below it.
    Prop::new(r::RAISE, tr_const!("Moved out by"), tr_const!("A number of the values the body is moved out of the wall by, e.g. 28*surface: in front of the housing of a surface-mounted device"), ValueType::Number { unit: Unit::Mm, min: None, max: None, decimals: 1 }, Section::Geometry).expression(ADVANCED),
    Prop::new(r::AXIS, tr_const!("Axis"), tr_const!("The axis of the cylinder"), ValueType::Choice(AXES), Section::Geometry).when("shape", &["cylinder"]),
    COLOUR.unless(r::JOIN, &["difference", "intersection"]),
    MODE,
    HOW_OFTEN,
    STEP,
];

const DRAWN_PROPS: &[Prop] = &[
    NAME,
    Prop::new("shape", tr_const!("Shape"), tr_const!("Line, curve, rectangle, ellipse or text"), ValueType::Choice(DRAWN), Section::Identity).fixed(),
    GROUP,
    VISIBLE,
    Prop::new(r::SIZE, tr_const!("Size (mm)"), tr_const!("The size along x and y"), SIZE, Section::Geometry).expression(EXPERT).unless("shape", &["text"]),
    POSITION.expression(EXPERT),
    // Only a text keeps a rotation; another shape is turned by the command Rotate. A line and
    // a curve are drawn in the colour of the symbol.
    Prop::new("rotation", tr_const!("Rotation"), tr_const!("Turned round its position"), ValueType::Number { unit: Unit::Degree, min: None, max: None, decimals: 0 }, Section::Geometry).when("shape", &["text"]),
    COLOUR.unless("shape", &["line", "curve"]),
    Prop::new("line_width", tr_const!("Line width"), tr_const!("The width of the line"), ValueType::Number { unit: Unit::Mm, min: Some(0.0), max: Some(5.0), decimals: 2 }, Section::Appearance).unless("shape", &["text"]).standard("0"),
    Prop::new("line_style", tr_const!("Line type"), tr_const!("Solid, dashed, dotted or dash-dot"), ValueType::Choice(STYLES), Section::Appearance).unless("shape", &["text"]),
    Prop::new("fill", tr_const!("Fill"), tr_const!("Whether the shape is filled"), ValueType::Bool, Section::Appearance).when("shape", &["curve", "rect", "ellipse"]),
    // G12: the fill and the outline of their own (upstream `paint`), of a filled shape.
    Prop::new("fill_color", tr_const!("Fill colour"), tr_const!("The colour of the fill; empty: that of the outline"), ValueType::Colour, Section::Appearance).when("fill", &["true"]),
    Prop::new("stroked", tr_const!("Outline"), tr_const!("Whether the outline of a filled shape is drawn"), ValueType::Bool, Section::Appearance).when("fill", &["true"]),
    Prop::new(r::TEXT, tr_const!("Text"), tr_const!("The text; {count}, {n} and the names of the parameters are filled in"), ValueType::Text { placeholders: true }, Section::Appearance).when("shape", &["text"]),
    Prop::new("text_size", tr_const!("Text size"), tr_const!("The height of the letters"), ValueType::Number { unit: Unit::Point, min: Some(0.1), max: None, decimals: 1 }, Section::Appearance).when("shape", &["text"]),
    // G11: the width factor of the letters (upstream #1789).
    Prop::new("text_width", tr_const!("Width factor"), tr_const!("The width of the letters against their usual width: below 1 narrower, above 1 wider"), ValueType::Number { unit: Unit::None, min: Some(0.1), max: Some(10.0), decimals: 2 }, Section::Appearance).when("shape", &["text"]).standard("1"),
    Prop::new("align", tr_const!("Alignment"), tr_const!("Left, centred or right of the position"), ValueType::Choice(ACROSS), Section::Appearance).when("shape", &["text"]),
    Prop::new("valign", tr_const!("Vertical alignment"), tr_const!("Above, at or below the position"), ValueType::Choice(DOWN), Section::Appearance).when("shape", &["text"]),
    MODE,
    HOW_OFTEN,
    STEP,
];

const CONNECTION: &[Prop] = &[
    Prop::new(r::LABEL, tr_const!("Label"), tr_const!("The name of the connection (L, N, PE, 1 …); {n} is the number of the piece"), ValueType::Text { placeholders: true }, Section::Identity),
    // No group: a connection point lies in no stack (B7.1), a group is a block of one (B7.2).
    VISIBLE,
    POSITION.expression(EXPERT),
    Prop { value: ValueType::Choice(POINT_MODES), ..MODE },
    HOW_OFTEN,
    STEP,
    Prop::new(r::POTENTIAL, tr_const!("Potential"), tr_const!("The potential of the connection"), ValueType::Choice(POTENTIALS), Section::Electrical),
    Prop::new(r::DIRECTION, tr_const!("Direction"), tr_const!("Whether the connection is an input, an output or passes through"), ValueType::Choice(DIRECTIONS), Section::Electrical),
    Prop::new(r::VOLTAGE, tr_const!("Voltage (V)"), tr_const!("The rated voltage"), ValueType::Number { unit: Unit::Volt, min: Some(0.0), max: None, decimals: 0 }, Section::Electrical).when(r::POTENTIAL, LIVE),
    Prop::new(r::SECTION, tr_const!("Cross-section (mm²)"), tr_const!("The cross-section of the conductor"), ValueType::Number { unit: Unit::SquareMm, min: Some(0.0), max: None, decimals: 2 }, Section::Electrical).unless(r::POTENTIAL, &["data"]),
    Prop::new(r::TERMINALS, tr_const!("Terminals"), tr_const!("How many conductors the terminal takes"), ValueType::Integer { min: Some(1), max: None }, Section::Electrical).unless(r::POTENTIAL, &["data"]),
];

const LINE_STUB: &[Prop] = &[
    Prop::new("connections", tr_const!("Connection points of the family"), tr_const!("The connections of the family the line of the plan stands for"), TEXT, Section::Identity),
    VISIBLE,
    POSITION.expression(EXPERT),
];

const ZERO: &[Prop] = &[POSITION.expression(EXPERT)];

const GROUP_PROPS: &[Prop] = &[NAME, VISIBLE, MODE, HOW_OFTEN, STEP];

const LEVELS: &[Level] = &[
    Level { key: "basic", rank: BASIC, title: tr_const!("Basic"), contexts: &[Context::Always] },
    Level { key: "advanced", rank: ADVANCED, title: tr_const!("Advanced"), contexts: &[Context::Always, Context::Layer] },
    Level { key: "expert", rank: EXPERT, title: tr_const!("Expert"), contexts: &[Context::Always, Context::Layer, Context::Rule] },
];

// B1.13: the plan symbol has the line stub instead of connections; the place on the wall is
// its zero point.
const PLAN: &[ElementKind] = &[ElementKind::Drawn, ElementKind::LineStub, ElementKind::Zero, ElementKind::Group];
const FLAT: &[ElementKind] = &[ElementKind::Drawn, ElementKind::Connection, ElementKind::Zero, ElementKind::Group];
const SPATIAL: &[ElementKind] = &[ElementKind::Body, ElementKind::Connection, ElementKind::Zero, ElementKind::Group];

const VIEWS: &[View] = &[
    View { key: "plan", title: tr_const!("Installation plan symbol"), axes: 2, kinds: PLAN, grid: Grid::Mm },
    View { key: "schematic", title: tr_const!("Schematic symbol"), axes: 2, kinds: FLAT, grid: Grid::Mm },
    View { key: "model", title: tr_const!("3D model"), axes: 3, kinds: SPATIAL, grid: Grid::Mm },
];

/// An exception to a rule (S8 of the unification): which property of which kind of element,
/// the rule it does not keep yet and why. A test counts them; the list may only get shorter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exception {
    pub kind: ElementKind,
    pub key: &'static str,
    pub rule: &'static str,
    pub why: &'static str,
}

/// The exceptions (S8). Each one is open work, kept in `ALTCODE.md` of the pull request.
pub const EXCEPTIONS: &[Exception] = &[
    Exception { kind: ElementKind::Drawn, key: "name", rule: "B3", why: "a drawn element has a key for its rules (`UserSymbol::ids`), no name of its own yet" },
    Exception { kind: ElementKind::Drawn, key: "shape", rule: "B3", why: "read through the values; another shape is made by a command (Convert to curve), not by a value" },
    Exception { kind: ElementKind::Drawn, key: "group", rule: "B3, B7.2", why: "a group of a drawing is a layer of the user; the element moves into it (`layers::move_element`), its place changes" },
    Exception { kind: ElementKind::Drawn, key: r::MODE, rule: "B3, B6", why: "in a drawing the layer repeats, not the element (`SymbolLayer::repeat`)" },
    Exception { kind: ElementKind::Drawn, key: r::REPEAT, rule: "B3, B6", why: "in a drawing the layer repeats, not the element (`SymbolLayer::repeat`)" },
    Exception { kind: ElementKind::Drawn, key: r::STEP, rule: "B3, B6", why: "in a drawing the layer repeats, not the element (`SymbolLayer::steps`)" },
];

/// Whether property `key` of kind `kind` is an exception of the list (S8).
pub fn excepted(kind: ElementKind, key: &str) -> bool {
    EXCEPTIONS.iter().any(|e| e.kind == kind && e.key == key)
}

/// The tables of the description: properties per kind of element, levels and views. Handed
/// to whoever draws them (part B of the concept, appendix B).
#[derive(Clone, Debug)]
pub struct Schema {
    pub kinds: Vec<(ElementKind, Vec<Prop>)>,
    pub levels: Vec<Level>,
    pub views: Vec<View>,
}

impl Default for Schema {
    fn default() -> Schema {
        Schema::builtin()
    }
}

impl Schema {
    /// The tables of the program.
    pub fn builtin() -> Schema {
        let kinds = [(ElementKind::Body, BODY), (ElementKind::Drawn, DRAWN_PROPS), (ElementKind::Connection, CONNECTION), (ElementKind::LineStub, LINE_STUB), (ElementKind::Zero, ZERO), (ElementKind::Group, GROUP_PROPS)];
        Schema { kinds: kinds.into_iter().map(|(k, p)| (k, p.to_vec())).collect(), levels: LEVELS.to_vec(), views: VIEWS.to_vec() }
    }

    /// The full list of the properties of kind `kind`, in their order.
    pub fn props(&self, kind: ElementKind) -> &[Prop] {
        self.kinds.iter().find(|(k, _)| *k == kind).map_or(&[], |(_, p)| p)
    }

    /// The property `key` of kind `kind`.
    pub fn prop(&self, kind: ElementKind, key: &str) -> Option<&Prop> {
        self.props(kind).iter().find(|p| p.key == key)
    }

    pub fn level(&self, key: &str) -> Option<&Level> {
        self.levels.iter().find(|l| l.key == key)
    }

    pub fn view(&self, key: &str) -> Option<&View> {
        self.views.iter().find(|v| v.key == key)
    }

    /// The properties of kind `kind` shown at level `level` in view `view` (a subsequence of
    /// the full list, B1.2); none where the view has no such elements.
    pub fn shown(&self, kind: ElementKind, level: &Level, view: &View) -> Vec<&Prop> {
        if !view.kinds.contains(&kind) {
            return Vec::new();
        }
        self.props(kind).iter().filter(|p| p.from_level <= level.rank && (p.views.is_empty() || p.views.contains(&view.key))).collect()
    }

    /// [`Schema::shown`] for an element whose properties have the values `value` gives
    /// (B1.3: a property that depends on another shows only for its values; one kept for older
/// data only where it is set).
    pub fn shown_for<'a>(&'a self, kind: ElementKind, level: &Level, view: &View, value: &dyn Fn(&str) -> String) -> Vec<&'a Prop> {
        self.shown_ruled(kind, level, view, value, &|_| false)
    }

    /// [`Schema::shown_for`] where `ruled` says which properties a rule sets: a property kept
    /// for older data shows where its base value or a rule sets it.
    pub fn shown_ruled<'a>(&'a self, kind: ElementKind, level: &Level, view: &View, value: &dyn Fn(&str) -> String, ruled: &dyn Fn(&str) -> bool) -> Vec<&'a Prop> {
        self.shown(kind, level, view).into_iter().filter(|p| p.depends.is_none_or(|d| d.holds(&value(d.key))) && (!p.kept || is_set(&value(p.key)) || ruled(p.key))).collect()
    }

    /// The number of axes of a vector property in view `view` (B2.4).
    pub fn axes(&self, view: &View) -> &'static [&'static str] {
        if view.axes == 2 { &["x", "y"] } else { &["x", "y", "z"] }
    }
}

#[cfg(test)]
mod tests;
