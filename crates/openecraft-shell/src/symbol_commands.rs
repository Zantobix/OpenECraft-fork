//! The commands on the elements of the symbol editor (building blocks B8 and B12 of the
//! family editor): one table for the context menus, the keys and the list of the keys, the
//! same in 2D and in 3D. A command 3D does not offer yet stands at the same place there,
//! greyed, with the reason. No UI code: the symbol editor draws the menus from it and runs
//! the commands on what is chosen.

use egui::{InputState, Key, KeyboardShortcut, Modifiers};
use openecraft_i18n::tr_const;
use openecraft_ui::icons::Icon;

/// A tool of the 2D drawing area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SymTool {
    #[default]
    Select,
    Direct,
    Line,
    Rect,
    Ellipse,
    Arc,
    /// G9 (upstream): both ends of the diameter, then the side.
    HalfCircle,
    Polyline,
    Text,
    /// G10 (upstream #1385/#1417, Shift+T): the texts with frames, to place, turn and format them.
    TextMode,
    Pin,
    TagField,
    LabelField,
    AttributeBlock,
    PartPicture,
}

impl SymTool {
    /// A large button in the ribbon (the fields and the attribute block are small ones).
    pub fn large(self) -> bool {
        !matches!(self, SymTool::TagField | SymTool::LabelField | SymTool::AttributeBlock | SymTool::TextMode)
    }

    /// The icon of the tool in the ribbon.
    pub fn icon(self) -> Icon {
        match self {
            SymTool::Select => Icon::Select,
            SymTool::Direct => Icon::Move,
            SymTool::Line => Icon::Line,
            SymTool::Rect => Icon::Rect,
            SymTool::Ellipse => Icon::Ellipse,
            SymTool::Arc => Icon::Arc,
            SymTool::HalfCircle => Icon::HalfCircle,
            SymTool::TextMode => Icon::TextMode,
            SymTool::Polyline => Icon::Polyline,
            SymTool::Text => Icon::Text,
            SymTool::Pin => Icon::Pins,
            SymTool::TagField => Icon::SpecialText,
            SymTool::LabelField => Icon::PathText,
            SymTool::AttributeBlock => Icon::Table,
            SymTool::PartPicture => Icon::Image,
        }
    }

    /// The key that picks the tool in 2D, as in drawing programs ([`TOOL_KEYS`]).
    pub fn key(self) -> Option<&'static str> {
        tool_key(KeyTool::Draw(self), false)
    }

    pub const ALL: [(SymTool, &'static str, &'static str); 15] = [
        (SymTool::Select, tr_const!("⬉ Select"), tr_const!("Select whole elements and drag them; around the selection a frame: its grips stretch it (Shift: evenly, Alt: from the middle), its round handle turns it. Ctrl + click adds to the selection, dragging on an empty place draws a frame; Del deletes, Ctrl + C / X / V / D / A copy, cut, paste, duplicate, select all; right click: menu")),
        (SymTool::Direct, tr_const!("Direct selection"), tr_const!("Click an element to show its points: drag a point, or a round handle of a curve to bend it (Alt: the handle alone, without its opposite one)")),
        (SymTool::Line, tr_const!("— Line"), tr_const!("Click start and end point")),
        (SymTool::Rect, tr_const!("☐ Rect"), tr_const!("Drag a frame or click two corners; Shift: a square, Alt: from the middle")),
        (SymTool::Ellipse, tr_const!("Ellipse"), tr_const!("Drag a frame or click two corners; Shift: a circle, Alt: from the middle")),
        (SymTool::Arc, tr_const!("Arc"), tr_const!("Click start and end point, then a point the arc passes through")),
        (SymTool::HalfCircle, tr_const!("Semicircle"), tr_const!("Click both ends of the diameter, then the side of the semicircle")),
        (SymTool::Polyline, tr_const!("Free curve"), tr_const!("Click for a corner, click and drag for a round point with handles; double click, Enter or right click ends it, a click on the first point closes it. With Direct selection the points and handles are dragged")),
        (SymTool::Text, tr_const!("T Text"), tr_const!("Click to place a text; it is written in its properties (double click on a text: change it)")),
        (SymTool::Pin, tr_const!("• Connection point"), tr_const!("Click on the 4 mm grid")),
        (SymTool::TextMode, tr_const!("Text mode"), tr_const!("Shows the texts of the symbol to place, turn and format them (Shift+T); Esc ends")),
        (SymTool::TagField, tr_const!("Tag field"), tr_const!("Position of the device tag (instead of the tag block)")),
        (SymTool::LabelField, tr_const!("Label field"), tr_const!("Position of the label (terminal number, address …)")),
        (SymTool::AttributeBlock, tr_const!("Attribute block"), tr_const!("Click to place an attribute block with flowing property rows")),
        (SymTool::PartPicture, tr_const!("Part picture"), tr_const!("Click two corners of the area the picture of the device's part fills")),
    ];
}

/// What a key of [`TOOL_KEYS`] picks: a tool of the drawing, the tool Move of the 3D view, the
/// zero point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyTool {
    Draw(SymTool),
    Move,
    Zero,
}

/// A key of a tool: the tool, the key and its name, and the views it works in (2D, 3D).
#[derive(Clone, Copy, Debug)]
pub struct ToolKey {
    pub tool: KeyTool,
    pub key: Key,
    pub name: &'static str,
    pub in_2d: bool,
    pub in_3d: bool,
}

const fn tk(tool: KeyTool, key: Key, name: &'static str, (in_2d, in_3d): (bool, bool)) -> ToolKey {
    ToolKey { tool, key, name, in_2d, in_3d }
}

/// The keys of the tools, as in drawing programs (B13: in the table with the commands, the
/// same in 2D and 3D, not asked by hand in each view). V or Esc go back to choosing in 3D, M
/// takes the tool Move there (in 2D the rectangle), O picks the zero point in both.
pub const TOOL_KEYS: [ToolKey; 10] = [
    tk(KeyTool::Draw(SymTool::Select), Key::V, "V", (true, true)),
    tk(KeyTool::Draw(SymTool::Select), Key::Escape, "Esc", (false, true)),
    tk(KeyTool::Draw(SymTool::Direct), Key::A, "A", (true, false)),
    tk(KeyTool::Draw(SymTool::Polyline), Key::P, "P", (true, false)),
    tk(KeyTool::Draw(SymTool::Text), Key::T, "T", (true, false)),
    tk(KeyTool::Draw(SymTool::Rect), Key::M, "M", (true, false)),
    tk(KeyTool::Draw(SymTool::Ellipse), Key::L, "L", (true, false)),
    tk(KeyTool::Draw(SymTool::Line), Key::Backslash, "\\", (true, false)),
    tk(KeyTool::Move, Key::M, "M", (false, true)),
    tk(KeyTool::Zero, Key::O, "O", (true, true)),
];

/// Keys that are no command and pick no tool: the keys (modifiers named in `name`), what they
/// do and the views they work in.
#[derive(Clone, Copy, Debug)]
pub struct OtherKey {
    pub keys: &'static [Key],
    /// The keys as they are named on the keyboard (translated where shown).
    pub name: &'static str,
    pub what: &'static str,
    pub in_2d: bool,
    pub in_3d: bool,
}

const fn ok(keys: &'static [Key], name: &'static str, what: &'static str, (in_2d, in_3d): (bool, bool)) -> OtherKey {
    OtherKey { keys, name, what, in_2d, in_3d }
}

/// The keys of the editor beside the commands and the tools (review R56.10: the help lists them
/// all from the tables; a test of the editor checks that every key it reads is in one).
pub const OTHER_KEYS: [OtherKey; 8] = [
    ok(&[Key::Z], tr_const!("Ctrl+Z"), tr_const!("Undo"), (true, true)),
    ok(&[Key::Y, Key::Z], tr_const!("Ctrl+Y / Ctrl+Shift+Z"), tr_const!("Redo"), (true, true)),
    ok(&[Key::A], tr_const!("Ctrl+Shift+A"), tr_const!("Choose nothing"), (true, true)),
    ok(&[Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown], tr_const!("Arrow keys"), tr_const!("Move what is chosen by one step (Shift: ten steps)"), (true, true)),
    ok(&[Key::Delete], tr_const!("Del"), tr_const!("Delete what is chosen; on macOS Backspace too"), (true, true)),
    ok(&[Key::Backspace], tr_const!("Backspace"), tr_const!("Take the last point of the curve drawn back"), (true, false)),
    ok(&[Key::T], tr_const!("Shift+T"), tr_const!("Text mode on or off"), (true, false)),
    ok(&[Key::Enter, Key::Escape], tr_const!("Enter / Esc"), tr_const!("End the curve drawn; Esc also breaks off what is drawn or renamed"), (true, false)),
];

/// The name of the key of `tool` in the 2D (`three_d` false) or the 3D view.
pub fn tool_key(tool: KeyTool, three_d: bool) -> Option<&'static str> {
    TOOL_KEYS.iter().find(|k| k.tool == tool && if three_d { k.in_3d } else { k.in_2d }).map(|k| k.name)
}

/// The tool whose key was pressed without a modifier in `events`, in the 2D or the 3D view.
pub fn tool_pressed(events: &[egui::Event], three_d: bool) -> Option<KeyTool> {
    let down = |key: Key| events.iter().any(|e| matches!(e, egui::Event::Key { key: k, pressed: true, repeat: false, modifiers, .. } if *k == key && modifiers.is_none()));
    TOOL_KEYS.iter().find(|k| (if three_d { k.in_3d } else { k.in_2d }) && down(k.key)).map(|k| k.tool)
}

/// A command on the elements chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ElementCmd {
    Duplicate,
    Delete,
    Turn,
    Mirror,
    /// One place up in the stack: drawn over (2D), later in the order of cutting (3D).
    Up,
    Down,
    /// To the top of the stack: drawn over everything (2D), last in the order of cutting (3D).
    Front,
    Back,
    Copy,
    Cut,
    Paste,
    SelectAll,
    /// Lines, polylines and circles become curves with points and handles (2D).
    ToCurve,
}

/// What a command needs to be offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    /// Something chosen.
    Chosen,
    /// Something copied.
    Copied,
    /// Nothing.
    Nothing,
}

/// A command of the table: its key in the files and the command line, its title, tip, icon and
/// key, whether it stands in the first block of the menu of an element (what is done with
/// it), what it needs, and the reason why a view does not offer it (`None`: offered there).
#[derive(Clone, Copy, Debug)]
pub struct Def {
    pub cmd: ElementCmd,
    pub id: &'static str,
    pub title: &'static str,
    pub tip: &'static str,
    pub icon: Icon,
    pub key: Option<KeyboardShortcut>,
    pub on_element: bool,
    pub needs: Needs,
    pub not_in_2d: Option<&'static str>,
    pub not_in_3d: Option<&'static str>,
}

const fn d(cmd: ElementCmd, id: &'static str, title: &'static str, tip: &'static str, icon: Icon) -> Def {
    Def { cmd, id, title, tip, icon, key: None, on_element: false, needs: Needs::Chosen, not_in_2d: None, not_in_3d: None }
}

impl Def {
    const fn key(self, modifiers: Modifiers, key: Key) -> Def {
        Def { key: Some(KeyboardShortcut::new(modifiers, key)), ..self }
    }
    const fn on_element(self) -> Def {
        Def { on_element: true, ..self }
    }
    const fn needs(self, needs: Needs) -> Def {
        Def { needs, ..self }
    }
    const fn not_in_3d(self, why: &'static str) -> Def {
        Def { not_in_3d: Some(why), ..self }
    }

    /// Why view `three_d` does not offer it; `None` where it does.
    pub fn missing(&self, three_d: bool) -> Option<&'static str> {
        if three_d { self.not_in_3d } else { self.not_in_2d }
    }
}

/// The commands in the order of the menus: what is done with an element first (B12: as the
/// menu of an element shows them), then the clipboard and the selection.
pub const COMMANDS: [Def; 13] = [
    d(ElementCmd::Duplicate, "duplicate", tr_const!("Duplicate"), tr_const!("A copy of what is chosen beside it"), Icon::Copy).key(Modifiers::COMMAND, Key::D).on_element(),
    d(ElementCmd::Delete, "delete", tr_const!("Delete"), tr_const!("Deletes what is chosen"), Icon::Delete).key(Modifiers::NONE, Key::Delete).on_element(),
    d(ElementCmd::Turn, "rotate", tr_const!("Rotate"), tr_const!("A quarter turn of what is chosen"), Icon::Rotate).on_element(),
    d(ElementCmd::Mirror, "mirror", tr_const!("Mirror"), tr_const!("Mirrors what is chosen from left to right"), Icon::Mirror).on_element(),
    d(ElementCmd::Up, "move_up", tr_const!("Move up"), tr_const!("One place up: in 2D drawn over the others, in 3D after the next body"), Icon::ChevronUp).key(Modifiers::COMMAND, Key::CloseBracket).on_element(),
    d(ElementCmd::Down, "move_down", tr_const!("Move down"), tr_const!("One place down: in 2D drawn under the others, in 3D before the body before it"), Icon::ChevronDown).key(Modifiers::COMMAND, Key::OpenBracket).on_element(),
    d(ElementCmd::Front, "bring_to_front", tr_const!("Bring to front"), tr_const!("To the top of the stack: in 2D drawn over everything, in 3D last in the order of cutting"), Icon::ToFront).key(Modifiers::COMMAND, Key::Home).on_element(),
    d(ElementCmd::Back, "send_to_back", tr_const!("Send to back"), tr_const!("To the bottom of the stack: in 2D drawn under everything, in 3D first in the order of cutting"), Icon::ToBack).key(Modifiers::COMMAND, Key::End).on_element(),
    d(ElementCmd::Copy, "copy", tr_const!("Copy"), tr_const!("Copies what is chosen, also into another drawing or family"), Icon::Copy).key(Modifiers::COMMAND, Key::C),
    d(ElementCmd::Cut, "cut", tr_const!("Cut"), tr_const!("Copies what is chosen and deletes it"), Icon::Cut).key(Modifiers::COMMAND, Key::X),
    d(ElementCmd::Paste, "paste", tr_const!("Paste"), tr_const!("Puts what was copied in: at its place in another drawing, moved on where it would lie on itself"), Icon::Paste).key(Modifiers::COMMAND, Key::V).needs(Needs::Copied),
    d(ElementCmd::SelectAll, "select_all", tr_const!("Select all"), tr_const!("Chooses every element of the drawing or every body of the model"), Icon::SelectAll).key(Modifiers::COMMAND, Key::A).needs(Needs::Nothing),
    d(ElementCmd::ToCurve, "to_curve", tr_const!("Convert to curve"), tr_const!("Lines, polylines and circles become curves with points and handles"), Icon::Spline).not_in_3d(tr_const!("Bodies have no curves")),
];

/// Where an element belongs (review R48.14): one command on three ways – dragged into a
/// section, its menu, its property – with one title and tip in 2D and 3D. Advanced moves it to
/// the base form or a layer of a value; Expert sets when it is visible, a rule.
pub fn belonging(expert: bool) -> (&'static str, &'static str) {
    if expert {
        (tr_const!("Visible when"), tr_const!("When the element is there: always, or with a value of a parameter (a rule on Visible)"))
    } else {
        (tr_const!("Belongs to"), tr_const!("Where the element belongs: always (the base form) or with a value; it moves there with its rules"))
    }
}

/// The command `cmd` of the table.
pub fn def(cmd: ElementCmd) -> &'static Def {
    COMMANDS.iter().find(|d| d.cmd == cmd).expect("every command is in the table")
}

/// The commands whose keys were pressed in `i` (the system sends Ctrl + C, X, V as events
/// too), each once, in the order of the table.
pub fn pressed(i: &InputState) -> Vec<ElementCmd> {
    pressed_in(&i.events)
}

/// [`pressed`] on the events of a frame.
pub fn pressed_in(events: &[egui::Event]) -> Vec<ElementCmd> {
    let event = |cmd: ElementCmd| {
        events.iter().any(|e| matches!((cmd, e), (ElementCmd::Copy, egui::Event::Copy) | (ElementCmd::Cut, egui::Event::Cut) | (ElementCmd::Paste, egui::Event::Paste(_))))
    };
    let key = |k: &KeyboardShortcut| {
        // A bracket needs Shift or AltGr on many keyboards: those are not asked there.
        let loose = matches!(k.logical_key, Key::OpenBracket | Key::CloseBracket);
        events.iter().any(|e| matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if *key == k.logical_key && modifiers.command == k.modifiers.command && (loose || (modifiers.shift == k.modifiers.shift && modifiers.alt == k.modifiers.alt))))
    };
    COMMANDS.iter().filter(|d| event(d.cmd) || d.key.as_ref().is_some_and(key)).map(|d| d.cmd).collect()
}

#[cfg(test)]
mod tests;

/// Whether `i` asks to delete what is chosen in the symbol editor: Del, not Backspace (review
/// R41.5); on macOS, whose keyboards have no Del, Backspace too (A-R54 Nr. 3).
pub fn deletes(i: &InputState, os: egui::os::OperatingSystem) -> bool {
    i.key_pressed(Key::Delete) && !i.key_pressed(Key::Backspace) || os == egui::os::OperatingSystem::Mac && i.key_pressed(Key::Backspace)
}
