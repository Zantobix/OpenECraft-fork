//! What a drop in the structure of the 3D model does (B7.2): a group moved as a block, something
//! dragged to another place, dropped on the head of a section.

use super::*;

/// `bodies` with a group moved as a block or something dragged to another place (B7.2);
/// gives the index of the body chosen after it.
pub(super) fn moved_in_stack(bodies: &mut Vec<Body>, op: &BodyOp, chosen: Option<usize>) -> Option<usize> {
    match *op {
        BodyOp::MoveGroup(ref g, up) => {
            let was = chosen.and_then(|c| bodies.get(c)).cloned();
            if let Some(order) = stack::group_moved(&group_keys(bodies), g, up) {
                stack::permute(bodies, &order);
            }
            was.and_then(|b| bodies.iter().position(|x| *x == b)).or(chosen)
        }
        BodyOp::MoveBlock(ref members, up) => {
            let was = chosen.and_then(|c| bodies.get(c)).cloned();
            if let Some(order) = stack::block_moved(&group_keys(bodies), members, up) {
                stack::permute(bodies, &order);
            }
            was.and_then(|b| bodies.iter().position(|x| *x == b)).or(chosen)
        }
        BodyOp::Drop(super::super::structure::Dragged::Block(ref members), onto, under) if onto < bodies.len() => {
            let Some(order) = stack::block_dropped(&group_keys(bodies), members, onto, under) else { return chosen };
            stack::permute(bodies, &order);
            chosen.and_then(|c| stack::place_of(&order, c))
        }
        // A body dragged onto another: the way of 2D too (`stack::dropped_onto`).
        BodyOp::Drop(super::super::structure::Dragged::Row(_, i), onto, under) => stack::dropped_onto(&mut Bodies(bodies), i, onto, under).or(chosen),
        BodyOp::Drop(super::super::structure::Dragged::Group(ref g), onto, under) if onto < bodies.len() => {
            let keys = group_keys(bodies);
            let Some(from) = stack::units(&keys).into_iter().find(|r| !g.is_empty() && keys[r.start] == g) else { return chosen };
            let Some(order) = stack::dropped(&keys, from, onto, true, under) else { return chosen };
            stack::permute(bodies, &order);
            chosen.and_then(|c| stack::place_of(&order, c))
        }
        _ => chosen,
    }
}

/// What `d` dropped on the head of a section with the bodies `list` (top first) does: over its top
/// body; under its last one where it is folded away (review R56.3: where the line is drawn).
pub(super) fn on_head(d: super::super::structure::Drop, list: &[usize], open: bool) -> Option<BodyOp> {
    let (top, last) = (list.first()?, list.last()?);
    // A group is not put into another by dragging: no line on the lower half of an open head.
    (!(d.under && open && matches!(d.what, super::super::structure::Dragged::Group(_)))).then_some(())?;
    Some(if d.under && !open { BodyOp::Drop(d.what, *last, true) } else { BodyOp::Drop(d.what, *top, false) })
}
