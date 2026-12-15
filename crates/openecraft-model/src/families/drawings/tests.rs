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
