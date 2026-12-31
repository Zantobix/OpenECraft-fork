//! The pictures of the symbol editor from a cache (B15.7; reviews R31.11, R49.7): what the
//! rules make of a family (its bodies as layers, its 3D model for a set of values) is
//! computed once per state of the family and set of values, so that moving the mouse,
//! placing and dragging never wait for it. A state is the fingerprint of the family, its
//! base families and what is asked; a change of the family gives another fingerprint.

use openecraft_core::families;
use openecraft_core::model::Project;
use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::thread::LocalKey;

/// The last results of one kind, the newest first; at most `cap` of them.
pub struct Memo<V> {
    entries: Vec<(u64, V)>,
    cap: usize,
}

impl<V: Clone> Memo<V> {
    pub const fn new(cap: usize) -> Memo<V> {
        Memo { entries: Vec::new(), cap }
    }

    /// The result kept for `key`, else `make()` kept for it.
    pub fn get_or(&mut self, key: u64, make: impl FnOnce() -> V) -> V {
        if let Some(i) = self.entries.iter().position(|(k, _)| *k == key) {
            let e = self.entries.remove(i);
            self.entries.insert(0, e);
            return self.entries[0].1.clone();
        }
        let v = make();
        self.entries.insert(0, (key, v.clone()));
        self.entries.truncate(self.cap.max(1));
        v
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// [`Memo::get_or`] of a cache of this thread (`thread_local!`).
pub fn cached<V: Clone + 'static>(memo: &'static LocalKey<RefCell<Memo<V>>>, key: u64, make: impl FnOnce() -> V) -> V {
    // `make` is called outside the borrow, so that it may use the same cache itself.
    if let Some(v) = memo.with(|m| m.borrow().entries.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone())) {
        return memo.with(|m| m.borrow_mut().get_or(key, || v));
    }
    let v = make();
    memo.with(|m| m.borrow_mut().get_or(key, || v))
}

/// The fingerprint of family `key` (with its base families) and of `asked`, what a result
/// is made of besides the family.
pub fn fingerprint(prj: &Project, key: &str, asked: &impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    key.hash(&mut h);
    let mut at = key.to_string();
    for _ in 0..16 {
        let Some(f) = families::get(prj, &at) else { break };
        serde_json::to_string(f).unwrap_or_default().hash(&mut h);
        if f.parent.is_empty() || f.parent == at {
            break;
        }
        at.clone_from(&f.parent);
    }
    asked.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests;
