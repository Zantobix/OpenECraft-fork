//! The library of the user that the family editor edits (see
//! `openecraft_core::families::library`): read from the app's store at start-up, saved
//! with the editor's button; a changed family replaces the one there was or is kept as a
//! copy, as the user chooses. No UI code beyond the question when saving.
//!
//! The store keeps it as one file per family and symbol under `library/` with an index;
//! a library of an earlier version (one value, `family_library`) is read once and
//! written as files, the old value stays as it was.

use openecraft_core::families::library::{self, FamilyLibrary};
use openecraft_core::history::History;
use openecraft_core::model::Project;
use openecraft_ui::io::Store;

/// The library of earlier versions: one value.
pub const KEY: &str = "family_library";
/// The folder of the library's files in the store.
pub const FOLDER: &str = "library/";

pub fn index_key() -> String {
    format!("{FOLDER}{}", library::INDEX)
}

pub struct Library {
    pub store: Store,
    /// The library being edited.
    pub prj: Project,
    /// The library as last saved (or read).
    pub saved: Project,
    /// The stored library is still expected.
    pub loading: bool,
    /// Families changed since the last save that the open project uses, with the devices
    /// they touch: replace them there, or keep the changes as copies?
    pub asking: Option<Vec<(String, Vec<openecraft_core::installation::Affected>)>>,
    /// The library was given to the store in this session.
    pub wrote: bool,
    pub ctx: egui::Context,
    /// While loading: the index (`None`: not read yet; `Some(None)`: there is none), the
    /// library of earlier versions likewise, and the files the index lists as read.
    pub index: Option<Option<String>>,
    pub old: Option<Option<Vec<u8>>>,
    pub files: std::collections::BTreeMap<String, Option<String>>,
    /// The files as last written (or read): only changed ones are written again.
    pub written_files: std::collections::BTreeMap<String, String>,
    /// Undo and redo of the library through the operation engine of the project
    /// (`History`: typed steps, each named by its command, N8 and #798).
    pub history: History,
    /// The command the next step is named after (`note_change`); without one it is an
    /// edit of the library.
    pub step: Option<&'static str>,
}

/// The name of a step of the library without a command of its own.
pub const EDIT_STEP: &str = "edit_library";
/// Most undo steps of the library.
pub const UNDO_STEPS: usize = 100;

fn history_of(prj: &Project) -> History {
    let mut h = History::new(prj);
    h.set_limit(UNDO_STEPS);
    h
}

impl Library {
    pub fn start(store: Store, ctx: &egui::Context) -> Library {
        store.load(ctx, &index_key());
        store.load(ctx, KEY);
        let prj = FamilyLibrary::default().to_project();
        Library {
            store,
            saved: prj.clone(),
            history: history_of(&prj),
            step: None,
            prj,
            loading: true,
            asking: None,
            wrote: false,
            ctx: ctx.clone(),
            index: None,
            old: None,
            files: Default::default(),
            written_files: Default::default(),
        }
    }

    /// Takes the stored library once it is read (unless the user changed the library
    /// meanwhile).
    pub fn poll(&mut self) {
        if !self.loading {
            return;
        }
        while let Some((key, value)) = self.store.poll() {
            let text = |v: Option<Vec<u8>>| v.map(|v| String::from_utf8_lossy(&v).into_owned());
            if key == index_key() {
                let index = text(value);
                if let Some(names) = index.as_deref().and_then(|i| FamilyLibrary::files_of(i).ok()) {
                    for name in names {
                        self.store.load(&self.ctx, &format!("{FOLDER}{name}"));
                        self.files.entry(name).or_insert(None);
                    }
                }
                self.index = Some(index);
            } else if key == KEY {
                self.old = Some(value);
            } else if let Some(name) = key.strip_prefix(FOLDER) {
                if let Some(slot) = self.files.get_mut(name) {
                    *slot = Some(text(value).unwrap_or_default());
                }
            }
        }
        let read = match &self.index {
            None => return,
            Some(Some(index)) => {
                if self.files.values().any(Option::is_none) {
                    return;
                }
                let files = &self.files;
                FamilyLibrary::from_files(index, |name| files.get(name).cloned().flatten().filter(|t| !t.is_empty())).ok().map(|lib| (lib, false))
            }
            // No files yet: the library of an earlier version, written as files.
            Some(None) => match &self.old {
                None => return,
                Some(old) => old.as_ref().and_then(|v| FamilyLibrary::from_json(&String::from_utf8_lossy(v)).ok()).map(|lib| (lib, true)),
            },
        };
        self.loading = false;
        if let Some((lib, migrate)) = read.filter(|_| !self.unsaved()) {
            self.prj = lib.to_project();
            // Arcs saved as polylines of short pieces are curves (with handles) now.
            openecraft_core::symlib::round_arcs(&mut self.prj.symbols);
            self.prj.symbols.iter_mut().for_each(|u| u.name_elements());
            self.saved = self.prj.clone();
            self.history = history_of(&self.prj);
            if migrate {
                self.write();
            } else {
                self.written_files = FamilyLibrary::of_project(&self.prj).to_files().into_iter().collect();
            }
        }
        self.files.clear();
    }

    /// Names the next step of the library after `command` (a command of the editor such as
    /// `new_device_family` or `delete_symbol`).
    pub fn name_step(&mut self, command: &'static str) {
        self.step = Some(command);
    }

    /// Notes a change of the library as one typed undo step (not while a drag runs:
    /// `busy`), named by the command given with `name_step`.
    pub fn note_change(&mut self, busy: bool) {
        if busy {
            return;
        }
        if FamilyLibrary::of_project(&self.prj) == FamilyLibrary::of_project(self.history.committed()) {
            self.step = None;
            return;
        }
        let command = self.step.take().unwrap_or(EDIT_STEP);
        if !self.history.track_ops(&self.prj, Vec::new(), command) {
            // A change the engine cannot take as a step (a value not equal to itself): the
            // library starts over from it, as after a save.
            self.history = history_of(&self.prj);
        }
    }

    /// Runs the command `name` of the plugins on the library (an import of symbols asked for
    /// by the editor): one undo step named after it, as the same command is in a project.
    pub fn run_command(&mut self, plugins: &openecraft_api::Plugins, name: &str, args: serde_json::Value) -> Result<serde_json::Value, String> {
        let command = plugins.command(name).ok_or_else(|| openecraft_i18n::tr_fmt!("Unknown command: {}", name))?;
        // What was edited before is a step of its own.
        self.note_change(false);
        let args = args.as_object().cloned().unwrap_or_default();
        let (value, _) = plugins.run_txn(command, &mut self.history, &mut self.prj, openecraft_core::engine::Origin::Editor, false, &args)?;
        Ok(value)
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// The command of the step undo takes back next.
    pub fn next_undo(&self) -> Option<&str> {
        self.history.next_undo().map(|t| t.command.as_str())
    }

    /// The command of the step redo does again next.
    pub fn next_redo(&self) -> Option<&str> {
        self.history.next_redo().map(|t| t.command.as_str())
    }

    pub fn undo(&mut self) {
        if self.history.can_undo() {
            let _ = self.history.undo(&mut self.prj);
        }
    }

    pub fn redo(&mut self) {
        if self.history.can_redo() {
            let _ = self.history.redo(&mut self.prj);
        }
    }

    /// Changes not saved yet.
    pub fn unsaved(&self) -> bool {
        FamilyLibrary::of_project(&self.prj) != FamilyLibrary::of_project(&self.saved)
    }

    /// Saves the library: when changed families have devices in the open project
    /// `project`, asks first (`asking`) whether they are replaced there or the changes
    /// are kept as copies; otherwise it is written at once.
    pub fn save(&mut self, project: &Project) {
        let touched: Vec<(String, Vec<openecraft_core::installation::Affected>)> = library::changed(&self.saved, &self.prj)
            .into_iter()
            .map(|k| {
                let a = openecraft_core::installation::affected(project, &self.prj, &k);
                (k, a)
            })
            .filter(|(_, a)| !a.is_empty())
            .collect();
        if touched.is_empty() {
            self.write();
        } else {
            self.asking = Some(touched);
        }
    }

    /// The answer to `asking`: the changes replace the families (`true`) or are kept as
    /// copies; then the library is written.
    pub fn answer(&mut self, replace: bool) {
        let Some(asked) = self.asking.take() else { return };
        if !replace {
            for (k, _) in asked {
                library::keep_as_copy(&self.saved, &mut self.prj, &k, |n| openecraft_i18n::tr_fmt!("{} (copy)", n));
            }
        }
        self.write();
    }

    /// Changes since the last save are dropped.
    pub fn discard(&mut self) {
        self.prj = self.saved.clone();
        self.asking = None;
        self.forget();
    }

    /// Undo reaches back to the last save only.
    pub fn forget(&mut self) {
        self.history = history_of(&self.prj);
        self.step = None;
    }

    pub fn write(&mut self) {
        self.prj.symbols.iter_mut().for_each(|u| u.name_elements());
        let lib = FamilyLibrary::of_project(&self.prj);
        // The index last (always, so that `written` can tell): it lists only files
        // written before it.
        for (name, content) in lib.to_files() {
            if name == library::INDEX || self.written_files.get(&name) != Some(&content) {
                self.store.store(&format!("{FOLDER}{name}"), content.clone().into_bytes());
                self.written_files.insert(name, content);
            }
        }
        self.saved = self.prj.clone();
        self.wrote = true;
        self.forget();
    }

    /// The last save is written (asynchronously in the browser).
    pub fn written(&self) -> bool {
        !self.wrote || self.store.stored(&index_key())
    }
}

#[cfg(test)]
mod tests;
