//! The zero point of a family and of its values (reviews R33.3, R43.7): where it lies, how it
//! is set, and the small menu of the tool *Pick zero point*.
use egui::{vec2, RichText};
use openecraft_core::families;
use openecraft_core::model::families::DeviceFamily;
use openecraft_core::model::Project;
use openecraft_i18n::{tr, tr_fmt};
use openecraft_ui::icons::{self, Icon};

/// The row of the zero point chosen in the structure (review R44.1): it is set on the
/// drawing area as with Points › Zero point.
pub fn zero_row_chosen(se: &mut super::SymbolEditor) {
    zero_tool(se, true);
    se.zero_chosen = true;
}

/// The tool Zero point switched on or off, by the ribbon, the key O or the structure, in 2D and
/// 3D: one choice at a time (B11.2; R61.9: what was chosen before is not chosen any more).
pub fn zero_tool(se: &mut super::SymbolEditor, on: bool) {
    se.zero_pick = on;
    if on {
        se.set_selection(Vec::new());
        se.set_tool(super::SymTool::Select);
        (se.connection, se.connection_tool) = (None, false);
        se.set_bodies(Vec::new());
    }
}

/// The zero point of family `key` for `value` (none: the base form): its own when it has
/// one, else that of the base form.
pub fn zero_shown(prj: &Project, key: &str, value: Option<&str>) -> [f32; 3] {
    let own = value.and_then(|v| families::zero_layers(prj, key).into_iter().find(|z| z.when.len() == 1 && z.when[0] == v).map(|z| z.zero));
    own.unwrap_or_else(|| families::zero_of(prj, key))
}

/// Family `f` with the zero point `at` for `value` (none: the base form); `None` as `at`
/// takes the value's own one away again. S10: the zero point for a value is a rule on its
/// place (`families::zero_edited`).
pub fn set_zero(prj: &Project, f: &mut DeviceFamily, value: Option<&str>, at: Option<[f32; 3]>) {
    match (value, at) {
        (None, Some(at)) => f.zero = at,
        (None, None) => f.zero = [0.0; 3],
        (Some(v), None) => families::zero_edited(prj, f, |list| list.retain(|z| !(z.when.len() == 1 && z.when[0] == v))),
        (Some(v), Some(at)) => families::zero_edited(prj, f, |list| match list.iter_mut().find(|z| z.when.len() == 1 && z.when[0] == v) {
            Some(z) => z.zero = at,
            None => list.push(openecraft_core::model::families::ZeroAt { when: vec![v.to_string()], zero: at }),
        }),
    }
}

/// The menu of the tool Pick zero point (review R38.2) over the 3D view at `corner`: what
/// a click on the model does, the zero point of family `k` typed as x, y, z with its
/// offset, back to 0 and the tool left (`picking`). Gives the family changed.
pub fn zero_menu(ctx: &egui::Context, corner: egui::Pos2, prj: &openecraft_core::model::Project, (k, value): (&str, Option<&str>), picking: &mut bool) -> Option<openecraft_core::model::families::DeviceFamily> {
    let f = families::get(prj, k)?;
    let mut zero = zero_shown(prj, k, value);
    let own_one = value.is_some_and(|v| families::zero_layers(prj, k).iter().any(|z| z.when == [v.to_string()]));
    let mut changed = false;
    let mut reset = false;
    egui::Area::new(egui::Id::unique("symed_zero_menu")).order(egui::Order::Foreground).fixed_pos(corner + vec2(8.0, 8.0)).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_max_width(260.0);
            ui.horizontal(|ui| {
                ui.strong(tr("Zero point"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::button(ui, Icon::Close, tr("Leave the tool (Esc)")).clicked() {
                        *picking = false;
                    }
                });
            });
            // Of the value edited (review R43.7): only with it, the base form keeps its own.
            if let Some(v) = value {
                let name = families::options(prj, k).into_iter().find(|(_, o)| o.key == v).map_or_else(|| v.to_string(), |(f, o)| families::name_of(f, &o.name));
                ui.add(egui::Label::new(RichText::new(if own_one { tr_fmt!("Only with {}: a zero point of its own", name) } else { tr_fmt!("Only with {}: the zero point of the base form so far; a click gives the value one of its own", name) })).wrap());
            }
            ui.add(egui::Label::new(RichText::new(tr("Click on the model: near a corner, the middle of an edge or of a face it snaps there (a ring shows the point). Or type where it lies, from the zero point so far:")).weak()).wrap());
            // The fields of a place from the field set (B9.3), as everywhere.
            let mut at = zero.map(f64::from);
            if openecraft_ui::fields::vector(ui, &mut at, &["x", "y", "z"], &openecraft_ui::fields::Number { decimals: 1, step: 0.25, ..Default::default() }) {
                zero = at.map(|v| v as f32);
                changed = true;
            }
            ui.add(egui::Label::new(RichText::new(tr("x to the right, y up, z out of the wall; it sits at the face of the wall and sets where the device lies in it")).weak()).wrap());
            ui.horizontal(|ui| {
                if ui.add_enabled(if value.is_some() { own_one } else { zero != [0.0; 3] }, egui::Button::new(tr("Reset"))).on_hover_text(if value.is_some() { tr("The value takes the zero point of the base form again") } else { tr("The zero point at the origin of the bodies") }).clicked() {
                    zero = [0.0; 3];
                    changed = true;
                    reset = true;
                }
                if ui.button(tr("Done")).clicked() {
                    *picking = false;
                }
            });
        });
    });
    changed.then(|| {
        let mut own = families::editable(f);
        set_zero(prj, &mut own, value, (!reset || value.is_none()).then_some(zero));
        own
    })
}
