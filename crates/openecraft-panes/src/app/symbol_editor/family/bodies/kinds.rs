//! The kinds of bodies (B1.15): what follows from the shape, in one place.

use super::*;

impl NewBody {
    /// B1.15: from the kind follow its symbol and its name, alike in the ribbon, the structure and
    /// the window (the names from the one table of the shapes, `schema::SHAPES`).
    pub const ALL: [NewBody; 4] = [NewBody::Box, NewBody::Cylinder, NewBody::Extrusion, NewBody::Pyramid];

    pub fn of(s: &Shape) -> NewBody {
        match s {
            Shape::Box { .. } => NewBody::Box,
            Shape::Cylinder { .. } => NewBody::Cylinder,
            Shape::Extrusion { .. } => NewBody::Extrusion,
            Shape::Pyramid { .. } => NewBody::Pyramid,
        }
    }

    pub fn icon(self) -> Icon {
        [Icon::Cube, Icon::Cylinder, Icon::Polygon, Icon::Pyramid][self as usize]
    }

    pub fn title(self) -> &'static str {
        tr(openecraft_core::families::schema::SHAPES[self as usize].1)
    }
}
