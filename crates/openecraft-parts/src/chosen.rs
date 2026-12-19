//! What is chosen on a drawing area or in its structure (building block B13.8 of the family
//! editor): a list of elements of any kind, the first the one whose properties are shown.
//! The same rules for the 2D drawings and the 3D model: a click chooses one, with Ctrl it is
//! added or taken away; a command of the selection works on every element chosen.

/// `x` clicked: chosen alone, or with `add` (Ctrl) added to the list or taken out of it.
pub fn click<T: PartialEq>(list: &mut Vec<T>, x: T, add: bool) {
    if !add {
        list.clear();
        list.push(x);
        return;
    }
    toggle(list, x);
}

/// `x` added to the list, or taken out of it when it is in it.
pub fn toggle<T: PartialEq>(list: &mut Vec<T>, x: T) {
    match list.iter().position(|y| *y == x) {
        Some(i) => {
            list.remove(i);
        }
        None => list.push(x),
    }
}

/// The places `chosen` after one element was taken out at `gone` (the others close up).
pub fn removed(chosen: &[usize], gone: usize) -> Vec<usize> {
    chosen.iter().filter(|i| **i != gone).map(|i| if *i > gone { i - 1 } else { *i }).collect()
}

/// The order in which a command works through the elements `chosen` (their places), so that
/// what it does to one does not move the places of those still to come: from the last up
/// (deleting, duplicating, moving up) or from the first down (moving down: `first_down`).
pub fn order(chosen: &[usize], first_down: bool) -> Vec<usize> {
    let mut out: Vec<usize> = chosen.to_vec();
    out.sort_unstable();
    out.dedup();
    if !first_down {
        out.reverse();
    }
    out
}

#[cfg(test)]
mod tests;
