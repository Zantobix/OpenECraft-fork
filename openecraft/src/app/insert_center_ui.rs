use super::*;
use openecraft_core::macro_class::MacroClassExt;
use openecraft_core::macros::MacroExt;
use crate::insert_center::Entry;
use openecraft_core::macros::{Macro, MacroLibrary};
use openecraft_core::part_macros;
use std::collections::BTreeMap;
pub(crate) use openecraft_panes::app::insert_center_ui::*;

impl App {
    /// Does what a click in the Insert center asked.
    pub(super) fn insert_center_asked(&mut self, ctx: &egui::Context, out: InsertOut) {
        if let Some(json) = out.export {
            self.save_bytes(ctx, "favorites.json".into(), (tr("Favorites (JSON)"), "json"), json.as_bytes());
        }
        if out.import {
            self.io.open(ctx, Purpose::Favorites);
        }
        match out.pick {
            Some(Pick::Insert(e)) if out.room => self.insert_in_room(ctx, e),
            Some(Pick::Insert(e)) => self.insert_entry(ctx, e),
            Some(Pick::EditFamily(k)) => self.symed.edit_family(&k),
            Some(Pick::Family(c)) => self.arm_family(ctx, c),
            Some(Pick::Room(c)) => self.place_in_room(Some(c), None),
            Some(Pick::MoveSymbol(key, before)) => {
                self.named_step(ctx, "move_symbol", super::plugins_ui::move_args(serde_json::json!({ "symbol": key }), before));
            }
            Some(Pick::MoveInTree(number, to)) => {
                let args = match to {
                    TreeTo::Before(before) => serde_json::json!({ "number": number, "before": before }),
                    TreeTo::After(after) => serde_json::json!({ "number": number, "after": after }),
                    TreeTo::ByNumber => serde_json::json!({ "number": number, "reset": true }),
                };
                self.named_step(ctx, "move_symbol_tree_entry", args);
            }
            Some(Pick::MoveMacro(number, to)) => {
                use openecraft_core::item_numbers::{move_macro_in_tree, TreePlace};
                let to = match &to {
                    TreeTo::Before(n) => TreePlace::Before(n),
                    TreeTo::After(n) => TreePlace::After(n),
                    TreeTo::ByNumber => TreePlace::ByNumber,
                };
                // The macro library belongs to the application, so this is no step of the project.
                let mut order = self.macro_lib.order.clone();
                match move_macro_in_tree(&openecraft_core::macros::available(&self.session.prj, &self.macro_lib), &mut order, &number, to) {
                    Ok(_) => self.macro_lib.order = order,
                    Err(e) => self.notify_error(ctx, e),
                }
            }
            Some(Pick::Variant(number, key)) => self.arm_part(ctx, &number, Some(&key)),
            Some(Pick::Unplaced(u)) => self.editor.place_item(openecraft_panes::app::unplaced_pane::payload(&u)),
            Some(Pick::Favorite(_) | Pick::MoveFavorite(..)) | None => {}
        }
        if let Some(m) = self.insert_center.problem.take() {
            self.notify_warning(ctx, m);
        }
    }

    /// The family chosen in the Insert center while its part is being placed in the schematic.
    #[cfg(test)]
    pub(super) fn family_being_placed(&self) -> Option<&openecraft_core::model::families::FamilyChoice> {
        let part = match self.editor.tool {
            Tool::Place(_) => self.editor.place_part.as_deref(),
            _ => None,
        };
        family_being_placed(&self.session.prj, &self.insert_center, part)
    }

    /// Starts placing an entry.
    pub(super) fn insert_entry(&mut self, ctx: &egui::Context, e: Entry) {
        match &e {
            Entry::Symbol(k) => {
                let Some(key) = self.session.prj.next_picker_symbol(k) else { return };
                self.set_tool(Tool::Place(key));
                self.editor.place_tag = None;
                self.editor.place_rot = 0;
                self.editor.place_mirror = false;
            }
            Entry::Macro(n) | Entry::Preset(n, _) => {
                let Some(mut m) = openecraft_core::macros::find(&self.session.prj, &self.macro_lib, n).cloned() else { return };
                let mut values = match &e {
                    Entry::Preset(_, preset) => match m.value_sets.iter().find(|v| v.name == *preset) {
                        Some(v) => v.values.clone(),
                        None => return,
                    },
                    _ => BTreeMap::new(),
                };
                // The choice of the variant, the only parameter of a macro that has none of its own.
                if !m.is_class() && m.parameter_list().iter().any(|p| p.name == "variant") {
                    if let Some(variant) = values.remove("variant") {
                        m = match (MacroLibrary { macros: vec![m], ..Default::default() }).pick(None, &variant) {
                            Ok(m) => m,
                            Err(e) => {
                                self.notify_warning(ctx, e);
                                return;
                            }
                        };
                    }
                }
                if !self.arm_macro(ctx, m, values) {
                    return;
                }
            }
            Entry::Part(n) => {
                let Some(p) = parts::lookup(&self.session.prj, Some(&self.parts_db), n).cloned() else { return };
                if p.has_eplan_representations() {
                    self.insert_center.variant_part = Some(n.clone());
                    // The representation previews use the selected article's definitions.
                    let variants: Vec<_> = p
                        .eplan_variants
                        .iter()
                        .filter(|data| !data["symbol"]["key"].as_str().is_some_and(|key| self.session.prj.symbol(key).is_some()))
                        .filter_map(|data| serde::Deserialize::deserialize(data.as_ref()).ok())
                        .collect();
                    if !variants.is_empty() {
                        if let Err(e) = self.trial_step(Step::Install(variants)) {
                            self.notify_warning(ctx, e);
                            return;
                        }
                    }
                }
                self.arm_part(ctx, n, None);
            }
            Entry::Family(k) => {
                // A family of the user's library goes into the project first (with its
                // drawings), so the project keeps what it uses.
                self.family_into_project(k);
                // The defaults of its parameters (R33.11): the device placed belongs to the family.
                let choice = openecraft_core::families::initial(&self.session.prj, k);
                self.arm_family(ctx, choice);
            }
            Entry::FamilyPreset(k, p) => {
                self.family_into_project(k);
                let from = openecraft_core::families::initial(&self.session.prj, k);
                let Some(choice) = openecraft_core::families::apply_preset(&self.session.prj, k, p, &from) else { return };
                self.arm_family(ctx, choice);
            }
        }
        self.insert_center.used(&e);
    }

    /// Sets the variant, options and text a user chose for a device of a family through the
    /// command `set_device_variant` (one undo step); its answer in the status bar.
    pub(super) fn set_family_choice(&mut self, ctx: &egui::Context, target: &openecraft_canvas::panel_ui::family_ui::ChoiceFor, choice: &openecraft_core::model::families::FamilyChoice) {
        let Some(command) = self.plugins.command("set_device_variant") else { return };
        let args = openecraft_canvas::panel_ui::family_ui::choice_args(target, choice);
        let status = match self.session.run_command(&self.plugins, command, openecraft_core::engine::Origin::Editor, &args) {
            Ok(answer) => openecraft_canvas::panel_ui::family_ui::choice_status(&answer),
            Err(e) => e,
        };
        self.notify(ctx, status);
    }

    /// A family of the user's library (a built-in one changed there too, review R60.1) goes
    /// into the project before it is placed, with its drawings, so that the project keeps
    /// what it uses; the versions the project has already stay.
    fn family_into_project(&mut self, k: &str) {
        let (mut fams, mut symbols) = openecraft_core::families::library::to_adopt(&self.library.prj, k);
        fams.retain(|f| !self.session.prj.property_db.families.iter().any(|x| x.key == f.key));
        symbols.retain(|u| !self.session.prj.symbols.iter().any(|x| x.key == u.key));
        if !fams.is_empty() {
            let _ = self.use_in_project(fams, symbols);
        }
    }

    /// Puts family `k` of the user's library (with its base families and drawings) into
    /// the project through the command `use_device_families`: one undo step.
    pub(super) fn use_library_family(&mut self, k: &str) -> Result<(), String> {
        let (fams, symbols) = openecraft_core::families::library::to_adopt(&self.library.prj, k);
        self.use_in_project(fams, symbols)
    }

    /// Puts families and user symbols into the project through the command
    /// `use_device_families`: one undo step.
    pub(super) fn use_in_project(&mut self, fams: Vec<openecraft_core::model::families::DeviceFamily>, symbols: Vec<openecraft_core::symlib::UserSymbol>) -> Result<(), String> {
        let command = self.plugins.command("use_device_families").ok_or_else(|| tr("The plugin Installation is switched off").to_string())?;
        let mut args = serde_json::Map::new();
        args.insert("library".into(), serde_json::json!({ "families": fams, "symbols": symbols }));
        self.session.run_command(&self.plugins, command, openecraft_core::engine::Origin::Editor, &args).map(|_| ())
    }

    /// Starts placing a device of a family in the schematic: the part of the variant and
    /// options chosen (the device placed belongs to the family by it); the Insert center
    /// shows its model and the choice above its lists.
    pub(super) fn arm_family(&mut self, ctx: &egui::Context, choice: openecraft_core::model::families::FamilyChoice) {
        let r = match openecraft_core::families::resolve_choice(&self.session.prj, &choice) {
            Ok(r) => r,
            Err(e) => return self.insert_center.problem = Some(e),
        };
        // A part of the catalog the project has not used yet goes into it (the surface-
        // mounted socket outlet chosen by its option); a family of the user without
        // products gets a generic one (review R48 M4).
        if parts::lookup(&self.session.prj, Some(&self.parts_db), &r.part).is_none() {
            if let Err(e) = super::edit_copy(&mut self.session, "add_family_part", |prj| {
                openecraft_core::installation::family_part(prj, &choice.family, &r);
                Ok(())
            }) {
                return self.insert_center.problem = Some(e);
            }
        }
        self.arm_part(ctx, &r.part, None);
        if self.editor.place_part.as_deref() != Some(r.part.as_str()) && self.editor.insert.is_none() {
            self.insert_center.problem = Some(tr_fmt!("{} cannot be placed: its variant has no part and no schematic symbol", openecraft_core::families::get(&self.session.prj, &choice.family).map(openecraft_core::families::title).unwrap_or_default()));
        }
        self.insert_center.family = Some(openecraft_core::families::rechosen(&self.session.prj, &choice, &r.variant, &r.options));
    }

    /// Starts placing an entry in the room shown: a device family as the part of its
    /// first variant, a part as it is; others as in the schematic.
    fn insert_in_room(&mut self, ctx: &egui::Context, e: Entry) {
        match &e {
            Entry::Family(k) | Entry::FamilyPreset(k, _) => self.family_into_project(k),
            Entry::Part(_) => {}
            _ => return self.insert_entry(ctx, e),
        }
        // A family as the part of its choice (a preset's), a part as it is.
        let choice = match &e {
            Entry::Family(k) => Some(openecraft_core::families::initial(&self.session.prj, k)),
            Entry::FamilyPreset(k, p) => {
                let from = openecraft_core::families::initial(&self.session.prj, k);
                let Some(c) = openecraft_core::families::apply_preset(&self.session.prj, k, p, &from) else { return };
                Some(c)
            }
            _ => None,
        };
        let part = match &e {
            Entry::Part(n) => Some(n.as_str()),
            _ => None,
        };
        self.place_in_room(choice, part);
        self.insert_center.used(&e);
    }

    /// Starts placing a device of family choice `choice`, else part `part`, in the room
    /// shown; what it brings into the project (its part, accessories) is one undo step.
    fn place_in_room(&mut self, choice: Option<openecraft_core::model::families::FamilyChoice>, part: Option<&str>) {
        let (panel, db) = (&mut self.panel_ui, &self.parts_db);
        let done = super::edit_copy(&mut self.session, "place_installation_part", |prj| {
            match (choice, part) {
                (Some(c), _) => panel.place_installation_family(prj, db, c),
                (None, Some(n)) => panel.place_installation_part(prj, db, n),
                _ => {}
            }
            Ok(())
        });
        if let Err(e) = done {
            self.insert_center.problem = Some(e);
        }
    }

    /// Puts a macro into the project or gets its window ready to be placed; `false` when it cannot be.
    fn arm_macro(&mut self, ctx: &egui::Context, m: Macro, values: BTreeMap<String, String>) -> bool {
        let page = self.session.page;
        match insert_center_step(&mut self.session, Step::Macro(page, m.clone(), values.clone())) {
            Err(e) => {
                self.notify_warning(ctx, e);
                return false;
            }
            // The dialog asks, then inserts the macro like the macro list does.
            Ok(Done::Missing(missing)) => self.ask_macro_properties(m, missing, values),
            Ok(Done::Page(at)) => self.goto_page(at, 0),
            Ok(_) if self.place_on_mounting(ctx, &m, &values) => {}
            Ok(_) => {
                let m = match self.session.prj.pages.get(page) {
                    Some(page) => m.for_page(page),
                    None => m,
                };
                let placed = match m.placed(&self.session.prj, &values) {
                    Ok(placed) => placed,
                    Err(e) => {
                        self.notify_warning(ctx, e);
                        return false;
                    }
                };
                self.set_tool(Tool::Insert);
                self.editor.insert = Some(placed.clip);
                self.editor.insert_macro = Some((m, values));
            }
        }
        true
    }

    /// Gets a part ready to be placed by the next click, with its symbol variant `key` or the symbol it is placed
    /// with by default. A part whose imported symbol lacks poles is asked about first.
    pub(super) fn arm_part(&mut self, ctx: &egui::Context, number: &str, key: Option<&str>) {
        self.poles_question = if key.is_none() { self.poles_to_ask(number, None) } else { None };
        if self.poles_question.is_none() {
            self.arm_part_as(ctx, number, key, false);
        }
    }

    /// The question about the part `number` when it is to be placed with an imported symbol that lacks poles.
    pub(super) fn poles_to_ask(&self, number: &str, drop: Option<PolesDrop>) -> Option<PolesQuestion> {
        let lacks = parts::lookup(&self.session.prj, Some(&self.parts_db), number).and_then(openecraft_core::unplaced::lacks_poles)?;
        // The macro of its maker goes before the symbol.
        if part_macros::schematic(&self.session.prj, &self.parts_db, number).is_some() {
            return None;
        }
        Some(PolesQuestion { number: number.to_string(), missing: lacks.missing, drop })
    }

    /// Asks with which symbol a part is placed whose imported one lacks poles.
    pub(super) fn poles_dialog(&mut self, ctx: &egui::Context) {
        let Some(answer) = self.poles_question.as_ref().and_then(|q| ask_poles(ctx, q)) else { return };
        self.poles_answered(ctx, answer);
    }

    /// Places the part asked about, or gets it ready to be placed, with the symbol of the answer.
    pub(super) fn poles_answered(&mut self, ctx: &egui::Context, answer: PolesAnswer) {
        let Some(q) = self.poles_question.take() else { return };
        if answer == PolesAnswer::Cancel {
            return;
        }
        let built_in = answer == PolesAnswer::BuiltIn;
        let Some(drop) = q.drop else { return self.arm_part_as(ctx, &q.number, None, built_in) };
        let Some(page_i) = self.session.prj.pages.iter().position(|p| p.id == drop.page) else { return };
        self.place_dropped_as(ctx, page_i, &q.number, drop.at, drop.imported, built_in);
    }

    /// [`Self::arm_part`] without a question: `built_in` places the built-in symbol of the poles the imported one lacks.
    pub(super) fn arm_part_as(&mut self, ctx: &egui::Context, number: &str, key: Option<&str>, built_in: bool) {
        self.built_in_poles = built_in.then(|| number.to_string());
        let own = if key.is_none() { part_macros::schematic(&self.session.prj, &self.parts_db, number) } else { None };
        if let Some(m) = own {
            let note = openecraft_core::macro_boxes::other_in_standard(&self.session.prj, &m);
            let armed = self.arm_macro(ctx, m, BTreeMap::new());
            if let Some(note) = note.filter(|_| armed) {
                self.notify_warning(ctx, note);
            }
            return;
        }
        let Some(p) = parts::lookup(&self.session.prj, Some(&self.parts_db), number).cloned() else { return };
        let window = match key {
            Some(_) => p.eplan_variants.iter().find(|v| v["symbol"]["key"].as_str() == key).and_then(|v| openecraft_core::macros::eplan_window_of(v.as_ref())),
            None => openecraft_core::macros::chosen_window(&p),
        };
        if let Some((variant, m)) = window {
            // The device symbols too, and an older unedited definition is refreshed, as `install` does.
            if openecraft_core::symlib::ema::install_changes(&self.session.prj.symbols, std::slice::from_ref(&variant)) {
                if let Err(e) = self.trial_step(Step::Install(vec![variant])) {
                    self.notify_warning(ctx, e);
                    return;
                }
            }
            let values = Default::default();
            self.set_tool(Tool::Insert);
            self.editor.insert = Some(m.resolve(&values));
            self.editor.insert_macro = Some((m, values));
            return;
        }
        // Only a definition to put in is a step; the project is not copied for a symbol it has.
        let poles = if built_in { openecraft_core::unplaced::lacks_poles(&p) } else { None };
        // Named by its key, the built-in symbol leaves the imported one out of the project.
        let key = poles.as_ref().map(|p| p.symbol).or(key);
        let choice = match openecraft_core::symlib::ema::part_symbol_ready(&self.session.prj, &p, key) {
            openecraft_core::symlib::ema::Ready::Symbol(choice) => choice,
            openecraft_core::symlib::ema::Ready::NeedsInstall => match self.trial_step(Step::PartSymbol(Box::new(p.clone()), key.map(str::to_owned))) {
                Ok(Done::Symbol(choice)) => choice,
                Ok(_) => None,
                Err(e) => {
                    self.notify_warning(ctx, e);
                    return;
                }
            },
        };
        let choice = poles.map(|p| (p.symbol, p.pins)).or(choice);
        let Some((sym, pins)) = choice.or_else(|| if key.is_none() { openecraft_core::unplaced::part_symbol(&p) } else { None }) else { return };
        self.set_tool(Tool::Place(sym));
        self.editor.place_tag = None;
        if key.is_some() || !self.session.prj.symbol(sym).is_some_and(|d| d.plc_channel.is_some()) {
            self.editor.place_once = Some((String::new(), pins));
        }
        self.editor.place_part = Some(number.into());
    }

    /// [`insert_center_step`] for the symbols of a part put into the project to place the part: taken back again
    /// when the placing ends without a change of the project ([`Self::end_symbol_trial`]), so that looking at parts
    /// leaves no symbols behind. The steps of one placing are joined into one.
    fn trial_step(&mut self, step: Step) -> Result<Done, String> {
        let before = self.session.history.state();
        let pending = self.symbol_trial.as_ref().is_some_and(|(_, at)| *at == before);
        let mark = (!pending).then(|| self.session.history.batch_mark());
        let done = insert_center_step(&mut self.session, step)?;
        if self.session.history.state() != before {
            if let Some(mark) = mark {
                self.symbol_trial = Some((mark, self.session.history.state()));
            } else {
                self.session.history.join_last();
                if let Some((_, at)) = self.symbol_trial.as_mut() {
                    *at = self.session.history.state();
                }
            }
        }
        Ok(done)
    }

    /// Takes the symbols [`Self::trial_step`] put into the project back once the placing ended (another tool) with
    /// the project as they left it: nothing was placed. Any change after them keeps them.
    pub(super) fn end_symbol_trial(&mut self) {
        let Some((_, at)) = &self.symbol_trial else { return };
        if *at != self.session.history.state() {
            self.symbol_trial = None;
            return;
        }
        if self.poles_question.is_some() || matches!(self.editor.tool, Tool::Place(_) | Tool::Insert) {
            return;
        }
        if let Some((mark, _)) = self.symbol_trial.take() {
            if self.session.take_back(mark) {
                // Their previews would show nothing now; selecting the part again puts them back.
                self.insert_center.variant_part = None;
            }
        }
    }
}

#[cfg(test)]
mod tests;
