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
    assert_eq!(dropped(&g, 3..4, 1, false, false), Some(vec![0, 1, 3, 2]), "into the group");
    assert_eq!(dropped(&g, 3..4, 1, true, false), None, "a block lands over the whole group: where it is");
    assert_eq!(dropped(&g, 0..1, 1, true, false), Some(vec![1, 2, 0, 3]));
    assert_eq!(dropped(&g, 1..3, 3, true, false), Some(vec![0, 3, 1, 2]), "a group as a block");
    assert_eq!(dropped(&g, 1..3, 2, true, false), None, "onto itself");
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
    assert_eq!(block_dropped(&g, &[0, 5], 2, false), Some(vec![1, 2, 3, 0, 5, 4]));
    assert_eq!(block_dropped(&g, &[0, 5], 0, false), None, "onto itself");
}

/// A stack of named elements with groups for the tests of [`run`].
#[derive(Debug)]
struct Named(Vec<(String, String)>);

impl Stack for Named {
    type Item = (String, String);
    fn len(&self) -> usize {
        self.0.len()
    }
    fn group(&self, i: usize) -> String {
        self.0[i].1.clone()
    }
    fn set_group(&mut self, i: usize, g: &str) {
        self.0[i].1 = g.to_string();
    }
    fn item(&self, i: usize) -> (String, String) {
        self.0[i].clone()
    }
    fn insert(&mut self, at: usize, item: (String, String)) {
        self.0.insert(at, item);
    }
    fn remove(&mut self, i: usize) {
        self.0.remove(i);
    }
    fn reorder(&mut self, order: &[usize]) {
        permute(&mut self.0, order);
    }
}

fn named(list: &[(&str, &str)]) -> Named {
    Named(list.iter().map(|(n, g)| (n.to_string(), g.to_string())).collect())
}

fn names(s: &Named) -> Vec<&str> {
    s.0.iter().map(|(n, _)| n.as_str()).collect()
}

#[test]
fn up_and_down_are_one_place_and_front_and_back_the_ends() {
    let mut clip = Vec::new();
    let mut s = named(&[("a", ""), ("b", ""), ("c", "")]);
    assert_eq!(run(&mut s, Op::Up, &[0], &mut clip), [1]);
    assert_eq!(names(&s), ["b", "a", "c"]);
    assert_eq!(run(&mut s, Op::Front, &[0], &mut clip), [2]);
    assert_eq!(names(&s), ["a", "c", "b"]);
    assert_eq!(run(&mut s, Op::Back, &[2], &mut clip), [0]);
    assert_eq!(names(&s), ["b", "a", "c"]);
    assert_eq!(run(&mut s, Op::Down, &[2], &mut clip), [1]);
    assert_eq!(names(&s), ["b", "c", "a"]);
}

#[test]
fn every_command_keeps_the_groups_together() {
    // B7.6: from any choice, every command lands in a state where each group lies together.
    let start = [("a", ""), ("b", "g"), ("c", "g"), ("d", ""), ("e", "h"), ("f", "h")];
    let choices: Vec<Vec<usize>> = vec![vec![0], vec![1], vec![2], vec![4], vec![5], vec![1, 4], vec![0, 2], vec![1, 2], vec![]];
    for op in [Op::Delete, Op::Duplicate, Op::Up, Op::Down, Op::Front, Op::Back, Op::Cut, Op::Paste, Op::SelectAll] {
        for chosen in &choices {
            let mut s = named(&start);
            let mut clip = vec![("x".to_string(), "g".to_string())];
            let out = run(&mut s, op, chosen, &mut clip);
            let g: Vec<&str> = s.0.iter().map(|(_, g)| g.as_str()).collect();
            assert!(together_already(&g), "{op:?} on {chosen:?}: {:?}", s.0);
            assert!(out.iter().all(|i| *i < s.len()), "{op:?} on {chosen:?} chose {out:?}");
        }
    }
}

#[test]
fn an_element_put_into_a_group_lies_over_the_others_of_it() {
    // B7.2: into a group over its highest member; out of it over the group where it lay among
    // the others, else where it is. Every state lies together (B7.6).
    let start = [("a", ""), ("b", "g"), ("c", "g"), ("d", "g"), ("e", "h")];
    let mut s = named(&start);
    assert_eq!(into_group(&mut s, 0, "g"), 3);
    assert_eq!(names(&s), ["b", "c", "d", "a", "e"]);
    let mut s = named(&start);
    assert_eq!(into_group(&mut s, 2, ""), 3, "out of the middle: over the group");
    assert_eq!(names(&s), ["a", "b", "d", "c", "e"]);
    let mut s = named(&start);
    assert_eq!(into_group(&mut s, 1, ""), 1, "out at the edge: where it is");
    let mut s = named(&start);
    assert_eq!(into_group(&mut s, 4, "g"), 4, "already over the group");
    for i in 0..start.len() {
        for g in ["g", "h", "", "new"] {
            let mut s = named(&start);
            let at = into_group(&mut s, i, g);
            let groups: Vec<&str> = s.0.iter().map(|(_, g)| g.as_str()).collect();
            assert!(together_already(&groups), "{i} into {g:?}: {:?}", s.0);
            assert_eq!(s.0[at].1, g);
        }
    }
}

#[test]
fn a_group_is_moved_to_a_place_one_unit_after_the_other() {
    let mut s = named(&[("a", "x"), ("b", "y"), ("c", "y"), ("d", "z")]);
    assert!(group_moved_to(&mut s, "x", 2));
    assert_eq!(names(&s), ["b", "c", "d", "a"]);
    assert!(group_moved_to(&mut s, "y", 1));
    assert_eq!(names(&s), ["d", "b", "c", "a"]);
    assert!(!group_moved_to(&mut s, "y", 1), "already there");
    assert!(!group_moved_to(&mut s, "none", 0));
}

#[test]
fn an_element_dropped_onto_another_comes_over_it_into_its_group() {
    let start = [("a", ""), ("b", "g"), ("c", "g"), ("d", "")];
    let mut s = named(&start);
    assert_eq!(dropped_onto(&mut s, 0, 3, false), Some(3));
    assert_eq!(names(&s), ["b", "c", "d", "a"]);
    let mut s = named(&start);
    assert_eq!(dropped_onto(&mut s, 3, 1, false), Some(2), "between two of the group: into it");
    assert_eq!(names(&s), ["a", "b", "d", "c"]);
    assert_eq!(s.0[2].1, "g");
    let mut s = named(&start);
    assert_eq!(dropped_onto(&mut s, 1, 0, false), None, "already over it");
    assert_eq!(dropped_onto(&mut s, 2, 2, false), None);
    assert_eq!(dropped_onto(&mut s, 9, 0, false), None);
    for from in 0..start.len() {
        for onto in 0..start.len() {
            let mut s = named(&start);
            dropped_onto(&mut s, from, onto, false);
            let groups: Vec<&str> = s.0.iter().map(|(_, g)| g.as_str()).collect();
            assert!(together_already(&groups), "{from} onto {onto}: {:?}", s.0);
        }
    }
}

#[test]
fn what_is_dropped_in_the_lower_half_of_a_row_comes_under_it() {
    // Review R56.3: under the last row (the bottom of the stack) too.
    let start = [("a", ""), ("b", "g"), ("c", "g"), ("d", "")];
    let mut s = named(&start);
    assert_eq!(dropped_onto(&mut s, 3, 0, true), Some(0));
    assert_eq!(names(&s), ["d", "a", "b", "c"]);
    let mut s = named(&start);
    assert_eq!(dropped_onto(&mut s, 0, 2, true), Some(1), "under one of a group: into it");
    assert_eq!(names(&s), ["b", "a", "c", "d"]);
    assert_eq!(s.0[1].1, "g");
    let g = ["", "g", "g", ""];
    assert_eq!(dropped(&g, 3..4, 2, true, true), Some(vec![0, 3, 1, 2]), "a block under the whole group");
    assert_eq!(block_dropped(&g, &[1, 2], 0, true), Some(vec![1, 2, 0, 3]));
    assert_eq!(block_dropped(&g, &[1, 2], 3, true), None, "already under it");
    for from in 0..start.len() {
        for onto in 0..start.len() {
            let mut s = named(&start);
            dropped_onto(&mut s, from, onto, true);
            let groups: Vec<&str> = s.0.iter().map(|(_, g)| g.as_str()).collect();
            assert!(together_already(&groups), "{from} under {onto}: {:?}", s.0);
        }
    }
}
