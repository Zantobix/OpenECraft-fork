use super::*;
use arrange::{align_selection, distribute_selection, ALIGNS, DISTRIBUTES};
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
    let text = |k: usize| Prim::Text { pos: p(k as f32 * 10.0, 0.0), text: k.to_string(), size: 2.0, anchor: Anchor::Left, angle: None, color: None, valign: Default::default(), width_factor: 1.0 };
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
    let text = |k: usize| Prim::Text { pos: p(k as f32 * 10.0, 0.0), text: k.to_string(), size: 2.0, anchor: Anchor::Left, angle: None, color: None, valign: Default::default(), width_factor: 1.0 };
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

/// The structure pane of `se` drawn as the editor draws it, in a frame of the size of the pane
/// with `events`; the edits applied as the editor applies them. Gives where each text was
/// drawn (its middle).
fn structure_frame(ctx: &egui::Context, prj: &mut Project, se: &mut SymbolEditor, edited: &mut Option<UserSymbol>, (events, time): (Vec<egui::Event>, f64)) -> Vec<(String, egui::Pos2)> {
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(360.0, 900.0))), events, time: Some(time), ..Default::default() };
    let mut edits = Vec::new();
    let mut out = ctx.run_ui(input, |ui| family::structure_list(ui, prj, se, "1", edited, &mut edits));
    out.textures_delta.clear();
    for e in edits {
        family::apply(prj, se, e).unwrap();
    }
    out.shapes.iter().filter_map(|c| match &c.shape {
        egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos + t.galley.rect.center().to_vec2())),
        _ => None,
    }).collect()
}

/// Drags the row of the structure drawn at `from` by its grip onto the row drawn at `to`, at
/// the speed of a hand (`frame` draws a frame with the events given). The grip is found at the
/// right of the row, where a press starts dragging. Gives whether a grip was found.
fn drag_row(ctx: &egui::Context, frame: &mut dyn FnMut(Vec<egui::Event>), from: egui::Pos2, to: egui::Pos2) -> bool {
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    for x in (200..360).rev().step_by(2) {
        let at = egui::pos2(x as f32, from.y);
        frame(vec![egui::Event::PointerMoved(at)]);
        frame(vec![button(at, true)]);
        frame(vec![egui::Event::PointerMoved(at + vec2(0.0, 1.0))]);
        frame(vec![egui::Event::PointerMoved(at + vec2(0.0, 6.0))]);
        if egui::DragAndDrop::has_payload_of_type::<family::structure::Dragged>(ctx) {
            let to = egui::pos2(x as f32 - 60.0, to.y);
            for k in 1..=5 {
                frame(vec![egui::Event::PointerMoved(at.lerp(to, k as f32 / 5.0))]);
            }
            frame(vec![button(to, false)]);
            frame(Vec::new());
            return true;
        }
        frame(vec![egui::Event::PointerMoved(at), button(at, false)]);
        frame(Vec::new());
    }
    false
}

/// Seen in the tutorial of test version 2: in 2D the line where an element lands was drawn,
/// released nothing moved. An element dragged by its grip onto another of its layer comes over
/// it, as a body in 3D (`stack::dropped_onto`, one way for both).
#[test]
fn an_element_dragged_by_its_grip_in_the_structure_moves_in_the_stack_of_its_layer() {
    use openecraft_core::families;
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", false).unwrap();
    // The drawing as the editor takes it.
    let (mut u, _) = family::drawing(&prj, &Doc::Family(k.clone()), View::Schematic).expect("the schematic symbol");
    // Three lines of the base form, the first at the bottom.
    let line = |y: f32| Prim::Line { a: p(0.0, y), b: p(4.0, y), dashed: Default::default(), color: None, width: 0.0 };
    u.prims = vec![line(0.0), line(4.0), line(8.0)];
    u.ids = vec!["a".into(), "b".into(), "c".into()];
    let mut edited = Some(u);
    let mut se = SymbolEditor { doc: Doc::Family(k), view: View::Schematic, row: Row::Base, level: Level::Advanced, ..Default::default() };
    let ctx = egui::Context::default();
    let mut time = 0.0;
    let texts = std::cell::RefCell::new(Vec::new());
    let mut frame = |events: Vec<egui::Event>| {
        time += 0.1;
        *texts.borrow_mut() = structure_frame(&ctx, &mut prj, &mut se, &mut edited, (events, time));
    };
    for _ in 0..3 {
        frame(Vec::new());
    }
    let row = |texts: &[(String, egui::Pos2)], name: &str| texts.iter().find(|(t, _)| t.ends_with(name)).map(|(_, p)| *p).unwrap_or_else(|| panic!("{name}: {texts:?}"));
    let (a, c) = (row(&texts.borrow(), "Line a"), row(&texts.borrow(), "Line c"));
    assert!(c.y < a.y, "the top of the stack first");
    assert!(drag_row(&ctx, &mut frame, a, c), "the grip of a starts a drag");
    let ids = edited.as_ref().unwrap().ids.clone();
    assert_eq!(ids, ["b", "c", "a"], "dropped over c");
}

/// Seen in the tutorial of test version 2 (E14): in „Schutzkontakt-Steckdose (eigene)“ the
/// arrows of „Überspannungsschutz“ did nothing. Its parameters are taken over from the base
/// family: the arrows are greyed out, a click falls through to the card (it chooses the layer).
/// In a family of its own the arrows move a parameter with the edit they send.
#[test]
fn the_arrows_of_a_parameter_move_it_only_in_the_family_it_is_made_in() {
    use openecraft_core::families;
    let mut prj = Project::default();
    let child = families::new_from(&mut prj, "socket.schuko", true).unwrap();
    let (_, os) = family::members(&prj, &Doc::Family(child));
    assert!(!os.is_empty() && os.iter().all(|o| o.inherited), "taken over");
    for n in 0..os.len() {
        for up in [true, false] {
            assert!(!family::can_move_parameter(&os, n, up) && !family::can_move(&os, n, up), "{} {up}", os[n].key);
        }
    }
    let copy = families::new_from(&mut prj, "socket.schuko", false).unwrap();
    let (_, os) = family::members(&prj, &Doc::Family(copy.clone()));
    let n = (0..os.len()).find(|n| os[*n].group.is_empty() && family::can_move_parameter(&os, *n, true)).expect("a yes/no of its own that can go up");
    let key = os[n].key.clone();
    let mut se = SymbolEditor { doc: Doc::Family(copy.clone()), ..Default::default() };
    family::apply(&mut prj, &mut se, family::Edit::MoveParameter(key.clone(), true)).unwrap();
    let (_, after) = family::members(&prj, &Doc::Family(copy));
    let place = |l: &[family::Member]| l.iter().position(|o| o.key == key).unwrap();
    assert!(place(&after) > place(&os), "{key} moved up");
}

/// Seen in the tutorial of test version 2 (E10): a new body with a body of a group chosen
/// landed at the very front and in no group (Kinderschutz was the top body of its group). The
/// rule of the command Paste of the stack now: over the body chosen, in its group.
#[test]
fn a_new_body_from_the_ribbon_comes_into_the_group_of_the_one_chosen_over_it() {
    // Decision of 22.12.2026 (review R56): a new body comes into the group of the body chosen,
    // just over it, wherever that one lies in the group (also its top one).
    use openecraft_core::families;
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "socket.schuko", false).unwrap();
    let mut f = families::editable(families::get(&prj, &k).unwrap());
    f.groups.push(openecraft_core::model::families::BodyGroup { key: "g".into(), name: "G".into(), ..Default::default() });
    families::define(&mut prj, f).unwrap();
    let mut list: Vec<Body> = ["a", "b", "c"].iter().map(|n| Body { name: n.to_string(), ..Body::new(Shape::Box { size: [10.0, 10.0, 10.0] }) }).collect();
    list[1].group = "g".into();
    list[2].group = "g".into();
    families::set_bodies(&mut prj, &k, list).unwrap();
    let ctx = egui::Context::default();
    let mut seen = Vec::new();
    for chosen in [1, 2] {
        let mut prj = prj.clone();
        // The ribbon (Box) asks the structure pane for the body, as the editor does.
        let mut se = SymbolEditor { doc: Doc::Family(k.clone()), view: View::Model, row: Row::Base, body_op: Some(BodyOp::Add(bodies::NewBody::Box)), ..Default::default() };
        se.set_bodies(vec![chosen]);
        structure_frame(&ctx, &mut prj, &mut se, &mut None, (Vec::new(), 0.0));
        seen.push(families::bodies_of(&prj, &k).iter().map(|b| format!("{}{}", if b.name.len() == 1 { b.name.as_str() } else { "new" }, if b.group.is_empty() { "" } else { "*" })).collect::<Vec<_>>().join(" "));
    }
    assert_eq!(seen, ["a b* new* c*", "a b* c* new*"], "over the body chosen, in its group");
}

#[test]
fn fit_shows_what_is_drawn_under_the_symbol_too() {
    // Mouse proof R57.5: the points of the further pieces lie beside the symbol; Fit shows them.
    let u = UserSymbol { prims: vec![Prim::Line { a: P { x: -5.0, y: 0.0 }, b: P { x: 5.0, y: 0.0 }, dashed: Default::default(), color: None, width: 0.0 }], ..Default::default() };
    let far = Prim::Circle { c: P { x: 60.0, y: 0.0 }, r: 0.7, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 };
    let mut se = SymbolEditor::default();
    se.fit(&u, &[]);
    let alone = se.zoom;
    se.fit(&u, std::slice::from_ref(&far));
    assert!(se.zoom < alone, "{} {alone}", se.zoom);
    // The far point is inside the canvas: its place on the screen from the middle.
    let x = 60.0 * se.zoom + se.pan.x;
    assert!(x.abs() <= CANVAS.x * 0.5, "{x}");
}

/// The drawing area of `se` with `u` and `under` drawn in a window of `size`: the shapes painted.
fn canvas_frame(se: &mut SymbolEditor, u: &mut UserSymbol, under: &[Prim], size: egui::Vec2) -> Vec<egui::Shape> {
    let ctx = egui::Context::default();
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| canvas(ui, se, u, under, None));
    out.textures_delta.clear();
    out.shapes.into_iter().map(|c| c.shape).collect()
}

#[test]
fn the_drawing_area_draws_the_further_pieces_as_such_and_names_the_first_piece() {
    // Driftprüfung P16: the further pieces were grey as "not of this layer" on the 2D area
    // (B19), and the first point of a layer per piece was named L where 3D says L1 (B6).
    let ring = Prim::Circle { c: P { x: 8.0, y: 0.0 }, r: 0.7, fill: false, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 };
    let mut u = UserSymbol { pins: vec![UserPin { pos: P { x: 0.0, y: 0.0 }, label: "L".into(), internal: false, when: String::new() }], ..Default::default() };
    let mut se = SymbolEditor { under_states: vec![marks::State::Further], first_piece: true, ..Default::default() };
    let shapes = canvas_frame(&mut se, &mut u, std::slice::from_ref(&ring), vec2(800.0, 600.0));
    let texts: Vec<String> = shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = s { Some(t.galley.text().to_string()) } else { None }).collect();
    assert!(texts.iter().any(|t| t == "L1") && !texts.iter().any(|t| t == "L"), "{texts:?}");
    // The legend is the line under the drawing area, its colours switched there (B12.8): the area itself names no mark.
    assert!(!texts.iter().any(|t| t == "further pieces" || t == "hidden in this variant"), "{texts:?}");
    let repeated = marks::ink(marks::Mark::Repeated.line());
    assert!(shapes.iter().any(|s| matches!(s, egui::Shape::LineSegment { stroke, .. } if stroke.color == repeated)
        || matches!(s, egui::Shape::Path(path) if path.stroke.color == egui::epaint::ColorMode::Solid(repeated))));
    assert!(!shapes.iter().any(|s| matches!(s, egui::Shape::LineSegment { stroke, .. } if stroke.color == marks::ink(marks::GREY))));
}

#[test]
fn fit_fills_the_drawing_area_as_large_as_it_is() {
    // Driftprüfung P16 (B13): Fit filled a fixed 400 × 340, a quarter of the area on screen.
    let mut u = UserSymbol { prims: vec![Prim::Line { a: P { x: -20.0, y: -10.0 }, b: P { x: 20.0, y: 10.0 }, dashed: Default::default(), color: None, width: 0.0 }], ..Default::default() };
    let mut se = SymbolEditor { fit_request: true, ..Default::default() };
    canvas_frame(&mut se, &mut u, &[], vec2(1200.0, 900.0));
    assert!(se.canvas_size.x > 1000.0, "{:?}", se.canvas_size);
    // The line fills most of the width the area has.
    assert!(40.0 * se.zoom > se.canvas_size.x * 0.7 && 40.0 * se.zoom <= se.canvas_size.x * 0.8 + 1e-3, "{} {:?}", se.zoom, se.canvas_size);
}

/// Records where the texts of a drawing come with their height.
#[derive(Default)]
struct Texts(Vec<(P, f32)>);

impl openecraft_core::render::Draw for Texts {
    fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
    fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
    fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
    fn text(&mut self, pos: P, _: &str, size: f32, _: Anchor, _: openecraft_core::render::VAnchor, _: Ink) {
        self.0.push((pos, size));
    }
}

#[test]
fn the_name_of_the_plan_point_ends_above_the_number_of_pieces() {
    // The picture of the plan symbol of a socket outlet with two pieces: "1" lay on the "2".
    let prj = openecraft_core::model::Project::default();
    let (u, _) = family::drawing(&prj, &Doc::Family("socket.schuko".into()), View::Plan).unwrap();
    let (at, high) = u.layers.iter().flat_map(|l| &l.prims).find_map(|q| match q {
        Prim::Text { pos, text, size, .. } if text == "{count}" => Some((*pos, *size)),
        _ => None,
    }).unwrap();
    let mut label = Texts::default();
    pin_drawn(&mut label, u.pins[0].pos, &u.pins[0].label, (0.6, 2.2), Ink::Pin);
    let (name, size) = label.0[0];
    assert!(name.y + size / 2.0 <= at.y - high / 2.0, "{name:?} {size} over {at:?} {high}");
}

/// Frames of the drawing area of `se` with the grey elements `under` (each of the base form) and
/// the pointer events `events`, one per frame: what the editor was asked for them.
fn ghost_frames(se: &mut SymbolEditor, under: &[Prim], events: &[egui::Event]) -> Option<(openecraft_core::symbols::layers::Element, bool)> {
    let ctx = egui::Context::default();
    let sources: Vec<Option<openecraft_core::symbols::layers::Element>> = (0..under.len()).map(|index| Some(openecraft_core::symbols::layers::Element { layer: String::new(), id: String::new(), index })).collect();
    let mut u = UserSymbol::default();
    let mut asked = None;
    for (n, e) in std::iter::once(None).chain(events.iter().cloned().map(Some)).enumerate() {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0))), time: Some(n as f64 * 0.05), events: e.into_iter().collect(), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| canvas(ui, se, &mut u, under, Some(Ghosts { sources: &sources, asked: &mut asked })));
        out.textures_delta.clear();
        if asked.is_some() {
            return asked;
        }
    }
    asked
}

#[test]
fn a_click_on_a_grey_element_only_chooses_it_and_a_drag_changes_it() {
    // Review P21 (R47.21, R58.14, R59.2): in a value or a variant a click on an element taken over
    // chooses it there (for its fields, Del and the menu) and changes nothing; the first real edit
    // – dragging it – makes it a change, moved at once.
    let line = Prim::Line { a: P { x: -60.0, y: 0.0 }, b: P { x: 60.0, y: 0.0 }, dashed: Default::default(), color: None, width: 0.0 };
    let mut se = SymbolEditor { row: family::Row::Variant("two_way".into()), ..Default::default() };
    let shapes = canvas_frame(&mut se, &mut UserSymbol::default(), std::slice::from_ref(&line), vec2(800.0, 600.0));
    // The zero point is the middle of the paper of the drawing area.
    let at = shapes.iter().find_map(|s| if let egui::Shape::Rect(r) = s { Some(r.rect.center()) } else { None }).unwrap() + se.pan;
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    let asked = ghost_frames(&mut se, std::slice::from_ref(&line), &[egui::Event::PointerMoved(at), button(true), button(false)]);
    assert_eq!(asked, None, "a click changes nothing");
    assert_eq!(se.ghost_pick.as_ref().map(|e| e.index), Some(0), "chosen");
    let mut se = SymbolEditor { row: family::Row::Variant("two_way".into()), ..Default::default() };
    let moved: Vec<egui::Event> = (1..8).map(|k| egui::Event::PointerMoved(at + vec2(4.0 * k as f32, 0.0))).collect();
    let events: Vec<egui::Event> = [egui::Event::PointerMoved(at), button(true)].into_iter().chain(moved).collect();
    let asked = ghost_frames(&mut se, std::slice::from_ref(&line), &events);
    assert_eq!(asked.map(|(e, change)| (e.index, change)), Some((0, true)), "a drag makes it a change");
    assert!(se.drag.is_some(), "moved at once");
}

#[test]
fn typing_into_a_new_text_replaces_its_placeholder() {
    // Review B13.12, found with the mouse (P22c): a text just set showed "Text" and typing
    // appended to it ("TextLampe") instead of replacing it.
    let ctx = egui::Context::default();
    let mut text = tr("Text").to_string();
    for frame in 0..4 {
        let events = if frame == 2 { vec![egui::Event::Text("Lampe".into())] } else { Vec::new() };
        let mut out = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
            text_with_variables(ui, &mut text, &[], frame == 0);
        });
        out.textures_delta.clear();
    }
    assert_eq!(text, "Lampe");
}

#[test]
fn snapping_to_the_grid_is_switched_off_and_on() {
    // B12.7: grid, snap and alignment lines are switches of the ribbon; without snapping a
    // point goes where the mouse is.
    let u = UserSymbol::default();
    let mut se = SymbolEditor { guides: false, snap: Some(1.0), ..SymbolEditor::default() };
    assert!(se.grid_snap, "on by default");
    let q = p(1.3, 2.6);
    assert_eq!(se.place(&u, q, &[]), p(1.0, 3.0));
    se.grid_snap = false;
    assert_eq!(se.place(&u, q, &[]), q);
}

#[test]
fn the_drawing_area_shows_the_texts_filled_in_and_the_elements_as_the_rules_make_them() {
    // B13.7: "2" instead of {count}, the element a rule moves where the rule puts it; a click meets it there.
    let text = Prim::Text { pos: p(0.0, 0.0), text: "{count}x".into(), size: 2.0, anchor: Anchor::Left, angle: None, color: None, valign: Default::default(), width_factor: 1.0 };
    let line = Prim::Line { a: p(0.0, 10.0), b: p(4.0, 10.0), dashed: Default::default(), color: None, width: 0.0 };
    let u = UserSymbol { prims: vec![text, line.clone()], ..Default::default() };
    let mut se = SymbolEditor { variables: [("count".to_string(), "2".to_string())].into(), ..Default::default() };
    se.unruled_2d = vec![(1, Prim::Line { a: p(20.0, 10.0), b: p(24.0, 10.0), dashed: Default::default(), color: None, width: 0.0 })];
    let seen = seen_prims(&se, &u);
    assert!(matches!(&seen[0], Prim::Text { text, .. } if text == "2x"), "{seen:?}");
    assert!(matches!(&u.prims[0], Prim::Text { text, .. } if text == "{count}x"), "the element keeps its expression");
    assert_eq!(hit_seen(&se, &u, p(22.0, 10.0), 0.5), Some(Hit::Prim(1)));
    assert_eq!(hit_seen(&se, &u, p(2.0, 10.0), 0.5), None);
    // Fill in variables off: the expression is drawn.
    se.preview.filled = false;
    assert!(matches!(&seen_prims(&se, &u)[0], Prim::Text { text, .. } if text == "{count}x"));
}

#[test]
fn a_chosen_text_is_framed_as_wide_as_it_is_shown() {
    // Mouse test P23: the frame of "{count}" shown as "2" was as wide as the expression.
    let text = Prim::Text { pos: p(0.0, 0.0), text: "{count}".into(), size: 2.0, anchor: Anchor::Left, angle: None, color: None, valign: Default::default(), width_factor: 1.0 };
    let u = UserSymbol { prims: vec![text], ..Default::default() };
    let mut se = SymbolEditor { variables: [("count".to_string(), "2".to_string())].into(), ..Default::default() };
    se.set_selection(vec![Hit::Prim(0)]);
    let shown = selection_frame(&se, &u).unwrap().width();
    se.preview.filled = false;
    assert!(shown < selection_frame(&se, &u).unwrap().width() / 3.0, "{shown}");
}

#[test]
fn choosing_an_element_ends_the_choice_of_the_zero_point() {
    // P22d: the zero point stayed chosen when an element of another layer was clicked in the structure.
    let mut se = SymbolEditor { zero_chosen: true, zero_pick: true, ..Default::default() };
    se.set_selection(Vec::new());
    assert!(se.zero_chosen);
    se.set_selection(vec![Hit::Prim(0)]);
    assert!(!se.zero_chosen && !se.zero_pick);
    // Mouse proof P24: a text drawn after a grey element was picked showed both properties.
    se.ghost_pick = Some(openecraft_core::symbols::layers::Element { layer: String::new(), id: String::new(), index: 4 });
    se.set_selection(vec![Hit::Prim(1)]);
    assert!(se.ghost_pick.is_none());
}

#[test]
fn the_symbol_editor_opens_in_a_window_of_its_own_where_windows_can_be() {
    // B24.1, U16: a window of its own as it opens; in the browser in the page; put back into the
    // main window it stays there until it opens again.
    let mut se = SymbolEditor { open: true, ..Default::default() };
    se.place_window(false);
    assert!(se.windowed);
    se.windowed = false;
    se.place_window(false);
    assert!(!se.windowed, "put back into the main window it stays there");
    se.open = false;
    se.place_window(false);
    se.open = true;
    se.place_window(true);
    assert!(!se.windowed, "the browser draws windows inside the page");
}

#[test]
fn the_handles_of_a_turned_text_turn_with_it() {
    // R61.9 (P23): the frame of a turned text turned with it, its grips stood at the corners of
    // the box around it. Now they stand at its corners and the middles of its sides, the turning
    // handle grows from the middle of its top side, and a grip pulled stretches it in its own box.
    use openecraft_core::geom::p;
    use openecraft_core::symbols::{Anchor, VAlign};
    let mut u = UserSymbol::default();
    u.prims.push(Prim::Text { pos: p(0.0, 0.0), text: "Lamp".into(), size: 3.0, anchor: Anchor::Center, angle: Some(30.0), color: None, valign: VAlign::Middle, width_factor: 1.0 });
    let mut se = SymbolEditor::default();
    se.set_selection(vec![Hit::Prim(0)]);
    let c = symlib::selection::outline(&u.prims[0]).unwrap();
    let h = handles(&se, &u, |q| pos2(q.x, q.y));
    for corner in c {
        assert!(h.grips.iter().any(|(_, s)| s.distance(pos2(corner.x, corner.y)) < 1e-3), "a grip at {corner:?}: {:?}", h.grips);
    }
    let top = (c[0] + c[1]) * 0.5;
    assert!(h.turn.is_some_and(|(_, b)| b.distance(pos2(top.x, top.y)) < 1e-3), "{:?}", h.turn);
    assert_eq!(h.grips.len(), 8, "every grip");
    // Pulled, it stretches in its own box: the grip at the middle of the top side twice as far
    // from the bottom side makes it twice as tall; it keeps its angle; pulled where it is, nothing.
    let from = symlib::selection::copy(&u, &se.selection());
    assert!(drawn::scale_turned(&mut u, &se.selection(), &from, ((0, -1), top), (false, false)));
    assert!(matches!(&u.prims[0], Prim::Text { size, .. } if (*size - 3.0).abs() < 1e-3), "{:?}", u.prims[0]);
    let bottom = (c[2] + c[3]) * 0.5;
    drawn::scale_turned(&mut u, &se.selection(), &from, ((0, -1), bottom + (top - bottom) * 2.0), (false, false));
    assert!(matches!(&u.prims[0], Prim::Text { size, angle: Some(a), .. } if (*size - 6.0).abs() < 1e-2 && (*a - 30.0).abs() < 1e-3), "{:?}", u.prims[0]);
}

#[test]
fn what_a_value_changes_is_taken_back_one_property_at_a_time() {
    // B3.10 (P25, found with the mouse): in the layer of a value a property changed had no way
    // back of its own, only the button that takes back everything the value changes on the body.
    use openecraft_core::families::{self, rules::Target, values};
    use openecraft_parts::rules as r;
    let mut prj = Project::default();
    let k = families::new_from(&mut prj, "switch", true).unwrap();
    let ctx = values::layer_context(&prj, &k, "push").expect("the layer of the push button");
    let t = Target::Body(1);
    let bodies = families::bodies_of(&prj, &k).len();
    let mut se = SymbolEditor::default();
    family::apply_family(&mut prj, &mut se, &k, family::Edit::Property(t.clone(), r::SIZE.into(), "95; 80; 8".into(), ctx.clone())).unwrap();
    family::apply_family(&mut prj, &mut se, &k, family::Edit::Property(t.clone(), r::AT.into(), "0; 4; 0".into(), ctx.clone())).unwrap();
    family::apply_family(&mut prj, &mut se, &k, family::Edit::Reset(t.clone(), r::SIZE.into(), ctx.clone())).unwrap();
    assert_eq!(values::in_context(&prj, &k, &t, r::SIZE, &ctx), None, "the size is as without the value again");
    assert!(values::in_context(&prj, &k, &t, r::AT, &ctx).is_some(), "the place stays changed");
    assert_eq!(families::bodies_of(&prj, &k).len(), bodies, "no second body");
}

/// Three small squares at x 0, 7 and 20, one below the other.
fn three_squares() -> UserSymbol {
    let square = |x: f32, y: f32| Prim::Poly { pts: vec![p(x, y), p(x + 2.0, y), p(x + 2.0, y + 2.0), p(x, y + 2.0)], closed: true, fill: false, color: None, width: 0.0, dashed: Default::default(), paint: Default::default() };
    UserSymbol { prims: vec![square(0.0, 0.0), square(7.0, 5.0), square(20.0, 10.0)], ..Default::default() }
}

#[test]
fn several_elements_are_aligned_to_the_first_chosen_and_distributed_evenly() {
    // G6 (upstream #1434): Align and Distribute of the menu of the drawing area.
    let left = |u: &UserSymbol, i: usize| symlib::hit_bounds(u, Hit::Prim(i)).map(|b| b.min.x).unwrap_or_default();
    let mut u = three_squares();
    let mut se = SymbolEditor::default();
    se.set_selection(vec![Hit::Prim(1), Hit::Prim(0), Hit::Prim(2)]);
    align_selection(&se, &mut u, symlib::Align::Left);
    assert_eq!([left(&u, 0), left(&u, 1), left(&u, 2)], [7.0, 7.0, 7.0], "all to the left edge of the one chosen first");
    let mut u = three_squares();
    distribute_selection(&se, &mut u, false, false);
    assert_eq!([left(&u, 0), left(&u, 1), left(&u, 2)], [0.0, 10.0, 20.0], "the middle one in the middle, the outer ones stay");
    // Distribute needs three, Align two: the rows are offered from then on (menu `align_menus`).
    assert_eq!((ALIGNS.len(), DISTRIBUTES.len()), (6, 4));
}

#[test]
fn an_arrow_at_the_edge_points_to_a_selection_outside_the_view() {
    // O12 (concept 0.7, R45.1).
    let rect = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0));
    let inside = egui::Rect::from_min_size(pos2(100.0, 100.0), vec2(20.0, 20.0));
    assert!(edge_arrow(rect, inside).is_none(), "seen: no arrow");
    let right = egui::Rect::from_min_size(pos2(900.0, 140.0), vec2(20.0, 20.0));
    let (at, dir) = edge_arrow(rect, right).expect("an arrow");
    assert!((at.x - 386.0).abs() < 0.5 && dir.x > 0.9, "{at:?} {dir:?}");
    let above = egui::Rect::from_min_size(pos2(190.0, -500.0), vec2(20.0, 20.0));
    let (at, dir) = edge_arrow(rect, above).expect("an arrow");
    assert!((at.y - 14.0).abs() < 0.5 && dir.y < -0.9, "{at:?} {dir:?}");
}
