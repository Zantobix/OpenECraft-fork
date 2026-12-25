//! The 3D model of one part drawn by the graphics card, as the 3D view of the building
//! is ([`super::gpu3d`]): a depth buffer instead of the painting order, so that no face
//! shows through another, and faces lit by their direction. Dragged it turns, the wheel
//! zooms. Without OpenGL 3 / WebGL 2 the model is painted on the processor
//! (`openecraft_ui::part_editor::mesh_preview`).

use super::gpu3d::{Camera, Frame, Gpu};
use crate::gestures::MouseAction;
use super::scene3d::{Scene3d, SceneFace, SceneLine, SceneSide, SceneWire, EQUIPMENT};
use egui::{Color32, Sense};
use openecraft_core::parts::vec3::{self, cross, dot, norm, sub, Orbit};
use openecraft_ui::view_cube::{Action, ViewCube};
use openecraft_core::parts::{Mesh3d, UNPAINTED};
use std::sync::Arc;

/// The view a model is first seen from (turned and from a little above).
const VIEW: (f32, f32) = (0.6, 0.35);

/// The faces of `mesh` lit from the front above, in a scene of its own.
fn scene_of(mesh: &Mesh3d, id: u64) -> Scene3d {
    scene_seen_through(mesh, id, &[])
}

/// [`scene_of`] with the faces of colour `glass` seen through (review R35.13: the wall in
/// front of the flush box chosen).
fn scene_seen_through(mesh: &Mesh3d, id: u64, glass: &[[u8; 3]]) -> Scene3d {
    let light = norm([0.35, 0.75, 0.55]);
    let mut s = Scene3d {
        id,
        ..Default::default()
    };
    let (lo, hi) = mesh.bounds();
    s.bounds = (lo, hi);
    if !glass.is_empty() {
        s.sides.push(SceneSide { normal: [0.0, 0.0, 1.0], at: [0.0; 3], inside: EQUIPMENT, hideable: false, decal: false, glass: true });
    }
    for (k, t) in mesh.triangles.iter().enumerate() {
        let v = t.map(|i| mesh.vertices[i as usize]);
        let normal = norm(cross(sub(v[1], v[0]), sub(v[2], v[0])));
        let [r, g, b] = mesh.colors.get(k).copied().unwrap_or(UNPAINTED);
        let side = glass.contains(&[r, g, b]).then_some(0);
        // Bright where it faces the light, never black (a part is seen in a lit room).
        let shade = 0.45 + 0.55 * dot(normal, light).abs();
        let lit = |c: u8| (c as f32 * shade).clamp(0.0, 255.0) as u8;
        // Both sides: imported models do not always turn their triangles outwards, and
        // the graphics card leaves out a face seen from behind.
        for normal in [normal, normal.map(|c| -c)] {
            s.faces.push(SceneFace {
                pts: [v[0], v[1], v[2], v[2]],
                n: 3,
                normal,
                color: Color32::from_rgb(lit(r), lit(g), lit(b)),
                layer: EQUIPMENT,
                side,
                obj: None,
                item: None,
                outline: false,
                decal: false,
                pv: None,
            });
        }
    }
    // The edges lightly marked (review R48.8): faces of the same colour at another height
    // are told apart.
    // Review R57.2: the edges of what is drawn pale (further pieces, not of the layer edited)
    // lighter, as its lines in 2D.
    for ((a, b), colours) in coloured_edges(mesh) {
        let color = edge_colour(&colours);
        s.wires.push(SceneWire { line: SceneLine { a, b, color, stripe: None, least: 1.0, diameter: 0.0, tube: false }, inside: None });
    }
    s
}

/// The colour of the edges of a model: a light grey line.
const EDGE: Color32 = Color32::from_rgb(openecraft_ui::style::mark::EDGE[0], openecraft_ui::style::mark::EDGE[1], openecraft_ui::style::mark::EDGE[2]);

/// The colour of an edge between faces of `colours`: the contour of a pale mark where all of
/// them are of one, else [`EDGE`].
pub fn edge_colour(colours: &[[u8; 3]]) -> Color32 {
    use openecraft_ui::style::mark;
    match colours.first() {
        Some(c) if mark::pale_fills().contains(c) && colours.iter().all(|x| x == c) => openecraft_ui::style::rgb(mark::contour(*c)),
        _ => EDGE,
    }
}

/// The colour of a line of the grid: between the background and the edges, the major lines
/// and the axes stronger.
pub fn grid_colour(kind: openecraft_parts::step::Line, dark: bool) -> Color32 {
    use openecraft_parts::step::Line;
    let k = match kind {
        Line::Minor => 0.25,
        Line::Major => 0.5,
        Line::Axis => 0.8,
    };
    let (a, b) = (background(dark), EDGE);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// Models with more triangles show no edges (imported ones, drawn smooth).
const MOST_EDGED: usize = 20_000;

/// The edges of `mesh` where its faces meet at an angle (over about 25 degrees) or that
/// border on one face only; the edges inside a flat or gently curved surface are left out.
pub fn feature_edges(mesh: &Mesh3d) -> Vec<([f32; 3], [f32; 3])> {
    coloured_edges(mesh).into_iter().map(|(e, _)| e).collect()
}

/// An edge (its two ends) with the colours of the faces it borders on.
pub type ColouredEdge = (([f32; 3], [f32; 3]), Vec<[u8; 3]>);

/// [`feature_edges`] with the colours of the faces each borders on.
pub fn coloured_edges(mesh: &Mesh3d) -> Vec<ColouredEdge> {
    if mesh.triangles.len() > MOST_EDGED {
        return Vec::new();
    }
    let key = |p: [f32; 3]| p.map(|c| (c * 100.0).round() as i64);
    type Edge = ([f32; 3], [f32; 3]);
    type Faces = std::collections::HashMap<([i64; 3], [i64; 3]), (Edge, Vec<[f32; 3]>)>;
    let mut faces = Faces::new();
    // The colour of the faces each edge borders on (review R56.7: where faces of two colours
    // meet, a pale further piece beside its body, the line between them is an edge).
    type Colours = std::collections::HashMap<([i64; 3], [i64; 3]), Vec<[u8; 3]>>;
    let mut colours = Colours::new();
    for (ti, t) in mesh.triangles.iter().enumerate() {
        let colour = mesh.colors.get(ti).copied().unwrap_or(UNPAINTED);
        let v = t.map(|i| mesh.vertices[i as usize]);
        let normal = norm(cross(sub(v[1], v[0]), sub(v[2], v[0])));
        if normal.iter().any(|c| c.is_nan()) {
            continue;
        }
        for (a, b) in [(v[0], v[1]), (v[1], v[2]), (v[2], v[0])] {
            let (ka, kb) = (key(a), key(b));
            if ka == kb {
                continue;
            }
            let k = if ka < kb { (ka, kb) } else { (kb, ka) };
            faces.entry(k).or_insert(((a, b), Vec::new())).1.push(normal);
            colours.entry(k).or_default().push(colour);
        }
    }
    let (single, shared): (Vec<_>, Vec<_>) = faces.into_iter().partition(|(_, (_, ns))| ns.len() == 1);
    let two_coloured: std::collections::HashSet<([i64; 3], [i64; 3])> = colours.iter().filter(|(_, c)| c.windows(2).any(|w| w[0] != w[1])).map(|(k, _)| *k).collect();
    let colour_of = |k: &([i64; 3], [i64; 3])| colours.get(k).and_then(|c| c.first()).copied().unwrap_or(UNPAINTED);
    let single_colours: Vec<[u8; 3]> = single.iter().map(|(k, _)| colour_of(k)).collect();
    let single: Vec<(Edge, Vec<[f32; 3]>)> = single.into_iter().map(|(_, x)| x).collect();
    // Each edge with the normals of its faces (looked at again below, review R52.7).
    let mut out: Vec<(Edge, Vec<[f32; 3]>)> = shared.into_iter().filter(|(k, (_, ns))| two_coloured.contains(k) || ns.iter().any(|n| ns.iter().any(|m| dot(*n, *m).abs() < 0.9))).map(|(_, x)| x).collect();
    // Review R51.27: an edge of one face only is the border of the model, unless a face
    // beside it meets it along the same line (a cut leaves faces split at other points):
    // then it is an edge only where those faces meet at an angle.
    let dir_key = |(a, b): ([f32; 3], [f32; 3])| {
        let d = norm(sub(b, a));
        let flip = d.iter().find(|c| c.abs() > 1e-4).is_some_and(|c| *c < 0.0);
        d.map(|c| ((if flip { -c } else { c }) * 50.0).round() as i64)
    };
    let mut lines: std::collections::HashMap<[i64; 3], Vec<usize>> = std::collections::HashMap::new();
    for (k, (e, _)) in single.iter().enumerate() {
        lines.entry(dir_key(*e)).or_default().push(k);
    }
    let overlap = |(a, b): ([f32; 3], [f32; 3]), (c, d): ([f32; 3], [f32; 3])| {
        let ab = sub(b, a);
        let len = dot(ab, ab).sqrt();
        if len < 1e-6 {
            return false;
        }
        let u = ab.map(|x| x / len);
        let off = |p: [f32; 3]| {
            let ap = sub(p, a);
            let t = dot(ap, u);
            let q = sub(ap, u.map(|x| x * t));
            (t, dot(q, q).sqrt())
        };
        let ((t0, d0), (t1, d1)) = (off(c), off(d));
        d0 < 0.01 && d1 < 0.01 && t0.max(t1).min(len) - t0.min(t1).max(0.0) > 0.01
    };
    for (k, (e, ns)) in single.iter().enumerate() {
        let near: Vec<&[f32; 3]> = lines.get(&dir_key(*e)).into_iter().flatten().filter(|j| **j != k && single_colours[**j] == single_colours[k] && overlap(*e, single[**j].0)).map(|j| &single[*j].1[0]).collect();
        if near.is_empty() || near.iter().any(|m| dot(ns[0], **m).abs() < 0.9) {
            out.push((*e, ns.clone()));
        }
    }
    // Review R52.7: a cut leaves its flat faces in long thin triangles that meet at other
    // points than their neighbours (lines like the blades of an aperture). An edge with
    // faces of its own plane on both sides lies inside a face: it is no edge.
    // An edge running past a corner of other faces is split there, each piece on its own.
    let planes = flat_faces(mesh);
    let mut out: Vec<(Edge, Vec<[u8; 3]>)> = out
        .into_iter()
        .flat_map(|(e, ns)| {
            let (ka, kb) = (key(e.0), key(e.1));
            let k = if ka < kb { (ka, kb) } else { (kb, ka) };
            let cs = colours.get(&k).cloned().unwrap_or_default();
            if two_coloured.contains(&k) {
                return vec![(e, cs)];
            }
            let mine: Vec<_> = ns.iter().filter_map(|n| planes.get(&plane_key(*n, e.0))).collect();
            split_at_corners(&mine, e).into_iter().filter(|x| !inside_a_face(&mine, *x)).map(|x| (x, cs.clone())).collect::<Vec<_>>()
        })
        .collect();
    out.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// A flat face: its normal, its distance from zero, its triangles and where they lie (a
/// grid of cells, so that an edge looks only at the triangles near it).
struct Plane {
    n: [f32; 3],
    d: f32,
    tris: Vec<[[f32; 3]; 3]>,
    cell: f32,
    cells: std::collections::HashMap<[i64; 3], Vec<usize>>,
    /// Triangles over too many cells, looked at always.
    large: Vec<usize>,
}

/// The triangles of `mesh` by the plane they lie in (its normal turned one way, its
/// distance from the origin).
type Planes = std::collections::HashMap<([i64; 3], i64), Plane>;

fn turned_one_way(n: [f32; 3]) -> [f32; 3] {
    if n.iter().find(|x| x.abs() > 1e-3).is_some_and(|x| *x < 0.0) { n.map(|x| -x) } else { n }
}

/// The key of the plane with normal `n` through `p` in [`Planes`].
fn plane_key(n: [f32; 3], p: [f32; 3]) -> ([i64; 3], i64) {
    let n = turned_one_way(n);
    (n.map(|x| (x * 200.0).round() as i64), (dot(n, p) * 20.0).round() as i64)
}

/// The cells of the grid of size `cell` the box `(lo, hi)` grown a little touches, `None`
/// above `max` cells.
fn cells_of(lo: [f32; 3], hi: [f32; 3], cell: f32, max: usize) -> Option<Vec<[i64; 3]>> {
    let a = lo.map(|x| ((x - 0.06) / cell).floor() as i64);
    let b = hi.map(|x| ((x + 0.06) / cell).floor() as i64);
    let n: i64 = (0..3).map(|k| b[k] - a[k] + 1).product();
    if n > max as i64 {
        return None;
    }
    let mut out = Vec::new();
    for x in a[0]..=b[0] {
        for y in a[1]..=b[1] {
            for z in a[2]..=b[2] {
                out.push([x, y, z]);
            }
        }
    }
    Some(out)
}

fn bounds_of(pts: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    pts.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| (std::array::from_fn(|k| lo[k].min(p[k])), std::array::from_fn(|k| hi[k].max(p[k]))))
}

fn flat_faces(mesh: &Mesh3d) -> Planes {
    let mut planes = Planes::new();
    for t in &mesh.triangles {
        let v = t.map(|i| mesh.vertices[i as usize]);
        let c = cross(sub(v[1], v[0]), sub(v[2], v[0]));
        if dot(c, c).sqrt() < 1e-9 {
            continue;
        }
        let n = norm(c);
        let k = plane_key(n, v[0]);
        let n = turned_one_way(n);
        planes.entry(k).or_insert(Plane { n, d: dot(n, v[0]), tris: Vec::new(), cell: 1.0, cells: Default::default(), large: Vec::new() }).tris.push(v);
    }
    for p in planes.values_mut() {
        let all: Vec<[f32; 3]> = p.tris.iter().flatten().copied().collect();
        let (lo, hi) = bounds_of(&all);
        let size = (0..3).map(|k| hi[k] - lo[k]).fold(0.0f32, f32::max);
        p.cell = (size / (p.tris.len() as f32).sqrt().max(1.0)).max(0.5);
        for (i, t) in p.tris.iter().enumerate() {
            let (a, b) = bounds_of(t);
            match cells_of(a, b, p.cell, 64) {
                Some(cs) => cs.into_iter().for_each(|c| p.cells.entry(c).or_default().push(i)),
                None => p.large.push(i),
            }
        }
    }
    planes
}

impl Plane {
    /// The triangles near the box `(lo, hi)`.
    fn near(&self, lo: [f32; 3], hi: [f32; 3]) -> Vec<usize> {
        let Some(cs) = cells_of(lo, hi, self.cell, 256) else { return (0..self.tris.len()).collect() };
        let mut out: Vec<usize> = cs.iter().filter_map(|c| self.cells.get(c)).flatten().copied().chain(self.large.iter().copied()).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    fn holds(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        (dot(self.n, a) - self.d).abs() <= 0.01 && (dot(self.n, b) - self.d).abs() <= 0.01
    }
}

/// Edge `(a, b)` in pieces at the corners of the faces of its planes that lie on it.
fn split_at_corners(planes: &[&Plane], (a, b): ([f32; 3], [f32; 3])) -> Vec<([f32; 3], [f32; 3])> {
    let ab = sub(b, a);
    let len2 = dot(ab, ab);
    if len2 < 1e-8 {
        return vec![(a, b)];
    }
    let (lo, hi) = bounds_of(&[a, b]);
    let mut cuts: Vec<f32> = Vec::new();
    for pl in planes.iter().filter(|pl| pl.holds(a, b)) {
        for p in pl.near(lo, hi).into_iter().flat_map(|i| pl.tris[i]) {
            let t = dot(sub(p, a), ab) / len2;
            if t <= 1e-3 || t >= 1.0 - 1e-3 {
                continue;
            }
            let q: [f32; 3] = std::array::from_fn(|k| a[k] + ab[k] * t);
            let off = sub(p, q);
            if dot(off, off) < 1e-4 {
                cuts.push(t);
            }
        }
    }
    if cuts.is_empty() {
        return vec![(a, b)];
    }
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|x, y| (*x - *y).abs() < 1e-4);
    let at = |t: f32| -> [f32; 3] { std::array::from_fn(|k| a[k] + ab[k] * t) };
    let mut ts = vec![0.0];
    ts.extend(cuts);
    ts.push(1.0);
    ts.windows(2).map(|w| (at(w[0]), at(w[1]))).collect()
}

/// Whether edge `(a, b)` has faces of one plane on both sides.
fn inside_a_face(planes: &[&Plane], (a, b): ([f32; 3], [f32; 3])) -> bool {
    let ab = sub(b, a);
    let len = dot(ab, ab).sqrt();
    if len < 1e-4 {
        return false;
    }
    let m = a.map(|x| x * 0.5);
    let m: [f32; 3] = std::array::from_fn(|k| m[k] + b[k] * 0.5);
    let step = (len * 0.01).clamp(0.005, 0.05);
    let covered = |p: [f32; 3], pl: &Plane| {
        pl.near(p, p).into_iter().any(|i| {
            let t = pl.tris[i];
            let side = |x: [f32; 3], y: [f32; 3]| dot(cross(sub(y, x), sub(p, x)), pl.n);
            let s = [side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0])];
            s.iter().all(|x| *x >= -1e-4) || s.iter().all(|x| *x <= 1e-4)
        })
    };
    planes.iter().filter(|pl| pl.holds(a, b)).any(|pl| {
        let u = norm(cross(pl.n, ab)).map(|x| x * step);
        covered(std::array::from_fn(|k| m[k] + u[k]), pl) && covered(std::array::from_fn(|k| m[k] - u[k]), pl)
    })
}

/// A camera turned by `yaw` and `pitch` round the middle of `mesh`, at a distance that
/// shows all of it in a view of `size`, `zoom` times nearer.
fn camera(mesh: &Mesh3d, turn: (f32, f32, f32), size: egui::Vec2) -> Camera {
    camera_of(mesh.bounds(), turn, size)
}

/// [`camera`] for a model within `(lo, hi)`.
fn camera_of(bounds: ([f32; 3], [f32; 3]), turn: (f32, f32, f32), size: egui::Vec2) -> Camera {
    camera_moved(bounds, turn, [0.0; 3], size)
}

/// [`camera_of`] looking at a point moved by `pan` (mm) from the middle of the model
/// (review R38.16: the view moved with the middle mouse button, as in the editor).
fn camera_moved(bounds: ([f32; 3], [f32; 3]), turn: (f32, f32, f32), pan: [f32; 3], size: egui::Vec2) -> Camera {
    camera_seen(bounds, turn, pan, size, false)
}

/// [`camera_moved`], `parallel`: from far away with a long lens, so that the edges of the
/// model stay parallel (concept v2 5: the view orthographic).
fn camera_seen((lo, hi): ([f32; 3], [f32; 3]), (yaw, pitch, zoom): (f32, f32, f32), pan: [f32; 3], size: egui::Vec2, parallel: bool) -> Camera {
    let c = [
        (lo[0] + hi[0]) / 2.0 + pan[0],
        (lo[1] + hi[1]) / 2.0 + pan[1],
        (lo[2] + hi[2]) / 2.0 + pan[2],
    ];
    let radius = (0..3)
        .map(|i| (hi[i] - lo[i]).powi(2))
        .sum::<f32>()
        .sqrt()
        .max(1.0)
        / 2.0;
    let dist = view_distance((lo, hi), parallel);
    let (eye, right, up, fwd) = Orbit {
        yaw,
        pitch,
        dist,
        target: c,
    }
    .basis();
    Camera {
        eye,
        right,
        up,
        fwd,
        f: size.x.min(size.y) * 0.45 * dist / radius * zoom,
    }
}

/// The colour of a connection point in 3D as in the drawings (concept v2 6.1): red.
pub fn connection_colour(dark: bool) -> egui::Color32 {
    if dark { egui::Color32::from_rgb(255, 90, 90) } else { egui::Color32::from_rgb(200, 0, 0) }
}

/// The colour of a connection point of a further piece: the contour of the further pieces.
pub fn further_point_colour() -> egui::Color32 {
    use openecraft_ui::style::mark;
    openecraft_ui::style::rgb(mark::GREY_LINE)
}

/// The ring round a chosen connection point: the orange of a selection.
pub const CHOSEN_RING: egui::Color32 = { let [r, g, b] = openecraft_ui::style::mark::CHOSEN; egui::Color32::from_rgb(r, g, b) };

/// The view of `mesh` in `size`; `false` when the graphics card cannot draw it (the
/// caller paints it then).
pub fn mesh_view(ui: &mut egui::Ui, mesh: &Mesh3d, size: egui::Vec2) -> bool {
    mesh_view_picking(ui, mesh, size).drawn
}

/// A drag of a connection point itself: the ray through the pointer, the snap point near
/// it and whether the drag goes on ([`MeshView::point_dragged`]).
pub type PointDrag = (([f32; 3], [f32; 3]), Option<[f32; 3]>, bool);

/// A drag of the chosen body: where it began and the frame kept meanwhile.
type BodyGrab = (egui::Pos2, ([f32; 3], [f32; 3]));

/// What [`mesh_view_picking`] did.
#[derive(Clone, Debug, Default)]
pub struct MeshView {
    /// The graphics card drew it (else the caller paints it).
    pub drawn: bool,
    /// The ray through the point clicked (not dragged): eye and direction, in the
    /// coordinates of the mesh.
    pub clicked: Option<([f32; 3], [f32; 3])>,
    /// The point of [`Overlay::snaps`] clicked (the pointer near it, R34.1).
    pub snapped: Option<[f32; 3]>,
    /// An arrow of [`Overlay::gizmo`] dragged (R34.13): its axis and how far (mm) since the
    /// drag began, the drag still going on (`false`: let go in this frame).
    pub moved: Option<(usize, f32, bool)>,
    /// The point of [`Overlay::points`] clicked (review R41.2: a connection point chosen on
    /// the model); then [`MeshView::clicked`] is `None`.
    pub point: Option<usize>,
    /// The point [`Overlay::chosen_point`] dragged itself, not by an arrow (review R42.1:
    /// set freely as in 2D): the ray through the pointer (eye and direction, as
    /// [`MeshView::clicked`]), the point of [`Overlay::snaps`] the pointer is near, the
    /// drag still going on (`false`: let go in this frame).
    pub point_dragged: Option<PointDrag>,
    /// The body of [`Overlay::chosen_box`] dragged itself (concept v2 F8): how far (mm, in the
    /// plane of the screen) since the drag began, the drag still going on.
    pub body_dragged: Option<([f32; 3], bool)>,
    /// The further piece (2 for the second) of the body chosen [`MeshView::body_dragged`] began
    /// on (A-R54.V.4: dragging it changes the step); `None`: the body itself.
    pub piece: Option<usize>,
    /// How many mm one pixel of the screen is at the middle of the model (review R51.29:
    /// the closer the view, the finer the step; B14.1: the step of the grid, of a drag and
    /// of the arrow keys comes from it).
    pub mm_per_pixel: Option<f32>,
    /// The ray through the point right clicked (review R47.9: the menu of the body there)
    /// and the response of the view, to open the menu at.
    pub secondary: Option<([f32; 3], [f32; 3])>,
    pub response: Option<egui::Response>,
    /// The direction the view looks in (review R54.3: a new body on the face seen).
    pub looking: Option<[f32; 3]>,
    /// The directions to the right and up on the screen (B13.1: the arrow keys).
    pub screen: Option<([f32; 3], [f32; 3])>,
}

/// Where the ray from `eye` along `dir` enters the box `(lo, hi)`, as a distance along it.
pub fn ray_box(eye: [f32; 3], dir: [f32; 3], (lo, hi): ([f32; 3], [f32; 3])) -> Option<f32> {
    let (mut near, mut far) = (f32::MIN, f32::MAX);
    for k in 0..3 {
        if dir[k].abs() < 1e-9 {
            if eye[k] < lo[k] || eye[k] > hi[k] {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo[k] - eye[k]) / dir[k], (hi[k] - eye[k]) / dir[k]);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far && far >= 0.0).then_some(near.max(0.0))
}

/// What a view of a model of the symbol editor draws over it and offers (reviews R34.1,
/// R34.13, R34.20), in the coordinates of the mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlay {
    /// The zero point: its axes (red x, green y, blue z) with their names, hidden where the
    /// model lies in front of them (review R38.1; only while it is picked).
    pub axes: Option<[f32; 3]>,
    /// Points a click snaps to while the pointer is near one (a marker shows which).
    pub snaps: Vec<[f32; 3]>,
    /// The place of the body chosen: an arrow along each axis to drag it.
    pub gizmo: Option<[f32; 3]>,
    /// Where the view keeps how it is turned and zoomed: two views given the same one are
    /// turned together (review R35.9, the preview window coupled to the view); `None`: a
    /// place of its own.
    pub turn: Option<egui::Id>,
    /// The small cube with its buttons, over the model at the top right (the preview;
    /// review R38.7: the model fills the whole view, the cube may cover it).
    pub compact: bool,
    /// The faces of these colours are seen through (review R37.15: the wall and the
    /// mounting rail, always).
    pub see_through: Vec<[u8; 3]>,
    /// What the view is fitted to (review R38.7: the device, not the wall around it);
    /// `None`: the whole model.
    pub frame: Option<([f32; 3], [f32; 3])>,
    /// Named points drawn over the model (reviews R39.1, R39.20: the connections of a
    /// family), a ring with the name, seen through the model.
    pub points: Vec<([f32; 3], String)>,
    /// The point of [`Overlay::points`] chosen, drawn filled (review R41.2).
    pub chosen_point: Option<usize>,
    /// The points of [`Overlay::points`] of the further pieces of a connection repeated per
    /// piece, drawn pale as the further pieces of the bodies (decision A-R57, as in 2D).
    pub further_points: Vec<usize>,
    /// The view without perspective (concept v2 5).
    pub orthographic: bool,
    /// The box around the body chosen: a drag that begins on it moves the body, one beside
    /// it turns the view (concept v2 F8).
    pub chosen_box: Option<([f32; 3], [f32; 3])>,
    /// The boxes of the further pieces of the body chosen, piece 2 first (A-R54.V.4): a drag that
    /// begins on one changes the step of the body ([`MeshView::piece`]).
    pub piece_boxes: Vec<([f32; 3], [f32; 3])>,
    /// Boxes drawn with dashed edges over the model (review R47.12: the bodies that cut
    /// away, seen through), in the coordinates of the mesh.
    pub dashed: Vec<([f32; 3], [f32; 3])>,
    /// The grid of the step (B14.2, review R53.10): through this point, on the plane that
    /// faces the screen most, its step chosen or that of the zoom (`openecraft_parts::step`,
    /// the source of the 2D drawing area too).
    pub grid: Option<Grid>,
    /// Boxes drawn with edges in the colour of what is chosen (B13.8: further bodies chosen).
    pub outlined: Vec<([f32; 3], [f32; 3])>,
    /// A box to bring into view (B11.2, R53.8: chosen in the structure, as in 2D): the view
    /// moves to it when it is not seen whole.
    pub reveal: Option<([f32; 3], [f32; 3])>,
}

/// Where the view moves to bring the box `b` into view (B11.2), the same rule as the 2D
/// drawing area's: as it is when the box is seen whole within the view less a margin, else
/// with the middle of the box in the middle (`bounds`: what the camera is turned about).
fn pan_to(cam: &Camera, size: egui::Vec2, bounds: ([f32; 3], [f32; 3]), pan: [f32; 3], b: ([f32; 3], [f32; 3])) -> [f32; 3] {
    let seen = egui::Rect::from_center_size(egui::Pos2::ZERO, size).shrink(16.0);
    let inside = box_edges(b).iter().all(|(p, _)| cam.project(egui::Pos2::ZERO, *p).is_some_and(|(q, _)| seen.contains(q)));
    if inside {
        return pan;
    }
    std::array::from_fn(|k| (b.0[k] + b.1[k]) / 2.0 - (bounds.0[k] + bounds.1[k]) / 2.0)
}

/// The grid of a 3D view: the point it goes through and the step chosen instead of the one
/// of the zoom.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grid {
    pub origin: [f32; 3],
    pub fixed: Option<f32>,
}

/// The lines of the grid of `step` through `origin` on the plane across axis `across`,
/// over `(lo, hi)` and a margin around it, each with what it is; never more than some
/// hundred (only the major ones then).
pub fn grid_lines((lo, hi): ([f32; 3], [f32; 3]), origin: [f32; 3], across: usize, step: f32) -> Vec<([f32; 3], [f32; 3], openecraft_parts::step::Line)> {
    use openecraft_parts::step::{lines, Line, MAJOR};
    let (u, v) = ((across + 1) % 3, (across + 2) % 3);
    let margin = |k: usize| ((hi[k] - lo[k]).abs() * 0.25).max(step * 5.0);
    let span = |k: usize| (lo[k].min(origin[k]) - margin(k), hi[k].max(origin[k]) + margin(k));
    let (su, sv) = (span(u), span(v));
    // A finer step than the screen can show draws its major lines only, coarser still each
    // tenth of those.
    let length = (su.1 - su.0) + (sv.1 - sv.0);
    let mut every = step.max(1e-6);
    while length / every > 400.0 {
        every *= MAJOR as f32;
    }
    let major_only = every > step;
    let mut out = Vec::new();
    for (along, other, (a, b), (c, d)) in [(u, v, su, sv), (v, u, sv, su)] {
        for (t, kind) in lines(c - origin[other], d - origin[other], every) {
            let kind = if major_only && kind == Line::Minor { Line::Major } else { kind };
            let mut p = origin;
            p[other] = origin[other] + t;
            let (mut from, mut to) = (p, p);
            from[along] = a;
            to[along] = b;
            out.push((from, to, kind));
        }
    }
    out
}

/// The plane of the grid of a 3D view looking along `fwd` at a model of `bounds`: across the
/// axis looked along, through `origin` (its lines through the zero point), moved back behind
/// the model where the model reaches further back (review R56.1: the grid lay over the faces of
/// a model in front of its zero point, as a backdrop it covers nothing). Gives the axis and the
/// point.
pub fn grid_plane((lo, hi): ([f32; 3], [f32; 3]), origin: [f32; 3], fwd: [f32; 3]) -> (usize, [f32; 3]) {
    let across = facing_axis(fwd);
    let mut at = origin;
    at[across] = if fwd[across] > 0.0 { hi[across].max(origin[across]) } else { lo[across].min(origin[across]) };
    (across, at)
}

/// The axis the view looks along most (`fwd`: its direction).
pub fn facing_axis(fwd: [f32; 3]) -> usize {
    (0..3).max_by(|a, b| fwd[*a].abs().total_cmp(&fwd[*b].abs())).unwrap_or(2)
}

/// The twelve edges of the box `(lo, hi)`.
pub fn box_edges((lo, hi): ([f32; 3], [f32; 3])) -> Vec<([f32; 3], [f32; 3])> {
    let corner = |k: usize| -> [f32; 3] { std::array::from_fn(|a| if k >> a & 1 == 1 { hi[a] } else { lo[a] }) };
    let mut out = Vec::new();
    for k in 0..8usize {
        for a in 0..3 {
            if k >> a & 1 == 0 {
                out.push((corner(k), corner(k | 1 << a)));
            }
        }
    }
    out
}

/// Where the model is drawn in the view `rect` and where the view cube `cube` sits: the
/// model fills the view, the cube over it at the top right (review R38.7: also the small
/// one of the preview, whose strip of its own cut the model off).
pub fn cube_place(rect: egui::Rect, cube: egui::Vec2) -> (egui::Rect, egui::Pos2) {
    (rect, rect.right_top() + egui::vec2(-cube.x / 2.0 - 4.0, cube.y / 2.0 + 4.0))
}

/// The axes of the zero point `o` as thin bars `len` mm long (red x, green y, blue z),
/// added to `mesh`: drawn by the graphics card with the model, they are hidden where it
/// lies in front of them (review R38.1).
pub fn with_axes(mesh: &Mesh3d, o: [f32; 3], len: f32) -> Mesh3d {
    let mut out = mesh.clone();
    if out.colors.len() < out.triangles.len() {
        out.colors.resize(out.triangles.len(), UNPAINTED);
    }
    let t = (len * 0.025).max(0.2);
    for (k, c) in AXES.iter().enumerate() {
        let mut lo = o.map(|v| v - t);
        let mut hi = o.map(|v| v + t);
        lo[k] = o[k];
        hi[k] = o[k] + len;
        out.add_painted_box(lo, hi, [c.r(), c.g(), c.b()]);
    }
    out
}

/// How long the axes of the zero point are for a model within `(lo, hi)` (mm).
pub fn axes_length((lo, hi): ([f32; 3], [f32; 3])) -> f32 {
    let span = (0..3).map(|k| hi[k] - lo[k]).fold(0.0f32, f32::max);
    (span * 0.35).max(5.0)
}

/// How long (mm) the axes of the zero point are at depth `z` of a camera of focal length `f`
/// to be some 36 points long on the screen, rounded to steps of a quarter more.
pub fn axes_on_screen(z: f32, f: f32) -> f32 {
    let mm = (36.0 * z / f.max(1e-3)).max(1e-3);
    1.25f32.powf((mm.ln() / 1.25f32.ln()).round())
}

/// Whether a face of `mesh` lies between the eye `eye` and the point `q` (the name of an
/// axis is not written where the model hides the axis, R38.1).
pub fn hidden(mesh: &Mesh3d, eye: [f32; 3], q: [f32; 3]) -> bool {
    let dir = sub(q, eye);
    mesh.triangles.iter().any(|t| {
        let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
        let (e1, e2) = (sub(b, a), sub(c, a));
        let p = cross(dir, e2);
        let det = dot(e1, p);
        if det.abs() < 1e-9 {
            return false;
        }
        let s = sub(eye, a);
        let u = dot(s, p) / det;
        let qv = cross(s, e1);
        let v = dot(dir, qv) / det;
        let d = dot(e2, qv) / det;
        u >= 0.0 && v >= 0.0 && u + v <= 1.0 && d > 1e-4 && d < 0.98
    })
}

/// The camera after the zoom `factor` at `at` points from the middle of the view: what lies
/// there at the depth of the middle of the model stays under the pointer, as in the
/// editor's 3D view; gives the new zoom and pan.
fn zoomed_at(cam: &Camera, (zoom, pan): (f32, [f32; 3]), factor: f32, at: egui::Vec2, dist: f32) -> (f32, [f32; 3]) {
    let new = (zoom * factor).clamp(0.3, 40.0);
    let (f0, f1) = (cam.f, cam.f * new / zoom);
    let k = dist * (1.0 / f0 - 1.0 / f1);
    let shift: [f32; 3] = std::array::from_fn(|i| (cam.right[i] * at.x - cam.up[i] * at.y) * k);
    (new, std::array::from_fn(|i| pan[i] + shift[i]))
}

/// How near (points) the pointer has to come to a point to snap to it.
pub const SNAP_RADIUS: f32 = 14.0;

/// The point of `pts` (on the screen) nearest to `at` within `radius`.
pub fn nearest(pts: &[Option<egui::Pos2>], at: egui::Pos2, radius: f32) -> Option<usize> {
    pts.iter()
        .enumerate()
        .filter_map(|(i, p)| p.map(|p| (i, p.distance(at))))
        .filter(|(_, d)| *d <= radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// How far a point moves along an axis (mm) when the pointer is dragged by `drag` along
/// the arrow of that axis, which goes `arrow` points on the screen for `len` mm.
pub fn along(drag: egui::Vec2, arrow: egui::Vec2, len: f32) -> f32 {
    let l = arrow.length();
    if l < 1.0 {
        return 0.0;
    }
    drag.dot(arrow / l) * len / l
}

/// Whether the pointer `at` is on the ring of a named point drawn at `s` (review R42.1: the
/// point is dragged there; further out its arrows are).
pub fn on_ring(s: egui::Pos2, at: egui::Pos2) -> bool {
    s.distance(at) <= 7.0
}

/// The distance of `p` from the segment `a`–`b`.
fn to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// The colours of the axes x, y, z.
const AXES: [Color32; 3] = [Color32::from_rgb(230, 70, 60), Color32::from_rgb(70, 190, 90), Color32::from_rgb(70, 120, 240)];

/// The pitch of a view straight from above or below: a quarter turn, but for a hair that
/// keeps the side of the view defined (review R46.2: from above no side face is seen in
/// the orthographic view).
const PITCH: f32 = std::f32::consts::FRAC_PI_2 - 1e-4;

/// The zoom kept for a view to be fitted anew (Home, Fit, a double click, the first look):
/// the zoom that fills the view with the model is worked out where it is drawn.
pub const FIT: f32 = 0.0;

/// The zoom at which the box `bounds`, turned by `yaw` and `pitch`, fills a view of
/// `size` but for a narrow margin (review R46.7: the sphere round the box left a wide one).
pub fn fill_zoom(bounds: ([f32; 3], [f32; 3]), (yaw, pitch): (f32, f32), size: egui::Vec2, parallel: bool) -> f32 {
    let cam = camera_seen(bounds, (yaw, pitch, 1.0), [0.0; 3], size, parallel);
    let (lo, hi) = bounds;
    let mut f = f32::MAX;
    for corner in 0..8 {
        let q: [f32; 3] = std::array::from_fn(|k| if corner >> k & 1 == 0 { lo[k] } else { hi[k] });
        let v: [f32; 3] = std::array::from_fn(|k| q[k] - cam.eye[k]);
        let dot = |a: [f32; 3]| v[0] * a[0] + v[1] * a[1] + v[2] * a[2];
        let (x, y, z) = (dot(cam.right).abs(), dot(cam.up).abs(), dot(cam.fwd).max(super::gpu3d::NEAR));
        if x > 1e-3 {
            f = f.min(0.46 * size.x * z / x);
        }
        if y > 1e-3 {
            f = f.min(0.46 * size.y * z / y);
        }
    }
    if f == f32::MAX {
        return 1.0;
    }
    (f / cam.f).clamp(0.3, 40.0)
}

/// The view of `mesh` in `size` with a view cube at its top right corner (review R33.12:
/// a click on a face, edge or corner looks from there), turned by dragging, zoomed by the
/// wheel; a click on the model gives the ray through that point, to pick what is there
/// (R33.8).
pub fn mesh_view_picking(ui: &mut egui::Ui, mesh: &Mesh3d, size: egui::Vec2) -> MeshView {
    mesh_view_editing(ui, mesh, size, &Overlay::default())
}

/// An arrow being dragged: its axis, where the drag began and the model's bounds then.
type Grab = (usize, egui::Pos2, ([f32; 3], [f32; 3]));

/// [`mesh_view_picking`] with `overlay` drawn over the model: the axes of the zero point
/// hidden where the model is in front of them (R38.1), a marker on the point of
/// `overlay.snaps` the pointer is near (R34.1) and the arrows of the body chosen, dragged
/// along their axis (R34.13).
#[allow(clippy::too_many_lines)]
pub fn mesh_view_editing(ui: &mut egui::Ui, mesh: &Mesh3d, size: egui::Vec2, overlay: &Overlay) -> MeshView {
    let gpu: Gpu = ui
        .data(|d| d.get_temp(egui::Id::unique("mesh_view_gpu")))
        .unwrap_or_default();
    if gpu.failed() {
        return MeshView::default();
    }
    ui.data_mut(|d| d.insert_temp(egui::Id::unique("mesh_view_gpu"), gpu.clone()));
    let (resp, painter) = ui.allocate_painter(size, Sense::click_and_drag());
    let cube = if overlay.compact { ViewCube::small() } else { ViewCube::full() };
    let (view, centre) = cube_place(resp.rect, cube.size());
    let size = view.size();
    // How it is turned is kept under `turn` (shared by views turned together); all else of
    // the view under its own id (review R37.2: the preview turned with the 3D view had its
    // cube, its arrows and its model under the same id as the view).
    let id = resp.id.with("view");
    let turn = overlay.turn.unwrap_or(id);
    let (mut yaw, mut pitch, mut zoom): (f32, f32, f32) =
        ui.data(|d| d.get_temp(turn)).unwrap_or((VIEW.0, VIEW.1, FIT));
    // An arrow being dragged: its axis, where the drag began and the model's bounds then
    // (the view stays put while the body moves).
    let grab_id = id.with("gizmo");
    let mut grab: Option<Grab> = ui.data(|d| d.get_temp(grab_id));
    let fitted = overlay.frame.unwrap_or_else(|| mesh.bounds());
    let bounds = grab.map_or(fitted, |(_, _, b)| b);
    // The first look, Home or Fit: the model fills the view (review R46.7).
    if zoom <= FIT {
        zoom = fill_zoom(bounds, (yaw, pitch), size, overlay.orthographic);
    }
    // Moved by the middle mouse button (R38.16): kept with the turn, so that views turned
    // together show the same part of the model (review R46.9).
    let pan_id = turn.with("pan");
    let mut pan: [f32; 3] = ui.data(|d| d.get_temp(pan_id)).unwrap_or([0.0; 3]);
    let parallel = overlay.orthographic;
    let centre_of = view.center();
    let cam0 = camera_seen(bounds, (yaw, pitch, zoom), pan, size, overlay.orthographic);
    // The arrows of the body chosen: from its place, some 60 points long.
    let arrows: Vec<(usize, egui::Pos2, egui::Pos2, f32)> = overlay
        .gizmo
        .and_then(|g| cam0.project(centre_of, g).map(|(p, z)| (g, p, z)))
        .map(|(g, p, z)| {
            let len = 60.0 * z / cam0.f;
            (0..3)
                .filter_map(|k| {
                    let mut to = g;
                    to[k] += len;
                    cam0.project(centre_of, to).map(|(q, _)| (k, p, q, len))
                })
                .collect()
        })
        .unwrap_or_default();
    // The chosen point dragged itself (review R42.1): taken when the drag begins on its ring.
    let point_grab_id = id.with("point_grab");
    let mut point_grab: bool = ui.data(|d| d.get_temp(point_grab_id)).unwrap_or(false);
    let chosen_at = overlay.chosen_point.and_then(|i| overlay.points.get(i)).and_then(|(q, _)| cam0.project(centre_of, *q)).map(|(s, _)| s);
    // The body chosen dragged itself (concept v2 F8): where the drag began and the model's
    // bounds then.
    let body_grab_id = id.with("body_grab");
    let body_piece_id = id.with("body_piece");
    let mut body_grab: Option<BodyGrab> = ui.data(|d| d.get_temp(body_grab_id));
    if resp.drag_started() {
        if let Some(at) = resp.interact_pointer_pos() {
            if chosen_at.is_some_and(|s| on_ring(s, at)) {
                point_grab = true;
            } else if let Some(&(k, ..)) = arrows.iter().filter(|(_, a, b, _)| to_segment(at, *a, *b) < 7.0).min_by(|x, y| to_segment(at, x.1, x.2).total_cmp(&to_segment(at, y.1, y.2))) {
                grab = Some((k, at, fitted));
            } else if ui.input(|i| i.pointer.primary_down()) && overlay.chosen_box.is_some_and(|b| ray_box(cam0.eye, cam0.ray(at - centre_of), b).is_some()) {
                body_grab = Some((at, fitted));
                ui.data_mut(|d| d.remove::<usize>(body_piece_id));
            } else if let Some(k) = overlay.piece_boxes.iter().position(|b| ui.input(|i| i.pointer.primary_down()) && ray_box(cam0.eye, cam0.ray(at - centre_of), *b).is_some()) {
                body_grab = Some((at, fitted));
                ui.data_mut(|d| d.insert_temp(body_piece_id, k + 2));
            }
        }
    }
    let bounds = body_grab.map_or(bounds, |(_, b)| b);
    let cam0 = camera_seen(bounds, (yaw, pitch, zoom), pan, size, overlay.orthographic);
    let mut moved = None;
    let mut body_dragged = None;
    let mut piece = None;
    let mut mm_per_pixel = None;
    let point_going = point_grab && (resp.dragged() || ui.input(|i| i.pointer.primary_down()));
    if point_grab {
        // The view stays put while the point is dragged.
    } else if let (Some((from, _)), Some((lo, hi))) = (body_grab, overlay.chosen_box) {
        // In the plane of the screen through the middle of the body, as far as the pointer went.
        let now = ui.input(|i| i.pointer.interact_pos()).unwrap_or(from);
        let c: [f32; 3] = std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0);
        let depth = (0..3).map(|k| (c[k] - cam0.eye[k]) * cam0.fwd[k]).sum::<f32>().max(1.0);
        let per = depth / cam0.f;
        mm_per_pixel = Some(per);
        let d = now - from;
        let mut by: [f32; 3] = std::array::from_fn(|k| cam0.right[k] * d.x * per - cam0.up[k] * d.y * per);
        // Along the two axes that face the screen most, not into it (from the front: x and y).
        let deep = (0..3).max_by(|a, b| cam0.fwd[*a].abs().total_cmp(&cam0.fwd[*b].abs())).unwrap_or(2);
        by[deep] = 0.0;
        let going = resp.dragged() || ui.input(|i| i.pointer.primary_down());
        body_dragged = Some((by, going));
        piece = ui.data(|d| d.get_temp::<usize>(body_piece_id));
        if !going {
            body_grab = None;
            ui.data_mut(|d| d.remove::<usize>(body_piece_id));
        }
    } else if let Some((k, from, _)) = grab {
        let now = ui.input(|i| i.pointer.interact_pos()).unwrap_or(from);
        let mm = arrows.iter().find(|a| a.0 == k).map_or(0.0, |(_, a, b, len)| along(now - from, *b - *a, *len));
        mm_per_pixel = arrows.iter().find(|a| a.0 == k).map(|(_, a, b, len)| *len / (*b - *a).length().max(1.0));
        let going = resp.dragged() || ui.input(|i| i.pointer.primary_down());
        moved = Some((k, mm, going));
        if !going {
            grab = None;
        }
    } else {
        // The buttons of the editor's 3D view (R38.16): the gestures chosen for orbiting and
        // moving it (left button; middle or right button, or Shift).
        let mods = ui.input(|i| i.modifiers);
        match crate::gestures::get(ui.ctx()).drag_of(&[MouseAction::Pan3d, MouseAction::Orbit3d], &resp, mods) {
            Some(MouseAction::Pan3d) => pan = panned(&cam0, pan, resp.drag_delta(), view_distance(bounds, parallel)),
            Some(_) => {
                let dl = resp.drag_delta();
                yaw -= dl.x * 0.01;
                pitch = (pitch + dl.y * 0.01).clamp(-PITCH, PITCH);
            }
            None => {}
        }
    }
    match body_grab {
        Some(g) => ui.data_mut(|d| {
            d.insert_temp(body_grab_id, g);
        }),
        None => ui.data_mut(|d| d.remove::<BodyGrab>(body_grab_id)),
    }
    match grab {
        Some(g) => ui.data_mut(|d| {
            d.insert_temp(grab_id, g);
        }),
        None => ui.data_mut(|d| {
            d.remove::<Grab>(grab_id);
        }),
    }
    // The wheel and the trackpad as in the editor's 3D view: zoom at the pointer, two
    // fingers move.
    let gesture = openecraft_ui::nav::read(ui, &resp);
    if gesture.pans() {
        pan = panned(&cam0, pan, gesture.pan, view_distance(bounds, parallel));
    }
    if gesture.zooms() {
        let at = gesture.at.map_or(egui::Vec2::ZERO, |q| q - view.center());
        (zoom, pan) = zoomed_at(&cam0, (zoom, pan), gesture.zoom, at, view_distance(bounds, parallel));
    }
    if resp.double_clicked() {
        (yaw, pitch, pan) = (VIEW.0, VIEW.1, [0.0; 3]);
        zoom = fill_zoom(bounds, (yaw, pitch), size, parallel);
    }
    if let Some(b) = overlay.reveal {
        pan = pan_to(&camera_seen(bounds, (yaw, pitch, zoom), pan, size, overlay.orthographic), size, bounds, pan, b);
    }
    ui.data_mut(|d| {
        d.insert_temp(turn, (yaw, pitch, zoom));
        d.insert_temp(pan_id, pan);
    });
    let cam = camera_seen(bounds, (yaw, pitch, zoom), pan, size, overlay.orthographic);
    // One scale for the step of the grid, of a drag and of the arrow keys (B14.1).
    let middle: [f32; 3] = std::array::from_fn(|k| (fitted.0[k] + fitted.1[k]) / 2.0);
    let per = dot(sub(middle, cam.eye), cam.fwd).max(super::gpu3d::NEAR) / cam.f.max(1e-6);
    mm_per_pixel = Some(per).filter(|p| p.is_finite() && *p > 0.0).or(mm_per_pixel);
    let grid = overlay.grid.map(|g| {
        let step = openecraft_parts::step::chosen(g.fixed, mm_per_pixel.map(|p| 1.0 / p));
        let (across, at) = grid_plane(fitted, g.origin, cam.fwd);
        (across, step, grid_lines(fitted, at, across, step), at)
    });
    let on_cube = |p: egui::Pos2| egui::Rect::from_center_size(centre, cube.size()).contains(p);
    // The point the pointer is near (R34.1), marked while hovering, taken when clicked.
    let near = resp.hover_pos().filter(|p| !on_cube(*p) && !overlay.snaps.is_empty()).and_then(|p| {
        let screen: Vec<Option<egui::Pos2>> = overlay.snaps.iter().map(|q| cam.project(view.center(), *q).map(|(s, _)| s)).collect();
        nearest(&screen, p, SNAP_RADIUS).map(|i| (overlay.snaps[i], screen[i].unwrap_or(p)))
    });
    let clicked_now = resp.clicked() && !resp.double_clicked();
    // A named point clicked (review R41.2): it is chosen, not the body behind it.
    let point = resp.interact_pointer_pos().filter(|p| clicked_now && !on_cube(*p)).and_then(|p| {
        let screen: Vec<Option<egui::Pos2>> = overlay.points.iter().map(|(q, _)| cam.project(view.center(), *q).map(|(s, _)| s)).collect();
        nearest(&screen, p, SNAP_RADIUS)
    });
    let clicked = if clicked_now && point.is_none() {
        resp.interact_pointer_pos().filter(|p| !on_cube(*p)).map(|p| (cam.eye, cam.ray(p - view.center())))
    } else {
        None
    };
    let snapped = near.filter(|_| clicked.is_some()).map(|(q, _)| q);
    let secondary = if resp.secondary_clicked() { resp.interact_pointer_pos().filter(|p| !on_cube(*p)).map(|p| (cam.eye, cam.ray(p - view.center()))) } else { None };
    let point_dragged = if point_grab {
        let at = ui.input(|i| i.pointer.interact_pos()).or(resp.hover_pos());
        at.map(|p| ((cam.eye, cam.ray(p - view.center())), near.map(|(q, _)| q), point_going))
    } else {
        None
    };
    if point_grab && !point_going {
        point_grab = false;
    }
    ui.data_mut(|d| d.insert_temp(point_grab_id, point_grab));
    // The axes of the zero point drawn with the model, hidden by it (R38.1); some 36
    // points long whatever the zoom (review R46.5: a third of the model was too much), in
    // steps so that the model is not built anew at every turn of the wheel.
    let axis_len = overlay.axes.and_then(|o| cam.project(view.center(), o)).map_or_else(|| axes_length(fitted), |(_, z)| axes_on_screen(z, cam.f));
    let with = overlay.axes.map(|o| with_axes(mesh, o, axis_len));
    let drawn = with.as_ref().unwrap_or(mesh);
    // The scene is built once per model (the graphics card keeps its upload by its id).
    let key = overlay.see_through.iter().fold(mesh_key(drawn), |k, [r, g, b]| k.rotate_left(7) ^ 0x9e37_79b9_7f4a_7c15 ^ u64::from_le_bytes([*r, *g, *b, 1, 0, 0, 0, 0]));
    // The grid is part of the scene (hidden behind the model like its edges); a new step or
    // plane builds it anew.
    let key = grid.as_ref().map_or(key, |(axis, step, _, o)| {
        [step.to_bits() as u64, *axis as u64, o[0].to_bits() as u64, o[1].to_bits() as u64, o[2].to_bits() as u64].iter().fold(key.rotate_left(11) ^ 0x51ed_27a5, |k, x| k.rotate_left(13) ^ x.wrapping_mul(0x9e37_79b9_7f4a_7c15))
    });
    let dark = ui.visuals().dark_mode;
    let scene: Arc<Scene3d> = match ui.data(|d| d.get_temp::<(u64, Arc<Scene3d>)>(id.with("scene")))
    {
        Some((k, s)) if k == key => s,
        _ => {
            let mut s = scene_seen_through(drawn, key, &overlay.see_through);
            if let Some((_, _, lines, _)) = &grid {
                s.wires.extend(lines.iter().map(|(a, b, kind)| SceneWire { line: SceneLine { a: *a, b: *b, color: grid_colour(*kind, dark), stripe: None, least: 1.0, diameter: 0.0, tube: false }, inside: None }));
            }
            let s = Arc::new(s);
            ui.data_mut(|d| d.insert_temp(id.with("scene"), (key, s.clone())));
            s
        }
    };
    let frame = Frame {
        camera: cam,
        opacity: 1.0,
        hide_front: false,
        background: background(ui.visuals().dark_mode),
    };
    painter.add(gpu.shape(ui.ctx(), view, scene, frame));
    // Over the model: the names of the axes where they are seen, the arrows, the snapped point.
    let c = view.center();
    let ink = ui.visuals().text_color().gamma_multiply(0.8);
    for (a, b) in overlay.dashed.iter().flat_map(|b| box_edges(*b)) {
        if let (Some((p, _)), Some((q, _))) = (cam.project(c, a), cam.project(c, b)) {
            painter.extend(egui::Shape::dashed_line(&[p, q], egui::Stroke::new(1.2, ink), 5.0, 4.0));
        }
    }
    for (a, b) in overlay.outlined.iter().flat_map(|b| box_edges(*b)) {
        if let (Some((p, _)), Some((q, _))) = (cam.project(c, a), cam.project(c, b)) {
            painter.line_segment([p, q], egui::Stroke::new(1.5, CHOSEN_RING));
        }
    }
    for (i, (q, name)) in overlay.points.iter().enumerate() {
        if let Some((s, _)) = cam.project(c, *q) {
            // Concept v2 5 (review R42.4): a red ring with its name in the colour of texts,
            // filled with a magenta ring when chosen, as in the drawings (B19.4).
            let further = overlay.further_points.contains(&i) && overlay.chosen_point != Some(i);
            let colour = if further { further_point_colour() } else { connection_colour(ui.visuals().dark_mode) };
            if overlay.chosen_point == Some(i) {
                painter.circle_filled(s, 5.0, colour);
                painter.circle_stroke(s, 7.0, egui::Stroke::new(2.0, CHOSEN_RING));
            }
            painter.circle_stroke(s, 5.0, egui::Stroke::new(2.0, colour));
            let text = if further { ui.visuals().weak_text_color() } else { ui.visuals().text_color() };
            painter.text(s + egui::vec2(8.0, -8.0), egui::Align2::LEFT_BOTTOM, name, egui::FontId::proportional(12.0), text);
        }
    }
    if let Some(o) = overlay.axes {
        for (k, colour) in AXES.iter().enumerate() {
            let mut to = o;
            to[k] += axis_len * 1.12;
            if hidden(mesh, cam.eye, to) {
                continue;
            }
            if let Some((q, _)) = cam.project(c, to) {
                painter.text(q, egui::Align2::CENTER_CENTER, ["x", "y", "z"][k], egui::FontId::proportional(13.0), *colour);
            }
        }
    }
    if point_grab || resp.hover_pos().zip(chosen_at).is_some_and(|(h, s)| on_ring(s, h)) {
        ui.ctx().set_cursor_icon(if point_grab { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
    }
    let hover_arrow = resp.hover_pos().and_then(|h| arrows.iter().find(|(_, a, b, _)| to_segment(h, *a, *b) < 7.0).map(|x| x.0));
    for (k, a, b, _) in &arrows {
        let strong = grab.is_some_and(|g| g.0 == *k) || hover_arrow == Some(*k);
        let stroke = egui::Stroke::new(if strong { 4.5 } else { 3.0 }, AXES[*k]);
        painter.line_segment([*a, *b], stroke);
        let dir = (*b - *a).normalized();
        let side = egui::vec2(-dir.y, dir.x) * 5.0;
        painter.add(egui::Shape::convex_polygon(vec![*b + dir * 9.0, *b + side, *b - side], AXES[*k], egui::Stroke::NONE));
    }
    if let Some((_, at)) = near {
        let mark = ui.visuals().selection.stroke.color;
        painter.circle_stroke(at, 6.0, egui::Stroke::new(2.0, mark));
        painter.circle_filled(at, 2.5, mark);
    }
    // The view cube at the top right, drawn over the model; what it asks for is seen
    // from the next frame on.
    // In a child: its buttons are put at their places without moving on what comes below
    // the view.
    let mut over = ui.new_child(egui::UiBuilder::new().max_rect(resp.rect));
    let action = cube.show(&mut over, id.with("view_cube"), centre, yaw, pitch);
    match action {
        Some(Action::Look(d)) => {
            let (y, p) = vec3::view_from(d, yaw);
            (yaw, pitch) = (y, p.clamp(-PITCH, PITCH));
        }
        Some(Action::Turn(q)) => yaw = vec3::quarter_turn(yaw, q),
        Some(Action::Home) => (yaw, pitch, zoom, pan) = (VIEW.0, VIEW.1, FIT, [0.0; 3]),
        Some(Action::Fit) => (zoom, pan) = (FIT, [0.0; 3]),
        Some(Action::Orbit(dl)) => {
            yaw -= dl.x * 0.01;
            pitch = (pitch + dl.y * 0.01).clamp(-PITCH, PITCH);
        }
        None => {}
    }
    if action.is_some() {
        ui.data_mut(|d| {
            d.insert_temp(turn, (yaw, pitch, zoom));
            d.insert_temp(pan_id, pan);
        });
        ui.ctx().request_repaint();
    }
    MeshView { drawn: true, clicked, snapped, moved, point, point_dragged, body_dragged, piece, mm_per_pixel, secondary, response: Some(resp), looking: Some(cam.fwd), screen: Some((cam.right, cam.up)) }
}

/// How far the camera is from the middle of a model within `bounds` (mm).
/// How far the eye is from the middle of the model `(lo, hi)`: far away with a long lens
/// for the orthographic view (review R46.3: moving and zooming took the distance of the
/// view in perspective and were slow there).
fn view_distance((lo, hi): ([f32; 3], [f32; 3]), parallel: bool) -> f32 {
    let radius = (0..3).map(|i| (hi[i] - lo[i]).powi(2)).sum::<f32>().sqrt().max(1.0) / 2.0;
    radius * if parallel { 2000.0 } else { 6.0 } + super::gpu3d::NEAR
}

/// `pan` after a drag of `dl` points that moves the view: what lies at the middle of the
/// model `dist` mm from the eye follows the pointer (as `nav3d::pan` of the editor).
fn panned(cam: &Camera, pan: [f32; 3], dl: egui::Vec2, dist: f32) -> [f32; 3] {
    let s = dist / cam.f;
    std::array::from_fn(|i| pan[i] - cam.right[i] * dl.x * s + cam.up[i] * dl.y * s)
}

/// A small picture of `mesh` in `size` (the lists of a device family), drawn by the
/// graphics card from the first view and clicked, not turned; `None` when the graphics
/// card cannot draw it (the caller paints it then). Every picture keeps its own upload
/// under `id`, so that a list of them is not uploaded again each frame.
pub fn mesh_picture(ui: &mut egui::Ui, mesh: &Mesh3d, size: egui::Vec2, id: egui::Id) -> Option<egui::Response> {
    let gid = id.with("mesh_picture_gpu");
    let gpu: Gpu = ui.data(|d| d.get_temp(gid)).unwrap_or_default();
    if gpu.failed() {
        return None;
    }
    ui.data_mut(|d| d.insert_temp(gid, gpu.clone()));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let key = mesh_key(mesh);
    let scene: Arc<Scene3d> = match ui.data(|d| d.get_temp::<(u64, Arc<Scene3d>)>(gid.with("scene"))) {
        Some((k, s)) if k == key => s,
        _ => {
            let s = Arc::new(scene_of(mesh, key));
            ui.data_mut(|d| d.insert_temp(gid.with("scene"), (key, s.clone())));
            s
        }
    };
    let frame = Frame {
        camera: camera(mesh, (VIEW.0, VIEW.1, 1.0), size),
        opacity: 1.0,
        hide_front: false,
        background: background(ui.visuals().dark_mode),
    };
    ui.painter().add(gpu.shape(ui.ctx(), rect, scene, frame));
    Some(resp)
}

/// The background of a model, the same as that of the drawings beside it (and of the
/// pictures drawn without the graphics card).
pub fn background(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(30, 32, 36) } else { Color32::from_rgb(232, 235, 240) }
}

/// Tells models apart: their size and all their points (review R41.19: with only some of
/// them a body dragged in a large model was seen moved only after it was let go).
fn mesh_key(mesh: &Mesh3d) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (mesh.vertices.len(), mesh.triangles.len()).hash(&mut h);
    for v in &mesh.vertices {
        v.map(f32::to_bits).hash(&mut h);
    }
    // The colours too: a body marked in another colour is another picture (R33.8).
    mesh.colors.hash(&mut h);
    h.finish() | 1 << 63
}

#[cfg(test)]
mod tests;
