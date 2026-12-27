//! The marks of the rules beside the fields (review R61.5: a small sign beside every field, the
//! same at every level and in 2D and 3D) and the steps of the rule edited in its window for
//! Ctrl+Z and Ctrl+Y (review R61.7).

use super::*;

impl ExpertState {
    /// Takes back the last step of the rule in the window; `false` when it has none (the
    /// library's undo goes on then).
    pub fn undo_draft(&mut self) -> bool {
        match (self.draft.take(), self.steps.pop()) {
            (Some(now), Some(before)) => {
                self.again.push(now);
                self.draft = Some(before);
                true
            }
            (now, _) => {
                self.draft = now;
                false
            }
        }
    }

    /// Does the step taken back last again; `false` when there is none.
    pub fn redo_draft(&mut self) -> bool {
        match (self.draft.take(), self.again.pop()) {
            (Some(now), Some(next)) => {
                self.steps.push(now);
                self.draft = Some(next);
                true
            }
            (now, _) => {
                self.draft = now;
                false
            }
        }
    }

    /// After an undo or redo of the library: the rule in the window shows what the family
    /// says now (applied rules come and go with their steps).
    pub fn follow_library(&mut self, prj: &Project, key: &str) {
        self.steps.clear();
        self.again.clear();
        let Some(d) = self.draft.as_mut() else { return };
        let rules = fr::of(prj, key, &d.target);
        let found = match d.index {
            Some(i) => rules.get(i).filter(|r| r.field == d.field).map(|r| (i, r)),
            None => rules.iter().enumerate().find(|(_, r)| r.field == d.field && expr::same(&r.when, &d.when) && r.value == d.value),
        };
        match found {
            Some((i, r)) => {
                let (title, target) = (d.title.clone(), d.target.clone());
                *d = Draft { title, ..Draft::of(prj, key, &target, Some(i), r) };
            }
            None => d.index = None,
        }
    }

    /// Notes that the rule in the window went from `before` to the draft now: one step,
    /// unless the condition is still being typed (`typing`).
    pub(super) fn note_step(&mut self, before: Draft, typing: bool) {
        if self.draft.as_ref().is_none_or(|d| *d == before) {
            return;
        }
        if !(typing && self.typing) {
            self.steps.push(before);
            self.again.clear();
        }
        self.typing = typing;
    }

    /// The window is closed or moved on to another rule: its steps are gone.
    /// Opens rule `d` in the window (B23.5, review R52.10): a new rule begun and not applied
    /// stays as a draft of its setting, and comes back when that setting is opened again.
    pub fn open(&mut self, d: Draft) {
        if let Some(now) = self.draft.take() {
            if now.target == d.target && now.field == d.field {
                self.draft = Some(now);
                return;
            }
            if now.index.is_none() && !self.steps.is_empty() {
                self.kept.push(now);
            }
        }
        let back = self.kept.iter().position(|k| d.index.is_none() && k.target == d.target && k.field == d.field);
        self.draft = Some(back.map_or(d, |i| self.kept.remove(i)));
        self.forget_steps();
    }

    pub fn forget_steps(&mut self) {
        self.steps.clear();
        self.again.clear();
        self.typing = false;
    }
}

/// The id under which a mark of rules asks for the rule window of its field (review R61.5:
/// the mark stands beside every field, also where the window has no state at hand); the
/// editor opens it.
pub const RULE_REQUEST: &str = "symed_rule_request";
/// The id under which the editor tells the marks which field the rule window edits.
pub const RULE_EDITING: &str = "symed_rule_editing";
/// The id of the fields of the element shown that have their mark this frame (`rule_rows`
/// adds rows for the others).
pub(super) const MARKED: &str = "symed_rule_marked";

/// The field the rule window edits now, as the editor told the marks (`RULE_EDITING`).
pub(super) fn editing_field(ctx: &egui::Context) -> Option<(Target, String)> {
    ctx.data(|d| d.get_temp::<Option<(Target, String)>>(egui::Id::unique(RULE_EDITING))).flatten()
}

/// The mark of the rules of field `field` of `t` beside its field (review R61.5, B10.3): a click
/// opens its rules in the rule window (a new one where there is none), with rules it stands out.
pub fn field_mark(ui: &mut egui::Ui, prj: &Project, key: &str, t: &Target, field: &str, prim: Option<&Prim>) {
    // Review R61.8: where the layers show the rules (Advanced), what they show as a layer or a
    // hiding is not counted again.
    let rules = if super::bodies::shows_layers(prj, key) { fr::left_in_view(prj, key, t) } else { fr::of(prj, key, t) };
    let editing = editing_field(ui.ctx()).is_some_and(|(x, f)| x == *t && f == field);
    ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Vec<(Target, String)>>(egui::Id::unique(MARKED)).push((t.clone(), field.to_string())));
    if when_button(ui, (&cs(ui), &condition_vars(prj, key)), ("", &on_field(&rules, field)), editing).clicked() {
        let base = match (field, prim) {
            (pr::TEXT, Some(Prim::Text { text, .. })) => text.clone(),
            _ => base_value(prj, key, t, field, prim),
        };
        let d = Draft::of_field(prj, key, t, field, &base);
        ui.ctx().data_mut(|x| x.insert_temp(egui::Id::unique(RULE_REQUEST), Some(d)));
    }
}

/// At the start of a frame of the editor: the marks forget the fields marked before and learn
/// the field the rule window edits.
pub fn marks_frame(ctx: &egui::Context, st: &ExpertState) {
    let editing = st.draft.as_ref().map(|d| (d.target.clone(), d.field.clone()));
    ctx.data_mut(|d| {
        d.remove_temp::<Vec<(Target, String)>>(egui::Id::unique(MARKED));
        d.insert_temp(egui::Id::unique(RULE_EDITING), editing);
    });
}

/// The rule window asked for by a mark this frame ([`field_mark`]), taken.
pub fn rule_request(ctx: &egui::Context) -> Option<Draft> {
    ctx.data_mut(|d| d.remove_temp::<Option<Draft>>(egui::Id::unique(RULE_REQUEST))).flatten()
}

/// The settings of `t` with rules that have no row of their own above (Visible, Offset, …),
/// each as a row with its mark (review R61.5: the mark of the rules beside every field instead
/// of a row of buttons; B23.6: Advanced reaches the rule window as Expert does).
pub fn rule_rows(ui: &mut egui::Ui, prj: &Project, key: &str, t: &Target, prim: Option<&Prim>) {
    let marked = ui.ctx().data_mut(|d| d.remove_temp::<Vec<(Target, String)>>(egui::Id::unique(MARKED))).unwrap_or_default();
    let text = matches!(prim, Some(Prim::Text { .. }));
    let list: Vec<_> = settings_of(t, true)
        .into_iter()
        .filter(|s| (s.field != pr::TEXT || text) && openecraft_core::families::values::ruled_in_drawing(t, s.field) && !marked.iter().any(|(x, f)| x == t && f == s.field))
        .collect();
    if list.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.label(RichText::new(tr("Depends on the parameters")).strong()).on_hover_text(tr("A value that changes with the parameters: the mark beside a field opens its rules"));
    for s in list {
        openecraft_ui::fields::row_marked(ui, &s.title, "", 0.0, |ui| field_mark(ui, prj, key, t, s.field, prim), |_| {});
    }
    ui.ctx().data_mut(|d| d.remove_temp::<Vec<(Target, String)>>(egui::Id::unique(MARKED)));
}

/// The mark of the rules of a setting ([`openecraft_ui::fields::rule_mark`], review R61.5): it
/// opens the window of its rules `mine`, its tooltip names them ([`when_tip`]) with an example.
pub(super) fn when_button(ui: &mut egui::Ui, (_, vars): (&Colours, &[Var]), (_, mine): (&str, &[(usize, &Rule)]), editing: bool) -> egui::Response {
    openecraft_ui::fields::rule_mark(ui, mine.len(), editing).on_hover_text(format!("{}\n{}", when_tip(vars, mine), tr("For example: when the variant is Push button, then Visible: No – hidden there")))
}

