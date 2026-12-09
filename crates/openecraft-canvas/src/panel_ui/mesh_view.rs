//! The 3D model of one part drawn by the graphics card, as the 3D view of the building
//! is ([`super::gpu3d`]): a depth buffer instead of the painting order, so that no face
//! shows through another, and faces lit by their direction. Dragged it turns, the wheel
//! zooms. Without OpenGL 3 / WebGL 2 the model is painted on the processor
//! (`openecraft_ui::part_editor::mesh_preview`).

use super::gpu3d::{Camera, Frame, Gpu};
use super::scene3d::{Scene3d, SceneFace, EQUIPMENT};
use egui::{Color32, Sense};
use openecraft_core::parts::vec3::{self, cross, dot, norm, sub, Orbit};
use openecraft_ui::view_cube::{Action, ViewCube};
use openecraft_core::parts::{Mesh3d, UNPAINTED};
use std::sync::Arc;

/// The view a model is first seen from (turned and from a little above).
const VIEW: (f32, f32) = (0.6, 0.35);

/// The faces of `mesh` lit from the front above, in a scene of its own.
fn scene_of(mesh: &Mesh3d, id: u64) -> Scene3d {
    let light = norm([0.35, 0.75, 0.55]);
    let mut s = Scene3d {
        id,
        ..Default::default()
    };
    let (lo, hi) = mesh.bounds();
    s.bounds = (lo, hi);
    for (k, t) in mesh.triangles.iter().enumerate() {
        let v = t.map(|i| mesh.vertices[i as usize]);
        let normal = norm(cross(sub(v[1], v[0]), sub(v[2], v[0])));
        let [r, g, b] = mesh.colors.get(k).copied().unwrap_or(UNPAINTED);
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
                side: None,
                obj: None,
                item: None,
                outline: false,
                decal: false,
                pv: None,
            });
        }
    }
    s
}

/// A camera turned by `yaw` and `pitch` round the middle of `mesh`, at a distance that
/// shows all of it in a view of `size`, `zoom` times nearer.
fn camera(mesh: &Mesh3d, (yaw, pitch, zoom): (f32, f32, f32), size: egui::Vec2) -> Camera {
    let (lo, hi) = mesh.bounds();
    let c = [
        (lo[0] + hi[0]) / 2.0,
        (lo[1] + hi[1]) / 2.0,
        (lo[2] + hi[2]) / 2.0,
    ];
    let radius = (0..3)
        .map(|i| (hi[i] - lo[i]).powi(2))
        .sum::<f32>()
        .sqrt()
        .max(1.0)
        / 2.0;
    let dist = radius * 6.0 + super::gpu3d::NEAR;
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

/// The view of `mesh` in `size`; `false` when the graphics card cannot draw it (the
/// caller paints it then).
pub fn mesh_view(ui: &mut egui::Ui, mesh: &Mesh3d, size: egui::Vec2) -> bool {
    mesh_view_picking(ui, mesh, size).drawn
}

/// What [`mesh_view_picking`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeshView {
    /// The graphics card drew it (else the caller paints it).
    pub drawn: bool,
    /// The ray through the point clicked (not dragged): eye and direction, in the
    /// coordinates of the mesh.
    pub clicked: Option<([f32; 3], [f32; 3])>,
}

/// The pitch of a view straight from above or below, a little less than a quarter turn.
const PITCH: f32 = 1.5;

/// The view of `mesh` in `size` with a view cube at its top right corner (review R33.12:
/// a click on a face, edge or corner looks from there), turned by dragging, zoomed by the
/// wheel; a click on the model gives the ray through that point, to pick what is there
/// (R33.8).
pub fn mesh_view_picking(ui: &mut egui::Ui, mesh: &Mesh3d, size: egui::Vec2) -> MeshView {
    let gpu: Gpu = ui
        .data(|d| d.get_temp(egui::Id::unique("mesh_view_gpu")))
        .unwrap_or_default();
    if gpu.failed() {
        return MeshView::default();
    }
    ui.data_mut(|d| d.insert_temp(egui::Id::unique("mesh_view_gpu"), gpu.clone()));
    let (resp, painter) = ui.allocate_painter(size, Sense::click_and_drag());
    let id = resp.id.with("view");
    let (mut yaw, mut pitch, mut zoom): (f32, f32, f32) =
        ui.data(|d| d.get_temp(id)).unwrap_or((VIEW.0, VIEW.1, 1.0));
    if resp.dragged() {
        let dl = resp.drag_delta();
        yaw -= dl.x * 0.01;
        pitch = (pitch + dl.y * 0.01).clamp(-PITCH, PITCH);
    }
    if resp.hovered() {
        let wheel = ui.input(|i| i.smooth_scroll_delta.y);
        zoom = (zoom * (wheel * 0.002).exp()).clamp(0.3, 8.0);
    }
    if resp.double_clicked() {
        (yaw, pitch, zoom) = (VIEW.0, VIEW.1, 1.0);
    }
    ui.data_mut(|d| d.insert_temp(id, (yaw, pitch, zoom)));
    let cube = ViewCube::full();
    let centre = resp.rect.right_top() + egui::vec2(-cube.size().x / 2.0 - 4.0, cube.size().y / 2.0 + 4.0);
    let cam = camera(mesh, (yaw, pitch, zoom), size);
    let clicked = if resp.clicked() && !resp.double_clicked() {
        resp.interact_pointer_pos().filter(|p| !egui::Rect::from_center_size(centre, cube.size()).contains(*p)).map(|p| (cam.eye, cam.ray(p - resp.rect.center())))
    } else {
        None
    };
    // The scene is built once per model (the graphics card keeps its upload by its id).
    let key = mesh_key(mesh);
    let scene: Arc<Scene3d> = match ui.data(|d| d.get_temp::<(u64, Arc<Scene3d>)>(id.with("scene")))
    {
        Some((k, s)) if k == key => s,
        _ => {
            let s = Arc::new(scene_of(mesh, key));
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
    painter.add(gpu.shape(ui.ctx(), resp.rect, scene, frame));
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
        Some(Action::Home) => (yaw, pitch, zoom) = (VIEW.0, VIEW.1, 1.0),
        Some(Action::Fit) => zoom = 1.0,
        Some(Action::Orbit(dl)) => {
            yaw -= dl.x * 0.01;
            pitch = (pitch + dl.y * 0.01).clamp(-PITCH, PITCH);
        }
        None => {}
    }
    if action.is_some() {
        ui.data_mut(|d| d.insert_temp(id, (yaw, pitch, zoom)));
        ui.ctx().request_repaint();
    }
    MeshView { drawn: true, clicked }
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

/// Tells models apart cheaply: their size and some of their points.
fn mesh_key(mesh: &Mesh3d) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (mesh.vertices.len(), mesh.triangles.len()).hash(&mut h);
    for v in mesh
        .vertices
        .iter()
        .step_by((mesh.vertices.len() / 64).max(1))
    {
        v.map(f32::to_bits).hash(&mut h);
    }
    // The colours too: a body marked in another colour is another picture (R33.8).
    mesh.colors.hash(&mut h);
    h.finish() | 1 << 63
}

#[cfg(test)]
mod tests;
