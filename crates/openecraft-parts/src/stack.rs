//! The stack of a view with its groups (building blocks B7.1 and B7.2 of the family editor):
//! the order of its elements, the first at the bottom, and the groups as blocks that lie
//! together. The functions give a new order as the places of before (`order[k]` is the old
//! place of what comes to place `k`); `group[i]` is the key of the group of element `i`, empty
//! for none. The same for the bodies of a 3D model and the elements of a drawing.
//!
//! A group belongs to the stack it was made in (decision of 18.12.2026): one of the 3D model is
//! not one of a drawing, one of the schematic symbol not one of the plan symbol; nothing makes
//! a group of the same name in another stack.

use std::ops::Range;

/// Which member of a group keeps its place when the group is brought together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    Lowest,
    Highest,
}

/// The units of the stack, bottom first: each element without a group alone, each run of the
/// elements of one group a block.
pub fn units(group: &[&str]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for (i, g) in group.iter().enumerate() {
        match out.last_mut() {
            Some(r) if !g.is_empty() && group[r.start] == *g => r.end = i + 1,
            _ => out.push(i..i + 1),
        }
    }
    out
}

/// Whether every group lies together.
pub fn together_already(group: &[&str]) -> bool {
    let u = units(group);
    u.iter().enumerate().all(|(k, r)| group[r.start].is_empty() || u[k + 1..].iter().all(|s| group[s.start] != group[r.start]))
}

/// The order in which every group lies together (B7.2), at the place of its lowest or highest
/// member; everything else keeps its order.
pub fn together(group: &[&str], keep: Keep) -> Vec<usize> {
    let n = group.len();
    let walk: Vec<usize> = match keep {
        Keep::Lowest => (0..n).collect(),
        Keep::Highest => (0..n).rev().collect(),
    };
    let mut done = vec![false; n];
    let mut out = Vec::with_capacity(n);
    for i in walk.iter().copied() {
        if done[i] {
            continue;
        }
        if group[i].is_empty() {
            done[i] = true;
            out.push(i);
            continue;
        }
        for j in walk.iter().copied().filter(|j| group[*j] == group[i]) {
            done[j] = true;
            out.push(j);
        }
    }
    if keep == Keep::Highest {
        out.reverse();
    }
    out
}

/// The order with the block `from` put at the other side of the unit next to it, up (`true`,
/// over the others) or down; `None` when there is none.
pub fn unit_moved(group: &[&str], from: Range<usize>, up: bool) -> Option<Vec<usize>> {
    let u = units(group);
    let next = if up {
        u.iter().find(|r| r.start == from.end)?.clone()
    } else {
        u.iter().find(|r| r.end == from.start)?.clone()
    };
    let (lo, hi) = if up { (from.clone(), next) } else { (next, from.clone()) };
    let mut out: Vec<usize> = (0..lo.start).collect();
    out.extend(hi);
    out.extend(lo.clone());
    out.extend(out.len()..group.len());
    Some(out)
}

/// One place up or down for element `i` (B7.2): within its group it changes places with its
/// neighbour; at the edge of its group it leaves the group (`true`) and keeps its place; else
/// it goes past the next unit (a whole group). `None`: nothing to do.
pub fn moved(group: &[&str], i: usize, up: bool) -> Option<(Vec<usize>, bool)> {
    if i >= group.len() {
        return None;
    }
    if !group[i].is_empty() {
        let j = if up { i + 1 } else { i.wrapping_sub(1) };
        if j < group.len() && group[j] == group[i] {
            let mut out: Vec<usize> = (0..group.len()).collect();
            out.swap(i, j);
            return Some((out, false));
        }
        return Some(((0..group.len()).collect(), true));
    }
    unit_moved(group, i..i + 1, up).map(|o| (o, false))
}

/// The block of group `g` one unit up or down (B7.2). `None` when it is empty or at the end.
pub fn group_moved(group: &[&str], g: &str, up: bool) -> Option<Vec<usize>> {
    let r = units(group).into_iter().find(|r| !g.is_empty() && group[r.start] == g)?;
    unit_moved(group, r, up)
}

/// The order with the elements `members` (at any places) brought together as a block, in their
/// order, and put past the unit next to the block, up (`true`, over its highest member) or down
/// (review R55.2: a section of the structure that is no group is moved like one). `None` when
/// nothing lies beyond it.
pub fn block_moved(group: &[&str], members: &[usize], up: bool) -> Option<Vec<usize>> {
    let n = group.len();
    let is = |i: usize| members.contains(&i);
    let inside = members.iter().copied().filter(|i| *i < n);
    let edge = if up { inside.max()? } else { inside.min()? };
    let next = if up { (edge + 1..n).find(|i| !is(*i))? } else { (0..edge).rev().find(|i| !is(*i))? };
    let unit = units(group).into_iter().find(|r| r.contains(&next))?;
    let anchor = if unit.clone().any(is) {
        next
    } else if up {
        unit.end - 1
    } else {
        unit.start
    };
    put_by(n, &is, anchor, up)
}

/// The order with the elements `members` (at any places) put together just over element
/// `onto` (dragged there, review R55.2): over the whole block of a group `onto` lies in.
/// `None` when nothing moves.
pub fn block_dropped(group: &[&str], members: &[usize], onto: usize) -> Option<Vec<usize>> {
    if onto >= group.len() || members.contains(&onto) {
        return None;
    }
    let onto = units(group).into_iter().find(|r| r.contains(&onto)).map_or(onto, |r| r.end - 1);
    let out = put_by(group.len(), &|i| members.contains(&i), onto, true)?;
    (out.iter().enumerate().any(|(k, i)| k != *i)).then_some(out)
}

/// The places `0..n` with those where `is` holds taken out and put together beside `anchor`,
/// over it (`over`) or under it.
fn put_by(n: usize, is: &dyn Fn(usize) -> bool, anchor: usize, over: bool) -> Option<Vec<usize>> {
    let rest: Vec<usize> = (0..n).filter(|i| !is(*i)).collect();
    let at = rest.iter().position(|i| *i == anchor)? + usize::from(over);
    let mut out = rest[..at].to_vec();
    out.extend((0..n).filter(|i| is(*i)));
    out.extend_from_slice(&rest[at..]);
    Some(out)
}

/// The order with the block `from` put just over element `onto` (dragged there, B7.2): over
/// the whole block of another group `onto` lies in when `from` is a group (`block`), else
/// into it. `None` when it stays where it is.
pub fn dropped(group: &[&str], from: Range<usize>, onto: usize, block: bool) -> Option<Vec<usize>> {
    if onto >= group.len() || from.contains(&onto) {
        return None;
    }
    let onto = if block { units(group).into_iter().find(|r| r.contains(&onto)).map_or(onto, |r| r.end - 1) } else { onto };
    let rest: Vec<usize> = (0..group.len()).filter(|i| !from.contains(i)).collect();
    let at = rest.iter().position(|i| *i == onto)? + 1;
    let mut out = rest[..at].to_vec();
    out.extend(from);
    out.extend_from_slice(&rest[at..]);
    (out.iter().enumerate().any(|(k, i)| k != *i)).then_some(out)
}

/// The groups (by their names, `empty[k]`: whether group `k` holds nothing) that were only
/// copies of a group of another stack (`elsewhere`: the names of the groups there), made by
/// the editor of before that kept one group for the 3D model and both drawings: those empty
/// with a name found elsewhere. A group belongs to its own stack (see the module).
pub fn copies_of_other_stacks(names: &[&str], empty: &[bool], elsewhere: &[&str]) -> Vec<usize> {
    (0..names.len()).filter(|&k| empty.get(k).copied().unwrap_or(false) && elsewhere.contains(&names[k])).collect()
}

/// `list` in `order` (see the module).
pub fn permute<T: Clone>(list: &mut Vec<T>, order: &[usize]) {
    *list = order.iter().map(|i| list[*i].clone()).collect();
}

/// The new place of what was at place `i` before.
pub fn place_of(order: &[usize], i: usize) -> Option<usize> {
    order.iter().position(|k| *k == i)
}

#[cfg(test)]
mod tests;
