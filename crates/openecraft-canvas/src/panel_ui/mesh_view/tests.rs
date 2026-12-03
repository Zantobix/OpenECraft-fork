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
