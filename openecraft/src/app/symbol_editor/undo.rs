//! Undo and redo of the symbol editor (review R61.7): the steps of the rule in its window first,
//! then those of the library.

use super::{App, Doc};

impl App {
    /// Ctrl+Z in the symbol editor (review R61.7): the steps of the rule in its window first,
    /// then the library's; the window follows what the library says then.
    pub(in crate::app) fn symed_undo(&mut self) {
        if self.symed.expert.undo_draft() {
            return;
        }
        self.library.undo();
        self.symed.set_selection(Vec::new());
        if let Doc::Family(k) = &self.symed.doc {
            self.symed.expert.follow_library(&self.library.prj, k);
        }
    }

    /// Ctrl+Y: the opposite of [`Self::symed_undo`].
    pub(in crate::app) fn symed_redo(&mut self) {
        if self.symed.expert.redo_draft() {
            return;
        }
        self.library.redo();
        self.symed.set_selection(Vec::new());
        if let Doc::Family(k) = &self.symed.doc {
            self.symed.expert.follow_library(&self.library.prj, k);
        }
    }
}
