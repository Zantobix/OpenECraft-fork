//! Symbol editor: the families and symbols of the user's library (the state, drawing and
//! helpers are `openecraft_panes::app::symbol_editor`).

use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::App;
use crate::io::Purpose;
use openecraft_core::families::drawings;
use openecraft_core::families;
use openecraft_core::installation;
use openecraft_core::symbols::layers::{self as lay, LayerRole};
use openecraft_core::geom::P;
use openecraft_core::symbols::Prim;
use openecraft_core::symlib::{Hit, SymbolLibrary, UserSymbol};
use egui::{vec2, RichText, Sense};
use openecraft_panes::app::symbol_editor::family::bodies;
pub(crate) use openecraft_panes::app::symbol_editor::*;
use openecraft_panes::app::symbol_editor::family::*;

impl App {
    /// Makes the bitmap `file` the fallback image of the part picture selected in the
    /// symbol editor (put in when its properties are next shown).
    pub(super) fn symbol_picture_loaded(&mut self, file: openecraft_core::document::Document) {
        self.symed.picture = Some(file);
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn symbol_editor_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let mut action = None;
        let mut edits: Vec<Edit> = Vec::new();
        // Undo and redo of the editor (the project's are off while it is open).
        let (z, y) = ui.input(|i| (command_key(i, egui::Key::Z, false), command_key(i, egui::Key::Y, false) || command_key(i, egui::Key::Z, true)));
        if !ui.ctx().text_edit_focused() && !self.symed.busy() {
            if z && !self.symed.points.is_empty() {
                // While a curve is drawn: its last point back.
                self.symed.points.pop();
                self.symed.handles.pop();
            } else if z {
                self.library.undo();
                self.symed.set_selection(Vec::new());
            } else if y {
                self.library.redo();
                self.symed.set_selection(Vec::new());
            }
        }
        let (unsaved, written) = (self.library.unsaved(), self.library.written());
        let (can_undo, can_redo) = (self.library.can_undo(), self.library.can_redo());
        let project = &self.session.prj;
        let (prj, se) = (&mut self.library.prj, &mut self.symed);
        // A family or symbol that is gone: the first one there is.
        let valid = match &se.doc {
            Doc::Family(k) => families::get(prj, k).is_some(),
            Doc::Symbol(k) => prj.symbols.iter().any(|u| &u.key == k),
            // The start page: the library as a tree (R31.12).
            Doc::None => true,
        };
        if !valid {
            se.doc = prj.symbols.iter().find(|u| !drawings::is_drawing(&u.key)).map_or(Doc::None, |u| Doc::Symbol(u.key.clone()));
            se.row = Row::Base;
            se.hit = None;
        }
        let family = matches!(se.doc, Doc::Family(_));
        if !family {
            se.view = View::Schematic;
        }
        // ------------------------------------------------ ribbon (as the main window's)
        // Tabs of the ribbon (R31.13): Start always, Draw in a 2D drawing, 3D in the 3D view.
        let tab_id = egui::Id::unique("symed_ribbon_tab");
        let in_2d = se.doc != Doc::None && se.view != View::Model && se.row != Row::Family;
        let in_3d = family && se.view == View::Model && se.row != Row::Family;
        let mut tab: u8 = ui.data(|d| d.get_temp(tab_id)).unwrap_or(0);
        if (tab == 1 && !in_2d) || (tab == 2 && !in_3d) {
            tab = 0;
        }
        egui::Panel::top("symed_ribbon").resizable(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut tab, 0, tr("Start"));
                if in_2d {
                    ui.selectable_value(&mut tab, 1, tr("Draw"));
                }
                if in_3d {
                    ui.selectable_value(&mut tab, 2, tr("3D"));
                }
            });
            ui.horizontal_top(|ui| {
            if tab == 0 {
            ribbon_group(ui, tr("Device family or symbol"), |ui| {
                ui.vertical(|ui| {
                    // Chosen on the start page (Library) and by the path above the drawing.
                    let title = match &se.doc {
                        Doc::Family(k) => families::get(prj, k).map(families::title).unwrap_or_default(),
                        Doc::Symbol(k) => prj.symbols.iter().find(|u| &u.key == k).map(|u| u.name.clone()).unwrap_or_default(),
                        Doc::None => tr("Library").to_string(),
                    };
                    ui.strong(title);
                    if let Doc::Family(k) = &se.doc {
                        let o = families::library::origin(prj, project, k);
                        ui.label(RichText::new(o.describe()).weak().small()).on_hover_text(tr("Project › Use in the project puts the family of your library into the open project; Take from the project puts one of the project into your library"));
                    }

                    // New, copy, duplicate and delete are on the start page beside the
                    // library tree (R32.2); here only what concerns the one shown.
                    if let Doc::Family(k) = &se.doc {
                        if families::overrides_builtin(prj, k) && ui.button(tr("Reset to built-in")).on_hover_text(tr("Deletes the family or symbol from the library (Ctrl+Z takes it back); a built-in family cannot be deleted")).clicked() {
                            edits.push(Edit::Delete);
                        }
                    }
                });
            });
            ribbon_group(ui, tr("Library"), |ui| {
                if super::ribbon_ui::large_widget(ui, Icon::Save, tr("Save library"), false, true, false).on_hover_text(tr("Saves the families and symbols in the library of the user (independent of the project)")).clicked() {
                    action = Some(Action::Save);
                }
                ui.vertical(|ui| {
                    if icons::text_button(ui, Icon::Upload, tr("Import…")).on_hover_text(tr("Merge a symbol library file")).clicked() {
                        action = Some(Action::Import);
                    }
                    if ui.add_enabled_ui(!prj.symbols.is_empty(), |ui| icons::text_button(ui, Icon::Download, tr("Export…"))).inner.on_hover_text(tr("All user symbols as library file")).clicked() {
                        action = Some(Action::Export);
                    }
                    // Always the same row, so that the ribbon does not move when it changes.
                    ui.horizontal(|ui| {
                        if unsaved {
                            ui.colored_label(crate::style::lock(), tr("not saved"));
                        } else if written {
                            ui.weak(tr("saved"));
                        } else {
                            ui.weak(tr("saving …"));
                        }
                        if ui.add_enabled(unsaved, egui::Button::new(tr("Discard changes")).small()).on_hover_text(tr("Back to the library as last saved")).clicked() {
                            action = Some(Action::Discard);
                        }
                    });
                });
            });
            // Which view of a family: its overview (main page), a drawing, the 3D model.
            if family {
                ribbon_group(ui, tr("View of the family"), |ui| {
                    ui.vertical(|ui| {
                        if ui.add(egui::Button::selectable(se.row == Row::Family, tr("Overview"))).on_hover_text(tr("Name, base family, presets, values, product series and products")).clicked() {
                            se.row = Row::Family;
                            se.hit = None;
                        }
                        if ui.add(egui::Button::selectable(se.row != Row::Family && se.view != View::Model, tr("2D"))).on_hover_text(tr("The installation plan symbol and the schematic symbol")).clicked() {
                            if se.row == Row::Family {
                                se.row = Row::Base;
                            }
                            if se.view == View::Model {
                                se.view = View::Plan;
                            }
                            tab = 1;
                        }
                        if ui.add(egui::Button::selectable(se.row != Row::Family && se.view == View::Model, tr("3D"))).on_hover_text(tr("The 3D model and its bodies")).clicked() {
                            if matches!(se.row, Row::Family | Row::Base) {
                                se.row = match &se.doc {
                                    Doc::Family(k) => families::variants(prj, k).first().map_or(Row::Base, |(_, v)| Row::Variant(v.key.clone())),
                                    _ => Row::Base,
                                };
                            }
                            se.view = View::Model;
                            tab = 2;
                        }
                    });
                });
            }
            ribbon_group(ui, tr("Edit"), |ui| {
                if super::ribbon_ui::large_widget(ui, Icon::Undo, tr("Undo"), false, can_undo, false).on_hover_text(tr("Undo (Ctrl+Z)")).clicked() && can_undo {
                    action = Some(Action::Undo);
                }
                if super::ribbon_ui::large_widget(ui, Icon::Redo, tr("Redo"), false, can_redo, false).on_hover_text(tr("Redo (Ctrl+Y)")).clicked() && can_redo {
                    action = Some(Action::Redo);
                }
            });
            }
            // The drawing tools (in the 3D view there is nothing to draw).
            let drawing_view = se.view != View::Model && se.doc != Doc::None;
            if tab == 2 {
                // The tools of the bodies of the family (R32.2): the list beside the model
                // shows them and the settings of the one chosen.
                let list = match &se.doc {
                    Doc::Family(k) => families::bodies_of(prj, k),
                    _ => &[],
                };
                let chosen = se.body.filter(|i| *i < list.len());
                ribbon_group(ui, tr("Bodies"), |ui| {
                    for (icon, title, kind) in [(Icon::Cube, tr("New box"), bodies::NewBody::Box), (Icon::Circle, tr("New cylinder"), bodies::NewBody::Cylinder), (Icon::Polygon, tr("New extrusion"), bodies::NewBody::Extrusion)] {
                        if super::ribbon_ui::large_widget(ui, icon, title, false, true, false).clicked() {
                            se.body_op = Some(bodies::BodyOp::Add(kind));
                        }
                    }
                    if super::ribbon_ui::large_widget(ui, Icon::Delete, tr("Delete"), false, chosen.is_some(), false).clicked() {
                        se.body_op = chosen.map(bodies::BodyOp::Remove);
                    }
                    ui.vertical(|ui| {
                        if ui.add_enabled(chosen.is_some(), egui::Button::new(tr("Duplicate"))).clicked() {
                            se.body_op = chosen.map(bodies::BodyOp::Duplicate);
                        }
                        if ui.add_enabled(chosen.is_some_and(|i| i + 1 < list.len()), egui::Button::new(tr("Move up"))).clicked() {
                            se.body_op = chosen.map(|i| bodies::BodyOp::Move(i, true));
                        }
                        if ui.add_enabled(chosen.is_some_and(|i| i > 0), egui::Button::new(tr("Move down"))).clicked() {
                            se.body_op = chosen.map(|i| bodies::BodyOp::Move(i, false));
                        }
                    });
                });
                let body = chosen.and_then(|i| list.get(i));
                ribbon_group(ui, tr("Join"), |ui| {
                    ui.vertical(|ui| {
                        for (j, name) in [(openecraft_parts::bodies::Join::Union, tr("Add")), (openecraft_parts::bodies::Join::Difference, tr("Cut away")), (openecraft_parts::bodies::Join::Intersection, tr("Keep the common part"))] {
                            if ui.add_enabled(body.is_some(), egui::Button::selectable(body.is_some_and(|b| b.join == j), name)).clicked() {
                                se.body_op = chosen.map(|i| bodies::BodyOp::Join(i, j));
                            }
                        }
                    });
                });
                ribbon_group(ui, tr("Repeat"), |ui| {
                    ui.vertical(|ui| {
                        for (r, name) in [(bodies::Repeat::Once, tr("Once")), (bodies::Repeat::PerCount, tr("Once per number")), (bodies::Repeat::Grows, tr("Grows with the number"))] {
                            if ui.add_enabled(body.is_some(), egui::Button::selectable(body.is_some_and(|b| bodies::repeat_of(b) == r), name)).clicked() {
                                se.body_op = chosen.map(|i| bodies::BodyOp::Repeat(i, r));
                            }
                        }
                    });
                });
            }
            if tab == 1 {
            ribbon_group(ui, tr("Draw"), |ui| {
                for (t, label, tip) in SymTool::ALL.iter().copied().filter(|(t, _, _)| t.large()) {
                    let tip = match t.key() {
                        Some((_, k)) => format!("{} ({k})", tr(tip)),
                        None => tr(tip).to_string(),
                    };
                    if super::ribbon_ui::large_widget(ui, t.icon(), &tool_title(label), se.tool == t, drawing_view, false).on_hover_text(tip).clicked() && drawing_view {
                        se.set_tool(t);
                    }
                }
                ui.vertical(|ui| {
                    for (t, label, tip) in SymTool::ALL.iter().copied().filter(|(t, _, _)| !t.large()) {
                        if ui.add_enabled(drawing_view, egui::Button::selectable(se.tool == t, tool_title(label))).on_hover_text(tr(tip)).clicked() {
                            se.set_tool(t);
                        }
                    }
                    grid_menu(ui, se);
                });
            });
            }
            if tab == 0 {
            ribbon_group(ui, tr("View"), |ui| {
                let shown = side_shows(se, SidePane::Settings);
                if super::ribbon_ui::large_widget(ui, Icon::Properties, tr("Settings"), shown, true, false).on_hover_text(tr("Properties of the family, of the chosen variant or option, of the symbol and of its selected element")).clicked() {
                    side_show(se, if shown && !se.side_float.contains(&SidePane::Settings) { SidePane::Options } else { SidePane::Settings });
                }
                if super::ribbon_ui::large_widget(ui, Icon::Help, tr("Help"), se.help, true, false).clicked() {
                    se.help = !se.help;
                }
                ui.vertical(|ui| {
                    ui.menu_button(tr("Project"), |ui| {
                        let doc = se.doc.clone();
                        if ui.add_enabled(doc != Doc::None, egui::Button::new(tr("Use in the project"))).on_hover_text(tr("Puts this family (with its base families and drawings) or this symbol into the open project; a version the project has is replaced")).clicked() {
                            action = Some(Action::Adopt(doc));
                            ui.close();
                        }
                        ui.menu_button(tr("Take from the project"), |ui| {
                            let mut any = false;
                            for f in &project.property_db.families {
                                any = true;
                                if ui.button(&f.name).clicked() {
                                    action = Some(Action::FromProject(Doc::Family(f.key.clone())));
                                    ui.close();
                                }
                            }
                            for u in project.symbols.iter().filter(|u| !drawings::is_drawing(&u.key)) {
                                any = true;
                                if ui.button(&u.name).clicked() {
                                    action = Some(Action::FromProject(Doc::Symbol(u.key.clone())));
                                    ui.close();
                                }
                            }
                            if !any {
                                ui.weak(tr("The project has no families or symbols of its own."));
                            }
                        });
                    });

                });
            });
            }
            });
        });
        ui.data_mut(|d| d.insert_temp(tab_id, tab));
        // Where the editor is (R31.14): Library › base family › family; a click on the
        // library goes back to the start page.
        egui::Panel::top("symed_breadcrumb").resizable(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.link(tr("Library")).on_hover_text(tr("Back to the start page: all families and symbols")).clicked() {
                    se.doc = Doc::None;
                    se.row = Row::Base;
                    se.hit = None;
                }
                let mut trail: Vec<(Doc, String)> = Vec::new();
                match &se.doc {
                    Doc::Family(k) => {
                        for f in families::lineage(prj, k).into_iter().rev() {
                            trail.push((Doc::Family(f.key.clone()), families::title(f)));
                        }
                    }
                    Doc::Symbol(k) => trail.extend(prj.symbols.iter().find(|u| &u.key == k).map(|u| (se.doc.clone(), u.name.clone()))),
                    Doc::None => {}
                }
                let n = trail.len();
                for (i, (doc, name)) in trail.into_iter().enumerate() {
                    ui.label("›");
                    if i + 1 == n {
                        ui.strong(name);
                    } else if ui.link(name).clicked() {
                        se.doc = doc;
                        se.row = Row::Family;
                        se.hit = None;
                    }
                }
            });
        });
        // The library's version of a built-in family was made from an earlier one: the
        // built-in family may draw and offer more (taken over or kept, asked once).
        if let Doc::Family(k) = &se.doc {
            if families::builtin_newer(prj, k) {
                egui::Panel::top("symed_newer").resizable(false).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(crate::style::lock(), tr("The built-in version of this device family is newer than the one in your library."));
                        if ui.button(tr("Take over built-in")).on_hover_text(tr("Replaces your version by the built-in family as it is now (its drawings are drawn anew; Ctrl+Z takes it back)")).clicked() {
                            edits.push(Edit::TakeBuiltin);
                        }
                        if ui.button(tr("Keep mine")).on_hover_text(tr("Keeps your version and does not ask again until the built-in family changes")).clicked() {
                            edits.push(Edit::KeepOwn);
                        }
                    });
                });
            }
        }
        let (vs, os) = members(prj, &se.doc);
        if !se.look.is_empty() && !vs.iter().any(|v| v.key == se.look) {
            se.look.clear();
        }
        se.shown.retain(|o| os.iter().any(|x| &x.key == o));
        let valid_row = match &se.row {
            Row::Family => family,
            Row::Base => true,
            Row::Variant(k) => vs.iter().any(|v| &v.key == k),
            Row::Option(k) => os.iter().any(|o| &o.key == k) || k.starts_with(lay::COUNT_ABOVE),
        };
        if !valid_row {
            se.row = Row::Base;
        }
        // An option is edited over a variant it is available for.
        if let Row::Option(k) = &se.row {
            let now = if se.look.is_empty() { vs.first().map(|v| v.key.as_str()).unwrap_or_default() } else { se.look.as_str() };
            if !offered(&os, k, now) {
                if let Some(v) = vs.iter().find(|v| offered(&os, k, &v.key)) {
                    se.look.clone_from(&v.key);
                }
            }
        }
        let look = if se.look.is_empty() { vs.first().map(|v| v.key.clone()).unwrap_or_default() } else { se.look.clone() };
        let current = drawing(prj, &se.doc, se.view);
        // Both drawings for the pictures in the lists (the edited one as it is edited below).
        // (in the 3D view neither drawing is edited: both are needed).
        let plan = if se.view == View::Plan { None } else { drawing(prj, &se.doc, View::Plan) };
        let schematic = if se.view == View::Schematic { None } else { drawing(prj, &se.doc, View::Schematic) };
        let mut edited = current.as_ref().map(|(u, _)| u.clone());
        let mut shown_now: Vec<String> = se.shown.clone();
        if let Row::Option(k) = &se.row {
            if !shown_now.contains(k) {
                shown_now.push(k.clone());
            }
        }
        // Options are drawn over the variants they are available for only.
        shown_now.retain(|o| offered(&os, o, &look));
        // What asked for the settings (a gear, a double click) shows them at the right.
        if se.props {
            side_show(se, SidePane::Settings);
            se.props = false;
        }
        let side = se.side_width.clamp(260.0, (ui.available_width() * 0.6).max(260.0));
        // The width is shared out once: a drawing taking what is left would widen a
        // floating window a little every frame.
        let left = (ui.available_width() - side - 40.0).max(320.0);
        ui.horizontal_top(|ui| {
            // ------------------------------------------------ drawing
            ui.vertical(|ui| {
                ui.set_width(left);
                match (&mut edited, se.view) {
                    // The main page of the family instead of a drawing.
                    _ if se.row == Row::Family => {
                        if let Doc::Family(k) = &se.doc {
                            family_page(ui, prj, project, k, (&vs, &os), &mut edits);
                        }
                    }
                    (Some(u), View::Plan | View::Schematic) => {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(se.view.title()).strong());
                            ui.separator();
                        });
                        let layer = layer_of(u, &se.row, &look);
                        // An option is seen over the variant looked at or over all of them at
                        // once (their union); a right click on their grey elements hides or
                        // changes them in the option.
                        let option = layer.filter(|i| u.layers[*i].role == LayerRole::Option);
                        if option.is_some() {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut se.union, tr("All variants")).on_hover_text(tr("Show the option over all variants at once (each element once), to hide or change their elements for it: right click on a grey element"));
                                let hidden = option.map_or(0, |i| u.layers[i].hides.len());
                                if hidden > 0 {
                                    ui.weak(tr_fmt!("Hidden by the option: {}", hidden));
                                    if ui.small_button(tr("Show them again")).clicked() {
                                        if let Some(i) = option {
                                            u.layers[i].hides.clear();
                                        }
                                    }
                                }
                            });
                        }
                        let keys: Vec<String> = u.layers.iter().filter(|l| l.role == LayerRole::Variant).map(|l| l.key.clone()).collect();
                        // The common graphics are edited on their own; an option over the variant
                        // looked at or all of them.
                        // An option is seen over the variants it is available for only.
                        let available: Option<Vec<String>> = match (&se.doc, &se.row) {
                            (Doc::Family(fk), Row::Option(o)) => families::options(prj, fk).into_iter().find(|(_, x)| &x.key == o).map(|(_, x)| x.variants.clone()).filter(|v| !v.is_empty()),
                            _ => None,
                        };
                        let variants: Vec<&str> = match (&se.row, option.is_some() && se.union) {
                            (Row::Base, _) => Vec::new(),
                            (_, true) => keys.iter().map(String::as_str).filter(|k| available.as_ref().is_none_or(|a| a.iter().any(|x| x == k))).collect(),
                            (_, false) => vec![look.as_str()],
                        };
                        // Every element has a name, and what the options hide or change
                        // points at it (also after elements were reordered).
                        u.name_elements();
                        let around = lay::around_of(&u.prims, &u.layers, layer, &variants, &shown_now);
                        let sources: Vec<Option<lay::Element>> = around.iter().map(|(e, _)| e.clone()).collect();
                        let mut under: Vec<Prim> = around.into_iter().map(|(_, q)| q).collect();
                        if se.row != Row::Base {
                            under.extend(pins_around(u, layer, &look, &shown_now));
                        }
                        let mut asked = None;
                        // What the option changes of the variants is on its layer while it is
                        // edited, after its own elements, to be moved, turned or given another
                        // line like them; the change is worked out from that afterwards.
                        let own = option.map(|i| {
                            let (base, layers) = (u.prims.clone(), u.layers.clone());
                            let changed: Vec<Prim> = layers[i].changes.iter().filter_map(|c| lay::element(&base, &layers, &c.element).map(|q| lay::apply(q, c))).collect();
                            u.layers[i].changes.retain(|c| lay::element(&base, &layers, &c.element).is_some());
                            let n = u.layers[i].prims.len();
                            u.layers[i].prims.extend(changed);
                            n
                        });
                        let ghosts = option.map(|_| Ghosts { sources: &sources, asked: &mut asked });
                        on_layer(layer, u, |u| canvas(ui, se, u, &under, ghosts));
                        // Elements deleted from the common graphics or a variant: what the
                        // options hide follows.
                        let deleted = std::mem::take(&mut se.deleted);
                        let key = match layer {
                            None => Some(String::new()),
                            Some(i) if u.layers[i].role == LayerRole::Variant => Some(u.layers[i].key.clone()),
                            Some(_) => None,
                        };
                        if let Some(key) = key {
                            for index in &deleted {
                                lay::deleted(&mut u.layers, &key, *index);
                            }
                        }
                        if let (Some(i), Some(n)) = (option, own) {
                            take_changes(u, i, n, &deleted, se);
                        }
                        // An element of a variant hidden or changed in the option.
                        if let (Some((e, change)), Some(i)) = (asked, option) {
                            if change {
                                if !u.layers[i].changes.iter().any(|c| c.element.same(&e)) {
                                    u.layers[i].changes.push(lay::Change { element: e, ..Default::default() });
                                }
                                // Chosen at once, to be moved or turned.
                                let k = u.layers[i].prims.len() + u.layers[i].changes.len() - 1;
                                se.set_selection(vec![Hit::Prim(k)]);
                            } else if !u.layers[i].hides.iter().any(|h| h.same(&e)) {
                                u.layers[i].hides.push(e);
                            }
                        }
                        ui.weak(tr("Wheel: zoom · right click: menu, while drawing cancel · Ctrl + click: several elements"));
                    }
                    _ if se.view == View::Model => {
                        ui.label(RichText::new(se.view.title()).strong());
                        let part = match &se.row {
                            Row::Variant(k) => vs.iter().find(|v| &v.key == k).map(|v| v.part.clone()),
                            Row::Option(k) => os.iter().find(|o| &o.key == k).map(|o| option_part(prj, &se.doc, o, &look)),
                            Row::Family | Row::Base => None,
                        }
                        .unwrap_or_default();
                        let found = installation::find_part(prj, &part);
                        // What the part is mounted on (rail, flush box, wall), shown with it
                        // and its origin, to be switched off.
                        let reference = found.and_then(openecraft_core::parts::reference::reference);
                        let shown_id = egui::Id::unique("symed_mounting_reference");
                        let mut shown = ui.data(|d| d.get_temp::<bool>(shown_id)).unwrap_or(true);
                        if let Some(r) = reference {
                            let what = match r {
                                openecraft_core::parts::reference::Reference::Rail => tr("Mounting rail TS35, as in the panel layout"),
                                openecraft_core::parts::reference::Reference::FlushBox => tr("Flush box in the wall"),
                                openecraft_core::parts::reference::Reference::Wall => tr("Wall (surface-mounted)"),
                            };
                            if ui.checkbox(&mut shown, tr_fmt!("Mounted on: {}", what)).on_hover_text(tr("Shows what the part is mounted on and the origin of its model (red x, green y, blue z): the point by which it is placed")).changed() {
                                ui.data_mut(|d| d.insert_temp(shown_id, shown));
                            }
                        }
                        // A family's own model: its bodies, edited beside the picture.
                        let made = match &se.doc {
                            Doc::Family(k) => {
                                let mut made = None;
                                ui.horizontal_top(|ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(340.0_f32.min(left / 2.0));
                                        let options: Vec<String> = se.shown.clone();
                                        made = bodies::panel(ui, prj, k, (&look, &options), (&mut se.body, se.body_op.take()), &mut edits);
                                    });
                                });
                                made
                            }
                            _ => None,
                        };
                        let size = vec2(left, (ui.available_height() - 40.0).clamp(300.0, 900.0));
                        let boxed = found.filter(|p| p.model_3d.is_none()).and_then(|p| p.size_box());
                        match made.as_ref().or(found.and_then(|p| p.model_3d.as_deref())).or(boxed.as_ref()) {
                            Some(mesh) => {
                                let with = match (found, reference) {
                                    (Some(p), Some(r)) if shown => Some(openecraft_core::parts::reference::with_reference(p, mesh, r)),
                                    _ => None,
                                };
                                let mesh = with.as_ref().unwrap_or(mesh);
                                if !openecraft_canvas::panel_ui::mesh_view::mesh_view(ui, mesh, size) {
                                    openecraft_ui::part_editor::mesh_preview(ui, mesh, size);
                                }
                            }
                            None => {
                                let why = match (&se.row, found) {
                                    (Row::Base, _) => tr("The common graphics have no 3D model: it is that of the part of each variant.").to_string(),
                                    (_, None) if part.is_empty() => tr("No part yet: choose it in the settings (gear).").to_string(),
                                    (_, None) => tr_fmt!("Unknown part: {}", part),
                                    (_, Some(_)) => tr_fmt!("{} has no 3D model", part),
                                };
                                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                                ui.painter().rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
                                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, why, egui::FontId::proportional(14.0), ui.visuals().weak_text_color());
                            }
                        }
                        ui.weak(tr("The 3D model is that of the part of the variant; of an option that of the part the variant with the option comes to (else of its accessory). It cannot be changed per option here yet: choose the parts in the properties. Without a model the part is drawn as a box of its size."));
                    }
                    _ => {
                        library_page(ui, prj, project, se, &mut edits);
                    }
                }
            });
            if se.doc == Doc::None {
                return;
            }
            // The edge of the panel at the right: dragged, it widens or narrows it.
            let (edge, drag) = ui.allocate_exact_size(vec2(8.0, ui.available_height()), Sense::drag());
            let drag = drag.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            if drag.dragged() {
                se.side_width = (side - drag.drag_delta().x).clamp(260.0, 900.0);
            }
            let stroke = if drag.hovered() || drag.dragged() { ui.visuals().widgets.hovered.bg_stroke } else { ui.visuals().widgets.noninteractive.bg_stroke };
            ui.painter().vline(edge.center().x, edge.y_range(), stroke);
            // ------------------------------------------------ panel at the right
            ui.vertical(|ui| {
                ui.set_width(side);
                let ctx = ui.ctx().clone();
                let mut tree = std::mem::replace(&mut se.side_tree, egui_tiles::Tree::empty(egui::Id::unique("symed_side_swap")));
                let mut floating = std::mem::take(&mut se.side_float);
                let pictures = |ui: &mut egui::Ui, se: &mut SymbolEditor, row: Row, part: &str, variant: &str, options: &[String], edited: &Option<UserSymbol>| {
                    ui.horizontal(|ui| {
                        if family {
                            let on = se.row == row && se.view == View::Model;
                            if model_cell(ui, prj, part, on).clicked() {
                                se.row = row.clone();
                                se.view = View::Model;
                                if let Row::Variant(k) = &row {
                                    se.look.clone_from(k);
                                }
                            }
                        }
                        for view in [View::Plan, View::Schematic] {
                            if !family && view == View::Plan {
                                continue;
                            }
                            let u = match view {
                                _ if view == se.view => edited.as_ref(),
                                View::Plan => plan.as_ref().map(|(u, _)| u),
                                _ => schematic.as_ref().map(|(u, _)| u),
                            };
                            let (ghost, own) = match (u, &row) {
                                (Some(u), Row::Base) => (Vec::new(), u.prims.clone()),
                                (Some(u), _) => match layer_of(u, &row, variant) {
                                    Some(i) => (lay::around(&u.prims, &u.layers, Some(i), variant, options), lay::own(&u.prims, &u.layers, i)),
                                    None => (Vec::new(), lay::prims(&u.prims, &u.layers, variant, options).into_owned()),
                                },
                                (None, _) => (Vec::new(), Vec::new()),
                            };
                            // The connection points of the row: the common ones and those of its layers.
                            let mut pins: Vec<(P, String)> = u.map(|u| u.pins.iter().map(|x| (x.pos, x.label.clone())).collect()).unwrap_or_default();
                            if let (Some(u), false) = (u, row == Row::Base) {
                                pins.extend(lay::pins(&u.layers, variant, options).iter().map(|x| (x.pos, x.label.clone())));
                            }
                            if thumb(ui, (&ghost, &own), &pins, se.row == row && se.view == view, view.title()).clicked() {
                                if se.row != row || se.view != view {
                                    se.hit = None;
                                    se.start = None;
                                }
                                se.row = row.clone();
                                se.view = view;
                                if let Row::Variant(k) = &row {
                                    se.look.clone_from(k);
                                }
                            }
                        }
                    });
                };
                let mut draw = |ui: &mut egui::Ui, pane: SidePane, se: &mut SymbolEditor| match pane {
                SidePane::Settings => {
                    egui::ScrollArea::vertical().id_salt("symed_settings").auto_shrink([false, false]).show(ui, |ui| {
                        properties_window(ui, prj, se, &look, (&vs, &os), &mut edited, &mut edits);
                    });
                }
                SidePane::Options => {
                egui::ScrollArea::vertical().id_salt("symed_options").auto_shrink([false, false]).max_height((ui.available_height() - 32.0).max(60.0)).show(ui, |ui| {
                    if os.is_empty() {
                        ui.weak(tr("No options: what a device can be fitted with (USB, surge protection …), shown over every variant."));
                    }
                    // As the variants: the top one last, drawn over the others; where two
                    // change the same property of an element, it wins. The values of a
                    // parameter are layers in its folder (R31.4), dragged only inside it.
                    let mut order: Vec<usize> = Vec::new();
                    for n in (0..os.len()).rev() {
                        if order.contains(&n) {
                            continue;
                        }
                        let g = &os[n].group;
                        order.extend((0..=n).rev().filter(|m| *m == n || (!g.is_empty() && &os[*m].group == g)));
                    }
                    let family_key = match &se.doc {
                        Doc::Family(k) => Some(k.clone()),
                        _ => None,
                    };
                    let mut folder = String::new();
                    for n in order {
                        let o = &os[n];
                        if o.group != folder {
                            folder.clone_from(&o.group);
                            if !folder.is_empty() {
                                let id = ui.make_persistent_id(("symed_folder", &folder));
                                let open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(true);
                                ui.horizontal(|ui| {
                                    if ui.add(egui::Button::new(if open { "⏷" } else { "▶" }).small().frame(false)).on_hover_text(tr("Show or hide the values of the parameter")).clicked() {
                                        ui.data_mut(|d| d.insert_temp(id, !open));
                                    }
                                    ui.strong(families::translated(&folder));
                                    if let Some(f) = family_key.as_deref().and_then(|k| families::get(prj, k)) {
                                        let mut only_one = !families::together_groups(prj, &f.key).contains(&folder);
                                        let own = !o.inherited;
                                        if ui.add_enabled(own, egui::Checkbox::new(&mut only_one, tr("Exclude each other"))).on_hover_text(tr("Only one value of the parameter at a time (a choice); off: each value is yes or no")).changed() {
                                            let mut f = families::editable(f);
                                            f.together.retain(|g| g != &folder);
                                            if !only_one {
                                                f.together.push(folder.clone());
                                            }
                                            edits.push(Edit::Family(Box::new(f)));
                                        }
                                    }
                                });
                                if !open {
                                    continue;
                                }
                            }
                        } else if !folder.is_empty() && !ui.data(|d| d.get_temp::<bool>(ui.make_persistent_id(("symed_folder", &folder)))).unwrap_or(true) {
                            continue;
                        }
                        let row = Row::Option(o.key.clone());
                        let indent = if o.group.is_empty() { 0 } else { 14 };
                        let (_, dropped) = ui.dnd_drop_zone::<OptionDrag, ()>(egui::Frame::NONE.inner_margin(egui::Margin { left: indent, ..Default::default() }), |ui| {
                        let (chosen, ()) = card(ui, se.row == row, side - 16.0, |ui| {
                            ui.horizontal(|ui| {
                                if !o.inherited {
                                    ui.dnd_drag_source(ui.scope_id().with(("symed_drag_option", &o.key)), OptionDrag(o.key.clone()), |ui| {
                                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                        icons::paint(ui.painter(), r, Icon::Move, ui.visuals().weak_text_color());
                                    })
                                    .response
                                    .on_hover_text(tr("Drag to change the order: options above win where they change the same"));
                                }
                                let mut on = se.shown.contains(&o.key);
                                if ui.checkbox(&mut on, "").on_hover_text(tr("Show the option in the drawing")).changed() {
                                    if on {
                                        se.shown.push(o.key.clone());
                                    } else {
                                        se.shown.retain(|x| x != &o.key);
                                    }
                                }
                                if name_field(ui, se, &row, &o.name, !o.inherited, &mut edits) {
                                    se.row = row.clone();
                                    se.hit = None;
                                }
                                ui.weak(if o.change { tr("Change") } else { tr("Addition") });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if icons::button(ui, Icon::Settings, tr("Settings of the option: name, kind, mark, accessory, the variants it fits")).clicked() {
                                        se.row = row.clone();
                                        se.props = true;
                                        se.hit = None;
                                    }
                                    if ui.add_enabled(!o.inherited && n > 0, egui::Button::new("⏷").small()).on_hover_text(tr("Move down: options above it win where they change the same")).clicked() {
                                        edits.push(Edit::MoveOption(o.key.clone(), false));
                                    }
                                    if ui.add_enabled(!o.inherited && n + 1 < os.len(), egui::Button::new("⏶").small()).on_hover_text(tr("Move up: it wins over the options below where they change the same")).clicked() {
                                        edits.push(Edit::MoveOption(o.key.clone(), true));
                                    }
                                });
                            });
                            let over = if offered(&os, &o.key, &look) { look.clone() } else { vs.iter().find(|v| offered(&os, &o.key, &v.key)).map_or_else(|| look.clone(), |v| v.key.clone()) };
                            let part = option_part(prj, &se.doc, o, &over);
                            pictures(ui, se, row.clone(), &part, &over, std::slice::from_ref(&o.key), &edited);
                        });
                        if chosen && se.row != row {
                            se.row = row.clone();
                            se.hit = None;
                        }
                        });
                        // Only inside its folder: a value of another parameter stays where it is.
                        let same_folder = |k: &str| os.iter().find(|x| x.key == k).is_some_and(|x| x.group == o.group);
                        if let Some(k) = dropped.filter(|k| k.0 != o.key && same_folder(&k.0)) {
                            edits.push(Edit::MoveOptionTo(k.0.clone(), n));
                        }
                    }
                });
                // The layers drawn by the number (R31.4, R31.7): a folder of their own.
                if let Some(u) = edited.as_ref() {
                    let counted: Vec<(String, String)> = u.layers.iter().filter(|l| drawings::is_count_layer(l) && l.variant.is_empty()).map(|l| (l.key.clone(), l.name.clone())).collect();
                    if !counted.is_empty() {
                        let name = match &se.doc {
                            Doc::Family(k) => families::count_of(prj, k).map(|(n, _)| n),
                            _ => None,
                        };
                        ui.strong(name.unwrap_or_else(|| tr("Number of pieces").to_string())).on_hover_text(tr("Layers drawn by the number of the device: count>1 from two on"));
                        for (key, name) in counted {
                            let row = Row::Option(key.clone());
                            ui.horizontal(|ui| {
                                ui.add_space(14.0);
                                if ui.selectable_label(se.row == row, format!("{name}  ({key})")).clicked() {
                                    se.row = row.clone();
                                    se.look = vs.iter().find(|v| v.key.parse::<u32>().is_ok_and(|n| n > 1)).map_or_else(|| se.look.clone(), |v| v.key.clone());
                                    se.hit = None;
                                }
                            });
                        }
                    }
                }
                ui.horizontal(|ui| {
                    if icons::text_button(ui, Icon::Plus, tr("New option")).clicked() {
                        edits.push(Edit::AddOption);
                    }
                    let sel = matches!(&se.row, Row::Option(k) if os.iter().any(|o| &o.key == k && !o.inherited));
                    if ui.add_enabled(sel, egui::Button::new(tr("Delete"))).clicked() {
                        edits.push(Edit::Remove(se.row.clone()));
                    }
                });
                }
                SidePane::Variants => {
                egui::ScrollArea::vertical().id_salt("symed_variants").auto_shrink([false, false]).max_height((ui.available_height() - 32.0).max(60.0)).show(ui, |ui| {
                    // The top variant first, as layers in a drawing program: each one is
                    // drawn over those under it. Dragged by its handle onto another one, it
                    // takes that one's place.
                    for (i, v) in vs.iter().enumerate().rev() {
                        let row = Row::Variant(v.key.clone());
                        let (_, dropped) = ui.dnd_drop_zone::<String, ()>(egui::Frame::NONE, |ui| {
                            let (chosen, ()) = card(ui, se.row == row, side - 16.0, |ui| {
                                ui.horizontal(|ui| {
                                    if !v.inherited {
                                        ui.dnd_drag_source(ui.scope_id().with(("symed_drag", &v.key)), v.key.clone(), |ui| {
                                            let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                            icons::paint(ui.painter(), r, Icon::Move, ui.visuals().weak_text_color());
                                        })
                                        .response
                                        .on_hover_text(tr("Drag to change the order"));
                                    }
                                    if name_field(ui, se, &row, &v.name, !v.inherited, &mut edits) {
                                        se.row = row.clone();
                                        se.look = v.key.clone();
                                        se.hit = None;
                                    }
                                    // What it builds on, in either drawing.
                                    let mut on: Vec<String> = Vec::new();
                                    for u in [edited.as_ref(), plan.as_ref().map(|(u, _)| u), schematic.as_ref().map(|(u, _)| u)].into_iter().flatten() {
                                        if let Some(l) = u.layers.iter().find(|l| l.role == LayerRole::Variant && l.key == v.key) {
                                            for b in lay::bases(l) {
                                                let n = vs.iter().find(|x| x.key == b).map_or(b.clone(), |x| x.name.clone());
                                                if !on.contains(&n) {
                                                    on.push(n);
                                                }
                                            }
                                        }
                                    }
                                    // In the order of the list, shortened before the buttons.
                                    on.sort_by_key(|n| vs.iter().position(|x| &x.name == n));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if icons::button(ui, Icon::Settings, tr("Settings of the variant: name, part, what it inherits from")).clicked() {
                                            se.row = row.clone();
                                            se.look = v.key.clone();
                                            se.props = true;
                                            se.hit = None;
                                        }
                                        if ui.add_enabled(!v.inherited && i > 0, egui::Button::new("⏷").small()).on_hover_text(tr("Move down")).clicked() {
                                            edits.push(Edit::Move(v.key.clone(), false));
                                        }
                                        if ui.add_enabled(!v.inherited && i + 1 < vs.len(), egui::Button::new("⏶").small()).on_hover_text(tr("Move up")).clicked() {
                                            edits.push(Edit::Move(v.key.clone(), true));
                                        }
                                        if !on.is_empty() {
                                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                                let text = RichText::new(tr_fmt!("Builds on {}", on.join(", "))).color(ui.visuals().weak_text_color());
                                                ui.add(egui::Label::new(text).truncate()).on_hover_text(tr("What the variants under it draw shows through; it draws only what it adds (gear: Inherits from)"));
                                            });
                                        }
                                    });
                                });
                                let fitting: Vec<String> = se.shown.iter().filter(|o| offered(&os, o, &v.key)).cloned().collect();
                                pictures(ui, se, row.clone(), &v.part, &v.key, &fitting, &edited);
                            });
                            if chosen && se.row != row {
                                se.row = row.clone();
                                se.look = v.key.clone();
                                se.hit = None;
                            }
                        });
                        if let Some(k) = dropped.filter(|k| **k != v.key) {
                            edits.push(Edit::MoveTo(k.to_string(), i));
                        }
                    }
                    let (chosen, ()) = card(ui, se.row == Row::Base, side - 16.0, |ui| {
                        ui.horizontal(|ui| {
                            let text = if se.row == Row::Base { RichText::new(tr("Common graphics")).strong() } else { RichText::new(tr("Common graphics")) };
                            ui.label(text).on_hover_text(tr("What every variant shows; the variants are drawn over it"));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icons::button(ui, Icon::Settings, tr("Settings of the family and of the symbol")).clicked() {
                                    se.row = Row::Base;
                                    se.props = true;
                                    se.hit = None;
                                }
                            });
                        });
                        pictures(ui, se, Row::Base, "", "", &[], &edited);
                    });
                    if chosen && se.row != Row::Base {
                        se.row = Row::Base;
                        se.hit = None;
                    }
                });
                ui.horizontal(|ui| {
                    if icons::text_button(ui, Icon::Plus, tr("New variant")).clicked() {
                        edits.push(Edit::AddVariant);
                    }
                    let sel = matches!(&se.row, Row::Variant(k) if vs.iter().any(|v| &v.key == k && !v.inherited));
                    if ui.add_enabled(sel, egui::Button::new(tr("Delete"))).clicked() {
                        edits.push(Edit::Remove(se.row.clone()));
                    }
                });
                }
                };
                // The panes in their tabs, to be dragged into other places of the panel,
                // split or floated (the pane menu of a tab bar).
                let mut request = {
                    let mut pane_draw = |ui: &mut egui::Ui, pane: SidePane| draw(ui, pane, &mut *se);
                    let mut behavior = SideTabs { draw: &mut pane_draw, request: None };
                    let height = ui.available_height().max(200.0);
                    ui.allocate_ui(vec2(side, height), |ui| tree.ui(&mut behavior, ui));
                    behavior.request
                };
                // Floating panes: windows inside the editor, docked back by a button.
                let mut dock_back = None;
                for (n, pane) in floating.iter().copied().enumerate() {
                    let mut open = true;
                    let at = ui.max_rect().left_top() + vec2(-380.0, 40.0 + 30.0 * n as f32);
                    egui::Window::new(tr(pane.title())).id(egui::Id::unique(("symed_float", n))).open(&mut open).collapsible(false).order(egui::Order::Foreground).default_pos(at).default_width(340.0).max_width(520.0).resizable(true).show(&ctx, |ui| {
                        if icons::text_button(ui, Icon::Panes, tr("Dock")).on_hover_text(tr("Back into the panel at the right")).clicked() {
                            dock_back = Some(pane);
                        }
                        ui.separator();
                        ui.allocate_ui(vec2(ui.available_width(), 560.0), |ui| draw(ui, pane, &mut *se));
                    });
                    if !open {
                        dock_back = Some(pane);
                    }
                }
                if let Some(pane) = dock_back {
                    floating.retain(|p| *p != pane);
                    side_add(&mut tree, pane);
                    tree.make_active(|_, t| matches!(t, egui_tiles::Tile::Pane(p) if *p == pane));
                }
                match request.take() {
                    Some(SideRequest::Float(pane)) => {
                        if let Some(id) = tree.tiles.find_pane(&pane) {
                            tree.remove_recursively(id);
                            floating.push(pane);
                        }
                    }
                    Some(SideRequest::Split(pane, dir)) => side_split(&mut tree, pane, dir),
                    Some(SideRequest::Help) => se.help = true,
                    Some(SideRequest::Close) => se.side_closed = true,
                    None => {}
                }
                // Every pane somewhere: one closed by emptying its tabs comes back.
                for pane in [SidePane::Options, SidePane::Variants, SidePane::Settings] {
                    if tree.tiles.find_pane(&pane).is_none() && !floating.contains(&pane) && !(pane == SidePane::Settings && se.side_closed) {
                        side_add(&mut tree, pane);
                    }
                }
                se.side_tree = tree;
                se.side_float = floating;
            });
        });
        if se.help {
            let mut open = true;
            help_window(ctx, &mut open);
            se.help = open;
        }
        // ------------------------------------------------ apply
        if let (Some((orig, have)), Some(u)) = (&current, &edited) {
            if u != orig {
                if let Doc::Family(k) = &se.doc {
                    if !have {
                        if let Some(which) = se.view.drawing() {
                            let _ = drawings::ensure(prj, k, which, &installation::current_drawing_of(which));
                        }
                    }
                }
                if let Some(x) = prj.symbols.iter_mut().find(|x| x.key == u.key) {
                    *x = u.clone();
                }
            }
        }
        let mut message = None;
        for e in edits {
            if let Err(m) = apply(prj, se, e) {
                message = Some(m);
            }
        }
        if let Some(m) = message {
            self.notify(ctx, m);
        }
        // ------------------------------------------------ question when saving
        if let Some(asked) = self.library.asking.clone() {
            let mut cancel = false;
            egui::Window::new(tr("Save changed families")).collapsible(false).resizable(false).min_width(480.0).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
                ui.label(tr("The open project uses changed families on these devices:"));
                egui::ScrollArea::vertical().max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
                for (k, devices) in &asked {
                    let name = families::get(&self.library.prj, k).map(families::title).unwrap_or_else(|| k.clone());
                    ui.label(RichText::new(name).strong());
                    for a in devices {
                        match a.pins {
                            Some((before, after)) if after < before => {
                                ui.colored_label(crate::style::lock(), tr_fmt!("{}: {} instead of {} connection points – connections at the points that go are lost", a.tag, after, before));
                            }
                            Some((before, after)) => {
                                ui.label(tr_fmt!("{}: {} instead of {} connection points", a.tag, after, before));
                            }
                            None => {
                                ui.label(format!("  {}", a.tag));
                            }
                        }
                    }
                }
                });
                ui.add_space(6.0);
                ui.label(tr("Replace them in the project (the devices are drawn anew), or keep the changes as copies of the families and leave the project as it is?"));
                ui.horizontal(|ui| {
                    if ui.button(tr("Replace in the project")).clicked() {
                        action = Some(Action::Answer(true));
                    }
                    if ui.button(tr("Keep as family copies")).clicked() {
                        action = Some(Action::Answer(false));
                    }
                    if ui.button(tr("Cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
            if cancel {
                self.library.asking = None;
            }
        }
        if std::mem::take(&mut self.symed.pick_picture) {
            self.io.open(ctx, Purpose::SymbolPicture);
        }
        if std::mem::take(&mut self.symed.pick_image) {
            self.io.open(ctx, Purpose::SymbolImage);
        }
        match action {
            Some(Action::Import) => {
                self.symed.into_library = true;
                self.io.open(ctx, Purpose::Symbols);
            }
            Some(Action::Export) => {
                let lib = SymbolLibrary { symbols: self.library.prj.symbols.to_vec() };
                let json = serde_json::to_string_pretty(&lib).unwrap_or_default();
                self.export(ctx, "symbols.json".into(), (tr("OpenECraft symbol library"), "json"), json);
            }
            Some(Action::Adopt(doc)) => {
                // Through the command use_device_families: one undo step of the project.
                let done = match doc {
                    Doc::Family(k) => self.use_library_family(&k),
                    Doc::Symbol(k) => match self.library.prj.symbols.iter().find(|u| u.key == k).cloned() {
                        Some(u) => self.use_in_project(Vec::new(), vec![u]),
                        None => Ok(()),
                    },
                    Doc::None => Ok(()),
                };
                match done {
                    Ok(()) => self.notify(ctx, tr("Taken into the project")),
                    Err(e) => self.notify(ctx, e),
                }
            }
            Some(Action::FromProject(doc)) => {
                match &doc {
                    Doc::Family(k) => {
                        families::library::adopt(&mut self.library.prj, &self.session.prj, k);
                    }
                    Doc::Symbol(k) => {
                        if let Some(u) = self.session.prj.symbols.iter().find(|u| &u.key == k).cloned() {
                            self.library.prj.symbols.retain(|x| &x.key != k);
                            self.library.prj.symbols.push(u);
                        }
                    }
                    Doc::None => {}
                }
                self.symed.doc = doc;
                self.symed.row = Row::Base;
            }
            Some(Action::Save) => self.library.save(&self.session.prj),
            Some(Action::Undo) => {
                self.library.undo();
                self.symed.set_selection(Vec::new());
            }
            Some(Action::Redo) => {
                self.library.redo();
                self.symed.set_selection(Vec::new());
            }
            Some(Action::Discard) => {
                self.library.discard();
                self.symed.hit = None;
            }
            Some(Action::Answer(replace)) => {
                let keys: Vec<String> = self.library.asking.iter().flatten().map(|(k, _)| k.clone()).collect();
                self.library.answer(replace);
                // The devices of the open project are drawn with the new version.
                if replace {
                    let n: usize = keys.iter().map(|k| installation::replace_family(self.session.prj.legacy_mut(), &self.library.prj, k)).sum();
                    self.notify(ctx, tr_fmt!("Saved; {} devices of the project drawn anew", n));
                }
            }
            None => {}
        }
        let busy = self.symed.busy();
        self.library.track(busy);
    }
}

impl App {
    /// The question when the editor is closed with unsaved changes: save them, discard
    /// them, or stay in the editor. Saving may ask about the project first; the editor
    /// closes once the library is saved.
    pub(super) fn symbol_editor_closing(&mut self, ctx: &egui::Context) {
        if !self.symed.closing {
            return;
        }
        if self.library.asking.is_some() {
            return;
        }
        if !self.library.unsaved() {
            self.symed.closing = false;
            self.symed.open = false;
            return;
        }
        let mut choice = None;
        egui::Modal::new(egui::Id::unique("symed_closing")).show(ctx, |ui| {
            ui.label(RichText::new(tr("Close the symbol editor")).strong());
            ui.label(tr("The library has changes that are not saved."));
            ui.horizontal(|ui| {
                if ui.button(tr("Save library")).clicked() {
                    choice = Some(0);
                }
                if ui.button(tr("Discard changes")).clicked() {
                    choice = Some(1);
                }
                if ui.button(tr("Cancel")).clicked() {
                    choice = Some(2);
                }
            });
        });
        match choice {
            Some(0) => self.library.save(&self.session.prj),
            Some(1) => {
                self.library.discard();
                self.symed.closing = false;
                self.symed.open = false;
            }
            Some(2) => self.symed.closing = false,
            _ => {}
        }
    }
}

impl App {
    /// Adds a symbol showing the picture or SVG drawing `file` to the library, named after
    /// it, and opens it, shown whole; its connection points are added in the editor.
    pub(super) fn symbol_image_loaded(&mut self, ctx: &egui::Context, file: &str, bytes: &[u8]) {
        let name = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        match openecraft_core::symbol_image::symbol(&self.library.prj.symbols, name, file, bytes, openecraft_core::symbol_image::WIDTH, None, Vec::new()) {
            Ok(u) => {
                self.symed.open = true;
                self.symed.doc = Doc::Symbol(u.key.clone());
                self.symed.row = Row::Base;
                self.symed.fit(&u);
                self.library.prj.symbols.push(u);
                self.library.track(false);
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }
}

#[cfg(test)]
mod tests;
