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
    // G13: asked for its size first (a drawing that is no symbol), then a new symbol.
    let ask = app.symed.parity.drawing_ask.take().expect("the size is asked");
    app.put_drawing(ask, true);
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
            ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1600.0, 1000.0))), ..Default::default() }, |ui| app.symbol_editor_body(ui)).drop_without_applying_deltas();
        }
        assert!(!app.library.unsaved(), "{row:?} {view:?}");
    }
}

/// Review R38.20: a click on a card picture changes the view within the frame; the
/// drawings were taken for the view before, so they are shown for it, both of them.
#[test]
fn both_drawings_stay_shown_for_the_view_they_were_taken_for() {
    let named = |n: &str| UserSymbol { name: n.into(), ..Default::default() };
    // Taken in the plan view: the plan is the one edited, the schematic the stored one.
    let edited = Some(named("plan"));
    let (plan, schematic): (StoredDrawing, StoredDrawing) = (None, Some((named("schematic"), false)));
    let names = |view| shown_drawings((view, false), &edited, (&plan, &schematic)).map(|d| d.map(|u| u.name.clone()));
    assert_eq!(names(View::Plan), [Some("plan".to_string()), Some("schematic".to_string())]);
    // Asked with the view the click switched to, the plan was missing for one frame.
    assert_eq!(names(View::Schematic)[0], None);
}

/// Review R38.19: the kind and the default of a parameter were cut off in a narrow pane.
#[test]
fn the_note_of_a_folder_head_is_wrapped_and_never_cut() {
    let note = "exactly one · default: a socket outlet with a hinged lid";
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        ui.set_width(120.0);
        head_note(ui, note);
    });
    out.textures_delta.clear();
    let galleys: Vec<_> = out.shapes.iter().filter_map(|c| match &c.shape {
        egui::Shape::Text(t) => Some(t.galley.clone()),
        _ => None,
    }).collect();
    assert_eq!(galleys.len(), 1);
    assert_eq!(galleys[0].text(), note);
    assert!(galleys[0].rows.len() > 1, "wrapped");
}

#[test]
fn a_base_family_that_is_not_placed_shows_no_empty_drawings() {
    // Review R38.21: the plain socket outlet showed two empty frames in its preview.
    let empty = Some(UserSymbol::default());
    let drawn = Some((UserSymbol { prims: vec![Prim::Circle { c: P { x: 0.0, y: 0.0 }, r: 1.0, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }], ..Default::default() }, true));
    let none: StoredDrawing = None;
    assert_eq!(shown_drawings((View::Plan, true), &empty, (&none, &drawn)).map(|d| d.is_some()), [false, true]);
    assert_eq!(shown_drawings((View::Plan, false), &empty, (&none, &drawn)).map(|d| d.is_some()), [true, true]);
}

#[test]
fn the_parameters_of_a_base_family_say_who_takes_them_over() {
    // Review R38.21: the parameters of a base family are inherited (`families::options`
    // goes through the base families), so the pane stays and says so.
    let prj = openecraft_core::model::Project::default();
    let note = base_note(&prj, &Doc::Family("socket".into())).expect("a base family");
    let schuko = families::all(&prj).into_iter().find(|f| f.parent == "socket").map(families::title).unwrap();
    assert!(note.contains(&schuko), "{note}");
    assert_eq!(base_note(&prj, &Doc::Family("socket.schuko".into())), None);
}

#[test]
fn only_a_device_on_a_wall_gets_the_wall_in_its_plan_symbol() {
    // Review R46.8: no mounting aid for a device on the ceiling.
    use openecraft_core::families::Mounting;
    assert!(on_wall(&[Mounting::Wall]));
    assert!(on_wall(&[Mounting::Ceiling, Mounting::Wall]));
    assert!(on_wall(&[]));
    assert!(!on_wall(&[Mounting::Ceiling]));
    assert!(!on_wall(&[Mounting::Floor]));
}

/// Review R52: while a connection point repeated per piece is chosen in Expert, the number
/// of the list "Shown values" stays the one shown (it fell back to the default, ▲ did nothing).
#[test]
fn the_shown_number_stays_while_an_element_repeated_per_piece_is_chosen() {
    let ctx = egui::Context::default();
    let app = App::new(&eframe::CreationContext::_new_kittest(ctx));
    let prj = &app.library.prj;
    let mut se = SymbolEditor { doc: Doc::Family("socket.schuko".into()), level: Level::Expert, ..Default::default() };
    se.preview.pieces = Some(3);
    se.row = Row::Option(format!("{}piece", lay::WHEN_LAYER));
    assert_eq!(shown_look(prj, &se, true, "1".into()), "3");
    // An element of a layer that holds for some values only shows the values of its layer.
    assert_eq!(shown_look(prj, &se, false, "1".into()), "1");
    se.row = Row::Base;
    assert_eq!(shown_look(prj, &se, false, "1".into()), "3");
    // Every level shows the number of the list "Shown values" (review R54.2).
    se.level = Level::Advanced;
    assert_eq!(shown_look(prj, &se, true, "1".into()), "3");
}

/// Self-review: closing the window with unsaved changes of the library in the symbol
/// editor asks about them first; discarded, the window closes.
#[test]
fn closing_the_window_asks_about_unsaved_changes_of_the_library_first() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.symed.open = true;
    app.library.prj.symbols.push(openecraft_core::symlib::UserSymbol { key: "user:unsaved".into(), ..Default::default() });
    assert!(app.library.unsaved());
    app.request_replace(&ctx, super::super::Replace::Close { restart: false });
    assert!(app.symed.closing && app.symed.quit_after == Some(false), "the editor asks first");
    assert!(app.shutdown.is_none() && app.discard.pending().is_none(), "the window is not closed yet");
    // Discarded: the editor closes and so does the window.
    app.library.discard();
    app.symbol_editor_closing(&ctx);
    assert!(!app.symed.open && app.symed.quit_after.is_none());
    assert!(app.shutdown.is_some(), "the window closes");
}

#[test]
fn a_symbol_opened_from_the_project_goes_back_into_it_when_saved_and_one_is_placed_after_closing() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let u = UserSymbol { key: "user:lamp".into(), name: "Lamp".into(), pins: vec![openecraft_core::symlib::UserPin { pos: P { x: 0.0, y: 0.0 }, label: "1".into(), internal: false, when: String::new() }], ..Default::default() };
    super::super::edit_step(&mut app.session, "define_user_symbol", |prj| {
        prj.symbols.push(u.clone());
        Ok(())
    })
    .unwrap();
    // Edit symbol on a placed one: from the project, changed in the library, saved.
    app.edit_placed_symbol("user:lamp");
    assert!(app.symed.open && app.symed.from_project.contains("user:lamp"));
    app.library.prj.symbols.iter_mut().find(|x| x.key == "user:lamp").unwrap().name = "Ceiling lamp".into();
    app.library.save(&app.session.prj);
    app.write_back_symbols(&ctx);
    assert_eq!(app.session.prj.symbols.iter().find(|x| x.key == "user:lamp").map(|x| x.name.as_str()), Some("Ceiling lamp"));
    // Nothing changed since: nothing written again.
    assert!(changed_project_symbols(&app.library.prj, &app.session.prj, &app.symed.from_project).is_empty());
    // Place in schematic: into the project, and the tool waits in the page once the editor is closed.
    app.symed.place_after = Some(Doc::Symbol("user:lamp".into()));
    app.symed.open = false;
    app.place_after_editor(&ctx);
    assert!(app.symed.place_after.is_none());
    assert!(matches!(app.editor.tool, super::super::Tool::Place(k) if k == "user:lamp"));
}

/// Seen in the tutorial of test version 2: P and O seemed to do nothing. The table of the shell
/// (`symbol_commands::TOOL_KEYS`): P the free curve in 2D only, O the zero point in 2D and 3D.
#[test]
fn the_tool_keys_p_and_o_do_what_the_table_says_in_2d_and_3d() {
    use openecraft_panes::app::symbol_editor::SymTool;
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.symed.doc = Doc::Family("socket.schuko".into());
    (app.symed.row, app.symed.view) = (Row::Base, View::Schematic);
    let mut time = 0.0;
    let mut frame = |app: &mut App, keys: &[egui::Key]| {
        time += 0.1;
        // Pressed and let go, as a hand types (a key held down repeats, and a repeat picks no tool).
        let events = keys.iter().flat_map(|k| [true, false].map(|pressed| egui::Event::Key { key: *k, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE })).collect();
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1600.0, 1000.0))), events, time: Some(time), ..Default::default() };
        ctx.run_ui(input, |ui| app.symbol_editor_body(ui)).drop_without_applying_deltas();
    };
    for _ in 0..3 {
        frame(&mut app, &[]);
    }
    frame(&mut app, &[egui::Key::P]);
    assert_eq!(app.symed.tool, SymTool::Polyline, "2D: P takes the free curve");
    frame(&mut app, &[egui::Key::O]);
    assert!(app.symed.zero_pick, "2D: O picks the zero point");
    frame(&mut app, &[egui::Key::O]);

    assert!(!app.symed.zero_pick, "2D: O again leaves it");
    app.symed.view = View::Model;
    for _ in 0..3 {
        frame(&mut app, &[]);
    }
    let tool = app.symed.tool;
    frame(&mut app, &[egui::Key::P]);
    assert!(app.symed.tool == tool && !app.symed.moving && !app.symed.zero_pick, "3D: P is no key of a tool there");
    frame(&mut app, &[egui::Key::O]);
    assert!(app.symed.zero_pick, "3D: O picks the zero point");
    frame(&mut app, &[egui::Key::O]);
    assert!(!app.symed.zero_pick, "3D: O again leaves it");
}

#[test]
fn the_buttons_of_the_ribbon_keep_their_place_whatever_is_open_or_changed() {
    // Driftprüfung P16 (B12, B24): a button that came only once a built-in family was
    // changed pushed the others to the right, a click meant for "Schematic" hit "Undo". A
    // button is always in its place and only greyed; the first group is as wide for every
    // family.
    use openecraft_core::families::{rules::Target, values::{self, Context}};
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let ribbon = |app: &mut App| {
        let mut out = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1900.0, 1000.0))), ..Default::default() };
            let mut full = ctx.run_ui(input, |ui| app.symbol_editor_body(ui));
            full.textures_delta.clear();
            out = full.shapes;
        }
        let texts: Vec<(String, egui::Pos2)> = out.iter().filter_map(|c| if let egui::Shape::Text(t) = &c.shape { Some((t.galley.text().to_string(), t.pos)) } else { None }).filter(|(t, p)| p.y < 140.0 && ["Reset to built-in", "New", "Save library", "Undo", "Redo", "Overview", "Schematic", "Plan", "3D", "Show context", "Structure"].contains(&t.as_str())).collect();
        texts
    };
    app.symed.doc = Doc::Family("socket.schuko".into());
    (app.symed.row, app.symed.view) = (Row::Base, View::Schematic);
    let before = ribbon(&mut app);
    assert!(before.iter().any(|(t, _)| t == "Reset to built-in") && before.iter().any(|(t, _)| t == "Undo"), "{before:?}");
    values::set(&mut app.library.prj, "socket.schuko", &Target::Connection(0), openecraft_core::parts::rules::POTENTIAL, "control", &Context::Always).unwrap();
    assert!(families::overrides_builtin(&app.library.prj, "socket.schuko"));
    assert_eq!(ribbon(&mut app), before, "changed");
    // Another family, with a longer name.
    let other = families::builtin().iter().map(|f| f.key.clone()).max_by_key(|k| families::title(families::get(&app.library.prj, k).unwrap()).len()).unwrap();
    app.symed.doc = Doc::Family(other.clone());
    assert_eq!(ribbon(&mut app), before, "{other}");
}

#[test]
fn the_switches_of_the_display_are_not_in_the_ribbon_but_at_the_drawing_area() {
    // B12.8, B15.3 (decision 25.12.2026): "nicht doppelt im Menüband"; the colours at their
    // line of the legend, the other switches as small icons at the drawing area.
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.symed.doc = Doc::Family("socket.schuko".into());
    (app.symed.row, app.symed.view) = (Row::Base, View::Schematic);
    let mut shapes = Vec::new();
    for _ in 0..3 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1900.0, 1000.0))), ..Default::default() };
        let mut full = ctx.run_ui(input, |ui| app.symbol_editor_body(ui));
        full.textures_delta.clear();
        shapes = full.shapes;
    }
    let ribbon: Vec<String> = shapes.iter().filter_map(|c| if let egui::Shape::Text(t) = &c.shape { (t.pos.y < 140.0).then(|| t.galley.text().to_string()) } else { None }).collect();
    for gone in ["Show context", "Show mounting", "Mark changes", "Mark inherited", "Mark repeated", "Result", "Display follows editing", "Further views", "Drawing area"] {
        assert!(!ribbon.iter().any(|t| t == gone), "{gone} in the ribbon: {ribbon:?}");
    }
    assert!(ribbon.iter().any(|t| t == "Structure"), "{ribbon:?}");
}

#[test]
fn ctrl_z_in_a_field_takes_back_the_whole_edit_of_it_as_one_step() {
    // TV7 c: Ctrl+Z in a field of the properties undid the edit character by character, as the
    // library noted a step in every frame while typing.
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.library.prj.property_db.families.push(openecraft_core::model::families::DeviceFamily { key: "a".into(), name: "Name".into(), ..Default::default() });
    app.library.note_change(false);
    let steps_before = app.library.can_undo();
    app.symed.doc = Doc::Family("a".into());
    let field = egui::Id::unique("typed_field");
    let mut text = String::new();
    let mut time = 0.0;
    let mut frame = |app: &mut App, events: Vec<egui::Event>, focus: bool| {
        time += 0.1;
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1600.0, 1000.0))), events, time: Some(time), ..Default::default() };
        ctx.run_ui(input, |ui| {
            app.symbol_editor_body(ui);
            // A field of the properties, typed into (drawn after the pane, as a field is drawn
            // after the keys of the pane are read).
            let r = ui.add(egui::TextEdit::singleline(&mut text).id(field));
            if focus {
                r.request_focus();
            }
        })
        .drop_without_applying_deltas();
    };
    frame(&mut app, Vec::new(), true);
    for typed in ["Name1", "Name12", "Name123"] {
        app.library.prj.property_db.families[0].name = typed.into();
        frame(&mut app, Vec::new(), false);
    }
    assert!(ctx.text_edit_focused());
    let z = egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
    frame(&mut app, vec![z], false);
    assert_eq!(app.library.prj.property_db.families[0].name, "Name", "the whole edit of the field is taken back");
    assert_eq!(app.library.can_undo(), steps_before);
    assert!(!ctx.text_edit_focused(), "the field is left");
}

#[test]
fn a_drawing_is_appended_to_the_open_symbol_when_asked() {
    // G13 (upstream #2417): the open symbol has elements: the drawing goes into it.
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let svg = r#"<svg viewBox="0 0 20 10"><rect x="0" y="0" width="20" height="10" fill="none" stroke="black"/></svg>"#;
    app.symbol_image_loaded(&ctx, "board.svg", svg.as_bytes());
    let ask = app.symed.parity.drawing_ask.take().expect("asked");
    app.put_drawing(ask, true);
    let Doc::Symbol(key) = app.symed.doc.clone() else { panic!("no symbol opened") };
    let before = app.library.prj.symbols.iter().find(|u| u.key == key).map(|u| u.prims.len()).unwrap_or_default();
    let n = app.library.prj.symbols.len();
    app.symbol_image_loaded(&ctx, "board.svg", svg.as_bytes());
    let ask = app.symed.parity.drawing_ask.take().expect("asked again");
    assert_eq!(ask.open.as_deref(), Some(key.as_str()), "the open symbol is offered");
    app.put_drawing(ask, false);
    let after = app.library.prj.symbols.iter().find(|u| u.key == key).map(|u| u.prims.len()).unwrap_or_default();
    assert!(after > before, "appended");
    assert_eq!(app.library.prj.symbols.len(), n, "no new symbol");
}

#[test]
fn a_built_in_symbol_is_copied_into_the_project_for_all_its_placements_and_opened() {
    // G22 (upstream #1223, `edit_builtin_symbol`).
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.session = crate::session::Session::new(openecraft_core::sample::demo_project(), None);
    let (key, _, n) = parity::placed_builtins(&app.session.prj).into_iter().next().expect("a placed built-in symbol");
    app.edit_builtin_for_all(&ctx, &key);
    let Doc::Symbol(copy) = app.symed.doc.clone() else { panic!("the copy is opened") };
    assert!(app.session.prj.symbols.iter().any(|u| u.key == copy), "in the project");
    assert!(app.library.prj.symbols.iter().any(|u| u.key == copy), "and in the editor");
    assert!(app.symed.from_project.contains(&copy), "its changes go back into the project");
    assert_eq!(openecraft_core::symlib::usage(&app.session.prj, &copy), n, "all placements drawn with the copy");
}

/// The texts of `shapes`, nested ones too.
fn texts_of(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
    fn walk(s: &egui::Shape, out: &mut Vec<String>) {
        match s {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

#[test]
fn no_two_fields_of_the_family_editor_share_an_id() {
    // Mouse finding P26: the lists Potential and Direction of all connections had one id (the
    // key of the property), egui marked them red. In general: every family, every row and view
    // of the editor is drawn without a clash of widget ids.
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let keys: Vec<String> = openecraft_core::families::all(&app.library.prj).iter().map(|f| f.key.clone()).collect();
    assert!(keys.len() >= 5);
    for key in keys {
        for (row, view) in [(Row::Family, View::Schematic), (Row::Base, View::Schematic), (Row::Base, View::Plan), (Row::Base, View::Model)] {
            app.symed.doc = Doc::Family(key.clone());
            (app.symed.row, app.symed.view, app.symed.props) = (row.clone(), view, true);
            for _ in 0..3 {
                let out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1600.0, 1400.0))), ..Default::default() }, |ui| app.symbol_editor_body(ui));
                let clash: Vec<String> = texts_of(&out.shapes).into_iter().filter(|t| t.contains(" use of ") && t.contains(" ID ")).collect();
                assert!(clash.is_empty(), "{key} {row:?} {view:?}: {clash:?}");
                out.drop_without_applying_deltas();
            }
        }
    }
}

#[test]
fn a_drawing_tool_shows_what_it_draws_next_with_nothing_chosen() {
    // Mouse finding P27 (G18): the card "What the tool draws next" was only drawn by the
    // properties of an element chosen, so the editor never showed it.
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.symed.doc = Doc::Family(openecraft_core::families::all(&app.library.prj)[0].key.clone());
    (app.symed.row, app.symed.view, app.symed.props) = (Row::Base, View::Schematic, true);
    let mut shown = |tool| {
        app.symed.set_tool(tool);
        app.symed.drawn.first = None;
        let mut seen = false;
        for _ in 0..3 {
            let out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1600.0, 1400.0))), ..Default::default() }, |ui| app.symbol_editor_body(ui));
            seen = texts_of(&out.shapes).iter().any(|t| t == "What the tool draws next");
            out.drop_without_applying_deltas();
        }
        seen
    };
    assert!(shown(openecraft_panes::app::symbol_editor::SymTool::Line));
    assert!(!shown(openecraft_panes::app::symbol_editor::SymTool::Select));
}

/// Upstream #2906 ("Fix symbol editor canvas drift") carried over to the family editor: without zoom or pan the
/// drawing area stays where it is, frame after frame, at every display scale, also while the pointer moves over it.
#[test]
fn the_drawing_area_stays_in_place_without_navigation() {
    for pixels_per_point in [1.0, 1.25, 1.5, 2.0] {
        for moving_pointer in [false, true] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(pixels_per_point);
            let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
            app.symed.doc = Doc::Family("socket.schuko".into());
            (app.symed.row, app.symed.view) = (Row::Base, View::Schematic);
            let mut areas = Vec::new();
            for frame in 0..40 {
                let mut input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400.0, 1000.0))), time: Some(f64::from(frame) / 60.0), ..Default::default() };
                if moving_pointer && frame > 2 {
                    let at = areas.last().map_or(egui::pos2(700.0, 500.0), |a: &egui::Rect| a.center());
                    input.events.push(egui::Event::PointerMoved(at + vec2((frame % 7) as f32 * 5.0, (frame % 5) as f32 * 5.0)));
                }
                let pan = app.symed.pan;
                ctx.run_ui(input, |ui| app.symbol_editor_body(ui)).drop_without_applying_deltas();
                let area = ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(CANVAS_RECT))).expect("the drawing area is drawn");
                if frame > 2 {
                    assert_eq!(app.symed.pan, pan, "scale {pixels_per_point}, moving pointer {moving_pointer}: panned in frame {frame}");
                    areas.push(area);
                }
            }
            for area in &areas[1..] {
                assert!((area.min - areas[0].min).length() < 0.1 && (area.max - areas[0].max).length() < 0.1, "scale {pixels_per_point}, moving pointer {moving_pointer}: {:?} -> {area:?}", areas[0]);
            }
        }
    }
}
