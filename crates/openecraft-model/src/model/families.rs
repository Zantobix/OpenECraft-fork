//! Data of `crate::families` that the project file holds (see `docs/architecture.md`).

use serde::{Deserialize, Serialize};

/// A family of devices: the variants of one thing (a socket outlet with one, two, three
/// or four outlets; a CEE socket outlet of 16 or 32 A) and the options they can be
/// fitted with (a hinged lid, a USB charger). A family may name a base family whose
/// variants, options and suggested texts it takes over, like a class its base class.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DeviceFamily {
    pub key: String,
    /// English name of a built-in family, the name of a project one.
    pub name: String,
    /// Key of the base family; empty: none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub parent: String,
    /// The forms of the device: exactly one is chosen.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<Variant>,
    /// What a device can be fitted with: any of them, or none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<FamilyOption>,
    /// Named combinations of a variant and options (an outdoor socket outlet: surface-
    /// mounted, with a hinged lid, IP55), offered for placing like a family of their own.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<Preset>,
    /// Parts of a variant with options that are a part of their own (a socket outlet
    /// with a USB charger built in).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub combinations: Vec<Combination>,
    /// Suggested texts shown at a device of the family (what is connected to it).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<String>,
    /// User symbol holding the schematic drawing of the family: the common graphics and
    /// a layer per variant and option (`symbols::layers`); empty = the base family's.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub schematic: String,
    /// User symbol holding the installation plan drawing of the family, likewise.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub plan: String,
    /// Values of properties (keys of the property definitions) every device of the
    /// family has unless a variant, an option or the device sets its own.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub values: std::collections::BTreeMap<String, String>,
    /// Pattern of the order number of a product of the family: text with places filled
    /// in for the variant and the options (`families::product_number`), e.g.
    /// `0188{variant:1=03,2=10}{usb?=U}`; a part of that number is the product of the
    /// combination. Empty: none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pattern: String,
    /// Product series of manufacturers, each with its own order number pattern; a project
    /// chooses one (`Library::series`) and its devices get the parts of that series.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub series: Vec<ProductSeries>,
    /// The number of the device as a parameter (the outlets of a socket outlet: one to
    /// `max`): its variants are the numbers (keys `1`, `2`, …), each with its part;
    /// `None`: the variants are a choice of their own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<Count>,
    /// Groups of options (choices) of which one is always chosen: a device without one of
    /// them has the first (mounted flush unless surface-mounted). The others may have
    /// none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub required: Vec<String>,
    /// Groups of options that are only a folder of the layers (R31.4): their options do
    /// not exclude each other, each is yes or no.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub together: Vec<String>,
    /// The 3D model of its devices as data (R31.2): bodies placed from the mounting
    /// reference, each with a condition on the parameters, repeated or growing with the
    /// number (`openecraft_parts::bodies`). `None`: those of the base family; an empty
    /// list: none (review R39.13: a family whose bodies were all deleted has none, it does
    /// not take those of its base again).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bodies: Option<Vec<openecraft_parts::bodies::Body>>,
    /// Without a list of its own: what it changes of the bodies of its base family, body
    /// by body (concept v2 3.6): a body of the same id or name replaces that body, one
    /// `hidden` takes it away, the others are added.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub body_overrides: Vec<openecraft_parts::bodies::Body>,
    /// The connections of its devices (reviews R39.1, R39.20): one list of names (L, N, PE)
    /// for the schematic symbol and the 3D model; the connection points of the schematic
    /// symbol carry these names, the 3D model has a point for each here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub connections: Vec<Connection>,
    /// Values the conditions of its bodies see beside the parameters (`pin` = 1: the
    /// earth pin of type E).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub constants: std::collections::BTreeMap<String, f32>,
    /// Of the project's own version of a built-in family: the mark of the built-in
    /// family it was made from (`families::mark`); another mark than the built-in one's
    /// now means the built-in family changed since. Empty: made before marks were kept.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub origin: String,
    /// The value a device has of a choice (a group of options, by its name) when it chose
    /// none (R33.11): of a group always chosen the value shown as its default (else its
    /// first), of another one a value a new device starts with (else none).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub defaults: std::collections::BTreeMap<String, String>,
    /// What its devices are mounted on (R33.16, `families::Mounting`): `wall`, `ceiling`,
    /// `floor`, `ground`, `rail`, `plate`, several separated by commas where a device may be
    /// mounted on either (review R39.21: a luminaire for the wall and the ceiling, the
    /// first the one it is drawn on); empty: as the base family.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mounting: String,
    /// The zero point of the 3D model (R33.3): the point of the bodies that sits at the
    /// mounting reference (the face of the wall over a flush box), mm; the bodies are
    /// drawn from it.
    #[serde(default, skip_serializing_if = "is_zero3")]
    pub zero: [f32; 3],
    /// Zero points of its own for values (concept v2 0.7, review R43.7: surface-mounted
    /// another than flush), the first whose condition holds; else `zero`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zero_at: Vec<ZeroAt>,
    /// Rules on the zero point (review R50.13, level Expert): `at`, the most exact that
    /// holds wins over `zero_at` and `zero`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zero_rules: Vec<openecraft_parts::rules::Rule>,
    /// Groups of bodies of the 3D model (concept v2 0.8, review R43.13): a condition put on
    /// the group holds for every body of it (`Body::group`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<BodyGroup>,
    /// The level the symbol editor shows it at (review R48.5, M23): `basic`, `advanced`,
    /// `expert`; empty: as far as it needs.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub level: String,
    #[serde(skip)]
    pub builtin: bool,
}

/// A connection of the devices of a family (reviews R39.1, R39.20): its name, as the
/// connection point of the schematic symbol is named, and its point on the 3D model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Connection {
    pub name: String,
    /// Its point on the 3D model from the mounting reference (mm, as the bodies); `None`:
    /// not placed in 3D.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[f32; 3]>,
    /// When it is there, as the condition of a body (`usb`); empty: always.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<String>,
    /// Its potential or conductor (concept v2 0.6, review R43.1): `L`, `L1`, `L2`, `L3`,
    /// `N`, `PE`, `control`, `data`; empty: not set (a family building on another takes
    /// that of the connection of the same name there).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub potential: String,
    /// Its direction: `in`, `out`, `through`; empty: not set (inherited, see `potential`).
    /// A device on a mounting rail has its inputs at the top, its outputs at the bottom.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub direction: String,
    /// Its rated voltage (V); `None`: not set (inherited).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voltage: Option<f32>,
    /// The largest cross-section it takes (mm²); `None`: not set (inherited).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<f32>,
    /// How many conductors its terminal takes (Mock 47); `None`: not set (inherited).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminals: Option<u32>,
    /// Its point on the 3D model while a value holds (review R46.6: changed "with IP55" as
    /// any field); the first that holds wins, else `at`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub moved: Vec<PointAt>,
    /// Once for each piece of the device (review R48.9), each the width of a piece further
    /// to the right; its name with `{n}` for the number of the piece (`L{n}`: L1, L2 …),
    /// else the number put after it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub per_piece: bool,
    /// How far each further piece of it lies along x, y, z (review R51.12, as the step of
    /// a body); `None`: the width of one piece of the device to the right.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<[f32; 3]>,
    /// How far each further piece of it lies in the schematic and the other drawings, x
    /// and y in mm (review R52.4); `None`: the step of the layer it is drawn on (the width
    /// of the drawing).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step_2d: Option<[f32; 2]>,
    /// Rules on its settings (review R48, level Expert): `visible`, `label`, `at`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<openecraft_parts::rules::Rule>,
}

/// A point of a connection for some values (review R46.6).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PointAt {
    /// The condition, as a body's (`ip55`).
    pub when: Vec<String>,
    pub at: [f32; 3],
}

/// A zero point of a family for some values (concept v2 0.7).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ZeroAt {
    /// The condition, as a body's (`surface`).
    pub when: Vec<String>,
    pub zero: [f32; 3],
}

/// A group of bodies of a family (concept v2 0.8): its name, the condition that holds for
/// all its bodies and the group it lies in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct BodyGroup {
    pub key: String,
    pub name: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<String>,
    /// The group it lies in; empty: none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub parent: String,
    /// Rules on its settings (review R48, F-R48.10): `visible` for all its bodies.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<openecraft_parts::rules::Rule>,
}

fn is_zero3(v: &[f32; 3]) -> bool {
    *v == [0.0; 3]
}

/// The number parameter of a family (ADR 0017: a number from 1 to a maximum set in
/// the family's settings; it replaces single, double, triple … as variants).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Count {
    /// Its name (English for a built-in family), e.g. `Number of outlets`.
    pub name: String,
    /// The largest number a device can have; 0: as many as the family has variants.
    pub max: u32,
    /// The smallest number (0: 1).
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub min: u32,
    /// The number of a new device (0: the smallest).
    #[serde(skip_serializing_if = "is_zero_u32")]
    pub default: u32,
    /// Symbol on installation plans of every number (the variants are made from the
    /// number, R33.2); empty: none, or the drawing of the family.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub plan_symbol: String,
    /// Symbol in the schematic of every number; empty: none, or the drawing of the family.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub schematic_symbol: String,
    /// Part of a number when the family's order number pattern names none: text with
    /// `{count}` for the number; empty: none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub part: String,
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

/// A product series of a family (a manufacturer's range): the order number of each
/// combination of variant and options follows its pattern, as `DeviceFamily::pattern`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ProductSeries {
    pub key: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub manufacturer: String,
    pub pattern: String,
}

/// A variant: the part it is (with its 3D model, its functions and so its schematic
/// symbol, its plan symbol), or other symbols named here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Variant {
    pub key: String,
    pub name: String,
    /// Part number.
    pub part: String,
    /// Symbol on installation plans; empty: the one of the part.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub plan_symbol: String,
    /// Symbol in the schematic; empty: the one of the part's function.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub schematic_symbol: String,
    /// Values of properties of the variant: over those of the family.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub values: std::collections::BTreeMap<String, String>,
}

/// An option a device of the family can be fitted with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FamilyOption {
    pub key: String,
    pub name: String,
    /// Short text the option adds beside the symbol on installation plans (e.g. `IP44`);
    /// empty: none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mark: String,
    /// Part added to the device for the option (an accessory); empty: none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub accessory: String,
    /// Variants it fits (keys); empty: all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<String>,
    /// The option changes the drawing of the variant (its layer replaces the variant's
    /// own one) instead of adding to it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub change: bool,
    /// Values of properties the option brings: over those of the variant.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub values: std::collections::BTreeMap<String, String>,
    /// Options of one group exclude each other (the colours of a switch range); empty:
    /// none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// The key of the parameter its group is (B4.7): made once, the same in every language,
    /// kept when the group is renamed; empty: made from the name of the group (the built-in
    /// families, named in English).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub parameter: String,
}

/// A named combination of a variant and options of a family: what is placed from it is a
/// device of the family with these, changed afterwards like any other.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Preset {
    pub key: String,
    pub name: String,
    /// Key of the variant; empty: the one chosen (the first).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub variant: String,
    pub options: Vec<String>,
}

/// A variant with options that is a part of its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Combination {
    pub variant: String,
    pub options: Vec<String>,
    pub part: String,
}

/// What was chosen for a device placed in a room: its family, the values of its parameters
/// (the part they come to is the item's part) and the text shown at its symbol.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FamilyChoice {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub family: String,
    /// The value of each parameter the device set, by the key of the parameter
    /// (building block B26): `type` or `count` for the variant or number,
    /// the key of a choice with the key of its value, the key of a yes / no with `yes`.
    /// A parameter not named has its default.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub values: std::collections::BTreeMap<String, String>,
    /// The forms of the test versions before the values: read once by the reader of older
    /// forms when the project is opened; written again only while they were not read (a
    /// project handed on without being opened keeps its choices).
    #[serde(rename = "variant", skip_serializing_if = "String::is_empty")]
    pub old_variant: String,
    #[serde(rename = "options", skip_serializing_if = "Vec::is_empty")]
    pub old_options: Vec<String>,
    /// Text shown at the symbol (e.g. what is connected: cooker, washing machine).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Product series of the device (key), over the one the project chose for the
    /// family; empty: the project's.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub series: String,
}

/// The key of the parameter that took the place of the variants of a family.
const TYPE_KEY: &str = "type";
/// The key of the number of a family.
const COUNT_KEY: &str = "count";
/// The value of a yes / no that is on, and that is off.
const YES_VALUE: &str = "yes";
const NO_VALUE: &str = "no";

impl FamilyChoice {
    pub fn is_empty(&self) -> bool {
        self.family.is_empty() && self.values.is_empty() && self.old_variant.is_empty() && self.old_options.is_empty() && self.text.is_empty() && self.series.is_empty()
    }

    /// The variant (or number) chosen; empty: the first (the default). (A choice of an older
    /// form not read yet: its variant and options as they were.)
    pub fn variant(&self) -> &str {
        if self.values.is_empty() {
            return &self.old_variant;
        }
        self.values.get(TYPE_KEY).or_else(|| self.values.get(COUNT_KEY)).map_or("", String::as_str)
    }

    /// The options chosen, as the keys of the options: the yes / no that are on and the
    /// values of the choices (sorted by the key of their parameter).
    pub fn options(&self) -> Vec<String> {
        if self.values.is_empty() {
            return self.old_options.clone();
        }
        self.values
            .iter()
            .filter(|(k, _)| *k != TYPE_KEY && *k != COUNT_KEY)
            .filter_map(|(k, v)| match v.as_str() {
                YES_VALUE => Some(k.clone()),
                NO_VALUE | "" => None,
                _ => Some(v.clone()),
            })
            .collect()
    }

    /// Whether option `key` is chosen.
    pub fn has(&self, key: &str) -> bool {
        if self.values.is_empty() {
            return self.old_options.iter().any(|o| o == key);
        }
        self.values.iter().any(|(k, v)| (k == key && v == YES_VALUE) || (v == key && k != TYPE_KEY && k != COUNT_KEY))
    }
}
