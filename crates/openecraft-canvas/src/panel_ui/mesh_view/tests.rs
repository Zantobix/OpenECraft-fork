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
fn the_axes_of_the_zero_point_are_drawn_over_the_model() {
    // R34.20: on top, so that a surface-mounted housing does not hide them; and the arrows
    // of a chosen body.
    let mut mesh = Mesh3d::default();
    mesh.add_box([0.0, 0.0, 0.0], [80.0, 80.0, 40.0]);
    let ctx = egui::Context::default();
    let overlay = Overlay { axes: Some([40.0, 40.0, 20.0]), snaps: Vec::new(), gizmo: Some([0.0; 3]), turn: None, compact: false, see_through: Vec::new() };
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 800.0))), ..Default::default() }, |ui| {
        mesh_view_editing(ui, &mesh, egui::vec2(600.0, 500.0), &overlay);
    });
    let lines = out.shapes.iter().filter(|s| matches!(s.shape, egui::Shape::LineSegment { .. })).count();
    out.textures_delta.clear();
    assert!(lines >= 6, "three axes and three arrows: {lines}");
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
fn the_compact_cube_has_a_strip_of_its_own_beside_the_model() {
    // Review R36.7: in the small preview the cube with its buttons covered the model.
    let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(280.0, 200.0));
    let cube = ViewCube::small().size();
    let (view, centre) = cube_place(rect, cube, true);
    let at = egui::Rect::from_center_size(centre, cube);
    assert!(!view.intersects(at), "{view:?} {at:?}");
    assert!(rect.contains_rect(at) && rect.contains_rect(view));
    assert!(view.width() > rect.width() * 0.7, "the cube with its buttons (R37.2) leaves most of the width");
    // Small: the strip takes a third at most.
    let small = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(90.0, 60.0));
    assert!(cube_place(small, cube, true).0.width() >= 60.0);
    // The large views keep the cube over the model.
    assert_eq!(cube_place(rect, ViewCube::full().size(), false).0, rect);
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
