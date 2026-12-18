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


#[test]
fn built_in_families_are_data_with_their_texts_in_the_catalog() {
    // B25 (concept, appendix C test 13): the built-in families load from their file, are the
    // same written again, and every English text in them has a line in the catalog.
    let file = include_str!("../../symlib/builtin_families.json");
    let list = super::super::builtin();
    assert!(!list.is_empty() && list.iter().all(|f| f.builtin));
    let now = serde_json::to_string_pretty(list).unwrap() + "\n";
    if std::env::var("OEC_BASELINE_WRITE").is_ok_and(|v| v == "1") {
        // Written in the stored form of now: through the reader of a project's families.
        let read = serde_json::to_string_pretty(&read_as_own(list)).unwrap() + "\n";
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/src/symlib/builtin_families.json"), &read).unwrap();
        return;
    }
    assert_eq!(now, file, "write the file again from the families");
    let known: std::collections::BTreeSet<&str> = openecraft_i18n::catalog_entries().into_iter().map(|e| e[0]).collect();
    // Numbers with their units ("16 A", "400 V 3N") are not translated.
    let words = |t: &str| t.chars().any(|c| c.is_lowercase());
    let missing: Vec<&&str> = super::super::builtin_tables().1.iter().filter(|t| words(t) && !known.contains(**t)).collect();
    assert!(missing.is_empty(), "texts of the built-in families without a catalog line: {missing:?}");
}

/// `list` read as the own families of a project (`legacy::upgrade`), in the form it stores.
fn read_as_own(list: &[crate::model::families::DeviceFamily]) -> Vec<crate::model::families::DeviceFamily> {
    let mut prj = Project::default();
    prj.property_db.families = list.iter().cloned().map(|mut f| {
        f.builtin = false;
        f
    }).collect();
    crate::families::legacy::upgrade(&mut prj);
    prj.property_db.families
}

#[test]
fn built_in_families_are_shipped_in_the_stored_form() {
    // Decision of 18.12.2026 (B25): the built-in families carry no older form (conditions,
    // changes and places by a value instead of rules) – reading them as a project's own
    // families changes nothing.
    let list = super::super::builtin();
    let read = read_as_own(list);
    for (f, r) in list.iter().zip(&read) {
        let (mut f, r) = (f.clone(), r.clone());
        f.builtin = false;
        assert!(f == r, "built-in family {} is not in the stored form", f.key);
    }
}
