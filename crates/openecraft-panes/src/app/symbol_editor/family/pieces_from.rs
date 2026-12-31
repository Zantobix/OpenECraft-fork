//! O30 (concept 0.2, Mock e43): a body is there from a number of pieces on; O22 (Mock e41): the
//! bodies arranged by their condition, a group's condition with them.

use super::*;
use openecraft_parts::bodies::Body;

/// The number of pieces body `b` of family `key` is there from (1: always), read as Advanced
/// shows it: a family that keeps rules (a built-in one) stores it as a rule on "visible".
pub fn shown(prj: &Project, key: &str, b: &Body) -> u32 {
    openecraft_parts::bodies::shown_from(&openecraft_core::families::rules::view(prj, key, b).when, families::COUNT_PARAMETER).max(1)
}

/// Shows body `b` of family `key` from `n` pieces on (1: always).
pub fn set(prj: &Project, key: &str, b: &mut Body, n: u32) {
    let mut view = openecraft_core::families::rules::view(prj, key, b);
    openecraft_parts::bodies::set_shown_from(&mut view.when, families::COUNT_PARAMETER, n);
    *b = view;
}

/// The row "Show from … pieces" of body `b` in a family of `max` pieces at most (a term
/// count>=n of its condition, as Expert writes it); whether it changed.
pub fn row(ui: &mut egui::Ui, prj: &Project, key: &str, b: &mut Body, max: u32) -> bool {
    let mut from = i64::from(shown(prj, key, b));
    let changed = openecraft_ui::fields::row(ui, tr("Show from"), tr("The body is there only from this number of pieces on (1: always)"), |ui| {
        ui.horizontal(|ui| {
            let r = openecraft_ui::fields::integer(ui, &mut from, Some(1), Some(i64::from(max)));
            ui.label(tr("pieces"));
            r
        })
        .inner
    });
    if changed {
        set(prj, key, b, u32::try_from(from).unwrap_or(1));
    }
    changed
}

/// The terms of condition `when` the row "Show from" does not show already, in a family of `max`
/// pieces at most (R63.3: "Visible when count >= 2" stood under it again, in English).
pub fn besides(when: &[String], max: u32) -> Vec<String> {
    when.iter().filter(|t| max <= 1 || openecraft_parts::bodies::shown_from(std::slice::from_ref(*t), families::COUNT_PARAMETER) == 0).cloned().collect()
}

/// `bodies` with the condition of their group added where the groups are no sections of their
/// own (not `arranged` by groups), in their order.
pub fn keyed<T>(bodies: &[openecraft_parts::bodies::Body], groups: &[(T, openecraft_core::model::families::BodyGroup)], arranged: bool) -> Vec<openecraft_parts::bodies::Body> {
    bodies
        .iter()
        .map(|b| {
            let mut b = b.clone();
            if let Some((_, g)) = groups.iter().find(|(_, g)| !arranged && g.key == b.group) {
                let more: Vec<String> = g.when.iter().filter(|t| !b.when.contains(t)).cloned().collect();
                b.when.extend(more);
            }
            b
        })
        .collect()
}
