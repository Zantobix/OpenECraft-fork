//! Repeating an element with the number of pieces of its device (building block B6 of the
//! unification of the family editor): one kind and one computation of "which copies where"
//! for bodies, drawing elements, connections and groups. In 2D two axes of the step are used.

use crate::bodies::Values;

/// How an element follows the number of pieces (B6.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// There once.
    #[default]
    Once,
    /// Once per piece, each copy moved by the step.
    PerPiece,
    /// There once, longer by the step for each further piece (a frame round all pieces).
    Grows,
    /// There once, moved on by the step for each piece (beside the pieces).
    After,
}

impl Mode {
    /// Its key in the files and rules (`once`, `per_piece`, `grows`, `after`).
    pub fn key(self) -> &'static str {
        match self {
            Mode::Once => "once",
            Mode::PerPiece => "per_piece",
            Mode::Grows => "grows",
            Mode::After => "after",
        }
    }

    pub fn from_key(key: &str) -> Mode {
        match key.trim() {
            "per_piece" | "piece" => Mode::PerPiece,
            "grows" => Mode::Grows,
            "after" => Mode::After,
            _ => Mode::Once,
        }
    }
}

/// The most copies an element is repeated to (and the furthest it moves or grows, in steps).
pub const MAX_PIECES: f32 = 256.0;

/// One copy of an element: moved by `offset`, longer by `grow` (along the axes the element
/// grows, with the sign of the step), the `n`th piece (from 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub offset: [f32; 3],
    pub grow: [f32; 3],
    pub n: usize,
}

/// The copies of an element with mode `mode` repeated `how_often` times (an expression of the
/// values; empty: the number `count` for "per piece", one less for the others) by `step`.
pub fn instances(mode: Mode, how_often: &str, values: &Values, step: [f32; 3]) -> Vec<Instance> {
    let times = || {
        let n = if how_often.trim().is_empty() {
            let count = values.get("count").copied().unwrap_or(1.0).max(1.0);
            if mode == Mode::PerPiece { count } else { count - 1.0 }
        } else {
            crate::bodies::number(how_often, values)
        };
        // A number typed too large (or a division by zero) makes no more than the most pieces.
        if n.is_finite() { n.clamp(-MAX_PIECES, MAX_PIECES) } else { 0.0 }
    };
    let at = |k: f32| -> [f32; 3] { std::array::from_fn(|i| step[i] * k) };
    match mode {
        Mode::Once => vec![Instance { offset: [0.0; 3], grow: [0.0; 3], n: 1 }],
        Mode::PerPiece => (0..times().max(0.0).round() as usize).map(|k| Instance { offset: at(k as f32), grow: [0.0; 3], n: k + 1 }).collect(),
        Mode::Grows => vec![Instance { offset: [0.0; 3], grow: at(times().max(0.0)), n: 1 }],
        Mode::After => vec![Instance { offset: at(times()), grow: [0.0; 3], n: 1 }],
    }
}

/// The step along x, y, z of an element repeated by the number (B6.3, the same for bodies
/// and connections): `step`, where `steps` has a part a number of the values instead (review
/// R55.5: `piece` the size of one piece of the device along that axis, `piece`; `size`: the
/// size of the element itself as `width`, `height` and `depth`, where it has one).
pub fn named_step(step: [f32; 3], steps: &[String; 3], values: &Values, piece: [f32; 3], size: Option<[f32; 3]>) -> [f32; 3] {
    if no_steps(steps) {
        return step;
    }
    let mut own = values.clone();
    if let Some(size) = size {
        for (k, name) in ["width", "height", "depth"].into_iter().enumerate() {
            own.insert(name.into(), size[k]);
        }
    }
    std::array::from_fn(|i| {
        if steps[i].trim().is_empty() {
            step[i]
        } else {
            own.insert(crate::bodies::PIECE.into(), piece[i]);
            crate::bodies::number(&steps[i], &own)
        }
    })
}

/// Whether no part of a step is a name (all numbers of `step`).
pub fn no_steps(s: &[String; 3]) -> bool {
    s.iter().all(|x| x.trim().is_empty())
}

/// The step `step` with its names `steps` as the values write it (`piece; 0; 0`).
pub fn step_text(step: [f32; 3], steps: &[String; 3]) -> String {
    (0..3).map(|k| if steps[k].trim().is_empty() { step[k].to_string() } else { steps[k].trim().to_string() }).collect::<Vec<_>>().join("; ")
}

/// The step written `value` (each part a number or a name, `;` between) put into `step` and
/// `steps` (an empty part is 0).
pub fn put_step(value: &str, step: &mut [f32; 3], steps: &mut [String; 3]) {
    let parts: Vec<&str> = value.split(';').map(str::trim).collect();
    for k in 0..3 {
        let p = parts.get(k).copied().unwrap_or("");
        match p.replace(',', ".").parse::<f32>() {
            Ok(n) => {
                step[k] = n;
                steps[k].clear();
            }
            Err(_) if p.is_empty() => {
                step[k] = 0.0;
                steps[k].clear();
            }
            Err(_) => steps[k] = p.to_string(),
        }
    }
}


/// The step after further piece `piece` (2 for the second) was dragged by `by` from the step
/// `start` (A-R54.V.4, rollback check of test version 4 (8)): piece n lies n − 1 steps from the
/// first, so the step changes by `by` / (n − 1), each part rounded to `grid` (none: as it is).
/// The first piece is the element itself: its step stays. 2D and 3D take the step from here.
pub fn dragged_step(start: [f32; 3], by: [f32; 3], piece: usize, grid: Option<f32>) -> [f32; 3] {
    if piece < 2 {
        return start;
    }
    let steps = (piece - 1) as f32;
    std::array::from_fn(|k| {
        let s = start[k] + by[k] / steps;
        match grid.filter(|g| *g > 0.0) {
            Some(g) => (s / g).round() * g,
            None => s,
        }
    })
}

#[cfg(test)]
mod tests;
