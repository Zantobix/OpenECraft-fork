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

#[test]
fn one_kind_of_choice_for_the_drawings_and_the_model() {
    let mut c: Chosen<usize> = Chosen::default();
    c.click(3, false);
    c.click(5, true);
    assert_eq!(c.all(), vec![3, 5]);
    assert!(c.contains(5));
    c.click(3, true);
    assert_eq!((c.first, c.all()), (Some(5), vec![5]));
    c.more.push(5);
    assert_eq!(c.all(), vec![5], "none twice");
    c.clear();
    assert!(c.all().is_empty());
}
