use super::*;

#[test]
fn groups_are_brought_together_at_the_place_of_one_member() {
    // B7.2, concept part 7: a group is a block of the stack.
    let g = ["a", "", "a", "b", "", "b"];
    assert!(!together_already(&g));
    assert_eq!(together(&g, Keep::Lowest), vec![0, 2, 1, 3, 5, 4]);
    assert_eq!(together(&g, Keep::Highest), vec![1, 0, 2, 4, 3, 5]);
    assert!(together_already(&["a", "a", "", "b"]));
}

#[test]
fn a_move_goes_past_a_whole_group_and_leaves_its_own_at_the_edge() {
    let g = ["", "a", "a", ""];
    assert_eq!(moved(&g, 0, true), Some((vec![1, 2, 0, 3], false)), "past the block");
    assert_eq!(moved(&g, 1, true), Some((vec![0, 2, 1, 3], false)), "within the group");
    assert_eq!(moved(&g, 2, true), Some((vec![0, 1, 2, 3], true)), "at the edge: out of the group");
    assert_eq!(moved(&g, 3, true), None, "at the top");
    assert_eq!(group_moved(&g, "a", false), Some(vec![1, 2, 0, 3]));
    assert_eq!(group_moved(&g, "a", true), Some(vec![0, 3, 1, 2]));
}

#[test]
fn a_dragged_row_lands_over_the_one_it_is_dropped_on() {
    let g = ["", "a", "a", ""];
    assert_eq!(dropped(&g, 3..4, 1, false), Some(vec![0, 1, 3, 2]), "into the group");
    assert_eq!(dropped(&g, 3..4, 1, true), None, "a block lands over the whole group: where it is");
    assert_eq!(dropped(&g, 0..1, 1, true), Some(vec![1, 2, 0, 3]));
    assert_eq!(dropped(&g, 1..3, 3, true), Some(vec![0, 3, 1, 2]), "a group as a block");
    assert_eq!(dropped(&g, 1..3, 2, true), None, "onto itself");
    let mut v = vec!['w', 'x', 'y', 'z'];
    permute(&mut v, &[0, 3, 1, 2]);
    assert_eq!(v, vec!['w', 'z', 'x', 'y']);
    assert_eq!(place_of(&[0, 3, 1, 2], 3), Some(1));
}

#[test]
fn a_group_copied_from_another_stack_and_left_empty_is_known() {
    // Groups per drawing (18.12.2026): only an empty group named as one of another stack.
    let names = ["Lid", "Frame", "Cover"];
    assert_eq!(copies_of_other_stacks(&names, &[true, false, true], &["Lid", "Frame"]), [0]);
    assert!(copies_of_other_stacks(&names, &[true, true, true], &[]).is_empty());
}

#[test]
fn any_section_moves_as_a_block_like_a_group() {
    // Review R55.2: a section made of the elements of one condition (not lying together)
    // moves as a group does: brought together and past the next unit, a whole group at once.
    let g = ["", "", "a", "a", "", ""];
    // Section {0, 4}: up past 5 (the next above its highest member).
    assert_eq!(block_moved(&g, &[0, 4], true), Some(vec![1, 2, 3, 5, 0, 4]));
    // Section {1, 5}: down past the group a (the next below its lowest member is 0).
    assert_eq!(block_moved(&g, &[1, 5], false), Some(vec![1, 5, 0, 2, 3, 4]));
    // Section {0, 1}: up past the whole group.
    assert_eq!(block_moved(&g, &[0, 1], true), Some(vec![2, 3, 0, 1, 4, 5]));
    assert_eq!(block_moved(&g, &[5], true), None, "at the top");
    // A group moved through the set is moved as before.
    assert_eq!(block_moved(&g, &[2, 3], true), Some(vec![0, 1, 4, 2, 3, 5]));
    assert_eq!(block_moved(&g, &[2, 3], true), group_moved(&g, "a", true));
    // Dropped: together over the element dropped on, over the whole group it lies in.
    assert_eq!(block_dropped(&g, &[0, 5], 2), Some(vec![1, 2, 3, 0, 5, 4]));
    assert_eq!(block_dropped(&g, &[0, 5], 0), None, "onto itself");
}
