use super::*;
use crate::model::families::DeviceFamily;

fn project() -> Project {
    let mut prj = Project::default();
    families::define(&mut prj, DeviceFamily { key: "my.socket".into(), name: "My socket".into(), parent: "socket.schuko".into(), ..Default::default() }).unwrap();
    prj
}

fn messages(prj: &Project) -> Vec<String> {
    problems(prj).iter().map(Issue::message).collect()
}

#[test]
fn the_built_in_families_and_a_family_built_on_one_have_no_problems() {
    let prj = project();
    for f in families::all(&prj) {
        assert!(problems_of(&prj, &f.key).iter().all(|i| i.severity == Severity::Info), "{}: {:?}", f.key, problems_of(&prj, &f.key));
    }
    assert!(messages(&prj).is_empty(), "{:?}", messages(&prj));
}

#[test]
fn a_condition_that_names_no_value_or_two_values_of_one_choice_is_reported() {
    // Mock 32: "lid" is no value of the family; IP44 and IP55 are never chosen together.
    let mut prj = project();
    let bodies = families::own_bodies(&mut prj, "my.socket").unwrap();
    bodies[0].when = vec!["lid".into()];
    bodies[1].when = vec!["ip44".into(), "ip55".into()];
    let all = problems(&prj);
    assert!(all.iter().any(|i| i.severity == Severity::Error && i.message().contains("lid")), "{all:?}");
    assert!(all.iter().any(|i| i.severity == Severity::Warning && i.message().contains("never chosen together")), "{all:?}");
}

#[test]
fn a_choice_of_exactly_one_without_default_and_a_value_without_effect_are_reported() {
    let mut prj = project();
    drawings::add_parameter(&mut prj, "my.socket", drawings::ParameterKind::Exactly).unwrap();
    let f = drawings::own(&mut prj, "my.socket").unwrap();
    f.defaults.clear();
    let all = messages(&prj);
    assert!(all.iter().any(|m| m.contains("has no default")), "{all:?}");
    assert!(all.iter().any(|m| m.contains("no element and no change")), "{all:?}");
}

#[test]
fn a_connection_placed_beside_the_3d_model_is_reported() {
    // Mock 32: "connection outside".
    let mut prj = project();
    assert!(!messages(&prj).iter().any(|m| m.contains("outside")));
    let mut list = families::connections_of(&prj, "my.socket");
    list[0].at = Some([500.0, 0.0, 0.0]);
    drawings::own(&mut prj, "my.socket").unwrap().connections = list;
    let all = problems(&prj);
    assert!(all.iter().any(|i| i.severity == Severity::Warning && i.message().contains("outside the 3D model")), "{all:?}");
}
