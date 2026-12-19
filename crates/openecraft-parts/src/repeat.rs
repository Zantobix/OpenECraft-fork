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

#[cfg(test)]
mod tests;
