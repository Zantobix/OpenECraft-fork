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
    drawings::own_form(&mut prj, "my.socket").unwrap().defaults.clear();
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

#[test]
fn a_rule_that_never_holds_is_in_the_one_list() {
    // B16.1, B16.2 (review R47.25): the list of the editor, the project check and the command
    // family_problems has the problems of the rules too.
    let mut prj = project();
    let t = families::rules::Target::Body(0);
    assert!(families::rules::set(&mut prj, "my.socket", &t, None, Some(openecraft_parts::rules::Rule::new("visible", "count >", "no"))).is_err(), "a rule that cannot be read is not stored by the editor");
    families::rules::set(&mut prj, "my.socket", &t, None, Some(openecraft_parts::rules::Rule::new("visible", "count > 100", "no"))).unwrap();
    let all = problems_of(&prj, "my.socket");
    let rule = |i: &&Issue| i.message().contains("a rule of");
    assert!(all.iter().filter(rule).any(|i| i.severity == Severity::Warning && i.message().contains("Never true")), "{all:?}");
    assert_eq!(all.iter().filter(rule).count(), 1, "one entry, no doubles: {all:?}");
    assert!(problems(&prj).iter().any(|i| i.message().contains("Never true")), "the project check has it too");
}
