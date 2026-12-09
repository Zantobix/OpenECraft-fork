use super::*;
// uses of the module
use super::super::App;
use openecraft_core::symbols::{self};
use egui::vec2;

#[test]
fn a_symbol_made_from_a_picture_is_shown_whole() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    // The canvas was zoomed in and panned elsewhere before.
    (app.symed.zoom, app.symed.pan) = (40.0, vec2(300.0, -200.0));
    let svg = r#"<svg viewBox="0 0 20 10"><rect x="0" y="0" width="20" height="10" fill="none" stroke="black"/></svg>"#;
    app.symbol_image_loaded(&ctx, "board.svg", svg.as_bytes());
    let se = &app.symed;
    // Made in the library of the user and opened in the editor.
    let Doc::Symbol(key) = &se.doc else { panic!("no symbol opened") };
    let u = app.library.prj.symbols.iter().find(|u| &u.key == key).expect("in the library");
    let b = symbols::bounds_of(&u.prims, u.pins.iter().map(|pin| pin.pos));
    for q in [b.min, b.max] {
        let s = CANVAS / 2.0 + se.pan + vec2(q.x, q.y) * se.zoom;
        assert!((0.0..=CANVAS.x).contains(&s.x) && (0.0..=CANVAS.y).contains(&s.y), "{q:?} at {s:?}");
    }
    assert!((b.max.x - b.min.x) * se.zoom > CANVAS.x / 2.0);
}

#[test]
fn looking_at_a_family_with_a_number_changes_nothing() {
    // Review R33: opening the socket outlet showed "not saved" at once, the folder of the
    // number wrote its range (left open in the data) every frame.
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    for (row, view) in [(Row::Family, View::Schematic), (Row::Base, View::Plan), (Row::Base, View::Schematic), (Row::Base, View::Model)] {
        app.symed.doc = Doc::Family("socket.schuko".into());
        (app.symed.row, app.symed.view) = (row.clone(), view);
        for _ in 0..3 {
            ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1600.0, 1000.0))), ..Default::default() }, |ui| app.symbol_editor_pane(ui)).drop_without_applying_deltas();
        }
        assert!(!app.library.unsaved(), "{row:?} {view:?}");
    }
}
