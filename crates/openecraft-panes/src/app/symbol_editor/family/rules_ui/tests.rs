use super::*;

#[test]
fn the_rule_in_effect_is_the_most_exact_and_of_two_as_exact_the_upper() {
    // Review R48 B: the rules of a setting, the one in effect marked.
    let rules = vec![Rule::new(pr::COLOR, "", "#000000"), Rule::new(pr::VISIBLE, "", "nein"), Rule::new(pr::COLOR, "USB", "#ff0000"), Rule::new(pr::COLOR, "USB", "#00ff00")];
    let mut v = Values::new();
    v.insert("USB".into(), 0.0);
    assert_eq!(in_effect(&rules, pr::COLOR, &v), Some(0));
    v.insert("USB".into(), 1.0);
    assert_eq!(in_effect(&rules, pr::COLOR, &v), Some(2));
    assert_eq!(in_effect(&rules, pr::VISIBLE, &v), Some(1));
    assert_eq!(in_effect(&rules, pr::TEXT, &v), None);
    assert_eq!(new_value(pr::VISIBLE), "ja");
}

#[test]
fn rules_are_set_and_layers_made_rules_by_edits() {
    let mut prj = Project::default();
    let mut se = SymbolEditor::default();
    let k = families::new_from(&mut prj, "socket.schuko", false).unwrap();
    se.doc = Doc::Family(k.clone());
    let t = Target::Body(0);
    apply(&mut prj, &mut se, Edit::Rule(t.clone(), None, Some(Rule::new(pr::COLOR, "", "#ff0000")))).unwrap();
    assert_eq!(fr::of(&prj, &k, &t).len(), 1);
    assert!(apply(&mut prj, &mut se, Edit::Rule(t.clone(), Some(0), Some(Rule::new(pr::COLOR, "(", "#ff0000")))).is_err());
    apply(&mut prj, &mut se, Edit::Rule(t.clone(), Some(0), None)).unwrap();
    assert!(fr::of(&prj, &k, &t).is_empty());
    apply(&mut prj, &mut se, Edit::LayersToRules).unwrap();
}
