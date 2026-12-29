//! What the symbol editor shares with the other drawing exports and imports: how a drawing is
//! exported (DXF style, pictures, guides), its size when imported, which part's picture a
//! part picture shows.

use openecraft_i18n::tr;
use openecraft_core::dxf::DxfStyle;
use openecraft_core::geom::P;
use openecraft_core::symbols::PictureSource;
use openecraft_core::symlib::UserSymbol;
use crate::io::FileSet;
use egui::RichText;

const SCALES: std::ops::RangeInclusive<f32> = 0.0001..=10_000.0;

/// The scale (if `scaled`) of a drawing of `size` mm and the width and height it gives; each follows the others.
pub fn drawing_size_rows(ui: &mut egui::Ui, size: P, scale: &mut f32, scaled: bool) {
    egui::Grid::new("drawing_ask_size").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        if scaled {
            ui.label(tr("Scale"));
            ui.add(egui::DragValue::new(scale).range(SCALES).clamp_existing_to_range(false).speed(0.01).max_decimals(4));
            ui.end_row();
        }
        for (label, size) in [(tr("Width"), size.x), (tr("Height"), size.y)] {
            if size < 1e-3 {
                continue;
            }
            ui.label(label);
            let mut now = size * *scale;
            if ui.add(egui::DragValue::new(&mut now).range(0.01..=10_000.0).clamp_existing_to_range(false).speed(0.5).max_decimals(2).suffix(" mm")).changed() {
                *scale = (now / size).clamp(*SCALES.start(), *SCALES.end());
            }
            ui.end_row();
        }
    });
}

/// Which part's picture a part picture shows.
pub fn picture_source_edit(ui: &mut egui::Ui, source: &mut PictureSource) {
    ui.label(tr("Picture of"));
    let title = |s: PictureSource| match s {
        PictureSource::Part(1) => tr("Main part of the device"),
        PictureSource::Part(_) => tr("Part of the device by position"),
        PictureSource::Function => tr("Part of this function"),
    };
    egui::ComboBox::from_id_salt("picture_source").selected_text(title(*source)).show_ui(ui, |ui| {
        ui.selectable_value(source, PictureSource::Part(1), title(PictureSource::Part(1)));
        let n = if let PictureSource::Part(n) = *source { n.max(2) } else { 2 };
        ui.selectable_value(source, PictureSource::Part(n), title(PictureSource::Part(n)));
        ui.selectable_value(source, PictureSource::Function, title(PictureSource::Function));
    });
    ui.end_row();
    if let PictureSource::Part(n) = source {
        if *n != 1 {
            ui.label(tr("Position in the parts list"));
            ui.add(egui::DragValue::new(n).range(2..=99).clamp_existing_to_range(false).speed(0.1));
            ui.end_row();
        }
    }
}

/// How a symbol or title block is exported as a drawing, kept for the next export.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DrawingExport {
    /// The drawing keeps its pictures to itself, without files beside it.
    pub pictures_inside: bool,
    /// The drawing of a title block has the page frame and the list of placeholders on a locked layer.
    pub frame: bool,
    /// The drawing has the points of the grid on a locked layer.
    pub grid: bool,
    /// The parts of [`DxfStyle`], for a DXF drawing.
    pub index_colors: bool,
    pub no_line_weights: bool,
    pub utf8: bool,
}

impl DrawingExport {
    pub fn style(&self) -> DxfStyle {
        DxfStyle { index_colors: self.index_colors, no_line_weights: self.no_line_weights, utf8: self.utf8 }
    }
}

impl Default for DrawingExport {
    fn default() -> Self {
        Self { pictures_inside: false, frame: true, grid: false, index_colors: false, no_line_weights: false, utf8: false }
    }
}

/// Asks before a drawing is exported how it holds its `pictures`, when it has some, and with which guides it comes, the
/// page `frame` only for a title block, and how a `dxf` file is written; gives true for Export and false for Cancel.
pub fn drawing_ask(ctx: &egui::Context, title: &str, pictures: bool, frame: bool, dxf: bool, choice: &mut DrawingExport) -> Option<bool> {
    let mut export = None;
    egui::Modal::new(egui::Id::unique("drawing_pictures")).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.label(RichText::new(title).strong());
        if pictures {
            let inside = &mut choice.pictures_inside;
            ui.radio_value(inside, false, tr("As files beside the drawing")).on_hover_text(tr("CAD programs show the pictures and can move them"));
            ui.radio_value(inside, true, tr("In one file with placeholders")).on_hover_text(tr("CAD programs show a box in place of a picture, OpenECraft reads the picture back"));
        }
        ui.add_space(4.0);
        ui.label(tr("Guides (not imported)"));
        if frame {
            ui.checkbox(&mut choice.frame, tr("Page frame and placeholders")).on_hover_text(tr("On a locked layer that is not plotted and not imported"));
        }
        ui.checkbox(&mut choice.grid, tr("Grid points")).on_hover_text(tr("On a locked layer that is not plotted and not imported"));
        if dxf {
            ui.add_space(4.0);
            ui.label(tr("For programs that do not read every DXF file"));
            ui.checkbox(&mut choice.index_colors, tr("Colours of the colour index only")).on_hover_text(tr("The nearest of 255 colours instead of the exact one; black and white become the line colour"));
            ui.checkbox(&mut choice.no_line_weights, tr("Without line weights"));
            ui.checkbox(&mut choice.utf8, tr("Texts in UTF-8 (AutoCAD 2007)")).on_hover_text(tr("Otherwise characters beyond ASCII are written as codes, which programs read from AutoCAD 2004 on"));
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(tr("Export…")).clicked() {
                export = Some(true);
            }
            if ui.button(tr("Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                export = Some(false);
            }
        });
    });
    export
}

/// The file name of the drawing of a symbol without its extension: a name such as "Motor 3/4" is no file name.
pub fn drawing_stem(name: &str) -> String {
    let stem: String = name.trim().chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    if stem.is_empty() { "symbol".into() } else { stem }
}

/// The DXF drawing of a symbol with the files of its pictures, written as `choice` says.
pub fn symbol_dxf_files(u: &UserSymbol, choice: DrawingExport, stem: &str, taken: &dyn Fn(&str, &[u8]) -> bool) -> Result<FileSet, String> {
    let pictures = if choice.pictures_inside { Vec::new() } else { openecraft_core::dxf::symbol_pictures(u, stem, taken) };
    let content = openecraft_dwg::dwg::symbol_dxf_2004(u, &pictures, choice.grid, choice.style())?.into_bytes();
    Ok(FileSet { content, beside: pictures.into_iter().map(|f| (f.name, f.bytes)).collect() })
}
