use super::*;

fn width_in(pane: f32, draw: impl Fn(&mut egui::Ui)) -> f32 {
    let ctx = egui::Context::default();
    let mut used = 0.0;
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() }, |ui| {
        ui.allocate_ui(egui::vec2(pane, 600.0), |ui| {
            ui.set_max_width(pane);
            draw(ui);
            used = ui.min_rect().width();
        });
    })
    .drop_without_applying_deltas();
    used
}

#[test]
fn the_header_and_the_parameters_of_a_family_fit_a_narrow_pane() {
    // Review R33.5 / R33.10: the button Edit and the name of the number were cut off.
    let prj = Project::default();
    let lib = Project::default();
    let pane = 220.0;
    assert!(width_in(pane, |ui| {
        family_header(ui, &prj, &lib, "socket.schuko");
    }) <= pane + 0.5);
    let c = families::initial(&prj, "socket.schuko");
    assert!(width_in(pane, |ui| {
        choice_buttons(ui, &prj, &c);
    }) <= pane + 0.5);
}
