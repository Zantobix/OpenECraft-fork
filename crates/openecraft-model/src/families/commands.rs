//! The commands on the elements of a family (building block B8), one for the editor, the
//! command line and the MCP server: the stack of each view with its groups is changed only
//! through the rules of `openecraft_parts::stack`, so that every way lands in a valid state
//! (B7.6). B7 after the cross-check of R55: one interface, two stores – the bodies of the 3D
//! model and the elements of a drawing give their stack the same way.

use crate::model::families::Connection;
use crate::model::Project;
use openecraft_parts::bodies::Body;
pub use openecraft_parts::stack::{into_group, moved_to, Op, Stack};

/// What is wrong with the state of family `key` (B7.6): a group whose bodies do not lie
/// together, a body in a group the family does not have, two bodies with the same key. Empty
/// after every command of every way.
pub fn invariants(prj: &Project, key: &str) -> Vec<String> {
    let list = super::bodies_of(prj, key);
    let groups: Vec<&str> = list.iter().map(|b| b.group.as_str()).collect();
    let mut out = Vec::new();
    if !openecraft_parts::stack::together_already(&groups) {
        out.push(format!("the groups of {key} do not lie together: {groups:?}"));
    }
    let known = super::body_groups(prj, key);
    for g in groups.iter().filter(|g| !g.is_empty()) {
        if !known.iter().any(|(_, x)| x.key == *g) {
            out.push(format!("a body of {key} is in group {g}, which the family does not have"));
        }
    }
    let ids: Vec<&str> = list.iter().map(super::body_id).filter(|k| !k.is_empty()).collect();
    for (i, k) in ids.iter().enumerate() {
        if ids[..i].contains(k) {
            out.push(format!("two bodies of {key} have the key {k}"));
        }
    }
    out
}

/// The bodies of a 3D model as a stack (B7: the store of the 3D model).
pub struct Bodies<'a>(pub &'a mut Vec<Body>);

impl Stack for Bodies<'_> {
    type Item = Body;
    fn len(&self) -> usize {
        self.0.len()
    }
    fn group(&self, i: usize) -> String {
        self.0[i].group.clone()
    }
    fn set_group(&mut self, i: usize, g: &str) {
        self.0[i].group = g.to_string();
    }
    fn item(&self, i: usize) -> Body {
        self.0[i].clone()
    }
    fn insert(&mut self, at: usize, mut item: Body) {
        // A key of its own (made when the family is stored).
        item.id.clear();
        self.0.insert(at.min(self.0.len()), item);
    }
    fn remove(&mut self, i: usize) {
        self.0.remove(i);
    }
    fn reorder(&mut self, order: &[usize]) {
        openecraft_parts::stack::permute(self.0, order);
    }
}

/// Runs the command `op` on the bodies `chosen` of `list` (see `openecraft_parts::stack::run`).
pub fn run_on_bodies(list: &mut Vec<Body>, op: Op, chosen: &[usize], clip: &mut Vec<Body>) -> Vec<usize> {
    openecraft_parts::stack::run(&mut Bodies(list), op, chosen, clip)
}

/// The connections of a family as a stack (B7: in no group; a connection is moved one place
/// after the other as a body is, `moved_to`).
pub struct Connections<'a>(pub &'a mut Vec<Connection>);

impl Stack for Connections<'_> {
    type Item = Connection;
    fn len(&self) -> usize {
        self.0.len()
    }
    fn group(&self, _: usize) -> String {
        String::new()
    }
    fn set_group(&mut self, _: usize, _: &str) {}
    fn item(&self, i: usize) -> Connection {
        self.0[i].clone()
    }
    fn insert(&mut self, at: usize, item: Connection) {
        self.0.insert(at.min(self.0.len()), item);
    }
    fn remove(&mut self, i: usize) {
        self.0.remove(i);
    }
    fn reorder(&mut self, order: &[usize]) {
        openecraft_parts::stack::permute(self.0, order);
    }
}

#[cfg(test)]
mod tests;
