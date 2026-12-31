//! The marks of the symbol editor, after the one rule of building block B19 (review R58.12,
//! [`mark::RULE_TABLE`]): what is the layer's own is drawn as it is; what it inherits unchanged
//! is blue, "taken over" (review R60.3); what a value changes is green; grey (dark faces, light
//! lines) only the further pieces, dashed, and what is hidden in the variant. The same everywhere: the
//! pictures of the cards, the further views and the drawing area, in 2D and in 3D. Violet is
//! the layer edited (its bar and frame, `MODE`).

use openecraft_core::geom::{p, P, R};
use openecraft_core::model::SymbolInst;
use openecraft_core::render::{self, Draw, Ink, VAnchor};
use openecraft_core::symbols::Prim;
use openecraft_core::symbols::Anchor;
use openecraft_i18n::tr_const;
use openecraft_parts::Mesh3d;
pub use openecraft_ui::style::mark::State;

/// A mark of the symbol editor: a state of [`State`] not drawn as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Not of the variant shown or hidden in it ("Show the unseen pale"): grey.
    Hidden,
    /// Changed by the value edited (an element it changes, a body it colours, moves or
    /// grows): green.
    Changed,
    /// Repeated per piece: the copies of what is drawn once for each piece, grey dashed.
    Repeated,
    /// Inherited unchanged from the base form, the variant built on or the base family: blue,
    /// "taken over" (review R60.3).
    Taken,
    /// Of the layer edited and drawn here, but hidden in another variant or value (review
    /// R61.8): orange; its properties say where ("Hidden in").
    Elsewhere,
}

use openecraft_ui::style::mark;

/// The grey of the context (concept v2 6.1), from the colour table.
pub const GREY: [u8; 3] = mark::CONTEXT;

/// The green of what a value changes (concept v2 0.10, F2).
pub const CHANGED: [u8; 3] = mark::CHANGED;

/// The blue of what a family takes over from its base family: the chain at a field, a
/// row or a value (concept v2 0.6, Mock 19).
pub const TAKEN: [u8; 3] = mark::TAKEN;

/// The violet of the layer edited: its bar, the frame of the drawing area, its card
/// (concept v2 0.10, F2).
pub const MODE: [u8; 3] = mark::EDITED;

/// The mark an element of state `s` is drawn with after the rule (none: as it is). Every way
/// of drawing asks this, so that 2D, 3D, the pictures and the legend agree (B19).
pub fn mark_of(s: State) -> Option<Mark> {
    match s {
        State::Own => None,
        State::Inherited => Some(Mark::Taken),
        State::Changed => Some(Mark::Changed),
        State::Further => Some(Mark::Repeated),
        State::Hidden => Some(Mark::Hidden),
        State::Elsewhere => Some(Mark::Elsewhere),
    }
}

impl Mark {
    pub const ALL: [Mark; 5] = [Mark::Hidden, Mark::Changed, Mark::Taken, Mark::Repeated, Mark::Elsewhere];

    /// The state of the rule it draws.
    pub fn state(self) -> State {
        match self {
            Mark::Hidden => State::Hidden,
            Mark::Changed => State::Changed,
            Mark::Repeated => State::Further,
            Mark::Taken => State::Inherited,
            Mark::Elsewhere => State::Elsewhere,
        }
    }

    /// The colour it is drawn in: its lines.
    pub fn accent(self) -> [u8; 3] {
        self.line()
    }

    /// What it means, for the legend (review R39.7: short; the pattern beside it says the
    /// colours).
    pub fn title(self) -> &'static str {
        match self {
            Mark::Hidden => tr_const!("hidden in this variant"),
            Mark::Changed => tr_const!("changed against what is inherited"),
            Mark::Repeated => tr_const!("further pieces"),
            Mark::Taken => tr_const!("taken over"),
            Mark::Elsewhere => tr_const!("hidden in another variant or value"),
        }
    }

    /// What it means in a tip: where it comes from.
    pub fn tip(self) -> &'static str {
        match self {
            Mark::Hidden => tr_const!("Grey: not drawn in the variant shown, seen because the unseen are shown pale"),
            Mark::Changed => tr_const!("Green: changed against what is inherited, by the value or variant edited or in this family (colour, place, size)"),
            Mark::Repeated => tr_const!("Grey and dashed: the further pieces of what is repeated per piece"),
            Mark::Taken => tr_const!("Blue: inherited unchanged, from the base form, the variant it builds on or the base family"),
            Mark::Elsewhere => tr_const!("Orange: drawn here, but hidden in another variant or value; its properties say where (Hidden in)"),
        }
    }

    /// Whether its lines are dashed.
    pub fn dashed(self) -> bool {
        mark::look(self.state()).dashed
    }

    /// The colour of a filled shape or a face of a body with this mark, the same in 2D and
    /// 3D (review R58.4: grey dark with light edges; a change green).
    pub fn fill(self) -> [u8; 3] {
        mark::look(self.state()).fill.unwrap_or(GREY)
    }

    /// The colour of its lines in 2D and of its edges in 3D.
    pub fn line(self) -> [u8; 3] {
        mark::look(self.state()).line.unwrap_or(GREY)
    }

    /// The colour of a body in a mesh that is to get this mark (no body of the user has
    /// it: [`free_colour`]).
    pub fn key(self) -> [u8; 3] {
        match self {
            Mark::Hidden => [1, 254, 3],
            Mark::Changed => [3, 1, 254],
            Mark::Repeated => [254, 3, 1],
            Mark::Taken => [2, 253, 252],
            Mark::Elsewhere => [253, 2, 251],
        }
    }

    /// Whether the switches of the preview `p` let it be drawn (review R58.15: every colour of
    /// the rule can be switched off; what is hidden is drawn only when shown pale).
    pub fn on(self, p: super::family::Preview) -> bool {
        match self {
            Mark::Changed => p.derived,
            Mark::Repeated => p.repeated,
            Mark::Taken => p.inherited,
            Mark::Elsewhere => p.elsewhere,
            Mark::Hidden => true,
        }
    }
}

/// Colour `c` of a body, moved off the colours of the marks so that it is never taken
/// for one.
pub fn free_colour(c: [u8; 3]) -> [u8; 3] {
    if Mark::ALL.iter().any(|m| m.key() == c || m.fill() == c) || c == super::family::bodies::CUT {
        [c[0].saturating_add(1).max(2), c[1], c[2]]
    } else {
        c
    }
}

/// The marks a model `mesh` made with [`striped`] shows (review R39.3: the legend names
/// only those), in the order of [`Mark::ALL`].
pub fn used_in_mesh(mesh: &Mesh3d) -> Vec<Mark> {
    Mark::ALL.into_iter().filter(|m| mesh.colors.iter().any(|c| *c == m.fill() || *c == m.key())).collect()
}

/// Gives the triangles of the colours of the marks in `mesh` the colour each is drawn in
/// (concept v2 F1: no stripes).
pub fn striped(mesh: &mut Mesh3d) {
    for c in &mut mesh.colors {
        if let Some(m) = Mark::ALL.iter().find(|m| m.key() == *c) {
            *c = m.fill();
        }
    }
}

/// Draws through `inner` with the pattern of `mark`: lines broken into grey and coloured
/// pieces (hatched: grey with short slanted strokes), texts grey. The pieces are some
/// pixels long whatever the zoom.
pub struct PatternDraw<'a> {
    pub inner: &'a mut dyn Draw,
    pub mark: Mark,
}

impl PatternDraw<'_> {
    /// The length of a piece of the pattern in mm (6 pixels of the screen).
    fn period(&self) -> f32 {
        let px = self.inner.view().map_or(4.0, |(_, px)| px).max(0.01);
        (6.0 / px).clamp(0.05, 50.0)
    }

    /// The path through `pts` in the colour of the mark, the dashes running on along it. It is
    /// drawn as whole polylines: a flattened curve has pieces shorter than a pixel, which the
    /// screen drops when each is drawn as a line of its own.
    fn path(&mut self, pts: &[P], closed: bool, width: f32) {
        let ink = Ink::Color(self.mark.line());
        if !self.mark.dashed() {
            if let ([a, b], false) = (pts, closed) {
                self.inner.line(*a, *b, width, ink, false);
            } else {
                self.inner.poly(pts, closed, width, ink, false);
            }
            return;
        }
        let per = self.period();
        let ring = if closed { pts.first() } else { None };
        let mut run: Vec<P> = Vec::new();
        let mut s = 0.0;
        let all: Vec<P> = pts.iter().chain(ring).copied().collect();
        for w in all.windows(2) {
            let (a, b) = (w[0], w[1]);
            let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
            if len <= 1e-6 {
                continue;
            }
            let at = |t: f32| p(a.x + (b.x - a.x) * t / len, a.y + (b.y - a.y) * t / len);
            let mut t = 0.0;
            while t < len {
                let k = ((s + t) / per + 1e-4).floor();
                let next = ((k + 1.0) * per - s).min(len);
                if k as i64 % 2 == 0 {
                    if run.is_empty() {
                        run.push(at(t));
                    }
                    run.push(at(next));
                } else if !run.is_empty() {
                    self.run(&std::mem::take(&mut run), width);
                }
                t = next;
            }
            s += len;
        }
        if !run.is_empty() {
            self.run(&run, width);
        }
    }

    /// One dash: a straight one as a line, one over several pieces as one polyline.
    fn run(&mut self, pts: &[P], width: f32) {
        let ink = Ink::Color(self.mark.line());
        match pts {
            [a, b] => self.inner.line(*a, *b, width, ink, false),
            _ => self.inner.poly(pts, false, width, ink, false),
        }
    }
}

impl Draw for PatternDraw<'_> {
    fn view(&self) -> Option<(R, f32)> {
        self.inner.view()
    }
    fn line(&mut self, a: P, b: P, width: f32, _: Ink, _: bool) {
        if self.mark.dashed() {
            self.path(&[a, b], false, width);
        } else {
            self.inner.line(a, b, width, Ink::Color(self.mark.line()), false);
        }
    }
    fn poly(&mut self, pts: &[P], closed: bool, width: f32, _: Ink, fill: bool) {
        if fill {
            self.inner.poly(pts, closed, 0.0, Ink::Color(self.mark.fill()), true);
        }
        self.path(pts, closed && pts.len() > 2, width);
    }
    fn circle(&mut self, c: P, r: f32, width: f32, ink: Ink, fill: bool) {
        let n = 32;
        let pts: Vec<P> = (0..n).map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            p(c.x + r * a.cos(), c.y + r * a.sin())
        }).collect();
        self.poly(&pts, true, width, ink, fill);
    }
    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, _: Ink) {
        self.inner.text(pos, text, size, h, v, Ink::Color(self.mark.line()));
    }
}

/// Draws `prims` through `d`, with the pattern of `mark` or (none) as they are.
pub fn drawn(d: &mut dyn Draw, prims: &[Prim], mark: Option<Mark>) {
    match mark {
        Some(mark) => render::draw_prims(&mut PatternDraw { inner: d, mark }, prims, &SymbolInst::default(), Ink::Line),
        None => render::draw_prims(d, prims, &SymbolInst::default(), Ink::Line),
    }
}

/// Draws the elements `under` the drawing edited (the context) through `d`, each after the
/// rule for its state in `states` (B19, review R58.12; an element without one is inherited:
/// blue, review R60.3). The marks it used, in the order of [`Mark::ALL`].
pub fn under_drawn(d: &mut dyn Draw, under: &[Prim], states: &[State], inst: &SymbolInst) -> Vec<Mark> {
    let mut used = Vec::new();
    for (i, q) in under.iter().enumerate() {
        let mark = mark_of(states.get(i).copied().unwrap_or(State::Inherited)).filter(|_| !openecraft_core::symbols::layers::is_pin_label(under, i));
        match mark {
            Some(mark) => render::draw_prims(&mut PatternDraw { inner: d, mark }, std::slice::from_ref(q), inst, Ink::Line),
            None => render::draw_prims(d, std::slice::from_ref(q), inst, Ink::Line),
        }
        used.extend(mark);
    }
    Mark::ALL.into_iter().filter(|m| used.contains(m)).collect()
}

/// The state of an own element of the drawing area after the rule (B19): changed green, else
/// hidden in another value or variant orange (review R61.8, as in 3D), else as it is.
pub fn own_state(changed: bool, elsewhere: bool) -> State {
    match (changed, elsewhere) {
        (true, _) => State::Changed,
        (false, true) => State::Elsewhere,
        _ => State::Own,
    }
}

/// `states` with the colours switched off drawn as they are (review R58.15, B19: *Mark changes*,
/// *Mark inherited* and *Mark repeated*, the same switches for the drawing area, the cards and the
/// further views).
pub fn switched(states: &[State], p: super::family::Preview) -> Vec<State> {
    states.iter().map(|s| match mark_of(*s) {
        Some(m) if !m.on(p) => State::Own,
        _ => *s,
    }).collect()
}

/// What a value changes and what a row inherits on a card with *Mark changes* or *Mark
/// inherited* off drawn as the own elements (review R58.15: the one switch holds for the cards
/// too).
pub fn card_changes(ghost: &mut Vec<Prim>, own: &mut Vec<Prim>, changed: &mut Vec<Prim>, p: super::family::Preview) {
    if !p.derived {
        own.append(changed);
    }
    if !p.inherited {
        own.append(ghost);
    }
}

/// The states of the context `under` of a drawing area (`len` elements) as the editor puts it
/// together: the layers of the number at `counted` and the further pieces at `further` are
/// further pieces, the rest of the base form from `peers` on the own elements, the others
/// inherited (B19, review R58.12).
pub fn context_states(counted: std::ops::Range<usize>, further: std::ops::Range<usize>, peers: Option<usize>, len: usize) -> Vec<State> {
    let peers = peers.unwrap_or(len);
    states_of(&[(counted.start, State::Inherited), (counted.len(), State::Further), (further.start.saturating_sub(counted.end), State::Inherited), (further.len(), State::Further), (peers.saturating_sub(further.end), State::Inherited), (len.saturating_sub(peers), State::Own)])
}

/// The marks the preview `p` draws after the rule of B19 (review R58.12): what the value
/// edited changes with [`Preview::derived`], the further pieces with [`Preview::repeated`],
/// what is inherited unchanged with [`Preview::inherited`] (review R60.3).
pub fn marks_of(p: super::family::Preview) -> [Option<Mark>; 3] {
    [State::Changed, State::Further, State::Inherited].map(|s| mark_of(s).filter(|m| m.on(p)))
}

/// The icons of the further views (R36.8, R37.12; B15.3): their switch, name, icon and tip. The
/// colours are switched at their lines of the legend (decision 25.12.2026).
pub fn preview_switches(p: &mut super::family::Preview) -> [(&mut bool, &'static str, openecraft_ui::icons::Icon, &'static str); 2] {
    [
        (&mut p.filled, tr_const!("Fill in variables"), openecraft_ui::icons::Icon::Text, tr_const!("Shows the texts with their variables filled in, {count} as the number of pieces shown")),
        (&mut p.mounting, tr_const!("Show mounting"), openecraft_ui::icons::Icon::Wall, tr_const!("Shows the wall or the mounting rail the device is mounted on, seen through")),
    ]
}

/// The small icon buttons of the preview (R36.8).
pub fn preview_icons(ui: &mut egui::Ui, p: &mut super::family::Preview) {
    for (on, name, icon, tip) in preview_switches(p) {
        if openecraft_ui::icons::toggle_button(ui, icon, &format!("{} – {}", openecraft_i18n::tr(name), openecraft_i18n::tr(tip)), *on).clicked() {
            *on = !*on;
        }
    }
}

/// What the drawing area offers of its switches (B12.8, B15.3): *Show context* where something
/// besides what is edited can be shown, *Show mounting* in 3D and on the plan symbol, *Show
/// without the rules* where a rule changes an element at the values shown (B13.7), *Fill in
/// variables* where a text has variables (R61.3; the setting of the further views too).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Offer {
    pub context: bool,
    pub mounting: bool,
    pub unruled: bool,
    pub filled: bool,
}

/// One switch of the drawing area: its icon, name, tip, whether it is on and whether it can be
/// used.
pub struct Switch {
    pub icon: openecraft_ui::icons::Icon,
    pub name: &'static str,
    pub tip: &'static str,
    pub on: bool,
    pub enabled: bool,
}

/// What a switch of the drawing area does when clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    Context,
    Mounting,
    Filled,
    Unruled,
    Result,
    Follows,
    FurtherViews,
}

/// The switches of the display as small icons at the drawing area (B12.8, B15.3; decision
/// 25.12.2026: not in the ribbon), the same in 2D and in 3D, in their order; only those that can
/// do something there (review R61.2: a switch that cannot act is not shown, not greyed).
pub fn canvas_switches(se: &super::SymbolEditor, offer: Offer) -> Vec<(Toggle, Switch)> {
    use openecraft_ui::icons::Icon;
    let [(filled, filled_name, filled_icon, filled_tip), _] = preview_switches(&mut se.preview.clone()).map(|(on, n, i, t)| (*on, n, i, t));
    vec![
        (Toggle::Context, Switch { icon: Icon::Eye, name: tr_const!("Show context"), tip: tr_const!("Shows what the base configuration draws besides what is edited, as it is; it cannot be chosen. What the value edited changes is green and can be chosen"), on: se.canvas.context, enabled: offer.context }),
        (Toggle::Mounting, Switch { icon: Icon::Wall, name: tr_const!("Show mounting"), tip: tr_const!("Shows the wall or the mounting rail the device is mounted on (3D: always seen through; plan symbol: the line of the wall)"), on: se.canvas.mounting, enabled: offer.mounting }),
        (Toggle::Filled, Switch { icon: filled_icon, name: filled_name, tip: filled_tip, on: filled, enabled: offer.filled }),
        (Toggle::Unruled, Switch { icon: Icon::Region, name: tr_const!("Place without the rules"), tip: tr_const!("Shows dashed where an element would be without the rules that change it with the values shown"), on: se.canvas.unruled, enabled: offer.unruled }),
        (Toggle::Result, Switch { icon: Icon::Check, name: tr_const!("Result"), tip: tr_const!("Shows only what the device has with the values shown, as it is: nothing grey, nothing pale, no marks; the switches before come back when it is switched off"), on: result_shown(se), enabled: true }),
        (Toggle::Follows, Switch { icon: Icon::Chain, name: tr_const!("Display follows editing"), tip: tr_const!("On: the value or variant edited is always shown. Off: the drawing area keeps showing the values chosen under Shown values while something else is edited; a note over the drawing area says so"), on: se.canvas.follows, enabled: true }),
        (Toggle::FurtherViews, Switch { icon: Icon::Panes, name: tr_const!("Further views"), tip: tr_const!("The two views not edited, with the values shown; a click goes there: a window of its own, or docked at the left or the right (the menu of its tab)"), on: se.preview_window, enabled: !matches!(se.doc, super::family::Doc::None) }),
    ]
    .into_iter()
    .filter(|(_, s)| s.enabled)
    .collect()
}

/// Switch `t` of the drawing area clicked.
pub fn toggle(ctx: &egui::Context, se: &mut super::SymbolEditor, t: Toggle) {
    match t {
        Toggle::Context => se.canvas.context = !se.canvas.context,
        Toggle::Mounting => se.canvas.mounting = !se.canvas.mounting,
        Toggle::Filled => se.preview.filled = !se.preview.filled,
        Toggle::Unruled => se.canvas.unruled = !se.canvas.unruled,
        Toggle::Result => switch_result(se),
        Toggle::Follows => switch_follows(ctx, se),
        Toggle::FurtherViews => se.preview_window = !se.preview_window,
    }
}

/// The switches of [`canvas_switches`] as small icons in the bottom right corner of the drawing
/// area `area` (B12.8, B15.3), over what is drawn there, in 2D and in 3D alike.
pub fn switch_icons(ui: &mut egui::Ui, area: egui::Rect, se: &mut super::SymbolEditor, offer: Offer) {
    use openecraft_i18n::tr;
    let switches = canvas_switches(se, offer);
    let size = ui.spacing().interact_size.y;
    let gap = ui.spacing().item_spacing.x;
    let width = switches.len() as f32 * (size + gap) - gap;
    let at = egui::Rect::from_min_size(area.right_bottom() - egui::vec2(width + 8.0, size + 8.0), egui::vec2(width, size));
    let back = ui.visuals().window_fill.gamma_multiply(0.85);
    ui.painter().rect_filled(at.expand(3.0), 4.0, back);
    let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let mut clicked = None;
    for (t, s) in switches {
        let r = openecraft_ui::icons::toggle_button(&mut bar, s.icon, &format!("{} – {}", tr(s.name), tr(s.tip)), s.on);
        if r.clicked() {
            clicked = Some(t);
        }
    }
    if let Some(t) = clicked {
        toggle(ui.ctx(), se, t);
    }
}

/// Whether the colour of `mark` is switched on (review R58.15: every colour can be switched
/// off; what is hidden is drawn only when shown pale).
pub fn mark_on(se: &super::SymbolEditor, mark: Mark) -> bool {
    match mark {
        Mark::Hidden => se.expert.faded,
        _ => mark.on(se.preview),
    }
}

/// The colour of `mark` switched on or off at its line of the legend (decision 25.12.2026).
pub fn switch_mark(se: &mut super::SymbolEditor, mark: Mark) {
    let on = match mark {
        Mark::Hidden => &mut se.expert.faded,
        Mark::Changed => &mut se.preview.derived,
        Mark::Repeated => &mut se.preview.repeated,
        Mark::Taken => &mut se.preview.inherited,
        Mark::Elsewhere => &mut se.preview.elsewhere,
    };
    *on = !*on;
}

/// The lines of the legend: the marks `used` in the picture (review R39.3) and those switched
/// off (so that they can be switched on again there); what is hidden only when there is some
/// (`unseen`).
pub fn legend_rows(se: &super::SymbolEditor, used: &[Mark], unseen: bool) -> Vec<Mark> {
    Mark::ALL.into_iter().filter(|m| used.contains(m) || (!mark_on(se, *m) && (*m != Mark::Hidden || unseen))).collect()
}

/// The marks the legend of the 2D drawing area names: every colour of the rule, what is hidden
/// only when there is some, orange only when an element is hidden in another value or variant
/// (review R61.8, R39.3).
pub fn canvas_marks_2d(se: &super::SymbolEditor) -> Vec<Mark> {
    Mark::ALL.into_iter().filter(|m| match m {
        Mark::Hidden => se.unseen > 0,
        Mark::Elsewhere => !se.elsewhere_2d.is_empty(),
        _ => true,
    }).collect()
}

/// One line of the legend in `rect`: the eye (open: the colour is on), the swatch and the short
/// title; a click switches the colour (decision 25.12.2026: the colours are switched at their
/// line of the legend).
pub fn legend_switch(ui: &mut egui::Ui, rect: egui::Rect, se: &mut super::SymbolEditor, mark: Mark) -> egui::Response {
    use openecraft_i18n::tr;
    let on = mark_on(se, mark);
    let resp = ui.interact(rect, ui.scope_id().with(("symed_legend", mark.title())), egui::Sense::click());
    let painter = ui.painter();
    if resp.hovered() {
        painter.rect_filled(rect.expand(1.0), 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let text = if on { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    let font = egui::TextStyle::Body.resolve(ui.style());
    let h = rect.height();
    let eye = egui::Rect::from_min_size(rect.left_top(), egui::vec2(h, h));
    openecraft_ui::icons::paint(painter, eye.shrink(2.0), if on { openecraft_ui::icons::Icon::Eye } else { openecraft_ui::icons::Icon::EyeOff }, text);
    let sw = egui::Rect::from_min_size(egui::pos2(eye.right() + 4.0, rect.center().y - 5.5), egui::vec2(22.0, 11.0));
    if on {
        swatch(painter, sw, mark);
    } else {
        painter.rect_stroke(sw.shrink2(egui::vec2(0.0, 2.0)), 2.0, egui::Stroke::new(1.0, text), egui::StrokeKind::Inside);
    }
    painter.text(egui::pos2(sw.right() + 6.0, rect.center().y), egui::Align2::LEFT_CENTER, tr(mark.title()), font, text);
    let tip = if on { tr("A click switches this colour off") } else { tr("A click switches this colour on") };
    let resp = resp.on_hover_text(format!("{}\n{}", tr(mark.tip()), tip));
    if resp.clicked() {
        switch_mark(se, mark);
    }
    resp
}

/// The width a line of [`legend_switch`] takes for `mark`.
pub fn legend_width(ui: &egui::Ui, mark: Mark) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let h = font.size + 6.0;
    h + 4.0 + 22.0 + 6.0 + ui.painter().layout_no_wrap(openecraft_i18n::tr(mark.title()).to_string(), font, ui.visuals().text_color()).size().x
}

/// The legend of the further views, a line under the other (R37.6), each a switch of its
/// colour as at the drawing area ([`legend_switch`]).
pub fn legend_list(ui: &mut egui::Ui, se: &mut super::SymbolEditor, used: &[Mark], unseen: bool) {
    let h = egui::TextStyle::Body.resolve(ui.style()).size + 6.0;
    for mark in legend_rows(se, used, unseen) {
        let (r, _) = ui.allocate_exact_size(egui::vec2(legend_width(ui, mark), h), egui::Sense::hover());
        legend_switch(ui, r, se, mark);
    }
}

/// A line of the legend of a drawing area (review R61.4: the same lines in 2D and 3D).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegendLine {
    /// The frame of the layer edited (violet).
    Edited,
    /// A mark of the rule (B19), a switch of its colour.
    Mark(Mark),
    /// A connection point (red ring).
    Connection,
}

/// Where the lines of the legend of drawing area `area` stand, each `widths` wide and `h` high:
/// one under the other in its lower left corner (review R39.3, R61.4: one place in 2D and 3D).
pub fn legend_rects(area: egui::Rect, widths: &[f32], h: f32) -> Vec<egui::Rect> {
    let n = widths.len();
    widths.iter().enumerate().map(|(i, w)| egui::Rect::from_min_size(egui::pos2(area.left() + 8.0, area.bottom() - 8.0 - h * (n - i) as f32), egui::vec2(*w, h))).collect()
}

/// The legend of drawing area `area` in its lower left corner (review R39.3; R61.4: in 2D and 3D
/// at the same place, from this one function): the frame of the layer edited (`moded`), the
/// marks `used` and those switched off, each a switch of its colour ([`legend_switch`]), and the
/// connection points.
pub fn canvas_legend(ui: &mut egui::Ui, area: egui::Rect, se: &mut super::SymbolEditor, used: &[Mark], (unseen, moded): (bool, bool)) {
    use openecraft_i18n::tr;
    let mut lines: Vec<LegendLine> = moded.then_some(LegendLine::Edited).into_iter().collect();
    lines.extend(legend_rows(se, used, unseen).into_iter().map(LegendLine::Mark));
    lines.push(LegendLine::Connection);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let h = font.size + 6.0;
    let plain = |ui: &egui::Ui, t: &str| h + 4.0 + 22.0 + 6.0 + ui.painter().layout_no_wrap(t.to_string(), font.clone(), ui.visuals().text_color()).size().x;
    let widths: Vec<f32> = lines.iter().map(|l| match l {
        LegendLine::Edited => plain(ui, tr("layer edited")),
        LegendLine::Mark(m) => legend_width(ui, *m),
        LegendLine::Connection => plain(ui, tr("connection point")),
    }).collect();
    let rects = legend_rects(area, &widths, h);
    if let (Some(first), Some(last)) = (rects.first(), rects.last()) {
        let back = egui::Rect::from_min_max(first.left_top(), egui::pos2(rects.iter().map(|r| r.right()).fold(last.right(), f32::max), last.bottom()));
        ui.painter().rect_filled(back.expand(3.0), 4.0, ui.visuals().window_fill.gamma_multiply(0.85));
        let frame = ui.ctx().cumulative_frame_nr();
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(LEGEND_RECT), (back.expand(3.0), frame)));
    }
    let dark = ui.visuals().dark_mode;
    for (line, r) in lines.into_iter().zip(rects) {
        let sw = egui::Rect::from_min_size(egui::pos2(r.left() + h + 4.0, r.center().y - 5.5), egui::vec2(22.0, 11.0));
        let text = |ui: &egui::Ui, t: &str| ui.painter().text(egui::pos2(sw.right() + 6.0, r.center().y), egui::Align2::LEFT_CENTER, t, font.clone(), ui.visuals().weak_text_color());
        match line {
            LegendLine::Mark(m) => {
                legend_switch(ui, r, se, m);
            }
            LegendLine::Edited => {
                ui.painter().rect_stroke(sw.shrink2(egui::vec2(4.0, 0.5)), 1.0, egui::Stroke::new(1.5, ink(MODE)), egui::StrokeKind::Inside);
                text(ui, tr("layer edited"));
            }
            LegendLine::Connection => {
                ui.painter().circle_stroke(sw.center(), 3.5, egui::Stroke::new(1.5, openecraft_canvas::panel_ui::mesh_view::connection_colour(dark)));
                text(ui, tr("connection point"));
            }
        }
    }
}

/// Whether the drawing area shows only the result (A-R54.V.3, B13.7): *Result* switched on and
/// none of the switches it set changed since – the context shown, no marks, nothing pale.
pub fn result_shown(se: &super::SymbolEditor) -> bool {
    se.canvas.before.is_some() && result_shown_with(result_switches(se))
}

/// *Result* switched (A-R54.V.3: "Nichtgeltendes ausgegraut, Schalter Ergebnis blendet es aus"):
/// on, the context is shown and every grey or coloured mark is off (what the values hide is not
/// drawn, changes and further pieces as they are); off, the switches are as before.
pub fn switch_result(se: &mut super::SymbolEditor) {
    let now = result_switches(se);
    let next = match se.canvas.before.take() {
        Some(before) if result_shown_with(now) => before,
        _ => {
            se.canvas.before = Some(now);
            [true, false, false, false, false, false]
        }
    };
    [se.canvas.context, se.preview.derived, se.preview.repeated, se.expert.faded, se.preview.inherited, se.preview.elsewhere] = next;
}

/// The switches *Result* sets: the context, then every colour of the rule (R61.8: orange too).
fn result_switches(se: &super::SymbolEditor) -> [bool; 6] {
    [se.canvas.context, se.preview.derived, se.preview.repeated, se.expert.faded, se.preview.inherited, se.preview.elsewhere]
}

fn result_shown_with([context, derived, repeated, faded, inherited, elsewhere]: [bool; 6]) -> bool {
    context && !derived && !repeated && !faded && !inherited && !elsewhere
}

/// *Display follows editing* switched (A-R54.V.2): off, the variant shown now stays shown and a
/// message says so at once (the note over the drawing area stays); on, what is edited is shown.
pub fn switch_follows(ctx: &egui::Context, se: &mut super::SymbolEditor) {
    se.canvas.follows = !se.canvas.follows;
    if !se.canvas.follows {
        se.canvas.shown_variant.clone_from(&se.look);
        super::family::toast(ctx, openecraft_i18n::tr("The display no longer follows the editing: it shows the values chosen under Shown values, also while something else is edited").to_string(), false);
    }
}

/// The states of the context of a drawing area made of parts one after the other: each part
/// as many elements in one state (B19).
pub fn states_of(parts: &[(usize, State)]) -> Vec<State> {
    parts.iter().flat_map(|(n, s)| std::iter::repeat_n(*s, *n)).collect()
}

/// Colour `c` of the marks for drawing on screen.
pub fn ink(c: [u8; 3]) -> egui::Color32 {
    openecraft_ui::style::rgb(c)
}

/// The colours of the 2D drawing area: what is chosen magenta, as in 3D (B19.4, mouse test
/// P22b: it was the orange of the page editor). A symbol here stands on no page: the colours of
/// the design, not of the sheets the user chose for the pages, on the ground of the 3D view, so
/// that every view of the editor (schematic, plan, 3D, the pictures of the values) has one
/// background (R63.1: the plan drawn on a white sheet in the dark design).
pub fn palette(dark: bool) -> crate::editor::Palette {
    let paper = crate::panel_ui::mesh_view::background(dark);
    crate::editor::Palette { selected: ink(mark::CHOSEN), paper, ..crate::editor::Palette::on_ui(dark) }
}

/// A small field painted with the pattern of `mark` in `rect` (the legend).
pub fn swatch(painter: &egui::Painter, rect: egui::Rect, mark: Mark) {
    let colour = ink(mark.line());
    let y = rect.center().y;
    if mark.dashed() {
        let mut x = rect.left();
        while x < rect.right() {
            painter.line_segment([egui::pos2(x, y), egui::pos2((x + 4.0).min(rect.right()), y)], egui::Stroke::new(2.5, colour));
            x += 7.0;
        }
    } else {
        painter.rect_filled(rect.shrink2(egui::vec2(0.0, 2.0)), 2.0, colour);
    }
}

/// Where a message stands: at the bottom in the middle of the drawing area `canvas` (else of
/// the window `screen`), a little above the edge; above the legend of the drawing area
/// (`legend`) where that is drawn (TV7 b: it covered the orange line of the legend).
pub fn message_place(canvas: Option<egui::Rect>, legend: Option<egui::Rect>, screen: egui::Rect) -> egui::Pos2 {
    let at = canvas.unwrap_or(screen).center_bottom() - egui::vec2(0.0, 16.0);
    match legend {
        Some(l) if l.bottom() > at.y - 1.0 && l.top() < at.y => egui::pos2(at.x, at.y.min(l.top() - 8.0)),
        _ => at,
    }
}

/// Where the legend of the drawing area was drawn in the frame before ([`marks::canvas_legend`]),
/// with the number of that frame.
pub const LEGEND_RECT: &str = "symed_legend_rect";

/// The legend of the drawing area drawn in this frame or the one before.
pub fn legend_rect(ctx: &egui::Context) -> Option<egui::Rect> {
    let now = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<(egui::Rect, u64)>(egui::Id::unique(LEGEND_RECT))).filter(|(_, n)| *n + 1 >= now).map(|(r, _)| r)
}

#[cfg(test)]
mod tests;
