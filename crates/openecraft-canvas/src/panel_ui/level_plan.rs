//! Floor plan of a level drawn from walls (`openecraft_core::panel::walls`): the walls
//! with their thickness, joined at corners and T-joints, their doors and windows, the
//! rooms and outdoor areas as areas with their names, the cabinets and the devices of
//! the installation. A wall is dragged across itself (the walls ending at it and the
//! rooms follow), new walls are drawn with clicks (one after the other), doors, windows
//! and wall penetrations are put into a wall with a click on the side they open to, and
//! a double-click into an area the walls close in makes it a room.

use super::{PanelUi, Tool};
use crate::commands::Cmd;
use crate::editor::Palette;
use crate::gestures::MouseAction;
use egui::{vec2, CursorIcon, Key, PointerButton, Pos2, Rect, Sense, Shape, Stroke};
use openecraft_core::geom::{p, P};
use openecraft_core::model::panel::BuildingWall;
use openecraft_core::model::Project;
use openecraft_core::panel::{self, buildings as bld, walls, Opening, OpeningExt, Swing};
use openecraft_i18n::{tr, tr_const, tr_fmt};

/// What is dragged in the floor plan of a level, the walls of the level before and
/// where the drag started; for a wall the whole layout before (its rooms and their
/// devices too: each step moves it from there, so that the devices do not creep along
/// the walls step by step, R11.6).
pub(super) struct LevelDrag {
    what: Dragged,
    before: Vec<BuildingWall>,
    start: P,
    layout: Option<Box<openecraft_core::model::panel::Layout>>,
    /// Where the pointer last took it (the target corner, or the offset of a wall): the
    /// walls are worked out again only when that changes, so a refused target does not
    /// flicker between frames (R16.15).
    last: Option<[f32; 2]>,
    /// A device dragged: the point of the plant the pointer was at and where the device
    /// would go there, on the plan of the building (R17.2), worked out when it moves.
    ghost: Option<([f32; 2], Option<[f32; 2]>)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Dragged {
    /// A wall, across itself.
    Wall(u64),
    /// A door, window or penetration along its wall, from its start `at`.
    Opening { id: u64, wall: u64, at: f32 },
    /// A device of the installation (its room and item): onto another wall or into
    /// another room when let go.
    Device { room: usize, item: u64 },
    /// A cabinet (the first of its line-up) in room `room`, from its place `x`, `z` (R10.4).
    Cabinet { room: usize, first: usize, x: f32, z: f32 },
    /// A corner of the walls (an anchor point of their paths, R13.4), from where it was.
    Anchor(P),
    /// An end of garden fences (R16.27), from where it was.
    FencePoint(P),
}

/// What the pen tool draws (R13.3): every kind is a path of straight pieces, drawn the
/// same way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PenKind {
    /// Walls in the thickness chosen.
    Wall,
    /// Walls glazed over their whole length (a window from the floor up).
    WindowFront,
    /// A garden fence (thin, low, bounding no room).
    Fence,
    /// A room boundary, no wall: closes a room with the walls (R16.10).
    Bound,
    /// A pillar: a click sets a square one as wide as the thickness chosen (R15.8).
    Pillar,
}

impl PenKind {
    pub fn title(self) -> &'static str {
        match self {
            PenKind::Wall => tr_const!("Wall"),
            PenKind::WindowFront => tr_const!("Window front"),
            PenKind::Fence => tr_const!("Garden fence"),
            PenKind::Bound => tr_const!("Room boundary"),
            PenKind::Pillar => tr_const!("Pillar"),
        }
    }
}

/// A choice of the kind of a wall drawn (R15.6), `now` chosen: the kind picked, if another.
/// (A wall becomes a window front or a room boundary, never a garden fence, R16.2; a room
/// boundary also a garden fence that closes in an area, R17.12.)
fn kind_picker(ui: &mut egui::Ui, now: PenKind) -> Option<PenKind> {
    let mut kind = now;
    let kinds: &[PenKind] = if matches!(now, PenKind::Bound | PenKind::Fence) { &[PenKind::Wall, PenKind::WindowFront, PenKind::Bound, PenKind::Fence] } else { &[PenKind::Wall, PenKind::WindowFront, PenKind::Bound] };
    ui.horizontal(|ui| {
        ui.label(tr("Kind")).on_hover_text(tr("What the path is: a wall, a window front, a room boundary or a garden fence"));
        egui::ComboBox::from_id_salt("pathkind").selected_text(tr(kind.title())).show_ui(ui, |ui| {
            for &k in kinds {
                ui.selectable_value(&mut kind, k, tr(k.title()));
            }
        });
    });
    (kind != now).then_some(kind)
}

/// A garden fence drawn on level `level` from `a` to `b`: on the grounds one that closes in
/// outdoor areas like a room boundary (R17.12; its id), on a level of a building one
/// standing free.
fn fence_path(prj: &mut Project, level: u64, a: [f32; 2], b: [f32; 2]) -> Result<Option<u64>, String> {
    if bld::is_grounds_level(&prj.layout, level) {
        walls::add_fence_path(prj, level, a, b).map(Some)
    } else {
        // (Onto the grounds, R19.16.)
        walls::grounds::fence_into_grounds(prj, level, a, b).map(|_| None)
    }
}

/// The length and angle of wall `w` (rows of a grid), set by dimension (R7.6): its end
/// moves, its start stays; for room boundaries and fences too (R19.8).
fn length_and_angle(ui: &mut egui::Ui, prj: &mut Project, level: u64, w: &BuildingWall) -> Result<(), String> {
    let (mut len, mut angle) = (w.length(), (w.b[1] - w.a[1]).atan2(w.b[0] - w.a[0]).to_degrees());
    ui.label(tr("Length"));
    let l = ui.add(egui::DragValue::new(&mut len).speed(10.0).range(panel::MIN_WALL..=100_000.0).clamp_existing_to_range(false).suffix(" mm").update_while_editing(false)).changed();
    ui.end_row();
    ui.label(tr("Angle")).on_hover_text(tr("0° along x, 90° along z; its end turns about its start"));
    let g = ui.add(egui::DragValue::new(&mut angle).speed(1.0).range(-360.0..=360.0).clamp_existing_to_range(false).max_decimals(1).suffix(" °").update_while_editing(false)).changed();
    ui.end_row();
    if l || g {
        let r = angle.to_radians();
        let to = [w.a[0] + len * r.cos(), w.a[1] + len * r.sin()];
        walls::set_wall(prj, level, w.id, None, Some(to), None, false)?;
    }
    Ok(())
}

/// The side of a new pillar, mm (R15.8).
const PILLAR: f32 = 300.0;

/// The readout beside the pointer while a piece is drawn (as in vector drawing programs):
/// its length, angle and the offsets along x and z.
pub(super) fn measure_label(a: P, b: P) -> String {
    let (dx, dz) = (b.x - a.x, b.y - a.y);
    let d = dx.hypot(dz);
    let angle = dz.atan2(dx).to_degrees();
    tr_fmt!("D: {} m\nAngle: {}°\ndX: {} mm  dZ: {} mm", openecraft_i18n::decimal(f64::from(d) / 1000.0, 3), openecraft_i18n::decimal(f64::from(angle), 1), format!("{dx:.0}"), format!("{dz:.0}"))
}

/// Point `a` is corner `c` (within a millimetre).
fn same(a: [f32; 2], c: P) -> bool {
    (a[0] - c.x).hypot(a[1] - c.y) <= 1.0
}

/// The anchor point of `anchors` within `tol` of `q`, the nearest.
fn anchor_at(anchors: &[[f32; 2]], q: P, tol: f32) -> Option<P> {
    anchors.iter().map(|a| (p(a[0], a[1]), (a[0] - q.x).hypot(a[1] - q.y))).filter(|a| a.1 <= tol).min_by(|a, b| a.1.total_cmp(&b.1)).map(|a| a.0)
}

/// The garden fence within `tol` of `q`.
fn fence_at(fences: &[BuildingWall], q: P, tol: f32) -> Option<u64> {
    fences
        .iter()
        .find(|f| {
            let (d, len) = (f.dir(), f.length());
            let rel = [q.x - f.a[0], q.y - f.a[1]];
            let u = (rel[0] * d[0] + rel[1] * d[1]).clamp(0.0, len);
            (rel[0] - d[0] * u).hypot(rel[1] - d[1] * u) <= f.thickness / 2.0 + tol
        })
        .map(|f| f.id)
}

/// The largest share of a drag (0 … 1, halved six times) that `apply` accepts on the
/// project as it was at the start (`reset`), if any (R16.19: a target refused stops the
/// drag where it still goes instead of jumping back).
fn farthest(prj: &mut Project, reset: &dyn Fn(&mut Project), apply: impl Fn(&mut Project, f32) -> bool) -> Option<f32> {
    let (mut lo, mut hi, mut best) = (0.0, 1.0, None);
    for _ in 0..6 {
        let mid = (lo + hi) / 2.0;
        reset(prj);
        if apply(prj, mid) {
            (lo, best) = (mid, Some(mid));
        } else {
            hi = mid;
        }
    }
    best
}

impl LevelDrag {
    fn wall(&self) -> Option<u64> {
        if let Dragged::Wall(id) = self.what { Some(id) } else { None }
    }
}

/// The door, window or penetration of wall `id` at `u` mm along it.
fn opening_at(walls: &[BuildingWall], id: u64, u: f32) -> Option<(u64, f32)> {
    // (The glass of a window front is no window of its own, R17.6.)
    walls.iter().find(|w| w.id == id && !w.glass)?.openings.iter().find(|o| u >= o.at && u <= o.at + o.width).map(|o| (o.id, o.at))
}

/// The door whose leaves sweep over point `q` (building floor plan, R10.5: a door is
/// picked by its leaf and swing too, not only in its wall): its id, its wall and start.
fn door_at(walls: &[BuildingWall], q: P) -> Option<(u64, u64, f32)> {
    walls.iter().find_map(|w| {
        let (len, h) = (w.length(), w.thickness / 2.0);
        w.openings.iter().filter(|o| o.opening == Opening::Door).find_map(|o| {
            let side = if o.left { w.left() } else { [-w.left()[0], -w.left()[1]] };
            let right = [side[1], -side[0]];
            let forward = right[0] * w.dir()[0] + right[1] * w.dir()[1] > 0.0;
            let (start, x) = if forward { (w.at(0.0, 0.0), o.at) } else { (w.at(len, 0.0), len - o.at - o.width) };
            let rel = [q.x - start[0], q.y - start[1]];
            let u = rel[0] * right[0] + rel[1] * right[1];
            // From the face it opens to, into the room.
            let into = rel[0] * side[0] + rel[1] * side[1] - h;
            let (lo, hi) = if o.swing.outward() { (-2.0 * h - o.width, -2.0 * h) } else { (0.0, o.width) };
            (u >= x && u <= x + o.width && into >= lo && into <= hi).then_some((o.id, w.id, o.at))
        })
    })
}

/// Pick distance on screen, px.
const PICK: f32 = 8.0;
/// Grid the ends of new walls and moved walls snap to, mm.
const SNAP: f32 = 10.0;
const GRID: f32 = 50.0;

/// The level of room `ei` when it is drawn from walls: its id and its building.
pub(super) fn wall_level(prj: &Project, ei: usize) -> Option<(u64, usize)> {
    let e = prj.layout.enclosures.get(ei).filter(|e| e.is_room())?;
    let (bi, li) = bld::find_level(&prj.layout, e.level)?;
    // (A room of the level, an outdoor area of the grounds too, also before any wall is
    // drawn there: R19.2.)
    (!prj.layout.buildings[bi].levels[li].walls.is_empty() || e.space != 0).then_some((e.level, bi))
}

/// The wall under point `q` (building floor plan), `pick` mm round it: its id, the place
/// along its axis and whether `q` is on its left side.
fn wall_at(walls: &[BuildingWall], q: P, pick: f32) -> Option<(u64, f32, bool)> {
    walls
        .iter()
        .filter_map(|w| {
            let (d, n) = (w.dir(), w.left());
            let rel = [q.x - w.a[0], q.y - w.a[1]];
            let u = rel[0] * d[0] + rel[1] * d[1];
            let off = rel[0] * n[0] + rel[1] * n[1];
            (u >= -pick && u <= w.length() + pick && off.abs() <= w.thickness / 2.0 + pick).then_some((off.abs(), w.id, u.clamp(0.0, w.length()), off >= 0.0))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id, u, left)| (id, u, left))
}

/// `b` moved for a wall from `a`: at any angle (R11.23), its length in steps of 10 mm,
/// along x or z on the grid when within 3° of them ([`straight`]); with `steps` (Shift
/// held) in steps of 15° (R7.6).
fn aimed(a: P, b: P, g: &Guides, tol: f32, steps: bool) -> P {
    let (dx, dz) = (b.x - a.x, b.y - a.y);
    let exact = dz.atan2(dx).to_degrees();
    let off_axis = (exact - (exact / 90.0).round() * 90.0).abs();
    if !steps && off_axis < 3.0 {
        return straight(a, b, g, tol);
    }
    let angle = if steps { (exact / 15.0).round() * 15.0 } else { exact };
    let len = (dx.hypot(dz) / 10.0).round() * 10.0;
    let r = angle.to_radians();
    p(a.x + len * r.cos(), a.y + len * r.sin())
}

/// `b` moved so that a wall from `a` runs along x or z, on the grid.
fn straight(a: P, b: P, g: &Guides, tol: f32) -> P {
    if (b.x - a.x).abs() >= (b.y - a.y).abs() { p(g.snap(0, b.x, tol), a.y) } else { p(a.x, g.snap(1, b.y, tol)) }
}

/// Where the ends of walls being drawn catch: the faces, axes and ends of the walls of the
/// level and of the level below (x, z of the building's floor plan), else the grid.
/// With the catch on the lines of the grid (R18.8): their spacing.
#[derive(Default)]
struct Guides([Vec<f32>; 2], Vec<P>, Option<f32>);

impl Guides {
    /// The guides of `walls`: their faces and axes when `flucht` (R18.8), their ends; with
    /// `grid` the lines of the grid that far apart too.
    fn of<'a>(walls: impl Iterator<Item = &'a BuildingWall>, flucht: bool, grid: Option<f32>) -> Self {
        let mut g = Guides { 2: grid, ..Guides::default() };
        for w in walls {
            let (lo, hi) = w.rect();
            if flucht {
                for k in 0..2 {
                    g.0[k].extend([lo[k], hi[k], (w.a[k] + w.b[k]) / 2.0]);
                }
            }
            g.1.extend([p(w.a[0], w.a[1]), p(w.b[0], w.b[1])]);
        }
        g
    }

    /// The line of the grid nearest to `v` within `tol`, with the grid caught on.
    fn grid_near(&self, v: f32, tol: f32) -> Option<f32> {
        self.2.map(|s| (v / s).round() * s).filter(|g| (g - v).abs() <= tol)
    }

    /// The end of a wall nearest to `q` within `tol`, if any: a wall drawn catches on it at
    /// whatever angle (R10.18).
    fn end_near(&self, q: P, tol: f32) -> Option<P> {
        self.1.iter().copied().filter(|e| (e.x - q.x).hypot(e.y - q.y) <= tol).min_by(|a, b| (a.x - q.x).hypot(a.y - q.y).total_cmp(&(b.x - q.x).hypot(b.y - q.y)))
    }

    /// The guide of coordinate `k` nearest to `v` within `tol`, if any.
    fn near(&self, k: usize, v: f32, tol: f32) -> Option<f32> {
        self.0[k].iter().copied().chain(self.grid_near(v, tol)).filter(|g| (g - v).abs() <= tol).min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs()))
    }

    /// Coordinate `k` (0 x, 1 z) at `v`: the nearest guide within `tol`, else on the grid.
    fn snap(&self, k: usize, v: f32, tol: f32) -> f32 {
        self.near(k, v, tol).unwrap_or((v / GRID).round() * GRID)
    }
}

/// The level of the building right below level `level` (the highest lower floor), if any.
/// The rooms and outdoor areas shown in the plan of level `level`: on a level of a
/// building its own and the outdoor areas of the grounds plan where they are (R19.15), not
/// those drawn the old way outside it (R18.13).
fn plan_rooms(layout: &openecraft_core::model::panel::Layout, level: u64) -> Vec<usize> {
    let grounds = bld::is_grounds_level(layout, level);
    bld::rooms_with_outdoor(layout, level).into_iter().filter(|&k| grounds || layout.enclosures[k].level == level || bld::is_grounds_level(layout, layout.enclosures[k].level)).collect()
}

/// Wall `id` of level `level` split at the walls across it (when any): the piece under
/// point `at`, which is moved alone (R18.3).
fn stretch_piece(prj: &mut Project, level: u64, id: u64, at: [f32; 2]) -> u64 {
    let Ok(made) = walls::split_wall(prj, level, id) else { return id };
    let lv = bld::level_by_id(&prj.layout, level);
    made.into_iter()
        .min_by(|x, y| {
            let d = |k: u64| lv.and_then(|l| l.walls.iter().find(|w| w.id == k)).map_or(f32::MAX, |w| openecraft_core::geom::dist_to_segment(p(at[0], at[1]), p(w.a[0], w.a[1]), p(w.b[0], w.b[1])));
            d(*x).total_cmp(&d(*y))
        })
        .unwrap_or(id)
}

fn level_below(prj: &Project, bi: usize, level: u64) -> Option<&openecraft_core::model::panel::Level> {
    let b = prj.layout.buildings.get(bi)?;
    let at = b.levels.iter().find(|l| l.id == level)?.elevation;
    b.levels.iter().filter(|l| l.elevation < at - 1.0).max_by(|a, b| a.elevation.total_cmp(&b.elevation))
}

impl PanelUi {
    #[allow(clippy::too_many_lines)]
    pub(super) fn level_view(&mut self, ui: &mut egui::Ui, prj: &mut Project, ei: usize, level: u64, bi: usize) {
        let pal = Palette::new(ui.visuals().dark_mode);
        // Garden fences drawn on a level of a building before go onto the grounds, where they
        // close in outdoor areas (R19.9, R19.16).
        if bld::level_by_id(&prj.layout, level).is_some_and(|l| !l.fences.is_empty()) && !bld::is_grounds_level(&prj.layout, level) {
            let n = walls::grounds::fences_into_grounds(prj);
            if n > 0 {
                self.status = tr_fmt!("{} garden fences moved onto the grounds plan, where they close in outdoor areas", n);
            }
        }
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        crate::editor::take_keys(ui, &resp);
        let rect = resp.rect;
        self.keep_centre(rect);
        let bp = bld::building_pose(&prj.layout.buildings[bi]);
        let poses = panel::site_poses(prj);
        // A point of room `k` in the building's floor plan.
        let in_building = |k: usize, q: [f32; 2]| {
            let v = bp.local(poses[k].apply([q[0], 0.0, q[1]]));
            [v[0], v[2]]
        };
        let lv = bld::level_by_id(&prj.layout, level).cloned().unwrap_or_default();
        // Rooms before the outdoor areas (picked first, R10.16).
        let mut rooms = plan_rooms(&prj.layout, level);
        // The rooms of the other buildings as high: devices go there too (R11.9).
        rooms.extend(bld::rooms_alongside(&prj.layout, level));
        rooms.sort_by_key(|&k| prj.layout.enclosures[k].outdoor);
        // Fit the walls into the view when it opens: the rooms of this level, not the
        // outdoor areas and the other buildings (R11.21).
        let mut pts: Vec<[f32; 2]> = lv.walls.iter().flat_map(|w| { let (a, b) = w.rect(); [a, b] }).collect();
        let own = |k: usize| { let e = &prj.layout.enclosures[k]; e.level == level && !e.outdoor };
        pts.extend(rooms.iter().copied().filter(|&k| own(k)).flat_map(|k| panel::outline(&prj.layout.enclosures[k]).into_iter().map(move |q| (k, q))).map(|(k, q)| in_building(k, q)));
        // An empty level: a field of 12 × 10 m to start in.
        let (lo, hi) = if pts.is_empty() { ([0.0, 0.0], [12000.0, 10000.0]) } else { panel::bounds(&pts) };
        if self.fit_pending && rect.width() > 100.0 && rect.height() > 100.0 {
            let margin = 800.0;
            let (w, h) = (hi[0] - lo[0] + 2.0 * margin, hi[1] - lo[1] + 2.0 * margin);
            self.zoom = ((rect.width() - 40.0) / w).min((rect.height() - 40.0) / h).max(0.002);
            self.offset = vec2((rect.width() - w * self.zoom) / 2.0 - (lo[0] - margin) * self.zoom, (rect.height() - h * self.zoom) / 2.0 - (lo[1] - margin) * self.zoom);
            self.fit_pending = false;
        }
        let gesture = openecraft_ui::nav::read(ui, &resp);
        self.offset += gesture.pan;
        if let (true, Some(at)) = (gesture.zooms(), gesture.at) {
            let before = self.s2w(rect, at);
            self.zoom = (self.zoom * gesture.zoom).clamp(0.002, 5.0);
            self.offset = at - rect.min - vec2(before.x, before.y) * self.zoom;
        }
        let mods = ui.input(|i| i.modifiers);
        let gestures = crate::gestures::get(ui.ctx());
        let panning = gestures.dragged(MouseAction::PanView, &resp, mods);
        if panning {
            self.offset += resp.drag_delta();
            self.level_drag = None;
        }
        let ptr = ui.input(|i| i.pointer.hover_pos()).filter(|q| rect.contains(*q));
        let plan = ptr.map(|s| self.s2w(rect, s));
        let pick = PICK / self.zoom;
        let hit_wall = plan.and_then(|q| wall_at(&lv.walls, q, pick));
        // The corners of the walls: the anchor points of their paths (R13.4).
        let corners = walls::anchors(&lv.walls);
        // The walls of the level below, shown faint: wall ends catch on them and on those of
        // this level (8 px).
        let below: Vec<BuildingWall> = level_below(prj, bi, level).map(|l| l.walls.clone()).unwrap_or_default();
        let guides = Guides::of(lv.walls.iter().chain(&below), self.snap_flucht, self.grid_catch());
        let snap_tol = 8.0 / self.zoom;
        // The room under the pointer (inside its outline); an outdoor area not inside a
        // building (it lies under them, R11.19).
        let room_at = |q: P| rooms.iter().copied().find(|&k| {
            let v = bp.apply([q.x, 0.0, q.y]);
            let l = poses[k].local(v);
            panel::inside_outline(&panel::outline(&prj.layout.enclosures[k]), [l[0], l[2]]) && !(prj.layout.enclosures[k].outdoor && bld::in_building(prj, &poses, [v[0], v[2]]))
        });
        let hit_room = plan.filter(|_| hit_wall.is_none()).and_then(room_at);
        // A point of the building's floor plan in the plan of room `k`.
        let to_room = |k: usize, q: P| {
            let l = poses[k].local(bp.apply([q.x, 0.0, q.y]));
            [l[0], l[2]]
        };
        // The cabinet under a point: its room and the cabinet (R10.4).
        let cabinet_fps: Vec<(usize, usize, Vec<[f32; 2]>)> = rooms.iter().flat_map(|&k| panel::cabinets_in(&prj.layout, k).into_iter().map(move |c| (k, c))).map(|(k, c)| (k, c, panel::footprint(prj, k, c).iter().map(|q| in_building(k, *q)).collect())).collect();
        let cabinet_at = |q: P| cabinet_fps.iter().find(|f| panel::inside_outline(&f.2, [q.x, q.y])).map(|f| (f.0, f.1));
        // The devices of the level where they are (building floor plan), to pick one, and
        // how near (px) a press has to be.
        // (Where their symbols are drawn: moved apart and in front of their wall.)
        let placed: Vec<_> = openecraft_core::installation::items_of_level(prj, &poses, level);
        let (off0, zoom0) = (self.offset, self.zoom);
        let shown = plan_symbols(&placed, &bp, |q| rect.min + off0 + vec2(q[0], q[1]) * zoom0, zoom0);
        let device_pick = 2.2 * symbol_scale(self.zoom);

        // Keyboard: Esc ends drawing, Delete removes the selected wall.
        if self.keys_active && !ui.ctx().egui_wants_keyboard_input() {
            let sc = crate::shortcuts::get(ui.ctx());
            let (esc, delete) = ui.input(|i| (i.key_pressed(Key::Escape), sc.cmd_pressed(i, Cmd::Delete)));
            let (enter, back) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Backspace)));
            if esc {
                if self.wall_points.is_empty() {
                    self.set_tool(Tool::Select);
                } else {
                    self.pen_end();
                }
            }
            // The pen tool (R13.4): Enter ends the path open, Backspace takes its last piece
            // back.
            if matches!(self.tool, Tool::Walls | Tool::InnerWalls) && !self.wall_points.is_empty() {
                // A length typed without clicking into a field (R15.10): Enter sets the next
                // wall that long towards the pointer.
                let typed: String = ui.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.clone()) } else { None }).collect());
                self.pen_typed.extend(typed.chars().filter(|c| c.is_ascii_digit() || matches!(c, ',' | '.')));
                let length = self.pen_typed.replace(',', ".").parse::<f32>().ok();
                if enter && length.is_some() {
                    let from = self.wall_points[self.wall_points.len() - 1];
                    let angle = plan.filter(|q| (q.x - from.x).hypot(q.y - from.y) > 1.0).map_or(self.wall_dim.1, |q| (q.y - from.y).atan2(q.x - from.x).to_degrees());
                    self.set_next_wall(prj, level, from, length.unwrap_or_default(), angle);
                    self.pen_typed.clear();
                } else if back && !self.pen_typed.is_empty() {
                    self.pen_typed.pop();
                } else if enter {
                    self.pen_end();
                } else if back {
                    match self.pen_undo.pop() {
                        Some((layout, from)) => {
                            prj.layout = *layout;
                            self.wall_points = vec![from];
                        }
                        None => self.pen_end(),
                    }
                }
            }
            if delete {
                if let Some(at) = self.level_anchor.take() {
                    self.status = match walls::remove_anchor(prj, level, [at.x, at.y]) {
                        Ok(_) => tr("Corner removed: the two walls are one now").to_string(),
                        Err(e) => e,
                    };
                } else if let Some(id) = self.level_fence.take() {
                    self.status = match walls::remove_fence(prj, level, id) {
                        Ok(()) => tr("Garden fence removed").to_string(),
                        Err(e) => e,
                    };
                }
            }
            // (Taken only when Delete is pressed: the selection stays otherwise.)
            if let Some(id) = self.level_opening.filter(|_| delete) {
                self.level_opening = None;
                self.status = match walls::remove_opening(prj, level, id) {
                    Ok(()) => tr("Door or window removed").to_string(),
                    Err(e) => e,
                };
            } else if let Some(id) = self.level_wall.filter(|_| delete) {
                self.status = self.remove_wall(prj, level, id);
            }
        }

        match self.tool.clone() {
            _ if gesture.touch => {}
            Tool::Walls | Tool::InnerWalls => {
                let thickness = self.wall_thickness.unwrap_or(walls::OUTER_WALL);
                if gestures.double_clicked(MouseAction::FinishByDoubleClick, &resp, mods) {
                    self.pen_end();
                } else if let (true, Some(q), PenKind::Pillar) = (resp.clicked_by(PointerButton::Primary), plan, self.pen_kind) {
                    // A pillar where clicked, square, on the grid (R15.8).
                    let t = self.wall_thickness.unwrap_or(PILLAR);
                    let c = p(guides.snap(0, q.x, snap_tol), guides.snap(1, q.y, snap_tol));
                    self.status = match walls::add_wall(prj, level, [c.x - t / 2.0, c.y], [c.x + t / 2.0, c.y], t) {
                        Ok(id) => {
                            self.level_wall = Some(id);
                            tr("Pillar set: its size is the wall thickness chosen under the plan").to_string()
                        }
                        Err(e) => e,
                    };
                } else if let (true, Some(q)) = (resp.clicked_by(PointerButton::Primary), plan) {
                    match self.wall_points.last().copied() {
                        None => {
                            let start = self.catch_end(&guides, q, snap_tol).unwrap_or_else(|| p(guides.snap(0, q.x, snap_tol), guides.snap(1, q.y, snap_tol)));
                            self.wall_points.push(start);
                            (self.pen_first, self.pen_undo) = (Some(start), Vec::new());
                        }
                        Some(a) => {
                            // A click on the first point closes the path (R13.4).
                            let close = self.pen_first.filter(|f| self.pen_undo.len() >= 2 && (f.x - q.x).hypot(f.y - q.y) <= 2.0 * snap_tol);
                            let b = close.or_else(|| self.catch_end(&guides, q, snap_tol)).unwrap_or_else(|| aimed(a, q, &guides, snap_tol, mods.shift));
                            let before = Box::new(prj.layout.clone());
                            let made = match self.pen_kind {
                                PenKind::Fence => fence_path(prj, level, [a.x, a.y], [b.x, b.y]),
                                PenKind::Bound => walls::add_bound(prj, level, [a.x, a.y], [b.x, b.y]).map(Some),
                                PenKind::WindowFront => walls::add_window_front(prj, level, [a.x, a.y], [b.x, b.y], thickness).map(Some),
                                _ => walls::add_wall(prj, level, [a.x, a.y], [b.x, b.y], thickness).map(Some),
                            };
                            if made.is_ok() {
                                self.pen_undo.push((before, a));
                            }
                            match made {
                                Ok(None) => {
                                    self.wall_points = vec![b];
                                    if close.is_some() {
                                        self.pen_end();
                                    }
                                }
                                // The next wall starts where this one ends.
                                Ok(Some(id)) => {
                                    self.wall_points = vec![b];
                                    if close.is_some() {
                                        self.pen_end();
                                    }
                                    self.level_wall = Some(id);
                                    // An area the walls close in now is a room; the devices
                                    // that went into it take its location (R16.25).
                                    let made = walls::close_areas(prj, level);
                                    openecraft_core::installation::retag_orphans(prj);
                                    match made {
                                        Ok(made) if !made.is_empty() => {
                                            self.enclosure = made[0];
                                            self.status = tr_fmt!("Room {} made from the walls round it: rename it in its properties", prj.layout.enclosures[made[0]].name);
                                        }
                                        Ok(_) => {}
                                        Err(e) => self.status = e,
                                    }
                                }
                                Err(e) => self.status = e,
                            }
                        }
                    }
                }
            }
            // Editing the paths (R15.6).
            Tool::AddAnchor => {
                if let (true, Some(q)) = (resp.clicked_by(PointerButton::Primary), plan) {
                    self.status = match wall_at(&lv.walls, q, pick) {
                        Some((id, u, _)) => {
                            let w = lv.walls.iter().find(|w| w.id == id).expect("wall hit");
                            match walls::add_anchor(prj, level, w.at(u, 0.0)) {
                                Ok(_) => tr("Corner added: drag it with the arrow").to_string(),
                                Err(e) => e,
                            }
                        }
                        None => tr("Click on a wall").to_string(),
                    };
                }
            }
            Tool::RemoveAnchor => {
                if let (true, Some(q)) = (resp.clicked_by(PointerButton::Primary), plan) {
                    self.status = match anchor_at(&corners, q, pick) {
                        Some(c) => match walls::remove_anchor(prj, level, [c.x, c.y]) {
                            Ok(_) => tr("Corner removed: the two walls are one now").to_string(),
                            Err(e) => e,
                        },
                        None => tr("Click on a corner of the walls").to_string(),
                    };
                }
            }
            Tool::SplitPath => {
                if let (true, Some(q)) = (resp.clicked_by(PointerButton::Primary), plan) {
                    self.status = match wall_at(&lv.walls, q, pick) {
                        Some((id, _, _)) => match walls::split_wall(prj, level, id) {
                            Ok(parts) => tr_fmt!("Wall split into {} walls", parts.len()),
                            Err(e) => e,
                        },
                        None => tr("Click on a wall").to_string(),
                    };
                }
            }
            Tool::Opening(opening) => {
                if let (true, Some(q)) = (resp.clicked_by(PointerButton::Primary), plan) {
                    match wall_at(&lv.walls, q, pick) {
                        Some((id, u, left)) => {
                            let width = opening.size().0;
                            self.status = match walls::add_opening(prj, level, id, opening, Some((u - width / 2.0).max(0.0)), None, None, Swing::LeftIn, left) {
                                Ok(_) => tr_fmt!("{} added", tr(opening.title())),
                                Err(e) => e,
                            };
                        }
                        None => self.status = tr("Click on a wall").to_string(),
                    }
                }
            }
            // A part of the installation menu: where the room is clicked, on its nearest
            // wall (a ceiling light on the ceiling).
            Tool::Accessory(part) => {
                if let (true, Some(q)) = (resp.clicked_by(PointerButton::Primary), plan) {
                    let v = bp.apply([q.x, 0.0, q.y]);
                    let at = [v[0], v[2]];
                    match openecraft_core::installation::host_room(prj, &rooms, &part, at) {
                        Some(room) => self.place_in_room(prj, room, &part, at, None),
                        None => self.status = tr("Click into a room of the level, near the wall the part goes on").to_string(),
                    }
                }
            }
            Tool::Select => {
                if resp.drag_started_by(PointerButton::Primary) {
                    let pressed = ui.input(|i| i.pointer.press_origin()).map(|s| self.s2w(rect, s));
                    // A device first (it stands at a wall), then a door or window, then the wall.
                    let at = ui.input(|i| i.pointer.press_origin());
                    let device = at.and_then(|s| (0..placed.len()).map(|k| (k, shown.2[k].distance(s))).filter(|d| d.1 <= device_pick).min_by(|a, b| a.1.total_cmp(&b.1)));
                    let what = if let Some((k, _)) = device {
                        Some(Dragged::Device { room: placed[k].room, item: placed[k].item })
                    } else if let Some(c) = pressed.and_then(|q| anchor_at(&walls::fence_points(&lv.fences), q, pick)).filter(|_| pressed.and_then(|q| anchor_at(&corners, q, pick)).is_none()) {
                        // An end of a garden fence (R16.27).
                        (self.level_wall, self.level_opening, self.level_anchor) = (None, None, None);
                        Some(Dragged::FencePoint(c))
                    } else if let Some(c) = pressed.and_then(|q| anchor_at(&corners, q, pick)) {
                        // A corner of the walls (direct selection, R13.4).
                        self.level_anchor = Some(c);
                        (self.level_wall, self.level_opening) = (None, None);
                        Some(Dragged::Anchor(c))
                    } else if let Some((id, wall, at)) = pressed.and_then(|q| door_at(&lv.walls, q)) {
                        self.level_opening = Some(id);
                        Some(Dragged::Opening { id, wall, at })
                    } else if let Some((room, c)) = pressed.and_then(cabinet_at) {
                        let first = panel::lineup_of(&prj.layout, c).first().copied().unwrap_or(c);
                        let place = panel::room_place(prj, first);
                        self.plan_cabinet = Some(first);
                        (self.level_wall, self.level_opening) = (None, None);
                        place.map(|pl| Dragged::Cabinet { room, first, x: pl.x, z: pl.z })
                    } else if let Some((id, u, _)) = pressed.and_then(|q| wall_at(&lv.walls, q, pick)) {
                        self.level_wall = Some(id);
                        self.level_wall_at = pressed.map(|q| [q.x, q.y]);
                        Some(opening_at(&lv.walls, id, u).map_or(Dragged::Wall(id), |(o, at)| Dragged::Opening { id: o, wall: id, at }))
                    } else {
                        None
                    };
                    self.level_drag = what.map(|what| LevelDrag { what, before: lv.walls.clone(), start: pressed.unwrap_or_default(), layout: matches!(what, Dragged::Wall(_) | Dragged::Anchor(_) | Dragged::FencePoint(_)).then(|| Box::new(prj.layout.clone())), last: None, ghost: None });
                }
                let pointer = ui.input(|i| i.pointer.interact_pos()).map(|s| self.s2w(rect, s));
                let mut retry = None;
                if let (Some(drag), Some(q)) = (&self.level_drag, pointer) {
                    match drag.what {
                        Dragged::Wall(id) => {
                            if let Some(w) = drag.before.iter().find(|w| w.id == id) {
                                let n = w.left();
                                // The axis on the grid: where it was, moved by the drag.
                                let axis = w.a[0] * n[0] + w.a[1] * n[1];
                                let mut offset = ((axis + (q.x - drag.start.x) * n[0] + (q.y - drag.start.y) * n[1]) / SNAP).round() * SNAP - axis;
                                // Its axis or a face catches on the walls of this level and the
                                // one below (R7.5).
                                let others = Guides::of(drag.before.iter().filter(|o| o.id != id).chain(&below), self.snap_flucht, self.grid_catch());
                                let k = if n[0].abs() > 0.5 { 0 } else { 1 };
                                let c = w.a[k] + offset * n[k];
                                let h = w.thickness / 2.0;
                                if let Some(d) = [c, c + h, c - h].into_iter().filter_map(|v| others.near(k, v, snap_tol).map(|g| g - v)).min_by(|a, b| a.abs().total_cmp(&b.abs())) {
                                    offset += d * n[k];
                                }
                                if drag.last != Some([offset, 0.0]) {
                                    retry = Some([offset, 0.0]);
                                    // From where the walls, rooms and devices were at the start of the drag.
                                    let reset = |prj: &mut Project| {
                                        if let Some(layout) = &drag.layout {
                                            prj.layout = (**layout).clone();
                                        } else if let Some((b, l)) = bld::find_level(&prj.layout, level) {
                                            prj.layout.buildings[b].levels[l].walls = drag.before.clone();
                                        }
                                    };
                                    reset(prj);
                                    // The stretch between the walls across it alone, they follow
                                    // (R18.3); with Alt the whole straight wall (R17.4).
                                    let (alt, at) = (mods.alt, [drag.start.x, drag.start.y]);
                                    let moved = std::cell::Cell::new(id);
                                    let mover = |prj: &mut Project, _: u64, _: u64, by: f32| -> Result<f32, String> {
                                        if alt {
                                            return walls::move_wall(prj, level, id, by);
                                        }
                                        let piece = stretch_piece(prj, level, id, at);
                                        moved.set(piece);
                                        walls::move_stretch(prj, level, piece, by)
                                    };
                                    self.status = match mover(prj, level, id, offset) {
                                        Ok(done) if (done - offset).abs() > 0.5 => tr_fmt!("Wall moved by {} mm: it stops before the room beside it would be narrower than {} mm", format!("{done:.0}"), format!("{:.0}", walls::MIN_ROOM)),
                                        Ok(done) => tr_fmt!("Wall moved by {} mm", format!("{done:.0}")),
                                        Err(e) => {
                                            // As far towards it as it goes (R16.19), not back to the start.
                                            let best = farthest(prj, &reset, |prj, f| mover(prj, level, id, (offset * f / SNAP).round() * SNAP).is_ok());
                                            reset(prj);
                                            if let Some(f) = best {
                                                let _ = mover(prj, level, id, (offset * f / SNAP).round() * SNAP);
                                            } else {
                                                let _ = walls::sync(prj, level);
                                            }
                                            e
                                        }
                                    };
                                    // The piece moved stays chosen.
                                    self.level_wall = Some(moved.get());
                                }
                            }
                        }
                        Dragged::Opening { id, wall, at } => {
                            // Onto another wall under the pointer: it goes over to it (centred
                            // on the pointer there), and is dragged along that one from then on.
                            let width = walls::wall_opening(prj, level, id).map(|(_, o)| o.width).unwrap_or(0.0);
                            let on_own = lv.walls.iter().filter(|w| w.id == wall).any(|w| wall_at(std::slice::from_ref(w), q, pick).is_some());
                            let other = wall_at(&lv.walls, q, pick).filter(|h| h.0 != wall && !on_own);
                            if let Some((to, u, _)) = other {
                                let start = ((u - width / 2.0) / SNAP).round() * SNAP;
                                match walls::opening_to_wall(prj, level, id, to, start.max(0.0)) {
                                    Ok(()) => {
                                        let before = bld::level_by_id(&prj.layout, level).map(|l| l.walls.clone()).unwrap_or_default();
                                        self.level_drag = Some(LevelDrag { what: Dragged::Opening { id, wall: to, at: start.max(0.0) }, before, start: q, layout: None, last: None, ghost: None });
                                    }
                                    Err(e) => self.status = e,
                                }
                            } else if let Some(w) = drag.before.iter().find(|w| w.id == wall) {
                                let d = w.dir();
                                let along = ((at + (q.x - drag.start.x) * d[0] + (q.y - drag.start.y) * d[1]) / SNAP).round() * SNAP;
                                if let Err(e) = walls::move_opening(prj, level, id, along) {
                                    self.status = e;
                                }
                            }
                        }
                        Dragged::Device { .. } => {}
                        Dragged::Anchor(c) => {
                            // From where it was, onto the end of another wall or the grid.
                            let reset = |prj: &mut Project| {
                                if let Some(layout) = &drag.layout {
                                    prj.layout = (**layout).clone();
                                }
                            };
                            let (flucht, grid) = (self.snap_flucht, self.grid_catch());
                            let others = Guides::of(drag.before.iter().filter(|w| !(same(w.a, c) || same(w.b, c))).chain(&below), flucht, grid);
                            // Onto an end, else in line with one along x or z (R15.2) where that
                            // catch is on, else a line of the grid where that one is (R18.8), else
                            // free in steps of 10 mm.
                            let line = |k: usize, v: f32| others.1.iter().filter(|_| flucht).map(|e| if k == 0 { e.x } else { e.y }).filter(|g| (g - v).abs() <= snap_tol).min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs()));
                            let end = (!self.ends_free).then(|| others.end_near(q, snap_tol)).flatten();
                            self.level_flucht = if end.is_some() { (None, None) } else { (line(0, q.x), line(1, q.y)) };
                            let on = |v: f32| others.grid_near(v, snap_tol).unwrap_or((v / SNAP).round() * SNAP);
                            let to = end.unwrap_or_else(|| p(self.level_flucht.0.unwrap_or_else(|| on(q.x)), self.level_flucht.1.unwrap_or_else(|| on(q.y))));
                            if drag.last != Some([to.x, to.y]) {
                                retry = Some([to.x, to.y]);
                                reset(prj);
                                let toward = |f: f32| [c.x + (to.x - c.x) * f, c.y + (to.y - c.y) * f];
                                if (to.x - c.x).hypot(to.y - c.y) <= 0.5 {
                                    self.level_anchor = Some(c);
                                } else {
                                    match walls::move_anchor(prj, level, [c.x, c.y], [to.x, to.y]) {
                                        Ok(_) => {
                                            self.level_anchor = Some(to);
                                            self.status = measure_label(c, to).replace('\n', ", ");
                                        }
                                        Err(e) => {
                                            // As far towards it as it goes (R16.19): the corner stops
                                            // at the last place that keeps the rooms whole.
                                            let best = farthest(prj, &reset, |prj, f| walls::move_anchor(prj, level, [c.x, c.y], toward(f)).is_ok());
                                            reset(prj);
                                            match best.map(toward) {
                                                Some(at) if walls::move_anchor(prj, level, [c.x, c.y], at).is_ok() => self.level_anchor = Some(p(at[0], at[1])),
                                                _ => {
                                                    let _ = walls::sync(prj, level);
                                                    self.level_anchor = Some(c);
                                                }
                                            }
                                            self.status = e;
                                        }
                                    }
                                }
                            }
                        }
                        Dragged::FencePoint(c) => {
                            // Onto an end of a wall or fence, else the grid.
                            let g = Guides::of(drag.before.iter().chain(&below), false, self.grid_catch());
                            let to = (!self.ends_free).then(|| g.end_near(q, snap_tol)).flatten().unwrap_or_else(|| p(g.grid_near(q.x, snap_tol).unwrap_or((q.x / SNAP).round() * SNAP), g.grid_near(q.y, snap_tol).unwrap_or((q.y / SNAP).round() * SNAP)));
                            if drag.last != Some([to.x, to.y]) {
                                retry = Some([to.x, to.y]);
                                if let Some(layout) = &drag.layout {
                                    prj.layout = (**layout).clone();
                                }
                                if (to.x - c.x).hypot(to.y - c.y) > 0.5 {
                                    self.status = match walls::move_fence_point(prj, level, [c.x, c.y], [to.x, to.y]) {
                                        Ok(_) => measure_label(c, to).replace('\n', ", "),
                                        Err(e) => e,
                                    };
                                }
                            }
                        }
                        Dragged::Cabinet { room, first, x, z } => {
                            // In the room's own plan: moved by the drag there.
                            let (a, b) = (to_room(room, drag.start), to_room(room, q));
                            let snap = |v: f32| (v / GRID).round() * GRID;
                            let angle = panel::room_place(prj, first).map_or(0.0, |pl| pl.angle);
                            let mut place = panel::SitePlace { x: snap(x + b[0] - a[0]), z: snap(z + b[1] - a[1]), angle };
                            // On a wall it stays on a wall, sliding along it (R11.3).
                            if panel::wall_mounted(&prj.layout.enclosures[first]) {
                                place = panel::against_wall(prj, room, first, place);
                                // Beside a door or window of it, not in it (R18.6).
                                place = walls::off_wall_openings(prj, level, room, first, place);
                            }
                            prj.layout.enclosures[first].site = Some(place);
                        }
                    }
                }
                if let (Some(last), Some(drag)) = (retry, self.level_drag.as_mut()) {
                    drag.last = Some(last);
                }
                if resp.drag_stopped() {
                    self.level_flucht = (None, None);
                    if let (Some(LevelDrag { what: Dragged::Device { room, item }, .. }), Some(q)) = (&self.level_drag, pointer) {
                        let v = bp.apply([q.x, 0.0, q.y]);
                        self.status = match openecraft_core::installation::move_item(prj, *room, *item, [v[0], v[2]]) {
                            Ok((to, tag)) if tag.is_empty() => tr_fmt!("Moved into {}", prj.layout.enclosures[to].name),
                            Ok((to, tag)) => tr_fmt!("Moved into {} as {}", prj.layout.enclosures[to].name, tag),
                            Err(e) => e,
                        };
                    } else if self.level_drag.as_ref().is_some_and(|d| d.wall().is_some()) {
                        // Rooms joined by the move: their devices take the location of the room.
                        openecraft_core::installation::retag_orphans(prj);
                    }
                    self.level_drag = None;
                }
                // A device clicked is selected: its properties beside the plan.
                let clicked_device = resp.clicked_by(PointerButton::Primary).then(|| ui.input(|i| i.pointer.interact_pos())).flatten().and_then(|s| (0..placed.len()).map(|k| (k, shown.2[k].distance(s))).filter(|d| d.1 <= device_pick).min_by(|a, b| a.1.total_cmp(&b.1)));
                let clicked_at = resp.clicked_by(PointerButton::Primary).then_some(plan).flatten();
                if let Some((k, _)) = clicked_device {
                    self.enclosure = placed[k].room;
                    self.select_item(placed[k].item);
                    (self.level_wall, self.level_opening) = (None, None);
                    self.plan_cabinet = None;
                } else if let Some(c) = clicked_at.and_then(|q| anchor_at(&corners, q, pick)) {
                    self.selection.clear();
                    (self.level_wall, self.level_opening, self.level_fence) = (None, None, None);
                    self.level_anchor = Some(c);
                    self.status = tr("Corner selected: drag it to move the walls ending there, Del removes it (the two walls become one)").to_string();
                } else if let Some(id) = clicked_at.filter(|q| wall_at(&lv.walls, *q, pick).is_none()).and_then(|q| fence_at(&lv.fences, q, pick)) {
                    self.selection.clear();
                    (self.level_wall, self.level_opening, self.level_anchor) = (None, None, None);
                    self.level_fence = Some(id);
                    self.status = tr("Garden fence selected: Del removes it").to_string();
                } else if let Some((id, _, _)) = clicked_at.and_then(|q| door_at(&lv.walls, q)) {
                    // A door clicked on its leaf or swing (R10.5).
                    self.selection.clear();
                    (self.level_wall, self.level_opening) = (None, Some(id));
                    self.plan_cabinet = None;
                } else if let Some((room, c)) = clicked_at.and_then(cabinet_at) {
                    self.selection.clear();
                    (self.level_wall, self.level_opening) = (None, None);
                    self.enclosure = room;
                    self.plan_cabinet = Some(panel::lineup_of(&prj.layout, c).first().copied().unwrap_or(c));
                } else if resp.clicked_by(PointerButton::Primary) {
                    self.selection.clear();
                    self.plan_cabinet = None;
                    (self.level_anchor, self.level_fence) = (None, None);
                    // A door or window clicked is selected, else the wall.
                    let opening = hit_wall.and_then(|(id, u, _)| opening_at(&lv.walls, id, u)).map(|o| o.0);
                    self.level_opening = opening;
                    self.level_wall = if opening.is_some() { None } else { hit_wall.map(|h| h.0) };
                    // The room's properties beside the plan; not an outdoor area, which a click
                    // beside the building would open (chosen in the navigator, R15.11).
                    if let Some(k) = hit_room.filter(|&k| !prj.layout.enclosures[k].outdoor) {
                        self.enclosure = k;
                    }
                }
                if gestures.double_clicked(MouseAction::OpenProperties, &resp, mods) {
                    if let Some((id, u, left)) = hit_wall {
                        // The side clicked in the wall view of the room there.
                        if let Some((k, face)) = walls::room_face_of(prj, level, id, left, u) {
                            self.enclosure = k;
                            self.front_face(face, false);
                            return;
                        }
                    } else if let (Some(q), None) = (plan, hit_room) {
                        // An area the walls close in becomes a room.
                        let name = panel::free_name(&prj.layout, "+ROOM");
                        self.status = match walls::add_space(prj, level, &name, Some([q.x, q.y]), None, false) {
                            Ok(k) => {
                                self.enclosure = k;
                                tr_fmt!("Room {} added: rename it in its properties", name)
                            }
                            Err(e) => e,
                        };
                    }
                }
                // Over a corner or a wall, and while dragging one: the arrow in all directions
                // (R15.4).
                let over_anchor = plan.and_then(|q| anchor_at(&corners, q, pick)).is_some();
                if over_anchor || hit_wall.is_some() || self.level_drag.as_ref().is_some_and(|d| d.wall().is_some() || matches!(d.what, Dragged::Anchor(_))) {
                    ui.ctx().set_cursor_icon(CursorIcon::Move);
                }
            }
            _ => {}
        }

        // Draw – from the project as it is now (a room may have gone with a wall).
        let lv = bld::level_by_id(&prj.layout, level).cloned().unwrap_or_default();
        let poses = panel::site_poses(prj);
        let in_building = |k: usize, q: [f32; 2]| {
            let v = bp.local(poses[k].apply([q[0], 0.0, q[1]]));
            [v[0], v[2]]
        };
        // The outdoor areas first, in the background (R10.16).
        let mut rooms = plan_rooms(&prj.layout, level);
        rooms.extend(bld::rooms_alongside(&prj.layout, level));
        rooms.sort_by_key(|&k| !prj.layout.enclosures[k].outdoor);
        let hit_room = hit_room.filter(|&k| rooms.contains(&k));
        let (off, zoom) = (self.offset, self.zoom);
        let to_screen = |q: [f32; 2]| rect.min + off + vec2(q[0], q[1]) * zoom;
        painter.rect_filled(rect, 0.0, pal.canvas);
        // Grid of metres.
        let step = if zoom * 1000.0 < 12.0 { 10000.0 } else { 1000.0 };
        let (a, b) = (self.s2w(rect, rect.min), self.s2w(rect, rect.max));
        let grid = Stroke::new(1.0, pal.grid.gamma_multiply(0.35));
        let mut x = (a.x / step).floor() * step;
        while x <= b.x {
            painter.line_segment([to_screen([x, a.y]), to_screen([x, b.y])], grid);
            x += step;
        }
        let mut z = (a.y / step).floor() * step;
        while z <= b.y {
            painter.line_segment([to_screen([a.x, z]), to_screen([b.x, z])], grid);
            z += step;
        }
        // The rooms and outdoor areas: their floor, name and description.
        let mut names: Vec<Rect> = Vec::new();
        for &k in &rooms {
            let e = &prj.layout.enclosures[k];
            let ring: Vec<Pos2> = panel::outline(e).into_iter().map(|q| to_screen(in_building(k, q))).collect();
            let chosen = k == ei;
            // Opaque: the outdoor areas lie under the buildings, nothing of them shows
            // through a room (R12.10).
            // An outdoor area is see-through: the grid shows through it (R18.7).
            let fill = if e.outdoor {
                pal.paper.gamma_multiply(if chosen { 0.35 } else if hit_room == Some(k) { 0.28 } else { 0.18 })
            } else if chosen {
                pal.paper
            } else {
                opaque(pal.canvas, pal.paper, if hit_room == Some(k) { 0.75 } else { 0.5 })
            };
            // (In triangles: a room may have walls at an angle.)
            super::plan::fill_triangles(&painter, panel::floor_triangles(e).into_iter().map(|t| t.map(|q| to_screen(in_building(k, q)))), fill);
            // (An outdoor area made of room boundaries and fences shows them, not an
            // outline of its own beside them, R18.12.)
            // (Framed on a level of a building, where its fences are not drawn, R19.13.)
            if e.outdoor && (e.space == 0 || e.level != level) {
                for i in 0..ring.len() {
                    painter.extend(Shape::dashed_line(&[ring[i], ring[(i + 1) % ring.len()]], Stroke::new(1.5, pal.line.gamma_multiply(0.7)), 8.0, 5.0));
                }
            } else if e.space == 0 {
                // A room with an outline of its own (not yet made of walls).
                let mut r = ring.clone();
                r.extend(r.first().copied());
                painter.add(Shape::line(r, Stroke::new(1.5, pal.line.gamma_multiply(0.6))));
            }
            // (An outdoor area's name out of the buildings, R11.22.)
            let centre = { let c = bld::name_point(prj, &poses, k); let v = bp.local([c[0], 0.0, c[1]]); to_screen([v[0], v[2]]) };
            // 400 mm high on the floor, 13 to 26 px, beside the symbols of the devices rather
            // than on them (R15.27).
            let size = (400.0 * zoom).clamp(13.0, 26.0) + if chosen { 2.0 } else { 0.0 };
            let color = if chosen { pal.text } else { pal.text.gamma_multiply(0.7) };
            let galley = painter.layout_no_wrap(e.name.clone(), egui::FontId::proportional(size), color);
            let gs = galley.size();
            let symbols: Vec<Rect> = shown.2.iter().map(|c| Rect::from_center_size(*c, vec2(2.0 * device_pick, 2.0 * device_pick))).collect();
            let at = [(0.0, 0.0), (0.0, 1.2), (0.0, -1.2), (1.0, 0.0), (-1.0, 0.0), (0.0, 2.4), (0.0, -2.4), (1.0, 1.2), (-1.0, -1.2), (1.0, -1.2), (-1.0, 1.2)]
                .iter()
                .map(|(fx, fy)| Rect::from_center_size(centre + vec2(fx * gs.x, fy * gs.y), gs))
                .find(|r| !symbols.iter().any(|q| q.intersects(*r)) && !names.iter().any(|q: &Rect| q.intersects(*r)))
                .unwrap_or_else(|| Rect::from_center_size(centre, gs));
            painter.galley(at.min, galley, color);
            names.push(at);
            // Its cabinets.
            for c in panel::cabinets_in(&prj.layout, k) {
                let fp: Vec<Pos2> = panel::footprint(prj, k, c).iter().map(|q| to_screen(in_building(k, *q))).collect();
                let chosen = self.plan_cabinet == Some(panel::lineup_of(&prj.layout, c).first().copied().unwrap_or(c));
                // With its name beside it, into the room (R12.2).
                let mid = fp.iter().fold(Pos2::ZERO, |s, q| s + q.to_vec2()) / fp.len() as f32;
                let into = to_screen(in_building(k, panel::outline(e).iter().fold([0.0, 0.0], |s, q| [s[0] + q[0], s[1] + q[1]]).map(|v| v / panel::outline(e).len().max(1) as f32))) - mid;
                let reach = fp.iter().map(|q| (*q - mid).length()).fold(0.0, f32::max);
                let at = mid + into.normalized() * (reach + 10.0);
                painter.add(Shape::convex_polygon(fp, pal.plate, if chosen { Stroke::new(2.5, pal.selected) } else { Stroke::new(1.0, pal.frame) }));
                painter.text(at, egui::Align2::CENTER_CENTER, &prj.layout.enclosures[c].name, egui::FontId::proportional(12.0), pal.text);
            }
        }
        // The walls of the level below, faint and dashed (to draw this one on them).
        // (Its own outline, also of a slanted wall: not the box round it, R11.16.)
        for w in &below {
            let c = w.corners().map(to_screen);
            for i in 0..4 {
                painter.extend(Shape::dashed_line(&[c[i], c[(i + 1) % 4]], Stroke::new(1.0, pal.ghost.gamma_multiply(0.8)), 6.0, 4.0));
            }
        }
        // The walls of the other buildings as high, faint (devices go there too, R11.9).
        let here = bld::find_level(&prj.layout, level).map(|(b, l)| prj.layout.buildings[b].levels[l].elevation);
        for (_, other) in prj.layout.buildings.iter().enumerate().filter(|&(k, _)| k != bi) {
            let op = bld::building_pose(other);
            for ol in other.levels.iter().filter(|l| here.is_some_and(|h| (l.elevation - h).abs() <= 50.0)) {
                for c in walls::footprints(&ol.walls) {
                    let q: Vec<Pos2> = c.iter().map(|q| { let v = bp.local(op.apply([q[0], 0.0, q[1]])); to_screen([v[0], v[2]]) }).collect();
                    painter.add(Shape::convex_polygon(q, opaque(pal.canvas, pal.line, 0.3), Stroke::NONE));
                }
            }
        }
        // The facades on the outside of outer walls (R15.25): a light band.
        // Filled round the corners of the house where two facades meet (R16.28): their outer
        // lines and their free ends drawn.
        for w in &lv.walls {
            let Some((cw, met)) = walls::facade_band(&lv, w) else { continue };
            let c = cw.map(to_screen);
            let line = Stroke::new(0.8, pal.line);
            // Not over a door or a window: there only its outer line, dashed (R19.6, R20.3: a
            // light above the door sits on the facade, not on the masonry).
            let d = w.dir();
            let along = |q: [f32; 2]| (q[0] - w.a[0]) * d[0] + (q[1] - w.a[1]) * d[1];
            let (u0, u1) = (along(cw[0]), along(cw[1]));
            let mut doors: Vec<(f32, f32)> = w.openings.iter().filter(|o| matches!(o.opening, openecraft_core::model::panel::Opening::Door | openecraft_core::model::panel::Opening::Window)).map(|o| (o.at.max(u0), (o.at + o.width).min(u1))).filter(|(a, b)| b > a).collect();
            doors.sort_by(|a, b| a.0.total_cmp(&b.0));
            let at = |u: f32, outer: bool| {
                let t = ((u - u0) / (u1 - u0).max(1e-3)).clamp(0.0, 1.0);
                let (p, q) = if outer { (c[3], c[2]) } else { (c[0], c[1]) };
                p + (q - p) * t
            };
            let mut from = u0;
            for (a, b) in doors.iter().copied().chain([(u1, u1)]) {
                if a > from {
                    painter.add(Shape::convex_polygon(vec![at(from, false), at(a, false), at(a, true), at(from, true)], opaque(pal.canvas, pal.line, 0.2), Stroke::NONE));
                    painter.line_segment([at(from, true), at(a, true)], line);
                }
                if b > a {
                    painter.extend(Shape::dashed_line(&[at(a, true), at(b, true)], line, 4.0, 3.0));
                }
                from = from.max(b);
            }
            if !met[0] {
                painter.line_segment([c[0], c[3]], line);
            }
            if !met[1] {
                painter.line_segment([c[1], c[2]], line);
            }
        }
        // The walls: filled, their outline where no other wall covers it, open at doors and
        // windows; the one under the pointer or selected highlighted.
        let rects: Vec<([f32; 2], [f32; 2])> = lv.walls.iter().map(BuildingWall::rect).collect();
        let any_slanted = lv.walls.iter().any(BuildingWall::slanted);
        let shapes = if any_slanted { walls::footprints(&lv.walls) } else { Vec::new() };
        let mut glass_chosen = Vec::new();
        for (k, w) in lv.walls.iter().enumerate() {
            let (len, h) = (w.length(), w.thickness / 2.0);
            let dragged = self.level_drag.as_ref().is_some_and(|d| d.wall() == Some(w.id));
            let hovered = hit_wall.is_some_and(|x| x.0 == w.id);
            let active = self.level_wall == Some(w.id) || hovered || dragged;
            // Only the stretch between the walls across it under the pointer or where it was
            // clicked is shown chosen: that stretch moves (R18.3).
            let span = if dragged || !active {
                (0.0, len)
            } else {
                let at = if hovered { plan.map(|q| [q.x, q.y]) } else { self.level_wall_at };
                at.and_then(|q| walls::stretch_at(&lv.walls, w.id, q)).unwrap_or((0.0, len))
            };
            if active && w.glass {
                glass_chosen.push((w.clone(), span));
            }
            // A room boundary: dashed, nothing built (R16.10).
            if w.bound {
                let color = if active { pal.selected } else { pal.line };
                if w.fence {
                    // A fence closing an area (R17.12): drawn like a garden fence, open at
                    // its gates (R18.11), a post at each side of one.
                    let mut gates: Vec<(f32, f32)> = w.openings.iter().filter(|o| o.opening == Opening::Door).map(|o| (o.at, o.at + o.width)).collect();
                    gates.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let mut from = 0.0;
                    let mut runs = Vec::new();
                    for &(g0, g1) in &gates {
                        runs.push((from, g0.max(from)));
                        from = from.max(g1);
                    }
                    runs.push((from, len));
                    for (u0, u1) in runs.into_iter().filter(|r| r.1 - r.0 > 0.5) {
                        let (a, b) = (to_screen(w.at(u0, 0.0)), to_screen(w.at(u1, 0.0)));
                        painter.line_segment([a, b], Stroke::new(if active { 3.0 } else { 1.5 }, color));
                        let n = ((u1 - u0) / 2000.0).ceil().max(1.0) as usize;
                        for k in 0..=n {
                            painter.circle_filled(a + (b - a) * (k as f32 / n as f32), (walls::FENCE / 2.0 * zoom).max(2.0), color);
                        }
                    }
                    let _ = h;
                    continue;
                }
                painter.extend(Shape::dashed_line(&[to_screen(w.a), to_screen(w.b)], Stroke::new(if active { 2.5 } else { 1.5 }, color), 8.0, 5.0));
                continue;
            }
            let (fill, plain) = (opaque(pal.canvas, pal.selected, 0.6), opaque(pal.canvas, pal.line, 0.55));
            let mut ops: Vec<&openecraft_core::model::panel::WallOpening> = w.openings.iter().filter(|o| matches!(o.opening, Opening::Door | Opening::Window)).collect();
            ops.sort_by(|a, b| a.at.total_cmp(&b.at));
            let mut from = 0.0;
            let mut pieces = Vec::new();
            for o in &ops {
                pieces.push((from, o.at.max(from)));
                from = from.max(o.at + o.width);
            }
            pieces.push((from, len));
            // (A piece left inside a joint beside a door or window would be a spike: the
            // joint is drawn by the other wall and the corner piece, R12.14.)
            let joints = if ops.is_empty() { Vec::new() } else { walls::joined_stretches(&lv.walls, w) };
            let spike = |u0: f32, u1: f32| joints.iter().any(|&(c0, c1)| u0 >= c0 - 0.5 && u1 <= c1 + 0.5);
            for (u0, u1) in pieces.into_iter().filter(|&(a, b)| b - a > 0.5 && !spike(a, b)) {
                let c = [w.at(u0, h), w.at(u1, h), w.at(u1, -h), w.at(u0, -h)];
                // Plain, the chosen stretch over it.
                painter.add(Shape::convex_polygon(c.map(to_screen).to_vec(), if active && span == (0.0, len) { fill } else { plain }, Stroke::NONE));
                let (s0, s1) = (u0.max(span.0), u1.min(span.1));
                if active && span != (0.0, len) && s1 - s0 > 0.5 {
                    painter.add(Shape::convex_polygon([w.at(s0, h), w.at(s1, h), w.at(s1, -h), w.at(s0, -h)].map(to_screen).to_vec(), fill, Stroke::NONE));
                }
                for e in 0..4 {
                    let parts = if any_slanted { walls::uncovered_by(c[e], c[(e + 1) % 4], &shapes, k) } else { uncovered(c[e], c[(e + 1) % 4], &rects, k) };
                    for (s0, s1) in parts {
                        painter.line_segment([to_screen(s0), to_screen(s1)], Stroke::new(1.2, pal.line));
                    }
                }
            }
        }
        // The corner pieces of walls meeting at an angle (R7.6): filled, their outline where
        // no wall covers it.
        for (j, &c) in shapes.iter().enumerate().skip(lv.walls.len()) {
            painter.add(Shape::convex_polygon(c.map(to_screen).to_vec(), opaque(pal.canvas, pal.line, 0.55), Stroke::NONE));
            for e in 0..4 {
                for (s0, s1) in walls::uncovered_by(c[e], c[(e + 1) % 4], &shapes, j) {
                    painter.line_segment([to_screen(s0), to_screen(s1)], Stroke::new(1.2, pal.line));
                }
            }
        }
        // The doors and windows over the walls and corner pieces, also at a corner (R15.3):
        // the gap in the wall cleared, then their lines.
        for w in &lv.walls {
            let (len, h) = (w.length(), w.thickness / 2.0);
            for o in &w.openings {
                let side = if o.left { w.left() } else { [-w.left()[0], -w.left()[1]] };
                let right = [side[1], -side[0]];
                let forward = right[0] * w.dir()[0] + right[1] * w.dir()[1] > 0.0;
                let (start, x) = if forward { (w.at(0.0, 0.0), o.at) } else { (w.at(len, 0.0), len - o.at - o.width) };
                let at = |u: f32, into: f32| to_screen([start[0] + right[0] * u + side[0] * (h + into), start[1] + right[1] * u + side[1] * (h + into)]);
                let ink = pal.line;
                if matches!(o.opening, Opening::Door | Opening::Window) {
                    painter.add(Shape::convex_polygon(vec![at(x, 0.0), at(x + o.width, 0.0), at(x + o.width, -2.0 * h), at(x, -2.0 * h)], pal.canvas, Stroke::NONE));
                }
                match o.opening {
                    Opening::Window => {
                        let chosen = self.level_opening == Some(o.id);
                        let (ink, width) = if chosen { (pal.selected, 2.5) } else { (ink, 1.0) };
                        painter.line_segment([at(x, 0.0), at(x + o.width, 0.0)], Stroke::new(width, ink));
                        painter.line_segment([at(x, -2.0 * h), at(x + o.width, -2.0 * h)], Stroke::new(width, ink));
                        painter.line_segment([at(x, -h), at(x + o.width, -h)], Stroke::new(3.0, if chosen { pal.selected } else { pal.highlight }));
                        if chosen {
                            // Marked as selected (R10.7): its ends too.
                            painter.line_segment([at(x, 0.0), at(x, -2.0 * h)], Stroke::new(width, ink));
                            painter.line_segment([at(x + o.width, 0.0), at(x + o.width, -2.0 * h)], Stroke::new(width, ink));
                        }
                    }
                    Opening::Door => {
                        let (base, out) = if o.swing.outward() { (-2.0 * h, -1.0) } else { (0.0, 1.0) };
                        let stroke = if self.level_opening == Some(o.id) { Stroke::new(3.0, pal.selected) } else { Stroke::new(1.5, ink) };
                        for (hinge, free) in o.swing.leaves(x, o.width) {
                            let (dir, width) = ((free - hinge).signum(), (free - hinge).abs());
                            painter.line_segment([at(hinge, base), at(hinge, base + out * width)], stroke);
                            let arc: Vec<Pos2> = (0..=16)
                                .map(|k| {
                                    let a = std::f32::consts::FRAC_PI_2 * k as f32 / 16.0;
                                    at(hinge + dir * width * a.cos(), base + out * width * a.sin())
                                })
                                .collect();
                            painter.add(Shape::line(arc, Stroke::new(1.0, ink.gamma_multiply(0.7))));
                        }
                    }
                    _ => {
                        let c = [at(x, 0.0), at(x + o.width, 0.0), at(x + o.width, -2.0 * h), at(x, -2.0 * h)];
                        let stroke = if self.level_opening == Some(o.id) { Stroke::new(2.5, pal.selected) } else { Stroke::new(1.0, super::routing_ui::PIPE_COLOR) };
                        painter.add(Shape::convex_polygon(c.to_vec(), super::routing_ui::PIPE_COLOR.gamma_multiply(0.4), stroke));
                    }
                }
            }
        }
        // A window front chosen or under the pointer: framed, its glass covers it (R18.4).
        for (w, (u0, u1)) in &glass_chosen {
            let h = w.thickness / 2.0 + 2.0 / zoom;
            let mut ring: Vec<Pos2> = [w.at(*u0, h), w.at(*u1, h), w.at(*u1, -h), w.at(*u0, -h)].map(to_screen).to_vec();
            painter.add(Shape::convex_polygon(ring.clone(), pal.selected.gamma_multiply(0.25), Stroke::NONE));
            ring.push(ring[0]);
            painter.add(Shape::line(ring, Stroke::new(2.5, pal.selected)));
        }
        // Two window fronts meeting at a corner: glass round it, no wall between (R16.8).
        for (quads, lines) in walls::glass_corners(&lv) {
            for q in quads {
                painter.add(Shape::convex_polygon(q.map(to_screen).to_vec(), pal.canvas, Stroke::NONE));
            }
            for (k, l) in lines.iter().enumerate() {
                let stroke = if k / 2 == 1 { Stroke::new(3.0, pal.highlight) } else { Stroke::new(1.0, pal.line) };
                painter.line_segment(l.map(to_screen), stroke);
            }
        }
        // While dragging: the lines a corner lines up with (R15.2), and the length and angle
        // of every wall that changes, gone when the drag ends (R15.9).
        if let Some(drag) = &self.level_drag {
            let dash = Stroke::new(1.0, pal.selected.gamma_multiply(0.8));
            if let Some(x) = self.level_flucht.0 {
                painter.extend(Shape::dashed_line(&[to_screen([x, self.s2w(rect, rect.min).y]), to_screen([x, self.s2w(rect, rect.max).y])], dash, 6.0, 4.0));
            }
            if let Some(z) = self.level_flucht.1 {
                painter.extend(Shape::dashed_line(&[to_screen([self.s2w(rect, rect.min).x, z]), to_screen([self.s2w(rect, rect.max).x, z])], dash, 6.0, 4.0));
            }
            // As dimensions (R16.4): a dimension line beside the wall with its extension
            // lines and ticks, the length at its middle; at the start of the wall the line
            // along x the angle is measured from and an arc from it to the wall.
            // Only what changes (R17.3): the length of a wall that got longer or shorter,
            // the angle of one that turned; with the clear length between the walls at its
            // ends and the length outside them where they differ.
            let ink = Stroke::new(1.0, pal.selected);
            let turned = |w: &BuildingWall, b: &BuildingWall| {
                let (x, y) = (w.dir(), b.dir());
                (x[0] * y[1] - x[1] * y[0]).abs() > 0.0005
            };
            let changed: Vec<(&BuildingWall, bool, bool)> = lv
                .walls
                .iter()
                .filter_map(|w| match drag.before.iter().find(|b| b.id == w.id) {
                    None => Some((w, true, true)),
                    Some(b) => {
                        let (longer, turn) = ((w.length() - b.length()).abs() > 0.5, turned(w, b));
                        (longer || turn).then_some((w, longer || turn, turn))
                    }
                })
                .collect();
            // (Labels of walls side by side kept apart, R17.3.)
            let mut placed: Vec<Rect> = Vec::new();
            for (w, longer, turn) in changed {
                if !longer {
                    continue;
                }
                let len = w.length();
                let px = 1.0 / zoom.max(1e-6);
                let off = w.thickness / 2.0 + 16.0 * px;
                let (a, b) = (to_screen(w.at(0.0, off)), to_screen(w.at(len, off)));
                for u in [0.0, len] {
                    painter.line_segment([to_screen(w.at(u, w.thickness / 2.0 + 3.0 * px)), to_screen(w.at(u, off + 5.0 * px))], ink);
                }
                painter.line_segment([a, b], ink);
                let along = (b - a).normalized();
                let slash = vec2(along.x + along.y, along.y - along.x) * 3.5;
                for c in [a, b] {
                    painter.line_segment([c - slash, c + slash], Stroke::new(1.5, pal.selected));
                }
                let angle = (w.b[1] - w.a[1]).atan2(w.b[0] - w.a[0]);
                let m = |x: f32| openecraft_i18n::decimal(f64::from(x) / 1000.0, 3);
                // The clear length and the one outside only on the wall dragged (R19.5: the
                // labels were too wide and too many), each on a line of its own.
                let main = match drag.what {
                    Dragged::Wall(id) => id == w.id,
                    Dragged::Anchor(p) => drag.before.iter().any(|b| b.id == w.id && [b.a, b.b].iter().any(|e| (e[0] - p.x).hypot(e[1] - p.y) < 1.0)),
                    _ => false,
                };
                let text = match walls::face_lengths(&lv.walls, w) {
                    (inner, outer) if main && (outer - inner).abs() > 1.0 && inner > 0.5 => format!("{} m\n{}\n{}", m(len), tr_fmt!("clear {} m", m(inner)), tr_fmt!("outside {} m", m(outer))),
                    _ => format!("{} m", m(len)),
                };
                let galley = painter.layout_no_wrap(text, egui::FontId::proportional(11.0), pal.text);
                let n = w.left();
                let mid = to_screen(w.at(len / 2.0, off)) + vec2(n[0], n[1]) * (galley.size().y / 2.0 + 3.0);
                let mut r = Rect::from_center_size(mid, galley.size() + vec2(6.0, 2.0));
                for _ in 0..6 {
                    if !placed.iter().any(|o| o.intersects(r)) {
                        break;
                    }
                    r = r.translate(vec2(n[0], n[1]).normalized() * (r.height() + 2.0));
                }
                placed.push(r);
                painter.rect_filled(r, 2.0, pal.paper.gamma_multiply(0.9));
                painter.galley(r.min + vec2(3.0, 1.0), galley, pal.text);
                // One angle a wall turned (R18.2, R19.4: four at a corner were too many): at
                // its end that stayed (where it turns about), the smaller one to the line along x.
                if turn && len > 60.0 * px {
                    let radius = 34.0 * px;
                    let before = drag.before.iter().find(|b| b.id == w.id);
                    let moved = |p: [f32; 2], q: Option<[f32; 2]>| q.is_none_or(|q| (p[0] - q[0]).hypot(p[1] - q[1]) > 0.5);
                    let (o, dir) = if moved(w.a, before.map(|b| b.a)) && !moved(w.b, before.map(|b| b.b)) { (w.b, (w.a[1] - w.b[1]).atan2(w.a[0] - w.b[0])) } else { (w.a, angle) };
                    // (To the nearer side of the line along x.)
                    let base = if dir.abs() <= std::f32::consts::FRAC_PI_2 { 0.0 } else if dir > 0.0 { std::f32::consts::PI } else { -std::f32::consts::PI };
                    let at = |t: f32, r: f32| to_screen([o[0] + t.cos() * r, o[1] + t.sin() * r]);
                    painter.extend(Shape::dashed_line(&[to_screen(o), at(base, radius * 1.4)], ink, 4.0, 3.0));
                    let arc: Vec<Pos2> = (0..=24).map(|k| at(base + (dir - base) * k as f32 / 24.0, radius)).collect();
                    painter.add(Shape::line(arc, ink));
                    let deg = (dir - base).abs().to_degrees();
                    if deg > 0.05 {
                        let label = painter.layout_no_wrap(format!("{}°", openecraft_i18n::decimal(f64::from(deg), 1)), egui::FontId::proportional(11.0), pal.text);
                        let c = at((base + dir) / 2.0, radius + 14.0 * px);
                        let mut lr = Rect::from_center_size(c, label.size() + vec2(6.0, 2.0));
                        for _ in 0..4 {
                            if !placed.iter().any(|x| x.intersects(lr)) {
                                break;
                            }
                            lr = lr.translate(vec2(0.0, lr.height() + 1.0) * if (base + dir) / 2.0 >= 0.0 { 1.0 } else { -1.0 });
                        }
                        placed.push(lr);
                        painter.rect_filled(lr, 2.0, pal.paper.gamma_multiply(0.9));
                        painter.galley(lr.min + vec2(3.0, 1.0), label, pal.text);
                    }
                }
            }
            // The angle between the walls at the corner dragged (R20.1: the one in the middle
            // was missing): the smaller one between the two that meet there.
            if let Dragged::Anchor(p) = drag.what {
                let px = 1.0 / zoom.max(1e-6);
                // The corner now: the wall end nearest the pointer (the walls at a dragged corner
                // are split and joined anew while dragging, so their ids change, R20.1); each wall
                // ending there, its direction away from it.
                let to = plan.map_or([p.x, p.y], |q| [q.x, q.y]);
                let corner = lv
                    .walls
                    .iter()
                    .flat_map(|w| [w.a, w.b])
                    .min_by(|x, y| (x[0] - to[0]).hypot(x[1] - to[1]).total_cmp(&(y[0] - to[0]).hypot(y[1] - to[1])));
                let rays: Vec<([f32; 2], f32)> = corner
                    .filter(|c| (c[0] - to[0]).hypot(c[1] - to[1]) < 40.0 * px)
                    .map(|c| {
                        lv.walls
                            .iter()
                            .filter_map(|w| {
                                let far = if (w.a[0] - c[0]).hypot(w.a[1] - c[1]) < 1.0 {
                                    w.b
                                } else if (w.b[0] - c[0]).hypot(w.b[1] - c[1]) < 1.0 {
                                    w.a
                                } else {
                                    return None;
                                };
                                Some((c, (far[1] - c[1]).atan2(far[0] - c[0])))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if let [(c, t0), (_, t1)] = rays[..] {
                    let mut sweep = t1 - t0;
                    while sweep > std::f32::consts::PI {
                        sweep -= std::f32::consts::TAU;
                    }
                    while sweep < -std::f32::consts::PI {
                        sweep += std::f32::consts::TAU;
                    }
                    let radius = 26.0 * px;
                    let at = |t: f32, r: f32| to_screen([c[0] + t.cos() * r, c[1] + t.sin() * r]);
                    let arc: Vec<Pos2> = (0..=24).map(|k| at(t0 + sweep * k as f32 / 24.0, radius)).collect();
                    painter.add(Shape::line(arc, ink));
                    let label = painter.layout_no_wrap(format!("{}°", openecraft_i18n::decimal(f64::from(sweep.abs().to_degrees()), 1)), egui::FontId::proportional(11.0), pal.text);
                    let mut lr = Rect::from_center_size(at(t0 + sweep / 2.0, radius + 16.0 * px), label.size() + vec2(6.0, 2.0));
                    for _ in 0..4 {
                        if !placed.iter().any(|x| x.intersects(lr)) {
                            break;
                        }
                        lr = lr.translate((at(t0 + sweep / 2.0, radius + 16.0 * px) - to_screen(c)).normalized() * (lr.height() + 1.0));
                    }
                    painter.rect_filled(lr, 2.0, pal.paper.gamma_multiply(0.9));
                    painter.galley(lr.min + vec2(3.0, 1.0), label, pal.text);
                }
            }
        }
        // The ends of the fences while selecting: small squares like the corners of walls.
        if self.tool == Tool::Select {
            for c in walls::fence_points(&lv.fences) {
                let r = Rect::from_center_size(to_screen(c), vec2(6.0, 6.0));
                painter.rect_filled(r, 0.0, pal.canvas);
                painter.rect_stroke(r, 0.0, Stroke::new(1.0, pal.line), egui::StrokeKind::Middle);
            }
        }
        // The garden fences: a thin line with posts every 2 m (R13.3).
        for f in &lv.fences {
            let chosen = self.level_fence == Some(f.id);
            let ink = if chosen { pal.selected } else { pal.line };
            let (a, b) = (to_screen(f.a), to_screen(f.b));
            painter.line_segment([a, b], Stroke::new(if chosen { 3.0 } else { 1.5 }, ink));
            let n = (f.length() / 2000.0).ceil().max(1.0) as usize;
            for k in 0..=n {
                painter.circle_filled(a + (b - a) * (k as f32 / n as f32), (f.thickness / 2.0 * zoom).max(2.0), ink);
            }
        }
        // The corners of the walls (anchor points) while selecting: small squares, the
        // selected one filled (R13.4).
        if self.tool == Tool::Select {
            for c in &corners {
                let at = to_screen(*c);
                let r = Rect::from_center_size(at, vec2(6.0, 6.0));
                if self.level_anchor.is_some_and(|s| same(*c, s)) {
                    painter.rect_filled(r.expand(1.0), 0.0, pal.selected);
                } else {
                    painter.rect_filled(r, 0.0, pal.canvas);
                    painter.rect_stroke(r, 0.0, Stroke::new(1.0, pal.selected), egui::StrokeKind::Middle);
                }
            }
        }
        // The devices of the installation on the level: their plan symbols turned to their
        // wall, those that would lie on each other side by side, with their tags.
        let items: Vec<_> = openecraft_core::installation::items_of_level(prj, &poses, level);
        let symbol_zoom = symbol_scale(zoom);
        let (at, into, centres) = plan_symbols(&items, &bp, to_screen, zoom);
        let mut d = crate::editor::EguiDraw { painter: &painter, origin: Pos2::ZERO, zoom: symbol_zoom, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
        // In the colour of their circuit (as on installation plans); the selected one marked.
        for (k, i) in items.iter().enumerate() {
            let up = into[k].map(|f| p(-f.x, -f.y));
            let ink = self.level_circuits.1.iter().position(|c| c.has_item(i.item)).map_or(openecraft_core::render::Ink::Line, |c| openecraft_core::render::Ink::Color(openecraft_core::render::installation_plan::circuit_color(c)));
            openecraft_core::render::installation_plan::symbol(&mut d, prj, &i.symbol, at[k], up, ink);
            if self.selection.contains(&i.item) {
                painter.circle_stroke(centres[k], 3.0 * symbol_zoom, Stroke::new(2.0, pal.selected));
            }
        }
        // The walls on screen: a tag is never written over one (R10.12).
        let wall_shapes: Vec<Vec<Pos2>> = lv.walls.iter().map(|w| {
            let h = w.thickness / 2.0;
            [w.at(0.0, h), w.at(w.length(), h), w.at(w.length(), -h), w.at(0.0, -h)].map(to_screen).to_vec()
        }).collect();
        // Not while walls are dragged: then their dimensions are read (R19.5, R19.11: with the
        // tags the plan was too full).
        if !matches!(self.level_drag, Some(LevelDrag { what: Dragged::Wall(_) | Dragged::Anchor(_), .. })) {
            draw_tags(&painter, &items.iter().map(|i| i.tag.as_str()).collect::<Vec<_>>(), &centres, 2.4 * symbol_zoom, zoom, pal.text.gamma_multiply(0.85), names, &wall_shapes);
        }
        // A device being dragged: where it would go when let go (R17.2), on its wall.
        if let (Some(LevelDrag { what: Dragged::Device { room, item }, ghost, .. }), Some(q)) = (self.level_drag.as_mut(), plan) {
            let v = bp.apply([q.x, 0.0, q.y]);
            let key = [v[0], v[2]];
            if ghost.as_ref().is_none_or(|g| (g.0[0] - key[0]).hypot(g.0[1] - key[1]) > 5.0) {
                let to = openecraft_core::installation::move_preview(prj, *room, *item, key).map(|(_, pl)| {
                    let l = bp.local([pl.at[0], 0.0, pl.at[1]]);
                    [l[0], l[2]]
                });
                *ghost = Some((key, to));
            }
            // Only where it can go (R18.1): there, else a cross at the pointer.
            if let Some(target) = ghost.as_ref().and_then(|g| g.1) {
                painter.line_segment([to_screen([q.x, q.y]), to_screen(target)], Stroke::new(1.0, pal.ghost));
                painter.circle_filled(to_screen(target), 2.4 * symbol_zoom, pal.selected.gamma_multiply(0.35));
                painter.circle_stroke(to_screen(target), 2.4 * symbol_zoom, Stroke::new(1.5, pal.selected));
            } else {
                let (c, r) = (to_screen([q.x, q.y]), 2.4 * symbol_zoom * 0.7);
                let bad = Stroke::new(2.0, pal.error);
                painter.line_segment([c + vec2(-r, -r), c + vec2(r, r)], bad);
                painter.line_segment([c + vec2(-r, r), c + vec2(r, -r)], bad);
            }
        }
        // A wall being drawn.
        if let (Some(a), Some(q)) = (self.wall_points.last().copied(), plan) {
            let first = self.pen_first.filter(|f| self.pen_undo.len() >= 2 && (f.x - q.x).hypot(f.y - q.y) <= 2.0 * snap_tol);
            let caught = first.or_else(|| self.catch_end(&guides, q, snap_tol));
            let mut b = caught.unwrap_or_else(|| aimed(a, q, &guides, snap_tol, ui.input(|i| i.modifiers.shift)));
            // A length typed (R15.10): that long towards the pointer.
            let typed = self.pen_typed.replace(',', ".").parse::<f32>().ok();
            if let Some(len) = typed.filter(|_| (q.x - a.x).hypot(q.y - a.y) > 1.0) {
                let d = (q.x - a.x).hypot(q.y - a.y);
                b = p(a.x + (q.x - a.x) / d * len, a.y + (q.y - a.y) / d * len);
            }
            painter.line_segment([to_screen([a.x, a.y]), to_screen([b.x, b.y])], Stroke::new(2.0, pal.selected));
            if caught.is_some() {
                painter.rect_stroke(Rect::from_center_size(to_screen([b.x, b.y]), vec2(10.0, 10.0)), 0.0, Stroke::new(1.5, pal.selected), egui::StrokeKind::Middle);
            }
            // Back to the first point: it closes the path (R13.4).
            if first.is_some() {
                painter.circle_stroke(to_screen([b.x, b.y]), 7.0, Stroke::new(1.5, pal.selected));
            }
            let text = if self.pen_typed.is_empty() { measure_label(a, b) } else { tr_fmt!("{} mm typed: Enter sets the wall towards the pointer", self.pen_typed) };
            let label = painter.layout_no_wrap(text, egui::FontId::proportional(11.0), pal.text);
            let at = to_screen([q.x, q.y]) + vec2(14.0, 14.0);
            painter.rect_filled(Rect::from_min_size(at, label.size()).expand(3.0), 3.0, pal.canvas.gamma_multiply(0.9));
            painter.galley(at, label, pal.text);
        }
        // Before the first click: where the path would start, caught on the end of a wall
        // (a square) or on the lines of the walls and the grid (a cross), R16.23.
        if let (true, Some(q)) = (matches!(self.tool, Tool::Walls | Tool::InnerWalls) && self.wall_points.is_empty(), plan) {
            let caught = self.catch_end(&guides, q, snap_tol);
            let start = caught.unwrap_or_else(|| p(guides.snap(0, q.x, snap_tol), guides.snap(1, q.y, snap_tol)));
            let c = to_screen([start.x, start.y]);
            let stroke = Stroke::new(1.5, pal.selected);
            if caught.is_some() {
                painter.rect_stroke(Rect::from_center_size(c, vec2(10.0, 10.0)), 0.0, stroke, egui::StrokeKind::Middle);
            } else {
                painter.line_segment([c - vec2(6.0, 0.0), c + vec2(6.0, 0.0)], stroke);
                painter.line_segment([c - vec2(0.0, 6.0), c + vec2(0.0, 6.0)], stroke);
            }
        }
        // Under the pointer: the wall with its length and thickness.
        if let Some((id, _, _)) = hit_wall.filter(|_| self.level_drag.is_none() && self.tool == Tool::Select) {
            if let Some(w) = lv.walls.iter().find(|w| w.id == id) {
                let len = format!("{:.2}", w.length() / 1000.0);
                // (A garden fence as one, R19.14.)
                if w.fence {
                    resp.clone().on_hover_text_at_pointer(tr_fmt!("Garden fence {} m: drag to move it (the fences and walls ending at it follow), Del removes it", len));
                } else {
                    resp.clone().on_hover_text_at_pointer(tr_fmt!("Wall {} m, {} mm thick: drag to move it (the walls ending at it and the rooms follow), a double-click shows the side clicked in the wall view, Del removes it", len, format!("{:.0}", w.thickness)));
                }
            }
        } else if let Some(k) = hit_room.filter(|_| self.tool == Tool::Select) {
            resp.clone().on_hover_text_at_pointer(tr_fmt!("{}: a click shows its properties", prj.layout.enclosures[k].name));
        }
        let hint = match self.tool {
            Tool::Walls | Tool::InnerWalls => tr("Pen: click the corners of the path, one piece after the other; a click on the first point closes it, Enter, a double-click or Esc ends it open, Backspace takes the last piece back; ends catch on the walls of this level and of the level below (dashed)."),
            Tool::Opening(_) => tr("Click on a wall where it goes, on the side it opens to; size and way of opening in the properties of the room."),
            Tool::AddAnchor => tr("Click on a wall where it gets a corner; drag the corner then with the arrow."),
            Tool::RemoveAnchor => tr("Click on a corner where two walls meet: they become one wall."),
            Tool::SplitPath => tr("Click on a wall: it is split at the walls across it."),
            Tool::Accessory(_) => tr("Click into a room near the wall the part goes on (into the middle for a ceiling light); Esc stops."),
            _ => tr("Level drawn from walls: drag a wall to move it, drag a corner (square) to move the walls ending there, Del removes a selected corner; double-click into an area closed by walls to make it a room, double-click a wall to see it in the wall view. Draw with Layout space › Draw walls (the pen)."),
        };
        let galley = painter.layout(hint.to_string(), egui::FontId::proportional(12.0), pal.text, (rect.width() - 16.0).max(80.0));
        let at = rect.left_top() + vec2(8.0, 8.0);
        painter.rect_filled(Rect::from_min_size(at, galley.size()).expand(3.0), 3.0, pal.canvas.gamma_multiply(0.85));
        painter.galley(at, galley, pal.text);
        self.wall_bar(ui, prj, level, rect);
        self.snap_bar(ui, rect);
        if let Some(q) = plan {
            painter.text(rect.left_bottom() + vec2(8.0, -8.0), egui::Align2::LEFT_BOTTOM, tr_fmt!("x {} mm, z {} mm", format!("{:.0}", q.x), format!("{:.0}", q.y)), egui::FontId::proportional(12.0), pal.text);
        }
    }
}

impl PanelUi {
    /// The floor plan shown is that of a level drawn from walls.
    pub fn on_wall_level(&self, prj: &Project) -> bool {
        self.level_open.is_some() || wall_level(prj, self.enclosure).is_some()
    }

    /// Opens the floor plan of level `level` to draw it from walls (Buildings pane): with a
    /// room of the level chosen when it has one, else the level alone until one is made.
    pub fn open_level(&mut self, prj: &Project, level: u64) {
        self.site = false;
        self.view = super::View::Plan;
        self.fit_pending = true;
        self.level_wall = None;
        self.level_drag = None;
        if let Some(k) = bld::rooms_on(&prj.layout, level).into_iter().find(|&k| prj.layout.enclosures[k].space != 0) {
            self.enclosure = k;
        }
        self.level_open = Some((level, self.enclosure));
    }

    /// The floor plan of the level opened while no room of it is chosen: drawn, `true`.
    /// It closes when another enclosure is chosen or the level is gone.
    pub(super) fn level_canvas(&mut self, ui: &mut egui::Ui, prj: &mut Project) -> bool {
        let Some((level, from)) = self.level_open else { return false };
        let Some((bi, _)) = bld::find_level(&prj.layout, level) else {
            self.level_open = None;
            return false;
        };
        let chosen = prj.layout.enclosures.get(self.enclosure).filter(|e| e.is_room() && e.level == level && e.space != 0).is_some();
        if chosen || (self.enclosure != from && !prj.layout.enclosures.is_empty()) {
            // A room of the level (shown with it from now on) or another enclosure.
            self.level_open = None;
            return false;
        }
        if self.view != super::View::Plan {
            self.level_open = None;
            return false;
        }
        self.level_view(ui, prj, usize::MAX, level, bi);
        // A room made from the walls drawn is chosen: the plan stays (it is that of its level).
        if self.enclosure != from && prj.layout.enclosures.get(self.enclosure).is_some_and(|e| e.level == level) {
            self.level_open = None;
        }
        true
    }

    /// The end of a wall the pointer at `q` catches on, unless catching is switched off.
    /// Ends the path drawn with the pen tool (left open where it is).
    /// Sets the next piece of the path drawn by dimension (R7.6, R15.10): `length` mm from
    /// `from` at `angle` degrees (0 along x, 90 along z), of the kind the pen draws.
    fn set_next_wall(&mut self, prj: &mut Project, level: u64, from: P, length: f32, angle: f32) {
        let r = angle.to_radians();
        let to = p(from.x + length * r.cos(), from.y + length * r.sin());
        let t = self.wall_thickness.unwrap_or(walls::OUTER_WALL);
        let before = Box::new(prj.layout.clone());
        let made = match self.pen_kind {
            PenKind::Bound => walls::add_bound(prj, level, [from.x, from.y], [to.x, to.y]),
            PenKind::Fence => fence_path(prj, level, [from.x, from.y], [to.x, to.y]).map(|id| id.unwrap_or(0)),
            PenKind::WindowFront => walls::add_window_front(prj, level, [from.x, from.y], [to.x, to.y], t),
            _ => walls::add_wall(prj, level, [from.x, from.y], [to.x, to.y], t),
        };
        match made {
            Ok(id) => {
                self.pen_undo.push((before, from));
                self.wall_points = vec![to];
                self.wall_dim = (length, angle);
                if id != 0 {
                    self.level_wall = Some(id);
                }
                if let Ok(made) = walls::close_areas(prj, level) {
                    if let Some(&k) = made.first() {
                        self.enclosure = k;
                    }
                }
                openecraft_core::installation::retag_orphans(prj);
            }
            Err(e) => self.status = e,
        }
    }

    fn pen_end(&mut self) {
        self.pen_typed.clear();
        self.wall_points.clear();
        self.pen_first = None;
        self.pen_undo.clear();
    }

    /// The spacing of the grid the points catch on, with that catch on (R18.8): the
    /// lines drawn, a metre apart (10 m zoomed far out).
    fn grid_catch(&self) -> Option<f32> {
        self.snap_grid.then_some(if self.zoom * 1000.0 < 12.0 { 10000.0 } else { 1000.0 })
    }

    fn catch_end(&self, guides: &Guides, q: P, tol: f32) -> Option<P> {
        (!self.ends_free).then(|| guides.end_near(q, tol)).flatten()
    }

    /// What points catch on while walls are drawn and dragged, each to switch off (R18.8):
    /// the grid, the lines in line with the walls, the ends of walls. At the top right.
    fn snap_bar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let area = Rect::from_min_max(rect.left_top() + vec2(8.0, 40.0), rect.right_top() + vec2(-8.0, 72.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::right_to_left(egui::Align::Center)));
        egui::Frame::popup(child.style()).show(&mut child, |ui| {
            // (Laid out from the right: added last to first, read "Catch on: Grid, In line, Wall ends".)
            ui.horizontal(|ui| {
                let mut catch = !self.ends_free;
                if ui.checkbox(&mut catch, tr("Wall ends")).on_hover_text(tr("A wall drawn ends on the end of another wall near the pointer, at whatever angle")).changed() {
                    self.ends_free = !catch;
                }
                ui.checkbox(&mut self.snap_flucht, tr("In line")).on_hover_text(tr("Corners and walls drawn or dragged catch in line with the faces and axes of the other walls"));
                ui.checkbox(&mut self.snap_grid, tr("Grid")).on_hover_text(tr("Corners and walls drawn or dragged catch on the lines of the grid near the pointer"));
                ui.label(tr("Catch on"));
            });
        });
    }

    /// While walls are drawn: the thickness of the new ones, under the floor plan.
    fn wall_bar(&mut self, ui: &mut egui::Ui, prj: &mut Project, level: u64, rect: Rect) {
        if !matches!(self.tool, Tool::Walls | Tool::InnerWalls) {
            return;
        }
        let area = Rect::from_min_max(rect.left_bottom() + vec2(8.0, -62.0), rect.right_bottom() + vec2(-8.0, -30.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::left_to_right(egui::Align::Center)));
        egui::Frame::popup(child.style()).show(&mut child, |ui| {
            ui.horizontal(|ui| {
                // What the pen draws (R13.3), chosen by its button in the ribbon (R15.24).
                ui.label(egui::RichText::new(tr(self.pen_kind.title())).strong());
                ui.separator();
                let mut t = self.wall_thickness.unwrap_or(walls::OUTER_WALL);
                if !matches!(self.pen_kind, PenKind::Fence | PenKind::Bound) {
                    ui.label(tr("Thickness of new walls")).on_hover_text(tr(THICKNESS_TIP));
                    if thickness_picker(ui, "newwall", &mut t) {
                        self.wall_thickness = Some(t);
                    }
                }
                // The next wall by dimension, from the end of the last one (R7.6).
                if let Some(&from) = self.wall_points.last() {
                    ui.separator();
                    ui.label(tr("Next wall")).on_hover_text(tr("Its length and its angle (0° along x, 90° along z); walls are drawn at any angle, along x or z when close to them; Shift while clicking draws in steps of 15°"));
                    ui.add(egui::DragValue::new(&mut self.wall_dim.0).speed(10.0).range(panel::MIN_WALL..=100_000.0).clamp_existing_to_range(false).suffix(" mm"));
                    ui.add(egui::DragValue::new(&mut self.wall_dim.1).speed(1.0).range(-360.0..=360.0).clamp_existing_to_range(false).suffix(" °"));
                    if ui.button(tr("Set wall")).clicked() {
                        let (length, angle) = self.wall_dim;
                        self.set_next_wall(prj, level, from, length, angle);
                    }
                }
            });
        });
    }

    /// The level whose floor plan is shown, if one drawn from walls.
    fn shown_level(&self, prj: &Project) -> Option<u64> {
        self.level_open.map(|l| l.0).or_else(|| wall_level(prj, self.enclosure).map(|l| l.0))
    }

    /// The properties of the wall or the door or window selected in the floor plan of a
    /// level (R7.4): its size, thickness, the clear widths beside it (R7.5) and the way a
    /// door opens; `true` when one is shown.
    pub(super) fn level_item_properties(&mut self, ui: &mut egui::Ui, prj: &mut Project) -> bool {
        let Some(level) = self.shown_level(prj) else { return false };
        // A device selected: how its cables are laid (R8.2), above its properties.
        if self.level_wall.is_none() && self.level_opening.is_none() && self.selection.len() == 1 {
            self.cable_laying(ui, prj);
        }
        if let Some((w, o)) = self.level_opening.and_then(|id| walls::wall_opening(prj, level, id).ok()) {
            self.opening_properties(ui, prj, level, &w, &o);
            return true;
        }
        // A garden fence selected (R16.27): its length; its ends are dragged with the arrow.
        if let Some(f) = self.level_fence.and_then(|id| bld::level_by_id(&prj.layout, level)?.fences.iter().find(|f| f.id == id).cloned()) {
            ui.label(egui::RichText::new(tr("Garden fence")).strong());
            egui::Grid::new("levelfence").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label(tr("Length"));
                ui.label(format!("{:.0} mm", f.length()));
                ui.end_row();
                ui.label(tr("Height"));
                ui.label(format!("{:.0} mm", walls::FENCE_HEIGHT));
                ui.end_row();
            });
            ui.label(egui::RichText::new(tr("Drag the ends of the fence with the arrow to move them; Del removes it")).weak());
            if ui.button(tr("Remove fence")).clicked() {
                self.status = match walls::remove_fence(prj, level, f.id) {
                    Ok(()) => tr("Garden fence removed").to_string(),
                    Err(e) => e,
                };
                self.level_fence = None;
            }
            return true;
        }
        let Some(w) = self.level_wall.and_then(|id| bld::level_by_id(&prj.layout, level)?.walls.iter().find(|w| w.id == id).cloned()) else { return false };
        // What the path is (R15.6, R17.1): a wall, a window front (glass over its length) or
        // a room boundary.
        let now = match walls::WallKind::of(&w) {
            walls::WallKind::Wall => PenKind::Wall,
            walls::WallKind::WindowFront => PenKind::WindowFront,
            walls::WallKind::Bound => PenKind::Bound,
            walls::WallKind::Fence => PenKind::Fence,
        };
        ui.label(egui::RichText::new(tr(now.title())).strong());
        if let Some(kind) = kind_picker(ui, now) {
            let to = match kind {
                PenKind::WindowFront => walls::WallKind::WindowFront,
                PenKind::Bound => walls::WallKind::Bound,
                PenKind::Fence => walls::WallKind::Fence,
                PenKind::Wall | PenKind::Pillar => walls::WallKind::Wall,
            };
            let t = matches!(now, PenKind::Bound | PenKind::Fence).then(|| self.wall_thickness.unwrap_or(walls::OUTER_WALL)).filter(|_| w.thickness <= walls::BOUND);
            self.status = match walls::set_wall_kind(prj, level, w.id, to, t) {
                Ok(()) => tr_fmt!("Now a {}", tr(kind.title())),
                Err(e) => e,
            };
            return true;
        }
        if w.bound {
            // A room boundary (R16.10) or a fence closing an area (R17.12): its length,
            // removed like a wall.
            let tip = if w.fence { tr("A garden fence: it closes in the area with the walls and fences round it") } else { tr("No wall: it closes the room with the walls; nothing is built or mounted on it") };
            ui.label(egui::RichText::new(tip).weak().small());
            // Its length and angle as a wall's (R19.8).
            egui::Grid::new("levelbound").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                if let Err(e) = length_and_angle(ui, prj, level, &w) {
                    self.status = e;
                }
            });
            // A gate in a garden fence (R18.11): a door of it, dragged and removed like one.
            if w.fence && ui.button(tr("Add gate")).on_hover_text(tr("A gate in the middle of the fence; drag it along the fence, Del removes it")).clicked() {
                self.status = match walls::add_opening(prj, level, w.id, Opening::Door, None, None, None, openecraft_core::model::panel::Swing::default(), true) {
                    Ok(id) => {
                        self.level_opening = Some(id);
                        tr("Gate added").to_string()
                    }
                    Err(e) => e,
                };
            }
            if ui.button(if w.fence { tr("Remove fence") } else { tr("Remove room boundary") }).on_hover_text(tr("Removes the room boundary; its room stays where it can (Del)")).clicked() {
                self.status = self.remove_wall(prj, level, w.id);
            }
            return true;
        }
        let (left, right) = walls::clear_widths(prj, level, w.id).unwrap_or((None, None));
        let n = w.left();
        // The sides as seen on the floor plan (z down).
        let side = |n: [f32; 2]| if n[1].abs() > 0.5 { if n[1] < 0.0 { tr("Clear width above") } else { tr("Clear width below") } } else if n[0] < 0.0 { tr("Clear width to the left") } else { tr("Clear width to the right") };
        egui::Grid::new("levelwall").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            if let Err(e) = length_and_angle(ui, prj, level, &w) {
                self.status = e;
            }
            ui.label(tr("Wall thickness")).on_hover_text(tr(THICKNESS_TIP));
            let mut t = w.thickness;
            if thickness_picker(ui, "wall", &mut t) {
                if let Err(e) = walls::set_wall(prj, level, w.id, None, None, Some(t), false) {
                    self.status = e;
                }
            }
            ui.end_row();
            // The facade on its outside (R15.25), switched on and set for an outer wall (R16.12).
            // (Not for a window front: glass has no facade, R20.4.)
            if !w.glass && bld::level_by_id(&prj.layout, level).is_some_and(|lv| walls::outer_side(lv, &w).is_some()) {
                let mut on = w.facade > 0.0;
                ui.checkbox(&mut on, tr("Facade")).on_hover_text(tr("Thickness of the facade (insulation, cladding) on the outside of an outer wall: devices outside sit on it"));
                let mut f = w.facade;
                let changed = ui.add_enabled(on, egui::DragValue::new(&mut f).speed(5.0).range(0.0..=1000.0).clamp_existing_to_range(false).suffix(" mm").update_while_editing(false)).changed();
                if on != (w.facade > 0.0) || changed {
                    let f = if !on { 0.0 } else if f > 0.0 { f } else { walls::FACADE };
                    if let Err(e) = walls::set_facade(prj, level, w.id, f) {
                        self.status = e;
                    }
                }
                ui.end_row();
            }
            // Placed by dimension: the clear width to the next wall on either side.
            for (clear, sign, dir) in [(left, 1.0, n), (right, -1.0, [-n[0], -n[1]])] {
                let Some(clear) = clear else { continue };
                ui.label(side(dir)).on_hover_text(tr("From the face of this wall to the face of the next wall parallel to it; type a width to move the wall there"));
                let mut v = clear;
                if ui.add(egui::DragValue::new(&mut v).speed(10.0).range(0.0..=100_000.0).clamp_existing_to_range(false).suffix(" mm").update_while_editing(false)).changed() {
                    let want = (v / 10.0).round() * 10.0;
                    self.status = match walls::move_wall(prj, level, w.id, sign * (clear - want)) {
                        Ok(done) if (done - sign * (clear - want)).abs() > 0.5 => tr_fmt!("Wall moved by {} mm: it stops before the room beside it would be narrower than {} mm", format!("{done:.0}"), format!("{:.0}", walls::MIN_ROOM)),
                        Ok(_) => String::new(),
                        Err(e) => e,
                    };
                    openecraft_core::installation::retag_orphans(prj);
                }
                ui.end_row();
            }
            if !w.glass {
                ui.label(tr("Doors and windows"));
                ui.label(w.openings.len().to_string());
                ui.end_row();
            }
        });
        ui.horizontal(|ui| {
            if ui.button(tr("Split at the walls across")).on_hover_text(tr("Splits the wall where walls across it end at it or cross it; the parts stay apart (not joined in line again)")).clicked() {
                self.status = match walls::split_wall(prj, level, w.id) {
                    Ok(parts) => tr_fmt!("Wall split into {} walls", parts.len()),
                    Err(e) => e,
                };
                self.level_wall = None;
            }
            if w.apart && ui.button(tr("Join in line")).on_hover_text(tr("Joins the wall again with the walls in line with it that it meets")).clicked() {
                self.status = match walls::join_wall(prj, level, w.id) {
                    Ok(0) => tr("No wall in line with it to join").to_string(),
                    Ok(n) => tr_fmt!("Wall joined with {} walls", n),
                    Err(e) => e,
                };
            }
            if ui.button(tr("Remove wall")).on_hover_text(tr("Removes the wall with its doors and windows; an outer wall leaves a room boundary so that its room stays (Del)")).clicked() {
                self.status = self.remove_wall(prj, level, w.id);
            }
        });
        true
    }

    /// How the cables of the device selected are laid: on the surface, flush in the
    /// wall (along the installation zones) or in the floor, or as the project lays them.
    fn cable_laying(&mut self, ui: &mut egui::Ui, prj: &mut Project) {
        use openecraft_core::model::routing3d::Laying;
        let Some(&id) = self.selection.iter().next() else { return };
        let Some(tag) = prj.layout.enclosures.iter().find_map(|e| e.item(id)).map(|it| it.tag.clone()).filter(|t| !t.is_empty()) else { return };
        let mut cables: Vec<String> = self.level_circuits.1.iter().flat_map(|c| &c.legs).filter(|l| (l.from == tag || l.to == tag) && !l.cable.is_empty()).map(|l| l.cable.clone()).collect();
        cables.sort();
        cables.dedup();
        if cables.is_empty() {
            return;
        }
        let default = prj.layout.routing.laying;
        ui.label(egui::RichText::new(tr("Laying of its cables")).strong()).on_hover_text(tr("Flush in the wall: the cable runs in the installation zones; in the floor: in the screed, up the walls in the vertical zones"));
        egui::Grid::new("levellaying").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            for c in &cables {
                ui.label(c);
                let own = prj.layout.laying.get(c).copied();
                let shown = own.map_or_else(|| tr_fmt!("As the project ({})", tr(default.title())), |l| tr(l.title()).to_string());
                egui::ComboBox::from_id_salt(("laying", c.as_str())).selected_text(shown).show_ui(ui, |ui| {
                    if ui.selectable_label(own.is_none(), tr_fmt!("As the project ({})", tr(default.title()))).clicked() {
                        prj.layout.laying.remove(c);
                    }
                    for l in Laying::ALL {
                        if ui.selectable_label(own == Some(l), tr(l.title())).clicked() {
                            prj.layout.laying.insert(c.clone(), l);
                        }
                    }
                });
                ui.end_row();
            }
        });
        ui.separator();
    }

    /// The door, window, penetration or entry `o` of wall `w` selected: its width,
    /// height, sill, how a door opens and the side it opens to.
    fn opening_properties(&mut self, ui: &mut egui::Ui, prj: &mut Project, level: u64, w: &BuildingWall, o: &openecraft_core::model::panel::WallOpening) {
        // (A door of a garden fence is its gate, R19.14.)
        ui.label(egui::RichText::new(if w.fence { tr("Gate") } else { tr(o.opening.title()) }).strong());
        let (mut width, mut height, mut sill, mut swing, mut at) = (o.width, o.height, o.sill, o.swing, o.at);
        let mut changed = false;
        egui::Grid::new("levelopening").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            ui.label(tr("Width"));
            changed |= ui.add(egui::DragValue::new(&mut width).speed(10.0).range(100.0..=w.length()).clamp_existing_to_range(false).suffix(" mm")).changed();
            ui.end_row();
            ui.label(tr("Height"));
            changed |= ui.add(egui::DragValue::new(&mut height).speed(10.0).range(100.0..=4000.0).clamp_existing_to_range(false).suffix(" mm")).changed();
            ui.end_row();
            ui.label(tr("From the start of the wall")).on_hover_text(tr("Its left edge, mm from the first end of its wall"));
            changed |= ui.add(egui::DragValue::new(&mut at).speed(10.0).range(0.0..=w.length()).clamp_existing_to_range(false).suffix(" mm").update_while_editing(false)).changed();
            ui.end_row();
            if o.opening != Opening::Door {
                ui.label(tr("Sill"));
                changed |= ui.add(egui::DragValue::new(&mut sill).speed(10.0).range(0.0..=4000.0).clamp_existing_to_range(false).suffix(" mm")).changed();
                ui.end_row();
            } else {
                ui.label(tr("Opens"));
                egui::ComboBox::from_id_salt("doorswing").selected_text(tr(swing.title())).show_ui(ui, |ui| {
                    for s in Swing::ALL {
                        changed |= ui.selectable_value(&mut swing, s, tr(s.title())).changed();
                    }
                });
                ui.end_row();
            }
        });
        let flip = ui.button(tr("Other side")).on_hover_text(tr("Opens to the other side of the wall")).clicked();
        if changed || flip {
            let side = flip.then_some(!o.left);
            let at = ((at - o.at).abs() > 0.5).then_some(at);
            self.status = match walls::set_opening(prj, level, o.id, at, Some((width, height)), Some(sill), Some(swing), side) {
                Ok(()) => String::new(),
                Err(e) => e,
            };
        }
        if ui.button(tr("Remove")).on_hover_text(tr("Removes the door or window (Del)")).clicked() {
            let _ = walls::remove_opening(prj, level, o.id);
            self.level_opening = None;
        }
    }
}

/// A wall thickness in one field (R8.14, like a zoom box): typed in ("240", "240 mm"), or
/// one of the usual ones from the arrow in the same frame. Changed: `true`.
pub fn thickness_picker(ui: &mut egui::Ui, id: &str, t: &mut f32) -> bool {
    let mut changed = false;
    // A value field like the others, with the usual thicknesses by name beside it (R11.14).
    {
        ui.horizontal(|ui| {
            // Dragged larger or smaller like the other values, or typed (R10.14).
            let mut v = *t;
            let r = ui.add(egui::DragValue::new(&mut v).range(10.0..=walls::MAX_THICKNESS).clamp_existing_to_range(false).speed(5.0).max_decimals(0).suffix(" mm").update_while_editing(false)).on_hover_text(tr(THICKNESS_TIP));
            if r.changed() && (v - *t).abs() > 0.01 {
                *t = v;
                changed = true;
            }
            // The arrow of the list of usual thicknesses, in the same frame.
            let usual = THICKNESSES.iter().find(|(_, v)| (*t - v).abs() < 0.5).map_or_else(String::new, |(name, _)| tr(name).to_string());
            egui::ComboBox::from_id_salt(("thickness", id)).selected_text(usual).width(150.0).show_ui(ui, |ui| {
                for (name, v) in THICKNESSES {
                    if ui.selectable_label((*t - v).abs() < 0.5, tr(name)).clicked() {
                        *t = v;
                        changed = true;
                    }
                }
            })
            .response
            .on_hover_text(tr("Usual thicknesses"));
        });
    }
    changed
}

/// The usual wall thicknesses, mm: masonry outer walls, inner walls, partitions.
const THICKNESSES: [(&str, f32); 7] = [
    (tr_const!("365 mm (outer wall)"), 365.0),
    (tr_const!("300 mm (outer wall)"), 300.0),
    (tr_const!("240 mm (bearing wall)"), 240.0),
    (tr_const!("175 mm (inner wall)"), 175.0),
    (tr_const!("115 mm (inner wall)"), 115.0),
    (tr_const!("100 mm (drywall)"), 100.0),
    (tr_const!("75 mm (drywall)"), 75.0),
];

const THICKNESS_TIP: &str = tr_const!("Every wall has a thickness of its own. Outer and inner walls differ only in the thickness they start with (365 or 115 mm); a wall is an outer wall by where it stands.");

/// Where the plan symbols of `items` are drawn at zoom `zoom` (`to_screen`: building floor
/// plan to screen): their places in mm of a page at [`symbol_scale`] (moved apart), the
/// way from their wall into the room, and the middle of each on the screen (in front of
/// its wall), where a press picks it.
fn plan_symbols(items: &[openecraft_core::installation::Placed], bp: &panel::SitePose, to_screen: impl Fn([f32; 2]) -> Pos2, zoom: f32) -> (Vec<P>, Vec<Option<P>>, Vec<Pos2>) {
    let sz = symbol_scale(zoom);
    let mut at: Vec<P> = items.iter().map(|i| { let v = bp.local([i.at[0], 0.0, i.at[1]]); let c = to_screen([v[0], v[2]]); p(c.x / sz, c.y / sz) }).collect();
    let into: Vec<Option<P>> = items.iter().map(|i| i.facing.map(|f| { let v = bp.unturn([f[0], 0.0, f[1]]); p(v[0], v[2]) })).collect();
    let heights: Vec<f32> = items.iter().map(|i| i.height).collect();
    openecraft_core::render::installation_plan::stack_close(&mut at, &into, &heights, 2.4);
    let centres = at.iter().zip(&into).map(|(q, f)| { let f = f.unwrap_or(p(0.0, 0.0)); Pos2::new((q.x + f.x * 1.2) * sz, (q.y + f.y * 1.2) * sz) }).collect();
    (at, into, centres)
}

/// Pixels per mm of a page the plan symbols are drawn with at zoom `zoom` (px per mm of
/// the building): they grow with it, 3 at a whole level.
fn symbol_scale(zoom: f32) -> f32 {
    (zoom * 60.0).clamp(2.5, 9.0)
}

impl PanelUi {
    /// Removes wall `id` of level `level` (R17.10: at once, no question; R17.7: an outer
    /// wall leaves a room boundary); rooms joined by it give their devices the location of
    /// the room they are in now. The message to show.
    fn remove_wall(&mut self, prj: &mut Project, level: u64, id: u64) -> String {
        let outer = bld::level_by_id(&prj.layout, level).and_then(|lv| lv.walls.iter().find(|w| w.id == id).map(|w| !w.bound && walls::outer_side(lv, w).is_some())).unwrap_or(false);
        match walls::set_wall(prj, level, id, None, None, None, true) {
            Ok(()) if outer => tr("Wall removed: a room boundary keeps its room closed").to_string(),
            Ok(()) => {
                self.level_wall = None;
                match openecraft_core::installation::retag_orphans(prj).len() {
                    0 => tr("Wall removed").to_string(),
                    n => tr_fmt!("Wall removed: {} devices took the location of the room they are in now", n),
                }
            }
            Err(e) => e,
        }
    }
}

/// The tags of the symbols at `centres` (screen, `sym` px round) written beside them in a
/// size following the zoom (`zoom`: px per mm): to the right, else left, above or below where
/// nothing is drawn yet; a tag finding no free place, or all of them when they would be
/// too small to read, are left out (zoom in to see them); `names` (of the rooms) are kept
/// free too.
#[allow(clippy::too_many_arguments)]
fn draw_tags(painter: &egui::Painter, tags: &[&str], centres: &[Pos2], sym: f32, zoom: f32, color: egui::Color32, names: Vec<Rect>, walls: &[Vec<Pos2>]) {
    // 220 mm high on the floor, 6.5 to 15 px.
    let size = (220.0 * zoom).min(15.0);
    if size < 6.5 {
        return;
    }
    let mut taken: Vec<Rect> = centres.iter().map(|c| Rect::from_center_size(*c, vec2(2.0 * sym, 2.0 * sym))).collect();
    // The names of the rooms too (after the symbols: index k of a tag is its symbol).
    taken.extend(names);
    for (k, tag) in tags.iter().enumerate().filter(|(_, t)| !t.is_empty()) {
        let galley = painter.layout_no_wrap(tag.to_string(), egui::FontId::proportional(size), color);
        let s = galley.size();
        let c = centres[k];
        let gap = sym + 3.0;
        let far = gap + s.y;
        let places = [
            Pos2::new(c.x + gap, c.y - s.y / 2.0),
            Pos2::new(c.x - gap - s.x, c.y - s.y / 2.0),
            Pos2::new(c.x - s.x / 2.0, c.y - gap - s.y),
            Pos2::new(c.x - s.x / 2.0, c.y + gap),
            Pos2::new(c.x + gap, c.y - s.y * 1.5),
            Pos2::new(c.x + gap, c.y + s.y * 0.5),
            Pos2::new(c.x - gap - s.x, c.y - s.y * 1.5),
            Pos2::new(c.x - gap - s.x, c.y + s.y * 0.5),
            // Further off the symbol, into the room.
            Pos2::new(c.x - s.x / 2.0, c.y + far),
            Pos2::new(c.x - s.x / 2.0, c.y - far - s.y),
            Pos2::new(c.x + far, c.y + s.y * 0.5),
            Pos2::new(c.x - far - s.x, c.y + s.y * 0.5),
            Pos2::new(c.x + far, c.y - s.y * 1.5),
            Pos2::new(c.x - far - s.x, c.y - s.y * 1.5),
        ];
        let free = places
            .iter()
            .map(|q| Rect::from_min_size(*q, s))
            .find(|r| !taken.iter().enumerate().any(|(j, t)| j != k && t.intersects(r.shrink(1.0))) && !walls.iter().any(|w| rect_hits_polygon(r.shrink(1.0), w)));
        if let Some(r) = free {
            painter.galley(r.min, galley, color);
            taken.push(r);
        }
    }
}

/// Whether rectangle `r` and the convex polygon `poly` (on screen) overlap.
fn rect_hits_polygon(r: Rect, poly: &[Pos2]) -> bool {
    let inside = |q: Pos2| {
        let n = poly.len();
        let side = |i: usize| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)
        };
        (0..n).all(|i| side(i) >= 0.0) || (0..n).all(|i| side(i) <= 0.0)
    };
    let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    if corners.iter().any(|&q| inside(q)) || poly.iter().any(|q| r.contains(*q)) {
        return true;
    }
    // Edges crossing.
    let cross = |a: Pos2, b: Pos2, c: Pos2, d: Pos2| {
        let o = |p: Pos2, q: Pos2, t: Pos2| (q.x - p.x) * (t.y - p.y) - (q.y - p.y) * (t.x - p.x);
        o(a, b, c) * o(a, b, d) < 0.0 && o(c, d, a) * o(c, d, b) < 0.0
    };
    (0..poly.len()).any(|i| (0..4).any(|j| cross(poly[i], poly[(i + 1) % poly.len()], corners[j], corners[(j + 1) % 4])))
}

/// The parts of the segment from `a` to `b` (along x or z) not inside one of `rects` but
/// the one at `skip` (a rectangle touching the segment with its edge covers it too).
fn uncovered(a: [f32; 2], b: [f32; 2], rects: &[([f32; 2], [f32; 2])], skip: usize) -> Vec<([f32; 2], [f32; 2])> {
    let k = if (b[0] - a[0]).abs() > (b[1] - a[1]).abs() { 0 } else { 1 };
    let c = 1 - k;
    let (lo, hi) = (a[k].min(b[k]), a[k].max(b[k]));
    let mut cuts: Vec<(f32, f32)> = rects
        .iter()
        .enumerate()
        // A wall whose end lies on this edge covers it too (R11.12: the mouth of a wall ending
        // at the face of another has no line across it, as where a wall runs through).
        .filter(|(j, (rlo, rhi))| *j != skip && a[c] > rlo[c] - 0.5 && a[c] < rhi[c] + 0.5)
        .map(|(_, (rlo, rhi))| (rlo[k].max(lo), rhi[k].min(hi)))
        .filter(|(x0, x1)| x1 > x0)
        .collect();
    cuts.sort_by(|x, y| x.0.total_cmp(&y.0));
    let pt = |v: f32| {
        let mut q = a;
        q[k] = v;
        q
    };
    let mut out = Vec::new();
    let mut from = lo;
    for (x0, x1) in cuts {
        if x0 > from + 0.01 {
            out.push((pt(from), pt(x0)));
        }
        from = from.max(x1);
    }
    if hi > from + 0.01 {
        out.push((pt(from), pt(hi)));
    }
    out
}

/// `color` laid over `ground` with opacity `a`, as one opaque colour: walls overlapping at
/// their corners keep one shade.
pub(super) fn opaque(ground: egui::Color32, color: egui::Color32, a: f32) -> egui::Color32 {
    let mix = |g: u8, c: u8| (f32::from(g) + (f32::from(c) - f32::from(g)) * a).round() as u8;
    egui::Color32::from_rgb(mix(ground.r(), color.r()), mix(ground.g(), color.g()), mix(ground.b(), color.b()))
}

#[cfg(test)]
mod tests;
