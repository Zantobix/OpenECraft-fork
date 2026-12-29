//! G10: the text mode of the symbol editor of upstream (#1385/#1417, Shift+T) in the 2D drawing
//! area: the texts, fields and property blocks with frames, to place, turn and format them
//! (`openecraft_canvas::text_host`, shared with the pages).

use super::*;
use openecraft_canvas::text_host::{Screen, TextHost};
use openecraft_core::text_fields::{self, Format, TextField};

/// The texts of the drawing edited in text mode, drawn as on a symbol placed upright (`inst`,
/// [`symbol_preview`]). They have no automatic place to go back to: Discard takes them back to
/// how they were when text mode began.
pub struct SymbolTexts<'a> {
    pub u: &'a mut UserSymbol,
    pub inst: SymbolInst,
}

impl SymbolTexts<'_> {
    fn prim(&mut self, id: u64) -> Option<&mut Prim> {
        self.u.prims.get_mut(id as usize)
    }
}

impl TextHost for SymbolTexts<'_> {
    fn fields(&self) -> Vec<TextField> {
        text_fields::symbol::fields(&self.u.prims, &self.inst)
    }
    fn origin(&self, id: u64) -> P {
        self.u.prims.get(id as usize).map_or(P::default(), text_fields::symbol::origin)
    }
    fn place(&mut self, id: u64, from: P, delta: P) {
        if let Some(prim) = self.prim(id) {
            text_fields::symbol::place(prim, from + delta);
        }
    }
    fn format_of(&self, id: u64) -> Format {
        self.u.prims.get(id as usize).map_or(Format::default(), text_fields::symbol::format_of)
    }
    fn set_format(&mut self, id: u64, f: &Format) {
        if let Some(prim) = self.prim(id) {
            text_fields::symbol::set_format(prim, f);
        }
    }
    fn reset(&mut self, _: u64) {}
    fn resets(&self) -> bool {
        false
    }
    fn grid(&self) -> f32 {
        symlib::DRAW_SNAP
    }
    fn keep(&self, id: u64) -> Option<String> {
        self.u.prims.get(id as usize).and_then(|prim| serde_json::to_string(prim).ok())
    }
    fn restore(&mut self, id: u64, kept: &str) {
        if let (Ok(back), Some(prim)) = (serde_json::from_str::<Prim>(kept), self.prim(id)) {
            *prim = back;
        }
    }
}

/// Shift+T switches text mode on and off (as upstream), wherever the pointer is in the editor.
pub fn toggled(ui: &egui::Ui) -> bool {
    ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::T, pressed: true, repeat: false, modifiers, .. } if modifiers.shift_only())))
}

/// The tool chosen after Shift+T: text mode, or back to choosing from it.
pub fn after_toggle(now: SymTool) -> SymTool {
    if now == SymTool::TextMode { SymTool::Select } else { SymTool::TextMode }
}

/// The mouse and the keys of text mode on the drawing area; Esc ends it.
pub fn input(ui: &egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol, resp: &egui::Response, rect: egui::Rect, (to_mm, to_screen): (impl Fn(Pos2) -> P, impl Fn(P) -> Pos2)) {
    let screen = Screen { to_screen: &to_screen, to_world: &to_mm };
    let mut host = SymbolTexts { inst: symbol_preview(u), u };
    se.texts.update(&host);
    let out = se.texts.input(ui, resp, rect, &screen, &mut host, resp.hovered() || resp.has_focus());
    if out.leave {
        se.set_tool(SymTool::Select);
    }
}

/// The frames, handles and the format bar of text mode over the drawing.
pub fn draw(ui: &egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol, painter: &egui::Painter, pal: &Palette, rect: egui::Rect, (to_mm, to_screen): (impl Fn(Pos2) -> P, impl Fn(P) -> Pos2)) {
    let screen = Screen { to_screen: &to_screen, to_world: &to_mm };
    let mut host = SymbolTexts { inst: symbol_preview(u), u };
    se.texts.draw(ui, painter, pal, rect, &screen, &mut host);
}

#[cfg(test)]
mod tests;
