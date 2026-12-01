use super::*;
use crate::geom::p;
use crate::symbols::Prim;

fn line(x: f32) -> Prim {
    Prim::Line { a: p(x, 0.0), b: p(x, 1.0), dashed: false }
}

/// A library with the socket outlet changed: its plan drawing made, one line added.
fn library() -> (Project, Project) {
    let before = FamilyLibrary::default().to_project();
    let mut now = before.clone();
    let sym = drawings::ensure(&mut now, "socket.schuko", Drawing::Plan, &|_, _| None).unwrap();
    now.symbols.iter_mut().find(|u| u.key == sym).unwrap().layers[0].prims.push(line(1.0));
    (before, now)
}

#[test]
fn the_library_is_kept_as_a_file_and_edited_as_a_project() {
    let (_, now) = library();
    let lib = FamilyLibrary::of_project(&now);
    assert_eq!(lib.families.len(), 1);
    assert_eq!(lib.symbols.len(), 1);
    let back = FamilyLibrary::from_json(&lib.to_json()).unwrap();
    assert_eq!(back, lib);
    assert!(back.to_project().pages.is_empty());
    assert!(FamilyLibrary::from_json("{").is_err());
}

#[test]
fn a_project_takes_along_what_it_uses_of_the_library() {
    let (_, mut lib) = library();
    crate::families::define(&mut lib, DeviceFamily { key: "user.outdoor".into(), name: "Outdoor".into(), parent: "socket.schuko".into(), ..Default::default() }).unwrap();
    let mut prj = Project::default();
    let keys = adopt(&mut prj, &lib, "user.outdoor");
    assert_eq!(keys, ["user.outdoor", "socket.schuko"]);
    assert_eq!(prj.symbols.len(), 1);
    // Adopting again replaces, nothing is doubled.
    adopt(&mut prj, &lib, "user.outdoor");
    assert_eq!((prj.property_db.families.len(), prj.symbols.len()), (2, 1));
    assert_eq!(crate::families::resolve(&prj, "user.outdoor", "1", &[]).unwrap().plan_symbol, "user:family:socket.schuko:plan");
    assert!(uses(&prj, "user.outdoor") && !uses(&prj, "light"));
}

#[test]
fn a_change_replaces_or_is_kept_as_a_copy() {
    let (before, mut now) = library();
    assert_eq!(changed(&before, &now), ["socket.schuko"]);
    let copy = keep_as_copy(&before, &mut now, "socket.schuko", |n| format!("{n} (copy)")).unwrap();
    // The built-in family is as it was; the copy has the change with its own drawing.
    assert!(!now.property_db.families.iter().any(|f| f.key == "socket.schuko"));
    let c = now.property_db.families.iter().find(|f| f.key == copy).unwrap();
    assert_eq!(c.plan, drawings::symbol_key(&copy, Drawing::Plan));
    assert!(c.name.ends_with("(copy)"));
    assert_eq!(now.symbols.len(), 1);
    assert_eq!(now.symbols[0].layers[0].prims, vec![line(1.0)]);
    assert!(changed(&before, &now).is_empty());
}
