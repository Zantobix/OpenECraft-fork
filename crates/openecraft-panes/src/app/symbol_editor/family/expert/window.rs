//! The window of the rules of a setting (Mock R48-3, review R50.8; split off for U17).

use super::*;

/// The window of the rules of a setting (Mock R48-3, review R50.8): opened by "when n" at
/// the setting, movable. At the left all rules of the setting with the one in effect, the
/// base value ("otherwise") and "+ Rule"; in the middle the rule chosen: "when all / one of
/// these conditions hold", a line per condition, groups in brackets as deep as wanted,
/// always beside them the condition as text (`&&`, `||`, `!`), "then" the value; the rule as
/// a sentence; at the right the help.
#[allow(clippy::too_many_lines)]
///
/// `single`: opened in Advanced (B23.6), the same window for rules of one condition (one
/// value of one parameter); a rule that says more is seen there only.
pub fn rule_window(ctx: &egui::Context, prj: &Project, key: &str, values: &Values, st: &mut ExpertState, edits: &mut Vec<Edit>, single: bool) {
    let Some(mut d) = st.draft.take() else { return };
    let vars = condition_vars(prj, key);
    if single && d.lines.is_empty() && d.when.trim().is_empty() && !vars.is_empty() {
        d.lines.push(Line::One(new_block(&vars)));
        d.text = false;
        d.when = d.written(&vars);
    }
    let editable = !single || one_condition(&d);
    let start = d.clone();
    let mut typed = false;
    let mut moved_on = false;
    let domain = fr::domain(prj, key);
    let mut done = false;
    let setting = settings_of(&d.target, true).into_iter().find(|s| s.field == d.field);
    let kind = setting.as_ref().map_or(Kind::Text, |s| s.kind);
    let rules = fr::of(prj, key, &d.target);
    let mine: Vec<(usize, Rule)> = on_field(&rules, &d.field).into_iter().map(|(i, r)| (i, r.clone())).collect();
    let won = effect(&rules, &d.field, values, &domain);
    let base = base_value(prj, key, &d.target, &d.field, None);
    let mut switch: Option<Draft> = None;
    let readable = d.when.trim().is_empty() || expr::parse(&d.when).is_ok();
    let pending = readable && editable && draft_changed(&mine, &d);
    // B18, R53.15: the one frame; closed with the rule not applied it asks first. Apply keeps
    // the window open for the next rule; Enter stays with the fields of the conditions.
    let frame = crate::app::dialog::Frame::new("symed_rule_window", RichText::new(&d.title).strong()).apply(tr_const!("Apply"), pending).entries(pending).width(1100.0).resizable().no_enter();
    let out = frame.show(ctx, |ui| {
        let changed = |d: &Draft| draft_changed(&mine, d);
        ui.horizontal_top(|ui| {
            // All rules of the setting (review R50.8).
            ui.vertical(|ui| {
                ui.set_width(250.0);
                ui.label(RichText::new(tr("The rules of this setting")).strong());
                ui.label(RichText::new(tr("the most exact that holds applies")).weak());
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
                    if let Some(v) = base_editor(ui, (&d.target, d.field.as_str(), kind), &base, ("window", 0), (&value_names(&vars, &d.target, &d.field), &vars)) {
                        set_base(prj, key, &d.target, &d.field, &v, edits);
                    }
                });
                if ui.link(tr("+ Rule")).on_hover_text(tr("A new rule on this setting")).clicked() {
                    switch = Some(Draft::of(prj, key, &d.target, None, &Rule::new(&d.field, "", &first_value(kind, &base))));
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                // Review R57.1: the middle fills the width the window is dragged to.
                ui.set_width((ui.available_width() - RULE_HELP_WIDTH - 2.0 * ui.spacing().item_spacing.x - 8.0).max(360.0));
                let before = d.clone();
                // Review R51.5: the condition is clicked or written, one of the two shown.
                let clickable = blocks_of(&vars, &d.when).is_some();
                ui.horizontal(|ui| {
                    rule_word(ui, tr("when"));
                    ui.add_space(8.0);
                    if single {
                        return;
                    }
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
                if !editable {
                    // B23.6: a rule of Expert is read in Advanced, not changed.
                    ui.horizontal_wrapped(|ui| condition(ui, &vars, &d.when));
                    note_text(ui, Note::Warn, tr("Rules are edited in Expert; here they are seen only"));
                } else if d.text {
                    // Review R57.5: written with the names and values in the language shown, kept
                    // as the family stores them.
                    let kept = ui.scope_id().with("when_shown");
                    let mut text = ui.data(|dt| dt.get_temp::<String>(kept)).filter(|t| stored_condition(&vars, t) == d.when).unwrap_or_else(|| shown_condition(&vars, &d.when));
                    let r = ui.add(egui::TextEdit::multiline(&mut text).code_editor().desired_rows(2).desired_width(f32::INFINITY).hint_text(tr("always")));
                    typed = r.has_focus();
                    if r.changed() {
                        d.when = stored_condition(&vars, &text);
                        if let Some((all, lines)) = blocks_of(&vars, &d.when) {
                            d.all = all;
                            d.lines = lines;
                        }
                    }
                    ui.data_mut(|dt| dt.insert_temp(kept, text.clone()));
                    ui.label(RichText::new(tr("&& and · || or · ! not · brackets ( ) · comparisons == != < <= > >=")).weak());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(tr("Names:")).weak());
                        for v in &vars {
                            let name = if matches!(v.kind, VarKind::Number { .. }) { "count".to_string() } else { fr::written_name(&v.shown) };
                            if ui.small_button(&name).on_hover_text(tr("Write it into the condition")).clicked() {
                                let sep = if text.trim().is_empty() || text.ends_with(' ') || text.ends_with('(') || text.ends_with('!') { "" } else { " " };
                                let more = format!("{text}{sep}{name}");
                                d.when = stored_condition(&vars, &more);
                                ui.data_mut(|dt| dt.insert_temp(kept, more));
                            }
                        }
                    });
                    if let Err(e) = expr::parse(&d.when).map(|_| ()).or_else(|e| if d.when.trim().is_empty() { Ok(()) } else { Err(e) }) {
                        note_text(ui, Note::Error, &tr_fmt!("Mistake in the condition: {}", fr::message(&e)));
                    }
                } else {
                    let Draft { all, lines, .. } = &mut d;
                    lines_ui(ui, &vars, (all, lines), ui.make_persistent_id("symed_rule_line"), single);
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
                    if let Some(v) = draft_value(ui, kind, &shown_formula(&vars, kind, &d.value), &value_names(&vars, &d.target, &d.field)).map(|v| stored_formula(&vars, kind, &v)) {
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
                if readable && changed(&d) {
                    ui.label(RichText::new(tr("not applied yet")).weak());
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_width(RULE_HELP_WIDTH);
                rule_help(ui);
            });
        });
        // Another rule chosen: the one edited is applied first where it can be read.
        if let Some(next) = switch.take() {
            if readable && editable && changed(&d) && d.index.is_some() {
                edits.push(Edit::Rule(d.target.clone(), d.index, Some(Rule::new(&d.field, d.when.trim(), &d.value))));
            }
            let left = std::mem::replace(&mut d, next);
            if left.index.is_none() {
                st.kept.push(left);
            }
            moved_on = true;
        }
    });
    if out == crate::app::dialog::Framed::Applied && editable {
        edits.push(Edit::Rule(d.target.clone(), d.index, Some(Rule::new(&d.field, d.when.trim(), &d.value))));
        if d.index.is_none() {
            d.index = Some(rules.len());
        }
        // Applied, the rule is a step of the library: Ctrl+Z takes it back there.
        moved_on = true;
    }
    if out != crate::app::dialog::Framed::Closed && !done {
        st.draft = Some(d);
        if moved_on {
            st.forget_steps();
        } else {
            st.note_step(start, typed);
        }
    } else {
        st.forget_steps();
    }
}

/// "when" as a rule starts in the language shown.
fn said_when() -> String {
    tr("when").to_string()
}

