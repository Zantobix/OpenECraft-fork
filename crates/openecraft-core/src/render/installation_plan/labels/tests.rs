use super::*;

fn spot(x: f32, y: f32, energy: f32) -> Spot {
    Spot { rect: ([x, y], [x + 4.0, y + 1.0]), energy }
}

#[test]
fn two_tags_wanting_the_same_place_share_it_out() {
    // Both like the place at (0, 0) best; the second has a place nearly as good beside it,
    // the first only one far down its list: the second gives way.
    let spots = vec![vec![spot(0.0, 0.0, 0.0), spot(0.0, 5.0, 9.0)], vec![spot(0.0, 0.0, 0.0), spot(0.0, -2.0, 1.0)]];
    assert_eq!(solve(&spots), vec![0, 1]);
}

#[test]
fn a_tag_keeps_off_a_wall_rather_than_off_another_tag() {
    // R12.6: a wall weighs more than a tag.
    let wall = ([0.0, 4.0], [10.0, 6.0]);
    let r = ([0.0, 4.5], [4.0, 5.5]);
    let e = energy(r, 0, &[wall], &[], 0, &[]);
    assert!(e >= WALL && WALL > CLASH && ROOM > CLASH && CLASH > SYMBOL && SYMBOL > NAME && NAME > 10.0 * STEP);
    let spots = vec![vec![Spot { rect: r, energy: e }, spot(0.0, 0.0, 1.0)], vec![spot(0.0, 0.0, 0.0)]];
    assert_eq!(solve(&spots), vec![1, 0], "over the other tag rather than in the wall");
}

#[test]
fn a_chain_of_tags_settles_in_a_row() {
    // Five tags all wanting the place of the first: each takes the next one along.
    let spots: Vec<Vec<Spot>> = (0..5).map(|i| (0..5).map(|k| spot(0.0, 2.0 * k as f32, if k == 0 { 0.0 } else { 1.0 + (k as f32 - i as f32).abs() })).collect()).collect();
    let pick = solve(&spots);
    let mut seen = pick.clone();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), 5, "all apart: {pick:?}");
}
