use super::*;

#[test]
fn a_connection_repeated_per_piece_is_drawn_so() {
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", true).unwrap();
    let t = Target::Connection(0);
    assert!(set_property(&mut prj, &k, &t, openecraft_parts::rules::MODE, "per_piece", &values::Context::Always).unwrap());
    assert!(!set_property(&mut prj, &k, &t, openecraft_parts::rules::MODE, "per_piece", &values::Context::Always).unwrap(), "nothing changed the second time");
}
