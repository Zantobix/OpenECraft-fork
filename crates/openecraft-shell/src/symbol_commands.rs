//! The commands on the elements of the symbol editor (building blocks B8 and B12 of the
//! family editor): one table for the context menus, the keys and the list of the keys, the
//! same in 2D and in 3D. A command 3D does not offer yet stands at the same place there,
//! greyed, with the reason. No UI code: the symbol editor draws the menus from it and runs
//! the commands on what is chosen.

use egui::{InputState, Key, KeyboardShortcut, Modifiers};
use openecraft_i18n::tr_const;
use openecraft_ui::icons::Icon;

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
