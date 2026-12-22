use super::*;

/// The groups `titles` (each 200 pixels wide) drawn in a row `width` wide for some frames;
/// gives the ones folded in the last frame.
fn folded_in(width: f32, titles: &[&str]) -> Vec<String> {
    let ctx = egui::Context::default();
    let id = egui::Id::unique("fold_test");
    let mut folded = Vec::new();
    for _ in 0..4 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 300.0))), ..Default::default() };
        ctx.run_ui(input, |ui| {
            ui.horizontal_top(|ui| {
                let mut fold = Fold::new(ui, id, ui.available_width());
                folded = titles.iter().filter(|t| fold.folded(t)).map(|t| t.to_string()).collect();
                for t in titles {
                    fold.group(ui, Icon::Help, t, |ui| {
                        ui.allocate_exact_size(egui::vec2(200.0, 40.0), egui::Sense::hover());
                    });
                }
                fold.finish(ui);
            });
        })
        .drop_without_applying_deltas();
    }
    folded
}

#[test]
fn groups_of_a_ribbon_of_its_own_fold_from_the_right_when_the_row_is_too_narrow() {
    // Review R56.11: at 1280 pixels the last groups of the symbol editor were cut off; they
    // fold into one button each as those of the main ribbon, the right ones first.
    let titles = ["A", "B", "C", "D", "E"];
    assert!(folded_in(1400.0, &titles).is_empty());
    let narrow = folded_in(700.0, &titles);
    assert!(!narrow.is_empty() && narrow.contains(&"E".to_string()) && !narrow.contains(&"A".to_string()), "{narrow:?}");
    assert!(folded_in(500.0, &titles).len() > narrow.len());
}
