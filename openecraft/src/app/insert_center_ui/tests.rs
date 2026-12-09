use super::*;
// uses of the module

fn list_frame(ctx: &egui::Context, offset: f32, count: usize) -> (Vec<(usize, egui::Id, f32)>, f32) {
    let mut rows = Vec::new();
    let mut content_height = 0.0;
    let mut output = ctx.run_ui(egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 240.0))),
        ..Default::default()
    }, |ui| {
        rows.clear();
        let output = egui::ScrollArea::vertical().vertical_scroll_offset(offset).show(ui, |ui| {
            visible_rows(ui, 26.0, count, |ui, index| {
                let response = ui.button(index.to_string());
                rows.push((index, response.id, response.rect.top()));
            });
        });
        content_height = output.content_size.y;
    });
    output.textures_delta.clear();
    (rows, content_height)
}

#[test]
fn long_lists_create_only_visible_widgets_and_keep_the_full_scroll_range() {
    let ctx = egui::Context::default();
    let (top, height) = list_frame(&ctx, 0.0, 50_000);
    assert!(!top.is_empty() && top.len() < 12, "{} widgets", top.len());
    assert_eq!(top[0].0, 0);
    assert!(height > 1_000_000.0);
    let (middle, _) = list_frame(&ctx, 100_000.0, 50_000);
    assert!(!middle.is_empty() && middle.len() < 12);
    assert!(middle[0].0 > 3_000);
    let (last, _) = list_frame(&ctx, height, 50_000);
    assert_eq!(last.last().unwrap().0, 49_999);
    assert!(last.len() < 12);
    assert!(list_frame(&ctx, 0.0, 0).0.is_empty());
}

#[test]
fn scrolling_preserves_widget_identity_and_row_pitch() {
    let ctx = egui::Context::default();
    let (before, _) = list_frame(&ctx, 0.0, 100);
    let (after, _) = list_frame(&ctx, 29.0, 100);
    let common = before.iter().find(|a| after.iter().any(|b| b.0 == a.0)).unwrap();
    let shifted = after.iter().find(|row| row.0 == common.0).unwrap();
    assert_eq!(common.1, shifted.1, "scrolling must not transfer focus to another entry");
    assert!((common.2 - shifted.2 - 29.0).abs() < 0.1);
    for pair in after.windows(2) {
        assert!((pair[1].2 - pair[0].2 - 29.0).abs() < 0.1);
    }
}

/// The editor with an empty project.
fn app() -> App {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx));
    app.session = crate::session::Session::new(Project::default(), None);
    app.closed = false;
    app
}

#[test]
fn every_variant_and_preset_of_a_family_is_placed_and_stays_shown() {
    // R30.5: the fourth variant chosen, the family vanished from the Insert center.
    let mut app = app();
    app.insert_entry(Entry::Family("socket.schuko".into()));
    for v in ["1", "2", "3", "4", "1"] {
        let c = app.family_being_placed().cloned().unwrap_or_else(|| panic!("before variant {v}"));
        app.arm_family(openecraft_core::model::families::FamilyChoice { variant: v.into(), ..c });
        let now = app.family_being_placed().unwrap_or_else(|| panic!("variant {v} not shown"));
        assert_eq!(now.variant, v);
    }
    // With options, and from a preset.
    let c = app.family_being_placed().cloned().unwrap();
    app.arm_family(openecraft_core::model::families::FamilyChoice { variant: "4".into(), options: vec!["ip55".into(), "usb".into(), "surface".into()], ..c });
    assert_eq!(app.editor.place_part.as_deref(), Some("GEN.SOCKET-F-IP55-LID-USB-4X-AP"));
    app.insert_entry(Entry::Preset("socket.schuko".into(), "outdoor".into()));
    let c = app.family_being_placed().unwrap();
    assert_eq!(c.options, ["ip55", "surface"]);
}

#[test]
fn a_family_in_the_list_shows_its_parameters_under_its_name() {
    let app = app();
    let (_, about, _) = app.entry_texts(&Entry::Family("socket.schuko".into())).unwrap();
    assert_eq!(about, openecraft_core::families::summary(&app.session.prj, "socket.schuko"));
    // The parameters, not the names of the old variants.
    assert!(about.contains(" · ") && about.contains("1–4") && !about.contains("Double"), "{about}");
}
