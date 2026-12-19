//! The level Expert as the mocks of review R48 draw it (review R49: every mock built as
//! drawn): each setting of an element with the button "when n" beside it and its rules
//! "when … → value" opened right under it (Mock R48-2), the parameters as blue-green
//! labels and the values in bold, the rule in effect green; a rule edited with its
//! conditions as building blocks (R48-3); the bar "Preview with:" over the drawing area
//! (R48-1); the parameters as a list of variables (R48-1); one overview of the rules as
//! program text or table with its hints (R48-5); the level asked with sketches when a
//! family is made (R48-7) and what becomes of what when it is switched (R48-8).

use super::*;
use crate::app::symbol_editor::Level;
use egui::Color32;
use openecraft_core::families::rules::{self as fr, Target};
use openecraft_parts::bodies::{Join, Values};
use openecraft_parts::expr::{self, Cmp, Expr};
use openecraft_parts::rules::{self as pr, Rule};

/// What the Expert parts of the editor keep between frames.
#[derive(Clone, Debug, Default)]
pub struct ExpertState {
    /// The settings whose rules are opened under them (`target/field`).
    pub open: std::collections::BTreeSet<String>,
    /// The rule edited in its window (Mock R48-3).
    pub draft: Option<Draft>,
    /// What the preview hides is drawn pale on the drawing area (Mock R48-4).
    pub faded: bool,
    /// The overview of the rules is open (Mock R48-5).
    pub overview: bool,
    /// What the overview shows: the parameter and the element filtered, table or text.
    pub overview_filter: (String, String, bool),
    /// The level is to be switched down from Expert to this one (Mock R48-8, review R51.16),
    /// with what becomes of the rules that have no layer.
    pub switching: Option<Level>,
    pub drop_rules: bool,
    /// The rules without a layer while the dialog is open (worked out once).
    pub switch_list: Vec<(String, Target, Rule, String)>,
    /// The group of bodies chosen in the structure: its rules are edited.
    pub group: Option<String>,
    /// New rules not applied yet that were left for another rule of the window (review
    /// R52.10): they stay in its list until applied or deleted.
    pub kept: Vec<Draft>,
}

/// The colours of the mocks (R48, "Farben in den Mocks"), for a dark and a light theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colours {
    /// A parameter used as a variable: blue-green.
    pub param: Color32,
    /// The words of a rule ("when", "otherwise", "and"): orange.
    pub when: Color32,
    /// The rule in effect for the preview: green.
    pub on_bg: Color32,
    pub on_fg: Color32,
    /// An explanation, a warning, an error.
    pub info_bg: Color32,
    pub info_line: Color32,
    pub warn_bg: Color32,
    pub warn_line: Color32,
    pub error_bg: Color32,
    pub error_line: Color32,
    /// The layers of Advanced: violet.
    pub layer: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// The colours for a dark (`true`) or light theme.
pub fn colours(dark: bool) -> Colours {
    if dark {
        Colours {
            param: rgb(0x5e, 0xd3, 0xc7),
            when: rgb(0xf0, 0xa8, 0x50),
            on_bg: rgb(0x1d, 0x3d, 0x2a),
            on_fg: rgb(0x8f, 0xe3, 0xa7),
            info_bg: rgb(0x1a, 0x2a, 0x3c),
            info_line: rgb(0x3d, 0x7f, 0xc4),
            warn_bg: rgb(0x3a, 0x30, 0x1c),
            warn_line: rgb(0xc9, 0x9a, 0x3c),
            error_bg: rgb(0x3d, 0x1f, 0x22),
            error_line: rgb(0xd0, 0x50, 0x50),
            layer: rgb(0xa8, 0x6c, 0xe8),
        }
    } else {
        Colours {
            param: rgb(0x0f, 0x76, 0x6e),
            when: rgb(0xb4, 0x53, 0x09),
            on_bg: rgb(0xdc, 0xf5, 0xe3),
            on_fg: rgb(0x15, 0x80, 0x3d),
            info_bg: rgb(0xe6, 0xf1, 0xfc),
            info_line: rgb(0x3d, 0x7f, 0xc4),
            warn_bg: rgb(0xfd, 0xf3, 0xdc),
            warn_line: rgb(0xc9, 0x9a, 0x3c),
            error_bg: rgb(0xfd, 0xe4, 0xe4),
            error_line: rgb(0xc0, 0x40, 0x40),
            layer: rgb(0x8a, 0x40, 0xd0),
        }
    }
}

pub fn cs(ui: &egui::Ui) -> Colours {
    colours(ui.visuals().dark_mode)
}

/// A parameter as a variable: its name in a blue-green frame (the mocks' label).
pub fn param_chip(ui: &mut egui::Ui, name: &str) -> egui::Response {
    let c = cs(ui);
    egui::Frame::new()
        .stroke(Stroke::new(1.0, c.param))
        .corner_radius(3.0)
        .inner_margin(egui::Margin::symmetric(4, 0))
        .show(ui, |ui| ui.label(RichText::new(name).monospace().color(c.param)))
        .inner
}

/// A word of a rule ("when", "otherwise", "and", "or") in orange.
pub fn rule_word(ui: &mut egui::Ui, word: &str) -> egui::Response {
    let c = cs(ui).when;
    ui.label(RichText::new(word).color(c))
}

/// The kinds of box of the mocks: an explanation (blue), a warning (yellow), an error (red).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    Info,
    Warn,
    Error,
}

/// A box of kind `kind` round what `add` draws, over the width of the pane.
pub fn note<R>(ui: &mut egui::Ui, kind: Note, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let c = cs(ui);
    let (bg, line) = match kind {
        Note::Info => (c.info_bg, c.info_line),
        Note::Warn => (c.warn_bg, c.warn_line),
        Note::Error => (c.error_bg, c.error_line),
    };
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, line))
        .corner_radius(3.0)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A text in a box of kind `kind`.
pub fn note_text(ui: &mut egui::Ui, kind: Note, text: &str) {
    note(ui, kind, |ui| {
        ui.add(egui::Label::new(text).wrap());
    });
}

// ---------------------------------------------------------------- variables

/// The kind of a parameter as a variable.
#[derive(Clone, Debug, PartialEq)]
pub enum VarKind {
    /// One of the values; `at_most`: none may be chosen too.
    Choice { at_most: bool },
    /// Yes or no.
    Flag,
    /// A number from–to.
    Number { min: u32, max: u32 },
}

/// A parameter of a family as the rules read it (Mock R48-1).
#[derive(Clone, Debug, PartialEq)]
pub struct Var {
    /// Its key among the parameters of the family.
    pub key: String,
    /// The name the conditions use (stored).
    pub name: String,
    /// The name shown (translated where built in).
    pub shown: String,
    /// A name it had before, still read (decision A-R52: the number was written with the
    /// name of the parameter, `{Anzahl der Steckdosen}`; now always `count`).
    pub before: Vec<String>,
    pub kind: VarKind,
    /// The names of its values (of a choice).
    pub values: Vec<String>,
    /// The keys of its values, in the order of `values`.
    pub keys: Vec<String>,
    /// Its default (a value name, a number, yes or no; empty: none).
    pub default: String,
}

/// The parameters of family `key` as variables (the product series left out).
pub fn variables(prj: &Project, key: &str) -> Vec<Var> {
    families::params::of_family(prj, key)
        .settable()
        .cloned()
        .map(|p| {
            use families::params::Kind;
            let (kind, values, keys) = match &p.kind {
                Kind::Choice { exactly_one } => (VarKind::Choice { at_most: !exactly_one }, p.values.iter().map(|v| v.name.clone()).collect(), p.values.iter().map(|v| v.key.clone()).collect()),
                Kind::YesNo => (VarKind::Flag, Vec::new(), vec![p.key.clone()]),
                Kind::Count { min, max } => (VarKind::Number { min: *min, max: *max }, Vec::new(), Vec::new()),
                Kind::Number => (VarKind::Number { min: 0, max: 0 }, Vec::new(), Vec::new()),
            };
            let default = match &p.kind {
                Kind::Choice { .. } => p.values.iter().find(|v| v.key == p.default && !v.key.is_empty()).map(|v| v.name.clone()).unwrap_or_default(),
                Kind::YesNo => if p.default == families::params::YES { tr("Yes").to_string() } else { tr("No").to_string() },
                _ => p.default.clone(),
            };
            // Decision A-R52: the number is `count` in every expression and language.
            if p.key == families::COUNT_PARAMETER {
                return Var { key: p.key.clone(), shown: "count".into(), name: "count".into(), before: vec![p.name.clone(), families::translated(&p.name)], kind, values, keys, default };
            }
            Var { key: p.key.clone(), shown: families::translated(&p.name), name: p.name, before: Vec::new(), kind, values, keys, default }
        })
        .collect()
}

/// The variables of the conditions of family `key`: its parameters, and the keys its rules
/// read that a family building on it has (B23: `ip55 != 0` taken over from the base socket),
/// as yes / no by the name of that value, in the language shown.
pub fn condition_vars(prj: &Project, key: &str) -> Vec<Var> {
    use families::params::{Kind, Role, YES};
    let mut vars = variables(prj, key);
    // R53.1, B4.6: a constant is a fixed parameter; the conditions read it by its key, the
    // building blocks offer it like any other parameter (`!(pin)`: the earth pin not there).
    for p in families::params::of_family(prj, key).list.iter().filter(|p| p.role == Role::Fixed) {
        let (kind, keys, default) = match p.kind {
            Kind::YesNo => (VarKind::Flag, vec![p.key.clone()], if p.default == YES { tr("Yes").to_string() } else { tr("No").to_string() }),
            _ => (VarKind::Number { min: 0, max: 0 }, Vec::new(), p.default.clone()),
        };
        vars.push(Var { key: p.key.clone(), shown: families::constant_title(&p.key), name: p.key.clone(), before: Vec::new(), kind, values: Vec::new(), keys, default });
    }
    for (k, name) in fr::foreign_names(prj, key) {
        if vars.iter().any(|v| v.key == k) {
            continue;
        }
        vars.push(Var { key: k.clone(), shown: families::translated(&name), name: k, before: Vec::new(), kind: VarKind::Flag, values: Vec::new(), keys: Vec::new(), default: String::new() });
    }
    vars
}

/// What an expression `a op b` that compares a key with 0 tests, the way a key of an older
/// condition is written (B23: `ip55 != 0` is "IP55 chosen", `ip55 == 0` not): the name of the
/// parameter, the comparison and the value in words.
fn key_test(vars: &[Var], a: &Expr, op: Cmp, b: &Expr) -> Option<(String, &'static str, String)> {
    let (Expr::Name(n), Expr::Num(z)) = (a, b) else { return None };
    let yes = match op {
        Cmp::Ne if *z == 0.0 => true,
        Cmp::Eq if *z == 0.0 => false,
        _ => return None,
    };
    if let Some(v) = var_of(vars, n).filter(|v| v.kind == VarKind::Flag) {
        return Some((v.shown.clone(), "=", if yes { tr("Yes") } else { tr("No") }.to_string()));
    }
    let (v, x) = value_of(vars, n)?;
    Some((v.shown.clone(), if yes { "=" } else { "!=" }, families::translated(&x)))
}

/// The variable that name `n` of an expression is (its name, the number by one of the
/// words of the number), if any.
pub fn var_of<'a>(vars: &'a [Var], n: &str) -> Option<&'a Var> {
    let low = n.trim().to_lowercase();
    vars.iter().find(|v| v.name.to_lowercase() == low || v.shown.to_lowercase() == low || v.before.iter().any(|b| b.to_lowercase() == low) || (v.kind == VarKind::Flag && v.key.to_lowercase() == low)).or_else(|| {
        expr::COUNT_WORDS.contains(&low.as_str()).then(|| vars.iter().find(|v| matches!(v.kind, VarKind::Number { .. }))).flatten()
    })
}

/// The variable whose value name `n` is (`IP55` alone), with the value.
fn value_of<'a>(vars: &'a [Var], n: &str) -> Option<(&'a Var, String)> {
    let low = n.trim().to_lowercase();
    // By its name or by its key (a condition written with keys).
    vars.iter().find_map(|v| v.values.iter().zip(v.keys.iter().chain(std::iter::repeat(&String::new()))).find(|(x, k)| x.to_lowercase() == low || k.to_lowercase() == low).map(|(x, _)| (v, x.clone())))
}

/// How many rules of family `key` read variable `v` (the column "in" of Mock R48-1).
pub fn used_in(prj: &Project, key: &str, v: &Var) -> usize {
    let vars = std::slice::from_ref(v);
    let mut n = 0;
    for (t, _) in fr::targets(prj, key) {
        for r in fr::of(prj, key, &t) {
            let reads = |src: &str| expr::parse(src).is_ok_and(|e| e.names().iter().any(|x| var_of(vars, x).is_some() || value_of(vars, x).is_some()));
            if reads(&r.when) || (r.field != pr::TEXT && r.field != pr::LABEL && r.field != pr::COLOR && reads(&r.value)) {
                n += 1;
            }
        }
    }
    n
}

// ---------------------------------------------------------------- conditions as labels

/// A word of the logic in the editor's language.
/// And, or, not as written in a condition (`&&`, `||`, `!`, review R50.5).
fn word(k: usize) -> &'static str {
    let w = fr::logic_words();
    [w.0, w.1, w.2][k]
}

/// And, or, not as words of the language shown (the building blocks, the sentence).
fn said(k: usize) -> &'static str {
    let w = fr::logic_names();
    [w.0, w.1, w.2][k]
}

/// Condition `when` of family variables `vars` as the mocks show it: the parameters as
/// labels, the comparison, the values in bold, "and" / "or" in orange; "always" when empty.
pub fn condition(ui: &mut egui::Ui, vars: &[Var], when: &str) {
    if when.trim().is_empty() {
        ui.label(RichText::new(tr("always")).weak());
        return;
    }
    match expr::parse(when) {
        Ok(e) => show_expr(ui, vars, &e, 0),
        Err(_) => {
            let c = cs(ui).error_line;
            ui.label(RichText::new(when).monospace().color(c));
        }
    }
}

fn op_text(op: Cmp) -> &'static str {
    match op {
        Cmp::Eq => "==",
        Cmp::Ne => "!=",
        Cmp::Lt => "<",
        Cmp::Le => "<=",
        Cmp::Gt => ">",
        Cmp::Ge => ">=",
    }
}

fn plain_value(e: &Expr) -> Option<String> {
    match e {
        Expr::Name(n) | Expr::Text(n) => Some(n.clone()),
        Expr::Num(x) => Some(expr::Val::Num(*x).text()),
        Expr::Neg(x) => match &**x {
            Expr::Num(v) => Some(expr::Val::Num(-v).text()),
            _ => None,
        },
        _ => None,
    }
}

fn bold(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).strong());
}

/// `level`: 0 at the top, 1 inside "and", 2 inside "or" (brackets where needed).
fn show_expr(ui: &mut egui::Ui, vars: &[Var], e: &Expr, level: u8) {
    ui.spacing_mut().item_spacing.x = 4.0;
    match e {
        Expr::And(a, b) => {
            let wrap = level == 2;
            if wrap {
                ui.label("(");
            }
            show_expr(ui, vars, a, 1);
            rule_word(ui, word(0));
            show_expr(ui, vars, b, 1);
            if wrap {
                ui.label(")");
            }
        }
        Expr::Or(a, b) => {
            let wrap = level == 1;
            if wrap {
                ui.label("(");
            }
            show_expr(ui, vars, a, 2);
            rule_word(ui, word(1));
            show_expr(ui, vars, b, 2);
            if wrap {
                ui.label(")");
            }
        }
        Expr::Name(n) => match (var_of(vars, n), value_of(vars, n)) {
            (Some(v), _) => {
                param_chip(ui, &v.shown);
                match v.kind {
                    VarKind::Flag => {
                        ui.label("=");
                        bold(ui, tr("Yes"));
                    }
                    VarKind::Choice { .. } => {
                        ui.label(tr("is set"));
                    }
                    VarKind::Number { .. } => {}
                }
            }
            (None, Some((v, x))) => {
                param_chip(ui, &v.shown);
                ui.label("=");
                bold(ui, &x);
            }
            _ => {
                ui.label(RichText::new(n).monospace());
            }
        },
        Expr::Not(x) => match &**x {
            Expr::Name(n) if var_of(vars, n).is_some() => {
                let v = var_of(vars, n).cloned().unwrap_or_else(|| vars[0].clone());
                param_chip(ui, &v.shown);
                if v.kind == VarKind::Flag {
                    ui.label("=");
                    bold(ui, tr("No"));
                } else {
                    ui.label(tr("is not set"));
                }
            }
            Expr::Name(n) if value_of(vars, n).is_some() => {
                let (v, x) = value_of(vars, n).unwrap_or_else(|| (&vars[0], String::new()));
                param_chip(ui, &v.shown);
                ui.label("!=");
                bold(ui, &x);
            }
            Expr::In(a, list) => in_list(ui, vars, a, list, true),
            Expr::Cmp(a, Cmp::Eq, b) => cmp(ui, vars, a, Cmp::Ne, b),
            other => {
                rule_word(ui, word(2));
                ui.label("(");
                show_expr(ui, vars, other, 0);
                ui.label(")");
            }
        },
        Expr::Cmp(a, op, b) => cmp(ui, vars, a, *op, b),
        Expr::In(a, list) => in_list(ui, vars, a, list, false),
        Expr::Num(_) | Expr::Text(_) | Expr::Neg(_) => {
            bold(ui, &plain_value(e).unwrap_or_default());
        }
        Expr::Op(a, op, b) => {
            show_expr(ui, vars, a, 1);
            ui.label(match op {
                '*' => "*",
                '/' => "/",
                '-' => "-",
                _ => "+",
            });
            show_expr(ui, vars, b, 1);
        }
    }
}

fn side(ui: &mut egui::Ui, vars: &[Var], e: &Expr) {
    match e {
        Expr::Name(n) if var_of(vars, n).is_some() => {
            let shown = var_of(vars, n).map(|v| v.shown.clone()).unwrap_or_default();
            param_chip(ui, &shown);
        }
        other => match plain_value(other) {
            Some(t) => bold(ui, &t),
            None => show_expr(ui, vars, other, 1),
        },
    }
}

fn cmp(ui: &mut egui::Ui, vars: &[Var], a: &Expr, op: Cmp, b: &Expr) {
    if let Some((name, op, value)) = key_test(vars, a, op, b) {
        param_chip(ui, &name);
        ui.label(op);
        bold(ui, &value);
        return;
    }
    side(ui, vars, a);
    ui.label(op_text(op));
    side(ui, vars, b);
}

fn in_list(ui: &mut egui::Ui, vars: &[Var], a: &Expr, list: &[Expr], not: bool) {
    side(ui, vars, a);
    ui.label(if not { tr("is none of") } else { tr("is one of") });
    let names: Vec<String> = list.iter().map(|x| plain_value(x).unwrap_or_default()).collect();
    bold(ui, &names.join(", "));
}

/// Condition `when` as one sentence in words (the reading aid of Mock R48-3).
pub fn condition_words(vars: &[Var], when: &str) -> String {
    if when.trim().is_empty() {
        return tr("always").to_string();
    }
    let Ok(e) = expr::parse(when) else { return when.to_string() };
    words_of(vars, &e, 0)
}

fn words_of(vars: &[Var], e: &Expr, level: u8) -> String {
    let side = |x: &Expr| match x {
        Expr::Name(n) if var_of(vars, n).is_some() => var_of(vars, n).map(|v| v.shown.clone()).unwrap_or_default(),
        other => plain_value(other).unwrap_or_else(|| words_of(vars, other, 1)),
    };
    match e {
        Expr::And(a, b) => {
            let s = format!("{} {} {}", words_of(vars, a, 1), said(0), words_of(vars, b, 1));
            if level == 2 { format!("({s})") } else { s }
        }
        Expr::Or(a, b) => {
            let s = format!("{} {} {}", words_of(vars, a, 2), said(1), words_of(vars, b, 2));
            if level == 1 { format!("({s})") } else { s }
        }
        Expr::Name(n) => match (var_of(vars, n), value_of(vars, n)) {
            (Some(v), _) if v.kind == VarKind::Flag => format!("{} = {}", v.shown, tr("Yes")),
            (Some(v), _) => format!("{} {}", v.shown, tr("is set")),
            (None, Some((v, x))) => format!("{} = {x}", v.shown),
            _ => n.clone(),
        },
        Expr::Not(x) => match &**x {
            Expr::Name(n) if var_of(vars, n).is_some_and(|v| v.kind == VarKind::Flag) => format!("{} = {}", side(x), tr("No")),
            Expr::Name(n) if var_of(vars, n).is_some() => format!("{} {}", side(x), tr("is not set")),
            Expr::In(a, list) => format!("{} {} {}", side(a), tr("is none of"), list.iter().map(|y| plain_value(y).unwrap_or_default()).collect::<Vec<_>>().join(", ")),
            other => format!("{} ({})", said(2), words_of(vars, other, 0)),
        },
        Expr::Cmp(a, op, b) => match key_test(vars, a, *op, b) {
            Some((name, op, value)) => format!("{name} {op} {value}"),
            None => format!("{} {} {}", side(a), if *op == Cmp::Eq { "=" } else { op_text(*op) }, side(b)),
        },
        Expr::In(a, list) => format!("{} {} {}", side(a), tr("is one of"), list.iter().map(|y| plain_value(y).unwrap_or_default()).collect::<Vec<_>>().join(", ")),
        Expr::Op(a, op, b) => format!("{} {op} {}", side(a), side(b)),
        other => plain_value(other).unwrap_or_default(),
    }
}

// ---------------------------------------------------------------- settings and values

/// How the value of a setting is edited (the value field of Mock R48-3, "je nach Art").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Yes / no (visible).
    Flag,
    /// A colour picked.
    Colour,
    /// Three numbers, each part may be left out (size, place).
    Triple([&'static str; 3]),
    /// Two numbers (moved by, in a drawing).
    Pair,
    /// A number or an expression with the variables (how many times, moved out by).
    Formula,
    /// A text, `{…}` filled in (label, text).
    Text,
    /// One of a few values, each with its title (join, axis, how it repeats).
    Choice(&'static [(&'static str, &'static str)]),
}

/// The ways a body is joined (review R50.7).
pub const JOINS: [(&str, &str); 3] = [("union", tr_const!("Add")), ("difference", tr_const!("Cut away")), ("intersection", tr_const!("Keep common part"))];
/// What a cut cuts (review R52.6), as Expert names it.
pub const CUTS: [(&str, &str); 4] = [("all", tr_const!("all bodies")), ("group", tr_const!("only bodies of the same group")), ("chosen", tr_const!("only chosen bodies")), ("condition", tr_const!("bodies with the same condition"))];
/// The axes of a cylinder.
pub const AXES: [(&str, &str); 3] = [("0", "x"), ("1", "y"), ("2", "z")];
/// The directions of a connection.
pub const DIRECTIONS: [(&str, &str); 4] = [("", tr_const!("free")), ("in", tr_const!("Input")), ("out", tr_const!("Output")), ("through", tr_const!("Through"))];
/// The ways a body follows the number.
pub const MODES: [(&str, &str); 4] = [("once", tr_const!("Once")), ("per_piece", tr_const!("Per piece")), ("grows", tr_const!("Grows with")), ("after", tr_const!("After the pieces"))];

/// A setting a rule can be put on, with its title and how its value is edited.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub field: &'static str,
    pub title: String,
    pub kind: Kind,
}

/// The settings with rules of target `t` in the order of the properties.
pub fn settings_of(t: &Target, repeated: bool) -> Vec<Setting> {
    // The title of the description where it has the setting, so that every level names it
    // the same (B10); its own title where the description has none.
    let s = |field, title: &'static str, kind| Setting { field, title: tr(described(t, field).map_or(title, |p| p.title)).to_string(), kind };
    match t {
        Target::Body(_) => {
            // Review R50.7: every setting of the body a line of its own, each with "when".
            let _ = repeated;
            vec![
                s(pr::VISIBLE, tr_const!("Visible"), Kind::Flag),
                s(pr::JOIN, tr_const!("Join"), Kind::Choice(&JOINS)),
                s(pr::CUTS, tr_const!("Cuts"), Kind::Choice(&CUTS)),
                s(pr::UNCUT, tr_const!("not cut away"), Kind::Flag),
                s(pr::COLOR, tr_const!("Colour"), Kind::Colour),
                s(pr::SIZE, tr_const!("Size (mm)"), Kind::Triple(["x", "y", "z"])),
                s(pr::AXIS, tr_const!("Axis"), Kind::Choice(&AXES)),
                s(pr::AT, tr_const!("Place (mm)"), Kind::Triple(["x", "y", "z"])),
                s(pr::RAISE, tr_const!("Moved out by"), Kind::Formula),
                s(pr::MODE, tr_const!("Repeat"), Kind::Choice(&MODES)),
                s(pr::REPEAT, tr_const!("How many times"), Kind::Formula),
                s(pr::STEP, tr_const!("Step (mm)"), Kind::Triple(["x", "y", "z"])),
            ]
        }
        // Reviews R50.14, R50.15: every setting of a connection with "when", per piece and
        // its label with {n} too.
        Target::Connection(_) => vec![
            s(pr::VISIBLE, tr_const!("Visible"), Kind::Flag),
            s(pr::LABEL, tr_const!("Label"), Kind::Text),
            s(pr::AT, tr_const!("Place (mm)"), Kind::Triple(["x", "y", "z"])),
            s(pr::MODE, tr_const!("Repeat"), Kind::Choice(&MODES)),
            s(pr::REPEAT, tr_const!("How many times"), Kind::Formula),
            s(pr::STEP, tr_const!("Step (mm)"), Kind::Triple(["x", "y", "z"])),
            s(pr::POTENTIAL, tr_const!("Potential"), Kind::Choice(openecraft_core::families::schema::POTENTIALS)),
            s(pr::DIRECTION, tr_const!("Direction"), Kind::Choice(&DIRECTIONS)),
            s(pr::VOLTAGE, tr_const!("Voltage (V)"), Kind::Formula),
            s(pr::SECTION, tr_const!("Cross-section (mm²)"), Kind::Formula),
            s(pr::TERMINALS, tr_const!("Conductors per terminal"), Kind::Formula),
        ],
        Target::Group(_) => vec![s(pr::VISIBLE, tr_const!("Visible"), Kind::Flag)],
        // Review R50.13: the zero point by rules.
        Target::Zero => vec![s(pr::AT, tr_const!("Place (mm)"), Kind::Triple(["x", "y", "z"]))],
        // B1.13: the line stub of the plan symbol, seen and where it is.
        Target::LineStub(_) => vec![s(pr::VISIBLE, tr_const!("Visible"), Kind::Flag), s(pr::AT, tr_const!("Place (mm)"), Kind::Pair)],
        Target::Element(..) => vec![s(pr::VISIBLE, tr_const!("Visible"), Kind::Flag), s(pr::TEXT, tr_const!("Text"), Kind::Text), s(pr::SHIFT, tr_const!("Moved by (mm)"), Kind::Pair), s(pr::SIZE, tr_const!("Size (factor)"), Kind::Pair), s(pr::COLOR, tr_const!("Colour"), Kind::Colour)],
    }
}

/// The property of the description that setting `field` of `t` is; none where Expert has a
/// setting of its own meaning (the size of an element of a drawing is a factor).
pub fn described(t: &Target, field: &str) -> Option<openecraft_core::families::schema::Prop> {
    use openecraft_core::families::schema::{ElementKind, Schema};
    if matches!((t.kind(), field), (ElementKind::Drawn, pr::SIZE)) {
        return None;
    }
    Schema::builtin().prop(t.kind(), field).copied()
}

/// Colour `c` as it is written and shown (review R51.1, R51.10: `#rrggbb`, no names).
pub fn colour_name(c: [u8; 3]) -> String {
    pr::color_text(c)
}

/// Value `value` of a rule on a setting of kind `kind` as a short text ("#787879",
/// "T 8", "y −11", "Yes").
pub fn value_text(kind: Kind, value: &str) -> String {
    match kind {
        Kind::Flag => if expr::holds(value, &Values::new()) { tr("Yes").to_string() } else { tr("No").to_string() },
        Kind::Colour => pr::color(value).map(colour_name).unwrap_or_else(|| value.to_string()),
        Kind::Triple(_) | Kind::Pair => {
            let (n, names) = match kind {
                Kind::Triple(x) => (3, x),
                _ => (2, ["x", "y", ""]),
            };
            let r = Rule::new("", "", value);
            let parts: Vec<String> = (0..n).filter_map(|k| r.part(k).map(|p| format!("{} {}", names[k], number_text(p)))).collect();
            parts.join(" ")
        }
        Kind::Formula => value.to_string(),
        Kind::Text => format!("„{value}“"),
        Kind::Choice(list) => list.iter().find(|(k, _)| *k == value.trim()).map_or_else(|| value.to_string(), |(_, t)| tr(t).to_string()),
    }
}

/// A part of a value as the language writes it: a number with its decimal separator, a minus
/// sign as such; a name or a formula as written.
pub fn number_text(p: &str) -> String {
    let p = p.trim();
    let shown = match p.parse::<f64>() {
        Ok(v) => openecraft_ui::fields::format_number(v, 2),
        Err(_) => p.to_string(),
    };
    shown.replace('-', "−")
}

/// The value of a new rule on a setting of kind `kind` with the base value `base`.
pub fn first_value(kind: Kind, base: &str) -> String {
    match kind {
        Kind::Flag => if expr::holds(base, &Values::new()) { "nein".into() } else { "ja".into() },
        Kind::Triple(_) => ";;".into(),
        Kind::Pair => ";".into(),
        _ => base.to_string(),
    }
}

/// The base value of setting `field` of target `t` of family `key` (what holds where no
/// rule holds, "otherwise"), written as a rule's value.
pub fn base_value(prj: &Project, key: &str, t: &Target, field: &str, prim: Option<&Prim>) -> String {
    let rules = fr::of(prj, key, t);
    if field == pr::VISIBLE {
        return rules.iter().find(|r| r.field == pr::VISIBLE && r.when.trim().is_empty()).map_or_else(|| "ja".to_string(), |r| r.value.clone());
    }
    let zero = families::zero_of(prj, key);
    let triple = |v: [f32; 3]| format!("{}; {}; {}", fmt(v[0]), fmt(v[1]), fmt(v[2]));
    match t {
        Target::Body(i) => {
            let Some(b) = families::bodies_of(prj, key).get(*i).cloned() else { return String::new() };
            match field {
                pr::COLOR => pr::color_text(b.color),
                pr::SIZE => triple(b.size()),
                pr::AT => triple(std::array::from_fn(|k| b.at[k] - zero[k])),
                pr::RAISE => b.raise.clone(),
                pr::REPEAT => [&b.repeat, &b.grow, &b.shift].into_iter().find(|f| !f.trim().is_empty()).cloned().unwrap_or_default(),
                pr::JOIN => JOINS[match b.join { Join::Union => 0, Join::Difference => 1, Join::Intersection => 2 }].0.to_string(),
                pr::AXIS => match b.shape { openecraft_parts::bodies::Shape::Cylinder { axis, .. } => format!("{}", axis.min(2)), _ => String::new() },
                pr::MODE => b.repeat_spec().0.key().to_string(),
                pr::STEP => (0..3).map(|k| if b.steps[k].trim().is_empty() { fmt(b.step[k]) } else { b.steps[k].trim().to_string() }).collect::<Vec<_>>().join("; "),
                pr::CUTS => b.cuts.unwrap_or_default().key().to_string(),
                pr::UNCUT => if b.uncut { "ja" } else { "nein" }.to_string(),
                _ => String::new(),
            }
        }
        Target::Connection(i) => match field {
            pr::LABEL => families::connections_of(prj, key).get(*i).map(|c| c.name.clone()).unwrap_or_default(),
            // B6: as at the other levels, from the values of the description.
            pr::MODE | pr::REPEAT | pr::STEP => families::values::base(prj, key, t, field).unwrap_or_default(),
            pr::POTENTIAL => families::connections_of(prj, key).get(*i).map(|c| c.potential.clone()).unwrap_or_default(),
            pr::DIRECTION => families::connections_of(prj, key).get(*i).map(|c| c.direction.clone()).unwrap_or_default(),
            pr::VOLTAGE => families::connections_of(prj, key).get(*i).and_then(|c| c.voltage).map(fmt).unwrap_or_default(),
            pr::SECTION => families::connections_of(prj, key).get(*i).and_then(|c| c.section).map(fmt).unwrap_or_default(),
            pr::TERMINALS => families::connections_of(prj, key).get(*i).and_then(|c| c.terminals).map(|n| n.to_string()).unwrap_or_default(),
            pr::AT => families::connection_point_with(prj, key, *i, &[]).map(|q| triple(std::array::from_fn(|k| q[k] - zero[k]))).unwrap_or_default(),
            _ => String::new(),
        },
        Target::Element(..) => match (field, prim) {
            (pr::TEXT, Some(Prim::Text { text, .. })) => text.clone(),
            (pr::SHIFT, _) => "0; 0".into(),
            (pr::SIZE, _) => "1; 1".into(),
            (pr::COLOR, Some(Prim::Path { color, .. } | Prim::Circle { color, .. } | Prim::Text { color, .. })) => pr::color_text(color.unwrap_or([20, 20, 20])),
            _ => String::new(),
        },
        Target::Group(_) => String::new(),
        Target::Zero => match field {
            pr::AT => triple(zero),
            _ => String::new(),
        },
        Target::LineStub(_) => families::values::base(prj, key, t, field).unwrap_or_default(),
    }
}

fn fmt(v: f32) -> String {
    let r = (v * 100.0).round() / 100.0;
    if r == r.trunc() { format!("{}", r as i64) } else { format!("{r}") }
}

/// The rules of `rules` on `field` with their place among all of them.
fn on_field<'a>(rules: &'a [Rule], field: &str) -> Vec<(usize, &'a Rule)> {
    rules.iter().enumerate().filter(|(_, r)| r.field == field && !(field == pr::VISIBLE && r.when.trim().is_empty())).collect()
}

/// Of the rules on `field` the place (among all) of the one in effect for `values`.
pub fn effect(rules: &[Rule], field: &str, values: &Values, domain: &Values) -> Option<usize> {
    let mine = on_field(rules, field);
    let whens: Vec<&str> = mine.iter().map(|(_, r)| r.when.as_str()).collect();
    pr::winner(&whens, values, domain).map(|w| mine[w.index].0)
}

/// `rules` with the base value of visible set to `value` (a rule without condition, none
/// for yes).
pub fn with_visible_base(rules: &[Rule], value: &str) -> Vec<Rule> {
    let mut out: Vec<Rule> = rules.iter().filter(|r| !(r.field == pr::VISIBLE && r.when.trim().is_empty())).cloned().collect();
    if !expr::holds(value, &Values::new()) {
        out.insert(0, Rule::new(pr::VISIBLE, "", "nein"));
    }
    out
}

/// `rules` with the one rule on visible turned the other way round (Mock R48-4,
/// "umdrehen"): the base value becomes the value of the rule, the rule says the other value
/// when its condition does not hold. `None` where there is not exactly one such rule.
pub fn turned(rules: &[Rule]) -> Option<Vec<Rule>> {
    let mine = on_field(rules, pr::VISIBLE);
    let [(i, r)] = mine.as_slice() else { return None };
    let base = rules.iter().find(|x| x.field == pr::VISIBLE && x.when.trim().is_empty()).map_or("ja", |x| x.value.as_str());
    let negated = match expr::parse(&r.when) {
        Ok(Expr::Not(inner)) => written(&inner),
        _ => format!("{} ({})", word(2), r.when),
    };
    let mut out = rules.to_vec();
    out[*i] = Rule::new(pr::VISIBLE, &negated, base);
    Some(with_visible_base(&out, &r.value))
}

/// Expression `e` written again as text (the words of the editor's language).
pub fn written(e: &Expr) -> String {
    let w = |x: &Expr, top: bool| {
        let s = written(x);
        if !top && matches!(x, Expr::And(..) | Expr::Or(..)) { format!("({s})") } else { s }
    };
    match e {
        Expr::Num(n) => expr::Val::Num(*n).text(),
        Expr::Text(t) => format!("\"{t}\""),
        Expr::Name(n) => fr::written_name(n),
        Expr::Not(x) => format!("{} {}", word(2), w(x, false)),
        Expr::Neg(x) => format!("-{}", w(x, false)),
        Expr::And(a, b) => format!("{} {} {}", w(a, matches!(**a, Expr::And(..))), word(0), w(b, matches!(**b, Expr::And(..)))),
        Expr::Or(a, b) => format!("{} {} {}", w(a, matches!(**a, Expr::Or(..))), word(1), w(b, matches!(**b, Expr::Or(..)))),
        Expr::Cmp(a, op, b) => format!("{} {} {}", w(a, false), op_text(*op), w(b, false)),
        Expr::In(a, list) => format!("{} in ({})", w(a, false), list.iter().map(written).collect::<Vec<_>>().join(", ")),
        Expr::Op(a, op, b) => format!("{} {op} {}", w(a, false), w(b, false)),
    }
}

// ---------------------------------------------------------------- the properties

/// The key under which the rules of setting `field` of `t` are kept open.
fn open_key(t: &Target, field: &str) -> String {
    format!("{t:?}/{field}")
}

/// The properties of target `t` of family `key` at the level Expert (Mock R48-2, R48-4,
/// R48-6): its heading, a warning where the preview hides it, then each setting with its
/// base value, "now …" where a rule sets another, and "when n" opening its rules; at the
/// bottom the explanation. `prim`: the element of a drawing (its text is its base value).
/// `above`: the settings the window already shows above these rows (the label and position a
/// connection point has in its drawing), drawn once only.
#[allow(clippy::too_many_arguments)]
pub fn properties(ui: &mut egui::Ui, prj: &Project, key: &str, t: &Target, (heading, what): (&str, &str), values: &Values, prim: Option<&Prim>, above: &[&str], st: &mut ExpertState, edits: &mut Vec<Edit>) {
    let c = cs(ui);
    let vars = condition_vars(prj, key);
    let domain = fr::domain(prj, key);
    let rules = fr::of(prj, key, t);
    let body = match t {
        Target::Body(i) => families::bodies_of(prj, key).get(*i).cloned(),
        _ => None,
    };
    // Review R52.5: an element of a drawing goes on in the list of its settings, without a
    // heading of its own.
    if !heading.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(heading).strong());
            ui.label(RichText::new(what).weak());
        });
    }
    // Mock R48-4: which rule hides it in the preview.
    let visible_base = base_value(prj, key, t, pr::VISIBLE, None);
    let hiding = effect(&rules, pr::VISIBLE, values, &domain);
    let shown = hiding.map_or_else(|| expr::holds(&visible_base, values), |i| expr::holds(&rules[i].value, values));
    if !shown {
        let why = match hiding {
            Some(i) => {
                let n = on_field(&rules, pr::VISIBLE).iter().position(|(j, _)| *j == i).map_or(1, |p| p + 1);
                tr_fmt!("Not seen in this preview: rule {} ({})", n, condition_words(&vars, &rules[i].when))
            }
            None => tr("Not seen in this preview: its base value is No").to_string(),
        };
        note_text(ui, Note::Warn, &why);
    }
    let text_now = match prim {
        Some(Prim::Text { text, .. }) => Some(text.clone()),
        _ => None,
    };
    let repeated = body.as_ref().is_some_and(|b| bodies::repeat_of(b) == bodies::Repeat::PerCount);
    // B1, B10: the settings the description has, drawn from it as at the other levels, with
    // "when" at the right; what it lacks (what a cut cuts, moved out by) below them.
    let described_rows = t.kind() == openecraft_core::families::schema::ElementKind::Body;
    if described_rows {
        body_rows(ui, prj, key, t, values, st, edits);
    }
    // What the head above shows is not shown again, but its rules stay at hand (P6): a
    // button "when" per field of the head, in one line.
    let heads: Vec<_> = settings_of(t, repeated).into_iter().filter(|s| above.contains(&s.field)).collect();
    if !heads.is_empty() {
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr("Rules of the fields above:")).weak());
            for s in heads {
                let n = on_field(&rules, s.field).len();
                let editing = st.draft.as_ref().is_some_and(|d| d.target == *t && d.field == s.field);
                if when_button(ui, &c, (&s.title, n), editing).clicked() {
                    let base = base_value(prj, key, t, s.field, prim);
                    st.draft = Some(Draft::of_field(prj, key, t, s.field, &base));
                }
            }
        });
    }
    for s in settings_of(t, repeated) {
        if above.contains(&s.field) || (s.field == pr::TEXT && text_now.is_none()) || (described_rows && described(t, s.field).is_some()) {
            continue;
        }
        if s.field == pr::AXIS && base_value(prj, key, t, pr::AXIS, None).is_empty() {
            continue;
        }
        // Review R52.6 until B7.3 (R53.13): "Cuts" on a body that cuts, "not cut away" on one
        // that is added, only where older data set them (the order alone decides what is cut).
        let join = body.as_ref().map(|b| b.join);
        let old_cut = body.as_ref().is_some_and(|b| b.cuts.is_some() || !b.cut_list.is_empty() || b.rules.iter().any(|r| r.field == pr::CUTS));
        let old_uncut = body.as_ref().is_some_and(|b| b.uncut || b.rules.iter().any(|r| r.field == pr::UNCUT));
        if (s.field == pr::CUTS && (join != Some(Join::Difference) || !old_cut)) || (s.field == pr::UNCUT && (join != Some(Join::Union) || !old_uncut)) {
            continue;
        }
        // An element without a colour of its own (a line) has no line Colour.
        if let (Target::Element(..), pr::COLOR) = (t, s.field) {
            if base_value(prj, key, t, pr::COLOR, prim).is_empty() {
                continue;
            }
        }
        let base = match (s.field, &text_now) {
            (pr::TEXT, Some(x)) => x.clone(),
            _ => base_value(prj, key, t, s.field, prim),
        };
        let mine = on_field(&rules, s.field);
        let won = effect(&rules, s.field, values, &domain);
        let editing = st.draft.as_ref().is_some_and(|d| d.target == *t && d.field == s.field);
        ui.add_space(2.0);
        // Review R50.5: a line per setting – its title, the base value with its editor, what
        // a rule makes of it now, "when n" at the right opening the window of its rules –
        // and under it one short line of its rules, cut where the pane is narrow.
        // A row of the field set (B9, B10): the title in the column of the labels as at the
        // other levels, the field, "now", and "when n" at the right.
        let tip = described(t, s.field).map_or("", |p| tr(p.tip));
        // The room a row needs is that of what it shows: a value shown as a chip (the element
        // of a drawing is changed above) is narrower than its field.
        let chip = s.field == pr::TEXT || matches!(t, Target::Element(..));
        let need = if chip { openecraft_ui::fields::FIELD_MIN_WIDTH } else { field_width(ui, t, s.field, s.kind) };
        openecraft_ui::fields::row_marked(
            ui,
            &s.title,
            tip,
            need,
            |ui| {
                if when_button(ui, &c, ("", mine.len()), editing).clicked() {
                    st.draft = Some(Draft::of_field(prj, key, t, s.field, &base));
                }
            },
            |ui| {
                let now = won.map(|i| rules[i].value.clone()).filter(|v| *v != base);
                // The element itself is changed above, with the element (the base values of a
                // drawing are its own).
                if chip {
                    value_chip(ui, s.kind, &base);
                } else {
                    // The field takes the room of its column, leaving room for "now".
                    let room = vec2((ui.available_width() - if now.is_some() { 80.0 } else { 0.0 }).max(80.0), openecraft_ui::fields::row_height(ui));
                    if let Some(v) = ui.allocate_ui_with_layout(room, egui::Layout::left_to_right(egui::Align::Center), |ui| base_editor(ui, (t, s.field, s.kind), &base, ("base", 0))).inner {
                        set_base(prj, key, t, s.field, &v, edits);
                    }
                }
                if let Some(v) = &now {
                    ui.label(RichText::new(tr("now")).color(c.on_fg));
                    value_chip(ui, s.kind, v);
                }
            },
        );
        if let (pr::CUTS, Target::Body(i), Some(b)) = (s.field, t, &body) {
            if b.cuts == Some(openecraft_parts::bodies::Cuts::Chosen) {
                let mut b = b.clone();
                let changed = ui.horizontal(|ui| {
                    ui.add_space(100.0);
                    ui.vertical(|ui| bodies::chosen_cuts(ui, prj, key, &mut b)).inner
                }).inner;
                if changed {
                    if let Some(f) = families::get(prj, key) {
                        let mut list = families::bodies_of(prj, key).to_vec();
                        if let Some(x) = list.get_mut(*i) {
                            *x = b;
                            let mut own = families::editable(f);
                            families::put_bodies(prj, &mut own, list);
                            edits.push(Edit::Family(Box::new(own)));
                        }
                    }
                }
            }
        }
    }
    // The rule on Visible written the other way round, while its rules are edited.
    if st.draft.as_ref().is_some_and(|d| d.target == *t && d.field == pr::VISIBLE) {
        if let Some(turned) = turned(&rules) {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(30.0);
                let other = turned.iter().find(|r| r.field == pr::VISIBLE && !r.when.trim().is_empty()).cloned().unwrap_or_default();
                let base2 = turned.iter().find(|r| r.field == pr::VISIBLE && r.when.trim().is_empty()).map_or_else(|| tr("Yes").to_string(), |_| tr("No").to_string());
                ui.label(RichText::new(tr_fmt!("the same: base value {}, „when {} → {}“", base2, condition_words(&vars, &other.when), value_text(Kind::Flag, &other.value))).weak());
                if ui.link(tr("turn round")).on_hover_text(tr("The same written the other way round: the base value and the rule change places")).clicked() {
                    edits.push(Edit::Rules(t.clone(), turned.clone()));
                    st.draft = None;
                }
            });
        }
    }
}

/// The button "when n" of a setting (`title` before it where it stands without its row): it
/// opens the window of its `n` rules.
fn when_button(ui: &mut egui::Ui, c: &Colours, (title, n): (&str, usize), editing: bool) -> egui::Response {
    let when = if n == 0 { tr("when").to_string() } else { format!("{} {}", tr("when"), n) };
    let label = if title.is_empty() { when } else { format!("{title} · {when}") };
    let colour = if n == 0 { ui.visuals().weak_text_color() } else { c.when };
    let button = egui::Button::new(RichText::new(label).color(colour)).stroke(Stroke::new(1.0, colour)).fill(if editing { c.on_bg } else { Color32::TRANSPARENT });
    let tip = if n == 0 { tr("No rules yet: a click opens the window of the rules of this setting") } else { tr("The rules of this setting in their window: when a condition holds, the setting has the value of the rule") };
    ui.add(button).on_hover_text(tip)
}

/// The rows of body `i` the description has (B1, B10: as Simple and Advanced draw them, from
/// `schema` through the fields and `values`), each with rules with what a rule makes of it now
/// and "when n" at the right (review R50.7); its name, form and group without rules (A-R50.1).
fn body_rows(ui: &mut egui::Ui, prj: &Project, key: &str, t: &Target, values: &Values, st: &mut ExpertState, edits: &mut Vec<Edit>) {
    use openecraft_core::families::schema::{ElementKind, Prop, Schema, EXPERT};
    use openecraft_core::families::values as fv;
    let schema = Schema::builtin();
    let (Some(level), Some(view)) = (schema.levels.iter().find(|l| l.rank == EXPERT), schema.view("model")) else { return };
    let Some(b) = t.index().and_then(|i| families::bodies_of(prj, key).get(i).cloned()) else { return };
    let c = cs(ui);
    let rules = fr::of(prj, key, t);
    let domain = fr::domain(prj, key);
    let e = super::props_ui::Element { prj, key, target: t.clone(), kind: ElementKind::Body, values, zero: families::zero_of(prj, key), ctx: fv::Context::Always };
    let mut mark = |ui: &mut egui::Ui, p: &Prop, shown: &str| {
        let editing = st.draft.as_ref().is_some_and(|d| d.target == *t && d.field == p.key);
        let base = base_value(prj, key, t, p.key, None);
        if when_button(ui, &c, ("", on_field(&rules, p.key).len()), editing).clicked() {
            st.draft = Some(Draft::of_field(prj, key, t, p.key, &base));
        }
        let now = effect(&rules, p.key, values, &domain).map(|k| rules[k].value.clone()).filter(|v| !expr::same(v, shown) && !expr::same(v, &base));
        if let Some(v) = now {
            let kind = settings_of(t, true).into_iter().find(|s| s.field == p.key).map_or(Kind::Text, |s| s.kind);
            value_chip(ui, kind, &v);
            ui.label(RichText::new(tr("now")).color(c.on_fg));
        }
    };
    super::props_ui::element_rows_with(ui, &e, (&schema, level, view), &[fv::NAME], Some(&mut mark), edits);
    openecraft_ui::fields::row(ui, tr("Form"), "", |ui| ui.label(RichText::new(bodies::kind_text(&openecraft_parts::bodies::Body { repeat: String::new(), grow: String::new(), shift: String::new(), ..b.clone() })).weak()));
    let rest = [fv::GROUP, pr::VISIBLE, pr::JOIN, pr::UNCUT, pr::SIZE, fv::RADIUS, fv::LENGTH, fv::DEPTH, pr::AT, pr::RAISE, pr::AXIS, pr::COLOR, pr::MODE, pr::REPEAT, pr::STEP];
    super::props_ui::element_rows_with(ui, &e, (&schema, level, view), &rest, Some(&mut mark), edits);
}

/// The width the field of setting `field` of `t` of kind `kind` takes in its row.
fn field_width(ui: &egui::Ui, t: &Target, field: &str, kind: Kind) -> f32 {
    use openecraft_ui::fields;
    match kind {
        Kind::Triple(_) => fields::vector_width(ui, 3, field == pr::STEP && t.kind() == openecraft_core::families::schema::ElementKind::Body),
        Kind::Pair => fields::vector_width(ui, 2, false),
        Kind::Choice(_) => fields::CHOICE_WIDTH + 10.0,
        Kind::Colour => 100.0,
        Kind::Flag => 24.0,
        Kind::Formula | Kind::Text => fields::FIELD_MIN_WIDTH,
    }
}

/// The editor of a value of kind `kind` of setting `field` of `t` (a base value or the
/// value of a rule): the colour picker, a choice yes / no, fields per axis (empty: kept), a
/// field of a text or a formula; what it was changed to.
fn base_editor(ui: &mut egui::Ui, (t, field, kind): (&Target, &str, Kind), value: &str, salt: (&str, usize)) -> Option<String> {
    use openecraft_ui::fields;
    let id = ui.make_persistent_id(("symed_expert_value", format!("{t:?}"), field, salt));
    // The fields of the field set (B9), the same as at the other levels.
    match kind {
        Kind::Flag => {
            let mut on = expr::holds(value, &Values::new());
            fields::yes_no(ui, &mut on).then(|| if on { "ja".to_string() } else { "nein".to_string() })
        }
        Kind::Colour => {
            let mut c = pr::color(value).unwrap_or([255, 255, 255]);
            fields::colour(ui, &mut c).then(|| pr::color_text(c))
        }
        Kind::Triple(_) | Kind::Pair => {
            let (n, names): (usize, [&str; 3]) = match kind {
                Kind::Triple(x) => (3, x),
                _ => (2, ["x", "y", ""]),
            };
            let r = Rule::new("", "", value);
            let mut parts: Vec<String> = (0..n).map(|k| r.part(k).unwrap_or("").trim().to_string()).collect();
            // Review R52.3: the step of a body also with names (width, piece …), as in Advanced.
            let named = if field == pr::STEP && t.kind() == openecraft_core::families::schema::ElementKind::Body { bodies::step_names() } else { Vec::new() };
            let spec = fields::Number { decimals: 2, step: 1.0, ..Default::default() };
            fields::vector_parts(ui, id, &mut parts, &names[..n], &spec, &named).then(|| parts.join("; "))
        }
        // A plain number (or none yet) of a setting the description has as a number: its number
        // field, as at the other levels; an expression stays a text.
        Kind::Formula if value.trim().is_empty() || value.trim().parse::<f64>().is_ok() => match described(t, field).filter(|p| matches!(p.value, openecraft_core::families::schema::ValueType::Number { .. } | openecraft_core::families::schema::ValueType::Integer { .. })) {
            Some(p) => {
                let mut v = value.trim().to_string();
                super::props_ui::field(ui, &p, &[], openecraft_core::families::schema::EXPERT, &mut v).then_some(v)
            }
            None => text_field(ui, id, value, ui.available_width().max(80.0)),
        },
        Kind::Formula | Kind::Text => {
            let w = ui.available_width().max(80.0);
            text_field(ui, id, value, w)
        }
        Kind::Choice(list) => {
            let mut now = value.trim().to_string();
            let shown: Vec<(String, String)> = list.iter().map(|(k, t)| (k.to_string(), tr(t).to_string())).collect();
            fields::choice(ui, id, &mut now, &shown).then_some(now)
        }
    }
}

/// A number dragged left and right (review R50.16) or typed; an expression stays a text
/// field. What it was changed to.
fn number_field(ui: &mut egui::Ui, id: egui::Id, now: &str, width: f32) -> Option<String> {
    match now.trim().parse::<f64>() {
        Ok(mut v) => {
            let spec = openecraft_ui::fields::Number { decimals: 2, step: 1.0, ..Default::default() };
            openecraft_ui::fields::number(ui, &mut v, &spec).then(|| fmt(v as f32))
        }
        Err(_) => text_field(ui, id, now, width),
    }
}

/// A text field kept while it is typed: what it was changed to when it loses the focus.
fn text_field(ui: &mut egui::Ui, id: egui::Id, now: &str, width: f32) -> Option<String> {
    let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| now.to_string());
    let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(width));
    if r.changed() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
        if text != now {
            return Some(text);
        }
    }
    None
}

/// The base value of setting `field` of target `t` set to `value`.
/// Value `value` of a setting of three parts with the parts it leaves empty taken from `now`
/// ("x; ; z" on "1; 2; 3" is "x; 2; z").
pub fn full_triple(now: &str, value: &str) -> String {
    let (r0, r1) = (Rule::new("", "", now), Rule::new("", "", value));
    (0..3).map(|k| r1.part(k).or(r0.part(k)).unwrap_or("0").trim().to_string()).collect::<Vec<_>>().join("; ")
}

fn set_base(prj: &Project, key: &str, t: &Target, field: &str, value: &str, edits: &mut Vec<Edit>) {
    if field == pr::VISIBLE {
        edits.push(Edit::Rules(t.clone(), with_visible_base(&fr::of(prj, key, t), value)));
        return;
    }
    let parts = |n: usize| -> Vec<Option<f32>> { let r = Rule::new("", "", value); (0..n).map(|k| r.part(k).and_then(|p| p.replace(',', ".").parse::<f32>().ok())).collect() };
    let zero = families::zero_of(prj, key);
    match t {
        Target::Body(i) => {
            let Some(f) = families::get(prj, key) else { return };
            let mut list = families::bodies_of(prj, key).to_vec();
            if field == pr::MODE {
                // With the step its copies need, as at the other levels.
                openecraft_parts::bodies::set_mode_of(&mut list, *i, value);
            }
            let Some(b) = list.get_mut(*i) else { return };
            match field {
                pr::COLOR => b.color = pr::color(value).unwrap_or(b.color),
                pr::SIZE => {
                    let now = b.size();
                    let p = parts(3);
                    b.set_size(std::array::from_fn(|k| p[k].unwrap_or(now[k]).max(0.0)));
                }
                pr::AT => {
                    let p = parts(3);
                    b.at = std::array::from_fn(|k| p[k].map_or(b.at[k], |v| v + zero[k]));
                }
                pr::RAISE => b.raise = value.to_string(),
                pr::REPEAT => match b.mode() {
                    "grows" => b.grow = value.to_string(),
                    "after" => b.shift = value.to_string(),
                    _ => b.repeat = value.to_string(),
                },
                pr::JOIN => {
                    b.join = match value { "difference" => Join::Difference, "intersection" => Join::Intersection, _ => Join::Union };
                    if b.join == Join::Difference && b.cuts.is_none() {
                        b.cuts = Some(openecraft_parts::bodies::Cuts::All);
                    }
                }
                pr::CUTS => b.cuts = Some(openecraft_parts::bodies::Cuts::of(value)),
                pr::UNCUT => b.uncut = expr::holds(value, &Values::new()),
                pr::AXIS => {
                    if let openecraft_parts::bodies::Shape::Cylinder { axis, .. } = &mut b.shape {
                        *axis = value.parse().unwrap_or(*axis).min(2);
                    }
                }
                pr::MODE => {}
                pr::STEP => {
                    let r = Rule::new("", "", value);
                    bodies::put_step(b, &(0..3).map(|k| r.part(k).unwrap_or("").to_string()).collect::<Vec<_>>());
                }
                _ => return,
            }
            let mut own = families::editable(f);
            families::put_bodies(prj, &mut own, list);
            edits.push(Edit::Family(Box::new(own)));
        }
        Target::Connection(i) => match field {
            pr::POTENTIAL | pr::DIRECTION | pr::VOLTAGE | pr::SECTION | pr::TERMINALS => {
                let num = |v: &str| v.trim().replace(',', ".").parse::<f32>().ok();
                let changed = bodies::connection_changed(prj, key, *i, |c| match field {
                    pr::POTENTIAL => c.potential = value.to_string(),
                    pr::DIRECTION => c.direction = value.to_string(),
                    pr::VOLTAGE => c.voltage = num(value),
                    pr::SECTION => c.section = num(value),
                    _ => c.terminals = num(value).map(|n| n.max(0.0).round() as u32),
                });
                if let Some(own) = changed {
                    edits.push(Edit::Family(Box::new(own)));
                }
            }
            pr::LABEL => {
                if let Some(c) = families::connections_of(prj, key).get(*i) {
                    edits.push(Edit::RenameConnection(c.name.clone(), value.to_string()));
                }
            }
            // B6: as at the other levels, through the values of the description.
            pr::MODE | pr::REPEAT | pr::STEP => {
                let value = if field == pr::STEP { full_triple(&base_value(prj, key, t, pr::STEP, None), value) } else { value.to_string() };
                edits.push(Edit::Property(t.clone(), field.to_string(), value, families::values::Context::Always));
            }
            pr::AT => {
                let Some(now) = families::connection_point_with(prj, key, *i, &[]) else { return };
                let p = parts(3);
                if let Some(own) = families::connection_moved(prj, key, *i, Some(std::array::from_fn(|k| p[k].map_or(now[k], |v| v + zero[k])))) {
                    edits.push(Edit::Family(Box::new(own)));
                }
            }
            _ => {}
        },
        Target::Zero => {
            if let (pr::AT, Some(f)) = (field, families::get(prj, key)) {
                let p = parts(3);
                let mut own = families::editable(f);
                own.zero = std::array::from_fn(|k| p[k].unwrap_or(zero[k]));
                edits.push(Edit::Family(Box::new(own)));
            }
        }
        // The text of an element and the place of the line stub are changed where they are
        // drawn (the caller).
        _ => {}
    }
}

// ---------------------------------------------------------------- the rule window

/// How a condition compares (Mock R48-3, per kind of parameter).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compare {
    Is,
    IsNot,
    Less,
    AtMost,
    More,
    AtLeast,
    OneOf,
    NoneOf,
    Set,
    NotSet,
}

impl Compare {
    pub fn title(self) -> String {
        match self {
            Compare::Is => format!("== {}", tr("equal")),
            Compare::IsNot => format!("!= {}", tr("not equal")),
            Compare::Less => format!("< {}", tr("less")),
            Compare::AtMost => format!("<= {}", tr("at most")),
            Compare::More => format!("> {}", tr("more")),
            Compare::AtLeast => format!(">= {}", tr("at least")),
            Compare::OneOf => tr("is one of").to_string(),
            Compare::NoneOf => tr("is none of").to_string(),
            Compare::Set => tr("is set").to_string(),
            Compare::NotSet => tr("is not set").to_string(),
        }
    }

    fn short(self) -> String {
        match self {
            Compare::Is => "==".into(),
            Compare::IsNot => "!=".into(),
            Compare::Less => "<".into(),
            Compare::AtMost => "<=".into(),
            Compare::More => ">".into(),
            Compare::AtLeast => ">=".into(),
            other => other.title(),
        }
    }
}

/// The comparisons a variable of kind `kind` offers (the help of Mock R48-3).
pub fn compares(kind: &VarKind) -> Vec<Compare> {
    match kind {
        VarKind::Choice { at_most: true } => vec![Compare::Is, Compare::IsNot, Compare::OneOf, Compare::NoneOf, Compare::Set, Compare::NotSet],
        VarKind::Choice { at_most: false } => vec![Compare::Is, Compare::IsNot, Compare::OneOf, Compare::NoneOf],
        VarKind::Flag => vec![Compare::Is],
        VarKind::Number { .. } => vec![Compare::Is, Compare::IsNot, Compare::Less, Compare::AtMost, Compare::More, Compare::AtLeast],
    }
}

/// A condition as a building block: parameter, comparison, values (of a choice; yes / no
/// as "ja" / "nein") or a number.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub var: String,
    pub cmp: Compare,
    pub values: Vec<String>,
    pub number: String,
}

/// A line of the conditions: a block, or a group of lines with "all" or "one" of its own,
/// as deep as wanted (review R50.8: and / or nested freely, the brackets drawn as frames).
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    One(Block),
    Group(bool, Vec<Line>),
    /// A group that must not hold, `!( … )` (review R52.2: what the text says can be clicked).
    Not(bool, Vec<Line>),
}

/// Lines `lines` joined by "and" (`all`) or "or", written as a condition (`None`: they say
/// nothing yet); `inner`: in brackets where it is more than one.
pub fn lines_text(vars: &[Var], all: bool, lines: &[Line], inner: bool) -> Option<String> {
    let parts: Vec<String> = lines
        .iter()
        .filter_map(|l| match l {
            Line::One(b) => block_text(vars, b),
            Line::Group(a, ls) => lines_text(vars, *a, ls, true),
            Line::Not(a, ls) => lines_text(vars, *a, ls, false).map(|t| format!("{}({t})", word(2))),
        })
        .collect();
    match parts.len() {
        0 => None,
        1 => parts.into_iter().next(),
        _ if inner => Some(format!("({})", parts.join(&format!(" {} ", word(if all { 0 } else { 1 }))))),
        _ => Some(parts.join(&format!(" {} ", word(if all { 0 } else { 1 })))),
    }
}

/// The rule edited in its window (Mock R48-3; review R50.8: the window of all rules of a
/// setting, opened by "when n").
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub target: Target,
    /// The rule replaced (its place among all rules of the target); none: a new one.
    pub index: Option<usize>,
    pub field: String,
    /// "all" (`true`) or "one" of the lines.
    pub all: bool,
    pub lines: Vec<Line>,
    /// The condition as an expression: what the blocks write, or typed (then the blocks
    /// are made from it where they can say it).
    pub when: String,
    pub value: String,
    /// What the window is called ("Rules for Frame › Size").
    pub title: String,
    /// The condition is written as text, not clicked (review R51.5: one of the two shown).
    pub text: bool,
}

impl Draft {
    /// The draft of rule `r` (at place `index` of the rules of `t`) of family `key`.
    pub fn of(prj: &Project, key: &str, t: &Target, index: Option<usize>, r: &Rule) -> Draft {
        let vars = variables(prj, key);
        let (all, lines) = blocks_of(&vars, &r.when).unwrap_or((true, Vec::new()));
        let name = fr::targets(prj, key).into_iter().find(|(x, _)| x == t).map(|(_, n)| families::translated(&n)).unwrap_or_default();
        let field = settings_of(t, true).into_iter().find(|s| s.field == r.field).map_or_else(|| fr::field_title(&r.field), |s| s.title);
        Draft { target: t.clone(), index, field: r.field.clone(), all, lines, when: r.when.clone(), value: r.value.clone(), title: tr_fmt!("Rules for {} › {}", name, field), text: blocks_of(&vars, &r.when).is_none() }
    }

    /// The window of the rules of setting `field` of `t` (review R50.8): the first rule
    /// edited, or a new one where there is none yet.
    pub fn of_field(prj: &Project, key: &str, t: &Target, field: &str, base: &str) -> Draft {
        let rules = fr::of(prj, key, t);
        let kind = settings_of(t, true).into_iter().find(|s| s.field == field).map_or(Kind::Text, |s| s.kind);
        match on_field(&rules, field).first() {
            Some((i, r)) => Draft::of(prj, key, t, Some(*i), r),
            None => Draft::of(prj, key, t, None, &Rule::new(field, "", &first_value(kind, base))),
        }
    }

    /// The condition the blocks write.
    pub fn written(&self, vars: &[Var]) -> String {
        lines_text(vars, self.all, &self.lines, false).unwrap_or_default()
    }
}

/// Whether draft `d` says something else than the rule of `mine` (the rules of its setting
/// with their places) it edits: a new rule, another value, or a condition of another meaning
/// (the same condition written another way, `! (pin)` clicked as `!pin`, is no change).
pub fn draft_changed(mine: &[(usize, Rule)], d: &Draft) -> bool {
    d.index.is_none() || mine.iter().find(|(i, _)| Some(*i) == d.index).is_none_or(|(_, r)| !expr::same(&r.when, &d.when) || r.value != d.value)
}

/// Block `b` as a condition (`None`: it says nothing yet).
pub fn block_text(vars: &[Var], b: &Block) -> Option<String> {
    let v = vars.iter().find(|v| v.name == b.var)?;
    // Review R51.8: the number of the device is `count` whatever the family calls it.
    let name = if matches!(v.kind, VarKind::Number { .. }) { "count".to_string() } else { fr::written_name(&v.name) };
    let vals = |list: &[String]| list.iter().map(|x| fr::written_text(x)).collect::<Vec<_>>().join(", ");
    Some(match (&v.kind, b.cmp) {
        (VarKind::Flag, _) => if b.values.first().is_some_and(|x| x == "nein") { format!("{} {name}", word(2)) } else { name },
        (VarKind::Choice { .. }, Compare::Set) => name,
        (VarKind::Choice { .. }, Compare::NotSet) => format!("{} {name}", word(2)),
        (VarKind::Choice { .. }, Compare::OneOf) if !b.values.is_empty() => format!("{name} in ({})", vals(&b.values)),
        (VarKind::Choice { .. }, Compare::NoneOf) if !b.values.is_empty() => format!("{} ({name} in ({}))", word(2), vals(&b.values)),
        (VarKind::Choice { .. }, Compare::Is | Compare::IsNot) => format!("{name} {} {}", if b.cmp == Compare::Is { "==" } else { "!=" }, fr::written_text(b.values.first()?)),
        (VarKind::Number { .. }, cmp) => {
            let n = b.number.trim();
            if n.is_empty() {
                return None;
            }
            format!("{name} {} {n}", cmp.short())
        }
        _ => return None,
    })
}

/// The blocks a condition is made of where it can be said so: lines joined by "and" or
/// "or", each a comparison of a parameter or a group of lines joined the other way, as deep
/// as the brackets go (review R50.8).
pub fn blocks_of(vars: &[Var], when: &str) -> Option<(bool, Vec<Line>)> {
    if when.trim().is_empty() {
        return Some((true, Vec::new()));
    }
    let e = expr::parse(when).ok()?;
    match line_of(vars, &e)? {
        Line::Group(all, lines) => Some((all, lines)),
        one => Some((true, vec![one])),
    }
}

fn line_of(vars: &[Var], e: &Expr) -> Option<Line> {
    if let Some(b) = block_of(vars, e) {
        return Some(Line::One(b));
    }
    let all = match e {
        Expr::And(..) => true,
        Expr::Or(..) => false,
        Expr::Not(x) => {
            return Some(match line_of(vars, x)? {
                Line::Group(all, lines) => Line::Not(all, lines),
                one => Line::Not(true, vec![one]),
            })
        }
        _ => return None,
    };
    let mut parts = Vec::new();
    chain(e, all, &mut parts);
    let lines: Option<Vec<Line>> = parts.into_iter().map(|x| line_of(vars, x)).collect();
    Some(Line::Group(all, lines?))
}

fn chain<'a>(e: &'a Expr, and: bool, out: &mut Vec<&'a Expr>) {
    match (e, and) {
        (Expr::And(a, b), true) | (Expr::Or(a, b), false) => {
            chain(a, and, out);
            chain(b, and, out);
        }
        _ => out.push(e),
    }
}

fn block_of(vars: &[Var], e: &Expr) -> Option<Block> {
    let b = |v: &Var, cmp, values: Vec<String>, number: String| Some(Block { var: v.name.clone(), cmp, values, number });
    match e {
        Expr::Name(n) => match (var_of(vars, n), value_of(vars, n)) {
            (Some(v), _) if v.kind == VarKind::Flag => b(v, Compare::Is, vec!["ja".into()], String::new()),
            (Some(v), _) if matches!(v.kind, VarKind::Choice { .. }) => b(v, Compare::Set, Vec::new(), String::new()),
            (None, Some((v, x))) => b(v, Compare::Is, vec![x], String::new()),
            _ => None,
        },
        Expr::Not(x) => match &**x {
            Expr::Name(n) => match (var_of(vars, n), value_of(vars, n)) {
                (Some(v), _) if v.kind == VarKind::Flag => b(v, Compare::Is, vec!["nein".into()], String::new()),
                (Some(v), _) if matches!(v.kind, VarKind::Choice { .. }) => b(v, Compare::NotSet, Vec::new(), String::new()),
                (None, Some((v, x))) => b(v, Compare::IsNot, vec![x], String::new()),
                _ => None,
            },
            Expr::In(a, list) => {
                let mut out = block_of(vars, &Expr::In(a.clone(), list.clone()))?;
                out.cmp = Compare::NoneOf;
                Some(out)
            }
            _ => None,
        },
        Expr::Cmp(a, op, rhs) => {
            let Expr::Name(n) = &**a else { return None };
            let v = var_of(vars, n)?;
            let val = plain_value(rhs)?;
            match &v.kind {
                VarKind::Choice { .. } => {
                    let cmp = match op {
                        Cmp::Eq => Compare::Is,
                        Cmp::Ne => Compare::IsNot,
                        _ => return None,
                    };
                    let x = v.values.iter().find(|x| x.to_lowercase() == val.to_lowercase())?.clone();
                    b(v, cmp, vec![x], String::new())
                }
                VarKind::Number { .. } => {
                    let cmp = match op {
                        Cmp::Eq => Compare::Is,
                        Cmp::Ne => Compare::IsNot,
                        Cmp::Lt => Compare::Less,
                        Cmp::Le => Compare::AtMost,
                        Cmp::Gt => Compare::More,
                        Cmp::Ge => Compare::AtLeast,
                    };
                    b(v, cmp, Vec::new(), val)
                }
                VarKind::Flag => None,
            }
        }
        Expr::In(a, list) => {
            let Expr::Name(n) = &**a else { return None };
            let v = var_of(vars, n)?;
            let values: Option<Vec<String>> = list.iter().map(|x| plain_value(x).and_then(|y| v.values.iter().find(|z| z.to_lowercase() == y.to_lowercase()).cloned())).collect();
            b(v, Compare::OneOf, values?, String::new())
        }
        _ => None,
    }
}

/// A new block of the first variable.
fn new_block(vars: &[Var]) -> Block {
    let v = vars.first();
    Block {
        var: v.map(|v| v.name.clone()).unwrap_or_default(),
        cmp: Compare::Is,
        values: match v.map(|v| &v.kind) {
            Some(VarKind::Flag) => vec!["ja".into()],
            Some(VarKind::Choice { .. }) => v.and_then(|v| v.values.first().cloned()).into_iter().collect(),
            _ => Vec::new(),
        },
        number: match v.map(|v| &v.kind) {
            Some(VarKind::Number { min, .. }) => format!("{min}"),
            _ => String::new(),
        },
    }
}

/// The line of block `b` (its parameter, comparison and value) in the rule window; whether
/// it is to be taken away.
fn block_ui(ui: &mut egui::Ui, vars: &[Var], b: &mut Block, id: egui::Id) -> bool {
    let mut gone = false;
    let shown = vars.iter().find(|v| v.name == b.var).map_or_else(|| b.var.clone(), |v| v.shown.clone());
    egui::ComboBox::from_id_salt(id.with("var")).width(130.0).selected_text(shown).show_ui(ui, |ui| {
        for v in vars {
            if ui.selectable_label(v.name == b.var, &v.shown).clicked() && v.name != b.var {
                *b = Block { var: v.name.clone(), ..new_block(std::slice::from_ref(v)) };
            }
        }
    });
    let Some(v) = vars.iter().find(|v| v.name == b.var).cloned() else { return true };
    let offered = compares(&v.kind);
    if !offered.contains(&b.cmp) {
        b.cmp = offered[0];
    }
    if offered.len() > 1 {
        egui::ComboBox::from_id_salt(id.with("cmp")).width(110.0).selected_text(b.cmp.short()).show_ui(ui, |ui| {
            for c in offered {
                ui.selectable_value(&mut b.cmp, c, c.title());
            }
        });
    } else {
        ui.label("=");
    }
    match (&v.kind, b.cmp) {
        (VarKind::Flag, _) => {
            let yes = b.values.first().is_none_or(|x| x != "nein");
            if ui.add(egui::Button::selectable(yes, tr("Yes"))).clicked() {
                b.values = vec!["ja".into()];
            }
            if ui.add(egui::Button::selectable(!yes, tr("No"))).clicked() {
                b.values = vec!["nein".into()];
            }
        }
        (VarKind::Choice { .. }, Compare::Set | Compare::NotSet) => {}
        (VarKind::Choice { .. }, Compare::OneOf | Compare::NoneOf) => {
            // The values as small labels with a cross, a choice to add one more.
            let mut drop = None;
            for (k, x) in b.values.iter().enumerate() {
                egui::Frame::new().stroke(Stroke::new(1.0, ui.visuals().widgets.inactive.bg_stroke.color)).corner_radius(8.0).inner_margin(egui::Margin::symmetric(6, 1)).show(ui, |ui| {
                    ui.label(x);
                    if ui.small_button("×").clicked() {
                        drop = Some(k);
                    }
                });
            }
            if let Some(k) = drop {
                b.values.remove(k);
            }
            let rest: Vec<&String> = v.values.iter().filter(|x| !b.values.contains(x)).collect();
            if !rest.is_empty() {
                egui::ComboBox::from_id_salt(id.with("more")).width(28.0).selected_text("").show_ui(ui, |ui| {
                    for x in rest {
                        if ui.selectable_label(false, x).clicked() {
                            b.values.push(x.clone());
                        }
                    }
                });
            }
        }
        (VarKind::Choice { .. }, _) => {
            let now = b.values.first().cloned().unwrap_or_default();
            egui::ComboBox::from_id_salt(id.with("val")).width(130.0).selected_text(&now).show_ui(ui, |ui| {
                for x in &v.values {
                    if ui.selectable_label(*x == now, x).clicked() {
                        b.values = vec![x.clone()];
                    }
                }
            });
        }
        // Review R53.11: a number of pieces is a whole number in its range (B9.1: the field
        // of its kind of value).
        (VarKind::Number { min, max }, _) => {
            let (lo, hi) = (i64::from(*min), i64::from((*max).max(*min)));
            let mut n = openecraft_ui::fields::parse_number(&b.number).map_or(lo, |x| x.round() as i64).clamp(lo, hi);
            if openecraft_ui::fields::integer(ui, &mut n, Some(lo), Some(hi)) || b.number.trim() != n.to_string() {
                b.number = n.to_string();
            }
        }
    }
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if icons::button(ui, Icon::Close, tr("Take the condition away")).clicked() {
            gone = true;
        }
    });
    gone
}

/// The join between line `k - 1` and line `k` of lines joined by `all` switched (review
/// R51.7): of two lines the whole join, else the two lines become a group in brackets joined
/// the other way (`a && b && c` → `a && (b || c)`).
pub fn switch_join(all: &mut bool, lines: &mut Vec<Line>, k: usize) {
    if k == 0 || k >= lines.len() {
        return;
    }
    if lines.len() == 2 {
        *all = !*all;
        return;
    }
    let b = lines.remove(k);
    let a = lines.remove(k - 1);
    lines.insert(k - 1, Line::Group(!*all, vec![a, b]));
}

/// Group `k` of lines joined by `all` without its brackets: its lines taken into the lines
/// around it (review R51.7).
pub fn unwrap_group(lines: &mut Vec<Line>, k: usize) {
    if let Some(Line::Group(_, inner)) = lines.get(k).cloned() {
        lines.splice(k..=k, inner);
    }
}

/// The word joining a line to the one above as a button: a click switches it between
/// `&&` and `||` (review R51.7).
fn join_button(ui: &mut egui::Ui, all: bool, k: usize) -> bool {
    if k == 0 {
        ui.add_sized([44.0, 18.0], egui::Label::new(""));
        return false;
    }
    let c = cs(ui).when;
    let text = RichText::new(format!("{} {}", word(if all { 0 } else { 1 }), said(if all { 0 } else { 1 }))).color(c).strong();
    ui.add_sized([44.0, 18.0], egui::Button::new(text).small()).on_hover_text(tr("Switch between „and“ (&&) and „or“ (||); with more lines these two get brackets")).clicked()
}

/// The lines `lines` joined by `all` in the rule window, a group as a frame with its
/// brackets (reviews R50.8, R51.7), as deep as wanted; each join switches on its own.
fn lines_ui(ui: &mut egui::Ui, vars: &[Var], (all, lines): (&mut bool, &mut Vec<Line>), id: egui::Id) {
    let c = cs(ui);
    let joined = *all;
    let mut drop: Option<usize> = None;
    let mut switch: Option<usize> = None;
    let mut unwrap: Option<usize> = None;
    let mut wrap: Option<usize> = None;
    let mut negate: Option<usize> = None;
    for (k, line) in lines.iter_mut().enumerate() {
        let id = id.with(k);
        let neg = matches!(line, Line::Not(..));
        match line {
            Line::One(b) => {
                ui.horizontal(|ui| {
                    if join_button(ui, joined, k) {
                        switch = Some(k);
                    }
                    if ui.small_button("( )").on_hover_text(tr("Put this condition in brackets with one more, joined the other way")).clicked() {
                        wrap = Some(k);
                    }
                    if block_ui(ui, vars, b, id) {
                        drop = Some(k);
                    }
                });
            }
            Line::Group(inner_all, inner) | Line::Not(inner_all, inner) => {
                ui.horizontal_top(|ui| {
                    if join_button(ui, joined, k) {
                        switch = Some(k);
                    }
                    // Review R52.2: a group may be negated, `!( … )`.
                    let text = RichText::new(format!("{} {}", word(2), said(2))).color(if neg { c.when } else { ui.visuals().weak_text_color() });
                    if ui.add(egui::Button::selectable(neg, text).small()).on_hover_text(tr("The brackets must not hold („not“, !)")).clicked() {
                        negate = Some(k);
                    }
                    // The bracket: a frame with brackets of the colour of the words of rules.
                    egui::Frame::new().stroke(Stroke::new(1.0, ui.visuals().weak_text_color())).corner_radius(4.0).inner_margin(egui::Margin { left: 4, right: 6, top: 4, bottom: 4 }).show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            ui.label(RichText::new("(").size(20.0).color(c.when));
                            ui.vertical(|ui| {
                                lines_ui(ui, vars, (inner_all, inner), id);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(")").size(20.0).color(c.when));
                                    if !neg && ui.small_button(tr("Remove brackets")).on_hover_text(tr("The lines of the brackets join the lines around them")).clicked() {
                                        unwrap = Some(k);
                                    }
                                    if icons::button(ui, Icon::Close, tr("Take the group away")).clicked() {
                                        drop = Some(k);
                                    }
                                });
                            });
                        });
                    });
                });
                if inner.is_empty() {
                    drop = Some(k);
                }
            }
        }
    }
    if let Some(k) = drop {
        lines.remove(k);
    } else if let Some(k) = switch {
        switch_join(all, lines, k);
    } else if let Some(k) = unwrap {
        unwrap_group(lines, k);
    } else if let Some(k) = negate {
        lines[k] = match lines[k].clone() {
            Line::Group(a, ls) => Line::Not(a, ls),
            Line::Not(a, ls) => Line::Group(a, ls),
            one => one,
        };
    } else if let Some(k) = wrap {
        let one = lines.remove(k);
        lines.insert(k, Line::Group(!joined, vec![one, Line::One(new_block(vars))]));
    }
    ui.horizontal(|ui| {
        ui.add_space(48.0);
        if ui.link(tr("+ Condition")).on_hover_text(tr("One more line: parameter, comparison, value")).clicked() && !vars.is_empty() {
            lines.push(Line::One(new_block(vars)));
        }
        ui.label("·");
        if ui.link(tr("+ Group")).on_hover_text(tr("Lines in brackets, joined the other way inside: \"or\" inside \"and\", as deep as wanted")).clicked() && !vars.is_empty() {
            lines.push(Line::Group(!joined, vec![Line::One(new_block(vars)), Line::One(new_block(vars))]));
        }
    });
}

/// The rules of family `key` that have no layer in Advanced (Mock R48-8, right), with why.
/// (Review R51.18: exactly those that stay rules when the rules become layers again.)
pub fn without_layer(prj: &Project, key: &str) -> Vec<(String, Target, Rule, String)> {
    let dom = fr::domain(prj, key);
    let vars = condition_vars(prj, key);
    let mut down = prj.clone();
    if fr::rules_to_layers(&mut down, key).is_err() {
        down = prj.clone();
    }
    let prj = &down;
    let mut out = Vec::new();
    for (t, name) in fr::targets(prj, key) {
        for r in fr::of(prj, key, &t) {
            if r.when.trim().is_empty() {
                continue;
            }
            let why = match expr::parse(&r.when) {
                Ok(e) => {
                    let n = e.parameters(&dom).len();
                    match e {
                        Expr::And(..) if n > 1 => tr("two parameters with „and“").to_string(),
                        Expr::Or(..) if n > 1 => tr("„or“ over two parameters").to_string(),
                        Expr::Cmp(..) | Expr::Op(..) => tr("a comparison or an expression").to_string(),
                        _ => tr("more than one value of one parameter").to_string(),
                    }
                }
                Err(_) => tr("cannot be read").to_string(),
            };
            out.push((format!("{} › {}: {}", families::translated(&name), fr::field_title(&r.field), condition_words(&vars, &r.when)), t.clone(), r, why));
        }
    }
    out
}

/// The dialog of a change of level down from Expert (Mock R48-8 right, review R51.16): the
/// rules of one value become layers again, those without a layer are listed with why, and
/// what is to become of them.
pub fn level_dialog(ctx: &egui::Context, prj: &Project, key: &str, st: &mut ExpertState, edits: &mut Vec<Edit>) {
    let Some(to) = st.switching else { return };
    let mut open = true;
    let mut done = false;
    let title = match to {
        Level::Basic => tr("Switch to Basic"),
        _ => tr("Switch to Advanced"),
    };
    egui::Window::new(RichText::new(title).strong()).id(egui::Id::unique("symed_level_dialog")).open(&mut open).collapsible(false).resizable(true).default_width(760.0).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).show(ctx, |ui| {
        let list = st.switch_list.clone();
        if list.is_empty() {
            note_text(ui, Note::Info, tr("Every rule can be shown as a layer: nothing changes."));
        } else {
            note_text(ui, Note::Warn, &tr_fmt!("{} rules cannot be shown as a layer:", list.len()));
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                egui::Grid::new("symed_level_to_advanced").striped(true).num_columns(2).min_col_width(240.0).spacing([12.0, 5.0]).show(ui, |ui| {
                    ui.label(RichText::new(tr("Rule")).strong());
                    ui.label(RichText::new(tr("why not")).strong());
                    ui.end_row();
                    for (text, _, _, why) in &list {
                        ui.vertical(|ui| {
                            ui.set_width(440.0);
                            ui.add(egui::Label::new(text).wrap());
                        });
                        ui.label(why);
                        ui.end_row();
                    }
                });
            });
            ui.add_space(6.0);
            ui.label(RichText::new(tr("What is to become of them?")).strong());
            if ui.radio(!st.drop_rules, RichText::new(tr("Keep them, read only in Advanced")).strong()).clicked() {
                st.drop_rules = false;
            }
            ui.indent("keep", |ui| ui.label(tr("The elements show a lock and „Edit in Expert“; the rules keep acting.")));
            if ui.radio(st.drop_rules, RichText::new(tr("Discard them")).strong()).clicked() {
                st.drop_rules = true;
            }
            ui.indent("drop", |ui| ui.label(tr_fmt!("the {} rules are deleted (Undo takes it back).", list.len())));
        }
        ui.add_space(6.0);
        note_text(ui, Note::Info, tr("All other rules (one parameter, one value or „not value“) become cards of layers again, with the base form at the bottom."));
        ui.add_space(8.0);
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let c = cs(ui);
            if ui.add(egui::Button::new(RichText::new(tr("Switch over")).strong().color(c.on_fg)).fill(c.on_bg)).clicked() {
                if st.drop_rules {
                    // From the last of a target on, so that the indexes of the others stay.
                    let mut gone: Vec<(Target, usize)> = st.switch_list.clone().into_iter().filter_map(|(_, t, r, _)| fr::of(prj, key, &t).iter().position(|x| *x == r).map(|i| (t, i))).collect();
                    gone.sort_by_key(|(_, i)| std::cmp::Reverse(*i));
                    for (t, i) in gone {
                        edits.push(Edit::Rule(t, Some(i), None));
                    }
                }
                edits.push(Edit::Level(to));
                done = true;
            }
            if ui.button(tr("Cancel")).clicked() {
                done = true;
            }
        });
    });
    if !open || done {
        st.switching = None;
        st.drop_rules = false;
    }
}

/// The window of the rules of a setting (Mock R48-3, review R50.8): opened by "when n" at
/// the setting, movable. At the left all rules of the setting with the one in effect, the
/// base value ("otherwise") and "+ Rule"; in the middle the rule chosen: "when all / one of
/// these conditions hold", a line per condition, groups in brackets as deep as wanted,
/// always beside them the condition as text (`&&`, `||`, `!`), "then" the value; the rule as
/// a sentence; at the right the help.
#[allow(clippy::too_many_lines)]
pub fn rule_window(ctx: &egui::Context, prj: &Project, key: &str, values: &Values, st: &mut ExpertState, edits: &mut Vec<Edit>) {
    let Some(mut d) = st.draft.take() else { return };
    let vars = condition_vars(prj, key);
    let domain = fr::domain(prj, key);
    let mut open = true;
    let mut done = false;
    let setting = settings_of(&d.target, true).into_iter().find(|s| s.field == d.field);
    let kind = setting.as_ref().map_or(Kind::Text, |s| s.kind);
    let rules = fr::of(prj, key, &d.target);
    let mine: Vec<(usize, Rule)> = on_field(&rules, &d.field).into_iter().map(|(i, r)| (i, r.clone())).collect();
    let won = effect(&rules, &d.field, values, &domain);
    let base = base_value(prj, key, &d.target, &d.field, None);
    let mut switch: Option<Draft> = None;
    egui::Window::new(RichText::new(&d.title).strong()).id(egui::Id::unique("symed_rule_window")).open(&mut open).collapsible(false).resizable(true).default_width(1100.0).default_pos(ctx.content_rect().center() - vec2(550.0, 260.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        let readable = d.when.trim().is_empty() || expr::parse(&d.when).is_ok();
        let changed = |d: &Draft| draft_changed(&mine, d);
        ui.horizontal_top(|ui| {
            // All rules of the setting (review R50.8).
            ui.vertical(|ui| {
                ui.set_width(250.0);
                ui.label(RichText::new(tr("The rules of this setting")).strong());
                ui.label(RichText::new(tr("the most exact that holds applies")).weak().small());
                let mut moved: Option<(usize, usize)> = None;
                for (n, (i, r)) in mine.iter().enumerate() {
                    let on = d.index == Some(*i);
                    let applies = won == Some(*i);
                    egui::Frame::new().fill(if applies { cs(ui).on_bg } else { Color32::TRANSPARENT }).inner_margin(egui::Margin::symmetric(2, 1)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icons::button(ui, Icon::Close, tr("Delete rule")).clicked() {
                                    edits.push(Edit::Rule(d.target.clone(), Some(*i), None));
                                    if on {
                                        done = true;
                                    }
                                }
                                if n + 1 < mine.len() && icons::button(ui, Icon::ChevronDown, tr("Down: applies after the next one of as exact")).clicked() {
                                    moved = Some((*i, mine[n + 1].0));
                                }
                                if n > 0 && icons::button(ui, Icon::ChevronUp, tr("Up: applies before the one above of as exact")).clicked() {
                                    moved = Some((*i, mine[n - 1].0));
                                }
                                value_chip(ui, kind, &r.value);
                                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    let text = format!("{} {} {}", n + 1, said_when(), condition_words(&vars, &r.when));
                                    let resp = ui.add(egui::Button::selectable(on, text).truncate()).on_hover_text(condition_words(&vars, &r.when));
                                    if resp.clicked() && !on {
                                        switch = Some(Draft::of(prj, key, &d.target, Some(*i), r));
                                    }
                                });
                            });
                        });
                    });
                }
                if let Some((a, b)) = moved {
                    let mut list = rules.clone();
                    list.swap(a, b);
                    edits.push(Edit::Rules(d.target.clone(), list));
                    if d.index == Some(a) {
                        d.index = Some(b);
                    } else if d.index == Some(b) {
                        d.index = Some(a);
                    }
                }
                // Review R52.10: new rules left for another one stay as drafts.
                let mut n = mine.len();
                let mut dropped: Option<usize> = None;
                for (k, kept) in st.kept.iter().enumerate().filter(|(_, x)| x.target == d.target && x.field == d.field) {
                    n += 1;
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icons::button(ui, Icon::Close, tr("Delete rule")).clicked() {
                                dropped = Some(k);
                            }
                            value_chip(ui, kind, &kept.value);
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                let text = format!("{n} {} · {}", tr("new rule"), tr("not applied yet"));
                                if ui.add(egui::Button::selectable(false, text).truncate()).on_hover_text(condition_words(&vars, &kept.when)).clicked() {
                                    switch = Some(kept.clone());
                                    dropped = Some(k);
                                }
                            });
                        });
                    });
                }
                if let Some(k) = dropped {
                    st.kept.remove(k);
                }
                if d.index.is_none() {
                    ui.add(egui::Button::selectable(true, format!("{} {}", n + 1, tr("new rule"))));
                }
                ui.horizontal(|ui| {
                    rule_word(ui, tr("otherwise"));
                    ui.label(RichText::new(tr("(base value)")).weak());
                    if let Some(v) = base_editor(ui, (&d.target, d.field.as_str(), kind), &base, ("window", 0)) {
                        set_base(prj, key, &d.target, &d.field, &v, edits);
                    }
                });
                if ui.link(tr("+ Rule")).on_hover_text(tr("A new rule on this setting")).clicked() {
                    switch = Some(Draft::of(prj, key, &d.target, None, &Rule::new(&d.field, "", &first_value(kind, &base))));
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_width(560.0);
                let before = d.clone();
                // Review R51.5: the condition is clicked or written, one of the two shown.
                let clickable = blocks_of(&vars, &d.when).is_some();
                ui.horizontal(|ui| {
                    rule_word(ui, tr("when"));
                    ui.add_space(8.0);
                    let click = ui.add_enabled(clickable || !d.text, egui::Button::selectable(!d.text, tr("Click"))).on_hover_text(tr("The condition as building blocks: parameter, comparison, value")).on_disabled_hover_text(tr("This condition says more than the building blocks can (or it has a mistake): it is edited as text"));
                    if click.clicked() && d.text {
                        if let Some((all, lines)) = blocks_of(&vars, &d.when) {
                            d.all = all;
                            d.lines = lines;
                            d.text = false;
                        }
                    }
                    if ui.add(egui::Button::selectable(d.text, tr("Text"))).on_hover_text(tr("The condition written as in C: && and, || or, ! not")).clicked() {
                        d.text = true;
                    }
                });
                ui.add_space(4.0);
                if d.text {
                    let r = ui.add(egui::TextEdit::multiline(&mut d.when).code_editor().desired_rows(2).desired_width(f32::INFINITY).hint_text(tr("always")));
                    if r.changed() {
                        if let Some((all, lines)) = blocks_of(&vars, &d.when) {
                            d.all = all;
                            d.lines = lines;
                        }
                    }
                    ui.label(RichText::new(tr("&& and · || or · ! not · brackets ( ) · comparisons == != < <= > >=")).weak());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(tr("Names:")).weak());
                        for v in &vars {
                            let name = if matches!(v.kind, VarKind::Number { .. }) { "count".to_string() } else { fr::written_name(&v.name) };
                            if ui.small_button(&name).on_hover_text(tr("Write it into the condition")).clicked() {
                                let sep = if d.when.trim().is_empty() || d.when.ends_with(' ') || d.when.ends_with('(') || d.when.ends_with('!') { "" } else { " " };
                                d.when = format!("{}{sep}{name}", d.when);
                            }
                        }
                    });
                    if let Err(e) = expr::parse(&d.when).map(|_| ()).or_else(|e| if d.when.trim().is_empty() { Ok(()) } else { Err(e) }) {
                        note_text(ui, Note::Error, &tr_fmt!("Mistake in the condition: {}", fr::message(&e)));
                    }
                } else {
                    egui::ScrollArea::vertical().id_salt("symed_rule_lines").max_height(320.0).auto_shrink([false, true]).show(ui, |ui| {
                        let Draft { all, lines, .. } = &mut d;
                        lines_ui(ui, &vars, (all, lines), ui.make_persistent_id("symed_rule_line"));
                    });
                    if d.lines != before.lines || d.all != before.all {
                        d.when = d.written(&vars);
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr("as text:")).weak());
                        ui.label(RichText::new(if d.when.trim().is_empty() { tr("always").to_string() } else { d.when.clone() }).monospace().weak());
                    });
                }
                // "then": the value by the kind of the setting.
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    rule_word(ui, tr("then"));
                    ui.label(RichText::new(tr_fmt!("applies for {}:", d.title.rsplit(" › ").next().unwrap_or_default())).weak());
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(30.0);
                    if let Some(v) = draft_value(ui, kind, &d.value, &value_names(&vars, &d.target, &d.field)) {
                        d.value = v;
                    }
                });
                // The rule as a sentence (Mock R48-3, 5).
                ui.add_space(8.0);
                let sentence = tr_fmt!("Reads as: When {}, then {}.", condition_words(&vars, &d.when), value_text(kind, &d.value));
                // Review R51.10: a colour with its swatch.
                note(ui, Note::Info, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::Label::new(sentence).wrap());
                        if kind == Kind::Colour {
                            value_chip(ui, kind, &d.value);
                        }
                    });
                });
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(readable && changed(&d), egui::Button::new(tr("Apply"))).clicked() {
                        edits.push(Edit::Rule(d.target.clone(), d.index, Some(Rule::new(&d.field, d.when.trim(), &d.value))));
                        if d.index.is_none() {
                            d.index = Some(rules.len());
                        }
                    }
                    if ui.button(tr("Close")).clicked() {
                        done = true;
                    }
                    if readable && changed(&d) {
                        ui.label(RichText::new(tr("not applied yet")).weak().small());
                    }
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_width(250.0);
                rule_help(ui);
            });
        });
        // Another rule chosen: the one edited is applied first where it can be read.
        if let Some(next) = switch.take() {
            if readable && changed(&d) && d.index.is_some() {
                edits.push(Edit::Rule(d.target.clone(), d.index, Some(Rule::new(&d.field, d.when.trim(), &d.value))));
            }
            let left = std::mem::replace(&mut d, next);
            if left.index.is_none() {
                st.kept.push(left);
            }
        }
    });
    if open && !done {
        st.draft = Some(d);
    }
}

/// "when" as a rule starts in the language shown.
fn said_when() -> String {
    tr("when").to_string()
}

/// Value `value` of a setting of kind `kind` as a small chip: a colour as its swatch (review
/// R50.10), else its short text.
pub fn value_chip(ui: &mut egui::Ui, kind: Kind, value: &str) {
    match (kind, pr::color(value)) {
        (Kind::Colour, Some([r, g, b])) => {
            swatch(ui, Color32::from_rgb(r, g, b)).on_hover_text(colour_name([r, g, b]));
        }
        _ => {
            ui.add(egui::Label::new(RichText::new(value_text(kind, value)).strong()).truncate());
        }
    }
}

/// A small field of colour `c`.
pub fn swatch(ui: &mut egui::Ui, c: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 12.0), Sense::hover());
    ui.painter().rect(rect, 2.0, c, Stroke::new(1.0, ui.visuals().weak_text_color()), egui::StrokeKind::Inside);
    resp
}

/// The value of a rule in the rule window: the colour picker, yes / no, a field per axis
/// with a tick (only ticked parts are set), a text or a formula.
fn draft_value(ui: &mut egui::Ui, kind: Kind, value: &str, known: &[(String, String)]) -> Option<String> {
    match kind {
        Kind::Flag => {
            let yes = expr::holds(value, &Values::new());
            let mut out = None;
            if ui.add(egui::Button::selectable(yes, tr("Yes"))).clicked() {
                out = Some("ja".to_string());
            }
            if ui.add(egui::Button::selectable(!yes, tr("No"))).clicked() {
                out = Some("nein".to_string());
            }
            out
        }
        Kind::Colour => {
            let mut c = pr::color(value).unwrap_or([255, 255, 255]);
            // Review R50.10: the swatch, no name of the colour.
            ui.color_edit_button_srgb(&mut c).on_hover_text(colour_name(c)).changed().then(|| pr::color_text(c))
        }
        Kind::Triple(_) | Kind::Pair => {
            let (n, names): (usize, [&str; 3]) = match kind {
                Kind::Triple(x) => (3, x),
                _ => (2, ["x", "y", ""]),
            };
            let r = Rule::new("", "", value);
            let mut parts: Vec<String> = (0..n).map(|k| r.part(k).unwrap_or("").to_string()).collect();
            let mut changed = false;
            for k in 0..n {
                let mut on = !parts[k].is_empty();
                if ui.checkbox(&mut on, names[k]).changed() {
                    parts[k] = if on { "0".into() } else { String::new() };
                    changed = true;
                }
                if on {
                    if let Some(v) = number_field(ui, egui::Id::unique(("symed_draft_part", k)), &parts[k], 60.0) {
                        parts[k] = v;
                        changed = true;
                    }
                    if let Some(n) = name_choice(ui, egui::Id::unique(("symed_draft_name", k)), known) {
                        parts[k] = n;
                        changed = true;
                    }
                }
            }
            ui.label(RichText::new(tr("only the ticked parts are set; a number or an expression, e.g. 5 * count")).weak());
            changed.then(|| parts.join("; "))
        }
        Kind::Choice(list) => {
            let mut out = None;
            for (k, t) in list {
                if ui.add(egui::Button::selectable(value.trim() == *k, tr(t))).clicked() {
                    out = Some(k.to_string());
                }
            }
            out
        }
        Kind::Formula | Kind::Text => {
            let mut v = value.to_string();
            let hint = if kind == Kind::Text { tr("a text, {Parameter} is filled in") } else { tr("a number or an expression, e.g. 5 * count") };
            let mut changed = ui.add(egui::TextEdit::singleline(&mut v).desired_width(260.0).hint_text(hint)).changed();
            if let Some(n) = name_choice(ui, egui::Id::unique("symed_draft_name_formula"), known) {
                v = if kind == Kind::Text { format!("{v}{{{n}}}") } else if v.trim().is_empty() { n } else { format!("{v} * {n}") };
                changed = true;
            }
            changed.then_some(v)
        }
    }
}

/// The names a value of setting `field` of `t` may use instead of a number (review R51.9):
/// the number of the device, the parameters with a number, the size of the body and of one
/// piece where the setting knows them; each with what it stands for.
pub fn value_names(vars: &[Var], t: &Target, field: &str) -> Vec<(String, String)> {
    let mut out = vec![("count".to_string(), tr("the number of the device").to_string())];
    for v in vars {
        if v.kind == VarKind::Flag {
            out.push((fr::written_name(&v.name), tr_fmt!("{}: 1 with Yes, 0 with No", v.shown)));
        }
    }
    if matches!(t, Target::Body(_)) && [pr::AT, pr::SIZE, pr::STEP].contains(&field) {
        out.push(("width".into(), tr("the width of the body").to_string()));
        out.push(("height".into(), tr("the height of the body").to_string()));
        out.push(("depth".into(), tr("the depth of the body").to_string()));
    }
    if matches!(t, Target::Body(_) | Target::Connection(_)) && field == pr::STEP {
        out.push((openecraft_parts::bodies::PIECE.into(), tr("the size of one piece of the device").to_string()));
    }
    out
}

/// A small choice of the names `names` (review R51.9); the name chosen.
fn name_choice(ui: &mut egui::Ui, id: egui::Id, names: &[(String, String)]) -> Option<String> {
    let mut out = None;
    egui::ComboBox::from_id_salt(id).width(24.0).selected_text("").show_ui(ui, |ui| {
        for (n, what) in names {
            if ui.selectable_label(false, RichText::new(n).monospace()).on_hover_text(what).clicked() {
                out = Some(n.clone());
            }
        }
    }).response.on_hover_text(tr("A variable instead of a number"));
    out
}

/// The help at the right of the rule window (Mock R48-3, 6): the value field of each kind
/// of setting and the comparisons of each kind of parameter.
fn rule_help(ui: &mut egui::Ui) {
    ui.label(RichText::new(tr("Help › Rules")).strong());
    ui.add_space(4.0);
    ui.label(RichText::new(tr("Value field by the kind of the setting")).strong());
    egui::Grid::new("symed_rule_help_values").striped(true).num_columns(2).spacing([8.0, 3.0]).show(ui, |ui| {
        for (what, how) in [
            (tr("Colour"), tr("colour picker")),
            (tr("Number (size, place)"), tr("mm, each axis to tick")),
            (tr("Yes/No (visible)"), tr("Yes · No")),
            (tr("Text (2D, label)"), tr("IP44 or {Schutzart}")),
            (tr("Formula (how many times, moved out by)"), tr("5 * Anzahl")),
        ] {
            ui.label(what);
            ui.label(how);
            ui.end_row();
        }
    });
    ui.add_space(6.0);
    ui.label(RichText::new(tr("Comparisons by the kind of the parameter")).strong());
    egui::Grid::new("symed_rule_help_cmp").striped(true).num_columns(2).spacing([8.0, 3.0]).show(ui, |ui| {
        for (what, kind) in [(tr("exactly one / at most one"), VarKind::Choice { at_most: true }), (tr("Yes/No"), VarKind::Flag), (tr("Number (count)"), VarKind::Number { min: 1, max: 1 })] {
            ui.label(what);
            let list: Vec<String> = compares(&kind).into_iter().map(|c| if kind == VarKind::Flag { format!("= {}, = {}", tr("Yes"), tr("No")) } else { c.short() }).collect();
            let mut list = list;
            list.dedup();
            ui.add(egui::Label::new(list.join(", ")).wrap());
            ui.end_row();
        }
    });
    // Review R51.9: the variables a value may use instead of a number.
    ui.add_space(6.0);
    ui.label(RichText::new(tr("Variables")).strong());
    egui::Grid::new("symed_rule_help_vars").striped(true).num_columns(2).spacing([8.0, 3.0]).show(ui, |ui| {
        for (n, what) in value_names(&[], &Target::Body(0), pr::STEP) {
            ui.label(RichText::new(n).monospace());
            ui.add(egui::Label::new(what).wrap());
            ui.end_row();
        }
    });
}

// ---------------------------------------------------------------- the bar over the drawing area

/// The bar "Preview with:" over the drawing area at the level Expert (Mock R48-1, 2, 6): a
/// choice per parameter, the number with arrows, and below "only a view …", "Show the
/// unseen pale" and "Back to the defaults". Changes the values of the preview only; gives
/// the number of pieces chosen (none: back to the default).
#[allow(clippy::too_many_arguments)]
pub fn preview_bar(ui: &mut egui::Ui, prj: &Project, k: &str, os: &[Member], (look, active): (&str, &[String]), range: Option<(u32, u32)>, chosen: &mut Option<(String, Vec<String>)>, faded: &mut bool) -> Option<Option<u32>> {
    let c = cs(ui);
    let now = preview_values(prj, k, os, look, active, chosen.as_ref());
    let mut set: Option<Vec<String>> = None;
    let mut count = None;
    let mut back = false;
    egui::Frame::new().fill(ui.visuals().faint_bg_color).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Preview with:")).on_hover_text(tr("The values the drawing area and the preview show the base form with; the rules in effect for them are marked in the properties"));
            // Review R51.13: the name in the colour of the parameters, the value white.
            let white = if ui.visuals().dark_mode { Color32::WHITE } else { ui.visuals().strong_text_color() };
            let chip = |ui: &mut egui::Ui, name: &str, value: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
                let font = egui::TextStyle::Button.resolve(ui.style());
                let mut job = egui::text::LayoutJob::default();
                job.append(&format!("{name} "), 0.0, egui::TextFormat::simple(font.clone(), c.param));
                job.append(&format!("{value} ⏷"), 0.0, egui::TextFormat::simple(font, white));
                ui.menu_button(job, |ui| add(ui)).response.on_hover_text(tr("A value of the preview: only a view, nothing changes"));
            };
            for p in preview_parameters(prj, k, os, look) {
                let on = |key: &str| now.iter().any(|x| x == key);
                let name = families::translated(&p.name);
                match p.kind {
                    families::ChoiceKind::Together => {
                        for v in &p.values {
                            let state = if on(&v.key) { tr("Yes") } else { tr("No") };
                            chip(ui, &v.name, state, &mut |ui: &mut egui::Ui| {
                                for (x, title) in [(true, tr("Yes")), (false, tr("No"))] {
                                    if ui.selectable_label(on(&v.key) == x, title).clicked() {
                                        set = Some(families::switch_option(prj, k, &now, &v.key, x));
                                        ui.close();
                                    }
                                }
                            });
                        }
                    }
                    kind => {
                        let shown = p.values.iter().find(|v| on(&v.key)).map_or_else(|| "–".to_string(), |v| v.name.clone());
                        chip(ui, &name, &shown, &mut |ui: &mut egui::Ui| {
                            if kind == families::ChoiceKind::AtMost && ui.selectable_label(p.values.iter().all(|v| !on(&v.key)), tr("none")).clicked() {
                                set = Some(now.iter().filter(|x| !p.values.iter().any(|v| &v.key == *x)).cloned().collect());
                                ui.close();
                            }
                            for v in &p.values {
                                if ui.selectable_label(on(&v.key), &v.name).clicked() {
                                    set = Some(families::switch_option(prj, k, &now, &v.key, true));
                                    ui.close();
                                }
                            }
                        });
                    }
                }
            }
            if let (Some((lo, hi)), Some((name, _))) = (range, families::count_of(prj, k)) {
                let mut n = look.parse().unwrap_or(lo).clamp(lo, hi.max(lo));
                egui::Frame::new().stroke(Stroke::new(1.0, ui.visuals().widgets.inactive.bg_stroke.color)).corner_radius(3.0).inner_margin(egui::Margin::symmetric(4, 0)).show(ui, |ui| {
                    // Review R50.18: a name for every family ("Shown number"), the
                    // parameter's own in its tooltip; R50.17: with buttons up and down.
                    ui.label(RichText::new(tr("Shown number")).color(c.param)).on_hover_text(tr_fmt!("The number of pieces the preview shows ({})", families::translated(&name)));
                    // Review R51.13: the number, its arrows at the right of it (B9.4: the
                    // one pair of the field set).
                    if openecraft_ui::stepper::number(ui, &mut n, (lo, hi.max(lo))) {
                        count = Some(n);
                    }
                });
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr("only a view: shows the base form with these values, changes nothing")).weak());
            ui.label(RichText::new("·").weak());
            ui.checkbox(faded, tr("Show the unseen pale")).on_hover_text(tr("What the rules hide with these values stays on the drawing area, pale and dashed, so that it can be chosen"));
            ui.label(RichText::new("·").weak());
            if ui.link(tr("Back to the defaults")).on_hover_text(tr("The preview shows the defaults of the parameters again")).clicked() {
                *chosen = None;
                back = true;
            }
        });
    });
    if let Some(v) = set {
        *chosen = Some((k.to_string(), v));
    }
    if back {
        return Some(None);
    }
    count.map(Some)
}

// ---------------------------------------------------------------- the parameters as variables

/// The parameters of family `k` as variables (Mock R48-1): name as a label, kind and
/// values, default and in how many rules it is read; a click chooses its row (to delete
/// it with Delete parameter).
pub fn parameter_table(ui: &mut egui::Ui, prj: &Project, k: &str, se: &mut SymbolEditor) {
    let vars = variables(prj, k);
    let c = cs(ui);
    egui::ScrollArea::horizontal().id_salt(("symed_expert_vars_scroll", k)).show(ui, |ui| egui::Grid::new(("symed_expert_vars", k)).num_columns(4).spacing([6.0, 5.0]).striped(false).show(ui, |ui| {
        for h in [tr("Name"), tr("Kind · values"), tr("Default"), tr("in")] {
            ui.label(RichText::new(h).weak());
        }
        ui.end_row();
        for v in &vars {
            let row = v.keys.first().map(|x| Row::Option(x.clone()));
            let on = row.as_ref().is_some_and(|r| *r == se.row) || matches!(&se.row, Row::Option(x) if v.keys.contains(x));
            // Decision A-R52: the name in English, what it stands for translated.
            let r = param_chip(ui, &v.shown);
            let r = match v.before.last() {
                Some(what) => r.on_hover_text(what),
                None => r,
            };
            let r = r.interact(Sense::click());
            if on {
                ui.painter().rect_stroke(r.rect.expand(2.0), 2.0, Stroke::new(1.5, ui.visuals().selection.stroke.color), egui::StrokeKind::Outside);
            }
            if r.on_hover_text(tr("A click chooses the parameter (Delete parameter deletes it)")).clicked() {
                if let Some(row) = row {
                    se.row = row;
                }
            }
            let kind = match &v.kind {
                VarKind::Choice { at_most: false } => tr("exactly one").to_string(),
                VarKind::Choice { at_most: true } => tr("at most one").to_string(),
                VarKind::Flag => tr("Yes/No").to_string(),
                VarKind::Number { .. } => tr("A number").to_string(),
            };
            let values = match &v.kind {
                VarKind::Choice { .. } => v.values.join(", "),
                VarKind::Flag => format!("{}, {}", tr("Yes"), tr("No")),
                VarKind::Number { min, max } => format!("{min} … {max}"),
            };
            ui.vertical(|ui| {
                ui.set_max_width(96.0);
                ui.label(RichText::new(kind).weak());
                ui.add(egui::Label::new(values).wrap());
            });
            ui.vertical(|ui| {
                ui.set_max_width(60.0);
                ui.add(egui::Label::new(if v.default.is_empty() { "–".to_string() } else { v.default.clone() }).wrap());
            });
            ui.label(RichText::new(format!("{}", used_in(prj, k, v))).color(c.when));
            ui.end_row();
        }
    }));
}


/// The base form at the bottom of the parameters (Mock R48-1): what it is.
pub fn base_form_note(ui: &mut egui::Ui) {
    ui.label(RichText::new(tr("Base form")).strong());
    ui.add(egui::Label::new(RichText::new(tr("Always the base form is drawn. The parameters are variables: rules in the properties at the left read them and change settings. A click on a picture shows that view.")).weak()).wrap());
}

// ---------------------------------------------------------------- the structure

/// The number of rules on target `t` (the orange count of the structure, Mock R48-1).
pub fn rule_count(prj: &Project, key: &str, t: &Target) -> usize {
    fr::of(prj, key, t).iter().filter(|r| !(r.field == pr::VISIBLE && r.when.trim().is_empty())).count()
}

/// Whether target `t` is seen with `values` (else grey in the structure).
pub fn seen_with(prj: &Project, key: &str, t: &Target, values: &Values) -> bool {
    let rules = fr::of(prj, key, t);
    let domain = fr::domain(prj, key);
    match effect(&rules, pr::VISIBLE, values, &domain) {
        Some(i) => expr::holds(&rules[i].value, values),
        None => expr::holds(&base_value(prj, key, t, pr::VISIBLE, None), values),
    }
}

/// The orange box with the number of rules of an element (Mock R48-1).
pub fn count_box(ui: &mut egui::Ui, n: usize) {
    if n == 0 {
        return;
    }
    let c = cs(ui).when;
    egui::Frame::new().stroke(Stroke::new(1.0, c)).corner_radius(3.0).inner_margin(egui::Margin::symmetric(4, 0)).show(ui, |ui| {
        ui.label(RichText::new(format!("{n}")).color(c).small());
    });
}

// ---------------------------------------------------------------- the overview of the rules

/// A line of the overview (Mock R48-5): the element it is on with its kind, the setting,
/// the condition (none: "otherwise"), the value, and a hint on it.
#[derive(Clone, Debug, PartialEq)]
pub struct OverviewLine {
    pub target: Target,
    pub element: String,
    pub kind: String,
    pub setting: String,
    pub field: String,
    pub when: Option<String>,
    pub value: String,
    pub hint: Option<(Note, String)>,
}

/// The overview of the rules of family `key` (Mock R48-5): per element and setting its
/// rules in the order of the properties and "otherwise" last, with the hints.
pub fn overview_lines(prj: &Project, key: &str) -> Vec<OverviewLine> {
    let dom = fr::domain(prj, key);
    let mut out = Vec::new();
    let bodies = families::bodies_of(prj, key);
    for (t, name) in fr::targets(prj, key) {
        let rules = fr::of(prj, key, &t);
        if rules.iter().all(|r| r.field == pr::VISIBLE && r.when.trim().is_empty()) {
            continue;
        }
        let kind = match &t {
            Target::Body(i) => bodies.get(*i).map(bodies::kind_text).unwrap_or_default(),
            Target::Connection(_) => tr("Connection").to_string(),
            Target::Group(_) => tr("Group").to_string(),
            Target::Element(d, _) => match d {
                Drawing::Schematic => tr("Schematic symbol").to_string(),
                Drawing::Plan => tr("Plan symbol").to_string(),
            },
            Target::Zero => tr("Zero point").to_string(),
            Target::LineStub(_) => tr("Plan symbol").to_string(),
        };
        let repeated = matches!(&t, Target::Body(i) if bodies.get(*i).is_some_and(|b| bodies::repeat_of(b) == bodies::Repeat::PerCount));
        for s in settings_of(&t, repeated) {
            let mine = on_field(&rules, s.field);
            if mine.is_empty() {
                continue;
            }
            let same: Vec<&Rule> = mine.iter().map(|(_, r)| *r).collect();
            let hints = pr::hints(&same, &dom);
            for (n, (_, r)) in mine.iter().enumerate() {
                let hint = hints.iter().find_map(|h| {
                    let text = fr::hint_text(h, n, &same)?;
                    let kind = match h {
                        pr::Hint::Invalid(..) | pr::Hint::NeverTrue(_) => Note::Error,
                        _ => Note::Warn,
                    };
                    Some((kind, text))
                });
                out.push(OverviewLine { target: t.clone(), element: families::translated(&name), kind: kind.clone(), setting: s.title.clone(), field: s.field.to_string(), when: Some(r.when.clone()), value: value_text(s.kind, &r.value), hint });
            }
            let base = base_value(prj, key, &t, s.field, None);
            out.push(OverviewLine { target: t.clone(), element: families::translated(&name), kind: kind.clone(), setting: s.title.clone(), field: s.field.to_string(), when: None, value: value_text(s.kind, &base), hint: None });
        }
    }
    out
}

/// The window "Overview of the rules" (Mock R48-5): filter by parameter and element, text
/// or table, per element its settings with their rules like program text; a click on a
/// line opens its setting; at the right the hints and where a parameter acts.
pub fn overview_window(ctx: &egui::Context, prj: &Project, key: &str, se: &mut SymbolEditor) {
    if !se.expert.overview {
        return;
    }
    let mut open = true;
    let vars = condition_vars(prj, key);
    let lines = overview_lines(prj, key);
    egui::Window::new(tr("Overview of the rules")).id(egui::Id::unique("symed_rules_overview")).open(&mut open).default_size([1100.0, 640.0]).resizable(true).show(ctx, |ui| {
        let (param, element, table) = &mut se.expert.overview_filter;
        ui.horizontal(|ui| {
            ui.label(tr("Parameter"));
            egui::ComboBox::from_id_salt("symed_overview_param").selected_text(if param.is_empty() { tr("all").to_string() } else { var_of(&vars, param).map_or_else(|| param.clone(), |v| v.shown.clone()) }).show_ui(ui, |ui| {
                ui.selectable_value(param, String::new(), tr("all"));
                for v in &vars {
                    ui.selectable_value(param, v.name.clone(), &v.shown);
                }
            });
            ui.label(tr("Element"));
            let mut names: Vec<String> = lines.iter().map(|l| l.element.clone()).collect();
            names.dedup();
            egui::ComboBox::from_id_salt("symed_overview_element").selected_text(if element.is_empty() { tr("all").to_string() } else { element.clone() }).show_ui(ui, |ui| {
                ui.selectable_value(element, String::new(), tr("all"));
                for n in &names {
                    ui.selectable_value(element, n.clone(), n);
                }
            });
            ui.selectable_value(table, false, tr("Text"));
            ui.selectable_value(table, true, tr("Table"));
        });
        ui.separator();
        let reads = |l: &OverviewLine, p: &str| p.is_empty() || l.when.as_deref().is_some_and(|w| expr::parse(w).is_ok_and(|e| e.names().iter().any(|n| var_of(&vars, n).is_some_and(|v| v.name == p) || value_of(&vars, n).is_some_and(|(v, _)| v.name == p))));
        let shown: Vec<&OverviewLine> = lines.iter().filter(|l| element.is_empty() || l.element == *element).filter(|l| param.is_empty() || lines.iter().any(|m| m.target == l.target && m.field == l.field && reads(m, param))).collect();
        let mut jump: Option<(Target, String)> = None;
        ui.horizontal_top(|ui| {
            let width = (ui.available_width() - 360.0).max(400.0);
            ui.vertical(|ui| {
                ui.set_width(width);
                egui::ScrollArea::vertical().id_salt("symed_overview_text").auto_shrink([false, false]).max_height(560.0).show(ui, |ui| {
                    if shown.is_empty() {
                        ui.weak(tr("No rules yet: a rule is put on a setting with \"when\" beside it in the properties."));
                    }
                    if *table {
                        overview_table(ui, prj, key, &vars, param);
                        return;
                    }
                    let mut last: Option<&Target> = None;
                    let mut last_setting = String::new();
                    for l in &shown {
                        if last != Some(&l.target) {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&l.element).strong().size(15.0));
                                ui.label(RichText::new(&l.kind).weak());
                            });
                            last = Some(&l.target);
                            last_setting.clear();
                        }
                        let r = ui.horizontal(|ui| {
                            let title = if last_setting == l.setting { String::new() } else { l.setting.clone() };
                            ui.add_sized([150.0, 18.0], egui::Label::new(RichText::new(title).monospace().weak()));
                            last_setting.clone_from(&l.setting);
                            match &l.when {
                                Some(w) => {
                                    rule_word(ui, tr("when"));
                                    condition(ui, &vars, w);
                                }
                                None => {
                                    rule_word(ui, tr("otherwise"));
                                }
                            }
                            ui.label("→");
                            // Review R51.1: a colour as its swatch with #rrggbb.
                            if let Some([r, g, b]) = pr::color(&l.value).filter(|_| l.field == pr::COLOR) {
                                swatch(ui, Color32::from_rgb(r, g, b));
                            }
                            ui.label(RichText::new(&l.value).monospace());
                            if let Some((kind, text)) = &l.hint {
                                let c = cs(ui);
                                let colour = if *kind == Note::Error { c.error_line } else { c.warn_line };
                                ui.label(RichText::new(format!("◀ {text}")).color(colour));
                            }
                        });
                        if r.response.interact(Sense::click()).on_hover_text(tr("A click opens this setting in the properties")).clicked() {
                            jump = Some((l.target.clone(), l.field.clone()));
                        }
                    }
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_width(340.0);
                ui.label(RichText::new(tr("Hints")).strong());
                let mut any = false;
                for l in lines.iter().filter(|l| l.hint.is_some()) {
                    let Some((kind, text)) = &l.hint else { continue };
                    any = true;
                    let w = l.when.as_deref().map(|w| condition_words(&vars, w)).unwrap_or_default();
                    note(ui, *kind, |ui| {
                        ui.add(egui::Label::new(format!("{} › {}: „{}“ – {}", l.element, l.setting, w, text)).wrap());
                        if ui.link(tr("To the rule")).clicked() {
                            jump = Some((l.target.clone(), l.field.clone()));
                        }
                    });
                }
                // Where each parameter acts (Mock R48-5: "Parameter USB: in 2 rules …").
                for v in &vars {
                    let at: Vec<String> = lines.iter().filter(|l| reads(l, &v.name) && !param.is_empty() && v.name == *param || reads(l, &v.name) && param.is_empty() && l.when.is_some()).map(|l| format!("{} › {}", l.element, l.setting)).collect();
                    if !at.is_empty() && (param.is_empty() || v.name == *param) {
                        any = true;
                        let mut at = at;
                        at.dedup();
                        note_text(ui, Note::Info, &tr_fmt!("Parameter {}: in {} rules ({})", v.shown, at.len(), at.join(", ")));
                    }
                }
                if !any {
                    ui.weak(tr("No hints."));
                }
            });
        });
        if let Some((t, field)) = jump {
            match &t {
                Target::Body(i) => {
                    se.set_bodies(vec![*i]);
                    se.connection = None;
                }
                Target::Connection(i) => {
                    se.connection = Some(*i);
                    se.set_bodies(Vec::new());
                }
                Target::Group(g) => se.expert.group = Some(g.clone()),
                Target::Zero => {
                    se.zero_chosen = true;
                    se.set_bodies(Vec::new());
                    se.connection = None;
                }
                Target::LineStub(i) => se.set_selection(vec![crate::app::symbol_editor::Hit::Pin(*i)]),
                Target::Element(..) => {}
            }
            // Where its kind is seen (B13): the model, the plan symbol for the line stub.
            {
                use openecraft_core::families::schema::ElementKind as K;
                se.view = match t.kind() {
                    K::Body | K::Connection | K::Zero => View::Model,
                    K::LineStub => View::Plan,
                    K::Drawn | K::Group => se.view,
                };
            }
            se.expert.open.insert(open_key(&t, &field));
            se.left_closed = false;
            // Review R51.2: "To the rule" opens the window of its rules, the overview stays.
            let base = base_value(prj, key, &t, &field, None);
            se.expert.draft = Some(Draft::of_field(prj, key, &t, &field, &base));
        }
    });
    se.expert.overview = open;
}

/// The view "Table" of the overview (Mock R48-5, 5): per element and setting what each
/// value of the parameter filtered makes of it.
fn overview_table(ui: &mut egui::Ui, prj: &Project, key: &str, vars: &[Var], param: &str) {
    let Some(v) = vars.iter().find(|v| v.name == param).or_else(|| vars.iter().find(|v| matches!(v.kind, VarKind::Choice { .. }))) else { return };
    let initial = families::initial(prj, key);
    let mut columns: Vec<(String, Values)> = Vec::new();
    let base = fr::values(prj, &initial);
    match &v.kind {
        VarKind::Choice { .. } => {
            let mut none = base.clone();
            for x in &v.values {
                none.insert(format!("{}={}", v.name, x), 0.0);
            }
            columns.push(("–".into(), none.clone()));
            for x in &v.values {
                let mut w = none.clone();
                w.insert(format!("{}={}", v.name, x), 1.0);
                columns.push((x.clone(), w));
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
    egui::Grid::new("symed_overview_table").striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
        ui.label("");
        for (title, _) in &columns {
            ui.label(RichText::new(title).strong());
        }
        ui.end_row();
        for (t, name) in fr::targets(prj, key) {
            let rules = fr::of(prj, key, &t);
            let repeated = matches!(&t, Target::Body(i) if bodies.get(*i).is_some_and(|b| bodies::repeat_of(b) == bodies::Repeat::PerCount));
            for s in settings_of(&t, repeated) {
                if on_field(&rules, s.field).is_empty() {
                    continue;
                }
                let base = base_value(prj, key, &t, s.field, None);
                let cells: Vec<String> = columns.iter().map(|(_, w)| match effect(&rules, s.field, w, &dom) {
                    Some(i) => value_text(s.kind, &rules[i].value),
                    None => value_text(s.kind, &base),
                }).collect();
                ui.label(format!("{} {}", families::translated(&name), s.title.trim_end_matches(" (mm)")));
                for c in cells {
                    ui.horizontal(|ui| {
                        if let Some([r, g, b]) = pr::color(&c).filter(|_| s.kind == Kind::Colour) {
                            swatch(ui, Color32::from_rgb(r, g, b));
                        }
                        ui.label(c);
                    });
                }
                ui.end_row();
            }
        }
    });
    ui.add_space(4.0);
    ui.label(RichText::new(tr_fmt!("View Table: what each value of {} makes of the settings", v.shown)).weak());
}

// ---------------------------------------------------------------- the levels

/// The sketch of what level `l` gives (Mock R48-7): a symbol, the cards of layers, rules.
fn level_sketch(ui: &mut egui::Ui, l: Level) {
    let c = cs(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 104.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
    let ink = ui.visuals().text_color();
    match l {
        Level::Basic => {
            let m = rect.center();
            let stroke = Stroke::new(2.0, ink);
            let pts: Vec<egui::Pos2> = (0..=16).map(|k| { let a = std::f32::consts::PI * k as f32 / 16.0; egui::pos2(m.x + 22.0 * a.cos(), m.y + 6.0 + 22.0 * a.sin()) }).collect();
            p.add(egui::Shape::line(pts, stroke));
            p.line_segment([egui::pos2(m.x - 22.0, m.y + 6.0), egui::pos2(m.x - 22.0, m.y - 26.0)], stroke);
            p.line_segment([egui::pos2(m.x + 22.0, m.y + 6.0), egui::pos2(m.x + 22.0, m.y - 26.0)], stroke);
            p.line_segment([egui::pos2(m.x, m.y + 28.0), egui::pos2(m.x, m.y - 26.0)], stroke);
        }
        Level::Advanced => {
            for (k, (text, violet)) in [("IP55", true), ("IP44", true), (tr("Base form"), false)].into_iter().enumerate() {
                let r = egui::Rect::from_min_size(egui::pos2(rect.left() + 40.0 + 8.0 * k as f32, rect.top() + 10.0 + 30.0 * k as f32), vec2(rect.width() - 100.0, 24.0));
                p.rect_stroke(r, 3.0, Stroke::new(if violet { 2.0 } else { 1.0 }, if violet { c.layer } else { ui.visuals().weak_text_color() }), egui::StrokeKind::Inside);
                p.text(r.left_center() + vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(12.0), ink);
            }
        }
        Level::Expert => {
            let font = egui::FontId::monospace(12.0);
            let lines = [
                vec![(tr("when").to_string(), c.when), ("Schutzart".to_string(), c.param), (" == IP55 → ".to_string(), ink), (tr("dark grey").to_string(), ink)],
                vec![(tr("when").to_string(), c.when), ("USB".to_string(), c.param), (format!(" == {} → ", tr("No")), ink), (tr("hidden").to_string(), ink)],
                vec![(tr("otherwise").to_string(), c.when), (" → ".to_string(), ink), (tr("white").to_string(), ink)],
            ];
            for (k, line) in lines.iter().enumerate() {
                let mut x = rect.left() + 12.0;
                let y = rect.top() + 20.0 + 28.0 * k as f32;
                for (text, colour) in line {
                    let g = p.layout_no_wrap(format!("{text} "), font.clone(), *colour);
                    let w = g.size().x;
                    if *colour == c.param {
                        p.rect_stroke(egui::Rect::from_min_size(egui::pos2(x - 2.0, y - 9.0), vec2(w, 18.0)), 3.0, Stroke::new(1.0, c.param), egui::StrokeKind::Inside);
                    }
                    p.galley(egui::pos2(x, y - 8.0), g, *colour);
                    x += w + 2.0;
                }
            }
        }
    }
}

/// What level `l` gives in a sentence (Mock R48-7).
pub fn level_sentence(l: Level) -> &'static str {
    match l {
        Level::Basic => tr_const!("A fixed symbol: draw it, done. No parameters."),
        Level::Advanced => tr_const!("Parameters with values. A layer per value at the right: choose the value, draw what is different there; deleting hides it there."),
        Level::Expert => tr_const!("Parameters as variables. Every setting of an element gets rules „when … → value“, as many as needed. No layers."),
    }
}

/// The three cards of the levels (Mock R48-7): a radio, the title, a sketch and a sentence
/// each; the one chosen framed.
pub fn level_cards(ui: &mut egui::Ui, level: &mut Level) {
    let c = cs(ui);
    ui.columns(3, |cols| {
        for (col, l) in cols.iter_mut().zip(Level::ALL) {
            let on = *level == l;
            let r = egui::Frame::new()
                .fill(if on { c.info_bg } else { Color32::TRANSPARENT })
                .stroke(Stroke::new(if on { 2.0 } else { 1.0 }, if on { c.info_line } else { col.visuals().widgets.noninteractive.bg_stroke.color }))
                .corner_radius(4.0)
                .inner_margin(10)
                .show(col, |ui| {
                    ui.set_min_height(230.0);
                    if ui.radio(on, RichText::new(tr(l.title())).strong().size(16.0)).clicked() {
                        *level = l;
                    }
                    ui.add_space(4.0);
                    level_sketch(ui, l);
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(RichText::new(tr(level_sentence(l))).weak()).wrap());
                });
            if r.response.interact(Sense::click()).clicked() {
                *level = l;
            }
        }
    });
}





#[cfg(test)]
mod tests;
