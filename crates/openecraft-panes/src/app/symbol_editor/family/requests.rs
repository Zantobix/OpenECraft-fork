//! What parts of the symbol editor that hold no project ask of the family, kept in the context of
//! egui until the editor takes them as edits.

use super::*;

/// The edits asked by parts of the editor that hold no project, kept in `ctx` until the editor
/// takes them: a level chosen (`LEVEL_REQUEST`), the 2D step of a connection with a step of its own set by dragging a
/// further piece (A-R54.V.4, `pieces::CONNECTION_STEP`: the connection keeps it, the drawing follows).
pub fn requests(ctx: &egui::Context, prj: &Project, doc: &Doc, row: &Row) -> Vec<Edit> {
    let mut out = Vec::new();
    if let Some(l) = taken::<crate::app::symbol_editor::Level>(ctx, LEVEL_REQUEST) {
        out.push(Edit::Level(l));
    }
    let asked = taken::<(String, P)>(ctx, super::pieces::CONNECTION_STEP);
    if let (Some((name, step)), Doc::Family(k)) = (asked, doc) {
        if let Some(i) = families::connections_of(prj, k).iter().position(|c| c.name == name) {
            let when = families::values::context_of(prj, k, &bodies::condition_of_row(row));
            out.push(Edit::Property(families::rules::connection_target(i), openecraft_parts::rules::STEP_2D.to_string(), format!("{}; {}", step.x, step.y), when));
        }
    }
    out
}

/// What is kept in `ctx` under `name`, taken away.
fn taken<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, name: &str) -> Option<T> {
    ctx.data_mut(|d| {
        let id = egui::Id::unique(name);
        let v = d.get_temp::<T>(id);
        d.remove::<T>(id);
        v
    })
}
