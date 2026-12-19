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
    let mut list: Vec<Body> = (0..3).map(|k| Body { name: k.to_string(), ..Body::new(Shape::Box { size: [10.0, 10.0, 10.0] }) }).collect();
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
    Ok(Outcome { names: list.iter().map(|b| b.name.clone()).collect(), chosen: now.iter().filter_map(|i| list.get(*i).map(|b| b.name.clone())).collect() })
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
