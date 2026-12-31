//! What is chosen on a drawing area or in its structure (building block B13.8 of the family
//! editor): a list of elements of any kind, the first the one whose properties are shown.
//! The same rules for the 2D drawings and the 3D model: a click chooses one, with Ctrl it is
//! added or taken away; a command of the selection works on every element chosen.

/// What is chosen on one drawing area (B13.8): the element whose properties are shown and the
/// further ones. The 2D drawings choose their elements with it, the 3D model its bodies.
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen<T> {
    pub first: Option<T>,
    pub more: Vec<T>,
}

impl<T> Default for Chosen<T> {
    fn default() -> Self {
        Chosen { first: None, more: Vec::new() }
    }
}

impl<T: PartialEq + Copy> Chosen<T> {
    /// All chosen, the first first, none twice.
    pub fn all(&self) -> Vec<T> {
        let mut out: Vec<T> = self.first.into_iter().collect();
        for x in &self.more {
            if !out.contains(x) {
                out.push(*x);
            }
        }
        out
    }

    /// `list` chosen, its first shown.
    pub fn set(&mut self, list: Vec<T>) {
        let mut it = list.into_iter();
        self.first = it.next();
        self.more = it.collect();
    }

    /// `x` clicked ([`click`]).
    pub fn click(&mut self, x: T, add: bool) {
        let mut list = self.all();
        click(&mut list, x, add);
        self.set(list);
    }

    pub fn contains(&self, x: T) -> bool {
        self.first == Some(x) || self.more.contains(&x)
    }

    pub fn clear(&mut self) {
        self.set(Vec::new());
    }
}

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
