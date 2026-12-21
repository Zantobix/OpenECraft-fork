use super::*;

#[test]
fn every_command_is_in_the_table_once_with_its_own_key() {
    // B12: one table for menus, keys and the list of the keys.
    for (k, d) in COMMANDS.iter().enumerate() {
        assert!(COMMANDS[k + 1..].iter().all(|o| o.cmd != d.cmd && o.id != d.id), "{}", d.id);
        if let Some(key) = d.key {
            assert!(COMMANDS[k + 1..].iter().all(|o| o.key != Some(key)), "{} shares its key", d.id);
        }
        assert!(d.id.chars().all(|c| c.is_ascii_lowercase() || c == '_'));
    }
    assert_eq!(def(ElementCmd::Delete).key, Some(KeyboardShortcut::new(Modifiers::NONE, Key::Delete)));
}

#[test]
fn the_commands_on_an_element_are_the_same_in_2d_and_3d() {
    // B8.1, R53.16: what is done with an element is offered in both views alike; what one view
    // lacks stands there greyed with a reason.
    for d in COMMANDS.iter().filter(|d| d.on_element) {
        assert!(d.missing(false).is_none() && d.missing(true).is_none(), "{}", d.id);
    }
    assert!(def(ElementCmd::ToCurve).missing(true).is_some());
    // B13.8: the 3D view chooses several bodies too, Select all included.
    assert!(def(ElementCmd::SelectAll).missing(false).is_none() && def(ElementCmd::SelectAll).missing(true).is_none());
}

#[test]
fn keys_pressed_and_the_clipboard_events_name_their_commands() {
    let events = [
        egui::Event::Key { key: Key::D, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND },
        egui::Event::Copy,
        egui::Event::Key { key: Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE },
    ];
    assert_eq!(pressed_in(&events), [ElementCmd::Duplicate, ElementCmd::Delete, ElementCmd::Copy]);
}

#[test]
fn a_bracket_with_shift_or_altgr_still_moves_up_and_down() {
    let key = |key, modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    let alt_gr = Modifiers { alt: true, ctrl: true, command: true, ..Default::default() };
    assert_eq!(pressed_in(&[key(Key::CloseBracket, alt_gr)]), [ElementCmd::Up]);
    assert_eq!(pressed_in(&[key(Key::OpenBracket, Modifiers::COMMAND | Modifiers::SHIFT)]), [ElementCmd::Down]);
    assert!(pressed_in(&[key(Key::D, Modifiers::COMMAND | Modifiers::SHIFT)]).is_empty());
}

#[test]
fn belonging_has_one_title_per_level_in_both_views() {
    // R48.14: Advanced "Belongs to", Expert "Visible when" (a rule), the same in 2D and 3D.
    assert_eq!(belonging(false).0, "Belongs to");
    assert_eq!(belonging(true).0, "Visible when");
}

/// The key `key` pressed without a modifier, as the drawing area gets it.
fn press(key: Key) -> Vec<egui::Event> {
    vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]
}

#[test]
fn the_keys_of_the_tools_are_one_table_for_2d_and_3d() {
    // B13 (R36.9, concept v2 4.12): M takes the tool Move in 3D and the rectangle in 2D, V or
    // Esc go back to choosing in 3D, O picks the zero point in both; with Ctrl nothing.
    assert_eq!(tool_pressed(&press(Key::M), true), Some(KeyTool::Move));
    assert_eq!(tool_pressed(&press(Key::M), false), Some(KeyTool::Draw(SymTool::Rect)));
    assert_eq!(tool_pressed(&press(Key::V), true), Some(KeyTool::Draw(SymTool::Select)));
    assert_eq!(tool_pressed(&press(Key::Escape), true), Some(KeyTool::Draw(SymTool::Select)));
    assert_eq!(tool_pressed(&press(Key::Escape), false), None, "Esc ends a curve in 2D");
    assert_eq!(tool_pressed(&press(Key::O), false), Some(KeyTool::Zero));
    assert_eq!(tool_pressed(&press(Key::O), true), Some(KeyTool::Zero));
    assert_eq!(tool_pressed(&press(Key::A), true), None);
    let ctrl = vec![egui::Event::Key { key: Key::M, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND }];
    assert_eq!(tool_pressed(&ctrl, true), None);
    assert_eq!(SymTool::Line.key(), Some("\\"));
    assert_eq!(tool_key(KeyTool::Move, true), Some("M"));
    // In a view every key picks one tool.
    for three_d in [false, true] {
        let keys: Vec<Key> = TOOL_KEYS.iter().filter(|k| if three_d { k.in_3d } else { k.in_2d }).map(|k| k.key).collect();
        assert!(keys.iter().enumerate().all(|(i, k)| !keys[i + 1..].contains(k)), "{keys:?}");
    }
}
