//! The values the drawing area and the preview show (B15.2), in a frame of their own.

use super::*;

/// The number of pieces from `lo` to `hi` of a family; one piece as such, not "from 1 to 1", with
/// a link to more (Belegprüfung nach P14).
pub fn pieces_fields(ui: &mut egui::Ui, lo: &mut u32, hi: &mut u32) {
    if *hi <= 1 {
        ui.label(tr("one piece"));
        let more = ui.link(tr("+ More pieces")).on_hover_text(tr("Several pieces side by side (the outlets of a socket outlet): from 1 to 2, to be changed then"));
        *hi += u32::from(more.clicked());
        return;
    }
    // The whole numbers of the field set (B9), as at the other places.
    for (text, n) in [(tr("from"), lo), (tr("to"), hi)] {
        ui.label(text);
        let mut v = i64::from(*n);
        if openecraft_ui::fields::integer(ui, &mut v, Some(1), Some(99)) {
            *n = u32::try_from(v).unwrap_or(1);
        }
    }
}

/// [`rows`] in a frame, none where the family has nothing to choose (no parameter, one piece,
/// one variant: Belegprüfung nach P14, an empty frame "Shown values").
#[allow(clippy::too_many_arguments)]
pub fn shown_values(ui: &mut egui::Ui, prj: &Project, k: &str, (vs, os): (&[Member], &[Member]), (look, active): (&str, &[String]), range: Option<(u32, u32)>, chosen: &mut Option<(String, Vec<String>)>, faded: Option<&mut bool>) -> Option<Shown> {
    if preview_parameters(prj, k, os, look).is_empty() && range.is_none() && vs.len() <= 1 {
        return None;
    }
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        rows(ui, prj, k, (vs, os), (look, active), range, chosen, faded)
    }).inner
}

/// The values shown (B15.2, B21.10; reviews R54.2, R54.4, R54.5): in the parameter area, in
/// every level alike, a row per parameter with its value shown, one under the other, so that
/// many parameters fit (the area scrolls); then the number shown, "Show the unseen pale" and
/// "Back to the defaults" (`faded`: Expert only, B13). Changes what the drawing area and the preview show, never the
/// family; gives what was chosen of the number or the variant (P14: Expert has no cards for it).
#[allow(clippy::too_many_arguments)]
fn rows(ui: &mut egui::Ui, prj: &Project, k: &str, (vs, os): (&[Member], &[Member]), (look, active): (&str, &[String]), range: Option<(u32, u32)>, chosen: &mut Option<(String, Vec<String>)>, faded: Option<&mut bool>) -> Option<Shown> {
    let now = preview_values(prj, k, os, look, active, chosen.as_ref());
    let mut set: Option<Vec<String>> = None;
    let (mut count, mut variant) = (None, None);
    let params = preview_parameters(prj, k, os, look);
    let variants = range.is_none() && vs.len() > 1;
    if params.is_empty() && range.is_none() && !variants {
        return None;
    }
    ui.label(RichText::new(tr("Shown values")).strong()).on_hover_text(tr("The values the drawing area and the preview show the base form with; the rules in effect for them are marked in the properties"));
    // Review R54.5: many parameters are searched, not widened (B21.10).
    let sid = egui::Id::unique(("symed_shown_search", k));
    let mut search: String = ui.data(|d| d.get_temp(sid)).unwrap_or_default();
    if shown_rows(&params) >= SEARCH_FROM {
        openecraft_ui::fields::search(ui, &mut search, ui.available_width().min(220.0));
        ui.data_mut(|d| d.insert_temp(sid, search.clone()));
    } else {
        search.clear();
    }
    egui::Grid::new(("symed_shown_values", k)).num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        let on = |key: &str| now.iter().any(|x| x == key);
        if variants {
            ui.label(tr("Variant"));
            let shown = vs.iter().find(|v| v.key == look).or(vs.first()).map(|v| v.name.clone()).unwrap_or_default();
            let tip = tr("A value of the preview: only a view, nothing changes");
            ui.menu_button(format!("{shown} ⏷"), |ui| {
                variant = vs.iter().find(|v| ui.selectable_label(v.key == look, &v.name).clicked()).map(|v| v.key.clone());
                if variant.is_some() {
                    ui.close();
                }
            })
            .response.on_hover_text(tip);
            ui.end_row();
        }
        for p in &params {
            let Some(listed) = parameter_found(&search, p) else { continue };
            match p.kind {
                families::ChoiceKind::Together => {
                    for v in listed {
                        ui.label(&v.name);
                        let mut tick = on(&v.key);
                        if ui.checkbox(&mut tick, "").on_hover_text(tr("A value of the preview: only a view, nothing changes")).changed() {
                            set = Some(families::switch_option(prj, k, &now, &v.key, tick));
                        }
                        ui.end_row();
                    }
                }
                kind => {
                    ui.label(families::translated(&p.name));
                    let shown = p.values.iter().find(|v| on(&v.key)).map_or_else(|| "–".to_string(), |v| v.name.clone());
                    ui.menu_button(format!("{shown} ⏷"), |ui| {
                        if kind == families::ChoiceKind::AtMost && ui.selectable_label(p.values.iter().all(|v| !on(&v.key)), tr("none")).clicked() {
                            set = Some(now.iter().filter(|x| !p.values.iter().any(|v| &v.key == *x)).cloned().collect());
                            ui.close();
                        }
                        for v in &p.values {
                            if ui.selectable_label(on(&v.key), &v.name).clicked() {
                                set = Some(families::switch_option(prj, k, &now, &v.key, true));
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text(tr("A value of the preview: only a view, nothing changes"));
                    ui.end_row();
                }
            }
        }
        if let (Some((lo, hi)), Some((name, _))) = (range, families::count_of(prj, k)) {
            let mut n = look.parse().unwrap_or(lo).clamp(lo, hi.max(lo));
            // Review R50.18: a name for every family ("Shown number"), the parameter's own in
            // its tooltip; B9.4: the one pair of arrows of the field set.
            ui.label(tr("Shown number")).on_hover_text(tr_fmt!("The number of pieces the preview shows ({})", families::translated(&name)));
            if openecraft_ui::stepper::number(ui, &mut n, (lo, hi.max(lo))) {
                count = Some(n);
            }
            ui.end_row();
        }
    });
    if let Some(faded) = faded {
        ui.checkbox(faded, tr("Show the unseen pale")).on_hover_text(tr("What the rules hide with these values stays on the drawing area, pale and dashed, so that it can be chosen"));
    }
    if let Some(v) = set {
        *chosen = Some((k.to_string(), v));
    }
    if ui.link(tr("Back to the defaults")).on_hover_text(tr("The preview shows the defaults of the parameters again")).clicked() {
        *chosen = None;
        return Some(Shown::Defaults);
    }
    variant.map(Shown::Variant).or(count.map(Shown::Count))
}

/// The lines over the drawing area in every level: while the display does not follow the editing
/// (A-R54.V.2) a note in the colour of the layer edited, with a link that couples it again; then
/// the short form of the values shown (B15.2, review R54.4: what differs from the base
/// configuration `base`), a click opens the tab Parameters with the list "Shown values".
pub fn shown_line(ui: &mut egui::Ui, prj: &Project, se: &mut SymbolEditor, (active, base): (&[String], &[String]), os: &[Member]) {
    let Doc::Family(k) = se.doc.clone() else { return };
    if !se.canvas.follows {
        ui.horizontal_wrapped(|ui| {
            let what = se.row_name.clone().filter(|_| se.row != Row::Base).map_or_else(|| tr("The display does not follow the editing: it shows the values chosen under Shown values").to_string(), |n| tr_fmt!("The display does not follow the editing: {} is edited, the values chosen under Shown values are shown", n));
            ui.label(RichText::new(what).color(marks::ink(marks::MODE)));
            if ui.link(tr("Follow the editing again")).on_hover_text(tr("The drawing area shows again what is edited (the chain at the bottom right of the drawing area: Display follows editing)")).clicked() {
                se.canvas.follows = true;
            }
        });
    }
    let pieces = se.preview.pieces.filter(|_| families::count_range(prj, &k).is_some());
    let Some(text) = shown_summary(os, active, base, pieces) else { return };
    if ui.link(RichText::new(tr_fmt!("Shown: {}", text)).weak()).on_hover_text(tr("The values the drawing area and the preview show: chosen in the tab Parameters under Shown values; only a view, nothing changes")).clicked() {
        se.side_tree.make_active(|_, t| matches!(t, egui_tiles::Tile::Pane(SidePane::Parameters)));
    }
}

/// A view with its picture (the five layers of primitives) and its connection labels.
pub type Picture = (View, [Vec<Prim>; 5], Vec<(P, String)>);

/// The pane Further views of a family: the 3D model `made` above (`k`: the family, none
/// without a model; turned with `turn`), the pictures of the drawings below; every view of the
/// family, the one edited marked (review R58.11). Gives the view clicked: a click on the 3D
/// picture that is not a drag goes there too, its tooltip says so (review R58.14).
pub fn further_views(ui: &mut egui::Ui, prj: &Project, se: &SymbolEditor, (k, look, found): (Option<&str>, &str, Option<&openecraft_core::parts::Part>), (made, turn, model): (Option<openecraft_parts::Mesh3d>, egui::Id, View), pictures: &[Picture], p: Preview) -> Option<View> {
    let mut go = None;
    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
        let width = ui.available_width().max(120.0);
        // A-R54 Nr. 12: the divider between the model and the drawings is dragged and kept.
        let room = ui.available_height() - 3.0 * ui.spacing().item_spacing.y - ui.text_style_height(&egui::TextStyle::Body) - DIVIDER;
        let share_id = egui::Id::unique("symed_further_split");
        let share = ui.data_mut(|d| d.get_persisted::<f32>(share_id));
        let (upper, lower) = split_at(room, share);
        let lower = if k.is_some() { lower } else { upper + lower };
        if let Some(k) = k {
            let edited = se.view == model;
            if edited {
                ui.label(RichText::new(tr_fmt!("{} (edited)", tr(model.title()))).strong());
            } else if ui.link(tr(model.title())).on_hover_text(tr("Go to this view")).clicked() {
                go = Some(model);
            }
            let size = egui::vec2(width, upper.max(40.0));
            match made {
                Some(mesh) => further_model(ui, prj, se, (k, look, found), (&mesh, turn, size), p, (model, &mut go)),
                None => {
                    ui.allocate_exact_size(size, egui::Sense::hover());
                }
            }
            let (bar, drag) = ui.allocate_exact_size(egui::vec2(width, DIVIDER), egui::Sense::drag());
            let drag = drag.on_hover_cursor(egui::CursorIcon::ResizeVertical).on_hover_text(tr("Drag to share the room between the 3D model and the drawings"));
            let stroke = if drag.hovered() || drag.dragged() { ui.visuals().widgets.hovered.bg_stroke } else { ui.visuals().widgets.noninteractive.bg_stroke };
            ui.painter().hline(bar.x_range(), bar.center().y, stroke);
            if drag.dragged() && room > 0.0 {
                let now = ((upper + drag.drag_delta().y) / room).clamp(0.2, 0.85);
                ui.data_mut(|d| d.insert_persisted(share_id, now));
            }
        }
        let n = pictures.len().max(1) as f32;
        let each = ((width - 8.0 * (n - 1.0)) / n).max(40.0);
        let size = egui::vec2(each, (each * 0.75).min(lower.max(30.0)));
        ui.horizontal(|ui| {
            for (view, parts, pins) in pictures {
                let edited = *view == se.view;
                let tip = if edited { tr_fmt!("{} (edited)", tr(view.title())) } else { format!("{} – {}", tr(view.title()), tr("Go to this view")) };
                let r = result_picture(ui, parts, pins, p, size);
                if edited {
                    ui.painter().rect_stroke(r.rect, 3.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
                }
                if r.on_hover_text(tip).clicked() && !edited {
                    go = Some(*view);
                }
            }
        });
    });
    go
}

/// The 3D picture of [`further_views`]: `mesh` with what it is mounted on, `size` big; a click
/// that is not a drag goes to the model (`go`).
fn further_model(ui: &mut egui::Ui, prj: &Project, se: &SymbolEditor, (k, look, found): (&str, &str, Option<&openecraft_core::parts::Part>), (mesh, turn, size): (&openecraft_parts::Mesh3d, egui::Id, egui::Vec2), p: Preview, (model, go): (View, &mut Option<View>)) {
    let edited = se.view == model;
    let with = mounting_drawn(families::mounting_with(prj, k, look), found).filter(|_| p.mounting).map(|r| openecraft_core::parts::reference::with_reference_drawn(found.unwrap_or(&openecraft_core::parts::Part::default()), mesh, r, false, false));
    let drawn = with.as_ref().unwrap_or(mesh);
    // Fitted to the device, not to the wall around it (R38.7); coupled too, every picture fits
    // itself (B15.3: it follows the direction of the view, not its zoom).
    let overlay = openecraft_canvas::panel_ui::mesh_view::Overlay { turn: Some(turn), compact: true, see_through: SEEN_THROUGH.to_vec(), frame: Some(mesh.bounds()), orthographic: se.preview_linked && se.orthographic, ..Default::default() };
    let shown = openecraft_canvas::panel_ui::mesh_view::mesh_view_editing(ui, drawn, size, &overlay);
    if !shown.drawn {
        openecraft_ui::part_editor::mesh_preview(ui, drawn, size);
    }
    let tip = if edited { tr("The 3D model edited: drag to turn it, wheel to zoom").to_string() } else { format!("{} – {}", tr(model.title()), tr("click: go to this view; drag: turn it, wheel: zoom")) };
    if let Some(r) = shown.response {
        r.on_hover_text(tip);
    }
    if shown.clicked.is_some() && !edited {
        *go = Some(model);
    }
}

/// The height of the divider of [`further_views`].
const DIVIDER: f32 = 6.0;

/// `room` shared between the 3D model and the drawings of [`further_views`]: `share` of it for
/// the model (dragged, A-R54 Nr. 12), else two thirds (R38.6).
pub fn split_at(room: f32, share: Option<f32>) -> (f32, f32) {
    match share {
        Some(s) => {
            let upper = (room.max(0.0) * s.clamp(0.2, 0.85)).floor();
            (upper, room.max(0.0).floor() - upper)
        }
        None => preview_split(room),
    }
}

/// Whether `v` is the view of the installation plan symbol.
pub fn is_plan(v: View) -> bool {
    v.drawing() == Some(Drawing::Plan)
}

/// B15.3 (review R46.9): coupled with the lock, the 3D picture of the further views (`own`) follows
/// the direction of the 3D view (`main`), not its zoom: before it is drawn it takes over the
/// direction and keeps its own zoom. Gives the direction taken over.
pub fn couple_turn(ctx: &egui::Context, main: egui::Id, own: egui::Id) -> Option<(f32, f32)> {
    let (yaw, pitch, _) = ctx.data(|d| d.get_temp::<(f32, f32, f32)>(main))?;
    let zoom = ctx.data(|d| d.get_temp::<(f32, f32, f32)>(own)).map_or(openecraft_canvas::panel_ui::mesh_view::FIT, |t| t.2);
    ctx.data_mut(|d| d.insert_temp(own, (yaw, pitch, zoom)));
    Some((yaw, pitch))
}

/// After the further views are drawn: the picture turned there (`own`, from the direction
/// `before`) turns the 3D view (`main`) the same way, which keeps its zoom (B15.3).
pub fn couple_back(ctx: &egui::Context, main: egui::Id, own: egui::Id, before: Option<(f32, f32)>) {
    let (Some(before), Some((yaw, pitch, _)), Some((_, _, zoom))) = (before, ctx.data(|d| d.get_temp::<(f32, f32, f32)>(own)), ctx.data(|d| d.get_temp::<(f32, f32, f32)>(main))) else { return };
    if (yaw, pitch) != before {
        ctx.data_mut(|d| d.insert_temp(main, (yaw, pitch, zoom)));
    }
}

/// B13.7: the values of the variables of the texts of family `doc` with the variant or number `look`
/// and the values `shown`: `{count}` and every parameter by its key and its name, as a device of
/// these values fills them in; none for a drawing of no family.
pub fn filled_variables(prj: &Project, doc: &Doc, look: &str, shown: &[String]) -> std::collections::BTreeMap<String, String> {
    let Doc::Family(k) = doc else { return Default::default() };
    let mut out = families::shown_values(prj, &families::choice(prj, k, look, shown));
    if let Some(n) = lay::count(look) {
        out.insert("count".to_string(), n.to_string());
    }
    out
}

/// What the rules of the base form of drawing `u` do with the values shown (`look`, `shown`), the
/// base form edited (`base`): the elements they hide (review R50.11, 2D as 3D; only in Expert,
/// `expert`) and, B13.7, each element they change, as they make it.
pub fn ruled_2d(u: &UserSymbol, (look, shown): (&str, &[String]), base: bool, expert: bool) -> (Vec<usize>, Vec<(usize, Prim)>) {
    if !base || u.rules.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let values = u.rules.values(&u.layers, look, shown);
    let (mut hidden, mut changed) = (Vec::new(), Vec::new());
    for (i, q) in u.prims.iter().enumerate() {
        let r: Vec<_> = u.rules.of(&lay::Element { layer: String::new(), id: String::new(), index: i }).into_iter().cloned().collect();
        if r.is_empty() {
            continue;
        }
        match lay::ruled(q, &r, &values) {
            None if expert => hidden.push(i),
            Some(ruled) if ruled != *q => changed.push((i, ruled)),
            _ => {}
        }
    }
    (hidden, changed)
}

/// The name of connection point `i` with its label `label`, the same in the structure, the
/// properties and the menu of the drawing area (Mausprüfung P22c: "Connection point 1" in the
/// properties, "Connection point L" in the structure).
pub fn pin_name(label: &str, i: usize) -> String {
    if label.is_empty() { tr_fmt!("Connection point {}", i + 1) } else { tr_fmt!("Connection point {}", label) }
}
