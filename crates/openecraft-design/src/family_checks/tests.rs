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
    // Review R47.25: each with the place where it is mended.
    let fixes: Vec<Fix> = problems_of(&prj, "my.socket").iter().filter_map(|i| fix_of(&prj, "my.socket", i)).collect();
    assert!(fixes.iter().any(|f| matches!(f, Fix::Default(_))), "{fixes:?}");
    assert!(fixes.iter().any(|f| matches!(f, Fix::Value(k) if families::options(&prj, "my.socket").iter().any(|(_, o)| &o.key == k))), "{fixes:?}");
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
    // Mock 32: how far, so that it can be told from a slip.
    assert!(all.iter().any(|i| i.message().contains(" mm ")), "{all:?}");
    assert!(all.iter().any(|i| fix_of(&prj, "my.socket", i) == Some(Fix::Connection(0))), "{all:?}");
}

#[test]
fn a_connection_is_checked_where_it_is_shown_not_where_its_older_place_was() {
    // Found in P9 (user.box): the check read the place stored before the rules, while the
    // editor shows the connection where its rules put it (and moved to the zero point).
    let mut prj = project();
    let on = families::connection_point(&prj, "my.socket", 0).unwrap();
    let mut list = families::connections_of(&prj, "my.socket");
    list[0].at = Some([500.0, 0.0, 0.0]);
    list[0].rules = vec![openecraft_parts::rules::Rule::new(openecraft_parts::rules::AT, "count >= 1", &format!("{}; {}; {}", on[0], on[1], on[2]))];
    drawings::own(&mut prj, "my.socket").unwrap().connections = list;
    assert!(!messages(&prj).iter().any(|m| m.contains("outside")), "{:?}", messages(&prj));
    // And a zero point away from the model moves the model and the connections alike.
    drawings::own(&mut prj, "my.socket").unwrap().zero_rules = vec![openecraft_parts::rules::Rule::new(openecraft_parts::rules::AT, "", "300; 0; 0")];
    assert!(!messages(&prj).iter().any(|m| m.contains("outside")), "{:?}", messages(&prj));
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

#[test]
fn a_copy_of_a_built_in_family_has_no_problems() {
    // Found in P9 (user.box, a copy of socket.schuko): its connections were reported outside
    // the 3D model.
    let mut prj = Project::default();
    for from in ["socket.schuko", "switch.series"] {
        let Some(_) = families::get(&prj, from) else { continue };
        let k = families::new_from(&mut prj, from, false).unwrap();
        let all = problems_of(&prj, &k);
        assert!(all.iter().all(|i| i.severity == Severity::Info), "{k} from {from}: {:?}", all.iter().map(Issue::message).collect::<Vec<_>>());
    }
}

#[test]
fn a_connection_without_its_point_in_the_schematic_symbol_is_a_hint() {
    // B16.2 (cross-check after review R60): one of the kinds of problems was missing.
    let mut prj = project();
    let sym = drawings::ensure(&mut prj, "my.socket", drawings::Drawing::Schematic, &|_, _| None).unwrap();
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
    let first = u.pins.first().map(|x| x.label.clone());
    u.pins.retain(|x| Some(&x.label) != first.as_ref());
    u.layers.iter_mut().for_each(|l| l.pins.retain(|x| Some(&x.label) != first.as_ref()));
    let all = problems_of(&prj, "my.socket");
    let name = first.expect("the symbol has points");
    assert!(all.iter().any(|i| i.severity == Severity::Info && i.message().contains(&name) && i.message().contains("no point")), "{:?}", all.iter().map(Issue::message).collect::<Vec<_>>());
}

#[test]
fn a_drawing_that_reads_a_value_the_family_does_not_supply_is_reported() {
    // B16.2 (cross-check after review R60): "input of a drawing not supplied" was missing.
    let mut prj = project();
    let sym = drawings::ensure(&mut prj, "my.socket", drawings::Drawing::Schematic, &|_, _| None).unwrap();
    let u = prj.symbols.iter_mut().find(|u| u.key == sym).unwrap();
    u.layers.push(crate::symbols::layers::SymbolLayer { key: "lid".into(), role: crate::symbols::layers::LayerRole::Option, ..Default::default() });
    let all: Vec<String> = problems_of(&prj, "my.socket").iter().map(Issue::message).collect();
    assert!(all.iter().any(|m| m.contains("schematic symbol reads lid")), "{all:?}");
}
