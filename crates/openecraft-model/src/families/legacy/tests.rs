use super::*;
use crate::model::families::{Count, DeviceFamily};
use openecraft_parts::bodies::Body;

fn family() -> DeviceFamily {
    let body = Body {
        name: "Insert".into(),
        repeat: "Anzahl".into(),
        shift: "{Anzahl der Steckdosen} - 1".into(),
        when: vec!["Stückzahl>1".into(), "usb".into()],
        rules: vec![Rule::new(openecraft_parts::rules::VISIBLE, "{anzahl der steckdosen} > 2 && usb", "ja"), Rule::new(openecraft_parts::rules::REPEAT, "", "nombre")],
        ..Body::new(openecraft_parts::bodies::Shape::Box { size: [1.0; 3] })
    };
    DeviceFamily {
        key: "user.socket".into(),
        name: "Socket".into(),
        count: Some(Count { name: "Anzahl der Steckdosen".into(), max: 4, ..Default::default() }),
        bodies: Some(vec![body]),
        ..Default::default()
    }
}

#[test]
fn the_number_is_count_in_every_condition_and_formula_once_opened() {
    // A-R52.2 (decision of the user 17.12.: at once): the words and names of the number of
    // before are written `count` when a family is opened; other names stay.
    let prj = Project::default();
    let mut f = family();
    assert!(upgrade_family(&prj, &mut f));
    let b = &f.bodies.as_ref().unwrap()[0];
    assert_eq!((b.repeat.as_str(), b.shift.as_str()), ("count", "count - 1"));
    assert_eq!(b.when, ["count>1", "usb"]);
    assert_eq!((b.rules[0].when.as_str(), b.rules[1].value.as_str()), ("count > 2 && usb", "count"));
    // A second time: nothing more to do.
    assert!(!upgrade_family(&prj, &mut f));
}

#[test]
fn a_project_and_a_library_are_read_in_the_form_of_now() {
    let lib = super::super::library::FamilyLibrary { families: vec![family()], symbols: Vec::new() };
    let prj = lib.to_project();
    assert_eq!(prj.property_db.families[0].bodies.as_ref().unwrap()[0].repeat, "count");
    let mut p = Project::default();
    p.property_db.families.push(family());
    let p = Project::from_json(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(p.property_db.families[0].bodies.as_ref().unwrap()[0].repeat, "count");
}

#[test]
fn the_built_in_families_are_in_the_form_of_now() {
    let prj = Project::default();
    for f in super::super::builtin() {
        let mut x = f.clone();
        assert!(!upgrade_family(&prj, &mut x), "{}", f.key);
    }
}
