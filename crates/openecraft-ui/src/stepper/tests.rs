use super::*;

#[test]
fn a_step_stays_between_the_smallest_and_the_largest_number() {
    assert_eq!(step(1, (1, 4), true), 2);
    assert_eq!(step(4, (1, 4), true), 4);
    assert_eq!(step(1, (1, 4), false), 1);
    assert_eq!(step(0, (2, 4), false), 2);
}

#[test]
fn a_dragged_number_changes_slowly() {
    // Review R33.1: at most one step per 30 points dragged, not at once to the largest.
    const { assert!(DRAG_SPEED * 30.0 <= 1.0) };
}

/// Clicks `times` times on the arrow `up` (or down) of a field of `n` in `range`; gives
/// the number after each click.
fn clicks(mut n: u32, range: (u32, u32), up: bool, times: usize) -> Vec<u32> {
    use egui::{Event, PointerButton, RawInput};
    let ctx = egui::Context::default();
    let mut frame = |events: Vec<Event>, n: &mut u32| -> [egui::Rect; 2] {
        let input = RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 100.0))), events, ..Default::default() };
        let mut rects = [egui::Rect::NOTHING; 2];
        ctx.run_ui(input, |ui| rects = field(ui, n, range).1).textures_delta.clear();
        rects
    };
    let rects = frame(Vec::new(), &mut n);
    let at = rects[usize::from(!up)].center();
    let press = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    let mut out = Vec::new();
    for _ in 0..times {
        frame(vec![Event::PointerMoved(at)], &mut n);
        frame(vec![press(true)], &mut n);
        frame(vec![press(false)], &mut n);
        frame(Vec::new(), &mut n);
        out.push(n);
    }
    out
}

#[test]
fn an_arrow_at_its_end_does_not_go_back_and_forth() {
    // Review R34.18 (video): clicking down at the smallest number went 2, 1, 2, 1 …
    assert_eq!(clicks(3, (1, 4), false, 4), vec![2, 1, 1, 1]);
    assert_eq!(clicks(2, (1, 4), true, 4), vec![3, 4, 4, 4]);
}
