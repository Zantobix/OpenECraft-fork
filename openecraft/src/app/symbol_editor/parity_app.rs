//! The functions of the old symbol editor that need the editor (P27): the questions of an export
//! and of an import, and the copy of a built-in symbol for all placements in the project.

use super::*;

impl App {
    /// The questions of the editor that end in a file or the library (P27): how a drawing is
    /// exported (G14, G15) and how a drawing or picture is imported (G13).
    pub(crate) fn parity_dialogs(&mut self, ctx: &egui::Context) {
        if let Some((u, format)) = self.symed.parity.export_ask.clone() {
            let svg = format == parity::DrawingFormat::Svg;
            let pictures = !svg && !openecraft_core::dxf::symbol_pictures(&u, "symbol", |_, _| false).is_empty();
            let title = if pictures { tr("Pictures of the symbol") } else { tr("Symbol") };
            if let Some(export) = drawing_ask(ctx, title, pictures, false, !svg, &mut self.symed.parity.drawing) {
                self.symed.parity.export_ask = None;
                if export {
                    let choice = self.symed.parity.drawing;
                    if svg {
                        let (name, bytes) = parity::svg_file(&u, choice.grid);
                        self.export_bytes(ctx, name, (tr("SVG drawing"), "svg"), &bytes);
                    } else {
                        let name = format!("{}.dxf", drawing_stem(&u.name));
                        self.export_with_files(ctx, name, (tr("DXF drawing"), "dxf"), |stem, taken| symbol_dxf_files(&u, choice, stem, taken));
                    }
                }
            }
        }
        let Some(ask) = self.symed.parity.drawing_ask.as_mut() else { return };
        match parity::drawing_import_ask(ctx, ask) {
            None => {}
            Some(parity::ImportAnswer::Cancel) => self.symed.parity.drawing_ask = None,
            Some(answer) => {
                if let Some(ask) = self.symed.parity.drawing_ask.take() {
                    self.put_drawing(ask, answer == parity::ImportAnswer::New);
                }
            }
        }
    }

    /// The drawing asked about into the library: a `new` symbol, opened and shown whole, else
    /// appended to the open symbol (G13).
    pub(crate) fn put_drawing(&mut self, mut ask: parity::DrawingAsk, new: bool) {
        self.symed.open = true;
        let open = ask.open.take().filter(|_| !new);
        let command = ask.command;
        let key = match open {
            Some(key) => {
                let parts = ask.scaled();
                if let Some(u) = self.library.prj.symbols.iter_mut().find(|u| u.key == key) {
                    parts.append_to(u);
                }
                self.library.name_step("import_dxf_symbol_append");
                key
            }
            None => {
                let u = ask.into_symbol(&self.library.prj);
                let key = u.key.clone();
                self.library.prj.symbols.push(u);
                self.library.name_step(command);
                key
            }
        };
        self.symed.doc = Doc::Symbol(key.clone());
        self.symed.row = Row::Base;
        if let Some(u) = self.library.prj.symbols.iter().find(|u| u.key == key).cloned() {
            self.symed.fit(&u, &[]);
        }
        self.library.note_change(false);
    }

    /// A drawing read for the library (G13): asked for its size and where it goes when there is
    /// something to ask, else a new symbol at once.
    pub(crate) fn ask_drawing(&mut self, name: &str, parts: openecraft_core::dxf_geometry::SymbolParts, command: &'static str) {
        let ask = parity::DrawingAsk::new(name, parity::open_with_objects(&self.library.prj, &self.symed.doc), parts, command);
        if ask.asks() {
            self.symed.open = true;
            self.symed.parity.drawing_ask = Some(ask);
        } else {
            self.put_drawing(ask, true);
        }
    }

    /// G22 (upstream `edit_builtin_symbol`): the built-in symbol `key` copied into the project,
    /// every placement drawn with the copy (one undo step of the project), and the copy opened
    /// in the editor; a change saved goes back to all of them.
    pub(crate) fn edit_builtin_for_all(&mut self, ctx: &egui::Context, key: &str) {
        let name = parity::builtin_def(key).map(|d| tr(d.name).to_string()).unwrap_or_else(|| key.to_string());
        let sections = self.sections();
        let (held, outside) = (self.pages_left_out(&sections), openecraft_panes::app::replace_symbol::Outside::of(&self.session.prj, key, &sections));
        match super::super::edit_step(&mut self.session, "copy_symbol_for_all", |prj| openecraft_core::ops::copy_symbol_for_all(prj, key, &name, &held)) {
            Ok(done) => {
                if let Some(told) = parity::left_message(&done, outside.as_ref()) {
                    family::toast(ctx, told, false);
                }
                self.library.name_step("take_from_project");
                self.symbol_from_project(&done.key);
                self.symed.doc = Doc::Symbol(done.key);
                self.symed.row = Row::Base;
                self.symed.set_selection(Vec::new());
            }
            Err(e) => family::message(ctx, openecraft_core::issue::Severity::Error, e, false),
        }
    }

    /// A symbol showing the picture or SVG drawing `file` for the library, named after it: asked
    /// for its size and whether it goes into the open symbol (G13); an SVG drawing of a symbol is
    /// the whole symbol in its size. Its connection points are added in the editor.
    pub(crate) fn symbol_image_loaded(&mut self, ctx: &egui::Context, file: &str, bytes: &[u8]) {
        let name = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        if openecraft_core::symbol_svg::is_svg(bytes) {
            match openecraft_core::symbol_svg::symbol_parts(&String::from_utf8_lossy(bytes)) {
                Ok(mut parts) => {
                    if parts.skipped > 0 {
                        self.notify(ctx, tr_fmt!("Not imported: {} objects", parts.skipped));
                    }
                    let width = parts.size().x;
                    if parts.settings.is_empty() && width > 0.0 {
                        parts.scale(openecraft_core::symbol_image::WIDTH / width);
                    }
                    self.ask_drawing(name, parts, "symbol_from_image");
                }
                Err(e) => self.notify_error(ctx, tr_fmt!("SVG import failed: {}", e)),
            }
            return;
        }
        match openecraft_core::symbol_image::symbol(&self.library.prj.symbols, name, file, bytes, openecraft_core::symbol_image::WIDTH, None, Vec::new()) {
            Ok(u) => self.ask_drawing(name, openecraft_core::dxf_geometry::SymbolParts::of(u.prims), "symbol_from_image"),
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// What the ribbon asks of the old symbol editor's functions: an export of the drawing shown
    /// (G14, G15), the symbol as a shipped symbol file (G24), a built-in symbol for all placements (G22).
    pub(crate) fn parity_action(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::ExportDrawing(format) => {
                self.symed.parity.export_ask = parity::shown_drawing(&self.library.prj, &self.symed.doc, self.symed.view).map(|u| (u, format));
            }
            Action::Ship => {
                if let Doc::Symbol(k) = self.symed.doc.clone() {
                    match self.symed.parity.ship.file(&self.library.prj, &k) {
                        Ok((name, bytes)) => self.export_bytes(ctx, name, (tr("OpenECraft symbol file"), "json"), &bytes),
                        Err(e) => family::message(ctx, openecraft_core::issue::Severity::Error, e, false),
                    }
                }
            }
            Action::EditBuiltin(key) => self.edit_builtin_for_all(ctx, &key),
            _ => {}
        }
    }
}
