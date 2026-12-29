//! What the rule window of Expert writes beside the rule: the help (Mock R48-3) and the text of a
//! condition in the language shown (review R57.5).

use super::*;

/// Condition `when` as stored (the names of the parameters and values in English where built
/// in) written in the language shown, as the text of the rule window shows it (review R57.5:
/// "englische Namen im Regelfenster Text"); [`stored_condition`] back.
pub fn shown_condition(vars: &[Var], when: &str) -> String {
    let named = expr::rename_by(when, |n| var_of(vars, n).filter(|v| v.name.eq_ignore_ascii_case(n.trim()) || v.before.iter().any(|b| b.eq_ignore_ascii_case(n.trim()))).filter(|v| v.shown != n).map(|v| v.shown.clone()));
    // A built-in family has its values in the language shown already, its rules in English.
    expr::retext_by(&named, |t| value_of(vars, t).or_else(|| value_of(vars, &families::translated(t))).map(|(_, x)| families::translated(&x)).filter(|x| x != t))
}

/// The line "as text" under the building blocks of a condition: `when` with the names and values
/// of the language shown (TV7 d: it showed the stored English ones), "always" for none.
pub fn as_text(vars: &[Var], when: &str) -> String {
    if when.trim().is_empty() { tr("always").to_string() } else { shown_condition(vars, when) }
}

/// Condition `shown` written in the language shown as stored: the names of the parameters and of
/// their values as the family keeps them.
pub fn stored_condition(vars: &[Var], shown: &str) -> String {
    let named = expr::rename_by(shown, |n| vars.iter().find(|v| v.shown.eq_ignore_ascii_case(n.trim()) && v.shown != v.name).map(|v| v.name.clone()));
    expr::retext_by(&named, |t| vars.iter().flat_map(|v| v.values.iter().zip(&v.stored)).find(|(x, s)| (x.eq_ignore_ascii_case(t.trim()) || families::translated(s).eq_ignore_ascii_case(t.trim())) && *s != t).map(|(_, s)| s.clone()))
}

/// Value `value` of a setting of kind `kind` with the names of the parameters in the language
/// shown, part by part (B5: every formula as the conditions, review R57.5); [`stored_formula`]
/// back. A text keeps its `{key}` as it is.
/// A yes / no parameter written by its key (`count+spd-1`) is shown by its name as well.
pub fn shown_formula(vars: &[Var], kind: Kind, value: &str) -> String {
    let by_key = |n: &str| vars.iter().find(|v| v.kind == VarKind::Flag && v.keys.first().is_some_and(|k| k == n) && v.name != n).map(|v| v.name.clone());
    by_parts(kind, value, |p| shown_condition(vars, &expr::rename_by(p, by_key)))
}

/// Value `shown` written in the language shown as the family keeps it ([`shown_formula`]).
pub fn stored_formula(vars: &[Var], kind: Kind, shown: &str) -> String {
    by_parts(kind, shown, |p| stored_condition(vars, p))
}

fn by_parts(kind: Kind, value: &str, f: impl Fn(&str) -> String) -> String {
    match kind {
        Kind::Formula => f(value),
        Kind::Triple(_) | Kind::Pair => value.split(';').map(|p| f(p.trim())).collect::<Vec<_>>().join("; "),
        _ => value.to_string(),
    }
}

/// The width of the help beside a rule: its tables in German and French are wider than the list
/// of the rules (mouse proof R57.1: at 250 they ran out of the window).
pub const RULE_HELP_WIDTH: f32 = 330.0;

/// The help at the right of the rule window (Mock R48-3, 6): the value field of each kind
/// of setting and the comparisons of each kind of parameter.
pub fn rule_help(ui: &mut egui::Ui) {
    ui.label(RichText::new(tr("Help › Rules")).strong());
    ui.add_space(4.0);
    ui.label(RichText::new(tr("Value field by the kind of the setting")).strong());
    egui::Grid::new("symed_rule_help_values").striped(true).num_columns(2).spacing([8.0, 3.0]).max_col_width(RULE_HELP_WIDTH * 0.5).show(ui, |ui| {
        for (what, how) in [
            (tr("Colour"), tr("colour picker")),
            (tr("Number (size, place)"), tr("mm, each axis to tick")),
            (tr("Yes/No (visible)"), tr("Yes · No")),
            (tr("Text (2D, label)"), tr("IP44 or {Schutzart}")),
            (tr("Formula (how many times, moved out by)"), tr("5 * Anzahl")),
        ] {
            ui.add(egui::Label::new(what).wrap());
            ui.add(egui::Label::new(how).wrap());
            ui.end_row();
        }
    });
    ui.add_space(6.0);
    ui.label(RichText::new(tr("Comparisons by the kind of the parameter")).strong());
    egui::Grid::new("symed_rule_help_cmp").striped(true).num_columns(2).spacing([8.0, 3.0]).max_col_width(RULE_HELP_WIDTH * 0.5).show(ui, |ui| {
        for (what, kind) in [(tr("exactly one / at most one"), VarKind::Choice { at_most: true }), (tr("Yes/No"), VarKind::Flag), (tr("Number (count)"), VarKind::Number { min: 1, max: 1 })] {
            ui.add(egui::Label::new(what).wrap());
            let list: Vec<String> = compares(&kind).into_iter().map(|c| if kind == VarKind::Flag { format!("= {}, = {}", tr("Yes"), tr("No")) } else { c.short() }).collect();
            let mut list = list;
            list.dedup();
            ui.add(egui::Label::new(list.join(", ")).wrap());
            ui.end_row();
        }
    });
    // Review R51.9: the variables a value may use instead of a number – the list of the help
    // (R56.6: one list for both).
    ui.add_space(6.0);
    ui.label(RichText::new(tr("Variables")).strong());
    super::super::help::variable_list(ui);
}

/// The tooltip of the button "when n" of a setting: its rules `mine` (A-R54 Nr. 22) as their
/// window writes them, in the language shown (P19b mouse check: not the names stored).
pub fn when_tip(vars: &[Var], mine: &[(usize, &Rule)]) -> String {
    if mine.is_empty() {
        return tr("No rules yet: a click opens the window of the rules of this setting").to_string();
    }
    mine.iter().map(|(_, r)| tr_fmt!("when {} → {}", shown_condition(vars, &r.when), r.value) + "\n").collect::<String>() + tr("The rules of this setting in their window: when a condition holds, the setting has the value of the rule")
}
