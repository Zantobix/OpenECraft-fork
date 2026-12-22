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
/// The step the 3D view takes now (B14.1), kept for the menu of the grid.
const STEP_3D: &str = "symed_3d_step";
/// How the screen lies in the 3D view (to the right, up), for the arrow keys (B13.1).
const SCREEN_3D: &str = "symed_3d_screen";

/// A 2D picture of the preview: the drawing, its elements by where they come from, its
/// connection points.
type Picture = (View, [Vec<Prim>; 5], Vec<(P, String)>);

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
            se.drawn.first = None;
        }
        let family = matches!(se.doc, Doc::Family(_));
        if !family {
            se.view = View::Schematic;
        }
        // Concept v2 0.1: opened, the level rises as far as the family needs, never falls
        // by itself.
        let doc_key = format!("{:?}", se.doc);
        if se.level_for != doc_key {
            // The level kept with the family (review R48, M23), else the one before.
            let kept = match &se.doc {
                Doc::Family(k) => families::get(prj, k).and_then(|f| Level::from_key(&f.level)),
                _ => None,
            };
            let level = kept.unwrap_or(se.level).max(needed_level(prj, &se.doc));
            // Review R50.2: opened in Expert, its layers are rules there (as switched up).
            if level == Level::Expert && family {
                se.level = Level::Advanced;
                edits.push(Edit::Level(Level::Expert));
            } else {
                se.level = level;
            }
            se.level_for = doc_key;
        }
        // Basic edits the base form only.
        if se.level == Level::Basic && matches!(se.row, Row::Option(_) | Row::Variant(_)) {
            se.row = Row::Base;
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
                // The level in the top right corner (concept v2 0.1, review R43.2).
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    family::help_button(ui, se, family::HelpTopic::Levels);
                    for l in Level::ALL.iter().rev() {
                        if ui.add(egui::Button::selectable(se.level == *l, tr(l.title()))).on_hover_text(tr(l.tip())).clicked() && se.level != *l {
                            // Review R50.2: the levels are supersets – up always, without a
                            // question (the layers become rules), down to view what the level
                            // below cannot edit.
                            if let (Level::Expert, Doc::Family(k)) = (se.level, &se.doc) {
                                // Review R51.16: down from Expert the dialog of Mock R48-8;
                                // R53.2 (B3.7): only when something is restricted there.
                                se.expert.switch_list = family::expert::without_layer(prj, k);
                                if se.expert.switch_list.is_empty() {
                                    edits.push(Edit::Level(*l));
                                } else {
                                    se.expert.switching = Some(*l);
                                }
                            } else {
                                edits.push(Edit::Level(*l));
                            }
                        }
                    }
                    ui.weak(tr("Editing level"));
                });
            });
            // Review R56.11: groups that do not fit fold from the right into one button each, as
            // in the main ribbon; what still does not fit scrolls instead of breaking its texts
            // into letters.
            let mut fold = super::ribbon_ui::Fold::new(ui, egui::Id::unique("symed_ribbon_fold"), ui.available_width());
            egui::ScrollArea::horizontal().id_salt("symed_ribbon_scroll").show(ui, |ui| { ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend); ui.horizontal_top(|ui| {
            if tab == 0 {
            ribbon_group(ui, &mut fold, Icon::SymbolEditor, tr("Device family or symbol"), |ui| {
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
            ribbon_group(ui, &mut fold, Icon::Book, tr("Library"), |ui| {
                // Mock 3, 10: New first (a family of its own in the library).
                if super::ribbon_ui::large_widget(ui, Icon::Plus, tr("New"), false, true, false).on_hover_text(tr("A new device family in the library of the user")).clicked() {
                    se.new_entry = Some(family::NewEntry::new(se.level));
                }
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
            ribbon_group(ui, &mut fold, Icon::Undo, tr("Edit"), |ui| {
                if super::ribbon_ui::large_widget(ui, Icon::Undo, tr("Undo"), false, can_undo, false).on_hover_text(tr("Undo (Ctrl+Z)")).clicked() && can_undo {
                    action = Some(Action::Undo);
                }
                if super::ribbon_ui::large_widget(ui, Icon::Redo, tr("Redo"), false, can_redo, false).on_hover_text(tr("Redo (Ctrl+Y)")).clicked() && can_redo {
                    action = Some(Action::Redo);
                }
            });
            // Which view of a family: its overview (main page), the schematic symbol, the
            // plan symbol, the 3D model (Mock 3, 10).
            if family {
                ribbon_group(ui, &mut fold, Icon::Cube, tr("View of the family"), |ui| {
                    ui.vertical(|ui| {
                        if ui.add(egui::Button::selectable(se.row == Row::Family, tr("Overview"))).on_hover_text(tr("Name, base family, presets, values, product series and products")).clicked() {
                            se.row = Row::Family;
                            se.drawn.first = None;
                        }
                        ui.horizontal(|ui| {
                            for (view, title, tip) in [(View::Schematic, tr("Schematic"), tr("The schematic symbol")), (View::Plan, tr("Plan"), tr("The installation plan symbol"))] {
                                if ui.add(egui::Button::selectable(se.row != Row::Family && se.view == view, title)).on_hover_text(tip).clicked() {
                                    family::go_to_view(se, prj, view);
                                    tab = 1;
                                }
                            }
                        });
                        if ui.add(egui::Button::selectable(se.row != Row::Family && se.view == View::Model, tr("3D"))).on_hover_text(tr("The 3D model and its bodies")).clicked() {
                            family::go_to_view(se, prj, View::Model);
                            tab = 2;
                        }
                    });
                });
            }
            }
            // The drawing tools (in the 3D view there is nothing to draw).
            let drawing_view = se.view != View::Model && se.doc != Doc::None;
            let in_model = family && se.view == View::Model && se.row != Row::Family;
            let in_drawing = se.doc != Doc::None && se.view != View::Model && se.row != Row::Family;
            let has_bodies = match &se.doc {
                Doc::Family(k) => !families::bodies_of(prj, k).is_empty(),
                _ => false,
            };
            // Concept v2 0.5 (reviews R43.6, R43.12, R43.15, R44.3): the tabs 2D and 3D with the
            // same groups in the same order – Selection, Edit, Points, Draw or Bodies, Arrange,
            // View; each button a symbol and a short word, its key only in the tooltip.
            if (tab == 1 && in_drawing) || (tab == 2 && in_model) {
                let family_doc = matches!(se.doc, Doc::Family(_));
                let list = match &se.doc {
                    Doc::Family(k) => families::bodies_of(prj, k),
                    _ => Vec::new(),
                };
                let chosen = se.bodies.first.filter(|i| *i < list.len());
                let selected = if in_model { chosen.is_some() } else { se.drawn.first.is_some() };
                let (select, moving, zero, connection) = if in_model {
                    (!se.moving && !se.zero_pick && !se.connection_tool, se.moving && !se.zero_pick && !se.connection_tool, se.zero_pick, se.connection_tool)
                } else {
                    let sel = se.tool == SymTool::Select && !se.zero_pick;
                    (sel && !se.moving, sel && se.moving, se.zero_pick, se.tool == SymTool::Pin)
                };
                let keyed = |text: String, key: &str| format!("{text} ({key})");
                ribbon_group(ui, &mut fold, Icon::Select, tr("Selection"), |ui| {
                    if super::ribbon_ui::large_widget(ui, Icon::Select, tr("Select"), select, true, false).on_hover_text(keyed(tr("A click chooses an element or a body; dragging the one chosen moves it").to_string(), "V")).clicked() {
                        se.moving = false;
                        se.zero_pick = false;
                        se.connection_tool = false;
                        if !in_model {
                            se.set_tool(SymTool::Select);
                        }
                    }
                    // In 3D at the same place, not offered (concept v2 Mock 33).
                    let direct = !in_model && se.tool == SymTool::Direct;
                    if super::ribbon_ui::large_widget(ui, Icon::Polyline, tr("Direct selection"), direct, !in_model, false).on_hover_text(if in_model { tr("Points and handles of an element: in the drawings only").to_string() } else { keyed(tr("Click an element to show its points: drag a point, or a round handle of a curve to bend it (Alt: the handle alone, without its opposite one)").to_string(), "A") }).clicked() && !in_model {
                        se.set_tool(SymTool::Direct);
                        se.zero_pick = false;
                    }
                });
                ribbon_group(ui, &mut fold, Icon::Move, tr("Edit"), |ui| {
                    let move_tip = if in_model { keyed(tr("Shows the arrows of what is chosen: one dragged moves it along x, y or z; dragging it itself moves it too").to_string(), "M") } else { tr("Shows the arrows of what is chosen: one dragged moves it along x, y or z; dragging it itself moves it too").to_string() };
                    if super::ribbon_ui::large_widget(ui, Icon::Move, tr("Move"), moving, !in_model || has_bodies, false).on_hover_text(move_tip).clicked() {
                        se.moving = true;
                        se.zero_pick = false;
                        se.connection_tool = false;
                        if !in_model {
                            se.set_tool(SymTool::Select);
                            se.moving = true;
                        }
                    }
                    // The commands of the table of the shell, the same in 2D and 3D (B12).
                    use openecraft_panes::app::symbol_editor::{commands, key_text, Do};
                    for what in [Do::Turn, Do::Mirror, Do::Duplicate, Do::Delete] {
                        let d = commands::def(what);
                        let key = key_text(ui.ctx(), what);
                        let tip = if key.is_empty() { tr(d.tip).to_string() } else { keyed(tr(d.tip).to_string(), &key) };
                        if super::ribbon_ui::large_widget(ui, d.icon, tr(d.title), false, selected, false).on_hover_text(tip).clicked() && selected {
                            if in_model {
                                se.body_op = bodies::BodyOp::of_all(what, &se.chosen_bodies());
                            } else {
                                se.do_request = Some(what);
                            }
                        }
                    }
                });
                // A connection of a family is set in its schematic symbol and in 3D; the
                // plan symbol has its one point where the lines end.
                let can_connect = in_model || !family_doc || se.view == View::Schematic;
                ribbon_group(ui, &mut fold, Icon::Pins, tr("Points"), |ui| {
                    if super::ribbon_ui::large_widget(ui, Icon::Pins, tr("Connection"), connection, can_connect, false).on_hover_text(tr("A click sets a new connection there and puts it into the list of connections (in 3D on the model, in the schematic symbol on the grid)")).clicked() && can_connect {
                        if in_model {
                            se.connection_tool = !se.connection_tool;
                        } else {
                            se.set_tool(SymTool::Pin);
                        }
                        se.zero_pick = false;
                    }
                    if super::ribbon_ui::large_widget(ui, Icon::SnapCentre, tr("Zero point"), zero, !in_model || has_bodies, false).on_hover_text(keyed(tr("Then click: near a corner, the middle of an edge or a face it snaps there. In 3D it is the point at the face of the wall, in the plan symbol the point on the wall, in the schematic symbol its origin. Over a layer of a value it is the zero point with that value").to_string(), "O")).clicked() {
                        if !in_model {
                            se.set_tool(SymTool::Select);
                        }
                        se.zero_pick = !se.zero_pick;
                        se.connection_tool = false;
                    }
                });
                if tab == 2 {
                    ribbon_group(ui, &mut fold, Icon::Cube, tr("Bodies"), |ui| {
                        for (icon, title, kind) in [(Icon::Cube, tr("Box"), bodies::NewBody::Box), (Icon::Cylinder, tr("Cylinder"), bodies::NewBody::Cylinder), (Icon::Polygon, tr("Extrusion"), bodies::NewBody::Extrusion), (Icon::Pyramid, tr("Pyramid"), bodies::NewBody::Pyramid)] {
                            if super::ribbon_ui::large_widget(ui, icon, title, false, true, false).on_hover_text(tr("A new body after the one chosen, of the layer edited, on the face of it the view looks at")).clicked() {
                                se.body_op = Some(bodies::BodyOp::Add(kind));
                            }
                        }
                    });
                } else {
                    ribbon_group(ui, &mut fold, Icon::Polyline, tr("Draw"), |ui| {
                        for (t, label, tip) in SymTool::ALL.iter().copied().filter(|(t, _, _)| t.large() && !matches!(t, SymTool::Pin | SymTool::Select | SymTool::Direct)) {
                            let tip = match t.key() {
                                Some(k) => keyed(tr(tip).to_string(), k),
                                None => tr(tip).to_string(),
                            };
                            if super::ribbon_ui::large_widget(ui, t.icon(), &tool_title(label), se.tool == t, drawing_view, false).on_hover_text(tip).clicked() && drawing_view {
                                se.set_tool(t);
                                se.zero_pick = false;
                            }
                        }
                        ui.vertical(|ui| {
                            for (t, label, tip) in SymTool::ALL.iter().copied().filter(|(t, _, _)| !t.large()) {
                                if ui.add_enabled(drawing_view, egui::Button::selectable(se.tool == t, tool_title(label))).on_hover_text(tr(tip)).clicked() {
                                    se.set_tool(t);
                                }
                            }
                        });
                    });
                }
                ribbon_group(ui, &mut fold, Icon::StructureBox, tr("Arrange"), |ui| {
                    use openecraft_panes::app::symbol_editor::{commands, key_text, Do};
                    let (up_on, down_on) = if in_model { (chosen.is_some_and(|i| i + 1 < list.len()), chosen.is_some_and(|i| i > 0)) } else { (selected, selected) };
                    for (what, on) in [(Do::Up, up_on), (Do::Front, up_on), (Do::Down, down_on), (Do::Back, down_on)] {
                        let d = commands::def(what);
                        if super::ribbon_ui::large_widget(ui, d.icon, tr(d.title), false, on, false).on_hover_text(keyed(tr(d.tip).to_string(), &key_text(ui.ctx(), what))).clicked() && on {
                            if in_model {
                                se.body_op = bodies::BodyOp::of_all(what, &se.chosen_bodies());
                            } else {
                                se.do_request = Some(what);
                            }
                        }
                    }
                    let can_group = family_doc && selected && se.level != Level::Basic;
                    if super::ribbon_ui::large_widget(ui, Icon::StructureBox, tr("Group"), false, can_group, false).on_hover_text(tr("A new group in the structure with what is chosen in it: renamed, given a condition or a repetition there for all in it")).clicked() && can_group {
                        if in_model {
                            se.body_op = chosen.map(bodies::BodyOp::Group);
                        } else {
                            se.group_request = true;
                        }
                    }
                });
                ribbon_group(ui, &mut fold, Icon::Fit, tr("View"), |ui| {
                    if tab == 2 {
                        // Concept v2 0.7 (review R43.3).
                        if super::ribbon_ui::large_widget(ui, Icon::Cube, tr("Perspective"), !se.orthographic, true, false).on_hover_text(tr("The 3D view in perspective")).clicked() {
                            se.orthographic = false;
                        }
                        if super::ribbon_ui::large_widget(ui, Icon::Front, tr("Orthographic"), se.orthographic, true, false).on_hover_text(tr("The 3D view without perspective: from the front or the side of the cube clicked, all edges parallel")).clicked() {
                            se.orthographic = true;
                        }
                    }
                    if super::ribbon_ui::large_widget(ui, Icon::Fit, tr("Fit"), false, true, false).on_hover_text(tr("The whole drawing or model in the view")).clicked() {
                        se.fit_request = true;
                    }
                    // The grid in 2D and 3D from one source (B14): the step the view takes now.
                    if tab == 1 || tab == 2 {
                        let now = if tab == 2 { ctx.data(|d| d.get_temp::<f32>(egui::Id::unique(STEP_3D))).unwrap_or_else(|| se.step()) } else { se.step() };
                        ui.vertical(|ui| grid_menu(ui, se, now, tab == 1));
                    }
                });
            }
            if tab == 0 {
            // What the drawing area shows besides what is edited (R37.11, R37.15).
            ribbon_group(ui, &mut fold, Icon::Eye, tr("Drawing area"), |ui| {
                ui.vertical(|ui| {
                    if ui.add_enabled(in_model || in_drawing, egui::Button::selectable(se.canvas.context, tr("Show context"))).on_hover_text(tr("Shows, grey, what the base configuration draws besides what is edited; it cannot be chosen. What the value edited changes is green and can be chosen")).clicked() {
                        se.canvas.context = !se.canvas.context;
                    }
                    // Review R41.3: also the wall of the plan symbol in 2D.
                    let plan = in_drawing && se.view == View::Plan;
                    if ui.add_enabled(in_model || plan, egui::Button::selectable(se.canvas.mounting, tr("Show mounting"))).on_hover_text(tr("Shows the wall or the mounting rail the device is mounted on (3D: always seen through; plan symbol: the line of the wall)")).clicked() {
                        se.canvas.mounting = !se.canvas.mounting;
                    }
                });
            });
            ribbon_group(ui, &mut fold, Icon::Panes, tr("Panes"), |ui| {
                let structure = se.doc != Doc::None && !se.left_closed;
                if super::ribbon_ui::large_widget(ui, Icon::Layer, tr("Structure"), structure, true, false).on_hover_text(tr("The pane at the left: the bodies of the 3D model or the elements of a drawing, and below them the properties of what is chosen")).clicked() {
                    se.left_closed = structure;
                }
                if super::ribbon_ui::large_widget(ui, Icon::Properties, tr("Properties"), structure, se.doc != Doc::None, false).on_hover_text(tr("Shows the properties of what is chosen, below the structure")).clicked() {
                    se.left_closed = false;
                    se.left_tree.make_active(|_, t| matches!(t, egui_tiles::Tile::Pane(SidePane::Settings)));
                }
                if super::ribbon_ui::large_widget(ui, Icon::List, tr("Parameters"), se.doc != Doc::None, se.doc != Doc::None, false).on_hover_text(tr("Shows the parameters of the family at the right")).clicked() {
                    se.side_tree.make_active(|_, t| matches!(t, egui_tiles::Tile::Pane(SidePane::Parameters)));
                }
                if super::ribbon_ui::large_widget(ui, Icon::Panes, tr("Further views"), se.preview_window, se.doc != Doc::None, false).on_hover_text(tr("The two views not edited, with the values shown; a click goes there: a window of its own, or docked at the left or the right (the menu of its tab)")).clicked() {
                    se.preview_window = !se.preview_window;
                }
            });
            ribbon_group(ui, &mut fold, Icon::Help, tr("Help"), |ui| {
                if super::ribbon_ui::large_widget(ui, Icon::Help, tr("Help"), se.help, true, false).clicked() {
                    se.help = !se.help;
                }
                if super::ribbon_ui::large_widget(ui, Icon::Keyboard, tr("Shortcuts"), se.help && se.help_topic == family::HelpTopic::Keys, true, false).on_hover_text(tr("The keys and mouse buttons of the symbol editor")).clicked() {
                    se.help = true;
                    se.help_topic = family::HelpTopic::Keys;
                }
                ui.vertical(|ui| {
                    ui.menu_button(tr("Project"), |ui| {
                        let doc = se.doc.clone();
                        if ui.add_enabled(doc != Doc::None, egui::Button::new(tr("Use in the project"))).on_hover_text(tr("Puts this family (with its base families and drawings) or this symbol into the open project; a version the project has is replaced")).clicked() {
                            action = Some(Action::Adopt(doc.clone()));
                            ui.close();
                        }
                        // The old editor's Place in schematic (only without problems, as there).
                        let placeable = match &doc {
                            Doc::Symbol(k) => prj.symbols.iter().find(|u| &u.key == k).is_some_and(|u| openecraft_core::symlib::problems(u).is_empty()),
                            Doc::Family(_) => true,
                            Doc::None => false,
                        };
                        if ui.add_enabled(placeable, egui::Button::new(tr("Place in schematic"))).on_hover_text(tr("Puts it into the open project and places it in the schematic when the editor is closed")).clicked() {
                            action = Some(Action::Place(doc.clone()));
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
            fold.finish(ui);
        });
        ui.data_mut(|d| d.insert_temp(tab_id, tab));
        // Where the editor is (R31.14): Library › base family › family; a click on the
        // library goes back to the start page.
        egui::Panel::top("symed_breadcrumb").resizable(false).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.link(tr("Library")).on_hover_text(tr("Back to the start page: all families and symbols")).clicked() {
                    se.doc = Doc::None;
                    se.row = Row::Base;
                    se.drawn.first = None;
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
                        se.drawn.first = None;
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
        // Expert has no layers (concept v3 F14): a value is not edited as a layer, only its
        // settings are opened.
        if family::layer_of_value_in_expert(se.level, &se.row, se.props, &os) {
            se.row = Row::Base;
        }
        if !se.look.is_empty() && !vs.iter().any(|v| v.key == se.look) {
            se.look.clear();
        }
        se.shown.retain(|o| os.iter().any(|x| &x.key == o));
        let valid_row = match &se.row {
            Row::Family => family,
            Row::Base => true,
            Row::Variant(k) => vs.iter().any(|v| &v.key == k),
            // A layer `?n` is one of the drawing shown: another drawing has its own `?n`
            // (or none), so a change of the view goes back to the base form.
            Row::Option(k) => os.iter().any(|o| &o.key == k) || k.starts_with(lay::COUNT_ABOVE) || (k.starts_with(lay::WHEN_LAYER) && se.view != View::Model && family::when_layer(prj, &se.doc, se.view, k).is_some()),
        };
        if !valid_row {
            se.row = Row::Base;
        }
        // The base configuration with the value edited (review R37.12): what the drawing
        // area shows grey around it and the preview shows as the device.
        let (look, base_active) = configuration(prj, &se.doc, &se.row, (&vs, &os), &se.look);
        // Every level (B15.2; reviews R49, R54.2, R54.4): the drawing area and the preview
        // show the values of the list "Shown values", the value edited on.
        // Elements repeated per piece without a condition are the base form: the number
        // looked at stays the one chosen.
        let base_like_row = matches!(&se.row, Row::Option(k) if k.starts_with(lay::WHEN_LAYER) && family::when_layer(prj, &se.doc, se.view, k) == Some(true));
        let look = shown_look(prj, se, base_like_row, look);
        let active_now = match &se.doc {
            Doc::Family(k) => family::shown_now(prj, k, &os, &look, &base_active, se.preview_values.as_ref(), &se.row),
            _ => base_active.clone(),
        };
        if matches!(se.row, Row::Option(_) | Row::Variant(_)) && !base_like_row && vs.iter().any(|v| v.key == look) {
            se.look.clone_from(&look);
        }
        let current = drawing(prj, &se.doc, se.view);
        // The view the drawings were taken for (review R38.20): a click on a picture changes
        // `se.view` within the frame, the drawings stay those of this view until the next.
        let shown_view = se.view;
        // A base family that is not placed (review R38.21): its drawings, empty, are not
        // shown as pictures.
        let unplaced = matches!(&se.doc, Doc::Family(k) if !families::placeable(prj, k));
        // Both drawings for the pictures in the lists (the edited one as it is edited below).
        // (in the 3D view neither drawing is edited: both are needed).
        let plan = if se.view == View::Plan { None } else { drawing(prj, &se.doc, View::Plan) };
        let schematic = if se.view == View::Schematic { None } else { drawing(prj, &se.doc, View::Schematic) };
        let mut edited = current.as_ref().map(|(u, _)| u.clone());
        // What asked for the settings (a gear, a double click) shows them at the left,
        // below the list (R34.8): those of the value, not of a body chosen before.
        if se.props {
            show_settings(se);
            se.set_bodies(Vec::new());
            se.props = false;
        }
        // The number of the family (its name, smallest, largest and default one).
        let counted: Option<(String, (u32, u32, u32))> = match &se.doc {
            Doc::Family(k) => families::count_of(prj, k).map(|(n, _)| n).zip(families::count_range(prj, k)),
            _ => None,
        };
        let side = if se.level == Level::Basic { 260.0 } else { se.side_width.clamp(260.0, (ui.available_width() * 0.6).max(260.0)) };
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
                    egui::Window::new(tr("Structure")).id(egui::Id::unique("symed_left_float")).open(&mut open).collapsible(false).order(egui::Order::Foreground).default_pos(ui.max_rect().left_top() + vec2(20.0, 60.0)).default_size(vec2(300.0, 560.0)).resizable(true).show(ctx, |ui| {
                        if icons::text_button(ui, Icon::Panes, tr("Dock")).on_hover_text(tr("Back into the panel at the left")).clicked() {
                            dock = true;
                        }
                        ui.separator();
                        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| structure_pane(ui, prj, se, &look, (&vs, &os), &active_now, &mut edited, &mut edits));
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
                                let d = shown_drawings((shown_view, unplaced), &edited, (&plan, &schematic));
                                preview_pane(ui, prj, se, (&look, &active_now), (&vs, &os), counted_range, d);
                            }
                            _ => structure_list(ui, prj, se, &look, &mut edited, &mut edits),
                        };
                        let mut behavior = SideTabs { draw: &mut draw, request: None, floating: false, layers: false };
                        let height = ui.available_height().max(200.0);
                        ui.allocate_ui(vec2(lw, height), |ui| tree_ui(ui, &mut ltree, &mut behavior));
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
                    let d = shown_drawings((shown_view, unplaced), &edited, (&plan, &schematic));
                    let mut draw = |ui: &mut egui::Ui, _: SidePane| preview_pane(ui, prj, se, (&look, &active_now), (&vs, &os), counted_range, d);
                    let mut behavior = SideTabs { draw: &mut draw, request: None, floating: false, layers: false };
                    let height = ui.available_height().max(200.0);
                    ui.allocate_ui(vec2(lw, height), |ui| tree_ui(ui, &mut tree, &mut behavior));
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
                            if family_page(ui, prj, project, k, (&vs, &os), se.expert(), &mut edits) {
                                se.help = true;
                                se.help_topic = family::HelpTopic::Overview;
                            }
                        }
                    }
                    (Some(u), View::Plan | View::Schematic) => {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(se.view.title()).strong());
                        });
                        // A layer of an element's condition of its own is named by the condition.
                        let mut layer = layer_of(u, &se.row, &look);
                        // What is drawn new goes to the common graphics, not to the elements
                        // repeated per piece chosen before.
                        if layer.is_some_and(|i| lay::base_like(&u.layers[i])) && !matches!(se.tool, SymTool::Select | SymTool::Direct) {
                            se.row = Row::Base;
                            se.set_selection(Vec::new());
                            layer = None;
                        }
                        // Elements repeated without a condition are the base form (concept v2
                        // 0.4): no layer of their own is shown, no mode changes.
                        let base_like = layer.is_some_and(|i| lay::base_like(&u.layers[i]));
                        let named = layer.map(|i| &u.layers[i]).filter(|l| l.key.starts_with(lay::WHEN_LAYER)).map(|l| layer_title(prj, &se.doc, l));
                        let condition = named.clone().filter(|_| se.expert());
                        shown_line(ui, se, (&active_now, &base_active), &os);
                        let moded = mode_bar(ui, se, (&vs, &os), named, base_like, condition);
                        // An option is seen over the variant of the base configuration or over
                        // all of them at once (their union); a right click on their grey
                        // elements hides or changes them in the option.
                        let option = layer.filter(|i| u.layers[*i].role == LayerRole::Option && !base_like);
                        if option.is_some() {
                            ui.horizontal_wrapped(|ui| {
                                let variants = u.layers.iter().any(|l| l.role == LayerRole::Variant);
                                if !se.canvas.context {
                                    ui.weak(tr("Elements of the variants are hidden or changed for the value with the context shown (ribbon Start › Drawing area)"));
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
                        // The zero point of the value edited, set with the tool Zero point
                        // (review R43.7), taken back here.
                        if let Some(i) = layer.filter(|i| !base_like && u.layers[*i].origin.is_some()) {
                            ui.horizontal_wrapped(|ui| {
                                ui.weak(tr("This value has a zero point of its own (marked)"));
                                if ui.small_button(tr("Reset")).on_hover_text(tr("The value gets the zero point of the drawing again")).clicked() {
                                    u.layers[i].origin = None;
                                }
                            });
                        }
                        let keys: Vec<String> = u.layers.iter().filter(|l| l.role == LayerRole::Variant).map(|l| l.key.clone()).collect();
                        // An option is seen over the variants it is available for only.
                        let available: Option<Vec<String>> = match (&se.doc, &se.row) {
                            (Doc::Family(fk), Row::Option(o)) => families::options(prj, fk).into_iter().find(|(_, x)| &x.key == o).map(|(_, x)| x.variants.clone()).filter(|v| !v.is_empty()),
                            _ => None,
                        };
                        let variants: Vec<String> = match option.is_some() && se.union {
                            true => keys.iter().filter(|k| available.as_ref().is_none_or(|a| a.iter().any(|x| x == *k))).cloned().collect(),
                            false => vec![look.clone()],
                        };
                        let variants: Vec<&str> = variants.iter().map(String::as_str).collect();
                        // Every element has a name, and what the options hide or change
                        // points at it (also after elements were reordered).
                        u.name_elements();
                        // The context (R37.11): the rest of the base configuration, grey and not
                        // to be chosen; the elements of the layer edited all of them, whatever
                        // the number, `{count}` as written, no copies (R37.12).
                        // What belongs to the base form with the edited elements is drawn as
                        // they are below, not as taken over.
                        let peered = layer.is_none() || base_like;
                        let around = match (se.canvas.context, peered) {
                            (false, _) => Vec::new(),
                            (true, false) => lay::around_of(&u.prims, &u.layers, layer, &variants, &active_now),
                            (true, true) => {
                                let mut rest = u.layers.clone();
                                for (j, l) in rest.iter_mut().enumerate() {
                                    if Some(j) != layer && lay::base_like(l) {
                                        l.prims.clear();
                                    }
                                }
                                let base: &[Prim] = if base_like { &[] } else { &u.prims };
                                lay::around_of(base, &rest, layer, &variants, &active_now)
                            }
                        };
                        // Review R51.14: at the level Expert what the rules hide with the
                        // values of the preview is not drawn around a layer either.
                        let around = if se.expert() { u.rules.applied_around(around, &u.rules.values(&u.layers, &look, &active_now)) } else { around };
                        let sources: Vec<Option<lay::Element>> = around.iter().map(|(e, _)| e.clone()).collect();
                        let mut under: Vec<Prim> = around.into_iter().map(|(_, q)| q).collect();
                        // The connection points around the edited layer; with the elements
                        // repeated per piece they are those of the base form (drawn as own below).
                        let pins_grey = if se.row != Row::Base && se.canvas.context { pins_around(u, layer, &look, &active_now) } else { Vec::new() };
                        if !base_like {
                            under.extend(pins_grey.iter().cloned());
                        }
                        if se.row == Row::Base && se.canvas.context {
                            under.extend(openecraft_panes::app::symbol_editor::family::pins_per_piece_around(u, layer));
                        }
                        // The layers of the number with `{count}` as written (R39.17), each
                        // to be clicked and edited on its layer (R41.4).
                        se.count_under.clear();
                        if se.canvas.context {
                            for (key, i, q) in count_layers_around_indexed(u, layer, &look, &active_now) {
                                se.count_under.push((under.len(), key, i));
                                under.push(q);
                            }
                        }
                        // Review R55.9: the further pieces of what is repeated per piece, computed
                        // and so paler than what is edited (grey, as the context), in 2D as in 3D.
                        if se.canvas.context {
                            under.extend(lay::further_pieces(&u.layers, &look, &active_now));
                        }
                        // The rest of the base form, drawn as the own elements and chosen with
                        // a click (the common graphics: key empty).
                        se.peer_from = None;
                        if peered {
                            let from = under.len();
                            if base_like {
                                for (i, q) in u.prims.iter().enumerate() {
                                    se.count_under.push((under.len(), String::new(), i));
                                    under.push(q.clone());
                                }
                            }
                            for (_, l) in u.layers.iter().enumerate().filter(|(j, l)| Some(*j) != layer && lay::base_like(l)) {
                                for (i, q) in l.prims.iter().enumerate() {
                                    se.count_under.push((under.len(), l.key.clone(), i));
                                    under.push(q.clone());
                                }
                            }
                            if base_like {
                                under.extend(pins_grey);
                            }
                            if under.len() > from {
                                se.peer_from = Some(from);
                            }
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
                        let ghosts = option.filter(|_| se.canvas.context).map(|_| Ghosts { sources: &sources, asked: &mut asked });
                        se.changed_from = own;
                        se.zero_layer = layer.filter(|_| !base_like);
                        // Of a family on the wall or the ceiling, the mounting of the variant shown (R46.8).
                        se.on_wall = openecraft_panes::app::symbol_editor::on_wall(&match &se.doc {
                            Doc::Family(k) => families::mounting_with(prj, k, &se.look).into_iter().collect(),
                            _ => Vec::new(),
                        });
                        // What the menu of the drawing area offers (Mock e29): the layers
                        // the element can go to, and on the base form the values to change
                        // or hide it with.
                        se.conditions_offered = openecraft_panes::app::symbol_editor::family::element_conditions(prj, &se.doc, u, se.level);
                        let plain_layer = layer.filter(|j| u.layers[*j].role == LayerRole::Variant);
                        se.values_offered = if layer.is_none() || plain_layer.is_some() {
                            u.layers.iter().filter(|l| l.role == LayerRole::Option && !drawings::is_count_layer(l)).map(|l| (l.key.clone(), os.iter().find(|o| o.key == l.key).map_or_else(|| l.name.clone(), |o| o.name.clone()))).collect()
                        } else {
                            Vec::new()
                        };
                        // 2D as 3D (review R50.11): what the rules hide with the values of the preview.
                        se.hidden_2d = if se.expert() && layer.is_none() && !u.rules.is_empty() {
                            let values = u.rules.values(&u.layers, &look, &active_now);
                            (0..u.prims.len())
                                .filter(|&i| {
                                    let r: Vec<_> = u.rules.of(&lay::Element { layer: String::new(), id: String::new(), index: i }).into_iter().cloned().collect();
                                    !r.is_empty() && lay::ruled(&u.prims[i], &r, &values).is_none()
                                })
                                .collect()
                        } else {
                            Vec::new()
                        };
                        let hides_before: Vec<usize> = u.layers.iter().map(|l| l.hides.len()).collect();
                        let area = ui.scope(|ui| on_layer(layer, u, |u| canvas(ui, se, u, &under, ghosts))).response.rect;
                        // Found in P14 (R55.13): the messages and hints of 2D at the bottom and the
                        // top of its drawing area too, not of the window or of the last 3D view.
                        ui.data_mut(|d| d.insert_temp(egui::Id::unique(family::CANVAS_RECT), area));
                        // Changed or hidden with a value from that menu: on the layer of the
                        // value, the change chosen there at once.
                        if let (Some((key, change)), Some(Hit::Prim(index))) = (se.value_ask.take(), se.drawn.first) {
                            let e = match plain_layer {
                                Some(j) => lay::Element { layer: u.layers[j].key.clone(), id: u.layers[j].ids.get(index).cloned().unwrap_or_default(), index },
                                None => lay::Element { layer: String::new(), id: String::new(), index },
                            };
                            if let Some(i) = u.layers.iter().position(|l| l.role == LayerRole::Option && l.key == key) {
                                if change {
                                    if !u.layers[i].changes.iter().any(|c| c.element.same(&e)) {
                                        u.layers[i].changes.push(lay::Change { element: e.clone(), ..Default::default() });
                                    }
                                    let k = u.layers[i].prims.len() + u.layers[i].changes.iter().position(|c| c.element.same(&e)).unwrap_or(0);
                                    se.row = Row::Option(key);
                                    se.set_selection(vec![Hit::Prim(k)]);
                                } else if !u.layers[i].hides.iter().any(|h| h.same(&e)) {
                                    u.layers[i].hides.push(e);
                                }
                            }
                        }
                        se.zero_layer = None;
                        if moded {
                            mode_frame(ui, area);
                        }
                        se.changed_from = None;
                        se.count_under.clear();
                        se.peer_from = None;
                        // A pin drawn in a drawing of a family is a connection of its list too.
                        if let Some(name) = se.new_pin.take() {
                            edits.push(Edit::AddConnection(name, None));
                        }
                        // An element of a layer of the number clicked (R41.4): edited there.
                        if let Some((key, i)) = se.count_pick.take() {
                            if let Some(n) = lay::count_above(&key) {
                                if lay::count(&se.look).is_none_or(|c| c <= n) {
                                    se.look = (n + 1).to_string();
                                }
                                // Every level (R54.2): the list "Shown values" shows the number it is seen with.
                                if lay::count(&look).is_none_or(|c| c <= n) {
                                    se.preview.pieces = Some(n + 1);
                                }
                            }
                            se.row = if key.is_empty() { Row::Base } else { Row::Option(key) };
                            se.set_selection(vec![Hit::Prim(i)]);
                        }
                        // Elements deleted from the common graphics or a variant: what the
                        // options hide follows.
                        let deleted = std::mem::take(&mut se.deleted);
                        let key = match layer {
                            None => Some(String::new()),
                            // Found in P14: the layers of the base form repeated per piece too
                            // (an element "per piece" lives there), as `name_elements` places them.
                            Some(i) if u.layers[i].role == LayerRole::Variant || lay::base_like(&u.layers[i]) => Some(u.layers[i].key.clone()),
                            Some(_) => None,
                        };
                        if let Some(key) = key {
                            // Review R55.13: deleted without a question, as in 3D a body only
                            // here; what other values changed of it goes with it, said with Undo.
                            let changed: usize = deleted.iter().map(|index| lay::deleted(&mut u.layers, &key, *index)).sum();
                            if changed > 0 {
                                family::toast(ui.ctx(), tr_fmt!("Deleted, with the changes of it in other values ({})", changed), true);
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
                        // Hidden with a value (R47.14): said, with Undo (R47.25).
                        if let Some(l) = u.layers.iter().zip(hides_before.iter().copied().chain(std::iter::repeat(0))).find(|(l, n)| l.hides.len() > *n).map(|(l, _)| l) {
                            let name = os.iter().find(|o| o.key == l.key).map_or_else(|| l.name.clone(), |o| o.name.clone());
                            family::toast(ui.ctx(), tr_fmt!("Element hidden with {}", name).to_string(), true);
                        }
                        if matches!(se.doc, Doc::Family(_)) {
                            family::legend_line(ui);
                        }
                        ui.weak(tr(family::HINT_2D));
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
                        let active = active_now.clone();
                        // What the device is mounted on (R33.16, R37.16): the rail or the wall,
                        // seen through (R37.15), with the zero point; set in the ribbon Start ›
                        // Drawing area.
                        let reference = mounting_drawn(family_key.as_deref().and_then(|k| families::mounting_with(prj, k, &se.look)), found);
                        let shown = se.canvas.mounting;
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(se.view.title()).strong());
                            if let Some(r) = reference.filter(|_| shown) {
                                let what = match r {
                                    openecraft_core::parts::reference::Reference::Rail => tr("Mounting rail TS35, as in the panel layout"),
                                    _ => tr("Wall"),
                                };
                                ui.weak(tr_fmt!("Mounted on: {}", what)).on_hover_text(tr("What the device is mounted on, seen through. The zero point of the model, by which it is placed at the face of the wall, is shown and set with the tool Pick zero point. The mounting is set in the overview of the family."));
                            }
                        });
                        shown_line(ui, se, (&active_now, &base_active), &os);
                        let condition = family_key.as_deref().zip(se.bodies.first).and_then(|(k, i)| families::bodies_of(prj, k).get(i).filter(|b| !b.when.is_empty()).map(|b| bodies::condition_text(prj, k, &b.when)));
                        let moded = mode_bar(ui, se, (&vs, &os), None, false, condition);
                        // A family's own model (R37.1): all its bodies, the one chosen marked, those
                        // of other rows as context or left out (Start › Drawing area).
                        // What is drawn is what a click meets (review R55.1).
                        let how = if se.expert() { bodies::Shown::Expert { faded: se.expert.faded } } else { bodies::Shown::Canvas { context: se.canvas.context } };
                        let made = family_key.as_deref().and_then(|k| bodies::model(prj, k, (&look, &active), (&se.row, se.bodies.first), how));
                        // Only the bodies drawn are picked and snapped to (R36.4).
                        // With the context shown every body drawn is chosen there too (R39.9).
                        let row_drawn = se.row.clone();
                        let drawn_only = (!se.canvas.context).then_some((&row_drawn, se.bodies.first));
                        let size = vec2(left, (ui.available_height() - family::hint_room(ui, family::HINT_3D) - ui.spacing().item_spacing.y).clamp(200.0, 900.0));
                        let boxed = found.filter(|p| p.model_3d.is_none()).and_then(|p| p.size_box());
                        // Review R41.14: a family with a list of bodies of its own, all of
                        // them deleted, has an empty model, not that of its part.
                        let own_list = own_model(prj, &se.doc);
                        let fallback = if own_list { None } else { found.and_then(|p| p.model_3d.as_deref()).or(boxed.as_ref()) };
                        match made.as_ref().or(fallback) {
                            Some(mesh) => {
                                let base = openecraft_core::parts::Part::default();
                                let with = match reference {
                                    Some(r) if shown => Some(openecraft_core::parts::reference::with_reference_drawn(found.unwrap_or(&base), mesh, r, false, made.is_none())),
                                    _ => None,
                                };
                                let drawn = with.as_ref().unwrap_or(mesh);
                                // With the model: the axes of the zero point (hidden by the bodies,
                                // R38.1), the points to snap to, the arrows of the body chosen.
                                let points: Vec<(usize, String, [f32; 3])> = family_key.as_deref().map(|k| families::connection_points_indexed(prj, &families::choice(prj, k, &look, &active))).unwrap_or_default();
                                let overlay = match family_key.as_deref().filter(|_| made.is_some()) {
                                    Some(k) => {
                                    // Where the zero point of the value edited lies (review R43.7):
                                    // its mark and the grid go through it.
                                    let zero: [f32; 3] = {
                                        let (own, base) = (zero_shown(prj, k, zero_value(prj, k, &se.row).as_deref()), bodies::shown_zero(prj, k, (&look, &active)));
                                        std::array::from_fn(|i| own[i] - base[i])
                                    };
                                    openecraft_canvas::panel_ui::mesh_view::Overlay {
                                        // Only while the zero point is picked or chosen, as in 2D (R38.1, B27.4).
                                        axes: se.zero_seen().then_some(zero),
                                        // Also while a connection point is chosen: dragged itself it
                                        // snaps to them (review R42.1).
                                        snaps: if se.zero_pick || se.connection_tool || se.connection.is_some() { bodies::snaps(prj, k, (&look, &active), drawn_only).into_iter().map(|(q, _)| q).collect() } else { Vec::new() },
                                        // The arrows of a body only with the tool Move (R36.9); of a
                                        // connection point chosen always (review R41.2: it is only moved).
                                        gizmo: match se.connection {
                                            Some(c) => points.iter().find(|(i, _, _)| *i == c).map(|(_, _, q)| *q),
                                            None => se.bodies.first.filter(|_| !se.zero_pick && se.moving).and_then(|i| bodies::anchor(prj, k, (&look, &active), (&se.row, i))),
                                        },
                                        turn: Some(egui::Id::unique(TURN)),
                                        compact: false,
                                        // The wall and the rail always seen through (R37.15, R37.16), and
                                        // what a body cuts away (R47.12).
                                        see_through: SEEN_THROUGH.iter().copied().chain([bodies::CUT]).collect(),
                                        // Fitted to the device, not to the wall (R38.7).
                                        // and kept while the values change (concept v2 5: view
                                        // and zoom stay), grown only when the model outgrows it.
                                        frame: Some(kept_frame(ui.ctx(), k, mesh.bounds())),
                                        // The connections of the family, each with its point (R39.1, R41.15).
                                        points: points.iter().map(|(_, n, q)| (*q, n.clone())).collect(),
                                        chosen_point: se.connection.and_then(|c| points.iter().position(|(i, _, _)| *i == c)),
                                        orthographic: se.orthographic,
                                        // Dragging the body chosen moves it (concept v2 F8).
                                        chosen_box: se.bodies.first.filter(|_| !se.zero_pick && !se.connection_tool).and_then(|i| bodies::chosen_box(prj, k, (&look, &active), (&se.row, i))),
                                        // What a body cuts away: seen through, its edges dashed (R47.12).
                                        dashed: bodies::cut_boxes(prj, k, (&look, &active), (&se.row, se.bodies.first), se.canvas.context),
                                        // The other bodies chosen (B13.8): their boxes in the colour of the chosen.
                                        reveal: std::mem::take(&mut se.reveal_body).then(|| se.bodies.first.and_then(|i| bodies::chosen_box(prj, k, (&look, &active), (&se.row, i)))).flatten(),
                                        outlined: se.bodies.more.iter().filter_map(|i| bodies::chosen_box(prj, k, (&look, &active), (&se.row, *i))).collect(),
                                        // The grid of the step through the zero point of the value edited (B14.2, R53.10).
                                        grid: se.canvas.grid.then_some(openecraft_canvas::panel_ui::mesh_view::Grid { origin: zero, fixed: se.snap }),
                                    }
                                    }
                                    None => openecraft_canvas::panel_ui::mesh_view::Overlay { turn: Some(egui::Id::unique(TURN)), ..Default::default() },
                                };
                                // The bodies chosen deleted by the keys of the command Delete
                                // (review R39.14), all of them (B13.8): of their own list, or taken
                                // over while a value is edited, left out with the value.
                                let chosen_now = se.chosen_bodies();
                                if let (false, Some(k), false) = (ui.ctx().text_edit_focused(), family_key.as_deref(), chosen_now.is_empty()) {
                                    // Only Del, not Backspace (review R41.5).
                                    if ui.input(openecraft_panes::app::symbol_editor::deletes) {
                                        // Remembered (review R48 B): deleted entirely, not hidden.
                                        let whole = family::del_choice(ui.ctx()) == Some(true);
                                        // Expert (review R50.20): hidden first and asked, by the structure.
                                        if se.expert() && !whole {
                                            se.body_op = bodies::BodyOp::of_all(openecraft_panes::app::symbol_editor::Do::Delete, &chosen_now);
                                        } else if let Some(own) = if whole { bodies::deleted_whole_all(prj, k, &chosen_now) } else { bodies::deleted_all(prj, k, &se.row, &chosen_now) } {
                                            // Hidden with the value edited: said, with Undo (R47.25).
                                            if let (Row::Option(v), false) = (&se.row, whole) {
                                                let list = families::bodies_of(prj, k);
                                                let taken: Vec<usize> = chosen_now.iter().copied().filter(|i| list.get(*i).is_some_and(|b| !bodies::own_body(b, &se.row))).collect();
                                                if let (Some(first), false) = (taken.first().and_then(|i| list.get(*i)), v.starts_with(lay::COUNT_ABOVE)) {
                                                    bodies::hidden_message(ui.ctx(), prj, k, (&first.name, &taken), v);
                                                }
                                            }
                                            edits.push(Edit::Family(Box::new(own)));
                                            se.set_bodies(Vec::new());
                                        }
                                    }
                                }
                                // Delete entirely from the message after Del (review R48 B).
                                if let Some((fk, list)) = ui.ctx().data_mut(|d| d.remove_temp::<(String, Vec<usize>)>(egui::Id::unique(family::DELETE_WHOLE))) {
                                    if let Some(own) = bodies::deleted_whole_all(prj, &fk, &list) {
                                        edits.push(Edit::Family(Box::new(own)));
                                        se.set_bodies(Vec::new());
                                    }
                                }
                                // The keys of the table of the commands, as in 2D (B12), on every body
                                // chosen (B13.8): Ctrl + C, X, V copy, cut and paste (review R48.19),
                                // Ctrl + D, ] and [ duplicate and move up and down (Del is asked
                                // above), Ctrl + A chooses all, Ctrl + Shift + A none.
                                if let (false, Some(k)) = (ui.ctx().text_edit_focused(), family_key.as_deref()) {
                                    use openecraft_panes::app::symbol_editor::{command_key, commands, Do};
                                    let clip = egui::Id::unique(bodies::BODY_CLIP);
                                    let pressed = ui.input(commands::pressed);
                                    let (copy, cut, paste) = (pressed.contains(&Do::Copy), pressed.contains(&Do::Cut), pressed.contains(&Do::Paste));
                                    if pressed.contains(&Do::SelectAll) {
                                        se.set_bodies(bodies::all_drawn(prj, k, drawn_only));
                                        se.connection = None;
                                    } else if ui.input(|i| command_key(i, egui::Key::A, true)) {
                                        se.set_bodies(Vec::new());
                                    }
                                    if let Some(op) = pressed.iter().filter(|w| **w != Do::Delete).find_map(|w| bodies::BodyOp::of_all(*w, &chosen_now)) {
                                        se.body_op = Some(op);
                                    }
                                    let list = families::bodies_of(prj, k);
                                    let copied: Vec<_> = chosen_now.iter().filter_map(|i| list.get(*i).cloned()).collect();
                                    if !copied.is_empty() && (copy || cut) {
                                        ui.ctx().copy_text(bodies::clip_text_all(&copied));
                                        ui.ctx().data_mut(|d| d.insert_temp(clip, copied));
                                        // Cut as Del: of its own list, or left out with the value edited.
                                        if let Some(own) = bodies::deleted_all(prj, k, &se.row, &chosen_now).filter(|_| cut) {
                                            edits.push(Edit::Family(Box::new(own)));
                                            se.set_bodies(Vec::new());
                                        }
                                    } else if paste {
                                        let sent = ui.input(|i| i.events.iter().find_map(|e| if let egui::Event::Paste(t) = e { bodies::from_clip_all(t) } else { None }));
                                        if let Some(list) = sent.or_else(|| ui.ctx().data(|d| d.get_temp::<Vec<openecraft_core::parts::bodies::Body>>(clip))) {
                                            let mut ops: Vec<bodies::BodyOp> = list.into_iter().map(|b| bodies::BodyOp::Paste(Box::new(b))).collect();
                                            se.body_op = if ops.len() == 1 { ops.pop() } else { Some(bodies::BodyOp::Many(ops)) };
                                        }
                                    }
                                    // The arrow keys move the bodies chosen a step (B13.1, as in 2D), along
                                    // the axes that lie most along the screen; Shift: ten steps.
                                    let (right, up) = ui.input(openecraft_panes::app::symbol_editor::arrows);
                                    if (right != 0.0 || up != 0.0) && !chosen_now.is_empty() && !ui.input(|i| i.modifiers.command) {
                                        if let Some((r, u)) = ctx.data(|d| d.get_temp::<([f32; 3], [f32; 3])>(egui::Id::unique(SCREEN_3D))) {
                                            let step = openecraft_parts::step::arrow(ctx.data(|d| d.get_temp::<f32>(egui::Id::unique(STEP_3D))).unwrap_or_else(|| bodies::drag_grid(se.snap, None).0), ui.input(|i| i.modifiers.shift));
                                            let by = openecraft_parts::step::on_screen(r, u, (right * step, up * step));
                                            if let Some(own) = bodies::shifted(prj, k, (&look, &active), (&se.row, se.expert()), &chosen_now, by) {
                                                edits.push(Edit::Family(Box::new(own)));
                                            }
                                        }
                                    }
                                }
                                // The tools of the 3D view by their keys (R36.9).
                                // M takes the tool Move, V or Esc go back to choosing, O: the zero
                                // point, as in 2D (the table of the shell, B13).
                                match ui.input(|i| openecraft_shell::symbol_commands::tool_pressed(&i.events, true)).filter(|_| !ui.ctx().text_edit_focused()) {
                                    Some(KeyTool::Zero) => (se.zero_pick, se.connection_tool) = (!se.zero_pick, false),
                                    Some(t) => (se.moving, se.zero_pick) = (t == KeyTool::Move, false),
                                    None => {}
                                }
                                // View › Fit: the model in the view again, the turn kept.
                                if std::mem::take(&mut se.fit_request) {
                                    if let Some(k) = family_key.as_deref() {
                                        ctx.data_mut(|d| d.remove::<([f32; 3], [f32; 3])>(egui::Id::unique("symbol_editor_frame").with(k)));
                                    }
                                    let turn = egui::Id::unique(TURN);
                                    if let Some((yaw, pitch, _)) = ctx.data(|d| d.get_temp::<(f32, f32, f32)>(turn)) {
                                        ctx.data_mut(|d| d.insert_temp(turn, (yaw, pitch, openecraft_canvas::panel_ui::mesh_view::FIT)));
                                    }
                                    ctx.data_mut(|d| d.insert_temp(turn.with("pan"), [0.0f32; 3]));
                                }
                                let corner = ui.cursor().min;
                                // Review R50.20: the message after Del at the bottom of the drawing area.
                                ui.data_mut(|d| d.insert_temp(egui::Id::unique(family::CANVAS_RECT), egui::Rect::from_min_size(corner, size)));
                                let view = openecraft_canvas::panel_ui::mesh_view::mesh_view_editing(ui, drawn, size, &overlay);
                                if let Some(dir) = view.looking {
                                    ui.data_mut(|d| d.insert_temp(egui::Id::unique(bodies::LOOKING), dir));
                                }
                                // The step the 3D view takes now, for the menu of the grid and the
                                // arrow keys (B14.1), and how the screen lies (B13.1).
                                if view.mm_per_pixel.is_some() {
                                    ui.data_mut(|d| d.insert_temp(egui::Id::unique(STEP_3D), bodies::drag_grid(se.snap, view.mm_per_pixel).0));
                                }
                                if let Some(screen) = view.screen {
                                    ui.data_mut(|d| d.insert_temp(egui::Id::unique(SCREEN_3D), screen));
                                }
                                if moded {
                                    mode_frame(ui, egui::Rect::from_min_size(corner, size));
                                }
                                // The menu of the tool Pick zero point (R38.2): picked on the
                                // model or typed with an offset, over the top left of the view.
                                if let (true, Some(k)) = (se.zero_pick, family_key.as_deref()) {
                                    let value = zero_value(prj, k, &se.row);
                                    if let Some(own) = zero_menu(ctx, corner, prj, (k, value.as_deref()), &mut se.zero_pick) {
                                        edits.push(Edit::Family(Box::new(own)));
                                    }
                                }
                                if !view.drawn {
                                    openecraft_ui::part_editor::mesh_preview(ui, drawn, size);
                                }
                                // What the marks of the model mean, only those used (R39.3):
                                // in the view at its bottom left as in 2D, so that the line of
                                // hints below keeps its place.
                                if made.is_some() {
                                    marks::painted_legend(ui.painter(), egui::Rect::from_min_size(corner, size), &marks::used_in_mesh(drawn), ui.visuals().text_color());
                                }
                                // An arrow of the body chosen dragged (R34.13): moved along its
                                // axis, snapping to the points of the other bodies, else to 1 mm.
                                if let (Some((ray, snapped, _)), Some(k), Some(c)) = (view.point_dragged, family_key.as_deref(), se.connection) {
                                    // The connection point dragged itself (review R42.1: set freely
                                    // as in 2D): onto the point it snaps to, else onto the face
                                    // under the pointer; off the model it stays where it is.
                                    let zero = bodies::shown_zero(prj, k, (&look, &active));
                                    let to = snapped.map(|q| std::array::from_fn(|i| q[i] + zero[i])).or_else(|| bodies::picked(prj, k, (&look, &active), ray, (&row_drawn, how), se.bodies.first).map(|(_, at)| at));
                                    if let Some(own) = to.and_then(|at| dragged_connection(prj, k, c, at, &bodies::condition_of_row(&se.row))) {
                                        edits.push(Edit::Family(Box::new(own)));
                                    }
                                } else if let (Some((axis, mm, going)), Some(k), Some(c)) = (view.moved, family_key.as_deref(), se.connection) {
                                    // A connection point dragged by its arrow (review R41.2), live,
                                    // snapping to the points of the bodies, else to 0.5 mm.
                                    let when = bodies::condition_of_row(&se.row);
                                    if let Some(now) = families::connection_point_with(prj, k, c, &when) {
                                        let start = *se.body_drag.get_or_insert(now);
                                        let zero = bodies::shown_zero(prj, k, (&look, &active));
                                        let targets: Vec<f32> = bodies::snaps(prj, k, (&look, &active), drawn_only).into_iter().map(|(q, _)| q[axis] + zero[axis]).collect();
                                        let mut at = start;
                                        at[axis] = bodies::snap_value(start[axis] + mm, &targets, bodies::drag_grid(se.snap, view.mm_per_pixel).0, bodies::drag_grid(se.snap, view.mm_per_pixel).1);
                                        if at != now {
                                            if let Some(own) = families::connection_moved_with(prj, k, c, Some(at), &when) {
                                                edits.push(Edit::Family(Box::new(own)));
                                            }
                                        }
                                    }
                                    if !going {
                                        se.body_drag = None;
                                    }
                                } else if let (Some((by, going)), Some(k), Some(i)) = (view.body_dragged, family_key.as_deref(), se.bodies.first) {
                                    // The body chosen dragged itself (concept v2 F8): moved in the
                                    // plane of the screen, snapping on each axis; what else is chosen
                                    // moves with it (B13.8).
                                    let (grid, reach) = bodies::drag_grid(se.snap, view.mm_per_pixel);
                                    let moves = bodies::dragged(prj, k, (&look, &active), (&se.row, se.expert()), (i, &se.chosen_bodies()), &mut se.drag_starts, drawn_only, |axis, start, targets| {
                                        if by[axis].abs() < grid / 4.0 { start } else { bodies::snap_value(start + by[axis], targets, grid, reach) }
                                    });
                                    if let Some(own) = bodies::placed(prj, k, (&look, &active), (&se.row, se.expert()), &moves) {
                                        edits.push(Edit::Family(Box::new(own)));
                                    }
                                    if !going {
                                        se.drag_starts.clear();
                                    }
                                } else if let (Some((axis, mm, going)), Some(k), Some(i)) = (view.moved, family_key.as_deref(), se.bodies.first) {
                                    // Dragged by an arrow (R34.13): along its axis, snapping to the
                                    // points of the other bodies, else to the step (B14.1).
                                    let (grid, reach) = bodies::drag_grid(se.snap, view.mm_per_pixel);
                                    let moves = bodies::dragged(prj, k, (&look, &active), (&se.row, se.expert()), (i, &se.chosen_bodies()), &mut se.drag_starts, drawn_only, |a, start, targets| {
                                        if a == axis { bodies::snap_value(start + mm, targets, grid, reach) } else { start }
                                    });
                                    if let Some(own) = bodies::placed(prj, k, (&look, &active), (&se.row, se.expert()), &moves) {
                                        edits.push(Edit::Family(Box::new(own)));
                                    }
                                    if !going {
                                        se.drag_starts.clear();
                                    }
                                } else if (!se.drag_starts.is_empty() || se.body_drag.is_some()) && view.moved.is_none() && view.body_dragged.is_none() {
                                    se.drag_starts.clear();
                                    se.body_drag = None;
                                }
                                // Review R47.9: a right click on the model chooses the body there and
                                // opens its menu, the same as in the structure (R47.10).
                                if let (Some(ray), Some(k)) = (view.secondary, family_key.as_deref()) {
                                    if let Some((i, _)) = bodies::picked(prj, k, (&look, &active), ray, (&row_drawn, how), se.bodies.first) {
                                        // One of those chosen keeps them all chosen for its menu (as in 2D).
                                        if !se.chosen_bodies().contains(&i) {
                                            se.set_bodies(vec![i]);
                                        }
                                        se.connection = None;
                                        // Review R48 M22: the menu opens with the first right click.
                                        if let Some(r) = view.response.as_ref().filter(|r| !r.secondary_clicked()) {
                                            egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(r));
                                        }
                                    }
                                }
                                if let (Some(r), Some(k), Some(i)) = (view.response.as_ref(), family_key.as_deref(), se.bodies.first) {
                                    if let Some(b) = families::bodies_of(prj, k).get(i) {
                                        r.context_menu(|ui| bodies::shared_body_menu(ui, prj, k, (i, b), se.level.rank()));
                                    }
                                }
                                // A click on the model chooses the body there, or sets the zero point.
                                if let Some(i) = view.point.and_then(|n| points.get(n)).map(|(i, _, _)| *i) {
                                    // A connection point clicked (review R41.2): chosen, to be moved.
                                    se.connection = Some(i);
                                    se.set_bodies(Vec::new());
                                    se.left_closed = false;
                                } else if let (Some(ray), Some(k)) = (view.clicked, family_key.as_deref()) {
                                    let hit = bodies::picked(prj, k, (&look, &active), ray, (&row_drawn, how), se.bodies.first);
                                    if se.connection_tool {
                                        // The tool Connection (C): a new connection where the model is clicked.
                                        let zero = bodies::shown_zero(prj, k, (&look, &active));
                                        if let Some(at) = view.snapped.map(|q| std::array::from_fn(|i| q[i] + zero[i])).or(hit.map(|(_, at)| at)) {
                                            edits.push(Edit::AddConnection(next_connection_name(prj, k), Some(at)));
                                        }
                                    } else {
                                    match (view.snapped, hit) {
                                        // Snapped: the point as it is (R34.1), in the coordinates of the bodies.
                                        // Of the value edited, if one is (review R43.7).
                                        (Some(q), _) if se.zero_pick => {
                                            if let Some(f) = families::get(prj, k) {
                                                let zero = bodies::shown_zero(prj, k, (&look, &active));
                                                let mut own = families::editable(f);
                                                let value = zero_value(prj, k, &se.row);
                                                set_zero(prj, &mut own, value.as_deref(), Some(std::array::from_fn(|i| ((q[i] + zero[i]) * 10.0).round() / 10.0)));
                                                edits.push(Edit::Family(Box::new(own)));
                                            }
                                        }
                                        (None, Some((_, at))) if se.zero_pick => {
                                            if let Some(f) = families::get(prj, k) {
                                                let mut own = families::editable(f);
                                                let value = zero_value(prj, k, &se.row);
                                                set_zero(prj, &mut own, value.as_deref(), Some(picked_zero(zero_shown(prj, k, value.as_deref()), at)));
                                                edits.push(Edit::Family(Box::new(own)));
                                            }
                                        }
                                        // A click chooses one, with Ctrl it is added or taken away
                                        // (B13.8, as in 2D); a click beside the model none.
                                        (_, Some((i, _))) => {
                                            se.bodies.click(i, ui.input(|i| i.modifiers.command));
                                            se.connection = None;
                                            se.left_closed = false;
                                        }
                                        (_, None) if !ui.input(|i| i.modifiers.command) => {
                                            se.set_bodies(Vec::new());
                                            se.connection = None;
                                        }
                                        (_, None) => {}
                                    }
                                    }
                                }
                            }
                            None => {
                                let why = match (&se.row, found) {
                                    _ if own_list => tr("No bodies: the model is empty.").to_string(),
                                    (Row::Base, _) => tr("No bodies yet: the 3D model is that of the part of each variant.").to_string(),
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
                            ui.weak(tr(family::HINT_3D));
                        } else if own_list {
                            ui.weak(tr("The model has no bodies: New box, New cylinder or New extrusion in the ribbon's tab 3D add one."));
                        } else {
                            ui.weak(tr("Without bodies the 3D model is that of the part of the variant (of an option: of the part the variant with the option comes to, else of its accessory), without a part model a box of its size. New box, New cylinder or New extrusion in the ribbon's tab 3D make a model of bodies instead, changed per value."));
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
            // Basic (concept v2 0.1): no parameters, only a card that leads to Advanced.
            if se.level == Level::Basic {
                ui.vertical(|ui| {
                    ui.set_width(side.min(260.0));
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.label(RichText::new(tr("Parameters?")).strong());
                        // A family with parameters says so instead of "has none".
                        let has = !os.is_empty() || vs.len() > 1 || matches!(&se.doc, Doc::Family(k) if families::pieces(prj, k).1 > 1);
                        let text = if has {
                            tr("This family has parameters (number of pieces, values): they are shown and edited in the level Advanced.")
                        } else {
                            tr("A simple symbol has none. With parameters (number of pieces, mounting, degree of protection …) a value shows, hides or changes elements: that is the level Advanced.")
                        };
                        ui.add(egui::Label::new(text).wrap());
                        // Review R50.12: the button on a coloured ground.
                        let c = family::expert::cs(ui);
                        if ui.add(egui::Button::new(RichText::new(tr("Switch to Advanced")).color(c.on_fg).strong()).fill(c.on_bg).stroke(egui::Stroke::new(1.0, c.on_fg))).clicked() {
                            edits.push(Edit::Level(Level::Advanced));
                        }
                    });
                });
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
                let se_level_advanced = se.level == Level::Advanced;
                let mut tree = std::mem::replace(&mut se.side_tree, egui_tiles::Tree::empty(egui::Id::unique("symed_side_swap")));
                let mut floating = std::mem::take(&mut se.side_float);
                let pictures = |ui: &mut egui::Ui, se: &mut SymbolEditor, row: Row, part: &str, variant: &str, options: &[String], edited: &Option<UserSymbol>| {
                    ui.horizontal(|ui| {
                        align_pictures(ui);
                        if family {
                            let on = se.row == row && se.view == View::Model;
                            // The model of the family's bodies with the values shown (R33.14),
                            // else that of the part.
                            let mesh = family_mesh(prj, &se.doc, (variant, options), Some(&row));
                            if model_cell(ui, prj, if own_model(prj, &se.doc) { "" } else { part }, mesh.as_ref(), on).clicked() {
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
                                _ if view == shown_view => edited.as_ref(),
                                View::Plan => plan.as_ref().map(|(u, _)| u),
                                _ => schematic.as_ref().map(|(u, _)| u),
                            };
                            if unplaced && u.is_none_or(blank) {
                                continue;
                            }
                            let (mut ghost, (mut own, mut changed)) = match (u, &row) {
                                // The elements repeated per piece without a condition belong to the base form.
                                (Some(u), Row::Base) => {
                                    let like: Vec<_> = u.layers.iter().filter(|l| lay::base_like(l)).cloned().collect();
                                    (Vec::new(), (lay::prims(&u.prims, &like, variant, options).into_owned(), Vec::new()))
                                }
                                (Some(u), _) => match layer_of(u, &row, variant) {
                                    Some(i) => (lay::around(&u.prims, &u.layers, Some(i), variant, options), own_and_changed(u, i)),
                                    None => (Vec::new(), (lay::prims_ruled(&u.prims, &u.layers, variant, options, &u.rules).into_owned(), Vec::new())),
                                },
                                (None, _) => (Vec::new(), (Vec::new(), Vec::new())),
                            };
                            // The number shown in the texts (R33.14), not `{count}`.
                            lay::fill_count(&mut ghost, variant);
                            lay::fill_count(&mut own, variant);
                            lay::fill_count(&mut changed, variant);
                            // The connection points of the row: the common ones and those of its layers.
                            let mut pins: Vec<(P, String)> = u.map(|u| u.pins.iter().map(|x| (x.pos, x.label.clone())).collect()).unwrap_or_default();
                            if let (Some(u), false) = (u, row == Row::Base) {
                                pins.extend(lay::pins(&u.layers, variant, options).iter().map(|x| (x.pos, x.label.clone())));
                            }
                            if thumb(ui, (&ghost, &own, &changed), &pins, se.row == row && se.view == view, view.title()).clicked() {
                                if se.row != row || se.view != view {
                                    se.drawn.first = None;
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
                            let mesh = family_mesh(prj, &se.doc, (variant, options), None);
                            let part = vs.iter().find(|v| v.key == variant).map(|v| v.part.clone()).unwrap_or_default();
                            model_cell(ui, prj, if own_model(prj, &se.doc) { "" } else { &part }, mesh.as_ref(), false).on_hover_text(tr("The default of the parameter as a device shows it"));
                        }
                        for view in [View::Plan, View::Schematic] {
                            if !family && view == View::Plan {
                                continue;
                            }
                            let u = match view {
                                _ if view == shown_view => edited.as_ref(),
                                View::Plan => plan.as_ref().map(|(u, _)| u),
                                _ => schematic.as_ref().map(|(u, _)| u),
                            };
                            let Some(u) = u.filter(|u| !(unplaced && blank(u))) else { continue };
                            let mut all = lay::prims_ruled(&u.prims, &u.layers, variant, options, &u.rules).into_owned();
                            lay::fill_count(&mut all, variant);
                            let mut pins: Vec<(P, String)> = u.pins.iter().map(|x| (x.pos, x.label.clone())).collect();
                            pins.extend(lay::pins(&u.layers, variant, options).iter().map(|x| (x.pos, x.label.clone())));
                            thumb(ui, (&[], &all, &[]), &pins, false, view.title()).on_hover_text(tr("The default of the parameter as a device shows it"));
                        }
                    });
                };
                side_keep(&mut tree, SidePane::Preview, preview_on && se.preview_dock == PreviewDock::Right);
                let mut draw = |ui: &mut egui::Ui, pane: SidePane, se: &mut SymbolEditor| match pane {
                SidePane::Structure | SidePane::Settings => {}
                SidePane::Preview => {
                    let d = shown_drawings((shown_view, unplaced), &edited, (&plan, &schematic));
                    preview_pane(ui, prj, se, (&look, &active_now), (&vs, &os), counted_range, d);
                }
                SidePane::Parameters => {
                // Concept v2 0.1: the pane is the layers in Advanced only (review R45.3).
                let layers_view = se.level == Level::Advanced;
                // A base family (review R38.21): what it hands on to the families built on it.
                if let Some(note) = base_note(prj, &se.doc) {
                    ui.add(egui::Label::new(RichText::new(note).weak()).wrap());
                    ui.add_space(4.0);
                }
                // What is added or deleted (R33.11): a parameter of a kind, or of a symbol
                // without a family a variant or an option as before.
                // The number of pieces from–to: a property of the family of its own, above
                // its parameters (concept v2 0.2).
                if family && se.level != Level::Expert {
                    family::hint_card(ui, se, family::HelpTopic::Layers);
                    if matches!(&se.doc, Doc::Family(k) if families::pieces(prj, k).1 > 1) {
                        family::hint_card(ui, se, family::HelpTopic::Pieces);
                    }
                }
                if let (true, Doc::Family(k)) = (family, &se.doc) {
                    let (min, max) = families::pieces(prj, k);
                    let (mut lo, mut hi) = (min, max);
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(tr("Number of pieces")).strong()).on_hover_text(tr("How many pieces a device of the family can have (the outlets of a socket outlet): each number is a variant; bodies and elements are repeated per piece in their properties"));
                            ui.label(tr("from"));
                            ui.add(egui::DragValue::new(&mut lo).range(1..=99).clamp_existing_to_range(false));
                            ui.label(tr("to"));
                            ui.add(egui::DragValue::new(&mut hi).range(1..=99).clamp_existing_to_range(false));
                            // The number of a new device, once the family has more than one.
                            if let Some((_, (_, _, first))) = counted.as_ref().filter(|_| max > 1) {
                                let mut def = *first;
                                ui.label(tr("Default")).on_hover_text(tr("The number of a new device"));
                                if ui.add(egui::DragValue::new(&mut def).range(min..=max).clamp_existing_to_range(false)).changed() {
                                    if let Some(f) = families::get(prj, k) {
                                        let mut f = families::editable(f);
                                        families::params::edit_count(prj, &mut f, |c| c.default = def.clamp(min, max));
                                        edits.push(Edit::Family(Box::new(f)));
                                    }
                                }
                            }
                            // Side by side is a step named `piece` of each element repeated, in 2D as
                            // in 3D (review R55.14): no switch of its own.
                        });
                        // Review R48 M7: what is drawn from two pieces on (the count mark) on a
                        // layer of its own, also in Advanced.
                        // A condition on the number is a rule (B3.8, R53.14): Expert only.
                        if max > 1 && se.view.drawing().is_some() && se.level.offers(openecraft_core::families::schema::Context::Rule) {
                            let key = format!("{}1", lay::COUNT_ABOVE);
                            let on = se.row == Row::Option(key.clone());
                            if ui.selectable_label(on, tr("From 2 pieces")).on_hover_text(tr("Draws what is shown from two pieces on, such as the count mark, on a layer of its own")).clicked() {
                                if on {
                                    se.row = Row::Base;
                                } else {
                                    edits.push(Edit::CountLayer(1));
                                }
                            }
                        }
                        // A property of the family (Mock 43), without pictures (concept v3 F21).
                        ui.label(RichText::new(tr("property of the family")).weak().small());
                    });
                    if (lo, hi) != (min, max) {
                        edits.push(Edit::Pieces(lo, hi.max(lo)));
                    }
                    ui.add_space(4.0);
                }
                ui.horizontal_wrapped(|ui| {
                    family::help_button(ui, se, family::HelpTopic::Layers);
                    if family {
                        ui.menu_button(tr("New parameter"), |ui| {
                            for kind in NewParameter::ALL.into_iter().filter(|k| *k != NewParameter::Count) {
                                if ui.button(tr(kind.title())).on_hover_text(tr(kind.hint())).clicked() {
                                    se.new_parameter = Some(family::parameter_draft(kind));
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
                    // The values shown in every level (B15.2, B21.10; reviews R54.2, R54.4,
                    // R54.5): one under the other, the list grows downwards and scrolls.
                    if let Doc::Family(k) = se.doc.clone() {
                        let expert = se.expert();
                        let SymbolEditor { preview_values, expert: x, preview, look: shown_variant, row, .. } = se;
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            match family::shown_values(ui, prj, &k, (&vs, &os), (&look, &active_now), counted_range, preview_values, expert.then_some(&mut x.faded)) {
                                Some(family::Shown::Defaults) => preview.pieces = None,
                                Some(family::Shown::Count(n)) => preview.pieces = Some(n),
                                Some(family::Shown::Variant(v)) => {
                                    // As a click on the card of the variant, also when one is edited.
                                    if matches!(row, Row::Variant(_)) {
                                        *row = Row::Variant(v.clone());
                                    }
                                    *shown_variant = v;
                                }
                                None => {}
                            }
                        });
                        ui.add_space(4.0);
                    }
                    // The pictures of all cards start at the same place (R36.1).
                    let left = ui.max_rect().left() + INDENT as f32 + 8.0;
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique(PICTURES_LEFT), left));
                    let family_key = match &se.doc {
                        Doc::Family(k) => Some(k.clone()),
                        _ => None,
                    };
                    // The pictures of the cards show the base configuration with the value of
                    // the card (R37.12); a click on a card edits that value.
                    let (base_look, base) = configuration(prj, &se.doc, &Row::Base, (&vs, &os), &se.look);
                    // The base form (concept v2 3.1): what every value is drawn over, the
                    // last card in every level (concept v3 F15).
                    let base_count = family::layer_counts(prj, &se.doc, edited.as_ref(), "");
                    let base_card = |ui: &mut egui::Ui, se: &mut SymbolEditor| {
                        let width = family::card_width(ui);
                        // The elements repeated per piece without a condition are the base form too.
                        let base_on = se.row == Row::Base || matches!(&se.row, Row::Option(k) if edited.as_ref().is_some_and(|u| u.layers.iter().any(|l| &l.key == k && lay::base_like(l))));
                        let (card_resp, ()) = card_with(ui, base_on, width, |ui| {
                            ui.horizontal(|ui| {
                                let text = if base_on { RichText::new(tr("Base form")).strong() } else { RichText::new(tr("Base form")) };
                                ui.label(text).on_hover_text(tr("What every device of the family shows; the values of the parameters are drawn over it"));
                            });
                            ui.label(RichText::new(tr_fmt!("applies always · {}", family::counts_text(base_count))).weak().small());
                            pictures(ui, se, Row::Base, "", &base_look, &base, &edited);
                        });
                        // The settings in the menu of the card (R38.15).
                        card_resp.container_context_menu(|ui| {
                            if ui.button(tr("Settings")).on_hover_text(tr("Settings of the family and of the symbol")).clicked() {
                                se.row = Row::Base;
                                se.props = true;
                                se.drawn.first = None;
                                ui.close();
                            }
                        });
                        if card_resp.clicked() && se.row != Row::Base {
                            se.row = Row::Base;
                            se.drawn.first = None;
                        }
                    };
                    // Expert (review R49, Mock R48-1): the parameters as variables, the one
                    // overview of the rules, at the bottom the base form with its three
                    // pictures (a click shows that view).
                    if let (Level::Expert, Doc::Family(k)) = (se.level, se.doc.clone()) {
                        if ui.button(tr("Overview of the rules")).on_hover_text(tr("All rules of the family in one place, as program text or as a table, with their hints")).clicked() {
                            se.expert.overview = true;
                        }
                        ui.add_space(4.0);
                        family::expert::parameter_table(ui, prj, &k, se);
                        ui.add_space(8.0);
                        ui.separator();
                        family::expert::base_form_note(ui);
                        base_card(ui, se);
                        return;
                    }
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
                                let width = family::card_width(ui);
                                // The parameter as a whole: dragged onto another or moved by
                                // its arrows (R36.1).
                                let (_, dropped) = ui.dnd_drop_zone::<OptionDrag, ()>(egui::Frame::NONE, |ui| {
                                let (head, ()) = head_card(ui, width, |ui| {
                                    ui.horizontal(|ui| {
                                        if ui.add(egui::Button::new(if open { "⏷" } else { "▶" }).small().frame(false)).on_hover_text(tr("Show or hide the values of the parameter")).clicked() {
                                            ui.data_mut(|d| d.insert_temp(id, !open));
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
                                        // The grip right of the arrows (review R39.6).
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if own {
                                                ui.dnd_drag_source(ui.scope_id().with(("symed_drag_parameter", &folder)), OptionDrag { key: o.key.clone(), parameter: true }, |ui| {
                                                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                                    icons::paint(ui.painter(), r, Icon::Grip, ui.visuals().weak_text_color());
                                                })
                                                .response
                                                .on_hover_text(tr("Drag to change the order of the parameters: the parameter goes with all its values"));
                                            }
                                            parameter_arrows(ui, &os, n, &o.key, &mut edits);
                                        });
                                    });
                                    // The kind and the default in grey under the name (R33.11),
                                    // on a line of their own, wrapped, never cut (R38.19).
                                    let what = match kind {
                                        families::ChoiceKind::Exactly => tr_fmt!("exactly one · default: {}", default_name),
                                        families::ChoiceKind::AtMost => tr_fmt!("at most one · default: {}", default_name),
                                        families::ChoiceKind::Together => tr("each yes or no").to_string(),
                                    };
                                    head_note(ui, what);
                                    // The pictures of the default (R34.2), set in like the values.
                                    if kind != families::ChoiceKind::Together {
                                        egui::Frame::NONE.inner_margin(egui::Margin { left: INDENT, ..Default::default() }).show(ui, |ui| still(ui, se, &base_look, &base, &edited));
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
                                                    let f = family::with_kind(f, &os, &folder, now, &d);
                                                    edits.push(Edit::Family(Box::new(f)));
                                                }
                                            });
                                        }
                                    }
                                });
                                // Review R41.13: the parameter with all its values deleted by a
                                // right click on its head too.
                                // The menu of the head (O40): rename, its kind, a value more.
                                head.container_context_menu(|ui| {
                                    ui.label(RichText::new(families::translated(&folder)).strong());
                                    ui.separator();
                                    if ui.add_enabled(own, egui::Button::new(tr("Rename"))).clicked() {
                                        se.renaming = Some((Row::Option(format!("group:{folder}")), families::translated(&folder), true));
                                        ui.close();
                                    }
                                    if let Some(f) = family_key.as_deref().and_then(|k| families::get(prj, k)).filter(|_| own) {
                                        ui.menu_button(tr("Kind"), |ui| {
                                            for k in kinds_offered(kind) {
                                                let name = match k {
                                                    families::ChoiceKind::Exactly => tr("Exactly one"),
                                                    families::ChoiceKind::AtMost => tr("At most one"),
                                                    families::ChoiceKind::Together => tr("Each yes or no"),
                                                };
                                                if ui.selectable_label(k == kind, name).clicked() && k != kind {
                                                    edits.push(Edit::Family(Box::new(family::with_kind(f, &os, &folder, k, &default))));
                                                    ui.close();
                                                }
                                            }
                                        });
                                    }
                                    if ui.add_enabled(own, egui::Button::new(tr("A value more"))).clicked() {
                                        edits.push(Edit::AddValue(folder.clone()));
                                        ui.close();
                                    }
                                    ui.separator();
                                    if ui.add_enabled(own, egui::Button::new(tr("Delete parameter"))).on_hover_text(tr("Delete the parameter with all its values")).clicked() {
                                        edits.push(Edit::RemoveGroup(folder.clone()));
                                        ui.close();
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
                        let (_, dropped) = ui.dnd_drop_zone::<OptionDrag, ()>(egui::Frame::NONE.inner_margin(egui::Margin { left: indent, ..Default::default() }), |ui| {
                            let width = family::card_width(ui);
                            let (card_resp, ()) = card_with(ui, se.row == row, width, |ui| {
                                ui.horizontal(|ui| {
                                    if name_field(ui, se, &row, &o.name, !o.inherited, &mut edits) {
                                        se.row = row.clone();
                                        se.drawn.first = None;
                                    }
                                    if family_key.as_deref().is_some_and(|k| kind != families::ChoiceKind::Together && families::default_of(prj, k, &o.group) == o.key) {
                                        ui.weak(tr("default"));
                                    }
                                    // The settings in the menu of the card (R38.15).
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if !o.inherited {
                                            // A yes/no is a parameter of its own: it is moved among the parameters (R36.1).
                                            let alone = o.group.is_empty() && family_key.is_some();
                                            ui.dnd_drag_source(ui.scope_id().with(("symed_drag_option", &o.key)), OptionDrag { key: o.key.clone(), parameter: alone }, |ui| {
                                                let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                                icons::paint(ui.painter(), r, Icon::Grip, ui.visuals().weak_text_color());
                                            })
                                            .response
                                            .on_hover_text(if alone { tr("Drag to change the order of the parameters: the parameter goes with all its values") } else { tr("Drag to change the order (inside its parameter): values above win where they change the same") });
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
                                // What the layer holds (Mock 44): its elements and changes.
                                ui.label(RichText::new(family::counts_text(family::layer_counts(prj, &se.doc, edited.as_ref(), &o.key))).weak().small());
                                if family::without_effect(prj, &se.doc, edited.as_ref(), &o.key) {
                                    ui.label(RichText::new(tr("No effect yet: nothing is drawn, changed or hidden with this value")).color(ui.visuals().warn_fg_color).small());
                                }
                                // Its pictures: the base configuration with this value (R37.12).
                                let (over, with) = configuration(prj, &se.doc, &row, (&vs, &os), &se.look);
                                let part = option_part(prj, &se.doc, o, &over);
                                pictures(ui, se, row.clone(), &part, &over, &with, &edited);
                            });
                            // A value alone is deleted by its menu (R34.4).
                            // The menu of the value (O39): draw for it, rename, the default,
                            // when it is offered, its place, delete.
                            card_resp.container_context_menu(|ui| {
                                ui.label(RichText::new(&o.name).strong());
                                ui.separator();
                                if layers_view && ui.button(tr("Draw for this value")).on_hover_text(tr("Edits the layer of the value: what is drawn then applies only with it")).clicked() {
                                    se.row = row.clone();
                                    se.drawn.first = None;
                                    ui.close();
                                }
                                if ui.add_enabled(!o.inherited, egui::Button::new(tr("Rename"))).clicked() {
                                    se.renaming = Some((row.clone(), o.name.clone(), true));
                                    ui.close();
                                }
                                if let Some(f) = family_key.as_deref().filter(|_| kind != families::ChoiceKind::Together && !o.group.is_empty()).and_then(|k| families::get(prj, k).map(|f| (k, f))) {
                                    let is_default = families::default_of(prj, f.0, &o.group) == o.key;
                                    if ui.add_enabled(!is_default, egui::Button::new(tr("As default"))).on_hover_text(tr("The value taken when none of the parameter is chosen")).clicked() {
                                        edits.push(Edit::Family(Box::new(family::with_kind(f.1, &os, &o.group, kind, &o.key))));
                                        ui.close();
                                    }
                                }
                                if ui.button(tr("Available when…")).on_hover_text(tr("Settings of the value: name, kind, mark, accessory, the variants it fits")).clicked() {
                                    se.row = row.clone();
                                    se.props = true;
                                    se.drawn.first = None;
                                    ui.close();
                                }
                                if ui.add_enabled(can_move(&os, n, true), egui::Button::new(tr("Move up"))).clicked() {
                                    edits.push(Edit::MoveOption(o.key.clone(), true));
                                    ui.close();
                                }
                                if ui.add_enabled(can_move(&os, n, false), egui::Button::new(tr("Move down"))).clicked() {
                                    edits.push(Edit::MoveOption(o.key.clone(), false));
                                    ui.close();
                                }
                                ui.separator();
                                if ui.add_enabled(!o.inherited, egui::Button::new(tr("Delete value"))).on_hover_text(tr("Deletes this value with its layers; the other values of the parameter stay")).clicked() {
                                    edits.push(Edit::Remove(row.clone()));
                                    ui.close();
                                }
                            });
                            if card_resp.clicked() && se.row != row {
                                se.row = row.clone();
                                se.drawn.first = None;
                                // Expert (F14): the card opens the settings of the value, no layer.
                                se.props |= !layers_view;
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
                    // The number is set above the list (review R43.5: no folder of its own,
                    // the offsets are in the properties of each element and body).
                    // Review R48 M8: the one variant of a family is no parameter of it.
                    if counted.is_some() {
                    } else if vs.len() > 1 || (!family && !vs.is_empty()) {
                        // The variants of a family without a number: a choice of exactly one,
                        // the first one the default; the one shown is chosen by its button.
                        let width = family::card_width(ui);
                        head_card(ui, width, |ui| {
                            ui.horizontal(|ui| {
                                ui.strong(tr("Variant"));
                                if icons::button(ui, Icon::Plus, tr("A variant more")).clicked() {
                                    edits.push(Edit::AddVariant);
                                }
                            });
                            let first = vs.first().map(|v| v.name.clone()).unwrap_or_default();
                            head_note(ui, tr_fmt!("exactly one · default: {}", first));
                        });
                        for (i, v) in vs.iter().enumerate().rev() {
                            let row = Row::Variant(v.key.clone());
                            let (_, dropped) = ui.dnd_drop_zone::<String, ()>(egui::Frame::NONE.inner_margin(egui::Margin { left: INDENT, ..Default::default() }), |ui| {
                                let width = family::card_width(ui);
                                let (card_resp, ()) = card_with(ui, se.row == row, width, |ui| {
                                    ui.horizontal(|ui| {
                                        if name_field(ui, se, &row, &v.name, !v.inherited, &mut edits) {
                                            se.row = row.clone();
                                            se.look = v.key.clone();
                                            se.drawn.first = None;
                                        }
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if !v.inherited {
                                                ui.dnd_drag_source(ui.scope_id().with(("symed_drag", &v.key)), v.key.clone(), |ui| {
                                                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                                    icons::paint(ui.painter(), r, Icon::Grip, ui.visuals().weak_text_color());
                                                })
                                                .response
                                                .on_hover_text(tr("Drag to change the order"));
                                            }
                                            if ui.add_enabled(!v.inherited && i > 0, egui::Button::new("⏷").small()).on_hover_text(tr("Move down")).clicked() {
                                                edits.push(Edit::Move(v.key.clone(), false));
                                            }
                                            if ui.add_enabled(!v.inherited && i + 1 < vs.len(), egui::Button::new("⏶").small()).on_hover_text(tr("Move up")).clicked() {
                                                edits.push(Edit::Move(v.key.clone(), true));
                                            }
                                        });
                                    });
                                    let (_, fitting) = configuration(prj, &se.doc, &row, (&vs, &os), &se.look);
                                    pictures(ui, se, row.clone(), &v.part, &v.key, &fitting, &edited);
                                });
                                // The settings in the menu of the card (R38.15).
                                card_resp.container_context_menu(|ui| {
                                    if ui.button(tr("Settings")).on_hover_text(tr("Settings of the variant: name, part, what it inherits from")).clicked() {
                                        se.row = row.clone();
                                        se.look = v.key.clone();
                                        se.props = true;
                                        se.drawn.first = None;
                                        ui.close();
                                    }
                                });
                                if card_resp.clicked() && se.row != row {
                                    se.row = row.clone();
                                    se.look = v.key.clone();
                                    se.drawn.first = None;
                                }
                            });
                            if let Some(k) = dropped.filter(|k| **k != v.key) {
                                edits.push(Edit::MoveTo(k.to_string(), i));
                            }
                        }
                    }
                    // Under all values, which are drawn over it from below to the top
                    // (concept v3 F15).
                    ui.add_space(8.0);
                    ui.separator();
                    base_card(ui, se);
                });
                }
                };
                // The panes in their tabs, to be dragged into other places of the panel,
                // split or floated (the pane menu of a tab bar).
                let mut request = {
                    let mut pane_draw = |ui: &mut egui::Ui, pane: SidePane| draw(ui, pane, &mut *se);
                    let mut behavior = SideTabs { draw: &mut pane_draw, request: None, floating: false, layers: se_level_advanced };
                    let height = ui.available_height().max(200.0);
                    ui.allocate_ui(vec2(side, height), |ui| tree_ui(ui, &mut tree, &mut behavior));
                    behavior.request
                };
                // Floating panes: windows inside the editor, docked back by a button.
                let mut dock_back = None;
                for (n, pane) in floating.iter().copied().enumerate() {
                    let mut open = true;
                    let at = ui.max_rect().left_top() + vec2(-380.0, 40.0 + 30.0 * n as f32);
                    egui::Window::new(tr(pane.title())).id(egui::Id::unique(("symed_float", n))).open(&mut open).collapsible(false).order(egui::Order::Foreground).default_pos(at).default_size(vec2(340.0, 560.0)).max_width(520.0).resizable(true).show(&ctx, |ui| {
                        if icons::text_button(ui, Icon::Panes, tr("Dock")).on_hover_text(tr("Back into the panel at the right")).clicked() {
                            dock_back = Some(pane);
                        }
                        ui.separator();
                        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| draw(ui, pane, &mut *se));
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
            // Without a title bar of its own: its tab is the bar, with the menu that docks
            // or closes it (R37.8); dragged by the tab, sized at its edges.
            let mut request = None;
            egui::Window::new(tr("Further views")).id(egui::Id::unique("symed_preview_window")).title_bar(false).resizable(true).default_size(vec2(320.0, 520.0)).min_width(200.0).min_height(240.0).order(egui::Order::Foreground).default_pos(ctx.content_rect().right_top() + vec2(-360.0, 160.0)).show(ctx, |ui| {
                let mut tree = lone_tree(SidePane::Preview, "symed_lone_float");
                let d = shown_drawings((shown_view, unplaced), &edited, (&plan, &schematic));
                let mut draw = |ui: &mut egui::Ui, _: SidePane| preview_pane(ui, prj, se, (&look, &active_now), (&vs, &os), counted_range, d);
                let mut behavior = SideTabs { draw: &mut draw, request: None, floating: true, layers: false };
                let size = ui.available_size().max(vec2(200.0, 240.0));
                ui.allocate_ui(size, |ui| tree_ui(ui, &mut tree, &mut behavior));
                request = behavior.request;
            });
            if let Some(r) = request {
                preview_request(se, &r);
            }
        }
        family::new_parameter_dialog(ctx, se, &mut edits);
        family::new_entry_dialog(ctx, prj, se, &mut edits);
        // The windows of the level Expert (review R49: Mock R48-3, 5, 8).
        if let Doc::Family(k) = se.doc.clone() {
            let values = family::rule_values(prj, &k, se, &look, &active_now);
            family::expert::rule_window(ctx, prj, &k, &values, &mut se.expert, &mut edits);
            family::expert::overview_window(ctx, prj, &k, se);
            family::expert::level_dialog(ctx, prj, &k, &mut se.expert, &mut edits);
        }
        if se.help {
            let mut open = true;
            help_window(ctx, &mut open, &mut se.help_topic, se.level);
            se.help = open;
        }
        // ------------------------------------------------ apply
        if let (Some((orig, _)), Some(u)) = (&current, &edited) {
            if u != orig {
                // A family's drawing is edited as it is shown and written back at one place
                // (S10: with its rules, `family::apply_family`).
                match (se.doc.clone(), se.view.drawing()) {
                    (Doc::Family(k), Some(which)) => {
                        let _ = family::apply_family(prj, se, &k, Edit::Drawing(which, Box::new(u.clone())));
                    }
                    _ => {
                        if let Some(x) = prj.symbols.iter_mut().find(|x| x.key == u.key) {
                            *x = u.clone();
                        }
                    }
                }
            }
        }
        // A preset saved in the menu Values of the preview (Mock 27, review R44.15).
        // A body changed with a value from its menu (Mock e29): that value edited.
        if let Some(r) = ctx.data_mut(|d| { let id = egui::Id::unique(bodies::ROW_REQUEST); let r = d.get_temp::<Row>(id); d.remove::<Row>(id); r }) {
            se.row = r;
        }
        if let Some(l) = ctx.data_mut(|d| { let id = egui::Id::unique(family::LEVEL_REQUEST); let l = d.get_temp::<Level>(id); d.remove::<Level>(id); l }) {
            edits.push(Edit::Level(l));
        }
        if let Some(f) = ctx.data_mut(|d| { let id = egui::Id::unique(family::PRESET_SAVED); let f = d.get_temp::<openecraft_core::model::families::DeviceFamily>(id); d.remove::<openecraft_core::model::families::DeviceFamily>(id); f }) {
            edits.push(Edit::Family(Box::new(f)));
        }
        let mut step = None;
        for e in edits {
            let note = family::toast_of(prj, &se.doc, &e);
            step = family::step_name(&se.doc, &e).or(step);
            match apply(prj, se, e) {
                // B17.4: what could not be done is said where it was asked, in the one form.
                Err(m) => family::message(ctx, openecraft_core::issue::Severity::Error, m, false),
                Ok(()) => {
                    if let Some(t) = note {
                        family::toast(ctx, t, true);
                    }
                }
            }
        }
        if let Some(command) = step {
            self.library.name_step(command);
        }
        // Mock 32, part 3 (review R47.25): the hints on the drawing area; a click chooses.
        let hints = if self.symed.row == Row::Family { Vec::new() } else { family::canvas_hints(&self.library.prj, &self.symed.doc, self.symed.view) };
        if let Some(c) = family::hints_ui(ctx, &hints) {
            self.symed.set_selection(Vec::new());
            self.symed.connection = Some(c);
        }
        // Review R48 M2: Undo of the message undoes at once, whatever else this frame asked.
        if family::toast_ui(ctx) && self.library.can_undo() {
            self.library.undo();
            self.symed.set_selection(Vec::new());
            self.symed.ghost_pick = None;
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
            Some(Action::Adopt(doc)) => match self.adopt_doc(&doc) {
                Ok(()) => family::toast(ctx, tr("Taken into the project").to_string(), false),
                Err(e) => family::message(ctx, openecraft_core::issue::Severity::Error, e, false),
            },
            Some(Action::Place(doc)) => match self.adopt_doc(&doc) {
                Ok(()) => {
                    self.symed.place_after = Some(doc);
                    // Unsaved changes: asked first, placed once the editor is closed.
                    if self.library.unsaved() {
                        self.symed.closing = true;
                    } else {
                        self.symed.open = false;
                        self.place_after_editor(ctx);
                    }
                }
                Err(e) => family::message(ctx, openecraft_core::issue::Severity::Error, e, false),
            },
            Some(Action::FromProject(doc)) => {
                self.library.name_step("take_from_project");
                match &doc {
                    Doc::Family(k) => {
                        families::library::adopt(&mut self.library.prj, &self.session.prj, k);
                    }
                    Doc::Symbol(k) => {
                        self.symbol_from_project(k);
                    }
                    Doc::None => {}
                }
                self.symed.doc = doc;
                self.symed.row = Row::Base;
            }
            Some(Action::Save) => {
                self.library.save(&self.session.prj);
                self.write_back_symbols(ctx);
                family::toast(ctx, tr("Library saved").to_string(), false);
            }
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
                self.symed.drawn.first = None;
            }
            Some(Action::Answer(replace)) => {
                let keys: Vec<String> = self.library.asking.iter().flatten().map(|(k, _)| k.clone()).collect();
                self.library.answer(replace);
                // The devices of the open project are drawn with the new version.
                if replace {
                    let lib = &self.library.prj;
                    match super::edit_step(&mut self.session, "replace_family", |prj| Ok(keys.iter().map(|k| installation::replace_family(prj, lib, k)).sum::<usize>())) {
                        Ok(n) => family::toast(ctx, tr_fmt!("Saved; {} devices of the project drawn anew", n), false),
                        Err(e) => family::message(ctx, openecraft_core::issue::Severity::Warning, e, false),
                    }
                }
            }
            None => {}
        }
        let busy = self.symed.busy();
        self.library.note_change(busy);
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

/// The menu of the tool Pick zero point (review R38.2) over the 3D view at `corner`: what
/// a click on the model does, the zero point of family `k` typed as x, y, z with its
/// offset, back to 0 and the tool left (`picking`). Gives the family changed.
fn zero_menu(ctx: &egui::Context, corner: egui::Pos2, prj: &openecraft_core::model::Project, (k, value): (&str, Option<&str>), picking: &mut bool) -> Option<openecraft_core::model::families::DeviceFamily> {
    let f = families::get(prj, k)?;
    let mut zero = zero_shown(prj, k, value);
    let own_one = value.is_some_and(|v| families::zero_layers(prj, k).iter().any(|z| z.when == [v.to_string()]));
    let mut changed = false;
    let mut reset = false;
    egui::Area::new(egui::Id::unique("symed_zero_menu")).order(egui::Order::Foreground).fixed_pos(corner + vec2(8.0, 8.0)).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_max_width(260.0);
            ui.horizontal(|ui| {
                ui.strong(tr("Zero point"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::button(ui, Icon::Close, tr("Leave the tool (Esc)")).clicked() {
                        *picking = false;
                    }
                });
            });
            // Of the value edited (review R43.7): only with it, the base form keeps its own.
            if let Some(v) = value {
                let name = families::options(prj, k).into_iter().find(|(_, o)| o.key == v).map_or_else(|| v.to_string(), |(f, o)| families::name_of(f, &o.name));
                ui.add(egui::Label::new(RichText::new(if own_one { tr_fmt!("Only with {}: a zero point of its own", name) } else { tr_fmt!("Only with {}: the zero point of the base form so far; a click gives the value one of its own", name) }).small()).wrap());
            }
            ui.add(egui::Label::new(RichText::new(tr("Click on the model: near a corner, the middle of an edge or of a face it snaps there (a ring shows the point). Or type where it lies, from the zero point so far:")).weak().small()).wrap());
            ui.horizontal(|ui| {
                for (v, axis) in zero.iter_mut().zip(["x ", "y ", "z "]) {
                    changed |= ui.add(egui::DragValue::new(v).speed(0.25).max_decimals(1).prefix(axis).suffix(" mm")).changed();
                }
            });
            ui.add(egui::Label::new(RichText::new(tr("x to the right, y up, z out of the wall; it sits at the face of the wall and sets where the device lies in it")).weak().small()).wrap());
            ui.horizontal(|ui| {
                if ui.add_enabled(if value.is_some() { own_one } else { zero != [0.0; 3] }, egui::Button::new(tr("Reset"))).on_hover_text(if value.is_some() { tr("The value takes the zero point of the base form again") } else { tr("The zero point at the origin of the bodies") }).clicked() {
                    zero = [0.0; 3];
                    changed = true;
                    reset = true;
                }
                if ui.button(tr("Done")).clicked() {
                    *picking = false;
                }
            });
        });
    });
    changed.then(|| {
        let mut own = families::editable(f);
        set_zero(prj, &mut own, value, (!reset || value.is_none()).then_some(zero));
        own
    })
}

/// A drawing as `family::drawing` gives it, with whether the project has it already.
/// What a folder head says of its parameter in grey (kind, default; R33.11), on a line of
/// its own under the name, wrapped and never cut (review R38.19).
fn head_note(ui: &mut egui::Ui, what: impl Into<String>) {
    egui::Frame::NONE.inner_margin(egui::Margin { left: INDENT, ..Default::default() }).show(ui, |ui| {
        ui.add(egui::Label::new(RichText::new(what.into()).weak()).wrap());
    });
}

type StoredDrawing = Option<(UserSymbol, bool)>;

/// The variant or number the drawing area shows in every level: the number of the list
/// "Shown values" while the base form, an element repeated per piece (`base_like_row`) or
/// an element of a layer of the number is edited (reviews R51.14, R52, R54.2), else `look`.
fn shown_look(prj: &openecraft_core::model::Project, se: &SymbolEditor, base_like_row: bool, look: String) -> String {
    match (&se.doc, se.preview.pieces) {
        (Doc::Family(k), Some(n)) if families::count_range(prj, k).is_some() && (se.row == Row::Base || base_like_row || matches!(&se.row, Row::Option(o) if lay::count_above(o).is_some())) => n.to_string(),
        _ => look,
    }
}

/// The installation plan symbol and the schematic symbol as they are shown: the one edited
/// in view `view` as it is edited (`edited`), the other one as stored.
/// `unplaced`: of a base family that is not placed, the drawings with nothing on them are
/// left out (review R38.21).
fn shown_drawings<'a>((view, unplaced): (View, bool), edited: &'a Option<UserSymbol>, (plan, schematic): (&'a StoredDrawing, &'a StoredDrawing)) -> [Option<&'a UserSymbol>; 2] {
    [View::Plan, View::Schematic].map(|v| match v {
        _ if v == view => edited.as_ref(),
        View::Plan => plan.as_ref().map(|(u, _)| u),
        _ => schematic.as_ref().map(|(u, _)| u),
    }.filter(|u| !(unplaced && blank(u))))
}

/// What the pane Parameters says of a base family that is not placed (review R38.21):
/// the families built on it take over its parameters and its 3D model.
fn base_note(prj: &openecraft_core::model::Project, doc: &Doc) -> Option<String> {
    let Doc::Family(k) = doc else { return None };
    if families::placeable(prj, k) || !families::is_base(prj, k) {
        return None;
    }
    let built: Vec<String> = families::all(prj).into_iter().filter(|f| f.parent == *k && f.key != *k).map(families::title).collect();
    Some(tr_fmt!("A base family, not placed itself: the families built on it ({}) take over its parameters and the bodies of its 3D model. Its drawings are not shown here; each family built on it has its own.", built.join(", ")))
}

/// Whether nothing is drawn on drawing `u`: no element, no connection point, on no layer.
fn blank(u: &UserSymbol) -> bool {
    u.prims.is_empty() && u.pins.is_empty() && u.layers.iter().all(|l| l.prims.is_empty() && l.pins.is_empty())
}

/// The bar over the drawing area that says which layer is edited (concept v2 0.1, 0.10:
/// violet, not to be overlooked): "Layer: IP55 · new elements and changes apply only with
/// IP55" with "Switch ⏷" and "To the base form"; over the base form a paler bar "Layer: Base
/// form · applies always" with "Choose layer ⏷" (Mock 10). Expert has no layers (concept
/// v3 F14): only a line with the condition of what is chosen. Basic shows none. Gives whether a layer is edited (the drawing area gets a violet frame then).
/// The short form of the values shown over the drawing area in every level (B15.2, review
/// R54.4): what differs from the base configuration `base`, a click opens the tab
/// Parameters with the list "Shown values".
fn shown_line(ui: &mut egui::Ui, se: &mut SymbolEditor, (active, base): (&[String], &[String]), os: &[Member]) {
    if !matches!(se.doc, Doc::Family(_)) {
        return;
    }
    let Some(text) = family::shown_summary(os, active, base, se.preview.pieces) else { return };
    if ui.link(RichText::new(tr_fmt!("Shown: {}", text)).weak()).on_hover_text(tr("The values the drawing area and the preview show: chosen in the tab Parameters under Shown values; only a view, nothing changes")).clicked() {
        se.side_tree.make_active(|_, t| matches!(t, egui_tiles::Tile::Pane(SidePane::Parameters)));
    }
}

fn mode_bar(ui: &mut egui::Ui, se: &mut SymbolEditor, (vs, os): (&[Member], &[Member]), named: Option<String>, base: bool, condition: Option<String>) -> bool {
    if se.level == Level::Basic {
        return false;
    }
    // Expert has no layers (concept v3 F14): at most a line with the condition of what is
    // chosen.
    if se.expert() {
        if let Some(c) = &condition {
            ui.label(RichText::new(tr_fmt!("Condition: {}", c)).color(marks::ink(marks::MODE))).on_hover_text(tr("The condition of what is chosen: all its terms hold"));
        }
        se.row_name = None;
        return false;
    }
    let what = named.or_else(|| row_title(&se.row, (vs, os))).filter(|_| !base);
    se.row_name = what.clone();
    let violet = marks::ink(marks::MODE);
    let edited = what.is_some();
    let layers = |ui: &mut egui::Ui, se: &mut SymbolEditor| {
        if ui.button(tr("Base form")).clicked() {
            se.row = Row::Base;
            se.set_selection(Vec::new());
            se.set_bodies(Vec::new());
            ui.close();
        }
        for m in os.iter().filter(|m| lay::count_above(&m.key).is_none()) {
            let name = if m.name.is_empty() { m.key.clone() } else { m.name.clone() };
            if ui.selectable_label(se.row == Row::Option(m.key.clone()), name).clicked() {
                se.row = Row::Option(m.key.clone());
                se.set_selection(Vec::new());
                se.set_bodies(Vec::new());
                ui.close();
            }
        }
    };
    let fill = if edited { violet.gamma_multiply(0.22) } else { violet.gamma_multiply(0.08) };
    let stroke = egui::Stroke::new(1.0, if edited { violet } else { violet.gamma_multiply(0.5) });
    egui::Frame::NONE.fill(fill).stroke(stroke).corner_radius(3.0).inner_margin(egui::Margin::symmetric(8, 3)).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            match &what {
                Some(what) => {
                    ui.label(RichText::new(tr_fmt!("Layer: {}", what)).strong().color(violet));
                    ui.label(tr_fmt!("New elements and changes apply only with {}", what));
                    ui.menu_button(tr("Switch ⏷"), |ui| layers(ui, se)).response.on_hover_text(tr("Edits another layer"));
                    if ui.small_button(tr("To the base form")).on_hover_text(tr("Edits the base form again: what is drawn then applies to all values")).clicked() {
                        se.row = Row::Base;
                        se.set_selection(Vec::new());
                        se.set_bodies(Vec::new());
                    }
                }
                None => {
                    ui.label(RichText::new(tr_fmt!("Layer: {}", tr("Base form"))).strong().color(violet));
                    ui.weak(tr("applies always"));
                    ui.menu_button(tr("Choose layer ⏷"), |ui| layers(ui, se)).response.on_hover_text(tr("What is drawn then applies only with the value of the layer"));
                }
            }
        });
    });
    edited
}

/// The violet frame round the drawing area while a layer is edited (concept v2 0.10).
fn mode_frame(ui: &egui::Ui, rect: egui::Rect) {
    ui.painter().rect_stroke(rect.expand(1.0), 2.0, egui::Stroke::new(2.0, marks::ink(marks::MODE)), egui::StrokeKind::Outside);
}

/// Does what a tab menu asked of the preview (R36.3): float it, dock it at a side, close
/// it; and shows the help. Gives whether it was such a request.
fn preview_request(se: &mut SymbolEditor, r: &SideRequest) -> bool {
    match r {
        SideRequest::Float(SidePane::Preview) => se.preview_dock = PreviewDock::Float,
        SideRequest::Dock(to) => se.preview_dock = *to,
        SideRequest::Close(SidePane::Preview) => se.preview_window = false,
        SideRequest::Help => se.help = true,
        SideRequest::HelpFor(pane) => {
            se.help = true;
            se.help_topic = family::HelpTopic::of_pane(*pane);
        }
        _ => return false,
    }
    true
}

/// The preview (R35.9, R37.1–R37.7): the device as it is inserted – the base
/// configuration `look`, `active` with the value edited – in its 3D model (the upper half)
/// and both drawings side by side (the lower half), in the colours, number of pieces
/// (`counted`: its range) and mounting of the icons of the preview alone; fitted to the
/// room it is given, without scrolling.
fn preview_pane(ui: &mut egui::Ui, prj: &openecraft_core::model::Project, se: &mut SymbolEditor, (look, base_active): (&str, &[String]), (vs, os): (&[Member], &[Member]), counted: Option<(u32, u32)>, drawings: [Option<&UserSymbol>; 2]) {
    let family = matches!(se.doc, Doc::Family(_));
    let plook = se.preview.look(look, counted);
    // The values of the preview: those of the list "Shown values" (R40.2, R54.2).
    let chosen: Vec<String> = match &se.doc {
        Doc::Family(k) => preview_values(prj, k, os, &plook, base_active, se.preview_values.as_ref()),
        _ => base_active.to_vec(),
    };
    let free = matches!(&se.doc, Doc::Family(k) if se.preview_values.as_ref().is_some_and(|(f, _)| f == k));
    let active = chosen.as_slice();
    ui.horizontal_wrapped(|ui| {
        preview_icons(ui, &mut se.preview);
        // A lock (review R38.5): the preview locked to the turn of the 3D view.
        let lock = if se.preview_linked { Icon::Lock } else { Icon::Unlock };
        if family && icons::toggle_button(ui, lock, &format!("{} – {}", tr("Turn with the view"), tr("Turned and zoomed together with the 3D view; else on its own (drag: turn, wheel: zoom)")), se.preview_linked).clicked() {
            se.preview_linked = !se.preview_linked;
        }
        // The values and the number are those of the list "Shown values" (reviews R54.2,
        // R54.4: the same in every level and in the drawing area); here only the presets.
        if let Doc::Family(k) = &se.doc {
            if !os.is_empty() {
                ui.separator();
                let k = k.clone();
                presets_menu(ui, prj, &k, os, &plook, base_active, &mut se.preview_values);
            }
        }
    });
    // Values chosen in the preview show the device as it is, in its own colours, with what
    // the values change of colour and size (review R48 M5, M18): no marks of the layers.
    let p = Preview { derived: se.preview.derived && !free, ..se.preview };
    // Only the views beside the one edited (B15.1, R54.7): its result is on the drawing area.
    let others = se.view.others();
    let views: Vec<(View, &UserSymbol)> = [View::Plan, View::Schematic].into_iter().zip(drawings).filter(|(v, _)| if family { others.contains(v) } else { *v == View::Schematic }).filter_map(|(v, u)| u.map(|u| (v, u))).collect();
    // The 3D model: the view without a drawing.
    let model = others.into_iter().find(|v| v.drawing().is_none()).filter(|_| family);
    let model_seen = model.is_some();
    let mut go = None;
    let configuration = match row_title(&se.row, (vs, os)) {
        _ if free => {
            let names: Vec<String> = active.iter().map(|o| os.iter().find(|m| &m.key == o).map_or_else(|| o.clone(), |m| m.name.clone())).collect();
            if names.is_empty() { tr("Configuration: chosen in the preview, no values").to_string() } else { tr_fmt!("Configuration: chosen in the preview: {}", names.join(", ")) }
        }
        Some(what) => tr_fmt!("Configuration: base configuration + {}", what),
        None => tr("Configuration: base configuration").to_string(),
    };
    let made = match &se.doc {
        Doc::Family(k) if model_seen => bodies::model(prj, k, (&plook, active), (&se.row, None), bodies::Shown::Preview(p)),
        _ => None,
    };
    let pictures: Vec<Picture> = views
        .iter()
        .map(|(view, u)| {
            let mut pins: Vec<(P, String)> = u.pins.iter().map(|x| (x.pos, x.label.clone())).collect();
            pins.extend(lay::pins(&u.layers, &plook, active).iter().map(|x| (x.pos, x.label.clone())));
            (*view, result_prims(u, &se.row, (&plook, active), p.filled), pins)
        })
        .collect();
    // Only the marks the pictures show (R39.3).
    let mut used: Vec<marks::Mark> = made.as_ref().map(marks::used_in_mesh).unwrap_or_default();
    for (_, parts, _) in &pictures {
        used.extend(used_in_result(parts, p));
    }
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        ui.add(egui::Label::new(RichText::new(configuration).weak()).wrap());
        if p.coloured() {
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| legend(ui, &used));
        }
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            let width = ui.available_width().max(120.0);
            let (upper, lower) = preview_split(ui.available_height() - 3.0 * ui.spacing().item_spacing.y - ui.text_style_height(&egui::TextStyle::Body));
            let lower = if model_seen { lower } else { upper + lower };
            if let (Doc::Family(k), Some(m)) = (&se.doc, model) {
                if ui.link(m.title()).on_hover_text(tr("Go to this view")).clicked() {
                    go = Some(m);
                }
                let found = vs.iter().find(|v| v.key == plook).and_then(|v| installation::find_part(prj, &v.part));
                let reference = mounting_drawn(families::mounting_with(prj, k, &plook), found);
                let size = vec2(width, upper.max(40.0));
                match made {
                    Some(mesh) => {
                        let with = match reference {
                            Some(r) if p.mounting => Some(openecraft_core::parts::reference::with_reference_drawn(found.unwrap_or(&openecraft_core::parts::Part::default()), &mesh, r, false, false)),
                            _ => None,
                        };
                        let drawn = with.as_ref().unwrap_or(&mesh);
                        let turn = if se.preview_linked { egui::Id::unique(TURN) } else { egui::Id::unique("symed_preview_turn") };
                        // Fitted to the device, not to the wall around it (R38.7).
                        // Linked, it shows what the drawing area shows: the same frame (review R46.9).
                        let frame = if se.preview_linked { ui.ctx().data(|d| d.get_temp::<([f32; 3], [f32; 3])>(egui::Id::unique("symbol_editor_frame").with(k.as_str()))) } else { None };
                        let overlay = openecraft_canvas::panel_ui::mesh_view::Overlay { turn: Some(turn), compact: true, see_through: SEEN_THROUGH.to_vec(), frame: Some(frame.unwrap_or_else(|| mesh.bounds())), orthographic: se.preview_linked && se.orthographic, ..Default::default() };
                        if !openecraft_canvas::panel_ui::mesh_view::mesh_view_editing(ui, drawn, size, &overlay).drawn {
                            openecraft_ui::part_editor::mesh_preview(ui, drawn, size);
                        }
                    }
                    None => {
                        ui.allocate_exact_size(size, Sense::hover());
                    }
                }
            }
            let n = views.len().max(1) as f32;
            let each = ((width - 8.0 * (n - 1.0)) / n).max(40.0);
            let size = vec2(each, (each * 0.75).min(lower.max(30.0)));
            ui.horizontal(|ui| {
                for (view, parts, pins) in &pictures {
                    if result_picture(ui, parts, pins, p, size).on_hover_text(format!("{} – {}", view.title(), tr("Go to this view"))).clicked() {
                        go = Some(*view);
                    }
                }
            });
        });
    });
    if let (Some(view), true) = (go, family) {
        family::go_to_view(se, prj, view);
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
            self.place_after_editor(ctx);
            if let Some(restart) = self.symed.quit_after.take() {
                self.request_replace(ctx, super::Replace::Close { restart });
            }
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
            Some(0) => {
                self.library.save(&self.session.prj);
                self.write_back_symbols(ctx);
            }
            Some(1) => {
                self.library.discard();
                self.symed.closing = false;
                self.symed.open = false;
                self.place_after_editor(ctx);
                if let Some(restart) = self.symed.quit_after.take() {
                    self.request_replace(ctx, super::Replace::Close { restart });
                }
            }
            Some(2) => {
                self.symed.closing = false;
                self.symed.quit_after = None;
                self.symed.place_after = None;
            }
            _ => {}
        }
    }
}

impl App {
    /// The family or symbol `doc` of the library into the open project through the command
    /// `use_device_families`: one undo step of the project.
    fn adopt_doc(&mut self, doc: &Doc) -> Result<(), String> {
        match doc {
            Doc::Family(k) => self.use_library_family(k),
            Doc::Symbol(k) => match self.library.prj.symbols.iter().find(|u| &u.key == k).cloned() {
                Some(u) => self.use_in_project(Vec::new(), vec![u]),
                None => Ok(()),
            },
            Doc::None => Ok(()),
        }
    }

    /// After the editor closed: what Place in schematic asked for is placed (a symbol as
    /// the old editor did, a family as the Insert center does).
    fn place_after_editor(&mut self, ctx: &egui::Context) {
        if self.symed.open || self.closed {
            return;
        }
        match self.symed.place_after.take() {
            Some(Doc::Symbol(k)) => {
                if let Some((key, name)) = self.session.prj.symbol(&k).map(|def| (def.key, def.name)) {
                    self.set_workspace(super::Workspace::Schematic);
                    self.editor.set_tool(super::Tool::Place(key));
                    self.notify(ctx, tr_fmt!("Click into the page to place {}", tr(name)));
                }
            }
            Some(Doc::Family(k)) => {
                self.set_workspace(super::Workspace::Schematic);
                self.arm_family(ctx, openecraft_core::model::families::FamilyChoice { family: k, ..Default::default() });
            }
            Some(Doc::None) | None => {}
        }
    }

    /// The symbol `key` of the project into the library of the editor (replacing one of the same
    /// key there); `false` when the project has none.
    fn symbol_from_project(&mut self, key: &str) -> bool {
        let Some(u) = self.session.prj.symbols.iter().find(|u| u.key == key).cloned() else { return false };
        self.library.prj.symbols.retain(|x| x.key != key);
        self.library.prj.symbols.push(u);
        self.symed.from_project.insert(key.to_string());
        true
    }

    /// The symbols opened from the project that the library now has otherwise go back into
    /// the project, as one undo step of it (`use_device_families`).
    fn write_back_symbols(&mut self, ctx: &egui::Context) {
        let changed = changed_project_symbols(&self.library.prj, &self.session.prj, &self.symed.from_project);
        if changed.is_empty() {
            return;
        }
        let n = changed.len();
        match self.use_in_project(Vec::new(), changed) {
            Ok(()) => family::toast(ctx, tr_fmt!("{} symbols of the project changed with it", n), false),
            Err(e) => family::message(ctx, openecraft_core::issue::Severity::Error, e, false),
        }
    }

    /// Edit symbol on a placed user symbol: the editor opens on that symbol, taken from the project
    /// into the library, shown whole and with nothing selected.
    pub(super) fn edit_placed_symbol(&mut self, key: &str) {
        if !self.symbol_from_project(key) {
            return;
        }
        self.symed.stop_drag();
        self.symed.doc = Doc::Symbol(key.to_string());
        self.symed.row = Row::Base;
        self.symed.drawn.first = None;
        self.symed.start = None;
        if let Some(u) = self.library.prj.symbols.iter().find(|u| u.key == key).cloned() {
            self.symed.fit(&u);
        }
        self.show_pane(crate::dock::Pane::Tool(crate::dock::ToolPane::SymbolEditor));
    }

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
                self.library.name_step("symbol_from_image");
                self.library.note_change(false);
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }
}

/// The symbols of `keys` (opened from `project`) that `lib` holds otherwise than `project`.
fn changed_project_symbols(lib: &openecraft_core::model::Project, project: &openecraft_core::model::Project, keys: &std::collections::BTreeSet<String>) -> Vec<UserSymbol> {
    lib.symbols.iter().filter(|u| keys.contains(&u.key) && project.symbols.iter().find(|x| x.key == u.key).is_some_and(|x| x != *u)).cloned().collect()
}

#[cfg(test)]
mod tests;

/// The part of space the 3D view of family `key` is fitted to: what it was fitted to
/// before, grown by `bounds` (concept v2 5: the view stays while the values change).
fn kept_frame(ctx: &egui::Context, key: &str, bounds: ([f32; 3], [f32; 3])) -> ([f32; 3], [f32; 3]) {
    let id = egui::Id::unique("symbol_editor_frame").with(key);
    let kept: Option<([f32; 3], [f32; 3])> = ctx.data(|d| d.get_temp(id));
    let frame = kept.map_or(bounds, |(lo, hi)| (std::array::from_fn(|i| lo[i].min(bounds.0[i])), std::array::from_fn(|i| hi[i].max(bounds.1[i]))));
    ctx.data_mut(|d| d.insert_temp(id, frame));
    frame
}
