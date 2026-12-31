//! The dialogs of the editor (settings, properties, page and project properties, the
//! small dialogs of the tools) behave alike: they open centred over the editor (or
//! beside a point), keep the place and size the user gave them, and Esc closes the one
//! on top. `Dialogs` decides which one that is without drawing anything. Tab and
//! Shift+Tab move the keyboard focus through the fields of the dialog on top and stay
//! in it: from the last field Tab goes back to the first, from the first Shift+Tab to
//! the last.

/// The dialogs shown and the one Esc closes.
#[derive(Default)]
pub struct Dialogs {
    /// Dialogs shown in the last frame.
    pub open: Vec<egui::Id>,
    /// Dialogs shown in this frame.
    pub shown: Vec<egui::Id>,
    /// The dialog Esc closes in this frame.
    pub close: Option<egui::Id>,
    /// The dialog on top.
    pub top: Option<egui::Id>,
    /// Frames in which Tab keeps the focus in the dialog on top (this one and the next
    /// two: egui hands on the focus from the last field in the next frame, and from the
    /// title bar of the window in the one after).
    pub tabbing: u8,
    /// The Tab that started `tabbing` was Shift+Tab.
    pub tab_back: bool,
}

/// The dialog on top: the last of `open` in the window order (back to front), or the
/// one opened last when none of them is ordered yet.
pub fn topmost(order: &[egui::Id], open: &[egui::Id]) -> Option<egui::Id> {
    order.iter().rev().find(|id| open.contains(id)).or_else(|| open.last()).copied()
}

/// The id of the window of the dialog `id_source`.
pub fn dialog_id(id_source: &str) -> egui::Id {
    egui::Id::unique(("dialog", id_source))
}

/// The window (area) of the widget with the keyboard focus.
fn focus_layer(ctx: &egui::Context) -> Option<egui::Id> {
    ctx.memory(|m| m.focused()).and_then(|f| ctx.read_response(f)).map(|r| r.layer_id.id)
}

impl Dialogs {
    /// Start of a frame: `esc` pressed (not taken by anything else) closes the dialog on
    /// top of `order` (window layers, back to front). Returns whether a dialog takes it.
    pub fn begin(&mut self, esc: bool, order: &[egui::Id]) -> bool {
        self.open = std::mem::take(&mut self.shown);
        self.top = topmost(order, &self.open);
        self.close = if esc { self.top } else { None };
        self.close.is_some()
    }

    /// Start of a frame, after [`Dialogs::begin`], before anything is drawn: Tab or
    /// Shift+Tab pressed while no widget or one of the dialog on top has the keyboard
    /// focus keeps the focus in that dialog.
    pub fn tab(&mut self, ctx: &egui::Context) {
        let tab = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key: egui::Key::Tab, pressed: true, modifiers, .. } if !modifiers.ctrl && !modifiers.command && !modifiers.alt => Some(modifiers.shift),
                _ => None,
            })
        });
        let inside = self.top.is_some() && focus_layer(ctx).is_none_or(|l| Some(l) == self.top);
        match tab {
            Some(back) if inside => {
                self.tabbing = 3;
                self.tab_back = back;
            }
            _ => self.tabbing = self.tabbing.saturating_sub(1),
        }
    }

    /// Dialog `id` is shown in this frame; true when Esc closes it (it is gone then).
    pub fn shown(&mut self, id: egui::Id) -> bool {
        if self.close == Some(id) {
            return true;
        }
        if !self.shown.contains(&id) {
            self.shown.push(id);
        }
        false
    }

    /// Dialog `id` opens in this frame (it was not shown in the last one).
    pub fn opens(&self, id: egui::Id) -> bool {
        !self.open.contains(&id)
    }

    /// The window of the dialog `id_source` titled `title`: centred over the editor the first
    /// time, then where the user left it; a dialog with `at` opens with its top left
    /// corner there every time. The bool is true when Esc closes the dialog in this frame.
    pub fn window(&mut self, ctx: &egui::Context, title: impl Into<egui::WidgetText>, id_source: &str, at: Option<egui::Pos2>) -> (egui::Window<'static>, bool) {
        let id = dialog_id(id_source);
        // Recover dialogs collapsed by a command in older versions: these windows
        // have no collapse button with which to reopen their contents.
        if let Some(mut state) = egui::collapsing_header::CollapsingState::load(ctx, id.with("collapsing")) {
            state.set_open(true);
            state.store(ctx);
        }
        let opens = self.opens(id);
        let esc = self.shown(id);
        // Tab went past the last field (or came from nowhere): to the first field, Shift+Tab
        // past the first to the last, over the title bar of the window.
        let title_bar = id.with("__title_click");
        if self.tabbing > 0 && self.top == Some(id) {
            let focus = ctx.memory(|m| m.focused());
            if focus == Some(title_bar) || focus_layer(ctx) != Some(id) {
                let layer = egui::LayerId::new(egui::Order::Middle, id);
                let fields: Vec<egui::Id> = ctx.viewport(|v| v.prev_pass.widgets.get_layer(layer).filter(|w| w.enabled && w.sense.is_focusable() && w.id != title_bar).map(|w| w.id).collect());
                let to = if self.tab_back { fields.last() } else { fields.first() };
                ctx.memory_mut(|m| match to {
                    Some(&to) => {
                        m.request_focus(to);
                        m.move_focus(egui::FocusDirection::None);
                    }
                    // Not drawn before: the first field that asks for the focus.
                    None => {
                        if let Some(f) = m.focused() {
                            m.surrender_focus(f);
                        }
                        m.move_focus(egui::FocusDirection::Next);
                    }
                });
            }
        }
        let w = egui::Window::new(title).id(id).collapsible(false).constrain(true);
        let w = match at {
            Some(at) if opens => w.pivot(egui::Align2::LEFT_TOP).current_pos(at),
            Some(at) => w.pivot(egui::Align2::LEFT_TOP).default_pos(at),
            None => w.pivot(egui::Align2::CENTER_CENTER).default_pos(ctx.content_rect().center()),
        };
        (w, esc)
    }

    /// Dialog `id_source` used the Esc it was given for a step of its own and stays open:
    /// it is on top for the next Esc again.
    pub fn stays(&mut self, id_source: &str) {
        let id = dialog_id(id_source);
        if !self.shown.contains(&id) {
            self.shown.push(id);
        }
    }
}

/// A dialog open when the editor ended, opened again at the start with the setting
/// `project.reopen_dialogs` on (roadmap F01.1). Kept by its key ([`Kept::key`]), so that a
/// store of a later version with dialogs this one does not know still reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    /// Settings, on its node.
    Settings(super::settings_ui::Node),
    ProjectProperties,
    /// The properties of the section with this id.
    SectionProperties(u64),
    DeviceNumbering,
    RenumberPages,
    ProjectMaintenance,
}

impl Kept {
    /// The name the dialog is kept by: its id source, a value after a colon.
    pub fn key(self) -> String {
        match self {
            Kept::Settings(node) => format!("settings:{}", node.key()),
            Kept::ProjectProperties => "project_properties".into(),
            Kept::SectionProperties(id) => format!("section_properties:{id}"),
            Kept::DeviceNumbering => "device_numbering".into(),
            Kept::RenumberPages => "renumber_pages".into(),
            Kept::ProjectMaintenance => "project_maintenance".into(),
        }
    }

    /// The dialog kept as `key`; `None` for one this version does not know.
    pub fn parse(key: &str) -> Option<Kept> {
        let (name, value) = key.split_once(':').map_or((key, None), |(n, v)| (n, Some(v)));
        Some(match (name, value) {
            ("settings", Some(node)) => Kept::Settings(super::settings_ui::Node::from_key(node)?),
            ("project_properties", None) => Kept::ProjectProperties,
            ("section_properties", Some(id)) => Kept::SectionProperties(id.parse().ok()?),
            ("device_numbering", None) => Kept::DeviceNumbering,
            ("renumber_pages", None) => Kept::RenumberPages,
            ("project_maintenance", None) => Kept::ProjectMaintenance,
            _ => return None,
        })
    }

    /// The dialogs of the stored `keys` this version knows, each once, in their order.
    pub fn restored(keys: &[String]) -> Vec<Kept> {
        let mut out = Vec::new();
        for k in keys.iter().filter_map(|k| Kept::parse(k)) {
            if !out.contains(&k) {
                out.push(k);
            }
        }
        out
    }
}

/// The height left from where `ui` stands down to the bottom of the screen, `reserve` kept for
/// what follows (B18: a list in a menu or a fixed window is as long as its content up to the edge
/// of the screen and scrolls from there, never a height of its own).
pub fn room_below(ui: &egui::Ui, reserve: f32) -> f32 {
    (ui.ctx().content_rect().bottom() - ui.cursor().top() - reserve - 16.0).max(80.0)
}

/// Window `w`, given the id `id`, placed in the middle of the screen (moved by `offset`) each time it
/// opens, that is when it was not shown in the frame before (review R57.1: every window and
/// floating pane opens there); `guess` is its size until it was shown once. After that it stays
/// where the user moves it, and what it shows growing makes it longer at the bottom, never moves
/// it (review R56.5).
pub fn centred<'a>(ctx: &egui::Context, id: egui::Id, w: egui::Window<'a>, offset: egui::Vec2, guess: egui::Vec2) -> egui::Window<'a> {
    let nr = ctx.cumulative_frame_nr();
    let (shown, opened) = (id.with("centred_shown"), id.with("centred_opened"));
    let last: Option<u64> = ctx.data(|d| d.get_temp(shown));
    ctx.data_mut(|d| d.insert_temp(shown, nr));
    if last.is_none_or(|l| l + 1 < nr) {
        ctx.data_mut(|d| d.insert_temp(opened, nr));
    }
    let w = w.id(id).pivot(egui::Align2::LEFT_TOP);
    // In the frame it opens and the one after (when its size is known), by its size.
    if ctx.data(|d| d.get_temp::<u64>(opened)).is_some_and(|o| o + 1 >= nr) {
        let size = egui::AreaState::load(ctx, id).and_then(|s| s.size).unwrap_or(guess);
        let at = ctx.content_rect().center() + offset - size * 0.5;
        // Also where the window keeps its place: a window moved by its title bar takes that
        // instead of the place given to it.
        if let Some(mut s) = egui::AreaState::load(ctx, id) {
            s.pivot = egui::Align2::LEFT_TOP;
            s.set_left_top_pos(at);
            ctx.memory_mut(|m| m.areas_mut().set_state(egui::LayerId::new(egui::Order::Middle, id), s));
        }
        return w.current_pos(at);
    }
    w
}

/// What closing a window does (building block B18 of the symbol editor: one frame for every
/// window). The cross of the title bar and Esc ask to close; with entries not applied yet the
/// window asks "Apply / Discard / Keep editing" first (review R53.15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closing {
    /// Its entries are applied, then it closes.
    Apply,
    /// Its entries are dropped, then it closes.
    Discard,
    /// It stays open as it is.
    KeepEditing,
}

/// What a framed window asked for in a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Framed {
    /// Still open.
    #[default]
    Open,
    /// Its button (or Enter) applied its entries: the caller does what it is for and the window is gone.
    Applied,
    /// Closed without applying anything (Cancel, or closed with nothing to apply).
    Closed,
}

/// What a window with `entries` (not applied yet) does when it is asked to close by the
/// cross or Esc: `None` asks the question first.
pub fn on_close(entries: bool) -> Option<Framed> {
    (!entries).then_some(Framed::Closed)
}

/// What the answer to the question of [`on_close`] does; `can_apply`: the entries are complete
/// enough to apply (else "Apply" is not offered and cannot be taken).
pub fn answered(answer: Closing, can_apply: bool) -> Framed {
    match answer {
        Closing::Apply if can_apply => Framed::Applied,
        Closing::Apply | Closing::KeepEditing => Framed::Open,
        Closing::Discard => Framed::Closed,
    }
}

/// A window of the symbol editor in the one frame (B18.1): movable, never collapsed, centred
/// the first time; the button that applies at the right, Cancel left of it; Enter applies, Esc
/// and the cross close and ask first while there are `entries` not applied (B18.2).
pub struct Frame<'a> {
    pub id: &'a str,
    pub title: egui::WidgetText,
    /// The button that applies (Create, Apply, OK); none: a window that only shows something.
    pub apply: Option<&'static str>,
    /// The entries are complete enough to apply.
    pub can_apply: bool,
    /// There are entries not applied yet.
    pub entries: bool,
    pub width: f32,
    pub resizable: bool,
    /// Enter applies (off while a field of several lines takes the Enter).
    pub enter: bool,
}

impl<'a> Frame<'a> {
    pub fn new(id: &'a str, title: impl Into<egui::WidgetText>) -> Self {
        Frame { id, title: title.into(), apply: None, can_apply: true, entries: false, width: 380.0, resizable: false, enter: true }
    }

    pub fn apply(mut self, title: &'static str, can: bool) -> Self {
        self.apply = Some(title);
        self.can_apply = can;
        self
    }

    pub fn entries(mut self, entries: bool) -> Self {
        self.entries = entries;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn resizable(mut self) -> Self {
        self.resizable = true;
        self
    }

    pub fn no_enter(mut self) -> Self {
        self.enter = false;
        self
    }

    /// The id of the window.
    pub fn window_id(&self) -> egui::Id {
        egui::Id::unique(("framed", self.id))
    }

    /// Draws the window with `body` and its buttons; what it asked for in this frame.
    pub fn show(self, ctx: &egui::Context, body: impl FnOnce(&mut egui::Ui)) -> Framed {
        let id = self.window_id();
        let asking = id.with("asking");
        let mut open = true;
        let mut out = Framed::Open;
        let question = ctx.data(|d| d.get_temp::<bool>(asking)).unwrap_or(false);
        // Review R56.5: a window keeps its place and size while what it shows changes (another
        // topic of the help, a longer list); its content scrolls. Placed by its top left corner,
        // so that it never moves to stay centred; a window that can be resized opens as high as
        // three quarters of the screen at most and keeps that height.
        // Review R57.1: it opens in the middle of the screen (`centred`); its content fills the
        // size the user drags it to.
        let screen = ctx.content_rect();
        let high = (screen.height() * 0.75).min(self.width.max(560.0));
        let width = self.width.min(screen.width() - 16.0);
        let window = egui::Window::new(self.title.clone())
            .id(id)
            .open(&mut open)
            .collapsible(false)
            .resizable(self.resizable)
            .constrain(true)
            .default_size([width, high])
            .order(egui::Order::Foreground);
        centred(ctx, id, window, egui::Vec2::ZERO, egui::vec2(width, if self.resizable { high } else { 240.0 })).show(ctx, |ui| {
            ui.add_enabled_ui(!question, |ui| {
                let buttons = ui.spacing().interact_size.y + 16.0;
                let room = (ui.available_height() - buttons).max(80.0);
                let scroll = egui::ScrollArea::vertical().id_salt(id.with("body"));
                if self.resizable {
                    // As high as the window: the content fills the height dragged to.
                    ui.allocate_ui(egui::vec2(ui.available_width(), room), |ui| scroll.auto_shrink(false).show(ui, body));
                } else {
                    // Longer at the bottom down to the edge of the screen, then it scrolls.
                    let below = screen.bottom() - ui.cursor().top() - buttons - 16.0;
                    scroll.auto_shrink([false, true]).max_height(room.min(below).max(80.0)).show(ui, body);
                }
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 24.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    match self.apply {
                        Some(title) => {
                            if ui.add_enabled(self.can_apply, egui::Button::new(openecraft_i18n::tr(title))).clicked() {
                                out = Framed::Applied;
                            }
                            if ui.button(openecraft_i18n::tr("Cancel")).clicked() {
                                out = Framed::Closed;
                            }
                        }
                        None => {
                            if ui.button(openecraft_i18n::tr("Close")).clicked() {
                                out = Framed::Closed;
                            }
                        }
                    }
                });
            });
        });
        let keys = !question && ctx.memory(|m| m.top_modal_layer().is_none());
        let esc = keys && ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let enter = keys && self.enter && self.apply.is_some() && self.can_apply && ctx.input(|i| i.key_pressed(egui::Key::Enter));
        if enter && out == Framed::Open {
            out = Framed::Applied;
        }
        let mut ask = question;
        if (!open || esc) && out == Framed::Open {
            match on_close(self.entries) {
                Some(o) => out = o,
                None => ask = true,
            }
        }
        if ask {
            let mut answer = None;
            let modal = egui::Modal::new(id.with("question")).show(ctx, |ui| {
                ui.set_max_width(360.0);
                ui.label(openecraft_i18n::tr("The entries of this window are not applied yet."));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if self.apply.is_some() && ui.add_enabled(self.can_apply, egui::Button::new(openecraft_i18n::tr("Apply"))).clicked() {
                        answer = Some(Closing::Apply);
                    }
                    if ui.button(openecraft_i18n::tr("Discard")).clicked() {
                        answer = Some(Closing::Discard);
                    }
                    if ui.button(openecraft_i18n::tr("Keep editing")).clicked() {
                        answer = Some(Closing::KeepEditing);
                    }
                });
            });
            // Esc or a click beside the question: back to the window.
            if answer.is_none() && modal.should_close() {
                answer = Some(Closing::KeepEditing);
            }
            if let Some(a) = answer {
                out = answered(a, self.can_apply);
                ask = false;
            }
        }
        ctx.data_mut(|d| {
            if ask {
                d.insert_temp(asking, true);
            } else {
                d.remove::<bool>(asking);
            }
        });
        out
    }
}

#[cfg(test)]
mod tests;
