use super::*;

#[test]
fn a_built_in_family_is_in_a_valid_state() {
    let prj = Project::default();
    for f in crate::families::all(&prj) {
        assert!(invariants(&prj, &f.key).is_empty(), "{:?}", invariants(&prj, &f.key));
    }
}

#[test]
fn a_body_moved_to_a_place_goes_past_whole_groups() {
    let body = |n: &str, g: &str| Body { name: n.into(), group: g.into(), ..Body::new(openecraft_parts::bodies::Shape::Box { size: [1.0; 3] }) };
    let mut list = vec![body("a", ""), body("b", "g"), body("c", "g"), body("d", "")];
    let at = moved_to(&mut Bodies(&mut list), 0, 2);
    let names: Vec<&str> = list.iter().map(|b| b.name.as_str()).collect();
    assert_eq!((names, at), (vec!["b", "c", "a", "d"], 2), "over the whole group, not into it");
    let groups: Vec<&str> = list.iter().map(|b| b.group.as_str()).collect();
    assert!(openecraft_parts::stack::together_already(&groups));
    // A member to the far end leaves its group on the way.
    let at = moved_to(&mut Bodies(&mut list), 0, 3);
    assert_eq!(at, 3);
    assert!(list[3].group.is_empty() && list[3].name == "b");
}
