//! The menu of the grid of the drawing area (B14, B12.7).

use super::*;

/// The menu of the grid, the same in 2D and 3D (B14): the step of dragging, the arrow keys
/// and the grid, and whether the grid is drawn; `now` is the step the drawing area takes
/// now. What only a drawing has (the alignment lines, the grid of the connection points)
/// is offered there only (`drawing`).
pub fn grid_menu(ui: &mut egui::Ui, se: &mut SymbolEditor, now: f32, drawing: bool) {
    ui.menu_button(tr_fmt!("Grid {} mm", now), |ui| {
        ui.checkbox(&mut se.canvas.grid, tr("Show grid"));
        ui.separator();
        ui.radio_value(&mut se.snap, None, tr("Automatic (by the zoom)"));
        for step in SNAPS {
            ui.radio_value(&mut se.snap, Some(step), format!("{step} mm"));
        }
        if drawing {
            ui.separator();
            ui.checkbox(&mut se.grid_snap, tr("Snap to the grid")).on_hover_text(tr("Points go in steps of the grid; switched off, they go where the mouse is"));
            ui.checkbox(&mut se.guides, tr("Alignment lines")).on_hover_text(tr("Points line up with the ends, corners and centres of the other elements"));
            ui.weak(tr("Connection points stay on the 4 mm grid"));
        }
    });
}
