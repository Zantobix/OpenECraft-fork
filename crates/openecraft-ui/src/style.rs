//! The look of the editor: the colours of states (errors, warnings, locks, success, work in
//! progress, changes and neutral ones) in a light and a dark variant with enough contrast
//! against the panel background, and the spacing of the shell in its densities. No widgets.

use egui::Color32;
use std::sync::atomic::{AtomicBool, Ordering};

/// Colours of states.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StateColors {
    pub error: Color32,
    pub warning: Color32,
    pub ok: Color32,
    pub lock: Color32,
    /// Work in progress (in review, in work).
    pub info: Color32,
    /// Something changed or modified (a difference, a value to take over).
    pub changed: Color32,
    /// A state that asks for nothing (planned, draft, unchanged, closed).
    pub neutral: Color32,
    /// Marker of the object snap the pointer is on.
    pub snap: Color32,
}

/// The theme shown (set by the app every frame, read by the colour functions below).
static DARK: AtomicBool = AtomicBool::new(true);

pub fn set_dark(dark: bool) {
    DARK.store(dark, Ordering::Relaxed);
}

/// Colour of errors in the theme shown.
pub fn error() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).error
}

pub fn warning() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).warning
}

pub fn ok() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).ok
}

/// Locked, released and open (not connected) states.
pub fn lock() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).lock
}

/// Work in progress.
pub fn info() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).info
}

/// Something changed.
pub fn changed() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).changed
}

/// A state that asks for nothing.
pub fn neutral() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).neutral
}

/// Marker of the object snap the pointer is on.
pub fn snap() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).snap
}

/// The state colours for a light or a dark theme.
pub fn colors(dark: bool) -> StateColors {
    if dark {
        StateColors {
            error: Color32::from_rgb(240, 110, 105),
            warning: Color32::from_rgb(235, 175, 60),
            ok: Color32::from_rgb(110, 200, 130),
            lock: Color32::from_rgb(235, 165, 70),
            info: Color32::from_rgb(110, 170, 245),
            changed: Color32::from_rgb(165, 150, 245),
            neutral: Color32::from_rgb(150, 150, 160),
            snap: Color32::from_rgb(90, 200, 235),
        }
    } else {
        StateColors {
            error: Color32::from_rgb(190, 30, 30),
            warning: Color32::from_rgb(150, 95, 0),
            ok: Color32::from_rgb(30, 120, 55),
            lock: Color32::from_rgb(160, 90, 0),
            info: Color32::from_rgb(25, 95, 180),
            changed: Color32::from_rgb(100, 70, 190),
            neutral: Color32::from_rgb(105, 105, 115),
            snap: Color32::from_rgb(0, 105, 150),
        }
    }
}

/// The colours the drawings and models of a device are marked with in the symbol editor
/// (building block B19 of its unification): the same in both themes, since they are drawn
/// on the drawing area and the pictures, not on the panel. No part of the editor has colours
/// of its own (review R53.5: no turquoise).
pub mod mark {
    /// What is not of the layer edited (the base form, other values): grey.
    pub const CONTEXT: [u8; 3] = [110, 113, 120];
    /// Changed by the value edited: green.
    pub const CHANGED: [u8; 3] = [52, 178, 92];
    /// Inherited unchanged (taken over from the base form, the variant built on or the base
    /// family): blue.
    pub const TAKEN: [u8; 3] = [64, 132, 222];
    /// What is chosen, in 2D and 3D (B19.4): magenta, the highlight of the drawings.
    pub const CHOSEN: [u8; 3] = [255, 80, 220];
    /// The layer edited (its bar, the frame of the drawing area): violet.
    pub const EDITED: [u8; 3] = [150, 92, 220];
    /// The further pieces of what is repeated per piece: grey, dashed.
    pub const REPEATED: [u8; 3] = [150, 153, 160];
    /// The mark of a rule and the numbered marks of a help picture: yellow, with a dark rim.
    pub const RULE: [u8; 3] = [250, 210, 70];
    pub const RULE_RIM: [u8; 3] = [120, 90, 0];
    /// Drawn here, hidden in another variant or value (review R61.8: a mark on the drawing
    /// area after the legend): orange.
    pub const ELSEWHERE: [u8; 3] = [236, 132, 36];
    /// The edges of a 3D model: a grey line.
    pub const EDGE: [u8; 3] = [105, 110, 120];
    /// The fill of what is drawn grey (the further pieces, what is hidden in the variant):
    /// dark grey (review R58.4: "so wie es schon mit dem Dunkelgrau war").
    pub const GREY_FILL: [u8; 3] = [92, 96, 104];
    /// The fill of the further pieces: the dark grey a shade darker, so that a model tells them
    /// from what is hidden (its legend), the same grey to the eye.
    pub const FURTHER_FILL: [u8; 3] = [84, 88, 96];
    /// The lines and edges of what is drawn grey: light, lighter than its fill and than an
    /// edge of what is drawn as it is (review R58.4: "nur eben helle Kanten").
    pub const GREY_LINE: [u8; 3] = [178, 182, 190];

    /// What an element of a drawing or a body of a model is to the variant shown (building
    /// block B19, review R58.12): the one rule of the symbol editor for the drawing area in
    /// 2D and 3D, the pictures of the cards, the further views and the legend, in every level.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum State {
        /// Of the layer edited.
        Own,
        /// Of the variant shown, from the base form or from the variant it builds on.
        Inherited,
        /// Changed by the value edited.
        Changed,
        /// A further piece of what is repeated per piece (from the second piece on).
        Further,
        /// Not of the variant shown or hidden in it, seen only with "Show the unseen pale".
        Hidden,
        /// Of the layer edited and drawn, but hidden in another variant or value (review R61.8).
        Elsewhere,
    }

    /// How an element of a [`State`] is drawn: in a colour of its own for its lines and
    /// edges and for its faces (`None`: its own colours) and whether its lines are dashed.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Look {
        pub line: Option<[u8; 3]>,
        pub fill: Option<[u8; 3]>,
        pub dashed: bool,
    }

    /// The rule (B19, review R58.12): what is the layer's own is drawn as it is; what it
    /// inherits unchanged is blue, "taken over" as the legend says (review R60.3); changed is
    /// green; grey (dark faces, light lines) only the further pieces, dashed, and what is
    /// hidden in the variant; orange what is drawn here and hidden in another variant or value
    /// (review R61.8).
    pub const RULE_TABLE: [(State, Look); 6] = [
        (State::Own, Look { line: None, fill: None, dashed: false }),
        (State::Inherited, Look { line: Some(TAKEN), fill: Some(TAKEN), dashed: false }),
        (State::Changed, Look { line: Some(CHANGED), fill: Some(CHANGED), dashed: false }),
        (State::Further, Look { line: Some(GREY_LINE), fill: Some(FURTHER_FILL), dashed: true }),
        (State::Hidden, Look { line: Some(GREY_LINE), fill: Some(GREY_FILL), dashed: false }),
        (State::Elsewhere, Look { line: Some(ELSEWHERE), fill: Some(ELSEWHERE), dashed: false }),
    ];

    /// How state `s` is drawn, from [`RULE_TABLE`].
    pub fn look(s: State) -> Look {
        RULE_TABLE.iter().find(|(x, _)| *x == s).map_or(RULE_TABLE[0].1, |(_, l)| *l)
    }

    /// The fills of what is drawn grey.
    pub fn pale_fills() -> [[u8; 3]; 2] {
        [GREY_FILL, FURTHER_FILL]
    }

    /// The contour of what is filled with the grey `fill`: its light lines (review R58.4), the
    /// same in 2D and in 3D; other fills keep the edges of a model.
    pub fn contour(fill: [u8; 3]) -> [u8; 3] {
        if pale_fills().contains(&fill) { GREY_LINE } else { EDGE }
    }
}

/// Colour `c` of [`mark`] or of an element (its own colour) for drawing on screen.
pub fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// The colours of the texts and tags of the symbol editor in a theme: names of parameters and
/// properties are normal text (none of their own), the words of a rule stand out, notes
/// take the colours of the states.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorColors {
    /// The words of a rule ("when", "otherwise", "and"): the warning colour.
    pub keyword: Color32,
    /// The rule in effect for the values shown: fill and text.
    pub in_effect_fill: Color32,
    pub in_effect: Color32,
    /// The layer edited, as text.
    pub edited: Color32,
    /// What a value changes, as text.
    pub changed: Color32,
}

/// The [`EditorColors`] of a light or a dark theme.
pub fn editor_colors(dark: bool) -> EditorColors {
    let c = colors(dark);
    EditorColors { keyword: c.warning, in_effect_fill: tinted(c.ok, dark), in_effect: c.ok, edited: c.changed, changed: c.ok }
}

/// A fill of colour `line` faint enough to carry text in the theme (the background of a note
/// or a tag): `line` over the panel at a fifth.
pub fn tinted(line: Color32, dark: bool) -> Color32 {
    let panel = if dark { egui::Visuals::dark().panel_fill } else { egui::Visuals::light().panel_fill };
    lerp(panel, line, 0.2)
}

/// The fill, frame and text of a tag in colour `line` (a mark at a row: "with IP55").
pub fn tag(line: Color32, dark: bool) -> [Color32; 3] {
    let text = if dark { lerp(line, Color32::WHITE, 0.55) } else { lerp(line, Color32::BLACK, 0.45) };
    [tinted(line, dark), line, text]
}

/// The fill and frame of a note of `level` (an explanation, a warning, an error).
pub fn note(level: Level, dark: bool) -> (Color32, Color32) {
    let c = colors(dark);
    let line = match level {
        Level::Info => c.info,
        Level::Ok => c.ok,
        Level::Warning => c.warning,
        Level::Error => c.error,
    };
    (tinted(line, dark), line)
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Severity of a status message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    #[default]
    Info,
    /// Something was done (saved, opened, exported).
    Ok,
    Warning,
    /// Something failed.
    Error,
}

impl From<openecraft_base::issue::Severity> for Level {
    /// The level a problem of a check is shown with, so that messages and problems share
    /// their colours.
    fn from(s: openecraft_base::issue::Severity) -> Level {
        use openecraft_base::issue::Severity;
        match s {
            Severity::Error => Level::Error,
            Severity::Warning => Level::Warning,
            Severity::Info => Level::Info,
        }
    }
}

impl Level {
    /// Colour of a message of this level; info messages keep `normal`.
    pub fn color(self, dark: bool, normal: Color32) -> Color32 {
        let c = colors(dark);
        match self {
            Level::Info => normal,
            Level::Ok => c.ok,
            Level::Warning => c.warning,
            Level::Error => c.error,
        }
    }
}

/// Relative luminance (WCAG 2.1).
pub fn luminance(c: Color32) -> f32 {
    let ch = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.039_28 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

/// Contrast ratio of two colours (1 … 21).
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Normal text of the strongest text contrast: about 10 : 1 against the panel in the
/// dark theme, 14 : 1 in the light one.
const STRONG_TEXT: [u8; 2] = [200, 30];
/// Text of buttons, menus and text fields at the strongest text contrast: stronger than
/// the normal text, as in egui's colours, and weaker than that of a hovered widget.
const STRONG_WIDGET_TEXT: [u8; 2] = [230, 20];
/// Weak text (hints, group names) at the strongest text contrast, as a share of the
/// normal text; egui's 0.6 stays at the weakest.
const STRONG_WEAK_ALPHA: f32 = 0.75;

/// The text colours of a theme made stronger by `amount` (0 egui's colours, 1 the
/// strongest): normal text and the text of buttons, menus and text fields lighter in the
/// dark theme and darker in the light one, weak text following it, so that it stays
/// weaker than the normal text.
pub fn contrast_visuals(v: &mut egui::Visuals, amount: f32) {
    let base = if v.dark_mode { egui::Visuals::dark() } else { egui::Visuals::light() };
    let (t, theme) = (amount.clamp(0.0, 1.0), usize::from(!v.dark_mode));
    let towards = |from: Color32, to: u8| {
        let gray = |c: u8| (c as f32 + (to as f32 - c as f32) * t).round() as u8;
        Color32::from_rgb(gray(from.r()), gray(from.g()), gray(from.b()))
    };
    v.widgets.noninteractive.fg_stroke.color = towards(base.widgets.noninteractive.fg_stroke.color, STRONG_TEXT[theme]);
    v.widgets.inactive.fg_stroke.color = towards(base.widgets.inactive.fg_stroke.color, STRONG_WIDGET_TEXT[theme]);
    v.weak_text_alpha = base.weak_text_alpha + (STRONG_WEAK_ALPHA - base.weak_text_alpha) * t;
}

/// Applies the text contrast to both themes.
pub fn text_contrast(ctx: &egui::Context, amount: f32) {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(theme, |s| contrast_visuals(&mut s.visuals, amount));
    }
}

/// Contrast ratio of the normal text against the panel at a text contrast.
pub fn text_ratio(dark: bool, amount: f32) -> f32 {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    contrast_visuals(&mut v, amount);
    contrast(v.text_color(), v.panel_fill)
}

/// Spacing of the shell (applied once at start).
pub fn apply(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| {
        Density::Compact.apply_to(&mut s.spacing);
        s.spacing.indent = 16.0;
    });
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        ctx.style_mut_of(theme, |s| frame_fields(&mut s.visuals));
    }
}

/// Text fields, combo boxes and buttons with a thin frame also at rest, so that a filter
/// or a value field stands out from the pane it is on (egui draws none in the light theme).
pub fn frame_fields(v: &mut egui::Visuals) {
    let c = if v.dark_mode { egui::Color32::from_gray(78) } else { egui::Color32::from_gray(196) };
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, c);
}

/// The tones of the surfaces. Those of the window's zones, darkest to lightest in the light
/// theme, are the frame between the panes, the tab bars of the panes and their content (the
/// panel fill); the others are what the widgets of [`crate::ui_kit`] draw on the content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tones {
    pub frame: Color32,
    pub header: Color32,
    pub content: Color32,
    pub card: Color32,
    pub card_border: Color32,
    /// Every other row of a table.
    pub row_alt: Color32,
    pub tab_active_bg: Color32,
    pub tab_active_fg: Color32,
    pub chip_bg: Color32,
    pub chip_text: Color32,
    /// Behind an icon or a badge in the accent colour `accent_fg`.
    pub accent_soft: Color32,
    pub accent_fg: Color32,
    /// Behind a text in the state colour of the same name ([`colors`]).
    pub error_bg: Color32,
    pub warning_bg: Color32,
    pub ok_bg: Color32,
    /// The button of the main action at the workbench (tablet mode) and its text.
    pub ok_button: Color32,
    pub ok_button_text: Color32,
}

pub fn tones(v: &egui::Visuals) -> Tones {
    if v.dark_mode {
        Tones {
            frame: Color32::from_gray(12),
            header: Color32::from_gray(36),
            content: v.panel_fill,
            card: Color32::from_gray(35),
            card_border: Color32::from_gray(52),
            row_alt: Color32::from_gray(32),
            tab_active_bg: Color32::from_rgb(34, 121, 189),
            tab_active_fg: Color32::WHITE,
            chip_bg: Color32::from_rgb(28, 52, 74),
            chip_text: Color32::from_rgb(125, 195, 248),
            accent_soft: Color32::from_rgba_unmultiplied(59, 150, 221, 44),
            accent_fg: Color32::from_rgb(105, 185, 248),
            error_bg: Color32::from_rgba_unmultiplied(240, 110, 105, 26),
            warning_bg: Color32::from_rgba_unmultiplied(235, 175, 60, 26),
            ok_bg: Color32::from_rgba_unmultiplied(110, 200, 130, 26),
            ok_button: Color32::from_rgb(30, 126, 62),
            ok_button_text: Color32::WHITE,
        }
    } else {
        Tones {
            frame: Color32::from_gray(206),
            header: Color32::from_gray(232),
            content: v.panel_fill,
            card: Color32::WHITE,
            card_border: Color32::from_gray(220),
            row_alt: Color32::from_rgb(240, 241, 243),
            tab_active_bg: Color32::from_rgb(23, 105, 170),
            tab_active_fg: Color32::WHITE,
            chip_bg: Color32::from_rgb(218, 236, 250),
            chip_text: Color32::from_rgb(18, 82, 135),
            accent_soft: Color32::from_rgba_unmultiplied(23, 105, 170, 28),
            accent_fg: Color32::from_rgb(20, 96, 160),
            error_bg: Color32::from_rgba_unmultiplied(190, 30, 30, 16),
            warning_bg: Color32::from_rgba_unmultiplied(150, 95, 0, 16),
            ok_bg: Color32::from_rgba_unmultiplied(30, 120, 55, 16),
            ok_button: Color32::from_rgb(24, 118, 54),
            ok_button_text: Color32::WHITE,
        }
    }
}

/// How much room the shell gives its rows and buttons: compact on the desktop, comfortable
/// for a larger look, touch for a touch screen (tablet mode at the workbench). Every pane that
/// takes its sizes from egui's spacing or the widgets of [`crate::ui_kit`] follows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    #[default]
    Compact,
    Comfortable,
    Touch,
}

/// The sizes of a [`Density`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    /// The least height of a button, a field or a row.
    pub interact: f32,
    pub button_padding: egui::Vec2,
    pub item_spacing: egui::Vec2,
}

impl Density {
    pub const ALL: [Density; 3] = [Density::Compact, Density::Comfortable, Density::Touch];

    pub fn title(self) -> &'static str {
        match self {
            Density::Compact => openecraft_i18n::tr_const!("Compact (desktop)"),
            Density::Comfortable => openecraft_i18n::tr_const!("Comfortable"),
            Density::Touch => openecraft_i18n::tr_const!("Touch (tablet)"),
        }
    }

    pub fn sizes(self) -> Sizes {
        let (interact, button_padding, item_spacing) = match self {
            Density::Compact => (20.0, egui::vec2(6.0, 3.0), egui::vec2(6.0, 4.0)),
            Density::Comfortable => (28.0, egui::vec2(9.0, 5.0), egui::vec2(8.0, 6.0)),
            // What is pressed at the workbench (wiring, mounting), with gloves or a thumb.
            Density::Touch => (WORKBENCH_TARGET, egui::vec2(12.0, 9.0), egui::vec2(8.0, 8.0)),
        };
        Sizes { interact, button_padding, item_spacing }
    }

    /// The sizes in egui's spacing.
    pub fn apply_to(self, s: &mut egui::style::Spacing) {
        let z = self.sizes();
        s.interact_size.y = z.interact;
        s.button_padding = z.button_padding;
        s.item_spacing = z.item_spacing;
    }
}

/// Gives every style of the context the sizes of `density`.
pub fn density(ctx: &egui::Context, density: Density) {
    ctx.all_styles_mut(|s| density.apply_to(&mut s.spacing));
}

/// The smallest side of what is pressed at the workbench (wiring, mounting), with gloves or a thumb:
/// the height of a row in [`Density::Touch`].
pub const WORKBENCH_TARGET: f32 = 44.0;

/// The sizes of the workbench panes, in tablet mode or not: those of [`Density::Touch`].
pub fn workbench(s: &mut egui::style::Spacing) {
    Density::Touch.apply_to(s);
}

// The sizes of the shell's own rows and frames, from the spacing of the density (`Density::apply_to`).
// Each is what it was before the densities at `Density::Compact`.

/// A row of a list with an icon and one line (the entries of File).
pub fn list_row(s: &egui::style::Spacing) -> f32 {
    s.interact_size.y + 10.0
}

/// A row of two lines (a recent project), an entry with a large icon (an export) or a square
/// preview to pick (a junction).
pub fn large_row(s: &egui::style::Spacing) -> f32 {
    s.interact_size.y + 24.0
}

/// A tab in a list of tabs on the left (the pages of Settings).
pub fn side_tab(s: &egui::style::Spacing) -> f32 {
    s.interact_size.y + 4.0
}

/// One of the three rows of a ribbon tab: the height of a small button.
pub fn ribbon_row(s: &egui::style::Spacing) -> f32 {
    s.interact_size.y + 2.0
}

/// The margin inside a card.
pub fn card_margin(s: &egui::style::Spacing) -> egui::Margin {
    margin(s.button_padding + egui::vec2(4.0, 5.0))
}

/// The margin inside a toolbar.
pub fn toolbar_margin(s: &egui::style::Spacing) -> egui::Margin {
    margin(s.button_padding + egui::vec2(2.0, 2.0))
}

fn margin(v: egui::Vec2) -> egui::Margin {
    egui::Margin::symmetric(v.x.round() as i8, v.y.round() as i8)
}

#[cfg(test)]
mod tests;
