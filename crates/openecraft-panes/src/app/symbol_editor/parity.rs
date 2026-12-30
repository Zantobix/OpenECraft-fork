//! What the symbol editor of upstream offers on a whole symbol, carried over to the family
//! editor (P27, `GLEICHSTAND_TEILEEDITOR`): export as a DXF or SVG drawing (G14, G15), the item
//! number (G19), retired (G20), the inputs of a symbol (G16), a drawing imported in the size
//! asked for or into the open symbol (G13), the copy of a built-in symbol for all its
//! placements (G22), the filter of the library by use (G23) and the export as a shipped symbol
//! (G24). No App: the editor asks, the App does what needs the project or a file.

use super::*;
use openecraft_core::symbol_inputs::Definition;
use family::Edit;

/// What the editor asks and keeps for the functions of the old symbol editor.
#[derive(Default)]
pub struct State {
    /// G24: the choices of *Export as shipped symbol…*.
    pub ship: ShipForm,
    /// G14, G15: the drawing to export, asked how (pictures, grid), and the choices.
    pub export_ask: Option<(UserSymbol, DrawingFormat)>,
    pub drawing: DrawingExport,
    /// G13: a drawing or picture waiting for its size and where it goes.
    pub drawing_ask: Option<DrawingAsk>,
    /// G16: a change of the conditions of the elements over the inputs of the symbol, for the library.
    pub inputs_change: Option<Definition>,
    /// G23: which families and symbols the start page lists.
    pub filter: UsageFilter,
}

/// How *Export as shipped symbol…* saves a symbol of the library as a shipped symbol file
/// (upstream roadmap 3.32): `symlib::shipped_symbol` and
/// `openecraft_core::storage::library::shipped_symbol_file`.
#[derive(Clone, Debug, PartialEq)]
pub struct ShipForm {
    /// The standard whose folder the file goes to.
    pub standard: &'static str,
    /// The key of the shipped symbol (empty: the default of the key in the library).
    pub key: String,
    /// The category of the Insert center (none: not chosen yet).
    pub category: Option<symbols::Category>,
    /// The function kind (none: its own, else that of the built-in symbol it copies).
    pub function_kind: Option<openecraft_core::parts::FnKind>,
    /// The symbol the key was typed for.
    pub symbol: String,
}

impl Default for ShipForm {
    fn default() -> Self {
        ShipForm { standard: "general", key: String::new(), category: None, function_kind: None, symbol: String::new() }
    }
}

impl ShipForm {
    /// The standards a symbol is saved to.
    pub const STANDARDS: [&'static str; 4] = ["iec", "nfpa", "ch", "general"];

    /// The shipped symbol file of symbol `key` of `prj` as the form says: its file name and
    /// content, or why it cannot be made.
    pub fn file(&self, prj: &Project, key: &str) -> Result<(String, Vec<u8>), String> {
        let symbol = symlib::shipped_symbol(prj, key, Some(&self.key), self.standard, self.category, self.function_kind)?;
        let (path, bytes) = openecraft_core::storage::library::shipped_symbol_file(&symbol, self.standard)?;
        Ok((path.rsplit('/').next().unwrap_or_default().to_string(), bytes))
    }
}

/// *Export as shipped symbol…* of the symbol `key`: the standard, the key, the category and the
/// function kind of the file; whether *Export…* was clicked. It stays open while its choices are
/// made; the key typed is forgotten when another symbol is shown.
pub fn ship_menu(ui: &mut egui::Ui, form: &mut ShipForm, key: &str) -> bool {
    if form.symbol != key {
        form.symbol = key.to_string();
        form.key.clear();
    }
    let mut save = false;
    let config = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    egui::containers::menu::MenuButton::new(tr("Export as shipped symbol…")).config(config).ui(ui, |ui| {
        ui.label(tr("Standard"));
        ui.horizontal(|ui| {
            for standard in ShipForm::STANDARDS {
                ui.selectable_value(&mut form.standard, standard, standard);
            }
        });
        ui.label(tr("Key"));
        openecraft_ui::fields::line(ui, &mut form.key, 200.0, &symlib::shipped_key_of(key));
        ui.label(tr("Category"));
        egui::ScrollArea::vertical().id_salt("symed_ship_category").max_height(crate::app::dialog::room_below(ui, 0.0) / 3.0).show(ui, |ui| {
            for category in symbols::Category::ALL {
                ui.selectable_value(&mut form.category, Some(category), category.title());
            }
        });
        ui.label(tr("Function template"));
        egui::ScrollArea::vertical().id_salt("symed_ship_kind").max_height(crate::app::dialog::room_below(ui, 0.0) / 3.0).show(ui, |ui| {
            ui.selectable_value(&mut form.function_kind, None, tr("That of the symbol"));
            for kind in openecraft_core::parts::FnKind::ALL {
                ui.selectable_value(&mut form.function_kind, Some(kind), tr(kind.title()));
            }
        });
        ui.weak(tr_fmt!("The file for crates/openecraft-model/library/{}/symbol/ of the source code", form.standard));
        if ui.add_enabled(form.category.is_some(), egui::Button::new(tr("Export…"))).clicked() {
            save = true;
            ui.close();
        }
    });
    save
}

/// Which families and symbols the start page lists (G23, upstream #1880): by their placements
/// in the open project.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UsageFilter {
    #[default]
    All,
    /// Placed at least once.
    Used,
    /// Placed nowhere.
    Unused,
}

impl UsageFilter {
    pub const ALL: [(UsageFilter, &'static str); 3] = [(UsageFilter::All, tr_const!("All")), (UsageFilter::Used, tr_const!("Used")), (UsageFilter::Unused, tr_const!("Unused"))];

    pub fn shows(self, count: usize) -> bool {
        match self {
            UsageFilter::All => true,
            UsageFilter::Used => count > 0,
            UsageFilter::Unused => count == 0,
        }
    }
}

/// The menus of the group Library of the ribbon for the exports of the old symbol editor: the
/// library as a file, the drawing shown as a DXF or SVG drawing (G14, G15), the symbol shown as a
/// shipped symbol file (G24); what was asked.
pub fn export_menus(ui: &mut egui::Ui, prj: &Project, se: &mut SymbolEditor) -> Option<family::Action> {
    use family::Action;
    let mut action = None;
    let shown = shown_drawing(prj, &se.doc, se.view).is_some();
    ui.menu_button(tr("Export…"), |ui| {
        for (on, label, asked) in [
            (!prj.symbols.is_empty(), tr("All user symbols as library file"), Action::Export),
            (shown, tr("The selected symbol as DXF drawing"), Action::ExportDrawing(DrawingFormat::Dxf)),
            (shown, tr("The selected symbol as SVG drawing"), Action::ExportDrawing(DrawingFormat::Svg)),
        ] {
            if ui.add_enabled(on, egui::Button::new(label)).clicked() {
                action = Some(asked);
                ui.close();
            }
        }
    });
    if let Doc::Symbol(k) = &se.doc {
        if ship_menu(ui, &mut se.parity.ship, k) {
            action = Some(Action::Ship);
        }
    }
    action
}

/// G22 (upstream #1223): the menu of the built-in symbols the pages of `project` place; the one
/// chosen is copied into the project, drawn for all its placements and opened.
pub fn builtins_menu(ui: &mut egui::Ui, project: &Project) -> Option<family::Action> {
    let mut action = None;
    let placed = placed_builtins(project);
    ui.add_enabled_ui(!placed.is_empty(), |ui| ui.menu_button(tr("Edit a built-in symbol for all placements"), |ui| {
        for (key, name, n) in placed {
            if ui.button(format!("{name}  ({n}×)")).on_hover_text(tr("Copies the built-in symbol into the symbols of the project and draws all its placements with the copy, so that a change of the copy shows on them")).clicked() {
                action = Some(family::Action::EditBuiltin(key));
                ui.close();
            }
        }
    }));
    action
}

/// G23: the tabs of the filter of the library by its placements in the open project; the filter chosen.
pub fn filter_tabs(ui: &mut egui::Ui, filter: &mut UsageFilter) -> UsageFilter {
    openecraft_ui::ui_kit::segmented_tabs(ui, "symed_library_filter", &UsageFilter::ALL.map(|(f, t)| (f, tr(t))), filter);
    *filter
}

/// The format a drawing of the editor is exported in (G14, G15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawingFormat {
    Dxf,
    Svg,
}

/// A drawing (DXF, DWG, SVG) or picture read to be put into the library (G13): asked for its
/// size and whether it is a new symbol or goes into the open one.
pub struct DrawingAsk {
    /// Name of the new symbol: the file name without its extension.
    pub name: String,
    /// The open symbol (key), when it has elements the drawing can be appended to.
    pub open: Option<String>,
    pub parts: Box<openecraft_core::dxf_geometry::SymbolParts>,
    /// The undo step of a new symbol (`import_dxf_symbol`, `symbol_from_image`).
    pub command: &'static str,
    /// Width and height at the scale 1, in mm.
    pub size: P,
    pub scale: f32,
}

impl DrawingAsk {
    pub fn new(name: &str, open: Option<String>, parts: openecraft_core::dxf_geometry::SymbolParts, command: &'static str) -> Self {
        DrawingAsk { name: name.to_string(), open, size: parts.size(), parts: Box::new(parts), command, scale: 1.0 }
    }

    /// The parts at the scale chosen.
    pub fn scaled(self) -> Box<openecraft_core::dxf_geometry::SymbolParts> {
        let mut parts = self.parts;
        if self.scale != 1.0 {
            parts.scale(self.scale);
        }
        parts
    }

    /// Whether the editor asks at all: the drawing can be scaled or there is an open symbol.
    pub fn asks(&self) -> bool {
        self.open.is_some() || self.parts.scalable()
    }

    /// The drawing as a new symbol of `prj`, named after its file, unless its settings name
    /// another one; a copy has no place in the manual order and no item number of its own.
    pub fn into_symbol(self, prj: &Project) -> UserSymbol {
        let mut u = UserSymbol { name: self.name.clone(), ..Default::default() };
        self.scaled().apply_to(&mut u);
        u.name = symlib::unique_name(&prj.symbols, &u.library, &u.name);
        u.key = symlib::new_key(&prj.symbols, &u.name);
        u.sort_key.clear();
        u.number.clear();
        u
    }
}

/// The answer to the question of a drawing imported (G13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportAnswer {
    New,
    Append,
    Cancel,
}

/// Asks for the size of a drawing or picture and whether it is imported as a new symbol or
/// appended to the open symbol (G13, as upstream's `drawing_import_ask`).
pub fn drawing_import_ask(ctx: &egui::Context, ask: &mut DrawingAsk) -> Option<ImportAnswer> {
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("symed_drawing_import")).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.label(RichText::new(&ask.name).strong());
        if ask.parts.scalable() {
            // A picture has no size of its own the scale could be to.
            drawing_size_rows(ui, ask.size, &mut ask.scale, ask.command == "import_dxf_symbol");
            ui.add_space(8.0);
        }
        if ask.open.is_some() {
            ui.label(tr("The open symbol has objects: import the drawing as a new symbol or append it to the open symbol?"));
            ui.add_space(8.0);
        }
        ui.horizontal(|ui| {
            if ui.button(tr("Import as new symbol")).clicked() {
                answer = Some(ImportAnswer::New);
            }
            if ask.open.is_some() && ui.button(tr("Append to the open symbol")).clicked() {
                answer = Some(ImportAnswer::Append);
            }
            if ui.button(tr("Cancel")).clicked() {
                answer = Some(ImportAnswer::Cancel);
            }
        });
    });
    if answer.is_none() && modal.should_close() {
        answer = Some(ImportAnswer::Cancel);
    }
    answer
}

/// The symbol shown that a drawing can be appended to (G13): an own symbol of the library with
/// elements.
pub fn open_with_objects(prj: &Project, doc: &Doc) -> Option<String> {
    let Doc::Symbol(k) = doc else { return None };
    prj.symbols.iter().find(|u| &u.key == k && (!u.prims.is_empty() || !u.pins.is_empty())).map(|u| u.key.clone())
}

/// The drawing the editor shows, as exported (G14, G15): the symbol, or the drawing of the view of
/// a family (schematic or plan); none on the start page and in 3D.
pub fn shown_drawing(prj: &Project, doc: &Doc, view: View) -> Option<UserSymbol> {
    match doc {
        Doc::Symbol(k) => prj.symbols.iter().find(|u| &u.key == k).cloned(),
        Doc::Family(_) if view.drawing().is_some() => family::drawing(prj, doc, view).map(|(u, _)| u),
        _ => None,
    }
}

/// The file of drawing `u` exported as SVG (G15): its name and content.
pub fn svg_file(u: &UserSymbol, grid: bool) -> (String, Vec<u8>) {
    (format!("{}.svg", drawing_stem(&u.name)), openecraft_core::symbol_svg::symbol_svg(u, grid).into_bytes())
}

/// The built-in symbol `key` (a symbol placed in the project that the project does not hold).
pub fn builtin_def(key: &str) -> Option<&'static symbols::SymbolDef> {
    use std::collections::HashMap;
    static INDEX: std::sync::OnceLock<HashMap<&'static str, &'static symbols::SymbolDef>> = std::sync::OnceLock::new();
    // Reversed: the first symbol of a key wins, as in `symbols::builtin`.
    INDEX.get_or_init(|| symbols::library().iter().rev().map(|d| (d.key, d)).collect()).get(key).copied()
}

/// The built-in symbols the pages of `prj` place, with their placements, by name (G22: each can
/// be copied into the project for all of them).
pub fn placed_builtins(prj: &Project) -> Vec<(String, String, usize)> {
    let own: std::collections::HashSet<&str> = prj.symbols.iter().map(|u| u.key.as_str()).collect();
    let mut out: Vec<(String, String, usize)> = symlib::usage_counts(prj)
        .into_iter()
        .filter(|(key, n)| *n > 0 && !own.contains(key.as_str()))
        .filter_map(|(key, n)| builtin_def(&key).map(|d| (key, tr(d.name).to_string(), n)))
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    out
}

/// What *Edit a built-in symbol for all placements* left drawn with the built-in symbol, if
/// anything (G22, upstream's `left_message`).
pub fn left_message(done: &openecraft_core::ops::CopiedForAll, outside: Option<&crate::app::replace_symbol::Outside>) -> Option<String> {
    let mut told = Vec::new();
    if done.locked > 0 {
        told.push(tr_fmt!("{} on released pages were left as they are", done.locked));
    }
    let locked = done.held.saturating_sub(outside.map_or(0, |o| o.count));
    if locked > 0 {
        told.push(tr_fmt!("{} on pages locked by other users were left as they are", locked));
    }
    told.extend(outside.map(crate::app::replace_symbol::Outside::done));
    (!told.is_empty()).then(|| told.join("\n"))
}

/// The item number (G19), retired (G20) and the inputs (G16) of an own symbol, under its
/// settings; what needs the library (a number another symbol has, the conditions of the
/// elements) is an edit.
pub fn symbol_rows(ui: &mut egui::Ui, prj: &Project, u: &mut UserSymbol, edits: &mut Vec<Edit>) {
    egui::Grid::new("symed_item_number").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        if let Some(n) = super::super::properties_ui::number_row(ui, prj, "symbol", &u.key, &u.number) {
            edits.push(Edit::Number(n));
        }
    });
    ui.checkbox(&mut u.retired, tr("Retired: not offered for new placements")).on_hover_text(tr("The Insert center and Replace symbol no longer offer it. The pages that place it stay as they are and can still be copied and pasted."));
    ui.add_space(4.0);
    ui.label(RichText::new(tr("Inputs")).strong()).on_hover_text(tr("Values a placement of the symbol is given; its elements can be there on a condition over them"));
    if let Some(change) = super::super::symbol_inputs_ui::inputs_list(ui, u) {
        edits.push(Edit::Inputs(change));
    }
}

/// The condition of the elements `sel` of an own symbol over its inputs (G16), in their
/// properties; a change is kept in `se.parity.inputs_change` for the library.
pub fn condition_row(ui: &mut egui::Ui, se: &mut SymbolEditor, u: &UserSymbol, sel: &[Hit]) {
    if !matches!(se.doc, Doc::Symbol(_)) {
        return;
    }
    if let Some(change) = super::super::symbol_inputs_ui::condition_field(ui, u, sel) {
        se.parity.inputs_change = Some(change);
    }
}

/// Applies `change` of the inputs of symbol `key` of the library and the conditions of its
/// elements (G16).
pub fn apply_inputs(prj: &mut Project, key: &str, change: &Definition) -> Result<(), String> {
    openecraft_core::symbol_inputs::define_symbol_inputs(prj, key, change)
}

/// Gives symbol `key` of the library the item number `text` (empty: takes it back), refused as
/// the command `set_item_number` refuses it (G19).
pub fn apply_number(prj: &mut Project, key: &str, text: &str) -> Result<(), String> {
    let me = openecraft_core::item_numbers::item(prj, "symbol", key).ok_or_else(|| tr_fmt!("No project symbol {}", key))?;
    openecraft_core::item_numbers::set_stored(prj, &me, text).map(|_| ())
}

#[cfg(test)]
mod tests;
