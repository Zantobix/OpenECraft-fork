//! What a part is mounted on, shown with its 3D model: the mounting rail of a device
//! of a distribution board, the flush box in the wall of a flush-mounted outlet or
//! switch, the wall of a surface-mounted one; and the origin of the model, the point
//! the part is placed by. The rail lies where the panel layout seats a device
//! (`RailMount`: its centre line at the device's centre, its top at the clip depth
//! behind the device's back).

use crate::{Mesh3d, Part};

/// The thing a part is mounted on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reference {
    /// Mounting rail TS35 (35 x 7.5 mm).
    Rail,
    /// Flush box (60 mm across, 45 mm deep) in the wall, one behind each position.
    FlushBox,
    /// The wall the part is screwed onto.
    Wall,
}

/// Colour of the mounting rail.
pub const RAIL: [u8; 3] = [168, 172, 178];
/// Colour of a wall.
pub const WALL: [u8; 3] = [150, 140, 128];
/// Colour of a flush box.
pub const FLUSH_BOX: [u8; 3] = [70, 110, 170];
/// Colours of the axes of the origin: x, y, z.
pub const AXES: [[u8; 3]; 3] = [[220, 60, 50], [60, 180, 80], [60, 110, 230]];

/// What part `p` is mounted on: a rail for a part of the mounting rail, a flush box for
/// one on the wall that is flush-mounted, else the wall for one on it; none for others.
pub fn reference(p: &Part) -> Option<Reference> {
    if p.mounting.starts_with("Mounting rail") {
        return Some(Reference::Rail);
    }
    if p.wall_mountable() {
        let text = format!("{} {}", p.description, p.mounting).to_lowercase();
        return Some(if text.contains("flush") { Reference::FlushBox } else { Reference::Wall });
    }
    None
}

/// The centres (x) of the positions of a frame `w` wide: 80 mm for the first, 71 mm for
/// each further one.
fn positions(w: f32) -> Vec<f32> {
    let n = (((w - 80.0) / 71.0).round().max(0.0) as usize) + 1;
    if n == 1 {
        return vec![w / 2.0];
    }
    let first = (w - 71.0 * (n - 1) as f32) / 2.0;
    (0..n).map(|i| first + 71.0 * i as f32).collect()
}

/// Model `mesh` of part `p` with `r` beside it, where the part is mounted on it, and the
/// axes of its origin (30 mm long).
pub fn with_reference(p: &Part, mesh: &Mesh3d, r: Reference) -> Mesh3d {
    with_reference_drawn(p, mesh, r, true, true)
}

/// How far the wall drawn round a model of `size` (its larger side, mm) reaches beyond it
/// and how thick it is (review R41.17: a wall of 60 mm round a first body of 10 mm filled
/// the view).
pub fn wall_around(size: f32) -> (f32, f32) {
    ((size * 0.75).clamp(2.0, 60.0), (size * 0.25).clamp(1.0, 20.0))
}

/// [`with_reference`] without the flush boxes (`flush_boxes` false: the model has its
/// own, review R34.15) and without the axes of the origin (`axes` false: the view draws
/// them over the model, R34.20).
pub fn with_reference_drawn(p: &Part, mesh: &Mesh3d, r: Reference, flush_boxes: bool, axes: bool) -> Mesh3d {
    let mut m = mesh.clone();
    let painted = m.colors.len() == m.triangles.len();
    if !painted {
        // A mesh without colours gets the one the views give an unpainted one.
        m.colors = vec![crate::UNPAINTED; m.triangles.len()];
    }
    let ([x0, y0, _], [x1, y1, _]) = mesh.bounds();
    let (w, h) = (x1 - x0, y1 - y0);
    match r {
        Reference::Rail => {
            let rail = p.effective_rail_mount();
            // Mesh y points up, the panel layout's down: an offset below the centre.
            let c = y0 + h / 2.0 - rail.center_offset;
            let top = rail.clip_on;
            let (xa, xb) = (x0 - 40.0, x1 + 40.0);
            // The flanges the device clips onto, the sides and the web on the plate.
            for s in [-1.0, 1.0] {
                m.add_painted_box([xa, c + s * 17.5 - if s > 0.0 { 4.0 } else { 0.0 }, top - 1.0], [xb, c + s * 17.5 + if s < 0.0 { 4.0 } else { 0.0 }, top], RAIL);
                let y = c + s * 13.5;
                m.add_painted_box([xa, y - 0.5, top - 7.5], [xb, y + 0.5, top], RAIL);
            }
            m.add_painted_box([xa, c - 13.5, top - 7.5], [xb, c + 13.5, top - 6.5], RAIL);
        }
        Reference::FlushBox | Reference::Wall => {
            // Review R41.17: around a small model a small piece of wall (60 mm round a
            // device of 80 mm, less round a smaller one), 20 mm thick at most.
            let (margin, t) = wall_around(w.max(h));
            let (xa, xb, ya, yb) = (x0 - margin, x1 + margin, y0 - margin, y1 + margin);
            if r == Reference::Wall {
                m.add_painted_box([xa, ya, -t], [xb, yb, 0.0], WALL);
            } else {
                // The wall round the opening of the boxes, the boxes behind it.
                let cy = y0 + h / 2.0;
                let xs = positions(w);
                let (ha, hb) = (x0 + xs[0] - 31.0, x0 + xs[xs.len() - 1] + 31.0);
                m.add_painted_box([xa, ya, -t], [ha, yb, 0.0], WALL);
                m.add_painted_box([hb, ya, -t], [xb, yb, 0.0], WALL);
                m.add_painted_box([ha, ya, -t], [hb, cy - 31.0, 0.0], WALL);
                m.add_painted_box([ha, cy + 31.0, -t], [hb, yb, 0.0], WALL);
                for x in xs.into_iter().filter(|_| flush_boxes) {
                    m.add_cylinder([x0 + x, cy, -45.0], 2, 30.0, 45.0, 24, FLUSH_BOX);
                }
            }
        }
    }
    for (k, c) in AXES.iter().enumerate().filter(|_| axes) {
        let mut to = [0.75f32; 3];
        to[k] = 30.0;
        m.add_painted_box([-0.75, -0.75, -0.75], to, *c);
    }
    m
}

#[cfg(test)]
mod tests;
