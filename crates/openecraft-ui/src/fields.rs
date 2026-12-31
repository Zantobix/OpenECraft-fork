//! The fields of the editor (building block B9 of the unification of the family editor): one
//! field for each kind of value, the same wherever it is shown – properties, rule window,
//! preview bar, overview, dialogs. A row has one form: the label in a column of fixed width,
//! the field, then what comes after it (where the value comes from, the mark of its rules);
//! every row has the same height, also a choice of several values (it is a list, not a row
//! of buttons that may wrap onto the next row). Numbers are written as the language writes
//! them and typed with a comma or a point; a field with arrows has one pair, one above the
//! other, and stops at its ends.

use crate::icons::{self, Icon};

/// The width of the column of the labels.
pub const LABEL_WIDTH: f32 = 130.0;

/// The width of every list to choose from (B9.10), the same in every row.
pub const CHOICE_WIDTH: f32 = 130.0;

/// The narrowest a field is in a row before it goes under its label (B9.7).
pub const FIELD_MIN_WIDTH: f32 = 90.0;

/// How much a dragged whole number changes per point: one step for some 40 points, so that
/// a small number (of pieces) does not jump to its largest (review R33.1).
pub const INTEGER_DRAG_SPEED: f64 = 0.025;

/// How many points a dragged number takes for one step of its kind.
const POINTS_PER_STEP: f64 = 8.0;

/// The height of every row of fields.
pub fn row_height(ui: &egui::Ui) -> f32 {
    ui.spacing().interact_size.y.max(ui.text_style_height(&egui::TextStyle::Body)) + 2.0
}

/// Whether a row of `width` puts its field under the label (B9.7).
pub fn stacked(width: f32) -> bool {
    width < LABEL_WIDTH + FIELD_MIN_WIDTH
}

/// One row: `label` in the column of the labels, `tip` on it, then the field `add`. Gives
/// what `add` gives. Every row has the height [`row_height`]; in a narrow column, or where the
/// label is longer than its column, the field stands under the label, both rows of that
/// height.
pub fn row<R>(ui: &mut egui::Ui, label: &str, tip: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    row_needing(ui, label, tip, FIELD_MIN_WIDTH, add)
}

/// [`row`] for a field `need` points wide (a vector, a list): where it does not fit beside its
/// label it stands under it (B9.7), never beyond the right edge of its column.
pub fn row_needing<R>(ui: &mut egui::Ui, label: &str, tip: &str, need: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let h = row_height(ui);
    let width = ui.available_width();
    // The label at the left of its column, as in every list of properties (not centred).
    // Over its field in a column narrower than the label, the label wraps instead of being cut
    // (R63.3: "Blockaus…" on a narrow card); beside it, it is cut to its column.
    let label_at = |ui: &mut egui::Ui, w: f32, over: bool| {
        let text = egui::RichText::new(label);
        let resp = ui.allocate_ui_with_layout(egui::vec2(w, h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_size(egui::vec2(w, h));
            let shown = egui::Label::new(text).selectable(false);
            ui.add(if over { shown.wrap() } else { shown.truncate() })
        });
        if !tip.is_empty() {
            resp.inner.on_hover_text(tip);
        }
    };
    // A label is never cut where the row can stand under it: one longer than its column puts
    // the field under it, as a narrow column does.
    let long = ui.painter().layout_no_wrap(label.to_string(), egui::TextStyle::Body.resolve(ui.style()), egui::Color32::WHITE).size().x > LABEL_WIDTH - ui.spacing().item_spacing.x;
    if stacked(width) || long || width < LABEL_WIDTH + need {
        ui.allocate_ui_with_layout(egui::vec2(width, h), egui::Layout::left_to_right(egui::Align::Center), |ui| label_at(ui, width, true));
        // B24.4: what does not fit beside the field (the arrow back) goes to the next line.
        return ui.allocate_ui_with_layout(egui::vec2(width, h), egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true), |ui| {
            ui.set_min_height(h);
            add(ui)
        })
        .inner;
    }
    ui.allocate_ui_with_layout(egui::vec2(width, h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_height(h);
        ui.allocate_ui_with_layout(egui::vec2(LABEL_WIDTH, h), egui::Layout::left_to_right(egui::Align::Center), |ui| label_at(ui, LABEL_WIDTH, false));
        add(ui)
    })
    .inner
}

/// The width of the mark at the right end of a [`row_marked`].
pub const MARK_WIDTH: f32 = 60.0;

/// The mark of the rules of a field (review R61.5, B10.3): a small fork beside the field, the
/// same at every field, level and view. Without rules a pale outline; with `n` rules filled in
/// the colour of the words of rules with their number; edited in the rule window (`editing`) a
/// thicker line in the colour of the rule in effect. A click opens the rules of the field.
pub fn rule_mark(ui: &mut egui::Ui, n: usize, editing: bool) -> egui::Response {
    let e = crate::style::editor_colors(ui.visuals().dark_mode);
    let weak = ui.visuals().weak_text_color();
    let (fill, ink, line) = if n > 0 { (e.keyword, egui::Visuals::light().strong_text_color(), e.keyword) } else { (egui::Color32::TRANSPARENT, weak, weak) };
    let line = if editing { egui::Stroke::new(2.0, e.in_effect) } else { egui::Stroke::new(1.0, line) };
    let number = (n > 0).then(|| ui.painter().layout_no_wrap(n.to_string(), egui::TextStyle::Small.resolve(ui.style()), ink));
    let h = row_height(ui).min(18.0);
    let w = 18.0 + number.as_ref().map_or(0.0, |g| g.size().x + 3.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    let fill = if resp.hovered() && n == 0 { ui.visuals().widgets.hovered.weak_bg_fill } else { fill };
    ui.painter().rect(rect, 3.0, fill, line, egui::StrokeKind::Inside);
    let icon = egui::Rect::from_center_size(egui::pos2(rect.left() + 9.0, rect.center().y), egui::vec2(13.0, 13.0));
    icons::paint(ui.painter(), icon, Icon::Branch, ink);
    if let Some(g) = number {
        ui.painter().galley(egui::pos2(icon.right() + 1.0, rect.center().y - g.size().y / 2.0), g, ink);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The width a vector field of `axes` axes takes (B9.3), `menu`: with the menu of each axis.
pub fn vector_width(ui: &egui::Ui, axes: usize, menu: bool) -> f32 {
    let gap = ui.spacing().item_spacing.x;
    let one = 10.0 + ui.spacing().interact_size.x + 16.0 + 3.0 * gap + if menu { 24.0 } else { 0.0 };
    one * axes as f32
}

/// [`row`] with `mark` at its right end (the button of the rules of a value in Expert). Where
/// a field `need` points wide and the mark do not fit beside the label, the label and the
/// mark stand in the first row and the field under them (B9.7), so that a field never runs
/// under the mark.
pub fn row_marked<R>(ui: &mut egui::Ui, label: &str, tip: &str, need: f32, mark: impl FnOnce(&mut egui::Ui), add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let width = ui.available_width();
    if width >= LABEL_WIDTH + need + MARK_WIDTH {
        return row(ui, label, tip, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                mark(ui);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), add).inner
            })
            .inner
        });
    }
    // The label and the mark in one row, the mark keeps its place; a long label wraps (R63.3).
    let h = row_height(ui);
    ui.allocate_ui_with_layout(egui::vec2(width, h), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.set_min_height(h);
        mark(ui);
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let resp = ui.add(egui::Label::new(label).wrap().selectable(false));
            if !tip.is_empty() {
                resp.on_hover_text(tip);
            }
        });
    });
    ui.allocate_ui_with_layout(egui::vec2(width, h), egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true), |ui| {
        ui.set_min_height(h);
        add(ui)
    })
    .inner
}

/// A number as the language writes it, with `decimals` places at most (no trailing zeros).
pub fn format_number(value: f64, decimals: usize) -> String {
    let s = openecraft_i18n::decimal(value, decimals);
    let sep = if openecraft_i18n::lang().decimal_comma() { ',' } else { '.' };
    if s.contains(sep) {
        s.trim_end_matches('0').trim_end_matches(sep).to_string()
    } else {
        s
    }
}

/// A typed number: with a comma or a point, spaces round it aside (B9.8).
pub fn parse_number(text: &str) -> Option<f64> {
    let t = text.trim().replace(' ', "");
    // A point as thousands separator with a comma for the decimals (1.234,5).
    let t = if t.contains(',') && t.contains('.') { t.replace('.', "").replace(',', ".") } else { t.replace(',', ".") };
    t.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// What a number allows (B2: from the kind of its value).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number {
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// The most places after the decimal separator.
    pub decimals: usize,
    /// One step of the arrows and of dragging.
    pub step: f64,
    /// The number that stands for "the usual value" (a line width of 0): shown as "standard",
    /// typed as "standard" or left empty (the same for every number that has one).
    pub standard: Option<f64>,
}

impl Default for Number {
    fn default() -> Number {
        Number { min: None, max: None, decimals: 2, step: 1.0, standard: None }
    }
}

/// Focuses the text box `resp` holding `text` with the whole text marked, so that typing
/// replaces it (a name being renamed, the placeholder of a new text).
pub fn focus_marked(ui: &egui::Ui, resp: &egui::Response, text: &str) {
    resp.request_focus();
    if let Some(mut st) = egui::text_edit::TextEditState::load(ui.ctx(), resp.id) {
        let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()));
        st.cursor.set_char_range(Some(all));
        st.store(ui.ctx(), resp.id);
    }
}

/// The word a number field shows for its usual value ([`Number::standard`]).
pub fn standard_text() -> &'static str {
    openecraft_i18n::tr("standard")
}

impl Number {
    /// `n` as the field shows it: the usual value as "default", any other as the language
    /// writes it.
    pub fn text(&self, n: f64) -> String {
        if self.standard.is_some_and(|s| (s - n).abs() < 1e-9) {
            return standard_text().to_string();
        }
        format_number(n, self.decimals)
    }

    /// A typed number; "default" or nothing is the usual value where there is one.
    pub fn parse(&self, text: &str) -> Option<f64> {
        let t = text.trim();
        match self.standard {
            Some(s) if t.is_empty() || t.eq_ignore_ascii_case(standard_text()) || t.eq_ignore_ascii_case("standard") => Some(s),
            _ => parse_number(t),
        }
    }
}

impl Number {
    /// `v` kept between the smallest and the largest number.
    pub fn clamp(&self, v: f64) -> f64 {
        let v = self.min.map_or(v, |m| v.max(m));
        self.max.map_or(v, |m| v.min(m))
    }

    /// `v` one step up (`up`) or down, stopping at the ends (B9.4).
    pub fn stepped(&self, v: f64, up: bool) -> f64 {
        self.clamp(if up { v + self.step } else { v - self.step })
    }

    fn can(&self, v: f64, up: bool) -> bool {
        if up { self.max.is_none_or(|m| v < m) } else { self.min.is_none_or(|m| v > m) }
    }
}

/// The pair of arrows, one above the other, at the right of a field; the arrow towards an
/// end the value stands at is greyed out and takes the click without passing it on (review
/// R34.18). Gives the arrow clicked (`true` up) and their places.
fn arrows(ui: &mut egui::Ui, can_up: bool, can_down: bool) -> (Option<bool>, [egui::Rect; 2]) {
    let mut clicked = None;
    let mut rects = [egui::Rect::NOTHING; 2];
    let h = row_height(ui);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let size = egui::vec2(14.0, (h / 2.0 - 1.0).max(8.0));
        for (k, (up, icon)) in [(true, Icon::ChevronUp), (false, Icon::ChevronDown)].into_iter().enumerate() {
            let can = if up { can_up } else { can_down };
            let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
            rects[k] = rect;
            let colour = if !can { ui.visuals().weak_text_color() } else if resp.hovered() { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
            if resp.hovered() && can {
                ui.painter().rect_filled(rect, 2.0, ui.visuals().widgets.hovered.weak_bg_fill);
            }
            icons::paint(ui.painter(), rect, icon, colour);
            if resp.clicked() && can {
                clicked = Some(up);
            }
        }
    });
    (clicked, rects)
}

/// The field of a number: dragged left or right it changes by its step (B9.5), typed with a
/// comma or a point, shown as the language writes it, with the pair of arrows. Whether it
/// changed.
pub fn number(ui: &mut egui::Ui, value: &mut f64, spec: &Number) -> bool {
    number_at(ui, value, spec).0
}

fn number_at(ui: &mut egui::Ui, value: &mut f64, spec: &Number) -> (bool, [egui::Rect; 2], egui::Response) {
    number_typed(ui, value, spec, None)
}

/// [`number_at`] that keeps in `other` a text typed into it that is not a number (a name or an
/// expression), `None` while it is one.
fn number_typed(ui: &mut egui::Ui, value: &mut f64, spec: &Number, other: Option<&std::cell::RefCell<Option<String>>>) -> (bool, [egui::Rect; 2], egui::Response) {
    let before = *value;
    let decimals = spec.decimals;
    let mut rects = [egui::Rect::NOTHING; 2];
    let field = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let shown = *spec;
        let typed = *spec;
        let mut drag = egui::DragValue::new(value)
            .speed(spec.step / POINTS_PER_STEP)
            .max_decimals(decimals)
            .custom_formatter(move |n, _| shown.text(n))
            .custom_parser(move |t| {
                let n = typed.parse(t);
                if let Some(o) = other {
                    // Review R58.6: emptied, the text typed before is gone too (`Some("")`).
                    *o.borrow_mut() = n.is_none().then(|| t.trim().to_string());
                }
                n
            });
        drag = drag.range(spec.min.unwrap_or(f64::NEG_INFINITY)..=spec.max.unwrap_or(f64::INFINITY)).clamp_existing_to_range(false);
        let field = ui.add(drag);
        let (clicked, r) = arrows(ui, spec.can(*value, true), spec.can(*value, false));
        rects = r;
        if let Some(up) = clicked {
            *value = spec.stepped(*value, up);
        }
        field
    });
    (*value != before, rects, field.inner)
}

/// The field of a whole number between `min` and `max` (no decimals can be typed, review
/// R53.11): dragged it changes slowly, with the pair of arrows. Whether it changed.
pub fn integer(ui: &mut egui::Ui, value: &mut i64, min: Option<i64>, max: Option<i64>) -> bool {
    integer_at(ui, value, min, max).0
}

pub(crate) fn integer_at(ui: &mut egui::Ui, value: &mut i64, min: Option<i64>, max: Option<i64>) -> (bool, [egui::Rect; 2]) {
    let before = *value;
    let mut rects = [egui::Rect::NOTHING; 2];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let lo = min.unwrap_or(i64::MIN);
        let hi = max.unwrap_or(i64::MAX).max(lo);
        ui.add(egui::DragValue::new(value).range(lo..=hi).clamp_existing_to_range(false).speed(INTEGER_DRAG_SPEED).custom_parser(|t| parse_number(t).map(f64::round)));
        let (clicked, r) = arrows(ui, *value < hi, *value > lo);
        rects = r;
        if let Some(up) = clicked {
            *value = if up { value.saturating_add(1) } else { value.saturating_sub(1) }.clamp(lo, hi);
        }
    });
    (*value != before, rects)
}

/// The field of a place or a size: one number per axis, the name of the axis before its
/// field, never in it (B9.3). Whether one changed.
pub fn vector(ui: &mut egui::Ui, values: &mut [f64], axes: &[&str], spec: &Number) -> bool {
    let mut changed = false;
    // Review R56.12: where the row is too narrow, the axes go on in the next line (each axis
    // with its name kept together), never cut off at the right.
    let id = ui.next_auto_id();
    axes_wrapped(ui, id, values.len().min(axes.len()), |ui, k| {
        ui.add(egui::Label::new(axes[k]).selectable(false));
        changed |= number(ui, &mut values[k], spec);
    });
    changed
}

/// `n` axes drawn by `add`, each kept together, going on in the next line where the room left
/// is narrower than the axis was in the frame before (review R56.12).
fn axes_wrapped(ui: &mut egui::Ui, id: egui::Id, n: usize, mut add: impl FnMut(&mut egui::Ui, usize)) {
    // Review R58.1: the axes on one line from the top, not centred on the row growing with them.
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true), |ui| {
        for k in 0..n {
            let key = id.with(("axis", k));
            let wide: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(0.0);
            if k > 0 && wide > ui.available_rect_before_wrap().width() {
                ui.end_row();
            }
            let r = ui.horizontal_top(|ui| add(ui, k)).response.rect;
            ui.data_mut(|d| d.insert_temp(key, r.width()));
        }
    });
}

/// The field of a place, size or step whose parts may each be a name or a formula instead of a
/// number (the step of a body: its width, one piece …): per axis its name and a number field
/// where the part is a number, else a text field. Where `names` are given (key, title), the
/// field of an axis offers them below it while it is edited ([`suggested`], review R56.12: no
/// small button beside each axis), with "A number" for a name. The axes wrap like [`vector`].
/// `parts` as the values store them (a number with a point; empty after "A number" was chosen,
/// for the caller to fill in). Whether one changed.
pub fn vector_parts(ui: &mut egui::Ui, id: egui::Id, parts: &mut [String], axes: &[&str], spec: &Number, names: &[(String, String)]) -> bool {
    let mut changed = false;
    let n = parts.len().min(axes.len());
    axes_wrapped(ui, id, n, |ui, k| {
        ui.add(egui::Label::new(axes[k]).selectable(false));
        changed |= named_part(ui, id.with(k), &mut parts[k], spec, names, VECTOR_TEXT_WIDTH);
    });
    changed
}

/// One value that may be a number or, where `names` are given, a name or a formula (a part of
/// [`vector_parts`], a number of Expert): a number field into which a name or a formula can be
/// typed as well (`piece` typed into a step, not only chosen), a text field for a name or a
/// formula; the names offered below it while it is edited ([`suggested`], "A number" for a
/// name). `part` as the values store it (a number with a point; empty after "A number").
/// Whether it changed.
pub fn named_part(ui: &mut egui::Ui, id: egui::Id, part: &mut String, spec: &Number, names: &[(String, String)], width: f32) -> bool {
    let mut changed = false;
    let pending = id.with("typed");
    let mut typed = String::new();
    let mut offered: Vec<(String, String)> = Vec::new();
    if !names.is_empty() {
        if parse_number(part).is_none() {
            offered.push((String::new(), openecraft_i18n::tr("A number").to_string()));
        }
        offered.extend(names.iter().cloned());
    }
    // B5.4 (P25): typed into the text field, it stays that field while it has the focus, also
    // when what is typed reads as a number for a moment ("1" of "1.5*2").
    let text_id = id.with("text");
    let in_text = ui.memory(|m| m.has_focus(text_id));
    let number = parse_number(part).filter(|_| !in_text || ui.data(|d| d.get_temp::<bool>(id.with("refocus"))).is_some());
    let refocus = number.is_some() && ui.data_mut(|d| d.remove_temp::<bool>(id.with("refocus"))).is_some();
    let typed_now = if number.is_some() { ui.data(|d| d.get_temp::<String>(pending)).unwrap_or_default() } else { part.clone() };
    let (field, pick) = listed(ui, id, &offered, &typed_now, |ui| match number {
        Some(mut v) => {
            let other = std::cell::RefCell::new(None);
            let (c, _, field) = number_typed(ui, &mut v, spec, (!names.is_empty()).then_some(&other));
            if c {
                *part = format!("{}", (v * 1000.0).round() / 1000.0);
                changed = true;
            }
            // A name or a formula typed into the number field: kept while it is typed, taken
            // when the field is left.
            typed = match other.into_inner() {
                Some(t) if t.is_empty() => {
                    ui.data_mut(|d| d.remove::<String>(pending));
                    String::new()
                }
                Some(t) => {
                    ui.data_mut(|d| d.insert_temp(pending, t.clone()));
                    t
                }
                None if field.changed() || c => {
                    ui.data_mut(|d| d.remove::<String>(pending));
                    String::new()
                }
                None => ui.data(|d| d.get_temp::<String>(pending)).unwrap_or_default(),
            };
            field
        }
        _ => {
            let field = ui.add(egui::TextEdit::singleline(part).id(text_id).desired_width(width));
            changed |= field.changed();
            // Review R58.6: a name emptied to its last letter is a number again (an empty part
            // would keep the name before), typed on in the number field.
            if field.changed() && part.trim().is_empty() {
                *part = "0".into();
                ui.data_mut(|d| d.insert_temp(id.with("refocus"), true));
            }
            typed = part.clone();
            field
        }
    });
    if refocus {
        field.request_focus();
    }
    if names.is_empty() {
        return changed;
    }
    if let Some(pick) = pick {
        // "A number": 0 (review R58.6: an empty part would keep the name before).
        *part = if pick.is_empty() { "0".into() } else { pick };
        ui.data_mut(|d| d.remove::<String>(pending));
        return true;
    }
    let open: Option<egui::Rect> = ui.data(|d| d.get_temp(id.with("suggested")));
    if !field.has_focus() && open.is_none() && !typed.is_empty() && parse_number(part).is_some() {
        ui.data_mut(|d| d.remove::<String>(pending));
        *part = typed;
        changed = true;
    }
    changed
}

/// The height of the strip below a field with names ([`listed`]).
pub const LIST_STRIP: f32 = 9.0;

/// How much more room a field with names ([`listed`]) keeps above and below its text, so that
/// the text keeps clear of the strip over its lower edge (review R61.1).
pub const LIST_GAP: f32 = 4.0;

/// A field that offers `names` (name, what it stands for), drawn by `add` (reviews R56.12,
/// R57.4: "jetzt weiß man ja nicht, dass man da klicken kann"): at its bottom a narrow strip with
/// ⌄, as wide as the field and over its lower edge (R60.8), that opens the list of all names; while the field is edited the list
/// shows those containing the last word of `typed` ([`suggested`]). The one place of every field
/// with names: numbers, texts, formulas, the rules. Gives the field and the name chosen.
pub fn listed(ui: &mut egui::Ui, id: egui::Id, names: &[(String, String)], typed: &str, add: impl FnOnce(&mut egui::Ui) -> egui::Response) -> (egui::Response, Option<String>) {
    if names.is_empty() {
        return (add(ui), None);
    }
    let field = ui
        .vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // Review R61.1: room between the text and the strip lying over the lower edge.
            ui.spacing_mut().button_padding.y += LIST_GAP;
            let field = add(ui);
            list_strip(ui, id, field.rect);
            field
        })
        .inner;
    let pick = suggested(ui, id, &field, names, typed);
    // While the list is open the field shows no tooltip over it (mouse proof P17).
    let mut field = field;
    if ui.data(|d| d.get_temp::<egui::Rect>(id.with("suggested"))).is_some() {
        field.flags.remove(egui::response::Flags::HOVERED | egui::response::Flags::CONTAINS_POINTER);
    }
    (field, pick)
}

/// The strip with ⌄ at the bottom of the field `field` of [`listed`]: a click opens or closes the
/// list of all names.
fn list_strip(ui: &mut egui::Ui, id: egui::Id, field: egui::Rect) {
    // Review R60.8 ("kann das nicht 100% der breite sein? und überlagern?"): as wide as the field
    // and lying over its lower edge, so that it covers the rounded corners there and has them
    // itself (R58.1: no corner stands out).
    let over = f32::from(ui.visuals().widgets.inactive.corner_radius.sw).min(LIST_STRIP / 2.0);
    let width = field.width().max(24.0);
    ui.data_mut(|d| d.insert_temp(id.with("field_width"), field.width()));
    let rect = egui::Rect::from_min_size(egui::pos2(field.left(), field.bottom() - over), egui::vec2(width, LIST_STRIP));
    ui.allocate_exact_size(egui::vec2(width, LIST_STRIP - over), egui::Sense::hover());
    let resp = ui.interact(rect, id.with("strip_click"), egui::Sense::click());
    let resp = resp.on_hover_text(openecraft_i18n::tr("Show the names that can be chosen"));
    let v = ui.visuals();
    let fill = if resp.hovered() { v.widgets.hovered.weak_bg_fill } else { v.widgets.inactive.weak_bg_fill };
    let colour = if resp.hovered() { v.strong_text_color() } else { v.text_color() };
    let sw = ui.visuals().widgets.inactive.corner_radius.sw;
    let radius = egui::CornerRadius { nw: 0, ne: 0, sw, se: sw };
    ui.painter().rect(rect, radius, fill, v.widgets.inactive.bg_stroke, egui::StrokeKind::Inside);
    icons::paint(ui.painter(), egui::Rect::from_center_size(rect.center(), egui::vec2(LIST_STRIP + 2.0, LIST_STRIP)), Icon::ChevronDown, colour);
    let listed = id.with("listed");
    ui.data_mut(|d| {
        d.insert_temp(id.with("strip"), rect);
        d.insert_temp(id.with("field"), field);
    });
    if resp.clicked() {
        let open = ui.data(|d| d.get_temp::<bool>(listed)).unwrap_or(false);
        ui.data_mut(|d| d.insert_temp(listed, !open));
    }
}

/// `typed` with the name `name` chosen for it (drift check after P16: a rule, not lengths of
/// words): in a text that fills names in (`braces`) it takes the place of what is typed after
/// an open `{`, else it follows as `{name}` ("L" and `{n}` give "L{n}"); in a formula it
/// completes the word typed last where the name starts with it ("2*co" gives "2*count"), else
/// it follows.
pub fn with_name(typed: &str, name: &str, braces: bool) -> String {
    let part = typed_name(typed, braces);
    let kept = &typed[..typed.len() - part.len()];
    if braces {
        return format!("{}{{{name}}}", kept.strip_suffix('{').unwrap_or(kept));
    }
    // As the list below the field offers it: a name containing the word typed replaces it.
    if name.to_lowercase().contains(&part.to_lowercase()) { format!("{kept}{name}") } else { format!("{typed} {name}") }
}

/// A line of text with `names` offered below it ([`listed`]): in a text that fills names in
/// (`braces`, an order number pattern) a name chosen comes as `{name}`, else it takes the place
/// of the word typed last in a list of keys separated by `sep` (a condition with keys). The
/// field and whether a name was chosen.
pub fn named_line(ui: &mut egui::Ui, id: egui::Id, text: &mut String, (names, braces, sep): (&[(String, String)], bool, char), (width, hint): (f32, &str)) -> (egui::Response, bool) {
    let typed = text.clone();
    let (r, pick) = listed(ui, id, names, typed_name(&typed, braces), |ui| ui.add(egui::TextEdit::singleline(text).desired_width(width).hint_text(hint)));
    if let Some(n) = &pick {
        let with = with_name(&typed, n, braces);
        *text = if braces || sep == ' ' { with } else { with.replace(' ', &sep.to_string()) };
    }
    (r, pick.is_some())
}

/// What of `typed` is the start of a name being typed, for the list below the field and for
/// [`with_name`]: in a text that fills names in (`braces`) what follows an open `{` (none
/// without one, so that the list shows all), in a formula the word typed last.
pub fn typed_name(typed: &str, braces: bool) -> &str {
    if braces {
        return typed.rfind('{').filter(|i| !typed[*i..].contains('}')).map_or("", |i| &typed[i + 1..]);
    }
    typed.rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("")
}

/// The names `names` (name, what it stands for) offered in a list below `field` while it is
/// edited (review R56.12, as an input with suggestions): those containing the last word of
/// `typed`, all for none or where none contains it (review R57.4: "L" typed, no list); all of
/// them while the list is opened by the strip of [`listed`]. Gives the name clicked. The list
/// stays while the pointer is on it, so that a click on it is not lost when the field gives up
/// its focus; a click elsewhere closes it.
pub fn suggested(ui: &mut egui::Ui, id: egui::Id, field: &egui::Response, names: &[(String, String)], typed: &str) -> Option<String> {
    let (listed_id, strip) = (id.with("listed"), ui.data(|d| d.get_temp::<egui::Rect>(id.with("strip"))));
    let id = id.with("suggested");
    let over: Option<egui::Rect> = ui.data(|d| d.get_temp(id));
    let hover = ui.input(|i| i.pointer.hover_pos());
    let pointer_on = over.zip(hover).is_some_and(|(r, p)| r.contains(p));
    let mut listed = ui.data(|d| d.get_temp::<bool>(listed_id)).unwrap_or(false);
    // A click beside the list, the strip and the field closes the list opened by the strip.
    let on_strip = strip.zip(hover).is_some_and(|(r, p)| r.contains(p));
    if listed && ui.input(|i| i.pointer.any_pressed()) && !pointer_on && !on_strip && !field.hovered() {
        listed = false;
        ui.data_mut(|d| d.insert_temp(listed_id, false));
    }
    let word = typed.rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("").to_lowercase();
    let mut shown: Vec<&(String, String)> = names.iter().filter(|(n, w)| listed || word.is_empty() || n.to_lowercase().contains(&word) || w.to_lowercase().contains(&word)).collect();
    if shown.is_empty() {
        shown = names.iter().collect();
    }
    if shown.is_empty() || !(listed || field.has_focus() || (over.is_some() && pointer_on)) {
        ui.data_mut(|d| d.remove::<egui::Rect>(id));
        return None;
    }
    let mut pick = None;
    let below = strip.filter(|r| (r.top() - field.rect.bottom()).abs() < 2.0).map_or(field.rect.left_bottom(), |r| r.left_bottom());
    // Above the field where the room below it is too small, never over it.
    let high = over.map_or(shown.len() as f32 * 22.0 + 16.0, |r| r.height()).min(236.0);
    let area = egui::Area::new(id).order(egui::Order::Foreground);
    let area = if below.y + high > ui.ctx().content_rect().bottom() && field.rect.top() - high > ui.ctx().content_rect().top() { area.pivot(egui::Align2::LEFT_BOTTOM).fixed_pos(field.rect.left_top()) } else { area.fixed_pos(below) };
    let area = area.show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_max_width(320.0);
            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                for (n, what) in shown {
                    let text = if n.is_empty() { what.clone() } else { format!("{what}  ({n})") };
                    if ui.selectable_label(false, text).clicked() {
                        pick = Some(n.clone());
                    }
                }
            });
        });
    });
    ui.data_mut(|d| {
        if pick.is_some() {
            d.remove::<egui::Rect>(id);
            d.insert_temp(listed_id, false);
        } else {
            d.insert_temp(id, area.response.rect);
        }
    });
    pick
}

/// The width of the text field of one axis of [`vector_parts`].
pub const VECTOR_TEXT_WIDTH: f32 = 48.0;

/// The field of a choice (B9.10): a list with the title of the value chosen, never a row of
/// buttons. `list` is (value, title). Whether another was chosen.
pub fn choice<T: PartialEq + Clone>(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, value: &mut T, list: &[(T, String)]) -> bool {
    choice_of_width(ui, id, value, list, CHOICE_WIDTH)
}

/// [`choice`] of `width` points (B9.1: the one field of a choice, sized for long titles).
pub fn choice_of_width<T: PartialEq + Clone>(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, value: &mut T, list: &[(T, String)], width: f32) -> bool {
    let list: Vec<(T, String, String)> = list.iter().map(|(v, t)| (v.clone(), t.clone(), String::new())).collect();
    choice_tipped(ui, id, value, &list, width).changed()
}

/// The width of a choice of `width` points where its row has the room (R63.3: beside a long
/// label on a narrow card the field ran beyond the right edge and was cut): never wider than
/// what is left of the row, its title then ends in "…".
fn fitted(ui: &egui::Ui, width: f32) -> f32 {
    width.min(ui.available_width()).max(2.0 * ui.spacing().icon_width)
}

/// [`choice_of_width`] whose values each say what they mean in a tip (`list`: value, title, tip;
/// an empty tip: none). A title too long for its row ends in "…", never a second line (B9.1: the
/// one field of a choice, wherever a value is chosen from a list). The field, changed when another was chosen.
pub fn choice_tipped<T: PartialEq + Clone>(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, value: &mut T, list: &[(T, String, String)], width: f32) -> egui::Response {
    let before = value.clone();
    let shown = list.iter().find(|(v, _, _)| v == value).map(|(_, t, _)| t.clone()).unwrap_or_default();
    let mut resp = egui::ComboBox::from_id_salt(id).width(fitted(ui, width)).truncate().selected_text(shown).show_ui(ui, |ui| {
        for (v, t, tip) in list {
            let r = ui.selectable_value(value, v.clone(), t);
            if !tip.is_empty() {
                r.on_hover_text(tip);
            }
        }
    }).response;
    if *value != before {
        resp.mark_changed();
    }
    resp
}

/// The field of several values of a list (B9.1: what a device may be mounted on, several at
/// once): the titles chosen (`shown`) in the field, its list a tick for each value of `list` and
/// on top `none` (none chosen). Whether the values chosen changed.
pub fn several<T: PartialEq + Clone>(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, chosen: &mut Vec<T>, list: &[(T, String)], (none, shown): (&str, &str), width: f32) -> bool {
    let before = chosen.clone();
    egui::ComboBox::from_id_salt(id).width(fitted(ui, width)).truncate().selected_text(shown).show_ui(ui, |ui| {
        if ui.selectable_label(chosen.is_empty(), none).clicked() {
            chosen.clear();
        }
        for (v, t) in list {
            let mut on = chosen.contains(v);
            if ui.checkbox(&mut on, t).changed() {
                if on {
                    chosen.push(v.clone());
                } else {
                    chosen.retain(|x| x != v);
                }
            }
        }
    });
    *chosen != before
}

/// The field of yes or no.
pub fn yes_no(ui: &mut egui::Ui, value: &mut bool) -> bool {
    ui.checkbox(value, "").changed()
}

/// The field of a colour (B2.3): a small coloured field that opens the colour picker, with
/// its `#rrggbb` beside it.
pub fn colour(ui: &mut egui::Ui, value: &mut [u8; 3]) -> bool {
    let changed = swatch(ui, value).changed();
    ui.add(egui::Label::new(colour_text(*value)).selectable(false));
    changed
}

/// The coloured field of [`colour`] alone, where its `#rrggbb` has no room (review R50.10).
pub fn swatch(ui: &mut egui::Ui, value: &mut [u8; 3]) -> egui::Response {
    ui.color_edit_button_srgb(value)
}

/// A colour as `#rrggbb`.
pub fn colour_text(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// A field of a text stored as it is and shown as `shown` gives it (the name of a built-in device
/// family in the language shown, B5): the text shown taken over unchanged keeps the one stored.
/// `width` none: the width of a text field.
pub fn shown_line(ui: &mut egui::Ui, stored: &mut String, width: Option<f32>, shown: &dyn Fn(&str) -> String) -> egui::Response {
    let mut text = shown(stored);
    let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(width.unwrap_or(ui.spacing().text_edit_width)));
    if r.changed() && text != shown(stored) {
        *stored = text;
    }
    r
}

/// The field of a text: as wide as the room left in its row, never wider, so that it does not
/// widen the panel it is in.
pub fn text(ui: &mut egui::Ui, value: &mut String) -> egui::Response {
    ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY))
}

/// The field of a text of `width` points (B9.1: the one text field wherever a text is typed),
/// with `hint` while it is empty (none: no hint).
pub fn line(ui: &mut egui::Ui, value: &mut String, width: f32, hint: &str) -> egui::Response {
    let field = egui::TextEdit::singleline(value).desired_width(width);
    ui.add(if hint.is_empty() { field } else { field.hint_text(hint.to_string()) })
}

/// The field of a text of several lines (`rows` high) of `width` points, as [`line`].
pub fn lines(ui: &mut egui::Ui, value: &mut String, width: f32, rows: usize) -> egui::Response {
    ui.add(egui::TextEdit::multiline(value).desired_width(width).desired_rows(rows))
}

/// The field of a search of `width` points, with the hint "Search" while it is empty.
pub fn search(ui: &mut egui::Ui, value: &mut String, width: f32) -> egui::Response {
    ui.add(egui::TextEdit::singleline(value).desired_width(width).hint_text(openecraft_i18n::tr("Search")))
}

/// The field of a text of several lines, as wide as [`text`].
pub fn text_lines(ui: &mut egui::Ui, value: &mut String) -> egui::Response {
    ui.add(egui::TextEdit::multiline(value).desired_width(f32::INFINITY))
}

/// A text or an expression `value` that offers the names `names` (name and what it stands for;
/// reviews R55.5, R56.6, R56.12) below the field while it is edited ([`suggested`]): a name
/// chosen takes the place of the word typed last, as `{name}` in a text that fills names in
/// (`braces`), else as it is in the expression. Whether it changed.
pub fn named_text(ui: &mut egui::Ui, value: &mut String, names: &[(String, String)], braces: bool) -> bool {
    let id = ui.next_auto_id().with("named_text");
    let typed = value.clone();
    let mut changed = false;
    let (_, pick) = listed(ui, id, names, typed_name(&typed, braces), |ui| {
        let field = egui::TextEdit::singleline(value).desired_width(f32::INFINITY);
        let field = ui.add(if braces { field } else { field.code_editor() }).on_hover_text(openecraft_i18n::tr("Names are offered below the field while it is edited"));
        changed = field.changed();
        field
    });
    if let Some(n) = pick {
        // The word typed last gives way to the name chosen.
        *value = with_name(&typed, &n, braces);
        changed = true;
    }
    changed
}

/// The field of a condition or an expression written over `rows` lines (B9.1: a rule written as
/// text), as wide as its row, `hint` while it is empty.
pub fn expression_lines(ui: &mut egui::Ui, value: &mut String, rows: usize, hint: &str) -> egui::Response {
    ui.add(egui::TextEdit::multiline(value).code_editor().desired_rows(rows).desired_width(f32::INFINITY).hint_text(hint.to_string()))
}

/// The field of an expression with, beside it, the value it has for the values shown
/// (B9.11); the tooltip says both.
pub fn expression(ui: &mut egui::Ui, value: &mut String, shown: Option<&str>) -> bool {
    let changed = ui
        .horizontal(|ui| {
            let w = (ui.available_width() - if shown.is_some() { 60.0 } else { 0.0 }).max(40.0);
            let resp = ui.add(egui::TextEdit::singleline(value).code_editor().desired_width(w));
            let resp = match shown {
                Some(v) => {
                    ui.add(egui::Label::new(format!("= {v}")).selectable(false));
                    resp.on_hover_text(format!("{value} = {v}"))
                }
                None => resp,
            };
            resp.changed()
        })
        .inner;
    changed
}

#[cfg(test)]
mod tests;
