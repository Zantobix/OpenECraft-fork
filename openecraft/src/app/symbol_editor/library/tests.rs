use super::*;

#[test]
fn undo_reaches_back_to_the_last_save_only() {
    let dir = std::env::temp_dir().join(format!("oec_library_test_{}", std::process::id()));
    let mut lib = Library::start(Store::at(dir.display().to_string()), &egui::Context::default());
    lib.prj.property_db.families.push(openecraft_core::model::families::DeviceFamily { key: "a".into(), name: "A".into(), ..Default::default() });
    lib.track(false);
    assert!(lib.can_undo() && lib.unsaved());
    lib.save(&Project::default());
    assert!(!lib.can_undo() && !lib.can_redo() && !lib.unsaved());
    // A change after the save goes back to the save, not further.
    lib.prj.property_db.families[0].name = "B".into();
    lib.track(false);
    lib.undo();
    assert_eq!(lib.prj.property_db.families[0].name, "A");
    assert!(!lib.can_undo());
    let _ = std::fs::remove_dir_all(dir);
}
