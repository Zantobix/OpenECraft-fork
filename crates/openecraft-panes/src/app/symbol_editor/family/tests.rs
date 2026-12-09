use super::*;

#[test]
fn looking_at_a_family_changes_nothing() {
    // Found in the test of 407eb2af: the editor showed "not saved" right after opening,
    // because the elements of the drawing were named while it was drawn.
    let prj = Project::default();
    for view in [View::Plan, View::Schematic] {
        let (orig, have) = drawing(&prj, &Doc::Family("socket.schuko".into()), view).unwrap();
        assert!(!have);
        let mut u = orig.clone();
        u.name_elements();
        assert_eq!(u, orig, "{view:?}");
    }
}

#[test]
fn a_surface_mounted_value_is_not_shown_in_a_flush_box() {
    // Review R33: Surface-mounted chosen, the 3D view said "Mounted on: flush box"
    // because the part of the number is the flush one.
    let flush_part = Some("Socket outlet, flush-mounted");
    assert!(!flush_mounted(&["surface".to_string()], flush_part));
    assert!(flush_mounted(&["flush".to_string()], None));
    assert!(flush_mounted(&[], flush_part));
    assert!(!flush_mounted(&[], Some("Socket outlet")));
}
