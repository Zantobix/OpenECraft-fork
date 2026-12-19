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
