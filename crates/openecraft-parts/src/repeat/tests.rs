use super::*;

fn count(n: f32) -> Values {
    Values::from([("count".to_string(), n)])
}

#[test]
fn per_piece_gives_a_copy_for_each_piece_moved_by_the_step() {
    let c = instances(Mode::PerPiece, "", &count(3.0), [71.0, 0.0, 0.0]);
    assert_eq!(c.iter().map(|i| (i.offset[0], i.n)).collect::<Vec<_>>(), [(0.0, 1), (71.0, 2), (142.0, 3)]);
    assert_eq!(instances(Mode::PerPiece, "count+1", &count(1.0), [1.0, 2.0, 0.0]).len(), 2);
    assert!(instances(Mode::PerPiece, "count-2", &count(1.0), [1.0, 0.0, 0.0]).is_empty());
}

#[test]
fn grows_and_after_are_one_copy_longer_or_moved_on() {
    let g = instances(Mode::Grows, "count-1", &count(3.0), [-71.0, 0.0, 0.0]);
    assert_eq!((g.len(), g[0].grow, g[0].offset), (1, [-142.0, 0.0, 0.0], [0.0; 3]));
    let a = instances(Mode::After, "count", &count(2.0), [71.0, 0.0, 0.0]);
    assert_eq!((a.len(), a[0].offset), (1, [142.0, 0.0, 0.0]));
    // Without a number of its own: one less than the pieces.
    assert_eq!(instances(Mode::After, "", &count(3.0), [4.0, 0.0, 0.0])[0].offset, [8.0, 0.0, 0.0]);
    assert_eq!(instances(Mode::Once, "count", &count(3.0), [4.0, 0.0, 0.0]), [Instance { offset: [0.0; 3], grow: [0.0; 3], n: 1 }]);
}

#[test]
fn the_modes_have_the_keys_of_the_files() {
    for m in [Mode::Once, Mode::PerPiece, Mode::Grows, Mode::After] {
        assert_eq!(Mode::from_key(m.key()), m);
    }
    assert_eq!(Mode::from_key("piece"), Mode::PerPiece);
}

#[test]
fn a_body_takes_the_mode_by_the_key_of_the_table() {
    // The key `per_piece` of the element table sets a body per piece as the old `piece` does.
    let mut b = crate::bodies::Body::new(crate::bodies::Shape::Box { size: [1.0; 3] });
    b.set_mode("per_piece");
    assert_eq!(b.repeat_spec(), (Mode::PerPiece, "count"));
    b.set_mode("grows");
    assert_eq!(b.repeat_spec(), (Mode::Grows, "count"));
}

/// Self-review: a number typed far too large makes no more than the most pieces.
#[test]
fn a_huge_number_of_pieces_is_limited() {
    assert_eq!(instances(Mode::PerPiece, "1e9", &count(2.0), [1.0, 0.0, 0.0]).len(), MAX_PIECES as usize);
    assert_eq!(instances(Mode::PerPiece, "count * 100000", &count(2.0), [1.0, 0.0, 0.0]).len(), MAX_PIECES as usize);
    let far = instances(Mode::After, "1e30", &count(2.0), [1.0, 0.0, 0.0]);
    assert_eq!(far[0].offset[0], MAX_PIECES);
}

#[test]
fn a_step_by_names_is_the_same_for_every_element() {
    // Review R55.5: one way to write, read and work out a step with names.
    let mut step = [0.0; 3];
    let mut steps: [String; 3] = Default::default();
    put_step("piece; 2,5; depth", &mut step, &mut steps);
    assert_eq!((step, steps.clone()), ([0.0, 2.5, 0.0], ["piece".to_string(), String::new(), "depth".to_string()]));
    assert_eq!(step_text(step, &steps), "piece; 2.5; depth");
    assert_eq!(named_step(step, &steps, &count(1.0), [40.0, 0.0, 0.0], Some([1.0, 2.0, 7.0])), [40.0, 2.5, 7.0]);
    assert_eq!(named_step(step, &steps, &count(1.0), [40.0, 0.0, 0.0], None), [40.0, 2.5, 0.0]);
    assert!(!no_steps(&steps) && no_steps(&Default::default()));
}

/// A-R54.V.4: the third piece dragged by 10 mm moves the step by 5 mm (two steps from the first),
/// rounded to the grid; the first piece keeps the step.
#[test]
fn dragging_a_further_piece_changes_the_step_by_its_share() {
    assert_eq!(dragged_step([10.0, 0.0, 0.0], [10.0, 0.0, 0.0], 3, None), [15.0, 0.0, 0.0]);
    assert_eq!(dragged_step([10.0, 0.0, 0.0], [4.0, 1.2, 0.0], 2, Some(1.0)), [14.0, 1.0, 0.0]);
    assert_eq!(dragged_step([10.0, 0.0, 0.0], [7.0, 0.0, 0.0], 1, Some(1.0)), [10.0, 0.0, 0.0]);
}
