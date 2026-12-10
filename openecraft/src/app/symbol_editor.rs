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

/// How far the values are set in under their parameter (R34.3).
const INDENT: i8 = 28;

/// Where the 3D view keeps how it is turned (shared with the preview window coupled to
/// it, R35.9).
const TURN: &str = "symed_3d_turn";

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
        // Tabs of the ribbon (R31.13): Start always, 2D in a drawing, 3D in the 3D view;
        // named as the views of the family are (R35.10: not "Draw" above and "2D" below).
        let tab_id = egui::Id::unique("symed_ribbon_tab");
        let in_2d = se.doc != Doc::None && se.view != View::Model && se.row != Row::Family;
        let in_3d = family && se.view == View::Model && se.row != Row::Family;
        let mut tab: u8 = ui.data(|d| d.get_temp(tab_id)).unwrap_or(0);
        if (tab == 1 && !in_2d) || (tab == 2 && !in_3d) {
            tab = 0;
        }
        egui::Panel::top("symed_ribbon").resizable(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut tab, 0, tab_title(0));
                if in_2d {
                    ui.selectable_value(&mut tab, 1, tab_title(1));
                }
                if in_3d {
                    ui.selectable_value(&mut tab, 2, tab_title(2));
                }
            });
            // A narrow window scrolls the ribbon instead of breaking its texts into letters.
            egui::ScrollArea::horizontal().id_salt("symed_ribbon_scroll").show(ui, |ui| { ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend); ui.horizontal_top(|ui| {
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
                // A click chooses a body; its arrows only with the tool Move (R36.9).
                ribbon_group(ui, tr("Tools"), |ui| {
                    if super::ribbon_ui::large_widget(ui, Icon::Select, tr("Select"), !se.moving, true, false).on_hover_text(tr("A click on the model chooses a body, nothing else (V)")).clicked() {
                        se.moving = false;
                    }
                    if super::ribbon_ui::large_widget(ui, Icon::Move, tr("Move"), se.moving, true, false).on_hover_text(tr("Shows the arrows of the body chosen: drag one to move the body along x, y or z (M)")).clicked() {
                        se.moving = true;
                    }
                });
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
                let structure = se.doc != Doc::None && !se.left_closed;
                if super::ribbon_ui::large_widget(ui, Icon::Layer, tr("Structure"), structure, true, false).on_hover_text(tr("The pane at the left: the bodies of the 3D model or the elements of a drawing, and below them the settings of what is chosen (of a value, of the symbol)")).clicked() {
                    se.left_closed = structure;
                }
                // The editor shows what is edited, the preview the result (R36.4, R36.8); the
                // result in the editor too on request.
                if super::ribbon_ui::large_widget(ui, Icon::Symbol, tr("Result in the editor"), se.result, se.doc != Doc::None, false).on_hover_text(tr("Off: the editor shows only what is edited – the elements of the layer or value chosen, the variables as written, no copies, no colours; the preview shows the result. On: the drawing and the 3D model show the other layers, the copies and the previews too")).clicked() {
                    se.result = !se.result;
                }
                if super::ribbon_ui::large_widget(ui, Icon::Panes, tr("Preview"), se.preview_window, se.doc != Doc::None, false).on_hover_text(tr("The device as it is shown, in 3D and both drawings: a window of its own, or docked at the left or the right (the menu of its tab)")).clicked() {
                    se.preview_window = !se.preview_window;
                }
                // The previews (R35.4, R35.5, R36.2): all at once (pressed again: as before),
                // each by itself; only here (R36.5) and as icons in the preview (R36.8).
                if super::ribbon_ui::large_widget(ui, Icon::Eye, tr("All previews"), se.preview.all(), se.doc != Doc::None, false).on_hover_text(tr("Switches the three previews on at once; pressed again, they are set back as they were before. They apply to the preview and, with Result in the editor, to the drawing")).clicked() {
                    se.preview.toggle_all();
                }
                ui.vertical(|ui| {
                    ui.add_enabled_ui(se.doc != Doc::None, |ui| preview_each(ui, &mut se.preview));
                });
                ui.vertical(|ui| {
                    // The layers of the number whatever number is shown (R35.9): only seen
                    // with the result in the editor.
                    if ui.add_enabled(se.doc != Doc::None && se.result, egui::Button::selectable(se.all_counts, tr("Always show number layers"))).on_hover_text(tr("Draws the elements of the layers of the number (Number > 1, …) whatever number of pieces is shown, also in the common graphics")).clicked() {
                        se.all_counts = !se.all_counts;
                    }
                });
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
            }); });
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
        // What asked for the settings (a gear, a double click) shows them at the left,
        // below the list (R34.8): those of the value, not of a body chosen before.
        if se.props {
            show_settings(se);
            se.body = None;
            se.props = false;
        }
        // The values the 3D model shows (with the defaults of the choices always chosen).
        let active_now: Vec<String> = match &se.doc {
            Doc::Family(k) => families::shown_options(prj, k, &shown_now),
            _ => shown_now.clone(),
        };
        // The number of the family (its name, smallest, largest and default one).
        let counted: Option<(String, (u32, u32, u32))> = match &se.doc {
            Doc::Family(k) => families::count_of(prj, k).map(|(n, _)| n).zip(families::count_range(prj, k)),
            _ => None,
        };
        let side = se.side_width.clamp(260.0, (ui.available_width() * 0.6).max(260.0));
        // The width is shared out once: a drawing taking what is left would widen a
        // floating window a little every frame.
        // The pane at the left (R33.7): the bodies of the 3D model, the elements of a drawing.
        let show_left = se.doc != Doc::None && se.row != Row::Family && !se.left_closed;
        // The preview docked at the left or the right (R36.3): at the left in the panel
        // of the structure, or alone while that is closed or floats.
        let preview_on = se.preview_window && se.doc != Doc::None;
        let preview_left = preview_on && se.preview_dock == PreviewDock::Left;
        let lone_left = preview_left && (!show_left || se.left_float);
        let counted_range = counted.as_ref().map(|(_, (lo, hi, _))| (*lo, *hi));
        let lw = se.left_width.clamp(240.0, 640.0);
        let docked = if (show_left && !se.left_float) || lone_left { lw + 8.0 } else { 0.0 };
        let left = (ui.available_width() - side - 40.0 - docked).max(320.0);
        ui.horizontal_top(|ui| {
            // ------------------------------------------------ panel at the left
            if show_left {
                let mut ltree = std::mem::replace(&mut se.left_tree, egui_tiles::Tree::empty(egui::Id::unique("symed_left_swap")));
                if !left_tree_whole(&ltree) {
                    ltree = left_tree();
                }
                side_keep(&mut ltree, SidePane::Preview, preview_left && !se.left_float);
                let request = if se.left_float {
                    let (mut open, mut dock) = (true, false);
                    egui::Window::new(tr("Structure")).id(egui::Id::unique("symed_left_float")).open(&mut open).collapsible(false).order(egui::Order::Foreground).default_pos(ui.max_rect().left_top() + vec2(20.0, 60.0)).default_width(300.0).resizable(true).show(ctx, |ui| {
                        if icons::text_button(ui, Icon::Panes, tr("Dock")).on_hover_text(tr("Back into the panel at the left")).clicked() {
                            dock = true;
                        }
                        ui.separator();
                        ui.allocate_ui(vec2(ui.available_width(), 560.0), |ui| structure_pane(ui, prj, se, &look, (&vs, &os), &active_now, &mut edited, &mut edits));
                    });
                    if dock || !open {
                        se.left_float = false;
                    }
                    if !open {
                        se.left_closed = true;
                    }
                    None
                } else {
                    let mut out = None;
                    ui.vertical(|ui| {
                        ui.set_width(lw);
                        let mut draw = |ui: &mut egui::Ui, pane: SidePane| match pane {
                            SidePane::Settings => settings_pane(ui, prj, se, &look, (&vs, &os), &active_now, &mut edited, &mut edits),
                            SidePane::Preview => {
                                let d = shown_drawings(se.view, &edited, (&plan, &schematic));
                                // A low pane scrolls to the pictures below the 3D view.
                                egui::ScrollArea::vertical().id_salt("symed_preview_scroll").show(ui, |ui| preview_pane(ui, prj, se, (&look, &active_now), counted_range, d));
                            }
                            _ => structure_list(ui, prj, se, &look, &mut edited, &mut edits),
                        };
                        let mut behavior = SideTabs { draw: &mut draw, request: None };
                        let height = ui.available_height().max(200.0);
                        ui.allocate_ui(vec2(lw, height), |ui| ltree.ui(&mut behavior, ui));
                        out = behavior.request;
                    });
                    // Its edge: dragged, it widens or narrows the panel.
                    let (edge, drag) = ui.allocate_exact_size(vec2(8.0, ui.available_height()), Sense::drag());
                    let drag = drag.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                    if drag.dragged() {
                        se.left_width = (lw + drag.drag_delta().x).clamp(240.0, 640.0);
                    }
                    let stroke = if drag.hovered() || drag.dragged() { ui.visuals().widgets.hovered.bg_stroke } else { ui.visuals().widgets.noninteractive.bg_stroke };
                    ui.painter().vline(edge.center().x, edge.y_range(), stroke);
                    out
                };
                match request {
                    Some(r) if preview_request(se, &r) => {}
                    Some(SideRequest::Float(_) | SideRequest::Split(..)) => se.left_float = true,
                    Some(SideRequest::Close(_)) => se.left_closed = true,
                    _ => {}
                }
                se.left_tree = ltree;
            } else if se.body_op.is_some() && se.view == View::Model {
                // The ribbon asked for a change of the bodies: the list shows it.
                se.left_closed = false;
            }
            if lone_left {
                let mut request = None;
                ui.vertical(|ui| {
                    ui.set_width(lw);
                    let mut tree = lone_tree(SidePane::Preview, "symed_lone_left");
                    let d = shown_drawings(se.view, &edited, (&plan, &schematic));
                    let mut draw = |ui: &mut egui::Ui, _: SidePane| preview_pane(ui, prj, se, (&look, &active_now), counted_range, d);
                    let mut behavior = SideTabs { draw: &mut draw, request: None };
                    let height = ui.available_height().max(200.0);
                    ui.allocate_ui(vec2(lw, height), |ui| tree.ui(&mut behavior, ui));
                    request = behavior.request;
                });
                let (edge, drag) = ui.allocate_exact_size(vec2(8.0, ui.available_height()), Sense::drag());
                let drag = drag.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                if drag.dragged() {
                    se.left_width = (lw + drag.drag_delta().x).clamp(240.0, 640.0);
                }
                ui.painter().vline(edge.center().x, edge.y_range(), ui.visuals().widgets.noninteractive.bg_stroke);
                if let Some(r) = request {
                    preview_request(se, &r);
                }
            }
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
                            view_state(ui, se);
                        });
                        let layer = layer_of(u, &se.row, &look);
                        // An option is seen over the variant looked at or over all of them at
                        // once (their union); a right click on their grey elements hides or
                        // changes them in the option.
                        let option = layer.filter(|i| u.layers[*i].role == LayerRole::Option);
                        if option.is_some() {
                            ui.horizontal(|ui| {
                                let variants = u.layers.iter().any(|l| l.role == LayerRole::Variant);
                                if !se.result {
                                    ui.weak(tr("Elements of the variants are hidden or changed for the option with Result in the editor (ribbon Start)"));
                                } else if variants {
                                    ui.checkbox(&mut se.union, tr("All variants")).on_hover_text(tr("Show the option over all variants at once (each element once), to hide or change their elements for it: right click on a grey element"));
                                }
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
                        let variants: Vec<String> = match (&se.row, option.is_some() && se.union) {
                            // The common graphics with the values shown over them, grey
                            // (R34.16: a value chosen above is seen here too).
                            (Row::Base, _) if counted.is_some() => vec![look.clone()],
                            (Row::Base, _) => Vec::new(),
                            (_, true) => keys.iter().filter(|k| available.as_ref().is_none_or(|a| a.iter().any(|x| x == *k))).cloned().collect(),
                            (_, false) => vec![look.clone()],
                        };
                        // The layers of the number seen whatever number is shown (R35.9).
                        let variants = if se.all_counts && counted.is_some() { with_all_counts(&u.layers, &variants, &look) } else { variants };
                        let variants: Vec<&str> = variants.iter().map(String::as_str).collect();
                        // Every element has a name, and what the options hide or change
                        // points at it (also after elements were reordered).
                        u.name_elements();
                        // The raw view (R36.4): what is edited alone.
                        let around = if se.result { lay::around_of(&u.prims, &u.layers, layer, &variants, &shown_now) } else { Vec::new() };
                        let sources: Vec<Option<lay::Element>> = around.iter().map(|(e, _)| e.clone()).collect();
                        let mut under: Vec<Prim> = around.into_iter().map(|(_, q)| q).collect();
                        if se.row != Row::Base && se.result {
                            under.extend(pins_around(u, layer, &look, &shown_now));
                        }
                        // The copies of the layers repeated per piece, derived, as many as the
                        // pieces shown (R34.6): of the layer edited and of those seen under it;
                        // in violet with the preview of them (R35.4).
                        let shown_n = look.parse::<u32>().ok().filter(|_| counted.is_some());
                        se.copies = shown_n.filter(|_| se.result).map(|n| copies_seen(&u.layers, layer, (&variants, &shown_now), n)).unwrap_or_default();
                        // The variables filled in (R35.5): in the texts of the other layers and,
                        // drawn only, in those of the layer edited.
                        se.fill = shown_n.filter(|_| se.result && se.preview.filled);
                        if se.fill.is_some() {
                            lay::fill_count(&mut under, &look);
                            lay::fill_count(&mut se.copies, &look);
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
                        let ghosts = option.filter(|_| se.result).map(|_| Ghosts { sources: &sources, asked: &mut asked });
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
                        let part = match &se.row {
                            Row::Variant(k) => vs.iter().find(|v| &v.key == k).map(|v| v.part.clone()),
                            Row::Option(k) => os.iter().find(|o| &o.key == k).map(|o| option_part(prj, &se.doc, o, &look)),
                            Row::Family | Row::Base => vs.iter().find(|v| v.key == look).map(|v| v.part.clone()),
                        }
                        .unwrap_or_default();
                        let found = installation::find_part(prj, &part);
                        let family_key = match &se.doc {
                            Doc::Family(k) => Some(k.clone()),
                            _ => None,
                        };
                        // What the 3D model shows: the values shown (with the defaults of
                        // the choices always chosen) and the value edited.
                        let active = match &family_key {
                            Some(k) => families::shown_options(prj, k, &shown_now),
                            None => shown_now.clone(),
                        };
                        // What the part is mounted on (rail, flush box, wall, R33.16): the
                        // family's mounting, else the part's; shown with the zero point.
                        let mounting = family_key.as_deref().and_then(|k| families::mounting_of(prj, k));
                        let flush = flush_mounted(&active, found.map(|p| p.description.as_str()));
                        let reference = match mounting {
                            Some(families::Mounting::Rail) => Some(openecraft_core::parts::reference::Reference::Rail),
                            Some(_) if flush => Some(openecraft_core::parts::reference::Reference::FlushBox),
                            Some(_) => Some(openecraft_core::parts::reference::Reference::Wall),
                            None => found.and_then(openecraft_core::parts::reference::reference),
                        };
                        let shown_id = egui::Id::unique("symed_mounting_reference");
                        let mut shown = ui.data(|d| d.get_temp::<bool>(shown_id)).unwrap_or(true);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(se.view.title()).strong());
                            view_state(ui, se);
                            if let Some(r) = reference {
                                let what = match r {
                                    openecraft_core::parts::reference::Reference::Rail => tr("Mounting rail TS35, as in the panel layout"),
                                    openecraft_core::parts::reference::Reference::FlushBox => tr("Flush box in the wall"),
                                    openecraft_core::parts::reference::Reference::Wall => tr("Wall (surface-mounted)"),
                                };
                                if ui.checkbox(&mut shown, tr_fmt!("Mounted on: {}", what)).on_hover_text(tr("Shows what the part is mounted on and the zero point of its model (red x, green y, blue z): the point by which it is placed. The mounting is set in the overview of the family.")).changed() {
                                    ui.data_mut(|d| d.insert_temp(shown_id, shown));
                                }
                            }
                        });
                        // The zero point of the family's model (R33.3): typed or picked, the
                        // pick snapping to corners and middles (R34.1).
                        if let Some(f) = family_key.as_deref().filter(|k| !families::bodies_of(prj, k).is_empty()).and_then(|k| families::get(prj, k)) {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(tr("Zero point (mm)")).on_hover_text(tr("The point of the model that sits at the mounting reference: for a flush-mounted device the face of the wall in the middle of the box. The places of the bodies count from it."));
                                let mut zero = families::zero_of(prj, &f.key);
                                let mut changed = false;
                                for v in zero.iter_mut() {
                                    changed |= ui.add(egui::DragValue::new(v).speed(0.25).max_decimals(1)).changed();
                                }
                                if ui.add(egui::Button::selectable(se.zero_pick, tr("Pick zero point"))).on_hover_text(tr("Then click on the model: near a corner, the middle of an edge or of a face it snaps there (a ring shows the point); elsewhere the point clicked across the wall, the depth staying as typed")).clicked() {
                                    se.zero_pick = !se.zero_pick;
                                }
                                if zero != [0.0; 3] && ui.small_button(tr("Reset")).clicked() {
                                    zero = [0.0; 3];
                                    changed = true;
                                }
                                if changed {
                                    let mut own = families::editable(f);
                                    own.zero = zero;
                                    edits.push(Edit::Family(Box::new(own)));
                                }
                                if se.zero_pick {
                                    ui.colored_label(ui.visuals().selection.stroke.color, tr("Click on the model to set the zero point"));
                                }
                            });
                        }
                        // A family's own model: its bodies, the one chosen marked (R33.8), those
                        // of other rows derived (R34.19), the flush box a body (R34.15).
                        let own_mounting = family_key.as_deref().is_some_and(|k| families::bodies_of(prj, k).iter().any(|b| b.mounting));
                        // A body of the mounting chosen (the flush box) lies in the wall: the
                        // wall keeps an opening for it (R35.13).
                        let chosen_mounting = family_key.as_deref().is_some_and(|k| se.body.and_then(|i| families::bodies_of(prj, k).get(i)).is_some_and(|b| b.mounting));
                        let made = family_key.as_deref().and_then(|k| bodies::model(prj, k, (&look, &active), (&se.row, se.body, se.preview.in_editor(se.result), shown)));
                        // In the raw view only the bodies drawn are picked and snapped to (R36.4).
                        let drawn_only = (!se.result).then_some((&se.row, se.body));
                        let size = vec2(left, (ui.available_height() - 40.0).clamp(300.0, 900.0));
                        let boxed = found.filter(|p| p.model_3d.is_none()).and_then(|p| p.size_box());
                        match made.as_ref().or(found.and_then(|p| p.model_3d.as_deref())).or(boxed.as_ref()) {
                            Some(mesh) => {
                                let base = openecraft_core::parts::Part::default();
                                let with = match reference_kept(reference, chosen_mounting) {
                                    Some(r) if shown => Some(openecraft_core::parts::reference::with_reference_drawn(found.unwrap_or(&base), mesh, r, !own_mounting, made.is_none())),
                                    _ => None,
                                };
                                let drawn = with.as_ref().unwrap_or(mesh);
                                // Over the model: the axes of the zero point (always on top,
                                // R34.20), the points to snap to, the arrows of the body chosen.
                                let overlay = match family_key.as_deref().filter(|_| made.is_some()) {
                                    Some(k) => openecraft_canvas::panel_ui::mesh_view::Overlay {
                                        axes: shown.then_some([0.0; 3]),
                                        snaps: if se.zero_pick { bodies::snaps(prj, k, (&look, &active), shown, drawn_only).into_iter().map(|(q, _)| q).collect() } else { Vec::new() },
                                        // The arrows only with the tool Move (R36.9).
                                        gizmo: se.body.filter(|_| !se.zero_pick && se.moving).and_then(|i| bodies::anchor(prj, k, (&look, &active), i)),
                                        turn: Some(egui::Id::unique(TURN)),
                                        compact: false,
                                        // The wall seen through while its flush box is chosen (R35.13).
                                        see_through: (chosen_mounting && shown).then_some(openecraft_core::parts::reference::WALL),
                                    },
                                    None => openecraft_canvas::panel_ui::mesh_view::Overlay { turn: Some(egui::Id::unique(TURN)), ..Default::default() },
                                };
                                // The tools of the 3D view by their keys (R36.9).
                                if !ui.ctx().text_edit_focused() {
                                    let (v, m) = ui.input(|i| (i.key_pressed(egui::Key::V) || i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::M)));
                                    se.moving = tool_after_key(se.moving, v, m);
                                }
                                let view = openecraft_canvas::panel_ui::mesh_view::mesh_view_editing(ui, drawn, size, &overlay);
                                if !view.drawn {
                                    openecraft_ui::part_editor::mesh_preview(ui, drawn, size);
                                }
                                // An arrow of the body chosen dragged (R34.13): moved along its
                                // axis, snapping to the points of the other bodies, else to 1 mm.
                                if let (Some((axis, mm, going)), Some(k), Some(i)) = (view.moved, family_key.as_deref(), se.body) {
                                    let list = families::bodies_of(prj, k);
                                    if let Some(b) = list.get(i) {
                                        let start = *se.body_drag.get_or_insert(b.at);
                                        let zero = families::zero_of(prj, k);
                                        let targets: Vec<f32> = bodies::snaps(prj, k, (&look, &active), shown, drawn_only).into_iter().filter(|(_, j)| *j != i).map(|(q, _)| q[axis] + zero[axis]).collect();
                                        let mut at = start;
                                        at[axis] = bodies::snap_value(start[axis] + mm, &targets, 1.0, 1.5);
                                        if at != b.at {
                                            if let Some(f) = families::get(prj, k) {
                                                let mut own = families::editable(f);
                                                own.bodies = list.to_vec();
                                                own.bodies[i].at = at;
                                                edits.push(Edit::Family(Box::new(own)));
                                            }
                                        }
                                    }
                                    if !going {
                                        se.body_drag = None;
                                    }
                                } else if se.body_drag.is_some() && view.moved.is_none() {
                                    se.body_drag = None;
                                }
                                // A click on the model chooses the body there, or sets the zero point.
                                if let (Some(ray), Some(k)) = (view.clicked, family_key.as_deref()) {
                                    match (view.snapped, bodies::picked(prj, k, (&look, &active), ray, drawn_only)) {
                                        // Snapped: the point as it is (R34.1), in the coordinates of the bodies.
                                        (Some(q), _) if se.zero_pick => {
                                            if let Some(f) = families::get(prj, k) {
                                                let zero = families::zero_of(prj, k);
                                                let mut own = families::editable(f);
                                                own.zero = std::array::from_fn(|i| ((q[i] + zero[i]) * 10.0).round() / 10.0);
                                                edits.push(Edit::Family(Box::new(own)));
                                            }
                                            se.zero_pick = false;
                                        }
                                        (None, Some((_, at))) if se.zero_pick => {
                                            if let Some(f) = families::get(prj, k) {
                                                let mut own = families::editable(f);
                                                own.zero = picked_zero(families::zero_of(prj, k), at);
                                                edits.push(Edit::Family(Box::new(own)));
                                            }
                                            se.zero_pick = false;
                                        }
                                        (_, Some((i, _))) => {
                                            se.body = Some(i);
                                            se.left_closed = false;
                                        }
                                        (_, None) => se.body = None,
                                    }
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
                        if made.is_some() {
                            ui.weak(tr("Drag: turn · wheel: zoom · click: choose a body (orange, also in the list at the left) · tool Move (M): drag its arrows along x, y, z · cube: look from a side"));
                        } else {
                            ui.weak(tr("The 3D model is that of the part of the variant; of an option that of the part the variant with the option comes to (else of its accessory). It cannot be changed per option here yet: choose the parts in the properties. Without a model the part is drawn as a box of its size."));
                        }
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
                        align_pictures(ui);
                        if family {
                            let on = se.row == row && se.view == View::Model;
                            // The model of the family's bodies with the values shown (R33.14),
                            // else that of the part.
                            let mesh = family_mesh(prj, &se.doc, variant, options);
                            if model_cell(ui, prj, part, mesh.as_ref(), on).clicked() {
                                se.row = row.clone();
                                se.view = View::Model;
                                if let Row::Variant(k) = &row {
                                    se.look.clone_from(k);
                                }
                                // Clicked, the value is shown at once (R33.13).
                                if let (Row::Option(o), Doc::Family(k)) = (&row, &se.doc) {
                                    if !families::shown_options(prj, k, &se.shown).contains(o) {
                                        se.shown = families::toggle(prj, k, &se.shown, o);
                                    }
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
                            let (mut ghost, mut own) = match (u, &row) {
                                (Some(u), Row::Base) => (Vec::new(), u.prims.clone()),
                                (Some(u), _) => match layer_of(u, &row, variant) {
                                    Some(i) => (lay::around(&u.prims, &u.layers, Some(i), variant, options), lay::own(&u.prims, &u.layers, i)),
                                    None => (Vec::new(), lay::prims(&u.prims, &u.layers, variant, options).into_owned()),
                                },
                                (None, _) => (Vec::new(), Vec::new()),
                            };
                            // The number shown in the texts (R33.14), not `{count}`.
                            lay::fill_count(&mut ghost, variant);
                            lay::fill_count(&mut own, variant);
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
                // The pictures of what a folder gives by default (R34.2): its default value
                // over the values shown, not to be chosen (the values in it are).
                let still = |ui: &mut egui::Ui, se: &SymbolEditor, variant: &str, options: &[String], edited: &Option<UserSymbol>| {
                    ui.horizontal(|ui| {
                        align_pictures(ui);
                        if family {
                            let mesh = family_mesh(prj, &se.doc, variant, options);
                            let part = vs.iter().find(|v| v.key == variant).map(|v| v.part.clone()).unwrap_or_default();
                            model_cell(ui, prj, &part, mesh.as_ref(), false).on_hover_text(tr("The default of the parameter as a device shows it"));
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
                            let Some(u) = u else { continue };
                            let mut all = lay::prims(&u.prims, &u.layers, variant, options).into_owned();
                            lay::fill_count(&mut all, variant);
                            let mut pins: Vec<(P, String)> = u.pins.iter().map(|x| (x.pos, x.label.clone())).collect();
                            pins.extend(lay::pins(&u.layers, variant, options).iter().map(|x| (x.pos, x.label.clone())));
                            thumb(ui, (&[], &all), &pins, false, view.title()).on_hover_text(tr("The default of the parameter as a device shows it"));
                        }
                    });
                };
                side_keep(&mut tree, SidePane::Preview, preview_on && se.preview_dock == PreviewDock::Right);
                let mut draw = |ui: &mut egui::Ui, pane: SidePane, se: &mut SymbolEditor| match pane {
                SidePane::Structure | SidePane::Settings => {}
                SidePane::Preview => {
                    let d = shown_drawings(se.view, &edited, (&plan, &schematic));
                    // A low pane scrolls to the pictures below the 3D view.
                    egui::ScrollArea::vertical().id_salt("symed_preview_scroll").show(ui, |ui| preview_pane(ui, prj, se, (&look, &active_now), counted_range, d));
                }
                SidePane::Parameters => {
                // What is added or deleted (R33.11): a parameter of a kind, or of a symbol
                // without a family a variant or an option as before.
                ui.horizontal_wrapped(|ui| {
                    if family {
                        ui.menu_button(tr("New parameter"), |ui| {
                            for kind in NewParameter::ALL {
                                if ui.button(tr(kind.title())).on_hover_text(tr(kind.hint())).clicked() {
                                    edits.push(Edit::AddParameter(kind));
                                    ui.close();
                                }
                            }
                        }).response.on_hover_text(tr("A number, a choice of exactly one or at most one value, or a yes/no"));
                    } else {
                        if icons::text_button(ui, Icon::Plus, tr("New variant")).clicked() {
                            edits.push(Edit::AddVariant);
                        }
                        if icons::text_button(ui, Icon::Plus, tr("New option")).clicked() {
                            edits.push(Edit::AddOption);
                        }
                    }
                    // The parameter of the value chosen goes with all its values (R34.4); a
                    // value alone is deleted in its settings or its menu (right click).
                    let target = match &se.row {
                        Row::Option(k) => os.iter().find(|o| &o.key == k && !o.inherited).map(|o| if o.group.is_empty() { Edit::Remove(se.row.clone()) } else { Edit::RemoveGroup(o.group.clone()) }),
                        Row::Variant(k) if vs.iter().any(|v| &v.key == k && !v.inherited) && counted.is_none() => Some(Edit::Remove(se.row.clone())),
                        _ => None,
                    };
                    if ui.add_enabled(target.is_some(), egui::Button::new(if family { tr("Delete parameter") } else { tr("Delete value") })).on_hover_text(tr("Deletes the parameter of the value chosen in the list with all its values and layers; a single value: in its settings or by a right click on it")).clicked() {
                        edits.extend(target);
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().id_salt("symed_parameters").auto_shrink([false, false]).show(ui, |ui| {
                    // The pictures of all cards start at the same place (R36.1).
                    let left = ui.max_rect().left() + INDENT as f32 + 8.0;
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique(PICTURES_LEFT), left));
                    let family_key = match &se.doc {
                        Doc::Family(k) => Some(k.clone()),
                        _ => None,
                    };
                    // What the drawing shows of the options: of a family with the default of
                    // each choice always chosen (R33.4, R33.11).
                    let active: Vec<String> = match &family_key {
                        Some(k) => families::shown_options(prj, k, &se.shown),
                        None => se.shown.clone(),
                    };
                    let toggled = |shown: &[String], key: &str| -> Vec<String> {
                        match &family_key {
                            Some(k) => families::toggle(prj, k, shown, key),
                            None if shown.iter().any(|x| x == key) => shown.iter().filter(|x| *x != key).cloned().collect(),
                            None => shown.iter().cloned().chain(std::iter::once(key.to_string())).collect(),
                        }
                    };
                    // The options as layers, the top one first: a folder per choice (its
                    // values dragged only inside it, R31.4), a yes/no on its own.
                    let mut order: Vec<usize> = Vec::new();
                    for n in (0..os.len()).rev() {
                        if order.contains(&n) {
                            continue;
                        }
                        let g = &os[n].group;
                        order.extend((0..=n).rev().filter(|m| *m == n || (!g.is_empty() && &os[*m].group == g)));
                    }
                    let mut folder = String::new();
                    let mut open = true;
                    for n in order {
                        let o = &os[n];
                        if o.group != folder {
                            folder.clone_from(&o.group);
                            open = true;
                            if !folder.is_empty() {
                                ui.add_space(4.0);
                                let id = ui.make_persistent_id(("symed_folder", &folder));
                                // Closed to start with (R34.2): the header shows the default.
                                open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                                let kind = family_key.as_deref().map_or(families::ChoiceKind::Together, |k| families::choice_kind(prj, k, &folder));
                                let default = family_key.as_deref().map(|k| families::default_of(prj, k, &folder)).unwrap_or_default();
                                let default_name = os.iter().find(|x| x.key == default).map_or_else(|| tr("none").to_string(), |x| x.name.clone());
                                let own = !o.inherited;
                                // The head of the parameter in the grey of the values (R35.1).
                                let width = (ui.available_width() - 14.0).max(160.0);
                                // The parameter as a whole: dragged onto another or moved by
                                // its arrows (R36.1).
                                let (_, dropped) = ui.dnd_drop_zone::<OptionDrag, ()>(egui::Frame::NONE, |ui| {
                                head_card(ui, width, |ui| {
                                    ui.horizontal(|ui| {
                                        if ui.add(egui::Button::new(if open { "⏷" } else { "▶" }).small().frame(false)).on_hover_text(tr("Show or hide the values of the parameter")).clicked() {
                                            ui.data_mut(|d| d.insert_temp(id, !open));
                                        }
                                        if own {
                                            ui.dnd_drag_source(ui.scope_id().with(("symed_drag_parameter", &folder)), OptionDrag { key: o.key.clone(), parameter: true }, |ui| {
                                                let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                                icons::paint(ui.painter(), r, Icon::Move, ui.visuals().weak_text_color());
                                            })
                                            .response
                                            .on_hover_text(tr("Drag to change the order of the parameters: the parameter goes with all its values"));
                                        }
                                        let title = families::translated(&folder);
                                        let renaming = se.renaming.as_ref().is_some_and(|(r, _, _)| *r == Row::Option(format!("group:{folder}")));
                                        if renaming || own {
                                            if name_field(ui, se, &Row::Option(format!("group:{folder}")), &title, own, &mut edits) {
                                                se.row = Row::Option(o.key.clone());
                                            }
                                        } else {
                                            ui.strong(&title);
                                        }
                                        // The kind and the default in grey beside the name (R33.11).
                                        let what = match kind {
                                            families::ChoiceKind::Exactly => tr_fmt!("exactly one · default: {}", default_name),
                                            families::ChoiceKind::AtMost => tr_fmt!("at most one · default: {}", default_name),
                                            families::ChoiceKind::Together => tr("each yes or no").to_string(),
                                        };
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            parameter_arrows(ui, &os, n, &o.key, &mut edits);
                                            ui.add(egui::Label::new(RichText::new(what).weak()).truncate());
                                        });
                                    });
                                    // The pictures of the default (R34.2), set in like the values.
                                    if kind != families::ChoiceKind::Together {
                                        let others: Vec<String> = os.iter().filter(|x| x.group == folder).map(|x| x.key.clone()).collect();
                                        let mut with: Vec<String> = se.shown.iter().filter(|x| !others.contains(x)).cloned().collect();
                                        if !default.is_empty() {
                                            with.push(default.clone());
                                        }
                                        let with = match &family_key {
                                            Some(k) => families::shown_options(prj, k, &with),
                                            None => with,
                                        };
                                        egui::Frame::NONE.inner_margin(egui::Margin { left: INDENT, ..Default::default() }).show(ui, |ui| still(ui, se, &look, &with, &edited));
                                    }
                                    if open && own {
                                        if let Some(f) = family_key.as_deref().and_then(|k| families::get(prj, k)) {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.add_space(INDENT as f32);
                                                let mut now = kind;
                                                egui::ComboBox::from_id_salt(("symed_group_kind", &folder)).width(96.0).truncate().selected_text(match kind {
                                                    families::ChoiceKind::Exactly => tr("Exactly one"),
                                                    families::ChoiceKind::AtMost => tr("At most one"),
                                                    families::ChoiceKind::Together => tr("Each yes or no"),
                                                }).show_ui(ui, |ui| {
                                                    // A choice is not turned into separate yes/no values here (R35.3).
                                                    for k in kinds_offered(kind) {
                                                        let (name, tip) = match k {
                                                            families::ChoiceKind::Exactly => (tr("Exactly one"), tr("Always one of the values, the default when none is chosen; it cannot be taken away")),
                                                            families::ChoiceKind::AtMost => (tr("At most one"), tr("None or one of the values")),
                                                            families::ChoiceKind::Together => (tr("Each yes or no"), tr("The values do not exclude each other: the folder only groups them")),
                                                        };
                                                        ui.selectable_value(&mut now, k, name).on_hover_text(tip);
                                                    }
                                                });
                                                let mut d = default.clone();
                                                if kind != families::ChoiceKind::Together {
                                                    // Only what makes sense (R34.3): the values build on each
                                                    // other from the bottom up, so the default is the bottom
                                                    // one (or none, at most one).
                                                    let why = tr("The values build on each other from the bottom up: the bottom value is the base, so it is the default (at most one: or none). Another default: drag that value to the bottom.");
                                                    ui.label(RichText::new(tr("Default")).weak()).on_hover_text(why);
                                                    let choices = family_key.as_deref().map(|k| families::default_choices(prj, k, &folder)).unwrap_or_default();
                                                    egui::ComboBox::from_id_salt(("symed_group_default", &folder)).width(80.0).truncate().selected_text(default_name.clone()).show_ui(ui, |ui| {
                                                        for c in &choices {
                                                            let name = if c.is_empty() { tr("none").to_string() } else { os.iter().find(|x| &x.key == c).map_or_else(|| c.clone(), |x| x.name.clone()) };
                                                            ui.selectable_value(&mut d, c.clone(), name);
                                                        }
                                                    }).response.on_hover_text(why);
                                                }
                                                if icons::button(ui, Icon::Plus, tr("A value more")).clicked() {
                                                    edits.push(Edit::AddValue(folder.clone()));
                                                }
                                                if icons::button(ui, Icon::Delete, tr("Delete the parameter with all its values")).clicked() {
                                                    edits.push(Edit::RemoveGroup(folder.clone()));
                                                }
                                                if now != kind || d != default {
                                                    let mut f = families::editable(f);
                                                    f.required.retain(|g| families::translated(g) != families::translated(&folder));
                                                    f.together.retain(|g| families::translated(g) != families::translated(&folder));
                                                    match now {
                                                        families::ChoiceKind::Exactly => f.required.push(folder.clone()),
                                                        families::ChoiceKind::Together => f.together.push(folder.clone()),
                                                        families::ChoiceKind::AtMost => {}
                                                    }
                                                    let d = if now == families::ChoiceKind::Exactly && d.is_empty() { os.iter().find(|x| x.group == folder).map(|x| x.key.clone()).unwrap_or_default() } else { d };
                                                    f.defaults.remove(&folder);
                                                    if !d.is_empty() && now != families::ChoiceKind::Together {
                                                        f.defaults.insert(folder.clone(), d);
                                                    }
                                                    edits.push(Edit::Family(Box::new(f)));
                                                }
                                            });
                                        }
                                    }
                                });
                                });
                                if let Some(d) = dropped.filter(|d| d.parameter && os.iter().find(|x| x.key == d.key).is_none_or(|x| families::translated(&x.group) != families::translated(&folder))) {
                                    edits.push(Edit::MoveParameterTo(d.key.clone(), o.key.clone()));
                                }
                            }
                        }
                        if !open {
                            continue;
                        }
                        let row = Row::Option(o.key.clone());
                        // Values set in clearly under their parameter (R34.3).
                        let indent: i8 = if o.group.is_empty() { 0 } else { INDENT };
                        let kind = match (&family_key, o.group.is_empty()) {
                            (Some(k), false) => families::choice_kind(prj, k, &o.group),
                            _ => families::ChoiceKind::Together,
                        };
                        let on = active.contains(&o.key);
                        let (_, dropped) = ui.dnd_drop_zone::<OptionDrag, ()>(egui::Frame::NONE.inner_margin(egui::Margin { left: indent, ..Default::default() }), |ui| {
                            let width = (ui.available_width() - 14.0).max(160.0);
                            let (card_resp, ()) = card_with(ui, se.row == row, width, |ui| {
                                ui.horizontal(|ui| {
                                    if !o.inherited {
                                        // A yes/no is a parameter of its own: it is moved among the parameters (R36.1).
                                        let alone = o.group.is_empty() && family_key.is_some();
                                        ui.dnd_drag_source(ui.scope_id().with(("symed_drag_option", &o.key)), OptionDrag { key: o.key.clone(), parameter: alone }, |ui| {
                                            let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                            icons::paint(ui.painter(), r, Icon::Move, ui.visuals().weak_text_color());
                                        })
                                        .response
                                        .on_hover_text(if alone { tr("Drag to change the order of the parameters: the parameter goes with all its values") } else { tr("Drag to change the order (inside its parameter): values above win where they change the same") });
                                    }
                                    // A value of a choice is a radio button (R33.4), a yes/no a check box.
                                    let clicked = if kind == families::ChoiceKind::Together {
                                        let mut now = on;
                                        ui.checkbox(&mut now, "").on_hover_text(tr("Show the value in the drawing")).changed()
                                    } else {
                                        ui.radio(on, "").on_hover_text(tr("Show this value in the drawing: the other values of the parameter go")).clicked()
                                    };
                                    if clicked {
                                        se.shown = toggled(&se.shown, &o.key);
                                    }
                                    if name_field(ui, se, &row, &o.name, !o.inherited, &mut edits) {
                                        se.row = row.clone();
                                        se.hit = None;
                                    }
                                    if family_key.as_deref().is_some_and(|k| kind != families::ChoiceKind::Together && families::default_of(prj, k, &o.group) == o.key) {
                                        ui.weak(tr("default"));
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if icons::button(ui, Icon::Settings, tr("Settings of the value: name, kind, mark, accessory, the variants it fits")).clicked() {
                                            se.row = row.clone();
                                            se.props = true;
                                            se.hit = None;
                                        }
                                        if o.group.is_empty() && family_key.is_some() {
                                            parameter_arrows(ui, &os, n, &o.key, &mut edits);
                                        } else {
                                            if ui.add_enabled(can_move(&os, n, false), egui::Button::new("⏷").small()).on_hover_text(tr("Move down: values above it win where they change the same")).clicked() {
                                                edits.push(Edit::MoveOption(o.key.clone(), false));
                                            }
                                            if ui.add_enabled(can_move(&os, n, true), egui::Button::new("⏶").small()).on_hover_text(tr("Move up: it wins over the values below where they change the same")).clicked() {
                                                edits.push(Edit::MoveOption(o.key.clone(), true));
                                            }
                                        }
                                    });
                                });
                                let over = if offered(&os, &o.key, &look) { look.clone() } else { vs.iter().find(|v| offered(&os, &o.key, &v.key)).map_or_else(|| look.clone(), |v| v.key.clone()) };
                                let part = option_part(prj, &se.doc, o, &over);
                                // Its pictures with the values shown now and this one (R33.14).
                                let with = if on { active.clone() } else { toggled(&se.shown, &o.key) };
                                let with = match &family_key {
                                    Some(k) => families::shown_options(prj, k, &with),
                                    None => with,
                                };
                                pictures(ui, se, row.clone(), &part, &over, &with, &edited);
                            });
                            // A value alone is deleted by its menu (R34.4).
                            card_resp.context_menu(|ui| {
                                if ui.add_enabled(!o.inherited, egui::Button::new(tr("Delete value"))).on_hover_text(tr("Deletes this value with its layers; the other values of the parameter stay")).clicked() {
                                    edits.push(Edit::Remove(row.clone()));
                                    ui.close();
                                }
                                if ui.button(tr("Settings")).clicked() {
                                    se.row = row.clone();
                                    se.props = true;
                                    ui.close();
                                }
                            });
                            if card_resp.clicked() && se.row != row {
                                se.row = row.clone();
                                se.hit = None;
                            }
                        });
                        // Only inside its folder: a value of another parameter stays where it is.
                        let same_folder = |k: &str| os.iter().find(|x| x.key == k).is_some_and(|x| x.group == o.group);
                        let named = |k: &str| os.iter().find(|x| x.key == k).is_some_and(|x| !x.group.is_empty() && families::translated(&x.group) == families::translated(&o.group));
                        match dropped.filter(|d| d.key != o.key) {
                            Some(d) if d.parameter && !named(&d.key) => edits.push(Edit::MoveParameterTo(d.key.clone(), o.key.clone())),
                            Some(d) if !d.parameter && same_folder(&d.key) => edits.push(Edit::MoveOptionTo(d.key.clone(), n)),
                            _ => {}
                        }
                    }
                    ui.add_space(4.0);
                    // The number (R33.2): its range, default and the offset of each further
                    // piece; its layers (count>1) inside.
                    if let (Some(k), Some((name, (min, max, first)))) = (&family_key, counted.clone()) {
                        let id = ui.make_persistent_id("symed_count_folder");
                        let open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                        let width = (ui.available_width() - 14.0).max(160.0);
                        head_card(ui, width, |ui| {
                            ui.horizontal(|ui| {
                                if ui.add(egui::Button::new(if open { "⏷" } else { "▶" }).small().frame(false)).on_hover_text(tr("Show or hide the settings of the number")).clicked() {
                                    ui.data_mut(|d| d.insert_temp(id, !open));
                                }
                                ui.strong(&name);
                                ui.add(egui::Label::new(RichText::new(tr_fmt!("number {}–{} · default: {}", min, max, first)).weak()).truncate());
                            });
                            // The default number as a device shows it (R34.2).
                            egui::Frame::NONE.inner_margin(egui::Margin { left: INDENT, ..Default::default() }).show(ui, |ui| still(ui, se, &first.to_string(), &active, &edited));
                            if open {
                                if let Some(f) = families::get(prj, k) {
                                    let own_count = f.count.is_some();
                                    egui::Frame::NONE.inner_margin(egui::Margin { left: INDENT, ..Default::default() }).show(ui, |ui| {
                                        let mut c = families::editable(f).count.unwrap_or_else(|| families::lineage(prj, k).into_iter().find_map(|x| x.count.clone()).unwrap_or_default());
                                        let before = c.clone();
                                        egui::Grid::new("symed_count_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                                            ui.label(tr("Name"));
                                            ui.add(egui::TextEdit::singleline(&mut c.name).desired_width(180.0));
                                            ui.end_row();
                                            let (mut lo, mut hi, mut def) = (min, max, first);
                                            ui.label(tr("Smallest"));
                                            openecraft_ui::stepper::number(ui, &mut lo, (1, hi));
                                            ui.end_row();
                                            ui.label(tr("Largest"));
                                            openecraft_ui::stepper::number(ui, &mut hi, (lo, lo + 63));
                                            ui.end_row();
                                            ui.label(tr("Default")).on_hover_text(tr("The number of a new device"));
                                            openecraft_ui::stepper::number(ui, &mut def, (lo, hi));
                                            ui.end_row();
                                            // Only what was changed is written: a family with the range
                                            // left open (0) stays so when looked at.
                                            if (lo, hi, def) != (min, max, first) {
                                                (c.min, c.max, c.default) = (lo, hi, def.clamp(lo, hi));
                                            }
                                        });
                                        // The offset of each further piece in each drawing (R34.6: the
                                        // installation plan and the schematic each their own), that of
                                        // their layers repeated per piece; which layers, chosen here.
                                        for (view, which) in [(View::Plan, drawings::Drawing::Plan), (View::Schematic, drawings::Drawing::Schematic)] {
                                            let u = if se.view == view { edited.as_ref() } else if view == View::Plan { plan.as_ref().map(|(u, _)| u) } else { schematic.as_ref().map(|(u, _)| u) };
                                            ui.add_space(4.0);
                                            ui.label(tr_fmt!("Offset {} (mm)", tr(view.title()))).on_hover_text(tr("How far each further piece is moved in this drawing: all elements of the layers repeated per piece (chosen with the menu beside it)"));
                                            ui.vertical(|ui| {
                                                let repeated: Vec<(String, String)> = u.map(|u| u.layers.iter().filter(|l| l.repeat.is_some()).map(|l| (l.key.clone(), layer_title(prj, &se.doc, l))).collect()).unwrap_or_default();
                                                ui.horizontal(|ui| {
                                                    if let Some(p) = u.and_then(|u| u.layers.iter().find_map(|l| l.repeat)) {
                                                        let mut v = [p.x, p.y];
                                                        let mut changed = false;
                                                        for x in &mut v {
                                                            changed |= ui.add(egui::DragValue::new(x).speed(0.25).max_decimals(1)).changed();
                                                        }
                                                        if changed {
                                                            edits.push(Edit::CountStep2d(which, v));
                                                        }
                                                    }
                                                    // Which layers are repeated: each ticked or not.
                                                    ui.menu_button(tr("Layers per piece"), |ui| {
                                                        ui.weak(tr("The elements of a layer ticked are drawn once per piece, each moved by the offset"));
                                                        for l in u.map(|u| u.layers.as_slice()).unwrap_or_default() {
                                                            let mut on = l.repeat.is_some();
                                                            if ui.checkbox(&mut on, layer_title(prj, &se.doc, l)).changed() {
                                                                edits.push(Edit::RepeatLayer(which, l.key.clone(), on));
                                                            }
                                                        }
                                                        if u.is_none_or(|u| u.layers.is_empty()) {
                                                            ui.weak(tr("The drawing has no layers yet: add a parameter or give an element the condition Number > 1"));
                                                        }
                                                    });
                                                });
                                                if repeated.is_empty() {
                                                    ui.add(egui::Label::new(RichText::new(tr("Nothing repeated: the symbol shows the number as text. To draw something once per piece, tick its layer under Layers per piece.")).weak().small()).wrap());
                                                } else {
                                                    ui.add(egui::Label::new(RichText::new(tr_fmt!("Repeated per piece: {}", repeated.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>().join(", "))).weak().small()).wrap());
                                                }
                                            });
                                        }
                                        ui.add_space(4.0);
                                        ui.label(tr("Offset 3D (mm)")).on_hover_text(tr("How far each further piece is moved in the 3D model: the bodies repeated per piece or growing with the number"));
                                        let bodies = families::bodies_of(prj, k);
                                        match bodies.iter().find(|b| b.stepped()) {
                                            Some(b) => {
                                                // Side by side (R35.11): the step is the width of one piece, the fields
                                                // only show it.
                                                let lined = side_by_side(bodies);
                                                let none = openecraft_parts::bodies::Values::new();
                                                let mut v = if lined { b.step_in(&none, openecraft_parts::bodies::piece_size(bodies, &none)) } else { b.step };
                                                ui.horizontal(|ui| {
                                                    let mut changed = false;
                                                    ui.add_enabled_ui(!lined, |ui| {
                                                        for x in &mut v {
                                                            changed |= ui.add(egui::DragValue::new(x).speed(0.25).max_decimals(1)).changed();
                                                        }
                                                    });
                                                    if changed && !lined {
                                                        edits.push(Edit::CountStep3d(v));
                                                    }
                                                });
                                                let mut on = lined;
                                                if ui.checkbox(&mut on, tr("Pieces side by side")).on_hover_text(tr("Puts the pieces next to each other without a gap: each further piece moved by the width of one piece of the device, instead of a step of its own")).changed() {
                                                    edits.push(Edit::SideBySide(on));
                                                }
                                            }
                                            None => {
                                                ui.add(egui::Label::new(RichText::new(tr("No body is repeated per piece yet (ribbon 3D › Once per number)")).weak()).wrap());
                                            }
                                        }
                                        if c != before {
                                            let mut f = families::editable(f);
                                            f.count = Some(c);
                                            edits.push(Edit::Family(Box::new(f)));
                                        }
                                        if !own_count {
                                            ui.weak(tr("Taken over from the base family: a change makes it the family's own."));
                                        }
                                    });
                                }
                            }
                        });
                    } else if !vs.is_empty() {
                        // The variants of a family without a number: a choice of exactly one,
                        // the first one the default; the one shown is chosen by its button.
                        let width = (ui.available_width() - 14.0).max(160.0);
                        head_card(ui, width, |ui| {
                            ui.horizontal(|ui| {
                                ui.strong(tr("Variant"));
                                let first = vs.first().map(|v| v.name.clone()).unwrap_or_default();
                                ui.add(egui::Label::new(RichText::new(tr_fmt!("exactly one · default: {}", first)).weak()).truncate());
                                if icons::button(ui, Icon::Plus, tr("A variant more")).clicked() {
                                    edits.push(Edit::AddVariant);
                                }
                            });
                        });
                        for (i, v) in vs.iter().enumerate().rev() {
                            let row = Row::Variant(v.key.clone());
                            let (_, dropped) = ui.dnd_drop_zone::<String, ()>(egui::Frame::NONE.inner_margin(egui::Margin { left: INDENT, ..Default::default() }), |ui| {
                                let width = (ui.available_width() - 14.0).max(160.0);
                                let (chosen, ()) = card(ui, se.row == row, width, |ui| {
                                    ui.horizontal(|ui| {
                                        if !v.inherited {
                                            ui.dnd_drag_source(ui.scope_id().with(("symed_drag", &v.key)), v.key.clone(), |ui| {
                                                let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                                icons::paint(ui.painter(), r, Icon::Move, ui.visuals().weak_text_color());
                                            })
                                            .response
                                            .on_hover_text(tr("Drag to change the order"));
                                        }
                                        if ui.radio(look == v.key, "").on_hover_text(tr("Show this variant in the drawing")).clicked() {
                                            se.look = v.key.clone();
                                        }
                                        if name_field(ui, se, &row, &v.name, !v.inherited, &mut edits) {
                                            se.row = row.clone();
                                            se.look = v.key.clone();
                                            se.hit = None;
                                        }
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
                                        });
                                    });
                                    let fitting: Vec<String> = active.iter().filter(|o| offered(&os, o, &v.key)).cloned().collect();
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
                    }
                    ui.add_space(8.0);
                    // The common graphics: what every value is drawn over, a base of its own
                    // below all parameters (R34.5), not in the folder of the number.
                    ui.add(egui::Label::new(RichText::new(tr("Base of all parameters")).small().weak())).on_hover_text(tr("The common graphics are drawn for every value and every number; what is drawn once per piece is marked in the list at the left (per piece)"));
                    ui.separator();
                    let width = (ui.available_width() - 14.0).max(160.0);
                    let (chosen, ()) = card(ui, se.row == Row::Base, width, |ui| {
                        ui.horizontal(|ui| {
                            let text = if se.row == Row::Base { RichText::new(tr("Common graphics")).strong() } else { RichText::new(tr("Common graphics")) };
                            ui.label(text).on_hover_text(tr("What every device of the family shows; the values of the parameters are drawn over it"));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icons::button(ui, Icon::Settings, tr("Settings of the family and of the symbol")).clicked() {
                                    se.row = Row::Base;
                                    se.props = true;
                                    se.hit = None;
                                }
                            });
                        });
                        let base_look = if counted.is_some() { look.clone() } else { String::new() };
                        pictures(ui, se, Row::Base, "", &base_look, &active, &edited);
                    });
                    if chosen && se.row != Row::Base {
                        se.row = Row::Base;
                        se.hit = None;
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
                    Some(r) if preview_request(se, &r) => {}
                    Some(SideRequest::Float(pane)) => {
                        if let Some(id) = tree.tiles.find_pane(&pane) {
                            tree.remove_recursively(id);
                            floating.push(pane);
                        }
                    }
                    Some(SideRequest::Split(pane, dir)) => side_split(&mut tree, pane, dir),
                    _ => {}
                }
                // Every pane somewhere: one closed by emptying its tabs comes back.
                for pane in [SidePane::Parameters] {
                    if tree.tiles.find_pane(&pane).is_none() && !floating.contains(&pane) {
                        side_add(&mut tree, pane);
                    }
                }
                se.side_tree = tree;
                se.side_float = floating;
            });
        });
        // The preview as a window of its own (R35.9, R36.3): the device as it is shown, in
        // the colours of the previews and with its number, turned on its own or with the
        // 3D view; docked at the left or right by its buttons.
        if preview_on && se.preview_dock == PreviewDock::Float {
            let mut open = true;
            let mut dock = None;
            egui::Window::new(tr("Preview")).id(egui::Id::unique("symed_preview_window")).open(&mut open).collapsible(true).resizable(true).default_width(300.0).min_width(180.0).order(egui::Order::Foreground).default_pos(ctx.content_rect().right_top() + vec2(-340.0, 160.0)).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (to, name) in [(PreviewDock::Left, tr("Dock left")), (PreviewDock::Right, tr("Dock right"))] {
                        if icons::text_button(ui, Icon::Panes, name).clicked() {
                            dock = Some(to);
                        }
                    }
                });
                ui.separator();
                let d = shown_drawings(se.view, &edited, (&plan, &schematic));
                preview_pane(ui, prj, se, (&look, &active_now), counted_range, d);
            });
            if let Some(to) = dock {
                se.preview_dock = to;
            }
            if !open {
                se.preview_window = false;
            }
        }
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

/// Where the pictures of the cards of the parameters start (R36.1), kept for the frame.
const PICTURES_LEFT: &str = "symed_pictures_left";

/// Puts the next pictures of a card where those of all cards start (R36.1).
fn align_pictures(ui: &mut egui::Ui) {
    if let Some(x) = ui.data(|d| d.get_temp::<f32>(egui::Id::unique(PICTURES_LEFT))) {
        let gap = x - ui.cursor().min.x;
        if gap > 0.0 {
            ui.add_space(gap);
        }
    }
}

/// The arrows of the parameter of value `n` (`key`) of `os`: up and down among the
/// parameters with all its values (R36.1), in a layout from right to left.
fn parameter_arrows(ui: &mut egui::Ui, os: &[Member], n: usize, key: &str, edits: &mut Vec<Edit>) {
    if ui.add_enabled(can_move_parameter(os, n, false), egui::Button::new("⏷").small()).on_hover_text(tr("Move the parameter down with all its values")).clicked() {
        edits.push(Edit::MoveParameter(key.to_string(), false));
    }
    if ui.add_enabled(can_move_parameter(os, n, true), egui::Button::new("⏶").small()).on_hover_text(tr("Move the parameter up with all its values: it wins over those below where they change the same")).clicked() {
        edits.push(Edit::MoveParameter(key.to_string(), true));
    }
}

/// A drawing as `family::drawing` gives it, with whether the project has it already.
type StoredDrawing = Option<(UserSymbol, bool)>;

/// The installation plan symbol and the schematic symbol as they are shown: the one edited
/// in view `view` as it is edited (`edited`), the other one as stored.
fn shown_drawings<'a>(view: View, edited: &'a Option<UserSymbol>, (plan, schematic): (&'a StoredDrawing, &'a StoredDrawing)) -> [Option<&'a UserSymbol>; 2] {
    [View::Plan, View::Schematic].map(|v| match v {
        _ if v == view => edited.as_ref(),
        View::Plan => plan.as_ref().map(|(u, _)| u),
        _ => schematic.as_ref().map(|(u, _)| u),
    })
}

/// What the view of the editor says beside its name (R36.5: the previews are switched in
/// the ribbon only): the colours of the result, or that it shows only what is edited.
fn view_state(ui: &mut egui::Ui, se: &SymbolEditor) {
    ui.separator();
    if se.result {
        preview_legend(ui, se.preview);
    } else {
        ui.weak(tr("Only what is edited: the result is shown by the preview (ribbon Start › View)"));
    }
}

/// Does what a tab menu asked of the preview (R36.3): float it, dock it at a side, close
/// it; and shows the help. Gives whether it was such a request.
fn preview_request(se: &mut SymbolEditor, r: &SideRequest) -> bool {
    match r {
        SideRequest::Float(SidePane::Preview) => se.preview_dock = PreviewDock::Float,
        SideRequest::Dock(to) => se.preview_dock = *to,
        SideRequest::Close(SidePane::Preview) => se.preview_window = false,
        SideRequest::Help => se.help = true,
        _ => return false,
    }
    true
}

/// The preview (R35.9, R36.3–R36.8): the device as it is with the values shown – its 3D
/// model and both drawings, the result of what the editor edits – with the icons of the
/// previews and the number of pieces shown (`counted`: its range); fitted to the width it
/// is given, floating or docked.
fn preview_pane(ui: &mut egui::Ui, prj: &openecraft_core::model::Project, se: &mut SymbolEditor, (look, active): (&str, &[String]), counted: Option<(u32, u32)>, drawings: [Option<&UserSymbol>; 2]) {
    ui.horizontal_wrapped(|ui| {
        preview_icons(ui, &mut se.preview);
        if let Some(range) = counted {
            ui.separator();
            pieces_shown(ui, se, range, look);
        }
        // Docked, the pane floats or goes to the other side from here too, beside its menu.
        if se.preview_dock != PreviewDock::Float {
            ui.separator();
            if icons::button(ui, Icon::Float, tr("Float")).clicked() {
                se.preview_dock = PreviewDock::Float;
            }
            let (to, name) = if se.preview_dock == PreviewDock::Left { (PreviewDock::Right, tr("Dock right")) } else { (PreviewDock::Left, tr("Dock left")) };
            if icons::button(ui, Icon::Panes, name).clicked() {
                se.preview_dock = to;
            }
        }
    });
    let width = ui.available_width().max(120.0);
    let p = Preview { raw: false, ..se.preview };
    let family = matches!(se.doc, Doc::Family(_));
    let views: Vec<(View, &UserSymbol)> = [View::Plan, View::Schematic].into_iter().zip(drawings).filter(|(v, _)| family || *v == View::Schematic).filter_map(|(v, u)| u.map(|u| (v, u))).collect();
    let each = ((width - 8.0 * (views.len().max(1) - 1) as f32) / views.len().max(1) as f32).max(50.0);
    // The 3D view takes what the pictures and the legend below leave of a docked pane.
    let below = each * 0.75 + 3.0 * ui.spacing().interact_size.y + 16.0;
    if let Doc::Family(k) = &se.doc {
        if let Some(mesh) = bodies::model(prj, k, (look, active), (&se.row, None, p, false)) {
            ui.checkbox(&mut se.preview_linked, tr("Turn with the view")).on_hover_text(tr("Turned and zoomed together with the 3D view; else on its own (drag: turn, wheel: zoom)"));
            let turn = if se.preview_linked { egui::Id::unique(TURN) } else { egui::Id::unique("symed_preview_turn") };
            let size = vec2(width, preview_height(width, ui.available_height() - below));
            let overlay = openecraft_canvas::panel_ui::mesh_view::Overlay { turn: Some(turn), compact: true, ..Default::default() };
            if !openecraft_canvas::panel_ui::mesh_view::mesh_view_editing(ui, &mesh, size, &overlay).drawn {
                openecraft_ui::part_editor::mesh_preview(ui, &mesh, size);
            }
        }
    }
    ui.horizontal(|ui| {
        for (view, u) in views {
            let parts = result_prims(u, &se.row, (look, active), p.filled);
            let mut pins: Vec<(P, String)> = u.pins.iter().map(|x| (x.pos, x.label.clone())).collect();
            pins.extend(lay::pins(&u.layers, look, active).iter().map(|x| (x.pos, x.label.clone())));
            result_picture(ui, &parts, &pins, p, vec2(each, each * 0.75)).on_hover_text(tr(view.title()));
        }
    });
    ui.horizontal_wrapped(|ui| preview_legend(ui, p));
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
