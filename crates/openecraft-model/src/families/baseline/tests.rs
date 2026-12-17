use super::*;

/// Ratchet S9: every built-in family comes to what it came to before the unification.
#[test]
fn built_in_families_look_as_before() {
    let prj = Project::default();
    let keys: Vec<String> = crate::families::builtin().iter().map(|f| f.key.clone()).collect();
    let now = report(&prj, &keys);
    assert!(now.lines().filter(|l| !l.starts_with(' ')).count() > 100, "too few cases");
    compare("builtin.txt", include_str!("builtin.txt"), &now);
}

/// Every older form of the files of a library (`legacy/library.json`, written in the
/// forms of the test versions up to 995a9b41) opens to what it came to then.
#[test]
fn older_library_files_look_as_before() {
    let lib = crate::families::library::FamilyLibrary::from_json(include_str!("legacy/library.json")).unwrap();
    let prj = lib.to_project();
    let keys: Vec<String> = lib.families.iter().map(|f| f.key.clone()).collect();
    let now = report(&prj, &keys);
    compare("legacy.txt", include_str!("legacy.txt"), &now);
}

