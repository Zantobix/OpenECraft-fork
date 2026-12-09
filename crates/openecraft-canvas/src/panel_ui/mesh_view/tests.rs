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
