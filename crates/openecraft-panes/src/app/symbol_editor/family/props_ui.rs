//! The rows of the properties of an element drawn from the description of the families
//! (building block B10 of the unification: one window for every level, made from
//! `families::schema` and the fields of `openecraft_ui::fields`). The kind of a value gives
//! its field; the level gives which properties are shown and whether a value may be an
//! expression; a property that depends on another shows only for its values.

use openecraft_core::families::rules::Target;
use openecraft_core::families::schema::{ElementKind, Level, Prop, Schema, Section, ValueType, View};
use openecraft_core::families::values::{self, Origin};
use openecraft_core::model::Project;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_parts::bodies::Values;
use openecraft_ui::fields;

/// The number field of a kind of value: its range, decimals and step.
pub fn number_spec(v: &ValueType) -> fields::Number {
    match *v {
        ValueType::Integer { min, max } => fields::Number { min: min.map(|n| n as f64), max: max.map(|n| n as f64), decimals: 0, step: 1.0, standard: None },
        ValueType::Number { min, max, decimals, .. } => fields::Number { min, max, decimals: decimals as usize, step: 10f64.powi(1 - i32::from(decimals.max(1))), standard: None },
        ValueType::Vector { positive, .. } => fields::Number { min: positive.then_some(0.001), max: None, decimals: 1, step: 1.0, standard: None },
        _ => fields::Number::default(),
    }
}

/// The number field of property `p`: the range of its kind of value and its usual value.
pub fn spec_of(p: &Prop) -> fields::Number {
    fields::Number { standard: p.standard.and_then(|s| s.parse().ok()), ..number_spec(&p.value) }
}

/// The numbers of a vector written `x; y; z`, as many as `axes` (missing ones 0).
pub fn vector_of(text: &str, axes: usize) -> Vec<f64> {
    let mut out: Vec<f64> = text.split(';').map(|t| t.trim().parse().unwrap_or(0.0)).take(axes).collect();
    out.resize(axes, 0.0);
    out
}

/// A vector written as the values store it (`x; y; z`).
pub fn vector_text(values: &[f64]) -> String {
    values.iter().map(|v| format!("{}", (v * 1000.0).round() / 1000.0)).collect::<Vec<_>>().join("; ")
}

/// Whether property `p` shows its value in an expression field at a level of rank `rank`: a
/// value of the kind of an expression, or a value that is no plain value of its kind where
/// expressions are allowed (B2.6).
pub fn as_expression(p: &Prop, rank: u8, value: &str) -> bool {
    matches!(p.value, ValueType::Expression(_)) || (p.expression_from.is_some_and(|r| rank >= r) && !value.trim().is_empty() && !p.value.accepts(value))
}

/// Whether property `p` with value `value` is a formula a level of rank `rank` does not edit:
/// a value that is no plain value of its kind below the level where expressions are allowed
/// (decision of the user 18.12.: Simple shows what it comes to, read only, the formula kept).
pub fn computed_here(p: &Prop, rank: u8, value: &str) -> bool {
    !as_expression(p, rank, value) && !value.trim().is_empty() && !p.value.accepts(value) && p.expression_from.is_some_and(|r| rank < r)
}

/// What formula `value` of property `p` comes to with `values`, as the values write it (a
/// vector part by part); the formula where a part does not come to a number.
pub fn computed(p: &Prop, value: &str, values: &Values) -> String {
    let one = |t: &str| openecraft_parts::expr::number(t.trim(), values).map_or_else(|| t.trim().to_string(), |n| fields::format_number(n, 2));
    match p.value {
        ValueType::Vector { .. } => value.split(';').map(one).collect::<Vec<_>>().join("; "),
        _ => one(value),
    }
}

/// The field of property `p` with value `value` (as the values store it); whether it changed.
/// A formula below the level that edits it shows what it comes to with `values`, read only
/// (`computed_here`).
pub fn field_with(ui: &mut egui::Ui, p: &Prop, axes: &[&str], rank: u8, value: &mut String, values: &Values) -> bool {
    if computed_here(p, rank, value) {
        ui.add(egui::Label::new(computed(p, value, values)).selectable(false)).on_hover_text(value.as_str());
        ui.add(egui::Label::new(egui::RichText::new(tr("computed")).weak()).selectable(false));
        // Review R55.10: the way to where the formula is edited.
        super::level_link(ui, p.expression_from.unwrap_or(openecraft_core::families::schema::EXPERT), value.as_str());
        return false;
    }
    field(ui, p, axes, rank, value)
}

/// The field of property `p` with value `value` (as the values store it); whether it changed.
pub fn field(ui: &mut egui::Ui, p: &Prop, axes: &[&str], rank: u8, value: &mut String) -> bool {
    if as_expression(p, rank, value) {
        return fields::expression(ui, value, None);
    }
    let spec = spec_of(p);
    let before = value.clone();
    match p.value {
        ValueType::Integer { min, max } => {
            // A value not set yet shows the least it may be (a terminal takes one conductor).
            let mut n: i64 = value.trim().parse().unwrap_or(min.unwrap_or(0).max(0));
            if fields::integer(ui, &mut n, min, max) {
                *value = n.to_string();
            }
        }
        ValueType::Number { .. } => {
            // Not set: the usual value where there is one, else the least it may be.
            let mut n: f64 = value.trim().parse().unwrap_or(spec.standard.unwrap_or(spec.min.unwrap_or(0.0).max(0.0)));
            if fields::number(ui, &mut n, &spec) {
                *value = format!("{n}");
            }
        }
        ValueType::Vector { .. } => {
            let mut v = vector_of(value, axes.len());
            if fields::vector(ui, &mut v, axes, &spec) {
                *value = vector_text(&v);
            }
        }
        ValueType::Choice(list) => {
            let shown: Vec<(String, String)> = list.iter().map(|(k, t)| (k.to_string(), tr(t).to_string())).collect();
            let mut v = value.clone();
            if fields::choice(ui, p.key, &mut v, &shown) {
                *value = v;
            }
        }
        ValueType::Bool => {
            let mut on = openecraft_parts::expr::truth(value).unwrap_or(false);
            if fields::yes_no(ui, &mut on) {
                *value = if on { "true" } else { "false" }.into();
            }
        }
        ValueType::Colour => {
            let hex = value.trim().trim_start_matches('#');
            let byte = |i: usize| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0);
            let mut c = [byte(0), byte(2), byte(4)];
            if fields::colour(ui, &mut c) {
                *value = fields::colour_text(c);
            }
        }
        ValueType::Text { .. } | ValueType::GroupRef | ValueType::Outline | ValueType::Expression(_) => {
            fields::text(ui, value);
        }
    }
    *value != before
}

/// The field of property `p` with value `value` and the names `names` it may use (review
/// R55.5, the same at every level for every kind of element): a vector part by part, each a
/// number or a name of the menu beside it; an expression with the menu of the names, the one
/// chosen its value; a text that fills names in with the menu, the one chosen added as
/// `{name}`. Whether it changed; `None`: the field of its kind (no names, or a formula below
/// the level that edits it).
pub fn named_field(ui: &mut egui::Ui, id: egui::Id, p: &Prop, (axes, rank): (&[&str], u8), value: &mut String, (names, vars): (&[(String, String)], &[super::expert::Var])) -> Option<bool> {
    let text = matches!(p.value, ValueType::Text { placeholders: true });
    let formula = matches!(p.value, ValueType::Expression(_)) || p.expression_from.is_some_and(|r| rank >= r);
    if names.is_empty() || !(text || formula) {
        return None;
    }
    // A formula with the names in the language shown, kept as the family keeps them (B5).
    let kind = if text { super::expert::Kind::Text } else if axes.is_empty() { super::expert::Kind::Formula } else { super::expert::Kind::Pair };
    if !vars.is_empty() && !text {
        let mut shown = super::expert::rule_text::shown_formula(vars, kind, value);
        let changed = named_field(ui, id, p, (axes, rank), &mut shown, (names, &[]));
        if changed == Some(true) {
            *value = super::expert::rule_text::stored_formula(vars, kind, &shown);
        }
        return changed;
    }
    match p.value {
        ValueType::Vector { .. } => {
            let mut parts: Vec<String> = (0..axes.len()).map(|k| value.split(';').nth(k).unwrap_or("").trim().to_string()).collect();
            let named: Vec<(String, String)> = names.iter().filter(|(n, _)| n != "count").cloned().collect();
            let changed = fields::vector_parts(ui, id, &mut parts, axes, &spec_of(p), &named);
            if changed {
                *value = parts.join("; ");
            }
            Some(changed)
        }
        ValueType::Expression(_) | ValueType::Text { .. } => Some(fields::named_text(ui, value, names, text)),
        // B5.4 (P25): a number that takes a formula from this level on (moved out by 28*surface)
        // is the number field into which a formula can be typed, as each part of a vector.
        ValueType::Number { .. } => Some(fields::named_part(ui, id, value, &spec_of(p), names, fields::VECTOR_TEXT_WIDTH)),
        _ => None,
    }
}

/// The names a value of property `field` of an element of kind `kind` may use instead of a
/// number, or fill in where it is a text (`text`): the one list of every field, level and kind
/// of element (reviews R55.4, R55.5; 2D texts, connection points and Expert alike) – the
/// number of the device, how many times (one less for what follows the pieces), the number of
/// the copy where copies fill it in, the parameters (in a number the yes / no ones as 1 or 0),
/// the size of the body and of one piece where the property knows them; each with what it
/// stands for.
pub fn names_of(vars: &[super::expert::Var], kind: ElementKind, field: &str, text: bool) -> Vec<(String, String)> {
    use openecraft_parts::rules as pr;
    let mut out = vec![("count".to_string(), tr("the number of the device").to_string())];
    if field == pr::REPEAT {
        out.push(("count-1".into(), tr("one less than the number").to_string()));
    }
    if text {
        out.push(("n".into(), tr("the number of the copy (1, 2, …)").to_string()));
    }
    for v in vars.iter().filter(|v| v.key != openecraft_core::families::COUNT_PARAMETER) {
        if text {
            out.push((v.key.clone(), v.shown.clone()));
        } else if v.kind == super::expert::VarKind::Flag {
            // In the language shown, as the field shows the formula (B5, `rule_text::shown_formula`).
            out.push((openecraft_core::families::rules::written_name(&v.shown), tr_fmt!("{}: 1 with Yes, 0 with No", v.shown)));
        }
    }
    if kind == ElementKind::Body && [pr::AT, pr::SIZE, pr::STEP].contains(&field) {
        out.push(("width".into(), tr("the width of the body").to_string()));
        out.push(("height".into(), tr("the height of the body").to_string()));
        out.push(("depth".into(), tr("the depth of the body").to_string()));
    }
    if matches!(kind, ElementKind::Body | ElementKind::Connection | ElementKind::Drawn) && field == pr::STEP {
        out.push((openecraft_parts::bodies::PIECE.into(), tr("the size of one piece of the device").to_string()));
    }
    out
}

/// The keys of the values of the parameters `vars` and what they stand for: the names a
/// condition with keys or an order number pattern is written with (drift check after P16:
/// every field that takes names offers them).
pub fn key_names(vars: &[super::expert::Var]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for v in vars {
        if v.kind == super::expert::VarKind::Flag {
            out.extend(v.keys.first().map(|k| (k.clone(), v.shown.clone())));
        } else {
            out.extend(v.keys.iter().zip(&v.values).filter(|(k, _)| !k.is_empty()).map(|(k, n)| (k.clone(), format!("{}: {n}", v.shown))));
        }
    }
    out
}

/// Every name of the one list without the parameters of a family (review R56.6: the help
/// lists them): those of a text, of how many times and of a step of a body, once each.
pub fn all_names() -> Vec<(String, String)> {
    use openecraft_parts::rules as pr;
    let mut out: Vec<(String, String)> = Vec::new();
    for (field, text) in [(pr::REPEAT, false), (pr::STEP, true)] {
        for n in names_of(&[], ElementKind::Body, field, text) {
            if !out.iter().any(|x| x.0 == n.0) {
                out.push(n);
            }
        }
    }
    out
}

/// The description of the families (its tables are made once).
pub fn schema() -> &'static Schema {
    static SCHEMA: std::sync::OnceLock<Schema> = std::sync::OnceLock::new();
    SCHEMA.get_or_init(Schema::builtin)
}

/// A row of property `key` of kind `kind` as the description has it – its title, its tip and
/// the field of its kind of value – for a value kept on the element itself (the geometry of an
/// element of a drawing, a point of a symbol): `value` as the values store it; whether it was
/// changed to a value of its kind. A key the description lacks shows nothing.
pub fn described_row(ui: &mut egui::Ui, kind: ElementKind, key: &str, axes: &[&str], value: &mut String) -> bool {
    described_row_at(ui, kind, key, (axes, 0, &[]), value)
}

/// The parameters of the family of `doc` as variables (none for a symbol): the names its
/// fields offer beside those of every field (`names_of`).
pub fn doc_variables(prj: &openecraft_core::model::Project, doc: &super::Doc) -> Vec<super::expert::Var> {
    if let super::Doc::Family(k) = doc { super::expert::variables(prj, k) } else { Vec::new() }
}

/// [`described_row`] at a level of rank `rank`: where the field takes names, with the menu of
/// the one list of names (`names_of`, review R55.4: a 2D step knows `piece` as the step of a
/// body does, a label of a connection point the number of the copy), with the parameters
/// `vars` of the family (drift check after P16: as in Expert).
pub fn described_row_at(ui: &mut egui::Ui, kind: ElementKind, key: &str, (axes, rank, vars): (&[&str], u8, &[super::expert::Var]), value: &mut String) -> bool {
    let Some(p) = schema().prop(kind, key) else { return false };
    let mut v = value.clone();
    let names = names_of(vars, kind, key, matches!(p.value, ValueType::Text { placeholders: true }));
    let id = ui.make_persistent_id(("symed_described", format!("{kind:?}"), key));
    let changed = fields::row_needing(ui, tr(p.title), tr(p.tip), need(ui, p, axes, rank, &v), |ui| named_field(ui, id, p, (axes, rank), &mut v, (&names, vars)).unwrap_or_else(|| field(ui, p, axes, rank, &mut v)));
    let taken = changed && (p.value.accepts(&v) || as_expression(p, rank, &v));
    if taken {
        *value = v;
    }
    taken
}

/// The width the field of property `p` with value `value` takes at a level of rank `rank`.
pub fn need(ui: &egui::Ui, p: &Prop, axes: &[&str], rank: u8, value: &str) -> f32 {
    match p.value {
        _ if as_expression(p, rank, value) => fields::FIELD_MIN_WIDTH,
        ValueType::Vector { .. } => fields::vector_width(ui, axes.len(), false),
        ValueType::Choice(_) => fields::CHOICE_WIDTH + 10.0,
        // Review R56.11: the list of the groups with the button that deletes the group beside
        // it; with less it ran out of a narrow pane and every row after it with it.
        ValueType::GroupRef => fields::CHOICE_WIDTH + 10.0 + ui.spacing().interact_size.y + ui.spacing().item_spacing.x,
        _ => fields::FIELD_MIN_WIDTH,
    }
}

/// What a row shows beside its field: the note where its value comes from, and whether it has
/// the button back to the base family's value.
pub type Marks<'a> = (&'a dyn Fn(&str) -> Option<String>, &'a dyn Fn(&str) -> Option<&'static str>);

/// What a window adds to the rows of the description: the values a formula is computed with
/// where the level shows it read only, a field of its own for a kind of value it edits better
/// (the groups of the family for a group: `Some(changed)`, `None`: the field of the kind), and
/// what stands at the right of a row with rules (Expert: what a rule makes of it now and the
/// button "when n" of its rules).
/// A field of its own for a property (see [`Extra`]): `Some(changed)`, `None` for the field of
/// its kind.
pub type OwnField<'a> = &'a mut dyn FnMut(&mut egui::Ui, &Prop, &mut String) -> Option<bool>;
/// What stands at the right of a row with rules, given the property and the value shown.
pub type RowMark<'b> = &'b mut dyn FnMut(&mut egui::Ui, &Prop, &str);

#[derive(Default)]
pub struct Extra<'a, 'b> {
    pub values: Option<&'a Values>,
    pub field: Option<OwnField<'a>>,
    pub mark: Option<RowMark<'b>>,
    /// Which properties a rule sets (a property kept for older data shows there too).
    pub ruled: Option<&'a dyn Fn(&str) -> bool>,
    /// The title and tip of the rows instead of those of the property (a value kept per view:
    /// its row for the 3D model and its row for the drawings, review R57.3).
    pub named: Option<(&'static str, &'static str)>,
    /// The properties left out (shown on rows of their own).
    pub left_out: Option<&'a dyn Fn(&str) -> bool>,
    /// The menu of a field opened by a right click on its row (O41), given the property and
    /// the value shown.
    pub menu: Option<FieldMenu<'b>>,
}

/// The menu of the field of a property (O41, Mock e38: "Add at a value ›").
pub type FieldMenu<'b> = &'b mut dyn FnMut(&mut egui::Ui, &Prop, &str);

/// The field whose menu is open (O41): the list it is in, the property and where it opens.
const FIELD_MENU: &str = "symed_field_menu";

/// Opens the menu of the field of property `key` of list `list` where row `rect` was clicked
/// with the right button, shows it while it is open (`menu` fills it) and closes it on a click
/// elsewhere or a choice.
fn field_menu(ui: &mut egui::Ui, list: egui::Id, key: &str, rect: egui::Rect, menu: &mut dyn FnMut(&mut egui::Ui)) {
    let id = egui::Id::unique(FIELD_MENU);
    let clicked = ui.input(|i| i.pointer.secondary_clicked().then(|| i.pointer.interact_pos()).flatten());
    if let Some(at) = clicked.filter(|at| rect.contains(*at) && ui.is_rect_visible(rect)) {
        ui.data_mut(|d| d.insert_temp(id, Some((list, key.to_string(), at))));
    }
    let Some((open_list, open_key, at)) = ui.data(|d| d.get_temp::<Option<(egui::Id, String, egui::Pos2)>>(id)).flatten() else { return };
    if open_list != list || open_key != key {
        return;
    }
    let area = egui::Area::new(id.with("area")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
        egui::Frame::menu(ui.style()).show(ui, |ui| {
            ui.set_min_width(180.0);
            menu(ui);
        });
    });
    let chosen = ui.ctx().data(|d| d.get_temp::<bool>(id.with("chosen"))).unwrap_or(false);
    let away = ui.input(|i| i.pointer.any_pressed() && !i.pointer.secondary_pressed()) && !area.response.contains_pointer() || ui.input(|i| i.key_pressed(egui::Key::Escape));
    if chosen || (away && clicked.is_none()) {
        ui.data_mut(|d| {
            d.remove_temp::<Option<(egui::Id, String, egui::Pos2)>>(id);
            d.remove_temp::<bool>(id.with("chosen"));
        });
    }
}

/// Closes the menu of a field (O41) after a choice in it.
pub fn close_field_menu(ui: &egui::Ui) {
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(FIELD_MENU).with("chosen"), true));
}

/// The rows of the properties of an element of kind `kind` at level `level` in view `view`,
/// section by section, each with the value `get` gives and, beside it, the note `note` gives
/// (where the value comes from); only those of `keys` where it is not empty. A value of its own
/// over one of a base family (`back`) has the button that takes it back (concept v2 0.6).
/// Answers the properties changed with their new values, `None` for one taken back.
pub fn rows(ui: &mut egui::Ui, (schema, kind, level, view): (&Schema, ElementKind, &Level, &View), keys: &[&str], get: &dyn Fn(&str) -> String, (note, back): Marks, extra: Extra) -> Vec<(&'static str, Option<String>)> {
    let Extra { values, field: mut own_field, mark: mut own_mark, ruled, named, left_out, menu: mut own_menu } = extra;
    let list = ui.scope_id();
    let none = Values::new();
    let values = values.unwrap_or(&none);
    let mut out = Vec::new();
    let axes = schema.axes(view);
    let mut section: Option<Section> = None;
    for p in schema.shown_ruled(kind, level, view, get, ruled.unwrap_or(&|_| false)).into_iter().filter(|p| (keys.is_empty() || keys.contains(&p.key)) && !left_out.is_some_and(|f| f(p.key))) {
        if keys.is_empty() && section != Some(p.section) {
            section = Some(p.section);
            ui.label(egui::RichText::new(tr(p.section.title())).strong());
        }
        let mut value = get(p.key);
        let mut went_back = false;
        let need = need(ui, p, axes, level.rank, &value) + if back(p.key).is_some() { fields::MARK_WIDTH / 2.0 } else { 0.0 };
        let shown = value.clone();
        let add = |ui: &mut egui::Ui, value: &mut String, went_back: &mut bool, own_field: &mut Option<OwnField>| {
            let changed = match own_field.as_mut().and_then(|f| f(ui, p, value)) {
                Some(c) => c,
                None => field_with(ui, p, axes, level.rank, value, values),
            };
            *went_back = back(p.key).is_some_and(|tip| openecraft_ui::icons::button(ui, openecraft_ui::icons::Icon::Undo, tr(tip)).clicked());
            changed
        };
        let (title, tip) = named.unwrap_or((p.title, p.tip));
        let top = ui.next_widget_position().y;
        let changed = match own_mark.as_mut().filter(|_| p.ruled) {
            Some(m) => fields::row_marked(ui, tr(title), tr(tip), need, |ui| m(ui, p, &shown), |ui| add(ui, &mut value, &mut went_back, &mut own_field)),
            None => fields::row_needing(ui, tr(title), tr(tip), need, |ui| add(ui, &mut value, &mut went_back, &mut own_field)),
        };
        if let Some(m) = own_menu.as_mut() {
            let rect = egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.min_rect().bottom());
            field_menu(ui, list, p.key, rect, &mut |ui| m(ui, p, &shown));
        }
        if went_back {
            out.push((p.key, None));
            continue;
        }
        if let Some(n) = note(p.key) {
            fields::row(ui, "", "", |ui| ui.add(egui::Label::new(egui::RichText::new(n).weak()).wrap().selectable(false)));
        }
        // A value outside its kind is refused, not taken (B2.2).
        if changed && (p.value.accepts(&value) || as_expression(p, level.rank, &value)) {
            out.push((p.key, Some(value)));
        }
    }
    out
}

/// The note beside a field saying where its value comes from (B3.9); none for the family's own
/// base value.
pub fn origin_note(o: &Origin) -> Option<String> {
    match o {
        Origin::Own => None,
        // A built-in family by its name in the language shown.
        Origin::Inherited(from) => Some(tr_fmt!("Taken over from {}", openecraft_core::families::translated(from))),
        Origin::Rule(i) => Some(tr_fmt!("Set by rule {}", i + 1)),
    }
}

/// An element of a family as the window edits it (B10 step 2): the target of its rules, its
/// kind, the values of the parameters shown, the zero point positions are shown from and the
/// context an edit goes to (B3.4: always, the layer of a value, a rule).
pub struct Element<'a> {
    pub prj: &'a Project,
    pub key: &'a str,
    pub target: Target,
    pub kind: ElementKind,
    pub values: &'a Values,
    pub zero: [f32; 3],
    pub ctx: values::Context,
}

impl Element<'_> {
    /// Whether property `field` is a position shown from the zero point.
    fn shown_from_zero(&self, field: &str) -> bool {
        field == openecraft_parts::rules::AT && self.target.placed_from_zero()
    }

    /// The value of property `field` in the context as the window shows it (a position from
    /// the zero point): what the context sets, else the value with the values shown.
    pub fn shown(&self, field: &str) -> String {
        let v = values::in_context(self.prj, self.key, &self.target, field, &self.ctx).or_else(|| values::get(self.prj, self.key, &self.target, field, self.values)).unwrap_or_default();
        if field == values::NAME {
            // A built-in name in the language shown, as in the list.
            return openecraft_core::families::translated(&v);
        }
        if !self.shown_from_zero(field) {
            return v;
        }
        let mut at = vector_of(&v, 3);
        at.iter_mut().zip(self.zero).for_each(|(a, z)| *a -= f64::from(z));
        vector_text(&at)
    }

    /// Whether the context sets property `field` itself (outside always: a rule of its own).
    pub fn sets(&self, field: &str) -> bool {
        self.ctx == values::Context::Always || values::in_context(self.prj, self.key, &self.target, field, &self.ctx).is_some()
    }

    /// The edit that stores `value` typed in the window for property `field` in the context.
    pub fn change(&self, field: &str, value: String) -> super::Edit {
        let value = if self.shown_from_zero(field) {
            let mut at = vector_of(&value, 3);
            at.iter_mut().zip(self.zero).for_each(|(a, z)| *a += f64::from(z));
            vector_text(&at)
        } else {
            value
        };
        super::Edit::Property(self.target.clone(), field.to_string(), value, self.ctx.clone())
    }
}

/// The rows of `keys` (every one shown when empty) of element `e` at `level` in `view`: the
/// values in the context of the element (always: the base values), each with the origin of the
/// value the preview shows beside it (in a layer: whether the layer changes it); a change goes
/// to `edits`.
pub fn element_rows(ui: &mut egui::Ui, e: &Element, at: (&Schema, &Level, &View), keys: &[&str], edits: &mut Vec<super::Edit>) {
    element_rows_with(ui, e, at, keys, None, edits);
}

/// The two rows of a property kept per view (review R57.3: the step of a connection): the view,
/// the title and the tip of each, the same at every level.
pub const VIEW_ROWS: [(&str, &str, &str); 2] = [
    ("model", tr_const!("Step on the 3D model (mm)"), tr_const!("How far each further piece lies on the 3D model, x, y, z")),
    ("schematic", tr_const!("Step in the drawings (mm)"), tr_const!("How far each further piece lies in the schematic symbol and the installation plan symbol, x, y; empty: as far as the drawing repeats per piece")),
];

/// The row of the drawings under field `field` of target `t` of family `key` in Expert, when the
/// drawings keep it as their own (B6.2, review R57.3: the step of a connection): without rules.
pub fn drawing_row(ui: &mut egui::Ui, prj: &Project, key: &str, t: &Target, field: &str, edits: &mut Vec<super::Edit>) {
    let (there, title, tip) = VIEW_ROWS[1];
    let drawn = values::stored_key(t, field, there);
    if drawn == field {
        return;
    }
    let base = super::expert::base_value(prj, key, t, drawn, None);
    let kind = super::expert::Kind::Pair;
    ui.add_space(2.0);
    fields::row_marked(ui, tr(title), tr(tip), super::expert::field_width(ui, t, drawn, kind), |_| {}, |ui| {
        if let Some(v) = super::expert::base_editor(ui, (t, drawn, kind), &base, ("base", 1), (&super::expert::value_names(&super::expert::variables(prj, key), t, field), &super::expert::variables(prj, key))) {
            super::expert::set_base(prj, key, t, drawn, &v, edits);
        }
    });
}

/// [`element_rows`] with `mark` at the right of each row with rules (Expert: "now" and "when").
/// The group of a body is chosen from the groups of the family (B9: the same at every level).
pub fn element_rows_with(ui: &mut egui::Ui, e: &Element, (schema, level, view): (&Schema, &Level, &View), keys: &[&str], mut mark: Option<RowMark>, edits: &mut Vec<super::Edit>) {
    // Review R57.3: a property kept per view (B6.2: the step of a connection) has a row for the 3D
    // model and a row for the drawings, each named so, the same in every view; the others one.
    let per_view = |k: &str| values::stored_key(&e.target, k, "model") != values::stored_key(&e.target, k, "schematic");
    let (mut split, one): (Vec<&str>, Vec<&str>) = keys.iter().partition(|k| per_view(k));
    if keys.is_empty() || !one.is_empty() {
        view_rows(ui, e, (schema, level, view), &one, (mark.as_mut().map(|m| &mut **m as RowMark), None, Some(&per_view)), edits);
    }
    if keys.is_empty() {
        split = schema.shown_for(e.kind, level, view, &|k| e.shown(values::stored_key(&e.target, k, view.key))).into_iter().map(|p| p.key).filter(|k| per_view(k)).collect();
    }
    for k in split {
        for (there, title, tip) in VIEW_ROWS {
            let Some(v) = schema.view(there) else { continue };
            let m = if there == "model" { mark.as_mut().map(|m| &mut **m as RowMark) } else { None };
            view_rows(ui, e, (schema, level, v), &[k], (m, Some((title, tip)), None), edits);
        }
    }
}

/// The rows of `keys` of element `e` with the values kept for `view`, with `mark`, the title
/// and tip `named` and without the properties `left_out`.
#[allow(clippy::type_complexity)]
fn view_rows(ui: &mut egui::Ui, e: &Element, (schema, level, view): (&Schema, &Level, &View), keys: &[&str], (mark, named, left_out): (Option<RowMark>, Option<(&'static str, &'static str)>, Option<&dyn Fn(&str) -> bool>), edits: &mut Vec<super::Edit>) {
    let stored = |k: &str| values::stored_key(&e.target, k, view.key).to_string();
    let get = |k: &str| e.shown(&stored(k));
    // B3.10: a value of its own goes back to the base family's, what a value changes back to the
    // value without it, each property alone.
    let back = |k: &str| match e.ctx {
        values::Context::Always => values::over_base(e.prj, e.key, &e.target, &stored(k)).then_some(tr_const!("Back to the value of the base family")),
        _ => values::in_context(e.prj, e.key, &e.target, &stored(k), &e.ctx).map(|_| tr_const!("Back to the value without this value")),
    };
    let note = |k: &str| match &e.ctx {
        values::Context::Always if back(k).is_some() => Some(tr("own value").to_string()),
        values::Context::Always => origin_note(&values::origin(e.prj, e.key, &e.target, &stored(k), e.values)),
        _ if e.sets(&stored(k)) => Some(tr("Changed by this value").to_string()),
        _ => Some(tr("As without this value").to_string()),
    };
    let mut side = Vec::new();
    let mut menu_edits = Vec::new();
    let vars = super::expert::variables(e.prj, e.key);
    let axes = schema.axes(view);
    let mut group = |ui: &mut egui::Ui, p: &Prop, value: &mut String| -> Option<bool> {
        if let (ValueType::GroupRef, ElementKind::Body, Some(i)) = (p.value, e.kind, e.target.index()) {
            let pick = super::bodies::group_line(ui, e.prj, e.key, (i, value.as_str()), &mut side);
            return Some(pick.map(|g| *value = g).is_some());
        }
        // A position shown from the zero point and a value kept per view (the step of a
        // connection in 2D) stay numbers.
        if e.shown_from_zero(p.key) || stored(p.key) != p.key {
            return None;
        }
        let id = ui.make_persistent_id(("symed_named", format!("{:?}", e.target), p.key));
        named_field(ui, id, p, (axes, level.rank), value, (&super::expert::value_names(&vars, &e.target, p.key), &vars))
    };
    let rules = openecraft_core::families::rules::of(e.prj, e.key, &e.target);
    let ruled = |k: &str| rules.iter().any(|r| r.field == stored(k));
    // Review R61.5: in Advanced the mark of the rules stands beside each field that can have
    // rules, as in Expert (the window above gives its own mark there).
    let mut beside = |ui: &mut egui::Ui, p: &Prop, _: &str| {
        let field = stored(p.key);
        if openecraft_core::families::rules::fields(&e.target).contains(&field.as_str()) && values::ruled_in_drawing(&e.target, &field) {
            super::expert::field_mark(ui, e.prj, e.key, &e.target, &field, None);
        }
    };
    let mark: Option<RowMark> = match mark {
        Some(m) => Some(m),
        None if level.rank == openecraft_core::families::schema::ADVANCED => Some(&mut beside),
        None => None,
    };
    // O41 (Mock e38): a right click on a field adds a change of it at a value, starting from
    // the value shown; outside the base values (a value edited) it is the context itself.
    let mut add_at = |ui: &mut egui::Ui, p: &Prop, shown: &str| {
        if e.ctx != values::Context::Always || !openecraft_core::families::rules::fields(&e.target).contains(&stored(p.key).as_str()) {
            ui.weak(tr("Changed in the value edited"));
            return;
        }
        ui.menu_button(tr("Add at a value"), |ui| {
            if let Some(ctx) = super::bodies::condition_menu(ui, e.prj, e.key).and_then(|v| values::layer_context(e.prj, e.key, &v)) {
                let at = Element { prj: e.prj, key: e.key, target: e.target.clone(), kind: e.kind, values: e.values, zero: e.zero, ctx };
                menu_edits.push(at.change(&stored(p.key), shown.to_string()));
                close_field_menu(ui);
                ui.close();
            }
        });
    };
    let extra = Extra { values: Some(e.values), field: Some(&mut group), mark, ruled: Some(&ruled), named, left_out, menu: Some(&mut add_at) };
    let changed = rows(ui, (schema, e.kind, level, view), keys, &get, (&note, &back), extra);
    edits.append(&mut side);
    edits.append(&mut menu_edits);
    for (k, v) in changed {
        edits.push(match v {
            Some(v) => e.change(&stored(k), v),
            None if e.ctx == values::Context::Always => super::Edit::BackToBase(e.target.clone(), stored(k)),
            None => super::Edit::Reset(e.target.clone(), stored(k), e.ctx.clone()),
        });
    }
}

/// A row with the mark of the rules of `field` beside its field where `ruled` names the element as
/// a target of rules (review R61.5, Advanced in 2D), else a plain row.
pub fn row_ruled<R>(ui: &mut egui::Ui, (prj, ruled): (&Project, &Option<(String, Target)>), (label, tip, field, prim): (&str, &str, &str, Option<&openecraft_core::symbols::Prim>), add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    match ruled {
        Some((k, t)) => fields::row_marked(ui, label, tip, fields::FIELD_MIN_WIDTH, |ui| super::expert::field_mark(ui, prj, k, t, field, prim), add),
        None => fields::row(ui, label, tip, add),
    }
}

#[cfg(test)]
mod tests;
