//! What a list built on another changes of it, item by item (review R59.2: one rule for the
//! bodies of a 3D model and the elements of a drawing). A family built on another takes over
//! every item of its base; it changes one (an item of the same key in its place), hides one
//! (taken away there only) or adds one (after the items taken over).

/// One change of a list built on another: the key of the item and the item it is now
/// (`None`: hidden there).
pub type Over<K, T> = (K, Option<T>);

/// The items `base` with the changes `over`: the first item of the same key not changed yet
/// is replaced or, hidden, taken away; the others are added at the end.
pub fn apply<T: Clone, K: PartialEq>(base: &[T], over: &[Over<K, T>], key: impl Fn(&T) -> K) -> Vec<T> {
    let mut out: Vec<Option<T>> = base.iter().cloned().map(Some).collect();
    let mut used = vec![false; base.len()];
    let mut added = Vec::new();
    for (k, item) in over {
        match (0..base.len()).find(|&i| !used[i] && key(&base[i]) == *k) {
            Some(i) => {
                used[i] = true;
                out[i].clone_from(item);
            }
            None => added.extend(item.iter().cloned()),
        }
    }
    out.into_iter().flatten().chain(added).collect()
}

/// What makes the items `base` into `list` (see [`changes`]): the keys of the items changed,
/// added and hidden.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes<K> {
    pub changed: Vec<K>,
    pub added: Vec<K>,
    pub hidden: Vec<K>,
}

/// What makes `base` into `list`, item by item, in the form [`apply`] takes back: an item of
/// a key of the base that differs is changed, one of another key added, a key of the base
/// missing hidden. `None` when that cannot be said so: the items taken over are in another
/// order, or one is added before them (the list is then one of its own).
pub fn changes<T: PartialEq, K: PartialEq + Clone>(base: &[T], list: &[T], key: impl Fn(&T) -> K) -> Option<Changes<K>> {
    let mut used = vec![false; base.len()];
    let matched: Vec<Option<usize>> = list
        .iter()
        .map(|t| {
            let k = key(t);
            let i = (0..base.len()).find(|&i| !used[i] && key(&base[i]) == k);
            if let Some(i) = i {
                used[i] = true;
            }
            i
        })
        .collect();
    let places: Vec<usize> = matched.iter().flatten().copied().collect();
    let first_added = matched.iter().position(Option::is_none).unwrap_or(matched.len());
    if places.windows(2).any(|w| w[0] > w[1]) || matched[first_added..].iter().any(Option::is_some) {
        return None;
    }
    let mut out = Changes { changed: Vec::new(), added: Vec::new(), hidden: Vec::new() };
    for (t, m) in list.iter().zip(&matched) {
        match m {
            Some(i) if *t == base[*i] => {}
            Some(_) => out.changed.push(key(t)),
            None => out.added.push(key(t)),
        }
    }
    out.hidden = (0..base.len()).filter(|i| !used[*i]).map(|i| key(&base[i])).collect();
    Some(out)
}

/// The keys of the items of `list` changed against those of `base` it takes over (review P21: what
/// is changed against what is inherited is marked green, in 2D and 3D, for a value, a variant
/// and a family built on another): the changed ones of [`changes`]; none where the list is one
/// of its own. An item added is the list's own, not a change.
pub fn changed<T: PartialEq, K: PartialEq + Clone>(base: &[T], list: &[T], key: impl Fn(&T) -> K) -> Vec<K> {
    changes(base, list, key).map(|c| c.changed).unwrap_or_default()
}

#[cfg(test)]
mod tests;
