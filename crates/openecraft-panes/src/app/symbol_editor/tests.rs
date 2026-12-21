use super::*;
use family::bodies::{self, BodyOp};
use openecraft_core::parts::bodies::{Body, Shape};

/// What a command left of a stack of three elements named 0, 1, 2 (bottom first): the names
/// bottom first and the names of the elements chosen afterwards. The same abstract result for
/// a drawing (2D) and a model (3D), so that both can be compared.
#[derive(Debug, PartialEq)]
struct Outcome {
    names: Vec<String>,
    chosen: Vec<String>,
}

/// A drawing of three texts named 0, 1, 2 with `chosen` chosen, the command `what` run on it
/// as the 2D drawing area runs it (after `before`, e.g. Copy before Paste).
fn in_2d(chosen: &[usize], before: &[Do], what: Do) -> Outcome {
    let text = |k: usize| Prim::Text { pos: p(k as f32 * 10.0, 0.0), text: k.to_string(), size: 2.0, anchor: Anchor::Left, angle: None, color: None, valign: Default::default() };
    let mut u = UserSymbol { prims: (0..3).map(text).collect(), ..Default::default() };
    let mut se = SymbolEditor::default();
    se.set_selection(chosen.iter().map(|i| Hit::Prim(*i)).collect());
    for w in before.iter().chain([&what]) {
        run(&mut se, &mut u, *w);
    }
    let name = |prim: &Prim| if let Prim::Text { text, .. } = prim { text.clone() } else { String::new() };
    let mut sel: Vec<usize> = se.selection().iter().filter_map(|h| if let Hit::Prim(i) = h { Some(*i) } else { None }).collect();
    sel.sort_unstable();
    Outcome {
        names: u.prims.iter().map(name).collect(),
        chosen: sel.iter().filter_map(|i| u.prims.get(*i).map(name)).collect(),
    }
}

/// The same with a model of three bodies named 0, 1, 2, the command run as the 3D drawing area
/// runs it: the change of the bodies the table gives (`None`: the command is not a change of
/// the bodies there).
fn in_3d(chosen: &[usize], before: &[Do], what: Do) -> Result<Outcome, String> {
    let list: Vec<Body> = (0..3).map(|k| Body { name: k.to_string(), ..Body::new(Shape::Box { size: [10.0, 10.0, 10.0] }) }).collect();
    let (list, now) = editor_3d(list, chosen, before, what)?;
    Ok(Outcome { names: list.iter().map(|b| b.name.clone()).collect(), chosen: now.iter().filter_map(|i| list.get(*i).map(|b| b.name.clone())).collect() })
}

/// The bodies `list` with `chosen` chosen after the commands `before` and `what` as the 3D
/// drawing area runs them, and the bodies chosen afterwards (bottom first).
fn editor_3d(mut list: Vec<Body>, chosen: &[usize], before: &[Do], what: Do) -> Result<(Vec<Body>, Vec<usize>), String> {
    let mut now = chosen.to_vec();
    let mut clip = Vec::new();
    for w in before.iter().chain([&what]) {
        let Some(op) = BodyOp::of_all_with(*w, &now, &list, &mut clip) else { return Err(format!("{w:?} is no command on the bodies in 3D")) };
        let ops = match op {
            BodyOp::Many(ops) => ops,
            op => vec![op],
        };
        // What is put in goes after the highest body chosen.
        now = bodies::apply_many(&mut list, &ops, now.iter().max().copied());
    }
    now.sort_unstable();
    Ok((list, now))
}

/// T2 of the cross-check after R55 (B8.1, B13.1): every command of the table that both views
/// offer does the same to the stack and the choice in 2D and in 3D. The loop runs over the
/// table, so a new command is in it at once; the clipboard is run as it is used (Copy or Cut,
/// then Paste).
#[test]
fn every_command_does_the_same_in_2d_and_3d() {
    let mut failed = Vec::new();
    for d in commands::COMMANDS.iter().filter(|d| d.missing(false).is_none() && d.missing(true).is_none()) {
        let before: &[Do] = if d.cmd == Do::Paste { &[Do::Copy] } else { &[] };
        for chosen in [vec![0], vec![1], vec![0, 1], vec![2]] {
            let flat = in_2d(&chosen, before, d.cmd);
            match in_3d(&chosen, before, d.cmd) {
                Ok(spatial) if spatial == flat => {}
                Ok(spatial) => failed.push(format!("{:?} on {chosen:?}: 2D {flat:?}, 3D {spatial:?}", d.cmd)),
                Err(e) => failed.push(format!("{:?} on {chosen:?}: {e}", d.cmd)),
            }
        }
    }
    assert!(failed.is_empty(), "{} commands differ between 2D and 3D:\n{}", failed.len(), failed.join("\n"));
}

/// T2, the way (B7, B8 after the check of the evidence BELEG_DRIFT_TV2): every command of the
/// table that is a command of the stack gives in 2D and in 3D exactly what
/// `openecraft_parts::stack::run` gives on the store of the view (`Drawn`, `Bodies`), with the
/// keys, the names and the groups – not only the same order. A model with a group of two in
/// the middle, a drawing with named elements.
#[test]
fn every_command_of_the_stack_takes_the_way_of_the_stack() {
    use openecraft_core::families::commands::Bodies;
    use openecraft_core::symlib::selection::Drawn;
    let model = || -> Vec<Body> { ["a", "b", "c", "d"].iter().enumerate().map(|(k, n)| Body { name: n.to_string(), id: format!("k{k}"), group: if (1..3).contains(&k) { "g".into() } else { String::new() }, ..Body::new(Shape::Box { size: [10.0, 10.0, 10.0] }) }).collect() };
    let text = |k: usize| Prim::Text { pos: p(k as f32 * 10.0, 0.0), text: k.to_string(), size: 2.0, anchor: Anchor::Left, angle: None, color: None, valign: Default::default() };
    let drawing = || UserSymbol { prims: (0..4).map(text).collect(), ids: (0..4).map(|k| format!("e{k}")).collect(), ..Default::default() };
    let mut failed = Vec::new();
    let mut seen = 0;
    for d in commands::COMMANDS.iter().filter(|d| d.missing(false).is_none() && d.missing(true).is_none()) {
        let Some(op) = stack_op(d.cmd) else { continue };
        seen += 1;
        let before: &[Do] = if d.cmd == Do::Paste { &[Do::Copy] } else { &[] };
        for chosen in [vec![0], vec![1], vec![2], vec![1, 2], vec![0, 1], vec![3]] {
            let ops: Vec<_> = before.iter().filter_map(|w| stack_op(*w)).chain([op]).collect();
            // 3D
            let mut want = model();
            let mut now = chosen.clone();
            let mut clip = Vec::new();
            for o in &ops {
                now = openecraft_parts::stack::run(&mut Bodies(&mut want), *o, &now, &mut clip);
            }
            now.sort_unstable();
            match editor_3d(model(), &chosen, before, d.cmd) {
                Ok(got) if got == (want.clone(), now.clone()) => {}
                Ok((list, sel)) => failed.push(format!("3D {:?} on {chosen:?}: editor {:?} {sel:?}, stack {:?} {now:?}", d.cmd, list.iter().map(|b| (&b.name, &b.id, &b.group)).collect::<Vec<_>>(), want.iter().map(|b| (&b.name, &b.id, &b.group)).collect::<Vec<_>>())),
                Err(e) => failed.push(format!("3D {:?} on {chosen:?}: {e}", d.cmd)),
            }
            // 2D
            let mut want = drawing();
            let mut now = chosen.clone();
            let mut clip = Vec::new();
            for o in &ops {
                now = openecraft_parts::stack::run(&mut Drawn(&mut want), *o, &now, &mut clip);
            }
            now.sort_unstable();
            let mut got = drawing();
            let mut se = SymbolEditor::default();
            se.set_selection(chosen.iter().map(|i| Hit::Prim(*i)).collect());
            for w in before.iter().chain([&d.cmd]) {
                run(&mut se, &mut got, *w);
            }
            let mut sel: Vec<usize> = se.selection().iter().filter_map(|h| if let Hit::Prim(i) = h { Some(*i) } else { None }).collect();
            sel.sort_unstable();
            if (&got.prims, &got.ids, &sel) != (&want.prims, &want.ids, &now) {
                failed.push(format!("2D {:?} on {chosen:?}: editor {:?} {sel:?}, stack {:?} {now:?}", d.cmd, got.ids, want.ids));
            }
        }
    }
    assert!(seen >= 8, "only {seen} commands of the stack in the table");
    assert!(failed.is_empty(), "{} commands go another way than the stack:\n{}", failed.len(), failed.join("\n"));
}

/// T4 over the editor (B7.6): after every command of the table on the bodies of a stored family
/// with a group of two in the middle, the family is in a valid state – a group lies together,
/// every body has a key of its own (the command line has its part in the tests of the
/// commands on families).
#[test]
fn every_command_of_the_editor_leaves_a_valid_state() {
    use openecraft_core::families;
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", false).unwrap();
    let mut f = families::editable(families::get(&prj, &k).unwrap());
    f.groups.push(openecraft_core::model::families::BodyGroup { key: "g".into(), name: "G".into(), ..Default::default() });
    families::define(&mut prj, f).unwrap();
    let mut list: Vec<Body> = ["a", "b", "c", "d"].iter().map(|n| Body { name: n.to_string(), ..Body::new(Shape::Box { size: [10.0, 10.0, 10.0] }) }).collect();
    list[1].group = "g".into();
    list[2].group = "g".into();
    families::set_bodies(&mut prj, &k, list).unwrap();
    assert!(families::commands::invariants(&prj, &k).is_empty(), "{:?}", families::commands::invariants(&prj, &k));
    let mut failed = Vec::new();
    for d in commands::COMMANDS.iter().filter(|d| d.missing(true).is_none()) {
        let before: &[Do] = if d.cmd == Do::Paste { &[Do::Copy] } else { &[] };
        for chosen in [vec![0], vec![1], vec![2], vec![1, 2], vec![0, 1], vec![3], vec![0, 3]] {
            let Ok((list, _)) = editor_3d(families::bodies_of(&prj, &k), &chosen, before, d.cmd) else { continue };
            let mut after = prj.clone();
            families::set_bodies(&mut after, &k, list).unwrap();
            let wrong = families::commands::invariants(&after, &k);
            if !wrong.is_empty() {
                failed.push(format!("{:?} on {chosen:?}: {wrong:?}", d.cmd));
            }
        }
    }
    assert!(failed.is_empty(), "{} commands leave an invalid state:\n{}", failed.len(), failed.join("\n"));
}

/// T2 and T4 over the other ways of the editor to change the stack of the bodies (check of the
/// evidence after P11d, finding (a)): the key Delete in 3D (`deleted_all`, `deleted_whole_all`)
/// gives what the command Delete of the stack gives on `Bodies`; putting a body into a group or
/// out of it and adding a body leave a valid state (a group lies together, B7.6), and a body put
/// into a group lies over the others of it (B7.2).
#[test]
fn every_way_of_the_editor_to_change_the_bodies_takes_the_stack() {
    use openecraft_core::families;
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", false).unwrap();
    let mut f = families::editable(families::get(&prj, &k).unwrap());
    for g in ["g", "h"] {
        f.groups.push(openecraft_core::model::families::BodyGroup { key: g.into(), name: g.to_uppercase(), ..Default::default() });
    }
    families::define(&mut prj, f).unwrap();
    // a, then b, c, d in group g, then e in group h.
    let mut list: Vec<Body> = ["a", "b", "c", "d", "e"].iter().map(|n| Body { name: n.to_string(), ..Body::new(Shape::Box { size: [10.0, 10.0, 10.0] }) }).collect();
    for b in &mut list[1..4] {
        b.group = "g".into();
    }
    list[4].group = "h".into();
    families::set_bodies(&mut prj, &k, list).unwrap();
    let seen = |p: &Project| families::bodies_of(p, &k).iter().map(|b| (b.name.clone(), b.group.clone())).collect::<Vec<_>>();
    let mut failed = Vec::new();
    for chosen in [vec![0], vec![2], vec![1, 3], vec![4], vec![0, 2, 4]] {
        let mut want = prj.clone();
        let mut list = families::bodies_of(&prj, &k);
        families::commands::run_on_bodies(&mut list, families::commands::Op::Delete, &chosen, &mut Vec::new());
        families::set_bodies(&mut want, &k, list).unwrap();
        for (way, own) in [("Del", bodies::deleted_all(&prj, &k, &Row::Base, &chosen)), ("Del entirely", bodies::deleted_whole_all(&prj, &k, &chosen))] {
            let mut after = prj.clone();
            family::apply_family(&mut after, &mut SymbolEditor::default(), &k, family::Edit::Family(Box::new(own.unwrap()))).unwrap();
            if seen(&after) != seen(&want) {
                failed.push(format!("{way} on {chosen:?}: editor {:?}, stack {:?}", seen(&after), seen(&want)));
            }
        }
    }
    for i in 0..5 {
        let mut ops: Vec<BodyOp> = ["g", "h", ""].iter().map(|g| BodyOp::IntoGroup(i, g.to_string())).collect();
        ops.push(BodyOp::Add(bodies::NewBody::Box));
        for op in ops {
            let mut list = families::bodies_of(&prj, &k);
            let at = bodies::apply(&mut list, &op, Some(i));
            if let (BodyOp::IntoGroup(_, g), Some(at)) = (&op, at) {
                if !g.is_empty() && list.iter().rposition(|b| &b.group == g) != Some(at) {
                    failed.push(format!("{op:?}: the body is not over the others of its group: {:?}", list.iter().map(|b| (&b.name, &b.group)).collect::<Vec<_>>()));
                }
            }
            let mut after = prj.clone();
            families::set_bodies(&mut after, &k, list).unwrap();
            let wrong = families::commands::invariants(&after, &k);
            if !wrong.is_empty() {
                failed.push(format!("{op:?}: {wrong:?}"));
            }
        }
    }
    assert!(failed.is_empty(), "{} ways change the bodies beside the stack:\n{}", failed.len(), failed.join("\n"));
}

/// T3 of the cross-check after R55 (S6, S7): a property set in the window of the editor and
/// the same property set by the command `set_family_property` of the command line and the MCP
/// server give the same project, for every property of the description of a body, a
/// connection, the zero point and a group.
#[test]
fn every_property_is_set_alike_in_the_editor_and_by_command() {
    use openecraft_core::families::{self, rules::Target, schema::{ElementKind, Schema}, values};
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", true).unwrap();
    let mut list = families::bodies_of(&prj, &k);
    list[0].group = "g1".into();
    let mut f = families::editable(families::get(&prj, &k).unwrap());
    f.groups.push(openecraft_core::model::families::BodyGroup { key: "g1".into(), name: "Frame".into(), ..Default::default() });
    families::define(&mut prj, f).unwrap();
    families::set_bodies(&mut prj, &k, list).unwrap();
    let connection = families::connections_of(&prj, &k)[0].name.clone();
    let plugins = openecraft_api::Plugins::new(Vec::<String>::new());
    let cmd = plugins.command("set_family_property").cloned().unwrap();
    let schema = Schema::builtin();
    let mut failed = Vec::new();
    for (kind, t, on, which) in [(ElementKind::Body, Target::Body(0), "body", "0".to_string()), (ElementKind::Connection, Target::Connection(0), "connection", connection), (ElementKind::Zero, Target::Zero, "zero", String::new()), (ElementKind::Group, Target::Group("g1".into()), "group", "g1".into())] {
        for p in schema.props(kind) {
            if p.depends.is_some_and(|d| !d.holds(&values::base(&prj, &k, &t, d.key).unwrap_or_default())) {
                continue;
            }
            let value = p.value.example(&values::base(&prj, &k, &t, p.key).unwrap_or_default(), 3);
            let mut by_editor = prj.clone();
            let mut se = SymbolEditor::default();
            let editor = family::apply_family(&mut by_editor, &mut se, &k, family::Edit::Property(t.clone(), p.key.to_string(), value.clone(), values::Context::Always));
            let mut by_command = prj.clone();
            let args = serde_json::json!({ "family": k, "on": on, "which": which, "field": p.key, "value": value });
            let command = plugins.run(&cmd, &mut by_command, args.as_object().unwrap());
            match (editor, command) {
                (Ok(()), Ok(_)) if by_editor == by_command => {}
                (Err(_), Err(_)) => {}
                (e, c) => failed.push(format!("{kind:?} {} = {value}: editor {:?}, command {:?}, same project {}", p.key, e.err(), c.err(), by_editor == by_command)),
            }
        }
    }
    assert!(failed.is_empty(), "{} properties are set otherwise by command:\n{}", failed.len(), failed.join("\n"));
}
