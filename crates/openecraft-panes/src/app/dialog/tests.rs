use super::*;
use crate::app::settings_ui::Node;

#[test]
fn kept_dialogs_read_back_from_their_keys() {
    let all = [
        Kept::Settings(Node::Startup),
        Kept::Settings(Node::WireNumbering),
        Kept::ProjectProperties,
        Kept::SectionProperties(42),
        Kept::DeviceNumbering,
        Kept::RenumberPages,
        Kept::ProjectMaintenance,
    ];
    for k in all {
        assert_eq!(Kept::parse(&k.key()), Some(k), "{}", k.key());
    }
    for n in Node::PROJECT.into_iter().chain(Node::USER) {
        assert_eq!(Node::from_key(n.key()), Some(n));
    }
}

#[test]
fn unknown_kept_dialogs_are_left_out() {
    let keys = ["project_properties", "a_dialog_of_a_later_version", "settings:nowhere", "section_properties:x", "project_properties:1", "device_numbering", "project_properties"].map(String::from);
    assert_eq!(Kept::restored(&keys), [Kept::ProjectProperties, Kept::DeviceNumbering]);
}

#[test]
fn a_window_with_entries_asks_before_it_closes_and_one_without_closes() {
    // Review R53.15, B18.2: Apply / Discard / Keep editing for every window.
    assert_eq!(on_close(false), Some(Framed::Closed));
    assert_eq!(on_close(true), None);
    assert_eq!(answered(Closing::Apply, true), Framed::Applied);
    assert_eq!(answered(Closing::Apply, false), Framed::Open, "what cannot be applied stays open");
    assert_eq!(answered(Closing::Discard, true), Framed::Closed);
    assert_eq!(answered(Closing::KeepEditing, true), Framed::Open);
}

/// Runs a frame of `frame` with the keys `keys` pressed; what it asked for.
fn framed_with(ctx: &egui::Context, frame: impl Fn() -> Frame<'static>, keys: &[egui::Key]) -> Framed {
    let mut input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))), ..Default::default() };
    input.events = keys.iter().map(|k| egui::Event::Key { key: *k, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }).collect();
    let mut out = Framed::Open;
    ctx.run_ui(input, |ui| out = frame().show(ui.ctx(), |ui| { ui.label("body"); })).drop_without_applying_deltas();
    out
}

#[test]
fn esc_closes_a_window_without_entries_and_asks_in_one_with_entries() {
    let ctx = egui::Context::default();
    let plain = || Frame::new("t_plain", "Plain");
    assert_eq!(framed_with(&ctx, plain, &[]), Framed::Open);
    assert_eq!(framed_with(&ctx, plain, &[egui::Key::Escape]), Framed::Closed);
    let ctx = egui::Context::default();
    let edited = || Frame::new("t_edited", "Edited").apply("Create", true).entries(true);
    assert_eq!(framed_with(&ctx, edited, &[]), Framed::Open);
    // Esc asks instead of closing; the question stays until it is answered.
    assert_eq!(framed_with(&ctx, edited, &[egui::Key::Escape]), Framed::Open);
    assert!(ctx.data(|d| d.get_temp::<bool>(edited().window_id().with("asking"))).unwrap_or(false));
    assert_eq!(framed_with(&ctx, edited, &[]), Framed::Open);
    // Esc in the question keeps editing.
    assert_eq!(framed_with(&ctx, edited, &[egui::Key::Escape]), Framed::Open);
    assert!(!ctx.data(|d| d.get_temp::<bool>(edited().window_id().with("asking"))).unwrap_or(false));
}

#[test]
fn enter_applies_a_window_whose_entries_are_complete() {
    let ctx = egui::Context::default();
    assert_eq!(framed_with(&ctx, || Frame::new("t_enter", "E").apply("Create", true), &[egui::Key::Enter]), Framed::Applied);
    assert_eq!(framed_with(&ctx, || Frame::new("t_enter2", "E").apply("Create", false), &[egui::Key::Enter]), Framed::Open);
    assert_eq!(framed_with(&ctx, || Frame::new("t_enter3", "E").apply("Create", true).no_enter(), &[egui::Key::Enter]), Framed::Open);
}
