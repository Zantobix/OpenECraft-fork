//! Symbol editor: user symbols of the project (graphics, connection points,
//! function), copies of built-in symbols and symbol library files.

use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use crate::editor::{EguiDraw, Palette};
use openecraft_core::geom::{p, P, GRID};
use openecraft_core::families::schema::ElementKind;
use openecraft_core::grips::symbol as symbol_grips;
use openecraft_core::letter_codes;
use openecraft_core::model::SymbolInst;
use openecraft_core::model::Project;
use openecraft_core::properties::{self, ObjectClass};
use openecraft_core::render::{self, Draw, Ink, VAnchor};
use openecraft_core::symbols::{self, Anchor, BlockAlign, BlockRow, FieldKind, Func, PictureSource, PlcPoint, Prim, PropertyBlock};
use openecraft_core::symlib::{self, Hit, UserPin, UserSymbol};
use crate::handles::{Handle, Handles, Turn};
use egui::{pos2, vec2, Key, PointerButton, Pos2, RichText, Sense, Stroke};

pub mod family;
pub mod library;
pub mod marks;
pub mod memo;
pub use family::{Doc, Row, View};

/// A connection point with its name (review R38.18): the ring in `ring` (red), the name in
/// the colour of text, on the drawing area and in the pictures alike.
pub fn pin_drawn(d: &mut dyn Draw, q: P, label: &str, (r, size): (f32, f32), ring: Ink) {
    d.circle(q, r, 0.2, ring, false);
    d.text(q + p(1.0, -0.9), label, size, Anchor::Left, VAnchor::Middle, Ink::Text);
}
pub use library::Library;


#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SymTool {
    #[default]
    Select,
    Direct,
    Line,
    Rect,
    Ellipse,
    Arc,
    Polyline,
    Text,
    Pin,
    TagField,
    LabelField,
    AttributeBlock,
    PartPicture,
}

impl SymTool {
    /// A large button in the ribbon (the fields and the attribute block are small ones).
    pub fn large(self) -> bool {
        !matches!(self, SymTool::TagField | SymTool::LabelField | SymTool::AttributeBlock)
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
            SymTool::Polyline => Icon::Polyline,
            SymTool::Text => Icon::Text,
            SymTool::Pin => Icon::Pins,
            SymTool::TagField => Icon::SpecialText,
            SymTool::LabelField => Icon::PathText,
            SymTool::AttributeBlock => Icon::Table,
            SymTool::PartPicture => Icon::Image,
        }
    }

    /// The key that picks the tool, as in drawing programs (V, A, P, T, M, L and the
    /// backslash).
    pub fn key(self) -> Option<(Key, &'static str)> {
        Some(match self {
            SymTool::Select => (Key::V, "V"),
            SymTool::Direct => (Key::A, "A"),
            SymTool::Polyline => (Key::P, "P"),
            SymTool::Text => (Key::T, "T"),
            SymTool::Rect => (Key::M, "M"),
            SymTool::Ellipse => (Key::L, "L"),
            SymTool::Line => (Key::Backslash, "\\"),
            _ => return None,
        })
    }

    pub const ALL: [(SymTool, &'static str, &'static str); 13] = [
        (SymTool::Select, tr_const!("⬉ Select"), tr_const!("Select whole elements and drag them; around the selection a frame: its grips stretch it (Shift: evenly, Alt: from the middle), its round handle turns it. Ctrl + click adds to the selection, dragging on an empty place draws a frame; Del deletes, Ctrl + C / X / V / D / A copy, cut, paste, duplicate, select all; right click: menu")),
        (SymTool::Direct, tr_const!("Direct selection"), tr_const!("Click an element to show its points: drag a point, or a round handle of a curve to bend it (Alt: the handle alone, without its opposite one)")),
        (SymTool::Line, tr_const!("— Line"), tr_const!("Click start and end point")),
        (SymTool::Rect, tr_const!("☐ Rect"), tr_const!("Drag a frame or click two corners; Shift: a square, Alt: from the middle")),
        (SymTool::Ellipse, tr_const!("Ellipse"), tr_const!("Drag a frame or click two corners; Shift: a circle, Alt: from the middle")),
        (SymTool::Arc, tr_const!("Arc"), tr_const!("Click start and end point, then a point the arc passes through")),
        (SymTool::Polyline, tr_const!("Free curve"), tr_const!("Click for a corner, click and drag for a round point with handles; double click, Enter or right click ends it, a click on the first point closes it. With Direct selection the points and handles are dragged")),
        (SymTool::Text, tr_const!("T Text"), tr_const!("Click to place a text; it is written in its properties (double click on a text: change it)")),
        (SymTool::Pin, tr_const!("• Connection point"), tr_const!("Click on the 4 mm grid")),
        (SymTool::TagField, tr_const!("Tag field"), tr_const!("Position of the device tag (instead of the tag block)")),
        (SymTool::LabelField, tr_const!("Label field"), tr_const!("Position of the label (terminal number, address …)")),
        (SymTool::AttributeBlock, tr_const!("Attribute block"), tr_const!("Click to place an attribute block with flowing property rows")),
        (SymTool::PartPicture, tr_const!("Part picture"), tr_const!("Click two corners of the area the picture of the device's part fills")),
    ];
}

/// The level of the editor (concept v2 0.1, review R43.2): how much of the one model of a
/// family it shows. Switched in the top right corner at any time, nothing lost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// A simple symbol: the base form, no conditions, no layers.
    Basic,
    /// Layers as a view: a value shows, hides and adds things, changes values of them.
    #[default]
    Advanced,
    /// A condition on every thing and field, groups.
    Expert,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Basic, Level::Advanced, Level::Expert];

    /// The rank of the level in the description of the families (`schema::BASIC` …).
    pub fn rank(self) -> u8 {
        self as u8
    }

    /// The level of rank `rank` of the element table (Expert above the highest).
    pub fn of_rank(rank: u8) -> Self {
        Self::ALL.into_iter().find(|l| l.rank() == rank).unwrap_or(Self::Expert)
    }

    pub fn title(self) -> &'static str {
        match self {
            Level::Basic => tr_const!("Basic"),
            Level::Advanced => tr_const!("Advanced"),
            Level::Expert => tr_const!("Expert"),
        }
    }

    /// Its key as a family stores it (`DeviceFamily::level`, review R48: the level is chosen
    /// when the family is made and kept with it).
    pub fn key(self) -> &'static str {
        match self {
            Level::Basic => "basic",
            Level::Advanced => "advanced",
            Level::Expert => "expert",
        }
    }

    pub fn from_key(key: &str) -> Option<Level> {
        Level::ALL.into_iter().find(|l| l.key() == key.trim())
    }

    /// Whether it offers edit context `c` (the table of the levels, B3.4): a condition on the
    /// number (`count > 1`) is a rule, offered only where rules are (B3.8, R53.14).
    pub fn offers(self, c: openecraft_core::families::schema::Context) -> bool {
        openecraft_core::families::schema::offers(self.key(), c)
    }

    pub fn tip(self) -> &'static str {
        match self {
            Level::Basic => tr_const!("A simple symbol: the base form only, without parameters, layers and conditions"),
            Level::Advanced => tr_const!("Layers: a value of a parameter shows, hides and adds elements and changes their settings; what only Expert can say is shown read only"),
            Level::Expert => tr_const!("A condition on every element and every setting, groups with a condition, the overview of the conditions"),
        }
    }
}

pub struct SymbolEditor {
    pub open: bool,
    /// The level shown (concept v2 0.1) and the family or symbol it was raised for when
    /// opened (raised as far as it needs, never lowered by itself).
    pub level: Level,
    pub level_for: String,
    /// The 3D view is orthographic (concept v2 0.7, review R43.3) instead of in perspective.
    pub orthographic: bool,
    /// The tool Connection of the 3D view (concept v2 0.5, review R43.12): a click on the
    /// model sets a new connection there.
    pub connection_tool: bool,
    /// A connection point set with the tool Connection in the schematic symbol of a family:
    /// its name, for the connection to be added to the family's list.
    pub new_pin: Option<String>,
    /// The fallback image of the selected part picture is to be chosen (a file dialog).
    pub pick_picture: bool,
    /// The key of a block property whose format is to be edited (the format dialog).
    pub edit_format: Option<String>,
    /// A picture or SVG drawing to choose for a new symbol (the start page's *From image…*).
    pub pick_image: bool,
    /// The bodies of the family's 3D model chosen (B13.8): the one whose properties are shown
    /// and the further ones.
    pub bodies: openecraft_parts::chosen::Chosen<usize>,
    /// A change of the bodies asked for by the ribbon's tab 3D, done by the list.
    pub body_op: Option<family::bodies::BodyOp>,
    /// The image chosen for it, put in when the part picture is next shown.
    pub picture: Option<openecraft_core::document::Document>,
    /// The edited device family or symbol.
    pub doc: Doc,
    /// The drawing shown: 3D model, installation plan or schematic.
    pub view: View,
    /// The edited row: the common graphics, a variant or an option.
    pub row: Row,
    /// The variant looked at (empty: the first).
    pub look: String,
    /// The options shown in the drawing.
    pub shown: Vec<String>,
    /// The properties window is open.
    pub props: bool,
    /// Key being typed in the properties window, for the row it belongs to.
    pub key_buf: Option<(Row, String)>,
    pub tool: SymTool,
    pub start: Option<P>,
    /// The elements chosen on a drawing (B13.8, the same kind of choice as `bodies`).
    pub drawn: openecraft_parts::chosen::Chosen<Hit>,
    /// Pointer position of the running drag (symbol coordinates, snapped).
    pub drag: Option<P>,
    /// The grip of the selected element being dragged and the grid point it was last
    /// dragged to.
    pub grip: Option<(symbol_grips::Grab, Option<P>)>,
    /// The selected element being turned.
    pub turning: Option<(symbol_grips::Turning, Turn)>,
    /// Pixels per millimetre.
    pub zoom: f32,
    /// Where the symbol origin lies from the middle of the canvas, in pixels.
    pub pan: egui::Vec2,
    /// What was chosen in the structure, to be brought into view on the drawing area (B11.2).
    pub reveal: Option<family::structure::Reveal>,
    /// Start of a selection frame being drawn (symbol coordinates).
    pub band: Option<P>,
    /// Elements copied.
    pub clip: symlib::selection::Clip,
    /// Points of a curve (or the first two of an arc) being drawn, the handles of the
    /// curve's points and whether the last one is being dragged out.
    pub points: Vec<P>,
    pub handles: Vec<[P; 2]>,
    pub pulling: bool,
    /// Handles being pulled out of a corner of a curve (both follow, whatever Alt says).
    pub pulling_out: bool,
    /// Step graphics snap to; `None`: chosen by the zoom.
    pub snap: Option<f32>,
    /// Points line up with those of other elements.
    pub guides: bool,
    /// Alignment lines shown (x, y).
    pub guide: (Option<f32>, Option<f32>),
    /// The symbol library file being opened goes into the library (not the project).
    pub into_library: bool,
    /// Placed in the schematic once the editor is closed (the old editor's "Place in
    /// schematic"): taken into the project already.
    pub place_after: Option<Doc>,
    /// Symbols of the open project opened in the editor (Take from the project, Edit symbol
    /// on a placed one): saved, their changes go back into the project (the old editor
    /// edited the project's symbols directly).
    pub from_project: std::collections::BTreeSet<String>,
    /// The editor is shown in a window of its own (the main window shows the project,
    /// locked); else it takes the main window.
    pub windowed: bool,
    /// The text field of the selected text takes the keys (a text just placed).
    pub focus_text: bool,
    /// The variant or option whose name is typed on its card: the name so far, and whether
    /// the field is still to get the keyboard.
    pub renaming: Option<(Row, String, bool)>,
    /// An option is edited over all variants at once.
    pub union: bool,
    /// The help window is open.
    pub help: bool,
    /// The dialog New parameter is open with what it asks so far (concept v2, Mock 26).
    pub new_parameter: Option<openecraft_core::families::drawings::NamedParameter>,
    /// The dialog New in the library is open (Mock 25): the name so far and the family it
    /// builds on (empty: none).
    pub new_entry: Option<family::NewEntry>,
    /// What the parts of the level Expert keep between frames (review R49).
    pub expert: family::expert::ExpertState,
    /// The topic the help shows (review R43.8).
    pub help_topic: family::HelpTopic,
    /// The grey element of a variant right clicked while an option is edited.
    pub ghost_pick: Option<openecraft_core::symbols::layers::Element>,
    /// Hide (`false`) or change (`true`) the picked grey element, asked in the properties.
    pub ghost_ask: Option<bool>,
    /// The panes at the right (the parameters, R34.8) in their tabs, and those floating
    /// as windows.
    pub side_tree: egui_tiles::Tree<family::SidePane>,
    pub side_float: Vec<family::SidePane>,
    /// Width of the panel at the right (dragged at its edge).
    pub side_width: f32,
    /// The pane at the left (the structure: bodies, elements, R33.7, with the settings of
    /// what is chosen below the list, R34.8), whether it floats as
    /// a window or was closed, and its width.
    pub left_tree: egui_tiles::Tree<family::SidePane>,
    pub left_float: bool,
    pub left_closed: bool,
    pub left_width: f32,
    /// The next click on the 3D model sets the zero point of the family (R33.3).
    /// Arrange › Group in the tab 2D (concept v2 0.5): the element chosen goes into a new
    /// group, done where its properties are shown.
    pub group_request: bool,
    /// A command of the ribbon on the selection of a drawing (Rotate, Mirror, …), done by
    /// the canvas that holds the drawing.
    pub do_request: Option<Do>,
    /// View › Fit of the ribbon, done by the view shown.
    pub fit_request: bool,
    /// The zero point chosen in the structure (concept v2 0.7, review R44.1): its
    /// properties are shown.
    pub zero_chosen: bool,
    /// The layer edited in words, as the bar over the drawing area says it (none: the base
    /// form); the menus of the drawing area name it ("Hide with IP55").
    pub row_name: Option<String>,
    /// The layers the element chosen can go to, for the menu of the drawing area
    /// ("Visible when", Mock e29), and the one picked there (done by the properties).
    pub conditions_offered: Vec<(String, family::ConditionTarget)>,
    pub condition_ask: Option<family::ConditionTarget>,
    /// The values an element of the base form can be changed or hidden with from the menu
    /// of the drawing area (key of the layer, name), and the one picked (change: true).
    pub values_offered: Vec<(String, String)>,
    pub value_ask: Option<(String, bool)>,
    /// The plan symbol is mounted on a wall (or the drawing is no family's): the wall is drawn
    /// as the mounting aid (review R46.8: none for a device on the ceiling or the floor).
    pub on_wall: bool,
    pub zero_pick: bool,
    /// The layer of a value edited in a drawing: the tool Zero point sets its zero point,
    /// not that of the drawing (review R43.7).
    pub zero_layer: Option<usize>,
    /// The preview (review R37.12): the device as it is inserted, with its own colours,
    /// mounting and number of pieces.
    pub preview: family::Preview,
    /// What the drawing area shows besides what is edited (R37.11, R37.15).
    pub canvas: family::Canvas,
    /// Where the preview is: a window of its own, or docked at the left or right (R36.3).
    pub preview_dock: family::PreviewDock,
    /// The tool Move of the 3D view (R36.9): the arrows of the body chosen are shown and
    /// dragged; else a click only chooses a body.
    pub moving: bool,
    /// The preview is open (R35.9), and turned with the 3D view (`preview_linked`).
    pub preview_window: bool,
    pub preview_linked: bool,
    /// The values the preview shows, chosen in its menu (review R40.2): the family they are
    /// of and its values; none: those of the base configuration with the value edited.
    pub preview_values: Option<(String, Vec<String>)>,
    /// The elements of the base form the rules hide with the values of the preview (review
    /// R50.11: 2D as 3D, drawn pale with "Show the unseen pale", else not).
    pub hidden_2d: Vec<usize>,
    /// The elements of the layers of the number in the context of the drawing area (review
    /// R41.4): their place among the elements drawn under, the key of their layer and their
    /// index there.
    pub count_under: Vec<(usize, String, usize)>,
    /// Where the elements of the base form drawn as the own ones begin among those drawn
    /// under (concept v2 0.4: the common graphics and what is repeated without a condition,
    /// whichever of them is edited); a click on one edits it (key empty: the common graphics).
    pub peer_from: Option<usize>,
    /// One of them clicked: edited on its layer next.
    pub count_pick: Option<(String, usize)>,
    /// The connection chosen in the 3D view (review R41.2): its place in the list of the
    /// family's connections; its point is moved by its arrows.
    pub connection: Option<usize>,
    /// The place of the connection point chosen when its arrow began to be dragged (R34.13).
    pub body_drag: Option<[f32; 3]>,
    /// The body chosen in the structure is to be brought into view in 3D (B11.2, as `reveal`).
    pub reveal_body: bool,
    /// The places of the bodies chosen when a drag of them began (B13.8: they move together).
    pub drag_starts: Vec<(usize, [f32; 3])>,
    /// Closing was asked with unsaved changes: save, discard or stay.
    pub closing: bool,
    /// The window is to close (`Some(restart)`) once the question of `closing` is answered by
    /// saving or discarding.
    pub quit_after: Option<bool>,
    /// Where a move of the selection started: the pointer and the corner of the elements,
    /// which is what lands on the grid.
    pub drag_origin: Option<(P, P)>,
    /// Graphic elements deleted in the drawing (their indices, highest first), for the
    /// elements options hide to follow.
    pub deleted: Vec<usize>,
    /// While a value is edited: from which element on the elements of its layer on the
    /// drawing area are those of others it changes (review R38.10), marked so.
    pub changed_from: Option<usize>,
    /// The selection being turned as a whole: as it was, the middle it turns about and
    /// the turn of the pointer.
    pub group_turn: Option<(symlib::selection::Clip, P, Turn)>,
    /// The selection being stretched by a grip of its frame: as it was, the frame and the grip.
    pub scaling: Option<(symlib::selection::Clip, openecraft_core::geom::R, (i8, i8))>,
}

/// Size of the drawing canvas in pixels a new symbol is fitted into.
pub const CANVAS: egui::Vec2 = vec2(400.0, 340.0);

/// The smallest and largest zoom of the canvas (pixels per millimetre); review R35.8: up
/// to 400, so that small details of a symbol (0.1 mm) can be seen and grabbed.
pub const ZOOM: (f32, f32) = (3.0, 400.0);

/// Zoom `zoom` changed by `factor`, kept within [`ZOOM`].
pub fn zoomed(zoom: f32, factor: f32) -> f32 {
    (zoom * factor).clamp(ZOOM.0, ZOOM.1)
}

impl Default for SymbolEditor {
    fn default() -> Self {
        SymbolEditor { open: false, level: Level::Advanced, level_for: String::new(), orthographic: true, connection_tool: false, new_pin: None, pick_picture: false, edit_format: None, pick_image: false, bodies: Default::default(), body_op: None, picture: None, doc: Doc::None, view: View::Schematic, row: Row::Base, look: String::new(), shown: Vec::new(), props: false, key_buf: None, tool: SymTool::Select, start: None, drawn: Default::default(), drag: None, grip: None, turning: None, zoom: 12.0, pan: egui::Vec2::ZERO, reveal: None, band: None, clip: Default::default(), points: Vec::new(), handles: Vec::new(), pulling: false, pulling_out: false, snap: None, guides: true, guide: (None, None), into_library: false, place_after: None, from_project: Default::default(), windowed: false, focus_text: false, group_turn: None, scaling: None, renaming: None, union: false, help: false, new_parameter: None, new_entry: None, expert: Default::default(), help_topic: family::HelpTopic::Families, ghost_pick: None, ghost_ask: None, closing: false, quit_after: None, side_tree: family::side_tree(), side_float: Vec::new(), side_width: 340.0, left_tree: family::left_tree(), left_float: false, left_closed: false, left_width: 340.0, preview: family::Preview::default(), canvas: family::Canvas::default(), preview_dock: family::PreviewDock::Float, moving: false, preview_window: false, preview_linked: false, preview_values: None, hidden_2d: Vec::new(), count_under: Vec::new(), peer_from: None, count_pick: None, connection: None, body_drag: None, drag_starts: Vec::new(), reveal_body: false, zero_pick: false, group_request: false, do_request: None, fit_request: false, zero_chosen: false, row_name: None, conditions_offered: Vec::new(), condition_ask: None, values_offered: Vec::new(), value_ask: None, on_wall: true, zero_layer: None, drag_origin: None, deleted: Vec::new(), changed_from: None }
    }
}

impl SymbolEditor {
    /// The kind of element a connection point of the drawing edited is (B1.13): the line stub
    /// in the installation plan symbol of a family, a connection point anywhere else.
    pub fn pin_kind(&self) -> ElementKind {
        let plan = matches!(self.doc, family::Doc::Family(_)) && self.view.drawing() == Some(openecraft_core::families::drawings::Drawing::Plan);
        if plan { ElementKind::LineStub } else { ElementKind::Connection }
    }

    /// Whether the mark of the zero point is seen (B27.4): while the tool picks it or it is
    /// chosen, on the drawing and on the model alike.
    pub fn zero_seen(&self) -> bool {
        self.zero_pick || self.zero_chosen
    }

    /// Zooms and pans the canvas so that the symbol `u` fills most of it.
    pub fn fit(&mut self, u: &UserSymbol) {
        let b = symbols::bounds_of(&u.prims, u.pins.iter().map(|pin| pin.pos));
        let (w, h) = (b.max.x - b.min.x, b.max.y - b.min.y);
        self.zoom = (CANVAS.x * 0.8 / w.max(1.0)).min(CANVAS.y * 0.8 / h.max(1.0)).clamp(3.0, 60.0);
        self.pan = -vec2(b.min.x + b.max.x, b.min.y + b.max.y) * 0.5 * self.zoom;
    }

    /// Opens the editor on a device family.
    pub fn edit_family(&mut self, key: &str) {
        self.open = true;
        self.doc = Doc::Family(key.to_string());
        self.row = Row::Family;
    }

    /// True while a drag is running (the symbol is registered when it ends).
    pub fn busy(&self) -> bool {
        self.drag.is_some() || self.grip.is_some() || self.turning.is_some() || self.group_turn.is_some() || self.scaling.is_some() || self.body_drag.is_some() || !self.drag_starts.is_empty()
    }

    pub fn stop_drag(&mut self) {
        self.drag_origin = None;
        self.pulling_out = false;
        self.group_turn = None;
        self.scaling = None;
        self.drag = None;
        self.grip = None;
        self.turning = None;
    }

    /// The selected graphic element.
    pub fn selected(&self, u: &UserSymbol) -> Option<usize> {
        match self.drawn.first {
            Some(Hit::Prim(i)) if i < u.prims.len() => Some(i),
            _ => None,
        }
    }

    pub fn set_tool(&mut self, t: SymTool) {
        self.tool = t;
        self.start = None;
        self.points.clear();
    }

    /// The selected elements.
    pub fn selection(&self) -> Vec<Hit> {
        self.drawn.all()
    }

    /// The level Expert is shown (by the rank of the description, S4).
    pub fn expert(&self) -> bool {
        self.level.rank() == openecraft_core::families::schema::EXPERT
    }

    /// The bodies chosen in the 3D view, the one whose properties are shown first (B13.8).
    pub fn chosen_bodies(&self) -> Vec<usize> {
        self.bodies.all()
    }

    /// Chooses the bodies `list` in the 3D view, the first shown in the properties.
    pub fn set_bodies(&mut self, list: Vec<usize>) {
        self.bodies.set(list);
    }

    pub fn set_selection(&mut self, sel: Vec<Hit>) {
        self.drawn.set(sel);
    }

    /// The step graphics snap to and the grid shows: the chosen one, or the one of the zoom
    /// (B14.1, the same source as in 3D).
    pub fn step(&self) -> f32 {
        openecraft_parts::step::chosen(self.snap, Some(self.zoom))
    }

    /// `q` snapped to the step and, when wanted, lined up with the points of the other
    /// elements; remembers the alignment lines to show.
    pub fn place(&mut self, u: &UserSymbol, q: P, skip: &[Hit]) -> P {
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

/// The menu of the grid, the same in 2D and 3D (B14): the step of dragging, the arrow keys
/// and the grid, and whether the grid is drawn; `now` is the step the drawing area takes
/// now. What only a drawing has (the alignment lines, the grid of the connection points)
/// is offered there only (`drawing`).
pub fn grid_menu(ui: &mut egui::Ui, se: &mut SymbolEditor, now: f32, drawing: bool) {
    ui.menu_button(tr_fmt!("Grid {} mm", now), |ui| {
        ui.checkbox(&mut se.canvas.grid, tr("Show grid"));
        ui.separator();
        ui.radio_value(&mut se.snap, None, tr("Automatic (by the zoom)"));
        for step in SNAPS {
            ui.radio_value(&mut se.snap, Some(step), format!("{step} mm"));
        }
        if drawing {
            ui.separator();
            ui.checkbox(&mut se.guides, tr("Alignment lines")).on_hover_text(tr("Points line up with the ends, corners and centres of the other elements"));
            ui.weak(tr("Connection points stay on the 4 mm grid"));
        }
    });
}

/// The steps graphics can snap to (mm).
pub const SNAPS: [f32; 7] = openecraft_parts::step::STEPS;

pub fn symbol_properties(ui: &mut egui::Ui, prj: &Project, u: &mut UserSymbol) {
    ui.label(RichText::new(tr("Symbol")).strong());
    egui::Grid::new("symprops_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Name"));
        openecraft_ui::fields::text(ui, &mut u.name);
        ui.end_row();
        ui.label(tr("Library"));
        openecraft_ui::fields::text(ui, &mut u.library).on_hover_text(tr("Group in the symbol list, e.g. your company"));
        ui.end_row();
        ui.label(tr("Function"));
        egui::ComboBox::from_id_salt("symfunc").selected_text(u.func.title()).width(180.0).show_ui(ui, |ui| {
            for f in Func::ALL {
                ui.selectable_value(&mut u.func, f, f.title());
            }
        });
        ui.end_row();
        if u.func == Func::Plc && u.plc_channel.is_none() && u.plc_channels.is_empty() {
            ui.label(tr("Signal type"));
            let shown = u.plc_point.unwrap_or(PlcPoint::DigitalInput);
            egui::ComboBox::from_id_salt("symplcpoint").selected_text(shown.title()).width(180.0).show_ui(ui, |ui| {
                for point in PlcPoint::ALL {
                    if ui.selectable_label(shown == point, point.title()).clicked() {
                        u.plc_point = Some(point);
                    }
                }
            });
            ui.end_row();
        }
        ui.label(tr("Identifying letter"));
        ui.add(egui::TextEdit::singleline(&mut u.letter).desired_width(60.0).hint_text(tr("K, Q, MM …")));
        ui.end_row();
        ui.label(tr("Letter-code class"));
        let shown = if u.class.is_empty() { tr("None").to_string() } else { letter_codes::class_title_in(prj, &u.class) };
        egui::ComboBox::from_id_salt("symclass")
            .selected_text(shown)
            .width(180.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut u.class, String::new(), tr("None"));
                for (key, title) in letter_codes::classes(prj) {
                    ui.selectable_value(&mut u.class, key, title);
                }
            })
            .response
            .on_hover_text(tr("What its devices are for (IEC 81346-2): gives them the letters of the project's scheme and lets the check compare their tags"));
        ui.end_row();
        ui.label(tr("Default label"));
        ui.add(egui::TextEdit::singleline(&mut u.default_label).desired_width(80.0)).on_hover_text(tr("Terminal number, PLC address, potential name …"));
        ui.end_row();
        ui.label(tr("Default function text"));
        openecraft_ui::fields::text_lines(ui, &mut u.default_function_text);
        ui.end_row();
    });
    ui.checkbox(&mut u.show_tag, tr("Show device tag and cross references"));
    ui.collapsing(tr("Default properties"), |ui| {
        let mut changes = Vec::new();
        for (key, value) in &mut u.default_values {
            ui.horizontal_wrapped(|ui| {
                let mut next_key = key.clone();
                let title = properties::valid_key(prj, key).map(|d| d.title_of(key)).unwrap_or_else(|| key.clone());
                if let Some(key) = super::properties_ui::key_picker(ui, prj, &[ObjectClass::Function, ObjectClass::Terminal, ObjectClass::PlcPoint], true, &title) { next_key = key; }
                openecraft_ui::fields::text_lines(ui, value);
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

/// A point of an element as a row of the field set: a number per axis (B9.3).
pub fn point_edit(ui: &mut egui::Ui, label: &str, q: &mut P, step: f32) {
    let mut v = [f64::from(q.x), f64::from(q.y)];
    let spec = openecraft_ui::fields::Number { decimals: 2, step: f64::from(step), ..Default::default() };
    if openecraft_ui::fields::row(ui, label, "", |ui| openecraft_ui::fields::vector(ui, &mut v, &["x", "y"], &spec)) {
        *q = p(v[0] as f32, v[1] as f32);
    }
}

/// The position of an element of kind `kind` as the description names it (B10: „Position
/// (mm)“ at every level and in every editor), a row of the field set.
pub fn position_row(ui: &mut egui::Ui, kind: ElementKind, q: &mut P) {
    use family::props_ui::{described_row, vector_of, vector_text};
    let mut v = vector_text(&[f64::from(q.x), f64::from(q.y)]);
    if described_row(ui, kind, openecraft_parts::rules::AT, &["x", "y"], &mut v) {
        let n = vector_of(&v, 2);
        *q = p(n[0] as f32, n[1] as f32);
    }
}

pub fn pin_contact_directions(ui:&mut egui::Ui,u:&mut UserSymbol,i:usize) {
    let mut mask=u.pin_directions.get(&i).copied().unwrap_or(15);
    // Four boxes: under the label where they do not fit beside it (B9.7).
    let need = 4.0 * (ui.spacing().icon_width + ui.spacing().item_spacing.x + 50.0);
    openecraft_ui::fields::row_marked(ui, tr("Side contact directions"), "", need, |_| {}, |ui| {
        for (title,bit) in [(tr_const!("Up"),1),(tr_const!("Right"),2),(tr_const!("Down"),4),(tr_const!("Left"),8)] {
            let mut enabled=mask&bit!=0;
            if ui.checkbox(&mut enabled,tr(title)).changed() {if enabled {mask|=bit;} else {mask&=!bit;}}
        }
    });
    if mask==15 {u.pin_directions.remove(&i);} else {u.pin_directions.insert(i,mask);}
}

/// The side the automatic placement tries first for the designation of connection
/// point `i`, in the symbol's own orientation as the editor draws it.
pub fn pin_label_side(ui: &mut egui::Ui, u: &mut UserSymbol, i: usize) {
    use super::drawing_ui::side_title;
    let mut side = u.pin_label_sides.get(&i).copied();
    let list: Vec<(Option<openecraft_core::symbols::LabelSide>, String)> = std::iter::once(None).chain(openecraft_core::symbols::LabelSide::ALL.map(Some)).map(|x| (x, side_title(x).to_string())).collect();
    let tip = tr("Side of the connection point designation that the automatic placement tries first; it turns with the symbol, and other texts or wires there still push the designation aside");
    openecraft_ui::fields::row(ui, tr("Designation side"), tip, |ui| openecraft_ui::fields::choice(ui, ("pin_label_side", i), &mut side, &list));
    match side {
        Some(side) => {
            u.pin_label_sides.insert(i, side);
        }
        None => {
            u.pin_label_sides.remove(&i);
        }
    }
}

/// The properties of an attribute block; gives the key of a property whose format is to be edited.
pub fn block_properties(ui: &mut egui::Ui, prj: &Project, block: &mut PropertyBlock) -> Option<String> {
    use openecraft_ui::fields;
    let mut format = None;
    position_row(ui, ElementKind::Drawn, &mut block.pos);
    point_edit(ui, tr("Row step"), &mut block.step, 0.1);
    let mut size = f64::from(block.size);
    if fields::row(ui, tr("Size"), "", |ui| fields::number(ui, &mut size, &fields::Number { min: Some(0.5), max: Some(20.0), decimals: 1, step: 0.1, standard: None })) {
        block.size = size as f32;
    }
    anchor_edit(ui, &mut block.anchor);
    let mut angle = Some(block.angle);
    rotation_row(ui, &mut angle);
    block.angle = angle.unwrap_or_default();
    let aligns = [(BlockAlign::Start, tr("Start").to_string()), (BlockAlign::Middle, tr("Centre").to_string()), (BlockAlign::End, tr("End").to_string())];
    fields::row(ui, tr("Flow alignment"), "", |ui| fields::choice(ui, "block_align", &mut block.align, &aligns));
    let mut remove = None;
    for (i, row) in block.rows.iter_mut().enumerate() {
        let kinds = [(0, tr("Property").to_string()), (1, tr("Field").to_string()), (2, tr("Text").to_string())];
        let mut now = match row { BlockRow::Property(_) => 0, BlockRow::Field(_) => 1, BlockRow::Text(_) => 2 };
        if fields::choice(ui, ("block_row_kind", i), &mut now, &kinds) {
            *row = match now { 0 => BlockRow::Property("function.manufacturer".into()), 1 => BlockRow::Field(FieldKind::FunctionText), _ => BlockRow::Text(String::new()) };
        }
        ui.horizontal(|ui| {
            match row {
                BlockRow::Property(key) => {
                    let title = properties::valid_key(prj, key).map(|d| d.title_of(key)).unwrap_or_else(|| key.clone());
                    if let Some(picked) = super::properties_ui::key_picker(ui, prj, &[ObjectClass::Function, ObjectClass::Terminal, ObjectClass::PlcPoint, ObjectClass::Part, ObjectClass::Cable, ObjectClass::Page, ObjectClass::Project], false, &title) { *key = picked; }
                    if super::format_ui::formattable(prj).any(|d| d.key == *key) && ui.small_button(tr("Format…")).on_hover_text(tr("Edits the format of a block property as text or as a list of elements")).clicked() { format = Some(key.clone()); }
                }
                BlockRow::Text(text) => { openecraft_ui::fields::text_lines(ui, text); }
                BlockRow::Field(kind) => {
                    field_kind_combo(ui, ("block_field_kind", i), kind);
                    field_kind_number(ui, kind);
                }
            }
            if ui.small_button(tr("Delete")).clicked() { remove = Some(i); }
        });
    }
    if let Some(i) = remove { block.rows.remove(i); }
    if ui.button(tr("Add row")).clicked() { block.rows.push(BlockRow::Property("function.manufacturer".into())); }
    format
}

#[allow(clippy::too_many_lines)]
/// The properties of the selected elements; gives whether the fallback image of a part
/// picture is to be chosen.
pub fn element_properties(ui: &mut egui::Ui, prj: &Project, se: &mut SymbolEditor, u: &mut UserSymbol) -> bool {
    let mut delete = false;
    let mut choose = false;
    if let Some(Prim::PartPicture { name, data, .. }) = se.selected(u).and_then(|i| u.prims.get_mut(i)) {
        if let Some(file) = se.picture.take() {
            *name = file.name;
            *data = file.data;
        }
    }
    let sel = se.selection();
    if sel.len() > 1 {
        several_properties(ui, u, &sel);
        if icons::text_button(ui, Icon::Delete, tr("Delete elements")).clicked() {
            delete_hit(se, u);
        }
        return false;
    }
    match se.drawn.first {
        Some(Hit::Pin(i)) if i < u.pins.len() => {
            // The point of the installation plan symbol is its line stub (B1.13), a kind of its own:
            // which connections the line of the plan stands for, and where it starts.
            let kind = se.pin_kind();
            ui.label(RichText::new(if kind == ElementKind::LineStub { tr(kind.title()).to_string() } else { tr_fmt!("Connection point {}", i + 1) }).strong());
            // The head as rows of the field set, named as the description names them (B10).
            let label_key = if kind == ElementKind::LineStub { "connections" } else { openecraft_parts::rules::LABEL };
            family::props_ui::described_row(ui, kind, label_key, &[], &mut u.pins[i].label);
            position_row(ui, kind, &mut u.pins[i].pos);
            u.pins[i].pos = symlib::snap(u.pins[i].pos, GRID);
            openecraft_ui::fields::row(ui, tr("Internal bridge attachment"), "", |ui| openecraft_ui::fields::yes_no(ui, &mut u.pins[i].internal));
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
            pin_label_side(ui, u, i);
            if u.domain != openecraft_core::symbols::SymbolDomain::Electrical {
                let mut kind = u.fluid_ports.get(&i).copied();
                let list: Vec<(Option<openecraft_core::fluid::PortKind>, String)> = std::iter::once((None, tr("Automatic").to_string())).chain(openecraft_core::fluid::PortKind::ALL.into_iter().map(|k| (Some(k), k.title().to_string()))).collect();
                openecraft_ui::fields::row(ui, tr("Port function"), "", |ui| openecraft_ui::fields::choice(ui, "symed_port_function", &mut kind, &list));
                if let Some(kind) = kind { u.fluid_ports.insert(i, kind); } else { u.fluid_ports.remove(&i); }
            }
            delete = icons::text_button(ui, Icon::Delete, tr("Delete connection point")).clicked();
        }
        Some(Hit::Prim(i)) if i < u.prims.len() => {
            let prim = &mut u.prims[i];
            let kind = match prim {
                Prim::Image { .. } => tr("Image"),
                Prim::PartPicture { .. } => tr("Part picture"),
                Prim::Line { .. } => tr("Line"),
                Prim::Poly { .. } | Prim::Path {..} => tr("Polyline / rectangle"),
                Prim::Curve { .. } => tr("Free curve"),
                Prim::Circle { .. } => tr("Circle"),
                Prim::Text { .. } => tr("Text"),
                Prim::Field { .. } => tr("Field"),
                Prim::PropertyBlock(_) => tr("Attribute block"),
            };
            ui.label(RichText::new(kind).strong());
            // In sections as the bodies of the 3D model (mock e46, O31): Shape, Position,
            // Appearance; the rotation is called so.
            // Rows of the field set (B9, B10), in the sections of the description.
            // Rows of the field set (B9, B10), in the sections of the description; what every
            // kind has (position, alignment, rotation, size of text, line, fill) through the
            // values of the element (2c of P5), the same rows for every kind.
            use openecraft_parts::rules as pr;
            let own_place = matches!(prim, Prim::PropertyBlock(_) | Prim::Line { .. } | Prim::Image { .. } | Prim::PartPicture { .. });
            ui.vertical(|ui| {
                let shaped = !matches!(prim, Prim::PropertyBlock(_) | Prim::PartPicture { .. } | Prim::Image { .. });
                if shaped { grid_section(ui, tr("Shape")); }
                size_rows(ui, prim);
                match prim {
                Prim::PropertyBlock(block) => se.edit_format = block_properties(ui, prj, block).or(se.edit_format.take()),
                Prim::Image { corners, .. } => {
                    for corner in corners {
                        position_row(ui, ElementKind::Drawn, corner);
                    }
                }
                Prim::PartPicture { source, name, data, .. } => choose = part_picture_properties(ui, source, name, data),
                Prim::Line { a, b, .. } => {
                    grid_section(ui, tr("Placement"));
                    point_edit(ui, tr("Start"), a, 0.1);
                    point_edit(ui, tr("End"), b, 0.1);
                }
                Prim::Poly { pts, closed, .. } | Prim::Path { pts, closed, .. } | Prim::Curve { pts, closed, .. } => {
                    openecraft_ui::fields::row(ui, tr("Points"), "", |ui| ui.label(pts.len().to_string()));
                    openecraft_ui::fields::row(ui, tr("Closed"), "", |ui| openecraft_ui::fields::yes_no(ui, closed));
                }
                Prim::Circle { r, .. } => {
                    let mut radius = f64::from(*r);
                    if openecraft_ui::fields::row(ui, tr("Radius"), "", |ui| openecraft_ui::fields::number(ui, &mut radius, &openecraft_ui::fields::Number { min: Some(0.1), max: Some(100.0), decimals: 2, step: 0.1, standard: None })) {
                        *r = radius as f32;
                    }
                }
                Prim::Text { text, .. } => {
                    let vars = text_variables(prj, &se.doc);
                    let focus = std::mem::take(&mut se.focus_text);
                    let tip = family::props_ui::schema().prop(ElementKind::Drawn, pr::TEXT).map_or("", |p| tr(p.tip));
                    openecraft_ui::fields::row(ui, tr("Text"), tip, |ui| text_with_variables(ui, text, &vars, focus));
                }
                Prim::Field { kind, .. } => field_kind_edit(ui, kind),
                }
                if !own_place {
                    prim_rows(ui, prim, &["text_size"]);
                    grid_section(ui, tr("Placement"));
                    prim_rows(ui, prim, &[pr::AT, "align", "valign", "rotation"]);
                }
            });
            let has_look = symlib::prim_values::get(prim, "line_width").is_some() || matches!(prim, Prim::Path { .. } | Prim::Text { .. } | Prim::Circle { .. } | Prim::Poly { .. } | Prim::Curve { .. });
            if has_look {
                ui.add_space(4.0);
                ui.label(RichText::new(tr("Appearance")).strong());
            }
            let prim = &mut u.prims[i];
            prim_rows(ui, prim, &["line_width", "line_style", "fill"]);
            let colour_row = |ui: &mut egui::Ui, color: &mut Option<[u8; 3]>| {
                let tip = family::props_ui::schema().prop(ElementKind::Drawn, openecraft_parts::rules::COLOR).map_or("", |p| tr(p.tip));
                openecraft_ui::fields::row(ui, tr("Colour"), tip, |ui| super::drawing_ui::color_field(ui, color));
            };
            match prim {
                Prim::Path { color, .. } | Prim::Text { color,.. } | Prim::Circle { color,.. } => colour_row(ui, color),
                Prim::PropertyBlock(block) => colour_row(ui, &mut block.color),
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
    se.pick_picture |= choose;
    choose
}

/// The heading of a section in a grid of properties (O31).
pub fn grid_section(ui: &mut egui::Ui, title: &str) {
    ui.label(RichText::new(title).strong());
}

/// The rotation of a text or a field in degrees, empty for none.
pub fn rotation_row(ui: &mut egui::Ui, angle: &mut Option<f32>) {
    let mut degrees = format!("{}", angle.unwrap_or_default());
    if family::props_ui::described_row(ui, ElementKind::Drawn, "rotation", &[], &mut degrees) {
        *angle = degrees.trim().parse::<f32>().ok().map(|d| d.clamp(-360.0, 360.0));
    }
}

/// The fill colour of a shape: none or the colour of its line (the drawing has one colour
/// per element).
pub fn fill_row(ui: &mut egui::Ui, fill: &mut bool) {
    let mut v = if *fill { "true" } else { "false" }.to_string();
    if family::props_ui::described_row(ui, ElementKind::Drawn, "fill", &[], &mut v) {
        *fill = v == "true";
    }
}

/// Which part's picture a part picture shows and the image drawn when the part has
/// none; gives whether that image is to be chosen.
pub fn part_picture_properties(ui: &mut egui::Ui, source: &mut PictureSource, name: &mut String, data: &mut openecraft_parts::Shared<String>) -> bool {
    use openecraft_ui::fields;
    let n = if let PictureSource::Part(n) = *source { n.max(2) } else { 2 };
    let list = [(PictureSource::Part(1), tr("Main part of the device").to_string()), (PictureSource::Part(n), tr("Part of the device by position").to_string()), (PictureSource::Function, tr("Part of this function").to_string())];
    fields::row(ui, tr("Picture of"), "", |ui| fields::choice(ui, "picture_source", source, &list));
    if let PictureSource::Part(n) = source {
        if *n != 1 {
            let mut v = *n as i64;
            if fields::row(ui, tr("Position in the parts list"), "", |ui| fields::integer(ui, &mut v, Some(2), Some(99))) {
                *n = v.clamp(2, 99) as usize;
            }
        }
    }
    let mut choose = false;
    fields::row(ui, tr("Without picture"), "", |_| ());
    ui.vertical(|ui| {
        ui.set_max_width(160.0);
        if data.is_empty() {
            ui.weak(tr("None"));
        } else {
            ui.add(egui::Label::new(name.as_str()).truncate());
        }
        choose = ui.button(tr("Choose image…")).on_hover_text(tr("Image drawn when the part has no picture")).clicked();
        if !data.is_empty() && ui.small_button(tr("Remove")).clicked() {
            name.clear();
            *data = Default::default();
        }
    });
    choose
}

/// Rows of properties `keys` of `prim` as the description has them, read and written through
/// the values of the element (2c of P5: the same rows for every kind of element); a property
/// the element has not shows nothing. Whether one changed.
pub fn prim_rows(ui: &mut egui::Ui, prim: &mut Prim, keys: &[&str]) -> bool {
    let mut changed = false;
    for key in keys {
        let Some(mut v) = symlib::prim_values::get(prim, key) else { continue };
        if family::props_ui::described_row(ui, ElementKind::Drawn, key, &["x", "y"], &mut v) {
            changed |= symlib::prim_values::set(prim, key, &v);
        }
    }
    changed
}

/// Width and height of a rectangle or an image and the length of a line, typed to
/// change them.
pub fn size_rows(ui: &mut egui::Ui, prim: &mut Prim) {
    let size = |ui: &mut egui::Ui, label: &str, v: &mut f32| {
        let mut n = f64::from(*v);
        let spec = openecraft_ui::fields::Number { min: Some(0.01), max: Some(1000.0), decimals: 2, step: 0.1, standard: None };
        let changed = openecraft_ui::fields::row(ui, label, "", |ui| openecraft_ui::fields::number(ui, &mut n, &spec));
        *v = n as f32;
        changed
    };
    if let Prim::Line { a, b, .. } = prim {
        let mut l = a.dist(*b);
        if size(ui, tr("Length"), &mut l) {
            symbol_grips::set_length(prim, l);
        }
        return;
    }
    let Some(f) = symbol_grips::frame(prim) else { return };
    let (mut w, mut h) = (f.r.width(), f.r.height());
    let cw = size(ui, tr("Width"), &mut w);
    let ch = size(ui, tr("Height"), &mut h);
    if cw || ch {
        symbol_grips::set_frame_size(prim, w, h);
    }
}

/// The kinds a field can show, as a list (B9.10: one row high, not a row of buttons).
fn field_kind_list(kind: FieldKind) -> [(FieldKind, String); 6] {
    let product = if let FieldKind::Product(n) = kind { n } else { 2 };
    let pin = if let FieldKind::Pin(n) = kind { n } else { 0 };
    [
        (FieldKind::Tag, tr("Device tag").to_string()),
        (FieldKind::TagName, tr("Device name only").to_string()),
        (FieldKind::Product(product), tr("Product designation levels").to_string()),
        (FieldKind::Label, tr("Label").to_string()),
        (FieldKind::FunctionText, tr("Function text").to_string()),
        (FieldKind::Pin(pin), tr("Connection point").to_string()),
    ]
}

fn field_kind_combo(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, kind: &mut FieldKind) {
    let list = field_kind_list(*kind);
    openecraft_ui::fields::choice(ui, id, kind, &list);
}

pub fn field_kind_edit(ui: &mut egui::Ui, kind: &mut FieldKind) {
    openecraft_ui::fields::row(ui, tr("Shows"), "", |ui| field_kind_combo(ui, "field_kind", kind));
    let title = match kind {
        FieldKind::Product(_) => tr("Product designation levels"),
        FieldKind::Pin(_) => tr("Connection point"),
        _ => return,
    };
    openecraft_ui::fields::row(ui, title, "", |ui| field_kind_number(ui, kind));
}

/// The number of a field kind that has one: the levels of the product designation (at least
/// one) or the index of the connection point, as a whole number (B9).
fn field_kind_number(ui: &mut egui::Ui, kind: &mut FieldKind) {
    let (n, min) = match kind {
        FieldKind::Product(levels) => (levels, 1),
        FieldKind::Pin(index) => (index, 0),
        _ => return,
    };
    let mut v = *n as i64;
    if openecraft_ui::fields::integer(ui, &mut v, Some(min), None) {
        *n = v.max(min) as usize;
    }
}

/// The size of a text, typed in points (pt) as in a word processor; kept in mm.
pub fn points_size(ui: &mut egui::Ui, size: &mut f32) {
    const PT: f32 = 72.0 / 25.4;
    // Named as the description names it, the unit of its kind of value (B9.2, B10).
    let mut pt = format!("{}", (*size * PT * 10.0).round() / 10.0);
    if family::props_ui::described_row(ui, ElementKind::Drawn, "text_size", &[], &mut pt) {
        if let Ok(v) = pt.trim().parse::<f32>() {
            *size = v.clamp(1.0, 60.0) / PT;
        }
    }
}

/// Where a text stands up and down from its point.
pub fn valign_edit(ui: &mut egui::Ui, v: &mut symbols::VAlign) {
    // Finding 1 for #277: one list, one row high (B9.10); its values as the description has
    // them.
    use symbols::VAlign;
    let mut key = match v { VAlign::Top => "top", VAlign::Middle => "middle", VAlign::Bottom => "bottom" }.to_string();
    if family::props_ui::described_row(ui, ElementKind::Drawn, "valign", &[], &mut key) {
        *v = match key.as_str() { "top" => VAlign::Top, "middle" => VAlign::Middle, _ => VAlign::Bottom };
    }
}

/// The line of an element that can have one of its own (a line, polyline, curve or
/// circle); none for texts and for paths of libraries (they keep their own).
pub fn line_style(prim: &Prim) -> Option<symbols::LineStyle> {
    use symbols::{Dash, LineStyle};
    match prim {
        Prim::Line { dashed, .. } => Some(LineStyle { width: 0.0, dash: if *dashed { Dash::Dashed } else { Dash::Solid } }),
        Prim::Poly { .. } | Prim::Circle { fill: false, .. } => Some(LineStyle::default()),
        Prim::Curve { style, .. } => Some(*style),
        _ => None,
    }
}

/// The line width and kind; true when one was changed.
pub fn line_rows(ui: &mut egui::Ui, style: &mut symbols::LineStyle) -> bool {
    use symbols::Dash;
    use openecraft_ui::fields;
    let mut changed = false;
    let tip = |key: &str| family::props_ui::schema().prop(ElementKind::Drawn, key).map_or("", |p| tr(p.tip));
    // The usual width is the value "default" of the field, as the description has it.
    let mut w = format!("{}", style.width.max(0.0));
    if family::props_ui::described_row(ui, ElementKind::Drawn, "line_width", &[], &mut w) {
        style.width = w.trim().parse::<f32>().unwrap_or(0.0).max(0.0);
        changed = true;
    }
    let list: Vec<(Dash, String)> = Dash::ALL.into_iter().map(|d| (d, dash_name(d))).collect();
    changed |= fields::row(ui, tr("Line type"), tip("line_style"), |ui| fields::choice(ui, "symed_dash", &mut style.dash, &list));
    changed
}

pub fn dash_name(d: symbols::Dash) -> String {
    use symbols::Dash;
    match d {
        Dash::Solid => tr("Solid"),
        Dash::Dashed => tr("Dashed"),
        Dash::Dotted => tr("Dotted"),
        Dash::DashDot => tr("Dash-dot"),
    }
    .to_string()
}

/// The properties several selected elements share (the smallest common ground): the
/// line of lines, curves and circles, size and alignment of texts.
pub fn several_properties(ui: &mut egui::Ui, u: &mut UserSymbol, sel: &[Hit]) {
    ui.label(RichText::new(tr_fmt!("{} elements selected", sel.len())).strong());
    let prims: Vec<usize> = sel.iter().filter_map(|h| if let Hit::Prim(i) = h { Some(*i) } else { None }).filter(|i| *i < u.prims.len()).collect();
    if prims.is_empty() {
        return;
    }
    let styles: Vec<Option<symbols::LineStyle>> = prims.iter().map(|i| line_style(&u.prims[*i])).collect();
    if styles.iter().all(Option::is_some) {
        // The line of the first; a change goes to all of them.
        let mut style = styles[0].unwrap_or_default();
        let before = style;
        if line_rows(ui, &mut style) {
            let hits: Vec<Hit> = prims.iter().map(|i| Hit::Prim(*i)).collect();
            symlib::selection::set_style(u, &hits, |s| {
                if style.width != before.width {
                    s.width = style.width;
                }
                if style.dash != before.dash {
                    s.dash = style.dash;
                }
            });
        }
        return;
    }
    let texts = prims.iter().all(|i| matches!(u.prims[*i], Prim::Text { .. }));
    if texts {
        let Prim::Text { size, anchor, valign, .. } = &u.prims[prims[0]] else { return };
        let (mut size, mut anchor, mut valign) = (*size, *anchor, *valign);
        let before = (size, anchor, valign);
        points_size(ui, &mut size);
        anchor_edit(ui, &mut anchor);
        valign_edit(ui, &mut valign);
        for i in &prims {
            if let Prim::Text { size: s, anchor: a, valign: v, .. } = &mut u.prims[*i] {
                if size != before.0 {
                    *s = size;
                }
                if anchor != before.1 {
                    *a = anchor;
                }
                if valign != before.2 {
                    *v = valign;
                }
            }
        }
        return;
    }
    ui.weak(tr("The selected elements share no settings; select elements of one kind to change them together."));
}

pub fn anchor_edit(ui: &mut egui::Ui, anchor: &mut Anchor) {
    let mut key = match anchor { Anchor::Left => "left", Anchor::Center => "center", Anchor::Right => "right" }.to_string();
    if family::props_ui::described_row(ui, ElementKind::Drawn, "align", &[], &mut key) {
        *anchor = match key.as_str() { "left" => Anchor::Left, "center" => Anchor::Center, _ => Anchor::Right };
    }
}

pub fn delete_hit(se: &mut SymbolEditor, u: &mut UserSymbol) {
    // Review R41.15: the connection points of a family are placed by themselves and only
    // moved; they are not deleted with the other elements.
    let family = matches!(se.doc, family::Doc::Family(_));
    let sel: Vec<Hit> = se.selection().into_iter().filter(|h| !(family && matches!(h, Hit::Pin(_)))).collect();
    // Review R47.14 (concept v3 F13): a grey element of the base form picked while a layer
    // is edited is hidden in that layer, not deleted.
    if sel.is_empty() && se.ghost_pick.is_some() {
        se.ghost_ask = Some(false);
        return;
    }
    let mut gone: Vec<usize> = sel.iter().filter_map(|h| if let Hit::Prim(i) = h { Some(*i) } else { None }).filter(|i| *i < u.prims.len()).collect();
    gone.sort_unstable_by(|a, b| b.cmp(a));
    gone.dedup();
    se.deleted.extend(gone);
    symlib::selection::delete(u, &sel);
    se.set_selection(Vec::new());
}

/// Ends the curve being drawn (`closed`: back to its first point).
pub fn finish_polyline(se: &mut SymbolEditor, u: &mut UserSymbol, closed: bool) {
    let pts = std::mem::take(&mut se.points);
    let handles = std::mem::take(&mut se.handles);
    se.pulling = false;
    if pts.len() >= 2 {
        u.prims.push(Prim::Curve { handles: handles.into_iter().chain(pts.iter().map(|q| [*q, *q])).take(pts.len()).collect(), pts, closed, fill: false, style: Default::default() });
        se.set_selection(vec![Hit::Prim(u.prims.len() - 1)]);
    }
}

/// The curve tool: a click puts a corner, a press dragged out a round point whose
/// handles follow the pointer; a click on the first point closes the curve.
pub fn pen(ui: &egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol, resp: &egui::Response, (q, at): (P, impl Fn(Pos2) -> P)) {
    let put = |se: &mut SymbolEditor, u: &mut UserSymbol, a: P| {
        if se.points.len() >= 2 && se.points[0].dist(a) < 6.0 / se.zoom {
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
    // Backspace takes the last point back.
    if ui.input(|i| i.key_pressed(Key::Backspace)) && !ui.ctx().text_edit_focused() {
        se.points.pop();
        se.handles.pop();
        se.pulling = false;
    }
    if se.pulling {
        let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
        if let (Some(a), Some(h)) = (se.points.last().copied(), se.handles.last_mut()) {
            let mut d = q - a;
            // Shift: in steps of 45°.
            if shift && d.len() > 1e-6 {
                let deg = ((-d.y).atan2(d.x).to_degrees() / 45.0).round() * 45.0;
                d = p(d.len(), 0.0).turned(deg);
            }
            // Alt: only the handle towards the next point follows; the round point
            // becomes a corner.
            *h = if alt { [h[0], a + d] } else { [a - d, a + d] };
        }
        if resp.drag_stopped() {
            se.pulling = false;
        }
    }
}

/// Moves the selection with the pointer at `q` (it was at `last`): the corner of the
/// elements lands on the grid.
pub fn move_selection(se: &mut SymbolEditor, u: &mut UserSymbol, last: P, q: P) {
    let sel = se.selection();
    let pins = sel.iter().any(|h| matches!(h, Hit::Pin(_)));
    let step = if pins { GRID } else { se.step() };
    // The corner of the elements goes onto the grid, not the pointer's offset from it.
    let d = match (se.drag_origin, selection_corner(u, &sel)) {
        (Some((start, _)), _) if start.dist(q) < 1e-6 => P::default(),
        (Some((start, corner)), Some(now)) => symlib::snap(corner + (q - start), step) - now,
        _ => symlib::snap(q, step) - last,
    };
    if d.x != 0.0 || d.y != 0.0 {
        symlib::selection::shift(u, &sel, d);
        se.drag = Some(symlib::snap(q, step));
    }
}

/// The top left corner of the elements `sel` (their own edges, not the frame around).
pub fn selection_corner(u: &UserSymbol, sel: &[Hit]) -> Option<P> {
    symlib::selection::clip_frame(&symlib::selection::copy(u, sel)).map(|r| r.min)
}

/// What the selection can do: the commands of the table of the shell, the same for menus,
/// keys and the list of the keys in 2D and 3D (B12).
pub use openecraft_shell::symbol_commands::{self as commands, ElementCmd as Do};

/// The command of the stack a command of the table is (B7, B8: the one rule of 2D and 3D,
/// `openecraft_parts::stack::run`); `None` for the others (Rotate, Mirror, Convert to curve).
pub fn stack_op(what: Do) -> Option<openecraft_core::families::commands::Op> {
    use openecraft_core::families::commands::Op;
    Some(match what {
        Do::Duplicate => Op::Duplicate,
        Do::Delete => Op::Delete,
        Do::Up => Op::Up,
        Do::Down => Op::Down,
        Do::Front => Op::Front,
        Do::Back => Op::Back,
        Do::Copy => Op::Copy,
        Do::Cut => Op::Cut,
        Do::Paste => Op::Paste,
        Do::SelectAll => Op::SelectAll,
        Do::Turn | Do::Mirror | Do::ToCurve => return None,
    })
}

pub fn run(se: &mut SymbolEditor, u: &mut UserSymbol, what: Do) {
    use symlib::selection as s;
    let sel = se.selection();
    match what {
        Do::Copy => se.clip = s::copy(u, &sel),
        Do::Cut => {
            se.clip = s::copy(u, &sel);
            delete_hit(se, u);
        }
        // The commands of the stack: the one rule of 2D and 3D (B7, B8,
        // `openecraft_parts::stack::run`); the connection points lie in no stack and go along.
        Do::Paste | Do::Duplicate => {
            let prims: Vec<usize> = sel.iter().filter_map(|h| if let Hit::Prim(i) = h { Some(*i) } else { None }).collect();
            let (op, mut clip) = if what == Do::Paste { (s::Op::Paste, se.clip.prims.clone()) } else { (s::Op::Duplicate, Vec::new()) };
            let pins = if what == Do::Paste { se.clip.pins.clone() } else { s::copy(u, &sel).pins };
            let mut out: Vec<Hit> = openecraft_parts::stack::run(&mut s::Drawn(u), op, &prims, &mut clip).into_iter().map(Hit::Prim).collect();
            let c = s::Clip { prims: Vec::new(), pins };
            let d = s::paste_offset(u, &c, p(GRID, GRID));
            out.extend(s::paste(u, &c, d));
            se.set_selection(out);
        }
        Do::Delete => delete_hit(se, u),
        Do::SelectAll => {
            let all = (0..u.prims.len()).map(Hit::Prim).chain((0..u.pins.len()).map(Hit::Pin)).collect();
            se.set_selection(all);
        }
        Do::Up | Do::Down | Do::Front | Do::Back => {
            let Some(op) = stack_op(what) else { return };
            let prims: Vec<usize> = sel.iter().filter_map(|h| if let Hit::Prim(i) = h { Some(*i) } else { None }).collect();
            let mut moved: Vec<Hit> = openecraft_parts::stack::run(&mut s::Drawn(u), op, &prims, &mut Vec::new()).into_iter().map(Hit::Prim).collect();
            moved.extend(sel.iter().filter(|h| matches!(h, Hit::Pin(_))).copied());
            se.set_selection(moved);
        }
        Do::Turn | Do::Mirror => {
            let from = s::copy(u, &sel);
            if let Some(r) = s::frame(u, &sel) {
                if what == Do::Turn {
                    s::turn(u, &sel, &from, r.center(), -90.0);
                } else {
                    s::scale(u, &sel, &from, r.center(), (-1.0, 1.0));
                }
            }
        }
        Do::ToCurve => {
            for h in &sel {
                if let Hit::Prim(i) = *h {
                    if let Some(c) = u.prims.get(i).and_then(|prim| s::to_curve(prim, true)) {
                        u.prims[i] = c;
                    }
                }
            }
            // Its points and handles are edited with the direct selection.
            se.set_tool(SymTool::Direct);
        }
    }
}

/// Whether `key` was pressed with Ctrl (Cmd), and with Shift when `shift`: read from the
/// key event, since Ctrl may be let go within the same frame.
pub fn command_key(i: &egui::InputState, key: Key, shift: bool) -> bool {
    i.events.iter().any(|e| matches!(e, egui::Event::Key { key: k, pressed: true, modifiers, .. } if *k == key && modifiers.command && modifiers.shift == shift))
}

/// The keys of the commands on the canvas, from the table of the commands (Del is asked by
/// [`delete_hit`]'s caller, which knows Backspace of macOS).
pub fn shortcuts(ui: &egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol) {
    let todo: Vec<Do> = ui.input(|i| {
        // The system turns Ctrl + C, X, V into events (paste only with text on the
        // clipboard: the editor keeps its own); elements copied in this or another window
        // come as text.
        for e in &i.events {
            if let egui::Event::Paste(text) = e {
                if let Some(c) = symlib::selection::Clip::from_text(text) {
                    se.clip = c;
                }
            }
        }
        commands::pressed(i)
    });
    for what in todo.into_iter().filter(|w| *w != Do::Delete) {
        if what != Do::Paste || !se.clip.is_empty() {
            run(se, u, what);
        }
        // Copied onto the clipboard of the system too: Ctrl + V then comes back as a paste.
        if matches!(what, Do::Copy | Do::Cut) {
            ui.ctx().copy_text(se.clip.to_text());
        }
    }
}

/// The keys of drawing programs: a letter picks a tool (see [`SymTool::key`]), the
/// arrows move the selection a grid step (Shift: ten), Ctrl + Shift + A selects nothing.
pub fn tool_keys(ui: &egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol) {
    let (plain, shift, ctrl) = ui.input(|i| (i.modifiers.is_none(), i.modifiers.shift, i.modifiers.command));
    if plain && se.points.is_empty() && se.start.is_none() {
        let family = matches!(se.doc, family::Doc::Family(_));
        let picked = SymTool::ALL.iter().filter(|(t, _, _)| !(family && *t == SymTool::Pin)).find_map(|(t, _, _)| t.key().filter(|(k, _)| ui.input(|i| i.key_pressed(*k))).map(|_| *t));
        if let Some(t) = picked {
            se.set_tool(t);
            return;
        }
        // O: the zero point, in 2D as in 3D (concept v2 4.12).
        if ui.input(|i| i.key_pressed(Key::O)) {
            se.set_tool(SymTool::Select);
            se.zero_pick = !se.zero_pick;
            return;
        }
    }
    let sel = se.selection();
    if !sel.is_empty() && !ctrl {
        let pins = sel.iter().any(|h| matches!(h, Hit::Pin(_)));
        // The exception of B14.3: connection points keep the grid of the schematic page.
        let step = if pins { GRID } else { openecraft_parts::step::arrow(se.step(), shift) };
        let (right, up) = ui.input(arrows);
        let d = p(right * step, -up * step);
        if d.x != 0.0 || d.y != 0.0 {
            symlib::selection::shift(u, &sel, d);
        }
    }
    if ui.input(|i| command_key(i, Key::A, true)) {
        se.set_selection(Vec::new());
    }
}

/// The arrow keys pressed, the same in 2D and 3D (B13.1): steps to the right and up on the
/// screen.
pub fn arrows(i: &egui::InputState) -> (f32, f32) {
    let k = |key: Key| if i.key_pressed(key) { 1.0 } else { 0.0 };
    (k(Key::ArrowRight) - k(Key::ArrowLeft), k(Key::ArrowUp) - k(Key::ArrowDown))
}

/// The name of what is chosen, the head of the menu of the drawing area (Mock e29).
pub fn hit_name(u: &UserSymbol, hit: Option<Hit>) -> Option<String> {
    match hit? {
        Hit::Pin(i) => u.pins.get(i).map(|p| if p.label.is_empty() { tr_fmt!("Connection point {}", i + 1) } else { tr_fmt!("Connection point {}", p.label.clone()) }),
        Hit::Prim(i) => u.prims.get(i).map(|prim| match prim {
            Prim::Image { .. } => tr("Image"),
            Prim::PartPicture { .. } => tr("Part picture"),
            Prim::Line { .. } => tr("Line"),
            Prim::Poly { .. } | Prim::Path { .. } => tr("Polyline / rectangle"),
            Prim::Curve { .. } => tr("Free curve"),
            Prim::Circle { .. } => tr("Circle"),
            Prim::Text { text, .. } => return tr_fmt!("Text \"{}\"", text.lines().next().unwrap_or_default()),
            Prim::Field { .. } => tr("Field"),
            Prim::PropertyBlock(_) => tr("Attribute block"),
        }.to_string()),
    }
}

/// The key of a command as the menus show it at the right.
pub fn key_text(ctx: &egui::Context, what: Do) -> String {
    commands::def(what).key.map(|k| ctx.format_shortcut(&k).replace("CloseBracket", "]").replace("OpenBracket", "[")).unwrap_or_default()
}

/// The context menu of the canvas: what can be done with the selection (Mock e29: its name
/// at the top, the keys at the right; in a family when it is drawn and the values it is
/// changed or hidden with); on an empty place the grid and what is shown (O42).
#[allow(clippy::too_many_lines)]
pub fn context_menu(ui: &mut egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol) {
    let any = se.drawn.first.is_some();
    if let Some(name) = hit_name(u, se.drawn.first).filter(|_| se.drawn.more.is_empty()) {
        ui.label(RichText::new(name).strong());
        ui.separator();
    }
    // What is done with it first, as in the structure and in 3D (R47.10, R47.11).
    if any {
        if let Some(what) = element_actions(ui, false) {
            run(se, u, what);
            ui.close();
        }
        ui.separator();
    }
    let curve = se.selection().iter().any(|h| matches!(h, Hit::Prim(i) if u.prims.get(*i).is_some_and(|prim| !matches!(prim, Prim::Curve { .. }) && symlib::selection::to_curve(prim, false).is_some())));
    for d in commands::COMMANDS.iter().filter(|d| !d.on_element) {
        let what = d.cmd;
        // An empty place offers what needs nothing chosen only.
        if !any && d.needs == commands::Needs::Chosen {
            continue;
        }
        let on = match d.needs {
            commands::Needs::Chosen => any && (what != Do::ToCurve || curve),
            commands::Needs::Copied => !se.clip.is_empty(),
            commands::Needs::Nothing => true,
        };
        let label = tr(d.title);
        if ui.add_enabled(on, egui::Button::new(label).shortcut_text(key_text(ui.ctx(), what))).on_hover_text(tr(d.tip)).clicked() {
            run(se, u, what);
            if matches!(what, Do::Copy | Do::Cut) {
                ui.ctx().copy_text(se.clip.to_text());
            }
            ui.close();
        }
    }
    ui.separator();
    if !any {
        let now = se.step();
        grid_menu(ui, se, now, true);
        ui.checkbox(&mut se.canvas.context, tr("Show context"));
        if matches!(se.doc, family::Doc::Family(_)) {
            ui.checkbox(&mut se.canvas.mounting, tr("Show mounting"));
        }
        if se.row != family::Row::Base && ui.button(tr("To the base form")).clicked() {
            se.row = family::Row::Base;
            se.set_selection(Vec::new());
            ui.close();
        }
        return;
    }
    let element = se.drawn.more.is_empty() && matches!(se.drawn.first, Some(Hit::Prim(_)));
    if element && se.level != Level::Basic && se.conditions_offered.len() > 1 {
        let offered = se.conditions_offered.clone();
        let (title, tip) = commands::belonging(se.level.rank() == openecraft_core::families::schema::EXPERT);
        ui.menu_button(tr(title), |ui| {
            for (name, t) in offered {
                if ui.button(name).clicked() {
                    se.condition_ask = Some(t);
                    se.props = true;
                    ui.close();
                }
            }
        }).response.on_hover_text(tr(tip));
    }
    if element && se.row == family::Row::Base && !se.values_offered.is_empty() {
        let offered = se.values_offered.clone();
        for (change, title) in [(true, tr("Change with")), (false, tr("Hide with"))] {
            ui.menu_button(title, |ui| {
                for (key, name) in &offered {
                    let text = if change { tr_fmt!("Change with {}...", name) } else { tr_fmt!("Hide with {}", name) };
                    if ui.button(text).clicked() {
                        se.value_ask = Some((key.clone(), change));
                        ui.close();
                    }
                }
            });
        }
    }
    // Arrange › Group (review R44.8): a new group with what is chosen, in the properties.
    if ui.add_enabled(any, egui::Button::new(tr("Group"))).clicked() {
        se.group_request = true;
        se.props = true;
        ui.close();
    }
    if ui.add_enabled(any, egui::Button::new(tr("Properties…"))).clicked() {
        se.props = true;
        ui.close();
    }
}

/// The menu of an element in the pane Structure (review R44.8): what the menu of the
/// drawing area does with it, asked of the drawing area for the next frame.
pub fn element_menu(ui: &mut egui::Ui, se: &mut SymbolEditor, name: &str) -> bool {
    let mut asked = false;
    ui.label(RichText::new(name).strong());
    ui.separator();
    if let Some(what) = element_actions(ui, false) {
        se.do_request = Some(what);
        asked = true;
        ui.close();
    }
    ui.separator();
    if ui.button(tr("Group")).clicked() {
        se.group_request = true;
        se.props = true;
        asked = true;
        ui.close();
    }
    if ui.button(tr("Properties…")).clicked() {
        se.props = true;
        asked = true;
        ui.close();
    }
    asked
}

/// What is done with an element, the same in the menus of the drawing area and of the
/// structure in 2D and of a body in 3D (reviews R47.10, R47.11, R53.16): the commands of the
/// table on an element with their icons and keys; what the view `three_d` lacks greyed with
/// the reason.
pub fn element_actions(ui: &mut egui::Ui, three_d: bool) -> Option<Do> {
    let mut out = None;
    for d in commands::COMMANDS.iter().filter(|d| d.on_element) {
        let missing = d.missing(three_d);
        let key = key_text(ui.ctx(), d.cmd);
        let button = ui.add_enabled_ui(missing.is_none(), |ui| icons::text_button_key(ui, d.icon, tr(d.title), &key)).inner;
        let button = match missing { Some(why) => button.on_disabled_hover_text(tr(why)), None => button.on_hover_text(tr(d.tip)) };
        if button.clicked() {
            out = Some(d.cmd);
        }
    }
    out
}

pub fn symbol_preview(u: &UserSymbol) -> SymbolInst {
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
pub fn navigate(ui: &egui::Ui, se: &mut SymbolEditor, resp: &egui::Response) -> bool {
    let gesture = openecraft_ui::nav::read(ui, resp);
    se.pan += gesture.pan;
    let panning = crate::gestures::get(ui.ctx()).dragged(crate::gestures::MouseAction::PanView, resp, ui.input(|i| i.modifiers));
    if panning {
        se.pan += resp.drag_delta();
    }
    if let (true, Some(at)) = (gesture.zooms(), gesture.at) {
        let before = (at - resp.rect.center() - se.pan) / se.zoom;
        se.zoom = zoomed(se.zoom, gesture.zoom);
        se.pan = at - resp.rect.center() - before * se.zoom;
    }
    let navigating = gesture.touch || (panning && resp.dragged_by(PointerButton::Primary));
    if navigating {
        se.stop_drag();
    }
    navigating
}

/// Whether the plan symbol of a device mounted on `mountings` gets the wall as its mounting
/// aid (review R46.8): mounted on a wall, or not known (a drawing of no family).
pub fn on_wall(mountings: &[openecraft_core::families::Mounting]) -> bool {
    mountings.is_empty() || mountings.contains(&openecraft_core::families::Mounting::Wall)
}

/// The one selected element that keeps a frame of its own (a rectangle, a picture: it
/// stretches and turns in its own frame), with the select tool.
pub fn framed(se: &SymbolEditor, u: &UserSymbol) -> Option<usize> {
    se.selected(u).filter(|i| se.tool == SymTool::Select && se.drawn.more.is_empty() && symbol_grips::frame(&u.prims[*i]).is_some())
}

/// The frame of the selection the select tool stretches and turns (symbol coordinates):
/// around its elements, unless one element keeps a frame of its own, or only connection
/// points are selected.
pub fn selection_frame(se: &SymbolEditor, u: &UserSymbol) -> Option<openecraft_core::geom::R> {
    let sel = se.selection();
    if se.tool != SymTool::Select || framed(se, u).is_some() || !sel.iter().any(|h| matches!(h, Hit::Prim(_))) {
        return None;
    }
    // While it is turned, the frame it had at the start.
    if let Some((from, _, _)) = &se.group_turn {
        return symlib::selection::clip_frame(from);
    }
    symlib::selection::frame(u, &sel)
}

/// The grips and the turning handle (screen): of the frame of the selection, of the one
/// element with a frame of its own, or (direct selection) the points and handles of
/// the selected element.
pub fn handles(se: &SymbolEditor, u: &UserSymbol, to_screen: impl Fn(P) -> Pos2) -> Handles {
    if let Some(r) = selection_frame(se, u) {
        let top = p(r.center().x, r.min.y);
        let pivot = se.group_turn.as_ref().map_or(r.center(), |(_, c, _)| *c);
        return Handles::new(symbol_grips::frame_of_selection(r), Some((pivot, top)), 0.0, to_screen);
    }
    if se.tool == SymTool::Direct {
        let Some(prim) = se.selected(u).filter(|_| se.drawn.more.is_empty()).map(|i| &u.prims[i]) else { return Handles::default() };
        let grips = symbol_grips::points(prim);
        let mut h = Handles::new(grips.clone(), None, 0.0, to_screen);
        h.round = grips.iter().filter(|(g, _)| matches!(g, openecraft_core::grips::Grip::Point(i) if *i >= symbol_grips::HANDLE)).map(|(g, _)| *g).collect();
        return h;
    }
    let Some(prim) = framed(se, u).map(|i| &u.prims[i]) else { return Handles::default() };
    let mut turn = symbol_grips::turn_handle(prim);
    // While turning it turns about where it started.
    if let (Some((t, _)), Some((_, base))) = (&se.turning, turn) {
        turn = Some((t.pivot, base));
    }
    Handles::new(symbol_grips::grips(prim), turn, symbol_grips::frame(prim).map_or(0.0, |f| f.angle), to_screen)
}

/// Where the wall of plan symbol `u` lies in its coordinates (review R40.1): at its zero
/// point, of an older drawing [`symbols::WALL_SETBACK`] mm above it.
pub fn wall_line(u: &UserSymbol) -> f32 {
    if u.wall_origin { 0.0 } else { -symbols::WALL_SETBACK }
}

/// Where the wall of plan symbol `u` is drawn while layer `edited` is edited: at the zero
/// point of that value when it has one of its own (review R48.10), else at `wall_line`.
pub fn wall_at(u: &UserSymbol, edited: Option<usize>) -> f32 {
    wall_line(u) + edited.and_then(|i| u.layers.get(i)).and_then(|l| l.origin).map_or(0.0, |o| o.y)
}

/// What a double click (`double`) on the grey element `picked` asks for (review R39.9): to
/// change it in the value edited, as the menu's *Change in this option* does.
pub fn changed_by_double_click(double: bool, picked: Option<&openecraft_core::symbols::layers::Element>) -> Option<(openecraft_core::symbols::layers::Element, bool)> {
    picked.filter(|_| double).map(|e| (e.clone(), true))
}

/// The grey elements of the variants under an option being edited: where each is, and
/// what was asked for one (hide it in the option, or change it there: `true`).
pub struct Ghosts<'a> {
    pub sources: &'a [Option<openecraft_core::symbols::layers::Element>],
    pub asked: &'a mut Option<(openecraft_core::symbols::layers::Element, bool)>,
}

#[allow(clippy::too_many_lines)]
pub fn canvas(ui: &mut egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol, under: &[Prim], mut ghosts: Option<Ghosts>) {
    if let Some(what) = se.do_request.take() {
        run(se, u, what);
    }
    if std::mem::take(&mut se.fit_request) {
        se.fit(u);
    }
    let pal = Palette::new(ui.visuals().dark_mode);
    // Room below for the hint of two lines (review R41.16: wrapped, it ran out of the window
    // and took the bottom of the panes beside it along).
    let below = 2.0 * ui.text_style_height(&egui::TextStyle::Body) + 3.0 * ui.spacing().item_spacing.y;
    let size = vec2((ui.max_rect().width()).max(320.0), (ui.available_height() - below).clamp(300.0, 900.0));
    let (resp, painter) = ui.allocate_painter(size, Sense::click_and_drag());
    let rect = resp.rect;
    painter.rect_filled(rect, 4.0, pal.paper);
    let navigating = navigate(ui, se, &resp);
    // Chosen in the structure: brought into view where it is not seen (B11.2, R53.8).
    if let Some(r) = se.reveal.take() {
        se.pan = family::structure::pan_to(rect, se.zoom, se.pan, r);
    }
    let origin = rect.center() + se.pan;
    let zoom = se.zoom;
    let to_mm = move |s: egui::Pos2| p((s.x - origin.x) / zoom, (s.y - origin.y) / zoom);
    let to_screen = move |q: P| pos2(origin.x + q.x * zoom, origin.y + q.y * zoom);
    // Grid: the step graphics snap to and the 4 mm connection grid.
    let painter = painter.with_clip_rect(rect);
    let (lo, hi) = ((rect.min - origin) / se.zoom, (rect.max - origin) / se.zoom);
    // Without the grid (B14.2) only the axes through the zero point stay.
    let (step, shown) = (se.step(), se.canvas.grid);
    let lines = |from: f32, to: f32| ((from / step).floor() as i64..=(to / step).ceil() as i64).map(move |i| i as f32 * step);
    let major = |v: f32| (v / GRID).round() * GRID - v;
    for x in lines(lo.x, hi.x).filter(|x| shown || x.abs() < 1e-4) {
        let sx = origin.x + x * se.zoom;
        let c = if x.abs() < 1e-4 { pal.frame } else if major(x).abs() < 1e-4 { pal.grid } else { pal.grid.gamma_multiply(0.35) };
        painter.line_segment([pos2(sx, rect.top()), pos2(sx, rect.bottom())], Stroke::new(if x.abs() < 1e-4 { 1.0 } else { 0.5 }, c));
    }
    for y in lines(lo.y, hi.y).filter(|y| shown || y.abs() < 1e-4) {
        let sy = origin.y + y * se.zoom;
        let c = if y.abs() < 1e-4 { pal.frame } else if major(y).abs() < 1e-4 { pal.grid } else { pal.grid.gamma_multiply(0.35) };
        painter.line_segment([pos2(rect.left(), sy), pos2(rect.right(), sy)], Stroke::new(if y.abs() < 1e-4 { 1.0 } else { 0.5 }, c));
    }
    // The wall of a plan symbol (review R40.1): at its zero point, of an older drawing
    // 4 mm above it; the wall is on the side of the top.
    // A value with a zero point of its own takes the wall along (review R48.10).
    if se.view == View::Plan && se.canvas.mounting && se.on_wall {
        let y = wall_at(u, se.zero_layer);
        let sy = origin.y + y * se.zoom;
        if sy > rect.top() && sy < rect.bottom() {
            let wall = pal.frame.gamma_multiply(0.6);
            painter.line_segment([pos2(rect.left(), sy), pos2(rect.right(), sy)], Stroke::new(3.0, wall));
            let mut x = rect.left() - (rect.left() - origin.x).rem_euclid(12.0);
            while x < rect.right() {
                painter.line_segment([pos2(x, sy), pos2(x + 8.0, sy - 8.0)], Stroke::new(1.0, wall));
                x += 12.0;
            }
            painter.text(pos2(rect.right() - 6.0, sy - 10.0), egui::Align2::RIGHT_BOTTOM, tr("Wall"), egui::FontId::proportional(11.0), pal.frame);
        }
    }
    // The zero point of the value edited (review R43.7): a cross in a circle, seen as in 3D
    // only while the tool picks it or it is chosen (B27.4).
    if se.zero_seen() {
        let c = to_screen(se.zero_layer.and_then(|i| u.layers.get(i)).and_then(|l| l.origin).unwrap_or(p(0.0, 0.0)));
        let mark = Stroke::new(1.5, pal.selected);
        painter.circle_stroke(c, 6.0, mark);
        painter.line_segment([c - egui::vec2(9.0, 0.0), c + egui::vec2(9.0, 0.0)], mark);
        painter.line_segment([c - egui::vec2(0.0, 9.0), c + egui::vec2(0.0, 9.0)], mark);
    }
    let ptr = resp.hover_pos().map(to_mm);
    se.guide = (None, None);
    let snapped = match (ptr, se.tool) {
        (Some(q), SymTool::Pin) => Some(symlib::snap(q, GRID)),
        (Some(q), SymTool::Select | SymTool::Direct) => Some(symlib::snap(q, se.step())),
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
        // Del deletes (review R39.14), Backspace not (review R41.5: while drawing it takes
        // back the last point).
        if ui.input(deletes) {
            delete_hit(se, u);
        }
        shortcuts(ui, se, u);
        tool_keys(ui, se, u);
    }
    if !matches!(se.tool, SymTool::Select | SymTool::Direct) && crate::gestures::get(ui.ctx()).clicked(crate::gestures::MouseAction::CancelTool, &resp, ui.input(|i| i.modifiers)) {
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
    let modifiers = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
    match (se.tool, snapped) {
        _ if navigating => {}
        // The tool Zero point (O) in 2D as in 3D (concept v2 0.5): the point clicked is the
        // new zero point of the drawing.
        (_, Some(q)) if se.zero_pick && clicked => {
            match se.zero_layer.filter(|i| *i < u.layers.len()) {
                // Of the value edited only (review R43.7).
                Some(i) => u.layers[i].origin = Some(q),
                None => symlib::move_origin(u, q),
            }
            se.zero_pick = false;
        }
        (SymTool::Select | SymTool::Direct, _) => {
            select(ui, se, u, &resp, (to_mm, to_screen), (ptr, clicked));
            // Asked in the properties for the picked grey element.
            if let (Some(change), Some(e), Some(g)) = (se.ghost_ask, se.ghost_pick.clone(), ghosts.as_mut()) {
                *g.asked = Some((e, change));
                se.ghost_ask = None;
                se.ghost_pick = None;
            }
            // A click (left or right) beside the own elements on a grey one of a variant
            // picks it, as a click picks an own element; it stays marked for the menu.
            // A right click chooses what is under the pointer, on an empty place nothing:
            // the menu is then that of the element or of the empty place.
            if resp.secondary_clicked() {
                if let Some(q) = ptr {
                    match symlib::hit(u, q, 6.0 / se.zoom) {
                        Some(h) if !se.selection().contains(&h) => se.set_selection(vec![h]),
                        None => se.set_selection(Vec::new()),
                        _ => {}
                    }
                }
            }
            if clicked || resp.secondary_clicked() {
                se.ghost_pick = None;
                if let (Some(g), Some(q)) = (ghosts.as_mut(), ptr) {
                    if symlib::hit(u, q, 6.0 / se.zoom).is_none() {
                        let grey = UserSymbol { prims: under[..g.sources.len().min(under.len())].to_vec(), ..Default::default() };
                        if let Some(Hit::Prim(i)) = symlib::hit(&grey, q, 6.0 / se.zoom) {
                            let picked = g.sources.get(i).cloned().flatten();
                            // Review R47.21: a left click makes it a change of the value at
                            // once, chosen to be moved or edited in its fields (what is left
                            // unchanged goes again); a right click keeps it for the menu.
                            match picked {
                                Some(e) if clicked && !resp.secondary_clicked() => *g.asked = Some((e, true)),
                                other => se.ghost_pick = other,
                            }
                        }
                    }
                }
            }
            // Review R41.4: a click on an element of a layer of the number shown in the
            // context (`{count}` from two pieces on) edits it there.
            if clicked && ghosts.is_none() && !se.count_under.is_empty() {
                if let Some(q) = ptr.filter(|q| symlib::hit(u, *q, 6.0 / se.zoom).is_none()) {
                    let grey = UserSymbol { prims: se.count_under.iter().filter_map(|(i, _, _)| under.get(*i).cloned()).collect(), ..Default::default() };
                    if let Some(Hit::Prim(i)) = symlib::hit(&grey, q, 6.0 / se.zoom) {
                        se.count_pick = se.count_under.get(i).map(|(_, k, j)| (k.clone(), *j));
                    }
                }
            }
            // A double click on a grey element changes it in the value at once (review R39.9).
            if let (Some(asked), Some(g)) = (changed_by_double_click(resp.double_clicked(), se.ghost_pick.as_ref()), ghosts.as_mut()) {
                *g.asked = Some(asked);
                se.ghost_pick = None;
            }
            resp.context_menu(|ui| {
                if let (Some(e), Some(g)) = (se.ghost_pick.clone(), ghosts.as_mut()) {
                    let value = se.row_name.clone().unwrap_or_default();
                    if ui.button(tr_fmt!("Hide with {}", value)).on_hover_text(tr("The element of the base form is not drawn while the value is chosen")).clicked() {
                        *g.asked = Some((e.clone(), false));
                        ui.close();
                    }
                    if ui.button(tr_fmt!("Change with {}...", value)).on_hover_text(tr("A copy on the layer of the value takes its place while the value is chosen: move or change it there")).clicked() {
                        *g.asked = Some((e, true));
                        ui.close();
                    }
                    return;
                }
                context_menu(ui, se, u);
            });
        }
        (SymTool::Pin, Some(q)) if clicked => {
            add_pin(se, u, q);
        }
        (SymTool::Text, Some(q)) if clicked => {
            u.prims.push(Prim::Text { pos: q, text: tr("Text").to_string(), size: 2.0, anchor: Anchor::Left, angle: None, color: None, valign: openecraft_core::symbols::VAlign::Middle });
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
            se.drawn.first = Some(Hit::Prim(u.prims.len() - 1));
        }
        (SymTool::Arc, Some(q)) if clicked => {
            se.points.push(q);
            if se.points.len() == 3 {
                if let Some(pts) = symlib::selection::arc_through(se.points[0], se.points[2], se.points[1], 5.0) {
                    // As a curve with round points (handles to pull), not short lines.
                    let arc = Prim::Poly { pts, closed: false, fill: false };
                    u.prims.push(openecraft_core::symbols::curves::rounded(&arc).unwrap_or(arc));
                    se.drawn.first = Some(Hit::Prim(u.prims.len() - 1));
                    se.drawn.more.clear();
                }
                se.points.clear();
            }
        }
        (SymTool::Polyline, Some(_)) if resp.double_clicked() && se.points.len() >= 2 => finish_polyline(se, u, false),
        (SymTool::Polyline, Some(q)) => pen(ui, se, u, &resp, (q, to_mm)),
        // A rectangle or an ellipse: a frame dragged, or two corners clicked.
        (SymTool::Rect | SymTool::Ellipse | SymTool::PartPicture, Some(q)) if resp.drag_started_by(PointerButton::Primary) => {
            se.start = Some(ui.input(|i| i.pointer.press_origin()).map_or(q, |s| se.place(u, to_mm(s), &[])));
        }
        (SymTool::Rect | SymTool::Ellipse | SymTool::PartPicture, Some(q)) if clicked || (resp.drag_stopped() && se.start.is_some()) => match se.start.take() {
            None => se.start = Some(q),
            Some(a) if !a.same(q) => {
                let (lo, hi) = boxed(a, q, modifiers);
                let prim = match se.tool {
                    SymTool::Rect => Prim::Poly { pts: vec![lo, p(hi.x, lo.y), hi, p(lo.x, hi.y)], closed: true, fill: false },
                    SymTool::PartPicture => Prim::PartPicture { source: PictureSource::default(), corners: [lo, p(hi.x, lo.y), hi, p(lo.x, hi.y)], name: String::new(), data: Default::default() },
                    _ => symlib::selection::ellipse((lo + hi) * 0.5, (hi.x - lo.x).abs() / 2.0, (hi.y - lo.y).abs() / 2.0),
                };
                u.prims.push(prim);
                se.set_selection(vec![Hit::Prim(u.prims.len() - 1)]);
            }
            Some(_) => {}
        },
        (SymTool::Line, Some(q)) if clicked => match se.start.take() {
            None => se.start = Some(q),
            Some(a) if !a.same(q) => {
                u.prims.push(Prim::Line { a, b: q, dashed: false });
                se.drawn.first = Some(Hit::Prim(u.prims.len() - 1));
            }
            Some(_) => {}
        },
        _ => {}
    }

    // Drawing
    let mut d = EguiDraw { painter: &painter, origin, zoom: se.zoom, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
    let inst = symbol_preview(u);
    // The context (review R37.11): the rest of the base configuration marked as taken over
    // (R38.17), not to be chosen; `{count}` stays as written and no copies are drawn (R37.12).
    // Taken over wins over repeated per piece (reviews R41.7, R41.10): each element is drawn
    // once here, the copies only in the preview.
    let peers = se.peer_from.unwrap_or(under.len()).min(under.len());
    render::draw_prims(&mut marks::PatternDraw { inner: &mut d, mark: marks::Mark::Inherited }, &under[..peers], &inst, Ink::Line);
    render::draw_prims(&mut d, &under[peers..], &inst, Ink::Line);
    // While an option is edited: the grey element picked with a click stands out, it is
    // the one the menu acts on.
    if let Some(g) = &ghosts {
        let n = g.sources.len().min(under.len());
        let picked = se.ghost_pick.as_ref().and_then(|e| g.sources.iter().position(|x| x.as_ref() == Some(e)));
        if let Some(i) = picked.filter(|i| *i < n) {
            let mut h = EguiDraw { painter: &painter, origin, zoom: se.zoom, pal: &pal, force: Some(Ink::Highlight), mirror: None, textures: None, links: Vec::new() };
            render::draw_prims(&mut h, std::slice::from_ref(&under[i]), &inst, Ink::Highlight);
        }
    }
    // What the value changes of other layers is on its layer, to be chosen, marked as
    // changed (review R38.10).
    let mine = se.changed_from.unwrap_or(u.prims.len()).min(u.prims.len());
    if se.hidden_2d.is_empty() {
        render::draw_prims(&mut d, &u.prims[..mine], &inst, Ink::Line);
    } else {
        for (i, q) in u.prims[..mine].iter().enumerate() {
            match (se.hidden_2d.contains(&i), se.expert.faded) {
                (false, _) => render::draw_prims(&mut d, std::slice::from_ref(q), &inst, Ink::Line),
                (true, true) => render::draw_prims(&mut marks::PatternDraw { inner: &mut d, mark: marks::Mark::Inherited }, std::slice::from_ref(q), &inst, Ink::Line),
                (true, false) => {}
            }
        }
    }
    render::draw_prims(&mut marks::PatternDraw { inner: &mut d, mark: marks::Mark::Changed }, &u.prims[mine..], &inst, Ink::Line);
    // What the marks drawn mean, only those used (review R39.3).
    let mut used = Vec::new();
    if peers > 0 {
        used.push(marks::Mark::Inherited);
    }
    if mine < u.prims.len() {
        used.push(marks::Mark::Changed);
    }
    marks::painted_legend(&painter, rect, &used, pal.text);
    let sel = se.selection();
    for h in &sel {
        if let Hit::Prim(i) = h {
            if let Some(prim) = u.prims.get(*i) {
                render::draw_prims(&mut d, std::slice::from_ref(prim), &inst, Ink::Selected);
                // The point a text is aligned to: a small cross.
                if let Prim::Text { pos, .. } | Prim::Field { pos, .. } = prim {
                    let c = to_screen(*pos);
                    let stroke = Stroke::new(1.0, pal.selected);
                    painter.line_segment([c - vec2(4.0, 0.0), c + vec2(4.0, 0.0)], stroke);
                    painter.line_segment([c - vec2(0.0, 4.0), c + vec2(0.0, 4.0)], stroke);
                }
                // The handles of a curve stand off its points (direct selection).
                if let (Prim::Curve { pts, handles, closed, .. }, SymTool::Direct) = (prim, se.tool) {
                    for (i, (a, h)) in pts.iter().zip(handles).enumerate() {
                        for (_, end) in h.iter().enumerate().filter(|(k, e)| !e.same(*a) && symbol_grips::handle_works(i, *k, pts.len(), *closed)) {
                            d.line(*a, *end, 0.1, Ink::Selected, false);
                        }
                    }
                }
            }
        }
    }
    draw_group_frame(se, u, &painter, &pal, to_screen);
    draw_handles(ui, se, u, &painter, &pal, to_screen, resp.hover_pos());
    for (i, pin) in u.pins.iter().enumerate() {
        let ink = if sel.contains(&Hit::Pin(i)) { Ink::Selected } else { Ink::Pin };
        pin_drawn(&mut d, pin.pos, &pin.label, (0.7, 1.6), ink);
    }
    previews(se, &painter, &pal, (origin, rect, ptr, snapped), modifiers, to_screen);
    if let (Some(q), true) = (snapped, !matches!(se.tool, SymTool::Select | SymTool::Direct)) {
        let c = pos2(origin.x + q.x * se.zoom, origin.y + q.y * se.zoom);
        painter.circle_stroke(c, 3.0, Stroke::new(1.0, pal.ghost));
    }
    if let Some(q) = ptr {
        painter.text(rect.left_top() + vec2(6.0, 6.0), egui::Align2::LEFT_TOP, format!("x {:.1}  y {:.1} mm", q.x, q.y), egui::FontId::monospace(11.0), pal.frame);
    }
}

/// The frame of the selection (dashed); while it turns, turned with it.
pub fn draw_group_frame(se: &SymbolEditor, u: &UserSymbol, painter: &egui::Painter, pal: &Palette, to_screen: impl Fn(P) -> Pos2) {
    let Some(r) = selection_frame(se, u) else { return };
    let deg = se.group_turn.as_ref().map_or(0.0, |(_, _, t)| t.deg);
    let pivot = se.group_turn.as_ref().map_or(r.center(), |(_, c, _)| *c);
    let corners = [r.min, p(r.max.x, r.min.y), r.max, p(r.min.x, r.max.y), r.min].map(|q| to_screen(pivot + (q - pivot).turned(deg)));
    painter.add(egui::Shape::dashed_line(&corners, Stroke::new(1.0, pal.selected), 5.0, 3.0));
}

/// The corners of a frame drawn from `a` to `q`: with Shift (`shift`) a square, with Alt
/// (`alt`) `a` is its middle.
pub fn boxed(a: P, q: P, (shift, alt): (bool, bool)) -> (P, P) {
    let mut d = q - a;
    if shift {
        let m = d.x.abs().max(d.y.abs());
        d = p(m.copysign(d.x), m.copysign(d.y));
    }
    if alt {
        (a - d, a + d)
    } else {
        (a, a + d)
    }
}

/// The element being drawn, the selection frame and the alignment lines.
pub fn previews(se: &SymbolEditor, painter: &egui::Painter, pal: &Palette, (origin, rect, ptr, snapped): (Pos2, egui::Rect, Option<P>, Option<P>), modifiers: (bool, bool), to_screen: impl Fn(P) -> Pos2) {
    let mut g = EguiDraw { painter, origin, zoom: se.zoom, pal, force: Some(Ink::Ghost), mirror: None, textures: None, links: Vec::new() };
    if let (Some(a), Some(q)) = (se.start, snapped) {
        match se.tool {
            SymTool::Line => g.line(a, q, 0.25, Ink::Ghost, false),
            SymTool::Rect => {
                let (lo, hi) = boxed(a, q, modifiers);
                g.rect(lo, hi, 0.25, Ink::Ghost, false);
            }
            SymTool::Ellipse => {
                let (lo, hi) = boxed(a, q, modifiers);
                if let Prim::Curve { pts, handles, .. } = symlib::selection::ellipse((lo + hi) * 0.5, (hi.x - lo.x).abs() / 2.0, (hi.y - lo.y).abs() / 2.0) {
                    g.poly(&symbols::curve_points(&pts, &handles, true, 16), true, 0.25, Ink::Ghost, false);
                }
            }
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
                let n = pts.len();
                for (i, (a, h)) in pts.iter().zip(&handles).enumerate() {
                    painter.rect_stroke(egui::Rect::from_center_size(to_screen(*a), vec2(5.0, 5.0)), 0.0, Stroke::new(1.0, pal.ghost), egui::StrokeKind::Inside);
                    // (No handle before the first point: it shapes nothing.)
                    for (_, end) in h.iter().enumerate().filter(|(k, e)| !e.same(*a) && !(i == 0 && *k == 0)) {
                        g.line(*a, *end, 0.1, Ink::Ghost, false);
                        painter.circle_stroke(to_screen(*end), 3.0, Stroke::new(1.0, pal.ghost));
                    }
                }
                // Over the first point: a click closes the curve.
                if n >= 3 && se.points[0].dist(q) < 6.0 / se.zoom {
                    painter.circle_stroke(to_screen(se.points[0]), 7.0, Stroke::new(1.5, pal.selected));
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
pub fn draw_handles(ui: &egui::Ui, se: &SymbolEditor, u: &UserSymbol, painter: &egui::Painter, pal: &Palette, to_screen: impl Fn(P) -> Pos2, hover: Option<Pos2>) {
    let h = handles(se, u, to_screen);
    let dragging = se
        .grip
        .as_ref()
        .map(|(g, _)| Handle::Grip(g.grip))
        .or(se.scaling.as_ref().map(|(_, _, (x, y))| Handle::Grip(openecraft_core::grips::Grip::Frame(*x, *y))))
        .or(se.turning.as_ref().or(None).map(|_| Handle::Turn))
        .or(se.group_turn.as_ref().map(|_| Handle::Turn));
    let hover_handle = hover.filter(|_| se.drag.is_none() && dragging.is_none()).and_then(|s| h.hit(s));
    h.cursor(ui.ctx(), hover_handle, dragging);
    let turning = se.turning.as_ref().map(|(_, t)| t.deg).or(se.group_turn.as_ref().map(|(_, _, t)| t.deg)).zip(hover).map(|(deg, s)| (s, deg));
    h.draw(painter, (pal.selected, pal.paper), dragging.or(hover_handle), turning);
}

/// The select tool: the turning handle and the grips of the selected element; else the
/// element or connection point under the pointer, dragged with the others selected
/// (Ctrl + click adds it to the selection or takes it out); on an empty place a frame
/// selects what lies inside it.
pub fn select(ui: &egui::Ui, se: &mut SymbolEditor, u: &mut UserSymbol, resp: &egui::Response, (to_mm, to_screen): (impl Fn(Pos2) -> P + Copy, impl Fn(P) -> Pos2 + Copy), (ptr, clicked): (Option<P>, bool)) {
    let tol = 6.0 / se.zoom;
    let ctrl = ui.input(|i| i.modifiers.command);
    if resp.drag_started_by(PointerButton::Primary) {
        if let Some(s) = ui.input(|i| i.pointer.press_origin()) {
            let q = to_mm(s);
            // The handles first: of the frame of the selection, of an element with a
            // frame of its own, or the points of the element (direct selection).
            let hit = handles(se, u, to_screen).hit(s);
            if let (Some(r), Some(h)) = (selection_frame(se, u), hit) {
                let sel = se.selection();
                let from = symlib::selection::copy(u, &sel);
                match h {
                    Handle::Turn => se.group_turn = Some((from, r.center(), Turn::new(r.center(), q))),
                    Handle::Grip(openecraft_core::grips::Grip::Frame(x, y)) => se.scaling = Some((from, r, (x, y))),
                    Handle::Grip(_) => {}
                }
                return;
            }
            match (se.selected(u).filter(|_| se.drawn.more.is_empty()), hit) {
                (Some(i), Some(Handle::Turn)) => se.turning = symbol_grips::start_turn(&u.prims[i]).map(|t| (t.clone(), Turn::new(t.pivot, q))),
                // Alt on a point of the direct selection pulls its handles out (a line or
                // polyline becomes a curve for it).
                (Some(i), Some(Handle::Grip(openecraft_core::grips::Grip::Point(k)))) if se.tool == SymTool::Direct && ui.input(|i| i.modifiers.alt) && k < symbol_grips::HANDLE => {
                    if let Some(c) = symlib::selection::to_curve(&u.prims[i], false) {
                        u.prims[i] = c;
                    }
                    se.grip = symbol_grips::pull_handles(&u.prims[i], k).map(|g| (g, None));
                    se.pulling_out = se.grip.is_some();
                }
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
                        se.drag_origin = selection_corner(u, &se.selection()).map(|c| (q, c));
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
    // The selection turned as a whole about the middle of its frame, as an element is
    // (steps of 15°, free with Alt).
    if let (Some((from, pivot, mut turn)), Some(q)) = (se.group_turn.clone(), resp.interact_pointer_pos().map(to_mm)) {
        if let Some(deg) = turn.to(ui.input(|i| i.modifiers.alt), pivot, q) {
            let sel = se.selection();
            symlib::selection::turn(u, &sel, &from, pivot, deg);
            se.group_turn = Some((from, pivot, turn));
        }
        if resp.drag_stopped() {
            se.stop_drag();
        }
        return;
    }
    // The selection stretched by a grip of its frame (Shift: evenly, Alt: from the middle).
    if let (Some((from, r, grip)), Some(q)) = (se.scaling.clone(), resp.interact_pointer_pos().map(to_mm)) {
        let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
        let to = symlib::snap(q, se.step());
        let (pivot, sx, sy) = symbol_grips::stretch(r, grip, to, shift, alt);
        let sel = se.selection();
        symlib::selection::scale(u, &sel, &from, pivot, (sx, sy));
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
                    // With Alt a handle of a curve moves alone, the opposite one stays.
                    if ui.input(|i| i.modifiers.alt) && !se.pulling_out {
                        symbol_grips::drag_alone(&mut u.prims[i], g, at);
                    } else {
                        symbol_grips::drag(&mut u.prims[i], g, at);
                    }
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
        move_selection(se, u, last, q);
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
    if resp.double_clicked() {
        // A double click on a point of the direct selection makes it round or a corner.
        if let (SymTool::Direct, Some(i), Some(s)) = (se.tool, se.selected(u), resp.interact_pointer_pos()) {
            if let Some(Handle::Grip(openecraft_core::grips::Grip::Point(k))) = handles(se, u, to_screen).hit(s).filter(|h| matches!(h, Handle::Grip(openecraft_core::grips::Grip::Point(k)) if *k < symbol_grips::HANDLE)) {
                if let Some(c) = symlib::selection::to_curve(&u.prims[i], false) {
                    u.prims[i] = c;
                }
                openecraft_core::symbols::curves::toggle_round(&mut u.prims[i], k);
                return;
            }
        }
        // A double click on an element opens its properties (a text: to be written there).
        if let Some(h) = ptr.and_then(|q| symlib::hit(u, q, tol)) {
            se.set_selection(vec![h]);
            se.props = true;
            if let Hit::Prim(i) = h {
                se.focus_text = matches!(u.prims.get(i), Some(Prim::Text { .. }));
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
            // Ctrl + click beside the elements keeps the selection.
            (None, true) => {}
            (h, false) => se.set_selection(h.into_iter().collect()),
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

pub fn add_block(se: &mut SymbolEditor, u: &mut UserSymbol, pos: P) {
    u.prims.push(Prim::PropertyBlock(PropertyBlock {
        rows: vec![BlockRow::Field(FieldKind::FunctionText), BlockRow::Property("part.number".into()), BlockRow::Property("function.manufacturer".into())],
        pos, step: p(0., 3.), size: 2.5, anchor: Anchor::Left, angle: 0., align: BlockAlign::Start, color: None,
    }));
    se.drawn.first = Some(Hit::Prim(u.prims.len() - 1));
}

/// The variables the texts of `doc` may hold (review R41.11), each with what it is filled
/// in with: `{count}` and the parameters of a family by their keys (a choice by its name).
/// The text box of a text with the menu of the variables beside it (review R41.11); gives
/// the rectangles of the row and of the box. Top aligned: centred, the box grew over the
/// row below it.
pub fn text_with_variables(ui: &mut egui::Ui, text: &mut String, vars: &[(String, String)], focus: bool) -> (egui::Rect, egui::Rect) {
    let row = ui.horizontal_top(|ui| {
        // Room for the menu beside it.
        let r = ui.add(egui::TextEdit::multiline(text).desired_width((ui.available_width() - 40.0).max(60.0)));
        if focus {
            r.request_focus();
        }
        ui.menu_button("{…}", |ui| {
            for (place, what) in vars {
                if ui.button(format!("{place}  {what}")).clicked() {
                    text.push_str(place);
                    ui.close();
                }
            }
            ui.separator();
            ui.weak(tr("Device tag and label: the tools Tag field and Label field"));
        })
        .response
        .on_hover_text(tr("Variables filled in where the device is drawn: the number of pieces and the values of the parameters"));
        r.rect
    });
    (row.response.rect, row.inner)
}

pub fn text_variables(prj: &Project, doc: &family::Doc) -> Vec<(String, String)> {
    // The one list of the names (`props_ui::names_of`, review R55.4), as `{name}` in a text.
    let vars = match doc {
        family::Doc::Family(k) => family::expert::variables(prj, k),
        _ => Vec::new(),
    };
    family::props_ui::names_of(&vars, openecraft_core::families::schema::ElementKind::Drawn, openecraft_parts::rules::TEXT, true).into_iter().map(|(n, what)| (format!("{{{n}}}"), what)).collect()
}

/// Whether the keys pressed delete the selection in the symbol editor: Del only, not
/// Backspace (review R41.5).
pub fn deletes(i: &egui::InputState) -> bool {
    i.key_pressed(Key::Delete) && !i.key_pressed(Key::Backspace)
}

pub fn add_pin(se: &mut SymbolEditor, u: &mut UserSymbol, pos: P) {
    if !u.pins.iter().any(|pin| pin.pos.same(pos)) {
        let label = symlib::next_pin_label(u);
        u.pins.push(UserPin { pos, label: label.clone(), internal: false });
        se.drawn.first = Some(Hit::Pin(u.pins.len() - 1));
        // Of a family: a connection of its list too (concept v2 0.5).
        if matches!(se.doc, family::Doc::Family(_)) {
            se.new_pin = Some(label);
        }
    }
}


#[cfg(test)]
mod tests;
