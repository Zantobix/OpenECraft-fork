use super::*;

#[test]
fn bodies_are_added_after_the_one_chosen_moved_duplicated_and_removed() {
    let mut b: Vec<Body> = Vec::new();
    assert_eq!(apply(&mut b, &BodyOp::Add(NewBody::Box), None), Some(0));
    assert_eq!(apply(&mut b, &BodyOp::Add(NewBody::Cylinder), Some(0)), Some(1));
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

#[test]
fn the_ribbon_adds_an_extrusion_and_sets_the_join_and_the_repeat_of_the_chosen_body() {
    let mut b: Vec<Body> = Vec::new();
    assert_eq!(apply(&mut b, &BodyOp::Add(NewBody::Extrusion), None), Some(0));
    assert!(matches!(&b[0].shape, Shape::Extrusion { outline, .. } if outline.len() == 4));
    assert_eq!(apply(&mut b, &BodyOp::Join(0, Join::Difference), Some(0)), Some(0));
    assert_eq!(b[0].join, Join::Difference);
    assert_eq!(repeat_of(&b[0]), Repeat::Once);
    apply(&mut b, &BodyOp::Repeat(0, Repeat::PerCount), Some(0));
    assert_eq!((b[0].repeat.as_str(), b[0].grow.as_str(), b[0].step), ("count", "", [10.0, 0.0, 0.0]), "a step of one width");
    b[0].step = [71.0, 0.0, 0.0];
    apply(&mut b, &BodyOp::Repeat(0, Repeat::Grows), Some(0));
    assert_eq!((b[0].repeat.as_str(), b[0].grow.as_str(), b[0].step), ("", "count-1", [71.0, 0.0, 0.0]), "a step of its own is kept");
    assert_eq!(repeat_of(&b[0]), Repeat::Grows);
    apply(&mut b, &BodyOp::Repeat(0, Repeat::Once), Some(0));
    assert_eq!(repeat_of(&b[0]), Repeat::Once);
    assert_eq!(apply(&mut b, &BodyOp::Join(5, Join::Union), Some(0)), Some(0), "no such body: nothing changes");
}
