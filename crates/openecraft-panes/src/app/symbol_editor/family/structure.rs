//! The structure of a drawing and of the 3D model (building block B11 of the unification): one
//! list for 2D and 3D, built the same way. It shows the stack of the view top first (B7.1: what
//! lies over the others first, the base form at the bottom), so that a body that cuts away cuts
//! what is listed under it (R53.13); its sections and groups fold away by their head (B7.2,
//! R53.12); the row of what is chosen is scrolled into view, and an element chosen in the list
//! is brought into view on the drawing area (B11.2, R53.8).

use egui::{RichText, Sense};
use openecraft_ui::icons::{self, Icon};

/// Whether the grey element picked (`ghost`, an element of another layer clicked while a layer
/// is edited) is element `i` of layer `g` of `u`, or with `i` none lies on layer `g` (review
/// R61.6: every choice is marked in the structure and its row scrolled into view, also this one).
pub fn ghost_at(ghost: Option<&openecraft_core::symbols::layers::Element>, u: &openecraft_core::symlib::UserSymbol, g: Option<usize>, i: Option<usize>) -> bool {
    let key = g.and_then(|j| u.layers.get(j)).map(|l| l.key.as_str()).unwrap_or_default();
    ghost.is_some_and(|e| e.layer == key && i.is_none_or(|i| e.index == i))
}

/// The rows `list` (places in the stack) in the order the structure shows them: top of the
/// stack first.
pub fn stack_order(list: &mut [usize]) {
    list.sort_unstable_by(|a, b| b.cmp(a));
}

/// Sections of rows (each with its places in the stack) in the order the structure shows them:
/// each section in [`stack_order`], the section with the highest element first; empty sections
/// (a group without elements yet) after them, in their order.
pub fn sections_in_stack_order<T>(sections: &mut Vec<T>, rows: impl Fn(&mut T) -> &mut Vec<usize>) {
    let mut keyed: Vec<(i64, usize, T)> = sections
        .drain(..)
        .enumerate()
        .map(|(n, mut s)| {
            stack_order(rows(&mut s));
            (rows(&mut s).first().map_or(-1, |i| *i as i64), n, s)
        })
        .collect();
    keyed.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    sections.extend(keyed.into_iter().map(|(_, _, s)| s));
}

/// Whether section `key` of list `list` is folded away.
pub fn folded(ui: &egui::Ui, list: &str, key: &str) -> bool {
    ui.data(|d| d.get_temp::<bool>(egui::Id::unique((list, "folded", key)))).unwrap_or(false)
}

/// Opens section `key` of list `list` again (what is chosen in it on the drawing area is shown).
pub fn unfold(ui: &egui::Ui, list: &str, key: &str) {
    ui.data_mut(|d| d.insert_temp(egui::Id::unique((list, "folded", key)), false));
}

/// The head of section or group `key` of list `list`: an arrow that folds it away and opens it
/// again, then `title`. Gives the response of the whole head (its menu by a right click, a place
/// to drop something dragged, review R56.3: also beside the title, where the grips are) and
/// whether the section is open.
pub fn head(ui: &mut egui::Ui, list: &str, key: &str, title: RichText, add_title: impl FnOnce(&mut egui::Ui, RichText) -> egui::Response) -> (egui::Response, bool) {
    let id = egui::Id::unique((list, "folded", key));
    let mut shut = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    // "Open all" / "Fold all away" of the line above the list (review R55.11).
    if let Some(all) = ui.data(|d| d.get_temp::<bool>(egui::Id::unique((list, FOLD_ALL)))) {
        shut = all;
    }
    let r = ui.horizontal(|ui| {
        let (rect, arrow) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::click());
        icons::paint(ui.painter(), rect, if shut { Icon::ChevronRight } else { Icon::ChevronDown }, if arrow.hovered() { ui.visuals().strong_text_color() } else { ui.visuals().text_color() });
        if arrow.on_hover_text(if shut { openecraft_i18n::tr("Open the group") } else { openecraft_i18n::tr("Fold the group away") }).clicked() {
            shut = !shut;
        }
        add_title(ui, title)
    });
    ui.data_mut(|d| d.insert_temp(id, shut));
    (r.inner.union(r.response), !shut)
}

/// Where the line above a list leaves "fold all away" (`true`) or "open all" for the heads of
/// the list in this frame (review R55.11).
const FOLD_ALL: &str = "fold_all";

/// The bounds of what was chosen in the list, to be brought into view on the drawing area
/// (in mm of the drawing).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reveal {
    pub min: openecraft_core::geom::P,
    pub max: openecraft_core::geom::P,
}

/// The pan of a drawing area `rect` (zoom `zoom`, pan `pan`) that brings `r` into view: the same
/// pan where it is seen already, else one that puts it in the middle (B11.2).
pub fn pan_to(rect: egui::Rect, zoom: f32, pan: egui::Vec2, r: Reveal) -> egui::Vec2 {
    let origin = rect.center() + pan;
    let at = |q: openecraft_core::geom::P| egui::pos2(origin.x + q.x * zoom, origin.y + q.y * zoom);
    let seen = rect.shrink(16.0);
    if seen.contains(at(r.min)) && seen.contains(at(r.max)) {
        return pan;
    }
    let mid = egui::vec2((r.min.x + r.max.x) * 0.5, (r.min.y + r.max.y) * 0.5);
    -mid * zoom
}

/// What the structure lists (B11.6, Mock 17): all, what is seen with the value edited, what
/// has a condition, what is taken over from the base, what is the family's own. A view offers
/// the filters that mean something there ([`filter_bar`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Value,
    Conditioned,
    Inherited,
    Own,
}

impl Filter {
    pub const ALL: [Filter; 5] = [Filter::All, Filter::Value, Filter::Conditioned, Filter::Inherited, Filter::Own];

    pub fn title(self) -> &'static str {
        match self {
            Filter::All => openecraft_i18n::tr_const!("All"),
            Filter::Value => openecraft_i18n::tr_const!("With the value"),
            Filter::Conditioned => openecraft_i18n::tr_const!("With a condition"),
            Filter::Inherited => openecraft_i18n::tr_const!("Taken over"),
            Filter::Own => openecraft_i18n::tr_const!("Own"),
        }
    }
}

/// Whether a name `name` (as shown, and as stored `stored`) is found by `search` (any part,
/// any case; empty finds all).
pub fn found(search: &str, name: &str, stored: &str) -> bool {
    let s = search.trim().to_lowercase();
    s.is_empty() || name.to_lowercase().contains(&s) || stored.to_lowercase().contains(&s)
}

/// The line above the list of `list` (B11.6), the same in 2D and 3D: the search, the filters
/// `offered` and, where the level shows groups (`group`: whether it can be made now and its
/// hover text), "New group". Gives the filter, the search (kept while the editor is open) and
/// whether "New group" was clicked.
pub fn filter_bar(ui: &mut egui::Ui, list: &str, offered: &[Filter], group: Option<(bool, &str)>) -> (Filter, String, bool) {
    let fid = egui::Id::unique((list, "filter"));
    let (mut filter, mut search): (Filter, String) = ui.data(|d| d.get_temp(fid)).unwrap_or_default();
    let mut made = false;
    let all_id = egui::Id::unique((list, FOLD_ALL));
    ui.data_mut(|d| d.remove_temp::<bool>(all_id));
    // Review R56.8 (bild 1): the search and the filters in their lines, wrapping among
    // themselves; under a line the buttons on the list (open all, fold all away, new group) in
    // a row of their own, so that a filter wrapped to the next line is not taken for one.
    ui.horizontal_wrapped(|ui| {
        openecraft_ui::fields::search(ui, &mut search, 110.0);
        for x in offered {
            if ui.selectable_label(filter == *x, openecraft_i18n::tr(x.title())).clicked() {
                filter = *x;
            }
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        // Review R55.11: every section and group opened or folded away at once, in 2D and 3D,
        // with the usual signs of trees.
        for (icon, tip, shut) in [(Icon::ExpandAll, openecraft_i18n::tr("Open all groups"), false), (Icon::CollapseAll, openecraft_i18n::tr("Fold all groups away"), true)] {
            if icons::button(ui, icon, tip).clicked() {
                ui.data_mut(|d| d.insert_temp(all_id, shut));
            }
        }
        if let Some((can, tip)) = group {
            let r = ui.add_enabled_ui(can, |ui| icons::text_button(ui, Icon::Plus, openecraft_i18n::tr("New group"))).inner;
            made = r.on_hover_text(tip).on_disabled_hover_text(openecraft_i18n::tr("Choose elements first")).clicked();
        }
    });
    // O22 (Mock e41): where the level shows groups, the list by its groups or only by the
    // conditions of the elements.
    if group.is_some() {
        let id = arrange_id(list);
        let mut by_groups = by_groups(ui, list);
        ui.horizontal(|ui| {
            ui.label(openecraft_i18n::tr("Arrange:"));
            ui.selectable_value(&mut by_groups, true, openecraft_i18n::tr("By groups")).on_hover_text(openecraft_i18n::tr("The groups first, each with its elements, then the others by their condition"));
            ui.selectable_value(&mut by_groups, false, openecraft_i18n::tr("By condition")).on_hover_text(openecraft_i18n::tr("Every element under its condition, its group only a mark"));
        });
        ui.data_mut(|d| d.insert_temp(id, by_groups));
    }
    if !offered.contains(&filter) {
        filter = Filter::All;
    }
    ui.data_mut(|d| d.insert_temp(fid, (filter, search.clone())));
    (filter, search, made)
}

fn arrange_id(list: &str) -> egui::Id {
    egui::Id::unique((list, "by_groups"))
}

/// O22: whether list `list` is arranged by its groups (the default) or only by condition.
pub fn by_groups(ui: &egui::Ui, list: &str) -> bool {
    ui.data(|d| d.get_temp(arrange_id(list))).unwrap_or(true)
}

/// What level `level` shows in the structure of elements of kind `kind`, read from the
/// description (B10.2), not from a branch by level (S4): the sections by condition and the
/// marks of a value where it offers layers (B7.5, B3.4), the marks of how an element repeats and
/// joins where it shows those properties, the groups where it shows the property "Group".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub conditions: bool,
    pub repeat: bool,
    pub join: bool,
    pub groups: bool,
}

impl Shown {
    /// Everything (the highest level).
    pub const ALL: Shown = Shown { conditions: true, repeat: true, join: true, groups: true };
}

pub fn shown(kind: openecraft_core::families::schema::ElementKind, level: crate::app::symbol_editor::Level) -> Shown {
    let prop = |key: &str| super::props_ui::schema().prop(kind, key).is_some_and(|p| p.from_level <= level.rank());
    Shown {
        conditions: level.offers(openecraft_core::families::schema::Context::Layer),
        repeat: prop(openecraft_parts::rules::MODE),
        join: prop(openecraft_parts::rules::JOIN),
        groups: prop("group"),
    }
}

/// The filters of the line above a list that level `shown` offers (`valued`: a value is
/// edited): "With the value" and "With a condition" only where it shows conditions.
pub fn filters(all: &[Filter], valued: bool, shown: Shown) -> Vec<Filter> {
    all.iter().copied().filter(|x| match x {
        Filter::Value => valued && shown.conditions,
        Filter::Conditioned => shown.conditions,
        _ => true,
    }).collect()
}

/// The title of the one section after the base form where a level does not show conditions:
/// what is there only with a value – kept and shown, edited from Advanced on (B3.6).
pub fn with_a_value() -> String {
    openecraft_i18n::tr("Only with a value (edited in Advanced)").to_string()
}

/// Whether the level `level` shows the groups of elements of kind `kind`: read from the
/// description (the level of the property "Group", B10.2), not from a branch by level (S4).
pub fn groups_shown(kind: openecraft_core::families::schema::ElementKind, level: crate::app::symbol_editor::Level) -> bool {
    shown(kind, level).groups
}

/// The picture at the start of a row: an icon, the ring of a connection point, the cross of
/// the zero point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Icon(Icon),
    Connection,
    Zero,
}

/// A mark at a row (B11.3): its text, its kind (colour) and what it says under the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    pub text: String,
    pub tag: super::bodies::Tag,
    pub tip: Option<String>,
}

impl Chip {
    pub fn new(text: impl Into<String>, tag: super::bodies::Tag) -> Self {
        Chip { text: text.into(), tag, tip: None }
    }

    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = Some(tip.into());
        self
    }
}

/// A row of the structure (B11.1, B11.3): the same for an element of a drawing, a body of the
/// 3D model, a connection point and the zero point, in 2D and in 3D.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub glyph: Glyph,
    pub name: String,
    /// Chosen.
    pub on: bool,
    /// Seen with the values of the preview (else grey).
    pub seen: bool,
    pub marks: Vec<Chip>,
    /// Taken over from this base family (a blue chain).
    pub taken: Option<String>,
    /// The number of its rules (Expert).
    pub rules: Option<usize>,
    /// A short note after the name (grey, small), e.g. where the zero point lies.
    pub note: String,
    /// What the name says under the pointer.
    pub tip: String,
    /// Can be dragged to another place in the stack by its grip (B11.5).
    pub grip: bool,
}

impl Line {
    pub fn new(glyph: Glyph, name: impl Into<String>) -> Self {
        Line { glyph, name: name.into(), on: false, seen: true, marks: Vec::new(), taken: None, rules: None, note: String::new(), tip: String::new(), grip: false }
    }
}

/// What a row gives back: the response of its name (a click chooses it, a right click opens
/// its menu) and of its grip, if it has one (dragged to move it in the stack).
pub struct LineResponse {
    pub name: egui::Response,
    pub grip: Option<egui::Response>,
    /// The whole row (a place to drop something dragged).
    pub row: egui::Response,
}

/// Row `l` of the structure (B11.1, B11.3, B11.5): the right side first (grip, number of
/// rules, marks, chain), the picture and the name truncated in what is left, so that nothing
/// lies over it (reviews R50.4, R50.9).
pub fn line(ui: &mut egui::Ui, l: &Line) -> LineResponse {
    let mut grip = None;
    let r = ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if l.grip {
                let (rect, g) = ui.allocate_exact_size(egui::vec2(12.0, 16.0), Sense::drag());
                icons::paint(ui.painter(), rect, Icon::Grip, if g.hovered() { ui.visuals().strong_text_color() } else { ui.visuals().weak_text_color() });
                grip = Some(g.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text(openecraft_i18n::tr("Drag to another place in the stack")));
            }
            if let Some(n) = l.rules {
                super::expert::count_box(ui, n);
            }
            for c in l.marks.iter().rev() {
                let r = super::bodies::tag_chip(ui, &c.text, c.tag);
                if let Some(t) = &c.tip {
                    r.on_hover_text(t);
                }
            }
            if let Some(from) = &l.taken {
                super::chain_mark(ui, from);
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                let ink = if l.on { ui.visuals().selection.stroke.color } else { ui.visuals().text_color() };
                paint_glyph(ui, rect, l.glyph, ink);
                let text = if l.seen { RichText::new(l.name.clone()) } else { RichText::new(l.name.clone()).weak() };
                let r = ui.add(egui::Button::selectable(l.on, text).truncate());
                if !l.note.is_empty() {
                    ui.add(egui::Label::new(RichText::new(l.note.clone()).weak()).truncate());
                }
                if l.tip.is_empty() { r } else { r.on_hover_text(l.tip.clone()) }
            })
            .inner
        })
        .inner
    });
    LineResponse { name: r.inner, grip, row: r.response }
}

/// Paints picture `g` in `rect` (`ink`: the colour of an icon, chosen or not).
fn paint_glyph(ui: &egui::Ui, rect: egui::Rect, g: Glyph, ink: egui::Color32) {
    let c = rect.center();
    match g {
        Glyph::Icon(icon) => icons::paint(ui.painter(), rect, icon, ink),
        // Concept v2 5: the red ring of a connection point.
        Glyph::Connection => {
            let ring = if ink == ui.visuals().selection.stroke.color { ink } else { openecraft_canvas::panel_ui::mesh_view::connection_colour(ui.visuals().dark_mode) };
            ui.painter().circle_stroke(c, 4.0, egui::Stroke::new(1.5, ring));
        }
        Glyph::Zero => {
            let col = crate::app::symbol_editor::marks::ink(crate::app::symbol_editor::marks::MODE);
            ui.painter().circle_stroke(c, 5.0, egui::Stroke::new(1.5, col));
            ui.painter().line_segment([c - egui::vec2(7.0, 0.0), c + egui::vec2(7.0, 0.0)], egui::Stroke::new(1.0, col));
            ui.painter().line_segment([c - egui::vec2(0.0, 7.0), c + egui::vec2(0.0, 7.0)], egui::Stroke::new(1.0, col));
        }
    }
}

/// The head of a section that is no group (the connections, what the elements are placed
/// from): folds away like any other (B7.2), with `tip` under the pointer. Gives whether it is
/// open.
pub fn plain_head(ui: &mut egui::Ui, list: &str, title: &str, tip: &str) -> bool {
    ui.add_space(2.0);
    let (_, open) = head(ui, list, title, RichText::new(title).weak(), |ui, t| ui.add(egui::Label::new(t).truncate()).on_hover_text(tip));
    ui.separator();
    open
}

/// What is dragged by its grip in a structure (B7.2, B11.5): a row or a group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dragged {
    /// The row at this place of the stack (3D: a body; 2D: an element of the section of
    /// this layer, `None` the base form).
    Row(Option<usize>, usize),
    /// The group of this key (3D) or the layer at this place (2D).
    Group(String),
    /// A section that is no group (review R55.2): the elements at these places, moved as a
    /// block like a group.
    Block(Vec<usize>),
}

/// What was dropped on a row and where (B7.6): over the row (its line at the top) or under it
/// (`under`, its line at the bottom), by the half of the row the pointer was in (review R56.3:
/// so that something can go under the last row too).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drop {
    pub what: Dragged,
    pub under: bool,
}

/// Whether point `at` lies in the lower half of `rect`.
pub fn under_half(rect: egui::Rect, at: egui::Pos2) -> bool {
    at.y > rect.center().y
}

/// Starts dragging `what` when `grip` begins to be dragged, and draws a line where it
/// would land while it is over `row`, at its top or its bottom ([`Drop`]). Gives what was
/// dropped on `row`.
/// `takes` says whether a drop there changes something (the same calculation as the drop
/// itself): only then the line is drawn and the drop given (Belegprüfung nach P14: where nothing
/// can happen, no line).
pub fn drag_and_drop(ui: &egui::Ui, grip: Option<&egui::Response>, row: &egui::Response, what: Dragged, takes: impl Fn(&Drop) -> bool) -> Option<Drop> {
    if let Some(g) = grip {
        if g.drag_started() {
            egui::DragAndDrop::set_payload(ui.ctx(), what);
        }
    }
    let under = ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| under_half(row.rect, p));
    if !row.contains_pointer() {
        return None;
    }
    let held = egui::DragAndDrop::payload::<Dragged>(ui.ctx()).map(|d| Drop { what: (*d).clone(), under }).filter(&takes);
    if held.is_some() {
        let y = if under { row.rect.bottom() } else { row.rect.top() };
        ui.painter().hline(row.rect.x_range(), y, egui::Stroke::new(2.0, ui.visuals().selection.stroke.color));
    }
    row.dnd_release_payload::<Dragged>().map(|d| Drop { what: (*d).clone(), under }).filter(takes)
}

/// Whether `f` changes `items` (done on a copy): a drop that leaves everything as it is draws no line.
pub fn changed<T: Clone + PartialEq>(items: &[T], f: impl FnOnce(&mut Vec<T>)) -> bool {
    let mut copy = items.to_vec();
    f(&mut copy);
    copy != items
}

/// Whether `d` dropped on drawing `u` – on the head of the section of layer `onto` (`None`: the
/// base form) or on its row `row` (layer, element) – changes something, the same calculation as
/// the drop: an element over (under) another of its layer, a layer over (under) another, an
/// element to another layer that takes it (B7.2).
pub fn drop_changes(u: &openecraft_core::symlib::UserSymbol, d: &Drop, onto: Option<usize>, row: Option<(Option<usize>, usize)>, belongs: bool) -> bool {
    use openecraft_core::symlib::selection;
    match (&d.what, row) {
        (Dragged::Row(from, j), Some((g, i))) if *from == g => *j != i && {
            let mut c = u.clone();
            super::on_layer(g, &mut c, |c| selection::element_put(c, *j, i, d.under)).is_some() && c != *u
        },
        (Dragged::Group(from), _) => match (from.parse::<usize>(), onto) {
            (Ok(from), Some(onto)) => selection::layer_put(&mut u.clone(), from, onto, d.under),
            _ => false,
        },
        (Dragged::Row(g, _), _) => belongs && *g != onto && onto.is_none_or(|j| u.layers.get(j).is_some_and(|l| !l.group)),
        (Dragged::Block(_), _) => false,
    }
}

/// A change of the stack of a drawing asked by its structure (B7.2), done on the drawing edited
/// ([`do_asked`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// A group (a layer) one place up or down by its menu: layer, up.
    MoveLayer(usize, bool),
    /// A group dragged over (or under, `true`) another layer: layer, onto.
    PutLayer(usize, usize, bool),
    /// An element dragged onto another of its layer: layer, element, onto, under it.
    Put(Option<usize>, usize, usize, bool),
}

const ASKED: &str = "symed_structure_asked";

pub fn ask(ui: &egui::Ui, a: Asked) {
    ui.data_mut(|d| d.insert_temp(egui::Id::unique(ASKED), a));
}

/// Does on drawing `u` what [`ask`] asked; gives the element put (its layer and new place).
pub fn do_asked(ui: &egui::Ui, u: &mut openecraft_core::symlib::UserSymbol) -> Option<(Option<usize>, usize)> {
    use openecraft_core::symlib::selection;
    let id = egui::Id::unique(ASKED);
    match ui.data_mut(|d| d.get_temp::<Asked>(id).inspect(|_| d.remove::<Asked>(id)))? {
        Asked::MoveLayer(i, up) => {
            selection::layer_moved(u, i, up);
            None
        }
        Asked::PutLayer(from, onto, under) => {
            selection::layer_put(u, from, onto, under);
            None
        }
        Asked::Put(g, from, onto, under) => Some((g, super::on_layer(g, u, |u| selection::element_put(u, from, onto, under))?)),
    }
}

#[cfg(test)]
mod tests;
