use super::*;

fn key(t: &(&'static str, i32)) -> &'static str {
    t.0
}

#[test]
fn a_list_built_on_another_changes_hides_and_adds_item_by_item() {
    // Review R59.2: one rule for the bodies of 3D and the elements of 2D.
    let base = [("a", 1), ("b", 2), ("c", 3)];
    let list = [("a", 1), ("c", 30), ("d", 4)];
    let c = changes(&base, &list, key).unwrap();
    assert_eq!(c, Changes { changed: vec!["c"], added: vec!["d"], hidden: vec!["b"] });
    // Kept as changes, the list comes back from the base; a change of the base carries over
    // to what is taken over.
    let over: Vec<Over<&str, (&str, i32)>> = vec![("c", Some(("c", 30))), ("d", Some(("d", 4))), ("b", None)];
    assert_eq!(apply(&base, &over, key), list);
    let later = [("a", 10), ("b", 2), ("c", 3)];
    assert_eq!(apply(&later, &over, key), [("a", 10), ("c", 30), ("d", 4)]);
}

#[test]
fn items_taken_over_in_another_order_are_a_list_of_its_own() {
    assert!(changes(&[("a", 1), ("b", 2)], &[("b", 2), ("a", 1)], key).is_none());
    assert!(changes(&[("a", 1)], &[("d", 4), ("a", 1)], key).is_none(), "added before what is taken over");
}
