use super::*;

#[test]
fn undo_reaches_back_to_the_last_save_only() {
    let dir = std::env::temp_dir().join(format!("oec_library_test_{}", std::process::id()));
    let mut lib = Library::start(Store::at(dir.display().to_string()), &egui::Context::default());
    lib.prj.property_db.families.push(openecraft_core::model::families::DeviceFamily { key: "a".into(), name: "A".into(), ..Default::default() });
    lib.note_change(false);
    assert!(lib.can_undo() && lib.unsaved());
    lib.save(&Project::default());
    assert!(!lib.can_undo() && !lib.can_redo() && !lib.unsaved());
    // A change after the save goes back to the save, not further.
    lib.prj.property_db.families[0].name = "B".into();
    lib.note_change(false);
    lib.undo();
    assert_eq!(lib.prj.property_db.families[0].name, "A");
    assert!(!lib.can_undo());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_library_is_kept_as_files_and_an_old_one_is_taken_over() {
    use openecraft_core::model::families::DeviceFamily;
    let dir = std::env::temp_dir().join(format!("oec_library_files_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::at(dir.display().to_string());
    // A library of an earlier version: one value.
    let old = FamilyLibrary { families: vec![DeviceFamily { key: "user.a".into(), name: "A".into(), ..Default::default() }], symbols: Vec::new() };
    store.store(KEY, old.to_json().into_bytes());
    let ctx = egui::Context::default();
    let mut lib = Library::start(store.clone(), &ctx);
    lib.poll();
    assert_eq!(lib.prj.property_db.families[0].name, "A");
    assert!(!lib.unsaved() && lib.written());
    assert!(dir.join("library").join("families").join("user.a.json").exists());
    assert!(dir.join("library").join("index.json").exists());
    // The old value stays as it was.
    assert!(dir.join("family_library").exists());
    // Saved again and read at the next start: from the files.
    lib.prj.property_db.families[0].name = "B".into();
    lib.save(&Project::default());
    let mut again = Library::start(Store::at(dir.display().to_string()), &ctx);
    again.poll();
    assert_eq!(again.prj.property_db.families[0].name, "B");
    assert!(!again.unsaved());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn each_change_of_the_library_is_a_typed_step_named_by_its_command() {
    let dir = std::env::temp_dir().join(format!("oec_library_steps_test_{}", std::process::id()));
    let mut lib = Library::start(Store::at(dir.display().to_string()), &egui::Context::default());
    lib.name_step("new_device_family");
    lib.prj.property_db.families.push(openecraft_core::model::families::DeviceFamily { key: "a".into(), name: "A".into(), ..Default::default() });
    lib.note_change(false);
    // A drag in progress is no step yet; the change without a command is an edit.
    lib.prj.property_db.families[0].name = "B".into();
    lib.note_change(true);
    assert_eq!(lib.next_undo(), Some("new_device_family"));
    lib.note_change(false);
    assert_eq!(lib.next_undo(), Some(EDIT_STEP));
    // A name given for an edit that changed nothing does not stick to the next one.
    lib.name_step("delete_symbol");
    lib.note_change(false);
    lib.prj.property_db.families[0].name = "C".into();
    lib.note_change(false);
    assert_eq!(lib.next_undo(), Some(EDIT_STEP));
    // The steps are those of the operation engine: typed ops, taken back one by one.
    assert!(lib.history.next_undo().is_some_and(|t| !t.ops.is_empty()));
    lib.undo();
    lib.undo();
    assert_eq!(lib.prj.property_db.families[0].name, "A");
    assert_eq!(lib.next_redo(), Some(EDIT_STEP));
    lib.undo();
    assert!(lib.prj.property_db.families.is_empty() && !lib.can_undo());
    lib.redo();
    assert_eq!(lib.prj.property_db.families.len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_command_of_the_plugins_runs_on_the_library_as_one_named_step() {
    let dir = std::env::temp_dir().join(format!("oec_library_command_test_{}", std::process::id()));
    let mut lib = Library::start(Store::at(dir.display().to_string()), &egui::Context::default());
    let mut plugins = openecraft_api::Plugins::default();
    for p in openecraft_api::builtin::plugins() {
        plugins.add(p.as_ref(), openecraft_api::Origin::BuiltIn).unwrap();
    }
    let symbol = serde_json::json!({ "key": "user:lamp", "name": "Lamp", "prims": [], "pins": [{ "pos": { "x": 0.0, "y": 0.0 }, "label": "1" }] });
    lib.run_command(&plugins, "define_user_symbol", serde_json::json!({ "symbol": symbol })).unwrap();
    assert!(lib.prj.symbols.iter().any(|u| u.key == "user:lamp") && lib.unsaved());
    assert_eq!(lib.next_undo(), Some("define_user_symbol"));
    // The step is the engine's: noted already, the next frame adds none.
    lib.note_change(false);
    assert_eq!(lib.history.undo_steps(), 1);
    lib.undo();
    assert!(lib.prj.symbols.iter().all(|u| u.key != "user:lamp"));
    assert!(lib.run_command(&plugins, "no_such_command", serde_json::json!({})).is_err());
    let _ = std::fs::remove_dir_all(dir);
}
