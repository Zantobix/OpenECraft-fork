use super::*;
use crate::insert_center::{CatalogNode, Entry};
use openecraft_core::item_number::ItemNumber;
use std::collections::BTreeMap;
pub(crate) use openecraft_panes::app::insert_center_ui::*;

/// Which entries of a list move up and down in their context menu.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Moves {
    None,
    Favorites,
    /// The symbols of a project library, in the order of the project.
    Symbols,
}

impl App {
    /// Title, further texts to search and icon of an entry.
    fn entry_texts(&self, e: &Entry) -> Option<(String, String, Icon)> {
        match e {
            Entry::Symbol(k) => self.session.prj.symbol(k).map(|d| {
                let title = if d.plc_channel.is_some() { d.name.rsplit_once(" (").map_or(d.name,|(name,_)|name) } else { d.name };
                (tr(title).to_string(), format!("{} {} {}", d.name, d.letter, d.category.title()), Icon::Symbol)
            }),
            Entry::Macro(n) => self.macro_lib.get(n).map(|m| (m.name.clone(), format!("{} {}", m.category, m.description), Icon::Macro)),
            Entry::Part(n) => parts::lookup(&self.session.prj, Some(&self.parts_db), n).or_else(|| openecraft_canvas::panel_ui::installation_part(&self.session.prj, &self.parts_db, n)).map(|p| (p.number.clone(), format!("{} {} {}", p.description, p.manufacturer, p.group), Icon::Parts)),
            Entry::Family(k) => openecraft_core::families::get(self.family_source(k), k).map(|f| {
                let prj = self.family_source(k);
                // Under the name: the parameters of the family (number, protection …).
                let about = openecraft_core::families::summary(prj, k);
                // A family built on another one under it, with the base's name.
                let title = match openecraft_core::families::get(prj, &f.parent) {
                    Some(base) if base.key != f.key => format!("{} › {}", openecraft_core::families::title(base), openecraft_core::families::title(f)),
                    _ => openecraft_core::families::title(f),
                };
                // Where it comes from, unless it is built in as it is.
                let origin = openecraft_core::families::library::origin(&self.library.prj, &self.session.prj, k);
                let title = if origin == (openecraft_core::families::library::Origin { builtin: true, ..Default::default() }) { title } else { format!("{title}  ({})", origin.short()) };
                (title, about, Icon::Device)
            }),
            Entry::Preset(k, p) => {
                let prj = self.family_source(k);
                let f = openecraft_core::families::get(prj, k)?;
                let (of, preset) = openecraft_core::families::presets(prj, k).into_iter().find(|(_, x)| x.key == *p)?;
                let os = openecraft_core::families::options(prj, k);
                let named: Vec<String> = preset.options.iter().filter_map(|o| os.iter().find(|(_, x)| x.key == *o).map(|(of, x)| openecraft_core::families::name_of(of, &x.name))).collect();
                // Under its family: the family's name before it.
                let title = format!("{} › {}", openecraft_core::families::title(f), openecraft_core::families::name_of(of, &preset.name));
                Some((title, named.join(", "), Icon::Device))
            }
        }
    }

    /// Where family `k` is defined: the project's own version, else the user's library
    /// (which may change a built-in family), else the built-in one.
    fn family_source(&self, k: &str) -> &Project {
        let own = |p: &Project| p.property_db.families.iter().any(|f| f.key == k);
        if !own(&self.session.prj) && (own(&self.library.prj) || openecraft_core::families::get(&self.session.prj, k).is_none()) { &self.library.prj } else { &self.session.prj }
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn insert_center_pane(&mut self, ui: &mut egui::Ui) {
        let mut pick: Option<Pick> = None;
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            openecraft_ui::ui_kit::row_from_right(ui, |ui| {
                let r = icons::button(ui, Icon::Dots, tr("Favorites"));
                egui::Popup::menu(&r).show(|ui| {
                    let ctx = ui.ctx().clone();
                    if ui.button(tr("Export favorites…")).clicked() {
                        let json = self.insert_center.favorites_json();
                        self.export(&ctx, "favorites.json".into(), (tr("Favorites (JSON)"), "json"), json);
                        ui.close();
                    }
                    if ui.button(tr("Import favorites…")).clicked() {
                        self.io.open(&ctx, Purpose::Favorites);
                        ui.close();
                    }
                });
                let (icon, tip) = if self.insert_center.tiles { (Icon::List, tr("Show as list")) } else { (Icon::Grid, tr("Show as tiles")) };
                if icons::button(ui, icon, tip).clicked() {
                    self.insert_center.tiles = !self.insert_center.tiles;
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    icons::show(ui, Icon::Find, 16.0);
                    let w = ui.available_width().max(60.0);
                    let r = ui.add(egui::TextEdit::singleline(&mut self.insert_center.query).hint_text(tr("Search (* and ? as placeholders)…")).desired_width(w));
                    if r.changed() && !self.insert_center.query.is_empty() {
                        self.lib_filter.clear();
                    }
                });
            });
        });
        // In a room of the building the same Insert center places into the room: the
        // device families and the parts that go on its walls.
        let room = self.active_doc == Pane::LayoutView && self.panel_ui.in_room;
        if room {
            ui.label(RichText::new(tr("Into the room")).strong()).on_hover_text(tr("The building view is active: a device family or a part clicked goes on a wall of the room shown"));
            let (edit, next) = self.panel_ui.insert_center_room(ui, &self.session.prj, &self.parts_db, &self.library.prj);
            if let Some(k) = edit {
                self.symed.edit_family(&k);
            }
            if let Some(c) = next {
                self.place_in_room(Some(c), None);
            }
            ui.separator();
        } else if self.family_being_placed().is_some() {
            self.insert_center_family(ui);
            ui.separator();
        }
        let searching = !self.insert_center.query.trim().is_empty();
        egui::ScrollArea::vertical().id_salt("insert_center").auto_shrink([false, false]).show(ui, |ui| {
            if !searching {
                for (title, mut list, moves) in [(tr("Favorites"), self.insert_center.shown_favorites(|e| self.entry_texts(e).is_some()), Moves::Favorites), (tr("Recently used"), self.insert_center.recent(), Moves::None)] {
                    if room {
                        list.retain(|e| matches!(e, Entry::Family(_) | Entry::Preset(..) | Entry::Part(_)));
                    }
                    if list.is_empty() {
                        continue;
                    }
                    openecraft_ui::ui_kit::card(ui, |ui| {
                        openecraft_ui::ui_kit::card_header(ui, title);
                        self.entry_tiles(ui, list.len(), |i| &list[i], moves, &mut pick);
                    });
                    ui.add_space(6.0);
                }
            }
            // Device families: a device with variant and options (chosen in its
            // properties); the installation symbol and the 3D model come in the building.
            // As a tree: each family, then those built on it; the families of the user's
            // library too (taken into the project when placed).
            let mut all = openecraft_core::families::all(&self.session.prj);
            all.extend(self.library.prj.property_db.families.iter().filter(|f| openecraft_core::families::get(&self.session.prj, &f.key).is_none()));
            let order = openecraft_core::families::tree_order(&all);
            // A base family without variants (the plain socket outlet) only groups the
            // families built on it: it is not placed.
            let fams: Vec<Entry> = order
                .into_iter()
                .filter(|f| openecraft_core::families::placeable(&self.session.prj, &f.key) || openecraft_core::families::placeable(&self.library.prj, &f.key))
                .flat_map(|f| {
                    // Each family with its presets under it (the outdoor socket outlet).
                    let prj = self.family_source(&f.key);
                    std::iter::once(Entry::Family(f.key.clone())).chain(openecraft_core::families::presets(prj, &f.key).into_iter().map(|(_, p)| Entry::Preset(f.key.clone(), p.key.clone())))
                })
                .filter(|e| !searching || self.entry_texts(e).is_some_and(|(title, about, _)| self.insert_center.matches(&[&title, &about, &e.key()])))
                .collect();
            egui::CollapsingHeader::new(RichText::new(tr_fmt!("Device families ({})", fams.len())).strong()).id_salt("ic_families").default_open(true).open(searching.then_some(!fams.is_empty())).show(ui, |ui| {
                if room {
                    ui.weak(tr("Placed in the room as the part of its first variant; variant and options above, before the click on the wall."));
                } else {
                    ui.weak(tr("Placed as a device of its first variant; variant and options above, before the click into the page; the installation symbol in the building."));
                }
                self.entry_rows(ui, &fams, &mut pick);
            });
            if room {
                // The parts that go on the walls, by kind; those of a device family as
                // the family.
                let prj = &self.session.prj;
                let kinds: Vec<(&str, &str, Vec<Entry>)> = openecraft_canvas::panel_ui::installation_parts(prj, &self.parts_db)
                    .into_iter()
                    .map(|(title, long, parts)| {
                        let mut list: Vec<Entry> = Vec::new();
                        for p in parts {
                            let family = openecraft_core::families::of_part(prj, &p.number).map(|c| c.family);
                            let name = family.as_deref().and_then(|f| openecraft_core::families::get(prj, f)).map(openecraft_core::families::title).unwrap_or_default();
                            if searching && !self.insert_center.matches(&[&p.number, &p.description, &p.manufacturer, &p.subgroup, &name]) {
                                continue;
                            }
                            let e = family.map_or_else(|| Entry::Part(p.number.clone()), Entry::Family);
                            if !list.contains(&e) {
                                list.push(e);
                            }
                        }
                        (title, long, list)
                    })
                    .collect();
                for (title, long, list) in kinds {
                    let r = egui::CollapsingHeader::new(RichText::new(format!("{}  ({})", tr(title), list.len())).strong()).id_salt(("ic_room", title)).default_open(false).open(searching.then_some(!list.is_empty())).show(ui, |ui| {
                        self.entry_rows(ui, &list, &mut pick);
                        if openecraft_canvas::panel_ui::is_heating_kind(title) {
                            if let Some(n) = self.panel_ui.generic_manifold(ui) {
                                pick = Some(Pick::Insert(Entry::Part(n)));
                            }
                        }
                    });
                    r.header_response.on_hover_text(tr(long));
                }
                ui.separator();
                ui.weak(tr("Symbols, macros and devices go into the schematic: they are shown when a page is active."));
                return;
            }
            // Symbols: the user's libraries, then the built-in symbols by their item numbers.
            let groups = self.insert_catalog.get(&self.session.prj, &self.parts_db, &self.insert_center);
            egui::CollapsingHeader::new(RichText::new(tr("Symbols")).strong()).id_salt("ic_symbols").default_open(true).open(searching.then_some(true)).show(ui, |ui| {
                for node in groups.iter() {
                    self.catalog_node(ui, node, &[], searching, &mut pick);
                }
            });
            // Macros of the macro library by their category paths.
            let macros = self.insert_catalog.macros(&self.macro_lib, &self.insert_center);
            let count = macros.count;
            egui::CollapsingHeader::new(RichText::new(tr_fmt!("Macros ({})", count)).strong()).id_salt("ic_macros").open(searching.then_some(count > 0)).show(ui, |ui| {
                for node in &macros.children {
                    self.catalog_node(ui, node, &[], searching, &mut pick);
                }
                self.numbered_rows(ui, &macros.items, &[], &mut pick);
                if count == 0 {
                    ui.weak(tr("(no entries)"));
                }
            });
            // Devices: parts with function templates (the first function is placed).
            let mut devices: Vec<Entry> = Vec::new();
            let mut found = 0;
            for p in self.session.prj.parts.iter().chain(self.parts_db.parts.iter()) {
                if p.functions.is_empty() && !p.has_eplan_representations() {
                    continue;
                }
                if searching && !self.insert_center.matches(&[&p.number, &p.description, &p.manufacturer, &p.group]) {
                    continue;
                }
                let e = Entry::Part(p.number.clone());
                if !devices.contains(&e) {
                    found += 1;
                    if devices.len() < DEVICES_SHOWN {
                        devices.push(e);
                    }
                }
            }
            egui::CollapsingHeader::new(RichText::new(tr_fmt!("Devices ({})", found)).strong())
                .id_salt("ic_devices").default_open(true)
                .open(searching.then_some(!devices.is_empty()))
                .show(ui, |ui| {
                    ui.weak(tr("Parts with functions: the device gets the part, its first function is placed."));
                    self.entry_rows(ui, &devices, &mut pick);
                    if let Some(part) = self.insert_center.variant_part.as_ref().and_then(|n| parts::lookup(&self.session.prj, Some(&self.parts_db), n)) {
                        ui.separator();
                        let plc = part.eplan_variants.iter().any(|v| !v["symbol"]["plc_channel"].is_null());
                        egui::CollapsingHeader::new(tr("Representations")).id_salt(("variants",&part.number)).default_open(!plc).show(ui,|ui| {
                        for v in &part.eplan_variants {
                            let Some(key) = v["symbol"]["key"].as_str() else {
                                ui.weak(v["error"].as_str().map_or_else(|| v.to_string(), str::to_owned));
                                continue;
                            };
                            ui.horizontal(|ui| {
                                let preview = symbol_icon(ui, &self.session.prj, key, egui::vec2(64.,48.));
                                let title = v["symbol"]["name"].as_str().unwrap_or(key);
                                let caption = v["symbol"]["plc_channel"]["designation"].as_str().map(|channel| format!("{title} · {channel}"));
                                let button = ui.button(caption.as_deref().unwrap_or(title)).on_hover_text(v["description"].as_str().unwrap_or(""));
                                if preview.clicked() || button.clicked() {
                                    pick = Some(Pick::Variant(part.number.clone(), key.to_owned()));
                                }
                            });
                            if let Some(warnings) = v["warnings"].as_array().filter(|list| !list.is_empty()) {
                                ui.weak(warnings.iter().filter_map(|w| w.as_str()).collect::<Vec<_>>().join(", "));
                            }
                            if let Some(missing)=v["unresolved"].as_array().filter(|refs|!refs.is_empty()){
                                egui::CollapsingHeader::new(tr_fmt!("Unresolved placements ({})",missing.len())).id_salt((&part.number,key,"unresolved")).show(ui,|ui|{
                                    for r in missing {
                                        let master=r["master"].as_str().unwrap_or("");
                                        let designations=r["designations"].as_array().into_iter().flatten().filter_map(|p|p.as_str()).collect::<Vec<_>>().join("; ");
                                        ui.horizontal(|ui|{
                                            if let Some((lib_id,_))=master.rsplit_once('/') {
                                                let review=format!("user:pdf-review:{}",lib_id.replace('/',":"));
                                                if self.session.prj.symbol(&review).is_some(){
                                                    symbol_icon(ui,&self.session.prj,&review,egui::vec2(48.,32.)).on_hover_text(tr("Reference artwork without pin anchors"));
                                                }
                                            }
                                            ui.label(format!("{}  {}  {}  {}",master,r["object"].as_str().unwrap_or(""),r["plug"].as_str().unwrap_or(""),designations)).on_hover_text(r["reason"].as_str().unwrap_or(""));
                                        });
                                    }
                                });
                            }
                        }
                        });
                    }
                    if found > devices.len() {
                        ui.colored_label(crate::style::warning(), tr_fmt!("{} of {} devices shown – refine the search", devices.len(), found));
                    }
                });
            // Unplaced functions of the project.
            let prj = &self.session.prj;
            let unplaced: Vec<_> = self.unplaced_cache.get(prj, &self.parts_db, self.session.history.rev).iter()
                .filter(|u| !searching || self.insert_center.matches(&[&u.tag, &u.title, &u.label])).collect();
            egui::CollapsingHeader::new(RichText::new(tr_fmt!("Unplaced ({})", unplaced.len())).strong())
                .id_salt("ic_unplaced")
                .open(searching.then_some(!unplaced.is_empty()))
                .show(ui, |ui| {
                    ui.weak(tr("Drag an entry into the page, or click it and then click into the page."));
                    visible_rows(ui, ui.spacing().interact_size.y, unplaced.len(), |ui, index| {
                        let u = unplaced[index];
                        let payload = crate::editor::PlacePayload { symbol: u.symbol, tag: u.tag.clone(), label: u.label.clone(), pins: u.pins.clone() };
                        let r = super::drag_source(ui, ui.make_persistent_id(("ic_unplaced", &u.tag, &u.title)), payload, |ui| ui.link(format!("{}  {}", u.tag, u.title)));
                        if r.clicked() {
                            pick = Some(Pick::Unplaced(u.clone()));
                        }
                    });
                });
        });
        match pick {
            Some(Pick::Insert(e)) if room => self.insert_in_room(ui.ctx(), e),
            Some(Pick::Insert(e)) => {
                self.insert_entry(ui.ctx(), e);
                if let Some(m) = self.insert_center.problem.take() {
                    self.notify_warning(ui.ctx(), m);
                }
            }
            Some(Pick::Favorite(e)) => self.insert_center.toggle_favorite(&e),
            Some(Pick::MoveFavorite(key, before)) => {
                self.insert_center.move_favorite(&key, before.as_deref());
            }
            Some(Pick::MoveSymbol(key, before)) => {
                self.named_step(&ui.ctx().clone(), "move_symbol", super::plugins_ui::move_args(serde_json::json!({ "symbol": key }), before));
            }
            Some(Pick::Variant(number,key)) => self.arm_part(ui.ctx(), &number, Some(&key)),
            Some(Pick::Unplaced(u)) => {
                self.set_tool(Tool::Place(u.symbol));
                self.editor.place_tag = Some(u.tag.clone());
                self.editor.place_once = Some((u.label, u.pins));
            }
            None => {}
        }
    }

    /// A node of the symbol or macro tree (its id is its prefix): the nodes below it, then its
    /// entries with their item numbers; `path` holds the titles of the nodes above it.
    fn catalog_node<'a>(&self, ui: &mut egui::Ui, node: &'a CatalogNode, path: &[&'a str], searching: bool, pick: &mut Option<Pick>) {
        let mut path = path.to_vec();
        path.push(&node.title);
        egui::CollapsingHeader::new(format!("{} ({})", node.title, node.count))
            .id_salt(("ic_node", &node.prefix))
            .default_open(node.initially_open)
            .open(searching.then_some(true))
            .show(ui, |ui| {
                for child in &node.children {
                    self.catalog_node(ui, child, &path, searching, pick);
                }
                self.numbered_rows(ui, &node.items, &path, pick);
            });
    }

    /// Entries of the tree with their item numbers, dim at the right; the tooltip of a number
    /// is the path of nodes it lies in. Only the rows shown format their numbers.
    fn numbered_rows(&self, ui: &mut egui::Ui, items: &[(Option<ItemNumber>, Entry)], path: &[&str], pick: &mut Option<Pick>) {
        if self.insert_center.tiles {
            self.entry_tiles(ui, items.len(), |i| &items[i].1, Moves::Symbols, pick);
            return;
        }
        self.rows(ui, items.len(), |i| (&items[i].1, items[i].0.as_ref()), path, pick);
    }

    /// Entries as rows with a small preview; right click or the star adds a favorite.
    fn entry_rows(&self, ui: &mut egui::Ui, list: &[Entry], pick: &mut Option<Pick>) {
        if self.insert_center.tiles {
            self.entry_tiles(ui, list.len(), |i| &list[i], Moves::None, pick);
            return;
        }
        self.rows(ui, list.len(), |i| (&list[i], None), &[], pick);
    }

    /// The rows of [`Self::entry_rows`]: `entry` gives the entry of a row and its item number,
    /// shown with the path of nodes it lies in as its tooltip.
    fn rows<'a>(&self, ui: &mut egui::Ui, len: usize, entry: impl Fn(usize) -> (&'a Entry, Option<&'a ItemNumber>), path: &[&str], pick: &mut Option<Pick>) {
        let active = match &self.editor.tool {
            Tool::Place(k) => Some(Entry::Symbol(k.to_string())),
            _ => None,
        };
        visible_rows(ui, 26.0_f32.max(ui.spacing().interact_size.y), len, |ui, index| {
            let (e, number) = entry(index);
            let Some((title, _, icon)) = self.entry_texts(e) else { return };
            ui.horizontal(|ui| {
                let preview = match e {
                    Entry::Symbol(k) => symbol_icon(ui, &self.session.prj, k, egui::vec2(36.0, 26.0)),
                    _ => icons::show(ui, icon, 22.0).interact(egui::Sense::click()),
                };
                // Symbols: the identifying letter as a badge; parts and macros: the
                // description. The whole text shows on hover (the pane may clip it).
                let (letter, about) = match e {
                    Entry::Symbol(k) => (self.session.prj.symbol(k).map(|d| d.letter.to_string()).unwrap_or_default(), String::new()),
                    Entry::Part(n) => (String::new(), parts::lookup(&self.session.prj, Some(&self.parts_db), n).map(|p| p.description.clone()).unwrap_or_default()),
                    Entry::Macro(n) => (String::new(), self.macro_lib.get(n).map(|m| m.description.clone()).unwrap_or_default()),
                    Entry::Family(_) | Entry::Preset(..) => (String::new(), self.entry_texts(e).map(|(_, v, _)| v).unwrap_or_default()),
                };
                let mut full = if about.is_empty() { title.clone() } else { format!("{title} – {about}") };
                // The abbreviations and synonyms the search finds the entry by.
                let keywords = openecraft_core::keywords::keywords(&full);
                if !keywords.is_empty() {
                    full = format!("{full}
{}", tr_fmt!("Keywords: {}", keywords));
                }
                let text = title.clone();
                let selected = active.as_ref() == Some(e);
                // Star and letter stay at the right edge; a long title is shortened
                // (the whole text shows on hover).
                let fav = self.insert_center.is_favorite(e);
                let (lbl, star) = ui
                    .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let star = icons::toggle_button(ui, if fav { Icon::StarFilled } else { Icon::Star }, tr("Favorite"), fav);
                        if !letter.is_empty() {
                            ui.label(RichText::new(&letter).monospace().weak()).on_hover_text(tr_fmt!("Identifying letter: {}", letter));
                        }
                        if let Some(number) = number {
                            let number = number.to_string();
                            let tip = path.iter().copied().chain([number.as_str()]).collect::<Vec<_>>().join(" › ");
                            ui.label(RichText::new(number.as_str()).weak()).on_hover_text(tip);
                        }
                        let lbl = ui
                            .with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                let label = |ui: &mut egui::Ui| ui.add(egui::Button::selectable(selected, text.as_str()).truncate());
                                // Symbols can be dragged into the page as well.
                                let lbl = if let Entry::Part(number) = e {
                                    openecraft_ui::part_editor::drag_row(ui, true, number, label)
                                } else if let Some(symbol) = e.symbol_key(&self.session.prj) {
                                    let payload = crate::editor::PlacePayload { symbol, tag: String::new(), label: String::new(), pins: Vec::new() };
                                    super::drag_source(ui, ui.make_persistent_id(("ic_drag", symbol)), payload, label)
                                } else {
                                    label(ui)
                                };
                                if letter.is_empty() && !about.is_empty() {
                                    ui.add(egui::Label::new(RichText::new(&about).weak()).truncate());
                                }
                                lbl
                            })
                            .inner;
                        (lbl.on_hover_text(&full), star)
                    })
                    .inner;
                if preview.clicked() || lbl.clicked() {
                    *pick = Some(Pick::Insert(e.clone()));
                }
                if star.clicked() {
                    *pick = Some(Pick::Favorite(e.clone()));
                }
                lbl.context_menu(|ui| {
                    if ui.button(if fav { tr("Remove from favorites") } else { tr("Add to favorites") }).clicked() {
                        *pick = Some(Pick::Favorite(e.clone()));
                        ui.close();
                    }
                    self.symbol_move_buttons(ui, e, len, |i| entry(i).0, pick);
                });
            });
        });
    }

    /// Move up and Move down in the context menu of `e`, a symbol of the project library: among the
    /// `len` entries shown with it, all of its library.
    fn symbol_move_buttons<'a>(&self, ui: &mut egui::Ui, e: &Entry, len: usize, entry: impl Fn(usize) -> &'a Entry, pick: &mut Option<Pick>) {
        let Entry::Symbol(key) = e else { return };
        if !key.starts_with(openecraft_core::symlib::PREFIX) {
            return;
        }
        let shown: Vec<&str> = (0..len)
            .filter_map(|i| match entry(i) {
                Entry::Symbol(k) => Some(k.as_str()),
                _ => None,
            })
            .collect();
        let Some(at) = shown.iter().position(|k| *k == key.as_str()) else { return };
        for (up, title) in [(true, tr("Move up")), (false, tr("Move down"))] {
            let there = if up { at > 0 } else { at + 1 < shown.len() };
            if ui.add_enabled(there, egui::Button::new(title)).clicked() {
                *pick = self.session.prj.symbols.move_step(key, &shown, up).map(|(key, before)| Pick::MoveSymbol(key, before));
                ui.close();
            }
        }
    }

    /// Entries as tiles (favorites, recently used, tile view); the favorites and the symbols of a
    /// project library move up and down in their context menu.
    fn entry_tiles<'a>(&self, ui: &mut egui::Ui, len: usize, entry: impl Fn(usize) -> &'a Entry, moves: Moves, pick: &mut Option<Pick>) {
        // Only the keys of the favorites are needed in every frame.
        let keys: Vec<String> = if moves == Moves::Favorites { (0..len).map(|i| entry(i).key()).collect() } else { Vec::new() };
        let columns = ((ui.available_width() + ui.spacing().item_spacing.x) / (64.0 + ui.spacing().item_spacing.x)).floor().max(1.0) as usize;
        let height = 40.0 + ui.spacing().item_spacing.y + 2.0 * egui::TextStyle::Small.resolve(ui.style()).size * 1.5;
        visible_rows(ui, height, len.div_ceil(columns), |ui, row| {
            ui.horizontal(|ui| {
            for index in (row * columns..len).take(columns) {
                let e = entry(index);
                let Some((title, _, icon)) = self.entry_texts(e) else { continue };
                ui.vertical(|ui| {
                    ui.set_width(64.0);
                    let r = match e {
                        Entry::Symbol(k) => match e.symbol_key(&self.session.prj) {
                            Some(symbol) => {
                                let payload = crate::editor::PlacePayload { symbol, tag: String::new(), label: String::new(), pins: Vec::new() };
                                super::drag_source(ui, ui.make_persistent_id(("ic_drag", symbol)), payload, |ui| symbol_icon(ui, &self.session.prj, k, egui::vec2(56.0, 40.0)))
                            }
                            None => symbol_icon(ui, &self.session.prj, k, egui::vec2(56.0, 40.0)),
                        },
                        Entry::Part(n) => openecraft_ui::part_editor::drag_row(ui, true, n, |ui| icons::show(ui, icon, 40.0).interact(egui::Sense::click())),
                        // A device family as it is placed: its real picture (P22c), not an icon.
                        Entry::Family(k) | Entry::Preset(k, _) => self.family_tile(ui, e, k).unwrap_or_else(|| icons::show(ui, icon, 40.0).interact(egui::Sense::click())),
                        _ => icons::show(ui, icon, 40.0).interact(egui::Sense::click()),
                    };
                    // Bound the caption to two lines so scrolling can skip entire tile rows.
                    let mut caption = egui::text::LayoutJob::simple(title.clone(), egui::TextStyle::Small.resolve(ui.style()), ui.visuals().text_color(), 64.0);
                    caption.wrap.max_rows = 2;
                    ui.add(egui::Label::new(caption).wrap()).on_hover_text(&title);
                    let r = r.on_hover_text(&title);
                    if r.clicked() {
                        *pick = Some(Pick::Insert(e.clone()));
                    }
                    let fav = self.insert_center.is_favorite(e);
                    r.context_menu(|ui| {
                        if ui.button(if fav { tr("Remove from favorites") } else { tr("Add to favorites") }).clicked() {
                            *pick = Some(Pick::Favorite(e.clone()));
                            ui.close();
                        }
                        if moves == Moves::Symbols {
                            self.symbol_move_buttons(ui, e, len, &entry, pick);
                        }
                        if moves == Moves::Favorites {
                            for (up, title) in [(true, tr("Move up")), (false, tr("Move down"))] {
                                let step = openecraft_core::model::list_step(&keys, index, up);
                                if ui.add_enabled(step.is_some(), egui::Button::new(title)).clicked() {
                                    *pick = step.map(|(key, before)| Pick::MoveFavorite(key, before));
                                    ui.close();
                                }
                            }
                        }
                    });
                });
            }
            });
        });
    }

    /// The picture of family `k` of tile `e` (a family: its first variant, a preset: its variant
    /// and options) as the Insert center shows it while it is placed: the plan symbol on an
    /// installation plan, else the schematic symbol (P22c: "Recently used" showed an icon).
    fn family_tile(&self, ui: &mut egui::Ui, e: &Entry, k: &str) -> Option<egui::Response> {
        let prj = self.family_source(k);
        let first = openecraft_core::families::choice(prj, k, &openecraft_core::families::variants(prj, k).first().map(|(_, v)| v.key.clone()).unwrap_or_default(), &[]);
        let c = match e {
            Entry::Preset(_, p) => openecraft_core::families::apply_preset(prj, k, p, &first)?,
            _ => first,
        };
        super::symbol_editor::family::family_picture(ui, prj, k, self.family_view(), c.variant(), &c.options(), egui::vec2(56.0, 40.0))
    }

    /// The drawing of a family the Insert center shows: the plan symbol on an installation plan,
    /// else the schematic symbol (with the part beside it; the 3D model in the building).
    fn family_view(&self) -> super::symbol_editor::family::View {
        let plan = self.session.prj.pages.get(self.session.page).is_some_and(|pg| matches!(pg.kind, openecraft_core::model::PageKind::InstallationPlan(_)));
        if plan { super::symbol_editor::family::View::Plan } else { super::symbol_editor::family::View::Schematic }
    }

    /// Starts placing an entry.
    fn insert_entry(&mut self, ctx: &egui::Context, e: Entry) {
        match &e {
            Entry::Symbol(k) => {
                let Some(key) = self.session.prj.next_picker_symbol(k) else { return };
                self.set_tool(Tool::Place(key));
                self.editor.place_tag = None;
                self.editor.place_rot = 0;
                self.editor.place_mirror = false;
            }
            Entry::Macro(n) => {
                let Some(m) = self.macro_lib.get(n).cloned() else { return };
                let values = Default::default();
                let page = self.session.page;
                match insert_center_step(&mut self.session, Step::Macro(page, m.clone(), BTreeMap::clone(&values))) {
                    Err(e) => {
                        self.notify_warning(ctx, e);
                        return;
                    }
                    // The dialog asks, then inserts the macro like the macro list does.
                    Ok(Done::Missing(missing)) => self.ask_macro_properties(m, missing),
                    Ok(Done::Page(at)) => self.goto_page(at, 0),
                    Ok(_) => {
                        self.set_tool(Tool::Insert);
                        self.editor.insert = Some(m.resolve(&values));
                        self.editor.insert_macro = Some((m, values));
                    }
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
                        if let Err(e) = insert_center_step(&mut self.session, Step::Install(variants)) {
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
            Entry::Preset(k, p) => {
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
            if let Err(e) = edit_copy(&mut self.session, "add_family_part", |prj| {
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

    /// The family chosen in the Insert center while its part is being placed in the
    /// schematic.
    fn family_being_placed(&self) -> Option<&openecraft_core::model::families::FamilyChoice> {
        let c = self.insert_center.family.as_ref()?;
        let r = openecraft_core::families::resolve_choice(&self.session.prj, c).ok()?;
        (matches!(self.editor.tool, Tool::Place(_)) && self.editor.place_part.as_deref() == Some(r.part.as_str())).then_some(c)
    }

    /// The device family being placed in the schematic, as in a room of the building: the
    /// family with its button to the symbol editor, the 3D model of the part, the variant
    /// and the options (another choice places another part).
    fn insert_center_family(&mut self, ui: &mut egui::Ui) {
        let Some(c) = self.family_being_placed().cloned() else { return };
        let prj = &self.session.prj;
        if openecraft_canvas::panel_ui::family_ui::family_header(ui, prj, &self.library.prj, &c.family) {
            self.symed.edit_family(&c.family);
        }
        let Ok(r) = openecraft_core::families::resolve_choice(prj, &c) else { return };
        // In the schematic its schematic symbol as the variant and options draw it, on an
        // installation plan its plan symbol, with the part beside it (the 3D model in the
        // building).
        let view = self.family_view();
        let tip = if super::symbol_editor::family::is_plan(view) { tr("Plan symbol of the variant with its options") } else { tr("Schematic symbol of the variant with its options") };
        if let Some(p) = parts::lookup(prj, Some(&self.parts_db), &r.part) {
            ui.horizontal_top(|ui| {
                let w = (ui.available_width() * 0.45).clamp(120.0, 320.0);
                super::symbol_editor::family::family_picture(ui, prj, &c.family, view, &r.variant, &r.options, egui::vec2(w, 0.75 * w))
                    .map(|resp| resp.on_hover_text(tip));
                ui.vertical(|ui| {
                    ui.label(RichText::new(p.number.as_str()).strong());
                    ui.add(egui::Label::new(p.description.as_str()).wrap());
                });
            });
        }
        if let Some(next) = openecraft_canvas::panel_ui::family_ui::choice_buttons(ui, prj, &c) {
            self.arm_family(ui.ctx(), next);
        }
    }

    /// Starts placing an entry in the room shown: a device family as the part of its
    /// first variant, a part as it is; others as in the schematic.
    fn insert_in_room(&mut self, ctx: &egui::Context, e: Entry) {
        match &e {
            Entry::Family(k) | Entry::Preset(k, _) => self.family_into_project(k),
            Entry::Part(_) => {}
            _ => return self.insert_entry(ctx, e),
        }
        // A family as the part of its choice (a preset's), a part as it is.
        let choice = match &e {
            Entry::Family(k) => Some(openecraft_core::families::initial(&self.session.prj, k)),
            Entry::Preset(k, p) => {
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
        let done = edit_copy(&mut self.session, "place_installation_part", |prj| {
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

    pub(super) fn arm_part(&mut self, ctx: &egui::Context, number: &str, key: Option<&str>) {
        let Some(p) = parts::lookup(&self.session.prj, Some(&self.parts_db), number).cloned() else { return };
        let window = p.eplan_variants.iter().find(|v| key.is_some() && v["symbol"]["key"].as_str() == key).and_then(|v| openecraft_core::macros::eplan_window_of(v.as_ref()));
        if let Some((variant, m)) = window {
            // The device symbols too, and an older unedited definition is refreshed, as `install` does.
            if openecraft_core::symlib::ema::install_changes(&self.session.prj.symbols, std::slice::from_ref(&variant)) {
                if let Err(e) = insert_center_step(&mut self.session, Step::Install(vec![variant])) {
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
        let choice = match openecraft_core::symlib::ema::part_symbol_ready(&self.session.prj, &p, key) {
            openecraft_core::symlib::ema::Ready::Symbol(choice) => choice,
            openecraft_core::symlib::ema::Ready::NeedsInstall => match insert_center_step(&mut self.session, Step::PartSymbol(Box::new(p.clone()), key.map(str::to_owned))) {
                Ok(Done::Symbol(choice)) => choice,
                Ok(_) => None,
                Err(e) => {
                    self.notify_warning(ctx, e);
                    return;
                }
            },
        };
        let Some((sym, pins)) = choice.or_else(|| if key.is_none() { openecraft_core::unplaced::part_symbol(&p) } else { None }) else { return };
        self.set_tool(Tool::Place(sym));
        self.editor.place_tag = None;
        if key.is_some() || !self.session.prj.symbol(sym).is_some_and(|d| d.plc_channel.is_some()) {
            self.editor.place_once = Some((String::new(), pins));
        }
        self.editor.place_part = Some(number.into());
    }
}

#[cfg(test)]
mod tests;
