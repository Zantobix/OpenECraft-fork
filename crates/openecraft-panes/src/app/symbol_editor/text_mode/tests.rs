use super::*;

#[test]
fn shift_t_switches_text_mode_on_and_off_and_its_texts_are_moved_and_formatted() {
    // G10 (upstream #1385/#1417): Shift+T turns text mode on, again back to choosing.
    assert_eq!(after_toggle(SymTool::Select), SymTool::TextMode);
    assert_eq!(after_toggle(SymTool::Line), SymTool::TextMode);
    assert_eq!(after_toggle(SymTool::TextMode), SymTool::Select);
    let text = Prim::Text { pos: p(2.0, 3.0), text: "K1".into(), size: 2.0, anchor: Anchor::Left, angle: None, color: None, valign: Default::default(), width_factor: 1.0 };
    let line = Prim::Line { a: p(0.0, 0.0), b: p(5.0, 0.0), dashed: Default::default(), color: None, width: 0.0 };
    let mut u = UserSymbol { prims: vec![line, text], ..Default::default() };
    let mut host = SymbolTexts { inst: symbol_preview(&u.clone()), u: &mut u };
    let fields = host.fields();
    assert_eq!(fields.len(), 1, "only the text is a field of text mode, not the line");
    let id = fields[0].owner;
    assert_eq!(id, 1);
    let from = host.origin(id);
    host.place(id, from, p(4.0, 0.0));
    let kept = host.keep(id).expect("a text is kept for Discard");
    host.place(id, host.origin(id), p(1.0, 1.0));
    host.restore(id, &kept);
    assert!(matches!(&u.prims[1], Prim::Text { pos, .. } if pos.same(p(6.0, 3.0))), "moved, and Discard goes back to what was kept");
}
