//! The tags of the symbols of a plan placed all together (R12.6): every tag has places
//! beside its symbol, each with an energy of its own – how far down the list of places
//! it is and what it covers: a wall, a room other than the one of its symbol, a symbol,
//! the name of a room –, and two tags covering each other add to the energy of both. The
//! places of least energy for all of them are found by moving, again and again, the tag
//! whose move lowers the energy most, until no move does.

/// A rectangle on the page or the screen: its corners (low, high).
pub type Rect2 = ([f32; 2], [f32; 2]);

/// The energy of a tag on a wall.
pub const WALL: f32 = 100.0;
/// … in a room other than the one of its symbol (it does not wander into an empty one).
pub const ROOM: f32 = 80.0;
/// … covering a tag.
pub const CLASH: f32 = 50.0;
/// … covering a symbol other than its own.
pub const SYMBOL: f32 = 40.0;
/// … covering the name of a room.
pub const NAME: f32 = 30.0;
/// … of each step down its list of places (the first is the best beside the symbol).
pub const STEP: f32 = 1.0;

/// A place of a tag: its rectangle and its energy without the other tags.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub rect: Rect2,
    pub energy: f32,
}

/// Rectangles `a` and `b` overlap.
pub fn overlap(a: Rect2, b: Rect2) -> bool {
    a.0[0] < b.1[0] && b.0[0] < a.1[0] && a.0[1] < b.1[1] && b.0[1] < a.1[1]
}

/// The energy of two tags at `a` and `b`: [`CLASH`] when they overlap, more the more
/// they do.
fn clash(a: Rect2, b: Rect2) -> f32 {
    if !overlap(a, b) {
        return 0.0;
    }
    let w = a.1[0].min(b.1[0]) - a.0[0].max(b.0[0]);
    let h = a.1[1].min(b.1[1]) - a.0[1].max(b.0[1]);
    let area = |r: Rect2| ((r.1[0] - r.0[0]) * (r.1[1] - r.0[1])).max(1e-6);
    CLASH * (0.5 + 0.5 * (w * h / area(a).min(area(b))).min(1.0))
}

/// The place of each tag (index into its spots; 0 for a tag without spots) with the
/// least energy of all tags together: from the best place of each alone, the one move of
/// a tag to another place that lowers the energy most, again and again.
pub fn solve(spots: &[Vec<Spot>]) -> Vec<usize> {
    let n = spots.len();
    let best_alone = |s: &[Spot]| (0..s.len()).min_by(|&a, &b| s[a].energy.total_cmp(&s[b].energy).then(a.cmp(&b))).unwrap_or(0);
    let mut pick: Vec<usize> = spots.iter().map(|s| best_alone(s)).collect();
    // Only tags whose places can meet clash: their neighbours.
    let reach = |s: &[Spot]| s.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |b, x| ([b.0[0].min(x.rect.0[0]), b.0[1].min(x.rect.0[1])], [b.1[0].max(x.rect.1[0]), b.1[1].max(x.rect.1[1])]));
    let areas: Vec<Rect2> = spots.iter().map(|s| reach(s)).collect();
    let near: Vec<Vec<usize>> = (0..n).map(|i| (0..n).filter(|&j| j != i && !spots[i].is_empty() && !spots[j].is_empty() && overlap(areas[i], areas[j])).collect()).collect();
    let cost = |pick: &[usize], i: usize, k: usize| spots[i][k].energy + near[i].iter().map(|&j| clash(spots[i][k].rect, spots[j][pick[j]].rect)).sum::<f32>();
    for _ in 0..20 * n.max(1) {
        let mut best: Option<(usize, usize, f32)> = None;
        for i in (0..n).filter(|&i| spots[i].len() > 1) {
            let now = cost(&pick, i, pick[i]);
            for k in (0..spots[i].len()).filter(|&k| k != pick[i]) {
                let gain = now - cost(&pick, i, k);
                if gain > 1e-3 && best.is_none_or(|b| gain > b.2 + 1e-6) {
                    best = Some((i, k, gain));
                }
            }
        }
        let Some((i, k, _)) = best else { break };
        pick[i] = k;
    }
    pick
}

/// The energy of a tag at `rect` from what is drawn already: the walls (`walls`), the
/// symbols but its own (`symbols`, `own`), the names of rooms (`names`), and `rank`
/// steps down its list of places.
pub fn energy(rect: Rect2, rank: usize, walls: &[Rect2], symbols: &[Rect2], own: usize, names: &[Rect2]) -> f32 {
    let count = |list: &[Rect2]| list.iter().filter(|r| overlap(**r, rect)).count() as f32;
    let symbols = symbols.iter().enumerate().filter(|&(k, r)| k != own && overlap(*r, rect)).count() as f32;
    STEP * rank as f32 + WALL * count(walls) + SYMBOL * symbols + NAME * count(names)
}

#[cfg(test)]
mod tests;
