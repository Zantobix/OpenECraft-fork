//! The editor of device families and symbols: the drawing on the left; on the right the
//! options of the family (shown or not) and its variants over the common graphics, each
//! with its 3D model, installation plan symbol and schematic symbol – a click on one of
//! them shows it in the drawing. The properties are edited in a window of their own. A
//! symbol without a family is edited the same way, with its schematic only.

use openecraft_core::families::schema as schema_rank;
use super::*;
use openecraft_core::families::drawings::{self, Drawing};
use openecraft_core::families;
use openecraft_core::issue::Severity;
use openecraft_core::installation;
use openecraft_core::model::families::{DeviceFamily, OldForm, Variant};
use openecraft_core::symbols::layers::{self as lay, LayerRole, SymbolLayer};
use crate::app::symbol_editor::marks::{self, Mark};

/// An order number pattern as example (not translated: it is data).
pub const PATTERN_EXAMPLE: &str = "0188{variant:1=03,2=10}{usb?=U}";

/// What the editor edits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Doc {
    #[default]
    None,
    Family(String),
    Symbol(String),
}

/// What the panels of the editor show: at the right the parameters of the family (R33.2:
/// a folder each, its values as layers, over the common graphics); at the left the
/// structure of what is edited (R33.7: the bodies of the 3D model, the elements of a
/// drawing) with the settings of what is chosen below the list (R34.8: the same in 2D
/// and 3D).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidePane {
    #[default]
    Parameters,
    Structure,
    /// The settings of what is chosen in the structure: a docked tab of its own below it
    /// (review R35.6).
    Settings,
    /// The further views (B15.1): the two views not edited, docked at the left or the right
    /// (R36.3) or a window of its own.
    Preview,
}

impl SidePane {
    pub fn title(self) -> &'static str {
        match self {
            SidePane::Parameters => tr_const!("Parameters"),
            SidePane::Structure => tr_const!("Structure"),
            SidePane::Settings => tr_const!("Properties"),
            SidePane::Preview => tr_const!("Further views"),
        }
    }
}

/// The pane at the right as it is first arranged: a tab with the parameters.
pub fn side_tree() -> egui_tiles::Tree<SidePane> {
    let mut tiles = egui_tiles::Tiles::default();
    let params = tiles.insert_pane(SidePane::Parameters);
    let root = tiles.insert_tab_tile(vec![params]);
    egui_tiles::Tree::new(egui::Id::unique("symed_side"), root, tiles)
}

/// The panel at the left (R33.7, R35.6): in two parts, each a docked tab as the panes of
/// the main window are – the structure of what is edited at the top, the settings of what
/// is chosen in it below; the line between them is dragged.
pub fn left_tree() -> egui_tiles::Tree<SidePane> {
    let mut tiles = egui_tiles::Tiles::default();
    let list = tiles.insert_pane(SidePane::Structure);
    let settings = tiles.insert_pane(SidePane::Settings);
    let top = tiles.insert_tab_tile(vec![list]);
    let bottom = tiles.insert_tab_tile(vec![settings]);
    let mut linear = egui_tiles::Linear::new(egui_tiles::LinearDir::Vertical, vec![top, bottom]);
    linear.shares.set_share(top, 0.45);
    linear.shares.set_share(bottom, 0.55);
    let root = tiles.insert_container(linear);
    egui_tiles::Tree::new(egui::Id::unique("symed_left"), root, tiles)
}

/// Whether the panel at the left has both its panes (else it is arranged anew).
pub fn left_tree_whole(tree: &egui_tiles::Tree<SidePane>) -> bool {
    [SidePane::Structure, SidePane::Settings].iter().all(|p| tree.tiles.find_pane(p).is_some())
}

/// Shows the settings of what is chosen (a gear, a double click, the ribbon): the pane
/// Structure at the left with the settings below its list (R34.8).
pub fn show_settings(se: &mut SymbolEditor) {
    se.left_closed = false;
}

/// Puts pane `pane` back into the panel, as a tab of the outermost tabs.
pub fn side_add(tree: &mut egui_tiles::Tree<SidePane>, pane: SidePane) {
    let id = tree.tiles.insert_pane(pane);
    match tree.root.and_then(|r| tree.tiles.get_mut(r)) {
        Some(egui_tiles::Tile::Container(c)) => c.add_child(id),
        _ => tree.root = Some(tree.tiles.insert_tab_tile(vec![id])),
    }
}

/// Puts pane `pane` into the panel below what is there (the preview docked, R36.3), or
/// takes it out (`on` false).
pub fn side_keep(tree: &mut egui_tiles::Tree<SidePane>, pane: SidePane, on: bool) {
    match (tree.tiles.find_pane(&pane), on) {
        (Some(id), false) => {
            tree.remove_recursively(id);
        }
        (None, true) => {
            let id = tree.tiles.insert_pane(pane);
            let tab = tree.tiles.insert_tab_tile(vec![id]);
            match tree.root.and_then(|r| tree.tiles.get_mut(r)) {
                Some(egui_tiles::Tile::Container(egui_tiles::Container::Linear(l))) if l.dir == egui_tiles::LinearDir::Vertical => {
                    l.add_child(tab);
                    l.shares.set_share(tab, 1.0);
                }
                _ => {
                    let mut kids = tree.root.into_iter().collect::<Vec<_>>();
                    kids.push(tab);
                    let mut linear = egui_tiles::Linear::new(egui_tiles::LinearDir::Vertical, kids);
                    linear.shares.set_share(tab, 1.0);
                    tree.root = Some(tree.tiles.insert_container(linear));
                }
            }
        }
        _ => {}
    }
}

/// A panel holding only pane `pane` (the preview docked at the left while the structure
/// is closed, R36.3).
pub fn lone_tree(pane: SidePane, id: &str) -> egui_tiles::Tree<SidePane> {
    let mut tiles = egui_tiles::Tiles::default();
    let p = tiles.insert_pane(pane);
    let root = tiles.insert_tab_tile(vec![p]);
    egui_tiles::Tree::new(egui::Id::unique(id), root, tiles)
}

/// What the pane menu of a tab bar of the panel asked for.
pub enum SideRequest {
    Float(SidePane),
    Split(SidePane, egui_tiles::LinearDir),
    Help,
    /// The "?" of a pane: its page of the help.
    HelpFor(SidePane),
    /// A pane closed by the cross of its tab.
    Close(SidePane),
    /// The preview docked at the other side (R36.3).
    Dock(PreviewDock),
}

/// Draws the panes at the right with their tab bars, as the panes of the main window are.
pub struct SideTabs<'a> {
    pub draw: &'a mut dyn FnMut(&mut egui::Ui, SidePane),
    pub request: Option<SideRequest>,
    /// The panes float in a window of their own (the preview, R37.8): their menu offers
    /// docking, not floating.
    pub floating: bool,
    /// The pane Parameters is the layers (level Advanced, concept v2 0.1).
    pub layers: bool,
}

impl egui_tiles::Behavior<SidePane> for SideTabs<'_> {
    fn pane_ui(&mut self, ui: &mut egui::Ui, _tile: egui_tiles::TileId, pane: &mut SidePane) -> egui_tiles::UiResponse {
        (self.draw)(ui, *pane);
        egui_tiles::UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &SidePane) -> egui::WidgetText {
        match pane {
            SidePane::Parameters if self.layers => tr("Layers").into(),
            _ => tr(pane.title()).into(),
        }
    }

    /// A tab holding several panes is named after them.
    fn tab_title_for_tile(&mut self, tiles: &egui_tiles::Tiles<SidePane>, tile: egui_tiles::TileId) -> egui::WidgetText {
        let mut panes = Vec::new();
        let mut open = vec![tile];
        while let Some(id) = open.pop() {
            match tiles.get(id) {
                Some(egui_tiles::Tile::Pane(p)) => panes.push(*p),
                Some(egui_tiles::Tile::Container(c)) => open.extend(c.children_vec().into_iter().rev()),
                None => {}
            }
        }
        panes.iter().map(|p| tr(p.title())).collect::<Vec<_>>().join(" + ").into()
    }

    fn tab_title_spacing(&self, _visuals: &egui::Visuals) -> f32 {
        8.0
    }

    /// The structure with the settings closes as the panes of the main window do; the
    /// parameters stay, the preview closes by its menu (R37.8).
    fn is_tab_closable(&self, tiles: &egui_tiles::Tiles<SidePane>, tile: egui_tiles::TileId) -> bool {
        matches!(tiles.get_pane(&tile), Some(SidePane::Structure | SidePane::Settings))
    }

    fn on_tab_close(&mut self, tiles: &mut egui_tiles::Tiles<SidePane>, tile: egui_tiles::TileId) -> bool {
        if let Some(p) = tiles.get_pane(&tile) {
            self.request = Some(SideRequest::Close(*p));
        }
        true
    }

    fn top_bar_right_ui(&mut self, tiles: &egui_tiles::Tiles<SidePane>, ui: &mut egui::Ui, tile: egui_tiles::TileId, tabs: &egui_tiles::Tabs, _scroll: &mut f32) {
        let Some(pane) = tabs.active.and_then(|id| tiles.get_pane(&id)).copied() else { return };
        ui.add_space(4.0);
        // An id of its own for the button of each pane (R37.9: the tab bars of two panels
        // gave their buttons the same one, so both were lit and the menu did not open).
        let r = ui.push_id(("symed_pane_menu", menu_salt(pane), tile), |ui| icons::button(ui, Icon::Dots, tr("Pane menu"))).inner;
        // Concept v2 0.9 (review R44.7): a "?" in the head of every pane opens its page.
        if ui.push_id(("symed_pane_help", menu_salt(pane), tile), |ui| icons::button(ui, Icon::Help, &tr_fmt!("Help: {}", tr(HelpTopic::of_pane(pane).title())))).inner.clicked() {
            self.request = Some(SideRequest::HelpFor(pane));
        }
        egui::Popup::menu(&r).show(|ui| {
            // The preview: docked at either side, floating, closed – only here (R37.8).
            if pane == SidePane::Preview {
                for (to, icon, name) in [(PreviewDock::Left, Icon::ChevronLeft, tr("Dock left")), (PreviewDock::Right, Icon::ChevronRight, tr("Dock right"))] {
                    if icons::text_button(ui, icon, name).clicked() {
                        self.request = Some(SideRequest::Dock(to));
                        ui.close();
                    }
                }
                if !self.floating && icons::text_button(ui, Icon::Float, tr("Float")).on_hover_text(tr("Show the pane as a window inside the editor")).clicked() {
                    self.request = Some(SideRequest::Float(pane));
                    ui.close();
                }
                if icons::text_button(ui, Icon::Close, tr("Close")).clicked() {
                    self.request = Some(SideRequest::Close(pane));
                    ui.close();
                }
                return;
            }
            if tabs.children.len() > 1 {
                if icons::text_button(ui, Icon::SplitRight, tr("Split right")).on_hover_text(tr("Show the pane beside its tabs")).clicked() {
                    self.request = Some(SideRequest::Split(pane, egui_tiles::LinearDir::Horizontal));
                    ui.close();
                }
                if icons::text_button(ui, Icon::SplitDown, tr("Split down")).on_hover_text(tr("Show the pane below its tabs")).clicked() {
                    self.request = Some(SideRequest::Split(pane, egui_tiles::LinearDir::Vertical));
                    ui.close();
                }
                ui.separator();
            }
            if icons::text_button(ui, Icon::Float, tr("Float")).on_hover_text(tr("Show the pane as a window inside the editor")).clicked() {
                self.request = Some(SideRequest::Float(pane));
                ui.close();
            }
            if icons::text_button(ui, Icon::Help, tr("Help")).clicked() {
                self.request = Some(SideRequest::Help);
                ui.close();
            }
        });
    }

    fn simplification_options(&self) -> egui_tiles::SimplificationOptions {
        egui_tiles::SimplificationOptions { all_panes_must_have_tabs: true, ..Default::default() }
    }
}

/// Draws `tree` with `behavior` under an id of its own (review R38.8: the resize lines
/// of the panels at the left and the right had the same id, so that dragging one moved the
/// other: egui_tiles names them by the place of the `Ui` and the tile only).
pub fn tree_ui(ui: &mut egui::Ui, tree: &mut egui_tiles::Tree<SidePane>, behavior: &mut dyn egui_tiles::Behavior<SidePane>) {
    ui.push_id(tree.id(), |ui| tree.ui(behavior, ui));
}

/// What tells the menu buttons of the panes apart (R37.9).
pub fn menu_salt(pane: SidePane) -> u8 {
    match pane {
        SidePane::Parameters => 0,
        SidePane::Structure => 1,
        SidePane::Settings => 2,
        SidePane::Preview => 3,
    }
}

/// Puts pane `pane` beside the tabs it is one of: on their right or below.
pub fn side_split(tree: &mut egui_tiles::Tree<SidePane>, pane: SidePane, dir: egui_tiles::LinearDir) {
    use egui_tiles::{Container, Tile};
    let Some(id) = tree.tiles.find_pane(&pane) else { return };
    let Some(parent) = tree.tiles.parent_of(id) else { return };
    let Some(Tile::Container(c)) = tree.tiles.get_mut(parent) else { return };
    if !matches!(c, Container::Tabs(_)) || c.num_children() < 2 {
        return;
    }
    c.remove_child(id);
    if let Container::Tabs(t) = c {
        t.active = t.children.first().copied();
    }
    let new = tree.tiles.insert_tab_tile(vec![id]);
    let linear = tree.tiles.insert_container(egui_tiles::Linear::new(dir, vec![parent, new]));
    match tree.tiles.parent_of(parent).and_then(|g| tree.tiles.get_mut(g)) {
        Some(Tile::Container(g)) => {
            let _ = g.replace_child(parent, linear);
        }
        _ => tree.root = Some(linear),
    }
}

/// The title of tab `tab` of the ribbon of the editor (0 Start, 1 the drawings, 2 the 3D
/// model): the drawings' tab is named as the button of the view that shows them (review
/// R35.10: it said "Draw" while the button said "2D").
pub fn tab_title(tab: u8) -> &'static str {
    match tab {
        0 => tr("Start"),
        1 => tr("2D"),
        _ => tr("3D"),
    }
}

/// The drawing shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    Model,
    Plan,
    #[default]
    Schematic,
}

impl View {
    /// The views in their order (3D, installation plan, schematic) with their drawing and
    /// title: the one table the views are read from.
    pub const ALL: [(View, Option<Drawing>, &'static str); 3] = [
        (View::Model, None, tr_const!("3D model")),
        (View::Plan, Some(Drawing::Plan), tr_const!("Installation plan symbol")),
        (View::Schematic, Some(Drawing::Schematic), tr_const!("Schematic symbol")),
    ];

    fn row(self) -> (View, Option<Drawing>, &'static str) {
        Self::ALL.into_iter().find(|r| r.0 == self).unwrap_or(Self::ALL[0])
    }

    /// The views with a drawing (installation plan, schematic).
    pub fn drawings() -> impl Iterator<Item = View> {
        Self::ALL.into_iter().filter(|r| r.1.is_some()).map(|r| r.0)
    }

    pub fn drawing(self) -> Option<Drawing> {
        self.row().1
    }

    pub fn title(self) -> &'static str {
        tr(self.row().2)
    }

    /// The two views beside this one, in the order of [`View::ALL`]: what the further views
    /// show (B15.1).
    pub fn others(self) -> [View; 2] {
        let o: Vec<View> = Self::ALL.into_iter().map(|r| r.0).filter(|v| *v != self).collect();
        [o[0], o[1]]
    }
}

/// Goes to `view` of the document open (the views of the family in the ribbon, a click on
/// one of the further views): from the overview or the base form to the model, the first
/// variant of a family without a number (`model_row`); from the overview to a drawing, the base
/// form. A drawing begun ends.
pub fn go_to_view(se: &mut SymbolEditor, prj: &Project, view: View) {
    if view.drawing().is_none() {
        if matches!(se.row, Row::Family | Row::Base) {
            se.row = model_row(prj, &se.doc);
        }
    } else if se.row == Row::Family {
        se.row = Row::Base;
    }
    if se.view != view {
        se.drawn.first = None;
        se.start = None;
    }
    se.view = view;
}

/// A row of the lists on the right.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Row {
    /// The main page of a family: its name, base, product series, presets, values and
    /// products.
    Family,
    #[default]
    Base,
    Variant(String),
    Option(String),
}

/// A variant or option as the lists show it.
#[derive(Clone, Debug, Default)]
pub struct Member {
    pub key: String,
    pub name: String,
    /// Part of a variant, accessory of an option.
    pub part: String,
    /// Inherited from a base family (not changed here).
    pub inherited: bool,
    pub change: bool,
    /// Options: the variants it is available for (empty: every one).
    pub fits: Vec<String>,
    /// Options: the parameter it is a value of (the folder of its layers); empty: an
    /// option of its own, yes or no.
    pub group: String,
}

/// Whether value `n` of `os` can move one place up (`up`) or down inside its parameter
/// (review R35.2: the bottom value of a folder could still be moved down): there is an
/// own value of the same parameter above or below it.
pub fn can_move(os: &[Member], n: usize, up: bool) -> bool {
    let Some(o) = os.get(n) else { return false };
    let group = families::translated(&o.group);
    let same = |x: &Member| !x.inherited && families::translated(&x.group) == group;
    !o.inherited && if up { os[n + 1..].iter().any(same) } else { os[..n].iter().any(same) }
}

/// Whether the pieces of the 3D model of `bodies` are put side by side (review R35.11):
/// every body repeated, moved or grown by the number steps by the width of one piece.
pub fn side_by_side(bodies: &[openecraft_parts::bodies::Body]) -> bool {
    openecraft_parts::bodies::all_side_by_side(bodies)
}

/// The state of the switch "Pieces side by side" of family `k` (review R49.8): none where
/// nothing is repeated per piece, else whether every body repeated per piece and every
/// element of a drawing repeated by the number lies one piece further right.
pub fn pieces_side_by_side(prj: &Project, k: &str) -> Option<bool> {
    let list = bodies::layered(prj, k);
    let drawn: Vec<&UserSymbol> = [Drawing::Schematic, Drawing::Plan].into_iter().filter_map(|w| drawings::stored(prj, &drawings::drawing_of(prj, k, w))).collect();
    let repeated_2d = |u: &UserSymbol| u.layers.iter().filter(|l| lay::repeat_of(l).0 != lay::Repeat::Once).map(|l| lay::repeat_of(l).1).collect::<Vec<_>>();
    let in_2d = drawn.iter().any(|u| !repeated_2d(u).is_empty());
    let in_3d = list.iter().any(|b| b.stepped());
    if families::pieces(prj, k).1 <= 1 || !(in_3d || in_2d) {
        return None;
    }
    let side_2d = drawn.iter().all(|u| repeated_2d(u).iter().all(|by| (by.x - piece_width_2d(u)).abs() < 1e-3 && by.y.abs() < 1e-3));
    Some(if in_3d { side_by_side(&list) && side_2d } else { side_2d })
}

/// `bodies` put side by side (`on`) or given back a step of their own: the width of one
/// piece, so that nothing moves when it is switched off.
pub fn set_side_by_side(bodies: &mut [openecraft_parts::bodies::Body], on: bool) {
    let width = openecraft_parts::bodies::piece_size(bodies, &openecraft_parts::bodies::Values::new())[0];
    for b in bodies.iter_mut().filter(|b| b.stepped()) {
        if on {
            b.steps = [openecraft_parts::bodies::PIECE.into(), String::new(), String::new()];
            b.step = [0.0; 3];
        } else {
            b.steps = Default::default();
            b.step = [width, 0.0, 0.0];
        }
    }
}

/// The width of one piece of drawing `u`: what is drawn for a device of one piece (the
/// common graphics and the layers drawn always), as [`openecraft_parts::bodies::piece_size`]
/// for the 3D model.
pub fn piece_width_2d(u: &UserSymbol) -> f32 {
    let mut all: Vec<Prim> = u.prims.clone();
    for l in u.layers.iter().filter(|l| lay::base_like(l)) {
        all.extend(lay::per_count(l, 1).prims);
    }
    let b = openecraft_core::symbols::bounds_of(&all, u.pins.iter().map(|x| x.pos));
    if b.is_valid() { b.max.x - b.min.x } else { 0.0 }
}

/// The elements of drawing `u` repeated, grown or moved by the number put side by side
/// (review R46.11: the switch acted on the 3D model only): each further piece one width of
/// a piece to the right.
pub fn set_side_by_side_2d(u: &mut UserSymbol) {
    let w = piece_width_2d(u);
    if w <= 0.0 {
        return;
    }
    for l in &mut u.layers {
        let (r, _) = lay::repeat_of(l);
        if r != lay::Repeat::Once {
            lay::set_repeat(l, r, openecraft_core::geom::P { x: w, y: 0.0 });
        }
    }
}

/// Family `f` with parameter `folder` of kind `now` and default `d` (empty: none; exactly
/// one takes its first value then); the head of the parameter and its menu (O40) set them.
pub fn with_kind(f: &DeviceFamily, os: &[Member], folder: &str, now: families::ChoiceKind, d: &str) -> DeviceFamily {
    let mut family = families::editable(f);
    let d = if now == families::ChoiceKind::Exactly && d.is_empty() { os.iter().find(|x| x.group == folder).map(|x| x.key.clone()).unwrap_or_default() } else { d.to_string() };
    let exactly_one = match now {
        families::ChoiceKind::Exactly => Some(true),
        families::ChoiceKind::AtMost => Some(false),
        families::ChoiceKind::Together => None,
    };
    families::params::own_mut(&mut family).set_group_kind(folder, exactly_one, &d);
    family
}

/// The kinds the menu of a parameter offers when it is of kind `kind` (review R35.3): a
/// choice of exactly or at most one value is not turned into values each yes or no (that
/// changes what the values mean and how they build on each other); a folder of such values
/// keeps its kind among them.
pub fn kinds_offered(kind: families::ChoiceKind) -> Vec<families::ChoiceKind> {
    let mut out = vec![families::ChoiceKind::Exactly, families::ChoiceKind::AtMost];
    if kind == families::ChoiceKind::Together {
        out.push(kind);
    }
    out
}

/// What is dragged to reorder the options (not taken for a variant): a value inside its
/// parameter, or (`parameter`) the parameter of value `key` with all its values (R36.1).
#[derive(Clone)]
pub struct OptionDrag {
    pub key: String,
    pub parameter: bool,
}

/// Whether the parameter of value `n` of `os` (a folder, or a yes/no of its own) can move
/// one place up (`up`) or down among the parameters (review R36.1): it is the family's own
/// and an own parameter is there.
pub fn can_move_parameter(os: &[Member], n: usize, up: bool) -> bool {
    let groups: Vec<&str> = os.iter().map(|o| o.group.as_str()).collect();
    let blocks = drawings::parameter_blocks(&groups);
    let Some(at) = blocks.iter().position(|b| b.contains(&n)) else { return false };
    let own = |b: &Vec<usize>| b.iter().all(|i| !os[*i].inherited);
    let next = if up { blocks.get(at + 1) } else { at.checked_sub(1).and_then(|j| blocks.get(j)) };
    own(&blocks[at]) && next.is_some_and(own)
}

/// The keys of the options of a symbol in the order of its layers.
pub fn option_keys(layers: &[SymbolLayer]) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for l in layers.iter().filter(|l| l.role == LayerRole::Option) {
        if !keys.contains(&l.key) {
            keys.push(l.key.clone());
        }
    }
    keys
}

/// Puts option `o` of a symbol at place `to` of its options: its layers move with it,
/// after the layers of the variants.
pub fn reorder_options(layers: &mut Vec<SymbolLayer>, o: &str, to: usize) {
    let mut keys = option_keys(layers);
    let Some(n) = keys.iter().position(|k| k == o) else { return };
    if to >= keys.len() || to == n {
        return;
    }
    let k = keys.remove(n);
    keys.insert(to, k);
    let opts: Vec<SymbolLayer> = layers.iter().filter(|l| l.role == LayerRole::Option).cloned().collect();
    layers.retain(|l| l.role != LayerRole::Option);
    for k in &keys {
        layers.extend(opts.iter().filter(|l| &l.key == k).cloned());
    }
}

/// Option `option` of `os` is available for variant `variant`.
pub fn offered(os: &[Member], option: &str, variant: &str) -> bool {
    os.iter().find(|o| o.key == option).is_none_or(|o| o.fits.is_empty() || o.fits.iter().any(|v| v == variant))
}

pub enum Action {
    Import,
    Export,
    /// The family or symbol into the open project.
    Adopt(Doc),
    /// A family or symbol of the open project into the library.
    FromProject(Doc),
    Save,
    Discard,
    Undo,
    Redo,
    /// The answer to the question when saving: replace (`true`) or keep as copies.
    Answer(bool),
}

/// A change of the family or the symbol made after the frame is drawn.
pub enum Edit {
    AddVariant,
    AddOption,
    Remove(Row),
    Move(String, bool),
    /// An option one place up (`true`) or down.
    MoveOption(String, bool),
    /// A variant dragged to the place of another (its index in the list).
    MoveTo(String, usize),
    /// An option dragged to the place of another (its index in the list).
    MoveOptionTo(String, usize),
    /// The parameter of an option with all its values one place up (`true`) or down
    /// (R36.1).
    MoveParameter(String, bool),
    /// The parameter of the first option dragged to the place of that of the second.
    MoveParameterTo(String, String),
    Rename(Row, String),
    /// A new name of a variant or option (of a layer of a symbol).
    Name(Row, String),
    Family(Box<DeviceFamily>),
    /// A property of an element set in a context (B10: the one way of `families::values`):
    /// target, property, value.
    Property(families::rules::Target, String, String, families::values::Context),
    /// A value of its own over the base family's taken back: target, property.
    BackToBase(families::rules::Target, String),
    OwnLayer(String, String),
    Bases(Drawing, String, Vec<String>),
    GeneralLayer(String, String),
    NewFamily,
    /// A new family as the dialog New in the library asks: named, built on the family given
    /// (empty: on none), with the drawings ticked.
    NewNamedFamily(NewEntry),
    /// The level of the family shown, kept with it (review R48: chosen in the dialog New in
    /// the library and by the buttons in the top right corner).
    Level(crate::app::symbol_editor::Level),
    /// A new base family: no variants of its own, for other families to build on.
    NewBaseFamily,
    /// A new family from the one shown: a copy (`false`) or one built on it.
    NewFamilyFrom(bool),
    NewSymbol,
    CopyBuiltin(&'static str),
    Duplicate,
    Delete,
    /// The library's version of a built-in family is replaced by the built-in one.
    TakeBuiltin,
    /// The library's version of a built-in family is kept although the built-in changed.
    KeepOwn,
    /// Another family or symbol opened, at its overview (R33.9).
    Open(Doc),
    /// A new parameter of the family (R33.11).
    AddParameter(NewParameter),
    /// A new parameter as the dialog New parameter asks it (Mock 26).
    AddNamedParameter(drawings::NamedParameter),
    /// A value more of a choice (its group).
    AddValue(String),
    /// A choice with all its values.
    RemoveGroup(String),
    /// A choice named anew (old, new name).
    RenameGroup(String, String),
    /// The offset of each further piece of the number in a drawing (x, y; R33.2, R34.6:
    /// each drawing its own).
    CountStep2d(Drawing, [f32; 2]),
    /// A layer of a drawing (by its key) repeated per piece (`true`) or drawn once
    /// (R34.6: set from the folder of the number).
    RepeatLayer(Drawing, String, bool),
    /// The offset of each further piece of the number in the 3D model (x, y, z).
    CountStep3d([f32; 3]),
    /// The pieces of the 3D model put side by side (`true`, review R35.11: the step is the
    /// width of one piece) or a step of their own again.
    SideBySide(bool),
    /// The settings of a drawing of the family changed in its overview (R37.13).
    Drawing(Drawing, Box<UserSymbol>),
    /// A connection more (the tool Connection, concept v2 0.5): its name and its point on
    /// the 3D model (none: where it lies by itself).
    AddConnection(String, Option<[f32; 3]>),
    /// The number of pieces of the family from–to (concept v2 0.2: a property of the
    /// family, not a parameter).
    Pieces(u32, u32),
    /// A connection renamed at its point (review R48 M3): old and new name.
    RenameConnection(String, String),
    /// The layer of what is drawn from `n + 1` pieces on in the drawing shown, made when it
    /// is not there and edited (review R48 M7).
    CountLayer(u32),
    /// An element of the drawing shown moved to another layer (review R48.14): the element,
    /// the key of the layer (empty: the common graphics).
    MoveElement(lay::Element, String),
    /// A rule of a target put in place of rule `index` (none: added; review R48 B), or rule
    /// `index` taken away.
    Rule(openecraft_core::families::rules::Target, Option<usize>, Option<openecraft_parts::rules::Rule>),
    /// The conditions and changes of the layers made rules (Advanced to Expert, review R48 B).
    LayersToRules,
    /// All rules of a target put in place of its rules (an order changed by dragging, a
    /// rule turned round, the base value of visible; review R49).
    Rules(openecraft_core::families::rules::Target, Vec<openecraft_parts::rules::Rule>),
}

/// The kinds of parameter the pane Parameters adds (R33.11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewParameter {
    /// A number (the outlets of a socket outlet).
    Count,
    /// A choice of exactly one value, with a default.
    Exactly,
    /// A choice of none or one value.
    AtMost,
    /// Yes or no.
    YesNo,
}

impl NewParameter {
    /// The kind of parameter of the model.
    pub fn kind(self) -> drawings::ParameterKind {
        match self {
            NewParameter::Count => drawings::ParameterKind::Count,
            NewParameter::Exactly => drawings::ParameterKind::Exactly,
            NewParameter::AtMost => drawings::ParameterKind::AtMost,
            NewParameter::YesNo => drawings::ParameterKind::YesNo,
        }
    }

    pub const ALL: [NewParameter; 4] = [NewParameter::Count, NewParameter::Exactly, NewParameter::AtMost, NewParameter::YesNo];

    pub fn title(self) -> &'static str {
        match self {
            NewParameter::Count => tr("Number of pieces (count)"),
            NewParameter::Exactly => tr("Choice: exactly one"),
            NewParameter::AtMost => tr("Choice: at most one"),
            NewParameter::YesNo => tr("Yes / no"),
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            NewParameter::Count => tr("A number from a smallest to a largest one (the outlets of a socket outlet): the variants are made from it, each further piece moved by an offset"),
            NewParameter::Exactly => tr("Values of which always exactly one is chosen, one of them the default (mounted flush or surface)"),
            NewParameter::AtMost => tr("Values of which none or one is chosen (no degree of protection, IP44 or IP55)"),
            NewParameter::YesNo => tr("Something a device has or has not (a USB charger)"),
        }
    }
}

/// The variants and options of the edited family or symbol.
pub fn members(prj: &Project, doc: &Doc) -> (Vec<Member>, Vec<Member>) {
    match doc {
        Doc::Family(k) => {
            let own = |f: &DeviceFamily| f.key != *k;
            let vs = families::variants(prj, k)
                .into_iter()
                .map(|(f, v)| Member { key: v.key.clone(), name: families::name_of(f, &v.name), part: v.part.clone(), inherited: own(f), change: false, fits: Vec::new(), group: String::new() })
                .collect();
            let os = families::options(prj, k)
                .into_iter()
                .map(|(f, o)| Member { key: o.key.clone(), name: families::name_of(f, &o.name), part: o.accessory.clone(), inherited: own(f), change: o.change, fits: o.variants.clone(), group: o.group.clone() })
                .collect();
            (vs, os)
        }
        Doc::Symbol(k) => {
            let Some(u) = prj.symbols.iter().find(|u| &u.key == k) else { return Default::default() };
            let list = |role| {
                let mut out: Vec<Member> = Vec::new();
                for l in u.layers.iter().filter(|l| l.role == role && l.variant.is_empty()) {
                    out.push(Member { key: l.key.clone(), name: l.name.clone(), change: l.replaces, ..Default::default() });
                }
                out
            };
            (list(LayerRole::Variant), list(LayerRole::Option))
        }
        Doc::None => Default::default(),
    }
}

/// The edited drawing: the family's (as it would be made, see `drawings::draft`) or the
/// symbol; and whether the project has it already. Its elements are named as the
/// editor names them, so that only looking at it changes nothing (no "not saved").
pub fn drawing(prj: &Project, doc: &Doc, view: View) -> Option<(UserSymbol, bool)> {
    let (mut u, have) = match doc {
        Doc::Family(k) => {
            let which = view.drawing()?;
            let u = drawings::draft(prj, k, which, &installation::current_drawing_of(which)).ok()?;
            let have = prj.symbols.iter().any(|x| x.key == u.key);
            (bodies::layered_as(prj, k, vec![u]).pop()?, have)
        }
        Doc::Symbol(k) => (prj.symbols.iter().find(|u| &u.key == k)?.clone(), true),
        Doc::None => return None,
    };
    u.name_elements();
    Some((u, have))
}

/// Layer `key` of the drawing of `view`: `None` when the drawing has none, else whether it
/// only holds elements repeated without a condition (the base form, `lay::base_like`).
pub fn when_layer(prj: &Project, doc: &Doc, view: View, key: &str) -> Option<bool> {
    let (u, _) = drawing(prj, doc, view)?;
    u.layers.iter().find(|l| l.key == key).map(lay::base_like)
}

/// The layer of the edited row in `u` (none: the common graphics); an option is edited in
/// its layer for the variant looked at, if it has one.
pub fn layer_of(u: &UserSymbol, row: &Row, look: &str) -> Option<usize> {
    match row {
        Row::Family | Row::Base => None,
        Row::Variant(k) => u.layers.iter().position(|l| l.role == LayerRole::Variant && &l.key == k),
        Row::Option(k) => {
            let own = u.layers.iter().position(|l| l.role == LayerRole::Option && &l.key == k && l.variant == look);
            own.or_else(|| u.layers.iter().position(|l| l.role == LayerRole::Option && &l.key == k && l.variant.is_empty()))
        }
    }
}

/// Runs `f` with the graphics and connection points of layer `layer` in `u.prims` and
/// `u.pins`, so that the tools of the editor draw on it.
pub fn on_layer<R>(layer: Option<usize>, u: &mut UserSymbol, f: impl FnOnce(&mut UserSymbol) -> R) -> R {
    let Some(i) = layer.filter(|i| *i < u.layers.len()) else { return f(u) };
    std::mem::swap(&mut u.prims, &mut u.layers[i].prims);
    std::mem::swap(&mut u.ids, &mut u.layers[i].ids);
    let own: Vec<UserPin> = u.layers[i].pins.iter().map(|x| UserPin { pos: x.pos, label: x.label.clone(), internal: x.internal }).collect();
    let common = std::mem::replace(&mut u.pins, own);
    let out = f(u);
    u.layers[i].pins = std::mem::replace(&mut u.pins, common).into_iter().map(|x| lay::LayerPin { pos: x.pos, label: x.label, internal: x.internal, step: None }).collect();
    std::mem::swap(&mut u.prims, &mut u.layers[i].prims);
    std::mem::swap(&mut u.ids, &mut u.layers[i].ids);
    out
}

/// The connection points shown grey around the edited layer: the common ones (unless
/// they are edited) and those of the other layers shown, as small circles.
pub fn pins_around(u: &UserSymbol, edited: Option<usize>, variant: &str, options: &[String]) -> Vec<Prim> {
    let mut pts: Vec<(P, &str)> = if edited.is_some() { u.pins.iter().map(|x| (x.pos, x.label.as_str())).collect() } else { Vec::new() };
    for j in lay::visible(&u.layers, variant, options).into_iter().filter(|j| Some(*j) != edited) {
        pts.extend(u.layers[j].pins.iter().map(|x| (x.pos, x.label.as_str())));
    }
    // With their designations, as the edited ones show them.
    pts.into_iter()
        .flat_map(|(c, label)| {
            let text = (!label.is_empty()).then(|| Prim::Text { pos: c + p(1.0, -0.9), text: label.to_string(), size: 1.6, anchor: symbols::Anchor::Left, angle: None, color: None, valign: symbols::VAlign::Middle });
            std::iter::once(Prim::Circle { c, r: 0.7, fill: false, color: None }).chain(text)
        })
        .collect()
}

/// The connection points on the layers of the base form repeated per piece (not `edited`),
/// drawn once as the context of the base form (review R50.3: a connection once per piece is
/// seen in 2D too; its copies are in the preview).
pub fn pins_per_piece_around(u: &UserSymbol, edited: Option<usize>) -> Vec<Prim> {
    let mut v = UserSymbol { pins: Vec::new(), layers: Vec::new(), ..Default::default() };
    for (_, l) in u.layers.iter().enumerate().filter(|(j, l)| Some(*j) != edited && lay::base_like(l) && lay::repeat_of(l).0 == lay::Repeat::PerPiece) {
        v.pins.extend(l.pins.iter().map(|x| openecraft_core::model::symlib::UserPin { pos: x.pos, label: x.label.clone(), internal: x.internal }));
    }
    pins_around(&v, Some(0), "", &[])
}

/// The layers of the number of drawing `u` the base configuration (`variant`, `options`)
/// does not show, as written, `{count}` not filled in (review R39.17): the context of the
/// drawing area shows them too, so that what a device of more pieces adds is seen; not the
/// layer `edited`.
pub fn count_layers_around(u: &UserSymbol, edited: Option<usize>, variant: &str, options: &[String]) -> Vec<Prim> {
    count_layers_around_indexed(u, edited, variant, options).into_iter().map(|(_, _, q)| q).collect()
}

/// [`count_layers_around`] with the key of the layer of each element and its index there
/// (review R41.4: a click on one edits it on its layer).
pub fn count_layers_around_indexed(u: &UserSymbol, edited: Option<usize>, variant: &str, options: &[String]) -> Vec<(String, usize, Prim)> {
    let shown = lay::visible(&u.layers, variant, options);
    u.layers
        .iter()
        .enumerate()
        .filter(|(j, l)| Some(*j) != edited && !shown.contains(j) && l.role == LayerRole::Option && lay::count_above(&l.key).is_some())
        .flat_map(|(_, l)| l.prims.iter().enumerate().map(|(i, q)| (l.key.clone(), i, q.clone())))
        .collect()
}

/// A small picture of a drawing that can be clicked; framed when `on`. What a row takes
/// over from under it (`ghost`) is marked as taken over, what the value changes of it
/// (`changed`) as changed, what it draws itself (`own`) as it is (R38.17): so the
/// pictures show what is inherited without saying it.
pub fn thumb(ui: &mut egui::Ui, (ghost, own, changed): (&[Prim], &[Prim], &[Prim]), pins: &[(P, String)], on: bool, tip: &str) -> egui::Response {
    thumb_sized(ui, (ghost, own, changed), pins, on, vec2(58.0, 42.0)).on_hover_text(tip)
}

/// The picture of family `family` in drawing `view` (schematic or installation plan) as
/// a device with `variant` and `options` has it, `size` large: the preview of the
/// Insert center while the device is placed.
pub fn family_picture(ui: &mut egui::Ui, prj: &Project, family: &str, view: View, variant: &str, options: &[String], size: egui::Vec2) -> Option<egui::Response> {
    let (u, _) = drawing(prj, &Doc::Family(family.to_string()), view)?;
    let prims = lay::prims_ruled(&u.prims, &u.layers, variant, options, &u.rules).into_owned();
    let mut pins: Vec<(P, String)> = u.pins.iter().map(|x| (x.pos, x.label.clone())).collect();
    pins.extend(lay::pins(&u.layers, variant, options).iter().map(|x| (x.pos, x.label.clone())));
    Some(thumb_sized(ui, (&[], &prims, &[]), &pins, false, size))
}

pub fn thumb_sized(ui: &mut egui::Ui, (ghost, own, changed): (&[Prim], &[Prim], &[Prim]), pins: &[(P, String)], on: bool, size: egui::Vec2) -> egui::Response {
    let (resp, painter) = ui.allocate_painter(size, Sense::click());
    let pal = Palette::new(ui.visuals().dark_mode);
    let stroke = if on { Stroke::new(2.0, ui.visuals().selection.stroke.color) } else { Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color) };
    painter.rect(resp.rect, 3.0, pal.paper, stroke, egui::StrokeKind::Inside);
    let all: Vec<Prim> = ghost.iter().chain(own).chain(changed).cloned().collect();
    // Texts count too (as long as they are written).
    let clip = symlib::selection::Clip { prims: all, pins: pins.iter().map(|(q, _)| UserPin { pos: *q, label: String::new(), internal: false }).collect() };
    let mut b = symlib::selection::clip_frame(&clip).unwrap_or_else(|| symbols::bounds_of(&[], pins.iter().map(|(q, _)| *q)));
    // The names of the connection points beside them count too (else cut off at the edge).
    for (q, label) in pins.iter().filter(|(_, l)| !l.is_empty()) {
        b.extend(*q + p(1.0 + 2.2 * 0.7 * label.chars().count() as f32, -0.9 - 1.3));
        b.extend(*q + p(0.0, 0.6));
    }
    if b.width().is_finite() && b.height().is_finite() && (b.width() > 0.0 || b.height() > 0.0) {
        let zoom = ((size.x - 8.0) / b.width().max(1.0)).min((size.y - 8.0) / b.height().max(1.0)).min(4.0 * (size.x / 58.0).max(1.0));
        let origin = resp.rect.center() - vec2(b.center().x, b.center().y) * zoom;
        let painter = painter.with_clip_rect(resp.rect);
        let mut d = EguiDraw { painter: &painter, origin, zoom, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
        // Review R39.4: the pictures of the cards without patterns.
        marks::drawn(&mut d, ghost, None);
        marks::drawn(&mut d, own, None);
        marks::drawn(&mut d, changed, None);
        // The connection points with their names (L, N, PE), as on the drawing area.
        for (q, label) in pins {
            pin_drawn(&mut d, *q, label, (0.6, 2.2), Ink::Pin);
        }
    }
    resp
}

/// What the preview shows of drawing `u` (review R36.8): the elements of the other layers
/// seen (derived), those of row `row`, those of others row `row` changes (R38.17), the
/// copies of the layers repeated per piece, and of the elements derived those of layers
/// repeated per piece (marked as such, as on the drawing area, R39.8), for the variant or
/// number `look` and the values `shown`; the variables filled in with `filled`. The device
/// as it is, split by where its elements come from.
///
/// Only the result of the values shown (review of 995a9b41, rule of B15): the layer of the row
/// is left out where it is not drawn for them, and the rules of the elements are applied.
pub fn result_prims(u: &UserSymbol, row: &Row, (look, shown): (&str, &[String]), filled: bool) -> [Vec<Prim>; 5] {
    let layer = layer_of(u, row, look);
    let drawn = lay::visible(&u.layers, look, shown);
    let values = u.rules.values(&u.layers, look, shown);
    // Of the elements taken over those of layers repeated per piece: what is not there
    // without their elements (the elements of option layers have no name to tell them by).
    let mut plain: Vec<Prim> = {
        let mut layers = u.layers.clone();
        for (j, l) in layers.iter_mut().enumerate() {
            if l.repeat.is_some() && Some(j) != layer {
                l.prims.clear();
                l.ids.clear();
            }
        }
        lay::around_of(&u.prims, &layers, layer, &[look], shown).into_iter().map(|(_, q)| q).collect()
    };
    let (mut around, mut around_repeated): (Vec<Prim>, Vec<Prim>) = (Vec::new(), Vec::new());
    for (e, q) in lay::around_of(&u.prims, &u.layers, layer, &[look], shown) {
        let at = plain.iter().position(|x| *x == q);
        let Some((_, q)) = u.rules.applied_around(vec![(e, q)], &values).pop() else {
            if let Some(i) = at {
                plain.remove(i);
            }
            continue;
        };
        match at {
            Some(i) => {
                plain.remove(i);
                around.push(q);
            }
            None => around_repeated.push(q),
        }
    }
    let (mut own, mut changed) = match layer {
        Some(i) if drawn.contains(&i) => own_and_changed(u, i),
        Some(_) => (Vec::new(), Vec::new()),
        None => {
            let base = u.prims.iter().enumerate().map(|(index, q)| (Some(lay::Element { layer: String::new(), id: u.ids.get(index).cloned().unwrap_or_default(), index }), q.clone())).collect();
            (u.rules.applied_around(base, &values).into_iter().map(|(_, q)| q).collect(), Vec::new())
        }
    };
    let mut copies = lay::count(look).map(|n| copies_seen(&u.layers, layer, (&[look], shown), n)).unwrap_or_default();
    if filled {
        for list in [&mut around, &mut own, &mut changed, &mut copies, &mut around_repeated] {
            lay::fill_count(list, look);
        }
    }
    [around, own, changed, copies, around_repeated]
}

/// The elements of layer `i` of `u` itself and those of other layers it changes, as
/// changed (review R38.10): [`lay::own`] split in two.
pub fn own_and_changed(u: &UserSymbol, i: usize) -> (Vec<Prim>, Vec<Prim>) {
    let mut own = lay::own(&u.prims, &u.layers, i);
    let changed = own.split_off(u.layers[i].prims.len().min(own.len()));
    (own, changed)
}

/// A picture of the result (`around`, `own`, `changed`, `copies` of [`result_prims`]) in
/// `size`, with the marks of the previews `p` (R36.8, R38.17): what is taken over and what
/// the value changes with [`Preview::derived`], the copies with [`Preview::repeated`].
pub fn result_picture(ui: &mut egui::Ui, [around, own, changed, copies, around_repeated]: &[Vec<Prim>; 5], pins: &[(P, String)], pv: Preview, size: egui::Vec2) -> egui::Response {
    let (resp, painter) = ui.allocate_painter(size, Sense::click());
    let pal = Palette::new(ui.visuals().dark_mode);
    painter.rect(resp.rect, 3.0, pal.paper, Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color), egui::StrokeKind::Inside);
    let all: Vec<Prim> = around.iter().chain(own).chain(changed).chain(copies).chain(around_repeated).cloned().collect();
    let clip = symlib::selection::Clip { prims: all, pins: pins.iter().map(|(q, _)| UserPin { pos: *q, label: String::new(), internal: false }).collect() };
    let mut b = symlib::selection::clip_frame(&clip).unwrap_or_else(|| symbols::bounds_of(&[], pins.iter().map(|(q, _)| *q)));
    for (q, label) in pins.iter().filter(|(_, l)| !l.is_empty()) {
        b.extend(*q + p(1.0 + 2.2 * 0.7 * label.chars().count() as f32, -0.9 - 1.3));
        b.extend(*q + p(0.0, 0.6));
    }
    if !(b.width().is_finite() && b.height().is_finite() && (b.width() > 0.0 || b.height() > 0.0)) {
        return resp;
    }
    let zoom = ((size.x - 8.0) / b.width().max(1.0)).min((size.y - 8.0) / b.height().max(1.0));
    let origin = resp.rect.center() - vec2(b.center().x, b.center().y) * zoom;
    let painter = painter.with_clip_rect(resp.rect);
    let mut d = EguiDraw { painter: &painter, origin, zoom, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
    let [taken, repeated] = marks_of(pv);
    marks::drawn(&mut d, around, taken);
    // The same rule as on the drawing area (reviews R39.8, R41.7): what is taken over is
    // marked so, also when it is repeated per piece; its copies have the pattern of copies.
    marks::drawn(&mut d, around_repeated, taken);
    marks::drawn(&mut d, copies, repeated.or(taken));
    marks::drawn(&mut d, own, None);
    marks::drawn(&mut d, changed, taken.map(|_| Mark::Changed));
    for (q, label) in pins {
        pin_drawn(&mut d, *q, label, (0.6, 2.2), Ink::Pin);
    }
    resp
}

/// Whether list `list` has still to show the choice `now` (review R38.4): chosen in the
/// drawing or in the model, its row is scrolled into view once; chosen in the list itself
/// it is seen already ([`seen`]).
pub fn to_reveal(ui: &egui::Ui, list: &str, now: &str) -> bool {
    let before = ui.data(|d| d.get_temp::<String>(egui::Id::unique((list, "revealed"))));
    seen(ui, list, now);
    before.as_deref() != Some(now)
}

/// The choice `now` of list `list` is in view (made there).
pub fn seen(ui: &egui::Ui, list: &str, now: &str) {
    ui.data_mut(|d| d.insert_temp(egui::Id::unique((list, "revealed")), now.to_string()));
}

/// A card of the lists (a variant, an option, the common graphics): clicked anywhere on
/// its free space it is chosen, and then shown tinted.
pub fn card<R>(ui: &mut egui::Ui, on: bool, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> (bool, R) {
    let (r, inner) = card_with(ui, on, width, add);
    (r.clicked(), inner)
}

/// [`card`] with its response (for its menu of a right click).
pub fn card_with<R>(ui: &mut egui::Ui, on: bool, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> (egui::Response, R) {
    let r = ui.scope_builder(egui::UiBuilder::new().sense(Sense::click()), |ui| {
        let v = ui.visuals();
        let fill = if on { v.selection.bg_fill.gamma_multiply(0.3) } else { v.faint_bg_color };
        let stroke = if on { v.selection.stroke } else { v.widgets.noninteractive.bg_stroke };
        let r = egui::Frame::group(ui.style())
            .fill(fill)
            .stroke(stroke)
            .show(ui, |ui| {
                ui.set_width(width);
                add(ui)
            });
        r.inner
    });
    (r.response, r.inner)
}

/// What layer `key` of what is edited holds (Mock 44): its elements (bodies of the 3D model
/// with the value in their condition, elements of the drawing on its layers) and its
/// changes (of bodies and elements); `key` empty: the base form.
pub fn layer_counts(prj: &Project, doc: &Doc, u: Option<&UserSymbol>, key: &str) -> (usize, usize) {
    let mut elements = 0;
    let mut changes = 0;
    if let Doc::Family(k) = doc {
        let has = |when: &[String]| when.iter().any(|t| t.split('|').any(|x| x == key));
        for b in bodies::layered(prj, k) {
            if key.is_empty() {
                elements += usize::from(b.when.is_empty());
            } else {
                elements += usize::from(has(&b.when));
                changes += b.changes.iter().filter(|c| has(&c.when)).count();
            }
        }
    }
    if let Some(u) = u {
        if key.is_empty() {
            elements += u.prims.len();
        } else {
            for l in u.layers.iter().filter(|l| l.key == key) {
                elements += l.prims.len();
                changes += l.changes.len();
            }
        }
    }
    (elements, changes)
}

/// [`layer_counts`] in words.
/// Whether value `key` changes nothing of the drawings (Mock 32, review R47.25): no
/// element, change or hidden element of its own, no body shown or left out with it.
pub fn without_effect(prj: &Project, doc: &Doc, u: Option<&UserSymbol>, key: &str) -> bool {
    if key.is_empty() || layer_counts(prj, doc, u, key) != (0, 0) {
        return false;
    }
    let names = |when: &[String]| when.iter().any(|t| t.split('|').any(|x| x.trim_start_matches('!') == key));
    let bodies = match doc {
        Doc::Family(k) => bodies::layered(prj, k).iter().any(|b| names(&b.when) || b.changes.iter().any(|c| names(&c.when))),
        _ => false,
    };
    let hides = u.is_some_and(|u| u.layers.iter().any(|l| l.key == key && !l.hides.is_empty()));
    // Review R48 M12: over all views of the family, not the one open; the default of a
    // choice is the base form and needs no effect.
    let elsewhere = match doc {
        Doc::Family(k) => {
            let default = families::options(prj, k).into_iter().find(|(_, o)| o.key == key).is_some_and(|(_, o)| !o.group.is_empty() && families::default_of(prj, k, &o.group) == key);
            let drawn = drawings::Drawing::ALL.iter().filter_map(|w| openecraft_core::families::rules::drawing_view(prj, k, *w)).any(|d| d.layers.iter().any(|l| l.key == key && (!l.prims.is_empty() || !l.pins.is_empty() || !l.hides.is_empty() || !l.changes.is_empty())) || d.layers.iter().any(|l| names(&l.when)));
            let joined = openecraft_core::families::rules::connections_view(prj, k).iter().any(|c| names(&c.when) || c.moved.iter().any(|m| names(&m.when)));
            default || drawn || joined
        }
        _ => false,
    };
    !bodies && !hides && !elsewhere
}

pub fn counts_text((elements, changes): (usize, usize)) -> String {
    // Mock 28, 44: "6 elements · 1 change", one and more each a sentence of its own.
    let e = if elements == 1 { tr("1 element").to_string() } else { tr_fmt!("{} elements", elements) };
    match changes {
        0 => e,
        1 => tr_fmt!("{} · 1 change", e),
        n => tr_fmt!("{} · {} changes", e, n),
    }
}

/// The head of a parameter (R35.1): a card in the grey the values stand on (the
/// ground of the place they are dropped on).
pub fn head_card<R>(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> (egui::Response, R) {
    let w = ui.visuals().widgets.inactive;
    egui::Frame::NONE.fill(w.bg_fill).stroke(w.bg_stroke).show(ui, |ui| card_with(ui, false, width, add)).inner
}

/// The name of a variant or option on its card: a click renames it (`can`), Enter or a
/// click elsewhere keeps the new name, Esc leaves the old one.
pub fn name_field(ui: &mut egui::Ui, se: &mut SymbolEditor, row: &Row, name: &str, can: bool, edits: &mut Vec<Edit>) -> bool {
    if let Some((_, buf, focus)) = se.renaming.as_mut().filter(|(r, _, _)| r == row) {
        let resp = ui.add(egui::TextEdit::singleline(buf).desired_width(150.0));
        if std::mem::take(focus) {
            // The whole name marked: typing replaces it.
            resp.request_focus();
            if let Some(mut st) = egui::text_edit::TextEditState::load(ui.ctx(), resp.id) {
                let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(buf.chars().count()));
                st.cursor.set_char_range(Some(all));
                st.store(ui.ctx(), resp.id);
            }
        } else if resp.lost_focus() {
            let (esc, new) = (ui.input(|i| i.key_pressed(egui::Key::Escape)), buf.trim().to_string());
            if !esc && !new.is_empty() && new != name {
                edits.push(Edit::Name(row.clone(), new));
            }
            se.renaming = None;
        }
        return false;
    }
    let text = if se.row == *row { RichText::new(name).strong() } else { RichText::new(name) };
    let resp = ui.add(egui::Label::new(text).sense(if can { Sense::click() } else { Sense::hover() }));
    if can && resp.clicked() {
        se.renaming = Some((row.clone(), name.to_string(), true));
    }
    if can {
        resp.on_hover_text(tr("Click to rename")).clicked()
    } else {
        false
    }
}

/// The 3D cell of a row: a small picture of the part's model, or that there is none.
/// The part whose 3D model shows option `o` of the family of `doc` over variant
/// `variant`: the part the variant with the option comes to (a combination, by the order
/// number pattern), else the accessory of the option.
pub fn option_part(prj: &Project, doc: &Doc, o: &Member, variant: &str) -> String {
    let Doc::Family(k) = doc else { return o.part.clone() };
    let alone = families::resolve(prj, k, variant, &[]).map(|r| r.part).unwrap_or_default();
    match families::resolve(prj, k, variant, std::slice::from_ref(&o.key)) {
        Ok(r) if r.part != alone || o.part.is_empty() => r.part,
        _ => o.part.clone(),
    }
}

/// The row of the zero point chosen in the structure (review R44.1): it is set on the
/// drawing area as with Points › Zero point.
pub fn zero_row_chosen(se: &mut SymbolEditor) {
    // One choice at a time (B11.2): what was chosen before is not chosen any more, so the
    // properties show the zero point (seen on the photo: the connection point stayed).
    se.set_selection(Vec::new());
    se.tool = SymTool::Select;
    se.zero_pick = true;
    se.zero_chosen = true;
    se.set_bodies(Vec::new());
    se.connection = None;
    se.connection_tool = false;
}

/// The pane Structure at the left (R33.7, R34.8): the list of what is edited – in the 3D
/// view the bodies of the family, in a drawing its elements. The same in 2D and 3D.
pub fn structure_list(ui: &mut egui::Ui, prj: &Project, se: &mut SymbolEditor, look: &str, edited: &mut Option<UserSymbol>, edits: &mut Vec<Edit>) {
    match (&se.doc, se.view) {
        (Doc::Family(k), View::Model) => {
            let k = k.clone();
            let op = se.body_op.take();
            let expert = se.level.rank() == schema_rank::EXPERT;
            let values = rule_values(prj, &k, se, look, &se.shown.clone());
            let mut chosen = se.chosen_bodies();
            let ex = expert.then_some((&values, &mut se.expert.group));
            bodies::structure(ui, prj, (&k, &se.row.clone(), se.level), (&mut chosen, &mut se.connection, op), ex, edits);
            // Chosen here: brought into view on the model (B11.2), as in 2D.
            if !chosen.is_empty() && chosen.first().copied() != se.bodies.first {
                se.reveal_body = true;
            }
            se.set_bodies(chosen);
            if ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique(bodies::ZERO_ROW))).unwrap_or(false) {
                zero_row_chosen(se);
            }
        }
        (_, View::Model) => {
            ui.weak(tr("A symbol has no 3D model."));
        }
        (_, _) => match edited.as_ref() {
            Some(u) => {
                let u = u.clone();
                elements(ui, prj, se, &u, look);
                if let Some((e, to)) = ui.data_mut(|d| d.remove_temp::<(lay::Element, String)>(egui::Id::unique(MOVE_ELEMENT))) {
                    edits.push(Edit::MoveElement(e, to));
                }
                // B7.2: a group of the drawing moved as a block.
                let m = ui.data_mut(|d| d.remove_temp::<(usize, bool)>(egui::Id::unique(MOVE_LAYER)));
                let p = ui.data_mut(|d| d.remove_temp::<(usize, usize)>(egui::Id::unique(PUT_LAYER)));
                if let Some(u) = edited.as_mut() {
                    if let Some((i, up)) = m {
                        layer_moved(u, i, up);
                    }
                    if let Some((from, onto)) = p {
                        layer_put(u, from, onto);
                    }
                }
            }
            None => {
                ui.weak(tr("Nothing drawn yet."));
            }
        },
    }
}

/// The pane Settings below the structure (R34.8, R35.6: a docked tab of its own): of a
/// body, of an element (with its layer), else of the value edited and of the symbol.
#[allow(clippy::too_many_arguments)]
pub fn settings_pane(ui: &mut egui::Ui, prj: &Project, se: &mut SymbolEditor, look: &str, (vs, os): (&[Member], &[Member]), shown: &[String], edited: &mut Option<UserSymbol>, edits: &mut Vec<Edit>) {
    // The zero point is chosen like an element: choosing another one ends it.
    if se.bodies.first.is_some() || se.connection.is_some() {
        se.zero_chosen = false;
    }
    egui::ScrollArea::vertical().id_salt("symed_settings").auto_shrink([false, false]).show(ui, |ui| {
        match (&se.doc.clone(), se.view, se.bodies.first) {
            (Doc::Family(k), View::Model, _) if se.connection.is_some_and(|c| c < families::connections_of(prj, k).len()) => {
                let (i, values) = (se.connection.unwrap_or_default(), rule_values(prj, k, se, look, shown));
                let t = openecraft_core::families::rules::Target::Connection(i);
                if se.level.rank() == schema_rank::EXPERT {
                    // Review R49 (Mock R48-2, 6): the settings with their rules under them.
                    let name = families::connections_of(prj, k).get(i).map(|c| c.name.clone()).unwrap_or_default();
                    // Review R50.14: the electrical settings are lines with "when" there.
                    expert::properties(ui, prj, k, &t, (&name, tr("Connection")), &values, None, &[], &mut se.expert, edits);
                } else {
                    bodies::connection_settings(ui, prj, k, i, &bodies::condition_of_row(&se.row), edits);
                    rules_of_level(ui, prj, k, se.level, &t, &values, edits);
                }
            }
            (Doc::Family(k), View::Model, Some(i)) if i < bodies::layered(prj, k).len() => {
                let t = openecraft_core::families::rules::Target::Body(i);
                if se.level.rank() == schema_rank::EXPERT {
                    // Review R49 (Mock R48-2): the settings with their rules under them.
                    let b = bodies::layered(prj, k)[i].clone();
                    let values = rule_values(prj, k, se, look, shown);
                    let group = families::body_groups(prj, k).into_iter().find(|(_, g)| g.key == b.group).map(|(_, g)| families::translated(&g.name));
                    let what = match group {
                        Some(g) => tr_fmt!("{} · Group {}", bodies::kind_text(&b), g),
                        None => bodies::kind_text(&b),
                    };
                    expert::properties(ui, prj, k, &t, (&families::translated(&b.name), &what), &values, None, &[], &mut se.expert, edits);
                } else {
                    ui.label(RichText::new(tr("Properties of the body")).strong());
                    bodies::body_settings(ui, prj, (k, &se.row), i, (look, shown), se.level, edits);
                    rules_of_level(ui, prj, k, se.level, &t, &rule_values(prj, k, se, look, shown), edits);
                }
            }
            // Review R50.13: the zero point chosen in Expert, its place with "when"; below
            // Expert (B10) its place in the context edited.
            (Doc::Family(k), View::Model, None) if se.zero_chosen && se.expert.group.is_none() => {
                if se.level.rank() == schema_rank::EXPERT {
                    let values = rule_values(prj, k, se, look, shown);
                    let t = openecraft_core::families::rules::Target::Zero;
                    expert::properties(ui, prj, k, &t, (tr("Zero point"), tr("what the bodies are placed from")), &values, None, &[], &mut se.expert, edits);
                } else {
                    bodies::zero_settings(ui, prj, k, &bodies::condition_of_row(&se.row), se.level, edits);
                }
            }
            // The zero point of a drawing chosen in the structure (B11.2): what it is and how
            // it is set, instead of "nothing chosen" (seen on the photo of 2D).
            (_, _, _) if se.zero_chosen && se.drawn.first.is_none() && se.expert.group.is_none() => {
                ui.label(RichText::new(tr("Zero point")).strong());
                ui.add(egui::Label::new(RichText::new(tr("A click sets the zero point on the drawing: it snaps to corners and middles")).weak()).wrap());
            }
            (Doc::Family(k), _, _) if se.level.rank() == schema_rank::EXPERT && se.expert.group.is_some() && se.drawn.first.is_none() => {
                let g = se.expert.group.clone().unwrap_or_default();
                let t = openecraft_core::families::rules::Target::Group(g.clone());
                let name = openecraft_core::families::rules::targets(prj, k).into_iter().find(|(x, _)| *x == t).map_or(g, |(_, n)| families::translated(&n));
                let values = rule_values(prj, k, se, look, shown);
                expert::properties(ui, prj, k, &t, (&name, tr("Group")), &values, None, &[], &mut se.expert, edits);
            }
            _ => {
                properties_window(ui, prj, se, look, (vs, os), edited, edits);
            }
        }
    });
}

/// The rules of target `t` as level `level` shows them (review R48 B): edited in Expert,
/// those without a layer read only in Advanced, none in Basic.
pub fn rules_of_level(ui: &mut egui::Ui, prj: &Project, k: &str, level: crate::app::symbol_editor::Level, t: &openecraft_core::families::rules::Target, values: &openecraft_parts::bodies::Values, edits: &mut Vec<Edit>) {
    match level.rank() {
        schema_rank::EXPERT => rules_ui::rules_section(ui, prj, k, t, values, edits),
        schema_rank::ADVANCED => rules_ui::locked_rules(ui, prj, k, t),
        _ => {}
    }
}

/// The values the rules are marked for (review R48 B): those of the list "Shown values",
/// else of the drawing area (`look`, `shown`).
pub fn rule_values(prj: &Project, k: &str, se: &SymbolEditor, look: &str, shown: &[String]) -> openecraft_parts::bodies::Values {
    match &se.preview_values {
        Some((f, v)) if f == k => bodies::values_for(prj, k, look, v),
        _ => bodies::values_for(prj, k, look, shown),
    }
}

/// Both panes at the left one below the other, in the window they float in.
#[allow(clippy::too_many_arguments)]
pub fn structure_pane(ui: &mut egui::Ui, prj: &Project, se: &mut SymbolEditor, look: &str, (vs, os): (&[Member], &[Member]), shown: &[String], edited: &mut Option<UserSymbol>, edits: &mut Vec<Edit>) {
    let top = (ui.available_height() * 0.45).max(80.0);
    let width = ui.available_width();
    if se.level.rank() == schema_rank::EXPERT && matches!(se.doc, Doc::Family(_)) {
        hint_card(ui, se, HelpTopic::Conditions);
    }
    ui.allocate_ui(vec2(width, top), |ui| {
        ui.set_min_height(top);
        structure_list(ui, prj, se, look, edited, edits);
    });
    problems_list(ui, prj, &se.doc);
    ui.separator();
    settings_pane(ui, prj, se, look, (vs, os), shown, edited, edits);
}

/// The problems of the family edited (concept v2, Mock 32, B16): a condition naming no value,
/// values never chosen together, a value without effect, a choice without default, rules
/// that cannot be read, never hold or never take effect; the check `device_families` and the
/// command `family_problems` report the same.
pub fn problems_list(ui: &mut egui::Ui, prj: &Project, doc: &Doc) {
    let Doc::Family(key) = doc else { return };
    let problems = openecraft_core::family_checks::problems_of(prj, key);
    if problems.is_empty() {
        return;
    }
    let errors = problems.iter().filter(|i| i.severity != Severity::Info).count();
    let title = if errors > 0 { tr_fmt!("Problems ({})", problems.len()) } else { tr_fmt!("Hints ({})", problems.len()) };
    egui::CollapsingHeader::new(title).id_salt("family_problems").default_open(errors > 0).show(ui, |ui| {
        for i in &problems {
            // B19: the colours of the states of the colour table.
            let level: openecraft_ui::style::Level = i.severity.into();
            let color = level.color(ui.visuals().dark_mode, ui.visuals().weak_text_color());
            ui.label(egui::RichText::new(i.message()).color(color));
        }
    });
}

/// What the drawing area shows besides what is edited (review R37.12: the drawing area
/// edits, the preview shows the result): the rest of the base configuration in grey, not
/// to be chosen (`context`, R37.11), and in 3D the wall or the mounting rail, always seen
/// through (`mounting`, R37.15). Set in the ribbon Start › Drawing area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Canvas {
    pub context: bool,
    pub mounting: bool,
    /// The grid of the step is drawn, in 2D and in 3D (B14.2).
    pub grid: bool,
}

impl Default for Canvas {
    fn default() -> Self {
        Canvas { context: true, mounting: true, grid: true }
    }
}

/// The preview (review R37.12): the device as it is inserted – the base configuration with
/// the value edited – in colours, numbers and pieces of its own, set by the icons of the
/// preview only; nothing of it changes the drawing area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preview {
    /// What is derived (from other layers or values) in blue (R36.2).
    pub derived: bool,
    /// The copies of what is repeated per piece in a colour of their own ([`REPEATED`]).
    pub repeated: bool,
    /// The variables of the texts (`{count}`) filled in with the values shown.
    pub filled: bool,
    /// The wall or the mounting rail shown, seen through (R37.14, R37.15).
    pub mounting: bool,
    /// The number of pieces of the preview alone (R37.3); none: that of the base
    /// configuration.
    pub pieces: Option<u32>,
}

impl Default for Preview {
    fn default() -> Self {
        Preview { derived: true, repeated: false, filled: true, mounting: true, pieces: None }
    }
}

impl Preview {
    /// Whether a colour of the preview is on: only then its legend is shown (R37.6).
    pub fn coloured(self) -> bool {
        self.derived || self.repeated
    }

    /// The variant or number the preview shows: its own number of pieces within `range`
    /// for a family with a number, else `look` (that of the base configuration).
    pub fn look(self, look: &str, range: Option<(u32, u32)>) -> String {
        match (self.pieces, range) {
            (Some(n), Some((lo, hi))) => n.clamp(lo, hi.max(lo)).to_string(),
            _ => look.to_string(),
        }
    }
}

/// A parameter of the menu of values of the preview (review R40.2, R39.16): its name (empty
/// for a yes/no of its own), how its values are chosen and its values offered.
#[derive(Clone, Debug)]
pub struct PreviewParameter {
    pub name: String,
    pub kind: families::ChoiceKind,
    pub values: Vec<Member>,
}

/// The parameters of family `k` the menu of values of the preview offers for the variant
/// or number `look` (review R40.2): every folder of values and every yes/no, in the order
/// of the list; a yes/no of its own and a folder of values each yes or no are chosen
/// freely, a choice of exactly or at most one keeps its kind.
pub fn preview_parameters(prj: &Project, k: &str, os: &[Member], look: &str) -> Vec<PreviewParameter> {
    let groups: Vec<&str> = os.iter().map(|o| o.group.as_str()).collect();
    drawings::parameter_blocks(&groups)
        .into_iter()
        .filter_map(|b| {
            let values: Vec<Member> = b.iter().map(|i| os[*i].clone()).filter(|o| offered(os, &o.key, look)).collect();
            let first = values.first()?;
            let kind = if first.group.is_empty() { families::ChoiceKind::Together } else { families::choice_kind(prj, k, &first.group) };
            Some(PreviewParameter { name: first.group.clone(), kind, values })
        })
        .collect()
}

/// Every value of family `k` at once (review R40.2: "all options at the same time"): every
/// yes/no on, of a choice of exactly or at most one its top value (the one that builds on
/// the others below it).
pub fn all_values(prj: &Project, k: &str, os: &[Member], look: &str) -> Vec<String> {
    let mut out = Vec::new();
    for p in preview_parameters(prj, k, os, look) {
        match p.kind {
            families::ChoiceKind::Together => out.extend(p.values.iter().map(|v| v.key.clone())),
            _ => out.extend(p.values.last().map(|v| v.key.clone())),
        }
    }
    families::shown_options(prj, k, &out)
}

/// The values the preview of family `k` shows (review R40.2): those chosen in its menu
/// (`chosen`, kept for the family of the key it names), the default of every choice of
/// exactly one added and what does not fit `look` left out; none chosen: `active`, those
/// of the base configuration with the value edited.
pub fn preview_values(prj: &Project, k: &str, os: &[Member], look: &str, active: &[String], chosen: Option<&(String, Vec<String>)>) -> Vec<String> {
    match chosen {
        Some((family, values)) if family == k => {
            let mut out = families::shown_options(prj, k, values);
            out.retain(|o| offered(os, o, look));
            out
        }
        _ => active.to_vec(),
    }
}

/// What the drawing area and the preview show in every level (B15.2; reviews R54.2, R54.4):
/// the values shown (`preview_values`) with the value edited on (`row`), so that what is
/// edited is always seen.
pub fn shown_now(prj: &Project, k: &str, os: &[Member], look: &str, active: &[String], chosen: Option<&(String, Vec<String>)>, row: &Row) -> Vec<String> {
    let now = preview_values(prj, k, os, look, active, chosen);
    match row {
        Row::Option(o) if !now.contains(o) && os.iter().any(|m| &m.key == o) => families::switch_option(prj, k, &now, o, true),
        _ => now,
    }
}

/// From how many rows on the list "Shown values" has a search (R54.5).
pub const SEARCH_FROM: usize = 6;

/// The rows the list "Shown values" has for `params`: one per parameter, one per value of a
/// parameter whose values are chosen together.
pub fn shown_rows(params: &[PreviewParameter]) -> usize {
    params.iter().map(|p| if p.kind == families::ChoiceKind::Together { p.values.len() } else { 1 }).sum()
}

/// What the search `search` of the list "Shown values" leaves of `p`: all its values when its
/// name is found, else the values found by name or key; none when nothing is found.
pub fn parameter_found<'a>(search: &str, p: &'a PreviewParameter) -> Option<Vec<&'a Member>> {
    if structure::found(search, &families::translated(&p.name), &p.name) {
        return Some(p.values.iter().collect());
    }
    let values: Vec<&Member> = p.values.iter().filter(|v| structure::found(search, &v.name, &v.key)).collect();
    (!values.is_empty()).then_some(values)
}

/// The values shown (B15.2, B21.10; reviews R54.2, R54.4, R54.5): in the parameter area, in
/// every level alike, a row per parameter with its value shown, one under the other, so that
/// many parameters fit (the area scrolls); then the number shown, "Show the unseen pale" and
/// "Back to the defaults" (`faded`: Expert only, B13). Changes what the drawing area and the preview show, never the
/// family; gives the number of pieces chosen (none: back to the default).
#[allow(clippy::too_many_arguments)]
pub fn shown_values(ui: &mut egui::Ui, prj: &Project, k: &str, os: &[Member], (look, active): (&str, &[String]), range: Option<(u32, u32)>, chosen: &mut Option<(String, Vec<String>)>, faded: Option<&mut bool>) -> Option<Option<u32>> {
    let now = preview_values(prj, k, os, look, active, chosen.as_ref());
    let mut set: Option<Vec<String>> = None;
    let mut count = None;
    let mut back = false;
    let params = preview_parameters(prj, k, os, look);
    if params.is_empty() && range.is_none() {
        return None;
    }
    ui.label(RichText::new(tr("Shown values")).strong()).on_hover_text(tr("The values the drawing area and the preview show the base form with; the rules in effect for them are marked in the properties"));
    // Review R54.5: many parameters are searched, not widened (B21.10).
    let sid = egui::Id::unique(("symed_shown_search", k));
    let mut search: String = ui.data(|d| d.get_temp(sid)).unwrap_or_default();
    if shown_rows(&params) >= SEARCH_FROM {
        openecraft_ui::fields::search(ui, &mut search, ui.available_width().min(220.0));
        ui.data_mut(|d| d.insert_temp(sid, search.clone()));
    } else {
        search.clear();
    }
    egui::Grid::new(("symed_shown_values", k)).num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        let on = |key: &str| now.iter().any(|x| x == key);
        for p in &params {
            let Some(listed) = parameter_found(&search, p) else { continue };
            match p.kind {
                families::ChoiceKind::Together => {
                    for v in listed {
                        ui.label(&v.name);
                        let mut tick = on(&v.key);
                        if ui.checkbox(&mut tick, "").on_hover_text(tr("A value of the preview: only a view, nothing changes")).changed() {
                            set = Some(families::switch_option(prj, k, &now, &v.key, tick));
                        }
                        ui.end_row();
                    }
                }
                kind => {
                    ui.label(families::translated(&p.name));
                    let shown = p.values.iter().find(|v| on(&v.key)).map_or_else(|| "–".to_string(), |v| v.name.clone());
                    ui.menu_button(format!("{shown} ⏷"), |ui| {
                        if kind == families::ChoiceKind::AtMost && ui.selectable_label(p.values.iter().all(|v| !on(&v.key)), tr("none")).clicked() {
                            set = Some(now.iter().filter(|x| !p.values.iter().any(|v| &v.key == *x)).cloned().collect());
                            ui.close();
                        }
                        for v in &p.values {
                            if ui.selectable_label(on(&v.key), &v.name).clicked() {
                                set = Some(families::switch_option(prj, k, &now, &v.key, true));
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text(tr("A value of the preview: only a view, nothing changes"));
                    ui.end_row();
                }
            }
        }
        if let (Some((lo, hi)), Some((name, _))) = (range, families::count_of(prj, k)) {
            let mut n = look.parse().unwrap_or(lo).clamp(lo, hi.max(lo));
            // Review R50.18: a name for every family ("Shown number"), the parameter's own in
            // its tooltip; B9.4: the one pair of arrows of the field set.
            ui.label(tr("Shown number")).on_hover_text(tr_fmt!("The number of pieces the preview shows ({})", families::translated(&name)));
            if openecraft_ui::stepper::number(ui, &mut n, (lo, hi.max(lo))) {
                count = Some(n);
            }
            ui.end_row();
        }
    });
    if let Some(faded) = faded {
        ui.checkbox(faded, tr("Show the unseen pale")).on_hover_text(tr("What the rules hide with these values stays on the drawing area, pale and dashed, so that it can be chosen"));
    }
    if ui.link(tr("Back to the defaults")).on_hover_text(tr("The preview shows the defaults of the parameters again")).clicked() {
        *chosen = None;
        back = true;
    }
    if let Some(v) = set {
        *chosen = Some((k.to_string(), v));
    }
    if back {
        return Some(None);
    }
    count.map(Some)
}

/// The short form of the values shown over the drawing area (B15.2): what differs from the
/// base configuration `base` ("USB · no Lid · Shown number 2"); none when nothing differs.
pub fn shown_summary(os: &[Member], shown: &[String], base: &[String], pieces: Option<u32>) -> Option<String> {
    let name = |key: &str| os.iter().find(|m| m.key == key).map_or_else(|| key.to_string(), |m| m.name.clone());
    let mut parts: Vec<String> = shown.iter().filter(|x| !base.contains(x)).map(|x| name(x)).collect();
    parts.extend(base.iter().filter(|x| !shown.contains(x) && os.iter().any(|m| &m.key == *x)).map(|x| tr_fmt!("not {}", name(x))));
    if let Some(n) = pieces {
        parts.push(tr_fmt!("Shown number {}", n));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// How parameter `p` is written in the conditions of rules (review R48 B: the parameters as
/// variables): a value of a choice `Name = Value`, a yes / no and the number by its name.
pub fn written(p: &families::params::Parameter) -> Vec<(String, String)> {
    use openecraft_core::families::rules as fr;
    match &p.kind {
        families::params::Kind::Choice { .. } => p.values.iter().filter(|v| !v.key.is_empty()).map(|v| (v.key.clone(), format!("{} = {}", fr::written_name(&p.name), fr::written_text(&v.name)))).collect(),
        _ => vec![(p.key.clone(), fr::written_name(&p.name))],
    }
}

/// The parameters of family `k` as variables (level Expert, review R48 B): a line each with
/// its type and how its values are written in conditions, no cards and no pictures; a click
/// on a value chooses it (to delete or rename its parameter).
pub fn variables_list(ui: &mut egui::Ui, prj: &Project, k: &str, se: &mut SymbolEditor) {
    ui.label(RichText::new(tr("Variables")).strong()).on_hover_text(tr("The parameters of the family as the conditions of the rules read them"));
    egui::Grid::new(("symed_variables", k)).num_columns(3).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
        ui.label(RichText::new(tr("Parameter")).weak());
        ui.label(RichText::new(tr("Type")).weak());
        ui.label(RichText::new(tr("In conditions")).weak());
        ui.end_row();
        for p in families::params::of_family(prj, k).settable() {
            ui.label(families::translated(&p.name));
            let kind = match &p.kind {
                families::params::Kind::Choice { .. } => tr("choice").to_string(),
                families::params::Kind::YesNo => tr("yes/no").to_string(),
                families::params::Kind::Count { min, max } => tr_fmt!("number from {} to {}", min, max),
                families::params::Kind::Number => String::new(),
            };
            ui.label(kind);
            ui.vertical(|ui| {
                for (key, text) in written(p) {
                    let row = Row::Option(key.clone());
                    let pick = matches!(p.kind, families::params::Kind::Count { .. });
                    if ui.selectable_label(se.row == row, RichText::new(text).monospace()).clicked() && !pick {
                        se.row = row;
                    }
                }
            });
            ui.end_row();
        }
    });
    ui.add_space(6.0);
}

/// The menu Presets of the preview (Mock 27, concept v2 3.8, review R44.15): all values,
/// the presets of the family and "Save as preset" for the values shown; the values
/// themselves are chosen in the list "Shown values" (`shown_values`). Changes `chosen`
/// (the family `k` and its values) only.
pub fn presets_menu(ui: &mut egui::Ui, prj: &Project, k: &str, os: &[Member], look: &str, active: &[String], chosen: &mut Option<(String, Vec<String>)>) {
    let now = preview_values(prj, k, os, look, active, chosen.as_ref());
    ui.menu_button(tr("Presets"), |ui| {
        ui.set_min_width(220.0);
        let mut set: Option<Vec<String>> = None;
        if ui.button(tr("All values")).on_hover_text(tr("Every yes/no on, of every choice its top value")).clicked() {
            set = Some(all_values(prj, k, os, look));
        }
        for (_, p) in families::presets(prj, k).into_iter().filter(|(f, _)| f.key == k) {
            if ui.button(families::translated(&p.name)).on_hover_text(tr("Shows the values of the preset")).clicked() {
                set = Some(p.options.clone());
            }
        }
        ui.separator();
        let id = ui.make_persistent_id(("symed_preset_name", k));
        let mut name = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut name).desired_width(140.0).hint_text(tr("Name of the preset")));
            if ui.add_enabled(!name.trim().is_empty(), egui::Button::new(tr("Save as preset"))).on_hover_text(tr("Keeps the values shown as a preset of the family: offered when a device is placed")).clicked() {
                if let Some(f) = with_preset(prj, k, name.trim(), look, &now) {
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique(PRESET_SAVED), f));
                }
                name.clear();
            }
        });
        ui.data_mut(|d| d.insert_temp(id, name));
        if let Some(v) = set {
            *chosen = Some((k.to_string(), v));
        }
    });
}

/// Where the menu Values leaves a family with a new preset for the editor.
pub const PRESET_SAVED: &str = "symed_preset_saved";

/// A link asked for another level (review O7: "Edit in Expert"), taken by the editor.
pub const LEVEL_REQUEST: &str = "symed_level_request";

/// A link "Edit in Expert" after a lock (Mock 42): a field set by the layer in Advanced,
/// with a condition of its own in Expert.
pub fn expert_link(ui: &mut egui::Ui, what: &str) {
    ui.horizontal(|ui| {
        let (rect, r) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
        icons::paint(ui.painter(), rect, Icon::Lock, ui.visuals().weak_text_color());
        r.on_hover_text(what.to_string());
        if ui.link(tr("Edit in Expert")).on_hover_text(what.to_string()).clicked() {
            ui.data_mut(|d| d.insert_temp(egui::Id::unique(LEVEL_REQUEST), crate::app::symbol_editor::Level::Expert));
        }
    });
}

/// Family `k` with a preset `name` of the values `options` over variant `look` (a preset of
/// the same name is replaced).
pub fn with_preset(prj: &Project, k: &str, name: &str, look: &str, options: &[String]) -> Option<DeviceFamily> {
    let mut f = families::editable(families::get(prj, k)?);
    let variant = if families::variants(prj, k).iter().any(|(_, v)| v.key == look) { look } else { "" };
    families::set_preset(&mut f, name, variant, options);
    Some(f)
}

/// The base configuration of the family or symbol of `doc` with the value of row `row`
/// (review R37.12): the variant or number it is seen with and the values that are on –
/// the default of every choice, and the value edited. `variant` is the variant chosen
/// last (of a family without a number); `vs`, `os` the variants and options.
pub fn configuration(prj: &Project, doc: &Doc, row: &Row, (vs, os): (&[Member], &[Member]), variant: &str) -> (String, Vec<String>) {
    let counted = match doc {
        Doc::Family(k) => families::count_range(prj, k),
        _ => None,
    };
    let first = vs.first().map(|v| v.key.clone()).unwrap_or_default();
    let mut look = match (row, counted) {
        (Row::Variant(v), _) => v.clone(),
        (Row::Option(o), Some((lo, hi, def))) if lay::count_above(o).is_some() => (def.max(lay::count_above(o).unwrap_or(0) + 1)).clamp(lo, hi.max(lo)).to_string(),
        (_, Some((_, _, def))) => def.to_string(),
        _ if vs.iter().any(|v| v.key == variant) => variant.to_string(),
        _ => first,
    };
    let edited: Vec<String> = match row {
        Row::Option(o) if lay::count_above(o).is_none() => vec![o.clone()],
        _ => Vec::new(),
    };
    // A value is seen over a variant it is offered for.
    if let Some(o) = edited.first() {
        if counted.is_none() && !offered(os, o, &look) {
            if let Some(v) = vs.iter().find(|v| offered(os, o, &v.key)) {
                look.clone_from(&v.key);
            }
        }
    }
    let mut shown = match doc {
        Doc::Family(k) => families::shown_options(prj, k, &edited),
        _ => edited,
    };
    shown.retain(|o| offered(os, o, &look));
    (look, shown)
}

/// The row the 3D view of `doc` starts with: the first variant of a family, the base
/// configuration of a family with a number (its numbers are made, none is edited: found
/// in R39, "Edited: Variant 1") or of a symbol.
pub fn model_row(prj: &Project, doc: &Doc) -> Row {
    match doc {
        Doc::Family(k) if families::count_range(prj, k).is_none() => families::variants(prj, k).first().map_or(Row::Base, |(_, v)| Row::Variant(v.key.clone())),
        _ => Row::Base,
    }
}

/// A name for a new connection of family `key`: the next free number.
pub fn next_connection_name(prj: &Project, key: &str) -> String {
    let list = families::connections_of(prj, key);
    (1..).map(|n: u32| n.to_string()).find(|n| !list.iter().any(|c| &c.name == n)).unwrap_or_default()
}

/// The level family or symbol `doc` needs to be shown without anything read only (concept
/// v2 0.1): Expert for conditions with "or", several terms, constants or groups; Advanced
/// for parameters, a number of pieces or conditions of one value; else Basic.
pub fn needed_level(prj: &Project, doc: &Doc) -> crate::app::symbol_editor::Level {
    use crate::app::symbol_editor::Level;
    let expert_terms = |when: &[String], constants: &[String]| {
        let shown = lay::shown_condition(when);
        shown.len() > 1 || shown.iter().any(|t| t.contains('|') || constants.iter().any(|c| t.trim_start_matches('!') == c))
    };
    match doc {
        Doc::Symbol(k) => match prj.symbols.iter().find(|u| &u.key == k) {
            Some(u) if u.layers.iter().any(|l| l.group || l.when.len() > 1) => Level::Expert,
            Some(u) if !u.layers.is_empty() => Level::Advanced,
            _ => Level::Basic,
        },
        Doc::Family(k) => {
            let constants: Vec<String> = families::lineage(prj, k).iter().flat_map(|f| families::params::own(f).constants().into_keys()).collect();
            let bodies = &bodies::layered(prj, k);
            let drawings: Vec<UserSymbol> = View::drawings().filter_map(|v| drawing(prj, doc, v).map(|(u, _)| u)).collect();
            let f = families::get(prj, k);
            let expert = !families::body_groups(prj, k).is_empty()
                || bodies.iter().any(|b| expert_terms(&b.when, &constants) || b.changes.iter().any(|c| expert_terms(&c.when, &constants)))
                || drawings.iter().any(|u| u.layers.iter().any(|l| l.group || expert_terms(&l.when, &constants)))
                || openecraft_core::families::rules::connections_view(prj, k).iter().any(|c| !c.when.is_empty())
                || (f.is_some() && families::zero_layers(prj, k).iter().any(|z| expert_terms(&z.when, &constants)));
            if expert {
                Level::Expert
            } else if !families::options(prj, k).is_empty() || families::pieces(prj, k).1 > 1 || families::variants(prj, k).len() > 1 || bodies.iter().any(|b| !b.when.is_empty()) {
                Level::Advanced
            } else {
                Level::Basic
            }
        }
        Doc::None => Level::Basic,
    }
}

/// The value or variant row `row` edits, in words (review R37.10: the head of the drawing
/// area and the line of the preview say what is edited); none for the base configuration.
pub fn row_title(row: &Row, (vs, os): (&[Member], &[Member])) -> Option<String> {
    let named = |m: &Member| if m.name.is_empty() { m.key.clone() } else { m.name.clone() };
    match row {
        // A variant with a name of its own is called by it alone ("Variant 1", not "Variant
        // Variant 1"); one without by its key.
        Row::Variant(k) => Some(match vs.iter().find(|v| &v.key == k) {
            Some(v) if !v.name.is_empty() => families::translated(&v.name),
            _ => tr_fmt!("Variant {}", k),
        }),
        // Elements repeated per piece or with a condition of their own (`?n`): no value.
        Row::Option(o) if o.starts_with(lay::WHEN_LAYER) => None,
        Row::Option(o) => Some(match lay::count_above(o) {
            Some(n) if o.ends_with(lay::COUNT_MARK) => tr_fmt!("Number > {} (mark)", n),
            Some(n) => tr_fmt!("Number > {}", n),
            None => match os.iter().find(|m| &m.key == o) {
                Some(m) if !m.group.is_empty() => format!("{} › {}", families::translated(&m.group), named(m)),
                Some(m) => named(m),
                None => o.clone(),
            },
        }),
        Row::Base | Row::Family => None,
    }
}

/// The marks the preview `p` draws (R38.17): of what is taken over (and changed by the
/// value) with [`Preview::derived`], of the copies with [`Preview::repeated`].
pub fn marks_of(p: Preview) -> [Option<Mark>; 2] {
    [p.derived.then_some(Mark::Inherited), p.repeated.then_some(Mark::Repeated)]
}

/// The icons of the preview (R36.8, R37.12): their switch, name, icon and tip.
pub fn preview_switches(p: &mut Preview) -> [(&mut bool, &'static str, Icon, &'static str); 4] {
    [
        (&mut p.derived, tr_const!("Mark inheritance"), Icon::Layer, tr_const!("Marks what comes from other layers or values (grey) and what the value changes (green)")),
        (&mut p.repeated, tr_const!("Mark repeated"), Icon::MultiCopy, tr_const!("Marks the copies of what is repeated per piece (grey, dashed)")),
        (&mut p.filled, tr_const!("Fill in variables"), Icon::Text, tr_const!("Shows the texts with their variables filled in, {count} as the number of pieces shown")),
        (&mut p.mounting, tr_const!("Show mounting"), Icon::Wall, tr_const!("Shows the wall or the mounting rail the device is mounted on, seen through")),
    ]
}

/// The small icon buttons of the preview (R36.8).
pub fn preview_icons(ui: &mut egui::Ui, p: &mut Preview) {
    for (on, name, icon, tip) in preview_switches(p) {
        if icons::toggle_button(ui, icon, &format!("{} – {}", tr(name), tr(tip)), *on).clicked() {
            *on = !*on;
        }
    }
}

/// How the height `room` of the preview is shared (review R38.6, R37.1 before): the 3D
/// view the upper two thirds, the installation plan and the schematic the lower third;
/// smaller, both shrink (R37.7). Gives the heights of the 3D view and of the pictures.
pub fn preview_split(room: f32) -> (f32, f32) {
    let third = (room.max(0.0) / 3.0).floor();
    (room.max(0.0).floor() - third, third)
}

/// Whether the tool Move of the 3D view is on after the keys pressed (R36.9): M takes it,
/// V or Esc go back to choosing.
pub fn tool_after_key(moving: bool, select: bool, move_key: bool) -> bool {
    if move_key {
        true
    } else if select {
        false
    } else {
        moving
    }
}

/// What the marks shown mean (R37.6), below the preview and the drawing area: only those
/// `used` in the picture (review R39.3), the lines broken where the pane is narrow.
pub fn legend(ui: &mut egui::Ui, used: &[Mark]) {
    for mark in Mark::ALL.into_iter().filter(|m| used.contains(m)) {
        legend_row(ui, mark);
    }
}

/// The legend under the drawing area (Mock e01, e18; O13), one line, all marks: violet the
/// layer edited, green changed by the value, grey dashed the further pieces, red a
/// connection point, blue taken over from the base family.
pub fn legend_line(ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;
    let rgb = openecraft_ui::style::rgb;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let small = |ui: &mut egui::Ui, t: &str| ui.label(RichText::new(t).small().weak());
        let (r, _) = ui.allocate_exact_size(vec2(14.0, 10.0), Sense::hover());
        ui.painter().rect_stroke(r, 1.0, Stroke::new(1.5, rgb(marks::MODE)), egui::StrokeKind::Inside);
        small(ui, tr("layer edited"));
        for mark in [Mark::Changed, Mark::Repeated] {
            let (r, _) = ui.allocate_exact_size(vec2(18.0, 10.0), Sense::hover());
            marks::swatch(ui.painter(), r, mark);
            small(ui, tr(mark.title()));
        }
        let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
        ui.painter().circle_stroke(r.center(), 3.5, Stroke::new(1.5, openecraft_canvas::panel_ui::mesh_view::connection_colour(dark)));
        small(ui, tr("connection point"));
        let (r, _) = ui.allocate_exact_size(vec2(18.0, 10.0), Sense::hover());
        ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(2.0, rgb(marks::TAKEN)));
        small(ui, tr("taken over"));
    });
}

/// The marks the 2D pictures of the preview `pv` show of `parts` (see [`result_prims`]).
pub fn used_in_result(parts: &[Vec<Prim>; 5], pv: Preview) -> Vec<Mark> {
    let [around, _, changed, copies, around_repeated] = parts;
    let [taken, repeated] = marks_of(pv);
    let mut out = Vec::new();
    if taken.is_some() && (!around.is_empty() || !around_repeated.is_empty()) {
        out.push(Mark::Inherited);
    }
    if taken.is_some() && !changed.is_empty() {
        out.push(Mark::Changed);
    }
    if !copies.is_empty() && repeated.or(taken).is_some() {
        out.push(if repeated.is_some() { Mark::Repeated } else { Mark::Inherited });
    }
    out
}

/// A line of a legend: the pattern of `mark` and what it means, broken where the pane is
/// narrow.
pub fn legend_row(ui: &mut egui::Ui, mark: Mark) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(22.0, 11.0), Sense::hover());
        marks::swatch(ui.painter(), r, mark);
        ui.add(egui::Label::new(RichText::new(tr(mark.title())).small()).wrap());
    })
    .response
    .on_hover_text(tr(mark.tip()));
}

/// Where the preview is (review R36.3): a window of its own or a pane of the panel at the
/// left or the right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreviewDock {
    #[default]
    Float,
    Left,
    Right,
}

/// What a 3D view of a family draws the device on (reviews R37.14–R37.16): the mounting
/// rail for a family on a rail, else the wall (by the family's mounting `mounting`, else by
/// the part `part`); the flush box or the surface box is a body of the family like any
/// other (drawn or not), the place in the wall follows from the zero point alone.
pub fn mounting_drawn(mounting: Option<families::Mounting>, part: Option<&openecraft_core::parts::Part>) -> Option<openecraft_core::parts::reference::Reference> {
    use openecraft_core::parts::reference::{self, Reference};
    let r = match mounting {
        Some(families::Mounting::Rail) => Some(Reference::Rail),
        Some(_) => Some(Reference::Wall),
        None => part.and_then(reference::reference),
    };
    r.map(|r| if r == Reference::Rail { Reference::Rail } else { Reference::Wall })
}

/// The colours of what a device is mounted on that are seen through (review R37.15):
/// the wall and the mounting rail.
pub const SEEN_THROUGH: [[u8; 3]; 2] = [openecraft_core::parts::reference::WALL, openecraft_core::parts::reference::RAIL];

/// Family `key` with connection point `i` dragged onto `at` on the model (review R42.1: set
/// freely as in 2D; coordinates of the bodies); `None` where it stays where it is (to the
/// tenth of a millimetre it is stored to), so that a drag that does not move it changes nothing.
/// While a value is edited (`when`, review R46.6) the point moves with that value only.
pub fn dragged_connection(prj: &Project, key: &str, i: usize, at: [f32; 3], when: &[String]) -> Option<DeviceFamily> {
    let tenth = |q: [f32; 3]| q.map(|v| (v * 10.0).round() as i64);
    let now = families::connection_point_with(prj, key, i, when)?;
    if tenth(now) == tenth(at) {
        return None;
    }
    families::connection_moved_with(prj, key, i, Some(at), when)
}

/// The zero point set by a click on the model at `at` (zero point `before`): across the
/// wall where clicked, rounded to 0.1 mm; the depth stays (a click hits the front of
/// the device, which would put it into the wall), it is typed in its field.
pub fn picked_zero(before: [f32; 3], at: [f32; 3]) -> [f32; 3] {
    let round = |v: f32| (v * 10.0).round() / 10.0;
    [round(at[0]), round(at[1]), before[2]]
}

/// The value whose zero point the tool Zero point sets while row `row` is edited (review
/// R43.7: surface-mounted another than flush): the option edited, none for the base form,
/// a variant, the number or a layer of an element's own.
pub fn zero_value(prj: &Project, key: &str, row: &Row) -> Option<String> {
    match row {
        Row::Option(v) => families::options(prj, key).into_iter().any(|(_, o)| &o.key == v).then(|| v.clone()),
        _ => None,
    }
}

/// The zero point of family `key` for `value` (none: the base form): its own when it has
/// one, else that of the base form.
pub fn zero_shown(prj: &Project, key: &str, value: Option<&str>) -> [f32; 3] {
    let own = value.and_then(|v| families::zero_layers(prj, key).into_iter().find(|z| z.when.len() == 1 && z.when[0] == v).map(|z| z.zero));
    own.unwrap_or_else(|| families::zero_of(prj, key))
}

/// Family `f` with the zero point `at` for `value` (none: the base form); `None` as `at`
/// takes the value's own one away again. S10: the zero point for a value is a rule on its
/// place (`families::zero_edited`).
pub fn set_zero(prj: &Project, f: &mut DeviceFamily, value: Option<&str>, at: Option<[f32; 3]>) {
    match (value, at) {
        (None, Some(at)) => f.zero = at,
        (None, None) => f.zero = [0.0; 3],
        (Some(v), None) => families::zero_edited(prj, f, |list| list.retain(|z| !(z.when.len() == 1 && z.when[0] == v))),
        (Some(v), Some(at)) => families::zero_edited(prj, f, |list| match list.iter_mut().find(|z| z.when.len() == 1 && z.when[0] == v) {
            Some(z) => z.zero = at,
            None => list.push(openecraft_core::model::families::ZeroAt { when: vec![v.to_string()], zero: at }),
        }),
    }
}

/// What element `q` of a drawing is, with its icon.
pub fn element_kind(q: &Prim) -> (Icon, &'static str) {
    match q {
        Prim::Line { .. } => (Icon::Line, tr("Line")),
        // A rectangle is drawn as a closed polygon of four corners square to the axes.
        Prim::Poly { closed: true, pts, .. } if pts.len() == 4 && (0..4).all(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % 4]);
            (a.x - b.x).abs() < 1e-4 || (a.y - b.y).abs() < 1e-4
        }) => (Icon::Rect, tr("Rectangle")),
        Prim::Poly { closed: true, .. } => (Icon::Polygon, tr("Polygon")),
        Prim::Poly { .. } => (Icon::Polyline, tr("Polyline")),
        Prim::Path { .. } => (Icon::Polyline, tr("Drawing path")),
        Prim::Curve { pts, .. } if openecraft_core::symbols::curves::on_one_circle(pts) => (Icon::Arc, tr("Arc")),
        Prim::Curve { .. } => (Icon::Polyline, tr("Free curve")),
        Prim::Circle { .. } => (Icon::Circle, tr("Circle")),
        Prim::Text { .. } => (Icon::Text, tr("Text")),
        Prim::Field { .. } => (Icon::SpecialText, tr("Field")),
        Prim::PropertyBlock(_) => (Icon::SpecialText, tr("Property block")),
        Prim::Image { .. } | Prim::PartPicture { .. } => (Icon::Image, tr("Picture")),
    }
}

/// The condition under which the elements of layer `l` are drawn, in words (R34.8):
/// a value of a parameter, the number (`count>1`) or a variant, with how the layer
/// follows the number (repeated per piece, growing).
pub fn layer_title(prj: &Project, doc: &Doc, l: &SymbolLayer) -> String {
    let what = match (doc, l.role) {
        (_, LayerRole::Option) if l.key.starts_with(lay::COUNT_ABOVE) => {
            let n = lay::count_above(&l.key).unwrap_or(1);
            if l.key.ends_with(lay::COUNT_MARK) { tr_fmt!("Number > {} (mark)", n) } else { tr_fmt!("Number > {}", n) }
        }
        // A layer of an element's condition of its own (concept v2 3.4): named by that
        // condition as the user reads it, never by its key `?n`.
        // A group of the user: its name and when it is drawn (review R43.13).
        (Doc::Family(k), LayerRole::Option) if l.group => {
            let when = lay::shown_condition(&l.when);
            let cond = if when.is_empty() { tr("always").to_string() } else { bodies::condition_text(prj, k, &when) };
            format!("{} · {}", l.name, cond)
        }
        (Doc::Family(k), LayerRole::Option) if l.key.starts_with(lay::WHEN_LAYER) => {
            let when = lay::shown_condition(&l.when);
            if when.is_empty() { tr("Always").to_string() } else { bodies::condition_text(prj, k, &when) }
        }
        (_, LayerRole::Option) if l.key.starts_with(lay::WHEN_LAYER) && l.name.is_empty() => tr("Always").to_string(),
        (Doc::Family(k), LayerRole::Option) => families::options(prj, k).into_iter().find(|(_, o)| o.key == l.key).map_or_else(|| l.key.clone(), |(f, o)| {
            let name = families::name_of(f, &o.name);
            if o.group.is_empty() { name } else { format!("{} › {name}", families::translated(&o.group)) }
        }),
        (_, LayerRole::Option) => if l.name.is_empty() { l.key.clone() } else { l.name.clone() },
        (_, LayerRole::Variant) => tr_fmt!("Variant {}", families::translated(if l.name.is_empty() { &l.key } else { &l.name })),
    };
    let mut out = what;
    if l.repeat.is_some() {
        out = tr_fmt!("{} · per piece", out);
    }
    if l.grow.is_some() {
        out = tr_fmt!("{} · grows", out);
    }
    if !l.variant.is_empty() {
        out = tr_fmt!("{} (only variant {})", out, l.variant);
    }
    out
}

/// The row that edits layer `l` (R34.8: an element of it chosen in the list).
pub fn row_of_layer(l: &SymbolLayer) -> Row {
    match l.role {
        LayerRole::Variant => Row::Variant(l.key.clone()),
        LayerRole::Option => Row::Option(l.key.clone()),
    }
}

/// The value layers of drawing `u` that change (`true`) or hide element `i` of the base form
/// (`layer` empty) or of the variant layer `layer` (review R47.6: marked in the structure).
pub fn element_by_values(u: &UserSymbol, layer: &str, i: usize) -> Vec<(usize, bool)> {
    let e = lay::Element { layer: layer.to_string(), id: String::new(), index: i };
    let mut out = Vec::new();
    for (j, l) in u.layers.iter().enumerate().filter(|(_, l)| l.role == LayerRole::Option && lay::count_above(&l.key).is_none()) {
        if l.changes.iter().any(|c| c.element.same(&e)) {
            out.push((j, true));
        }
        if l.hides.iter().any(|h| h.same(&e)) {
            out.push((j, false));
        }
    }
    out
}

/// The elements of drawing `u` as the pane Structure at the left lists them (R33.8,
/// R34.8), with the rows, heads and filters of the 3D model (B11, `structure`): the stack top
/// first, the sections by when they are drawn – the base form, each layer (a value, the number
/// `count>1`, a group). A click chooses one in the drawing; one of another layer goes over to
/// edit that layer.
#[allow(clippy::too_many_lines)]
pub fn elements(ui: &mut egui::Ui, prj: &Project, se: &mut SymbolEditor, u: &UserSymbol, look: &str) {
    let edited = layer_of(u, &se.row, look);
    ui.label(RichText::new(tr("Elements of the drawing")).strong()).on_hover_text(tr("Grouped by when they are drawn: always, with a value, from a number on; a click chooses one in the drawing (one of another group switches to it)"));
    let sel = se.selection();
    let mut pick: Option<(Option<usize>, Hit)> = None;
    let mut menu_pick: Option<(Option<usize>, Hit)> = None;
    let family = matches!(se.doc, Doc::Family(_));
    // Where an element can be put on another layer (review R48.14: Advanced).
    let belongs = family && se.level.rank() == schema_rank::ADVANCED;
    // The line above the list as in 3D (B11.6): search, filters, a new group with what is
    // chosen where the level shows groups (the description says so, B10.2).
    let shown = structure::shown(openecraft_core::families::schema::ElementKind::Drawn, se.level);
    let grouped = family && shown.groups;
    let valued = edited.and_then(|i| u.layers.get(i)).is_some_and(|l| !lay::base_like(l));
    let offered = structure::filters(&[structure::Filter::All, structure::Filter::Value, structure::Filter::Conditioned], valued, shown);
    let (filter, search, made) = structure::filter_bar(ui, "symed_elements", &offered, grouped.then_some((!sel.is_empty(), tr("A new group with the elements chosen, seen while the value edited is chosen"))));
    if made {
        se.group_request = true;
        se.props = true;
    }
    let filtered = filter != structure::Filter::All || !search.trim().is_empty();
    let reveal = to_reveal(ui, "symed_elements", &format!("{edited:?}{sel:?}"));
    let mut dropped: Option<(structure::Dragged, Option<usize>)> = None;
    let mut layer_move: Option<(usize, bool)> = None;
    // Review R51.3: the scroll bar takes its own room, the marks at the right stay seen.
    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
    egui::ScrollArea::vertical().id_salt("symed_elements").auto_shrink([false, false]).show(ui, |ui| {
        // The base form with the elements repeated without a condition (concept v2 0.4), then
        // the layers with something on them or edited now.
        let mut all_pins: Vec<(Option<usize>, usize, String, Option<String>)> = Vec::new();
        let mut sections: Vec<Vec<Option<usize>>> = vec![std::iter::once(None).chain((0..u.layers.len()).filter(|i| lay::base_like(&u.layers[*i])).map(Some)).collect()];
        sections.extend((0..u.layers.len()).filter(|i| !lay::base_like(&u.layers[*i]) && (!u.layers[*i].prims.is_empty() || !u.layers[*i].pins.is_empty() || Some(*i) == edited)).map(|i| vec![Some(i)]));
        // A level without conditions (Basic, B7.5): the base form and one section of what is
        // there only with a value, kept and shown (B3.6), as in 3D.
        if !shown.conditions && sections.len() > 1 {
            let with: Vec<Option<usize>> = sections.drain(1..).flatten().collect();
            sections.push(with);
        }
        // The stack top first, as in 3D (B7.1): the layers over the base form, each one's last
        // element (drawn over the others) first.
        sections.reverse();
        for section in sections {
            let layer = section[0].and_then(|i| u.layers.get(i));
            let title = match layer {
                Some(_) if !shown.conditions => structure::with_a_value(),
                Some(l) => layer_title(prj, &se.doc, l),
                None => tr("Base form").to_string(),
            };
            let here = section.contains(&edited);
            let is_group = shown.groups && layer.is_some_and(|l| l.group);
            // The rows of the section, each with what it shows (the filter decides which).
            let mut rows: Vec<(Option<usize>, usize, structure::Line, String)> = Vec::new();
            for g in section.iter().copied() {
                let l = g.and_then(|i| u.layers.get(i));
                let (prims, ids, pins): (&[Prim], &[String], Vec<String>) = match l {
                    Some(l) => (&l.prims, &l.ids, l.pins.iter().map(|x| x.label.clone()).collect()),
                    None => (&u.prims, &u.ids, u.pins.iter().map(|x| x.label.clone()).collect()),
                };
                // How an element repeats, as the 3D structure says it (Mock 17).
                let repeated: Vec<(String, bodies::Tag)> = l.filter(|l| shown.repeat && lay::base_like(l)).map(|l| bodies::repeat_marks(match lay::repeat_of(l).0 {
                    lay::Repeat::PerPiece => bodies::Repeat::PerCount,
                    lay::Repeat::Grows => bodies::Repeat::Grows,
                    lay::Repeat::After => bodies::Repeat::After,
                    lay::Repeat::Once => bodies::Repeat::Once,
                })).unwrap_or_default();
                // An element of the layer of a value: "IP55" (concept v3 F16: no "with").
                let changed_with = l.filter(|l| shown.conditions && !lay::base_like(l) && l.role == LayerRole::Option && lay::count_above(&l.key).is_none()).map(|l| layer_title(prj, &se.doc, l));
                // Review R47.6: an element of the base form or of a variant changed or hidden
                // by a value, marked with the value.
                let element_layer = match l {
                    None => Some(String::new()),
                    Some(l) if l.role == LayerRole::Variant => Some(l.key.clone()),
                    Some(_) => None,
                };
                for (i, q) in prims.iter().enumerate().rev() {
                    let (icon, kind) = element_kind(q);
                    let values: Vec<(usize, bool)> = element_layer.as_ref().filter(|_| shown.conditions).map(|key| element_by_values(u, key, i)).unwrap_or_default();
                    let name = match (ids.get(i).filter(|x| !x.is_empty()), q) {
                        (_, Prim::Text { text, .. }) => format!("{kind} „{text}“"),
                        (Some(id), _) => format!("{kind} {id}"),
                        (None, _) => format!("{kind} {}", i + 1),
                    };
                    let listed = structure::found(&search, &name, "")
                        && match filter {
                            structure::Filter::Value => here || values.iter().any(|(j, _)| Some(*j) == edited),
                            structure::Filter::Conditioned => layer.is_some_and(|l| !lay::base_like(l)) || !values.is_empty(),
                            _ => true,
                        };
                    if !listed {
                        continue;
                    }
                    let mut line = structure::Line::new(structure::Glyph::Icon(icon), name.clone());
                    line.on = g == edited && sel.contains(&Hit::Prim(i));
                    // Marks at the row (review R44.6), as in 3D: how it repeats, grey; the value
                    // of the layer it is drawn with, green; the values that change or hide it.
                    line.marks.extend(repeated.iter().map(|(t, tag)| structure::Chip::new(t.clone(), *tag)));
                    line.marks.extend(changed_with.iter().map(|w| structure::Chip::new(w.clone(), bodies::Tag::Changed)));
                    for (j, changed) in values {
                        let value = layer_title(prj, &se.doc, &u.layers[j]);
                        line.marks.push(if changed {
                            structure::Chip::new(value, bodies::Tag::Changed).tip(tr("Changed with this value"))
                        } else {
                            structure::Chip::new(tr_fmt!("hidden: {}", value), bodies::Tag::Repeat).tip(tr("The element of the base form is not drawn while the value is chosen"))
                        });
                    }
                    line.grip = belongs;
                    rows.push((g, i, line, name));
                }
                for (i, label) in pins.iter().enumerate() {
                    all_pins.push((g, i, label.clone(), changed_with.clone()));
                }
            }
            if filtered && rows.is_empty() {
                continue;
            }
            ui.add_space(2.0);
            // A section folds away by its head (B7.2, R53.12), as in 3D; a group is moved as a
            // block by its menu or its grip.
            let head = RichText::new(title.clone());
            let mut grip: Option<egui::Response> = None;
            let (head_r, open) = structure::head(ui, "symed_elements", &title, if here { head.strong() } else { head.weak() }, |ui, t| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if is_group {
                        let (rect, g) = ui.allocate_exact_size(vec2(12.0, 16.0), Sense::drag());
                        icons::paint(ui.painter(), rect, Icon::Grip, if g.hovered() { ui.visuals().strong_text_color() } else { ui.visuals().weak_text_color() });
                        grip = Some(g.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text(tr("Drag the group as a block to another place in the stack")));
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(t).truncate().sense(Sense::click())).on_hover_text(if here { tr("The layer edited now") } else { tr("A click on an element edits this layer") })).inner
                })
                .inner
            });
            if let (true, Some(li)) = (is_group, section[0]) {
                head_r.context_menu(|ui| {
                    for (icon, text, up) in [(Icon::ChevronUp, tr("Move the group up"), true), (Icon::ChevronDown, tr("Move the group down"), false)] {
                        if icons::text_button(ui, icon, text).clicked() {
                            layer_move = Some((li, up));
                            ui.close();
                        }
                    }
                });
            }
            // Dropped on the head of a section: an element goes over to that layer, a group
            // over it (B7.2, B3.15).
            let what = section[0].map_or(structure::Dragged::Row(None, 0), |i| if is_group { structure::Dragged::Group(i.to_string()) } else { structure::Dragged::Row(Some(i), 0) });
            if let Some(d) = structure::drag_and_drop(ui, grip.as_ref(), &head_r, what) {
                dropped = Some((d, section[0]));
            }
            ui.separator();
            let chosen_here = reveal && here && !sel.is_empty();
            if !open && chosen_here {
                structure::unfold(ui, "symed_elements", &title);
            } else if !open {
                continue;
            }
            if rows.is_empty() && section.iter().all(|g| g.and_then(|i| u.layers.get(i)).map_or(u.prims.is_empty() && u.pins.is_empty(), |l| l.prims.is_empty() && l.pins.is_empty())) {
                ui.weak(tr("Nothing drawn on this layer yet."));
            }
            for (g, i, line, menu_name) in rows {
                let r = structure::line(ui, &line);
                if line.on && reveal {
                    r.name.scroll_to_me(Some(egui::Align::Center));
                }
                if let Some(d) = structure::drag_and_drop(ui, r.grip.as_ref(), &r.row, structure::Dragged::Row(g, i)) {
                    dropped = Some((d, section[0]));
                }
                if r.name.clicked() {
                    pick = Some((g, Hit::Prim(i)));
                }
                if r.name.secondary_clicked() {
                    menu_pick = Some((g, Hit::Prim(i)));
                }
                r.name.context_menu(|ui| {
                    crate::app::symbol_editor::element_menu(ui, se, &menu_name);
                    // Review R48.14: where it belongs, changed by its menu (Advanced).
                    if belongs {
                        let here = g.and_then(|j| u.layers.get(j)).map(|l| l.key.clone()).unwrap_or_default();
                        let (title, tip) = openecraft_shell::symbol_commands::belonging(false);
                        ui.menu_button(tr(title), |ui| {
                            let mut to: Option<String> = None;
                            if ui.add_enabled(!here.is_empty(), egui::Button::new(tr("Always (the base form)"))).clicked() {
                                to = Some(String::new());
                            }
                            for l in u.layers.iter().filter(|l| l.role == LayerRole::Option && !l.group && l.key != here) {
                                if ui.button(layer_title(prj, &se.doc, l)).clicked() {
                                    to = Some(l.key.clone());
                                }
                            }
                            if let Some(to) = to {
                                let e = lay::Element { layer: here.clone(), id: String::new(), index: i };
                                ui.data_mut(|d| d.insert_temp(egui::Id::unique(MOVE_ELEMENT), (e, to)));
                                ui.close();
                            }
                        }).response.on_hover_text(tr(tip));
                    }
                });
            }
        }
        // The connections in a section of their own as in 3D (Mock 3, 39): set on the
        // drawing, or with the value of the layer they are drawn with.
        if !all_pins.is_empty() && !filtered && structure::plain_head(ui, "symed_elements", tr("Connections of the device"), tr("The connections of the family (set on its page): each has its point on the drawing")) {
            for (g, i, label, with) in all_pins {
                let name = if label.is_empty() { tr_fmt!("Connection point {}", i + 1) } else { tr_fmt!("Connection point {}", label) };
                let mut line = structure::Line::new(structure::Glyph::Connection, name);
                line.on = g == edited && sel.contains(&Hit::Pin(i));
                line.marks.push(structure::Chip::new(tr("set"), bodies::Tag::Repeat));
                line.marks.extend(with.map(|w| structure::Chip::new(w, bodies::Tag::Changed)));
                let r = structure::line(ui, &line);
                if line.on && reveal {
                    r.name.scroll_to_me(Some(egui::Align::Center));
                }
                if r.name.clicked() {
                    pick = Some((g, Hit::Pin(i)));
                }
            }
        }
        // The reference (review R44.1): the zero point of the drawing as a row of its own.
        if !filtered && structure::plain_head(ui, "symed_elements", tr("Placed from"), tr("What the elements are placed from")) {
            let mut line = structure::Line::new(structure::Glyph::Zero, tr("Zero point"));
            line.on = se.zero_pick;
            line.tip = tr("A click sets the zero point on the drawing: it snaps to corners and middles").to_string();
            if structure::line(ui, &line).name.clicked() {
                zero_row_chosen(se);
            }
        }
    });
    // A group moved or an element dragged to another layer (B7.2): done by the structure
    // pane on the drawing edited.
    if let Some(m) = layer_move {
        ui.data_mut(|d| d.insert_temp(egui::Id::unique(MOVE_LAYER), m));
    }
    if let Some((d, onto)) = dropped {
        match d {
            structure::Dragged::Group(from) => {
                if let (Ok(from), Some(onto)) = (from.parse::<usize>(), onto) {
                    ui.data_mut(|x| x.insert_temp(egui::Id::unique(PUT_LAYER), (from, onto)));
                }
            }
            structure::Dragged::Row(g, i) if belongs && g != onto => {
                let here = g.and_then(|j| u.layers.get(j)).map(|l| l.key.clone()).unwrap_or_default();
                let to = onto.and_then(|j| u.layers.get(j)).filter(|l| !l.group).map(|l| l.key.clone());
                if let Some(to) = to.or(onto.is_none().then(String::new)) {
                    let e = lay::Element { layer: here, id: String::new(), index: i };
                    ui.data_mut(|x| x.insert_temp(egui::Id::unique(MOVE_ELEMENT), (e, to)));
                }
            }
            structure::Dragged::Row(..) => {}
        }
    }
    if let Some((g, h)) = pick.or(menu_pick) {
        if g != edited {
            se.row = g.and_then(|i| u.layers.get(i)).map_or(Row::Base, row_of_layer);
            // A layer of the number is seen with that many pieces.
            if let Some(n) = g.and_then(|i| u.layers.get(i)).and_then(|l| lay::count_above(&l.key)) {
                if lay::count(&se.look).is_none_or(|c| c <= n) {
                    se.look = (n + 1).to_string();
                }
                // Every level (reviews R51.14, R54.2): the list "Shown values" shows that number.
                if lay::count(look).is_none_or(|c| c <= n) {
                    se.preview.pieces = Some(n + 1);
                }
            }
        }
        // Brought into view on the drawing area (B11.2, R53.8).
        let layer = g.and_then(|i| u.layers.get(i));
        let bounds = match h {
            Hit::Prim(i) => layer.map_or(&u.prims, |l| &l.prims).get(i).map(|q| symbols::bounds_of(std::slice::from_ref(q), std::iter::empty())),
            Hit::Pin(i) => layer.map_or_else(|| u.pins.get(i).map(|x| x.pos), |l| l.pins.get(i).map(|x| x.pos)).map(|q| symbols::bounds_of(&[], std::iter::once(q))),
        };
        se.reveal = bounds.map(|b| structure::Reveal { min: b.min, max: b.max });
        se.set_selection(vec![h]);
        seen(ui, "symed_elements", &format!("{:?}{:?}", layer_of(u, &se.row, look), se.selection()));
    }
}

/// Layer `i` of drawing `u` as a block one place up (`true`) or down among the layers drawn
/// over the base form (B7.2: a group of a drawing); true when it moved.
pub fn layer_moved(u: &mut UserSymbol, i: usize, up: bool) -> bool {
    let over: Vec<usize> = (0..u.layers.len()).filter(|j| !lay::base_like(&u.layers[*j])).collect();
    let Some(k) = over.iter().position(|j| *j == i) else { return false };
    let Some(&j) = (if up { over.get(k + 1) } else { k.checked_sub(1).and_then(|k| over.get(k)) }) else { return false };
    u.layers.swap(i, j);
    true
}

/// Layer `from` of drawing `u` put just over layer `onto` (dragged there, B7.2); true when it
/// moved.
pub fn layer_put(u: &mut UserSymbol, from: usize, onto: usize) -> bool {
    if from == onto || from >= u.layers.len() || onto >= u.layers.len() {
        return false;
    }
    let l = u.layers.remove(from);
    let at = if onto > from { onto } else { onto + 1 };
    u.layers.insert(at, l);
    true
}

/// The conditions element `k` of the layer edited can be put under (R34.8): always (the
/// common graphics), from two pieces on (a family with a number), each value; with the
/// layer each means (`None`: the common graphics; a layer `count>1` is made when chosen).
pub fn element_conditions(prj: &Project, doc: &Doc, u: &UserSymbol, level: super::Level) -> Vec<(String, ConditionTarget)> {
    let mut out = vec![(tr("Base form").to_string(), ConditionTarget::Common)];
    let counted = match doc {
        Doc::Family(k) => families::count_range(prj, k).is_some(),
        _ => false,
    };
    // A condition on the number is a rule (B3.8, R53.14): not in Advanced.
    if (counted || u.layers.iter().any(drawings::is_count_layer)) && level.offers(openecraft_core::families::schema::Context::Rule) {
        out.push((tr_fmt!("Number > {}", 1), ConditionTarget::Count(1)));
    }
    for (i, l) in u.layers.iter().enumerate().filter(|(_, l)| !drawings::is_count_layer(l) && !lay::base_like(l)) {
        out.push((layer_title(prj, doc, l), ConditionTarget::Layer(i)));
    }
    out.push((tr("New group").to_string(), ConditionTarget::NewGroup));
    out
}

/// The copies a layer repeated per piece adds for `n` pieces (none for a layer drawn once),
/// shown derived while the layer is edited (R34.6).
pub fn repeat_copies(l: &SymbolLayer, n: u32) -> Vec<Prim> {
    if l.repeat.is_none() {
        return Vec::new();
    }
    let one = l.prims.len();
    lay::per_count(l, n).prims.into_iter().skip(one).collect()
}

/// The copies of every layer of `layers` repeated per piece that is seen while layer
/// `edited` is edited over `variants` with `options` (R34.6): `n` pieces shown.
pub fn copies_seen(layers: &[SymbolLayer], edited: Option<usize>, (variants, options): (&[&str], &[String]), n: u32) -> Vec<Prim> {
    let seen: Vec<usize> = variants.iter().flat_map(|v| lay::visible(layers, v, options)).collect();
    layers.iter().enumerate().filter(|(j, _)| edited == Some(*j) || seen.contains(j)).flat_map(|(_, l)| repeat_copies(l, n)).collect()
}

/// Where an element goes when its condition is changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConditionTarget {
    Common,
    /// The layer `count>n`, made when it is not there.
    Count(u32),
    Layer(usize),
    /// A new group of the user (review R43.13), drawn under the condition of the layer the
    /// element comes from.
    NewGroup,
}

/// Element `k` of layer `from` of `u` put under condition `to` (R34.8); gives the row that
/// edits it there and its index.
/// How element `k` of layer `layer` of drawing `u` repeats with the number of pieces and,
/// in Expert, its condition of its own (concept v2 3.2, 3.4); gives the row and index it
/// has after a change.
pub fn element_repeat(ui: &mut egui::Ui, (prj, doc): (&Project, &Doc), u: &mut UserSymbol, layer: Option<usize>, k: usize, expert: bool) -> Option<(Row, usize)> {
    if layer.is_some_and(|i| u.layers[i].role == LayerRole::Variant) {
        return None;
    }
    let (now, by) = layer.map_or((lay::Repeat::Once, P::default()), |i| lay::repeat_of(&u.layers[i]));
    let when: Vec<String> = layer.and_then(|i| lay::condition(&u.layers[i])).map(|w| lay::shown_condition(&w)).unwrap_or_default();
    let step = if now == lay::Repeat::Once { u.layers.iter().find_map(|l| l.repeat.or(l.grow).or(l.after)).unwrap_or(P { x: 5.0, y: 0.0 }) } else { by };
    let mut to = None;
    // Rows of the field set named and typed by the description (B10): repeat, step, visible
    // when – the same as for a body.
    use openecraft_core::families::schema::ElementKind;
    let keys = [(lay::Repeat::Once, "once"), (lay::Repeat::PerPiece, "per_piece"), (lay::Repeat::Grows, "grows"), (lay::Repeat::After, "after")];
    let mut mode = keys.iter().find(|(r, _)| *r == now).map_or("once", |(_, k)| *k).to_string();
    if props_ui::described_row(ui, ElementKind::Drawn, openecraft_parts::rules::MODE, &[], &mut mode) {
        if let Some((r, _)) = keys.iter().find(|(_, k)| *k == mode) {
            to = Some((when.clone(), *r, step));
        }
    }
    if now != lay::Repeat::Once {
        let mut v = props_ui::vector_text(&[f64::from(by.x), f64::from(by.y)]);
        if props_ui::described_row(ui, ElementKind::Drawn, openecraft_parts::rules::STEP, &["x", "y"], &mut v) {
            let n = props_ui::vector_of(&v, 2);
            if let Some(i) = layer {
                lay::set_repeat(&mut u.layers[i], now, P { x: n[0] as f32, y: n[1] as f32 });
            }
        }
    }
    if expert {
        let id = ui.scope_id().with(("symed_element_when", layer, k));
        openecraft_ui::fields::row(ui, tr("Visible when"), tr("When the element is drawn: all terms hold (space: and); a|b: either; !a: not; count>1, count=2, count<4: the number"), |ui| match doc {
            // The values by their names, as in 3D (review R43.2).
            Doc::Family(key) => {
                let mut new = when.clone();
                if bodies::condition_field(ui, prj, key, id, &mut new) {
                    to = Some((new, now, step));
                }
            }
            _ => {
                let mut text: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| when.join(" "));
                let r = openecraft_ui::fields::text(ui, &mut text);
                if r.changed() {
                    ui.data_mut(|d| d.insert_temp(id, text.clone()));
                }
                if r.lost_focus() {
                    ui.data_mut(|d| d.remove::<String>(id));
                    let new: Vec<String> = text.split_whitespace().map(String::from).collect();
                    if new != when {
                        to = Some((new, now, step));
                    }
                }
            }
        });
    }
    let (when, r, by) = to?;
    let (at_layer, at) = lay::set_element_condition(&mut u.prims, &mut u.ids, &mut u.layers, (layer, k), &when, (r, by))?;
    // A layer of a condition of its own is named by its condition, as the user reads it.
    if let (Some(t), Doc::Family(key)) = (at_layer, doc) {
        if u.layers[t].key.starts_with(lay::WHEN_LAYER) {
            u.layers[t].name = if when.is_empty() { tr("Always").to_string() } else { bodies::condition_text(prj, key, &when) };
        }
    }
    let row = at_layer.and_then(|t| u.layers.get(t)).map_or(Row::Base, row_of_layer);
    Some((row, at))
}

pub fn set_condition(u: &mut UserSymbol, from: Option<usize>, k: usize, to: ConditionTarget) -> Option<(Row, usize)> {
    let mut layers = std::mem::take(&mut u.layers);
    let before = layers.len();
    let target = match to {
        ConditionTarget::Common => None,
        ConditionTarget::Count(n) => Some(lay::count_layer(&mut layers, n)),
        ConditionTarget::Layer(i) => Some(i),
        ConditionTarget::NewGroup => {
            let when = from.and_then(|f| layers.get(f)).and_then(lay::condition).map(|w| lay::shown_condition(&w)).unwrap_or_default();
            let n = layers.iter().filter(|l| l.group).count() + 1;
            Some(lay::new_group(&mut layers, &tr_fmt!("Group {}", n), &when))
        }
    };
    // A layer put in at the top moves the others down by one (a group goes at the end).
    let from = from.map(|f| if layers.len() > before && to != ConditionTarget::NewGroup { f + 1 } else { f });
    let at = lay::move_element(&mut u.prims, &mut u.ids, &mut layers, (from, k), target);
    let row = target.and_then(|t| layers.get(t)).map_or(Row::Base, row_of_layer);
    u.layers = layers;
    at.map(|at| (row, at))
}

/// The 3D model of a device of family `doc` with `variant` and `options` made from the
/// family's bodies, moved to its zero point; `None` for a symbol or a family without
/// bodies (R33.14: the pictures of the list show the values chosen).
/// With `row`: marked as a card of that row shows it (R38.17).
pub fn family_mesh(prj: &Project, doc: &Doc, (variant, options): (&str, &[String]), row: Option<&Row>) -> Option<openecraft_parts::Mesh3d> {
    let Doc::Family(k) = doc else { return None };
    let bodies = &bodies::layered(prj, k);
    if bodies.is_empty() {
        return None;
    }
    let choice = families::choice(prj, k, variant, options);
    let mut values = families::body_values(prj, &choice);
    if variant.parse::<u32>().is_err() {
        values.insert("count".into(), 1.0);
    }
    // Review R39.4: the pictures of the cards without patterns.
    let marked = row.map(|r| bodies::tinted(bodies, r, None, false));
    let mut mesh = openecraft_parts::bodies::mesh(marked.as_deref().unwrap_or(bodies), &values);
    marks::striped(&mut mesh);
    families::shift_to_zero(&mut mesh, families::zero_of(prj, k));
    // The pictures of the cards show the connections (concept v2 6.1): a small red mark each.
    if row.is_some() && !mesh.triangles.is_empty() {
        let (lo, hi) = mesh.bounds();
        let t = ((0..3).map(|i| hi[i] - lo[i]).fold(0.0f32, f32::max) * 0.035).max(1.0);
        if mesh.colors.len() < mesh.triangles.len() {
            mesh.colors.resize(mesh.triangles.len(), openecraft_parts::UNPAINTED);
        }
        for (_, q) in families::connection_points(prj, &choice) {
            mesh.add_painted_box(q.map(|v| v - t), q.map(|v| v + t), [210, 30, 30]);
        }
    }
    Some(mesh)
}

/// Whether the 3D model of `doc` is that of its bodies alone (review R41.14): its family or
/// a base family has a list of bodies of its own, even an empty one; then no model of a
/// part stands in for it.
pub fn own_model(prj: &Project, doc: &Doc) -> bool {
    matches!(doc, Doc::Family(k) if families::lineage(prj, k).iter().any(|f| f.bodies.is_some()))
}

pub fn model_cell(ui: &mut egui::Ui, prj: &Project, part: &str, made: Option<&openecraft_parts::Mesh3d>, on: bool) -> egui::Response {
    let size = vec2(58.0, 42.0);
    let found = installation::find_part(prj, part);
    // A picture that is clicked, not turned.
    let boxed = found.filter(|p| p.model_3d.is_none()).and_then(|p| p.size_box());
    let resp = match made.or(found.and_then(|p| p.model_3d.as_deref())).or(boxed.as_ref()) {
        // Drawn by the graphics card like the large view, else painted.
        Some(mesh) => match openecraft_canvas::panel_ui::mesh_view::mesh_picture(ui, mesh, size, ui.next_auto_id().with("symed_model_picture")) {
            Some(r) => r,
            None => openecraft_ui::part_editor::mesh_picture(ui, mesh, size),
        },
        None => {
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
            ui.painter().rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, tr("3D"), egui::FontId::proportional(13.0), ui.visuals().weak_text_color());
            resp
        }
    };
    let stroke = if on { Stroke::new(2.0, ui.visuals().selection.stroke.color) } else { Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color) };
    ui.painter().rect_stroke(resp.rect, 3.0, stroke, egui::StrokeKind::Inside);
    let tip = match found {
        _ if made.is_some() => tr("3D model of the family's bodies with the values shown: a click shows it large").to_string(),
        None if part.is_empty() => tr("No part yet").to_string(),
        None => tr_fmt!("Unknown part: {}", part),
        Some(p) if p.model_3d.is_some() => tr_fmt!("3D model of {}: it comes from the part and cannot be edited per option yet", part),
        Some(_) if boxed.is_some() => tr_fmt!("{} has no 3D model: a box of its size", part),
        Some(_) => tr_fmt!("{} has no 3D model", part),
    };
    resp.on_hover_text(tip)
}



/// The window with the properties of the family or symbol, of the edited row, of the
/// drawing and of its selected element.
/// The settings of layer `l` for families with a number: repeated per outlet with the
/// distance between two, growing with the number.
pub fn per_number(ui: &mut egui::Ui, l: &mut SymbolLayer) {
    ui.label(RichText::new(tr("Per number")).strong()).on_hover_text(tr("For device families with a number (socket outlets with several outlets)"));
    let row = |ui: &mut egui::Ui, value: &mut Option<P>, label: String, hint: String| {
        ui.horizontal(|ui| {
            let mut on = value.is_some();
            if ui.checkbox(&mut on, label).on_hover_text(hint).changed() {
                *value = on.then_some(P { x: 5.0, y: 0.0 });
            }
            if let Some(v) = value.as_mut() {
                // The vector field of the field set (B9.3: the axis before the field).
                let mut n = [f64::from(v.x), f64::from(v.y)];
                if openecraft_ui::fields::vector(ui, &mut n, &["x", "y"], &openecraft_ui::fields::Number { decimals: 2, step: 0.5, ..Default::default() }) {
                    *v = P { x: n[0] as f32, y: n[1] as f32 };
                }
            }
        });
    };
    row(ui, &mut l.repeat, tr("Repeat per piece").to_string(), tr("All elements of this layer are drawn once for each piece, each copy moved by this distance (the offset of the drawing in the folder of the number, pane Parameters)").to_string());
    row(ui, &mut l.grow, tr("Grows with the number").to_string(), tr("Points right of (above) the origin of the symbol move by this distance for each one more").to_string());
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn properties_window(ui: &mut egui::Ui, prj: &Project, se: &mut SymbolEditor, look: &str, (vs, os): (&[Member], &[Member]), edited: &mut Option<UserSymbol>, edits: &mut Vec<Edit>) {
    // A grey element of a variant picked while an option is edited: what the option
    // can do with it.
    if let (Some(e), Row::Option(_)) = (se.ghost_pick.clone(), &se.row) {
        let from = if e.layer.is_empty() { tr("Base form").to_string() } else { tr_fmt!("Variant {}", vs.iter().find(|v| v.key == e.layer).map_or(e.layer.clone(), |v| families::translated(&v.name))) };
        let value = row_title(&se.row, (vs, os)).unwrap_or_default();
        ui.label(RichText::new(tr("Element of a variant")).strong());
        ui.weak(from);
        ui.horizontal(|ui| {
            if ui.button(tr_fmt!("Hide with {}", value)).on_hover_text(tr("The element of the base form is not drawn while the value is chosen")).clicked() {
                se.ghost_ask = Some(false);
            }
            if ui.button(tr_fmt!("Change with {}...", value)).on_hover_text(tr("A copy on the layer of the value takes its place while the value is chosen: move or change it there")).clicked() {
                se.ghost_ask = Some(true);
            }
        });
        ui.add_space(8.0);
    }
    // A selected element first: what was just drawn or clicked is changed here.
    if let (Some(u), Some(hit)) = (edited.as_mut(), se.drawn.first) {
        let layer = layer_of(u, &se.row, look);
        // An element of a variant the option changes: what it overrides.
        let changed = match (layer, hit) {
            (Some(i), Hit::Prim(k)) if u.layers[i].role == LayerRole::Option && k >= u.layers[i].prims.len() => Some((i, k - u.layers[i].prims.len())),
            _ => None,
        };
        match changed {
            Some((i, j)) if j < u.layers[i].changes.len() => {
                let from = u.layers[i].changes.get(j).map(|c| c.element.layer.clone()).unwrap_or_default();
                let from = u.layers.iter().find(|l| l.role == LayerRole::Variant && l.key == from).map_or(from, |l| l.name.clone());
                let original = lay::element(&u.prims, &u.layers, &u.layers[i].changes[j].element).cloned();
                // Other options changing the same element: the upper one wins a property.
                let e = u.layers[i].changes[j].element.clone();
                let others = |range: std::ops::Range<usize>| -> Vec<String> {
                    u.layers[range].iter().filter(|l| l.role == LayerRole::Option && l.changes.iter().any(|c| c.element.same(&e))).map(|l| os.iter().find(|o| o.key == l.key).map_or(l.key.clone(), |o| o.name.clone())).collect()
                };
                let (below, above) = (others(0..i), others(i + 1..u.layers.len()));
                let value = row_title(&se.row, (vs, os)).unwrap_or_default();
                change_properties(ui, &mut u.layers[i], j, (&from, &value), original.as_ref());
                if !below.is_empty() {
                    ui.weak(tr_fmt!("Overrides {} where they change the same", below.join(", ")));
                }
                if !above.is_empty() {
                    ui.colored_label(crate::style::lock(), tr_fmt!("Overridden by {} where they change the same", above.join(", ")));
                }
            }
            _ => {
                ui.label(RichText::new(tr("Selected element")).strong());
                // In the order of what depends on what (concept v2 0.3): the element itself,
                // then how it repeats, then when it is drawn.
                let basic = se.level.rank() == schema_rank::BASIC;
                // When it is drawn (R34.8): always, from two pieces on, with a value – the
                // condition of an element, as of a body in 3D.
                if let (Hit::Prim(k), true) = (hit, !basic && se.drawn.more.is_empty() && k_in(u, layer, hit)) {
                    let choices = element_conditions(prj, &se.doc, u, se.level);
                    let now = match layer {
                        None => ConditionTarget::Common,
                        // Repeated without a condition: the base form (concept v2 0.4).
                        Some(i) if lay::base_like(&u.layers[i]) => ConditionTarget::Common,
                        Some(i) if drawings::is_count_layer(&u.layers[i]) => ConditionTarget::Count(lay::count_above(&u.layers[i].key).unwrap_or(1)),
                        Some(i) => ConditionTarget::Layer(i),
                    };
                    let asked = se.condition_ask.take();
                    let to = if std::mem::take(&mut se.group_request) { ConditionTarget::NewGroup } else { asked.unwrap_or(now) };
                    if to != now {
                        if let Some(name) = choices.iter().find(|(_, t)| *t == to).map(|(n, _)| n.clone()) {
                            toast(ui.ctx(), tr_fmt!("The element now applies in {}", name).to_string(), true);
                        }
                        if let Some((row, at)) = set_condition(u, layer, k, to) {
                            if let Row::Option(key) = &row {
                                if let Some(n) = lay::count_above(key) {
                                    if lay::count(&se.look).is_none_or(|c| c <= n) {
                                        se.look = (n + 1).to_string();
                                    }
                                }
                            }
                            se.row = row;
                            se.set_selection(vec![Hit::Prim(at)]);
                            return;
                        }
                    }
                }
                let pin_label = |u: &UserSymbol| match (hit, layer.and_then(|i| u.layers.get(i))) {
                    (Hit::Pin(k), Some(l)) => l.pins.get(k).map(|x| x.label.clone()),
                    (Hit::Pin(k), None) => u.pins.get(k).map(|x| x.label.clone()),
                    _ => None,
                };
                let label_before = pin_label(u);
                on_layer(layer, u, |u| element_properties(ui, prj, se, u));
                // A name typed at a point renames its connection in all drawings (review R48 M3).
                if let (Some(old), Some(new), Doc::Family(_)) = (&label_before, pin_label(u), &se.doc) {
                    if *old != new {
                        edits.push(Edit::RenameConnection(old.clone(), new));
                    }
                }
                // A connection point of a family (review R44.5, Mock 47): the electrical
                // properties of its connection, as in 3D.
                if let (Hit::Pin(_), Doc::Family(key)) = (hit, &se.doc) {
                    let label = label_before;
                    if let Some(i) = label.and_then(|n| families::connections_of(prj, key).iter().position(|c| c.name == n)) {
                        // Review R50.11: in Expert as in 3D, its settings with "when n" here at
                        // the left, its rules in the rule window (no window of its own).
                        if se.level.rank() == schema_rank::EXPERT {
                            let key = key.clone();
                            let t = openecraft_core::families::rules::Target::Connection(i);
                            let values = rule_values(prj, &key, se, &se.look.clone(), &se.shown.clone());
                            // One label, one position (P6): the head of the point above shows them as
                            // the drawing has them; its other settings follow without a heading.
                            // B6.2: the step of a drawing is its own, without rules (as before).
                            expert::properties(ui, prj, &key, &t, ("", ""), &values, None, &[openecraft_parts::rules::LABEL, openecraft_parts::rules::AT, openecraft_parts::rules::STEP], &mut se.expert, edits);
                            bodies::repeat_rows(ui, prj, &key, i, (&families::values::Context::Always, "schematic", &[openecraft_parts::rules::STEP]), edits);
                        } else {
                            // B6.1: the block Repeat as in 3D, with the step of the drawing (B6.2).
                            bodies::repeat_rows(ui, prj, key, i, (&families::values::Context::Always, "schematic", &[]), edits);
                            bodies::electrical_settings(ui, prj, key, i, edits);
                        }
                    }
                }
                // The rules of the element (review R48 B): edited in Expert, read only in Advanced;
                // the line stub of the plan symbol has its own as an element has (B1.13).
                if let (Doc::Family(key), Some(d), true) = (&se.doc.clone(), se.view.drawing(), se.drawn.more.is_empty()) {
                    use openecraft_core::families::rules::Target;
                    let stub = se.pin_kind() == openecraft_core::families::schema::ElementKind::LineStub && layer.is_none();
                    let (t, prim) = match hit {
                        Hit::Prim(k) => (Some(Target::Element(d, lay::Element { layer: layer.and_then(|i| u.layers.get(i)).map(|l| l.key.clone()).unwrap_or_default(), id: String::new(), index: k })), layer.and_then(|i| u.layers.get(i)).map_or_else(|| u.prims.get(k), |l| l.prims.get(k)).cloned()),
                        Hit::Pin(k) if stub => (Some(Target::LineStub(k)), None),
                        Hit::Pin(_) => (None, None),
                    };
                    if let Some(t) = t {
                        let values = rule_values(prj, key, se, &se.look.clone(), &se.shown.clone());
                        if se.level.rank() == schema_rank::EXPERT {
                            expert::properties(ui, prj, key, &t, ("", ""), &values, prim.as_ref(), &[], &mut se.expert, edits);
                        } else {
                            rules_of_level(ui, prj, key, se.level, &t, &values, edits);
                        }
                    }
                }
                // Basic (concept v2 0.1): the base form only, no repetition and no layers.
                if let (Hit::Prim(k), true) = (hit, !basic && se.drawn.more.is_empty() && k_in(u, layer, hit)) {
                    if let Some((row, at)) = element_repeat(ui, (prj, &se.doc), u, layer, k, se.level.rank() == schema_rank::EXPERT) {
                        se.row = row;
                        se.set_selection(vec![Hit::Prim(at)]);
                        return;
                    }
                }
            }
        }
        return;
    }
    // No element chosen: a short hint; what is edited is said by the heading below and the
    // drawings are switched in the drawing area (review R39.15).
    match row_title(&se.row, (vs, os)) {
        Some(_) => {}
        None if se.row == Row::Base => {
            ui.weak(tr("Nothing chosen: click an element in the drawing area to change it, or a value in the pane Parameters to edit it."));
        }
        None => {}
    }
    // A layer drawn once per outlet or growing with the number (R31.5); in a family each
    // element repeats on its own (concept v2 0.4), so only a layer of an older file that
    // still repeats as a whole shows these fields.
    if let Some(u) = edited.as_mut() {
        let family = matches!(se.doc, Doc::Family(_));
        if let Some(i) = layer_of(u, &se.row, look).filter(|i| matches!(se.row, Row::Variant(_) | Row::Option(_)) && (!family || u.layers[*i].repeat.is_some() || u.layers[*i].grow.is_some())) {
            per_number(ui, &mut u.layers[i]);
            ui.add_space(8.0);
        }
    }
    // The key of a variant or option is changed when it is typed out (Enter or leaving the field).
    let key_field = |ui: &mut egui::Ui, se: &mut SymbolEditor, row: &Row, key: &str, edits: &mut Vec<Edit>| {
        if se.key_buf.as_ref().is_none_or(|(r, _)| r != row) {
            se.key_buf = Some((row.clone(), key.to_string()));
        }
        if let Some((_, buf)) = &mut se.key_buf {
            let r = ui.text_edit_singleline(buf);
            if r.lost_focus() && buf.trim() != key && !buf.trim().is_empty() {
                edits.push(Edit::Rename(row.clone(), buf.trim().to_string()));
            }
        }
    };
    match &se.doc.clone() {
        Doc::Family(k) => {
            let Some(f) = families::get(prj, k) else { return };
            let family = families::editable(f);
            let before = families::params::form(&family);
            let mut f = before.clone();
            let row = se.row.clone();
            match &row {
                Row::Variant(v) => {
                    if let Some(i) = f.variants.iter().position(|x| &x.key == v) {
                        ui.label(RichText::new(tr_fmt!("Variant {}", families::translated(&f.variants[i].name))).strong());
                        egui::Grid::new("symed_variant").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                            ui.label(tr("Key"));
                            key_field(ui, se, &row, v, edits);
                            ui.end_row();
                            ui.label(tr("Name"));
                            ui.text_edit_singleline(&mut f.variants[i].name);
                            ui.end_row();
                            ui.label(tr("Part"));
                            let r = ui.text_edit_singleline(&mut f.variants[i].part);
                            if !f.variants[i].part.is_empty() && installation::find_part(prj, &f.variants[i].part).is_none() {
                                r.on_hover_text(tr("Unknown part"));
                            }
                            ui.end_row();
                        });
                        ui.add_space(8.0);
                        ui.label(RichText::new(tr("Inherits from")).strong()).on_hover_text(tr("The variants under this one whose drawing it takes over and adds to, for each drawing on its own; none ticked: only the common graphics"));
                        // One block per drawing, set apart by lines.
                        for view in View::drawings() {
                            let Some(which) = view.drawing() else { continue };
                            let Some((u, _)) = drawing(prj, &se.doc, view) else { continue };
                            let Some(li) = u.layers.iter().position(|l| l.role == LayerRole::Variant && &l.key == v) else { continue };
                            egui::Grid::new(("symed_inherit", view.title())).num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                                ui.label(view.title());
                                let name = |l: &SymbolLayer| vs.iter().find(|v| v.key == l.key).map_or_else(|| l.name.clone(), |v| v.name.clone());
                                if let Some(next) = inherit_boxes(ui, &u.layers, li, &name) {
                                    edits.push(Edit::Bases(which, v.clone(), next));
                                }
                                ui.end_row();
                            });
                            ui.add_space(4.0);
                        }
                        egui::Grid::new("symed_inherit_3d").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                            ui.label(tr("3D model"));
                            ui.weak(tr("the model of the part of the variant"));
                            ui.end_row();
                        });
                        ui.add_space(8.0);
                        let above = families::values(prj, k, "", &[]);
                        values_section(ui, prj, &mut f.variants[i].values, &above, (k, "variant"));
                    } else if vs.iter().any(|x| &x.key == v) {
                        ui.weak(tr("This variant belongs to the base family."));
                    }
                }
                Row::Option(o) => {
                    if let Some(i) = f.options.iter().position(|x| &x.key == o) {
                        let names: Vec<(String, String)> = vs.iter().map(|v| (v.key.clone(), v.name.clone())).collect();
                        ui.label(RichText::new(tr_fmt!("Option {}", f.options[i].name)).strong());
                        egui::Grid::new("symed_option").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                            ui.label(tr("Key"));
                            key_field(ui, se, &row, o, edits);
                            ui.end_row();
                            ui.label(tr("Name"));
                            ui.text_edit_singleline(&mut f.options[i].name);
                            ui.end_row();
                            ui.label(tr("Kind"));
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut f.options[i].change, false, tr("Addition")).on_hover_text(tr("Drawn over the variant"));
                                ui.radio_value(&mut f.options[i].change, true, tr("Change")).on_hover_text(tr("Drawn instead of the variant while it is chosen"));
                            });
                            ui.end_row();
                            ui.label(tr("Mark"));
                            ui.text_edit_singleline(&mut f.options[i].mark).on_hover_text(tr("Shown beside the installation plan symbol, e.g. IP44"));
                            ui.end_row();
                            ui.label(tr("Accessory"));
                            ui.text_edit_singleline(&mut f.options[i].accessory).on_hover_text(tr("Part added to the device with the option"));
                            ui.end_row();
                            ui.label(tr("Group"));
                            // Taken over when the field is left, not with every key: each
                            // name typed on the way would be a parameter of its own.
                            let id = ui.make_persistent_id(("symed_option_group", o));
                            let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| f.options[i].group.clone());
                            let r = ui.text_edit_singleline(&mut text).on_hover_text(tr("Options of one group exclude each other (the colours of a range): choosing one takes the others off. Empty: none. Taken over when the field is left; the parameter itself is renamed by a click on its name in the pane Parameters"));
                            let (buffer, done) = group_typed(r.has_focus(), r.lost_focus(), text);
                            if let Some(group) = done {
                                f.options[i].group = group;
                            }
                            ui.data_mut(|d| {
                                if let Some(t) = buffer {
                                    d.insert_temp(id, t);
                                } else {
                                    d.remove::<String>(id);
                                }
                            });
                            ui.end_row();
                            ui.label(tr("Available for")).on_hover_text(tr("The variants the option is offered with: a device of another variant cannot have it"));
                            ui.vertical(|ui| {
                                let fits = &mut f.options[i].variants;
                                let mut all = fits.is_empty();
                                // Every variant (none listed), or the ones ticked: taken off,
                                // all are ticked to start with.
                                if ui.checkbox(&mut all, tr("Every variant")).changed() {
                                    *fits = if all { Vec::new() } else { names.iter().map(|(k, _)| k.clone()).collect() };
                                }
                                if !all {
                                    for (k, name) in &names {
                                        let mut on = fits.contains(k);
                                        // The last one stays: none at all would read as every variant.
                                        let last = on && fits.len() == 1;
                                        if ui.add_enabled(!last, egui::Checkbox::new(&mut on, name)).on_disabled_hover_text(tr("An option is available for one variant at least")).changed() {
                                            fits.retain(|x| x != k);
                                            if on {
                                                fits.push(k.clone());
                                            }
                                        }
                                    }
                                }
                            });
                            ui.end_row();
                        });
                        // A value goes here (R34.4: the button of the pane Parameters deletes
                        // the whole parameter).
                        if icons::text_button(ui, Icon::Delete, tr("Delete value")).on_hover_text(tr("Deletes this value with its layers; the other values of the parameter stay")).clicked() {
                            edits.push(Edit::Remove(Row::Option(o.clone())));
                        }
                        ui.add_space(8.0);
                        let above = families::values(prj, k, look, &[]);
                        values_section(ui, prj, &mut f.options[i].values, &above, (k, "option"));
                        if let (Some(u), false) = (edited.as_ref(), look.is_empty()) {
                            let own = u.layers.iter().any(|l| l.role == LayerRole::Option && &l.key == o && l.variant == look);
                            let name = names.iter().find(|(k, _)| k == look).map(|(_, n)| n.clone()).unwrap_or_default();
                            if own {
                                ui.label(tr_fmt!("Drawn on a layer of its own for variant {}", name));
                                if ui.button(tr_fmt!("Remove the own drawing for {}", name)).on_hover_text(tr("The option is drawn for this variant as for all the others again (its general layer)")).clicked() {
                                    edits.push(Edit::GeneralLayer(o.clone(), look.to_string()));
                                }
                            } else if ui.button(tr_fmt!("Own drawing for variant {}", name)).on_hover_text(tr("The option looks different on this variant (a USB charger on a double outlet): it gets a layer of its own for it, drawn instead of its general layer")).clicked() {
                                edits.push(Edit::OwnLayer(o.clone(), look.to_string()));
                            }
                        }
                    } else if os.iter().any(|x| &x.key == o) {
                        ui.weak(tr("This option belongs to the base family."));
                    }
                }
                Row::Family | Row::Base => {}
            }
            if f != before {
                let mut family = family;
                families::params::edit_form(&mut family, |o| *o = f);
                edits.push(Edit::Family(Box::new(family)));
            }
        }
        Doc::Symbol(_) => {
            let u = edited.as_mut();
            if let (Some(u), Row::Variant(_) | Row::Option(_)) = (u, &se.row) {
                if let Some(i) = layer_of(u, &se.row, "") {
                    ui.label(RichText::new(tr("Layer")).strong());
                    egui::Grid::new("symed_layer").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                        ui.label(tr("Key"));
                        key_field(ui, se, &se.row.clone(), &u.layers[i].key.clone(), edits);
                        ui.end_row();
                        ui.label(tr("Name"));
                        ui.text_edit_singleline(&mut u.layers[i].name);
                        ui.end_row();
                        if u.layers[i].role == LayerRole::Variant {
                            ui.label(tr("Inherits from"));
                            if let Some(next) = inherit_boxes(ui, &u.layers, i, &|l: &SymbolLayer| l.name.clone()) {
                                lay::set_bases(&mut u.layers, i, &next);
                            }
                            ui.end_row();
                        }
                        if u.layers[i].role == LayerRole::Option {
                            ui.label(tr("Kind"));
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut u.layers[i].replaces, false, tr("Addition"));
                                ui.radio_value(&mut u.layers[i].replaces, true, tr("Change"));
                            });
                            ui.end_row();
                        }
                    });
                    ui.add_space(8.0);
                }
            }
        }
        Doc::None => return,
    }
    // The settings of the symbol: of a symbol here, of a family in its overview (R37.13).
    if let (Some(u), Doc::Symbol(_)) = (edited.as_mut(), &se.doc) {
        ui.add_space(8.0);
        ui.collapsing(tr("Symbol"), |ui| {
            symbol_properties(ui, prj, u);
            for msg in symlib::problems(u) {
                ui.colored_label(crate::style::lock(), format!("⚠ {msg}"));
            }
            ui.horizontal(|ui| {
                if ui.button(tr("Duplicate")).clicked() {
                    edits.push(Edit::Duplicate);
                }
                if icons::text_button(ui, Icon::Delete, tr("Delete")).clicked() {
                    edits.push(Edit::Delete);
                }
            });
        });
    }
}

/// Whether `hit` is an element of layer `layer` of `u` itself (not one it changes of another).
fn k_in(u: &UserSymbol, layer: Option<usize>, hit: Hit) -> bool {
    match (hit, layer) {
        (Hit::Prim(k), None) => k < u.prims.len(),
        (Hit::Prim(k), Some(i)) => u.layers.get(i).is_some_and(|l| k < l.prims.len()),
        _ => false,
    }
}

/// The values of properties a family, variant or option sets (`own`), with those it takes
/// over from above (`above`, grey, with where they come from): a value set here goes over
/// the one above, a click takes it back.
pub fn values_section(ui: &mut egui::Ui, prj: &Project, own: &mut std::collections::BTreeMap<String, String>, above: &std::collections::BTreeMap<String, (String, families::ValueFrom)>, (family, salt): (&str, &str)) {
    use openecraft_core::properties::{self as props, ObjectClass};
    ui.label(RichText::new(tr("Properties")).strong()).on_hover_text(tr("Values every device of it gets, unless a variant, an option or the device sets its own; grey: taken over from above"));
    let keys: std::collections::BTreeSet<String> = own.keys().chain(above.keys()).cloned().collect();
    let mut drop = None;
    egui::Grid::new(("symed_values", family, salt)).num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
        for key in &keys {
            let title = props::def(prj, key).map_or_else(|| key.clone(), |d| d.title_of(key));
            ui.label(title).on_hover_text(key);
            match own.get_mut(key) {
                Some(v) => {
                    ui.add_sized([140.0, 20.0], egui::TextEdit::singleline(v));
                    let tip = if above.contains_key(key) { tr("Back to the value taken over from above") } else { tr("Remove the value") };
                    if icons::button(ui, if above.contains_key(key) { Icon::Undo } else { Icon::Delete }, tip).clicked() {
                        drop = Some(key.clone());
                    }
                }
                None => {
                    let (v, from) = &above[key];
                    ui.add(egui::Label::new(RichText::new(v).weak()).truncate()).on_hover_text(tr_fmt!("Taken over: {}", from.describe(prj, family)));
                    if icons::button(ui, Icon::Text, tr("Set a value of its own here")).clicked() {
                        own.insert(key.clone(), v.clone());
                    }
                }
            }
            ui.end_row();
        }
    });
    if let Some(k) = drop {
        own.remove(&k);
    }
    let mut add = None;
    // A menu with a search field: the property definitions are many.
    let id = egui::Id::unique("symed_value_filter");
    let menu = ui.push_id(("symed_add_value", salt), |ui| ui.menu_button(tr("Add a property …"), |ui| {
        let mut filter: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        ui.add(egui::TextEdit::singleline(&mut filter).hint_text(tr("Search")).desired_width(240.0)).request_focus();
        ui.data_mut(|d| d.insert_temp(id, filter.clone()));
        let low = filter.to_lowercase();
        let mut defs: Vec<_> = props::all_defs(prj)
            .filter(|d| matches!(d.class, ObjectClass::Device | ObjectClass::Function) && !d.read_only && !d.field && !keys.contains(&d.key))
            .filter(|d| low.is_empty() || d.title().to_lowercase().contains(&low) || d.key.to_lowercase().contains(&low))
            .collect();
        defs.sort_by_key(|d| d.title());
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for d in defs {
                if ui.button(d.title()).on_hover_text(&d.key).clicked() {
                    add = Some(d.key.clone());
                    ui.close();
                }
            }
        });
    })).inner;
    // Opened again: an empty search.
    if menu.response.clicked() {
        ui.data_mut(|m| m.remove::<String>(id));
    }
    if let Some(k) = add {
        own.insert(k, String::new());
    }
}

/// What option layer `l` overrides of the element `original` of a variant it changes
/// (change `j`): each property on its own – place, turn, size, line width, line type,
/// fill – set here and taken back with a click; or the change as a whole.
pub fn change_properties(ui: &mut egui::Ui, l: &mut SymbolLayer, j: usize, (variant, value): (&str, &str), original: Option<&Prim>) {
    ui.label(RichText::new(tr("Changed with this value")).strong()).on_hover_text(tr("An element of the base form the value draws changed: moved, turned or with another line. Changes of the element itself carry over."));
    let ch = &mut l.changes[j];
    let from = if ch.element.layer.is_empty() { tr("Base form").to_string() } else { tr_fmt!("Variant {}", variant) };
    ui.weak(from);
    let base_style = original.and_then(super::line_style);
    let base_fill = match original {
        Some(Prim::Poly { fill, .. } | Prim::Path { fill, .. } | Prim::Curve { fill, .. } | Prim::Circle { fill, .. }) => Some(*fill),
        _ => None,
    };
    // A button that takes one property back where the value changes it; nothing beside a
    // property it leaves alone (B3.9: the origin is said one way, no words of the variants).
    let back = |ui: &mut egui::Ui, own: bool| -> bool { own && icons::button(ui, Icon::Undo, tr("As drawn without the value again")).clicked() };
    use openecraft_ui::fields;
    let mut drop = false;
    // Rows of the field set (B9): each property with the field of its kind of value as the
    // description has it, the button back at the end of the row.
    let drawn = |key: &str| props_ui::schema().prop(ElementKind::Drawn, key).copied();
    {
        let mut v = [f64::from(ch.shift.x), f64::from(ch.shift.y)];
        let spec = drawn(openecraft_parts::rules::AT).map_or_else(fields::Number::default, |p| props_ui::spec_of(&p));
        let need = fields::vector_width(ui, 2, false) + 30.0;
        let mut back_now = false;
        if fields::row_needing(ui, tr("Moved by"), "", need, |ui| {
            let c = fields::vector(ui, &mut v, &["x", "y"], &spec);
            back_now = back(ui, ch.shift.x != 0.0 || ch.shift.y != 0.0);
            c
        }) {
            ch.shift = P { x: v[0] as f32, y: v[1] as f32 };
        }
        if back_now {
            ch.shift = P::default();
        }
    }
    let (mut turn, mut size) = (f64::from(ch.turn()), f64::from(ch.size()) * 100.0);
    let turn_spec = drawn("rotation").map_or_else(fields::Number::default, |p| props_ui::spec_of(&p));
    let (mut turn_back, mut size_back) = (false, false);
    let t = fields::row(ui, tr("Turned by"), "", |ui| {
        let c = fields::number(ui, &mut turn, &fields::Number { min: Some(-360.0), max: Some(360.0), ..turn_spec });
        turn_back = back(ui, turn.abs() > 1e-3);
        c
    });
    // A factor in percent (no property of the description: the size of a change).
    let z = fields::row(ui, tr("Size"), "", |ui| {
        let c = fields::number(ui, &mut size, &fields::Number { min: Some(5.0), max: Some(1000.0), decimals: 0, step: 1.0, standard: None });
        size_back = back(ui, (size - 100.0).abs() > 1e-2);
        c
    });
    if t || z || turn_back || size_back {
        ch.set_turn_size(if turn_back { 0.0 } else { turn as f32 }, if size_back { 1.0 } else { (size / 100.0) as f32 });
    }
    if let Some(base) = base_style {
        let mut st = ch.style.unwrap_or(base);
        if let Some(p) = drawn("line_width") {
            let mut w = format!("{}", st.width.max(0.0));
            let mut went_back = false;
            fields::row(ui, tr(p.title), tr(p.tip), |ui| {
                if props_ui::field(ui, &p, &[], 0, &mut w) {
                    st.width = w.trim().parse::<f32>().unwrap_or(0.0).max(0.0);
                }
                went_back = back(ui, st.width != base.width);
            });
            if went_back {
                st.width = base.width;
            }
        }
        let list: Vec<(symbols::Dash, String)> = symbols::Dash::ALL.into_iter().map(|d| (d, super::dash_name(d))).collect();
        let mut went_back = false;
        fields::row(ui, tr("Line type"), "", |ui| {
            fields::choice(ui, "symed_change_dash", &mut st.dash, &list);
            went_back = back(ui, st.dash != base.dash);
        });
        if went_back {
            st.dash = base.dash;
        }
        ch.style = (st != base).then_some(st);
    }
    if let Some(base) = base_fill {
        let mut f = ch.fill.unwrap_or(base);
        let mut went_back = false;
        fields::row(ui, tr("Filled"), "", |ui| {
            fields::yes_no(ui, &mut f);
            went_back = back(ui, f != base);
        });
        if went_back {
            f = base;
        }
        ch.fill = (f != base).then_some(f);
    }
    let mut hide = false;
    ui.horizontal_wrapped(|ui| {
        if ui.button(tr("Remove the change")).on_hover_text(tr("The element is drawn as without the value while the value is chosen")).clicked() {
            drop = true;
        }
        // Review R47.14: hidden in the value instead, as the key Delete does.
        if ui.button(tr_fmt!("Hide with {}", value)).on_hover_text(tr("The element of the base form is not drawn while the value is chosen")).clicked() {
            hide = true;
        }
    });
    if hide {
        let e = l.changes.remove(j).element;
        if !l.hides.iter().any(|h| h.same(&e)) {
            l.hides.push(e);
        }
    } else if drop {
        l.changes.remove(j);
    }
}

/// After an option layer `i` (with `n` elements of its own) was edited with the elements
/// it changes behind its own ones: the changes are worked out from them again (those
/// deleted go), elements drawn new meanwhile join its own, and the selection follows.
pub fn take_changes(u: &mut UserSymbol, i: usize, n: usize, deleted: &[usize], se: &mut SymbolEditor) {
    let own_gone = deleted.iter().filter(|d| **d < n).count();
    let mut gone: Vec<usize> = deleted.iter().filter(|d| **d >= n).map(|d| d - n).collect();
    gone.sort_unstable_by(|a, b| b.cmp(a));
    // Review R47.14: an element changed by the value and deleted there is hidden by it.
    for j in gone {
        if j < u.layers[i].changes.len() {
            let e = u.layers[i].changes.remove(j).element;
            if !u.layers[i].hides.iter().any(|h| h.same(&e)) {
                u.layers[i].hides.push(e);
            }
        }
    }
    let base = n - own_gone;
    let mut count = u.layers[i].changes.len();
    let (prims, layers) = (u.prims.clone(), u.layers.clone());
    for j in 0..count {
        let (Some(edited), Some(original)) = (layers[i].prims.get(base + j), lay::element(&prims, &layers, &layers[i].changes[j].element)) else { continue };
        if let Some(mut ch) = lay::fit(original, edited) {
            ch.element = layers[i].changes[j].element.clone();
            u.layers[i].changes[j] = ch;
        }
    }
    // Review R47.21: a grey element clicked in a value becomes a change of it at once, to be
    // moved or edited in its fields; left unchanged and no longer chosen, it goes again.
    let chosen = se.selection();
    let unused: Vec<usize> = (0..count).filter(|j| u.layers[i].changes[*j].is_empty() && !chosen.contains(&Hit::Prim(base + j))).collect();
    if !unused.is_empty() {
        for j in unused.iter().rev() {
            u.layers[i].changes.remove(*j);
            if base + j < u.layers[i].prims.len() {
                u.layers[i].prims.remove(base + j);
            }
        }
        let sel: Vec<Hit> = chosen
            .into_iter()
            .map(|h| match h {
                Hit::Prim(k) if k >= base + count => Hit::Prim(k - unused.len()),
                Hit::Prim(k) if k >= base => Hit::Prim(k - unused.iter().filter(|j| base + **j < k).count()),
                other => other,
            })
            .collect();
        se.set_selection(sel);
        count -= unused.len();
    }
    let l = &mut u.layers[i].prims;
    let new = l.split_off((base + count).min(l.len()));
    l.truncate(base);
    let added = new.len();
    l.extend(new);
    // Elements drawn new now come before the changed ones.
    if added > 0 {
        let sel: Vec<Hit> = se
            .selection()
            .into_iter()
            .map(|h| match h {
                Hit::Prim(k) if k >= base + count => Hit::Prim(k - count),
                Hit::Prim(k) if k >= base => Hit::Prim(k + added),
                other => other,
            })
            .collect();
        se.set_selection(sel);
    }
}

/// A topic of the help of the symbol editor (review R43.8: the help planned with the
/// editor, each topic with a picture); opened at its topic by the "?" of a pane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HelpTopic {
    #[default]
    Families,
    Levels,
    Layers,
    Pieces,
    Conditions,
    Groups,
    Inheritance,
    Zero,
    Connections,
    Keys,
    Saving,
    /// The panes (concept v2 0.9: a "?" in the head of every pane opens its page).
    Overview,
    Structure,
    Properties,
    Preview,
}

impl HelpTopic {
    pub const ALL: [HelpTopic; 15] = [
        HelpTopic::Families,
        HelpTopic::Levels,
        HelpTopic::Layers,
        HelpTopic::Pieces,
        HelpTopic::Conditions,
        HelpTopic::Groups,
        HelpTopic::Inheritance,
        HelpTopic::Zero,
        HelpTopic::Connections,
        HelpTopic::Keys,
        HelpTopic::Saving,
        HelpTopic::Overview,
        HelpTopic::Structure,
        HelpTopic::Properties,
        HelpTopic::Preview,
    ];

    /// The page of the "?" in the head of pane `pane`.
    pub fn of_pane(pane: SidePane) -> HelpTopic {
        match pane {
            SidePane::Parameters => HelpTopic::Layers,
            SidePane::Structure => HelpTopic::Structure,
            SidePane::Settings => HelpTopic::Properties,
            SidePane::Preview => HelpTopic::Preview,
        }
    }

    /// Where the page is in the help (Mock 53: Help › Symbol editor › page).
    pub fn level(self) -> Option<&'static str> {
        match self {
            HelpTopic::Layers | HelpTopic::Pieces => Some(tr_const!("Advanced")),
            HelpTopic::Conditions | HelpTopic::Groups => Some(tr_const!("Expert")),
            _ => None,
        }
    }

    /// What is different at level `level` from the text of the page (review R52.11: the
    /// help said what only another level shows).
    pub fn at_level(self, level: crate::app::symbol_editor::Level) -> Option<&'static str> {
        use crate::app::symbol_editor::Level;
        match (level, self) {
            (Level::Basic, HelpTopic::Layers | HelpTopic::Pieces | HelpTopic::Conditions | HelpTopic::Groups) => Some(tr_const!("Basic shows the base form only, without values, repeating, groups and rules; Advanced or Expert at the top right of the ribbon show them.")),
            (Level::Basic, HelpTopic::Properties) => Some(tr_const!("Basic shows the form, colour, size and place only.")),
            (Level::Advanced, HelpTopic::Conditions) => Some(tr_const!("In Advanced an element is seen with the value it was drawn with (its layer); a condition of its own and rules with „when“ are set in Expert.")),
            (Level::Advanced, HelpTopic::Properties) => Some(tr_const!("In Advanced the last line says with which value the element is seen (locked; set in Expert); there is no „when“.")),
            (Level::Advanced, HelpTopic::Groups) => Some(tr_const!("In Advanced a group is seen with the value it was made with; when it is seen otherwise is set in Expert.")),
            (Level::Expert, HelpTopic::Layers) => Some(tr_const!("In Expert the values make no layers: every setting has its rules („when“ at its right).")),
            (Level::Expert, HelpTopic::Properties) => Some(tr_const!("In Expert every setting has „when“ at its right: a click opens the window of its rules.")),
            _ => None,
        }
    }

    /// What the numbered marks of the picture show, in the order of their numbers.
    pub fn steps(self) -> [&'static str; 3] {
        match self {
            HelpTopic::Families => [tr_const!("Library: New device family, or Build on it at a family there."), tr_const!("Overview: name, base family, number of pieces, drawings."), tr_const!("Parameters at the right: + Parameter, then draw for each value.")],
            HelpTopic::Levels => [tr_const!("At the top right of the ribbon: Basic, Advanced or Expert."), tr_const!("Advanced shows the layers, Expert the conditions of each element."), tr_const!("Switched back: nothing is lost, what a level cannot show is locked.")],
            HelpTopic::Layers => [tr_const!("At the right a click on the card of a value."), tr_const!("Draw, or change an element of the base form: it applies only with the value."), tr_const!("Back with Base form in the violet bar (Esc).")],
            HelpTopic::Pieces => [tr_const!("Number of pieces from–to at the top of Layers or in the overview."), tr_const!("An element chosen: Repeat Once, Per piece, Grows with or After the pieces."), tr_const!("The further pieces are dashed on the drawing area.")],
            HelpTopic::Conditions => [tr_const!("Level Expert, an element chosen."), tr_const!("A click on „when“ beside a setting opens the window of its rules."), tr_const!("Click or Text switches how the condition is written (count > 1 && !USB).")],
            HelpTopic::Groups => [tr_const!("Choose an element, then Arrange › Group in the ribbon, or New group above the list."), tr_const!("Right click on a body: Into group › a group, or New group."), tr_const!("Right click on the group in the structure: name, Visible when, delete.")],
            HelpTopic::Inheritance => [tr_const!("Overview: Base family, or Build on it in the library."), tr_const!("What is taken over has a blue chain; a field changed is an own value."), tr_const!("The arrow takes an own value back to the one taken over.")],
            HelpTopic::Zero => [tr_const!("Points › Zero point in the ribbon (O)."), tr_const!("A click on the model or the drawing: it snaps to corners and middles."), tr_const!("Over a layer of a value it applies to that value only; Reset in the properties.")],
            HelpTopic::Connections => [tr_const!("Overview › Device connections: name, potential, direction, voltage, cross section."), tr_const!("Points › Connection (C) sets a further one with a click."), tr_const!("A red ring chosen and dragged moves its point.")],
            HelpTopic::Keys => [tr_const!("The key of a button is in its tooltip."), tr_const!("Arrows move what is chosen, Shift ten steps."), tr_const!("Esc ends a drawing, then goes to the base form.")],
            HelpTopic::Saving => [tr_const!("Save library in the tab Start."), tr_const!("The project asks whether its devices take the change."), tr_const!("Discard changes goes back to the library as saved.")],
            HelpTopic::Overview => [tr_const!("Start › Overview: name, base family, drawings, number of pieces."), tr_const!("The tables of the constants, the device connections and the conditions."), tr_const!("What this family does differently from its base, each with an arrow back.")],
            HelpTopic::Structure => [tr_const!("The elements of what is edited, by group or condition."), tr_const!("A click chooses one on the drawing area; a right click opens its menu."), tr_const!("Reference: the zero point, chosen as an element.")],
            HelpTopic::Properties => [tr_const!("From top to bottom in the order of what depends on what."), tr_const!("A green mark at a field: changed with that value; a blue chain: taken over."), tr_const!("With values: every value of a field with its condition.")],
            HelpTopic::Preview => [tr_const!("The two views not edited, with the values shown; a click goes there."), tr_const!("Save as preset keeps the values shown as a preset of the family."), tr_const!("The lock turns the 3D view of the further views with that of the drawing area.")],
        }
    }

    /// The pages it refers to (Mock 53: See also).
    pub fn see_also(self) -> &'static [HelpTopic] {
        match self {
            HelpTopic::Families => &[HelpTopic::Levels, HelpTopic::Layers, HelpTopic::Inheritance],
            HelpTopic::Levels => &[HelpTopic::Layers, HelpTopic::Conditions],
            HelpTopic::Layers => &[HelpTopic::Levels, HelpTopic::Pieces, HelpTopic::Conditions],
            HelpTopic::Pieces => &[HelpTopic::Layers, HelpTopic::Groups],
            HelpTopic::Conditions => &[HelpTopic::Levels, HelpTopic::Groups],
            HelpTopic::Groups => &[HelpTopic::Structure, HelpTopic::Conditions],
            HelpTopic::Inheritance => &[HelpTopic::Overview, HelpTopic::Properties],
            HelpTopic::Zero => &[HelpTopic::Structure, HelpTopic::Layers],
            HelpTopic::Connections => &[HelpTopic::Overview, HelpTopic::Properties],
            HelpTopic::Keys => &[HelpTopic::Structure],
            HelpTopic::Saving => &[HelpTopic::Families],
            HelpTopic::Overview => &[HelpTopic::Connections, HelpTopic::Inheritance],
            HelpTopic::Structure => &[HelpTopic::Groups, HelpTopic::Zero],
            HelpTopic::Properties => &[HelpTopic::Conditions, HelpTopic::Pieces],
            HelpTopic::Preview => &[HelpTopic::Families],
        }
    }

    /// The picture drawn for the page (the panes show the one closest to them).
    fn picture(self) -> HelpTopic {
        match self {
            HelpTopic::Overview => HelpTopic::Families,
            HelpTopic::Structure => HelpTopic::Groups,
            HelpTopic::Properties => HelpTopic::Conditions,
            HelpTopic::Preview => HelpTopic::Pieces,
            t => t,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            HelpTopic::Families => tr_const!("Device families"),
            HelpTopic::Levels => tr_const!("Levels: Basic, Advanced, Expert"),
            HelpTopic::Layers => tr_const!("Base form and values"),
            HelpTopic::Pieces => tr_const!("Number of pieces and repeating"),
            HelpTopic::Conditions => tr_const!("Conditions"),
            HelpTopic::Groups => tr_const!("Groups"),
            HelpTopic::Inheritance => tr_const!("Base families and inheritance"),
            HelpTopic::Zero => tr_const!("Zero point"),
            HelpTopic::Connections => tr_const!("Connections"),
            HelpTopic::Keys => tr_const!("Drawing and keys"),
            HelpTopic::Saving => tr_const!("Saving"),
            HelpTopic::Overview => tr_const!("Overview"),
            HelpTopic::Structure => tr_const!("Structure"),
            HelpTopic::Properties => tr_const!("Properties"),
            HelpTopic::Preview => tr_const!("Further views"),
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            HelpTopic::Families => tr_const!("A family is one thing in all its forms: a socket outlet single to fourfold, with or without hinged lid, flush or surface-mounted. Its parameters (a choice of values or a yes/no) and its number of pieces make the forms; the schematic symbol, the installation plan symbol and the 3D model are drawn once for all of them."),
            HelpTopic::Levels => tr_const!("At the top right of the ribbon. Basic: the base form only, as a plain symbol. Advanced: a value of a parameter is a layer; what is drawn while it is edited applies only with it. Expert: a condition of its own on every body, element and connection. One family, three views of it: a family opens at the level it needs."),
            HelpTopic::Layers => tr_const!("The base form applies to all values. A click on a value in Parameters edits it: the violet bar over the drawing area and the violet frame say so, new elements and changes apply only with that value. What the base form or other values draw is grey and pale, what the value changes green. Back to the base form: the button in the violet bar."),
            HelpTopic::Pieces => tr_const!("The number of pieces from–to is set at the top of Parameters. Every body and element repeats Once, Per piece (each further piece moved by the step), Grows with (longer by a step for each further piece: a frame) or After the pieces (moved on: beside them); chosen in its properties, without a layer of its own. The further pieces are grey and dashed."),
            HelpTopic::Conditions => tr_const!("In Expert every setting of a body, element and connection has its rules: a click on „when“ opens the window of its rules. A rule says: when its condition holds, the setting has its value. A condition is built by clicking or written as text: && and, || or, ! not, brackets ( ), comparisons == != < <= > >=, with the names of the parameters and variables such as count, width, height, depth and piece. At the bottom the base value (otherwise). Of the rules whose condition holds the most exact one applies – the one that restricts more parameters –, of two as exact the upper one; the grip changes the order. The parameters (blue-green) read like variables."),
            HelpTopic::Groups => tr_const!("A group holds bodies or elements that come and go together, with one condition for all of them. New group above the list of bodies (or as the layer of an element) makes one seen with the value edited; a right click on its title renames it, sets when it is seen or deletes it; a body goes into a group by its right click menu (Into group) or in its properties. An empty group says so in the list."),
            HelpTopic::Inheritance => tr_const!("A family built on another (Base family on its page) takes over everything of it: parameters, bodies, connections, drawings. What it sets itself is listed on its page under What this family does differently from its base, each with an arrow that takes it back. A connection field taken over says from which family."),
            HelpTopic::Zero => tr_const!("The zero point is where the device sits at the face of the wall; the tool Zero point (O) in 2D and 3D sets it with a click on the model. While a value is edited it sets the zero point of that value only (surface-mounted another than flush); Reset gives the value that of the base form again."),
            HelpTopic::Connections => tr_const!("The connections are set on the page of the family; each has a point in the schematic symbol and on the 3D model, a red ring with its name, set by itself and moved with the tool Connection (C) or by dragging. Potential, direction, voltage and cross section are taken over from the base family until set."),
            HelpTopic::Keys => tr_const!("V select, M move, O zero point, C connection (in the tabs 2D and 3D at the same place), A direct selection, P curve, T text, rectangle, ellipse, line. Arrows move the selection (Shift: ten steps), Del deletes, Ctrl+C / X / V / D / A, Ctrl+Z / Y undo / redo."),
            HelpTopic::Saving => tr_const!("The editor edits the library, not the project. Save library keeps it; when the open project uses changed families, a question follows whether they are replaced there (the devices are drawn anew)."),
            HelpTopic::Overview => tr_const!("The overview is the page of the family: its name, the family it builds on, its drawings and its number of pieces, and as tables its constants, its device connections and the conditions of its elements."),
            HelpTopic::Structure => tr_const!("The structure lists the elements of what is edited: in 3D the bodies, in a drawing its lines, texts and areas, grouped by their condition or by the groups of the user, then the connections and the zero point. Marks at a row say how it repeats and with which value it changes."),
            HelpTopic::Properties => tr_const!("The properties show what is chosen from top to bottom in the order of what depends on what: form, how it is joined, colour, size, place, repeating, then when it is seen. A field changed with a value has a green mark with that value."),
            HelpTopic::Preview => tr_const!("The further views show the two views that are not edited – editing 3D the installation plan symbol and the schematic symbol, else the 3D model and the other drawing – with the values shown, as the device is placed in a project, without marks; a click on one goes there. The drawing area itself shows the result of the view edited. The values shown are kept as a preset with Save as preset."),
        }
    }
}

/// The picture of help topic `t` in `rect`: drawn with the colours of the editor (violet:
/// the mode, green: changed by a value, grey dashed: further pieces, red ring: connection).
pub fn help_picture(painter: &egui::Painter, rect: egui::Rect, t: HelpTopic, dark: bool) {
    let t = t.picture();
    let ink = if dark { egui::Color32::from_gray(220) } else { egui::Color32::from_gray(40) };
    let grey = egui::Color32::from_gray(140);
    let rgb = openecraft_ui::style::rgb;
    let (violet, green) = (rgb(marks::MODE), rgb(marks::CHANGED));
    let red = openecraft_canvas::panel_ui::mesh_view::connection_colour(dark);
    let line = |c: egui::Color32| Stroke::new(1.5, c);
    let at = |x: f32, y: f32| rect.min + vec2(rect.width() * x, rect.height() * y);
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| egui::Rect::from_two_pos(at(x0, y0), at(x1, y1));
    let font = egui::FontId::proportional(11.0);
    let text = |x: f32, y: f32, s: &str, c: egui::Color32| {
        painter.text(at(x, y), egui::Align2::LEFT_CENTER, s, font.clone(), c);
    };
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0, grey.gamma_multiply(0.5)), egui::StrokeKind::Inside);
    let socket = |x: f32, c: egui::Color32| {
        painter.rect_stroke(r(x, 0.3, x + 0.18, 0.8), 2.0, line(c), egui::StrokeKind::Inside);
        painter.circle_stroke(at(x + 0.09, 0.55), rect.height() * 0.13, line(c));
    };
    match t {
        HelpTopic::Families => {
            for (i, x) in [0.06, 0.3, 0.54, 0.78].into_iter().enumerate() {
                for k in 0..=i.min(1) {
                    socket(x + 0.02 * k as f32, if k == 0 { ink } else { grey });
                }
            }
        }
        HelpTopic::Levels => {
            for (i, name) in [tr("Basic"), tr("Advanced"), tr("Expert")].into_iter().enumerate() {
                let x = 0.05 + 0.31 * i as f32;
                let on = i == 1;
                painter.rect(r(x, 0.3, x + 0.27, 0.7), 4.0, if on { violet.gamma_multiply(0.3) } else { egui::Color32::TRANSPARENT }, line(if on { violet } else { grey }), egui::StrokeKind::Inside);
                painter.text(r(x, 0.3, x + 0.27, 0.7).center(), egui::Align2::CENTER_CENTER, name, font.clone(), ink);
            }
        }
        HelpTopic::Layers => {
            painter.rect_filled(r(0.03, 0.06, 0.97, 0.22), 3.0, violet.gamma_multiply(0.3));
            text(0.05, 0.14, &tr_fmt!("Layer: {}", "IP55"), violet);
            painter.rect_stroke(r(0.03, 0.26, 0.97, 0.95), 2.0, Stroke::new(2.0, violet), egui::StrokeKind::Inside);
            socket(0.2, grey);
            painter.rect_stroke(r(0.17, 0.32, 0.41, 0.88), 2.0, line(green), egui::StrokeKind::Inside);
            text(0.5, 0.45, tr("grey: taken over"), grey);
            text(0.5, 0.7, tr("green: changed by the value"), green);
        }
        HelpTopic::Pieces => {
            socket(0.08, ink);
            for i in 1..4 {
                let x = 0.08 + 0.22 * i as f32;
                let rr = r(x, 0.3, x + 0.18, 0.8);
                let mut y = rr.top();
                while y < rr.bottom() {
                    for xx in [rr.left(), rr.right()] {
                        painter.line_segment([egui::pos2(xx, y), egui::pos2(xx, (y + 4.0).min(rr.bottom()))], line(grey));
                    }
                    y += 7.0;
                }
                painter.line_segment([rr.left_top(), rr.right_top()], line(grey));
                painter.line_segment([rr.left_bottom(), rr.right_bottom()], line(grey));
            }
            painter.arrow(at(0.17, 0.92), vec2(rect.width() * 0.2, 0.0), line(ink));
            text(0.42, 0.92, tr("step"), ink);
        }
        HelpTopic::Conditions => {
            for (i, (s, c)) in [("surface", green), ("ip44|ip55", ink), ("!usb", ink), ("count>1", grey)].into_iter().enumerate() {
                let x = 0.04 + 0.24 * i as f32;
                painter.rect_stroke(r(x, 0.35, x + 0.22, 0.65), 8.0, line(c), egui::StrokeKind::Inside);
                painter.text(r(x, 0.35, x + 0.22, 0.65).center(), egui::Align2::CENTER_CENTER, s, font.clone(), c);
            }
        }
        HelpTopic::Groups => {
            painter.rect_stroke(r(0.05, 0.15, 0.62, 0.9), 6.0, Stroke::new(1.5, violet), egui::StrokeKind::Inside);
            text(0.08, 0.25, &tr_fmt!("Group {}", "1"), violet);
            socket(0.1, ink);
            socket(0.38, ink);
            text(0.68, 0.55, &tr_fmt!("Seen when {}", "ip55"), ink);
        }
        HelpTopic::Inheritance => {
            text(0.05, 0.2, tr("Socket outlet"), ink);
            painter.line_segment([at(0.1, 0.3), at(0.1, 0.75)], line(grey));
            painter.line_segment([at(0.1, 0.75), at(0.2, 0.75)], line(grey));
            text(0.22, 0.75, tr("Type E: own value"), green);
            painter.arrow(at(0.85, 0.75), vec2(0.0, -rect.height() * 0.45), line(violet));
        }
        HelpTopic::Zero => {
            painter.rect_stroke(r(0.2, 0.25, 0.6, 0.85), 2.0, line(ink), egui::StrokeKind::Inside);
            for (p0, c) in [(at(0.2, 0.85), violet), (at(0.6, 0.85), green)] {
                painter.line_segment([p0, p0 + vec2(30.0, 0.0)], Stroke::new(2.0, c));
                painter.line_segment([p0, p0 - vec2(0.0, 30.0)], Stroke::new(2.0, c));
            }
            text(0.65, 0.4, tr("surface-mounted"), green);
        }
        HelpTopic::Connections => {
            socket(0.1, ink);
            for (x, name) in [(0.45, "L"), (0.6, "N"), (0.75, "PE")] {
                painter.circle_stroke(at(x, 0.55), 6.0, Stroke::new(2.0, red));
                text(x - 0.02, 0.8, name, ink);
            }
        }
        HelpTopic::Keys => {
            for (i, k) in ["V", "M", "O", "C"].into_iter().enumerate() {
                let x = 0.08 + 0.22 * i as f32;
                painter.rect_stroke(r(x, 0.3, x + 0.14, 0.7), 4.0, line(ink), egui::StrokeKind::Inside);
                painter.text(r(x, 0.3, x + 0.14, 0.7).center(), egui::Align2::CENTER_CENTER, k, font.clone(), ink);
            }
        }
        HelpTopic::Saving => {
            painter.rect_stroke(r(0.08, 0.25, 0.4, 0.8), 3.0, line(ink), egui::StrokeKind::Inside);
            text(0.1, 0.52, tr("Library"), ink);
            painter.arrow(at(0.45, 0.52), vec2(rect.width() * 0.12, 0.0), line(violet));
            painter.rect_stroke(r(0.6, 0.25, 0.92, 0.8), 3.0, line(grey), egui::StrokeKind::Inside);
            text(0.62, 0.52, tr("Project"), grey);
        }
        HelpTopic::Overview | HelpTopic::Structure | HelpTopic::Properties | HelpTopic::Preview => {}
    }
}

/// The help of the editor (review R43.8): its topics at the left, the one chosen with its
/// picture at the right; opened at `topic` by the "?" of a pane.
pub fn help_window(ctx: &egui::Context, open: &mut bool, topic: &mut HelpTopic, level: crate::app::symbol_editor::Level) {
    if !*open {
        return;
    }
    // B18: the one frame (it only shows).
    let out = crate::app::dialog::Frame::new("symed_help", tr("Help of the symbol editor")).width(660.0).resizable().show(ctx, |ui| {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(170.0);
                for t in HelpTopic::ALL {
                    if ui.selectable_label(*topic == t, tr(t.title())).clicked() {
                        *topic = t;
                    }
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_width(440.0);
                // Mock 53: the path, the title, a picture with numbered marks, the steps
                // of the marks, the text and the pages referred to.
                let page = match topic.level() {
                    Some(l) => format!("{} ({})", tr(topic.title()), tr(l)),
                    None => tr(topic.title()).to_string(),
                };
                ui.label(RichText::new(format!("{} › {} › {}", tr("Help"), tr("Symbol editor"), page)).color(ui.visuals().hyperlink_color));
                ui.label(RichText::new(tr(topic.title())).strong().size(16.0));
                ui.add(egui::Label::new(tr(topic.text())).wrap());
                // Review R52.11: what differs at the level shown.
                if let Some(t) = topic.at_level(level) {
                    ui.add(egui::Label::new(RichText::new(format!("{} {}", tr("At this level:"), tr(t))).color(ui.visuals().warn_fg_color)).wrap());
                }
                ui.add_space(4.0);
                let (rect, _) = ui.allocate_exact_size(vec2(440.0, 130.0), Sense::hover());
                help_picture(ui.painter(), rect, *topic, ui.visuals().dark_mode);
                for (n, at) in [(1, 0.12), (2, 0.5), (3, 0.88)] {
                    number_mark(ui.painter(), rect.left_top() + vec2(rect.width() * at as f32, 10.0), n);
                }
                ui.add_space(4.0);
                ui.label(RichText::new(tr("Steps")).strong());
                for (n, step) in topic.steps().iter().enumerate() {
                    ui.add(egui::Label::new(format!("{}. {}", n + 1, tr(step))).wrap());
                }
                // B17.1: the properties from the table of the schema, those of the level
                // shown only.
                if *topic == HelpTopic::Properties {
                    ui.add_space(4.0);
                    ui.label(RichText::new(tr("Properties at this level")).strong());
                    property_list(ui, level.rank());
                }
                // B12: the keys of the commands, from the table the menus and the keys read.
                if *topic == HelpTopic::Keys {
                    ui.add_space(4.0);
                    ui.label(RichText::new(tr("Keys of the commands")).strong());
                    key_list(ui);
                }
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("See also:"));
                    for t in topic.see_also() {
                        if ui.link(tr(t.title())).clicked() {
                            *topic = *t;
                        }
                    }
                });
            });
        });
    });
    *open = out == crate::app::dialog::Framed::Open;
}

/// The properties of each kind of element a level of rank `rank` shows (B17.1: the help
/// says nothing the level lacks), from the table of the schema: per kind its title and the
/// title and tip of each property, in the order of the table, each once.
pub fn properties_at(rank: u8) -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
    use openecraft_core::families::schema::{ElementKind, Schema};
    let schema = Schema::builtin();
    ElementKind::ALL
        .into_iter()
        .map(|kind| {
            let mut props: Vec<(&'static str, &'static str)> = Vec::new();
            for p in schema.props(kind).iter().filter(|p| p.from_level <= rank && !p.kept) {
                if !props.iter().any(|(t, _)| *t == p.title) {
                    props.push((p.title, p.tip));
                }
            }
            (kind.title(), props)
        })
        .filter(|(_, props)| !props.is_empty())
        .collect()
}

/// [`properties_at`] as a list of the help.
pub fn property_list(ui: &mut egui::Ui, rank: u8) {
    for (kind, props) in properties_at(rank) {
        egui::CollapsingHeader::new(tr(kind)).id_salt(("symed_help_props", kind)).show(ui, |ui| {
            for (title, tip) in props {
                ui.add(egui::Label::new(RichText::new(tr(title)).strong()).wrap());
                if !tip.is_empty() {
                    ui.add(egui::Label::new(RichText::new(tr(tip)).weak()).wrap());
                }
            }
        });
    }
}

/// The commands of the table of the shell with their keys and what a view lacks.
pub fn key_list(ui: &mut egui::Ui) {
    use crate::app::symbol_editor::{commands, key_text};
    egui::Grid::new("symed_keys").striped(true).show(ui, |ui| {
        for d in commands::COMMANDS.iter().filter(|d| d.key.is_some()) {
            ui.label(RichText::new(key_text(ui.ctx(), d.cmd)).monospace());
            let row = ui.label(tr(d.title));
            match d.missing(true) {
                Some(why) => row.on_hover_text(format!("{} {}", tr("2D only:"), tr(why))),
                None => row.on_hover_text(tr(d.tip)),
            };
            ui.end_row();
        }
    });
}

/// A numbered mark (yellow circle) of a help picture, as in the tutorials.
pub fn number_mark(painter: &egui::Painter, at: egui::Pos2, n: usize) {
    painter.circle(at, 8.0, openecraft_ui::style::rgb(openecraft_ui::style::mark::RULE), Stroke::new(1.0, openecraft_ui::style::rgb(openecraft_ui::style::mark::RULE_RIM)));
    painter.text(at, egui::Align2::CENTER_CENTER, n.to_string(), egui::FontId::proportional(11.0), egui::Color32::BLACK);
}

/// The small "?" of a pane: opens the help at `t`.
pub fn help_button(ui: &mut egui::Ui, se: &mut SymbolEditor, t: HelpTopic) {
    if icons::button(ui, Icon::Help, &tr_fmt!("Help: {}", tr(t.title()))).clicked() {
        se.help = true;
        se.help_topic = t;
    }
}

/// The row of the connections of family `f` on its page (reviews R39.1, R39.20): one list
/// for the schematic symbol and the 3D model, taken over from the base family until
/// changed here.
/// Point `at` of the bodies seen from the zero point `zero` (the places of the bodies and
/// the points of the connections are shown so).
pub fn from_zero(at: [f32; 3], zero: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|i| at[i] - zero[i])
}

/// Point `shown` from the zero point `zero` back as a point of the bodies.
pub fn to_bodies(shown: [f32; 3], zero: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|i| shown[i] + zero[i])
}

/// Whether `row` is a value edited as a layer while the level is Expert, which has no
/// layers (concept v3 F14): only while its settings are open it stays.
pub fn layer_of_value_in_expert(level: crate::app::symbol_editor::Level, row: &Row, props: bool, os: &[Member]) -> bool {
    level.rank() == schema_rank::EXPERT && !props && matches!(row, Row::Option(k) if lay::count_above(k).is_none() && os.iter().any(|o| &o.key == k))
}

/// The blue chain of what is taken over from base family `from` (concept v2 0.6, review
/// R44.11), with `from` in its tip.
pub fn chain_mark(ui: &mut egui::Ui, from: &str) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    icons::paint(ui.painter(), rect, Icon::Chain, marks::ink(marks::TAKEN));
    r.on_hover_text(tr_fmt!("Taken over from {}", from))
}

/// The device connections of family `k` as a table (Mock 47, review R44.10): name,
/// potential, direction, voltage and cross section, a blue chain where a value is taken
/// over from the base family; when a connection is there (empty: always) only at the level
/// Expert (review R44.2: "Visible when").
fn connections_section(ui: &mut egui::Ui, prj: &Project, k: &str, f: &mut DeviceFamily, expert: bool) {
    section(ui);
    ui.label(RichText::new(tr("Device connections")).strong()).on_hover_text(tr("The connections of the devices: how many and their names, with the values each is there with. Their points are placed by themselves in the schematic symbol and on the 3D model and are moved there (the list Structure at the left), not deleted"));
    let mut list = if f.connections.is_empty() { families::own_connection_list(prj, k) } else { f.connections.clone() };
    let shown = families::connections_of(prj, k);
    // "Visible when" in Expert only (concept v2 0.6, review R44.2).
    let with_when = expert;
    let mut changed = false;
    let mut gone = None;
    // Whether a connection has its point in a drawing (Mock 22: a column for each).
    let pins_of = |which: Drawing| -> Vec<String> {
        drawings::stored(prj, &drawings::drawing_of(prj, k, which)).map(|u| u.pins.iter().map(|x| x.label.clone()).chain(u.layers.iter().flat_map(|l| l.pins.iter().map(|x| x.label.clone()))).collect()).unwrap_or_default()
    };
    let (in_schematic, in_plan) = (pins_of(Drawing::Schematic), pins_of(Drawing::Plan));
    let tick = |ui: &mut egui::Ui, on: bool, tip: String| {
        if on { ui.label("✔") } else { ui.weak("–") }.on_hover_text(tip);
    };
    egui::Grid::new("symed_connections_table").striped(true).spacing([10.0, 3.0]).show(ui, |ui| {
        for h in [tr("Name"), tr("Potential"), tr("Direction"), tr("Voltage (V)"), tr("Cross section (mm²)"), tr("Schematic"), tr("Plan"), tr("3D")] {
            ui.strong(h);
        }
        if with_when {
            ui.strong(tr("Visible when"));
        }
        ui.end_row();
        for (i, c) in list.iter_mut().enumerate() {
            let s = shown.iter().find(|x| x.name == c.name).cloned().unwrap_or_else(|| c.clone());
            let origin = families::connection_origin(prj, k, &c.name);
            let from = |field: &str| origin.get(field).filter(|x| x.as_str() != k).map(|x| families::get(prj, x).map_or_else(|| x.clone(), |f| families::translated(&f.name)));
            ui.horizontal(|ui| {
                // The red ring of a connection, as on the drawings and the model.
                let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                ui.painter().circle_stroke(rect.center(), 4.0, Stroke::new(1.5, openecraft_canvas::panel_ui::mesh_view::connection_colour(ui.visuals().dark_mode)));
                changed |= ui.add(egui::TextEdit::singleline(&mut c.name).desired_width(48.0)).changed();
                // A condition is set in Expert (review R44.2): here a lock that says it.
                if !expert && !c.when.is_empty() {
                    let (rect, r) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                    icons::paint(ui.painter(), rect, Icon::Lock, ui.visuals().weak_text_color());
                    r.on_hover_text(tr_fmt!("Visible when {}: changed at the level Expert", c.when.join(", ")));
                }
            });
            // The electrical values as cells of the field set, as the description has them:
            // its lists and when each is shown (no lists or conditions of their own here).
            use openecraft_parts::rules as pr;
            let text = |c: &openecraft_core::model::families::Connection, key: &str| -> Option<String> {
                match key {
                    pr::POTENTIAL => Some(c.potential.clone()).filter(|x| !x.is_empty()),
                    pr::DIRECTION => Some(c.direction.clone()).filter(|x| !x.is_empty()),
                    pr::VOLTAGE => c.voltage.map(|v| v.to_string()),
                    pr::SECTION => c.section.map(|v| v.to_string()),
                    _ => None,
                }
            };
            for key in [pr::POTENTIAL, pr::DIRECTION, pr::VOLTAGE, pr::SECTION] {
                ui.horizontal(|ui| {
                    let Some(p) = props_ui::schema().prop(openecraft_core::families::schema::ElementKind::Connection, key) else { return };
                    if p.depends.is_some_and(|d| !d.holds(&text(&s, d.key).unwrap_or_default())) {
                        ui.weak("–");
                        return;
                    }
                    let mut v = text(&s, key).unwrap_or_default();
                    if props_ui::field(ui, p, &[], 0, &mut v) && p.value.accepts(&v) {
                        match key {
                            pr::POTENTIAL => c.potential = v,
                            pr::DIRECTION => c.direction = v,
                            pr::VOLTAGE => c.voltage = v.trim().parse().ok(),
                            _ => c.section = v.trim().parse().ok(),
                        }
                        changed = true;
                    }
                    if let Some(from) = from(key).filter(|_| text(c, key).is_none()) {
                        chain_mark(ui, &from);
                    }
                });
            }
            let name = s.name.clone();
            tick(ui, in_schematic.contains(&name), tr("A point in the schematic symbol").to_string());
            tick(ui, in_plan.contains(&name), tr("A point in the plan symbol").to_string());
            if s.at.is_some() || !s.moved.is_empty() {
                tick(ui, true, tr("Its point on the 3D model is set").to_string());
            } else {
                ui.weak(tr("by itself")).on_hover_text(tr("Its point on the 3D model lies at the top left of the front until it is moved"));
            }
            if with_when {
                ui.horizontal(|ui| {
                    let mut when = c.when.join(",");
                    if ui.add(egui::TextEdit::singleline(&mut when).desired_width(90.0).hint_text(tr("always"))).on_hover_text(tr("Values it is there with, separated by commas; empty: always")).changed() {
                        c.when = when.split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect();
                        changed = true;
                    }
                });
            }
            if icons::button(ui, Icon::Close, tr("Remove the connection")).clicked() {
                gone = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = gone {
        list.remove(i);
        changed = true;
    }
    if ui.button(tr("Add connection")).clicked() {
        let n = (1..).map(|n| n.to_string()).find(|n| !list.iter().any(|c| &c.name == n)).unwrap_or_default();
        list.push(openecraft_core::model::families::Connection { name: n, ..Default::default() });
        changed = true;
    }
    ui.add(egui::Label::new(RichText::new(tr("Where they lie: moved in the schematic symbol and on the 3D model (each listed in Structure at the left)")).weak().small()).wrap());
    if changed {
        f.connections = list;
    }
}

/// The constants of family `k` as a table (Mock 48, review R44.10): name and value, those
/// of the base families with a blue chain (changed here they become its own).
/// The bodies of `bodies` that use constant `name` in a condition or a number (Mock 21:
/// "Used in"), by their names.
pub fn used_in(bodies: &[openecraft_parts::bodies::Body], name: &str) -> Vec<String> {
    let word = |t: &str| t.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == name);
    bodies
        .iter()
        .filter(|b| bodies::mentions(&b.when, name) || [&b.repeat, &b.grow, &b.shift, &b.raise].into_iter().chain(b.steps.iter()).any(|t| word(t)) || b.changes.iter().any(|c| bodies::mentions(&c.when, name)))
        .map(|b| families::translated(&b.name))
        .collect()
}

fn constants_section(ui: &mut egui::Ui, prj: &Project, k: &str, f: &mut DeviceFamily) {
    section(ui);
    ui.label(RichText::new(tr("Constants")).strong()).on_hover_text(tr("Values the conditions and numbers of the bodies see beside the parameters, one per line: name = number"));
    let f = families::params::own_mut(f);
    let own = f.constants();
    let mut taken: Vec<(String, f32, String)> = Vec::new();
    for b in families::lineage(prj, k).into_iter().skip(1) {
        for (name, v) in &families::params::own(b).constants() {
            if !own.contains_key(name) && !taken.iter().any(|(n, _, _)| n == name) {
                taken.push((name.clone(), *v, families::translated(&b.name)));
            }
        }
    }
    let mut gone = None;
    let mut renamed = None;
    let id = ui.make_persistent_id(("symed_constant_new", k));
    egui::Grid::new("symed_constants_table").striped(true).spacing([10.0, 3.0]).show(ui, |ui| {
        ui.strong(tr("Name"));
        ui.strong(tr("Value"));
        ui.strong(tr("Used in"));
        ui.end_row();
        let used = |ui: &mut egui::Ui, name: &str| {
            let list = used_in(&bodies::layered(prj, k), name);
            let r = if list.is_empty() { ui.weak("–") } else { ui.label(list.len().to_string()) };
            r.on_hover_text(if list.is_empty() { tr("No body uses it yet").to_string() } else { list.join(", ") });
        };
        for (name, v) in &own {
            let mut n = name.clone();
            let r = ui.add(egui::TextEdit::singleline(&mut n).desired_width(120.0));
            if r.lost_focus() && n.trim() != name && !n.trim().is_empty() {
                renamed = Some((name.clone(), n.trim().to_string()));
            }
            let mut x = f64::from(*v);
            if openecraft_ui::fields::number(ui, &mut x, &openecraft_ui::fields::Number { decimals: 3, step: 0.1, ..Default::default() }) {
                f.set_constant(name, x as f32);
            }
            used(ui, name);
            if icons::button(ui, Icon::Close, tr("Remove the constant")).clicked() {
                gone = Some(name.clone());
            }
            ui.end_row();
        }
        for (name, v, from) in &taken {
            ui.horizontal(|ui| {
                chain_mark(ui, from);
                ui.label(name);
            });
            let mut x = f64::from(*v);
            if openecraft_ui::fields::number(ui, &mut x, &openecraft_ui::fields::Number { decimals: 3, step: 0.1, ..Default::default() }) {
                f.set_constant(name, x as f32);
            }
            used(ui, name);
            ui.end_row();
        }
    });
    if let Some(name) = gone {
        f.remove_constant(&name);
    }
    if let Some((from, to)) = renamed {
        if let Some(v) = own.get(&from).filter(|_| f.remove_constant(&from)) {
            f.set_constant(&to, *v);
        }
    }
    ui.horizontal(|ui| {
        let mut name = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
        ui.add(egui::TextEdit::singleline(&mut name).desired_width(120.0).hint_text(tr("Name")));
        let add = ui.add_enabled(!name.trim().is_empty() && !own.contains_key(name.trim()), egui::Button::new(tr("Add constant"))).clicked();
        if add {
            f.set_constant(name.trim(), 0.0);
            name.clear();
        }
        ui.data_mut(|d| d.insert_temp(id, name));
    });
}

/// What the field of the group of a value does with `text` typed (focus on it, just
/// `left`): kept as typed while it has the focus, taken over when it is left (review
/// R41.18: a name typed key by key would move the value to a parameter of each prefix).
/// Answers (text to keep typed, group to take over).
pub fn group_typed(focus: bool, left: bool, text: String) -> (Option<String>, Option<String>) {
    match (focus, left) {
        (_, true) => (None, Some(text.trim().to_string())),
        (true, false) => (Some(text), None),
        _ => (None, None),
    }
}

/// What a family of its own holds instead of taking it over from its base family (concept
/// v2 5, Mock 19), each to be taken back alone.
#[derive(Clone, Debug, PartialEq)]
pub enum Own {
    Option(String),
    Variant(String),
    Default(String),
    Bodies,
    Connection(String),
    Constant(String),
    Mounting,
    Zero,
    ZeroAt(Vec<String>),
    Count,
    Group(String),
    Texts,
    Value(String),
}

/// What family `key` does differently from its base family (Mock 19: "what this family
/// does differently"), in words, each with what takes it back; empty for a family without
/// a base.
pub fn differences(prj: &Project, key: &str) -> Vec<(String, Own)> {
    let Some(f) = families::get(prj, key) else { return Vec::new() };
    if f.parent.is_empty() {
        return Vec::new();
    }
    let base_options = families::options(prj, &f.parent);
    let base_variants = families::variants(prj, &f.parent);
    let base_connections = families::connections_of(prj, &f.parent);
    let list = families::params::own(f);
    let count = list.count();
    let mut out = Vec::new();
    // The values of its choices and its yes / no, in the order of the list.
    let values = list.list.iter().filter(|p| p.role == families::params::Role::Settable).flat_map(|p| match p.kind {
        families::params::Kind::YesNo => p.values.first().map(|_| (false, &p.key, &p.name)).into_iter().collect::<Vec<_>>(),
        families::params::Kind::Choice { .. } if p.key == families::params::TYPE && p.name.is_empty() => p.values.iter().map(|v| (true, &v.key, &v.name)).collect(),
        families::params::Kind::Choice { .. } => p.values.iter().map(|v| (false, &v.key, &v.name)).collect(),
        _ => Vec::new(),
    });
    let (variants, options): (Vec<_>, Vec<_>) = values.partition(|(variant, _, _)| *variant);
    for (_, key, name) in options {
        let name = families::name_of(f, name);
        let text = if base_options.iter().any(|(_, b)| &b.key == key) { tr_fmt!("Value {} changed", name) } else { tr_fmt!("Value {} added", name) };
        out.push((text, Own::Option(key.clone())));
    }
    for (_, key, name) in variants {
        let name = families::name_of(f, name);
        let text = if base_variants.iter().any(|(_, b)| &b.key == key) { tr_fmt!("Variant {} changed", name) } else { tr_fmt!("Variant {} added", name) };
        out.push((text, Own::Variant(key.clone())));
    }
    for (group, value) in &list.defaults() {
        let shown = families::options(prj, key).into_iter().find(|(_, o)| &o.key == value).map_or_else(|| value.clone(), |(of, o)| families::name_of(of, &o.name));
        out.push((tr_fmt!("Default of {}: {}", families::translated(group), shown), Own::Default(group.clone())));
    }
    if count.is_some() {
        let (lo, hi) = families::pieces(prj, key);
        out.push((tr_fmt!("Number of pieces {}–{}", lo, hi), Own::Count));
    }
    if f.bodies.is_some() {
        out.push((tr_fmt!("3D model of its own ({} bodies)", f.bodies.as_ref().map_or(0, Vec::len)), Own::Bodies));
    } else if !f.body_overrides.is_empty() {
        out.push((tr_fmt!("Bodies changed, added or hidden: {}", f.body_overrides.len()), Own::Bodies));
    }
    for c in &f.connections {
        let text = if base_connections.iter().any(|b| b.name == c.name) { tr_fmt!("Connection {} changed", c.name) } else { tr_fmt!("Connection {} added", c.name) };
        out.push((text, Own::Connection(c.name.clone())));
    }
    for (name, v) in &list.constants() {
        out.push((tr_fmt!("Constant {} = {}", name, v), Own::Constant(name.clone())));
    }
    for g in &f.groups {
        out.push((tr_fmt!("Group {} added", g.name), Own::Group(g.key.clone())));
    }
    if !f.mounting.is_empty() {
        out.push((tr("Mounting of its own").to_string(), Own::Mounting));
    }
    if f.zero != [0.0; 3] {
        out.push((tr("Zero point of its own").to_string(), Own::Zero));
    }
    for z in openecraft_core::families::rules::view(prj, key, &families::zero_point(prj, key)).places {
        out.push((tr_fmt!("Zero point with {}", bodies::condition_text(prj, key, &z.when)), Own::ZeroAt(z.when.clone())));
    }
    if !f.texts.is_empty() {
        out.push((tr("Suggested texts of its own").to_string(), Own::Texts));
    }
    for k in f.values.keys() {
        out.push((tr_fmt!("Property {} set", k), Own::Value(k.clone())));
    }
    out
}

/// Family `f` with `own` taken back: what its base family holds applies again.
pub fn take_back(prj: &Project, f: &mut DeviceFamily, own: &Own) {
    match own {
        Own::Option(k) | Own::Variant(k) => families::params::own_mut(f).remove_value(k),
        Own::Default(g) => families::params::own_mut(f).set_default(g, ""),
        Own::Bodies => {
            f.bodies = None;
            f.body_overrides.clear();
        }
        Own::Connection(n) => f.connections.retain(|c| &c.name != n),
        Own::Constant(n) => {
            families::params::own_mut(f).remove_constant(n);
        }
        Own::Mounting => f.mounting.clear(),
        Own::Zero => f.zero = [0.0; 3],
        Own::ZeroAt(w) => families::zero_edited(prj, f, |list| list.retain(|z| &z.when != w)),
        Own::Count => families::params::own_mut(f).remove_count(),
        Own::Group(k) => f.groups.retain(|g| &g.key != k),
        Own::Texts => f.texts.clear(),
        Own::Value(k) => {
            f.values.remove(k);
        }
    }
}

/// What family `k` does differently from its base (concept v2 5, Mock 19) on its page,
/// each taken back in `f` with its arrow.
fn differences_section(ui: &mut egui::Ui, prj: &Project, k: &str, f: &mut DeviceFamily) {
    // What this family does differently from its base (concept v2 5, Mock 19), each
    // taken back with its arrow.
    let own = differences(prj, k);
    if !own.is_empty() {
        section(ui);
        ui.label(RichText::new(tr("What this family does differently from its base")).strong()).on_hover_text(tr("What the family holds itself instead of taking it over from its base family; the arrow takes one back"));
        let mut back: Option<Own> = None;
        for (text, o) in &own {
            ui.horizontal(|ui| {
                ui.label(format!("· {text}"));
                if icons::button(ui, Icon::Undo, tr("Take back: as the base family")).clicked() {
                    back = Some(o.clone());
                }
            });
        }
        if ui.button(tr("Take back everything of its own")).on_hover_text(tr("The family takes over all of its base family again; its own values, bodies and connections are gone (Ctrl+Z takes it back)")).clicked() {
            for (_, o) in &own {
                take_back(prj, f, o);
            }
        }
        if let Some(o) = back {
            take_back(prj, f, &o);
        }
    }
}

/// The overview of the conditions of family `k` on its page (Mock 17).
pub fn conditions_section(ui: &mut egui::Ui, prj: &Project, k: &str) {
    program_section(ui, prj, k);
    // The overview of the conditions (Mock 17): each body with each value at a glance.
    let look = families::variants(prj, k).first().map(|(_, v)| v.key.clone()).unwrap_or_default();
    let (columns, rows) = bodies::conditions_table(prj, k, &look);
    if !rows.is_empty() && columns.len() > 1 {
        section(ui);
        egui::CollapsingHeader::new(RichText::new(tr("Overview of the conditions")).strong()).id_salt("symed_conditions_table").show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(tr("Rows: the bodies of the 3D model; columns: the base form and each value alone. ✔ there, – not there, green: changed by the value, with what it changes.")).weak().small()).wrap());
            egui::ScrollArea::horizontal().id_salt("symed_conditions_scroll").show(ui, |ui| {
                egui::Grid::new("symed_conditions_grid").striped(true).spacing([10.0, 3.0]).show(ui, |ui| {
                    ui.strong(tr("Body"));
                    for c in &columns {
                        ui.strong(c);
                    }
                    ui.end_row();
                    for (name, cells) in &rows {
                        ui.label(name);
                        for c in cells {
                            match c {
                                bodies::Cell::Seen => ui.label("✔"),
                                bodies::Cell::Changed(what) => ui.colored_label(marks::ink(marks::CHANGED), if what.is_empty() { "✔".to_string() } else { format!("✔ {what}") }),
                                bodies::Cell::Hidden => ui.weak("–"),
                            };
                        }
                        ui.end_row();
                    }
                });
            });
        });
    }
}

/// The conditions and rules of family `k` as program text (reviews R48 M11 and B, Mock
/// x05): everything with a condition in the 3D model, both drawings and the connections,
/// under the name of what it is on; a filter by any text; the hints of a rule beneath it.
pub fn program_section(ui: &mut egui::Ui, prj: &Project, k: &str) {
    let lines = families::rules::program(prj, k);
    if lines.is_empty() {
        return;
    }
    section(ui);
    egui::CollapsingHeader::new(RichText::new(tr("Conditions and rules as text")).strong()).id_salt("symed_program").default_open(true).show(ui, |ui| {
        ui.add(egui::Label::new(RichText::new(tr("Everything that is not always there or always alike: from the layers and values of Advanced (grey) and the rules of Expert (with their hints)")).weak().small()).wrap());
        let id = egui::Id::unique("symed_program_filter");
        let mut filter: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(tr("Filter"));
            ui.add(egui::TextEdit::singleline(&mut filter).desired_width(220.0).hint_text(tr("name, value or setting")));
        });
        ui.data_mut(|d| d.insert_temp(id, filter.clone()));
        let f = filter.trim().to_lowercase();
        let mut last = String::new();
        for l in lines.iter().filter(|l| f.is_empty() || l.heading.to_lowercase().contains(&f) || l.text.to_lowercase().contains(&f)) {
            if l.heading != last {
                ui.add_space(2.0);
                ui.label(RichText::new(&l.heading).monospace().strong());
                last.clone_from(&l.heading);
            }
            let text = RichText::new(format!("    {}", l.text)).monospace();
            ui.label(if l.rule { text } else { text.weak() });
            for h in &l.hints {
                ui.label(RichText::new(format!("      {h}")).small().color(ui.visuals().warn_fg_color));
            }
        }
    });
}

/// The products of family `f`: the order number pattern, what each variant is in the
/// parts list, and the parts made for combinations of a variant with options.
/// The main page of family `k`: its name, base family, suggested texts, presets, values
/// and products (order numbers, product series, overview); `project` is the open project
/// (for where the family comes from).
#[allow(clippy::too_many_arguments)]
pub fn family_page(ui: &mut egui::Ui, prj: &Project, project: &Project, k: &str, (vs, os): (&[Member], &[Member]), expert: bool, edits: &mut Vec<Edit>) -> bool {
    let mut help = false;
    let Some(f) = families::get(prj, k) else { return false };
    let before = families::editable(f);
    let mut f = before.clone();
    egui::ScrollArea::vertical().id_salt("symed_family_page").auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.heading(families::title(families::get(prj, k).unwrap_or(&f)));
            // Concept v2 0.9: a "?" on every pane, the overview too.
            help = icons::button(ui, Icon::Help, &tr_fmt!("Help: {}", tr(HelpTopic::Overview.title()))).clicked();
        });
        ui.weak(families::library::origin(prj, project, k).describe());
        section(ui);
        ui.label(RichText::new(tr("Device family")).strong()).on_hover_text(tr("What holds for every variant and option of the family: its name, base family and suggested texts"));
        egui::Grid::new("symed_family").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label(tr("Key"));
            ui.label(&f.key);
            ui.end_row();
            ui.label(tr("Name"));
            ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(320.0));
            ui.end_row();
            ui.label(tr("Base family")).on_hover_text(tr("The family this one builds on: its variants, options, presets, drawings and values are this one's too, unless this one has its own of the same key"));
            // Any family but this one and those built on it.
            let shown = if f.parent.is_empty() { tr("None").to_string() } else { families::get(prj, &f.parent).map_or_else(|| f.parent.clone(), families::title) };
            egui::ComboBox::from_id_salt("symed_family_base").selected_text(shown).width(320.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut f.parent, String::new(), tr("None"));
                for b in families::tree_order(&families::all(prj)) {
                    if b.key == k || families::lineage(prj, &b.key).iter().any(|x| x.key == k) {
                        continue;
                    }
                    let what = if families::placeable(prj, &b.key) { families::title(b) } else { tr_fmt!("{} (base family)", families::title(b)) };
                    ui.selectable_value(&mut f.parent, b.key.clone(), what);
                }
            });
            ui.end_row();
            ui.label(tr("Suggested texts")).on_hover_text(tr("Texts offered at the symbol, one per line"));
            let mut texts = f.texts.join("\n");
            if ui.add(egui::TextEdit::multiline(&mut texts).desired_width(320.0).desired_rows(3)).changed() {
                f.texts = texts.lines().map(str::to_string).collect();
            }
            ui.end_row();
            // What the devices are mounted on (R33.16): the height above the floor of a
            // wall device, the reference shown with the 3D model.
            ui.label(tr("Mounting")).on_hover_text(tr("What the devices of the family are mounted on: a wall, the ceiling, the floor, the ground outdoors, a mounting rail or the mounting plate of an enclosure"));
            // Several where a device may be mounted on either (review R39.21): ticked in the
            // menu, the first the one it is drawn on.
            let inherited = if f.parent.is_empty() { Vec::new() } else { families::mountings_of(prj, &f.parent) };
            let mut own = families::mountings(&f.mounting);
            let names = |l: &[families::Mounting]| l.iter().map(|m| tr(m.title()).to_string()).collect::<Vec<_>>().join(", ");
            let shown = match (own.is_empty(), inherited.is_empty()) {
                (false, _) => names(&own),
                (true, false) => tr_fmt!("As the base family ({})", names(&inherited)),
                (true, true) => tr("Not set").to_string(),
            };
            egui::ComboBox::from_id_salt("symed_family_mounting").selected_text(shown).width(320.0).show_ui(ui, |ui| {
                let none = if inherited.is_empty() { tr("Not set") } else { tr("As the base family") };
                if ui.selectable_label(own.is_empty(), none).clicked() {
                    own.clear();
                }
                for m in families::Mounting::ALL {
                    let mut on = own.contains(&m);
                    if ui.checkbox(&mut on, tr(m.title())).changed() {
                        if on {
                            own.push(m);
                        } else {
                            own.retain(|x| *x != m);
                        }
                    }
                }
            });
            if families::mountings(&f.mounting) != own {
                f.mounting = families::mounting_text(&own);
            }
            ui.end_row();
        });
        if families::params::own(&f).count().is_some() {
            ui.weak(tr("The number (smallest, largest, default and the offset of each further piece) is set in the pane Parameters at the right."));
        }
        // The tables of the overview (reviews R39.11, R39.1, R44.10): constants, device
        // connections, then what differs from the base and the conditions.
        constants_section(ui, prj, k, &mut f);
        connections_section(ui, prj, k, &mut f, expert);
        differences_section(ui, prj, k, &mut f);
        // Expert has one overview of the rules, a window of its own (review R49, Mock R48-5).
        if !expert {
            conditions_section(ui, prj, k);
        }
        // The families built on this one (R33.9): opened from here as from the library.
        let below: Vec<&DeviceFamily> = families::tree_order(&families::all(prj)).into_iter().filter(|x| x.key != k && families::lineage(prj, &x.key).iter().any(|y| y.key == k)).collect();
        if !below.is_empty() {
            section(ui);
            ui.label(RichText::new(tr("Families built on it")).strong()).on_hover_text(tr("A click opens the family"));
            for b in below {
                let depth = families::lineage(prj, &b.key).iter().position(|y| y.key == k).unwrap_or(1);
                ui.horizontal(|ui| {
                    ui.add_space(14.0 * depth.saturating_sub(1) as f32);
                    ui.label("›");
                    if ui.link(families::title(b)).clicked() {
                        edits.push(Edit::Open(Doc::Family(b.key.clone())));
                    }
                    if !families::placeable(prj, &b.key) {
                        ui.weak(tr("(base family)"));
                    }
                });
            }
        }
        if !families::placeable(prj, k) {
            ui.weak(tr("A base family: it has no variants of its own and is not placed; the families built on it take over what it holds."));
        }
        // The settings of both drawings (R37.13: no more in the properties of a layer).
        section(ui);
        ui.label(RichText::new(tr("Symbols")).strong()).on_hover_text(tr("The settings of the installation plan symbol and of the schematic symbol of the family"));
        for view in View::drawings() {
            let (Some(which), Some((mut u, _))) = (view.drawing(), drawing(prj, &Doc::Family(k.to_string()), view)) else { continue };
            let before = u.clone();
            ui.push_id(("symed_family_symbol", view.title()), |ui| {
                ui.collapsing(tr(view.title()), |ui| {
                    if view == View::Plan {
                        plan_zero_point(ui, &mut u);
                    }
                    symbol_properties(ui, prj, &mut u);
                    for msg in symlib::problems(&u) {
                        ui.colored_label(crate::style::lock(), format!("⚠ {msg}"));
                    }
                });
            });
            if u != before {
                edits.push(Edit::Drawing(which, Box::new(u)));
            }
        }
        section(ui);
        presets_section(ui, prj, &mut f, k, vs, os);
        section(ui);
        let above = if f.parent.is_empty() { Default::default() } else { families::values(prj, &f.parent, "", &[]) };
        values_section(ui, prj, &mut f.values, &above, (k, "family"));
        section(ui);
        products_section(ui, prj, &mut f, k, vs, os);
        section(ui);
        // A built-in family cannot be deleted: it is part of the program. The project's
        // own version of it goes back to it.
        let builtin = families::get(prj, k).is_some_and(|x| x.builtin);
        if families::overrides_builtin(prj, k) {
            if ui.button(tr("Reset to built-in")).on_hover_text(tr("A built-in family is part of the program and cannot be deleted: your changes go and it is as built in again")).clicked() {
                edits.push(Edit::Delete);
            }
        } else if builtin {
            ui.add_enabled(false, egui::Button::new(tr("Delete device family"))).on_disabled_hover_text(tr("A built-in family is part of the program and cannot be deleted. Changed, it can be reset; make a new family or base family (New) for your own."));
        } else if ui.button(tr("Delete device family")).clicked() {
            edits.push(Edit::Delete);
        }
    });
    if f != before {
        edits.push(Edit::Family(Box::new(f)));
    }
    help
}

/// The presets of family `f` (key `key`): named combinations of a variant and options,
/// offered in the Insert center under the family; those of base families shown grey.
/// The zero point of a plan symbol (review R40.1): the point on the wall; the connection
/// point is where the lines of the installation plan end. An older drawing, which stands
/// 4 mm from the wall, is moved onto it; the zero point is moved by a distance.
pub fn plan_zero_point(ui: &mut egui::Ui, u: &mut UserSymbol) {
    ui.label(tr("Zero point: the point on the wall; connection point: where the lines of the plan end")).on_hover_text(tr("The symbol lies on the wall at its zero point, its top towards the wall; the dashed lines of the installation plan end at its first connection point"));
    if !u.wall_origin {
        ui.horizontal_wrapped(|ui| {
            ui.weak(tr("Older drawing: it stands 4 mm from the wall."));
            if ui.button(tr("Zero point on the wall")).on_hover_text(tr("Moves the drawing so that its zero point is the point on the wall; it is drawn where it was")).clicked() {
                symlib::origin_to_wall(u);
            }
        });
        return;
    }
    let id = ui.scope_id().with("symed_plan_zero");
    let mut by: [f32; 2] = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Move zero point by"));
        for (v, axis) in by.iter_mut().zip(["x", "y"]) {
            ui.label(axis);
            let mut n = f64::from(*v);
            if openecraft_ui::fields::number(ui, &mut n, &openecraft_ui::fields::Number { decimals: 2, step: 0.5, ..Default::default() }) {
                *v = n as f32;
            }
        }
        if ui.add_enabled(by != [0.0, 0.0], egui::Button::new(tr("Move"))).on_hover_text(tr("The drawing and its connection points move against it, so that the zero point lies there; then it is the point on the wall")).clicked() {
            symlib::move_origin(u, p(by[0], by[1]));
            by = [0.0, 0.0];
        }
    });
    ui.data_mut(|d| d.insert_temp(id, by));
}

pub fn presets_section(ui: &mut egui::Ui, prj: &Project, f: &mut DeviceFamily, key: &str, vs: &[Member], os: &[Member]) {
    ui.label(RichText::new(tr("Presets")).strong()).on_hover_text(tr("Named combinations of a variant and options (an outdoor socket outlet: surface-mounted, hinged lid, IP55); the Insert center offers each under the family"));
    for (of, p) in families::presets(prj, key).into_iter().filter(|(of, _)| of.key != key) {
        let names: Vec<String> = p.options.iter().map(|o| os.iter().find(|x| &x.key == o).map_or(o.clone(), |x| x.name.clone())).collect();
        ui.weak(format!("{} ({}): {}", families::name_of(of, &p.name), families::title(of), names.join(", ")));
    }
    let mut f = families::params::FormMut::new(f);
    let mut drop = None;
    for (n, p) in f.presets.iter_mut().enumerate() {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(220.0));
                let shown = if p.variant.is_empty() { tr("Any variant").to_string() } else { vs.iter().find(|v| v.key == p.variant).map_or(p.variant.clone(), |v| v.name.clone()) };
                egui::ComboBox::from_id_salt(("symed_preset_variant", n)).selected_text(shown).width(120.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut p.variant, String::new(), tr("Any variant")).on_hover_text(tr("The variant chosen stays; only the options are set"));
                    for v in vs {
                        ui.selectable_value(&mut p.variant, v.key.clone(), &v.name);
                    }
                });
                if icons::button(ui, Icon::Delete, tr("Remove the preset")).clicked() {
                    drop = Some(n);
                }
            });
            ui.horizontal_wrapped(|ui| {
                for o in os {
                    let mut on = p.options.contains(&o.key);
                    if ui.checkbox(&mut on, &o.name).changed() {
                        p.options.retain(|x| *x != o.key);
                        if on {
                            p.options.push(o.key.clone());
                        }
                    }
                }
            });
        });
    }
    if let Some(n) = drop {
        f.presets.remove(n);
    }
    if icons::text_button(ui, Icon::Plus, tr("Preset")).clicked() {
        let n = (1..).find(|n| !f.presets.iter().any(|p| p.key == format!("preset{n}"))).unwrap_or(1);
        f.presets.push(openecraft_core::model::families::Preset { key: format!("preset{n}"), name: tr_fmt!("Preset {}", n), ..Default::default() });
    }
}

pub fn products_section(ui: &mut egui::Ui, prj: &Project, f: &mut DeviceFamily, key: &str, vs: &[Member], os: &[Member]) {
    ui.label(RichText::new(tr("Products")).strong()).on_hover_text(tr("What a device of the family is in the parts list: a part made for its combination, else one named by the order number pattern, else the part of its variant with the accessories of its options (generic)"));
    let mut f = families::params::FormMut::new(f);
    egui::Grid::new("symed_products").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Order number pattern"));
        ui.add(egui::TextEdit::singleline(&mut f.family().pattern).hint_text(PATTERN_EXAMPLE).desired_width(220.0))
            .on_hover_text(tr("Text with places: {variant} the key of the variant, {variant:1=03,2=10} a text per variant, {usb?=U} a text when option usb is chosen, {usb?=U|N} and another one when not"));
        ui.end_row();
        for v in vs {
            ui.label(&v.name);
            match families::resolve(prj, key, &v.key, &[]) {
                Ok(r) => {
                    let generic = r.number.as_ref().is_none_or(|n| *n != r.part);
                    let text = match &r.number {
                        Some(n) if generic => tr_fmt!("{} (generic; {} has no part yet)", r.part, n),
                        _ if generic => tr_fmt!("{} (generic)", r.part),
                        _ => r.part.clone(),
                    };
                    ui.label(text);
                }
                Err(e) => {
                    ui.colored_label(crate::style::lock(), e);
                }
            }
            ui.end_row();
        }
    });
    ui.label(tr("Parts of combinations")).on_hover_text(tr("A variant with options that is a part of its own (a socket outlet with a USB charger built in); goes before the pattern"));
    let mut drop = None;
    for (n, c) in f.combinations.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt(("symed_combo_variant", n)).selected_text(vs.iter().find(|v| v.key == c.variant).map_or(c.variant.clone(), |v| v.name.clone())).width(90.0).show_ui(ui, |ui| {
                for v in vs {
                    ui.selectable_value(&mut c.variant, v.key.clone(), &v.name);
                }
            });
            for o in os {
                let mut on = c.options.contains(&o.key);
                if ui.checkbox(&mut on, &o.name).changed() {
                    c.options.retain(|x| *x != o.key);
                    if on {
                        c.options.push(o.key.clone());
                    }
                }
            }
            ui.add(egui::TextEdit::singleline(&mut c.part).hint_text(tr("Part number")).desired_width(130.0));
            if icons::button(ui, Icon::Delete, tr("Remove the combination")).clicked() {
                drop = Some(n);
            }
        });
    }
    if let Some(n) = drop {
        f.combinations.remove(n);
    }
    if icons::text_button(ui, Icon::Plus, tr("Part for a combination")).clicked() {
        f.combinations.push(openecraft_core::model::families::Combination { variant: vs.first().map(|v| v.key.clone()).unwrap_or_default(), ..Default::default() });
    }
    // Product series: a manufacturer's range with its own order number pattern; the
    // project chooses one (property database, Device families).
    ui.add_space(6.0);
    ui.label(RichText::new(tr("Product series")).strong()).on_hover_text(tr("Ranges of manufacturers, each with the order number pattern of its products; a project chooses one for the family and its devices get those parts"));
    let mut drop = None;
    // Each series in a block of its own, so that the fields have the width of the panel
    // (names and patterns are long).
    for (n, s) in f.family().series.iter_mut().enumerate() {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            // The fields take what the widest label leaves of the panel.
            let label = [tr("Name"), tr("Manufacturer"), tr("Order number pattern")].iter().map(|t| ui.painter().layout_no_wrap(t.to_string(), egui::TextStyle::Body.resolve(ui.style()), egui::Color32::WHITE).size().x).fold(0.0, f32::max);
            let w = ui.available_width();
            egui::Grid::new(("symed_series", n)).num_columns(2).spacing([6.0, 4.0]).show(ui, |ui| {
                let field = (w - label - 12.0).max(160.0);
                ui.weak(tr("Name"));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(field - 30.0));
                    if icons::button(ui, Icon::Delete, tr("Remove the product series")).clicked() {
                        drop = Some(n);
                    }
                });
                ui.end_row();
                ui.weak(tr("Manufacturer"));
                ui.add(egui::TextEdit::singleline(&mut s.manufacturer).desired_width(field));
                ui.end_row();
                ui.weak(tr("Order number pattern"));
                ui.add(egui::TextEdit::singleline(&mut s.pattern).hint_text(PATTERN_EXAMPLE).desired_width(field));
                ui.end_row();
            });
        });
    }
    if let Some(n) = drop {
        f.family().series.remove(n);
    }
    if icons::text_button(ui, Icon::Plus, tr("Product series")).clicked() {
        let n = (1..).find(|n| !f.family().series.iter().any(|s| s.key == format!("series{n}"))).unwrap_or(1);
        f.family().series.push(openecraft_core::model::families::ProductSeries { key: format!("series{n}"), name: tr_fmt!("Series {}", n), ..Default::default() });
    }
    // What is made and what is missing: every variant alone and with each option.
    let rows = families::products(prj, key);
    let names: Vec<String> = families::series_names(prj, key).into_iter().map(|(_, n)| n).collect();
    if !rows.is_empty() {
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Product overview")).strong()).on_hover_text(tr("Every variant alone and with each option that fits it: the generic part and the order number in each series; red: no part has that number yet"));
        egui::ScrollArea::horizontal().id_salt("symed_products_overview").show(ui, |ui| {
            egui::Grid::new("symed_products_table").striped(true).num_columns(2 + names.len()).spacing([10.0, 3.0]).show(ui, |ui| {
                ui.weak(tr("Variant"));
                ui.weak(tr("Generic"));
                for n in &names {
                    ui.weak(n);
                }
                ui.end_row();
                for r in &rows {
                    let v = vs.iter().find(|v| v.key == r.variant).map_or(r.variant.clone(), |v| v.name.clone());
                    // The options every device has are not named in every line.
                    let o: Vec<String> = r.options.iter().map(|k| os.iter().find(|o| &o.key == k).map_or(k.clone(), |o| o.name.clone())).collect();
                    ui.label(if o.is_empty() { v } else { format!("{v} + {}", o.join(", ")) });
                    ui.label(RichText::new(&r.generic).monospace());
                    for (number, made) in &r.series {
                        let t = RichText::new(number).monospace();
                        if *made {
                            ui.label(t).on_hover_text(tr("A part with this number exists"));
                        } else {
                            ui.label(t.color(crate::style::lock())).on_hover_text(tr("No part has this number yet: the device keeps the generic part"));
                        }
                    }
                    ui.end_row();
                }
            });
        });
    }
}

/// A group of the editor's ribbon: its buttons side by side, its title below, a line
/// after it – as the groups of the main window's ribbon.
/// The start page of the editor (R31.12): every family as a tree of the families it
/// builds on, the symbols without a family below; opened by a click, made, copied or
/// deleted by the buttons of a row.
pub fn library_page(ui: &mut egui::Ui, prj: &Project, project: &Project, se: &mut SymbolEditor, edits: &mut Vec<Edit>) {
    ui.label(RichText::new(tr("Library")).strong());
    ui.horizontal(|ui| {
        if icons::text_button(ui, Icon::Plus, tr("Device family")).clicked() {
            se.new_entry = Some(NewEntry::new(se.level));
        }
        if ui.button(tr("Base family")).clicked() {
            edits.push(Edit::NewBaseFamily);
        }
        if ui.button(tr("Symbol")).clicked() {
            edits.push(Edit::NewSymbol);
        }
        // A symbol from a built-in one or from a picture (were in the ribbon, R32.2).
        ui.menu_button(tr("Copy built-in…"), |ui| {
            egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                for cat in symbols::Category::ALL {
                    ui.menu_button(cat.title(), |ui| {
                        for def in symbols::library().iter().filter(|d| d.category == cat) {
                            if ui.button(tr(def.name)).clicked() {
                                edits.push(Edit::CopyBuiltin(def.key));
                                ui.close();
                            }
                        }
                    });
                }
            });
        });
        if icons::text_button(ui, Icon::Image, tr("From image…")).on_hover_text(tr("New symbol showing a picture (PNG, JPEG) or an SVG drawing, named after the file; its connection points are added afterwards")).clicked() {
            se.pick_image = true;
        }
    });
    ui.separator();
    let mut open = None;
    egui::ScrollArea::vertical().id_salt("symed_library").auto_shrink([false, false]).show(ui, |ui| {
        for f in families::tree_order(&families::all(prj)) {
            let depth = families::lineage(prj, &f.key).len().saturating_sub(1);
            ui.horizontal(|ui| {
                ui.add_space(18.0 * depth as f32);
                // Its 3D model as a device of it is made (R34.17: type E and F differ by the
                // earth pin and the clips, which the drawings do not show).
                let first = families::initial(prj, &f.key);
                let mesh = family_mesh(prj, &Doc::Family(f.key.clone()), (first.variant(), &first.options()), None);
                if mesh.is_some() && model_cell(ui, prj, &f.key, mesh.as_ref(), false).clicked() {
                    open = Some((Doc::Family(f.key.clone()), None));
                }
                let origin = families::library::origin(prj, project, &f.key);
                if ui.selectable_label(false, format!("{}  ({})", families::title(f), origin.short())).on_hover_text(origin.describe()).clicked() {
                    open = Some((Doc::Family(f.key.clone()), None));
                }
                if ui.small_button(tr("Duplicate")).on_hover_text(tr("A new family with the variants, options, drawings and values of this one, to change")).clicked() {
                    open = Some((Doc::Family(f.key.clone()), Some(Edit::NewFamilyFrom(false))));
                }
                if ui.small_button(tr("Build on it")).on_hover_text(tr("A new family that inherits the variants, options and drawings of this one and adds its own")).clicked() {
                    open = Some((Doc::Family(f.key.clone()), Some(Edit::NewFamilyFrom(true))));
                }
                if !f.builtin && ui.small_button(tr("Delete")).clicked() {
                    open = Some((Doc::Family(f.key.clone()), Some(Edit::Delete)));
                }
                // A changed built-in family goes back to the built-in one.
                if families::overrides_builtin(prj, &f.key) && ui.small_button(tr("Reset to built-in")).clicked() {
                    open = Some((Doc::Family(f.key.clone()), Some(Edit::Delete)));
                }
            });
        }
        let own: Vec<&UserSymbol> = prj.symbols.iter().filter(|u| !drawings::is_drawing(&u.key)).collect();
        if !own.is_empty() {
            ui.separator();
            ui.label(RichText::new(tr("Symbols")).weak());
        }
        for u in own {
            ui.horizontal(|ui| {
                if ui.selectable_label(false, &u.name).clicked() {
                    open = Some((Doc::Symbol(u.key.clone()), None));
                }
                if ui.small_button(tr("Duplicate")).clicked() {
                    open = Some((Doc::Symbol(u.key.clone()), Some(Edit::Duplicate)));
                }
                if ui.small_button(tr("Delete")).clicked() {
                    open = Some((Doc::Symbol(u.key.clone()), Some(Edit::Delete)));
                }
            });
        }
    });
    if let Some((doc, edit)) = open {
        se.row = if matches!(doc, Doc::Family(_)) { Row::Family } else { Row::Base };
        se.doc = doc;
        se.look.clear();
        se.shown.clear();
        se.drawn.first = None;
        edits.extend(edit);
    }
}

pub fn ribbon_group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let group = ui.vertical(|ui| {
        let row = ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0);
            add(ui);
        });
        super::super::ribbon_ui::group_title(ui, title, row.response.rect.width());
    });
    // A line as high as the group (a separator would take the whole height there is).
    let h = group.response.rect.height();
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, h), Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range(), ui.visuals().widgets.noninteractive.bg_stroke);
}

/// The title of a tool without the sign before it ("⬉ Select": "Select").
pub fn tool_title(label: &'static str) -> String {
    let t = tr(label);
    match t.split_once(' ') {
        Some((sign, rest)) if sign.chars().count() == 1 => rest.to_string(),
        _ => t.to_string(),
    }
}

/// A clear break between the parts of the properties window: a strong line.
pub fn section(ui: &mut egui::Ui) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, ui.visuals().widgets.noninteractive.fg_stroke.color.gamma_multiply(0.5));
    ui.add_space(6.0);
}

/// A light break inside one part (between the drawings of *Inherits from*): a thin
/// dashed line, set in from the left.
pub fn subsection(ui: &mut egui::Ui) {
    ui.add_space(2.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    let stroke = Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color);
    let y = rect.center().y;
    ui.painter().extend(egui::Shape::dashed_line(&[egui::pos2(rect.left() + 12.0, y), egui::pos2(rect.right(), y)], stroke, 4.0, 3.0));
    ui.add_space(2.0);
}

/// Checkboxes of the variants layer `layers[i]` is drawn over; gives the new list when
/// one was ticked or cleared.
pub fn inherit_boxes(ui: &mut egui::Ui, layers: &[SymbolLayer], i: usize, name: &dyn Fn(&SymbolLayer) -> String) -> Option<Vec<String>> {
    let now = lay::bases(&layers[i]);
    let mut out = None;
    ui.vertical(|ui| {
        // Only the variants under it (before it in the list).
        for l in layers[..i].iter().filter(|l| l.role == LayerRole::Variant) {
            let mut on = now.contains(&l.key);
            if ui.checkbox(&mut on, name(l)).changed() {
                let mut next: Vec<String> = now.iter().filter(|k| **k != l.key).cloned().collect();
                if on {
                    next.push(l.key.clone());
                }
                out = Some(next);
            }
        }
        if now.is_empty() {
            ui.weak(tr("only the common graphics"));
        }
    });
    out
}

/// Applies an edit of the editor to the project.
pub fn apply(prj: &mut Project, se: &mut SymbolEditor, e: Edit) -> Result<(), String> {
    match (&se.doc.clone(), e) {
        (_, Edit::NewFamily) => {
            let key = (1..).map(|n| format!("user.family{n}")).find(|k| families::get(prj, k).is_none()).unwrap_or_default();
            let name = tr("New device family").to_string();
            families::define(prj, DeviceFamily { key: key.clone(), name, level: se.level.key().into(), old: OldForm { variants: vec![Variant { key: "1".into(), name: tr_fmt!("Variant {}", 1), ..Default::default() }], ..Default::default() }, ..Default::default() })?;
            se.doc = Doc::Family(key);
            // Review R48 M8: it opens on its base form; its one variant is no parameter.
            se.row = Row::Base;
            se.props = true;
        }
        (_, Edit::NewNamedFamily(NewEntry { name, base, drawings: made, .. })) => {
            if base.is_empty() {
                apply(prj, se, Edit::NewFamily)?;
            } else {
                let key = families::new_from(prj, &base, true)?;
                se.doc = Doc::Family(key);
                se.row = Row::Base;
                se.props = true;
            }
            if let (Doc::Family(k), false) = (&se.doc, name.trim().is_empty()) {
                drawings::own(prj, k)?.name = name.trim().to_string();
            }
            if let Doc::Family(k) = se.doc.clone() {
                drawings::own(prj, &k)?.level = se.level.key().into();
                // B18.3: what is not ticked is no drawing of the family (none of its base either).
                for view in View::ALL.into_iter().map(|r| r.0).zip(made).filter(|(_, made)| !made).map(|(v, _)| v) {
                    match view.drawing() {
                        Some(d) => drawings::leave_out(prj, &k, d)?,
                        None => drawings::leave_out_model(prj, &k)?,
                    }
                }
            }
        }
        (_, Edit::NewBaseFamily) => {
            let key = (1..).map(|n| format!("user.base{n}")).find(|k| families::get(prj, k).is_none()).unwrap_or_default();
            families::define(prj, DeviceFamily { key: key.clone(), name: tr("New base family").to_string(), ..Default::default() })?;
            se.doc = Doc::Family(key);
            se.row = Row::Family;
        }
        (Doc::Family(k), Edit::Level(l)) => {
            if families::get(prj, k).is_some_and(|f| !f.builtin) {
                // S10: everything is stored with rules at every level (Advanced shows them as
                // layers): the level is all that changes.
                drawings::own(prj, k)?.level = l.key().into();
            }
            se.level = l;
        }
        (_, Edit::Level(l)) => se.level = l,
        (Doc::Family(k), Edit::NewFamilyFrom(child)) => {
            let key = families::new_from(prj, k, child)?;
            se.doc = Doc::Family(key);
            se.row = Row::Base;
            se.props = true;
        }
        (_, Edit::NewFamilyFrom(_)) => {}
        (_, Edit::NewSymbol) => {
            let mut u = UserSymbol::default();
            u.key = symlib::new_key(&prj.symbols, &u.name);
            u.prims.push(Prim::Poly { pts: vec![p(-4.0, -4.0), p(4.0, -4.0), p(4.0, 4.0), p(-4.0, 4.0)], closed: true, fill: false });
            u.pins = vec![UserPin { pos: p(0.0, -8.0), label: "1".into(), internal: false }, UserPin { pos: p(0.0, 8.0), label: "2".into(), internal: false }];
            u.prims.push(Prim::Line { a: p(0.0, -8.0), b: p(0.0, -4.0), dashed: false });
            u.prims.push(Prim::Line { a: p(0.0, 4.0), b: p(0.0, 8.0), dashed: false });
            se.doc = Doc::Symbol(u.key.clone());
            se.row = Row::Base;
            prj.symbols.push(u);
        }
        (_, Edit::CopyBuiltin(key)) => {
            if let Some(def) = symbols::library().iter().find(|d| d.key == key) {
                let mut u = symlib::from_def(def, &prj.symbols);
                if u.class.is_empty() {
                    u.class = openecraft_core::letter_codes::class_of_symbol(def).unwrap_or_default().to_string();
                }
                se.doc = Doc::Symbol(u.key.clone());
                se.row = Row::Base;
                prj.symbols.push(u);
            }
        }
        (_, Edit::Open(doc)) => {
            se.row = if matches!(doc, Doc::Family(_)) { Row::Family } else { Row::Base };
            se.doc = doc;
            se.drawn.first = None;
            se.set_bodies(Vec::new());
            se.connection = None;
        }
        (Doc::Family(k), e) => apply_family(prj, se, k, e)?,
        (Doc::Symbol(k), e) => apply_symbol(prj, se, k, e)?,
        (Doc::None, _) => {}
    }
    Ok(())
}

pub fn apply_family(prj: &mut Project, se: &mut SymbolEditor, k: &str, e: Edit) -> Result<(), String> {
    // A group belongs to the 3D model or to the drawing it was made in (decision 18.12.2026,
    // `openecraft_parts::stack`): nothing is shared any more.
    let kept = drawings_as_views(prj, k);
    let done = apply_family_edit(prj, se, k, e);
    drawings_written_back(prj, k, &kept);
    done
}

/// The drawings family `k` draws with put in the project as the editor shows them (S10:
/// below Expert a view of their rules, `rules::view`), so that every edit works on what is
/// shown; gives them as they were stored, for [`drawings_written_back`].
fn drawings_as_views(prj: &mut Project, k: &str) -> Vec<UserSymbol> {
    if !bodies::shows_layers(prj, k) {
        return Vec::new();
    }
    let mut kept = Vec::new();
    for which in Drawing::ALL {
        let sym = drawings::drawing_of(prj, k, which);
        let Some(u) = drawings::stored(prj, &sym).cloned() else { continue };
        let view = openecraft_core::families::rules::view(prj, k, &u);
        if let Some(x) = prj.symbols.iter_mut().find(|x| x.key == sym) {
            *x = view;
        }
        kept.push(u);
    }
    kept
}

/// The one place the drawings of family `k` are written back after an edit made on their
/// views ([`drawings_as_views`]): each as it was stored while its view is not changed, else
/// with its layers of values made rules (`rules::stored`); a drawing made the family's own
/// by the edit too.
fn drawings_written_back(prj: &mut Project, k: &str, kept: &[UserSymbol]) {
    if kept.is_empty() && !bodies::shows_layers(prj, k) {
        return;
    }
    let mut keys: Vec<String> = kept.iter().map(|u| u.key.clone()).collect();
    keys.extend(Drawing::ALL.iter().map(|w| drawings::own_drawing(prj, k, *w)).filter(|s| !s.is_empty()));
    keys.dedup();
    for sym in keys {
        let Some(now) = drawings::stored(prj, &sym).cloned() else { continue };
        let u = openecraft_core::families::rules::stored(prj, k, &now, kept.iter().find(|u| u.key == sym));
        if let Some(x) = prj.symbols.iter_mut().find(|x| x.key == sym) {
            *x = u;
        }
    }
}

#[allow(clippy::too_many_lines)]
fn apply_family_edit(prj: &mut Project, se: &mut SymbolEditor, k: &str, e: Edit) -> Result<(), String> {
    match e {
        Edit::AddVariant => {
            let n = families::variants(prj, k).len() + 1;
            let v = drawings::add_variant(prj, k, &tr_fmt!("Variant {}", n))?;
            se.row = Row::Variant(v.clone());
            se.look = v;
        }
        Edit::AddOption => {
            let n = families::options(prj, k).len() + 1;
            let o = drawings::add_option(prj, k, &tr_fmt!("Option {}", n))?;
            se.row = Row::Option(o);
        }
        Edit::Remove(Row::Variant(v)) => {
            drawings::remove_variant(prj, k, &v)?;
            se.row = Row::Base;
        }
        Edit::Remove(Row::Option(o)) => {
            drawings::remove_option(prj, k, &o)?;
            se.row = Row::Base;
        }
        Edit::Move(v, down) => drawings::move_variant(prj, k, &v, down)?,
        Edit::MoveOption(o, up) => keep_bottom_default(prj, k, &o, |prj| drawings::move_option(prj, k, &o, up))?,
        Edit::MoveTo(v, to) => drawings::move_variant_to(prj, k, &v, to)?,
        Edit::MoveOptionTo(o, to) => keep_bottom_default(prj, k, &o, |prj| drawings::move_option_to(prj, k, &o, to))?,
        Edit::MoveParameter(o, up) => drawings::move_parameter(prj, k, &o, up)?,
        Edit::MoveParameterTo(o, target) => drawings::move_parameter_to(prj, k, &o, &target)?,
        Edit::Rename(Row::Variant(old), new) => {
            drawings::rename_variant(prj, k, &old, &new)?;
            if se.look == old {
                se.look.clone_from(&new);
            }
            se.row = Row::Variant(new);
            se.key_buf = None;
        }
        Edit::Rename(Row::Option(old), new) => {
            drawings::rename_option(prj, k, &old, &new)?;
            se.shown.iter_mut().filter(|x| **x == old).for_each(|x| x.clone_from(&new));
            se.row = Row::Option(new);
            se.key_buf = None;
        }
        Edit::Name(Row::Option(g), name) if g.starts_with("group:") => return apply_family(prj, se, k, Edit::RenameGroup(g["group:".len()..].to_string(), name)),
        Edit::Name(row, name) => {
            let f = drawings::own(prj, k)?;
            match row {
                Row::Variant(v) | Row::Option(v) => families::params::own_mut(f).rename(&v, &name),
                Row::Family | Row::Base => {}
            }
            drawings::sync(prj, k)?;
        }
        Edit::BackToBase(t, field) => {
            families::values::back_to_base(prj, k, &t, &field)?;
        }
        Edit::Property(t, field, value, ctx) => {
            let old = families::connections_of(prj, k);
            families::values::set(prj, k, &t, &field, &value, &ctx)?;
            drawings::follow_connections(prj, k, &old)?;
            repeated_points_follow(prj, k, se, &old)?;
        }
        Edit::Family(f) => {
            // The points of the connections follow the list (review R41.15).
            let old = families::connections_of(prj, k);
            *drawings::own(prj, k)? = DeviceFamily { builtin: false, ..*f };
            drawings::follow_connections(prj, k, &old)?;
            repeated_points_follow(prj, k, se, &old)?;
        }
        Edit::OwnLayer(o, v) => {
            let which = se.view.drawing().unwrap_or(Drawing::Schematic);
            drawings::ensure(prj, k, which, &installation::current_drawing_of(which))?;
            drawings::own_option_layer(prj, k, which, &o, &v)?;
        }
        Edit::Bases(which, v, bases) => {
            drawings::ensure(prj, k, which, &installation::current_drawing_of(which))?;
            drawings::set_variant_bases(prj, k, which, &v, &bases)?;
        }
        Edit::GeneralLayer(o, v) => {
            if let Some(which) = se.view.drawing() {
                let sym = drawings::drawing_of(prj, k, which);
                if let Some(u) = prj.symbols.iter_mut().find(|u| u.key == sym) {
                    u.layers.retain(|l| !(l.role == LayerRole::Option && l.key == o && l.variant == v));
                }
            }
        }
        Edit::TakeBuiltin => {
            families::take_builtin(prj, k, &|which, p, v| installation::current_drawing(p, which, v))?;
            se.row = Row::Base;
        }
        Edit::KeepOwn => families::keep_own(prj, k),
        Edit::AddParameter(kind) => se.row = add_parameter(prj, k, kind)?.map_or(Row::Base, Row::Option),
        Edit::AddNamedParameter(p) => {
            let keys = drawings::add_named_parameter(prj, k, &p)?;
            se.row = keys.into_iter().next().map_or(Row::Base, Row::Option);
        }
        Edit::AddValue(group) => {
            let n = families::options(prj, k).iter().filter(|(_, o)| o.group == group).count() + 1;
            let o = drawings::add_value(prj, k, &group, &tr_fmt!("Value {}", n))?;
            se.row = Row::Option(o);
        }
        Edit::RemoveGroup(group) => {
            drawings::remove_group(prj, k, &group)?;
            se.row = Row::Base;
        }
        Edit::RenameGroup(old, new) => drawings::rename_group(prj, k, &old, &new)?,
        Edit::CountStep2d(which, step) => count_step_2d(prj, k, which, step),
        Edit::Pieces(min, max) => drawings::set_pieces(prj, k, min, max)?,
        Edit::RenameConnection(old, new) => drawings::rename_connection(prj, k, &old, &new)?,
        Edit::Rule(t, index, rule) => openecraft_core::families::rules::set(prj, k, &t, index, rule)?,
        Edit::Rules(t, rules) => openecraft_core::families::rules::put(prj, k, &t, rules)?,
        Edit::LayersToRules => drop(openecraft_core::families::rules::convert_layers(prj, k)?),
        Edit::MoveElement(e, to) => {
            let which = se.view.drawing().unwrap_or(Drawing::Schematic);
            let now = drawings::move_element(prj, k, which, &e, &to)?;
            se.drawn.first = None;
            se.set_selection(Vec::new());
            let _ = now;
        }
        Edit::CountLayer(n) => {
            let which = se.view.drawing().unwrap_or(Drawing::Schematic);
            let sym = drawings::ensure(prj, k, which, &installation::current_drawing_of(which))?;
            if let Some(u) = prj.symbols.iter_mut().find(|u| u.key == sym) {
                lay::count_layer(&mut u.layers, n);
            }
            se.row = Row::Option(format!("{}{n}", lay::COUNT_ABOVE));
        }
        Edit::AddConnection(name, at) => {
            let old = families::connections_of(prj, k);
            let list = families::own_connections(prj, k)?;
            if !list.iter().any(|c| c.name == name) {
                list.push(openecraft_core::model::families::Connection { name, at: at.map(|q| q.map(|v| (v * 10.0).round() / 10.0)), ..Default::default() });
            }
            drawings::follow_connections(prj, k, &old)?;
        }
        Edit::RepeatLayer(which, key, on) => repeat_layer(prj, k, which, &key, on)?,
        Edit::CountStep3d(step) => {
            let mut list = bodies::layered(prj, k);
            list.iter_mut().filter(|b| b.stepped()).for_each(|b| b.step = step);
            families::set_bodies(prj, k, list)?;
        }
        Edit::SideBySide(on) => {
            let mut list = bodies::layered(prj, k);
            set_side_by_side(&mut list, on);
            families::set_bodies(prj, k, list)?;
            // The drawings too (review R46.11); switched off, their steps stay as they are.
            if on {
                for which in [Drawing::Schematic, Drawing::Plan] {
                    if drawings::drawing_of(prj, k, which).is_empty() {
                        continue;
                    }
                    drawings::ensure(prj, k, which, &installation::current_drawing_of(which))?;
                    let sym = drawings::drawing_of(prj, k, which);
                    if let Some(u) = prj.symbols.iter_mut().find(|u| u.key == sym) {
                        set_side_by_side_2d(u);
                    }
                }
            }
        }
        Edit::Drawing(which, u) => replace_drawing(prj, k, which, *u)?,
        Edit::Delete => {
            // Its drawings go with it.
            let drawings: Vec<String> = prj.property_db.families.iter().filter(|f| f.key == k).flat_map(|f| [f.schematic.clone(), f.plan.clone()]).filter(|d| !d.is_empty()).collect();
            families::remove(prj, k)?;
            prj.symbols.retain(|u| !drawings.contains(&u.key));
            se.doc = if families::get(prj, k).is_some() { Doc::Family(k.to_string()) } else { Doc::None };
            se.row = Row::Base;
        }
        _ => {}
    }
    Ok(())
}

/// The offset of each further piece of the layers of drawing `which` repeated per piece.
/// A connection that starts or stops being there once per piece moves its point to the layer
/// per piece of the schematic or back (review R50.3), whichever way it was changed.
fn repeated_points_follow(prj: &mut Project, k: &str, se: &mut SymbolEditor, old: &[openecraft_core::model::families::Connection]) -> Result<(), String> {
    let per_piece = |l: &[openecraft_core::model::families::Connection]| l.iter().filter(|c| c.repeat_mode() == openecraft_parts::repeat::Mode::PerPiece).map(|c| c.name.clone()).collect::<Vec<_>>();
    if per_piece(old) != per_piece(&families::connections_of(prj, k)) {
        drawings::ensure(prj, k, Drawing::Schematic, &installation::current_drawing_of(Drawing::Schematic))?;
        drawings::sync(prj, k)?;
        // The point chosen moved to another list: nothing else is chosen in its place.
        se.set_selection(Vec::new());
    }
    Ok(())
}

fn replace_drawing(prj: &mut Project, k: &str, which: Drawing, u: UserSymbol) -> Result<(), String> {
    drawings::ensure(prj, k, which, &installation::current_drawing_of(which))?;
    if let Some(x) = prj.symbols.iter_mut().find(|x| x.key == u.key) {
        *x = u;
    }
    Ok(())
}

fn count_step_2d(prj: &mut Project, k: &str, which: Drawing, [x, y]: [f32; 2]) {
    let sym = drawings::own_drawing(prj, k, which);
    if let Some(u) = prj.symbols.iter_mut().find(|u| !sym.is_empty() && u.key == sym) {
        for l in u.layers.iter_mut().filter(|l| l.repeat.is_some()) {
            l.repeat = Some(openecraft_core::geom::P { x, y });
        }
    }
}

/// Layer `key` of drawing `which` repeated per piece or not (R34.6), with the offset the
/// drawing has, else one of 5 mm to the right.
fn repeat_layer(prj: &mut Project, k: &str, which: Drawing, key: &str, on: bool) -> Result<(), String> {
    drawings::ensure(prj, k, which, &installation::current_drawing_of(which))?;
    let sym = drawings::drawing_of(prj, k, which);
    if let Some(u) = prj.symbols.iter_mut().find(|u| u.key == sym) {
        let step = u.layers.iter().find_map(|l| l.repeat).unwrap_or(openecraft_core::geom::P { x: 5.0, y: 0.0 });
        for l in u.layers.iter_mut().filter(|l| l.key == key) {
            l.repeat = on.then_some(step);
        }
    }
    Ok(())
}

/// `change` (a value `o` moved inside its folder) with the default of the folder following
/// its bottom value (R34.3): a default that was the bottom value is the new bottom one.
pub fn keep_bottom_default(prj: &mut Project, k: &str, o: &str, change: impl FnOnce(&mut Project) -> Result<(), String>) -> Result<(), String> {
    let group = families::options(prj, k).into_iter().find(|(_, x)| x.key == o).map(|(_, x)| x.group.clone()).unwrap_or_default();
    let was = (!group.is_empty()).then(|| (families::bottom_of(prj, k, &group), families::default_of(prj, k, &group)));
    change(prj)?;
    if let Some((bottom, default)) = was {
        let now = families::bottom_of(prj, k, &group);
        if default == bottom && now != bottom && !default.is_empty() {
            families::params::own_mut(drawings::own(prj, k)?).set_default(&group, &now);
        }
    }
    Ok(())
}

/// Adds a parameter of kind `kind` to family `k` (R33.11, `drawings::add_parameter`, as
/// the command `add_family_parameter`); gives the key of its first value.
pub fn add_parameter(prj: &mut Project, k: &str, kind: NewParameter) -> Result<Option<String>, String> {
    drawings::add_parameter(prj, k, kind.kind())
}

/// The topics already understood, kept with the settings of the editor (concept v2 0.9).
fn hints_id() -> egui::Id {
    egui::Id::unique("symed_hints_understood")
}

/// The first sentence of `text` (up to its first full stop followed by a space).
pub fn first_sentence(text: &str) -> &str {
    text.find(". ").map_or(text, |i| &text[..=i])
}

/// A card shown the first time a part of the editor is met (concept v2 0.9, Mock e03, e10):
/// the first sentence of help topic `t`, Understood hides it for good, More opens the help.
pub fn hint_card(ui: &mut egui::Ui, se: &mut SymbolEditor, t: HelpTopic) {
    let key = t.title().to_string();
    if ui.data_mut(|d| d.get_persisted_mut_or_default::<Vec<String>>(hints_id()).contains(&key)) {
        return;
    }
    let warn = ui.visuals().warn_fg_color;
    egui::Frame::group(ui.style()).fill(warn.gamma_multiply(0.12)).stroke(egui::Stroke::new(1.0, warn)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(first_sentence(tr(t.text())).to_string()).wrap());
        ui.horizontal(|ui| {
            if ui.button(tr("Understood")).clicked() {
                ui.data_mut(|d| d.get_persisted_mut_or_default::<Vec<String>>(hints_id()).push(key.clone()));
            }
            if ui.link(tr("More in the help")).clicked() {
                se.help = true;
                se.help_topic = t;
            }
        });
    });
}

/// A short message at the bottom right after an edit (concept v2, Mock e08, e31, e51):
/// its text, whether Undo takes the edit back and when it was shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub text: String,
    /// What it reports: something done (with Undo), a warning, an error (B17.4: one form).
    pub level: Severity,
    pub undo: bool,
    pub since: f64,
    /// A body hidden with a value by Del (review R48 B): the family and the body, offered to
    /// be deleted entirely.
    pub whole: Option<(String, Vec<usize>)>,
}

/// Where the message leaves a body to delete entirely (family, body) for the editor.
pub const DELETE_WHOLE: &str = "symed_delete_whole";

/// What Del does with a body taken over while a value is edited, once remembered (review
/// R48 B): `Some(true)` deletes it entirely, `Some(false)` hides it with the value.
pub fn del_choice(ctx: &egui::Context) -> Option<bool> {
    ctx.data_mut(|d| d.get_persisted::<bool>(egui::Id::unique("symed_del_choice")))
}

fn remember_del_choice(ctx: &egui::Context, whole: bool) {
    ctx.data_mut(|d| d.insert_persisted(egui::Id::unique("symed_del_choice"), whole));
}

/// Shows that the bodies `chosen` of family `key` were hidden with a value (`text`), with
/// Undo, Delete entirely and Remember the decision.
pub fn toast_whole(ctx: &egui::Context, text: String, key: &str, chosen: &[usize]) {
    let since = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(toast_id(), Toast { text, level: Severity::Info, undo: true, since, whole: Some((key.to_string(), chosen.to_vec())) }));
}

/// An element to move to another layer, asked by its menu (review R48.14).
pub const MOVE_ELEMENT: &str = "symed_move_element";
/// A group of a drawing moved one place up or down by its menu (B7.2): layer, up.
pub const MOVE_LAYER: &str = "symed_move_layer";
/// A group of a drawing dragged over another layer (B7.2): layer, onto.
pub const PUT_LAYER: &str = "symed_put_layer";

/// Where the drawing area of the 3D view was drawn (the place of the question after Del).
pub const CANVAS_RECT: &str = "symed_canvas_rect";

/// How long a message stays, in seconds.
pub const TOAST_SECONDS: f64 = 6.0;

fn toast_id() -> egui::Id {
    egui::Id::unique("symed_toast")
}

/// Shows message `text` of something done; with `undo` it offers Undo.
pub fn toast(ctx: &egui::Context, text: String, undo: bool) {
    message(ctx, Severity::Info, text, undo);
}

/// The one form of the messages of the editor (B17.4, review R47.25): `text` at the bottom in
/// the middle of the drawing area, in the colours of `level`, with Undo when `undo`.
pub fn message(ctx: &egui::Context, level: Severity, text: String, undo: bool) {
    let since = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(toast_id(), Toast { text, level, undo, since, whole: None }));
}

/// Where a message stands: at the bottom in the middle of the drawing area `canvas` (else of
/// the window `screen`), a little above the edge.
pub fn message_place(canvas: Option<egui::Rect>, screen: egui::Rect) -> egui::Pos2 {
    canvas.unwrap_or(screen).center_bottom() - vec2(0.0, 16.0)
}

/// The message of edit `e` of family or symbol `doc`, before it is applied: deleting a value,
/// a variant, a parameter or a family and moving a value.
pub fn toast_of(prj: &Project, doc: &Doc, e: &Edit) -> Option<String> {
    let option = |o: &str| match doc {
        Doc::Family(k) => families::options(prj, k).into_iter().find(|(_, x)| x.key == o).map(|(f, x)| families::name_of(f, &x.name)),
        _ => None,
    };
    match e {
        Edit::Remove(Row::Option(o)) => Some(tr_fmt!("Value {} deleted", option(o).unwrap_or_else(|| o.clone()))),
        Edit::Remove(Row::Variant(v)) => Some(tr_fmt!("Variant {} deleted", v)),
        Edit::RemoveGroup(g) => Some(tr_fmt!("Parameter {} deleted with its values", families::translated(g))),
        Edit::MoveOption(o, _) | Edit::MoveOptionTo(o, _) => Some(tr_fmt!("Value {} moved", option(o).unwrap_or_else(|| o.clone()))),
        Edit::Delete => Some(tr("Deleted from the library").to_string()),
        _ => None,
    }
}

/// A hint on the drawing area (Mock 32, part 3; review R47.25): its level, its sentence and
/// what a click on it chooses (a connection by its place in the list).
#[derive(Clone, Debug, PartialEq)]
pub struct Hint {
    pub level: Severity,
    pub text: String,
    pub connection: Option<usize>,
}

/// The hints on the drawing area of `view` of `doc` (Mock 32, part 3): in 3D a connection away
/// from the model (from the one check, `family_checks::outside`) and a model of bodies of its
/// own without a body. The problems of the whole family stay in the one list (B16.1).
pub fn canvas_hints(prj: &Project, doc: &Doc, view: View) -> Vec<Hint> {
    let Doc::Family(k) = doc else { return Vec::new() };
    if view.drawing().is_some() {
        return Vec::new();
    }
    if own_model(prj, doc) && families::bodies_of(prj, k).is_empty() {
        return vec![Hint { level: Severity::Info, text: tr("The model has no bodies: New box, New cylinder or New extrusion in the ribbon's tab 3D add one.").to_string(), connection: None }];
    }
    let list = families::connections_of(prj, k);
    openecraft_core::family_checks::outside(prj, k)
        .into_iter()
        .map(|(i, off)| Hint { level: Severity::Warning, text: tr_fmt!("The connection {} lies {} mm outside the model; a click chooses it", list[i].name, format!("{off:.0}")), connection: Some(i) })
        .collect()
}

/// Draws `hints` at the top right of the drawing area, each in the colours of its level with
/// its sign (no hint by colour alone, Mock 32); gives the connection of a hint clicked.
pub fn hints_ui(ctx: &egui::Context, hints: &[Hint]) -> Option<usize> {
    let canvas = ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(CANVAS_RECT)))?;
    if hints.is_empty() {
        return None;
    }
    let mut chosen = None;
    let area = egui::Area::new(egui::Id::unique("symed_hints_area")).order(egui::Order::Foreground).pivot(egui::Align2::RIGHT_TOP).fixed_pos(canvas.right_top() + vec2(-8.0, 8.0));
    area.show(ctx, |ui| {
        ui.set_max_width((canvas.width() * 0.4).clamp(160.0, 320.0));
        for h in hints {
            let (fill, line) = openecraft_ui::style::note(h.level.into(), ui.visuals().dark_mode);
            let sign = if h.level == Severity::Info { "ℹ" } else { "⚠" };
            let r = egui::Frame::popup(ui.style()).fill(fill).stroke(Stroke::new(1.0, line)).show(ui, |ui| ui.add(egui::Label::new(format!("{sign} {}", h.text)).wrap().sense(if h.connection.is_some() { Sense::click() } else { Sense::hover() }))).inner;
            if r.clicked() {
                chosen = h.connection;
            }
        }
    });
    chosen
}

/// Draws the message shown, if any, at the bottom right; gives whether its Undo was clicked.
pub fn toast_ui(ctx: &egui::Context) -> bool {
    let Some(t) = ctx.data(|d| d.get_temp::<Toast>(toast_id())) else { return false };
    let left = TOAST_SECONDS - (ctx.input(|i| i.time) - t.since);
    if left <= 0.0 {
        ctx.data_mut(|d| d.remove::<Toast>(toast_id()));
        return false;
    }
    // Drawn every frame while shown, so that a quick click on Undo is seen (review R48 M2).
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.min(0.05)));
    let mut undo = false;
    let mut close = false;
    // Review R50.20, B17.4: every message at the bottom in the middle of the drawing area, in
    // Advanced and in Expert, warnings and errors in their colours.
    let at = message_place(ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(CANVAS_RECT))), ctx.content_rect());
    let area = egui::Area::new(egui::Id::unique("symed_toast_area")).order(egui::Order::Tooltip).pivot(egui::Align2::CENTER_BOTTOM).fixed_pos(at);
    area.show(ctx, |ui| {
        let mut frame = egui::Frame::popup(ui.style());
        if t.level != Severity::Info {
            let (fill, line) = openecraft_ui::style::note(t.level.into(), ui.visuals().dark_mode);
            frame = frame.fill(fill).stroke(Stroke::new(1.0, line));
        }
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(&t.text);
                if t.undo && ui.button(tr("Undo")).clicked() {
                    undo = true;
                }
                if icons::button(ui, Icon::Close, tr("Close")).clicked() {
                    close = true;
                }
            });
            if let Some(whole) = &t.whole {
                let id = egui::Id::unique("symed_toast_remember");
                let mut remember = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                ui.horizontal(|ui| {
                    if ui.button(tr("Delete entirely")).on_hover_text(tr("The body is deleted for every value, not only hidden with this one")).clicked() {
                        ctx.data_mut(|d| d.insert_temp(egui::Id::unique(DELETE_WHOLE), whole.clone()));
                        if remember {
                            remember_del_choice(ctx, true);
                        }
                        close = true;
                    }
                    if ui.checkbox(&mut remember, tr("Remember the decision")).on_hover_text(tr("Del does the same next time without asking: delete entirely, or hide with the value (closing the message)")).changed() {
                        ui.data_mut(|d| d.insert_temp(id, remember));
                    }
                });
                if close && remember && ctx.data(|d| d.get_temp::<(String, Vec<usize>)>(egui::Id::unique(DELETE_WHOLE))).is_none() {
                    remember_del_choice(ctx, false);
                }
                if close || undo {
                    ui.data_mut(|d| d.remove::<bool>(id));
                }
            }
        });
    });
    if undo || close {
        ctx.data_mut(|d| d.remove::<Toast>(toast_id()));
    }
    undo
}

/// What the dialog New in the library asks (B18.3): the name, what it builds on (empty:
/// nothing), the level and which drawings are made (3D, installation plan, schematic).
#[derive(Clone, Debug, PartialEq)]
pub struct NewEntry {
    pub name: String,
    pub base: String,
    pub level: crate::app::symbol_editor::Level,
    /// Made or not, in the order of [`View::ALL`].
    pub drawings: [bool; 3],
}

impl NewEntry {
    pub fn new(level: crate::app::symbol_editor::Level) -> Self {
        NewEntry { name: String::new(), base: String::new(), level, drawings: [true; 3] }
    }

    /// Something was entered that closing would lose.
    pub fn entered(&self) -> bool {
        !self.name.trim().is_empty() || !self.base.is_empty() || self.drawings != [true; 3]
    }
}

/// The dialog New in the library (concept v2, Mock 25): the name of the family and what
/// it builds on, nothing or a family of the library (its parameters, elements and drawings
/// inherited), the drawings made and the level; in the one frame of the windows (B18).
pub fn new_entry_dialog(ctx: &egui::Context, prj: &Project, se: &mut SymbolEditor, edits: &mut Vec<Edit>) {
    let Some(mut e) = se.new_entry.take() else { return };
    let frame = crate::app::dialog::Frame::new("symed_new_entry", RichText::new(tr("New in the library")).strong()).apply(tr_const!("Create"), !e.name.trim().is_empty()).entries(e.entered()).width(1000.0);
    // Mock R48-7 (review R49): name, what it is built on, the drawings, then the level as
    // three cards with a sketch and a sentence each.
    let out = frame.show(ctx, |ui| {
        let all = families::all(prj);
        egui::Grid::new("symed_new_entry_grid").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
            ui.label(RichText::new(tr("Name")).weak());
            ui.add(egui::TextEdit::singleline(&mut e.name).desired_width(420.0));
            ui.end_row();
            ui.label(RichText::new(tr("Build on")).weak());
            ui.horizontal(|ui| {
                if ui.add(egui::Button::selectable(e.base.is_empty(), tr("nothing (new family)"))).clicked() {
                    e.base.clear();
                }
                if ui.add(egui::Button::selectable(!e.base.is_empty(), tr("a family"))).clicked() && e.base.is_empty() {
                    e.base = all.first().map(|f| f.key.clone()).unwrap_or_default();
                }
                let picked = all.iter().find(|f| f.key == e.base).map(|f| families::title(f));
                ui.add_enabled_ui(!e.base.is_empty(), |ui| {
                    egui::ComboBox::from_id_salt("symed_new_base").selected_text(picked.unwrap_or_default()).show_ui(ui, |ui| {
                        for f in families::tree_order(&all) {
                            let depth = families::lineage(prj, &f.key).len().saturating_sub(1);
                            ui.selectable_value(&mut e.base, f.key.clone(), format!("{}{}", "  ".repeat(depth), families::title(f)));
                        }
                    });
                });
            });
            ui.end_row();
            // A-R49.6: which drawings are made; one not ticked stays empty (none of the base family).
            ui.label(RichText::new(tr("Drawings")).weak());
            ui.horizontal(|ui| {
                for ((view, _, _), on) in View::ALL.into_iter().zip(e.drawings.iter_mut()) {
                    ui.checkbox(on, tr(view.title())).on_hover_text(tr("Made with the family; without the tick it has none in this view"));
                }
            });
            ui.end_row();
        });
        if !e.base.is_empty() {
            ui.weak(tr("Its parameters, elements and drawings are inherited and can be changed."));
        }
        ui.add_space(10.0);
        ui.label(RichText::new(tr("How is the symbol to be built? (Level)")).strong());
        ui.add_space(4.0);
        expert::level_cards(ui, &mut e.level);
        ui.add_space(8.0);
        expert::note_text(ui, expert::Note::Info, tr("The level can be switched at any time in the top right corner. Default: the level chosen last. It is asked when a symbol or a family is made, not for every element drawn."));
    });
    match out {
        crate::app::dialog::Framed::Applied => {
            se.level = e.level;
            edits.push(Edit::NewNamedFamily(e));
        }
        crate::app::dialog::Framed::Closed => {}
        crate::app::dialog::Framed::Open => se.new_entry = Some(e),
    }
}

/// What the dialog New parameter starts with for `kind`: no name and the values
/// `add_parameter` would make (two for a choice of exactly one, one for at most one).
pub fn parameter_draft(kind: NewParameter) -> drawings::NamedParameter {
    let values = match kind {
        NewParameter::Exactly => vec![tr_fmt!("Value {}", 1), tr_fmt!("Value {}", 2)],
        NewParameter::AtMost => vec![tr_fmt!("Value {}", 1)],
        NewParameter::Count | NewParameter::YesNo => Vec::new(),
    };
    drawings::NamedParameter { kind: Some(kind.kind()), values, ..Default::default() }
}

/// Whether the dialog New parameter can make `p`: a name, and for a choice a value with a
/// name and no name twice.
pub fn draft_complete(p: &drawings::NamedParameter) -> bool {
    let named: Vec<&str> = p.values.iter().map(|v| v.trim()).filter(|v| !v.is_empty()).collect();
    let unique = named.iter().enumerate().all(|(i, v)| !named[..i].contains(v));
    let choice = matches!(p.kind, Some(drawings::ParameterKind::Exactly | drawings::ParameterKind::AtMost));
    !p.name.trim().is_empty() && (!choice || (!named.is_empty() && unique))
}

/// The dialog New parameter (concept v2, Mock 26): the kind with what it is for, the name,
/// the values with + Value and the default; Create adds the parameter, Cancel closes.
pub fn new_parameter_dialog(ctx: &egui::Context, se: &mut SymbolEditor, edits: &mut Vec<Edit>) {
    let Some(mut p) = se.new_parameter.take() else { return };
    let entered = !p.name.trim().is_empty() || NewParameter::ALL.into_iter().find(|n| Some(n.kind()) == p.kind).is_some_and(|n| parameter_draft(n).values != p.values);
    let frame = crate::app::dialog::Frame::new("symed_new_parameter", tr("New parameter")).apply(tr_const!("Create"), draft_complete(&p)).entries(entered);
    let out = frame.show(ctx, |ui| {
        ui.label(egui::RichText::new(tr("Kind")).strong());
        for kind in NewParameter::ALL.into_iter().filter(|k| *k != NewParameter::Count) {
            let on = p.kind == Some(kind.kind());
            if ui.radio(on, tr(kind.title())).clicked() && !on {
                let name = std::mem::take(&mut p.name);
                p = parameter_draft(kind);
                p.name = name;
            }
            if on {
                ui.indent(("hint", kind.kind().key()), |ui| ui.weak(tr(kind.hint())));
            }
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(tr("Name"));
            ui.text_edit_singleline(&mut p.name).on_hover_text(tr("The name of the parameter as the properties of a device show it"));
        });
        if matches!(p.kind, Some(drawings::ParameterKind::Exactly | drawings::ParameterKind::AtMost)) {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(tr("Values")).strong());
            let exactly = p.kind == Some(drawings::ParameterKind::Exactly);
            let mut gone = None;
            for i in 0..p.values.len() {
                ui.horizontal(|ui| {
                    if exactly {
                        ui.radio_value(&mut p.default_value, i, String::new()).on_hover_text(tr("Chosen when a device chose no value"));
                    }
                    ui.text_edit_singleline(&mut p.values[i]);
                    if p.values.len() > 1 && icons::button(ui, Icon::Close, tr("Delete")).clicked() {
                        gone = Some(i);
                    }
                });
            }
            if let Some(i) = gone {
                p.values.remove(i);
                if p.default_value >= p.values.len() || p.default_value > i {
                    p.default_value = p.default_value.saturating_sub(1);
                }
            }
            if icons::text_button(ui, Icon::Plus, tr("Value")).clicked() {
                p.values.push(tr_fmt!("Value {}", p.values.len() + 1));
            }
            if exactly {
                ui.weak(tr("The value marked is the default."));
            }
        }
    });
    match out {
        crate::app::dialog::Framed::Applied => edits.push(Edit::AddNamedParameter(p)),
        crate::app::dialog::Framed::Closed => {}
        crate::app::dialog::Framed::Open => se.new_parameter = Some(p),
    }
}

pub fn apply_symbol(prj: &mut Project, se: &mut SymbolEditor, k: &str, e: Edit) -> Result<(), String> {
    let Some(si) = prj.symbols.iter().position(|u| u.key == k) else { return Ok(()) };
    match e {
        Edit::Duplicate => {
            let mut copy = prj.symbols[si].clone();
            copy.name = format!("{} (copy)", copy.name);
            copy.key = symlib::new_key(&prj.symbols, &copy.name);
            se.doc = Doc::Symbol(copy.key.clone());
            prj.symbols.push(copy);
            return Ok(());
        }
        Edit::Delete => {
            prj.symbols.remove(si);
            se.doc = Doc::None;
            se.drawn.first = None;
            return Ok(());
        }
        _ => {}
    }
    let layers = &mut prj.symbols[si].layers;
    match e {
        Edit::AddVariant | Edit::AddOption => {
            let role = if matches!(e, Edit::AddVariant) { LayerRole::Variant } else { LayerRole::Option };
            let key = lay::new_key(layers, role);
            let n = layers.iter().filter(|l| l.role == role && l.variant.is_empty()).count() + 1;
            let name = if role == LayerRole::Variant { tr_fmt!("Variant {}", n) } else { tr_fmt!("Option {}", n) };
            let base = if role == LayerRole::Variant { lay::keys(layers, role).last().map(|k| k.to_string()).unwrap_or_default() } else { String::new() };
            // Variants before options, so that options are drawn over them.
            let at = if role == LayerRole::Variant { layers.iter().rposition(|l| l.role == LayerRole::Variant).map_or(0, |i| i + 1) } else { layers.len() };
            layers.insert(at, SymbolLayer { key: key.clone(), name, role, base, ..Default::default() });
            se.row = if role == LayerRole::Variant { Row::Variant(key) } else { Row::Option(key) };
        }
        Edit::Remove(row) => {
            while let Some(i) = layers.iter().position(|l| match &row {
                Row::Variant(v) => l.role == LayerRole::Variant && &l.key == v,
                Row::Option(o) => l.role == LayerRole::Option && &l.key == o,
                Row::Family | Row::Base => false,
            }) {
                lay::remove(layers, i);
            }
            se.row = Row::Base;
        }
        Edit::MoveTo(v, to) => {
            let list: Vec<usize> = layers.iter().enumerate().filter(|(_, l)| l.role == LayerRole::Variant).map(|(i, _)| i).collect();
            if let (Some(n), Some(&at)) = (list.iter().position(|i| layers[*i].key == v), list.get(to)) {
                let l = layers.remove(list[n]);
                layers.insert(at, l);
                // What it inherited from is under it still, or no more.
                let i = layers.iter().position(|l| l.role == LayerRole::Variant && l.key == v).unwrap_or(0);
                let keep = lay::bases(&layers[i]);
                lay::set_bases(layers, i, &keep);
                for j in 0..layers.len() {
                    if layers[j].role == LayerRole::Variant {
                        let b = lay::bases(&layers[j]);
                        lay::set_bases(layers, j, &b);
                    }
                }
            }
        }
        Edit::Move(v, down) => {
            let list: Vec<usize> = layers.iter().enumerate().filter(|(_, l)| l.role == LayerRole::Variant).map(|(i, _)| i).collect();
            if let Some(n) = list.iter().position(|i| layers[*i].key == v) {
                let m = if down { n + 1 } else { n.wrapping_sub(1) };
                if m < list.len() {
                    layers.swap(list[n], list[m]);
                }
            }
        }
        Edit::MoveOption(o, up) => {
            let n = option_keys(layers).iter().position(|k| *k == o);
            if let Some(n) = n {
                let m = if up { n + 1 } else { n.wrapping_sub(1) };
                reorder_options(layers, &o, m);
            }
        }
        Edit::MoveOptionTo(o, to) => reorder_options(layers, &o, to),
        Edit::Rename(Row::Variant(old), new) => {
            if !lay::keys(layers, LayerRole::Variant).contains(&new.as_str()) {
                lay::rename_variant(layers, &old, &new);
                se.row = Row::Variant(new);
            }
            se.key_buf = None;
        }
        Edit::Name(row, name) => {
            let (role, key) = match row {
                Row::Variant(v) => (LayerRole::Variant, v),
                Row::Option(o) => (LayerRole::Option, o),
                Row::Family | Row::Base => return Ok(()),
            };
            layers.iter_mut().filter(|l| l.role == role && l.key == key).for_each(|l| l.name.clone_from(&name));
        }
        Edit::Rename(Row::Option(old), new) => {
            if !lay::keys(layers, LayerRole::Option).contains(&new.as_str()) {
                layers.iter_mut().filter(|l| l.role == LayerRole::Option && l.key == old).for_each(|l| l.key.clone_from(&new));
                se.row = Row::Option(new);
            }
            se.key_buf = None;
        }
        _ => {}
    }
    Ok(())
}

pub mod bodies;
pub mod expert;
pub mod props_ui;
pub mod rules_ui;
pub mod structure;

#[cfg(test)]
mod tests;
