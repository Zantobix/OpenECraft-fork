use super::*;

#[test]
fn a_click_chooses_one_and_with_ctrl_adds_or_takes_away() {
    let mut list = vec![1, 2];
    click(&mut list, 5, false);
    assert_eq!(list, vec![5]);
    click(&mut list, 7, true);
    assert_eq!(list, vec![5, 7]);
    click(&mut list, 5, true);
    assert_eq!(list, vec![7]);
}

#[test]
fn a_command_works_from_the_end_so_that_the_places_stay() {
    assert_eq!(order(&[3, 1, 3, 2], false), vec![3, 2, 1]);
    assert_eq!(order(&[3, 1, 2], true), vec![1, 2, 3]);
    assert_eq!(removed(&[0, 2, 4], 2), vec![0, 3]);
}
