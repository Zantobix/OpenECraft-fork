use super::*;

#[test]
fn a_model_is_a_scene_of_lit_faces_seen_whole() {
    let mut mesh = Mesh3d::default();
    mesh.add_box([0.0, 0.0, 0.0], [80.0, 80.0, 40.0]);
    let s = scene_of(&mesh, 7);
    assert_eq!((s.id, s.faces.len()), (7, 24));
    // Faces turned to the light are brighter than those turned away.
    let top = s.faces.iter().find(|f| f.normal[1] > 0.9).unwrap().color;
    let bottom = s.faces.iter().find(|f| f.normal[1] < -0.9).unwrap().color;
    assert!(top.r() >= bottom.r());
    // The camera sees every corner inside the view.
    let size = egui::vec2(400.0, 300.0);
    let cam = camera(&mesh, (VIEW.0, VIEW.1, 1.0), size);
    let center = egui::pos2(200.0, 150.0);
    for v in &mesh.vertices {
        let (q, _) = cam.project(center, *v).expect("in front of the eye");
        assert!(
            q.x >= 0.0 && q.x <= 400.0 && q.y >= 0.0 && q.y <= 300.0,
            "{q:?}"
        );
    }
}

#[test]
fn what_comes_below_the_large_view_stays_below_it() {
    // Review R33: the buttons of the view cube moved the hint under the view up into it.
    let mut mesh = Mesh3d::default();
    mesh.add_box([0.0, 0.0, 0.0], [80.0, 80.0, 40.0]);
    let ctx = egui::Context::default();
    let (mut view, mut below) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 800.0))), ..Default::default() }, |ui| {
        let top = ui.cursor().top();
        mesh_view_picking(ui, &mesh, egui::vec2(600.0, 500.0));
        view = egui::Rect::from_min_max(egui::pos2(0.0, top), egui::pos2(600.0, top + 500.0));
        below = ui.label("hint").rect;
    })
    .drop_without_applying_deltas();
    assert!(below.top() >= view.bottom(), "{below:?} {view:?}");
}

#[test]
fn a_body_marked_in_another_colour_is_drawn_anew() {
    // Review R33.8: the body chosen was marked orange in the data, the graphics card kept
    // the picture before.
    let mut mesh = Mesh3d::default();
    mesh.add_box([0.0, 0.0, 0.0], [80.0, 80.0, 40.0]);
    mesh.colors = vec![[200, 200, 200]; mesh.triangles.len()];
    let before = mesh_key(&mesh);
    mesh.colors[0] = [255, 150, 40];
    assert_ne!(mesh_key(&mesh), before);
}

#[test]
fn the_pointer_snaps_to_the_nearest_point_close_by() {
    // R34.1: a marker on the point near the pointer; none when all are far.
    let pts = [Some(egui::pos2(10.0, 10.0)), None, Some(egui::pos2(30.0, 10.0)), Some(egui::pos2(18.0, 10.0))];
    assert_eq!(nearest(&pts, egui::pos2(20.0, 11.0), SNAP_RADIUS), Some(3));
    assert_eq!(nearest(&pts, egui::pos2(100.0, 100.0), SNAP_RADIUS), None);
}

#[test]
fn an_arrow_dragged_moves_along_its_axis_in_mm() {
    // R34.13: an arrow of 60 points for 30 mm: 20 points along it are 10 mm, across it nothing.
    let arrow = egui::vec2(60.0, 0.0);
    assert!((along(egui::vec2(20.0, 0.0), arrow, 30.0) - 10.0).abs() < 1e-4);
    assert!((along(egui::vec2(-20.0, 0.0), arrow, 30.0) + 10.0).abs() < 1e-4);
    assert!(along(egui::vec2(0.0, 25.0), arrow, 30.0).abs() < 1e-4);
    assert_eq!(along(egui::vec2(5.0, 5.0), egui::Vec2::ZERO, 30.0), 0.0);
}

#[test]
fn the_axes_of_the_zero_point_are_drawn_with_the_model_and_hidden_by_it() {
    // Review R38.1: the axes are no longer always on top but bars of the model, which the
    // graphics card hides behind what lies in front; their names are left out there.
    let mut mesh = Mesh3d::default();
    mesh.add_box([0.0, 0.0, 0.0], [80.0, 80.0, 40.0]);
    let with = with_axes(&mesh, [40.0, 40.0, 0.0], 20.0);
    assert_eq!(with.triangles.len(), mesh.triangles.len() + 36, "three bars of twelve triangles");
    assert_eq!(with.colors.len(), with.triangles.len());
    let red = with.colors.iter().filter(|c| **c == [AXES[0].r(), AXES[0].g(), AXES[0].b()]).count();
    assert_eq!(red, 12);
    // Seen from the front, the tip of z (out of the face at 40) is free, that of x inside
    // the box is hidden.
    let eye = [40.0, 40.0, 400.0];
    assert!(!hidden(&mesh, eye, [40.0, 40.0, 60.0]));
    assert!(hidden(&mesh, eye, [60.0, 40.0, 0.0]));
    assert!(axes_length(mesh.bounds()) > 20.0);
}

#[test]
fn the_axes_and_the_arrows_are_shown_with_their_names() {
    // R38.2: what each axis is is written beside it; the arrows of a chosen body stay
    // over the model.
    let mut mesh = Mesh3d::default();
    mesh.add_box([0.0, 0.0, 0.0], [80.0, 80.0, 40.0]);
    let ctx = egui::Context::default();
    let overlay = Overlay { axes: Some([40.0, 40.0, 40.0]), gizmo: Some([0.0; 3]), ..Default::default() };
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 800.0))), ..Default::default() }, |ui| {
        mesh_view_editing(ui, &mesh, egui::vec2(600.0, 500.0), &overlay);
    });
    let lines = out.shapes.iter().filter(|s| matches!(s.shape, egui::Shape::LineSegment { .. })).count();
    let texts = out.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::Text(t) if ["x", "y", "z"].contains(&t.galley.text()))).count();
    out.textures_delta.clear();
    assert!(lines >= 3, "three arrows: {lines}");
    assert!(texts >= 2, "the names of the axes seen: {texts}");
}

#[test]
fn the_view_is_moved_and_zoomed_at_the_pointer() {
    // Review R38.16: moved with the middle mouse button as the editor's 3D view, the
    // point under the pointer staying there while zooming.
    let bounds = ([0.0, 0.0, 0.0], [80.0, 80.0, 40.0]);
    let size = egui::vec2(400.0, 300.0);
    let cam = camera_moved(bounds, (VIEW.0, VIEW.1, 1.0), [0.0; 3], size);
    let centre = egui::pos2(200.0, 150.0);
    let middle = [40.0, 40.0, 20.0];
    let (at, _) = cam.project(centre, middle).unwrap();
    // A drag of 30 points to the right: the middle follows.
    let pan = panned(&cam, [0.0; 3], egui::vec2(30.0, 0.0), view_distance(bounds, false));
    let moved = camera_moved(bounds, (VIEW.0, VIEW.1, 1.0), pan, size);
    let (after, _) = moved.project(centre, middle).unwrap();
    assert!((after.x - at.x - 30.0).abs() < 0.5 && (after.y - at.y).abs() < 0.5, "{at:?} {after:?}");
    // Zoomed in twice at a point 50 points right of the middle: what lies there at the
    // depth of the middle stays under the pointer.
    let pointer = egui::vec2(50.0, -20.0);
    let under = cam.unproject(pointer, view_distance(bounds, false));
    let (zoom, pan) = zoomed_at(&cam, (1.0, [0.0; 3]), 2.0, pointer, view_distance(bounds, false));
    assert!((zoom - 2.0).abs() < 1e-5);
    let near = camera_moved(bounds, (VIEW.0, VIEW.1, zoom), pan, size);
    let (q, _) = near.project(centre, under).unwrap();
    assert!((q - (centre + pointer)).length() < 0.5, "{q:?}");
}

#[test]
fn views_given_the_same_place_are_turned_together() {
    // Review R35.9: the preview window coupled to the 3D view keeps how it is turned where
    // the view does; uncoupled it keeps its own.
    let mut mesh = Mesh3d::default();
    mesh.add_box([0.0, 0.0, 0.0], [80.0, 80.0, 40.0]);
    let ctx = egui::Context::default();
    let turn = egui::Id::unique("shared_turn");
    ctx.data_mut(|d| d.insert_temp(turn, (1.0f32, 0.2f32, 2.0f32)));
    let overlay = Overlay { turn: Some(turn), ..Default::default() };
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 800.0))), ..Default::default() }, |ui| {
        mesh_view_editing(ui, &mesh, egui::vec2(300.0, 200.0), &overlay);
        mesh_view_editing(ui, &mesh, egui::vec2(300.0, 200.0), &Overlay::default());
    });
    out.textures_delta.clear();
    assert_eq!(ctx.data(|d| d.get_temp::<(f32, f32, f32)>(turn)), Some((1.0, 0.2, 2.0)), "read and kept where both look");
}

#[test]
fn the_model_fills_the_view_and_the_small_cube_covers_it() {
    // Review R38.7 (R36.7 before): the strip of the small cube cut the model off at the
    // left; the model fills the whole view now and the cube lies over it at the top right.
    let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(280.0, 200.0));
    for cube in [ViewCube::small().size(), ViewCube::full().size()] {
        let (view, centre) = cube_place(rect, cube);
        assert_eq!(view, rect);
        let at = egui::Rect::from_center_size(centre, cube);
        assert!(rect.contains_rect(at) && at.right() > rect.right() - 10.0 && at.top() < rect.top() + 10.0);
    }
}

#[test]
fn the_faces_of_a_colour_are_seen_through() {
    // Review R37.15: the wall and the mounting rail are always half transparent.
    let mut mesh = Mesh3d::default();
    mesh.add_painted_box([0.0; 3], [10.0; 3], [150, 140, 128]);
    mesh.add_painted_box([40.0; 3], [50.0; 3], [168, 172, 178]);
    mesh.add_painted_box([20.0; 3], [30.0; 3], [200, 10, 10]);
    let s = scene_seen_through(&mesh, 1, &[[150, 140, 128], [168, 172, 178]]);
    assert!(s.sides.len() == 1 && s.sides[0].glass);
    let glass = s.faces.iter().filter(|f| f.side == Some(0)).count();
    assert!(glass > 0 && glass * 3 == s.faces.len() * 2, "{glass} of {}", s.faces.len());
    assert!(scene_of(&mesh, 1).faces.iter().all(|f| f.side.is_none()));
}

#[test]
fn a_view_turned_with_another_keeps_a_cube_of_its_own_with_its_buttons() {
    // Review R37.2: the cube of the preview could not be clicked: turned with the 3D view
    // it had the id of the view's cube; the small cube has its buttons (home, fit) too.
    assert!(ViewCube::small().buttons);
    let mut mesh = Mesh3d::default();
    mesh.add_box([0.0, 0.0, 0.0], [80.0, 80.0, 40.0]);
    let ctx = egui::Context::default();
    let turn = egui::Id::unique("shared_turn_cube");
    let overlay = Overlay { turn: Some(turn), ..Default::default() };
    let small = Overlay { turn: Some(turn), compact: true, ..Default::default() };
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 800.0))), ..Default::default() }, |ui| {
        mesh_view_editing(ui, &mesh, egui::vec2(300.0, 200.0), &overlay);
        mesh_view_editing(ui, &mesh, egui::vec2(300.0, 200.0), &small);
    });
    out.textures_delta.clear();
    // Both scenes kept apart: two models drawn under one id would be built anew each frame.
    let scenes = ctx.data(|d| d.count::<(u64, Arc<Scene3d>)>());
    assert_eq!(scenes, 2, "a scene per view");
}

#[test]
fn a_body_moved_in_a_large_model_is_drawn_anew_while_it_moves() {
    // Review R41.19: the key looked at some points only; a body dragged among many others
    // was seen at its new place only after it was let go.
    let mut mesh = Mesh3d::default();
    for i in 0..2000 {
        mesh.vertices.push([i as f32, 0.0, 0.0]);
    }
    let before = mesh_key(&mesh);
    mesh.vertices[5][1] += 1.0;
    assert_ne!(mesh_key(&mesh), before);
}

#[test]
fn a_chosen_point_is_dragged_on_its_ring_and_its_arrows_further_out() {
    // Review R42.1: the point itself is dragged (set freely as in 2D) when the drag begins
    // on its ring; further out its arrows are.
    let s = egui::pos2(100.0, 100.0);
    assert!(on_ring(s, egui::pos2(104.0, 103.0)));
    assert!(!on_ring(s, egui::pos2(130.0, 100.0)));
}

#[test]
fn a_ray_enters_the_box_it_points_at_and_misses_one_beside_it() {
    let b = ([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
    assert_eq!(ray_box([5.0, 5.0, 50.0], [0.0, 0.0, -1.0], b), Some(40.0));
    assert_eq!(ray_box([20.0, 5.0, 50.0], [0.0, 0.0, -1.0], b), None);
    // Behind the eye it is not hit.
    assert_eq!(ray_box([5.0, 5.0, 50.0], [0.0, 0.0, 1.0], b), None);
}

#[test]
fn the_orthographic_view_moves_one_to_one_with_the_pointer() {
    // Review R46.3: in the orthographic view the eye is far away; a drag of 30 points still
    // moves the middle of the model by 30 points, not by a thirtieth of them.
    let bounds = ([0.0, 0.0, 0.0], [80.0, 80.0, 40.0]);
    let size = egui::vec2(400.0, 300.0);
    let cam = camera_seen(bounds, (VIEW.0, VIEW.1, 1.0), [0.0; 3], size, true);
    let centre = egui::pos2(200.0, 150.0);
    let middle = [40.0, 40.0, 20.0];
    let (at, _) = cam.project(centre, middle).unwrap();
    let pan = panned(&cam, [0.0; 3], egui::vec2(30.0, 0.0), view_distance(bounds, true));
    let (after, _) = camera_seen(bounds, (VIEW.0, VIEW.1, 1.0), pan, size, true).project(centre, middle).unwrap();
    assert!((after.x - at.x - 30.0).abs() < 0.5 && (after.y - at.y).abs() < 0.5, "{at:?} {after:?}");
    // Zoomed at the pointer: the point under it stays there.
    let pointer = egui::vec2(60.0, 25.0);
    let under = cam.unproject(pointer, view_distance(bounds, true));
    let (zoom, pan) = zoomed_at(&cam, (1.0, [0.0; 3]), 2.0, pointer, view_distance(bounds, true));
    let (q, _) = camera_seen(bounds, (VIEW.0, VIEW.1, zoom), pan, size, true).project(centre, under).unwrap();
    assert!((q - (centre + pointer)).length() < 0.5, "{q:?}");
}

#[test]
fn from_above_the_orthographic_view_shows_no_side() {
    // Review R46.2: straight from above the sides of a box fall on its outline.
    let bounds = ([0.0, 0.0, 0.0], [80.0, 30.0, 40.0]);
    let size = egui::vec2(400.0, 400.0);
    let (yaw, pitch) = vec3::view_from([0, 1, 0], 0.0);
    let cam = camera_seen(bounds, (yaw, pitch.clamp(-PITCH, PITCH), 1.0), [0.0; 3], size, true);
    let centre = egui::pos2(200.0, 200.0);
    let (top, _) = cam.project(centre, [0.0, 30.0, 0.0]).unwrap();
    let (bottom, _) = cam.project(centre, [0.0, 0.0, 0.0]).unwrap();
    assert!(top.distance(bottom) < 0.3, "{top:?} {bottom:?}");
}

#[test]
fn a_view_fitted_anew_fills_itself_with_the_model() {
    // Review R46.7: Home and Fit fill the view but for a narrow margin.
    let bounds = ([0.0, 0.0, 0.0], [80.0, 80.0, 10.0]);
    let size = egui::vec2(600.0, 400.0);
    for parallel in [false, true] {
        let zoom = fill_zoom(bounds, VIEW, size, parallel);
        let cam = camera_seen(bounds, (VIEW.0, VIEW.1, zoom), [0.0; 3], size, parallel);
        let centre = egui::pos2(300.0, 200.0);
        let pts: Vec<egui::Pos2> = (0..8).map(|c| std::array::from_fn(|k| if c >> k & 1 == 0 { bounds.0[k] } else { bounds.1[k] })).map(|q| cam.project(centre, q).unwrap().0).collect();
        let r = egui::Rect::from_points(&pts);
        assert!(r.width() <= 600.0 * 0.93 && r.height() <= 400.0 * 0.93, "{r:?}");
        assert!(r.width() >= 600.0 * 0.85 || r.height() >= 400.0 * 0.85, "{r:?}");
    }
}

#[test]
fn the_axes_of_the_zero_point_are_short_on_the_screen() {
    // Review R46.5: some 36 points, in steps, whatever the zoom.
    for (z, f) in [(500.0, 1000.0), (2000.0, 800.0), (40000.0, 30000.0)] {
        let len = axes_on_screen(z, f) * f / z;
        assert!((28.0..46.0).contains(&len), "{len}");
    }
}

#[test]
fn the_edges_of_a_model_are_marked_but_not_those_inside_a_face() {
    // Review R48.8: a square of two triangles has four edges, not its diagonal.
    let mut mesh = Mesh3d { vertices: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]], triangles: vec![[0, 1, 2], [0, 2, 3]], ..Default::default() };
    assert_eq!(feature_edges(&mesh).len(), 4);
    // Folded up along the diagonal, the diagonal is an edge too.
    mesh.vertices[3] = [0.0, 10.0, 10.0];
    assert_eq!(feature_edges(&mesh).len(), 5);
    assert_eq!(scene_of(&mesh, 1).wires.len(), 5);
    // Review R51.27: a flat face split at another point beside the edge (a T-junction, as a
    // cut leaves them) shows no line inside it.
    let split = Mesh3d { vertices: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0], [5.0, 5.0, 0.0]], triangles: vec![[0, 1, 4], [1, 2, 4], [0, 4, 3], [4, 2, 3]], ..Default::default() };
    assert_eq!(feature_edges(&split).len(), 4, "only the border");
    let t = Mesh3d { vertices: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0], [5.0, 5.0, 0.0]], triangles: vec![[0, 1, 2], [0, 4, 3], [4, 2, 3]], ..Default::default() };
    assert_eq!(feature_edges(&t).len(), 4, "the diagonal met at the point 4 is no edge: {:?}", feature_edges(&t));
    // Folded along that line, it is.
    let mut folded = t.clone();
    folded.vertices[3] = [0.0, 10.0, 10.0];
    assert!(feature_edges(&folded).len() > 4);
}

#[test]
fn a_round_cut_shows_no_lines_inside_its_flat_faces() {
    // Review R52.7 (picture 122): a cylinder cut out of a plate left lines like the blades
    // of an aperture on the flat face round the hole.
    use openecraft_parts::bodies::{self, Body, Join, Shape};
    let plate = Body::new(Shape::Box { size: [80.0, 80.0, 10.0] });
    let hole = Body { join: Join::Difference, at: [40.0, 40.0, -5.0], ..Body::new(Shape::Cylinder { r: 25.0, len: 30.0, axis: 2 }) };
    let mesh = bodies::mesh(&[plate, hole], &Default::default());
    let on_face = |p: [f32; 3]| (p[2] - 10.0).abs() < 0.01;
    let on_border = |p: [f32; 3]| p[0].abs() < 0.01 || p[1].abs() < 0.01 || (p[0] - 80.0).abs() < 0.01 || (p[1] - 80.0).abs() < 0.01 || ((p[0] - 40.0).hypot(p[1] - 40.0) - 25.0).abs() < 0.3;
    let inside: Vec<_> = feature_edges(&mesh).into_iter().filter(|(a, b)| on_face(*a) && on_face(*b) && !(on_border(*a) && on_border(*b))).collect();
    assert!(inside.is_empty(), "{} lines inside the face: {:?}", inside.len(), &inside[..inside.len().min(5)]);
}

#[test]
fn the_grid_of_a_3d_view_lies_on_the_plane_facing_the_screen_through_its_point() {
    // B14.2, review R53.10.
    let bounds = ([0.0, 0.0, 0.0], [20.0, 10.0, 30.0]);
    let lines = grid_lines(bounds, [0.0, 5.0, 0.0], 1, 1.0);
    assert!(!lines.is_empty());
    assert!(lines.iter().all(|(a, b, _)| a[1] == 5.0 && b[1] == 5.0), "on the plane across y through the point");
    assert!(lines.iter().any(|(_, _, k)| *k == openecraft_parts::step::Line::Axis));
    assert!(lines.iter().any(|(_, _, k)| *k == openecraft_parts::step::Line::Major));
    // Never more than some hundred lines, however fine the step.
    assert!(grid_lines(bounds, [0.0; 3], 2, 0.001).len() < 900);
    assert_eq!(facing_axis([0.1, -0.9, 0.3]), 1);
    assert_ne!(grid_colour(openecraft_parts::step::Line::Minor, true), grid_colour(openecraft_parts::step::Line::Major, true));
}

#[test]
fn a_box_chosen_in_the_structure_is_brought_into_view_when_it_is_not_seen() {
    // B11.2, R53.8: as on the 2D drawing area.
    let bounds = ([0.0; 3], [100.0; 3]);
    let size = egui::vec2(400.0, 300.0);
    let cam = camera_seen(bounds, (VIEW.0, VIEW.1, 1.0), [0.0; 3], size, true);
    let near = ([45.0; 3], [55.0; 3]);
    assert_eq!(pan_to(&cam, size, bounds, [0.0; 3], near), [0.0; 3], "seen: the view stays");
    let far = ([5000.0, 0.0, 0.0], [5010.0, 10.0, 10.0]);
    assert_eq!(pan_to(&cam, size, bounds, [0.0; 3], far), [4955.0, -45.0, -45.0]);
}

#[test]
fn the_grid_of_a_3d_view_lies_behind_the_model() {
    // Review R56.1 (video 3): the grid through the zero point lay over the faces of a model
    // standing in front of it. It goes back behind the model, its lines still through the
    // zero point.
    let bounds = ([-10.0, -10.0, -5.0], [10.0, 10.0, 20.0]);
    // Looking down -z (from the front): behind the model is its lowest z.
    assert_eq!(grid_plane(bounds, [0.0, 0.0, 0.0], [0.0, 0.0, -1.0]), (2, [0.0, 0.0, -5.0]));
    // From behind: its highest z.
    assert_eq!(grid_plane(bounds, [0.0, 0.0, 0.0], [0.1, 0.0, 1.0]), (2, [0.0, 0.0, 20.0]));
    // A zero point further back than the model keeps the grid there.
    assert_eq!(grid_plane(bounds, [1.0, 2.0, -9.0], [0.0, 0.0, -1.0]), (2, [1.0, 2.0, -9.0]));
}

#[test]
fn a_pale_piece_beside_its_body_keeps_the_line_between_them() {
    // Review R56.7: the further pieces of a body repeated, drawn pale beside it, lost the line
    // where they touch it (two faces in one plane along one line counted as one face). Where
    // the two faces have two colours the line stays; of one colour they are one face still.
    let edge_at_ten = |colours: [[u8; 3]; 2]| {
        let mut m = Mesh3d::default();
        m.add_painted_box([0.0, 0.0, 0.0], [10.0, 10.0, 10.0], colours[0]);
        m.add_painted_box([10.0, 0.0, 0.0], [20.0, 10.0, 10.0], colours[1]);
        feature_edges(&m).iter().filter(|(a, b)| (a[0] - 10.0).abs() < 1e-3 && (b[0] - 10.0).abs() < 1e-3).count()
    };
    assert!(edge_at_ten([[200, 100, 50], [150, 153, 160]]) >= 4, "the line round the pale piece");
    assert_eq!(edge_at_ten([[150, 153, 160], [150, 153, 160]]), 0, "one colour: one face, as before");
}

#[test]
fn the_edges_of_a_pale_piece_are_lighter_than_those_of_its_body() {
    // Review R57.2: "ganz grau fand ich schon besser, aber dann eine hellere Kontur" – the edges
    // of a face drawn pale are its lighter contour, where it meets the body the edge as before.
    use openecraft_ui::style::mark;
    let pale = mark::pale(mark::REPEATED);
    let mut m = Mesh3d::default();
    m.add_painted_box([0.0, 0.0, 0.0], [10.0, 10.0, 10.0], [200, 100, 50]);
    m.add_painted_box([30.0, 0.0, 0.0], [40.0, 10.0, 10.0], pale);
    let edges = coloured_edges(&m);
    let of = |x: f32| edges.iter().filter(|((a, b), _)| a[0] >= x && b[0] >= x).map(|(_, c)| edge_colour(c)).collect::<Vec<_>>();
    let (piece, body) = (of(30.0), edges.iter().filter(|((a, b), _)| a[0] <= 10.0 && b[0] <= 10.0).map(|(_, c)| edge_colour(c)).collect::<Vec<_>>());
    assert_eq!(piece.len(), 12);
    assert!(piece.iter().all(|c| *c == openecraft_ui::style::rgb(mark::contour(pale))));
    assert!(body.iter().all(|c| *c == EDGE));
    // Lighter than an edge, darker than the face lit half (mouse proof R57.2: the contour half way
    // to the fill was not seen on the faces turned from the light), so that it is seen.
    let light = |c: egui::Color32| c.r() as u16 + c.g() as u16 + c.b() as u16;
    let half_lit = (pale.iter().map(|x| *x as f32).sum::<f32>() * 0.725) as u16;
    assert!(light(piece[0]) > light(EDGE) + 60 && light(piece[0]) + 60 < half_lit, "{:?}", piece[0]);
    // Two faces of two colours: the edge between them as before.
    assert_eq!(edge_colour(&[pale, [200, 100, 50]]), EDGE);
}

#[test]
fn the_points_of_the_further_pieces_are_drawn_pale() {
    // Decision A-R57: a connection repeated per piece is seen in its further pieces pale, as the
    // further pieces of the bodies; the first one red as every point.
    let mut mesh = Mesh3d::default();
    mesh.add_box([0.0, 0.0, 0.0], [80.0, 80.0, 40.0]);
    let ctx = egui::Context::default();
    let overlay = Overlay { points: vec![([10.0, 10.0, 40.0], "L1".into()), ([50.0, 10.0, 40.0], "L2".into())], further_points: vec![1], ..Default::default() };
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 800.0))), ..Default::default() }, |ui| {
        mesh_view_editing(ui, &mesh, egui::vec2(600.0, 500.0), &overlay);
    });
    let rings: Vec<egui::Color32> = out.shapes.iter().filter_map(|s| if let egui::Shape::Circle(c) = &s.shape { (c.radius == 5.0).then_some(c.stroke.color) } else { None }).collect();
    out.textures_delta.clear();
    assert!(rings.contains(&connection_colour(ctx.global_style().visuals.dark_mode)) && rings.contains(&further_point_colour()), "{rings:?}");
}
