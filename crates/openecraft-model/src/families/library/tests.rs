use super::*;
use crate::geom::p;
use crate::symbols::Prim;

fn line(x: f32) -> Prim {
    Prim::Line { a: p(x, 0.0), b: p(x, 1.0), dashed: Default::default(), color: None, width: 0.0 }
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
fn the_library_is_kept_as_one_file_per_family_and_symbol() {
    let (_, mut now) = library();
    crate::families::define(&mut now, DeviceFamily { key: "user/outdoor x".into(), name: "Outdoor".into(), parent: "socket.schuko".into(), ..Default::default() }).unwrap();
    let lib = FamilyLibrary::of_project(&now);
    let files = lib.to_files();
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["families/socket.schuko.json", "families/user_outdoor_x.json", "symbols/user_family_socket.schuko_plan.json", INDEX]);
    let read = |name: &str| files.iter().find(|(n, _)| n == name).map(|(_, c)| c.clone());
    let back = FamilyLibrary::from_files(&read(INDEX).unwrap(), read).unwrap();
    assert_eq!(back, lib);
    // Stable under a repeated save.
    assert_eq!(back.to_files(), files);
    assert_eq!(FamilyLibrary::files_of(&read(INDEX).unwrap()).unwrap().len(), 3);
    // A missing file leaves its item out; a broken one is an error.
    let without = FamilyLibrary::from_files(&read(INDEX).unwrap(), |n| read(n).filter(|_| !n.starts_with("symbols/"))).unwrap();
    assert!(without.symbols.is_empty() && without.families.len() == 2);
    assert!(FamilyLibrary::from_files(&read(INDEX).unwrap(), |_| Some("{".into())).is_err());
}

#[test]
fn keys_alike_as_file_names_get_files_of_their_own() {
    let lib = FamilyLibrary {
        families: vec![DeviceFamily { key: "a b".into(), ..Default::default() }, DeviceFamily { key: "a_b".into(), ..Default::default() }, DeviceFamily { key: ".x".into(), ..Default::default() }],
        symbols: Vec::new(),
    };
    let names: Vec<String> = lib.to_files().into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["families/a_b.json", "families/a_b-2.json", "families/_.x.json", INDEX]);
}

#[test]
fn a_project_takes_along_what_it_uses_of_the_library() {
    let (_, mut lib) = library();
    crate::families::define(&mut lib, DeviceFamily { key: "user.outdoor".into(), name: "Outdoor".into(), parent: "socket.schuko".into(), ..Default::default() }).unwrap();
    let mut prj = Project::default();
    let keys = adopt(&mut prj, &lib, "user.outdoor");
    assert_eq!(keys, ["socket.schuko", "user.outdoor"], "the base first");
    assert_eq!(prj.symbols.len(), 1);
    // Adopting again replaces, nothing is doubled.
    adopt(&mut prj, &lib, "user.outdoor");
    assert_eq!((prj.property_db.families.len(), prj.symbols.len()), (2, 1));
    assert_eq!(crate::families::resolve(&prj, "user.outdoor", "1", &[]).unwrap().plan_symbol, "user:family:socket.schuko:plan");
    assert!(uses(&prj, "user.outdoor") && !uses(&prj, "light"));
    // How often it is placed, told before it is deleted from the library.
    assert_eq!(placed(&prj, "user.outdoor"), 0);
    let item = |family: &str| crate::model::panel::PanelItem { family: crate::model::families::FamilyChoice { family: family.into(), ..Default::default() }, ..Default::default() };
    prj.layout.enclosures.push(crate::model::panel::Enclosure { items: vec![item("user.outdoor"), item("user.outdoor"), item("socket.schuko")], ..Default::default() });
    assert_eq!((placed(&prj, "user.outdoor"), placed(&prj, "socket.schuko"), placed(&prj, "light")), (2, 1, 0));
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
    // The drawing starts as the built-in one (concept v2 step 7), the line added last.
    assert_eq!(now.symbols[0].layers[0].prims.last(), Some(&line(1.0)));
    assert!(changed(&before, &now).is_empty());
}

#[test]
fn a_family_says_whether_it_is_built_in_of_the_library_or_of_the_project_only() {
    let mut lib = Project::default();
    let mut prj = Project::default();
    assert_eq!(origin(&lib, &prj, "socket.schuko"), Origin { builtin: true, ..Default::default() });
    assert_eq!(origin(&lib, &prj, "socket.schuko").short(), "built-in");
    // Changed in the library, then taken into the project: the same version.
    let mut f = crate::families::editable(builtin_family("socket.schuko").unwrap());
    f.name = "Mine".into();
    lib.property_db.families.push(f.clone());
    assert_eq!(origin(&lib, &prj, "socket.schuko").short(), "built-in, changed");
    adopt(&mut prj, &lib, "socket.schuko");
    let o = origin(&lib, &prj, "socket.schuko");
    assert!(o.builtin && o.library && o.project && !o.differs);
    // The project changes it on its own: another version.
    prj.property_db.families[0].name = "Theirs".into();
    assert!(origin(&lib, &prj, "socket.schuko").differs);
    // A family of the project only, taken into the library.
    prj.property_db.families.push(DeviceFamily { key: "user.x".into(), name: "X".into(), ..Default::default() });
    assert_eq!(origin(&lib, &prj, "user.x"), Origin { project: true, ..Default::default() });
    assert_eq!(origin(&lib, &prj, "user.x").short(), "project only");
    adopt(&mut lib, &prj, "user.x");
    assert_eq!(origin(&lib, &prj, "user.x").short(), "library + project");
    assert!(origin(&lib, &prj, "nope").describe().is_empty());
}

#[test]
fn the_built_in_families_are_drawn_with_drawings_of_the_symbol_editor() {
    // Concept v2 step 7 (review R43.11): each drawing of a built-in family is one of the
    // symbol editor, found as a symbol of every project.
    let prj = Project::default();
    assert_eq!(super::super::builtin_drawings().len(), 13);
    for f in super::super::all(&prj) {
        for (which, field) in [(Drawing::Plan, &f.plan), (Drawing::Schematic, &f.schematic)] {
            let key = format!("user:builtin:{}:{}", f.key, which.suffix());
            if super::super::builtin_drawing(&key).is_some() {
                // In the schematic only the devices on a rail (review R56.13: their poles are
                // drawn per variant); the others take the symbol of their part.
                let named = which == Drawing::Plan || f.mounting == "rail";
                assert_eq!(field == &key, named, "{key}");
                assert!(prj.symbol(&key).is_some(), "{key}");
            }
        }
    }
    // The installation switch keeps its seven variants (F5), each a symbol of its own.
    let switch = super::super::builtin_drawing("user:builtin:switch:plan").unwrap();
    assert_eq!(switch.layers.iter().filter(|l| l.role == crate::symbols::layers::LayerRole::Variant).count(), 7);
    let two_way = crate::symbols::layers::variant_key("user:builtin:switch:plan", "two_way", &[]);
    let on_off = crate::symbols::layers::variant_key("user:builtin:switch:plan", "on_off", &[]);
    assert_ne!(prj.symbol(&two_way).unwrap().prims, prj.symbol(&on_off).unwrap().prims);
    // Edited, a drawing starts as the built-in one under the family's own key.
    let u = drawings::draft(&prj, "socket.schuko", Drawing::Plan, &|_, _| None).unwrap();
    assert_eq!(u.key, drawings::symbol_key("socket.schuko", Drawing::Plan));
    assert_eq!(u.prims, super::super::builtin_drawing("user:builtin:socket.schuko:plan").unwrap().prims);
    let u = drawings::draft(&prj, "switch", Drawing::Schematic, &|_, _| None).unwrap();
    assert_eq!(u.layers.len(), super::super::builtin_drawing("user:builtin:switch:schematic").unwrap().layers.len());
}

#[test]
fn a_value_has_a_zero_point_of_its_own_in_2d() {
    // Review R43.7: surface-mounted another than flush, also in the drawings.
    let mut u = UserSymbol { key: "user:z".into(), prims: vec![line(2.0)], ..Default::default() };
    u.layers.push(crate::symbols::layers::SymbolLayer { key: "surface".into(), role: crate::symbols::layers::LayerRole::Option, origin: Some(p(0.0, 4.0)), ..Default::default() });
    let def = crate::symlib::to_def(&u);
    let flush = crate::symlib::variant_def(&def, "user:z#", "", &[]);
    let surface = crate::symlib::variant_def(&def, "user:z#+surface", "", &["surface".into()]);
    assert_eq!(flush.prims, vec![line(2.0)]);
    assert_eq!(surface.prims, vec![Prim::Line { a: p(2.0, -4.0), b: p(2.0, -3.0), dashed: Default::default(), color: None, width: 0.0 }]);
    // Moving the zero point of the drawing moves that of the value with it.
    crate::symlib::move_origin(&mut u, p(1.0, 1.0));
    assert_eq!(u.layers[0].origin, Some(p(-1.0, 3.0)));
}
