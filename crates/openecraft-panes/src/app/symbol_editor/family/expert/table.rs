//! The overview of the rules as a table (B22.4, U16, decision 25.12.2026): one form, a line
//! per setting with rules, a column per value of a parameter, the rules in colour in its cells.

use super::*;

/// A line of the overview table (B22.4, U16): the setting of an element and its value per
/// column, `true` where a rule with a condition sets it.
#[derive(Clone, Debug, PartialEq)]
pub struct TableLine {
    pub target: Target,
    pub field: String,
    pub title: String,
    pub kind: Kind,
    pub cells: Vec<(String, bool)>,
}

/// The overview of the rules as a table (B22.4, U16): the parameter of its columns (`param`,
/// the first choice when empty), the titles of the columns (its values) and a line per setting
/// with rules of the element `element` (all when empty).
pub fn overview_rows(prj: &Project, key: &str, vars: &[Var], (param, element): (&str, &str)) -> Option<(String, Vec<String>, Vec<TableLine>)> {
    let v = vars.iter().find(|v| v.name == param).or_else(|| vars.iter().find(|v| matches!(v.kind, VarKind::Choice { .. }))).or_else(|| vars.first())?;
    let initial = families::initial(prj, key);
    let mut columns: Vec<(String, Values)> = Vec::new();
    let base = fr::values(prj, &initial);
    match &v.kind {
        VarKind::Choice { .. } => {
            // The conditions read the names as the family stores them (English in a copy of a
            // built-in family), the columns show them as translated.
            let mut none = base.clone();
            for x in &v.stored {
                none.insert(format!("{}={}", v.name, x), 0.0);
            }
            columns.push(("–".into(), none.clone()));
            for (shown, x) in v.values.iter().zip(&v.stored) {
                let mut w = none.clone();
                w.insert(format!("{}={}", v.name, x), 1.0);
                columns.push((shown.clone(), w));
            }
        }
        VarKind::Flag => {
            for (title, on) in [(tr("No"), 0.0), (tr("Yes"), 1.0)] {
                let mut w = base.clone();
                w.insert(v.name.clone(), on);
                columns.push((title.to_string(), w));
            }
        }
        VarKind::Number { min, max } => {
            for n in *min..=(*max).min(*min + 5) {
                let mut w = base.clone();
                w.insert("count".into(), n as f32);
                w.insert(v.name.clone(), n as f32);
                columns.push((format!("{n}"), w));
            }
        }
    }
    let dom = fr::domain(prj, key);
    let bodies = families::bodies_of(prj, key);
    let mut out = Vec::new();
    for (t, name) in fr::targets(prj, key) {
        let name = families::translated(&name);
        if !element.is_empty() && name != element {
            continue;
        }
        let rules = fr::of(prj, key, &t);
        let repeated = t.kind() == openecraft_core::families::schema::ElementKind::Body && t.index().and_then(|i| bodies.get(i)).is_some_and(|b| bodies::repeat_of(b) == bodies::Repeat::PerCount);
        for s in settings_of(&t, repeated) {
            if on_field(&rules, s.field).iter().all(|(_, r)| r.when.trim().is_empty()) {
                continue;
            }
            let base = base_value(prj, key, &t, s.field, None);
            let cells = columns.iter().map(|(_, w)| match effect(&rules, s.field, w, &dom) {
                Some(i) => (value_text(s.kind, &rules[i].value), !rules[i].when.trim().is_empty()),
                None => (value_text(s.kind, &base), false),
            }).collect();
            out.push(TableLine { target: t.clone(), field: s.field.to_string(), title: format!("{} {}", name, s.title.trim_end_matches(" (mm)")), kind: s.kind, cells });
        }
    }
    Some((v.shown.clone(), columns.into_iter().map(|(t, _)| t).collect(), out))
}

/// The table of [`overview_rows`] drawn; a click on a line goes to its setting (`jump`).
pub(super) fn overview_table(ui: &mut egui::Ui, prj: &Project, key: &str, vars: &[Var], filter: (&str, &str), jump: &mut Option<(Target, String)>) {
    let Some((shown, columns, lines)) = overview_rows(prj, key, vars, filter) else { return };
    let ruled = cs(ui).when;
    egui::Grid::new("symed_overview_table").striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
        ui.label("");
        for title in &columns {
            ui.label(RichText::new(title).strong());
        }
        ui.end_row();
        for l in lines {
            if ui.label(&l.title).interact(Sense::click()).on_hover_text(tr("A click opens this setting in the properties")).clicked() {
                *jump = Some((l.target.clone(), l.field.clone()));
            }
            for (c, by_rule) in l.cells {
                ui.horizontal(|ui| {
                    if let Some([r, g, b]) = pr::color(&c).filter(|_| l.kind == Kind::Colour) {
                        swatch(ui, openecraft_ui::style::rgb([r, g, b]));
                    }
                    ui.label(if by_rule { RichText::new(c).color(ruled) } else { RichText::new(c) });
                });
            }
            ui.end_row();
        }
    });
    ui.add_space(4.0);
    ui.label(RichText::new(tr_fmt!("View Table: what each value of {} makes of the settings", shown)).weak());
}
