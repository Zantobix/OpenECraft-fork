//! Walls of a level in the Buildings pane: walls drawn with two clicks in the site plan
//! (along x or z, on a 50 mm grid, with their thickness), doors, windows and wall
//! penetrations put into a wall with a click, rooms and outdoor areas made with a click
//! inside the walls, and the rooms of a level turned into walls
//! (`openecraft_core::panel::walls`).

use crate::panel_ui::site_plan;
use egui::{RichText, Stroke};
use openecraft_core::model::Project;
use openecraft_core::panel::{self, buildings as bld, walls, Opening, OpeningExt, Swing};
use openecraft_i18n::{tr, tr_fmt};

/// What a click of the walls tools changes, run as a step of the Buildings pane
/// ([`super::buildings_ui::Step::Walls`]) through an operation.
#[derive(Clone, Debug)]
pub enum WallEdit {
    /// The rooms of the level with outlines of their own turned into walls.
    FromRooms(u64),
    /// A wall on the level from `a` to `b`; an area the walls close in then is a room.
    Wall { level: u64, a: [f32; 2], b: [f32; 2], thickness: f32 },
    /// A door, window or penetration into the wall at `at` along it, opening to the left side or not.
    Opening { level: u64, wall: u64, opening: Opening, at: f32, left: bool },
    /// A room or outdoor area named `name` round the point `at`.
    Space { level: u64, name: String, at: [f32; 2], outdoor: bool },
}

impl WallEdit {
    /// The name of its undo step.
    pub fn command(&self) -> &'static str {
        match self {
            WallEdit::FromRooms(_) => "walls_from_rooms",
            WallEdit::Wall { .. } => "add_wall",
            WallEdit::Opening { .. } => "add_opening",
            WallEdit::Space { .. } => "add_space",
        }
    }

    /// Makes the change in the project.
    pub fn apply(&self, prj: &mut Project) -> Result<(), String> {
        match self {
            WallEdit::FromRooms(level) => walls::walls_from_rooms(prj, *level).map(|_| ()),
            WallEdit::Wall { level, a, b, thickness } => {
                walls::add_wall(prj, *level, *a, *b, *thickness)?;
                walls::close_areas(prj, *level).map(|_| ())
            }
            WallEdit::Opening { level, wall, opening, at, left } => walls::add_opening(prj, *level, *wall, *opening, Some(*at), None, None, Swing::LeftIn, *left).map(|_| ()),
            WallEdit::Space { level, name, at, outdoor } => walls::add_space(prj, *level, name, Some(*at), None, *outdoor).map(|_| ()),
        }
    }
}

/// What clicks in the site plan do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tool {
    #[default]
    None,
    /// Two clicks: the ends of the axis of a wall.
    Wall,
    /// A click on a wall: an opening there.
    Opening(Opening),
    /// A click inside the walls: a room, or an outdoor area.
    Room { outdoor: bool },
}

pub struct WallsUi {
    tool: Tool,
    thickness: f32,
    /// The first end of the wall being drawn (building floor plan).
    first: Option<[f32; 2]>,
    status: String,
}

impl Default for WallsUi {
    fn default() -> Self {
        WallsUi { tool: Tool::None, thickness: walls::OUTER_WALL, first: None, status: String::new() }
    }
}

/// Grid the ends of walls snap to, mm.
const GRID: f32 = 50.0;

fn snap(v: f32) -> f32 {
    (v / GRID).round() * GRID
}

impl WallsUi {
    /// Clicks in the site plan are for this.
    pub fn picking(&self) -> bool {
        self.tool != Tool::None
    }

    pub fn stop(&mut self) {
        self.tool = Tool::None;
        self.first = None;
    }

    /// The tools, the thickness of new walls and turning the rooms into walls; `true` when
    /// the level is to be opened in the floor plan of the panel layout to draw it there.
    pub fn section(&mut self, ui: &mut egui::Ui, prj: &Project, level: u64, steps: &mut Vec<WallEdit>) -> bool {
        ui.label(RichText::new(tr("Walls and rooms")).strong());
        let open = ui.button(tr("Draw the level in the floor plan")).on_hover_text(tr("Opens the floor plan of this level in the middle, large: draw outer and inner walls there (Layout space › Draw walls, Inner walls), doors and windows with a click on a wall; an area the walls close in becomes a room")).clicked();
        ui.horizontal_wrapped(|ui| {
            let mut tool = |ui: &mut egui::Ui, t: Tool, name: &str, tip: &str| {
                if ui.selectable_label(self.tool == t, name).on_hover_text(tip).clicked() {
                    self.tool = if self.tool == t { Tool::None } else { t };
                    self.first = None;
                }
            };
            tool(ui, Tool::Wall, tr("Wall"), tr("Two clicks in the site plan: the ends of the axis of a wall (along x or z, on a 50 mm grid)"));
            tool(ui, Tool::Opening(Opening::Door), tr("Door / gate"), tr("A click on a wall: a door there, opening into the side clicked; on a garden fence a gate"));
            tool(ui, Tool::Opening(Opening::Window), tr("Window"), tr("A click on a wall: a window there"));
            tool(ui, Tool::Opening(Opening::Penetration), tr("Wall penetration"), tr("A click on a wall: a wall penetration there"));
            tool(ui, Tool::Room { outdoor: false }, tr("Room"), tr("A click inside the walls: the area they close in becomes a room (it follows the walls)"));
            tool(ui, Tool::Room { outdoor: true }, tr("Outdoor area"), tr("A click inside the walls: the area they close in becomes an outdoor area"));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Thickness of new walls"));
            // Typed in or one of the usual ones (outer and inner walls differ only in it).
            openecraft_canvas::panel_ui::thickness_picker(ui, "pane", &mut self.thickness);
            let has_rooms = bld::rooms_on(&prj.layout, level).iter().any(|&ri| prj.layout.enclosures[ri].space == 0 && !prj.layout.enclosures[ri].outdoor);
            if ui.add_enabled(has_rooms, egui::Button::new(tr("Walls from rooms"))).on_hover_text(tr("Turns the rooms of this level that have outlines of their own into walls and rooms of the walls: one wall between neighbouring rooms, outer walls outside, a door entered in both rooms once")).clicked() {
                steps.push(WallEdit::FromRooms(level));
                self.status.clear();
            }
        });
        if let Some(lv) = bld::level_by_id(&prj.layout, level) {
            ui.weak(tr_fmt!("{} walls, {} rooms and outdoor areas drawn from walls", lv.walls.len(), lv.spaces.len()));
        }
        if !self.status.is_empty() {
            ui.weak(self.status.as_str());
        }
        open
    }

    /// The walls of level `level` of building `bi` over the site plan drawn in `size`, and
    /// the clicks on it.
    pub fn overlay(&mut self, ui: &egui::Ui, prj: &Project, (resp, size): (&egui::Response, egui::Rect), (bi, level): (usize, u64), steps: &mut Vec<WallEdit>) {
        let plan = site_plan::level_plan(prj, bi, level);
        let frame = site_plan::frame(size, prj, &plan);
        let Some(b) = prj.layout.buildings.get(bi) else { return };
        let bp = bld::building_pose(b);
        let to_screen = |q: [f32; 2]| {
            let v = bp.apply([q[0], 0.0, q[1]]);
            frame.at([v[0], v[2]])
        };
        let painter = ui.painter_at(size);
        let color = ui.visuals().selection.stroke.color;
        if let Some(lv) = bld::level_by_id(&prj.layout, level) {
            for w in &lv.walls {
                let h = w.thickness / 2.0;
                let c = [w.at(0.0, h), w.at(w.length(), h), w.at(w.length(), -h), w.at(0.0, -h)].map(to_screen);
                painter.add(egui::Shape::convex_polygon(c.to_vec(), ui.visuals().weak_text_color().gamma_multiply(0.35), Stroke::new(1.0, ui.visuals().text_color())));
                for o in &w.openings {
                    let (a, z) = (to_screen(w.at(o.at, 0.0)), to_screen(w.at(o.at + o.width, 0.0)));
                    painter.line_segment([a, z], Stroke::new(3.0, color));
                }
            }
            // The corner pieces of walls meeting at an angle (R7.6).
            if lv.walls.iter().any(openecraft_core::model::panel::BuildingWall::slanted) {
                for c in openecraft_core::panel::walls::joints(&lv.walls) {
                    painter.add(egui::Shape::convex_polygon(c.map(to_screen).to_vec(), ui.visuals().weak_text_color().gamma_multiply(0.35), Stroke::NONE));
                }
            }
        }
        if !self.picking() {
            return;
        }
        let to_building = |p: egui::Pos2| {
            let q = frame.plant(p);
            let v = bp.local([q[0], 0.0, q[1]]);
            [v[0], v[2]]
        };
        let pointer = resp.hover_pos().map(to_building);
        // The wall being drawn: from its first end to the pointer, along x or z.
        if let (Tool::Wall, Some(a), Some(q)) = (self.tool, self.first, pointer) {
            let b = straight(a, [snap(q[0]), snap(q[1])]);
            painter.line_segment([to_screen(a), to_screen(b)], Stroke::new(2.0, color));
        }
        let hint = match self.tool {
            Tool::Wall if self.first.is_some() => tr("Click the other end of the wall · Esc: stop"),
            Tool::Wall => tr("Click the first end of the wall"),
            Tool::Opening(_) => tr("Click on a wall"),
            Tool::Room { .. } => tr("Click inside the walls"),
            Tool::None => "",
        };
        painter.text(size.left_top() + egui::vec2(8.0, 8.0), egui::Align2::LEFT_TOP, hint, egui::FontId::proportional(12.0), color);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.stop();
            return;
        }
        let Some(q) = resp.interact_pointer_pos().filter(|_| resp.clicked()).map(to_building) else { return };
        self.click(prj, level, q, steps);
    }

    /// A click at `q` of the building's floor plan with the tool chosen.
    fn click(&mut self, prj: &Project, level: u64, q: [f32; 2], steps: &mut Vec<WallEdit>) {
        match self.tool {
            Tool::None => {}
            Tool::Wall => {
                let q = [snap(q[0]), snap(q[1])];
                match self.first.take() {
                    None => self.first = Some(q),
                    Some(a) => {
                        let b = straight(a, q);
                        steps.push(WallEdit::Wall { level, a, b, thickness: self.thickness });
                        // The next wall starts where this one ends.
                        self.first = Some(b);
                        self.status = tr("Wall added").to_string();
                    }
                }
            }
            Tool::Opening(opening) => {
                let Some((w, u, left)) = wall_at(prj, level, q) else {
                    self.status = tr("Click on a wall").to_string();
                    return;
                };
                let width = opening.size().0;
                steps.push(WallEdit::Opening { level, wall: w, opening, at: (u - width / 2.0).max(0.0), left });
                self.status = tr_fmt!("{} added", tr(opening.title()));
            }
            Tool::Room { outdoor } => {
                let name = panel::free_name(&prj.layout, if outdoor { "+OUT" } else { "+ROOM" });
                self.status = tr_fmt!("Room {} added: rename it in its properties", name);
                steps.push(WallEdit::Space { level, name, at: q, outdoor });
            }
        }
    }
}

/// `b` moved so that the wall from `a` runs along x or z (the longer of both).
fn straight(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    if (b[0] - a[0]).abs() >= (b[1] - a[1]).abs() { [b[0], a[1]] } else { [a[0], b[1]] }
}

/// The wall of level `level` under point `q` (or within 200 mm of it): its id, the place
/// along its axis and whether `q` is on its left side.
fn wall_at(prj: &Project, level: u64, q: [f32; 2]) -> Option<(u64, f32, bool)> {
    let lv = bld::level_by_id(&prj.layout, level)?;
    lv.walls
        .iter()
        .filter_map(|w| {
            let (d, n) = (w.dir(), w.left());
            let rel = [q[0] - w.a[0], q[1] - w.a[1]];
            let u = rel[0] * d[0] + rel[1] * d[1];
            let off = rel[0] * n[0] + rel[1] * n[1];
            (u >= 0.0 && u <= w.length() && off.abs() <= w.thickness / 2.0 + 200.0).then_some((off.abs(), w.id, u, off >= 0.0))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id, u, left)| (id, u, left))
}

#[cfg(test)]
mod tests;
