//! The help of the symbol editor (review R43.8): its window with the search, the topics with
//! their pictures, the properties of a level and the keys from the tables of the shell.

use super::*;

/// The help of the editor (review R43.8): its topics at the left, the one chosen with its
/// picture at the right; opened at `topic` by the "?" of a pane.
pub fn help_window(ctx: &egui::Context, open: &mut bool, topic: &mut HelpTopic, level: crate::app::symbol_editor::Level) {
    if !*open {
        return;
    }
    // B18: the one frame (it only shows).
    let out = crate::app::dialog::Frame::new("symed_help", tr("Help of the symbol editor")).width(660.0).resizable().show(ctx, |ui| help_body(ui, topic, level));
    *open = out == crate::app::dialog::Framed::Open;
}

/// The topics and the topic chosen of the help, as wide as `ui` (review R57.1: the page fills the
/// window the user drags wider, its text wraps there).
pub fn help_body(ui: &mut egui::Ui, topic: &mut HelpTopic, level: crate::app::symbol_editor::Level) {
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(170.0);
            // Review R56.5: a search over the topics (their titles, texts and steps).
            let id = egui::Id::unique("symed_help_search");
            let mut find = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
            openecraft_ui::fields::search(ui, &mut find, f32::INFINITY);
            ui.data_mut(|d| d.insert_temp(id, find.clone()));
            let found = HelpTopic::found(&find, level);
            for t in &found {
                if ui.selectable_label(*topic == *t, tr(t.title())).clicked() {
                    *topic = *t;
                }
            }
            if found.is_empty() {
                ui.add(egui::Label::new(RichText::new(tr("No topic contains this.")).weak()).wrap());
            }
        });
        ui.separator();
        ui.vertical(|ui| {
            ui.set_width(ui.available_width().max(240.0));
            // Mock 53: the path, the title, a picture with numbered marks, the steps
            // of the marks, the text and the pages referred to.
            let page = match topic.level() {
                Some(l) => format!("{} ({})", tr(topic.title()), tr(l)),
                None => tr(topic.title()).to_string(),
            };
            ui.label(RichText::new(format!("{} › {} › {}", tr("Help"), tr("Symbol editor"), page)).color(ui.visuals().hyperlink_color));
            ui.label(RichText::new(tr(topic.title())).strong().size(16.0));
            ui.add(egui::Label::new(tr(topic.text())).wrap());
            // B10.8: what the panes once said lastingly.
            for note in topic.notes() {
                ui.add(egui::Label::new(tr(note)).wrap());
            }
            // Review R52.11: what differs at the level shown.
            if let Some(t) = topic.at_level(level) {
                ui.add(egui::Label::new(RichText::new(format!("{} {}", tr("At this level:"), tr(t))).color(ui.visuals().warn_fg_color)).wrap());
            }
            ui.add_space(4.0);
            let w = ui.available_width().clamp(240.0, 660.0);
            let (rect, _) = ui.allocate_exact_size(vec2(w, w * 130.0 / 440.0), Sense::hover());
            help_picture(ui.painter(), rect, *topic, ui.visuals().dark_mode);
            for (n, at) in [(1, 0.12), (2, 0.5), (3, 0.88)] {
                number_mark(ui.painter(), rect.left_top() + vec2(rect.width() * at as f32, 10.0), n);
            }
            ui.add_space(4.0);
            ui.label(RichText::new(tr("Steps")).strong());
            for (n, step) in topic.steps().iter().enumerate() {
                ui.add(egui::Label::new(format!("{}. {}", n + 1, tr(step))).wrap());
            }
            // B17.1: the properties from the table of the schema, those of the level
            // shown only.
            if *topic == HelpTopic::Properties {
                ui.add_space(4.0);
                ui.label(RichText::new(tr("Properties at this level")).strong());
                property_list(ui, level.rank());
            }
            // Review R56.6: the names a value may use, from the one list of the fields.
            if matches!(*topic, HelpTopic::Conditions | HelpTopic::Pieces) {
                ui.add_space(4.0);
                ui.label(RichText::new(tr("Variables")).strong());
                variable_list(ui);
            }
            // B12: the keys of the commands, from the table the menus and the keys read.
            if *topic == HelpTopic::Keys {
                ui.add_space(4.0);
                ui.label(RichText::new(tr("Keys of the commands")).strong());
                key_list(ui);
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("See also:"));
                for t in topic.see_also() {
                    if ui.link(tr(t.title())).clicked() {
                        *topic = *t;
                    }
                }
            });
        });
    });
}

impl HelpTopic {
    /// The topics whose title, text, steps or note at `level` contain `find` (any case), all
    /// for no text; the keys and properties lists count to their topics.
    pub fn found(find: &str, level: crate::app::symbol_editor::Level) -> Vec<HelpTopic> {
        let find = find.trim().to_lowercase();
        HelpTopic::ALL
            .into_iter()
            .filter(|t| {
                let mut words: Vec<String> = [t.title(), t.text()].into_iter().chain(t.steps()).chain(t.at_level(level)).chain(t.notes().iter().copied()).map(|x| tr(x).to_string()).collect();
                if *t == HelpTopic::Keys {
                    words.extend(key_rows().into_iter().flat_map(|(k, w, _)| [k, w]));
                }
                if *t == HelpTopic::Properties {
                    words.extend(properties_at(level.rank()).into_iter().flat_map(|(_, ps)| ps).map(|(title, _)| tr(title).to_string()));
                }
                find.is_empty() || words.iter().any(|w| w.to_lowercase().contains(&find))
            })
            .collect()
    }
}

/// The properties of each kind of element a level of rank `rank` shows (B17.1: the help
/// says nothing the level lacks), from the table of the schema: per kind its title and the
/// title and tip of each property, in the order of the table, each once.
pub fn properties_at(rank: u8) -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
    use openecraft_core::families::schema::{ElementKind, Schema};
    let schema = Schema::builtin();
    ElementKind::ALL
        .into_iter()
        .map(|kind| {
            let mut props: Vec<(&'static str, &'static str)> = Vec::new();
            for p in schema.props(kind).iter().filter(|p| p.from_level <= rank && !p.kept) {
                if !props.iter().any(|(t, _)| *t == p.title) {
                    props.push((p.title, p.tip));
                }
            }
            (kind.title(), props)
        })
        .filter(|(_, props)| !props.is_empty())
        .collect()
}

/// [`properties_at`] as a list of the help.
pub fn property_list(ui: &mut egui::Ui, rank: u8) {
    for (kind, props) in properties_at(rank) {
        egui::CollapsingHeader::new(tr(kind)).id_salt(("symed_help_props", kind)).show(ui, |ui| {
            for (title, tip) in props {
                ui.add(egui::Label::new(RichText::new(tr(title)).strong()).wrap());
                if !tip.is_empty() {
                    ui.add(egui::Label::new(RichText::new(tr(tip)).weak()).wrap());
                }
            }
        });
    }
}

/// Every key of the editor from its tables (review R56.10): the commands, the tools, the other
/// keys; each with its key, what it does and in which view only (none: both).
pub fn key_rows() -> Vec<(String, String, Option<&'static str>)> {
    use crate::app::symbol_editor::commands;
    use openecraft_shell::symbol_commands::{KeyTool, OTHER_KEYS, TOOL_KEYS};
    let only = |d2: bool, d3: bool| match (d2, d3) {
        (true, false) => Some(tr_const!("2D only")),
        (false, true) => Some(tr_const!("3D only")),
        _ => None,
    };
    let fmt = |k: &egui::KeyboardShortcut| key_words(&k.format(&egui::ModifierNames::NAMES, cfg!(target_os = "macos")));
    let mut rows: Vec<_> = commands::COMMANDS.iter().filter_map(|d| d.key.map(|k| (fmt(&k), tr(d.title).to_string(), only(d.not_in_2d.is_none(), d.not_in_3d.is_none())))).collect();
    for k in TOOL_KEYS {
        let what = match k.tool {
            KeyTool::Draw(t) => SymTool::ALL.iter().find(|(x, _, _)| *x == t).map_or(String::new(), |(_, n, _)| tr(n).trim_start_matches(|c: char| !c.is_alphanumeric()).trim().to_string()),
            KeyTool::Move => tr("Move").to_string(),
            KeyTool::Zero => tr("Zero point").to_string(),
        };
        rows.push((k.name.to_string(), what, only(k.in_2d, k.in_3d)));
    }
    rows.extend(OTHER_KEYS.iter().map(|k| (tr(k.name).to_string(), tr(k.what).to_string(), only(k.in_2d, k.in_3d))));
    rows
}

/// [`key_rows`] as a table of the help.
/// A key as egui names it (`Ctrl+Home`) in the words of the language (`Strg+Pos1`), the same in
/// the help, the menus and the other keys of the tables (review R56.10).
pub fn key_words(key: &str) -> String {
    let word = |w: &str| match w {
        "Ctrl" => tr("Ctrl"),
        "Shift" => tr("Shift"),
        "Home" => tr("Home key"),
        "End" => tr("End key"),
        "Delete" => tr("Del"),
        "CloseBracket" => "]",
        "OpenBracket" => "[",
        _ => "",
    };
    key.split('+').map(|w| if word(w).is_empty() { w } else { word(w) }).collect::<Vec<_>>().join("+")
}

/// Every name a value or a condition may use (review R56.6): those the fields offer under
/// themselves (`props_ui::all_names`), then the parameters of the family by their names.
pub fn variable_list(ui: &mut egui::Ui) {
    egui::Grid::new("symed_help_variables").striped(true).num_columns(2).show(ui, |ui| {
        for (name, what) in super::props_ui::all_names() {
            ui.label(RichText::new(name).monospace());
            ui.add(egui::Label::new(what).wrap());
            ui.end_row();
        }
    });
    ui.add(egui::Label::new(RichText::new(tr("Besides them the parameters of the family by their names; a yes/no is 1 with Yes, 0 with No.")).weak()).wrap());
}

pub fn key_list(ui: &mut egui::Ui) {
    // Two columns, "2D only" after what the key does: a third column cut the longest off.
    egui::Grid::new("symed_keys").striped(true).num_columns(2).show(ui, |ui| {
        for (key, what, only) in key_rows() {
            ui.label(RichText::new(key).monospace());
            ui.horizontal_wrapped(|ui| {
                ui.label(what);
                if let Some(o) = only {
                    ui.weak(tr(o));
                }
            });
            ui.end_row();
        }
    });
}

/// A numbered mark (yellow circle) of a help picture, as in the tutorials.
pub fn number_mark(painter: &egui::Painter, at: egui::Pos2, n: usize) {
    painter.circle(at, 8.0, openecraft_ui::style::rgb(openecraft_ui::style::mark::RULE), Stroke::new(1.0, openecraft_ui::style::rgb(openecraft_ui::style::mark::RULE_RIM)));
    painter.text(at, egui::Align2::CENTER_CENTER, n.to_string(), egui::FontId::proportional(11.0), openecraft_ui::style::rgb([0, 0, 0]));
}

/// Where the line of hints of the 2D drawing area is kept for the room it takes (B13.19).
pub const HINT_ID: &str = "symed_hint_line";

/// The mouse of a drawing and of the 3D model, in the help (B10.8: once under the drawing area).
pub const HINT_2D: &str = tr_const!("Mouse: wheel zoom · middle or right button dragged: move the view · right click: menu, while drawing cancel · Ctrl + click: several elements · double click on a grey element: change it in this value · Keys: in the tooltips of the ribbon");
pub const HINT_3D: &str = tr_const!("Mouse: drag beside the body: turn · middle or right button or Shift dragged: move the view · wheel: zoom · click: choose a body, drag it: move it · a red ring is a connection, a click chooses it · cube: look from a side · Keys: in the tooltips of the ribbon");

/// The height hint `text` takes under a drawing area as wide as `ui`, wrapped (review R56.11:
/// the drawing area leaves that much room, so that the hint is not cut off in a small window).
pub fn hint_room(ui: &egui::Ui, text: &str) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.painter().layout(text.to_string(), font, ui.visuals().text_color(), ui.available_width().max(100.0)).size().y + ui.spacing().item_spacing.y
}

/// The next step of the tool used (B13.19), in 2D (`model` false) or in 3D.
pub fn step_of(se: &SymbolEditor, model: bool) -> &'static str {
    if model {
        return if se.zero_pick {
            tr_const!("click a point of the model or type the zero point with its offset")
        } else if se.connection_tool {
            tr_const!("click on the model where the connection goes")
        } else if se.moving {
            tr_const!("drag an arrow or the body to move it")
        } else if !se.chosen_bodies().is_empty() {
            tr_const!("drag it to move it or change it in the properties; Esc chooses nothing")
        } else {
            tr_const!("click a body to choose it, drag it to move it")
        };
    }
    match (se.tool, se.start.is_some(), se.points.len()) {
        (SymTool::Select, ..) if se.zero_pick || (se.zero_chosen && se.selection().is_empty()) => tr_const!("click a point of the drawing to set the zero point there"),
        (SymTool::Select, ..) if !se.selection().is_empty() => tr_const!("drag it to move it or change it in the properties; Esc chooses nothing"),
        (SymTool::Select, ..) => tr_const!("click an element to choose it, drag it to move it"),
        (SymTool::Direct, ..) => tr_const!("click an element, then drag its points"),
        (SymTool::Line | SymTool::Rect | SymTool::Ellipse | SymTool::PartPicture, false, _) | (SymTool::Arc | SymTool::HalfCircle | SymTool::Polyline, _, 0) => tr_const!("click the first point"),
        (SymTool::Line | SymTool::Rect | SymTool::Ellipse | SymTool::PartPicture, true, _) | (SymTool::Arc | SymTool::HalfCircle, _, 1) => tr_const!("click the second point (right click: cancel)"),
        (SymTool::Arc, ..) => tr_const!("click a point the arc passes through"),
        (SymTool::HalfCircle, ..) => tr_const!("click the side of the semicircle"),
        (SymTool::TextMode, ..) => tr_const!("drag a text to move it, its round handle to turn it; Esc ends"),
        (SymTool::Polyline, ..) => tr_const!("click the next point; double click or Enter ends it"),
        _ => tr_const!("click where it goes"),
    }
}

/// The tool used, by its name in the ribbon (B13.19).
pub fn tool_name(se: &SymbolEditor, model: bool) -> String {
    let name = if model {
        if se.zero_pick {
            tr_const!("Zero point")
        } else if se.connection_tool {
            tr_const!("Connection")
        } else if se.moving {
            tr_const!("Move")
        } else {
            tr_const!("⬉ Select")
        }
    } else if se.tool == SymTool::Select && (se.zero_pick || (se.zero_chosen && se.selection().is_empty())) {
        tr_const!("Zero point")
    } else {
        SymTool::ALL.iter().find(|(t, _, _)| *t == se.tool).map_or("", |(_, n, _)| n)
    };
    tr(name).trim_start_matches(|c: char| !c.is_alphanumeric()).trim().to_string()
}

/// The line of hints under the drawing area (B13.19): the tool, what is edited (`editing`: the
/// base form, a value or a variant) and the next step; the mouse and the keys are in the help
/// (B10.8).
pub fn hint_line(se: &SymbolEditor, editing: &str, model: bool) -> String {
    tr_fmt!("Tool: {} · Editing: {} · Next: {}", tool_name(se, model), editing, tr(step_of(se, model)))
}
