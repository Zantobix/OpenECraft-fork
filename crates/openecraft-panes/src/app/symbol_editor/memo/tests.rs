use super::*;

#[test]
fn a_result_is_made_once_per_key_and_the_oldest_goes_first() {
    let mut m = Memo::new(2);
    let mut made = 0;
    for key in [1, 1, 2, 1, 3, 2] {
        m.get_or(key, || {
            made += 1;
            key * 10
        });
    }
    // 1, 2 and 3 once each; 2 again after 3 pushed it out (1 was used after it).
    assert_eq!(made, 4);
    assert_eq!(m.len(), 2);
}

#[test]
fn another_state_of_the_family_has_another_fingerprint() {
    let mut prj = Project::default();
    let a = fingerprint(&prj, "socket.schuko", &"1");
    assert_eq!(a, fingerprint(&prj, "socket.schuko", &"1"));
    assert_ne!(a, fingerprint(&prj, "socket.schuko", &"2"));
    let f = families::drawings::own(&mut prj, "socket.schuko").unwrap();
    f.name = format!("{} 2", f.name);
    assert_ne!(a, fingerprint(&prj, "socket.schuko", &"1"));
}
