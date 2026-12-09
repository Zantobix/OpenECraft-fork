//! The editor of device families and symbols: the drawing on the left; on the right the
//! options of the family (shown or not) and its variants over the common graphics, each
//! with its 3D model, installation plan symbol and schematic symbol – a click on one of
//! them shows it in the drawing. The properties are edited in a window of their own. A
//! symbol without a family is edited the same way, with its schematic only.

use super::*;
use openecraft_core::families::drawings::{self, Drawing};
use openecraft_core::families;
use openecraft_core::installation;
use openecraft_core::model::families::{DeviceFamily, Variant};
use openecraft_core::symbols::layers::{self as lay, LayerRole, SymbolLayer};

/// An order number pattern as example (not translated: it is data).
const PATTERN_EXAMPLE: &str = "0188{variant:1=03,2=10}{usb?=U}";

/// What the editor edits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Doc {
    #[default]
    None,
    Family(String),
    Symbol(String),
}

/// What the panel at the right of the editor shows: the options and the variants, or
/// the settings (properties) of what is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidePane {
    #[default]
    Options,
    Variants,
    Settings,
}

impl SidePane {
    fn title(self) -> &'static str {
        match self {
            SidePane::Options => tr_const!("Options"),
            SidePane::Variants => tr_const!("Variants"),
            SidePane::Settings => tr_const!("Settings"),
        }
    }
}

/// The panes at the right as they are first arranged: a tab with the options above the
/// variants, and a tab with the settings.
pub(super) fn side_tree() -> egui_tiles::Tree<SidePane> {
    let mut tiles = egui_tiles::Tiles::default();
    let options = tiles.insert_pane(SidePane::Options);
    let options = tiles.insert_tab_tile(vec![options]);
    let variants = tiles.insert_pane(SidePane::Variants);
    let variants = tiles.insert_tab_tile(vec![variants]);
    let lists = tiles.insert_vertical_tile(vec![options, variants]);
    let settings = tiles.insert_pane(SidePane::Settings);
    let root = tiles.insert_tab_tile(vec![lists, settings]);
    egui_tiles::Tree::new(egui::Id::unique("symed_side"), root, tiles)
}

/// Pane `pane` is seen: the active tab of its tabs, or a window of its own.
fn side_shows(se: &SymbolEditor, pane: SidePane) -> bool {
    se.side_float.contains(&pane) || se.side_tree.active_tiles().iter().any(|t| se.side_tree.tiles.get_pane(t) == Some(&pane))
}

/// Shows pane `pane`: its tab in front (put back in the panel if it was closed); a pane
/// in a window of its own stays there.
fn side_show(se: &mut SymbolEditor, pane: SidePane) {
    if pane == SidePane::Settings {
        se.side_closed = false;
    }
    if se.side_float.contains(&pane) {
        return;
    }
    if se.side_tree.tiles.find_pane(&pane).is_none() {
        side_add(&mut se.side_tree, pane);
    }
    se.side_tree.make_active(|_, t| matches!(t, egui_tiles::Tile::Pane(p) if *p == pane));
}

/// Puts pane `pane` back into the panel, as a tab of the outermost tabs.
fn side_add(tree: &mut egui_tiles::Tree<SidePane>, pane: SidePane) {
    let id = tree.tiles.insert_pane(pane);
    match tree.root.and_then(|r| tree.tiles.get_mut(r)) {
        Some(egui_tiles::Tile::Container(c)) => c.add_child(id),
        _ => tree.root = Some(tree.tiles.insert_tab_tile(vec![id])),
    }
}

/// What the pane menu of a tab bar of the panel asked for.
enum SideRequest {
    Float(SidePane),
    Split(SidePane, egui_tiles::LinearDir),
    Help,
    /// The settings closed by the cross of their tab.
    Close,
}

/// Draws the panes at the right with their tab bars, as the panes of the main window are.
struct SideTabs<'a> {
    draw: &'a mut dyn FnMut(&mut egui::Ui, SidePane),
    request: Option<SideRequest>,
}

impl egui_tiles::Behavior<SidePane> for SideTabs<'_> {
    fn pane_ui(&mut self, ui: &mut egui::Ui, _tile: egui_tiles::TileId, pane: &mut SidePane) -> egui_tiles::UiResponse {
        (self.draw)(ui, *pane);
        egui_tiles::UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &SidePane) -> egui::WidgetText {
        tr(pane.title()).into()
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
        match panes.as_slice() {
            [SidePane::Options, SidePane::Variants] => tr("Options and variants").into(),
            _ => panes.iter().map(|p| tr(p.title())).collect::<Vec<_>>().join(" + ").into(),
        }
    }

    fn tab_title_spacing(&self, _visuals: &egui::Visuals) -> f32 {
        8.0
    }

    /// The settings close as the panes of the main window do; the lists stay.
    fn is_tab_closable(&self, tiles: &egui_tiles::Tiles<SidePane>, tile: egui_tiles::TileId) -> bool {
        tiles.get_pane(&tile) == Some(&SidePane::Settings)
    }

    fn on_tab_close(&mut self, _tiles: &mut egui_tiles::Tiles<SidePane>, _tile: egui_tiles::TileId) -> bool {
        self.request = Some(SideRequest::Close);
        true
    }

    fn top_bar_right_ui(&mut self, tiles: &egui_tiles::Tiles<SidePane>, ui: &mut egui::Ui, _tile: egui_tiles::TileId, tabs: &egui_tiles::Tabs, _scroll: &mut f32) {
        let Some(pane) = tabs.active.and_then(|id| tiles.get_pane(&id)).copied() else { return };
        ui.add_space(4.0);
        let r = icons::button(ui, Icon::Dots, tr("Pane menu"));
        egui::Popup::menu(&r).show(|ui| {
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

/// Puts pane `pane` beside the tabs it is one of: on their right or below.
fn side_split(tree: &mut egui_tiles::Tree<SidePane>, pane: SidePane, dir: egui_tiles::LinearDir) {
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

/// The drawing shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    Model,
    Plan,
    #[default]
    Schematic,
}

impl View {
    fn drawing(self) -> Option<Drawing> {
        match self {
            View::Model => None,
            View::Plan => Some(Drawing::Plan),
            View::Schematic => Some(Drawing::Schematic),
        }
    }

    fn title(self) -> &'static str {
        match self {
            View::Model => tr("3D model"),
            View::Plan => tr("Installation plan symbol"),
            View::Schematic => tr("Schematic symbol"),
        }
    }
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
struct Member {
    key: String,
    name: String,
    /// Part of a variant, accessory of an option.
    part: String,
    /// Inherited from a base family (not changed here).
    inherited: bool,
    change: bool,
    /// Options: the variants it is available for (empty: every one).
    fits: Vec<String>,
    /// Options: the parameter it is a value of (the folder of its layers); empty: an
    /// option of its own, yes or no.
    group: String,
}

/// What is dragged to reorder the options (not taken for a variant).
#[derive(Clone)]
struct OptionDrag(String);

/// The keys of the options of a symbol in the order of its layers.
fn option_keys(layers: &[SymbolLayer]) -> Vec<String> {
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
fn reorder_options(layers: &mut Vec<SymbolLayer>, o: &str, to: usize) {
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
fn offered(os: &[Member], option: &str, variant: &str) -> bool {
    os.iter().find(|o| o.key == option).is_none_or(|o| o.fits.is_empty() || o.fits.iter().any(|v| v == variant))
}

enum Action {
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
enum Edit {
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
    Rename(Row, String),
    /// A new name of a variant or option (of a layer of a symbol).
    Name(Row, String),
    Family(Box<DeviceFamily>),
    OwnLayer(String, String),
    Bases(Drawing, String, Vec<String>),
    GeneralLayer(String, String),
    NewFamily,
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
}

/// The variants and options of the edited family or symbol.
fn members(prj: &Project, doc: &Doc) -> (Vec<Member>, Vec<Member>) {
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
fn drawing(prj: &Project, doc: &Doc, view: View) -> Option<(UserSymbol, bool)> {
    let (mut u, have) = match doc {
        Doc::Family(k) => {
            let which = view.drawing()?;
            let u = drawings::draft(prj, k, which, &installation::current_drawing_of(which)).ok()?;
            let have = prj.symbols.iter().any(|x| x.key == u.key);
            (u, have)
        }
        Doc::Symbol(k) => (prj.symbols.iter().find(|u| &u.key == k)?.clone(), true),
        Doc::None => return None,
    };
    u.name_elements();
    Some((u, have))
}

/// The layer of the edited row in `u` (none: the common graphics); an option is edited in
/// its layer for the variant looked at, if it has one.
fn layer_of(u: &UserSymbol, row: &Row, look: &str) -> Option<usize> {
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
fn on_layer<R>(layer: Option<usize>, u: &mut UserSymbol, f: impl FnOnce(&mut UserSymbol) -> R) -> R {
    let Some(i) = layer.filter(|i| *i < u.layers.len()) else { return f(u) };
    std::mem::swap(&mut u.prims, &mut u.layers[i].prims);
    std::mem::swap(&mut u.ids, &mut u.layers[i].ids);
    let own: Vec<UserPin> = u.layers[i].pins.iter().map(|x| UserPin { pos: x.pos, label: x.label.clone(), internal: x.internal }).collect();
    let common = std::mem::replace(&mut u.pins, own);
    let out = f(u);
    u.layers[i].pins = std::mem::replace(&mut u.pins, common).into_iter().map(|x| lay::LayerPin { pos: x.pos, label: x.label, internal: x.internal }).collect();
    std::mem::swap(&mut u.prims, &mut u.layers[i].prims);
    std::mem::swap(&mut u.ids, &mut u.layers[i].ids);
    out
}

/// The connection points shown grey around the edited layer: the common ones (unless
/// they are edited) and those of the other layers shown, as small circles.
fn pins_around(u: &UserSymbol, edited: Option<usize>, variant: &str, options: &[String]) -> Vec<Prim> {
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

/// A small picture of a drawing that can be clicked; framed when `on`. What a row takes
/// over from under it (`ghost`) is grey, what it draws itself (`own`) black: so the
/// pictures show what is inherited without saying it.
fn thumb(ui: &mut egui::Ui, (ghost, own): (&[Prim], &[Prim]), pins: &[(P, String)], on: bool, tip: &str) -> egui::Response {
    thumb_sized(ui, (ghost, own), pins, on, vec2(58.0, 42.0)).on_hover_text(tip)
}

/// The picture of family `family` in drawing `view` (schematic or installation plan) as
/// a device with `variant` and `options` has it, `size` large: the preview of the
/// Insert center while the device is placed.
pub(in crate::app) fn family_picture(ui: &mut egui::Ui, prj: &Project, family: &str, view: View, variant: &str, options: &[String], size: egui::Vec2) -> Option<egui::Response> {
    let (u, _) = drawing(prj, &Doc::Family(family.to_string()), view)?;
    let prims = lay::prims(&u.prims, &u.layers, variant, options).into_owned();
    let mut pins: Vec<(P, String)> = u.pins.iter().map(|x| (x.pos, x.label.clone())).collect();
    pins.extend(lay::pins(&u.layers, variant, options).iter().map(|x| (x.pos, x.label.clone())));
    Some(thumb_sized(ui, (&[], &prims), &pins, false, size))
}

fn thumb_sized(ui: &mut egui::Ui, (ghost, own): (&[Prim], &[Prim]), pins: &[(P, String)], on: bool, size: egui::Vec2) -> egui::Response {
    let (resp, painter) = ui.allocate_painter(size, Sense::click());
    let pal = Palette::new(ui.visuals().dark_mode);
    let stroke = if on { Stroke::new(2.0, ui.visuals().selection.stroke.color) } else { Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color) };
    painter.rect(resp.rect, 3.0, pal.paper, stroke, egui::StrokeKind::Inside);
    let all: Vec<Prim> = ghost.iter().chain(own).cloned().collect();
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
        let mut g = EguiDraw { painter: &painter, origin, zoom, pal: &pal, force: Some(Ink::Ghost), mirror: None, textures: None, links: Vec::new() };
        render::draw_prims(&mut g, ghost, &SymbolInst::default(), Ink::Line);
        let mut d = EguiDraw { painter: &painter, origin, zoom, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
        render::draw_prims(&mut d, own, &SymbolInst::default(), Ink::Line);
        // The connection points with their names (L, N, PE), as on the drawing area.
        for (q, label) in pins {
            d.circle(*q, 0.6, 0.2, Ink::Pin, false);
            d.text(*q + p(1.0, -0.9), label, 2.2, Anchor::Left, VAnchor::Middle, Ink::CrossRef);
        }
    }
    resp
}

/// A card of the lists (a variant, an option, the common graphics): clicked anywhere on
/// its free space it is chosen, and then shown tinted.
fn card<R>(ui: &mut egui::Ui, on: bool, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> (bool, R) {
    let r = ui.scope_builder(egui::UiBuilder::new().sense(Sense::click()), |ui| {
        let v = ui.visuals();
        let fill = if on { v.selection.bg_fill.gamma_multiply(0.3) } else { v.faint_bg_color };
        let stroke = if on { v.selection.stroke } else { v.widgets.noninteractive.bg_stroke };
        egui::Frame::group(ui.style())
            .fill(fill)
            .stroke(stroke)
            .show(ui, |ui| {
                ui.set_width(width);
                add(ui)
            })
            .inner
    });
    (r.response.clicked(), r.inner)
}

/// The name of a variant or option on its card: a click renames it (`can`), Enter or a
/// click elsewhere keeps the new name, Esc leaves the old one.
fn name_field(ui: &mut egui::Ui, se: &mut SymbolEditor, row: &Row, name: &str, can: bool, edits: &mut Vec<Edit>) -> bool {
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
fn option_part(prj: &Project, doc: &Doc, o: &Member, variant: &str) -> String {
    let Doc::Family(k) = doc else { return o.part.clone() };
    let alone = families::resolve(prj, k, variant, &[]).map(|r| r.part).unwrap_or_default();
    match families::resolve(prj, k, variant, std::slice::from_ref(&o.key)) {
        Ok(r) if r.part != alone || o.part.is_empty() => r.part,
        _ => o.part.clone(),
    }
}

fn model_cell(ui: &mut egui::Ui, prj: &Project, part: &str, on: bool) -> egui::Response {
    let size = vec2(58.0, 42.0);
    let found = installation::find_part(prj, part);
    // A picture that is clicked, not turned.
    let boxed = found.filter(|p| p.model_3d.is_none()).and_then(|p| p.size_box());
    let resp = match found.and_then(|p| p.model_3d.as_deref()).or(boxed.as_ref()) {
        // Drawn by the graphics card like the large view, else painted.
        Some(mesh) => match openecraft_canvas::panel_ui::mesh_view::mesh_picture(ui, mesh, size, egui::Id::unique(("symed_model_picture", part))) {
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
        None if part.is_empty() => tr("No part yet").to_string(),
        None => tr_fmt!("Unknown part: {}", part),
        Some(p) if p.model_3d.is_some() => tr_fmt!("3D model of {}: it comes from the part and cannot be edited per option yet", part),
        Some(_) if boxed.is_some() => tr_fmt!("{} has no 3D model: a box of its size", part),
        Some(_) => tr_fmt!("{} has no 3D model", part),
    };
    resp.on_hover_text(tip)
}

impl App {
    /// Makes the bitmap `file` the fallback image of the part picture selected in the
    /// symbol editor (put in when its properties are next shown).
    pub(in crate::app) fn symbol_picture_loaded(&mut self, file: openecraft_core::document::Document) {
        self.symed.picture = Some(file);
    }

    #[allow(clippy::too_many_lines)]
    pub(in crate::app) fn symbol_editor_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let mut action = None;
        let mut edits: Vec<Edit> = Vec::new();
        // Undo and redo of the editor (the project's are off while it is open).
        let (z, y) = ui.input(|i| (super::command_key(i, egui::Key::Z, false), super::command_key(i, egui::Key::Y, false) || super::command_key(i, egui::Key::Z, true)));
        if !ui.ctx().text_edit_focused() && !self.symed.busy() {
            if z && !self.symed.points.is_empty() {
                // While a curve is drawn: its last point back.
                self.symed.points.pop();
                self.symed.handles.pop();
            } else if z {
                self.library.undo();
                self.symed.set_selection(Vec::new());
            } else if y {
                self.library.redo();
                self.symed.set_selection(Vec::new());
            }
        }
        let (unsaved, written) = (self.library.unsaved(), self.library.written());
        let (can_undo, can_redo) = (self.library.can_undo(), self.library.can_redo());
        let project = &self.session.prj;
        let (prj, se) = (&mut self.library.prj, &mut self.symed);
        // A family or symbol that is gone: the first one there is.
        let valid = match &se.doc {
            Doc::Family(k) => families::get(prj, k).is_some(),
            Doc::Symbol(k) => prj.symbols.iter().any(|u| &u.key == k),
            // The start page: the library as a tree (R31.12).
            Doc::None => true,
        };
        if !valid {
            se.doc = prj.symbols.iter().find(|u| !drawings::is_drawing(&u.key)).map_or(Doc::None, |u| Doc::Symbol(u.key.clone()));
            se.row = Row::Base;
            se.hit = None;
        }
        let family = matches!(se.doc, Doc::Family(_));
        if !family {
            se.view = View::Schematic;
        }
        // ------------------------------------------------ ribbon (as the main window's)
        // Tabs of the ribbon (R31.13): Start always, Draw in a 2D drawing, 3D in the 3D view.
        let tab_id = egui::Id::unique("symed_ribbon_tab");
        let in_2d = se.doc != Doc::None && se.view != View::Model && se.row != Row::Family;
        let in_3d = family && se.view == View::Model && se.row != Row::Family;
        let mut tab: u8 = ui.data(|d| d.get_temp(tab_id)).unwrap_or(0);
        if (tab == 1 && !in_2d) || (tab == 2 && !in_3d) {
            tab = 0;
        }
        egui::Panel::top("symed_ribbon").resizable(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut tab, 0, tr("Start"));
                if in_2d {
                    ui.selectable_value(&mut tab, 1, tr("Draw"));
                }
                if in_3d {
                    ui.selectable_value(&mut tab, 2, tr("3D"));
                }
            });
            ui.horizontal_top(|ui| {
            if tab == 0 {
            ribbon_group(ui, tr("Device family or symbol"), |ui| {
                ui.vertical(|ui| {
                    // Chosen on the start page (Library) and by the path above the drawing.
                    let title = match &se.doc {
                        Doc::Family(k) => families::get(prj, k).map(families::title).unwrap_or_default(),
                        Doc::Symbol(k) => prj.symbols.iter().find(|u| &u.key == k).map(|u| u.name.clone()).unwrap_or_default(),
                        Doc::None => tr("Library").to_string(),
                    };
                    ui.strong(title);
                    if let Doc::Family(k) = &se.doc {
                        let o = families::library::origin(prj, project, k);
                        ui.label(RichText::new(o.describe()).weak().small()).on_hover_text(tr("Project › Use in the project puts the family of your library into the open project; Take from the project puts one of the project into your library"));
                    }

                    ui.horizontal(|ui| {
                        ui.menu_button(tr("New"), |ui| {
                            if ui.button(tr("Device family")).clicked() {
                                edits.push(Edit::NewFamily);
                                ui.close();
                            }
                            if ui.button(tr("Base family")).on_hover_text(tr("A family without variants of its own that other families build on (choose it as their base family on their main page)")).clicked() {
                                edits.push(Edit::NewBaseFamily);
                                ui.close();
                            }
                            // From the family shown: a copy, or one built on it.
                            let current = match &se.doc {
                                Doc::Family(k) => families::get(prj, k).map(families::title),
                                _ => None,
                            };
                            if ui.add_enabled(current.is_some(), egui::Button::new(tr("Copy of this device family"))).on_hover_text(tr("A new family with the variants, options, drawings and values of this one, to change")).clicked() {
                                edits.push(Edit::NewFamilyFrom(false));
                                ui.close();
                            }
                            if ui.add_enabled(current.is_some(), egui::Button::new(tr("Device family built on this one"))).on_hover_text(tr("A new family that inherits the variants, options and drawings of this one and adds its own")).clicked() {
                                edits.push(Edit::NewFamilyFrom(true));
                                ui.close();
                            }
                            ui.separator();
                            if ui.button(tr("Symbol")).clicked() {
                                edits.push(Edit::NewSymbol);
                                ui.close();
                            }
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
                        });

                        // Delete the family or symbol (a changed built-in family goes back to the built-in one).
                        let (label, can) = match &se.doc {
                            Doc::Family(k) if families::overrides_builtin(prj, k) => (tr("Reset to built-in"), true),
                            Doc::Family(k) => (tr("Delete"), !families::get(prj, k).is_some_and(|f| f.builtin)),
                            Doc::Symbol(_) => (tr("Delete"), true),
                            Doc::None => (tr("Delete"), false),
                        };
                        // Asked once more in its menu, so that a click by mistake deletes nothing.
                        ui.add_enabled_ui(can, |ui| {
                            ui.menu_button(label, |ui| {
                                let what = match &se.doc {
                                    Doc::Family(k) => families::get(prj, k).map(families::title).unwrap_or_default(),
                                    Doc::Symbol(k) => prj.symbols.iter().find(|u| &u.key == k).map(|u| u.name.clone()).unwrap_or_default(),
                                    Doc::None => String::new(),
                                };
                                let reset = matches!(&se.doc, Doc::Family(k) if families::overrides_builtin(prj, k));
                                ui.label(if reset { tr_fmt!("Reset {} to the built-in one?", what) } else { tr_fmt!("Delete {}?", what) });
                                ui.horizontal(|ui| {
                                    if icons::text_button(ui, Icon::Delete, label).clicked() {
                                        edits.push(Edit::Delete);
                                        ui.close();
                                    }
                                    if ui.button(tr("Cancel")).clicked() {
                                        ui.close();
                                    }
                                });
                            })
                            .response
                            .on_hover_text(tr("Deletes the family or symbol from the library (Ctrl+Z takes it back); a built-in family cannot be deleted"));
                        });

                    });
                });
            });
            ribbon_group(ui, tr("Library"), |ui| {
                if super::super::ribbon_ui::large_widget(ui, Icon::Save, tr("Save library"), false, true, false).on_hover_text(tr("Saves the families and symbols in the library of the user (independent of the project)")).clicked() {
                    action = Some(Action::Save);
                }
                ui.vertical(|ui| {
                    if icons::text_button(ui, Icon::Upload, tr("Import…")).on_hover_text(tr("Merge a symbol library file")).clicked() {
                        action = Some(Action::Import);
                    }
                    if ui.add_enabled_ui(!prj.symbols.is_empty(), |ui| icons::text_button(ui, Icon::Download, tr("Export…"))).inner.on_hover_text(tr("All user symbols as library file")).clicked() {
                        action = Some(Action::Export);
                    }
                    // Always the same row, so that the ribbon does not move when it changes.
                    ui.horizontal(|ui| {
                        if unsaved {
                            ui.colored_label(crate::style::lock(), tr("not saved"));
                        } else if written {
                            ui.weak(tr("saved"));
                        } else {
                            ui.weak(tr("saving …"));
                        }
                        if ui.add_enabled(unsaved, egui::Button::new(tr("Discard changes")).small()).on_hover_text(tr("Back to the library as last saved")).clicked() {
                            action = Some(Action::Discard);
                        }
                    });
                });
            });
            // Which view of a family: its overview (main page), a drawing, the 3D model.
            if family {
                ribbon_group(ui, tr("View of the family"), |ui| {
                    ui.vertical(|ui| {
                        if ui.add(egui::Button::selectable(se.row == Row::Family, tr("Overview"))).on_hover_text(tr("Name, base family, presets, values, product series and products")).clicked() {
                            se.row = Row::Family;
                            se.hit = None;
                        }
                        if ui.add(egui::Button::selectable(se.row != Row::Family && se.view != View::Model, tr("2D"))).on_hover_text(tr("The installation plan symbol and the schematic symbol")).clicked() {
                            if se.row == Row::Family {
                                se.row = Row::Base;
                            }
                            if se.view == View::Model {
                                se.view = View::Plan;
                            }
                            tab = 1;
                        }
                        if ui.add(egui::Button::selectable(se.row != Row::Family && se.view == View::Model, tr("3D"))).on_hover_text(tr("The 3D model and its bodies")).clicked() {
                            if matches!(se.row, Row::Family | Row::Base) {
                                se.row = match &se.doc {
                                    Doc::Family(k) => families::variants(prj, k).first().map_or(Row::Base, |(_, v)| Row::Variant(v.key.clone())),
                                    _ => Row::Base,
                                };
                            }
                            se.view = View::Model;
                            tab = 2;
                        }
                    });
                });
            }
            ribbon_group(ui, tr("Edit"), |ui| {
                if super::super::ribbon_ui::large_widget(ui, Icon::Undo, tr("Undo"), false, can_undo, false).on_hover_text(tr("Undo (Ctrl+Z)")).clicked() && can_undo {
                    action = Some(Action::Undo);
                }
                if super::super::ribbon_ui::large_widget(ui, Icon::Redo, tr("Redo"), false, can_redo, false).on_hover_text(tr("Redo (Ctrl+Y)")).clicked() && can_redo {
                    action = Some(Action::Redo);
                }
            });
            }
            // The drawing tools (in the 3D view there is nothing to draw).
            let drawing_view = se.view != View::Model && se.doc != Doc::None;
            if tab == 2 {
                ribbon_group(ui, tr("3D model"), |ui| {
                    ui.vertical(|ui| {
                        ui.weak(tr("The bodies of the family are listed beside the model: new box or cylinder, duplicate, delete, order and their settings."));
                    });
                });
            }
            if tab == 1 {
            ribbon_group(ui, tr("Draw"), |ui| {
                for (t, label, tip) in SymTool::ALL.iter().copied().filter(|(t, _, _)| t.large()) {
                    let tip = match t.key() {
                        Some((_, k)) => format!("{} ({k})", tr(tip)),
                        None => tr(tip).to_string(),
                    };
                    if super::super::ribbon_ui::large_widget(ui, t.icon(), &tool_title(label), se.tool == t, drawing_view, false).on_hover_text(tip).clicked() && drawing_view {
                        se.set_tool(t);
                    }
                }
                ui.vertical(|ui| {
                    for (t, label, tip) in SymTool::ALL.iter().copied().filter(|(t, _, _)| !t.large()) {
                        if ui.add_enabled(drawing_view, egui::Button::selectable(se.tool == t, tool_title(label))).on_hover_text(tr(tip)).clicked() {
                            se.set_tool(t);
                        }
                    }
                    grid_menu(ui, se);
                });
            });
            }
            if tab == 0 {
            ribbon_group(ui, tr("View"), |ui| {
                let shown = side_shows(se, SidePane::Settings);
                if super::super::ribbon_ui::large_widget(ui, Icon::Properties, tr("Settings"), shown, true, false).on_hover_text(tr("Properties of the family, of the chosen variant or option, of the symbol and of its selected element")).clicked() {
                    side_show(se, if shown && !se.side_float.contains(&SidePane::Settings) { SidePane::Options } else { SidePane::Settings });
                }
                if super::super::ribbon_ui::large_widget(ui, Icon::Help, tr("Help"), se.help, true, false).clicked() {
                    se.help = !se.help;
                }
                ui.vertical(|ui| {
                    ui.menu_button(tr("Project"), |ui| {
                        let doc = se.doc.clone();
                        if ui.add_enabled(doc != Doc::None, egui::Button::new(tr("Use in the project"))).on_hover_text(tr("Puts this family (with its base families and drawings) or this symbol into the open project; a version the project has is replaced")).clicked() {
                            action = Some(Action::Adopt(doc));
                            ui.close();
                        }
                        ui.menu_button(tr("Take from the project"), |ui| {
                            let mut any = false;
                            for f in &project.property_db.families {
                                any = true;
                                if ui.button(&f.name).clicked() {
                                    action = Some(Action::FromProject(Doc::Family(f.key.clone())));
                                    ui.close();
                                }
                            }
                            for u in project.symbols.iter().filter(|u| !drawings::is_drawing(&u.key)) {
                                any = true;
                                if ui.button(&u.name).clicked() {
                                    action = Some(Action::FromProject(Doc::Symbol(u.key.clone())));
                                    ui.close();
                                }
                            }
                            if !any {
                                ui.weak(tr("The project has no families or symbols of its own."));
                            }
                        });
                    });

                });
            });
            }
            });
        });
        ui.data_mut(|d| d.insert_temp(tab_id, tab));
        // Where the editor is (R31.14): Library › base family › family; a click on the
        // library goes back to the start page.
        egui::Panel::top("symed_breadcrumb").resizable(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.link(tr("Library")).on_hover_text(tr("Back to the start page: all families and symbols")).clicked() {
                    se.doc = Doc::None;
                    se.row = Row::Base;
                    se.hit = None;
                }
                let mut trail: Vec<(Doc, String)> = Vec::new();
                match &se.doc {
                    Doc::Family(k) => {
                        for f in families::lineage(prj, k).into_iter().rev() {
                            trail.push((Doc::Family(f.key.clone()), families::title(f)));
                        }
                    }
                    Doc::Symbol(k) => trail.extend(prj.symbols.iter().find(|u| &u.key == k).map(|u| (se.doc.clone(), u.name.clone()))),
                    Doc::None => {}
                }
                let n = trail.len();
                for (i, (doc, name)) in trail.into_iter().enumerate() {
                    ui.label("›");
                    if i + 1 == n {
                        ui.strong(name);
                    } else if ui.link(name).clicked() {
                        se.doc = doc;
                        se.row = Row::Family;
                        se.hit = None;
                    }
                }
            });
        });
        // The library's version of a built-in family was made from an earlier one: the
        // built-in family may draw and offer more (taken over or kept, asked once).
        if let Doc::Family(k) = &se.doc {
            if families::builtin_newer(prj, k) {
                egui::Panel::top("symed_newer").resizable(false).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(crate::style::lock(), tr("The built-in version of this device family is newer than the one in your library."));
                        if ui.button(tr("Take over built-in")).on_hover_text(tr("Replaces your version by the built-in family as it is now (its drawings are drawn anew; Ctrl+Z takes it back)")).clicked() {
                            edits.push(Edit::TakeBuiltin);
                        }
                        if ui.button(tr("Keep mine")).on_hover_text(tr("Keeps your version and does not ask again until the built-in family changes")).clicked() {
                            edits.push(Edit::KeepOwn);
                        }
                    });
                });
            }
        }
        let (vs, os) = members(prj, &se.doc);
        if !se.look.is_empty() && !vs.iter().any(|v| v.key == se.look) {
            se.look.clear();
        }
        se.shown.retain(|o| os.iter().any(|x| &x.key == o));
        let valid_row = match &se.row {
            Row::Family => family,
            Row::Base => true,
            Row::Variant(k) => vs.iter().any(|v| &v.key == k),
            Row::Option(k) => os.iter().any(|o| &o.key == k) || k.starts_with(lay::COUNT_ABOVE),
        };
        if !valid_row {
            se.row = Row::Base;
        }
        // An option is edited over a variant it is available for.
        if let Row::Option(k) = &se.row {
            let now = if se.look.is_empty() { vs.first().map(|v| v.key.as_str()).unwrap_or_default() } else { se.look.as_str() };
            if !offered(&os, k, now) {
                if let Some(v) = vs.iter().find(|v| offered(&os, k, &v.key)) {
                    se.look.clone_from(&v.key);
                }
            }
        }
        let look = if se.look.is_empty() { vs.first().map(|v| v.key.clone()).unwrap_or_default() } else { se.look.clone() };
        let current = drawing(prj, &se.doc, se.view);
        // Both drawings for the pictures in the lists (the edited one as it is edited below).
        // (in the 3D view neither drawing is edited: both are needed).
        let plan = if se.view == View::Plan { None } else { drawing(prj, &se.doc, View::Plan) };
        let schematic = if se.view == View::Schematic { None } else { drawing(prj, &se.doc, View::Schematic) };
        let mut edited = current.as_ref().map(|(u, _)| u.clone());
        let mut shown_now: Vec<String> = se.shown.clone();
        if let Row::Option(k) = &se.row {
            if !shown_now.contains(k) {
                shown_now.push(k.clone());
            }
        }
        // Options are drawn over the variants they are available for only.
        shown_now.retain(|o| offered(&os, o, &look));
        // What asked for the settings (a gear, a double click) shows them at the right.
        if se.props {
            side_show(se, SidePane::Settings);
            se.props = false;
        }
        let side = se.side_width.clamp(260.0, (ui.available_width() * 0.6).max(260.0));
        // The width is shared out once: a drawing taking what is left would widen a
        // floating window a little every frame.
        let left = (ui.available_width() - side - 40.0).max(320.0);
        ui.horizontal_top(|ui| {
            // ------------------------------------------------ drawing
            ui.vertical(|ui| {
                ui.set_width(left);
                match (&mut edited, se.view) {
                    // The main page of the family instead of a drawing.
                    _ if se.row == Row::Family => {
                        if let Doc::Family(k) = &se.doc {
                            family_page(ui, prj, project, k, (&vs, &os), &mut edits);
                        }
                    }
                    (Some(u), View::Plan | View::Schematic) => {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(se.view.title()).strong());
                            ui.separator();
                        });
                        let layer = layer_of(u, &se.row, &look);
                        // An option is seen over the variant looked at or over all of them at
                        // once (their union); a right click on their grey elements hides or
                        // changes them in the option.
                        let option = layer.filter(|i| u.layers[*i].role == LayerRole::Option);
                        if option.is_some() {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut se.union, tr("All variants")).on_hover_text(tr("Show the option over all variants at once (each element once), to hide or change their elements for it: right click on a grey element"));
                                let hidden = option.map_or(0, |i| u.layers[i].hides.len());
                                if hidden > 0 {
                                    ui.weak(tr_fmt!("Hidden by the option: {}", hidden));
                                    if ui.small_button(tr("Show them again")).clicked() {
                                        if let Some(i) = option {
                                            u.layers[i].hides.clear();
                                        }
                                    }
                                }
                            });
                        }
                        let keys: Vec<String> = u.layers.iter().filter(|l| l.role == LayerRole::Variant).map(|l| l.key.clone()).collect();
                        // The common graphics are edited on their own; an option over the variant
                        // looked at or all of them.
                        // An option is seen over the variants it is available for only.
                        let available: Option<Vec<String>> = match (&se.doc, &se.row) {
                            (Doc::Family(fk), Row::Option(o)) => families::options(prj, fk).into_iter().find(|(_, x)| &x.key == o).map(|(_, x)| x.variants.clone()).filter(|v| !v.is_empty()),
                            _ => None,
                        };
                        let variants: Vec<&str> = match (&se.row, option.is_some() && se.union) {
                            (Row::Base, _) => Vec::new(),
                            (_, true) => keys.iter().map(String::as_str).filter(|k| available.as_ref().is_none_or(|a| a.iter().any(|x| x == k))).collect(),
                            (_, false) => vec![look.as_str()],
                        };
                        // Every element has a name, and what the options hide or change
                        // points at it (also after elements were reordered).
                        u.name_elements();
                        let around = lay::around_of(&u.prims, &u.layers, layer, &variants, &shown_now);
                        let sources: Vec<Option<lay::Element>> = around.iter().map(|(e, _)| e.clone()).collect();
                        let mut under: Vec<Prim> = around.into_iter().map(|(_, q)| q).collect();
                        if se.row != Row::Base {
                            under.extend(pins_around(u, layer, &look, &shown_now));
                        }
                        let mut asked = None;
                        // What the option changes of the variants is on its layer while it is
                        // edited, after its own elements, to be moved, turned or given another
                        // line like them; the change is worked out from that afterwards.
                        let own = option.map(|i| {
                            let (base, layers) = (u.prims.clone(), u.layers.clone());
                            let changed: Vec<Prim> = layers[i].changes.iter().filter_map(|c| lay::element(&base, &layers, &c.element).map(|q| lay::apply(q, c))).collect();
                            u.layers[i].changes.retain(|c| lay::element(&base, &layers, &c.element).is_some());
                            let n = u.layers[i].prims.len();
                            u.layers[i].prims.extend(changed);
                            n
                        });
                        let ghosts = option.map(|_| Ghosts { sources: &sources, asked: &mut asked });
                        on_layer(layer, u, |u| canvas(ui, se, u, &under, ghosts));
                        // Elements deleted from the common graphics or a variant: what the
                        // options hide follows.
                        let deleted = std::mem::take(&mut se.deleted);
                        let key = match layer {
                            None => Some(String::new()),
                            Some(i) if u.layers[i].role == LayerRole::Variant => Some(u.layers[i].key.clone()),
                            Some(_) => None,
                        };
                        if let Some(key) = key {
                            for index in &deleted {
                                lay::deleted(&mut u.layers, &key, *index);
                            }
                        }
                        if let (Some(i), Some(n)) = (option, own) {
                            take_changes(u, i, n, &deleted, se);
                        }
                        // An element of a variant hidden or changed in the option.
                        if let (Some((e, change)), Some(i)) = (asked, option) {
                            if change {
                                if !u.layers[i].changes.iter().any(|c| c.element.same(&e)) {
                                    u.layers[i].changes.push(lay::Change { element: e, ..Default::default() });
                                }
                                // Chosen at once, to be moved or turned.
                                let k = u.layers[i].prims.len() + u.layers[i].changes.len() - 1;
                                se.set_selection(vec![Hit::Prim(k)]);
                            } else if !u.layers[i].hides.iter().any(|h| h.same(&e)) {
                                u.layers[i].hides.push(e);
                            }
                        }
                        ui.weak(tr("Wheel: zoom · right click: menu, while drawing cancel · Ctrl + click: several elements"));
                    }
                    _ if se.view == View::Model => {
                        ui.label(RichText::new(se.view.title()).strong());
                        let part = match &se.row {
                            Row::Variant(k) => vs.iter().find(|v| &v.key == k).map(|v| v.part.clone()),
                            Row::Option(k) => os.iter().find(|o| &o.key == k).map(|o| option_part(prj, &se.doc, o, &look)),
                            Row::Family | Row::Base => None,
                        }
                        .unwrap_or_default();
                        let found = installation::find_part(prj, &part);
                        // What the part is mounted on (rail, flush box, wall), shown with it
                        // and its origin, to be switched off.
                        let reference = found.and_then(openecraft_core::parts::reference::reference);
                        let shown_id = egui::Id::unique("symed_mounting_reference");
                        let mut shown = ui.data(|d| d.get_temp::<bool>(shown_id)).unwrap_or(true);
                        if let Some(r) = reference {
                            let what = match r {
                                openecraft_core::parts::reference::Reference::Rail => tr("Mounting rail TS35, as in the panel layout"),
                                openecraft_core::parts::reference::Reference::FlushBox => tr("Flush box in the wall"),
                                openecraft_core::parts::reference::Reference::Wall => tr("Wall (surface-mounted)"),
                            };
                            if ui.checkbox(&mut shown, tr_fmt!("Mounted on: {}", what)).on_hover_text(tr("Shows what the part is mounted on and the origin of its model (red x, green y, blue z): the point by which it is placed")).changed() {
                                ui.data_mut(|d| d.insert_temp(shown_id, shown));
                            }
                        }
                        // A family's own model: its bodies, edited beside the picture.
                        let made = match &se.doc {
                            Doc::Family(k) => {
                                let mut made = None;
                                ui.horizontal_top(|ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(340.0_f32.min(left / 2.0));
                                        let options: Vec<String> = se.shown.clone();
                                        made = bodies::panel(ui, prj, k, (&look, &options), &mut edits);
                                    });
                                });
                                made
                            }
                            _ => None,
                        };
                        let size = vec2(left, (ui.available_height() - 40.0).clamp(300.0, 900.0));
                        let boxed = found.filter(|p| p.model_3d.is_none()).and_then(|p| p.size_box());
                        match made.as_ref().or(found.and_then(|p| p.model_3d.as_deref())).or(boxed.as_ref()) {
                            Some(mesh) => {
                                let with = match (found, reference) {
                                    (Some(p), Some(r)) if shown => Some(openecraft_core::parts::reference::with_reference(p, mesh, r)),
                                    _ => None,
                                };
                                let mesh = with.as_ref().unwrap_or(mesh);
                                if !openecraft_canvas::panel_ui::mesh_view::mesh_view(ui, mesh, size) {
                                    openecraft_ui::part_editor::mesh_preview(ui, mesh, size);
                                }
                            }
                            None => {
                                let why = match (&se.row, found) {
                                    (Row::Base, _) => tr("The common graphics have no 3D model: it is that of the part of each variant.").to_string(),
                                    (_, None) if part.is_empty() => tr("No part yet: choose it in the settings (gear).").to_string(),
                                    (_, None) => tr_fmt!("Unknown part: {}", part),
                                    (_, Some(_)) => tr_fmt!("{} has no 3D model", part),
                                };
                                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                                ui.painter().rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
                                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, why, egui::FontId::proportional(14.0), ui.visuals().weak_text_color());
                            }
                        }
                        ui.weak(tr("The 3D model is that of the part of the variant; of an option that of the part the variant with the option comes to (else of its accessory). It cannot be changed per option here yet: choose the parts in the properties. Without a model the part is drawn as a box of its size."));
                    }
                    _ => {
                        library_page(ui, prj, project, se, &mut edits);
                    }
                }
            });
            if se.doc == Doc::None {
                return;
            }
            // The edge of the panel at the right: dragged, it widens or narrows it.
            let (edge, drag) = ui.allocate_exact_size(vec2(8.0, ui.available_height()), Sense::drag());
            let drag = drag.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            if drag.dragged() {
                se.side_width = (side - drag.drag_delta().x).clamp(260.0, 900.0);
            }
            let stroke = if drag.hovered() || drag.dragged() { ui.visuals().widgets.hovered.bg_stroke } else { ui.visuals().widgets.noninteractive.bg_stroke };
            ui.painter().vline(edge.center().x, edge.y_range(), stroke);
            // ------------------------------------------------ panel at the right
            ui.vertical(|ui| {
                ui.set_width(side);
                let ctx = ui.ctx().clone();
                let mut tree = std::mem::replace(&mut se.side_tree, egui_tiles::Tree::empty(egui::Id::unique("symed_side_swap")));
                let mut floating = std::mem::take(&mut se.side_float);
                let pictures = |ui: &mut egui::Ui, se: &mut SymbolEditor, row: Row, part: &str, variant: &str, options: &[String], edited: &Option<UserSymbol>| {
                    ui.horizontal(|ui| {
                        if family {
                            let on = se.row == row && se.view == View::Model;
                            if model_cell(ui, prj, part, on).clicked() {
                                se.row = row.clone();
                                se.view = View::Model;
                                if let Row::Variant(k) = &row {
                                    se.look.clone_from(k);
                                }
                            }
                        }
                        for view in [View::Plan, View::Schematic] {
                            if !family && view == View::Plan {
                                continue;
                            }
                            let u = match view {
                                _ if view == se.view => edited.as_ref(),
                                View::Plan => plan.as_ref().map(|(u, _)| u),
                                _ => schematic.as_ref().map(|(u, _)| u),
                            };
                            let (ghost, own) = match (u, &row) {
                                (Some(u), Row::Base) => (Vec::new(), u.prims.clone()),
                                (Some(u), _) => match layer_of(u, &row, variant) {
                                    Some(i) => (lay::around(&u.prims, &u.layers, Some(i), variant, options), lay::own(&u.prims, &u.layers, i)),
                                    None => (Vec::new(), lay::prims(&u.prims, &u.layers, variant, options).into_owned()),
                                },
                                (None, _) => (Vec::new(), Vec::new()),
                            };
                            // The connection points of the row: the common ones and those of its layers.
                            let mut pins: Vec<(P, String)> = u.map(|u| u.pins.iter().map(|x| (x.pos, x.label.clone())).collect()).unwrap_or_default();
                            if let (Some(u), false) = (u, row == Row::Base) {
                                pins.extend(lay::pins(&u.layers, variant, options).iter().map(|x| (x.pos, x.label.clone())));
                            }
                            if thumb(ui, (&ghost, &own), &pins, se.row == row && se.view == view, view.title()).clicked() {
                                if se.row != row || se.view != view {
                                    se.hit = None;
                                    se.start = None;
                                }
                                se.row = row.clone();
                                se.view = view;
                                if let Row::Variant(k) = &row {
                                    se.look.clone_from(k);
                                }
                            }
                        }
                    });
                };
                let mut draw = |ui: &mut egui::Ui, pane: SidePane, se: &mut SymbolEditor| match pane {
                SidePane::Settings => {
                    egui::ScrollArea::vertical().id_salt("symed_settings").auto_shrink([false, false]).show(ui, |ui| {
                        properties_window(ui, prj, se, &look, (&vs, &os), &mut edited, &mut edits);
                    });
                }
                SidePane::Options => {
                egui::ScrollArea::vertical().id_salt("symed_options").auto_shrink([false, false]).max_height((ui.available_height() - 32.0).max(60.0)).show(ui, |ui| {
                    if os.is_empty() {
                        ui.weak(tr("No options: what a device can be fitted with (USB, surge protection …), shown over every variant."));
                    }
                    // As the variants: the top one last, drawn over the others; where two
                    // change the same property of an element, it wins. The values of a
                    // parameter are layers in its folder (R31.4), dragged only inside it.
                    let mut order: Vec<usize> = Vec::new();
                    for n in (0..os.len()).rev() {
                        if order.contains(&n) {
                            continue;
                        }
                        let g = &os[n].group;
                        order.extend((0..=n).rev().filter(|m| *m == n || (!g.is_empty() && &os[*m].group == g)));
                    }
                    let family_key = match &se.doc {
                        Doc::Family(k) => Some(k.clone()),
                        _ => None,
                    };
                    let mut folder = String::new();
                    for n in order {
                        let o = &os[n];
                        if o.group != folder {
                            folder.clone_from(&o.group);
                            if !folder.is_empty() {
                                let id = ui.make_persistent_id(("symed_folder", &folder));
                                let open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(true);
                                ui.horizontal(|ui| {
                                    if ui.add(egui::Button::new(if open { "⏷" } else { "▶" }).small().frame(false)).on_hover_text(tr("Show or hide the values of the parameter")).clicked() {
                                        ui.data_mut(|d| d.insert_temp(id, !open));
                                    }
                                    ui.strong(families::translated(&folder));
                                    if let Some(f) = family_key.as_deref().and_then(|k| families::get(prj, k)) {
                                        let mut only_one = !families::together_groups(prj, &f.key).contains(&folder);
                                        let own = !o.inherited;
                                        if ui.add_enabled(own, egui::Checkbox::new(&mut only_one, tr("Exclude each other"))).on_hover_text(tr("Only one value of the parameter at a time (a choice); off: each value is yes or no")).changed() {
                                            let mut f = families::editable(f);
                                            f.together.retain(|g| g != &folder);
                                            if !only_one {
                                                f.together.push(folder.clone());
                                            }
                                            edits.push(Edit::Family(Box::new(f)));
                                        }
                                    }
                                });
                                if !open {
                                    continue;
                                }
                            }
                        } else if !folder.is_empty() && !ui.data(|d| d.get_temp::<bool>(ui.make_persistent_id(("symed_folder", &folder)))).unwrap_or(true) {
                            continue;
                        }
                        let row = Row::Option(o.key.clone());
                        let indent = if o.group.is_empty() { 0 } else { 14 };
                        let (_, dropped) = ui.dnd_drop_zone::<OptionDrag, ()>(egui::Frame::NONE.inner_margin(egui::Margin { left: indent, ..Default::default() }), |ui| {
                        let (chosen, ()) = card(ui, se.row == row, side - 16.0, |ui| {
                            ui.horizontal(|ui| {
                                if !o.inherited {
                                    ui.dnd_drag_source(ui.scope_id().with(("symed_drag_option", &o.key)), OptionDrag(o.key.clone()), |ui| {
                                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                        icons::paint(ui.painter(), r, Icon::Move, ui.visuals().weak_text_color());
                                    })
                                    .response
                                    .on_hover_text(tr("Drag to change the order: options above win where they change the same"));
                                }
                                let mut on = se.shown.contains(&o.key);
                                if ui.checkbox(&mut on, "").on_hover_text(tr("Show the option in the drawing")).changed() {
                                    if on {
                                        se.shown.push(o.key.clone());
                                    } else {
                                        se.shown.retain(|x| x != &o.key);
                                    }
                                }
                                if name_field(ui, se, &row, &o.name, !o.inherited, &mut edits) {
                                    se.row = row.clone();
                                    se.hit = None;
                                }
                                ui.weak(if o.change { tr("Change") } else { tr("Addition") });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if icons::button(ui, Icon::Settings, tr("Settings of the option: name, kind, mark, accessory, the variants it fits")).clicked() {
                                        se.row = row.clone();
                                        se.props = true;
                                        se.hit = None;
                                    }
                                    if ui.add_enabled(!o.inherited && n > 0, egui::Button::new("⏷").small()).on_hover_text(tr("Move down: options above it win where they change the same")).clicked() {
                                        edits.push(Edit::MoveOption(o.key.clone(), false));
                                    }
                                    if ui.add_enabled(!o.inherited && n + 1 < os.len(), egui::Button::new("⏶").small()).on_hover_text(tr("Move up: it wins over the options below where they change the same")).clicked() {
                                        edits.push(Edit::MoveOption(o.key.clone(), true));
                                    }
                                });
                            });
                            let over = if offered(&os, &o.key, &look) { look.clone() } else { vs.iter().find(|v| offered(&os, &o.key, &v.key)).map_or_else(|| look.clone(), |v| v.key.clone()) };
                            let part = option_part(prj, &se.doc, o, &over);
                            pictures(ui, se, row.clone(), &part, &over, std::slice::from_ref(&o.key), &edited);
                        });
                        if chosen && se.row != row {
                            se.row = row.clone();
                            se.hit = None;
                        }
                        });
                        // Only inside its folder: a value of another parameter stays where it is.
                        let same_folder = |k: &str| os.iter().find(|x| x.key == k).is_some_and(|x| x.group == o.group);
                        if let Some(k) = dropped.filter(|k| k.0 != o.key && same_folder(&k.0)) {
                            edits.push(Edit::MoveOptionTo(k.0.clone(), n));
                        }
                    }
                });
                // The layers drawn by the number (R31.4, R31.7): a folder of their own.
                if let Some(u) = edited.as_ref() {
                    let counted: Vec<(String, String)> = u.layers.iter().filter(|l| drawings::is_count_layer(l) && l.variant.is_empty()).map(|l| (l.key.clone(), l.name.clone())).collect();
                    if !counted.is_empty() {
                        let name = match &se.doc {
                            Doc::Family(k) => families::count_of(prj, k).map(|(n, _)| n),
                            _ => None,
                        };
                        ui.strong(name.unwrap_or_else(|| tr("Number of pieces").to_string())).on_hover_text(tr("Layers drawn by the number of the device: count>1 from two on"));
                        for (key, name) in counted {
                            let row = Row::Option(key.clone());
                            ui.horizontal(|ui| {
                                ui.add_space(14.0);
                                if ui.selectable_label(se.row == row, format!("{name}  ({key})")).clicked() {
                                    se.row = row.clone();
                                    se.look = vs.iter().find(|v| v.key.parse::<u32>().is_ok_and(|n| n > 1)).map_or_else(|| se.look.clone(), |v| v.key.clone());
                                    se.hit = None;
                                }
                            });
                        }
                    }
                }
                ui.horizontal(|ui| {
                    if icons::text_button(ui, Icon::Plus, tr("New option")).clicked() {
                        edits.push(Edit::AddOption);
                    }
                    let sel = matches!(&se.row, Row::Option(k) if os.iter().any(|o| &o.key == k && !o.inherited));
                    if ui.add_enabled(sel, egui::Button::new(tr("Delete"))).clicked() {
                        edits.push(Edit::Remove(se.row.clone()));
                    }
                });
                }
                SidePane::Variants => {
                egui::ScrollArea::vertical().id_salt("symed_variants").auto_shrink([false, false]).max_height((ui.available_height() - 32.0).max(60.0)).show(ui, |ui| {
                    // The top variant first, as layers in a drawing program: each one is
                    // drawn over those under it. Dragged by its handle onto another one, it
                    // takes that one's place.
                    for (i, v) in vs.iter().enumerate().rev() {
                        let row = Row::Variant(v.key.clone());
                        let (_, dropped) = ui.dnd_drop_zone::<String, ()>(egui::Frame::NONE, |ui| {
                            let (chosen, ()) = card(ui, se.row == row, side - 16.0, |ui| {
                                ui.horizontal(|ui| {
                                    if !v.inherited {
                                        ui.dnd_drag_source(ui.scope_id().with(("symed_drag", &v.key)), v.key.clone(), |ui| {
                                            let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                            icons::paint(ui.painter(), r, Icon::Move, ui.visuals().weak_text_color());
                                        })
                                        .response
                                        .on_hover_text(tr("Drag to change the order"));
                                    }
                                    if name_field(ui, se, &row, &v.name, !v.inherited, &mut edits) {
                                        se.row = row.clone();
                                        se.look = v.key.clone();
                                        se.hit = None;
                                    }
                                    // What it builds on, in either drawing.
                                    let mut on: Vec<String> = Vec::new();
                                    for u in [edited.as_ref(), plan.as_ref().map(|(u, _)| u), schematic.as_ref().map(|(u, _)| u)].into_iter().flatten() {
                                        if let Some(l) = u.layers.iter().find(|l| l.role == LayerRole::Variant && l.key == v.key) {
                                            for b in lay::bases(l) {
                                                let n = vs.iter().find(|x| x.key == b).map_or(b.clone(), |x| x.name.clone());
                                                if !on.contains(&n) {
                                                    on.push(n);
                                                }
                                            }
                                        }
                                    }
                                    // In the order of the list, shortened before the buttons.
                                    on.sort_by_key(|n| vs.iter().position(|x| &x.name == n));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if icons::button(ui, Icon::Settings, tr("Settings of the variant: name, part, what it inherits from")).clicked() {
                                            se.row = row.clone();
                                            se.look = v.key.clone();
                                            se.props = true;
                                            se.hit = None;
                                        }
                                        if ui.add_enabled(!v.inherited && i > 0, egui::Button::new("⏷").small()).on_hover_text(tr("Move down")).clicked() {
                                            edits.push(Edit::Move(v.key.clone(), false));
                                        }
                                        if ui.add_enabled(!v.inherited && i + 1 < vs.len(), egui::Button::new("⏶").small()).on_hover_text(tr("Move up")).clicked() {
                                            edits.push(Edit::Move(v.key.clone(), true));
                                        }
                                        if !on.is_empty() {
                                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                                let text = RichText::new(tr_fmt!("Builds on {}", on.join(", "))).color(ui.visuals().weak_text_color());
                                                ui.add(egui::Label::new(text).truncate()).on_hover_text(tr("What the variants under it draw shows through; it draws only what it adds (gear: Inherits from)"));
                                            });
                                        }
                                    });
                                });
                                let fitting: Vec<String> = se.shown.iter().filter(|o| offered(&os, o, &v.key)).cloned().collect();
                                pictures(ui, se, row.clone(), &v.part, &v.key, &fitting, &edited);
                            });
                            if chosen && se.row != row {
                                se.row = row.clone();
                                se.look = v.key.clone();
                                se.hit = None;
                            }
                        });
                        if let Some(k) = dropped.filter(|k| **k != v.key) {
                            edits.push(Edit::MoveTo(k.to_string(), i));
                        }
                    }
                    let (chosen, ()) = card(ui, se.row == Row::Base, side - 16.0, |ui| {
                        ui.horizontal(|ui| {
                            let text = if se.row == Row::Base { RichText::new(tr("Common graphics")).strong() } else { RichText::new(tr("Common graphics")) };
                            ui.label(text).on_hover_text(tr("What every variant shows; the variants are drawn over it"));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icons::button(ui, Icon::Settings, tr("Settings of the family and of the symbol")).clicked() {
                                    se.row = Row::Base;
                                    se.props = true;
                                    se.hit = None;
                                }
                            });
                        });
                        pictures(ui, se, Row::Base, "", "", &[], &edited);
                    });
                    if chosen && se.row != Row::Base {
                        se.row = Row::Base;
                        se.hit = None;
                    }
                });
                ui.horizontal(|ui| {
                    if icons::text_button(ui, Icon::Plus, tr("New variant")).clicked() {
                        edits.push(Edit::AddVariant);
                    }
                    let sel = matches!(&se.row, Row::Variant(k) if vs.iter().any(|v| &v.key == k && !v.inherited));
                    if ui.add_enabled(sel, egui::Button::new(tr("Delete"))).clicked() {
                        edits.push(Edit::Remove(se.row.clone()));
                    }
                });
                }
                };
                // The panes in their tabs, to be dragged into other places of the panel,
                // split or floated (the pane menu of a tab bar).
                let mut request = {
                    let mut pane_draw = |ui: &mut egui::Ui, pane: SidePane| draw(ui, pane, &mut *se);
                    let mut behavior = SideTabs { draw: &mut pane_draw, request: None };
                    let height = ui.available_height().max(200.0);
                    ui.allocate_ui(vec2(side, height), |ui| tree.ui(&mut behavior, ui));
                    behavior.request
                };
                // Floating panes: windows inside the editor, docked back by a button.
                let mut dock_back = None;
                for (n, pane) in floating.iter().copied().enumerate() {
                    let mut open = true;
                    let at = ui.max_rect().left_top() + vec2(-380.0, 40.0 + 30.0 * n as f32);
                    egui::Window::new(tr(pane.title())).id(egui::Id::unique(("symed_float", n))).open(&mut open).collapsible(false).order(egui::Order::Foreground).default_pos(at).default_width(340.0).max_width(520.0).resizable(true).show(&ctx, |ui| {
                        if icons::text_button(ui, Icon::Panes, tr("Dock")).on_hover_text(tr("Back into the panel at the right")).clicked() {
                            dock_back = Some(pane);
                        }
                        ui.separator();
                        ui.allocate_ui(vec2(ui.available_width(), 560.0), |ui| draw(ui, pane, &mut *se));
                    });
                    if !open {
                        dock_back = Some(pane);
                    }
                }
                if let Some(pane) = dock_back {
                    floating.retain(|p| *p != pane);
                    side_add(&mut tree, pane);
                    tree.make_active(|_, t| matches!(t, egui_tiles::Tile::Pane(p) if *p == pane));
                }
                match request.take() {
                    Some(SideRequest::Float(pane)) => {
                        if let Some(id) = tree.tiles.find_pane(&pane) {
                            tree.remove_recursively(id);
                            floating.push(pane);
                        }
                    }
                    Some(SideRequest::Split(pane, dir)) => side_split(&mut tree, pane, dir),
                    Some(SideRequest::Help) => se.help = true,
                    Some(SideRequest::Close) => se.side_closed = true,
                    None => {}
                }
                // Every pane somewhere: one closed by emptying its tabs comes back.
                for pane in [SidePane::Options, SidePane::Variants, SidePane::Settings] {
                    if tree.tiles.find_pane(&pane).is_none() && !floating.contains(&pane) && !(pane == SidePane::Settings && se.side_closed) {
                        side_add(&mut tree, pane);
                    }
                }
                se.side_tree = tree;
                se.side_float = floating;
            });
        });
        if se.help {
            let mut open = true;
            help_window(ctx, &mut open);
            se.help = open;
        }
        // ------------------------------------------------ apply
        if let (Some((orig, have)), Some(u)) = (&current, &edited) {
            if u != orig {
                if let Doc::Family(k) = &se.doc {
                    if !have {
                        if let Some(which) = se.view.drawing() {
                            let _ = drawings::ensure(prj, k, which, &installation::current_drawing_of(which));
                        }
                    }
                }
                if let Some(x) = prj.symbols.iter_mut().find(|x| x.key == u.key) {
                    *x = u.clone();
                }
            }
        }
        let mut message = None;
        for e in edits {
            if let Err(m) = apply(prj, se, e) {
                message = Some(m);
            }
        }
        if let Some(m) = message {
            self.notify(ctx, m);
        }
        // ------------------------------------------------ question when saving
        if let Some(asked) = self.library.asking.clone() {
            let mut cancel = false;
            egui::Window::new(tr("Save changed families")).collapsible(false).resizable(false).min_width(480.0).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
                ui.label(tr("The open project uses changed families on these devices:"));
                egui::ScrollArea::vertical().max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
                for (k, devices) in &asked {
                    let name = families::get(&self.library.prj, k).map(families::title).unwrap_or_else(|| k.clone());
                    ui.label(RichText::new(name).strong());
                    for a in devices {
                        match a.pins {
                            Some((before, after)) if after < before => {
                                ui.colored_label(crate::style::lock(), tr_fmt!("{}: {} instead of {} connection points – connections at the points that go are lost", a.tag, after, before));
                            }
                            Some((before, after)) => {
                                ui.label(tr_fmt!("{}: {} instead of {} connection points", a.tag, after, before));
                            }
                            None => {
                                ui.label(format!("  {}", a.tag));
                            }
                        }
                    }
                }
                });
                ui.add_space(6.0);
                ui.label(tr("Replace them in the project (the devices are drawn anew), or keep the changes as copies of the families and leave the project as it is?"));
                ui.horizontal(|ui| {
                    if ui.button(tr("Replace in the project")).clicked() {
                        action = Some(Action::Answer(true));
                    }
                    if ui.button(tr("Keep as family copies")).clicked() {
                        action = Some(Action::Answer(false));
                    }
                    if ui.button(tr("Cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
            if cancel {
                self.library.asking = None;
            }
        }
        if std::mem::take(&mut self.symed.pick_picture) {
            self.io.open(ctx, Purpose::SymbolPicture);
        }
        match action {
            Some(Action::Import) => {
                self.symed.into_library = true;
                self.io.open(ctx, Purpose::Symbols);
            }
            Some(Action::Export) => {
                let lib = SymbolLibrary { symbols: self.library.prj.symbols.to_vec() };
                let json = serde_json::to_string_pretty(&lib).unwrap_or_default();
                self.export(ctx, "symbols.json".into(), (tr("OpenECraft symbol library"), "json"), json);
            }
            Some(Action::Adopt(doc)) => {
                let lib = &self.library.prj;
                match doc {
                    Doc::Family(k) => {
                        families::library::adopt(self.session.prj.legacy_mut(), lib, &k);
                    }
                    Doc::Symbol(k) => {
                        if let Some(u) = lib.symbols.iter().find(|u| u.key == k).cloned() {
                            self.session.prj.legacy_mut().symbols.retain(|x| x.key != k);
                            self.session.prj.legacy_mut().symbols.push(u);
                        }
                    }
                    Doc::None => {}
                }
                self.notify(ctx, tr("Taken into the project"));
            }
            Some(Action::FromProject(doc)) => {
                match &doc {
                    Doc::Family(k) => {
                        families::library::adopt(&mut self.library.prj, &self.session.prj, k);
                    }
                    Doc::Symbol(k) => {
                        if let Some(u) = self.session.prj.symbols.iter().find(|u| &u.key == k).cloned() {
                            self.library.prj.symbols.retain(|x| &x.key != k);
                            self.library.prj.symbols.push(u);
                        }
                    }
                    Doc::None => {}
                }
                self.symed.doc = doc;
                self.symed.row = Row::Base;
            }
            Some(Action::Save) => self.library.save(&self.session.prj),
            Some(Action::Undo) => {
                self.library.undo();
                self.symed.set_selection(Vec::new());
            }
            Some(Action::Redo) => {
                self.library.redo();
                self.symed.set_selection(Vec::new());
            }
            Some(Action::Discard) => {
                self.library.discard();
                self.symed.hit = None;
            }
            Some(Action::Answer(replace)) => {
                let keys: Vec<String> = self.library.asking.iter().flatten().map(|(k, _)| k.clone()).collect();
                self.library.answer(replace);
                // The devices of the open project are drawn with the new version.
                if replace {
                    let n: usize = keys.iter().map(|k| installation::replace_family(self.session.prj.legacy_mut(), &self.library.prj, k)).sum();
                    self.notify(ctx, tr_fmt!("Saved; {} devices of the project drawn anew", n));
                }
            }
            None => {}
        }
        let busy = self.symed.busy();
        self.library.track(busy);
    }
}

impl App {
    /// The question when the editor is closed with unsaved changes: save them, discard
    /// them, or stay in the editor. Saving may ask about the project first; the editor
    /// closes once the library is saved.
    pub(in crate::app) fn symbol_editor_closing(&mut self, ctx: &egui::Context) {
        if !self.symed.closing {
            return;
        }
        if self.library.asking.is_some() {
            return;
        }
        if !self.library.unsaved() {
            self.symed.closing = false;
            self.symed.open = false;
            return;
        }
        let mut choice = None;
        egui::Modal::new(egui::Id::unique("symed_closing")).show(ctx, |ui| {
            ui.label(RichText::new(tr("Close the symbol editor")).strong());
            ui.label(tr("The library has changes that are not saved."));
            ui.horizontal(|ui| {
                if ui.button(tr("Save library")).clicked() {
                    choice = Some(0);
                }
                if ui.button(tr("Discard changes")).clicked() {
                    choice = Some(1);
                }
                if ui.button(tr("Cancel")).clicked() {
                    choice = Some(2);
                }
            });
        });
        match choice {
            Some(0) => self.library.save(&self.session.prj),
            Some(1) => {
                self.library.discard();
                self.symed.closing = false;
                self.symed.open = false;
            }
            Some(2) => self.symed.closing = false,
            _ => {}
        }
    }
}

/// The window with the properties of the family or symbol, of the edited row, of the
/// drawing and of its selected element.
/// The settings of layer `l` for families with a number: repeated per outlet with the
/// distance between two, growing with the number.
fn per_number(ui: &mut egui::Ui, l: &mut SymbolLayer) {
    ui.label(RichText::new(tr("Per number")).strong()).on_hover_text(tr("For device families with a number (socket outlets with several outlets)"));
    let row = |ui: &mut egui::Ui, value: &mut Option<P>, label: String, hint: String| {
        ui.horizontal(|ui| {
            let mut on = value.is_some();
            if ui.checkbox(&mut on, label).on_hover_text(hint).changed() {
                *value = on.then_some(P { x: 5.0, y: 0.0 });
            }
            if let Some(v) = value.as_mut() {
                ui.label("x");
                ui.add(egui::DragValue::new(&mut v.x).speed(0.1));
                ui.label("y");
                ui.add(egui::DragValue::new(&mut v.y).speed(0.1));
            }
        });
    };
    row(ui, &mut l.repeat, tr("Repeat for each").to_string(), tr("The layer is drawn once for each of the number, each copy moved by this distance").to_string());
    row(ui, &mut l.grow, tr("Grows with the number").to_string(), tr("Points right of (above) the origin of the symbol move by this distance for each one more").to_string());
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn properties_window(ui: &mut egui::Ui, prj: &Project, se: &mut SymbolEditor, look: &str, (vs, os): (&[Member], &[Member]), edited: &mut Option<UserSymbol>, edits: &mut Vec<Edit>) {
    // A grey element of a variant picked while an option is edited: what the option
    // can do with it.
    if let (Some(e), Row::Option(_)) = (se.ghost_pick.clone(), &se.row) {
        let from = if e.layer.is_empty() { tr("Common graphics").to_string() } else { tr_fmt!("Variant {}", vs.iter().find(|v| v.key == e.layer).map_or(e.layer.clone(), |v| v.name.clone())) };
        ui.label(RichText::new(tr("Element of a variant")).strong());
        ui.weak(from);
        ui.horizontal(|ui| {
            if ui.button(tr("Hide in this option")).on_hover_text(tr("The element of the variant (or of the common graphics) is not drawn while the option is chosen")).clicked() {
                se.ghost_ask = Some(false);
            }
            if ui.button(tr("Change in this option")).on_hover_text(tr("A copy on the layer of the option takes its place while the option is chosen: move or change it there")).clicked() {
                se.ghost_ask = Some(true);
            }
        });
        section(ui);
    }
    // A selected element first: what was just drawn or clicked is changed here.
    if let (Some(u), Some(hit)) = (edited.as_mut(), se.hit) {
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
                change_properties(ui, &mut u.layers[i], j, &from, original.as_ref());
                if !below.is_empty() {
                    ui.weak(tr_fmt!("Overrides {} where they change the same", below.join(", ")));
                }
                if !above.is_empty() {
                    ui.colored_label(crate::style::lock(), tr_fmt!("Overridden by {} where they change the same", above.join(", ")));
                }
            }
            _ => {
                ui.label(RichText::new(tr("Selected element")).strong());
                on_layer(layer, u, |u| element_properties(ui, prj, se, u));
            }
        }
        section(ui);
    }
    // A layer drawn once per outlet or growing with the number (R31.5).
    if let Some(u) = edited.as_mut() {
        if let Some(i) = layer_of(u, &se.row, look).filter(|_| matches!(se.row, Row::Variant(_) | Row::Option(_))) {
            per_number(ui, &mut u.layers[i]);
            section(ui);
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
            let before = families::editable(f);
            let mut f = before.clone();
            if matches!(se.row, Row::Family | Row::Base) {
                ui.weak(tr("The settings of the device family (name, base, product series, presets, values, products) are in its overview: View of the family › Overview."));
            }
            section(ui);
            let row = se.row.clone();
            match &row {
                Row::Variant(v) => {
                    if let Some(i) = f.variants.iter().position(|x| &x.key == v) {
                        ui.label(RichText::new(tr_fmt!("Variant {}", f.variants[i].name)).strong());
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
                        section(ui);
                        ui.label(RichText::new(tr("Inherits from")).strong()).on_hover_text(tr("The variants under this one whose drawing it takes over and adds to, for each drawing on its own; none ticked: only the common graphics"));
                        // One block per drawing, set apart by lines.
                        for view in [View::Plan, View::Schematic] {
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
                            subsection(ui);
                        }
                        egui::Grid::new("symed_inherit_3d").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                            ui.label(tr("3D model"));
                            ui.weak(tr("the model of the part of the variant"));
                            ui.end_row();
                        });
                        section(ui);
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
                            ui.text_edit_singleline(&mut f.options[i].group).on_hover_text(tr("Options of one group exclude each other (the colours of a range): choosing one takes the others off. Empty: none"));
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
                        section(ui);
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
                edits.push(Edit::Family(Box::new(f)));
            }
            if families::overrides_builtin(prj, k) || !families::get(prj, k).is_some_and(|f| f.builtin) {
                section(ui);
                if ui.button(if families::overrides_builtin(prj, k) { tr("Reset to built-in") } else { tr("Delete device family") }).clicked() {
                    edits.push(Edit::Delete);
                }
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
                    section(ui);
                }
            }
        }
        Doc::None => return,
    }
    if let Some(u) = edited.as_mut() {
        section(ui);
        ui.collapsing(tr("Symbol"), |ui| {
            symbol_properties(ui, prj, u);
            for msg in symlib::problems(u) {
                ui.colored_label(crate::style::lock(), format!("⚠ {msg}"));
            }
            if matches!(se.doc, Doc::Symbol(_)) {
                ui.horizontal(|ui| {
                    if ui.button(tr("Duplicate")).clicked() {
                        edits.push(Edit::Duplicate);
                    }
                    if icons::text_button(ui, Icon::Delete, tr("Delete")).clicked() {
                        edits.push(Edit::Delete);
                    }
                });
            }
        });
        // The selected element is shown first (above).
        if se.hit.is_none() {
            let layer = layer_of(u, &se.row, look);
            egui::CollapsingHeader::new(tr("Selected element")).default_open(true).show(ui, |ui| {
                on_layer(layer, u, |u| element_properties(ui, prj, se, u));
            });
        }
    }
}

/// The values of properties a family, variant or option sets (`own`), with those it takes
/// over from above (`above`, grey, with where they come from): a value set here goes over
/// the one above, a click takes it back.
fn values_section(ui: &mut egui::Ui, prj: &Project, own: &mut std::collections::BTreeMap<String, String>, above: &std::collections::BTreeMap<String, (String, families::ValueFrom)>, (family, salt): (&str, &str)) {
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
fn change_properties(ui: &mut egui::Ui, l: &mut SymbolLayer, j: usize, variant: &str, original: Option<&Prim>) {
    ui.label(RichText::new(tr("Changed in this option")).strong()).on_hover_text(tr("An element of a variant (or of the common graphics) the option draws changed: moved, turned or with another line. Changes of the element itself carry over."));
    let ch = &mut l.changes[j];
    let from = if ch.element.layer.is_empty() { tr("Common graphics").to_string() } else { tr_fmt!("Variant {}", variant) };
    ui.weak(from);
    let base_style = original.and_then(super::line_style);
    let base_fill = match original {
        Some(Prim::Poly { fill, .. } | Prim::Path { fill, .. } | Prim::Curve { fill, .. } | Prim::Circle { fill, .. }) => Some(*fill),
        _ => None,
    };
    // A button that takes one property back, or a weak note that it is the variant's.
    let back = |ui: &mut egui::Ui, own: bool| -> bool {
        if own {
            icons::button(ui, Icon::Undo, tr("As in the variant again")).clicked()
        } else {
            ui.weak(tr("as in the variant"));
            false
        }
    };
    let mut drop = false;
    egui::Grid::new("symed_change").num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Moved by"));
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut ch.shift.x).speed(0.1).prefix("x ").suffix(" mm"));
            ui.add(egui::DragValue::new(&mut ch.shift.y).speed(0.1).prefix("y ").suffix(" mm"));
        });
        if back(ui, ch.shift.x != 0.0 || ch.shift.y != 0.0) {
            ch.shift = P::default();
        }
        ui.end_row();
        let (mut turn, mut size) = (ch.turn(), ch.size() * 100.0);
        ui.label(tr("Turned by"));
        let t = ui.add(egui::DragValue::new(&mut turn).speed(1.0).range(-360.0..=360.0).clamp_existing_to_range(false).suffix(" °")).changed();
        let turn_back = back(ui, turn.abs() > 1e-3);
        ui.end_row();
        ui.label(tr("Size"));
        let z = ui.add(egui::DragValue::new(&mut size).speed(1.0).range(5.0..=1000.0).clamp_existing_to_range(false).suffix(" %")).changed();
        let size_back = back(ui, (size - 100.0).abs() > 1e-2);
        ui.end_row();
        if t || z || turn_back || size_back {
            ch.set_turn_size(if turn_back { 0.0 } else { turn }, if size_back { 1.0 } else { size / 100.0 });
        }
        if let Some(base) = base_style {
            let mut st = ch.style.unwrap_or(base);
            ui.label(tr("Line width"));
            ui.horizontal(|ui| {
                let mut standard = st.width <= 0.0;
                if ui.checkbox(&mut standard, tr("Default width")).changed() {
                    st.width = if standard { 0.0 } else { 0.35 };
                }
                if !standard {
                    ui.add(egui::DragValue::new(&mut st.width).speed(0.01).range(0.05..=5.0).clamp_existing_to_range(false).suffix(" mm"));
                }
            });
            if back(ui, st.width != base.width) {
                st.width = base.width;
            }
            ui.end_row();
            ui.label(tr("Line type"));
            egui::ComboBox::from_id_salt("symed_change_dash").selected_text(super::dash_name(st.dash)).show_ui(ui, |ui| {
                for d in symbols::Dash::ALL {
                    ui.selectable_value(&mut st.dash, d, super::dash_name(d));
                }
            });
            if back(ui, st.dash != base.dash) {
                st.dash = base.dash;
            }
            ui.end_row();
            ch.style = (st != base).then_some(st);
        }
        if let Some(base) = base_fill {
            let mut f = ch.fill.unwrap_or(base);
            ui.label(tr("Filled"));
            ui.add(egui::Checkbox::without_text(&mut f));
            if back(ui, f != base) {
                f = base;
            }
            ui.end_row();
            ch.fill = (f != base).then_some(f);
        }
    });
    if ui.button(tr("Remove the change")).on_hover_text(tr("The element is drawn as in the variant while the option is chosen")).clicked() {
        drop = true;
    }
    if drop {
        l.changes.remove(j);
    }
}

/// After an option layer `i` (with `n` elements of its own) was edited with the elements
/// it changes behind its own ones: the changes are worked out from them again (those
/// deleted go), elements drawn new meanwhile join its own, and the selection follows.
fn take_changes(u: &mut UserSymbol, i: usize, n: usize, deleted: &[usize], se: &mut SymbolEditor) {
    let own_gone = deleted.iter().filter(|d| **d < n).count();
    let mut gone: Vec<usize> = deleted.iter().filter(|d| **d >= n).map(|d| d - n).collect();
    gone.sort_unstable_by(|a, b| b.cmp(a));
    for j in gone {
        if j < u.layers[i].changes.len() {
            u.layers[i].changes.remove(j);
        }
    }
    let base = n - own_gone;
    let count = u.layers[i].changes.len();
    let (prims, layers) = (u.prims.clone(), u.layers.clone());
    for j in 0..count {
        let (Some(edited), Some(original)) = (layers[i].prims.get(base + j), lay::element(&prims, &layers, &layers[i].changes[j].element)) else { continue };
        if let Some(mut ch) = lay::fit(original, edited) {
            ch.element = layers[i].changes[j].element.clone();
            u.layers[i].changes[j] = ch;
        }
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

/// The help of the editor: what device families, layers, options and properties are and
/// the keys of drawing.
fn help_window(ctx: &egui::Context, open: &mut bool) {
    const PARTS: [(&str, &str); 9] = [
        (tr_const!("Device families"), tr_const!("A family is one thing in all its forms: the variants (single, double … socket outlet) and the options (hinged lid, USB charger). What is set for the family (the card Common graphics, gear) holds for all of them.")),
        (tr_const!("Layers and inheritance"), tr_const!("Every variant is a layer over the common graphics, as in a drawing program; the list runs from the bottom up. A variant builds on the variants under it that it inherits from (gear: Inherits from): what they draw shows through grey while it is edited, and it draws only what it adds. In the small pictures what is inherited is grey, what a row draws itself black; the card names what it builds on.")),
        (tr_const!("Options"), tr_const!("An option is drawn over every variant, or differently on one (Own drawing for variant). It adds to the variant or changes it, and can hide or change single elements of the variants: tick All variants and click a grey element (it turns magenta), then Hide or Change in this option in the properties or the right click menu.")),
        (tr_const!("Settings of an option"), tr_const!("Kind: Addition draws the option over the variant, Change instead of it while the option is chosen. Mark: a short text beside the installation plan symbol (IP44). Accessory: a part added to the device. Group: options of one group exclude each other (the colours of a range). Available for: the variants the option is offered with (a hinged lid only for the single socket outlet); All variants offers it with every one.")),
        (tr_const!("Changing an element in an option"), tr_const!("Change in this option keeps the element of the variant and stores what the option does with it: moved, turned, sized, another line width, line type or fill. The properties list each of them; the arrow beside one takes it back, Remove the change all of them. When the element changes in the variant, the option follows. When several options change one element, what they change is combined (one turns it, another dashes it); where they change the same property, the upper option in the list wins (it overrides the ones below; arrows on the cards).")),
        (tr_const!("Common graphics and own drawings"), tr_const!("The common graphics are what every variant draws (often only the connection points); a variant that is the base of the others stays a layer of its own. Own drawing for variant gives an option a drawing for the variant shown only; Remove the own drawing takes it back.")),
        (tr_const!("Properties of devices"), tr_const!("Values set at the family hold for every device; a variant or an option sets its own over them (grey: taken over, the tooltip says from where). Devices of the project take them once the family is used there (menu Project).")),
        (tr_const!("Drawing and keys"), tr_const!("V select (a frame around the selection: its grips stretch it, Shift evenly, Alt from the middle; its round handle turns it), A direct selection (points and handles; Alt and drag on a point pulls handles out, double click: round or corner), P curve (click: corner, drag: round; Alt splits the handles, Shift in 45° steps, Backspace or Ctrl+Z: last point back), T text, M rectangle, L ellipse, backslash line. Arrows move the selection (Shift: ten steps), Del deletes, Ctrl+C / X / V / D / A, Ctrl+] / [ to the front / back, Ctrl+Z / Y undo / redo.")),
        (tr_const!("Saving"), tr_const!("The editor edits your library, not the project. Save library keeps it; when the open project uses changed families, you are asked whether they are replaced there (the devices are drawn anew).")),
    ];
    egui::Window::new(tr("Help of the symbol editor")).open(open).collapsible(false).default_width(520.0).max_width(560.0).order(egui::Order::Foreground).show(ctx, |ui| {
        egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| {
            for (head, text) in PARTS {
                ui.label(RichText::new(tr(head)).strong());
                ui.label(tr(text));
                ui.add_space(8.0);
            }
        });
    });
}

/// The products of family `f`: the order number pattern, what each variant is in the
/// parts list, and the parts made for combinations of a variant with options.
/// The main page of family `k`: its name, base family, suggested texts, presets, values
/// and products (order numbers, product series, overview); `project` is the open project
/// (for where the family comes from).
#[allow(clippy::too_many_arguments)]
fn family_page(ui: &mut egui::Ui, prj: &Project, project: &Project, k: &str, (vs, os): (&[Member], &[Member]), edits: &mut Vec<Edit>) {
    let Some(f) = families::get(prj, k) else { return };
    let before = families::editable(f);
    let mut f = before.clone();
    egui::ScrollArea::vertical().id_salt("symed_family_page").auto_shrink([false, false]).show(ui, |ui| {
        ui.heading(families::title(families::get(prj, k).unwrap_or(&f)));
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
            // A number instead of variants (R31.7): its name and the largest one.
            ui.label(tr("Number of pieces")).on_hover_text(tr("The variants are the numbers 1, 2, … (the outlets of a socket outlet); the plan symbol shows the number from two on"));
            ui.horizontal(|ui| {
                let mut on = f.count.is_some();
                if ui.checkbox(&mut on, "").changed() {
                    f.count = on.then(|| openecraft_core::model::families::Count { name: tr("Number of pieces").into(), max: 0 });
                }
                if let Some(c) = f.count.as_mut() {
                    ui.add(egui::TextEdit::singleline(&mut c.name).desired_width(160.0));
                    ui.label(tr("Largest number")).on_hover_text(tr("0: as many as the family has variants"));
                    ui.add(egui::DragValue::new(&mut c.max).range(0..=99).clamp_existing_to_range(false));
                }
            });
            ui.end_row();
        });
        if !families::placeable(prj, k) {
            ui.weak(tr("A base family: it has no variants of its own and is not placed; the families built on it take over what it holds."));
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
}

/// The presets of family `f` (key `key`): named combinations of a variant and options,
/// offered in the Insert center under the family; those of base families shown grey.
fn presets_section(ui: &mut egui::Ui, prj: &Project, f: &mut DeviceFamily, key: &str, vs: &[Member], os: &[Member]) {
    ui.label(RichText::new(tr("Presets")).strong()).on_hover_text(tr("Named combinations of a variant and options (an outdoor socket outlet: surface-mounted, hinged lid, IP55); the Insert center offers each under the family"));
    for (of, p) in families::presets(prj, key).into_iter().filter(|(of, _)| of.key != key) {
        let names: Vec<String> = p.options.iter().map(|o| os.iter().find(|x| &x.key == o).map_or(o.clone(), |x| x.name.clone())).collect();
        ui.weak(format!("{} ({}): {}", families::name_of(of, &p.name), families::title(of), names.join(", ")));
    }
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

fn products_section(ui: &mut egui::Ui, prj: &Project, f: &mut DeviceFamily, key: &str, vs: &[Member], os: &[Member]) {
    ui.label(RichText::new(tr("Products")).strong()).on_hover_text(tr("What a device of the family is in the parts list: a part made for its combination, else one named by the order number pattern, else the part of its variant with the accessories of its options (generic)"));
    egui::Grid::new("symed_products").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Order number pattern"));
        ui.add(egui::TextEdit::singleline(&mut f.pattern).hint_text(PATTERN_EXAMPLE).desired_width(220.0))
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
    for (n, s) in f.series.iter_mut().enumerate() {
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
        f.series.remove(n);
    }
    if icons::text_button(ui, Icon::Plus, tr("Product series")).clicked() {
        let n = (1..).find(|n| !f.series.iter().any(|s| s.key == format!("series{n}"))).unwrap_or(1);
        f.series.push(openecraft_core::model::families::ProductSeries { key: format!("series{n}"), name: tr_fmt!("Series {}", n), ..Default::default() });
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
fn library_page(ui: &mut egui::Ui, prj: &Project, project: &Project, se: &mut SymbolEditor, edits: &mut Vec<Edit>) {
    ui.label(RichText::new(tr("Library")).strong());
    ui.horizontal(|ui| {
        if icons::text_button(ui, Icon::Plus, tr("Device family")).clicked() {
            edits.push(Edit::NewFamily);
        }
        if ui.button(tr("Base family")).clicked() {
            edits.push(Edit::NewBaseFamily);
        }
        if ui.button(tr("Symbol")).clicked() {
            edits.push(Edit::NewSymbol);
        }
    });
    ui.separator();
    let mut open = None;
    egui::ScrollArea::vertical().id_salt("symed_library").auto_shrink([false, false]).show(ui, |ui| {
        for f in families::tree_order(&families::all(prj)) {
            let depth = families::lineage(prj, &f.key).len().saturating_sub(1);
            ui.horizontal(|ui| {
                ui.add_space(18.0 * depth as f32);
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
        se.hit = None;
        edits.extend(edit);
    }
}

fn ribbon_group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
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
fn tool_title(label: &'static str) -> String {
    let t = tr(label);
    match t.split_once(' ') {
        Some((sign, rest)) if sign.chars().count() == 1 => rest.to_string(),
        _ => t.to_string(),
    }
}

/// A clear break between the parts of the properties window: a strong line.
fn section(ui: &mut egui::Ui) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, ui.visuals().widgets.noninteractive.fg_stroke.color.gamma_multiply(0.5));
    ui.add_space(6.0);
}

/// A light break inside one part (between the drawings of *Inherits from*): a thin
/// dashed line, set in from the left.
fn subsection(ui: &mut egui::Ui) {
    ui.add_space(2.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    let stroke = Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color);
    let y = rect.center().y;
    ui.painter().extend(egui::Shape::dashed_line(&[egui::pos2(rect.left() + 12.0, y), egui::pos2(rect.right(), y)], stroke, 4.0, 3.0));
    ui.add_space(2.0);
}

/// Checkboxes of the variants layer `layers[i]` is drawn over; gives the new list when
/// one was ticked or cleared.
fn inherit_boxes(ui: &mut egui::Ui, layers: &[SymbolLayer], i: usize, name: &dyn Fn(&SymbolLayer) -> String) -> Option<Vec<String>> {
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
fn apply(prj: &mut Project, se: &mut SymbolEditor, e: Edit) -> Result<(), String> {
    match (&se.doc.clone(), e) {
        (_, Edit::NewFamily) => {
            let key = (1..).map(|n| format!("user.family{n}")).find(|k| families::get(prj, k).is_none()).unwrap_or_default();
            let name = tr("New device family").to_string();
            families::define(prj, DeviceFamily { key: key.clone(), name, variants: vec![Variant { key: "1".into(), name: tr_fmt!("Variant {}", 1), ..Default::default() }], ..Default::default() })?;
            se.doc = Doc::Family(key);
            se.row = Row::Variant("1".into());
            se.props = true;
        }
        (_, Edit::NewBaseFamily) => {
            let key = (1..).map(|n| format!("user.base{n}")).find(|k| families::get(prj, k).is_none()).unwrap_or_default();
            families::define(prj, DeviceFamily { key: key.clone(), name: tr("New base family").to_string(), ..Default::default() })?;
            se.doc = Doc::Family(key);
            se.row = Row::Family;
        }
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
        (Doc::Family(k), e) => apply_family(prj, se, k, e)?,
        (Doc::Symbol(k), e) => apply_symbol(prj, se, k, e)?,
        (Doc::None, _) => {}
    }
    Ok(())
}

fn apply_family(prj: &mut Project, se: &mut SymbolEditor, k: &str, e: Edit) -> Result<(), String> {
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
        Edit::MoveOption(o, up) => drawings::move_option(prj, k, &o, up)?,
        Edit::MoveTo(v, to) => drawings::move_variant_to(prj, k, &v, to)?,
        Edit::MoveOptionTo(o, to) => drawings::move_option_to(prj, k, &o, to)?,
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
        Edit::Name(row, name) => {
            let f = drawings::own(prj, k)?;
            match row {
                Row::Variant(v) => f.variants.iter_mut().filter(|x| x.key == v).for_each(|x| x.name.clone_from(&name)),
                Row::Option(o) => f.options.iter_mut().filter(|x| x.key == o).for_each(|x| x.name.clone_from(&name)),
                Row::Family | Row::Base => {}
            }
            drawings::sync(prj, k)?;
        }
        Edit::Family(f) => {
            *drawings::own(prj, k)? = DeviceFamily { builtin: false, ..*f };
            drawings::sync(prj, k)?;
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

fn apply_symbol(prj: &mut Project, se: &mut SymbolEditor, k: &str, e: Edit) -> Result<(), String> {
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
            se.hit = None;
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

mod bodies;

#[cfg(test)]
mod tests;
