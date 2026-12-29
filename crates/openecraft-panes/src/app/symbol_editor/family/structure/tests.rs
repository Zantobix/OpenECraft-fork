use super::*;

#[test]
fn the_structure_lists_the_stack_top_first_section_by_section() {
    // B7.1, R53.13: what lies over the others first, so a body that cuts away cuts what is
    // listed under it; a section comes where its highest element lies, an empty one last.
    let mut sections = vec![("always", vec![0, 3]), ("group", vec![]), ("IP55", vec![1, 2]), ("USB", vec![4])];
    sections_in_stack_order(&mut sections, |s| &mut s.1);
    assert_eq!(sections, vec![("USB", vec![4]), ("always", vec![3, 0]), ("IP55", vec![2, 1]), ("group", vec![])]);
}

#[test]
fn an_element_chosen_in_the_list_is_brought_into_view() {
    // B11.2, R53.8: the drawing area moves only where the element is not seen.
    use openecraft_core::geom::p;
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0));
    let near = Reveal { min: p(-1.0, -1.0), max: p(1.0, 1.0) };
    assert_eq!(pan_to(rect, 10.0, egui::Vec2::ZERO, near), egui::Vec2::ZERO, "seen: no move");
    let far = Reveal { min: p(99.0, 9.0), max: p(101.0, 11.0) };
    let pan = pan_to(rect, 10.0, egui::Vec2::ZERO, far);
    assert_eq!(pan, egui::vec2(-1000.0, -100.0), "in the middle");
    assert_eq!(pan_to(rect, 10.0, pan, far), pan, "then seen");
}

#[test]
fn a_section_folds_away_by_its_head_and_opens_again() {
    // B7.2, R53.12: in 2D as in 3D.
    let ctx = egui::Context::default();
    let mut open = true;
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        open = head(ui, "list", "g", RichText::new("Group"), |ui, t| ui.label(t)).1;
    });
    out.textures_delta.clear();
    assert!(open, "open at first");
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("list", "folded", "g")), true));
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        assert!(folded(ui, "list", "g"));
        open = head(ui, "list", "g", RichText::new("Group"), |ui, t| ui.label(t)).1;
    });
    out.textures_delta.clear();
    assert!(!open, "folded away");
}

#[test]
fn a_row_shows_the_same_parts_in_2d_and_3d_and_every_section_folds() {
    // B11.1, B11.3: one row for an element, a body, a connection point and the zero point;
    // the sections Connections and Placed from fold away like the others (P6).
    let ctx = egui::Context::default();
    let mut l = Line::new(Glyph::Connection, "Connection point L");
    l.marks.push(Chip::new("set", super::super::bodies::Tag::Repeat).tip("placed"));
    l.rules = Some(2);
    l.grip = true;
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        let r = line(ui, &l);
        assert!(r.grip.is_some(), "a grip where it can be dragged");
        assert!(r.row.rect.width() >= r.name.rect.width());
        assert!(plain_head(ui, "list", "Connections", ""), "open at first");
    });
    out.textures_delta.clear();
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("list", "folded", "Connections")), true));
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| assert!(!plain_head(ui, "list", "Connections", "")));
    out.textures_delta.clear();
    assert!(found("", "Box", "") && found("bo", "Box", "") && found("lid", "Deckel", "lid") && !found("z", "Box", "b"));
}

#[test]
fn the_line_above_the_list_wraps_and_never_widens_a_narrow_pane() {
    // Seen on the photo of the 2D structure: "New group" stood beyond the edge of the pane and
    // widened it, so the marks at the right of the rows were cut.
    let ctx = egui::Context::default();
    for w in (240..=480).step_by(8) {
        let w = w as f32;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.allocate_ui(egui::vec2(w, 200.0), |ui| {
                ui.set_max_width(w);
                filter_bar(ui, "narrow", &[Filter::All, Filter::Value, Filter::Conditioned], Some((false, "")));
                assert!(ui.min_rect().width() <= w + 0.5, "{} in {w}", ui.min_rect().width());
            });
        });
        out.textures_delta.clear();
    }
}

#[test]
fn open_all_and_fold_all_away_reach_every_head_of_the_list_once() {
    // Review R55.11: the line above the list folds every section and group away or opens them,
    // the same in 2D and 3D (one head for both); the next frame each keeps its own state again.
    let ctx = egui::Context::default();
    let frame = |set: Option<bool>| {
        let mut open = Vec::new();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            filter_bar(ui, "all", &[Filter::All], None);
            if let Some(shut) = set {
                ui.data_mut(|d| d.insert_temp(egui::Id::unique(("all", FOLD_ALL)), shut));
            }
            for k in ["Base form", "Group 1", "Connections"] {
                open.push(head(ui, "all", k, RichText::new(k), |ui, t| ui.label(t)).1);
            }
        });
        out.textures_delta.clear();
        open
    };
    assert_eq!(frame(None), [true, true, true]);
    assert_eq!(frame(Some(true)), [false, false, false], "all folded away");
    assert_eq!(frame(None), [false, false, false], "and they stay so");
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("all", "folded", "Group 1")), false));
    assert_eq!(frame(None), [false, true, false], "one opened by its own arrow");
    assert_eq!(frame(Some(false)), [true, true, true], "all opened");
}

#[test]
fn a_grey_element_picked_is_marked_in_the_structure_too() {
    // Review R61.6: an element of another layer clicked in 2D is a choice as well; its row is
    // marked and scrolled into view, its section unfolded.
    use openecraft_core::symbols::layers::Element;
    let mut u = openecraft_core::symlib::UserSymbol::default();
    u.layers.push(openecraft_core::symbols::SymbolLayer { key: "push".into(), ..Default::default() });
    let base = Element { layer: String::new(), id: String::new(), index: 2 };
    assert!(ghost_at(Some(&base), &u, None, Some(2)));
    assert!(!ghost_at(Some(&base), &u, None, Some(1)));
    assert!(ghost_at(Some(&base), &u, None, None), "its section");
    assert!(!ghost_at(Some(&base), &u, Some(0), None));
    let on_variant = Element { layer: "push".into(), ..base };
    assert!(ghost_at(Some(&on_variant), &u, Some(0), Some(2)));
    assert!(!ghost_at(None, &u, None, Some(2)));
}

#[test]
fn a_list_with_groups_is_arranged_by_its_groups_or_by_condition() {
    // O22 (Mock e41): by groups at first; the choice is kept for the list.
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        assert!(by_groups(ui, "list"), "by groups at first");
        filter_bar(ui, "list", &[Filter::All], Some((true, "tip")));
    });
    out.textures_delta.clear();
    ctx.data_mut(|d| d.insert_temp(arrange_id("list"), false));
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        filter_bar(ui, "list", &[Filter::All], Some((true, "tip")));
        assert!(!by_groups(ui, "list"), "by condition, kept");
        assert!(by_groups(ui, "other"), "another list keeps its own");
    });
    out.textures_delta.clear();
}
