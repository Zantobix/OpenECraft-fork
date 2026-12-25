//! The change of level down from Expert (Mock R48-8 right, reviews R49.11, R51.16; B18.5):
//! its dialog and the picture of what stays and what is read only.

use super::*;

/// The dialog of a change of level down from Expert (Mock R48-8 right, review R51.16): the
/// rules of one value become layers again, those without a layer are listed with why, and
/// what is to become of them.
pub fn level_dialog(ctx: &egui::Context, prj: &Project, key: &str, st: &mut ExpertState, edits: &mut Vec<Edit>) {
    let Some(to) = st.switching else { return };
    let title = match to {
        Level::Basic => tr("Switch to Basic"),
        _ => tr("Switch to Advanced"),
    };
    // B18: the one frame; "Switch over" applies, nothing entered is lost by closing.
    let frame = crate::app::dialog::Frame::new("symed_level_dialog", RichText::new(title).strong()).apply(tr_const!("Switch over"), true).width(760.0).resizable();
    let vars = condition_vars(prj, key);
    let out = frame.show(ctx, |ui| {
        let list = st.switch_list.clone();
        // B18.5 (review R49.11, Mock R48-8): what stays and what is read only, as a picture.
        level_picture(ui, level_counts(prj, key, list.len()), st.drop_rules);
        ui.add_space(6.0);
        if list.is_empty() {
            note_text(ui, Note::Info, tr("Every rule can be shown as a layer: nothing changes."));
        } else {
            note_text(ui, Note::Warn, &tr_fmt!("{} rules cannot be shown as a layer:", list.len()));
            let rule_width = (ui.available_width() - 260.0).max(240.0);
            egui::Grid::new("symed_level_to_advanced").striped(true).num_columns(2).min_col_width(240.0).spacing([12.0, 5.0]).show(ui, |ui| {
                ui.label(RichText::new(tr("Rule")).strong());
                ui.label(RichText::new(tr("why not")).strong());
                ui.end_row();
                for (text, _, rule, why) in &list {
                    // The rule as the overview draws it (B22.4): its words and its parameters
                    // in their colours, with a lock while it is kept read only.
                    ui.horizontal_wrapped(|ui| {
                        ui.set_width(rule_width);
                        let lock = if st.drop_rules { openecraft_ui::icons::Icon::Delete } else { openecraft_ui::icons::Icon::Lock };
                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        openecraft_ui::icons::paint(ui.painter(), r, lock, cs(ui).warn_line);
                        ui.label(format!("{text}:"));
                        rule_word(ui, tr("when"));
                        condition(ui, &vars, &rule.when);
                        ui.label("→");
                        ui.label(RichText::new(&rule.value).monospace());
                    });
                    ui.label(why);
                    ui.end_row();
                }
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
    });
    if out == crate::app::dialog::Framed::Applied {
        if st.drop_rules {
            // From the last of a target on, so that the indexes of the others stay.
            let mut gone: Vec<(Target, usize)> = st.switch_list.clone().into_iter().filter_map(|(_, t, r, _)| fr::of(prj, key, &t).iter().position(|x| *x == r).map(|i| (t, i))).collect();
            gone.sort_by_key(|(_, i)| std::cmp::Reverse(*i));
            for (t, i) in gone {
                edits.push(Edit::Rule(t, Some(i), None));
            }
        }
        edits.push(Edit::Level(to));
    }
    if out != crate::app::dialog::Framed::Open {
        st.switching = None;
        st.drop_rules = false;
    }
}

/// How many rules of family `key` become layers again when the level goes down to Advanced and
/// how many of them (`kept`) have no layer (B18.5).
pub fn level_counts(prj: &Project, key: &str, kept: usize) -> (usize, usize) {
    let all: usize = fr::targets(prj, key).iter().map(|(t, _)| fr::of(prj, key, t).iter().filter(|r| !r.when.trim().is_empty()).count()).sum();
    (all.saturating_sub(kept), kept)
}

/// The picture of a change of level down (B18.5, review R49.11: "bitte auch so grafisch"): at
/// the left what becomes layer cards again and stays editable, at the right what stays a rule,
/// read only with a lock (or is deleted, `drop`).
pub fn level_picture(ui: &mut egui::Ui, (layers, kept): (usize, usize), drop: bool) {
    let c = cs(ui);
    let half = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).max(160.0);
    ui.horizontal_top(|ui| {
        let boxed = |ui: &mut egui::Ui, line: Color32, icon: openecraft_ui::icons::Icon, n: usize, what: String| {
            egui::Frame::new().stroke(Stroke::new(2.0, line)).corner_radius(4.0).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                ui.set_width(half - 24.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                    openecraft_ui::icons::paint(ui.painter(), r, icon, line);
                    ui.label(RichText::new(n.to_string()).strong().size(22.0).color(line));
                    ui.add(egui::Label::new(what).wrap());
                });
            });
        };
        boxed(ui, openecraft_ui::style::rgb(super::marks::CHANGED), openecraft_ui::icons::Icon::Layer, layers, tr("rules become layer cards again: editable in Advanced").to_string());
        let (icon, what) = if drop { (openecraft_ui::icons::Icon::Delete, tr("rules are deleted (Undo takes it back)")) } else { (openecraft_ui::icons::Icon::Lock, tr("rules stay rules: read only in Advanced, with a lock")) };
        boxed(ui, if kept == 0 { ui.visuals().weak_text_color() } else { c.warn_line }, icon, kept, what.to_string());
    });
}
