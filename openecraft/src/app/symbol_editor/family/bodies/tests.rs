use super::*;

#[test]
fn bodies_are_added_after_the_one_chosen_moved_duplicated_and_removed() {
    let mut b: Vec<Body> = Vec::new();
    assert_eq!(apply(&mut b, &BodyOp::Add(false), None), Some(0));
    assert_eq!(apply(&mut b, &BodyOp::Add(true), Some(0)), Some(1));
    assert!(matches!(b[1].shape, Shape::Cylinder { .. }));
    assert_eq!(apply(&mut b, &BodyOp::Move(1, false), Some(1)), Some(0));
    assert!(matches!(b[0].shape, Shape::Cylinder { .. }));
    assert_eq!(apply(&mut b, &BodyOp::Move(1, true), Some(1)), Some(1), "the top one stays");
    assert_eq!(apply(&mut b, &BodyOp::Duplicate(0), Some(0)), Some(1));
    assert_eq!((b.len(), &b[0], &b[1]), (3, &b[1].clone(), &b[0].clone()));
    assert_eq!(apply(&mut b, &BodyOp::Remove(2), Some(2)), Some(1));
    assert_eq!(apply(&mut b, &BodyOp::Remove(0), Some(0)), Some(0));
    assert_eq!(apply(&mut b, &BodyOp::Remove(0), Some(0)), None);
    assert!(b.is_empty());
}
