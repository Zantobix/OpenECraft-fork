use super::*;

#[test]
fn a_step_stays_between_the_smallest_and_the_largest_number() {
    assert_eq!(step(1, (1, 4), true), 2);
    assert_eq!(step(4, (1, 4), true), 4);
    assert_eq!(step(1, (1, 4), false), 1);
    assert_eq!(step(0, (2, 4), false), 2);
}

#[test]
fn a_dragged_number_changes_slowly() {
    // Review R33.1: at most one step per 30 points dragged, not at once to the largest.
    const { assert!(DRAG_SPEED * 30.0 <= 1.0) };
}
