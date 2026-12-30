//! O30 (concept 0.2, Mock e43): a body is there from a number of pieces on; O22 (Mock e41): the
//! bodies arranged by their condition, a group's condition with them.

use super::*;

/// The row "Show from … pieces" of the body with condition `when` in a family of `max` pieces at
/// most (a term count>=n of its condition, as Expert writes it); whether it changed.
pub fn row(ui: &mut egui::Ui, when: &mut Vec<String>, max: u32) -> bool {
    let count = families::COUNT_PARAMETER;
    let mut from = i64::from(openecraft_parts::bodies::shown_from(when, count).max(1));
    let changed = openecraft_ui::fields::row(ui, tr("Show from"), tr("The body is there only from this number of pieces on (1: always)"), |ui| {
        ui.horizontal(|ui| {
            let r = openecraft_ui::fields::integer(ui, &mut from, Some(1), Some(i64::from(max)));
            ui.label(tr("pieces"));
            r
        })
        .inner
    });
    if changed {
        openecraft_parts::bodies::set_shown_from(when, count, u32::try_from(from).unwrap_or(1));
    }
    changed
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
