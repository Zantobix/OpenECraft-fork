use super::*;

fn labels(prj: &Project, key: &str, which: Drawing) -> Vec<String> {
    let sym = own_drawing(prj, key, which);
    let u = prj.symbols.iter().find(|u| u.key == sym).unwrap();
    u.pins.iter().map(|x| x.label.clone()).chain(u.layers.iter().flat_map(|l| l.pins.iter().map(|x| x.label.clone()))).collect()
}

#[test]
fn a_connection_renamed_at_a_point_is_renamed_in_every_drawing() {
    // Review R48 M3, M6: the old name does not come back, the plan follows.
    let mut prj = Project::default();
    super::super::define(&mut prj, DeviceFamily { key: "t".into(), name: "T".into(), connections: vec![Connection { name: "1".into(), ..Default::default() }, Connection { name: "2".into(), ..Default::default() }], ..Default::default() }).unwrap();
    for w in [Drawing::Schematic, Drawing::Plan] {
        ensure(&mut prj, "t", w, &|_, _| None).unwrap();
    }
    sync(&mut prj, "t").unwrap();
    assert!(labels(&prj, "t", Drawing::Schematic).contains(&"1".to_string()));
    assert_eq!(labels(&prj, "t", Drawing::Plan), vec!["1".to_string()]);
    rename_connection(&mut prj, "t", "1", "L").unwrap();
    let names: Vec<String> = super::super::connections_of(&prj, "t").into_iter().map(|c| c.name).collect();
    assert_eq!(names, vec!["L".to_string(), "2".to_string()]);
    let mut s = labels(&prj, "t", Drawing::Schematic);
    s.sort();
    assert_eq!(s, vec!["2".to_string(), "L".to_string()]);
    assert_eq!(labels(&prj, "t", Drawing::Plan), vec!["L".to_string()]);
    // A name taken already is refused.
    rename_connection(&mut prj, "t", "L", "2").unwrap();
    assert!(labels(&prj, "t", Drawing::Plan).contains(&"L".to_string()));
}

#[test]
fn a_connection_per_piece_repeats_with_its_own_2d_step() {
    // Review R52.4: the schematic repeats a connection per piece with a distance of its own.
    use crate::model::families::Connection;
    use crate::symbols::layers as lay;
    let mut u = UserSymbol { pins: vec![UserPin { pos: lay::P { x: 0.0, y: 0.0 }, label: "L".into(), internal: false }, UserPin { pos: lay::P { x: 2.0, y: 0.0 }, label: "N".into(), internal: false }], ..Default::default() };
    let list = vec![Connection { name: "L".into(), mode: "per_piece".into(), step_2d: Some([0.0, -6.0]), ..Default::default() }, Connection { name: "N".into(), mode: "per_piece".into(), ..Default::default() }];
    pins_per_piece(&mut u, &list);
    let pins = lay::pins(&u.layers, "3", &[]);
    let at = |name: &str| pins.iter().find(|x| x.label == name).map(|x| (x.pos.x, x.pos.y));
    assert_eq!(at("L3"), Some((0.0, -12.0)), "its own step");
    let (step, _) = at("N2").zip(at("N1")).map(|(a, b)| (a.0 - b.0, a.1 - b.1)).unwrap();
    assert!(step > 0.0, "the step of the layer: {step}");
}

#[test]
fn a_drawing_left_out_of_a_family_built_on_another_is_empty_and_the_others_inherited() {
    // B18.3, A-R49.6: the dialog New in the library makes the drawings ticked.
    let mut prj = Project::default();
    let key = super::super::new_from(&mut prj, "socket.schuko", true).unwrap();
    let drawn = |prj: &Project, w: Drawing| prj.symbols.iter().find(|u| u.key == drawing_of(prj, &key, w)).map_or(0, |u| u.prims.len() + u.layers.iter().map(|l| l.prims.len()).sum::<usize>());
    assert!(drawn(&prj, Drawing::Plan) > 0 || own_drawing(&prj, &key, Drawing::Plan).is_empty());
    leave_out(&mut prj, &key, Drawing::Plan).unwrap();
    assert!(!own_drawing(&prj, &key, Drawing::Plan).is_empty());
    assert_eq!(drawn(&prj, Drawing::Plan), 0);
    assert!(own_drawing(&prj, &key, Drawing::Schematic).is_empty(), "the schematic stays the base family's");
    leave_out_model(&mut prj, &key).unwrap();
    assert_eq!(super::super::get(&prj, &key).unwrap().bodies.as_deref().map(<[_]>::len), Some(0));
}

#[test]
fn a_copy_of_a_family_is_drawn_as_the_family() {
    // Belegprüfung nach P14 (R56.13): Duplicate of the socket outlet type F lost its new
    // schematic (a built-in drawing it is shown with, not one of the project).
    let mut prj = Project::default();
    for key in ["socket.schuko", "socket.cee", "rcd"] {
        let copy = super::super::new_from(&mut prj, key, false).unwrap();
        for w in Drawing::ALL {
            let a = draft(&prj, key, w, &|_, _| None).unwrap();
            let b = draft(&prj, &copy, w, &|_, _| None).unwrap();
            assert_eq!(own_drawing(&prj, &copy, w).is_empty(), shown_drawing(&prj, key, w).is_empty(), "{key} {w:?}");
            assert_eq!((&b.layers, &b.pins, &b.prims), (&a.layers, &a.pins, &a.prims), "{key} {w:?}");
        }
    }
}
