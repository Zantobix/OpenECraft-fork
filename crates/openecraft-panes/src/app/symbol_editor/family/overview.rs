//! The overview of a family (building block B22): the page beside 2D and 3D with what holds
//! for the whole family – name, base family, constants, what it does differently from its
//! base, the conditions of its elements, its presets and products.

use super::*;

pub fn constants_section(ui: &mut egui::Ui, prj: &Project, k: &str, f: &mut DeviceFamily) {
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
            let r = openecraft_ui::fields::line(ui, &mut n, 120.0, "");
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
        openecraft_ui::fields::line(ui, &mut name, 120.0, tr("Name"));
        let add = ui.add_enabled(!name.trim().is_empty() && !own.contains_key(name.trim()), egui::Button::new(tr("Add constant"))).clicked();
        if add {
            f.set_constant(name.trim(), 0.0);
            name.clear();
        }
        ui.data_mut(|d| d.insert_temp(id, name));
    });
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
    /// A body of the base family hidden in this family (review R58.16, B3.11), by its id.
    Hidden(String),
    /// An element of a drawing of the base family hidden in this family (review R59.2, as a
    /// body), by its place and id.
    HiddenElement(Drawing, [String; 2]),
    /// The elements of a drawing changed or added in this family (taken back: as the base).
    DrawingElements(Drawing),
}

/// What family `key` does differently from its base family (Mock 19: "what this family
/// does differently"), in words, each with what takes it back; empty for a family without
/// a base. Names of the built-in families in the language shown, also in a changed copy.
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
        let name = families::translated(name);
        let text = if base_options.iter().any(|(_, b)| &b.key == key) { tr_fmt!("Value {} changed", name) } else { tr_fmt!("Value {} added", name) };
        out.push((text, Own::Option(key.clone())));
    }
    for (_, key, name) in variants {
        let name = families::translated(name);
        let text = if base_variants.iter().any(|(_, b)| &b.key == key) { tr_fmt!("Variant {} changed", name) } else { tr_fmt!("Variant {} added", name) };
        out.push((text, Own::Variant(key.clone())));
    }
    for (group, value) in &list.defaults() {
        let shown = families::options(prj, key).into_iter().find(|(_, o)| &o.key == value).map_or_else(|| value.clone(), |(_, o)| families::translated(&o.name));
        out.push((tr_fmt!("Default of {}: {}", families::translated(group), shown), Own::Default(group.clone())));
    }
    if count.is_some() {
        let (lo, hi) = families::pieces(prj, key);
        out.push((tr_fmt!("Number of pieces {}–{}", lo, hi), Own::Count));
    }
    if f.bodies.is_some() {
        out.push((tr_fmt!("3D model of its own ({} bodies)", f.bodies.as_ref().map_or(0, Vec::len)), Own::Bodies));
    } else {
        // Review R58.16 (B3.11): each body hidden in this family on its own, shown again by its arrow.
        let hidden = hidden_bodies(f);
        let others = f.body_overrides.len() - hidden.len();
        if others > 0 {
            out.push((tr_fmt!("Bodies changed or added: {}", others), Own::Bodies));
        }
        for (id, name) in hidden {
            out.push((tr_fmt!("{} hidden in this family", families::translated(&name)), Own::Hidden(id)));
        }
    }
    // Review R59.2: the drawings as the 3D model, element by element.
    for which in Drawing::ALL {
        let own = drawings::own_drawing(prj, key, which);
        let Some(rec) = prj.symbols.iter().find(|u| !own.is_empty() && u.key == own).and_then(|u| u.inherited.as_ref()) else { continue };
        let plan = which == Drawing::Plan;
        let n = rec.changed.len() + rec.added.len();
        if rec.whole {
            out.push((if plan { tr("Plan symbol of its own") } else { tr("Schematic symbol of its own") }.to_string(), Own::DrawingElements(which)));
        } else if n > 0 {
            out.push((if plan { tr_fmt!("Elements of the plan symbol changed or added: {}", n) } else { tr_fmt!("Elements of the schematic symbol changed or added: {}", n) }, Own::DrawingElements(which)));
        }
        for (at, q) in drawings::inherit::hidden(prj, key, which) {
            let name = element_name(&q, &at[1]);
            out.push((if plan { tr_fmt!("{} of the plan symbol hidden in this family", name) } else { tr_fmt!("{} of the schematic symbol hidden in this family", name) }, Own::HiddenElement(which, at)));
        }
    }
    for c in &f.connections {
        let in_base = base_connections.iter().any(|b| b.name == c.inherits());
        // One of the base kept with its name only takes all from it (mouse proof P17: a change
        // of L listed N and PE as changed too).
        if in_base && *c == (openecraft_core::model::families::Connection { name: c.name.clone(), ..Default::default() }) {
            continue;
        }
        let text = if in_base { tr_fmt!("Connection {} changed", c.name) } else { tr_fmt!("Connection {} added", c.name) };
        out.push((text, Own::Connection(c.name.clone())));
    }
    for (name, v) in &list.constants() {
        out.push((tr_fmt!("Constant {} = {}", name, v), Own::Constant(name.clone())));
    }
    for g in &f.groups {
        out.push((tr_fmt!("Group {} added", families::translated(&g.name)), Own::Group(g.key.clone())));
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
        Own::Hidden(id) => f.body_overrides.retain(|o| !(o.hidden && families::body_id(o) == id)),
        Own::HiddenElement(..) | Own::DrawingElements(_) => {}
    }
}

/// The drawing taking `own` back, for an edit of the drawing (review R59.2): an element of the
/// base shown again, or the drawing as the base draws it; `None` for what the family holds.
pub fn drawing_taken_back(prj: &Project, k: &str, own: &Own) -> Option<Edit> {
    match own {
        Own::HiddenElement(which, at) => drawings::inherit::shown_again(prj, k, *which, at).map(|u| Edit::Drawing(*which, Box::new(u))),
        Own::DrawingElements(which) => drawings::inherit::taken_back(prj, k, *which, false).map(|u| Edit::Drawing(*which, Box::new(u))),
        _ => None,
    }
}

/// What element `q` of a drawing named `id` is called (its kind and name, `Line e3`).
pub fn element_name(q: &Prim, id: &str) -> String {
    format!("{} {id}", tr(element_kind(q).1))
}

/// What family `k` does differently from its base (concept v2 5, Mock 19) on its page,
/// each taken back in `f` with its arrow.
pub fn differences_section(ui: &mut egui::Ui, prj: &Project, k: &str, f: &mut DeviceFamily, edits: &mut Vec<Edit>) {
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
            edits.extend(Drawing::ALL.into_iter().filter_map(|w| drawings::inherit::taken_back(prj, k, w, true).map(|u| Edit::Drawing(w, Box::new(u)))));
        }
        if let Some(o) = back {
            edits.extend(drawing_taken_back(prj, k, &o));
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
            ui.add(egui::Label::new(RichText::new(tr("Rows: the bodies of the 3D model; columns: the base form and each value alone. ✔ there, – not there, green: changed by the value, with what it changes.")).weak()).wrap());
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
        ui.add(egui::Label::new(RichText::new(tr("Everything that is not always there or always alike: from the layers and values of Advanced (grey) and the rules of Expert (with their hints)")).weak()).wrap());
        let id = egui::Id::unique("symed_program_filter");
        let mut filter: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(tr("Filter"));
            openecraft_ui::fields::line(ui, &mut filter, 220.0, tr("name, value or setting"));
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
                ui.label(RichText::new(format!("      {h}")).color(ui.visuals().warn_fg_color));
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
        // B22: the rows of the family from one table, each in the one form of a row (B9.2).
        for (row, title, tip) in FAMILY_ROWS {
            openecraft_ui::fields::row_needing(ui, tr(title), tr(tip), 320.0, |ui| family_row(ui, prj, k, &mut f, row));
        }
        if families::params::own(&f).count().is_some() {
            ui.weak(tr("The number (smallest, largest, default and the offset of each further piece) is set in the pane Parameters at the right."));
        }
        // The tables of the overview (reviews R39.11, R39.1, R44.10): constants, device
        // connections, then what differs from the base and the conditions.
        constants_section(ui, prj, k, &mut f);
        connections_section(ui, prj, k, &mut f, expert);
        differences_section(ui, prj, k, &mut f, edits);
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

/// A row of the table of a family's own properties in its overview (B22).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FamilyRow {
    Key,
    Name,
    Base,
    Texts,
    Mounting,
    PlanSymbol,
}

/// The properties of the family in its overview, in their order (B22: one table, each row in
/// the form of every row, B9.2).
pub const FAMILY_ROWS: [(FamilyRow, &str, &str); 6] = [
    (FamilyRow::Key, tr_const!("Key"), tr_const!("The key the devices and other families name the family by; it does not change")),
    (FamilyRow::Name, tr_const!("Name"), tr_const!("The name of the family as the library and the Insert center show it")),
    (FamilyRow::Base, tr_const!("Base family"), tr_const!("The family this one builds on: its variants, options, presets, drawings and values are this one's too, unless this one has its own of the same key")),
    (FamilyRow::Texts, tr_const!("Suggested texts"), tr_const!("Texts offered at the symbol, one per line")),
    (FamilyRow::Mounting, tr_const!("Mounting"), tr_const!("What the devices of the family are mounted on: a wall, the ceiling, the floor, the ground outdoors, a mounting rail or the mounting plate of an enclosure")),
    (FamilyRow::PlanSymbol, tr_const!("Installation plan symbol"), tr_const!("Whether the devices are drawn in the installation plan; unless set, by the mounting: none on a mounting rail or mounting plate")),
];

/// The field of row `row` of family `f` (key `k`) in its overview.
fn family_row(ui: &mut egui::Ui, prj: &Project, k: &str, f: &mut DeviceFamily, row: FamilyRow) {
    match row {
        FamilyRow::Key => {
            ui.label(&f.key);
        }
        FamilyRow::Name => {
            openecraft_ui::fields::shown_line(ui, &mut f.name, Some(320.0), &families::translated);
        }
        FamilyRow::Base => {
            // Any family but this one and those built on it.
            let mut bases = vec![(String::new(), tr("None").to_string())];
            for b in families::tree_order(&families::all(prj)) {
                if b.key == k || families::lineage(prj, &b.key).iter().any(|x| x.key == k) {
                    continue;
                }
                let what = if families::placeable(prj, &b.key) { families::title(b) } else { tr_fmt!("{} (base family)", families::title(b)) };
                bases.push((b.key.clone(), what));
            }
            // A base not in the list (not found) keeps its key as its title.
            if !bases.iter().any(|(x, _)| *x == f.parent) {
                bases.push((f.parent.clone(), f.parent.clone()));
            }
            openecraft_ui::fields::choice_of_width(ui, "symed_family_base", &mut f.parent, &bases, 320.0);
        }
        FamilyRow::Texts => {
            // Shown in the language shown; a line kept stays stored as it was (B5, fund F1).
            let mut texts = f.texts.iter().map(|t| families::translated(t)).collect::<Vec<_>>().join("\n");
            if openecraft_ui::fields::lines(ui, &mut texts, 320.0, 3).changed() {
                let old = f.texts.clone();
                f.texts = texts.lines().map(|l| old.iter().find(|t| families::translated(t) == l).cloned().unwrap_or_else(|| l.to_string())).collect();
            }
        }
        FamilyRow::Mounting => {
            // What the devices are mounted on (R33.16); several where a device may be mounted
            // on either (review R39.21): ticked in the menu, the first the one it is drawn on.
            let inherited = if f.parent.is_empty() { Vec::new() } else { families::mountings_of(prj, &f.parent) };
            let mut own = families::mountings(&f.mounting);
            let names = |l: &[families::Mounting]| l.iter().map(|m| tr(m.title()).to_string()).collect::<Vec<_>>().join(", ");
            let shown = match (own.is_empty(), inherited.is_empty()) {
                (false, _) => names(&own),
                (true, false) => tr_fmt!("As the base family ({})", names(&inherited)),
                (true, true) => tr("Not set").to_string(),
            };
            // B9.1: the one field of several values of a list.
            let none = if inherited.is_empty() { tr("Not set") } else { tr("As the base family") };
            let list: Vec<(families::Mounting, String)> = families::Mounting::ALL.into_iter().map(|m| (m, tr(m.title()).to_string())).collect();
            openecraft_ui::fields::several(ui, "symed_family_mounting", &mut own, &list, (none, &shown), 320.0);
            if families::mountings(&f.mounting) != own {
                f.mounting = families::mounting_text(&own);
            }
        }
        FamilyRow::PlanSymbol => {
            // Review R58.13: a device without a plan symbol shows no empty picture of it.
            let auto = if families::plan_drawn_unless_set(prj, k) { tr("Automatic (yes)") } else { tr("Automatic (none)") };
            openecraft_ui::fields::choice(ui, "symed_family_plan_symbol", &mut f.plan_symbol, &[(String::new(), auto.to_string()), ("yes".to_string(), tr("Yes").to_string()), ("no".to_string(), tr("None").to_string())]);
        }
    }
}

/// The presets of family `f` (key `key`): named combinations of a variant and options,
/// offered in the Insert center under the family; those of base families shown grey.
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
                openecraft_ui::fields::shown_line(ui, &mut p.name, Some(220.0), &families::translated);
                let list: Vec<(String, String)> = std::iter::once((String::new(), tr("Any variant").to_string())).chain(vs.iter().map(|v| (v.key.clone(), v.name.clone()))).collect();
                ui.scope(|ui| openecraft_ui::fields::choice_of_width(ui, ("symed_preset_variant", n), &mut p.variant, &list, 120.0)).response.on_hover_text(tr("The variant chosen stays; only the options are set"));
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
    // The names of the places of a pattern, offered below its field (drift check after P16).
    let names: Vec<(String, String)> = std::iter::once(("variant".to_string(), tr("Key of the variant").to_string())).chain(super::props_ui::key_names(&super::expert::variables(prj, key))).collect();
    egui::Grid::new("symed_products").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Order number pattern"));
        openecraft_ui::fields::named_line(ui, ui.make_persistent_id("symed_pattern"), &mut f.family().pattern, (&names, true, ' '), (220.0, PATTERN_EXAMPLE)).0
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
            let list: Vec<(String, String)> = vs.iter().map(|v| (v.key.clone(), v.name.clone())).collect();
            openecraft_ui::fields::choice_of_width(ui, ("symed_combo_variant", n), &mut c.variant, &list, 90.0);
            for o in os {
                let mut on = c.options.contains(&o.key);
                if ui.checkbox(&mut on, &o.name).changed() {
                    c.options.retain(|x| *x != o.key);
                    if on {
                        c.options.push(o.key.clone());
                    }
                }
            }
            openecraft_ui::fields::line(ui, &mut c.part, 130.0, tr("Part number"));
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
                    openecraft_ui::fields::shown_line(ui, &mut s.name, Some(field - 30.0), &families::translated);
                    if icons::button(ui, Icon::Delete, tr("Remove the product series")).clicked() {
                        drop = Some(n);
                    }
                });
                ui.end_row();
                ui.weak(tr("Manufacturer"));
                openecraft_ui::fields::line(ui, &mut s.manufacturer, field, "");
                ui.end_row();
                ui.weak(tr("Order number pattern"));
                openecraft_ui::fields::named_line(ui, ui.make_persistent_id(("symed_series_pattern", n)), &mut s.pattern, (&names, true, ' '), (field, PATTERN_EXAMPLE));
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


/// What variant `v` of the family of `doc` builds on besides the base form (review R58.10): the
/// variants ticked under *Inherits from* in its settings, in any drawing, by their names (`vs`);
/// empty: only the base form.
pub fn builds_on(prj: &Project, doc: &Doc, v: &str, vs: &[Member]) -> Vec<String> {
    let Doc::Family(k) = doc else { return Vec::new() };
    let mut out: Vec<String> = Vec::new();
    for which in [Drawing::Plan, Drawing::Schematic] {
        let Some(u) = drawings::stored(prj, &drawings::shown_drawing(prj, k, which)) else { continue };
        for key in u.layers.iter().filter(|l| l.role == LayerRole::Variant && l.key == v).flat_map(lay::bases) {
            let name = vs.iter().find(|m| m.key == key).map_or(key, |m| families::translated(&m.name));
            if !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

/// The note "builds on …" of variant `v` (review R58.10: where it is set is not the only place it
/// is seen), on its card and in its settings; none when it builds on the base form only.
pub fn builds_on_note(ui: &mut egui::Ui, prj: &Project, doc: &Doc, v: &str, vs: &[Member]) {
    let on = builds_on(prj, doc, v, vs);
    if !on.is_empty() {
        ui.add(egui::Label::new(RichText::new(tr_fmt!("builds on {}", on.join(", "))).weak()).wrap()).on_hover_text(tr("This variant takes over the drawing of these variants and adds to it; set in its settings under Inherits from"));
    }
}

/// The bodies of the base family that family `f` hides (review R58.16: deleted in a family built
/// on another, a body of the base is hidden in this family only, as in a value): id and name.
pub fn hidden_bodies(f: &DeviceFamily) -> Vec<(String, String)> {
    if f.bodies.is_some() {
        return Vec::new();
    }
    f.body_overrides.iter().filter(|o| o.hidden).map(|o| (families::body_id(o).to_string(), o.name.clone())).collect()
}

/// The hint on the 3D drawing area of family `k` while it hides bodies of its base family (review
/// R58.16, the same rule as for a value: hidden, not deleted; the overview shows them again).
/// Review R59.2: the same on a drawing (`which`) for its elements hidden in this family.
pub fn hidden_hint(prj: &Project, k: &str, which: Option<Drawing>) -> Option<Hint> {
    let f = families::get(prj, k)?;
    let base = families::get(prj, &f.parent).map_or_else(|| f.parent.clone(), families::title);
    let names: Vec<String> = match which {
        None => hidden_bodies(f).into_iter().map(|(_, name)| families::translated(&name)).collect(),
        Some(w) => drawings::inherit::hidden(prj, k, w).into_iter().map(|(at, q)| element_name(&q, &at[1])).collect(),
    };
    let text = match names.as_slice() {
        [] => return None,
        [name] => tr_fmt!("{} hidden in this family: it comes from the base family {}; the overview shows it again", name, base),
        many if which.is_some() => tr_fmt!("{} elements hidden in this family: they come from the base family {}; the overview shows them again", many.len(), base),
        many => tr_fmt!("{} bodies hidden in this family: they come from the base family {}; the overview shows them again", many.len(), base),
    };
    Some(Hint { level: Severity::Info, text, connection: None })
}

/// Drawing `u` of family `k` written back as edited (S10, the one way: [`apply_family`]); an
/// element of the base family deleted there is hidden in this family only (review R59.2, as a
/// body), said with Undo.
pub fn apply_drawing(ctx: &egui::Context, prj: &mut Project, se: &mut SymbolEditor, k: &str, which: Drawing, u: UserSymbol) {
    let before = drawings::inherit::hidden(prj, k, which).len();
    if let Err(m) = apply_family(prj, se, k, Edit::Drawing(which, Box::new(u))) {
        message(ctx, Severity::Error, m, false);
    }
    let now = drawings::inherit::hidden(prj, k, which);
    if let (true, Some((at, q))) = (now.len() > before, now.last()) {
        let base = families::get(prj, k).and_then(|f| families::get(prj, &f.parent)).map(families::title).unwrap_or_default();
        toast(ctx, tr_fmt!("{} hidden in this family: it comes from the base family {}; the overview shows it again", element_name(q, &at[1]), base), true);
    }
}

/// Where the message after Del leaves the elements of a drawing hidden with a value or a
/// variant, to delete entirely (as `DELETE_WHOLE` the bodies).
const HIDDEN_2D: &str = "symed_hidden_2d";

/// After drawing `u` was edited, with what each of its layers hid before (`before`), review
/// R59.2 (2D as 3D, R48 B): an element newly hidden with a value or a variant is said with
/// Undo, Delete entirely and Remember the decision; remembered as delete entirely, or so asked
/// in the message, it is deleted from its layer for every value.
pub fn hidden_2d(ctx: &egui::Context, u: &mut UserSymbol, before: &[usize], key: &str) {
    let asked = ctx.data_mut(|d| d.get_temp::<(String, Vec<usize>)>(egui::Id::unique(DELETE_WHOLE)).filter(|w| w.1.is_empty()).and_then(|_| { d.remove::<(String, Vec<usize>)>(egui::Id::unique(DELETE_WHOLE)); d.remove_temp::<Vec<lay::Element>>(egui::Id::unique(HIDDEN_2D)) }));
    let new: Vec<(String, lay::Element)> = u.layers.iter().zip(before.iter().copied().chain(std::iter::repeat(0))).flat_map(|(l, n)| l.hides.iter().skip(n).map(|e| (families::translated(&l.name), e.clone()))).collect();
    let whole: Vec<lay::Element> = match del_choice(ctx) {
        Some(true) => new.iter().map(|(_, e)| e.clone()).chain(asked.unwrap_or_default()).collect(),
        _ => asked.unwrap_or_default(),
    };
    if !whole.is_empty() {
        u.name_elements();
        for e in &whole {
            drawings::delete_element(u, e);
        }
        toast(ctx, tr_fmt!("Deleted, with the changes of it in other values ({})", whole.len()), true);
    } else if let Some((name, _)) = new.first() {
        let text = tr_fmt!("Element hidden with {}", name).to_string();
        if del_choice(ctx).is_some() {
            toast(ctx, text, true);
        } else {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique(HIDDEN_2D), new.iter().map(|(_, e)| e.clone()).collect::<Vec<_>>()));
            toast_whole(ctx, text, key, &[]);
        }
    }
}

/// The elements the layers shown with `look` and `shown` hide (review R59.2: counted and drawn
/// pale as the bodies a value hides, in every level).
pub fn hidden_2d_count(u: &UserSymbol, (look, shown): (&str, &[String])) -> usize {
    lay::hidden_by(&u.prims, &u.layers, look, shown).len()
}

/// The elements of the layer `layer` edited of drawing `u` (with `own` elements of its own before
/// the copies of what it changes) drawn green (B19.7, review P21: green wherever something is
/// changed against what is inherited): the copies of a value or a variant that change their
/// element, and in a family built on another what it changed of its base
/// (`openecraft_parts::inherit::changed`, as for the bodies).
pub fn changed_2d(prj: &Project, doc: &Doc, which: Option<Drawing>, u: &UserSymbol, (layer, own): (Option<usize>, Option<usize>)) -> Vec<usize> {
    let at = layer.and_then(|i| u.layers.get(i)).map(drawings::inherit::place).unwrap_or_default();
    let mut out = match (doc, which) {
        (Doc::Family(k), Some(w)) => drawings::inherit::changed(prj, k, w, u, &at),
        _ => Vec::new(),
    };
    if let (Some(l), Some(n)) = (layer.and_then(|i| u.layers.get(i)), own) {
        out.extend(l.changes.iter().enumerate().filter(|(_, c)| !c.is_empty()).map(|(j, _)| n + j));
    }
    out
}

/// The states of the context of a drawing area (`sources`: where each grey element is) with
/// what the family built on another changed of its base green (review P21), as on the layer edited.
pub fn changed_under(prj: &Project, doc: &Doc, which: Option<Drawing>, u: &UserSymbol, sources: &[Option<lay::Element>], states: &mut [marks::State]) {
    let (Doc::Family(k), Some(w)) = (doc, which) else { return };
    let at = |key: &str| if key.is_empty() { Some(String::new()) } else { u.layers.iter().find(|l| l.key == key && l.role == LayerRole::Variant).map(drawings::inherit::place) };
    let mut known: Vec<(String, Vec<usize>)> = Vec::new();
    for (s, e) in states.iter_mut().zip(sources).filter(|(s, _)| **s == marks::State::Inherited) {
        let Some((e, place)) = e.as_ref().and_then(|e| Some((e, at(&e.layer)?))) else { continue };
        if !known.iter().any(|(p, _)| *p == place) {
            known.push((place.clone(), drawings::inherit::changed(prj, k, w, u, &place)));
        }
        if known.iter().any(|(p, list)| *p == place && list.contains(&e.index)) {
            *s = marks::State::Changed;
        }
    }
}

/// The context of the base form: what the values shown add is green and what the variant shown
/// draws is as its own, nothing there is inherited (review R60.2, R60.3: blue is only what a
/// value or variant takes over; the same as 3D). An element of a value has no source around the
/// base form (it is not chosen there). `states` past `sources` are those of the connection points
/// drawn around the base form: nothing inherited either (review R60.3, R60.11).
pub fn added_by_values(u: &UserSymbol, sources: &[Option<lay::Element>], states: &mut [marks::State]) {
    let role = |e: &Option<lay::Element>| e.as_ref().map_or(Some(LayerRole::Option), |e| u.layers.iter().find(|l| l.key == e.layer).map(|l| l.role));
    for (s, e) in states.iter_mut().zip(sources).filter(|(s, _)| **s == marks::State::Inherited) {
        match role(e) {
            Some(LayerRole::Option) => *s = marks::State::Changed,
            Some(LayerRole::Variant) => *s = marks::State::Own,
            None => {}
        }
    }
    states.iter_mut().skip(sources.len()).for_each(|s| *s = marks::State::Own);
}

/// Where elements or bodies are hidden (review P21, the line over the drawing area in 2D and 3D).
pub enum HiddenIn<'a> {
    /// By a value (an option).
    Value,
    /// In a variant, by its name.
    Variant(&'a str),
    /// In a family built on another.
    Family,
}

/// The line over a drawing area that says how many `n` are hidden where (review P21: one wording
/// for a value, a variant and a family built on another).
pub fn hidden_text(at: &HiddenIn, n: usize) -> String {
    match at {
        HiddenIn::Value => tr_fmt!("Hidden by the option: {}", n),
        HiddenIn::Variant(name) => tr_fmt!("Hidden in variant {}: {}", name, n),
        HiddenIn::Family => tr_fmt!("Hidden in this family: {}", n),
    }
}

/// The line over the 2D drawing area while the value or variant `layer` hides elements (with a
/// button that shows them again) or the family built on another hides some of its base (the
/// overview shows them again), review P21.
pub fn hidden_line(ui: &mut egui::Ui, prj: &Project, doc: &Doc, which: Option<Drawing>, u: &mut UserSymbol, layer: Option<usize>) {
    let name = layer.and_then(|i| u.layers.get(i)).map(|l| families::translated(&l.name)).unwrap_or_default();
    let (at, n) = match layer.and_then(|i| u.layers.get(i)) {
        Some(l) if l.role == LayerRole::Variant => (HiddenIn::Variant(&name), l.hides.len()),
        Some(l) => (HiddenIn::Value, l.hides.len()),
        None => (HiddenIn::Family, if let (Doc::Family(k), Some(w)) = (doc, which) { drawings::inherit::hidden(prj, k, w).len() } else { 0 }),
    };
    if hidden_line_ui(ui, &at, n) {
        if let Some(l) = layer.and_then(|i| u.layers.get_mut(i)) {
            l.hides.clear();
        }
    }
}

/// The one line over a drawing area, 2D and 3D (TV7 a): how many elements or bodies `at` hides
/// and, where they can be shown again there (a value, a variant; the family's own in its
/// overview), "Show them again"; gives whether that was clicked.
pub fn hidden_line_ui(ui: &mut egui::Ui, at: &HiddenIn, n: usize) -> bool {
    if n == 0 {
        return false;
    }
    let mut again = false;
    ui.horizontal_wrapped(|ui| {
        ui.weak(hidden_text(at, n));
        again = !matches!(at, HiddenIn::Family) && ui.small_button(tr("Show them again")).clicked();
    });
    again
}

/// The line over the 3D drawing area of family `k` with row `row`: the bodies the value or variant
/// edited hides, or those of the base the family hides (review P21, as in 2D).
pub fn hidden_line_3d(ui: &mut egui::Ui, prj: &Project, k: Option<&str>, row: &Row) -> Option<DeviceFamily> {
    let f = k.and_then(|k| families::get(prj, k))?;
    let name = match row {
        Row::Variant(v) => families::variants(prj, &f.key).into_iter().find(|x| &x.1.key == v).map_or_else(|| v.clone(), |x| families::translated(&x.1.name)),
        _ => String::new(),
    };
    let at = match row {
        Row::Option(_) => HiddenIn::Value,
        Row::Variant(_) => HiddenIn::Variant(&name),
        Row::Family | Row::Base => HiddenIn::Family,
    };
    let n = hidden_3d(prj, f, row);
    match row {
        Row::Option(v) | Row::Variant(v) if hidden_line_ui(ui, &at, n) => shown_again_3d(prj, &f.key, v),
        _ => None,
    }
}

/// Family `key` with the bodies value or variant `v` hides shown again there (TV7 a: as in 2D).
pub fn shown_again_3d(prj: &Project, key: &str, v: &str) -> Option<DeviceFamily> {
    let mut own = families::editable(families::get(prj, key)?);
    let hide = format!("!{v}");
    let list: Vec<openecraft_parts::bodies::Body> = bodies::layered(prj, key)
        .into_iter()
        .map(|mut b| {
            if bodies::hidden_by(&b, v) {
                b.when.retain(|t| !t.split('|').all(|x| x == hide));
            }
            b
        })
        .collect();
    families::put_bodies(prj, &mut own, list);
    Some(own)
}

/// How many bodies of family `f` are hidden in what row `row` edits (mouse proof P21: read as
/// Advanced shows them, a condition stored as a rule too).
pub fn hidden_3d(prj: &Project, f: &DeviceFamily, row: &Row) -> usize {
    let hidden_with = |v: &str| bodies::layered(prj, &f.key).iter().filter(|b| bodies::hidden_by(b, v)).count();
    match row {
        Row::Option(v) | Row::Variant(v) => hidden_with(v),
        Row::Family | Row::Base => hidden_bodies(f).len(),
    }
}

/// A grey element picked while a value or a variant is edited (review P21: a click only chooses
/// it): where it comes from, what the value or variant can do with it and its fields; the first
/// field changed makes it a change there, chosen (R47.21: edited at once, the base form stays).
pub fn ghost_properties(ui: &mut egui::Ui, prj: &Project, se: &mut SymbolEditor, (vs, os): (&[Member], &[Member]), edited: &mut Option<UserSymbol>, look: &str) {
    // Only on a drawing (mouse proof P21: it stayed shown after switching to 3D).
    let (Some(e), Row::Option(_) | Row::Variant(_), Some(_)) = (se.ghost_pick.clone(), &se.row, se.view.drawing()) else { return };
    let variant = vs.iter().find(|v| v.key == e.layer).map_or(e.layer.clone(), |v| families::translated(&v.name));
    let value = row_title(&se.row, (vs, os)).unwrap_or_default();
    ui.label(RichText::new(tr("Element of a variant")).strong());
    // R61.8: where it is hidden, with "Show there again"; hidden in the layer edited already, it
    // is not offered to hide it there once more.
    let doc = se.doc.clone();
    let here = edited.as_mut().map(|u| (layer_of(u, &se.row, look), u)).is_some_and(|(i, u)| super::hidden::ghost_hidden(ui, prj, &doc, u, &e, i));
    ui.horizontal(|ui| {
        if !here && ui.button(tr_fmt!("Hide with {}", value)).on_hover_text(tr("The element of the base form is not drawn while the value is chosen")).clicked() {
            se.ghost_ask = Some(false);
        }
        if ui.button(tr_fmt!("Change with {}...", value)).on_hover_text(tr("A copy on the layer of the value takes its place while the value is chosen: move or change it there")).clicked() {
            se.ghost_ask = Some(true);
        }
    });
    if let Some(u) = edited.as_mut() {
        if let Some(i) = layer_of(u, &se.row, look).filter(|i| !lay::base_like(&u.layers[*i])) {
            let original = lay::element(&u.prims, &u.layers, &e).cloned();
            let mut l = u.layers[i].clone();
            l.changes.push(lay::Change { element: e.clone(), ..Default::default() });
            let j = l.changes.len() - 1;
            change_properties(ui, &mut l, j, (&variant, &value), original.as_ref(), true);
            if let Some(c) = l.changes.pop().filter(|c| !c.is_empty()) {
                let k = u.layers[i].prims.len() + u.layers[i].changes.len();
                u.layers[i].changes.push(c);
                se.ghost_pick = None;
                se.set_selection(vec![Hit::Prim(k)]);
            }
        }
    }
    ui.add_space(8.0);
}

/// The element a click in the structure on element `h` of layer `g` chooses while layer `edited`
/// of drawing `u` is edited (review P21): one the value or variant shown takes over (of the base
/// form, of the variant `look` under a value, of a base of the variant) is chosen there, grey, not
/// by going over to its layer; `None` where the click goes over (R34.8).
pub fn structure_ghost(u: &UserSymbol, (edited, g): (Option<usize>, Option<usize>), h: Hit, look: &str) -> Option<lay::Element> {
    let (Hit::Prim(i), Some(l)) = (h, edited.and_then(|j| u.layers.get(j))) else { return None };
    if g == edited || lay::base_like(l) || lay::count_above(&l.key).is_some() {
        return None;
    }
    let (layer, ids) = match g.and_then(|j| u.layers.get(j)) {
        None => (String::new(), &u.ids),
        Some(v) if v.role == LayerRole::Variant && (if l.role == LayerRole::Option { v.key == look } else { lay::bases(l).contains(&v.key) }) => (v.key.clone(), &v.ids),
        Some(_) => return None,
    };
    Some(lay::Element { layer, id: ids.get(i).cloned().unwrap_or_default(), index: i })
}

/// Hides element `i` of the base form of drawing `u` by its base value of Visible No where it has
/// rules (it is there with some values only: review R60.6, B3.12, the 2D twin of a body in Expert),
/// noted in `asked`; `false` for one without rules (deleted).
pub fn hide_ruled(u: &mut UserSymbol, i: usize, asked: &mut Vec<lay::Element>) -> bool {
    let e = lay::Element { layer: String::new(), id: u.ids.get(i).cloned().unwrap_or_default(), index: i };
    if i >= u.prims.len() || u.rules.of(&e).is_empty() {
        return false;
    }
    let vis = openecraft_parts::rules::VISIBLE;
    // The rules of the symbol, not of the family.
    let rules = &mut u.rules.list;
    rules.retain(|r| !(r.element.same(&e) && r.rule.field == vis && r.rule.when.trim().is_empty()));
    rules.insert(0, lay::ElementRule { element: e.clone(), rule: openecraft_parts::rules::Rule::new(vis, "", "nein") });
    asked.push(e);
    true
}

/// Says the elements Delete hid in Expert (`asked`, see [`hide_ruled`]) with Undo, Delete entirely
/// and Remember the decision, as for a body (R50.20) and as [`hidden_2d`] does.
pub fn hidden_by_rule_2d(ctx: &egui::Context, asked: Vec<lay::Element>, key: &str) {
    if asked.is_empty() {
        return;
    }
    let text = tr_fmt!("{} elements hidden (Visible: No)", asked.len()).to_string();
    match del_choice(ctx) {
        Some(_) => toast(ctx, text, true),
        None => {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique(HIDDEN_2D), asked));
            toast_whole(ctx, text, key, &[]);
        }
    }
}

/// Whether the ribbon offers command `what`: with something chosen, Delete also with an
/// element taken over chosen (`ghost`), which it hides (review R60.6: as the key does).
pub fn ribbon_offers(what: Do, selected: bool, ghost: bool) -> bool {
    selected || (what == Do::Delete && ghost)
}
