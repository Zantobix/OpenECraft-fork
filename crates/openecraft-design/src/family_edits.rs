//! The changes of a family that keep its drawings in step, one function for the editor, the
//! command line and the MCP server (T3 of the cross-check after R55: an edit of the window and
//! the same edit by command give the same project).

use crate::families::{self, drawings::{self, Drawing}, rules::Target, values};
use crate::model::Project;

/// Sets property `field` of target `t` of family `key` to `value` in context `ctx` (the one way,
/// `families::values::set`), then lets the drawings follow the connections: their points follow
/// the list, and a connection repeated per piece or no longer is drawn so. Gives whether the
/// connections repeated per piece changed (what was chosen of them is gone).
pub fn set_property(prj: &mut Project, key: &str, t: &Target, field: &str, value: &str, ctx: &values::Context) -> Result<bool, String> {
    let old = families::connections_of(prj, key);
    values::set(prj, key, t, field, value, ctx)?;
    follow(prj, key, &old)
}

/// The drawings of family `key` made to follow its connections after they were `old` (see
/// [`set_property`]); whether the connections repeated per piece changed.
pub fn follow(prj: &mut Project, key: &str, old: &[crate::model::families::Connection]) -> Result<bool, String> {
    drawings::follow_connections(prj, key, old)?;
    let per_piece = |l: &[crate::model::families::Connection]| l.iter().filter(|c| c.repeat_mode() == openecraft_parts::repeat::Mode::PerPiece).map(|c| c.name.clone()).collect::<Vec<_>>();
    if per_piece(old) == per_piece(&families::connections_of(prj, key)) {
        return Ok(false);
    }
    drawings::ensure(prj, key, Drawing::Schematic, &crate::installation::current_drawing_of(Drawing::Schematic))?;
    drawings::sync(prj, key)?;
    Ok(true)
}

#[cfg(test)]
mod tests;
