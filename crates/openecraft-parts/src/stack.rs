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
/// `onto` (dragged there, review R55.2), or under it (`under`, review R56.3): over or under the
/// whole block of a group `onto` lies in. `None` when nothing moves.
pub fn block_dropped(group: &[&str], members: &[usize], onto: usize, under: bool) -> Option<Vec<usize>> {
    if onto >= group.len() || members.contains(&onto) {
        return None;
    }
    let onto = edge_of_unit(group, onto, under);
    let out = put_by(group.len(), &|i| members.contains(&i), onto, !under)?;
    (out.iter().enumerate().any(|(k, i)| k != *i)).then_some(out)
}

/// The element at the edge of the unit (a whole group, else the element alone) `onto` lies in:
/// its lowest (`low`) or its highest.
fn edge_of_unit(group: &[&str], onto: usize, low: bool) -> usize {
    units(group).into_iter().find(|r| r.contains(&onto)).map_or(onto, |r| if low { r.start } else { r.end - 1 })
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

/// The order with the block `from` put just over element `onto` (dragged there, B7.2), or
/// under it (`under`, review R56.3): over or under the whole block of another group `onto` lies
/// in when `from` is a group (`block`), else into it. `None` when it stays where it is.
pub fn dropped(group: &[&str], from: Range<usize>, onto: usize, block: bool, under: bool) -> Option<Vec<usize>> {
    if onto >= group.len() || from.contains(&onto) {
        return None;
    }
    let onto = if block { edge_of_unit(group, onto, under) } else { onto };
    let rest: Vec<usize> = (0..group.len()).filter(|i| !from.contains(i)).collect();
    let at = rest.iter().position(|i| *i == onto)? + usize::from(!under);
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

/// One place up or down for the elements `members` (B7.2, review R55): one element as
/// [`moved`] (at the edge of its group it leaves it), several as a block ([`block_moved`]).
/// Gives the order and the elements that leave their group; `None`: nothing to do.
pub fn stepped(group: &[&str], members: &[usize], up: bool) -> Option<(Vec<usize>, Vec<usize>)> {
    match members {
        [] => None,
        [i] => moved(group, *i, up).map(|(o, leaves)| (o, if leaves { vec![*i] } else { Vec::new() })),
        _ => block_moved(group, members, up).map(|o| settled(group, members, o)),
    }
}

/// Order `order` of the elements `members` made valid (B7.6): a member of a group of which not
/// every member moves along leaves it, and whatever of a group still lies apart is brought
/// together at the place of its lowest element. Gives the order and the elements that leave.
fn settled(group: &[&str], members: &[usize], order: Vec<usize>) -> (Vec<usize>, Vec<usize>) {
    let leaves: Vec<usize> = members.iter().copied().filter(|i| *i < group.len() && !group[*i].is_empty() && (0..group.len()).any(|j| !members.contains(&j) && group[j] == group[*i])).collect();
    let after: Vec<&str> = order.iter().map(|i| if leaves.contains(i) { "" } else { group[*i] }).collect();
    if together_already(&after) {
        return (order, leaves);
    }
    let again = together(&after, Keep::Lowest);
    (again.iter().map(|k| order[*k]).collect(), leaves)
}

/// The elements `members` brought to the top of the stack (`up`, drawn over everything, last
/// in the order of cutting) or to its bottom, as a block in their order. A member of a group
/// of which not every member goes along leaves the group, so that every group still lies
/// together (B7.6). Gives the order and the elements that leave; `None`: nothing moves.
pub fn to_end(group: &[&str], members: &[usize], up: bool) -> Option<(Vec<usize>, Vec<usize>)> {
    let n = group.len();
    let is = |i: usize| members.contains(&i);
    let (inside, rest): (Vec<usize>, Vec<usize>) = (0..n).partition(|i| is(*i));
    if inside.is_empty() {
        return None;
    }
    let order: Vec<usize> = if up { rest.iter().chain(&inside).copied().collect() } else { inside.iter().chain(&rest).copied().collect() };
    let (order, leaves) = settled(group, &inside, order);
    (order.iter().enumerate().any(|(k, i)| k != *i) || !leaves.is_empty()).then_some((order, leaves))
}

/// A stack of elements as the commands see it (B7 after the cross-check of R55: one
/// interface, two stores): the bodies of a 3D model and the elements of a drawing.
pub trait Stack {
    type Item: Clone;
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// The key of the group of element `i` (empty: none).
    fn group(&self, i: usize) -> String;
    fn set_group(&mut self, i: usize, g: &str);
    fn item(&self, i: usize) -> Self::Item;
    /// Puts `item` in at place `at`, as a new element (a key of its own).
    fn insert(&mut self, at: usize, item: Self::Item);
    fn remove(&mut self, i: usize);
    /// The elements in `order` (see the module).
    fn reorder(&mut self, order: &[usize]);
    /// A copy of `item` as it is put in beside the original (a drawing moves it on where it
    /// would lie on what is there).
    fn beside(&self, item: Self::Item) -> Self::Item {
        item
    }
}

/// The commands on the elements of a stack (B8.1), the same for every store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Delete,
    Duplicate,
    /// One place up or down.
    Up,
    Down,
    /// To the top or the bottom of the stack.
    Front,
    Back,
    Copy,
    Cut,
    Paste,
    SelectAll,
}

/// Runs `op` on the elements `chosen` of stack `s` with the clipboard `clip`; gives the
/// elements chosen afterwards (bottom first). Every command lands in a valid state: a group
/// lies together (B7.6).
pub fn run<S: Stack + ?Sized>(s: &mut S, op: Op, chosen: &[usize], clip: &mut Vec<S::Item>) -> Vec<usize> {
    let mut chosen: Vec<usize> = chosen.iter().copied().filter(|i| *i < s.len()).collect();
    chosen.sort_unstable();
    chosen.dedup();
    let groups = |s: &S| (0..s.len()).map(|i| s.group(i)).collect::<Vec<_>>();
    let reordered = |s: &mut S, found: Option<(Vec<usize>, Vec<usize>)>, chosen: &[usize]| -> Vec<usize> {
        let Some((order, leaves)) = found else { return chosen.to_vec() };
        for i in leaves {
            s.set_group(i, "");
        }
        s.reorder(&order);
        let mut out: Vec<usize> = chosen.iter().filter_map(|i| place_of(&order, *i)).collect();
        out.sort_unstable();
        out
    };
    match op {
        Op::Delete => {
            for i in chosen.iter().rev() {
                s.remove(*i);
            }
            Vec::new()
        }
        Op::Duplicate => {
            // Each copy over its original, in its group (it lies beside the others of it).
            for i in chosen.iter().rev() {
                let copy = s.beside(s.item(*i));
                let g = s.group(*i);
                s.insert(i + 1, copy);
                s.set_group(i + 1, &g);
            }
            chosen.iter().enumerate().map(|(k, i)| i + 1 + k).collect()
        }
        Op::Up | Op::Down => {
            let g = groups(s);
            let g: Vec<&str> = g.iter().map(String::as_str).collect();
            reordered(s, stepped(&g, &chosen, op == Op::Up), &chosen)
        }
        Op::Front | Op::Back => {
            let g = groups(s);
            let g: Vec<&str> = g.iter().map(String::as_str).collect();
            reordered(s, to_end(&g, &chosen, op == Op::Front), &chosen)
        }
        Op::Copy => {
            *clip = chosen.iter().map(|i| s.item(*i)).collect();
            chosen
        }
        Op::Cut => {
            *clip = chosen.iter().map(|i| s.item(*i)).collect();
            run(s, Op::Delete, &chosen, clip)
        }
        Op::Paste => {
            // Over the element chosen last, in its group (decision of 22.12.2026, as Duplicate:
            // also over the top one of a group), else at the top in none.
            let at = chosen.last().map_or(s.len(), |i| i + 1);
            let inner = chosen.last().map(|i| s.group(*i)).unwrap_or_default();
            let items: Vec<S::Item> = clip.iter().map(|x| s.beside(x.clone())).collect();
            for (k, x) in items.into_iter().enumerate() {
                s.insert(at + k, x);
                s.set_group(at + k, &inner);
            }
            (at..at + clip.len()).collect()
        }
        Op::SelectAll => (0..s.len()).collect(),
    }
}

/// Element `i` of stack `s` moved to place `to` one place after the other, as the command Up or
/// Down moves it (B7.6: past a whole group, out of its own group at its edge), so that every
/// state on the way and at the end is valid. Gives its place at the end.
pub fn moved_to<S: Stack + ?Sized>(s: &mut S, i: usize, to: usize) -> usize {
    let mut at = i;
    let mut clip = Vec::new();
    for _ in 0..2 * s.len() + 2 {
        if at == to.min(s.len().saturating_sub(1)) {
            break;
        }
        let op = if to > at { Op::Up } else { Op::Down };
        let was_group = s.group(at);
        match run(s, op, &[at], &mut clip).first() {
            Some(&n) if n != at || s.group(n) != was_group => at = n,
            _ => break,
        }
    }
    at
}

/// Element `from` of stack `s` dragged onto element `onto` by its grip in the structure and put
/// just over it, or under it (`under`, review R56.3) (B7.2, the same in 2D and 3D): into the
/// group `onto` lies in. Gives its place afterwards; `None` when nothing moves.
pub fn dropped_onto<S: Stack + ?Sized>(s: &mut S, from: usize, onto: usize, under: bool) -> Option<usize> {
    if from >= s.len() || onto >= s.len() {
        return None;
    }
    let groups: Vec<String> = (0..s.len()).map(|j| s.group(j)).collect();
    let keys: Vec<&str> = groups.iter().map(String::as_str).collect();
    let order = dropped(&keys, from..from + 1, onto, false, under)?;
    s.reorder(&order);
    let at = place_of(&order, from)?;
    s.set_group(at, &groups[onto]);
    Some(at)
}

/// Element `i` of stack `s` put into group `g` (B7.2): over the others of it, so that the group
/// lies together; out of its group (`g` empty or a group without others) over the others of the
/// group it leaves where it lay among them. Gives its place afterwards.
pub fn into_group<S: Stack + ?Sized>(s: &mut S, i: usize, g: &str) -> usize {
    if i >= s.len() {
        return i;
    }
    let top_of = |s: &S, k: &str| (0..s.len()).rev().find(|j| *j != i && !k.is_empty() && s.group(*j) == k);
    let (into, out) = (top_of(s, g), top_of(s, &s.group(i)));
    s.set_group(i, g);
    let groups: Vec<String> = (0..s.len()).map(|j| s.group(j)).collect();
    let groups: Vec<&str> = groups.iter().map(String::as_str).collect();
    let Some(top) = into.or(out.filter(|_| !together_already(&groups))) else { return i };
    match dropped(&groups, i..i + 1, top, false, false) {
        Some(order) => {
            s.reorder(&order);
            place_of(&order, i).unwrap_or(i)
        }
        None => i,
    }
}

/// The block of group `g` of stack `s` moved to place `to` among the units of the stack, one
/// unit after the other as [`group_moved`] moves it; true when it moved.
pub fn group_moved_to<S: Stack + ?Sized>(s: &mut S, g: &str, to: usize) -> bool {
    let mut moved = false;
    for _ in 0..s.len() + 1 {
        let groups: Vec<String> = (0..s.len()).map(|j| s.group(j)).collect();
        let groups: Vec<&str> = groups.iter().map(String::as_str).collect();
        let Some(at) = units(&groups).iter().position(|r| !g.is_empty() && groups[r.start] == g) else { break };
        let Some(order) = (at != to).then(|| group_moved(&groups, g, to > at)).flatten() else { break };
        s.reorder(&order);
        moved = true;
    }
    moved
}

#[cfg(test)]
mod tests;
