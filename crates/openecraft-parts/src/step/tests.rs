use super::*;

#[test]
fn the_step_follows_the_zoom_as_banknotes_go() {
    assert_eq!(by_zoom(400.0), 0.1);
    assert_eq!(by_zoom(60.0), 0.2);
    assert_eq!(by_zoom(24.0), 0.5);
    assert_eq!(by_zoom(12.0), 1.0);
    assert_eq!(by_zoom(6.0), 2.0);
    assert_eq!(by_zoom(3.0), 5.0);
    assert_eq!(by_zoom(1.2), 10.0);
    assert_eq!(by_zoom(0.01), 10.0);
    assert_eq!(by_zoom(0.0), UNKNOWN);
    assert_eq!(by_zoom(f32::NAN), UNKNOWN);
    for z in [0.5f32, 2.0, 7.0, 30.0, 150.0] {
        let s = by_zoom(z);
        assert!(STEPS.contains(&s));
        assert!(s * z >= PIXELS || s == 10.0, "{z}: {s}");
    }
}

#[test]
fn a_step_chosen_replaces_the_one_of_the_zoom() {
    assert_eq!(chosen(Some(2.0), Some(400.0)), 2.0);
    assert_eq!(chosen(None, Some(400.0)), 0.1);
    assert_eq!(chosen(None, None), UNKNOWN);
    assert_eq!(chosen(Some(0.0), Some(12.0)), 1.0);
}

#[test]
fn the_grid_has_its_axis_and_every_tenth_line_major() {
    let l: Vec<_> = lines(-1.0, 12.0, 1.0).collect();
    assert_eq!(l.first(), Some(&(-1.0, Line::Minor)));
    assert!(l.contains(&(0.0, Line::Axis)));
    assert!(l.contains(&(10.0, Line::Major)));
    assert_eq!(l.len(), 14);
    assert_eq!(lines(0.0, 1.0e9, 0.1).count(), 4001);
    assert_eq!(lines(0.0, 1.0, 0.0).count(), 0);
}

#[test]
fn arrows_move_a_step_and_ten_with_shift() {
    assert_eq!(arrow(0.5, false), 0.5);
    assert_eq!(arrow(0.5, true), 5.0);
    assert_eq!(snap(1.26, 0.5), 1.5);
    assert!(reach(Some(400.0)) < reach(Some(4.0)));
}

#[test]
fn arrows_in_3d_move_along_the_axes_on_the_screen() {
    // Seen from the front (x to the right, z up): right is +x, up is +z.
    assert_eq!(on_screen([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], (1.0, 0.0)), [1.0, 0.0, 0.0]);
    assert_eq!(on_screen([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], (0.0, -2.0)), [0.0, 0.0, -2.0]);
    // Turned a little and from the back: the axis nearest, its sign as seen.
    assert_eq!(on_screen([-0.9, 0.3, 0.0], [0.1, 0.2, 0.97], (1.0, 1.0)), [-1.0, 0.0, 1.0]);
}

#[test]
fn a_dragged_point_snaps_to_a_point_near_else_onto_the_step() {
    assert_eq!(snap_to(9.7, &[10.0, 30.0], 1.0, 0.5), 10.0);
    assert_eq!(snap_to(12.3, &[10.0], 0.5, 0.5), 12.5);
    assert_eq!(snap_to(1.3, &[], 0.0, 0.5), 1.3);
}
