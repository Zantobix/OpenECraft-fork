//! The ribbon (see `crate::ribbon`): the quick access row, the tabs with the File tab
//! that opens the backstage, the command groups of the active tab, the favorite and
//! recent plugin commands and the external plugins on the Plugins tab, the user's own
//! groups and the key tips (Alt or F10).

use super::*;
use crate::ribbon::{self, TabId};

/// Key tips shown: on the tabs, or on the commands of a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tips {
    Tabs,
    Commands(TabId),
}

pub struct RibbonUi {
    pub tab: TabId,
    pub custom: ribbon::Custom,
    pub tips: Option<Tips>,
    pub alt_down: bool,
    pub alt_used: bool,
    /// Where the minimized ribbon was drawn for a click on a tab, in the last frame.
    pub peek: Option<egui::Rect>,
    /// A command ran: the ribbon shown for it goes once its menus are closed.
    pub ran: bool,
}

impl Default for RibbonUi {
    fn default() -> Self {
        RibbonUi { tab: TabId::Home, custom: Default::default(), tips: None, alt_down: false, alt_used: false, peek: None, ran: false }
    }
}

impl RibbonUi {
    /// The context tab of a workspace comes to the front, a hidden one goes.
    pub fn follow_workspace(&mut self, w: Workspace) {
        match w {
            Workspace::Panel => self.tab = TabId::LayoutSpace,
            Workspace::Wiring | Workspace::Mounting => self.tab = TabId::Wiring,
            Workspace::Simulation => self.tab = TabId::Simulation,
            Workspace::Lighting => self.tab = TabId::Lighting,
            _ if ribbon::tab(self.tab).context => self.tab = TabId::Home,
            _ => {}
        }
    }
}

/// Height of a small button in the density of `ui`; a group is three of them high.
pub fn row(ui: &egui::Ui) -> f32 {
    crate::style::ribbon_row(ui.spacing())
}
pub const LARGE_W: f32 = 54.0;

/// The title below a group, as wide as the group.
pub fn group_title(ui: &mut egui::Ui, title: &str, width: f32) {
    // A title longer than its group widens the group instead of being cut off.
    let text = RichText::new(title).small().weak();
    let width = width.max(32.0).max(egui::WidgetText::from(text.clone()).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Small).size().x);
    ui.allocate_ui_with_layout(egui::vec2(width, 14.0), egui::Layout::top_down(egui::Align::Center), |ui| {
        ui.set_width(width);
        ui.add(egui::Label::new(text).extend());
    });
}

/// Groups of a ribbon drawn by code of their own (the symbol editor's) that fold from the
/// right into one button each when the row is narrower than they are, as the groups of the
/// main ribbon do ([`ribbon::collapsed`], review R56.11: at 1280 pixels the last groups were
/// cut off). The widths are measured when a group is drawn and kept for the next frames.
pub struct Fold {
    id: egui::Id,
    folded: Vec<String>,
    drawn: Vec<(String, f32, f32)>,
}

impl Fold {
    /// The groups of the row `id`, `available` wide.
    pub fn new(ui: &egui::Ui, id: egui::Id, available: f32) -> Self {
        let last: Vec<(String, f32, f32)> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        let full: Vec<f32> = last.iter().map(|g| g.1).collect();
        let short: Vec<f32> = last.iter().map(|g| g.2).collect();
        let folded = last.iter().zip(ribbon::collapsed(&full, &short, available)).filter(|(_, c)| *c).map(|(g, _)| g.0.clone()).collect();
        Fold { id, folded, drawn: Vec::new() }
    }

    /// Whether group `title` is folded in this frame.
    pub fn folded(&self, title: &str) -> bool {
        self.folded.iter().any(|t| t == title)
    }

    /// Group `title` of the row: whole, or folded one large button with `icon` whose menu
    /// holds what `add` draws; a line after it as high as the group.
    pub fn group(&mut self, ui: &mut egui::Ui, icon: Icon, title: &str, add: impl FnOnce(&mut egui::Ui)) {
        let folded = self.folded(title);
        let x = ui.cursor().min.x;
        let group = ui.vertical(|ui| {
            if folded {
                let r = large_widget(ui, icon, title, false, true, true).on_hover_text(title);
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0);
                        add(ui);
                    });
                });
                group_title(ui, "", r.rect.width());
            } else {
                let row = ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0);
                    add(ui);
                });
                group_title(ui, title, row.response.rect.width());
            }
        });
        let h = group.response.rect.height();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, h), egui::Sense::hover());
        ui.painter().vline(rect.center().x, rect.y_range(), ui.visuals().widgets.noninteractive.bg_stroke);
        let w = ui.cursor().min.x - x;
        let key = |short: bool| self.id.with((title.to_string(), short));
        ui.data_mut(|d| d.insert_temp(key(folded), w));
        // A group not measured whole yet counts as fitting until it is drawn whole once.
        let full = ui.data(|d| d.get_temp::<f32>(key(false))).unwrap_or(0.0);
        let short = ui.data(|d| d.get_temp::<f32>(key(true))).unwrap_or(LARGE_W + 12.0);
        if full == 0.0 {
            ui.ctx().request_repaint();
        }
        self.drawn.push((title.to_string(), full, short));
    }

    /// Keeps the groups drawn in this frame for the next one.
    pub fn finish(self, ui: &egui::Ui) {
        let Fold { id, drawn, .. } = self;
        ui.data_mut(|d| d.insert_temp(id, drawn));
    }
}

/// The letter or digit of a key.
pub fn key_char(k: Key) -> Option<char> {
    let name = k.name();
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphanumeric() => Some(c.to_ascii_uppercase()),
        _ => None,
    }
}

/// A small key tip badge placed at `pos` (below a tab, in a corner of a button, over
/// the icon of a small button), so that the title stays readable.
pub fn key_tip(ui: &egui::Ui, pos: egui::Pos2, align: egui::Align2, c: char) {
    let font = egui::FontId::monospace(10.0);
    let galley = ui.painter().layout_no_wrap(c.to_string(), font, ui.visuals().strong_text_color());
    let r = align.anchor_size(pos, galley.size() + egui::vec2(6.0, 2.0));
    let layer = ui.painter().clone().with_layer_id(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("key_tip")));
    layer.rect(r, 2.0, ui.visuals().extreme_bg_color, ui.visuals().widgets.active.bg_stroke, egui::StrokeKind::Inside);
    layer.galley(r.min + egui::vec2(3.0, 1.0), galley, ui.visuals().strong_text_color());
}

/// `set_wire_defaults` → `Set wire defaults`.
pub fn humanize(name: &str) -> String {
    let s = name.replace('_', " ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => s,
    }
}

/// A large button of a ribbon: the icon above the title (also the symbol editor's).
pub fn large_widget(ui: &mut egui::Ui, icon: Icon, title: &str, on: bool, enabled: bool, menu: bool) -> egui::Response {
    let font = egui::TextStyle::Small.resolve(ui.style());
    // Lines break between words only: a long word widens the button.
    let longest = title.split_whitespace().map(|w| ui.painter().layout_no_wrap(w.to_string(), font.clone(), ui.visuals().text_color()).size().x).fold(0.0, f32::max);
    let galley = ui.painter().layout(title.to_string(), font, ui.visuals().text_color(), (LARGE_W + 16.0).max(longest + 1.0));
    let w = (galley.size().x + 8.0).max(LARGE_W);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, row(ui) * 3.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, title));
    paint_cmd_frame(ui, &resp, rect, on, enabled);
    let color = if enabled { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    // The icon grows with the rows, as those of the small buttons.
    let k = rect.height() / 66.0;
    let icon_rect = egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.center().y - 18.0 * k), egui::Vec2::splat(24.0 * k));
    icons::paint(ui.painter(), icon_rect, icon, color);
    let text_pos = egui::pos2(rect.center().x - galley.size().x / 2.0, icon_rect.bottom() + 4.0);
    ui.painter().galley_with_override_text_color(text_pos, galley, color);
    if menu {
        icons::paint(ui.painter(), egui::Rect::from_center_size(egui::pos2(rect.max.x - 6.0, rect.min.y + 6.0), egui::Vec2::splat(8.0)), Icon::ChevronDown, color);
    }
    resp
}

/// The frame of a ribbon button: filled when on, outlined under the pointer.
pub fn paint_cmd_frame(ui: &egui::Ui, resp: &egui::Response, rect: egui::Rect, on: bool, enabled: bool) {
    let v = ui.visuals();
    if on {
        ui.painter().rect_filled(rect, 3.0, v.selection.bg_fill.gamma_multiply(0.6));
    }
    if enabled && (resp.hovered() || resp.has_focus()) {
        ui.painter().rect_stroke(rect, 3.0, v.widgets.hovered.bg_stroke, egui::StrokeKind::Inside);
    }
}

#[cfg(test)]
mod tests;
