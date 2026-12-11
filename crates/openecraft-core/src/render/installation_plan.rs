//! Installation plan pages: the rooms of one level of a building seen from above with
//! their walls, doors and windows, the installation devices with their symbols (IEC
//! 60617-11) and tags, the connections of the circuits and a legend of the circuits,
//! at a drawing scale (that of the page or the largest that fits), centred on the rooms
//! chosen and cut off at the edge of the drawing area.

use super::*;
use crate::panel::EnclosureExt;
use crate::installation::{self, Placed};
use crate::model::panel::Opening;

mod dimensions;
mod elevation;
pub mod labels;
pub use elevation::{facade_faces, facade_picture, FacadePicture};

/// Size of a symbol (radius, mm on the page).
const SYMBOL: f32 = 2.4;
/// Width of a column of the legend of the circuits at its text height of 2.2 mm.
const LEGEND: f32 = 62.0;

/// Text height in mm on the page of a font size in pt as printed (the exports print a
/// text of height `h` mm at `h × 1.25` mm em size).
pub fn pt_to_mm(pt: f32) -> f32 {
    pt.max(1.0) * 25.4 / 72.0 / 1.25
}
const THIN: f32 = 0.18;
/// Least thickness of a wall on the page (mm).
const WALL: f32 = 0.5;

/// Colours of the circuits (by their index), shared with the site plan on screen.
pub const CIRCUIT_COLORS: [[u8; 3]; 8] = [[220, 70, 60], [40, 130, 220], [40, 160, 80], [200, 130, 20], [150, 80, 200], [20, 160, 170], [200, 60, 150], [120, 120, 40]];

/// The colour of the circuit with index `k`.
pub fn circuit_color(k: usize) -> [u8; 3] {
    CIRCUIT_COLORS[k % CIRCUIT_COLORS.len()]
}

/// Maps the plant (x, z, mm) onto the page: `lo` of the plant at `origin`, 1 : `n`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Map {
    lo: [f32; 2],
    origin: P,
    n: f32,
}

impl Map {
    /// Where a point of the plant lies on the page.
    pub fn at(&self, q: [f32; 2]) -> P {
        p(self.origin.x + (q[0] - self.lo[0]) / self.n, self.origin.y + (q[1] - self.lo[1]) / self.n)
    }

    /// The point of the plant a point of the page shows.
    pub fn plant(&self, q: P) -> [f32; 2] {
        [self.lo[0] + (q.x - self.origin.x) * self.n, self.lo[1] + (q.y - self.origin.y) * self.n]
    }

    /// The scale of the page: 1 : n.
    pub fn scale(&self) -> f32 {
        self.n
    }
}

/// Radius of the symbols of the devices on a plan page, mm on the page.
pub fn symbol_radius(page: &Page) -> f32 {
    SYMBOL * page.plan.symbol_scale.clamp(10.0, 1000.0) / 100.0
}

/// A point of a room (x, z of the room) in the plant.
fn plant(pose: &panel::SitePose, q: [f32; 2]) -> [f32; 2] {
    let v = pose.apply([q[0], 0.0, q[1]]);
    [v[0], v[2]]
}

/// How an installation plan page is laid out: the rooms of its level, those it is about,
/// the circuits and the installation devices on the level, the area of the plan and the
/// box of the legend, and where the plant lies on the page.
struct Arranged<'a> {
    building: &'a crate::model::panel::Building,
    level: &'a crate::model::panel::Level,
    rooms: Vec<usize>,
    poses: Vec<panel::SitePose>,
    circuits: Vec<installation::Circuit>,
    items: Vec<Placed>,
    shown: Vec<usize>,
    lbox: Option<(P, usize, f32)>,
    bottom: f32,
    area: (P, P),
    map: Map,
    fixed: bool,
    /// On the grounds: the levels of the buildings whose floor plans are drawn with them
    /// (R21.1).
    others: Vec<&'a crate::model::panel::Level>,
}

/// The levels of the buildings a page of the grounds (`building`) shows the floor plans
/// of: those named in [`PlanView::levels`] (as `level_label` names them), none on the
/// plan of a building (R21.1).
pub fn levels_with_grounds<'a>(layout: &'a crate::model::panel::Layout, building: &crate::model::panel::Building, view: &PlanView) -> Vec<&'a crate::model::panel::Level> {
    if !building.grounds || view.levels.is_empty() {
        return Vec::new();
    }
    layout.buildings.iter().filter(|b| !b.grounds).flat_map(|b| b.levels.iter().filter(move |l| view.levels.contains(&panel::buildings::level_label(b, l, " ")))).collect()
}

/// The distance of point `q` from the segment `a`–`b`.
fn seg_dist(q: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    (q[0] - a[0] - t * dx).hypot(q[1] - a[1] - t * dy)
}

/// What a page of level `level` shows instead of a plan.
enum Empty {
    NoLevel,
    NoRooms,
}

fn arrange<'a>(prj: &'a Project, an: &Analysis, page: &Page, level: u64, frame: &crate::frame::PlotFrame) -> Result<Arranged<'a>, Empty> {
    let layout = &prj.layout;
    let (building, lv) = layout.buildings.iter().find_map(|b| b.levels.iter().find(|l| l.id == level).map(|l| (b, l))).ok_or(Empty::NoLevel)?;
    let view = &page.plan;
    let dims = is_dimension_plan(page);
    let mut rooms = panel::buildings::rooms_with_outdoor(layout, level);
    let poses = panel::site_poses(prj);
    // The outdoor areas of the grounds (another level) are not drawn on the plan of a
    // building, only their devices at it (R20.10); its own ones are.
    let own: Vec<[f32; 2]> = panel::buildings::rooms_on(layout, level).into_iter().filter(|&ri| !layout.enclosures[ri].outdoor).flat_map(|ri| panel::outline(&layout.enclosures[ri]).into_iter().map(move |q| (ri, q))).map(|(ri, q)| plant(&poses[ri], q)).collect();
    let site: Vec<usize> = rooms.iter().copied().filter(|&ri| layout.enclosures[ri].outdoor && layout.enclosures[ri].level != level && panel::buildings::is_grounds_level(layout, layout.enclosures[ri].level)).collect();
    // Those of the site drawn as rooms of their own (the old way): only those at the
    // building (within 2 m of its rooms), none on a dimension plan.
    let near = |ri: usize| {
        let e = &layout.enclosures[ri];
        if own.is_empty() || e.level == level {
            return true;
        }
        let (a, b) = panel::bounds(&panel::outline(e).into_iter().map(|q| plant(&poses[ri], q)).collect::<Vec<_>>());
        let (c, d) = panel::bounds(&own);
        a[0] < d[0] + 2000.0 && b[0] > c[0] - 2000.0 && a[1] < d[1] + 2000.0 && b[1] > c[1] - 2000.0
    };
    // (One chosen for the page is on it wherever it is, R10.10: only the garden.)
    rooms.retain(|&ri| !site.contains(&ri) && (!layout.enclosures[ri].outdoor || (!dims && (near(ri) || view.rooms.contains(&layout.enclosures[ri].name)))));
    if rooms.is_empty() && levels_with_grounds(layout, building, view).is_empty() {
        return Err(Empty::NoRooms);
    }
    // The rooms the page is about (all of the level when none of them is chosen).
    let chosen: Vec<usize> = rooms.iter().copied().filter(|&ri| view.rooms.contains(&layout.enclosures[ri].name)).collect();
    let about = if chosen.is_empty() { rooms.clone() } else { chosen };
    // Their extent in the plant with their walls.
    let mut pts: Vec<[f32; 2]> = Vec::new();
    for &ri in &about {
        let e = &layout.enclosures[ri];
        let t = e.wall();
        for w in panel::walls(e) {
            for q in [w.a, w.b] {
                pts.push(plant(&poses[ri], [q[0] - w.normal[0] * t, q[1] - w.normal[1] * t]));
            }
        }
    }
    // The walls of a level drawn from walls, with their thickness: all of them for the
    // whole level, else as thick as those round the rooms chosen (the rest is cut off).
    let bp = panel::buildings::building_pose(building);
    let corners = |w: &crate::model::panel::BuildingWall| {
        let (wlo, whi) = w.rect();
        [wlo, [wlo[0], whi[1]], whi, [whi[0], wlo[1]]].map(|q| { let v = bp.apply([q[0], 0.0, q[1]]); [v[0], v[2]] })
    };
    let focus = about.len() < rooms.len() && !pts.is_empty();
    if focus {
        let (rlo, rhi) = panel::bounds(&pts);
        // (The walls touching them.)
        let touch = |w: &&crate::model::panel::BuildingWall| { let (a, b) = panel::bounds(&corners(w)); a[0] < rhi[0] + 1.0 && b[0] > rlo[0] - 1.0 && a[1] < rhi[1] + 1.0 && b[1] > rlo[1] - 1.0 };
        let t = lv.walls.iter().filter(touch).map(|w| w.thickness).fold(0.0f32, f32::max).min(600.0);
        pts.push([rlo[0] - t, rlo[1] - t]);
        pts.push([rhi[0] + t, rhi[1] + t]);
    } else {
        pts.extend(lv.walls.iter().flat_map(corners));
    }
    // The floor plans of the buildings shown on the grounds, fitted onto the page too.
    let others = if dims { Vec::new() } else { levels_with_grounds(layout, building, view) };
    for o in &others {
        if let Some(ob) = layout.buildings.iter().find(|b| b.levels.iter().any(|l| l.id == o.id)) {
            let obp = panel::buildings::building_pose(ob);
            for w in &o.walls {
                let (wlo, whi) = w.rect();
                pts.extend([wlo, [wlo[0], whi[1]], whi, [whi[0], wlo[1]]].map(|q| { let v = obp.apply([q[0], 0.0, q[1]]); [v[0], v[2]] }));
            }
        }
        for ri in panel::buildings::rooms_on(layout, o.id) {
            pts.extend(panel::outline(&layout.enclosures[ri]).into_iter().map(|q| plant(&poses[ri], q)));
        }
    }
    let (mut lo, mut hi) = panel::bounds(&pts);
    let circuits: Vec<installation::Circuit> = installation::circuits(prj, &an.netlist, &an.connections, None);
    // The ceiling view: only what is mounted on the ceilings.
    let ceiling = view.projection == crate::model::PlanProjection::Ceiling;
    let on_ceiling = |i: &Placed| layout.enclosures[i.room].item(i.item).is_some_and(|it| it.face == Face::Roof);
    // The dimension plan: no devices, room round the drawing for the dimension lines.
    let mut items: Vec<Placed> = installation::items_of_level(prj, &poses, level).into_iter().filter(|i| !dims && (!ceiling || on_ceiling(i))).collect();
    if !site.is_empty() {
        // The devices of the grounds at the building: on the outside of its walls or in an
        // area of the grounds within 1.5 m of it, shown while the area is ticked or nothing.
        let ticked = |ri: usize| view.rooms.is_empty() || view.rooms.contains(&layout.enclosures[ri].name);
        let areas: Vec<(usize, Vec<[f32; 2]>)> = site.iter().map(|&ri| (ri, panel::outline(&layout.enclosures[ri]).into_iter().map(|q| plant(&poses[ri], q)).collect())).collect();
        let off = |o: &[[f32; 2]], q: [f32; 2]| if panel::inside_outline(o, q) { 0.0 } else { (0..o.len()).map(|k| seg_dist(q, o[k], o[(k + 1) % o.len()])).fold(f32::MAX, f32::min) };
        let (c, d) = if own.is_empty() { ([0.0; 2], [0.0; 2]) } else { panel::bounds(&own) };
        let at_building = |q: [f32; 2]| !own.is_empty() && q[0] > c[0] - 1500.0 && q[0] < d[0] + 1500.0 && q[1] > c[1] - 1500.0 && q[1] < d[1] + 1500.0;
        items.retain(|i| {
            if site.contains(&i.room) {
                return at_building(i.at) && ticked(i.room);
            }
            let outside = layout.enclosures[i.room].item(i.item).is_some_and(|it| panel::is_outside(it.face));
            match areas.iter().map(|(ri, o)| (*ri, off(o, i.at))).filter(|a| a.1 <= 1000.0).min_by(|a, b| a.1.total_cmp(&b.1)) {
                Some((ri, _)) if outside => ticked(ri),
                _ => true,
            }
        });
        for i in items.iter().filter(|i| site.contains(&i.room)) {
            (lo, hi) = ([lo[0].min(i.at[0] - 300.0), lo[1].min(i.at[1] - 300.0)], [hi[0].max(i.at[0] + 300.0), hi[1].max(i.at[1] + 300.0)]);
        }
    }
    let shown: Vec<usize> = (0..circuits.len()).filter(|k| items.iter().any(|i| about.contains(&i.room) && circuits[*k].has_item(i.item))).collect();
    let (lbox, bottom, (mut x0, mut y0, mut x1, mut y1)) = legend_layout(view, &circuits, &shown, frame);
    if dims {
        let m = dimensions::MARGIN;
        (x0, y0, x1, y1) = (x0 + m, y0 + m, x1 - m, y1 - m);
    }
    let real = ((hi[0] - lo[0]).max(1.0), (hi[1] - lo[1]).max(1.0));
    let fixed = page.scale > 1.0;
    let n = if fixed { page.scale } else { fit_scale(real, (x1 - x0, y1 - y0)) };
    let origin = p(x0 + ((x1 - x0) - real.0 / n) / 2.0, y0 + ((y1 - y0) - real.1 / n) / 2.0);
    let map = Map { lo, origin, n };
    // Rooms chosen: what lies round them is cut off at their walls.
    let area = if focus {
        let (a, b) = (map.at([lo[0], lo[1]]), map.at([hi[0], hi[1]]));
        (p(x0.max(a.x.min(b.x)), y0.max(a.y.min(b.y))), p(x1.min(a.x.max(b.x)), y1.min(a.y.max(b.y))))
    } else {
        (p(x0, y0), p(x1, y1))
    };
    // (The dimension lines lie round it.)
    let area = if dims { let m = dimensions::MARGIN; (p(area.0.x - m, area.0.y - m), p(area.1.x + m, area.1.y + m)) } else { area };
    Ok(Arranged { building, level: lv, rooms, poses, circuits, items, shown, lbox, bottom, area, map, fixed, others })
}

/// The legend of the circuits `shown` on a page: its box (top left, columns, column
/// width) and its lowest line, and the drawing area left beside or above / below it.
#[allow(clippy::type_complexity)]
fn legend_layout(view: &PlanView, circuits: &[installation::Circuit], shown: &[usize], frame: &crate::frame::PlotFrame) -> (Option<(P, usize, f32)>, f32, (f32, f32, f32, f32)) {
    let a = frame.area();
    let legend = view.legend && !shown.is_empty();
    let ls = pt_to_mm(view.legend_size) / 2.2;
    let lw = LEGEND * ls;
    let (mut x0, mut y0, mut x1, mut y1) = (a.min.x + 10.0, a.min.y + 10.0, a.max.x - 10.0, a.max.y - 16.0);
    let band = |cols: usize| 4.0 * ls + legend_rows(view, circuits, shown, cols, lw).iter().sum::<f32>() + 4.0;
    let cols = (((a.max.x - a.min.x) - 16.0) / lw).floor().max(1.0) as usize;
    // A band above or below keeps at least half of the area for the plan; what does not
    // fit into it is noted in the legend.
    let band_max = ((a.max.y - a.min.y) - 26.0) / 2.0;
    let mut bottom = 0.0;
    let lbox = if !legend {
        None
    } else {
        let (at, cols, b) = match view.legend_at {
            LegendAt::Right => {
                x1 = a.max.x - lw - 2.0;
                (p(x1 + 4.0, a.min.y + 10.0), 1, a.max.y - 12.0)
            }
            LegendAt::Left => {
                x0 = a.min.x + lw + 6.0;
                (p(a.min.x + 4.0, a.min.y + 10.0), 1, a.max.y - 12.0)
            }
            LegendAt::Top => {
                y0 = a.min.y + 6.0 + band(cols).min(band_max);
                (p(a.min.x + 8.0, a.min.y + 6.0), cols, y0 - 2.0)
            }
            LegendAt::Bottom => {
                y1 = a.max.y - 14.0 - band(cols).min(band_max);
                (p(a.min.x + 8.0, y1 + 4.0), cols, a.max.y - 12.0)
            }
        };
        bottom = b;
        Some((at, cols, lw))
    };
    (lbox, bottom, (x0, y0, x1, y1))
}

/// How an installation plan page lays the floor plan of its level out: to find the
/// point of the plant under a point of the page. Nothing for another page, for a page
/// without rooms and for a wall view or a façade.
pub fn page_map(prj: &Project, an: &Analysis, page_i: usize) -> Option<Map> {
    let page = prj.pages.get(page_i)?;
    let level = page.kind.plan_level()?;
    if page.plan.projection.is_elevation() {
        return None;
    }
    let frame = crate::frame::of_page(prj, page_i);
    arrange(prj, an, page, level, &frame).ok().map(|a| a.map)
}

/// What lies under the rooms of level `lv` on the page laid out by `map`: its reference
/// drawings (with `refs`; only the printed layers with `Some(true)`) and, drawn from
/// walls, its walls once (its rooms are drawn without walls of their own).
fn draw_under(d: &mut dyn Draw, prj: &Project, lv: &crate::model::panel::Level, map: &Map, refs: Option<bool>) {
    if let Some(print) = refs {
        let n = map.n;
        let to_page = super::ref_drawing::building_to_plant(prj, lv.id).then(&super::ref_drawing::Affine::scaled(1.0 / n, p(map.origin.x - map.lo[0] / n, map.origin.y - map.lo[1] / n)));
        for r in &lv.ref_drawings {
            super::ref_drawing::draw(d, r, &super::ref_drawing::Affine::of(r).then(&to_page), print);
        }
    }
    if let Some(bp) = prj.layout.buildings.iter().find(|b| b.levels.iter().any(|l| l.id == lv.id)).map(panel::buildings::building_pose) {
        // (A room boundary is not built: dashed, R16.10.)
        let built: Vec<_> = lv.walls.iter().filter(|w| !w.bound).cloned().collect();
        draw_walls(d, &built, &bp, map);
        for w in lv.walls.iter().filter(|w| w.bound) {
            let (a, b) = (bp.apply([w.a[0], 0.0, w.a[1]]), bp.apply([w.b[0], 0.0, w.b[1]]));
            d.line(map.at([a[0], a[2]]), map.at([b[0], b[2]]), THIN, Ink::Line, true);
        }
        // The facades of the outer walls: their outer line and their free ends (R15.25).
        for w in lv.walls.iter().filter(|w| !w.bound && w.facade > 0.0) {
            let Some((c, met)) = panel::walls::facade_band(lv, w) else { continue };
            let at = |q: [f32; 2]| { let v = bp.apply([q[0], 0.0, q[1]]); map.at([v[0], v[2]]) };
            d.line(at(c[2]), at(c[3]), THIN, Ink::Line, false);
            for (k, (i, j)) in [(3, 0), (1, 2)].into_iter().enumerate() {
                if !met[k] {
                    d.line(at(c[i]), at(c[j]), THIN, Ink::Line, false);
                }
            }
        }
    }
}

/// The floor plans of the buildings on the grounds (R21.1): the walls and rooms of the
/// levels `others`.
fn draw_others(d: &mut dyn Draw, prj: &Project, others: &[&crate::model::panel::Level], poses: &[panel::SitePose], map: &Map) {
    let layout = &prj.layout;
    for o in others {
        draw_under(d, prj, o, map, None);
        for ri in panel::buildings::rooms_on(layout, o.id).into_iter().filter(|&ri| layout.enclosures[ri].space == 0 && !layout.enclosures[ri].outdoor) {
            draw_room(d, prj, ri, &poses[ri], map);
        }
    }
}

/// The page is a dimension plan ([`PageKind::DimensionPlan`]; an installation plan page
/// with the dimension view of before too).
fn is_dimension_plan(page: &Page) -> bool {
    matches!(page.kind, PageKind::DimensionPlan(_)) || page.plan.projection == crate::model::PlanProjection::Dimensions
}

/// `refs`: the reference drawings of the level are drawn (only the printed layers with
/// `Some(true)`).
pub(super) fn draw_page(d: &mut dyn Draw, prj: &Project, an: &Analysis, page: &Page, level: u64, frame: &crate::frame::PlotFrame, refs: Option<bool>) {
    if page.plan.projection.is_elevation() {
        return elevation::draw_page(d, prj, an, page, level, frame);
    }
    let a = frame.area();
    let layout = &prj.layout;
    let ar = match arrange(prj, an, page, level, frame) {
        Ok(ar) => ar,
        Err(Empty::NoLevel) => {
            let msg = tr("Level not found - choose another one in the page properties");
            d.text(a.min + p(15.0, 25.0), msg, 4.0, Anchor::Left, VAnchor::Middle, Ink::Error);
            return;
        }
        Err(Empty::NoRooms) => {
            d.text(a.min + p(15.0, 25.0), tr("No rooms on this level"), 4.0, Anchor::Left, VAnchor::Middle, Ink::Text);
            return;
        }
    };
    let Arranged { building, level: lv, rooms, poses, circuits, items, shown, lbox, bottom, area: (lo_area, hi_area), map, fixed, others } = ar;
    let view = &page.plan;
    let circuit_of = |item: u64| circuits.iter().position(|c| c.has_item(item));
    let n = map.n;
    let (x0, y0, x1, y1) = (lo_area.x, lo_area.y, hi_area.x, hi_area.y);
    // What lies outside the drawing area (other rooms, a large scale) is cut off.
    let mut clip = Clip { d: &mut *d, lo: p(x0, y0), hi: p(x1, y1) };
    let d: &mut dyn Draw = &mut clip;
    draw_others(d, prj, &others, &poses, &map);
    draw_under(d, prj, lv, &map, refs);
    for &ri in rooms.iter().filter(|&&ri| layout.enclosures[ri].space == 0 || layout.enclosures[ri].outdoor) {
        draw_room(d, prj, ri, &poses[ri], &map);
    }
    // The dimension plan: the dimensions instead of devices, cabinets and legend.
    if is_dimension_plan(page) {
        let bp = panel::buildings::building_pose(building);
        dimensions::draw(d, prj, (lv, &bp), &rooms, &poses, &map, pt_to_mm(view.room_size).min(pt_to_mm(view.tag_size) * 1.2));
        let d = clip.d;
        let n_text = crate::graphics::scale_text(n);
        let scale = if fixed { tr_fmt!("Scale {}", n_text) } else { tr_fmt!("Scale {} (fitted)", n_text) };
        let caption = format!("{}  -  {}  -  {}", panel::buildings::level_label(building, lv, " "), tr("Dimension plan"), scale);
        d.text(p(a.min.x + 8.0, a.max.y - 7.0), &caption, 3.0, Anchor::Left, VAnchor::Middle, Ink::Text);
        return;
    }
    for &ri in &rooms {
        for ci in panel::cabinets_in(layout, ri) {
            cabinet(d, prj, ri, ci, &poses[ri], &map, (pt_to_mm(view.tag_size), view.cabinet_scale.clamp(10.0, 1000.0) / 100.0));
        }
    }
    let ink_of = |k: Option<usize>| match k {
        Some(k) if view.circuit_colors => Ink::Color(circuit_color(k)),
        _ => Ink::Line,
    };
    if view.connections {
        for (k, c) in circuits.iter().enumerate().filter(|(k, _)| shown.contains(k)) {
            for l in &c.legs {
                let on_level = |tag: &str| items.iter().any(|i| i.tag == tag);
                if !on_level(&l.from) && !on_level(&l.to) {
                    continue;
                }
                let (Some(f), Some(t)) = (installation::plan_point(prj, &poses, &l.from), installation::plan_point(prj, &poses, &l.to)) else { continue };
                let (f, t) = (map.at(f), map.at(t));
                // Along the walls: first along x, then along y.
                let corner = p(t.x, f.y);
                d.line(f, corner, THIN, ink_of(Some(k)), true);
                d.line(corner, t, THIN, ink_of(Some(k)), true);
            }
        }
    }
    let sym = symbol_radius(page);
    // Symbols that would lie on each other (a switch above a socket outlet) are drawn
    // one in front of the other out from their wall, as seen from above.
    let mut at: Vec<P> = items.iter().map(|i| map.at(i.at)).collect();
    let into: Vec<Option<P>> = items.iter().map(|i| i.facing.map(|f| p(f[0], f[1]))).collect();
    let heights: Vec<f32> = items.iter().map(|i| i.height).collect();
    stack_close(&mut at, &into, &heights, sym);
    // The names of the rooms: in the middle of the room, else the nearest place in it free
    // of the symbols (R8.10); their places are taken for the tags then.
    let mut names: Vec<(P, P)> = Vec::new();
    if view.room_names || view.room_descriptions {
        let rs = pt_to_mm(view.room_size);
        let symbols: Vec<(P, P)> = at.iter().map(|c| (p(c.x - sym, c.y - sym), p(c.x + sym, c.y + sym))).collect();
        for &ri in &rooms {
            let e = &layout.enclosures[ri];
            let description = room_description(prj, ri).filter(|_| view.room_descriptions);
            let lines: Vec<&str> = [view.room_names.then_some(e.name.as_str()), description].into_iter().flatten().collect();
            if lines.is_empty() {
                continue;
            }
            let outline: Vec<[f32; 2]> = panel::outline(e).into_iter().map(|q| plant(&poses[ri], q)).collect();
            // (An outdoor area's out of the buildings, R11.22.)
            let c = panel::buildings::name_point(prj, &poses, ri);
            let (olo, ohi) = panel::bounds(&outline.iter().map(|&q| { let v = map.at(q); [v.x, v.y] }).collect::<Vec<_>>());
            let mid = map.at(c);
            let tall = rs * 1.3 * lines.len() as f32;
            let wide = lines.iter().map(|l| printed_width(l, rs)).fold(0.0f32, f32::max);
            let block = |q: P| (p(q.x - wide / 2.0 - 0.5, q.y - tall / 2.0 - 0.3), p(q.x + wide / 2.0 + 0.5, q.y + tall / 2.0 + 0.3));
            let inside = |b: &(P, P)| b.0.x >= olo[0] && b.0.y >= olo[1] && b.1.x <= ohi[0] && b.1.y <= ohi[1];
            let free = |b: &(P, P)| !symbols.iter().chain(&names).any(|s| overlaps(*s, *b));
            let step = (tall / 2.0 + sym).max(1.0);
            let tries = std::iter::once(mid).chain((1..=8).flat_map(|k| {
                let r = k as f32 * step;
                [p(mid.x, mid.y - r), p(mid.x, mid.y + r), p(mid.x - r * 1.5, mid.y), p(mid.x + r * 1.5, mid.y)]
            }));
            let place = tries.into_iter().find(|&q| { let b = block(q); inside(&b) && free(&b) }).unwrap_or(mid);
            names.push(block(place));
            for (k, text) in lines.iter().enumerate() {
                let y = place.y + (k as f32 - (lines.len() - 1) as f32 / 2.0) * rs * 1.3;
                d.text(p(place.x, y), text, rs, Anchor::Center, VAnchor::Middle, Ink::Text);
            }
        }
    }
    for (idx, i) in items.iter().enumerate() {
        let k = circuit_of(i.item);
        let c = at[idx];
        let up = i.facing.map(|f| p(-f[0], -f[1]));
        // Devices of circuits the legend does not list (in neighbouring rooms) stay black.
        symbol_sized(d, prj, &i.symbol, c, up, ink_of(k.filter(|k| shown.contains(k))), sym);
        if let Some(page) = k.and_then(|k| circuits[k].page) {
            d.link(p(c.x - sym, c.y - sym), p(c.x + sym, c.y + sym), page);
        }
    }
    // The tags, all placed together (R12.6): each beside its symbol where it covers least –
    // no wall, no other room, no symbol, no name of a room, no other tag.
    if view.tags {
        let size = pt_to_mm(view.tag_size);
        let r2 = |r: (P, P)| ([r.0.x, r.0.y], [r.1.x, r.1.y]);
        let symbols: Vec<labels::Rect2> = at.iter().map(|c| r2((p(c.x - sym, c.y - sym), p(c.x + sym, c.y + sym)))).collect();
        let walls: Vec<labels::Rect2> = wall_boxes(prj, &lv.walls, building, &rooms, &poses, &map).into_iter().map(r2).collect();
        let names: Vec<labels::Rect2> = names.into_iter().map(r2).collect();
        // The rooms on the page: a tag stays in the room of its symbol (or out of the
        // rooms with a symbol outside).
        let outlines: Vec<Vec<[f32; 2]>> = rooms
            .iter()
            .filter(|&&ri| !layout.enclosures[ri].outdoor)
            .map(|&ri| panel::outline(&layout.enclosures[ri]).into_iter().map(|q| { let v = map.at(plant(&poses[ri], q)); [v.x, v.y] }).collect())
            .collect();
        let region = |q: P| outlines.iter().position(|o| panel::inside_outline(o, [q.x, q.y]));
        let texts: Vec<String> = items.iter().map(|i| if i.tag.is_empty() { String::new() } else { view.tag_parts.apply(&i.tag) }).collect();
        let places: Vec<Vec<(P, Anchor, f32)>> = items
            .iter()
            .enumerate()
            .map(|(idx, i)| if texts[idx].is_empty() { Vec::new() } else { tag_places(at[idx], i.facing.map(|f| p(f[0], f[1])), sym, (printed_width(&texts[idx], size), size)) })
            .collect();
        let sizes: Vec<(f32, f32)> = texts.iter().map(|t| (printed_width(t, size), size)).collect();
        let homes: Vec<Option<usize>> = items.iter().enumerate().map(|(idx, i)| { let f = i.facing.map_or(p(0.0, 0.0), |f| p(f[0], f[1])); region(p(at[idx].x + f.x * sym, at[idx].y + f.y * sym)) }).collect();
        let spots = tag_spots(&places, &sizes, &homes, &region, (&walls, &symbols, &names));
        for (idx, k) in labels::solve(&spots).into_iter().enumerate() {
            let Some(&(q, h, angle)) = places[idx].get(k) else { continue };
            if angle == 0.0 {
                d.text(q, &texts[idx], size, h, VAnchor::Middle, Ink::Text);
            } else {
                d.styled_text(q, &texts[idx], &TextStyle { angle, ..TextStyle::plain(size, h, VAnchor::Middle) }, Ink::Text);
            }
        }
    }
    let d = clip.d;
    if let Some(lb) = lbox {
        draw_legend(d, view, &circuits, &shown, lb, bottom);
    }
    let n_text = crate::graphics::scale_text(n);
    let scale = if fixed { tr_fmt!("Scale {}", n_text) } else { tr_fmt!("Scale {} (fitted)", n_text) };
    let caption = format!("{}  -  {}", panel::buildings::level_label(building, lv, " "), scale);
    d.text(p(a.min.x + 8.0, a.max.y - 7.0), &caption, 3.0, Anchor::Left, VAnchor::Middle, Ink::Text);
}

/// Symbols of size `sym` at `at` that would overlap are moved apart: a group of
/// overlapping ones on a wall (`into`: from the wall into the room) as a row out from the
/// wall – the lowest (by `height`) at the wall, the next in front of it, as seen from
/// above –, a group on the ceiling or the floor side by side along x, about its middle.
pub fn stack_close(at: &mut [P], into: &[Option<P>], height: &[f32], sym: f32) {
    let n = at.len();
    let mut group: Vec<usize> = (0..n).collect();
    let root = |g: &[usize], mut k: usize| {
        while g[k] != k {
            k = g[k];
        }
        k
    };
    // Only symbols facing the same way: two on both sides of a wall stay apart (R12.5).
    let same = |a: Option<P>, b: Option<P>| match (a, b) {
        (Some(a), Some(b)) => a.x * b.x + a.y * b.y > 0.9 * a.x.hypot(a.y) * b.x.hypot(b.y),
        (None, None) => true,
        _ => false,
    };
    for i in 0..n {
        for j in i + 1..n {
            if at[i].dist(at[j]) < 1.8 * sym && same(into[i], into[j]) {
                let (a, b) = (root(&group, i), root(&group, j));
                group[a.max(b)] = a.min(b);
            }
        }
    }
    let mut members: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for k in 0..n {
        members.entry(root(&group, k)).or_default().push(k);
    }
    let step = 2.2 * sym;
    for list in members.values().filter(|l| l.len() > 1) {
        let mid = list.iter().fold(p(0.0, 0.0), |s, &k| p(s.x + at[k].x, s.y + at[k].y));
        let mid = p(mid.x / list.len() as f32, mid.y / list.len() as f32);
        let mut order = list.clone();
        match into[list[0]] {
            Some(f) => {
                let len = f.x.hypot(f.y).max(1e-6);
                let f = p(f.x / len, f.y / len);
                let out = |q: P| (q.x - mid.x) * f.x + (q.y - mid.y) * f.y;
                // At the wall: where the one nearest to it is; along it: their middle.
                let wall = list.iter().map(|&k| out(at[k])).fold(f32::MAX, f32::min);
                let base = p(mid.x + f.x * wall, mid.y + f.y * wall);
                order.sort_by(|&a, &b| height.get(a).copied().unwrap_or(0.0).total_cmp(&height.get(b).copied().unwrap_or(0.0)).then(a.cmp(&b)));
                for (r, &k) in order.iter().enumerate() {
                    at[k] = p(base.x + f.x * r as f32 * step, base.y + f.y * r as f32 * step);
                }
            }
            None => {
                order.sort_by(|&a, &b| at[a].x.total_cmp(&at[b].x).then(a.cmp(&b)));
                for (r, &k) in order.iter().enumerate() {
                    let off = (r as f32 - (order.len() - 1) as f32 / 2.0) * step;
                    at[k] = p(mid.x + off, mid.y);
                }
            }
        }
    }
}

/// The area a text `size` (width, height mm) written at `at` with anchor `h` takes
/// (vertically centred), with a small margin.
fn tag_box(at: P, h: Anchor, (w, t): (f32, f32)) -> (P, P) {
    let x0 = match h {
        Anchor::Left => at.x,
        Anchor::Right => at.x - w,
        Anchor::Center => at.x - w / 2.0,
    };
    let m = t * 0.15;
    (p(x0 - m, at.y - t / 2.0 - m), p(x0 + w + m, at.y + t / 2.0 + m))
}

fn overlaps(a: (P, P), b: (P, P)) -> bool {
    a.0.x < b.1.x && b.0.x < a.1.x && a.0.y < b.1.y && b.0.y < a.1.y
}

/// The places for the tag (`size`: width, height mm) of a symbol at `c` of size `sym`, in
/// order of preference, each as point, anchor and angle: beside the symbol, never away
/// from it. On a wall (`into`: from the wall into the room) in front of it; on a wall
/// running up the page turned to run along the wall (R12.4: read from the right, as
/// drawings are read from below or from the right) in front of it or beside it along the
/// wall, level only after these; on the ceiling or the floor right, left, below, above.
fn tag_places(c: P, into: Option<P>, sym: f32, size: (f32, f32)) -> Vec<(P, Anchor, f32)> {
    let (w, t) = size;
    let gap = 0.6;
    let at = |d: P, r: f32| p(c.x + d.x * r, c.y + d.y * r);
    match into {
        Some(f) => {
            let reach = 2.0 * sym + gap;
            let along = p(-f.y, f.x);
            let back = p(-along.x, -along.y);
            if f.x.abs() > 0.5 {
                let h = if f.x > 0.0 { Anchor::Left } else { Anchor::Right };
                let mut v = vec![
                    (at(f, reach + t / 2.0 - gap), Anchor::Center, 90.0),
                    (at(along, sym + gap + w / 2.0), Anchor::Center, 90.0),
                    (at(back, sym + gap + w / 2.0), Anchor::Center, 90.0),
                    (at(f, reach), h, 0.0),
                    (p(c.x + f.x * reach, c.y - sym - t / 2.0), h, 0.0),
                    (p(c.x + f.x * reach, c.y + sym + t / 2.0), h, 0.0),
                    (at(along, sym + gap + t / 2.0), Anchor::Center, 0.0),
                    (at(back, sym + gap + t / 2.0), Anchor::Center, 0.0),
                ];
                // Further out into the room, step by step (never into the wall).
                v.extend((1..=4).map(|k| (at(f, reach + t / 2.0 - gap + k as f32 * (t + gap)), Anchor::Center, 90.0)));
                v
            } else {
                vec![
                    (at(f, reach + t / 2.0), Anchor::Center, 0.0),
                    (at(p(1.0, 0.0), sym + gap), Anchor::Left, 0.0),
                    (at(p(-1.0, 0.0), sym + gap), Anchor::Right, 0.0),
                    (p(c.x + sym + gap, c.y + f.y * (sym + t / 2.0)), Anchor::Left, 0.0),
                    (p(c.x - sym - gap, c.y + f.y * (sym + t / 2.0)), Anchor::Right, 0.0),
                ]
                .into_iter()
                .chain((1..=4).map(|k| (at(f, reach + t / 2.0 + k as f32 * (t + gap)), Anchor::Center, 0.0)))
                .collect()
            }
        }
        None => vec![
            (at(p(1.0, 0.0), sym + gap), Anchor::Left, 0.0),
            (at(p(-1.0, 0.0), sym + gap), Anchor::Right, 0.0),
            (at(p(0.0, 1.0), sym + gap + t / 2.0), Anchor::Center, 0.0),
            (at(p(0.0, -1.0), sym + gap + t / 2.0), Anchor::Center, 0.0),
            (p(c.x + sym + gap, c.y - sym - t / 2.0), Anchor::Left, 0.0),
            (p(c.x + sym + gap, c.y + sym + t / 2.0), Anchor::Left, 0.0),
            (p(c.x - sym - gap, c.y - sym - t / 2.0), Anchor::Right, 0.0),
            (p(c.x - sym - gap, c.y + sym + t / 2.0), Anchor::Right, 0.0),
        ],
    }
}

/// The walls of the rooms of a level on the page (boxes): those of a level drawn from
/// walls and those of rooms with outlines of their own.
fn wall_boxes(prj: &Project, walls: &[crate::model::panel::BuildingWall], building: &crate::model::panel::Building, rooms: &[usize], poses: &[panel::SitePose], map: &Map) -> Vec<(P, P)> {
    let bp = panel::buildings::building_pose(building);
    let page_box = |pts: &[[f32; 2]]| {
        let q: Vec<P> = pts.iter().map(|&q| map.at(q)).collect();
        let (mut lo, mut hi) = (q[0], q[0]);
        for v in &q {
            (lo.x, lo.y, hi.x, hi.y) = (lo.x.min(v.x), lo.y.min(v.y), hi.x.max(v.x), hi.y.max(v.y));
        }
        (lo, hi)
    };
    let mut out: Vec<(P, P)> = walls
        .iter()
        .map(|w| {
            let (a, b) = w.rect();
            let c = [a, [a[0], b[1]], b, [b[0], a[1]]].map(|q| { let v = bp.apply([q[0], 0.0, q[1]]); [v[0], v[2]] });
            page_box(&c)
        })
        .collect();
    for &ri in rooms.iter().filter(|&&ri| prj.layout.enclosures[ri].space == 0 && !prj.layout.enclosures[ri].outdoor) {
        let e = &prj.layout.enclosures[ri];
        let t = e.wall();
        for w in panel::walls(e) {
            let o = |q: [f32; 2]| plant(&poses[ri], [q[0] - w.normal[0] * t, q[1] - w.normal[1] * t]);
            out.push(page_box(&[plant(&poses[ri], w.a), plant(&poses[ri], w.b), o(w.a), o(w.b)]));
        }
    }
    out
}

/// The places of the tags of a page with their energy ([`labels::energy`]): `homes` the
/// room each symbol is in (`region` of a point), `obstacles` the walls, the symbols and
/// the names of the rooms.
fn tag_spots(places: &[Vec<(P, Anchor, f32)>], sizes: &[(f32, f32)], homes: &[Option<usize>], region: &dyn Fn(P) -> Option<usize>, obstacles: (&[labels::Rect2], &[labels::Rect2], &[labels::Rect2])) -> Vec<Vec<labels::Spot>> {
    let (walls, symbols, names) = obstacles;
    let r2 = |r: (P, P)| ([r.0.x, r.0.y], [r.1.x, r.1.y]);
    places
        .iter()
        .enumerate()
        .map(|(idx, list)| {
            list.iter()
                .enumerate()
                .map(|(rank, &(q, h, a))| {
                    let rect = tag_rect(q, h, a, sizes[idx]);
                    let mid = p((rect.0.x + rect.1.x) / 2.0, (rect.0.y + rect.1.y) / 2.0);
                    let away = if region(mid) == homes[idx] { 0.0 } else { labels::ROOM };
                    labels::Spot { rect: r2(rect), energy: labels::energy(r2(rect), rank, walls, symbols, idx, names) + away }
                })
                .collect()
        })
        .collect()
}

/// The area of a tag written at `at` with anchor `h`, turned by `angle` degrees (0 or
/// 90, then about its middle).
fn tag_rect(at: P, h: Anchor, angle: f32, (w, t): (f32, f32)) -> (P, P) {
    if angle == 0.0 {
        return tag_box(at, h, (w, t));
    }
    let m = t * 0.15;
    (p(at.x - t / 2.0 - m, at.y - w / 2.0 - m), p(at.x + t / 2.0 + m, at.y + w / 2.0 + m))
}

/// The text of the legend line of circuit `c`: its protective device and function text.
fn legend_text(c: &installation::Circuit) -> String {
    if c.text.is_empty() { c.breaker.clone() } else { format!("{}  {}", c.breaker, c.text) }
}

/// The lines of the legend text of each circuit shown, wrapped at blanks so that they
/// stay inside a column `width` wide (the line in the circuit's colour before them).
fn legend_lines(view: &PlanView, circuits: &[installation::Circuit], shown: &[usize], width: f32) -> Vec<Vec<String>> {
    let size = pt_to_mm(view.legend_size);
    let room = width - 8.0 * size / 2.2 - 4.0;
    shown.iter().map(|&k| wrap_printed(&legend_text(&circuits[k]), size, room)).collect()
}

/// Width of a text as printed (Helvetica metrics at the scale of the PDF and SVG
/// exports), a little more than [`crate::text::est_width`] for capitals and wide
/// letters.
fn printed_width(text: &str, size: f32) -> f32 {
    text.chars().map(|c| if (' '..='~').contains(&c) { f32::from(crate::text::HELVETICA[c as usize - 32]) } else { 600.0 }).sum::<f32>() * size * 1.3 / 1000.0
}

/// `text` wrapped at blanks into lines no wider than `width` mm as printed.
fn wrap_printed(text: &str, size: f32, width: f32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split(' ').flat_map(|w| split_wide(w, size, width)) {
        let longer = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if cur.is_empty() || printed_width(&longer, size) <= width {
            cur = longer;
        } else {
            out.push(std::mem::replace(&mut cur, word.to_string()));
        }
    }
    out.push(cur);
    out
}

/// A word broken by characters into pieces no wider than `width` mm as printed (a
/// single piece when it fits).
fn split_wide(word: &str, size: f32, width: f32) -> Vec<String> {
    let mut out = vec![String::new()];
    for c in word.chars() {
        let cur = out.last_mut().expect("never empty");
        if !cur.is_empty() && printed_width(&format!("{cur}{c}"), size) > width {
            out.push(c.to_string());
        } else {
            cur.push(c);
        }
    }
    out
}

/// The heights of the rows of the legend laid out in `cols` columns (row by row): a
/// row is as tall as its entry with the most lines.
fn legend_rows(view: &PlanView, circuits: &[installation::Circuit], shown: &[usize], cols: usize, width: f32) -> Vec<f32> {
    let ls = pt_to_mm(view.legend_size) / 2.2;
    let lines = legend_lines(view, circuits, shown, width);
    lines.chunks(cols.max(1)).map(|r| 5.0 * ls + 3.0 * ls * (r.iter().map(Vec::len).max().unwrap_or(1) - 1) as f32).collect()
}

/// The legend of the circuits `shown` from `at` in `cols` columns `width` apart, not
/// below `bottom`: a line in the colour of each circuit, its device and text (wrapped
/// inside its column, so that it does not run over the frame), a link to its
/// installation page.
fn draw_legend(d: &mut dyn Draw, view: &PlanView, circuits: &[installation::Circuit], shown: &[usize], (at, cols, width): (P, usize, f32), bottom: f32) {
    let size = pt_to_mm(view.legend_size);
    let ls = size / 2.2;
    let cols = cols.max(1);
    d.text(p(at.x, at.y + 2.0 * ls), tr("Circuits"), 3.0 * ls, Anchor::Left, VAnchor::Middle, Ink::Text);
    let lines = legend_lines(view, circuits, shown, width);
    let rows = legend_rows(view, circuits, shown, cols, width);
    let mut top = at.y + 4.0 * ls + 2.5 * ls;
    for (r, h) in rows.iter().enumerate() {
        for col in 0..cols {
            let n = r * cols + col;
            let Some(&k) = shown.get(n) else { break };
            let (x, y) = (at.x + col as f32 * width, top + 2.5 * ls);
            // The last line left notes the circuits that do not fit.
            let last = n + 1 == shown.len();
            if y + 3.0 * ls * (lines[n].len() - 1) as f32 > bottom - if last { 0.0 } else { 3.0 * ls } {
                let more = shown.len() - n;
                d.text(p(x, y.min(bottom - ls)), &tr_fmt!("{} more circuits do not fit", more), size, Anchor::Left, VAnchor::Middle, Ink::Text);
                return;
            }
            let ink = if view.circuit_colors { Ink::Color(circuit_color(k)) } else { Ink::Line };
            d.line(p(x, y), p(x + 6.0 * ls, y), 0.5, ink, false);
            for (i, line) in lines[n].iter().enumerate() {
                d.text(p(x + 8.0 * ls, y + 3.0 * ls * i as f32), line, size, Anchor::Left, VAnchor::Middle, Ink::Text);
            }
            if let Some(page) = circuits[k].page {
                d.link(p(x, top), p(x + width - 2.0, top + h), page);
            }
        }
        top += h;
    }
}

/// The walls of a room with gaps for its doors and windows, the leaves of the doors
/// and the panes of the windows, and its inner walls.
fn draw_room(d: &mut dyn Draw, prj: &Project, ri: usize, pose: &panel::SitePose, map: &Map) {
    let e = &prj.layout.enclosures[ri];
    // An outdoor area: its boundary dashed, no walls.
    if e.outdoor {
        let c: Vec<P> = panel::outline(e).into_iter().map(|q| map.at(plant(pose, q))).collect();
        for k in 0..c.len() {
            d.line(c[k], c[(k + 1) % c.len()], THIN, Ink::Line, true);
        }
        return;
    }
    // Rooms carry thin walls of their own; on paper a wall is at least a line pair.
    let t = e.wall().max(WALL * map.n);
    let to_page = |q: [f32; 2]| map.at(plant(pose, q));
    let walls = panel::walls(e);
    for (n, w) in walls.iter().enumerate() {
        let (s, r, nm) = (w.start(), w.right(), w.normal);
        let along = |u: f32, into: f32| to_page([s[0] + r[0] * u + nm[0] * into, s[1] + r[1] * u + nm[1] * into]);
        let len = w.length();
        let mut gaps: Vec<&PanelItem> = e.items.iter().filter(|it| it.face == Face::Wall(n as u16) && matches!(it.opening, Opening::Door | Opening::Window) && !panel::walls::is_bound_cutout(it)).collect();
        gaps.sort_by(|a, b| a.x.total_cmp(&b.x));
        // The pieces of wall between the openings, at the corners as far as the
        // thickness of the walls.
        let mut from = -t;
        for g in &gaps {
            band(d, &along, from, g.x.max(from), t);
            from = g.x + g.w;
        }
        band(d, &along, from, len + t, t);
        for g in &gaps {
            let (u0, u1) = (g.x, g.x + g.w);
            match g.opening {
                Opening::Window => {
                    for into in [0.0, -t / 2.0, -t] {
                        d.line(along(u0, into), along(u1, into), THIN, Ink::Line, false);
                    }
                }
                _ => door(d, &along, g, t),
            }
        }
    }
    for iw in &e.inner_walls {
        let c = panel::inner_footprint(iw).map(to_page);
        d.poly(&c, true, THIN, Ink::Fill, true);
        d.poly(&c, true, THIN, Ink::Line, false);
    }
}

/// The walls of a level (building floor plan, `bp` the building's place in the plant):
/// each with its thickness, filled, open where its doors and windows are; an edge of a
/// wall inside another one (a corner, a T-joint) is not drawn, so that joining walls read
/// as one; the leaf and swing of every door and the panes of every window once.
fn draw_walls(d: &mut dyn Draw, walls: &[crate::model::panel::BuildingWall], bp: &panel::SitePose, map: &Map) {
    let page = |q: [f32; 2]| {
        let v = bp.apply([q[0], 0.0, q[1]]);
        map.at([v[0], v[2]])
    };
    let rects: Vec<([f32; 2], [f32; 2])> = walls.iter().map(|w| w.rect()).collect();
    let any_slanted = walls.iter().any(crate::model::panel::BuildingWall::slanted);
    let shapes = if any_slanted { panel::walls::footprints(walls) } else { Vec::new() };
    for (k, w) in walls.iter().enumerate() {
        let (len, h) = (w.length(), w.thickness / 2.0);
        // The pieces of wall between the doors and windows (penetrations go through).
        let mut gaps: Vec<&crate::model::panel::WallOpening> = w.openings.iter().filter(|o| matches!(o.opening, Opening::Door | Opening::Window)).collect();
        gaps.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut pieces = Vec::new();
        let mut from = 0.0;
        for g in &gaps {
            pieces.push((from, g.at.max(from)));
            from = from.max(g.at + g.width);
        }
        pieces.push((from, len));
        // (Not a piece left inside a joint beside a door or window: no spike, R12.14.)
        let joints = if gaps.is_empty() { Vec::new() } else { panel::walls::joined_stretches(walls, w) };
        let spike = |u0: f32, u1: f32| joints.iter().any(|&(c0, c1)| u0 >= c0 - 0.5 && u1 <= c1 + 0.5);
        for (u0, u1) in pieces.into_iter().filter(|&(a, b)| b - a > 0.5 && !spike(a, b)) {
            let c = [w.at(u0, h), w.at(u1, h), w.at(u1, -h), w.at(u0, -h)];
            d.poly(&c.map(page), true, THIN, Ink::Fill, true);
            // Its outline where no other wall covers it.
            for e in 0..4 {
                let (a, b) = (c[e], c[(e + 1) % 4]);
                // (Walls at an angle: by their true footprints.)
                let parts = if any_slanted { panel::walls::uncovered_by(a, b, &shapes, k) } else { uncovered(a, b, &rects, k) };
                for (s0, s1) in parts {
                    d.line(page(s0), page(s1), THIN, Ink::Line, false);
                }
            }
        }
        for g in gaps {
            // Seen from the side the way of opening is given for: along the wall to the
            // right seen from there, the face of that side at 0, the other one at -t.
            let side = if g.left { w.left() } else { [-w.left()[0], -w.left()[1]] };
            let right = [side[1], -side[0]];
            let d0 = w.dir();
            let forward = right[0] * d0[0] + right[1] * d0[1] > 0.0;
            let (start, x) = if forward { (w.at(0.0, 0.0), g.at) } else { (w.at(len, 0.0), len - g.at - g.width) };
            let along = |u: f32, into: f32| page([start[0] + right[0] * u + side[0] * (h + into), start[1] + right[1] * u + side[1] * (h + into)]);
            match g.opening {
                Opening::Window => {
                    for into in [0.0, -h, -2.0 * h] {
                        d.line(along(x, into), along(x + g.width, into), THIN, Ink::Line, false);
                    }
                }
                _ => {
                    let it = PanelItem { x, w: g.width, swing: g.swing, opening: g.opening, ..Default::default() };
                    door(d, &along, &it, 2.0 * h);
                }
            }
        }
    }
    // The corner pieces of walls meeting at an angle: filled, outlined where free.
    for (j, &c) in shapes.iter().enumerate().skip(walls.len()) {
        d.poly(&c.map(page), true, THIN, Ink::Fill, true);
        for e in 0..4 {
            for (s0, s1) in panel::walls::uncovered_by(c[e], c[(e + 1) % 4], &shapes, j) {
                d.line(page(s0), page(s1), THIN, Ink::Line, false);
            }
        }
    }
}

/// The parts of the segment from `a` to `b` (along x or z) not strictly inside one of
/// `rects` but the one at `skip`.
fn uncovered(a: [f32; 2], b: [f32; 2], rects: &[([f32; 2], [f32; 2])], skip: usize) -> Vec<([f32; 2], [f32; 2])> {
    let k = if (b[0] - a[0]).abs() > (b[1] - a[1]).abs() { 0 } else { 1 };
    let c = 1 - k;
    let (lo, hi) = (a[k].min(b[k]), a[k].max(b[k]));
    let mut cuts: Vec<(f32, f32)> = rects
        .iter()
        .enumerate()
        .filter(|(j, (rlo, rhi))| *j != skip && a[c] > rlo[c] + 0.5 && a[c] < rhi[c] - 0.5)
        .map(|(_, (rlo, rhi))| (rlo[k].max(lo), rhi[k].min(hi)))
        .filter(|(x0, x1)| x1 > x0)
        .collect();
    cuts.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out = Vec::new();
    let mut from = lo;
    let pt = |v: f32| {
        let mut q = a;
        q[k] = v;
        q
    };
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

/// A cabinet or distribution board standing in a room: its footprint as the symbol of a
/// distribution board (IEC 60617-11: a box, the half behind the diagonal filled) with its
/// name.
fn cabinet(d: &mut dyn Draw, prj: &Project, ri: usize, ci: usize, pose: &panel::SitePose, map: &Map, (size, scale): (f32, f32)) {
    let c = panel::footprint(prj, ri, ci).map(|q| map.at(plant(pose, q)));
    // Enlarged or reduced about its middle (`scale` 1: its footprint).
    let m = p((c[0].x + c[2].x) / 2.0, (c[0].y + c[2].y) / 2.0);
    let c = c.map(|q| p(m.x + (q.x - m.x) * scale, m.y + (q.y - m.y) * scale));
    d.poly(&c, true, 0.35, Ink::Line, false);
    d.poly(&[c[0], c[1], c[2]], true, THIN, Ink::Line, true);
    let mid = p((c[0].x + c[2].x) / 2.0, (c[0].y + c[2].y) / 2.0);
    let below = c.iter().map(|q| q.y).fold(f32::MIN, f32::max);
    d.text(p(mid.x, below + size + 0.6), &prj.layout.enclosures[ci].name, size, Anchor::Center, VAnchor::Middle, Ink::Text);
}

/// A piece of wall from `u0` to `u1` along it, `t` thick behind its face.
fn band(d: &mut dyn Draw, along: &dyn Fn(f32, f32) -> P, u0: f32, u1: f32, t: f32) {
    if u1 - u0 < 0.5 {
        return;
    }
    let c = [along(u0, 0.0), along(u1, 0.0), along(u1, -t), along(u0, -t)];
    d.poly(&c, true, THIN, Ink::Fill, true);
    d.poly(&c, true, THIN, Ink::Line, false);
}

/// The leaf of a door: hinged ones as a line with the quarter circle of their swing
/// (into the room or out of it), sliding ones as a line in front of the wall.
fn door(d: &mut dyn Draw, along: &dyn Fn(f32, f32) -> P, g: &PanelItem, t: f32) {
    let (u0, u1) = (g.x, g.x + g.w);
    let slide = g.swing.slide();
    if slide != 0.0 {
        let off = if slide < 0.0 { -g.w } else { g.w };
        d.line(along(u0 + off, 60.0), along(u1 + off, 60.0), 0.35, Ink::Line, false);
        return;
    }
    let (face, sign) = if g.swing.outward() { (-t, -1.0) } else { (0.0, 1.0) };
    let _ = (u0, u1);
    for (hinge, free) in g.swing.leaves(g.x, g.w) {
        let width = (free - hinge).abs();
        let leaf = along(hinge, face + sign * width);
        d.line(along(hinge, face), leaf, 0.35, Ink::Line, false);
        let arc: Vec<P> = (0..=12)
            .map(|k| {
                let a = std::f32::consts::FRAC_PI_2 * k as f32 / 12.0;
                let u = hinge + (free - hinge) * a.sin();
                along(u, face + sign * width * a.cos())
            })
            .collect();
        d.poly(&arc, false, THIN, Ink::Line, false);
    }
}

/// The usual drawing scales a fitted page chooses from, fine enough to fill the page.
const FIT_SCALES: [f32; 29] = [
    1.0, 2.0, 2.5, 5.0, 7.5, 10.0, 12.5, 15.0, 20.0, 25.0, 30.0, 40.0, 50.0, 60.0, 75.0, 100.0, 125.0, 150.0, 200.0, 250.0, 300.0, 400.0, 500.0, 750.0, 1000.0, 1250.0, 1500.0, 2000.0, 2500.0,
];

/// The description of room `ri`: that of its location identifier (`+KIT` → `Kitchen`)
/// in the structure management.
pub fn room_description(prj: &Project, ri: usize) -> Option<&str> {
    let id = room_location(&prj.layout.enclosures.get(ri)?.name);
    prj.structures.entry(crate::structure::Aspect::Location, &id).map(|e| e.description.as_str()).filter(|d| !d.trim().is_empty())
}

/// The location identifier a room is named by: `KIT` of `+KIT` (or of `KIT`).
pub fn room_location(name: &str) -> String {
    let dt = crate::structure::Dt::parse(name);
    let id = dt.get(crate::structure::Aspect::Location);
    if id.is_empty() { name.trim().trim_start_matches('+').to_string() } else { id.to_string() }
}

/// The largest usual drawing scale at which `real` (mm) fits into `space` (mm).
fn fit_scale(real: (f32, f32), space: (f32, f32)) -> f32 {
    if !(space.0 > 0.0 && space.1 > 0.0) {
        return FIT_SCALES[FIT_SCALES.len() - 1];
    }
    let needed = (real.0 / space.0).max(real.1 / space.1);
    FIT_SCALES
        .into_iter()
        .find(|n| *n >= needed)
        .unwrap_or(needed.ceil())
}

/// Draws into another [`Draw`] only what lies inside `lo`..`hi`: lines and outlines
/// are cut at the edge, filled areas clipped, texts and links outside left out.
struct Clip<'a> {
    d: &'a mut dyn Draw,
    lo: P,
    hi: P,
}

impl Clip<'_> {
    fn inside(&self, q: P) -> bool {
        q.x >= self.lo.x && q.x <= self.hi.x && q.y >= self.lo.y && q.y <= self.hi.y
    }

    /// The part of the segment `a`..`b` inside (Liang-Barsky).
    fn segment(&self, a: P, b: P) -> Option<(P, P)> {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        for (pp, q) in [(-dx, a.x - self.lo.x), (dx, self.hi.x - a.x), (-dy, a.y - self.lo.y), (dy, self.hi.y - a.y)] {
            if pp == 0.0 {
                if q < 0.0 {
                    return None;
                }
            } else {
                let r = q / pp;
                if pp < 0.0 {
                    t0 = t0.max(r);
                } else {
                    t1 = t1.min(r);
                }
            }
        }
        (t0 <= t1).then(|| (p(a.x + t0 * dx, a.y + t0 * dy), p(a.x + t1 * dx, a.y + t1 * dy)))
    }

    /// Polygon `pts` clipped to the area (Sutherland-Hodgman).
    fn polygon(&self, pts: &[P]) -> Vec<P> {
        let (lo, hi) = (self.lo, self.hi);
        // Edge `e` (left, right, top, bottom): whether `q` is on the inner side, and
        // where the segment `a`..`b` crosses it.
        let keep = |e: usize, q: P| [q.x >= lo.x, q.x <= hi.x, q.y >= lo.y, q.y <= hi.y][e];
        let cut = |e: usize, a: P, b: P| {
            let t = match e {
                0 => (lo.x - a.x) / (b.x - a.x),
                1 => (hi.x - a.x) / (b.x - a.x),
                2 => (lo.y - a.y) / (b.y - a.y),
                _ => (hi.y - a.y) / (b.y - a.y),
            };
            p(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y))
        };
        let mut out = pts.to_vec();
        for e in 0..4 {
            let src = std::mem::take(&mut out);
            for (k, &b) in src.iter().enumerate() {
                let a = src[(k + src.len() - 1) % src.len()];
                match (keep(e, a), keep(e, b)) {
                    (true, true) => out.push(b),
                    (true, false) => out.push(cut(e, a, b)),
                    (false, true) => out.extend([cut(e, a, b), b]),
                    (false, false) => {}
                }
            }
        }
        out
    }
}

impl Draw for Clip<'_> {
    fn view(&self) -> Option<(R, f32)> {
        self.d.view()
    }

    fn line(&mut self, a: P, b: P, width: f32, ink: Ink, dashed: bool) {
        if let Some((a, b)) = self.segment(a, b) {
            self.d.line(a, b, width, ink, dashed);
        }
    }
    fn poly(&mut self, pts: &[P], closed: bool, width: f32, ink: Ink, fill: bool) {
        if pts.iter().all(|q| self.inside(*q)) {
            self.d.poly(pts, closed, width, ink, fill);
        } else if fill {
            let c = self.polygon(pts);
            if c.len() >= 3 {
                self.d.poly(&c, true, width, ink, true);
            }
        } else {
            let n = if closed { pts.len() } else { pts.len().saturating_sub(1) };
            for k in 0..n {
                self.line(pts[k], pts[(k + 1) % pts.len()], width, ink, false);
            }
        }
    }
    fn circle(&mut self, c: P, r: f32, width: f32, ink: Ink, fill: bool) {
        if self.inside(p(c.x - r, c.y - r)) && self.inside(p(c.x + r, c.y + r)) {
            self.d.circle(c, r, width, ink, fill);
        } else if c.x + r >= self.lo.x && c.x - r <= self.hi.x && c.y + r >= self.lo.y && c.y - r <= self.hi.y {
            let pts: Vec<P> = (0..48).map(|k| k as f32 * std::f32::consts::TAU / 48.0).map(|t| p(c.x + r * t.cos(), c.y + r * t.sin())).collect();
            self.poly(&pts, true, width, ink, fill);
        }
    }
    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
        if self.inside(pos) {
            self.d.text(pos, text, size, h, v, ink);
        }
    }
    // (Its angle with it: tags turned along a wall.)
    fn styled_text(&mut self, pos: P, text: &str, style: &TextStyle, ink: Ink) {
        if self.inside(pos) {
            self.d.styled_text(pos, text, style, ink);
        }
    }
    fn link(&mut self, min: P, max: P, page: usize) {
        let (a, b) = (p(min.x.max(self.lo.x), min.y.max(self.lo.y)), p(max.x.min(self.hi.x), max.y.min(self.hi.y)));
        if a.x < b.x && a.y < b.y {
            self.d.link(a, b, page);
        }
    }
    fn layer(&mut self, name: Option<&str>) {
        self.d.layer(name);
    }
}

/// Draws into another [`Draw`] scaled by `k` and moved to `o` (a symbol of the
/// library, drawn at its size on schematics, in the size of plan symbols).
struct Scaled<'a> {
    d: &'a mut dyn Draw,
    o: P,
    k: f32,
    /// Cosine and sine of a turn about `o` (a symbol on a slanted wall, R16.16).
    turn: (f32, f32),
}

impl Scaled<'_> {
    fn at(&self, q: P) -> P {
        let (c, s) = self.turn;
        p(self.o.x + (c * q.x - s * q.y) * self.k, self.o.y + (s * q.x + c * q.y) * self.k)
    }
}

impl Draw for Scaled<'_> {
    fn line(&mut self, a: P, b: P, width: f32, ink: Ink, dashed: bool) {
        let (a, b) = (self.at(a), self.at(b));
        self.d.line(a, b, width * self.k, ink, dashed);
    }
    fn poly(&mut self, pts: &[P], closed: bool, width: f32, ink: Ink, fill: bool) {
        let pts: Vec<P> = pts.iter().map(|q| self.at(*q)).collect();
        self.d.poly(&pts, closed, width * self.k, ink, fill);
    }
    fn circle(&mut self, c: P, r: f32, width: f32, ink: Ink, fill: bool) {
        let c = self.at(c);
        self.d.circle(c, r * self.k, width * self.k, ink, fill);
    }
    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
        let pos = self.at(pos);
        self.d.text(pos, text, size * self.k, h, v, ink);
    }
}

/// Size of the symbols of the library on a plan: their 4 mm from the connection
/// point to the middle become [`SYMBOL`] mm.
const LIBRARY_TO_PLAN: f32 = SYMBOL / 4.0;

/// The symbol `key` of the library (installation plan symbols, IEC 60617-11) at `c`
/// on the wall side `up`: its connection point (the cable at its top) on `c`, turned
/// so that its top points to `up` (on a slanted wall too); on the ceiling (`up` = `None`) centred on `c`.
pub fn symbol(d: &mut dyn Draw, prj: &Project, key: &str, c: P, up: Option<P>, ink: Ink) {
    symbol_sized(d, prj, key, c, up, ink, SYMBOL);
}

/// [`symbol`] at the size `size` mm (the plan symbol's 2.4 mm by default).
pub fn symbol_sized(d: &mut dyn Draw, prj: &Project, key: &str, c: P, up: Option<P>, ink: Ink, size: f32) {
    let Some(def) = prj.symbol(key).or_else(|| prj.symbol("inst_junction")) else { return };
    let u = up.unwrap_or(p(0.0, -1.0));
    let len = u.x.hypot(u.y).max(1e-6);
    let u = p(u.x / len, u.y / len);
    // Quarter turns clockwise that bring the top of the symbol (-y) near `u`, and the
    // turn left from there to `u` (a slanted wall).
    let rot = if u.y.abs() >= u.x.abs() { if u.y < 0.0 { 0 } else { 2 } } else if u.x > 0.0 { 1 } else { 3 };
    let q = [p(0.0, -1.0), p(1.0, 0.0), p(0.0, 1.0), p(-1.0, 0.0)][rot as usize];
    let turn = (q.x * u.x + q.y * u.y, q.x * u.y - q.y * u.x);
    let k = LIBRARY_TO_PLAN * size / SYMBOL;
    let o = match up {
        Some(u) => p(c.x - u.x * 4.0 * k, c.y - u.y * 4.0 * k),
        None => c,
    };
    let inst = SymbolInst { sym: key.to_string(), pos: p(0.0, 0.0), rot, ..Default::default() };
    draw_symbol(&mut Scaled { d, o, k, turn }, &def, &inst, ink);
}


/// The description of an installation plan or dimension plan page of `kind` showing
/// `plan`, made from what it shows (R10.11): the kind of plan, the building and level
/// (a wall of a room, a facade of the building) and the rooms or levels chosen. `None`
/// for other pages and for a level that is gone.
pub fn page_description(layout: &crate::model::panel::Layout, kind: PageKind, plan: &PlanView) -> Option<String> {
    let level = kind.plan_level()?;
    let (b, l) = layout.buildings.iter().find_map(|b| b.levels.iter().find(|l| l.id == level).map(|l| (b, l)))?;
    let place = panel::buildings::level_label(b, l, " ");
    let dims = matches!(kind, PageKind::DimensionPlan(_)) || plan.projection == PlanProjection::Dimensions;
    let mut text = match &plan.projection {
        PlanProjection::Ceiling if !dims => tr_fmt!("Ceiling plan {}", place),
        PlanProjection::Wall { room, face } => {
            let title = crate::panel::buildings::rooms_on(layout, level)
                .into_iter()
                .map(|ri| &layout.enclosures[ri])
                .find(|e| e.name == *room)
                .and_then(|e| crate::panel::room_face_from_key(e, face).map(|f| crate::panel::room_face_title(e, f)))
                .unwrap_or_else(|| face.clone());
            let view = tr_fmt!("Wall view {} {}", room, title);
            // (A dimension plan of it, R11.1.)
            return Some(if dims { tr_fmt!("Dimension plan {}", view) } else { view });
        }
        PlanProjection::Facade(side) if dims => tr_fmt!("Dimension plan {}", tr_fmt!("Facade {} {}", tr(side.title()), b.name)),
        PlanProjection::Facade(side) => tr_fmt!("Facade {} {}", tr(side.title()), b.name),
        _ if dims => tr_fmt!("Dimension plan {}", place),
        _ => tr_fmt!("Installation plan {}", place),
    };
    let chosen = if matches!(plan.projection, PlanProjection::Facade(_)) { &plan.levels } else { &plan.rooms };
    if !chosen.is_empty() {
        text = format!("{text} ({})", chosen.join(", "));
    }
    Some(text)
}
#[cfg(test)]
mod tests;
