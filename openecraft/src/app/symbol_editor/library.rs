//! The library of the user that the family editor edits (see
//! `openecraft_core::families::library`): read from the app's store at start-up, saved
//! with the editor's button; a changed family replaces the one there was or is kept as a
//! copy, as the user chooses. No UI code beyond the question when saving.

use openecraft_core::families::library::{self, FamilyLibrary};
use openecraft_core::model::Project;
use openecraft_ui::io::Store;

const KEY: &str = "family_library";

pub struct Library {
    store: Store,
    /// The library being edited.
    pub prj: Project,
    /// The library as last saved (or read).
    saved: Project,
    /// The stored library is still expected.
    loading: bool,
    /// Families changed since the last save that existed before: replace or copy?
    pub asking: Option<Vec<String>>,
    /// The library was given to the store in this session.
    wrote: bool,
    /// Earlier states of the library for undo, later ones for redo; `last` the state
    /// they follow.
    undo: Vec<Project>,
    redo: Vec<Project>,
    last: Project,
}

impl Library {
    pub fn start(store: Store, ctx: &egui::Context) -> Library {
        store.load(ctx, KEY);
        let prj = FamilyLibrary::default().to_project();
        Library { store, saved: prj.clone(), last: prj.clone(), prj, loading: true, asking: None, wrote: false, undo: Vec::new(), redo: Vec::new() }
    }

    /// Takes the stored library once it is read (unless the user changed the library
    /// meanwhile).
    pub fn poll(&mut self) {
        if !self.loading {
            return;
        }
        // The store of the library is its own (another inbox than the autosave's).
        while let Some((key, value)) = self.store.poll() {
            if key != KEY {
                continue;
            }
            self.loading = false;
            let read = value.and_then(|v| FamilyLibrary::from_json(&String::from_utf8_lossy(&v)).ok());
            if let Some(lib) = read.filter(|_| !self.unsaved()) {
                self.prj = lib.to_project();
                self.saved = self.prj.clone();
                self.last = self.prj.clone();
            }
        }
    }

    /// Notes a change of the library for undo (not while a drag runs: `busy`).
    pub fn track(&mut self, busy: bool) {
        if busy || FamilyLibrary::of_project(&self.prj) == FamilyLibrary::of_project(&self.last) {
            return;
        }
        self.undo.push(std::mem::replace(&mut self.last, self.prj.clone()));
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        if let Some(p) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.prj, p));
            self.last = self.prj.clone();
        }
    }

    pub fn redo(&mut self) {
        if let Some(p) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.prj, p));
            self.last = self.prj.clone();
        }
    }

    /// Changes not saved yet.
    pub fn unsaved(&self) -> bool {
        FamilyLibrary::of_project(&self.prj) != FamilyLibrary::of_project(&self.saved)
    }

    /// Saves the library: when families that were there before changed, asks first
    /// (`asking`) whether they replace them or are kept as copies.
    pub fn save(&mut self) {
        let changed = library::changed(&self.saved, &self.prj);
        if changed.is_empty() {
            self.write();
        } else {
            self.asking = Some(changed);
        }
    }

    /// The answer to `asking`: the changes replace the families (`true`) or are kept as
    /// copies; then the library is written.
    pub fn answer(&mut self, replace: bool) {
        let Some(keys) = self.asking.take() else { return };
        if !replace {
            for k in keys {
                library::keep_as_copy(&self.saved, &mut self.prj, &k, |n| openecraft_i18n::tr_fmt!("{} (copy)", n));
            }
        }
        self.write();
    }

    /// Changes since the last save are dropped.
    pub fn discard(&mut self) {
        self.prj = self.saved.clone();
        self.asking = None;
        self.track(false);
    }

    fn write(&mut self) {
        let lib = FamilyLibrary::of_project(&self.prj);
        self.store.store(KEY, lib.to_json().into_bytes());
        self.saved = self.prj.clone();
        self.wrote = true;
    }

    /// The last save is written (asynchronously in the browser).
    pub fn written(&self) -> bool {
        !self.wrote || self.store.stored(KEY)
    }
}
