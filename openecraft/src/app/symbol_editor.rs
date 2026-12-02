//! Symbol editor: user symbols of the project (graphics, connection points,
//! function), copies of built-in symbols and symbol library files.

use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use super::App;
use crate::editor::{EguiDraw, Palette};
use openecraft_core::geom::{p, P, GRID};
use openecraft_core::grips::symbol as symbol_grips;
use crate::io::Purpose;
use openecraft_core::model::SymbolInst;
use openecraft_core::model::Project;
use openecraft_core::properties::{self, ObjectClass};
use openecraft_core::render::{self, Draw, Ink, VAnchor};
use openecraft_core::symbols::{self, Anchor, BlockAlign, BlockRow, FieldKind, Func, Prim, PropertyBlock};
use openecraft_core::symlib::{self, Hit, SymbolLibrary, UserPin, UserSymbol};
use crate::handles::{Handle, Handles, Turn};
use egui::{pos2, vec2, Key, PointerButton, Pos2, RichText, Sense, Stroke};

mod family;
mod library;
pub use family::{Doc, Row, View};
pub use library::Library;


#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SymTool {
    #[default]
    Select,
    Line,
    Rect,
    Circle,
    Arc,
    Polyline,
    Text,
    Pin,
    TagField,
    LabelField,
    AttributeBlock,
}

impl SymTool {
    const ALL: [(SymTool, &'static str, &'static str); 11] = [
        (SymTool::Select, tr_const!("⬉ Select"), tr_const!("Select and drag elements; Ctrl + click adds to the selection, dragging on an empty place draws a frame; the grips of the selected one change its size, its round handle turns it; Del deletes, Ctrl + C / X / V / D / A copy, cut, paste, duplicate, select all; right click: menu")),
        (SymTool::Line, tr_const!("— Line"), tr_const!("Click start and end point")),
        (SymTool::Rect, tr_const!("☐ Rect"), tr_const!("Click two corners")),
        (SymTool::Circle, tr_const!("○ Circle"), tr_const!("Click centre, then a point on the circle")),
        (SymTool::Arc, tr_const!("Arc"), tr_const!("Click start and end point, then a point the arc passes through")),
        (SymTool::Polyline, tr_const!("Free curve"), tr_const!("Click for a corner, click and drag for a round point with handles; double click, Enter or right click ends it, a click on the first point closes it. With Select the points and handles are dragged")),
        (SymTool::Text, tr_const!("T Text"), tr_const!("Click to place a text; it is written in its properties (double click on a text: change it)")),
        (SymTool::Pin, tr_const!("• Connection point"), tr_const!("Click on the 4 mm grid")),
        (SymTool::TagField, tr_const!("Tag field"), tr_const!("Position of the device tag (instead of the tag block)")),
        (SymTool::LabelField, tr_const!("Label field"), tr_const!("Position of the label (terminal number, address …)")),
        (SymTool::AttributeBlock, tr_const!("Attribute block"), tr_const!("Click to place an attribute block with flowing property rows")),
    ];
}

pub struct SymbolEditor {
    pub open: bool,
    /// The edited device family or symbol.
    doc: Doc,
    /// The drawing shown: 3D model, installation plan or schematic.
    view: View,
    /// The edited row: the common graphics, a variant or an option.
    row: Row,
    /// The variant looked at (empty: the first).
    look: String,
    /// The options shown in the drawing.
    shown: Vec<String>,
    /// The properties window is open.
    props: bool,
    /// Key being typed in the properties window, for the row it belongs to.
    key_buf: Option<(Row, String)>,
    tool: SymTool,
    start: Option<P>,
    hit: Option<Hit>,
    /// Pointer position of the running drag (symbol coordinates, snapped).
    drag: Option<P>,
    /// The grip of the selected element being dragged and the grid point it was last
    /// dragged to.
    grip: Option<(symbol_grips::Grab, Option<P>)>,
    /// The selected element being turned.
    turning: Option<(symbol_grips::Turning, Turn)>,
    /// Pixels per millimetre.
    zoom: f32,
    /// Where the symbol origin lies from the middle of the canvas, in pixels.
    pan: egui::Vec2,
    /// Further selected elements (besides `hit`).
    more: Vec<Hit>,
    /// Start of a selection frame being drawn (symbol coordinates).
    band: Option<P>,
    /// Elements copied.
    clip: symlib::selection::Clip,
    /// Points of a curve (or the first two of an arc) being drawn, the handles of the
    /// curve's points and whether the last one is being dragged out.
    points: Vec<P>,
    handles: Vec<[P; 2]>,
    pulling: bool,
    /// Step graphics snap to; `None`: chosen by the zoom.
    snap: Option<f32>,
    /// Points line up with those of other elements.
    guides: bool,
    /// Alignment lines shown (x, y).
    guide: (Option<f32>, Option<f32>),
    /// The symbol library file being opened goes into the library (not the project).
    pub into_library: bool,
    /// The text field of the selected text takes the keys (a text just placed).
    focus_text: bool,
    /// The variant or option whose name is typed on its card: the name so far, and whether
    /// the field is still to get the keyboard.
    renaming: Option<(Row, String, bool)>,
    /// Several elements being turned together: as they were, the middle they turn
    /// about and the angle of the pointer at the start (degrees).
    group_turn: Option<(symlib::selection::Clip, P, f32)>,
}

impl Default for SymbolEditor {
    fn default() -> Self {
        SymbolEditor { open: false, doc: Doc::None, view: View::Schematic, row: Row::Base, look: String::new(), shown: Vec::new(), props: false, key_buf: None, tool: SymTool::Select, start: None, hit: None, drag: None, grip: None, turning: None, zoom: 12.0, pan: egui::Vec2::ZERO, more: Vec::new(), band: None, clip: Default::default(), points: Vec::new(), handles: Vec::new(), pulling: false, snap: None, guides: true, guide: (None, None), into_library: false, focus_text: false, group_turn: None, renaming: None }
    }
}

impl SymbolEditor {
    /// True while a drag is running (the symbol is registered when it ends).
    pub fn busy(&self) -> bool {
        self.drag.is_some() || self.grip.is_some() || self.turning.is_some() || self.group_turn.is_some()
    }

    fn stop_drag(&mut self) {
        self.group_turn = None;
        self.drag = None;
        self.grip = None;
        self.turning = None;
    }

    /// The selected graphic element.
    fn selected(&self, u: &UserSymbol) -> Option<usize> {
        match self.hit {
            Some(Hit::Prim(i)) if i < u.prims.len() => Some(i),
            _ => None,
        }
    }

    fn set_tool(&mut self, t: SymTool) {
        self.tool = t;
        self.start = None;
        self.points.clear();
    }

    /// The selected elements.
    fn selection(&self) -> Vec<Hit> {
        self.hit.into_iter().chain(self.more.iter().copied().filter(|h| Some(*h) != self.hit)).collect()
    }

    fn set_selection(&mut self, sel: Vec<Hit>) {
        let mut it = sel.into_iter();
        self.hit = it.next();
        self.more = it.collect();
    }

    /// The step graphics snap to and the grid shows: the chosen one, or the finest of
    /// 0.1 … 2.5 mm that is at least 10 pixels on the screen.
    fn step(&self) -> f32 {
        self.snap.unwrap_or_else(|| SNAPS.iter().copied().find(|s| s * self.zoom >= 10.0).unwrap_or(2.5))
    }

    /// `q` snapped to the step and, when wanted, lined up with the points of the other
    /// elements; remembers the alignment lines to show.
    fn place(&mut self, u: &UserSymbol, q: P, skip: &[Hit]) -> P {
        let q = symlib::snap(q, self.step());
        if !self.guides {
            self.guide = (None, None);
            return q;
        }
        let (q, x, y) = symlib::selection::align(u, q, 6.0 / self.zoom, skip);
        self.guide = (x, y);
        q
    }
}

/// The menu of the grid: the step graphics snap to and the alignment lines.
fn grid_menu(ui: &mut egui::Ui, se: &mut SymbolEditor) {
    let now = se.step();
    ui.menu_button(tr_fmt!("Grid {} mm", now), |ui| {
        ui.radio_value(&mut se.snap, None, tr("Automatic (by the zoom)"));
        for step in SNAPS {
            ui.radio_value(&mut se.snap, Some(step), format!("{step} mm"));
        }
        ui.separator();
        ui.checkbox(&mut se.guides, tr("Alignment lines")).on_hover_text(tr("Points line up with the ends, corners and centres of the other elements"));
        ui.weak(tr("Connection points stay on the 4 mm grid"));
    });
}

/// The steps graphics can snap to (mm).
const SNAPS: [f32; 6] = [0.1, 0.25, 0.5, 1.0, 2.0, 2.5];

fn symbol_properties(ui: &mut egui::Ui, prj: &Project, u: &mut UserSymbol) {
    ui.label(RichText::new(tr("Symbol")).strong());
    egui::Grid::new("symprops_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Name"));
        ui.text_edit_singleline(&mut u.name);
        ui.end_row();
        ui.label(tr("Library"));
        ui.text_edit_singleline(&mut u.library).on_hover_text(tr("Group in the symbol list, e.g. your company"));
        ui.end_row();
        ui.label(tr("Function"));
        egui::ComboBox::from_id_salt("symfunc").selected_text(u.func.title()).width(200.0).show_ui(ui, |ui| {
            for f in Func::ALL {
                ui.selectable_value(&mut u.func, f, f.title());
            }
        });
        ui.end_row();
        ui.label(tr("Identifying letter"));
        ui.add(egui::TextEdit::singleline(&mut u.letter).desired_width(60.0).hint_text(tr("K, Q, MM …")));
        ui.end_row();
        ui.label(tr("Default label"));
        ui.add(egui::TextEdit::singleline(&mut u.default_label).desired_width(80.0)).on_hover_text(tr("Terminal number, PLC address, potential name …"));
        ui.end_row();
        ui.label(tr("Default function text"));
        ui.text_edit_multiline(&mut u.default_function_text);
        ui.end_row();
    });
    ui.checkbox(&mut u.show_tag, tr("Show device tag and cross references"));
    ui.collapsing(tr("Default properties"), |ui| {
        let mut changes = Vec::new();
        for (key, value) in &mut u.default_values {
            ui.horizontal(|ui| {
                let mut next_key = key.clone();
                let title = properties::valid_key(prj, key).map(|d| d.title_of(key)).unwrap_or_else(|| key.clone());
                if let Some(key) = super::properties_ui::key_picker(ui, prj, &[ObjectClass::Function, ObjectClass::Terminal, ObjectClass::PlcPoint], true, &title) { next_key = key; }
                ui.text_edit_multiline(value);
                if ui.small_button(tr("Delete")).clicked() { next_key.clear(); }
                if next_key != *key { changes.push((key.clone(), next_key, value.clone())); }
            });
        }
        for (old, new, value) in changes {
            if new.is_empty() || !u.default_values.contains_key(&new) {
                u.default_values.remove(&old);
                if !new.is_empty() { u.default_values.insert(new, value); }
            }
        }
        if let Some(key) = super::properties_ui::key_picker(ui, prj, &[ObjectClass::Function, ObjectClass::Terminal, ObjectClass::PlcPoint], true, tr("Add default property")) { u.default_values.entry(key).or_default(); }
    });
    ui.checkbox(&mut u.show_pin_labels, tr("Show connection point designations"));
    if u.func == Func::Junction {
        ui.checkbox(&mut u.directed_junction, tr("Preserve junction target paths"));
    }
    if matches!(u.func, Func::Aux(_)) {
        ui.checkbox(&mut u.auto_number, tr("Number contacts automatically (13/14, 21/22 …)"));
    }
    if u.func.is_feedthrough() && u.pins.len() >= 2 {
        let mut bridged = u.bridges.contains(&(0, 1));
        if ui.checkbox(&mut bridged, tr("Connection points 1 and 2 are connected inside")).changed() {
            u.bridges.retain(|b| *b != (0, 1));
            if bridged {
                u.bridges.push((0, 1));
            }
        }
    }
    ui.weak(tr_fmt!("Key: {}", u.key));
}

fn point_edit(ui: &mut egui::Ui, label: &str, q: &mut P, speed: f32) {
    ui.label(label);
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut q.x).speed(speed).prefix("x "));
        ui.add(egui::DragValue::new(&mut q.y).speed(speed).prefix("y "));
    });
    ui.end_row();
}

fn pin_contact_directions(ui:&mut egui::Ui,u:&mut UserSymbol,i:usize) {
    ui.label(tr("Side contact directions"));
    let mut mask=u.pin_directions.get(&i).copied().unwrap_or(15);
    ui.horizontal_wrapped(|ui| {
        for (title,bit) in [(tr_const!("Up"),1),(tr_const!("Right"),2),(tr_const!("Down"),4),(tr_const!("Left"),8)] {
            let mut enabled=mask&bit!=0;
            if ui.checkbox(&mut enabled,tr(title)).changed() {if enabled {mask|=bit;} else {mask&=!bit;}}
        }
    });
    if mask==15 {u.pin_directions.remove(&i);} else {u.pin_directions.insert(i,mask);}
}

fn block_properties(ui: &mut egui::Ui, prj: &Project, block: &mut PropertyBlock) {
    point_edit(ui, tr("Position"), &mut block.pos, 0.1);
    point_edit(ui, tr("Row step"), &mut block.step, 0.1);
    ui.label(tr("Size"));
    ui.add(egui::DragValue::new(&mut block.size).speed(0.1).range(0.5..=20.0));
    ui.end_row();
    anchor_edit(ui, &mut block.anchor);
    ui.label(tr("Angle"));
    ui.add(egui::DragValue::new(&mut block.angle).range(-360.0..=360.0));
    ui.end_row();
    ui.label(tr("Flow alignment"));
    egui::ComboBox::from_id_salt("block_align").selected_text(match block.align { BlockAlign::Start => tr("Start"), BlockAlign::Middle => tr("Centre"), BlockAlign::End => tr("End") }).show_ui(ui, |ui| {
        ui.selectable_value(&mut block.align, BlockAlign::Start, tr("Start"));
        ui.selectable_value(&mut block.align, BlockAlign::Middle, tr("Centre"));
        ui.selectable_value(&mut block.align, BlockAlign::End, tr("End"));
    });
    ui.end_row();
    let mut remove = None;
    for (i, row) in block.rows.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            egui::ComboBox::from_id_salt("block_row_kind").selected_text(match row { BlockRow::Property(_) => tr("Property"), BlockRow::Field(_) => tr("Field"), BlockRow::Text(_) => tr("Text") }).show_ui(ui, |ui| {
                if ui.selectable_label(matches!(row, BlockRow::Property(_)), tr("Property")).clicked() { *row = BlockRow::Property("function.manufacturer".into()); }
                if ui.selectable_label(matches!(row, BlockRow::Field(_)), tr("Field")).clicked() { *row = BlockRow::Field(FieldKind::FunctionText); }
                if ui.selectable_label(matches!(row, BlockRow::Text(_)), tr("Text")).clicked() { *row = BlockRow::Text(String::new()); }
            });
        });
        ui.horizontal(|ui| {
            match row {
                BlockRow::Property(key) => {
                    let title = properties::valid_key(prj, key).map(|d| d.title_of(key)).unwrap_or_else(|| key.clone());
                    if let Some(picked) = super::properties_ui::key_picker(ui, prj, &[ObjectClass::Function, ObjectClass::Terminal, ObjectClass::PlcPoint, ObjectClass::Part, ObjectClass::Cable, ObjectClass::Page, ObjectClass::Project], false, &title) { *key = picked; }
                }
                BlockRow::Text(text) => { ui.text_edit_multiline(text); }
                BlockRow::Field(kind) => { ui.push_id(i, |ui| { field_kind_edit(ui, kind); }); }
            }
            if ui.small_button(tr("Delete")).clicked() { remove = Some(i); }
        });
        ui.end_row();
    }
    if let Some(i) = remove { block.rows.remove(i); }
    if ui.button(tr("Add row")).clicked() { block.rows.push(BlockRow::Property("function.manufacturer".into())); }
    ui.end_row();
}

fn element_properties(ui: &mut egui::Ui, prj: &Project, se: &mut SymbolEditor, u: &mut UserSymbol) {
    let mut delete = false;
    match se.hit {
        Some(Hit::Pin(i)) if i < u.pins.len() => {
            ui.label(RichText::new(tr_fmt!("Connection point {}", i + 1)).strong());
            egui::Grid::new("pinprops").num_columns(2).show(ui, |ui| {
                ui.label(tr("Designation"));
                ui.text_edit_singleline(&mut u.pins[i].label);
                ui.end_row();
                point_edit(ui, tr("Position"), &mut u.pins[i].pos, GRID);
            });
            u.pins[i].pos = symlib::snap(u.pins[i].pos, GRID);
            ui.checkbox(&mut u.pins[i].internal, tr("Internal bridge attachment"));
            if u.func == Func::Junction {
                for target in 0..u.pins.len() {
                    if target == i { continue; }
                    let mut connected = u.bridges.contains(&(i, target)) || u.bridges.contains(&(target, i));
                    if ui.checkbox(&mut connected, tr_fmt!("Path to connection point {}", target + 1)).changed() {
                        u.bridges.retain(|pair| *pair != (i, target) && *pair != (target, i));
                        if connected { u.bridges.push((i, target)); }
                    }
                }
            }
            pin_contact_directions(ui,u,i);
            if u.domain != openecraft_core::symbols::SymbolDomain::Electrical {
                let mut kind = u.fluid_ports.get(&i).copied();
                egui::ComboBox::from_label(tr("Port function")).selected_text(kind.map_or_else(|| tr("Automatic"), |k| k.title())).show_ui(ui, |ui| {
                    ui.selectable_value(&mut kind, None, tr("Automatic"));
                    for value in openecraft_core::fluid::PortKind::ALL {
                        ui.selectable_value(&mut kind, Some(value), value.title());
                    }
                });
                if let Some(kind) = kind { u.fluid_ports.insert(i, kind); } else { u.fluid_ports.remove(&i); }
            }
            delete = icons::text_button(ui, Icon::Delete, tr("Delete connection point")).clicked();
        }
        Some(Hit::Prim(i)) if i < u.prims.len() => {
            let prim = &mut u.prims[i];
            let kind = match prim {
                Prim::Image { .. } => tr("Image"),
                Prim::Line { .. } => tr("Line"),
                Prim::Poly { .. } | Prim::Path {..} => tr("Polyline / rectangle"),
                Prim::Curve { .. } => tr("Free curve"),
                Prim::Circle { .. } => tr("Circle"),
                Prim::Text { .. } => tr("Text"),
                Prim::Field { .. } => tr("Field"),
                Prim::PropertyBlock(_) => tr("Attribute block"),
            };
            ui.label(RichText::new(kind).strong());
            egui::Grid::new("primprops").num_columns(2).show(ui, |ui| {
                size_rows(ui, prim);
                match prim {
                Prim::PropertyBlock(block) => block_properties(ui, prj, block),
                Prim::Image { corners, .. } => {
                    for corner in corners {
                        point_edit(ui, tr("Position"), corner, 0.1);
                    }
                }
                Prim::Line { a, b, dashed } => {
                    point_edit(ui, tr("Start"), a, 0.1);
                    point_edit(ui, tr("End"), b, 0.1);
                    ui.label(tr("Dashed"));
                    ui.checkbox(dashed, "");
                    ui.end_row();
                }
                Prim::Poly { pts, closed, fill } | Prim::Path { pts, closed, fill, .. } | Prim::Curve { pts, closed, fill, .. } => {
                    ui.label(tr("Points"));
                    ui.label(pts.len().to_string());
                    ui.end_row();
                    ui.label(tr("Closed / filled"));
                    ui.horizontal(|ui| {
                        ui.checkbox(closed, "");
                        ui.checkbox(fill, "");
                    });
                    ui.end_row();
                }
                Prim::Circle { c, r, fill, .. } => {
                    point_edit(ui, tr("Centre"), c, 0.1);
                    ui.label(tr("Radius"));
                    ui.add(egui::DragValue::new(r).speed(0.1).range(0.1..=100.0));
                    ui.end_row();
                    ui.label(tr("Filled"));
                    ui.checkbox(fill, "");
                    ui.end_row();
                }
                Prim::Text { pos, text, size, anchor, .. } => {
                    ui.label(tr("Text"));
                    let r = ui.text_edit_multiline(text);
                    if std::mem::take(&mut se.focus_text) {
                        r.request_focus();
                    }
                    ui.end_row();
                    point_edit(ui, tr("Position"), pos, 0.1);
                    ui.label(tr("Size"));
                    ui.add(egui::DragValue::new(size).speed(0.1).range(0.5..=20.0));
                    ui.end_row();
                    anchor_edit(ui, anchor);
                }
                Prim::Field { kind, pos, size, anchor, angle } => {
                    field_kind_edit(ui, kind);
                    point_edit(ui, tr("Position"), pos, 0.1);
                    ui.label(tr("Size"));
                    ui.add(egui::DragValue::new(size).speed(0.1).range(0.5..=20.0));
                    ui.end_row();
                    anchor_edit(ui, anchor);
                    ui.label(tr("Angle"));
                    let mut degrees = angle.unwrap_or_default();
                    if ui.add(egui::DragValue::new(&mut degrees).range(-360.0..=360.)).changed() {
                        *angle = Some(degrees);
                    }
                    ui.end_row();
                }
                }
            });
            match prim {
                Prim::Path { width, color, dashed, .. } => {
                    super::drawing_ui::color_field(ui,color);
                    ui.horizontal(|ui| {
                        ui.label(tr("Width"));
                        ui.add(egui::DragValue::new(width).speed(0.05).range(0.01..=10.));
                        ui.checkbox(dashed,tr("Dashed"));
                    });
                }
                Prim::Text { angle,color,.. } => {
                    super::drawing_ui::color_field(ui,color);
                    let mut degrees=angle.unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.label(tr("Angle"));
                        if ui.add(egui::DragValue::new(&mut degrees).range(-360.0..=360.)).changed() {
                            *angle=Some(degrees);
                        }
                    });
                }
                Prim::Circle { color,.. } => super::drawing_ui::color_field(ui,color),
                Prim::PropertyBlock(block) => super::drawing_ui::color_field(ui, &mut block.color),
                _ => (),
            }
            delete = icons::text_button(ui, Icon::Delete, tr("Delete element")).clicked();
        }
        _ => {
            ui.weak(tr("Click an element in the drawing to edit it."));
        }
    }
    if delete {
        delete_hit(se, u);
    }
}

/// Width and height of a rectangle or an image and the length of a line, typed to
/// change them.
fn size_rows(ui: &mut egui::Ui, prim: &mut Prim) {
    let size = |ui: &mut egui::Ui, v: &mut f32| ui.add(egui::DragValue::new(v).range(0.01..=1000.0).speed(0.1).suffix(" mm")).changed();
    if let Prim::Line { a, b, .. } = prim {
        let mut l = a.dist(*b);
        ui.label(tr("Length"));
        if size(ui, &mut l) {
            symbol_grips::set_length(prim, l);
        }
        ui.end_row();
        return;
    }
    let Some(f) = symbol_grips::frame(prim) else { return };
    let (mut w, mut h) = (f.r.width(), f.r.height());
    ui.label(tr("Width"));
    let cw = size(ui, &mut w);
    ui.end_row();
    ui.label(tr("Height"));
    let ch = size(ui, &mut h);
    ui.end_row();
    if cw || ch {
        symbol_grips::set_frame_size(prim, w, h);
    }
}

fn field_kind_edit(ui: &mut egui::Ui, kind: &mut FieldKind) {
    ui.label(tr("Shows"));
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(kind, FieldKind::Tag, tr("Device tag"));
        ui.selectable_value(kind, FieldKind::TagName, tr("Device name only"));
        let product = if let FieldKind::Product(n) = *kind { n } else { 2 };
        ui.selectable_value(kind, FieldKind::Product(product), tr("Product designation levels"));
        ui.selectable_value(kind, FieldKind::Label, tr("Label"));
        ui.selectable_value(kind, FieldKind::FunctionText, tr("Function text"));
        ui.selectable_value(kind, FieldKind::Pin(0), tr("Connection point"));
    });
    ui.end_row();
    match kind {
        FieldKind::Product(levels) => {
            ui.label(tr("Product designation levels"));
            ui.add(egui::DragValue::new(levels).range(1..=usize::MAX).speed(1));
            ui.end_row();
        }
        FieldKind::Pin(index) => {
            ui.label(tr("Connection point"));
            ui.add(egui::DragValue::new(index).speed(1));
            ui.end_row();
        }
        _ => {}
    }
}

fn anchor_edit(ui: &mut egui::Ui, anchor: &mut Anchor) {
    ui.label(tr("Alignment"));
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(anchor, Anchor::Left, tr("Left"));
        ui.selectable_value(anchor, Anchor::Center, tr("Centre"));
        ui.selectable_value(anchor, Anchor::Right, tr("Right"));
    });
    ui.end_row();
}

fn delete_hit(se: &mut SymbolEditor, u: &mut UserSymbol) {
    let sel = se.selection();
    symlib::selection::delete(u, &sel);
    se.set_selection(Vec::new());
}

/// Ends the curve being drawn (`closed`: back to its first point).
fn finish_polyline(se: &mut SymbolEditor, u: &mut UserSymbol, closed: bool) {
    let pts = std::mem::take(&mut se.points);
    let handles = std::mem::take(&mut se.handles);
    se.pulling = false;
    if pts.len() >= 2 {
        u.prims.push(Prim::Curve { handles: handles.into_iter().chain(pts.iter().map(|q| [*q, *q])).take(pts.len()).collect(), pts, closed, fill: false });
        se.set_selection(vec![Hit::Prim(u.prims.len() - 1)]);
    }
}

/// The curve tool: a click puts a corner, a press dragged out a round point whose
/// handles follow the pointer; a click on the first point closes the curve.
fn pen(ui: &egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol, resp: &egui::Response, (q, at): (P, impl Fn(Pos2) -> P)) {
    let put = |se: &mut SymbolEditor, u: &mut UserSymbol, a: P| {
        if se.points.len() >= 3 && se.points[0].dist(a) < 6.0 / se.zoom {
            finish_polyline(se, u, true);
            return false;
        }
        if se.points.last().is_some_and(|l| l.same(a)) {
            return false;
        }
        se.points.push(a);
        se.handles.push([a, a]);
        true
    };
    if resp.drag_started_by(PointerButton::Primary) {
        let a = ui.input(|i| i.pointer.press_origin()).map_or(q, |s| se.place(u, at(s), &[]));
        se.pulling = put(se, u, a);
    } else if resp.clicked_by(PointerButton::Primary) {
        put(se, u, q);
    }
    if se.pulling {
        if let (Some(a), Some(h)) = (se.points.last().copied(), se.handles.last_mut()) {
            let d = q - a;
            *h = [a - d, a + d];
        }
        if resp.drag_stopped() {
            se.pulling = false;
        }
    }
}

/// What the selection can do (keys and context menu).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Do {
    Copy,
    Cut,
    Paste,
    Duplicate,
    Delete,
    SelectAll,
    Front,
    Back,
}

fn run(se: &mut SymbolEditor, u: &mut UserSymbol, what: Do) {
    use symlib::selection as s;
    let sel = se.selection();
    match what {
        Do::Copy => se.clip = s::copy(u, &sel),
        Do::Cut => {
            se.clip = s::copy(u, &sel);
            delete_hit(se, u);
        }
        Do::Paste => {
            let c = se.clip.clone();
            let pasted = s::paste(u, &c, p(GRID, GRID));
            se.set_selection(pasted);
            // Pasting again goes on from there.
            for prim in &mut se.clip.prims {
                symlib::translate(prim, p(GRID, GRID));
            }
            for pin in &mut se.clip.pins {
                pin.pos = pin.pos + p(GRID, GRID);
            }
        }
        Do::Duplicate => {
            let c = s::copy(u, &sel);
            let pasted = s::paste(u, &c, p(GRID, GRID));
            se.set_selection(pasted);
        }
        Do::Delete => delete_hit(se, u),
        Do::SelectAll => {
            let all = (0..u.prims.len()).map(Hit::Prim).chain((0..u.pins.len()).map(Hit::Pin)).collect();
            se.set_selection(all);
        }
        Do::Front | Do::Back => {
            let moved = s::restack(u, &sel, what == Do::Front);
            se.set_selection(moved);
        }
    }
}

/// Whether `key` was pressed with Ctrl (Cmd), and with Shift when `shift`: read from the
/// key event, since Ctrl may be let go within the same frame.
pub(super) fn command_key(i: &egui::InputState, key: Key, shift: bool) -> bool {
    i.events.iter().any(|e| matches!(e, egui::Event::Key { key: k, pressed: true, modifiers, .. } if *k == key && modifiers.command && modifiers.shift == shift))
}

/// Ctrl + C, X, V, D, A on the canvas.
fn shortcuts(ui: &egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol) {
    let todo: Vec<Do> = ui.input(|i| {
        let mut v = Vec::new();
        // The system turns Ctrl + C, X, V into events (paste only with text on the
        // clipboard: the editor keeps its own), or they come as keys.
        for e in &i.events {
            let what = match e {
                egui::Event::Copy => Some(Do::Copy),
                egui::Event::Cut => Some(Do::Cut),
                egui::Event::Paste(_) => Some(Do::Paste),
                _ => None,
            };
            if let Some(w) = what.filter(|w| !v.contains(w)) {
                v.push(w);
            }
        }
        for (key, w) in [(Key::C, Do::Copy), (Key::X, Do::Cut), (Key::V, Do::Paste)] {
            if command_key(i, key, false) && !v.contains(&w) {
                v.push(w);
            }
        }
        if command_key(i, Key::D, false) {
            v.push(Do::Duplicate);
        }
        if command_key(i, Key::A, false) {
            v.push(Do::SelectAll);
        }
        v
    });
    for what in todo {
        if what != Do::Paste || !se.clip.is_empty() {
            run(se, u, what);
        }
    }
}

/// The context menu of the canvas: what can be done with the selection.
fn context_menu(ui: &mut egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol) {
    let any = se.hit.is_some();
    let items = [
        (Do::Copy, tr("Copy"), any),
        (Do::Cut, tr("Cut"), any),
        (Do::Paste, tr("Paste"), !se.clip.is_empty()),
        (Do::Duplicate, tr("Duplicate"), any),
        (Do::Delete, tr("Delete"), any),
        (Do::Front, tr("Bring to front"), any),
        (Do::Back, tr("Send to back"), any),
        (Do::SelectAll, tr("Select all"), true),
    ];
    for (what, label, on) in items {
        if ui.add_enabled(on, egui::Button::new(label)).clicked() {
            run(se, u, what);
            ui.close();
        }
    }
    ui.separator();
    if ui.add_enabled(any, egui::Button::new(tr("Properties…"))).clicked() {
        se.props = true;
        ui.close();
    }
}

fn symbol_preview(u: &UserSymbol) -> SymbolInst {
    let mut inst = SymbolInst {
        tag: "-K1".into(), label: if u.default_label.is_empty() { "1".into() } else { u.default_label.clone() },
        function_text: u.default_function_text.clone(), values: u.default_values.clone(),
        pins: u.pins.iter().map(|pin| pin.label.clone()).collect(), ..Default::default()
    };
    for prim in &u.prims {
        if let Prim::PropertyBlock(block) = prim {
            for row in &block.rows {
                if let BlockRow::Property(key) = row {
                    inst.values.entry(key.clone()).or_insert_with(|| format!("{{{key}}}"));
                }
            }
        }
    }
    inst
}

/// Wheel, trackpad, two fingers and the pan gesture zoom and pan the canvas; gives
/// whether the canvas is navigated instead of drawn on.
fn navigate(ui: &egui::Ui, se: &mut SymbolEditor, resp: &egui::Response) -> bool {
    let gesture = openecraft_ui::nav::read(ui, resp);
    se.pan += gesture.pan;
    let panning = crate::gestures::get(ui.ctx()).dragged(crate::gestures::MouseAction::PanView, resp, ui.input(|i| i.modifiers));
    if panning {
        se.pan += resp.drag_delta();
    }
    if let (true, Some(at)) = (gesture.zooms(), gesture.at) {
        let before = (at - resp.rect.center() - se.pan) / se.zoom;
        se.zoom = (se.zoom * gesture.zoom).clamp(3.0, 60.0);
        se.pan = at - resp.rect.center() - before * se.zoom;
    }
    let navigating = gesture.touch || (panning && resp.dragged_by(PointerButton::Primary));
    if navigating {
        se.stop_drag();
    }
    navigating
}

/// The grips and the turning handle of the selected element (screen).
fn handles(se: &SymbolEditor, u: &UserSymbol, to_screen: impl Fn(P) -> Pos2) -> Handles {
    let Some(prim) = se.selected(u).filter(|_| se.tool == SymTool::Select).map(|i| &u.prims[i]) else { return Handles::default() };
    let mut turn = symbol_grips::turn_handle(prim);
    // While turning it turns about where it started.
    if let (Some((t, _)), Some((_, base))) = (&se.turning, turn) {
        turn = Some((t.pivot, base));
    }
    Handles::new(symbol_grips::grips(prim), turn, symbol_grips::frame(prim).map_or(0.0, |f| f.angle), to_screen)
}

fn canvas(ui: &mut egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol, under: &[Prim]) {
    let pal = Palette::new(ui.visuals().dark_mode);
    let size = vec2((ui.max_rect().width()).max(320.0), (ui.available_height() - 22.0).clamp(300.0, 900.0));
    let (resp, painter) = ui.allocate_painter(size, Sense::click_and_drag());
    let rect = resp.rect;
    painter.rect_filled(rect, 4.0, pal.paper);
    let navigating = navigate(ui, se, &resp);
    let origin = rect.center() + se.pan;
    let zoom = se.zoom;
    let to_mm = move |s: egui::Pos2| p((s.x - origin.x) / zoom, (s.y - origin.y) / zoom);
    let to_screen = move |q: P| pos2(origin.x + q.x * zoom, origin.y + q.y * zoom);
    // Grid: the step graphics snap to and the 4 mm connection grid.
    let painter = painter.with_clip_rect(rect);
    let (lo, hi) = ((rect.min - origin) / se.zoom, (rect.max - origin) / se.zoom);
    let step = se.step();
    let lines = |from: f32, to: f32| ((from / step).floor() as i64..=(to / step).ceil() as i64).map(move |i| i as f32 * step);
    let major = |v: f32| (v / GRID).round() * GRID - v;
    for x in lines(lo.x, hi.x) {
        let sx = origin.x + x * se.zoom;
        let c = if x.abs() < 1e-4 { pal.frame } else if major(x).abs() < 1e-4 { pal.grid } else { pal.grid.gamma_multiply(0.35) };
        painter.line_segment([pos2(sx, rect.top()), pos2(sx, rect.bottom())], Stroke::new(if x.abs() < 1e-4 { 1.0 } else { 0.5 }, c));
    }
    for y in lines(lo.y, hi.y) {
        let sy = origin.y + y * se.zoom;
        let c = if y.abs() < 1e-4 { pal.frame } else if major(y).abs() < 1e-4 { pal.grid } else { pal.grid.gamma_multiply(0.35) };
        painter.line_segment([pos2(rect.left(), sy), pos2(rect.right(), sy)], Stroke::new(if y.abs() < 1e-4 { 1.0 } else { 0.5 }, c));
    }
    let ptr = resp.hover_pos().map(to_mm);
    se.guide = (None, None);
    let snapped = match (ptr, se.tool) {
        (Some(q), SymTool::Pin) => Some(symlib::snap(q, GRID)),
        (Some(q), SymTool::Select) => Some(symlib::snap(q, se.step())),
        (Some(q), _) => Some(se.place(u, q, &[])),
        (None, _) => None,
    };

    // Keyboard
    if resp.hovered() || resp.has_focus() {
        let (esc, enter) = ui.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter)));
        if (esc || enter) && se.tool == SymTool::Polyline && se.points.len() >= 2 {
            finish_polyline(se, u, false);
        } else if esc {
            if se.start.is_some() || !se.points.is_empty() {
                se.start = None;
                se.points.clear();
            } else {
                se.set_tool(SymTool::Select);
            }
        }
    }
    // The keys of the editor work wherever its pointer is, unless a field is typed in.
    if !ui.ctx().text_edit_focused() {
        if ui.input(|i| i.key_pressed(Key::Delete)) {
            delete_hit(se, u);
        }
        shortcuts(ui, se, u);
    }
    if se.tool != SymTool::Select && crate::gestures::get(ui.ctx()).clicked(crate::gestures::MouseAction::CancelTool, &resp, ui.input(|i| i.modifiers)) {
        if se.tool == SymTool::Polyline && se.points.len() >= 2 {
            finish_polyline(se, u, false);
        } else if se.start.is_some() || !se.points.is_empty() {
            se.start = None;
            se.points.clear();
        } else {
            se.set_tool(SymTool::Select);
        }
    }

    // Mouse (not while fingers navigate)
    let clicked = resp.clicked_by(PointerButton::Primary);
    match (se.tool, snapped) {
        _ if navigating => {}
        (SymTool::Select, _) => {
            select(ui, se, u, &resp, (to_mm, to_screen), (ptr, clicked));
            resp.context_menu(|ui| context_menu(ui, se, u));
        }
        (SymTool::Pin, Some(q)) if clicked => {
            add_pin(se, u, q);
        }
        (SymTool::Text, Some(q)) if clicked => {
            u.prims.push(Prim::Text { pos: q, text: tr("Text").to_string(), size: 2.0, anchor: Anchor::Left, angle: None, color: None });
            se.set_selection(vec![Hit::Prim(u.prims.len() - 1)]);
            // Written at once in its properties.
            se.props = true;
            se.focus_text = true;
            se.set_tool(SymTool::Select);
        }
        (SymTool::AttributeBlock, Some(q)) if clicked => add_block(se, u, q),
        (SymTool::TagField | SymTool::LabelField, Some(q)) if clicked => {
            let kind = if se.tool == SymTool::TagField { FieldKind::Tag } else { FieldKind::Label };
            u.prims.push(Prim::Field { kind, pos: q, size: 2.2, anchor: Anchor::Left, angle: None });
            se.hit = Some(Hit::Prim(u.prims.len() - 1));
        }
        (SymTool::Arc, Some(q)) if clicked => {
            se.points.push(q);
            if se.points.len() == 3 {
                if let Some(pts) = symlib::selection::arc_through(se.points[0], se.points[2], se.points[1], 5.0) {
                    u.prims.push(Prim::Poly { pts, closed: false, fill: false });
                    se.hit = Some(Hit::Prim(u.prims.len() - 1));
                    se.more.clear();
                }
                se.points.clear();
            }
        }
        (SymTool::Polyline, Some(_)) if resp.double_clicked() && se.points.len() >= 2 => finish_polyline(se, u, false),
        (SymTool::Polyline, Some(q)) => pen(ui, se, u, &resp, (q, to_mm)),
        (SymTool::Line | SymTool::Rect | SymTool::Circle, Some(q)) if clicked => match se.start.take() {
            None => se.start = Some(q),
            Some(a) if !a.same(q) => {
                let prim = match se.tool {
                    SymTool::Line => Prim::Line { a, b: q, dashed: false },
                    SymTool::Rect => Prim::Poly { pts: vec![a, p(q.x, a.y), q, p(a.x, q.y)], closed: true, fill: false },
                    _ => Prim::Circle { c: a, r: a.dist(q), fill: false, color:None },
                };
                u.prims.push(prim);
                se.hit = Some(Hit::Prim(u.prims.len() - 1));
            }
            Some(_) => {}
        },
        _ => {}
    }

    // Drawing
    let mut d = EguiDraw { painter: &painter, origin, zoom: se.zoom, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
    let inst = symbol_preview(u);
    if !under.is_empty() {
        let mut g = EguiDraw { painter: &painter, origin, zoom: se.zoom, pal: &pal, force: Some(Ink::Ghost), mirror: None, textures: None, links: Vec::new() };
        render::draw_prims(&mut g, under, &inst, Ink::Ghost);
    }
    render::draw_prims(&mut d, &u.prims, &inst, Ink::Line);
    let sel = se.selection();
    for h in &sel {
        if let Hit::Prim(i) = h {
            if let Some(prim) = u.prims.get(*i) {
                render::draw_prims(&mut d, std::slice::from_ref(prim), &inst, Ink::Selected);
                // The handles of a curve stand off its points.
                if let Prim::Curve { pts, handles, .. } = prim {
                    for (a, h) in pts.iter().zip(handles) {
                        for k in h.iter().filter(|k| !k.same(*a)) {
                            d.line(*a, *k, 0.1, Ink::Selected, false);
                        }
                    }
                }
            }
        }
    }
    draw_handles(ui, se, u, &painter, &pal, to_screen, resp.hover_pos());
    draw_group_frame(ui, se, u, &painter, &pal, (&resp, to_screen));
    for (i, pin) in u.pins.iter().enumerate() {
        let ink = if sel.contains(&Hit::Pin(i)) { Ink::Selected } else { Ink::Pin };
        d.circle(pin.pos, 0.7, 0.2, ink, false);
        d.text(pin.pos + p(1.0, -0.9), &pin.label, 1.6, Anchor::Left, VAnchor::Middle, Ink::CrossRef);
    }
    previews(se, &painter, &pal, (origin, rect, ptr, snapped), to_screen);
    if let (Some(q), true) = (snapped, se.tool != SymTool::Select) {
        let c = pos2(origin.x + q.x * se.zoom, origin.y + q.y * se.zoom);
        painter.circle_stroke(c, 3.0, Stroke::new(1.0, pal.ghost));
    }
    if let Some(q) = ptr {
        painter.text(rect.left_top() + vec2(6.0, 6.0), egui::Align2::LEFT_TOP, format!("x {:.1}  y {:.1} mm", q.x, q.y), egui::FontId::monospace(11.0), pal.frame);
    }
}

/// The frame of a selection of several elements and its turning handle.
fn draw_group_frame(ui: &egui::Ui, se: &SymbolEditor, u: &UserSymbol, painter: &egui::Painter, pal: &Palette, (resp, to_screen): (&egui::Response, impl Fn(P) -> Pos2)) {
    if let Some((r, handle)) = group_frame(se, u, to_screen).filter(|_| se.tool == SymTool::Select) {
        let stroke = Stroke::new(1.0, pal.selected);
        painter.add(egui::Shape::dashed_line(&[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()], stroke, 5.0, 3.0));
        painter.line_segment([pos2(r.center().x, r.top()), handle], stroke);
        let hot = resp.hover_pos().is_some_and(|h| h.distance(handle) <= 8.0) || se.group_turn.is_some();
        painter.circle(handle, if hot { 6.0 } else { 4.5 }, if hot { pal.selected } else { pal.paper }, stroke);
        if hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Alias);
        }
    }
}

/// The element being drawn, the selection frame and the alignment lines.
fn previews(se: &SymbolEditor, painter: &egui::Painter, pal: &Palette, (origin, rect, ptr, snapped): (Pos2, egui::Rect, Option<P>, Option<P>), to_screen: impl Fn(P) -> Pos2) {
    let mut g = EguiDraw { painter, origin, zoom: se.zoom, pal, force: Some(Ink::Ghost), mirror: None, textures: None, links: Vec::new() };
    if let (Some(a), Some(q)) = (se.start, snapped) {
        match se.tool {
            SymTool::Line => g.line(a, q, 0.25, Ink::Ghost, false),
            SymTool::Rect => g.rect(a, q, 0.25, Ink::Ghost, false),
            SymTool::Circle => g.circle(a, a.dist(q), 0.25, Ink::Ghost, false),
            _ => {}
        }
    }
    if let Some(q) = snapped {
        match (se.tool, se.points.as_slice()) {
            (SymTool::Arc, [a]) => g.line(*a, q, 0.25, Ink::Ghost, false),
            (SymTool::Arc, [a, b]) => {
                if let Some(pts) = symlib::selection::arc_through(*a, q, *b, 5.0) {
                    g.poly(&pts, false, 0.25, Ink::Ghost, false);
                }
            }
            (SymTool::Polyline, [_, ..]) => {
                let mut pts = se.points.clone();
                let mut handles = se.handles.clone();
                if !se.pulling {
                    pts.push(q);
                    handles.push([q, q]);
                }
                g.poly(&openecraft_core::symbols::curve_points(&pts, &handles, false, 16), false, 0.25, Ink::Ghost, false);
                for (a, h) in pts.iter().zip(&handles) {
                    for k in h.iter().filter(|k| !k.same(*a)) {
                        g.line(*a, *k, 0.1, Ink::Ghost, false);
                        g.circle(*k, 0.4, 0.1, Ink::Ghost, false);
                    }
                }
            }
            _ => {}
        }
    }
    if let (Some(a), Some(q)) = (se.band, ptr) {
        let r = egui::Rect::from_two_pos(to_screen(a), to_screen(q));
        painter.rect(r, 0.0, pal.selected.gamma_multiply(0.08), Stroke::new(1.0, pal.selected), egui::StrokeKind::Inside);
    }
    let guide = Stroke::new(1.0, pal.selected.gamma_multiply(0.6));
    if let Some(x) = se.guide.0 {
        let sx = to_screen(p(x, 0.0)).x;
        painter.add(egui::Shape::dashed_line(&[pos2(sx, rect.top()), pos2(sx, rect.bottom())], guide, 4.0, 4.0));
    }
    if let Some(y) = se.guide.1 {
        let sy = to_screen(p(0.0, y)).y;
        painter.add(egui::Shape::dashed_line(&[pos2(rect.left(), sy), pos2(rect.right(), sy)], guide, 4.0, 4.0));
    }
}

/// The grips and the turning handle of the selected element, the one under the pointer
/// `hover` or dragged filled and larger, and the pointer telling what they do.
fn draw_handles(ui: &egui::Ui, se: &SymbolEditor, u: &UserSymbol, painter: &egui::Painter, pal: &Palette, to_screen: impl Fn(P) -> Pos2, hover: Option<Pos2>) {
    let h = handles(se, u, to_screen);
    let dragging = se.grip.as_ref().map(|(g, _)| Handle::Grip(g.grip)).or(se.turning.as_ref().map(|_| Handle::Turn));
    let hover_handle = hover.filter(|_| se.drag.is_none() && dragging.is_none()).and_then(|s| h.hit(s));
    h.cursor(ui.ctx(), hover_handle, dragging);
    let turning = se.turning.as_ref().zip(hover).map(|((_, t), s)| (s, t.deg));
    h.draw(painter, (pal.selected, pal.paper), dragging.or(hover_handle), turning);
}

/// The frame of a selection of several elements and its turning handle (screen).
fn group_frame(se: &SymbolEditor, u: &UserSymbol, to_screen: impl Fn(P) -> Pos2) -> Option<(egui::Rect, Pos2)> {
    let sel = se.selection();
    if sel.len() < 2 {
        return None;
    }
    let r = symlib::selection::frame(u, &sel)?;
    let rect = egui::Rect::from_two_pos(to_screen(r.min), to_screen(r.max));
    Some((rect, pos2(rect.center().x, rect.top() - 18.0)))
}

/// The angle of `q` about `c` in degrees, as `P::turned` counts them.
fn angle_about(c: P, q: P) -> f32 {
    -(q.y - c.y).atan2(q.x - c.x).to_degrees()
}

/// The select tool: the turning handle and the grips of the selected element; else the
/// element or connection point under the pointer, dragged with the others selected
/// (Ctrl + click adds it to the selection or takes it out); on an empty place a frame
/// selects what lies inside it.
fn select(ui: &egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol, resp: &egui::Response, (to_mm, to_screen): (impl Fn(Pos2) -> P + Copy, impl Fn(P) -> Pos2 + Copy), (ptr, clicked): (Option<P>, bool)) {
    let tol = 6.0 / se.zoom;
    let ctrl = ui.input(|i| i.modifiers.command);
    if resp.drag_started_by(PointerButton::Primary) {
        if let Some(s) = ui.input(|i| i.pointer.press_origin()) {
            let q = to_mm(s);
            // The turning handle and the grips of the selected element first.
            // The turning handle of a selection of several elements first.
            if group_frame(se, u, to_screen).is_some_and(|(_, h)| h.distance(s) <= 8.0) {
                let sel = se.selection();
                if let Some(r) = symlib::selection::frame(u, &sel) {
                    se.group_turn = Some((symlib::selection::copy(u, &sel), r.center(), angle_about(r.center(), q)));
                }
                return;
            }
            match (se.selected(u).filter(|_| se.more.is_empty()), handles(se, u, to_screen).hit(s)) {
                (Some(i), Some(Handle::Turn)) => se.turning = symbol_grips::start_turn(&u.prims[i]).map(|t| (t.clone(), Turn::new(t.pivot, q))),
                (Some(i), Some(Handle::Grip(g))) => se.grip = symbol_grips::grab(&u.prims[i], g).map(|g| (g, None)),
                _ => match symlib::hit(u, q, tol) {
                    Some(h) => {
                        if ctrl {
                            let mut sel = se.selection();
                            symlib::selection::toggle(&mut sel, h);
                            se.set_selection(sel);
                        } else if !se.selection().contains(&h) {
                            se.set_selection(vec![h]);
                        }
                        let pins = se.selection().iter().any(|h| matches!(h, Hit::Pin(_)));
                        se.drag = Some(symlib::snap(q, if pins { GRID } else { se.step() }));
                    }
                    None => {
                        if !ctrl {
                            se.set_selection(Vec::new());
                        }
                        se.band = Some(q);
                    }
                },
            }
        }
    }
    if let (Some((from, pivot, start)), Some(q)) = (se.group_turn.clone(), resp.interact_pointer_pos().map(to_mm)) {
        // Steps of 15°, free with Alt.
        let mut deg = start - angle_about(pivot, q);
        if !ui.input(|i| i.modifiers.alt) {
            deg = (deg / 15.0).round() * 15.0;
        }
        let sel = se.selection();
        symlib::selection::turn(u, &sel, &from, pivot, deg);
        if resp.drag_stopped() {
            se.stop_drag();
        }
        return;
    }
    if let (Some(i), Some(q)) = (se.selected(u), resp.interact_pointer_pos().map(to_mm)) {
        if se.grip.is_some() {
            let at = se.place(u, q, &[Hit::Prim(i)]);
            if let Some((g, last)) = &mut se.grip {
                if *last != Some(at) {
                    symbol_grips::drag(&mut u.prims[i], g, at);
                    *last = Some(at);
                }
            }
        }
        if let Some((t, turn)) = &mut se.turning {
            if let Some(deg) = turn.to(ui.input(|i| i.modifiers.alt), t.pivot, q) {
                symbol_grips::turn(&mut u.prims[i], t, deg);
            }
        }
    }
    if let (Some(last), Some(q)) = (se.drag, resp.interact_pointer_pos().map(to_mm)) {
        let sel = se.selection();
        let pins = sel.iter().any(|h| matches!(h, Hit::Pin(_)));
        let q = symlib::snap(q, if pins { GRID } else { se.step() });
        let d = q - last;
        if d.x != 0.0 || d.y != 0.0 {
            symlib::selection::shift(u, &sel, d);
            se.drag = Some(q);
        }
    }
    if resp.drag_stopped() {
        if let (Some(a), Some(b)) = (se.band.take(), resp.interact_pointer_pos().map(to_mm).or(ptr)) {
            let frame = openecraft_core::geom::R { min: p(a.x.min(b.x), a.y.min(b.y)), max: p(a.x.max(b.x), a.y.max(b.y)) };
            let mut sel = if ctrl { se.selection() } else { Vec::new() };
            for h in symlib::selection::inside(u, frame) {
                if !sel.contains(&h) {
                    sel.push(h);
                }
            }
            se.set_selection(sel);
        }
        se.stop_drag();
    }
    // A double click on a text: written in its properties.
    if resp.double_clicked() {
        if let Some(Hit::Prim(i)) = ptr.and_then(|q| symlib::hit(u, q, tol)) {
            if matches!(u.prims.get(i), Some(Prim::Text { .. })) {
                se.set_selection(vec![Hit::Prim(i)]);
                se.props = true;
                se.focus_text = true;
            }
        }
    }
    if clicked {
        let h = ptr.and_then(|q| symlib::hit(u, q, tol));
        match (h, ctrl) {
            (Some(h), true) => {
                let mut sel = se.selection();
                symlib::selection::toggle(&mut sel, h);
                se.set_selection(sel);
            }
            (h, _) => se.set_selection(h.into_iter().collect()),
        }
    }
    // A right click on an element not selected selects it for the context menu.
    if resp.secondary_clicked() {
        if let Some(h) = ptr.and_then(|q| symlib::hit(u, q, tol)) {
            if !se.selection().contains(&h) {
                se.set_selection(vec![h]);
            }
        }
    }
}

fn add_block(se: &mut SymbolEditor, u: &mut UserSymbol, pos: P) {
    u.prims.push(Prim::PropertyBlock(PropertyBlock {
        rows: vec![BlockRow::Field(FieldKind::FunctionText), BlockRow::Property("part.number".into()), BlockRow::Property("function.manufacturer".into())],
        pos, step: p(0., 3.), size: 2.5, anchor: Anchor::Left, angle: 0., align: BlockAlign::Start, color: None,
    }));
    se.hit = Some(Hit::Prim(u.prims.len() - 1));
}

fn add_pin(se: &mut SymbolEditor, u: &mut UserSymbol, pos: P) {
    if !u.pins.iter().any(|pin| pin.pos.same(pos)) {
        u.pins.push(UserPin { pos, label: symlib::next_pin_label(u), internal: false });
        se.hit = Some(Hit::Pin(u.pins.len() - 1));
    }
}
