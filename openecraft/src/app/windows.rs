//! The dialogs that stay windows (project and page properties, part selection, export
//! parameters, workspaces), the progress of opening a project, the Reports pane and the
//! keyboard shortcuts.

use super::*;
use crate::shortcuts::Shortcut;
use openecraft_core::analysis::{Progress, Step};

/// Least width of the name and value fields of a project property.
const PROPERTY_NAME_WIDTH: f32 = 120.0;
const PROPERTY_VALUE_WIDTH: f32 = 160.0;
/// Least height of the list of project properties before it scrolls.
const PROPERTY_LIST_HEIGHT: f32 = 200.0;

/// Widths of the name and value fields of a project property in a row `width` wide that
/// also holds a button `button` wide, `gap` between them: the name gets two fifths, the
/// value the rest, neither less than its least width. Set explicitly because egui
/// keeps a grid column as narrow as it was in the first frame.
pub(super) fn property_widths(width: f32, button: f32, gap: f32) -> (f32, f32) {
    let rest = width - button - 2.0 * gap;
    let name = (rest * 0.4).max(PROPERTY_NAME_WIDTH);
    (name, (rest - name).max(PROPERTY_VALUE_WIDTH))
}

/// Renames the project property `old` to `new` unless `new` is empty or taken; true
/// when renamed.
pub(super) fn rename_property(props: &mut std::collections::BTreeMap<String, String>, old: &str, new: String) -> bool {
    if new.is_empty() || props.contains_key(&new) {
        return false;
    }
    match props.remove(old) {
        Some(v) => {
            props.insert(new, v);
            true
        }
        None => false,
    }
}

/// The rows of the project info (name to revision) in a grid of two columns: of the
/// open project and of a project of the project server.
pub(super) fn info_rows(ui: &mut egui::Ui, info: &mut openecraft_core::model::ProjectInfo) {
    let line = |ui: &mut egui::Ui, text: &mut String| ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY));
    ui.label(tr("Project name"));
    line(ui, &mut info.name);
    ui.end_row();
    ui.label(tr("Description"));
    ui.add(egui::TextEdit::multiline(&mut info.description).desired_width(f32::INFINITY));
    ui.end_row();
    ui.label(tr("Company"));
    line(ui, &mut info.company);
    ui.end_row();
    ui.label(tr("Created by"));
    line(ui, &mut info.creator);
    ui.end_row();
    ui.label(tr("Date"));
    line(ui, &mut info.date);
    ui.end_row();
    ui.label(tr("Revision"));
    line(ui, &mut info.revision);
    ui.end_row();
}

/// The free project properties: a list at most `height` high that scrolls, and the
/// button that adds one.
pub(super) fn property_list(ui: &mut egui::Ui, props: &mut std::collections::BTreeMap<String, String>, height: f32) {
    ui.label(RichText::new(tr("Project properties")).strong()).on_hover_text(tr("Shown in title blocks with {prop:Name}"));
    let mut remove = None;
    let mut rename = None;
    egui::ScrollArea::vertical().id_salt("prjprops").max_height(height).auto_shrink([false, true]).show(ui, |ui| {
        let gap = ui.spacing().item_spacing.x;
        // A floating scroll bar is drawn over the rows: keep the remove buttons clear of it.
        let scroll = &ui.spacing().scroll;
        let bar = if scroll.floating { scroll.bar_width + scroll.bar_inner_margin } else { 0.0 };
        let (name_w, value_w) = property_widths(ui.available_width() - bar, ui.spacing().interact_size.y, gap);
        for (k, v) in props.iter_mut() {
            ui.horizontal(|ui| {
                // The name is applied when the field loses focus: renaming
                // re-sorts the rows, so a rename per key stroke would move the
                // text cursor to another property.
                let id = ui.make_persistent_id(("prjprop", k.as_str()));
                let mut name = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| k.clone());
                let r = ui.add(egui::TextEdit::singleline(&mut name).id(id.with("edit")).desired_width(name_w));
                if r.lost_focus() && !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    rename = Some((k.clone(), name.clone()));
                }
                if r.has_focus() {
                    ui.data_mut(|d| d.insert_temp(id, name));
                } else {
                    ui.data_mut(|d| d.remove::<String>(id));
                }
                ui.add(egui::TextEdit::singleline(v).desired_width(value_w));
                if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                    remove = Some(k.clone());
                }
            });
        }
    });
    if let Some((old, new)) = rename {
        rename_property(props, &old, new);
    }
    if let Some(k) = remove {
        props.remove(&k);
    }
    if icons::text_button(ui, Icon::Plus, tr("Property")).clicked() {
        let mut n = props.len() + 1;
        while props.contains_key(&format!("Property{n}")) {
            n += 1;
        }
        props.insert(format!("Property{n}"), String::new());
    }
}

impl App {
    pub(super) fn closing_window(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.remote.poll_credentials();
        let credentials_busy = self.remote.sign_in.credential_changes_pending();
        let shutdown = self.shutdown.as_mut().expect("closing job");
        let complete = shutdown.poll();
        let step = shutdown.step();
        let mut cancel = false;
        egui::CentralPanel::default().show(ui, |_| {});
        egui::Modal::new(egui::Id::unique("closing_app")).show(&ctx, |ui| {
            ui.set_width(420.0);
            ui.heading(tr("Closing OpenECraft"));
            ui.label(RichText::new(&self.session.prj.info.name).strong());
            if let Some(error) = &shutdown.error {
                ui.colored_label(crate::style::error(), tr("Could not prepare the recovery data."));
                ui.label(error);
                cancel = ui.button(tr("Cancel")).clicked();
            } else {
                if credentials_busy { ui.label(tr("Finishing the sign-in changes on this device…")); }
                ui.label(tr_fmt!("Step {} of {}: {}", step + 1, crate::shutdown::STEPS.len(), tr(crate::shutdown::STEPS[step])));
                ui.add(egui::ProgressBar::new(step as f32 / crate::shutdown::STEPS.len() as f32).animate(true));
                ui.spinner();
            }
        });
        if cancel {
            self.shutdown = None;
            self.updater.restart = false;
        } else if complete && !credentials_busy {
            self.closing = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }

    pub(super) fn windows(&mut self, ctx: &egui::Context) {
        self.discard_window(ctx);
        self.reconnect_window(ctx);
        self.server_project_window(ctx);
        self.delete_page_window(ctx);
        self.remove_layout_window(ctx);
        self.export_form_window(ctx);
        self.import_form_window(ctx);
        self.save_layout_window(ctx);
        self.project_properties_window(ctx);
        self.parts_management_and_part_selection_window(ctx);
        self.page_properties_window(ctx);
        self.section_properties_window(ctx);
        self.whats_new_window(ctx);
        self.template_windows(ctx);
    }

    /// What is done while a project opens (its analysis is built in the background):
    /// the project, the step and how far it is, instead of the panes.
    pub(super) fn opening_window(&mut self, ui: &mut egui::Ui, progress: Progress) {
        let ctx = ui.ctx().clone();
        // Not a modal: the title bar stays usable (moving, minimizing, closing).
        self.bare_title_bar(ui);
        egui::CentralPanel::default().show(ui, |_| {});
        let steps = Step::ALL;
        let i = steps.iter().position(|s| *s == progress.step).unwrap_or(0);
        let within = if progress.total > 0 { progress.done as f32 / progress.total as f32 } else { 0.0 };
        let step = if progress.total > 0 { tr_fmt!("{} ({} of {})", progress.step.title(), progress.done + 1, progress.total) } else { progress.step.title().to_string() };
        let id = egui::Id::unique("opening_project");
        egui::Area::new(id).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).order(egui::Order::Foreground).show(&ctx, |ui| egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_width(420.0);
            ui.heading(tr("Opening the project"));
            ui.label(RichText::new(&self.session.prj.info.name).strong());
            if let Some(file) = &self.session.file_name {
                ui.weak(openecraft_ui::io::short_name(file));
            }
            ui.add_space(8.0);
            ui.label(tr_fmt!("Step {} of {}: {}", i + 1, steps.len(), step));
            ui.add(egui::ProgressBar::new((i as f32 + within) / steps.len() as f32).animate(true));
        }));
        // Laid out unseen in its first frame, then faded in: this frame drew it fully
        // once the fade is over (without threads the build stops the window after it).
        let faded = egui::AreaState::load(&ctx, id).and_then(|a| a.last_became_visible_at).is_some_and(|t| ctx.input(|i| i.time) - t >= f64::from(ctx.global_style().animation_time));
        if faded {
            self.session.opening_shown();
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }

    /// Asks before a new or opened project replaces one with unsaved changes or the
    /// window closes. After Save the action runs once the project is saved.
    fn discard_window(&mut self, ctx: &egui::Context) {
        if self.discard.pending().is_none() {
            return;
        }
        let saving = self.discard.saving();
        let mut answer = None;
        egui::Modal::new(egui::Id::unique("confirm_discard")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(tr_fmt!("{} has unsaved changes. Discard them?", self.session.prj.info.name));
            if saving {
                ui.weak(tr("Saving…"));
            } else if self.discard.not_saved {
                ui.colored_label(crate::style::error(), tr("The project was not saved."));
            }
            if !self.remote.kept_here().is_empty() {
                ui.label(tr("Some of your changes were not taken by the project server. Your version stays in the Project server pane, also after discarding."));
            }
            ui.add_space(8.0);
            ui.add_enabled_ui(!saving, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(tr("Save")).clicked() {
                        answer = Some(Some(true));
                    }
                    if ui.button(tr("Discard changes")).clicked() {
                        answer = Some(Some(false));
                    }
                    if ui.button(tr("Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        answer = Some(None);
                    }
                });
            });
        });
        match answer {
            Some(Some(true)) => {
                self.discard.save();
                self.run(ctx, Cmd::Save);
            }
            Some(Some(false)) => {
                if let Some(r) = self.discard.discard() {
                    self.perform(ctx, r);
                }
            }
            Some(None) => self.discard.cancel(),
            None => {}
        }
    }

    /// Asks before a page with contents is deleted.
    fn delete_page_window(&mut self, ctx: &egui::Context) {
        let Some(id) = self.confirm_delete_page else { return };
        let Some(page) = self.session.prj.pages.iter().position(|p| p.id == id) else {
            self.confirm_delete_page = None;
            return;
        };
        let name = self.session.prj.pages[page].name.clone();
        let items = self.session.page_items(page);
        let mut answer = None;
        egui::Modal::new(egui::Id::unique("confirm_delete_page")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(if items == 1 { tr_fmt!("Delete page {}? It holds 1 item.", name) } else { tr_fmt!("Delete page {}? It holds {} items.", name, items) });
            ui.weak(tr("Undo brings the page back."));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(tr("Delete page")).clicked() {
                    answer = Some(true);
                }
                if ui.button(tr("Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    answer = Some(false);
                }
            });
        });
        if let Some(delete) = answer {
            self.confirm_delete_page = None;
            if delete && self.session.may_delete_page(page, self.page_held_by_other(page)) {
                self.delete_page(ctx, page);
            }
        }
    }

    /// The Reports pane: the reports of the registry on the left, the table on the right.
    #[allow(clippy::too_many_lines)]
    pub(super) fn reports_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let mut jump = None;
        let mut export = None;
        let mut export_xlsx = None;
        let mut add_page = None;
        egui::Panel::left("report_list").resizable(true).default_size(220.0).show(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.report_filter).hint_text(tr("Filter…")).desired_width(f32::INFINITY))
                .on_hover_text(tr("Title or standard, e.g. VDE 0100-600"));
            let reports = self.report_list(&self.report_filter);
            egui::ScrollArea::vertical().id_salt("report_list").auto_shrink([false, false]).show(ui, |ui| {
                for (k, title) in &reports {
                    ui.selectable_value(&mut self.report_kind, *k, title);
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            let kind = self.report_kind;
            ui.horizontal_wrapped(|ui| {
                ui.heading(self.report_title(kind));
                ui.separator();
                if icons::text_button(ui, Icon::Download, tr("Export CSV")).clicked() {
                    export = Some(kind);
                }
                if icons::text_button(ui, Icon::Download, tr("Export Excel")).clicked() {
                    export_xlsx = Some(kind);
                }
                if icons::text_button(ui, Icon::FileNew, tr("Insert as report page")).clicked() {
                    add_page = Some(kind);
                }
                if icons::text_button(ui, Icon::Forms, tr("Form…")).on_hover_text(tr("Columns, filter, sort order and rows of the report pages")).clicked() {
                    self.forms_ui.open_report(kind);
                }
                if icons::text_button(ui, Icon::Report, tr("Report blocks…")).on_hover_text(tr("Generate report pages per strip, plug, cable or device")).clicked() {
                    self.report_blocks_ui.open = true;
                }
            });
            ui.separator();
            let Some(table) = self.session.analysis.report(&self.session.prj, kind) else { return };
            egui::ScrollArea::both().id_salt("report_table").auto_shrink([false, false]).show(ui, |ui| {
                egui::Grid::new("report").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in table.header_texts() {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for (row, target) in table.rows.iter().zip(&table.targets) {
                        for (i, cell) in row.iter().enumerate() {
                            if i == 0 && target.is_some() {
                                if ui.link(cell).clicked() {
                                    jump = *target;
                                }
                            } else {
                                ui.label(cell);
                            }
                        }
                        ui.end_row();
                    }
                });
                if table.rows.is_empty() {
                    ui.weak(tr("(no entries)"));
                }
            });
        });
        if let Some((pg, id)) = jump {
            self.goto(pg, id);
        }
        if let Some(kind) = export_xlsx {
            if let Some(t) = self.session.analysis.report(&self.session.prj, kind) {
                let title = self.report_title(kind);
                let bytes = openecraft_core::xlsx::write(&[(title.clone(), t.sheet_rows())]);
                let name = format!("{}.xlsx", title.replace(' ', "_").to_lowercase());
                self.export_bytes(ctx, name, ("Excel", "xlsx"), &bytes);
            }
        }
        if let Some(kind) = export {
            if let Some(t) = self.session.analysis.report(&self.session.prj, kind) {
                let csv = t.to_csv_bom();
                let name = format!("{}.csv", self.report_title(kind).replace(' ', "_").to_lowercase());
                self.export(ctx, name, ("CSV", "csv"), csv);
            }
        }
        if let Some(kind) = add_page {
            self.add_page(PageKind::Report(kind));
        }
    }

    /// Project properties.
    pub(super) fn project_properties_window(&mut self, ctx: &egui::Context) {
    if self.show_project {
        let (window, esc) = self.dialogs.window(ctx, tr("Project properties"), "project_properties", None);
        let mut open = !esc;
        let prj_tb_names = openecraft_core::forms::names(&self.session.prj);
        let mut choose_logo = false;
        let cover_page = self.session.prj.pages.iter().position(|p| p.kind == PageKind::Cover).unwrap_or(0);
        let cover_place = openecraft_core::render::cover_logo_place(&self.session.prj, &openecraft_core::frame::of_page(&self.session.prj, cover_page));
        window.open(&mut open).default_width(520.0).min_width(360.0).show(ctx, |ui| {
            let info = &mut self.session.prj.info;
            egui::Grid::new("prj").num_columns(2).show(ui, |ui| {
                info_rows(ui, info);
                ui.label(tr("Logo")).on_hover_text(tr("Shown on the cover page and by the image elements of title blocks that show the project logo"));
                ui.horizontal(|ui| {
                    match &info.logo {
                        Some(logo) => ui.label(&logo.file.name),
                        None => ui.weak(tr("None")),
                    };
                    if ui.button(tr("Choose image…")).clicked() {
                        choose_logo = true;
                    }
                    if info.logo.is_some() && icons::text_button(ui, Icon::Delete, tr("Remove")).clicked() {
                        info.logo = None;
                    }
                });
                ui.end_row();
                if info.logo.is_some() {
                    ui.label(tr("Logo on the cover page"));
                    ui.vertical(|ui| {
                        let mut own = info.cover_logo.is_some();
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut own, false, tr("Above the project name"));
                            ui.selectable_value(&mut own, true, tr("Own place"));
                        });
                        if own != info.cover_logo.is_some() {
                            info.cover_logo = own.then_some(cover_place);
                        }
                        if let Some(c) = &mut info.cover_logo {
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut c.x).speed(0.5).prefix("x ").suffix(" mm"));
                                ui.add(egui::DragValue::new(&mut c.y).speed(0.5).prefix("y ").suffix(" mm"));
                            })
                            .response
                            .on_hover_text(tr("From the top left corner of the drawing area"));
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut c.width).speed(0.5).range(1.0..=2000.0).prefix("↔ ").suffix(" mm"));
                                ui.add(egui::DragValue::new(&mut c.height).speed(0.5).range(1.0..=2000.0).prefix("↕ ").suffix(" mm"));
                            })
                            .response
                            .on_hover_text(tr("The logo is fitted into this area keeping its aspect ratio"));
                        }
                    });
                    ui.end_row();
                }
                ui.label(tr("Title block"));
                let forms = &mut self.session.prj.forms;
                let current = if forms.default_title_block.is_empty() { openecraft_core::forms::STANDARD.to_string() } else { forms.default_title_block.clone() };
                egui::ComboBox::from_id_salt("prjtb").selected_text(&current).show_ui(ui, |ui| {
                    for n in prj_tb_names.iter().cloned() {
                        if ui.selectable_label(n == current, &n).clicked() {
                            forms.default_title_block = if n == openecraft_core::forms::STANDARD { String::new() } else { n };
                        }
                    }
                });
                ui.end_row();
            });
            ui.separator();
            // The list fills the height the user gives the dialog (at least a few rows)
            // and scrolls; the slack below keeps the window from growing with it.
            let height = (ui.available_height() - 2.0 * ui.spacing().interact_size.y).max(PROPERTY_LIST_HEIGHT);
            property_list(ui, &mut self.session.prj.info.properties, height);
        });
        self.show_project = open;
        if choose_logo {
            self.io.open(ctx, crate::io::Purpose::Logo);
        }
    }

    }

    /// The part selection and the small dialogs of the tools (they stay windows).
    pub(super) fn parts_management_and_part_selection_window(&mut self, ctx: &egui::Context) {
        self.parts_ui.selector(ctx, &self.parts_db, &mut self.session.prj);
        self.rename_device_window(ctx);
        self.rename_cable_window(ctx);
        self.parts_import_window(ctx);
        self.bug_report_window(ctx);
        self.numbering_windows(ctx);
        self.arrange_windows(ctx);
        self.save_macro_dialog(ctx);
        self.save_template_window(ctx);
        self.plugins_windows(ctx);
        self.properties_float_window(ctx);
        self.settings_window(ctx);
        self.command_search_window(ctx);
        self.command_menu_window(ctx);
        self.floating_panes(ctx);
    }

    /// The parts management (database and project parts) as a pane.
    pub(super) fn parts_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let actions = self.parts_ui.manager(ui, &mut self.parts_db, &mut self.session.prj);
        self.parts_actions(&ctx, actions);
    }

    /// The data portal (parts server) as a pane.
    pub(super) fn portal_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.parts_ui.portal.show_logos = self.shell.catalog_logos;
        let actions = self.parts_ui.portal(ui, &mut self.parts_db);
        self.parts_actions(&ctx, actions);
    }

    /// Page properties: asked for a page, they are shown in their pane (R8.9: docked at
    /// the right, or wherever it is dragged).
    pub(super) fn page_properties_window(&mut self, _ctx: &egui::Context) {
        if let Some(pi) = self.page_props.take() {
            // (Until another page is shown: then the pane follows it.)
            self.props_page = Some((pi, self.session.page));
            self.show_pane(crate::dock::Pane::Tool(ToolPane::PageProperties));
        }
    }

    /// The pane of the page properties: those of the page asked for, else the current one.
    pub(super) fn page_properties_pane(&mut self, ui: &mut egui::Ui) {
        let n = self.session.prj.pages.len();
        if n == 0 {
            return;
        }
        let pi = self.props_page.filter(|&(p, at)| p < n && at == self.session.page).map_or(self.session.page.min(n - 1), |(p, _)| p);
        ui.label(egui::RichText::new(format!("{}  {}", self.session.prj.pages[pi].name, self.session.prj.pages[pi].description)).strong());
        egui::ScrollArea::vertical().id_salt("pageprops").show(ui, |ui| self.page_properties_ui(ui, pi));
    }

    fn page_properties_ui(&mut self, ui: &mut egui::Ui, pi: usize) {
        let apply_structure;
        let apply_code;
        let mut document_action = None;
        let mut move_to = None;
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        {
            let tb_names = openecraft_core::forms::names(&self.session.prj);
            let frame_names = openecraft_core::frame::names(&self.session.prj);
            let page_aspects = self.session.prj.structures.page_aspects();
            let structure_entries = self.session.prj.structures.entries.clone();
            let structures = self.session.prj.structures.clone();
            let reports = self.report_list("");
            // The outer walls of the building of a plan page, to choose a façade from.
            let faces = match self.session.prj.pages[pi].kind {
                PageKind::InstallationPlan(level) | PageKind::DimensionPlan(level) => openecraft_core::panel::buildings::find_level(&self.session.prj.layout, level).map(|(bi, _)| openecraft_core::render::installation_plan::facade_picture(&self.session.prj, bi)).unwrap_or_default(),
                _ => Default::default(),
            };
            let levels: Vec<(u64, String)> = self.session.prj.layout.buildings.iter().flat_map(|b| b.levels.iter().map(move |l| (l.id, format!("{} {}", b.name, l.name)))).collect();
            let sections = (!self.session.prj.sections.is_empty()).then(|| (self.section_choices(), openecraft_core::sections::of_page(&self.session.prj, pi)));
            {
                let pg = &mut self.session.prj.pages[pi];
                let kind_before = pg.kind;
                egui::Grid::new("pgprops").num_columns(2).show(ui, |ui| {
                    ui.label(tr("Page name / number"));
                    ui.text_edit_singleline(&mut pg.name);
                    ui.end_row();
                    move_to = sections.as_ref().and_then(|(choices, current)| sections_ui::section_row(ui, choices, *current, !pg.locked));
                    ui.label(tr("Description"));
                    ui.text_edit_singleline(&mut pg.description);
                    ui.end_row();
                    ui.label(tr("Page type"));
                    egui::ComboBox::from_id_salt("pgkind").selected_text(pg.kind.label()).show_ui(ui, |ui| {
                        ui.selectable_value(&mut pg.kind, PageKind::Schematic, PageKind::Schematic.label());
                        ui.selectable_value(&mut pg.kind, PageKind::Overview, PageKind::Overview.label());
                        ui.selectable_value(&mut pg.kind, PageKind::Graphic, PageKind::Graphic.label());
                        ui.selectable_value(&mut pg.kind, PageKind::Document, PageKind::Document.label());
                        ui.selectable_value(&mut pg.kind, PageKind::Cover, PageKind::Cover.label());
                        for (k, title) in &reports {
                            ui.selectable_value(&mut pg.kind, PageKind::Report(*k), tr_fmt!("Report: {}", title));
                        }
                        // The installation plan is a report too: after the others, one entry
                        // (the level is chosen below with the other options of the plan).
                        if let Some(&(first, _)) = levels.first() {
                            plan_kinds(ui, pg, &self.session.prj.layout, first);
                        }
                        for e in &self.session.prj.layout.enclosures {
                            ui.selectable_value(&mut pg.kind, PageKind::Mounting(e.id), tr_fmt!("Mounting layout {}", e.name));
                        }
                        for e in &self.session.prj.layout.enclosures {
                            ui.selectable_value(&mut pg.kind, PageKind::Drilling(e.id), tr_fmt!("Drilling pattern {}", e.name));
                        }
                    });
                    ui.end_row();
                });
                follow_kind(pg, &self.session.prj.layout, kind_before);
                ui.horizontal(|ui| {
                    ui.label(tr("Title block"));
                    let shown = if pg.title_block.is_empty() { "(project default)".to_string() } else { pg.title_block.clone() };
                    egui::ComboBox::from_id_salt("pgtb").selected_text(shown).show_ui(ui, |ui| {
                        ui.selectable_value(&mut pg.title_block, String::new(), tr("(project default)"));
                        for n in &tb_names {
                            ui.selectable_value(&mut pg.title_block, n.clone(), n);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(tr("Plot frame"));
                    let shown = if pg.frame.is_empty() { tr("(project default)").to_string() } else { openecraft_core::frame::display_name(&pg.frame) };
                    egui::ComboBox::from_id_salt("pgframe").selected_text(shown).show_ui(ui, |ui| {
                        ui.selectable_value(&mut pg.frame, String::new(), tr("(project default)"));
                        for n in &frame_names {
                            ui.selectable_value(&mut pg.frame, n.clone(), openecraft_core::frame::display_name(n));
                        }
                    });
                });
                if pg.kind.is_drawing() {
                    ui.horizontal(|ui| {
                        ui.label(tr("Scale"));
                        egui::ComboBox::from_id_salt("pgscale").selected_text(openecraft_core::graphics::scale_text(pg.scale)).show_ui(ui, |ui| {
                            for s in openecraft_core::graphics::SCALES {
                                ui.selectable_value(&mut pg.scale, s, openecraft_core::graphics::scale_text(s));
                            }
                        });
                        ui.add(egui::DragValue::new(&mut pg.scale).range(0.001..=100_000.0).speed(0.5).prefix("1 : "))
                            .on_hover_text(tr("Real length per millimetre on the page: the sizes of shapes are shown in it, new dimensions measure in it"));
                    });
                }
                if let Some(level) = pg.kind.plan_level() {
                    ui.separator();
                    let layout = &self.session.prj.layout;
                    let before = openecraft_core::render::installation_plan::page_description(layout, pg.kind, &pg.plan);
                    plan_page_options(ui, pg, layout, level, &faces);
                    // A description made from what the page shows follows it (R10.11); one
                    // typed by hand stays.
                    let after = openecraft_core::render::installation_plan::page_description(layout, pg.kind, &pg.plan);
                    if after != before && (pg.description.is_empty() || before.as_deref() == Some(pg.description.as_str())) {
                        pg.description = after.unwrap_or_default();
                    }
                }
                if pg.kind == PageKind::Document {
                    ui.horizontal(|ui| {
                        match &pg.document {
                            Some(doc) => {
                                ui.label(RichText::new(&doc.name).strong());
                                ui.weak(format!("{}, {}", doc.kind().title(), openecraft_core::document::size_text(doc.size())));
                                if ui.button(tr("Save file…")).clicked() {
                                    document_action = Some(false);
                                }
                            }
                            None => {
                                ui.weak(tr("No document embedded"));
                            }
                        }
                        if ui.button(tr("Choose file…")).on_hover_text(tr("Embeds the file in the project (replaces the current one)")).clicked() {
                            document_action = Some(true);
                        }
                    });
                }
                if matches!(pg.kind, PageKind::Overview | PageKind::Graphic) {
                    ui.weak(tr("Symbols and wires on this page are drawn but not evaluated (no devices, connections or reports)."));
                } else if !pg.kind.is_drawing() && !pg.is_empty() {
                    ui.colored_label(crate::style::lock(), tr("This page contains schematic content which is not evaluated on non-schematic pages."));
                }
                if pg.generated {
                    ui.checkbox(&mut pg.generated, tr("Generated by the configurator"))
                        .on_hover_text(tr("Replaced when the configurator generates again; switch off to keep the page"));
                }
                ui.separator();
                apply_structure = page_structure_ui(ui, pg, pi, &page_aspects, &structure_entries);
                apply_code = page_aspects_ui(ui, pg, pi, &structures);
            }
        }
        match document_action {
            Some(true) => {
                self.pages_ui.replace_document = Some(pi);
                self.io.open(ctx, Purpose::Document);
            }
            Some(false) => self.save_document(ctx, pi),
            None => {}
        }
        if let Some((dt, move_devices)) = apply_structure {
            ops::set_page_structure(&mut self.session.prj, pi, &dt, move_devices);
        }
        if let Some((kind, code)) = apply_code {
            match openecraft_core::structure::check_code(kind, &code) {
                Ok(code) => openecraft_core::structure::set_page_aspect(&mut self.session.prj, pi, kind, &code),
                Err(e) => self.notify_error(ctx, e),
            }
        }
        if let Some(id) = move_to {
            self.section_action(ctx, sections_ui::SectionAction::MovePage(pi, id));
        }
    }

    /// Takes the next key press (with modifiers) as the shortcut of the binding being
    /// recorded; Esc cancels. Key presses do not reach the editor meanwhile.
    pub(super) fn record_shortcut(&mut self, ctx: &egui::Context) {
        let Some(id) = self.recording else { return };
        let pressed = ctx.input_mut(|i| {
            let key = i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            });
            i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_)));
            key
        });
        match pressed {
            Some((Key::Escape, m)) if m.is_none() => self.recording = None,
            Some((key, m)) => {
                let s = Shortcut { command: m.command, shift: m.shift, alt: m.alt, key };
                self.editor.shortcuts.set(id, vec![s]);
                self.recording = None;
            }
            None => {}
        }
    }
}

/// The structure section of the page properties: the identifiers per aspect, checked
/// before they can be applied. Returns the structure to apply.
fn page_structure_ui(ui: &mut egui::Ui, pg: &Page, pi: usize, page_aspects: &[Aspect], structure_entries: &[openecraft_core::model::structure::Entry]) -> Option<(Dt, bool)> {
    let mut apply = None;
    ui.label(RichText::new(tr("Structure (IEC 81346)")).strong());
    let key = ui.scope_id().with(("page_structure", pi));
    let (mut dt, mut move_devices): (Dt, bool) = ui.data_mut(|d| d.get_temp(key)).unwrap_or_else(|| (Dt::of_page(pg), true));
    let current = Dt::of_page(pg);
    egui::Grid::new("pgstruct").num_columns(3).show(ui, |ui| {
        for a in Aspect::ALL.into_iter().filter(|a| page_aspects.contains(a) || !current.get(*a).is_empty()) {
            ui.label(format!("{}  {}", a.title(), a.prefix()));
            let hint = match a {
                Aspect::Function => tr("e.g. A1, PUMP.2"),
                Aspect::Installation => tr("e.g. HALL1, PLANT2"),
                Aspect::Location => tr("e.g. CAB1, FIELD"),
                Aspect::Product => tr("e.g. U1, U1-A2"),
            };
            ui.add(egui::TextEdit::singleline(dt.get_mut(a)).hint_text(hint).desired_width(140.0));
            let defined: Vec<_> = structure_entries.iter().filter(|e| e.aspect == a).collect();
            ui.add_enabled_ui(!defined.is_empty(), |ui| {
                let r = icons::button(ui, Icon::ChevronDown, tr("Identifiers of the structure management"));
                egui::Popup::menu(&r).show(|ui| {
                    for e in defined {
                        if ui.button(format!("{}  {}", a.format(&e.id), e.description)).clicked() {
                            *dt.get_mut(a) = e.id.clone();
                            ui.close();
                        }
                    }
                });
            });
            ui.end_row();
        }
    });
    ui.checkbox(&mut move_devices, tr("Move the devices of this page into the new structure"))
        .on_hover_text(tr("Renames the devices (all their functions, also on other pages)"));
    let mut cleaned = Page::default();
    dt.apply_to(&mut cleaned);
    let changed = Dt::of_page(&cleaned) != current;
    let problem = Aspect::ALL.into_iter().find_map(|a| openecraft_core::structure::check_identifier(a, dt.get(a)).err());
    if let Some(p) = &problem {
        ui.colored_label(crate::style::error(), p);
    }
    if ui.add_enabled(changed && problem.is_none(), egui::Button::new(tr("Apply structure"))).clicked() {
        apply = Some((dt.clone(), move_devices));
    }
    ui.weak(tr("Devices placed on the page get its structure; their tags are shown without it."));
    ui.data_mut(|d| d.insert_temp(key, (dt, move_devices)));
    apply
}

/// The page aspects of the page properties (document kind) the project uses or the
/// page has: a code typed in (taken when the field is left) or one of the defined
/// codes. Returns the code to set.
fn page_aspects_ui(ui: &mut egui::Ui, pg: &Page, pi: usize, structures: &openecraft_core::structure::Structures) -> Option<(&'static openecraft_core::structure::PageAspectKind, String)> {
    let mut out = None;
    for kind in openecraft_core::structure::PAGE_ASPECTS.iter().filter(|k| structures.page_aspect(k.key).is_some() || !k.of(pg).is_empty()) {
        ui.horizontal(|ui| {
            ui.label(format!("{}  {}", kind.title(), kind.prefix));
            let key = ui.scope_id().with(("page_aspect", pi, kind.key));
            let mut text: String = ui.data_mut(|d| d.get_temp(key)).unwrap_or_else(|| kind.of(pg).to_string());
            let r = ui.add_enabled(!pg.locked, egui::TextEdit::singleline(&mut text).hint_text(tr("e.g. EFS")).desired_width(80.0));
            if r.has_focus() {
                ui.data_mut(|d| d.insert_temp(key, text.clone()));
            } else {
                ui.data_mut(|d| d.remove::<String>(key));
            }
            if r.lost_focus() && text.trim() != kind.of(pg) {
                out = Some((kind, text.trim().to_string()));
            }
            let codes = structures.page_aspect(kind.key).map(|p| p.entries.as_slice()).unwrap_or_default();
            ui.add_enabled_ui(!codes.is_empty() && !pg.locked, |ui| {
                let r = icons::button(ui, Icon::ChevronDown, tr("Codes of the structure management"));
                egui::Popup::menu(&r).show(|ui| {
                    if ui.button(tr("(none)")).clicked() {
                        out = Some((kind, String::new()));
                        ui.close();
                    }
                    for c in codes {
                        if ui.button(format!("{}  {}", kind.format(&c.id), c.description)).clicked() {
                            out = Some((kind, c.id.clone()));
                            ui.close();
                        }
                    }
                });
            });
            ui.weak(structures.code_description(kind.key, kind.of(pg)));
        });
    }
    out
}

/// The options of an installation plan page: scale, rooms, what is shown and the parts
/// of the device tags.
/// What an installation plan page shows: the floor plan, the ceilings, a wall of a room
/// (room and wall) or a side of the building.
/// Page `pg` changed from `before` to another type: a description not typed by hand
/// (that of a new page of the type before, or one made from what it showed) follows it
/// (R11.10).
fn follow_kind(pg: &mut openecraft_core::model::Page, layout: &openecraft_core::model::panel::Layout, before: PageKind) {
    if pg.kind == before {
        return;
    }
    let derived = |kind: PageKind| openecraft_core::render::installation_plan::page_description(layout, kind, &pg.plan).unwrap_or_else(|| ops::new_page_description(layout, kind));
    if pg.description.is_empty() || pg.description == ops::new_page_description(layout, before) || pg.description == derived(before) {
        pg.description = derived(pg.kind);
    }
}

/// The choice of the view of a plan page; a dimension plan (`dims`) has no ceilings view
/// (R11.1).
fn plan_projection_row(ui: &mut egui::Ui, pg: &mut openecraft_core::model::Page, layout: &openecraft_core::model::panel::Layout, level: u64, dims: bool) {
    use openecraft_core::model::{FacadeSide, PlanProjection};
    use openecraft_core::panel::{self, Face};
    let rooms = panel::buildings::rooms_on(layout, level);
    let walls_of = |ri: usize| panel::room_faces(&layout.enclosures[ri]).into_iter().filter(|f| matches!(f, Face::Wall(_) | Face::Inner(..) | Face::Outside(_))).collect::<Vec<_>>();
    ui.horizontal_wrapped(|ui| {
        let hint = if dims {
            tr("The floor plan seen from above, one wall of a room or a side of the building from outside, each with the dimensions of its walls, doors and windows")
        } else {
            tr("The floor plan seen from above, only what is on the ceilings, one wall of a room with the devices at their heights, or a side of the building from outside with what is mounted on its facade (the dimensions of walls and rooms: a dimension plan page)")
        };
        ui.label(tr("View")).on_hover_text(hint);
        let title = match &pg.plan.projection {
            PlanProjection::Floor => tr("Floor plan"),
            PlanProjection::Ceiling => tr("Ceilings"),
            PlanProjection::Dimensions => tr("Dimension plan"),
            PlanProjection::Wall { .. } => tr("Wall of a room"),
            PlanProjection::Facade(_) => tr("Facade"),
        };
        egui::ComboBox::from_id_salt("plview").selected_text(title).show_ui(ui, |ui| {
            if ui.selectable_label(pg.plan.projection.is_floor(), tr("Floor plan")).clicked() {
                pg.plan.projection = PlanProjection::Floor;
            }
            if !dims && ui.selectable_label(pg.plan.projection == PlanProjection::Ceiling, tr("Ceilings")).clicked() {
                pg.plan.projection = PlanProjection::Ceiling;
            }
            let wall = matches!(pg.plan.projection, PlanProjection::Wall { .. });
            if ui.selectable_label(wall, tr("Wall of a room")).clicked() && !wall {
                if let Some(&ri) = rooms.first() {
                    let e = &layout.enclosures[ri];
                    pg.plan.projection = PlanProjection::Wall { room: e.name.clone(), face: panel::room_face_key(e, Face::Wall(0)) };
                }
            }
            let facade = matches!(pg.plan.projection, openecraft_core::model::PlanProjection::Facade(_));
            if ui.selectable_label(facade, tr("Facade")).clicked() && !facade {
                pg.plan.projection = PlanProjection::Facade(FacadeSide::Front);
            }
        });
        match &mut pg.plan.projection {
            PlanProjection::Wall { room, face } => {
                egui::ComboBox::from_id_salt("plviewroom").selected_text(room.as_str()).show_ui(ui, |ui| {
                    for &ri in &rooms {
                        let e = &layout.enclosures[ri];
                        if ui.selectable_label(*room == e.name, e.name.as_str()).clicked() {
                            *room = e.name.clone();
                            *face = panel::room_face_key(e, Face::Wall(0));
                        }
                    }
                });
                if let Some(ri) = rooms.iter().copied().find(|&ri| layout.enclosures[ri].name == *room) {
                    let e = &layout.enclosures[ri];
                    let shown = panel::room_face_from_key(e, face).map_or_else(|| face.clone(), |f| panel::room_face_title(e, f));
                    egui::ComboBox::from_id_salt("plviewface").selected_text(shown).show_ui(ui, |ui| {
                        for f in walls_of(ri) {
                            let key = panel::room_face_key(e, f);
                            if ui.selectable_label(*face == key, panel::room_face_title(e, f)).clicked() {
                                *face = key;
                            }
                        }
                    });
                }
            }
            PlanProjection::Facade(side) => {
                egui::ComboBox::from_id_salt("plviewside").selected_text(tr(side.title())).show_ui(ui, |ui| {
                    for s in FacadeSide::ALL {
                        ui.selectable_value(side, s, tr(s.title()));
                    }
                });
            }
            _ => {}
        }
    });
}

/// The outer walls `faces` of a building drawn as seen from above at an angle, turned in
/// quarter turns with the arrows, the side `chosen` marked; the side clicked.
fn facade_picker(ui: &mut egui::Ui, pic: &openecraft_core::render::installation_plan::FacadePicture, chosen: openecraft_core::model::FacadeSide) -> Option<openecraft_core::model::FacadeSide> {
    use egui::{pos2, vec2, Pos2, Sense, Shape, Stroke};
    let faces = &pic.faces;
    if faces.is_empty() {
        return None;
    }
    let turn_id = ui.make_persistent_id("facadeangle");
    // At first turned so that the side chosen faces the viewer (in quarter turns).
    let facing_turn = (0..4).max_by(|&a, &b| {
        let f = |t: i32| { let r = (t as f32 * 90.0 + 30.0).to_radians(); let (to, _) = chosen.axes(); to[0] * r.sin() + to[1] * r.cos() };
        f(a).total_cmp(&f(b))
    }).unwrap_or(0);
    // Turned freely with the mouse (R10.9) or in quarter turns with the arrows, degrees.
    let mut angle: f32 = ui.data(|d| d.get_temp(turn_id)).unwrap_or(facing_turn as f32 * 90.0);
    let mut picked = None;
    ui.horizontal(|ui| {
        if ui.small_button("<").on_hover_text(tr("Turn the building")).clicked() {
            angle -= 90.0;
        }
        if ui.small_button(">").on_hover_text(tr("Turn the building")).clicked() {
            angle += 90.0;
        }
        ui.weak(tr("Drag to turn the building, click a side of it to show that façade"));
    });
    // About the middle of its footprint, in a frame that fits it at every angle (it does
    // not change size while it turns).
    let all: Vec<[f32; 3]> = faces.iter().flat_map(|f| f.1.iter().copied()).collect();
    let mid = all.iter().fold([0.0f32, 0.0], |m, q| [m[0] + q[0], m[1] + q[2]]).map(|v| v / all.len() as f32);
    let reach = all.iter().map(|q| (q[0] - mid[0]).hypot(q[2] - mid[1])).fold(1.0f32, f32::max);
    let top = all.iter().map(|q| q[1]).fold(0.0f32, f32::max);
    let view_at = |angle: f32, q: [f32; 3]| {
        // Seen from the front at an angle, 30° more than the turn.
        let (sa, ca) = (angle + 30.0).to_radians().sin_cos();
        let (x0, z0) = (q[0] - mid[0], q[2] - mid[1]);
        let (x, z) = (x0 * ca - z0 * sa, x0 * sa + z0 * ca);
        (vec2(x, z * 0.5 - q[1] * 0.8), z)
    };
    let (lo, hi) = (vec2(-reach, -reach * 0.5 - top * 0.8), vec2(reach, reach * 0.5));
    let (resp, painter) = ui.allocate_painter(vec2(ui.available_width().min(320.0), 170.0), Sense::click_and_drag());
    if resp.dragged() {
        angle += resp.drag_delta().x * 0.6;
    }
    ui.data_mut(|d| d.insert_temp(turn_id, angle));
    let (sa, ca) = (angle + 30.0).to_radians().sin_cos();
    let view = |q: [f32; 3]| view_at(angle, q);
    let rect = resp.rect.shrink(8.0);
    let k = (rect.width() / (hi.x - lo.x).max(1.0)).min(rect.height() / (hi.y - lo.y).max(1.0));
    let off = rect.center() - (lo + hi) / 2.0 * k;
    let to_screen = |v: egui::Vec2| -> Pos2 { pos2(v.x * k + off.x, v.y * k + off.y) };
    painter.rect_filled(resp.rect, 3.0, ui.visuals().extreme_bg_color);
    // The faces turned towards the viewer, the farthest first.
    let mut shown: Vec<(f32, usize, Vec<Pos2>)> = faces
        .iter()
        .enumerate()
        .filter_map(|(i, (side, q))| {
            let (to, _) = side.axes();
            let facing = to[0] * sa + to[1] * ca;
            (facing > 0.05).then(|| {
                let depth = q.iter().map(|&c| view(c).1).sum::<f32>() / 4.0;
                (depth, i, q.iter().map(|&c| to_screen(view(c).0)).collect())
            })
        })
        .collect();
    shown.sort_by(|x, y| x.0.total_cmp(&y.0));
    let hover = resp.hover_pos();
    let inside = |poly: &[Pos2], p: Pos2| {
        let mut c = false;
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                c = !c;
            }
        }
        c
    };
    let under = hover.and_then(|p| shown.iter().rev().find(|s| inside(&s.2, p)).map(|s| faces[s.1].0));
    let edge = Stroke::new(1.0, ui.visuals().widgets.noninteractive.fg_stroke.color);
    for (_, i, poly) in &shown {
        let side = faces[*i].0;
        let base = ui.visuals().widgets.inactive.bg_fill;
        let fill = if side == chosen { ui.visuals().selection.bg_fill } else if Some(side) == under { ui.visuals().widgets.hovered.bg_fill } else { base };
        painter.add(Shape::convex_polygon(poly.clone(), fill, edge));
        // Its doors and windows, darker (R11.7: the building as it is).
        for (_, q) in pic.openings.iter().filter(|(k, _)| k == i) {
            painter.add(Shape::convex_polygon(q.iter().map(|&c| to_screen(view(c).0)).collect(), ui.visuals().extreme_bg_color.gamma_multiply(0.8), Stroke::new(0.5, edge.color)));
        }
    }
    // The roof: the tops of the rooms of the highest level, seen from above.
    for roof in pic.roofs.iter().filter(|r| r.len() >= 3) {
        painter.add(Shape::convex_polygon(roof.iter().map(|&c| to_screen(view(c).0)).collect(), ui.visuals().faint_bg_color, edge));
    }
    if let Some(s) = under {
        resp.clone().on_hover_text(tr(s.title()));
        if resp.clicked() {
            picked = Some(s);
        }
    }
    picked
}

/// The entries of the installation plan and the dimension plan in the choice of the page
/// type (`first`: the first level, for a page that is no plan yet). A description made
/// from what the page shows follows the type (R10.11).
fn plan_kinds(ui: &mut egui::Ui, pg: &mut openecraft_core::model::Page, layout: &openecraft_core::model::panel::Layout, first: u64) {
    let retype = |pg: &mut openecraft_core::model::Page, kind: PageKind| {
        let before = openecraft_core::render::installation_plan::page_description(layout, pg.kind, &pg.plan);
        if pg.description.is_empty() || before.as_deref() == Some(pg.description.as_str()) {
            pg.description = openecraft_core::render::installation_plan::page_description(layout, kind, &pg.plan).unwrap_or_default();
        }
        pg.kind = kind;
    };
    let level = pg.kind.plan_level().unwrap_or(first);
    let plan = matches!(pg.kind, PageKind::InstallationPlan(_));
    if ui.selectable_label(plan, PageKind::InstallationPlan(first).label()).clicked() && !plan {
        retype(pg, PageKind::InstallationPlan(level));
    }
    // The dimension plan: a type of its own (R10.1).
    let dims = matches!(pg.kind, PageKind::DimensionPlan(_));
    if ui.selectable_label(dims, PageKind::DimensionPlan(first).label()).clicked() && !dims {
        retype(pg, PageKind::DimensionPlan(level));
    }
}

/// The options of a dimension plan page: those of an installation plan but the devices.
fn dimension_plan_options(ui: &mut egui::Ui, pg: &mut openecraft_core::model::Page) {
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut pg.plan.room_names, tr("Room identifiers"));
        ui.checkbox(&mut pg.plan.room_descriptions, tr("Room descriptions")).on_hover_text(tr("The descriptions of the location identifiers of the rooms (structure management or the properties of the room)"));
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Font sizes"));
        ui.label(tr("Dimension figures"));
        ui.add(egui::DragValue::new(&mut pg.plan.tag_size).range(2.0..=72.0).speed(0.1).max_decimals(1).suffix(" pt"));
        ui.label(tr("Rooms"));
        ui.add(egui::DragValue::new(&mut pg.plan.room_size).range(2.0..=72.0).speed(0.1).max_decimals(1).suffix(" pt"));
    });
}

fn plan_page_options(ui: &mut egui::Ui, pg: &mut openecraft_core::model::Page, layout: &openecraft_core::model::panel::Layout, level: u64, faces: &openecraft_core::render::installation_plan::FacadePicture) {
    // What the page shows first, then where (the level, or the building of a façade),
    // then which rooms or levels of it, then how it is drawn. A dimension plan has the
    // same options but those of the devices (R10.1).
    let dims = matches!(pg.kind, PageKind::DimensionPlan(_));
    let same_kind = |l: u64| if dims { PageKind::DimensionPlan(l) } else { PageKind::InstallationPlan(l) };
    plan_projection_row(ui, pg, layout, level, dims);
    let facade = matches!(pg.plan.projection, openecraft_core::model::PlanProjection::Facade(_));
    let wall = matches!(pg.plan.projection, openecraft_core::model::PlanProjection::Wall { .. });
    let building = openecraft_core::panel::buildings::find_level(layout, level).map(|(bi, _)| &layout.buildings[bi]);
    ui.horizontal(|ui| {
        let name = |b: &openecraft_core::model::panel::Building, l: &openecraft_core::model::panel::Level| format!("{} {}", b.name, l.name);
        if facade {
            // A façade shows a side of the whole building: the building is chosen.
            ui.label(tr("Building"));
            let shown = building.map_or_else(|| tr("(none)").to_string(), |b| b.name.clone());
            egui::ComboBox::from_id_salt("plbuilding").selected_text(shown).show_ui(ui, |ui| {
                for b in &layout.buildings {
                    let here = b.levels.iter().any(|l| l.id == level);
                    if ui.selectable_label(here, b.name.as_str()).clicked() && !here {
                        if let Some(l) = b.levels.first() {
                            pg.kind = same_kind(l.id);
                            pg.plan.rooms.clear();
                            pg.plan.levels.clear();
                        }
                    }
                }
            });
            return;
        }
        ui.label(tr("Building level"));
        let shown = layout.buildings.iter().find_map(|b| b.levels.iter().find(|l| l.id == level).map(|l| name(b, l))).unwrap_or_else(|| tr("(none)").to_string());
        egui::ComboBox::from_id_salt("pllevel").selected_text(shown).show_ui(ui, |ui| {
            for b in &layout.buildings {
                for l in &b.levels {
                    if ui.selectable_label(l.id == level, name(b, l)).clicked() && l.id != level {
                        pg.kind = same_kind(l.id);
                        // The rooms chosen belong to the level before.
                        pg.plan.rooms.clear();
                        pg.plan.levels.clear();
                    }
                }
            }
        });
    });
    // A façade: the building chosen above in a small picture, turned with the mouse; a
    // click on a side chooses it (R7.13, R10.9).
    if let openecraft_core::model::PlanProjection::Facade(side) = &mut pg.plan.projection {
        if let Some(s) = facade_picker(ui, faces, *side) {
            *side = s;
        }
    }
    ui.separator();
    // Which part of it: the levels and rooms of a façade, the rooms of a level (a wall
    // view shows its one wall).
    let levels: Vec<u64> = match building {
        Some(b) if facade => b.levels.iter().map(|l| l.id).collect(),
        _ => vec![level],
    };
    if let (true, Some(b)) = (facade, building) {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Levels")).on_hover_text(tr("The façade shows the levels and rooms ticked, fitted onto the page. None ticked: the whole façade."));
            for l in &b.levels {
                let mut on = pg.plan.levels.contains(&l.name);
                if ui.checkbox(&mut on, &l.name).changed() {
                    pg.plan.levels.retain(|x| *x != l.name);
                    if on {
                        pg.plan.levels.push(l.name.clone());
                    }
                }
            }
        });
    }
    if !wall {
        let rooms: Vec<&str> = levels.iter().flat_map(|&l| if facade { openecraft_core::panel::buildings::rooms_on(layout, l) } else { openecraft_core::panel::buildings::rooms_with_outdoor(layout, l) }).filter(|&ri| !facade || !layout.enclosures[ri].outdoor).map(|ri| layout.enclosures[ri].name.as_str()).collect();
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Rooms")).on_hover_text(if facade { tr("The façade shows the levels and rooms ticked, fitted onto the page. None ticked: the whole façade.") } else { tr("The page is centred on the rooms ticked; what does not fit is cut off at the edge. None ticked: the whole level.") });
            for r in rooms {
                let mut on = pg.plan.rooms.iter().any(|x| x == r);
                if ui.checkbox(&mut on, r).changed() {
                    pg.plan.rooms.retain(|x| x != r);
                    if on {
                        pg.plan.rooms.push(r.to_string());
                    }
                }
            }
        });
        ui.separator();
    }
    ui.horizontal(|ui| {
        ui.label(tr("Scale"));
        let shown = if pg.scale <= 1.0 { tr("Fit onto the page").to_string() } else { openecraft_core::graphics::scale_text(pg.scale) };
        egui::ComboBox::from_id_salt("plscale").selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(&mut pg.scale, 1.0, tr("Fit onto the page"));
            for s in [10.0, 20.0, 25.0, 50.0, 75.0, 100.0, 200.0, 250.0, 500.0] {
                ui.selectable_value(&mut pg.scale, s, openecraft_core::graphics::scale_text(s));
            }
        });
        // Asked after the choice: a fitted page has no scale to type (its 1 : 1 would be
        // clamped to the least scale and the choice lost).
        if pg.scale > 1.0 {
            ui.add(egui::DragValue::new(&mut pg.scale).range(2.0..=100_000.0).speed(0.5).prefix("1 : "));
        }
    });
    if dims {
        dimension_plan_options(ui, pg);
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut pg.plan.tags, tr("Device tags"));
        ui.checkbox(&mut pg.plan.circuit_colors, tr("Circuit colours"));
        ui.checkbox(&mut pg.plan.connections, tr("Connections of the circuits"));
        ui.checkbox(&mut pg.plan.room_names, tr("Room identifiers"));
        ui.checkbox(&mut pg.plan.room_descriptions, tr("Room descriptions")).on_hover_text(tr("The descriptions of the location identifiers of the rooms (structure management or the properties of the room)"));
        ui.checkbox(&mut pg.plan.heights, tr("Heights")).on_hover_text(tr("The heights of the devices beside them in wall views (h = 1.05 m) and on façades (+2.20 m)"));
        ui.checkbox(&mut pg.plan.zones, tr("Installation zones")).on_hover_text(tr("Wall views: the installation zones switched on (those of DIN 18015-3 unless changed with installation_zones), dashed, where cables run hidden in the wall"));
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut pg.plan.legend, tr("Legend"));
        ui.add_enabled_ui(pg.plan.legend, |ui| {
            egui::ComboBox::from_id_salt("pllegend").selected_text(tr(pg.plan.legend_at.title())).show_ui(ui, |ui| {
                for at in openecraft_core::model::LegendAt::ALL {
                    ui.selectable_value(&mut pg.plan.legend_at, at, tr(at.title()));
                }
            });
        });
    });
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Font sizes"));
        for (label, v) in [(tr("Device tags"), &mut pg.plan.tag_size), (tr("Rooms"), &mut pg.plan.room_size), (tr("Legend"), &mut pg.plan.legend_size)] {
            ui.label(label);
            ui.add(egui::DragValue::new(v).range(2.0..=72.0).speed(0.1).max_decimals(1).suffix(" pt"));
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Symbol sizes"));
        for (label, v) in [(tr("Devices"), &mut pg.plan.symbol_scale), (tr("Cabinets"), &mut pg.plan.cabinet_scale)] {
            ui.label(label);
            ui.add(egui::DragValue::new(v).range(10.0..=1000.0).speed(1.0).max_decimals(0).suffix(" %"));
        }
    });
    tag_parts_options(ui, pg, layout, level);
}

/// How the device tags of an installation plan page are shortened, with a tag of level
/// `level` as the example.
fn tag_parts_options(ui: &mut egui::Ui, pg: &mut openecraft_core::model::Page, layout: &openecraft_core::model::panel::Layout, level: u64) {
    // A tag of the level as the example of the choice.
    let example = openecraft_core::panel::buildings::rooms_on(layout, level)
        .into_iter()
        .flat_map(|ri| layout.enclosures[ri].items.iter())
        .map(|it| it.tag.as_str())
        .find(|t| openecraft_core::structure::Dt::parse(t).tag().starts_with('='))
        .unwrap_or("=UV1+W2-X1")
        .to_string();
    ui.add_enabled_ui(pg.plan.tags, |ui| {
        ui.horizontal(|ui| {
            use openecraft_core::model::TagParts;
            ui.label(tr("Tags shown as"));
            let preset = TagParts::PRESETS.iter().find(|(_, t)| *t == pg.plan.tag_parts).map(|(n, _)| tr(n).to_string());
            let shown = format!("{}  ({})", preset.unwrap_or_else(|| tr("Custom").to_string()), pg.plan.tag_parts.apply(&example));
            egui::ComboBox::from_id_salt("pltags").selected_text(shown).show_ui(ui, |ui| {
                for (name, t) in TagParts::PRESETS {
                    ui.selectable_value(&mut pg.plan.tag_parts, t, format!("{}  ({})", tr(name), t.apply(&example)));
                }
            });
        });
        ui.collapsing(tr("Custom"), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Parts of the device tags"));
                for asp in openecraft_core::structure::Aspect::ALL {
                    ui.checkbox(pg.plan.tag_parts.get_mut(asp), format!("{} {}", asp.prefix(), asp.title()));
                }
            });
        });
    });
}

#[cfg(test)]
mod tests;
