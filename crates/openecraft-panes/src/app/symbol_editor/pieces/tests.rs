use super::*;
use openecraft_parts::bodies::{Body, Shape};

/// The Schuko socket outlet with one body repeated per piece, 20 mm apart, and one drawn once.
fn per_piece() -> (Project, &'static str) {
    let mut prj = Project::default();
    let k = "socket.schuko";
    let per = Body { repeat: "count".into(), step: [20.0, 0.0, 0.0], ..Body::new(Shape::Box { size: [10.0; 3] }) };
    let once = Body { at: [0.0, 30.0, 0.0], ..Body::new(Shape::Box { size: [10.0; 3] }) };
    let mut f = openecraft_core::families::editable(openecraft_core::families::get(&prj, k).unwrap());
    f.bodies = Some(vec![per, once]);
    openecraft_core::families::define(&mut prj, f).unwrap();
    (prj, k)
}

#[test]
fn the_further_pieces_of_a_body_have_their_boxes_one_step_apart() {
    // A-R54.V.4 in 3D: a drag can begin on piece 2 or 3 of the body chosen; a body drawn once has none.
    let (prj, k) = per_piece();
    let first = bodies::chosen_box(&prj, k, ("3", &[]), (&family::Row::Base, 0)).unwrap();
    let boxes = piece_boxes(&prj, k, ("3", &[]), (&family::Row::Base, 0));
    assert_eq!(boxes.len(), 2, "pieces 2 and 3");
    assert_eq!((boxes[0].0[0] - first.0[0], boxes[1].0[0] - first.0[0]), (20.0, 40.0));
    assert!(piece_boxes(&prj, k, ("3", &[]), (&family::Row::Base, 1)).is_empty());
}

#[test]
fn dragging_a_further_piece_in_3d_sets_the_step_of_its_body() {
    // A-R54.V.4 (rollback check of test version 4 (8)), the rule of 2D: piece 3 dragged by 10 mm
    // makes the step 5 mm longer, written as the property Step of the body (the one way).
    let (prj, k) = per_piece();
    let mut start = None;
    let e = body_step(&prj, k, ("3", &[]), (&family::Row::Base, 0, 3), [10.0, 0.0, 0.0], &mut start, true);
    assert_eq!(start, Some([20.0, 0.0, 0.0]), "the step the drag began with");
    let Some(family::Edit::Property(t, field, value, _)) = e else { panic!("no edit of the step") };
    assert_eq!((t, field.as_str(), value.as_str()), (openecraft_core::families::rules::body_target(0), openecraft_parts::rules::STEP, "25; 0; 0"));
    // Not moved: nothing to change; let go: the start is forgotten.
    assert!(body_step(&prj, k, ("3", &[]), (&family::Row::Base, 0, 3), [0.0; 3], &mut start, false).is_none());
    assert_eq!(start, None);
}

#[test]
fn a_further_connection_point_is_found_inside_its_ring() {
    // P19b mouse check: a press in the middle of the grey ring of L2 found nothing (only its
    // outline counted), so it was neither chosen nor dragged; an own point is taken inside too.
    let mut se = SymbolEditor { zoom: 12.0, ..Default::default() };
    let under = vec![Prim::Circle { c: p(28.0, 0.0), r: 0.7, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 }];
    se.count_under = vec![(0, "pins".into(), Hit::Pin(0), 2)];
    let u = UserSymbol::default();
    assert_eq!(under_hit(&se, &u, &under, p(28.0, 0.0)), Some((0, "pins".into(), Hit::Pin(0), 2)));
    assert_eq!(under_hit(&se, &u, &under, p(28.6, 0.3)), Some((0, "pins".into(), Hit::Pin(0), 2)));
    assert!(under_hit(&se, &u, &under, p(31.0, 0.0)).is_none(), "beside it nothing");
    // Not a ring of a point: only its outline, as before.
    se.count_under = vec![(0, "k".into(), Hit::Prim(0), 2)];
    assert!(under_hit(&se, &u, &under, p(28.0, 0.0)).is_none());
}
