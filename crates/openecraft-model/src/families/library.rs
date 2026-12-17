//! The library of device families of the user: the families made or changed in the
//! family editor with their drawings, kept beside the program (in the user's data
//! folder) and independent of a project. A project takes along the families of the
//! library it uses (`adopt`), so that it opens elsewhere as it was drawn.
//!
//! In the editor the library is held as a [`Project`] with only families and symbols,
//! so that everything made for the families of a project works on it unchanged.
//!
//! It is kept as one readable JSON file per item, as library items will be
//! (`families/<key>.json`, `symbols/<key>.json`), with an index (`index.json`) giving
//! their order; [`FamilyLibrary::to_files`] and [`FamilyLibrary::from_files`]. The
//! library of earlier versions was one file (`library.json`, [`FamilyLibrary::from_json`]).

use super::drawings::{self, Drawing};
use super::{builtin_family, derive, lineage};
use crate::model::families::DeviceFamily;
use crate::model::symlib::UserSymbol;
use crate::model::Project;
use openecraft_i18n::{tr, tr_const};
use serde::{Deserialize, Serialize};

/// The index of the library's files.
pub const INDEX: &str = "index.json";

/// The order of the items of the library: the paths of their files (`index.json`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryIndex {
    /// The form its files are written in (`legacy::FORMAT`); 0: before it was noted.
    #[serde(skip_serializing_if = "is_zero")]
    pub format: u32,
    pub families: Vec<String>,
    pub symbols: Vec<String>,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

/// A file name for the item `key` in folder `folder`: the key with characters other than
/// letters, digits, `.`, `_` and `-` replaced, and a number added when another item of
/// the folder (`taken`) has that name already.
fn file_name(folder: &str, key: &str, taken: &mut Vec<String>) -> String {
    let mut stem: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' }).collect();
    if stem.is_empty() || stem.starts_with('.') {
        stem.insert(0, '_');
    }
    let mut name = format!("{folder}/{stem}.json");
    let mut n = 2;
    while taken.contains(&name) {
        name = format!("{folder}/{stem}-{n}.json");
        n += 1;
    }
    taken.push(name.clone());
    name
}

/// The library of the user (formerly kept as one file, `library.json`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FamilyLibrary {
    pub families: Vec<DeviceFamily>,
    /// The drawings of the families and the user's symbols.
    pub symbols: Vec<UserSymbol>,
}

impl FamilyLibrary {
    /// The library as a project to edit.
    pub fn to_project(&self) -> Project {
        let mut prj = Project::default();
        *prj.symbols = self.symbols.clone();
        prj.pages.clear();
        prj.property_db.families.clone_from(&self.families);
        // Written in the form of now (`legacy`): what the rest of the program reads.
        super::legacy::upgrade(&mut prj);
        prj
    }

    /// The library held by `prj` (see [`FamilyLibrary::to_project`]).
    pub fn of_project(prj: &Project) -> FamilyLibrary {
        FamilyLibrary { families: prj.property_db.families.clone(), symbols: prj.symbols.to_vec() }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<FamilyLibrary, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    /// The files of the library: (path, content), one per family and symbol, the index
    /// last (written after the items it lists). The same library gives the same files.
    pub fn to_files(&self) -> Vec<(String, String)> {
        let mut index = LibraryIndex { format: super::legacy::FORMAT, ..Default::default() };
        let mut out = Vec::new();
        let mut taken = Vec::new();
        for f in &self.families {
            let name = file_name("families", &f.key, &mut taken);
            out.push((name.clone(), serde_json::to_string_pretty(f).unwrap_or_default()));
            index.families.push(name);
        }
        for u in &self.symbols {
            let name = file_name("symbols", &u.key, &mut taken);
            out.push((name.clone(), serde_json::to_string_pretty(u).unwrap_or_default()));
            index.symbols.push(name);
        }
        out.push((INDEX.to_string(), serde_json::to_string_pretty(&index).unwrap_or_default()));
        out
    }

    /// The form the files of index `index` are written in (0: before it was noted).
    pub fn format_of(index: &str) -> u32 {
        serde_json::from_str::<LibraryIndex>(index).map_or(0, |i| i.format)
    }

    /// The files of a library of an older form kept beside it before it is first written
    /// in the form of now (B20, concept part 8): `files` (path, content) as read, each under
    /// the folder `backup-<form>/`.
    pub fn backup(format: u32, files: &[(String, String)]) -> Vec<(String, String)> {
        files.iter().map(|(name, content)| (format!("backup-{format}/{name}"), content.clone())).collect()
    }

    /// The files the index `index` lists.
    pub fn files_of(index: &str) -> Result<Vec<String>, String> {
        let index: LibraryIndex = serde_json::from_str(index).map_err(|e| e.to_string())?;
        Ok(index.families.into_iter().chain(index.symbols).collect())
    }

    /// The library from its index and the files it lists (`read`: the content of a file,
    /// `None` when it is missing: that item is left out).
    pub fn from_files(index: &str, read: impl Fn(&str) -> Option<String>) -> Result<FamilyLibrary, String> {
        let index: LibraryIndex = serde_json::from_str(index).map_err(|e| e.to_string())?;
        let mut lib = FamilyLibrary::default();
        for name in &index.families {
            if let Some(text) = read(name) {
                lib.families.push(serde_json::from_str(&text).map_err(|e| format!("{name}: {e}"))?);
            }
        }
        for name in &index.symbols {
            if let Some(text) = read(name) {
                lib.symbols.push(serde_json::from_str(&text).map_err(|e| format!("{name}: {e}"))?);
            }
        }
        Ok(lib)
    }
}

/// The symbols that are drawings of family `f`.
fn drawings_of(f: &DeviceFamily) -> Vec<&str> {
    [f.schematic.as_str(), f.plan.as_str()].into_iter().filter(|k| !k.is_empty()).collect()
}

/// Puts family `key` of the library `lib` into the project `prj`, with the base families
/// it builds on (those not built in) and their drawings; a version the project has is
/// replaced. Gives the keys of the families put in.
pub fn adopt(prj: &mut Project, lib: &Project, key: &str) -> Vec<String> {
    let (fams, symbols) = to_adopt(lib, key);
    put(prj, fams, symbols)
}

/// What [`adopt`] puts into a project for family `key` of the library `lib`: the families
/// of its lineage that are not built in (the bases first) and their drawings. The editor
/// hands them to the command `use_device_families`, so that taking a family is a step of
/// the engine.
pub fn to_adopt(lib: &Project, key: &str) -> (Vec<DeviceFamily>, Vec<crate::symlib::UserSymbol>) {
    let chain: Vec<DeviceFamily> = lineage(lib, key).into_iter().rev().filter(|f| !f.builtin).cloned().collect();
    let symbols = chain.iter().flat_map(drawings_of).filter_map(|sym| lib.symbols.iter().find(|u| u.key == sym).cloned()).collect();
    (chain, symbols)
}

/// Puts families `fams` and their drawings `symbols` into `prj`, replacing those of the
/// same keys; gives the keys of the families.
pub fn put(prj: &mut Project, fams: Vec<DeviceFamily>, symbols: Vec<crate::symlib::UserSymbol>) -> Vec<String> {
    for u in symbols {
        prj.symbols.retain(|x| x.key != u.key);
        prj.symbols.push(u);
    }
    let mut out = Vec::new();
    for f in fams {
        out.push(f.key.clone());
        match prj.property_db.families.iter_mut().find(|x| x.key == f.key) {
            Some(x) => *x = f,
            None => prj.property_db.families.push(f),
        }
    }
    out
}

/// Where a family comes from, as the family editor and the Insert center show it: built
/// in, kept in the user's library, held by the open project (a family of the library
/// a project uses is copied into it), or several of these.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Origin {
    pub builtin: bool,
    pub library: bool,
    pub project: bool,
    /// The project's version differs from the library's.
    pub differs: bool,
}

/// Where family `key` comes from: the built-in families, the library `lib`, the project
/// `prj`.
pub fn origin(lib: &Project, prj: &Project, key: &str) -> Origin {
    let mine = lib.property_db.families.iter().find(|f| f.key == key);
    let theirs = prj.property_db.families.iter().find(|f| f.key == key);
    Origin { builtin: builtin_family(key).is_some(), library: mine.is_some(), project: theirs.is_some(), differs: matches!((mine, theirs), (Some(a), Some(b)) if a != b) }
}

impl Origin {
    /// A word for the lists: built-in, changed, library, project.
    pub fn short(&self) -> String {
        let t = match (self.builtin, self.library, self.project) {
            (true, false, false) => tr_const!("built-in"),
            (true, _, _) => tr_const!("built-in, changed"),
            (false, true, true) => tr_const!("library + project"),
            (false, true, false) => tr_const!("library"),
            (false, false, true) => tr_const!("project only"),
            (false, false, false) => return String::new(),
        };
        tr(t).to_string()
    }

    /// The sentence that says where the family comes from and where it is changed.
    pub fn describe(&self) -> String {
        let t = match (self.builtin, self.library, self.project, self.differs) {
            (true, false, false, _) => tr_const!("Built-in device family, unchanged"),
            (true, true, false, _) => tr_const!("Built-in device family, changed in your library"),
            (true, false, true, _) => tr_const!("Built-in device family, changed in the open project only"),
            (true, true, true, false) => tr_const!("Built-in device family, changed in your library and used so by the open project"),
            (true, true, true, true) => tr_const!("Built-in device family, changed in your library; the open project has another version"),
            (false, true, true, false) => tr_const!("Device family of your library, used by the open project"),
            (false, true, true, true) => tr_const!("Device family of your library; the open project has another version"),
            (false, true, false, _) => tr_const!("Device family of your library, not in the open project"),
            (false, false, true, _) => tr_const!("Device family of the open project only, not in your library"),
            (false, false, false, _) => return String::new(),
        };
        tr(t).to_string()
    }
}

/// Whether project `prj` uses family `key`: has its own version of it or an item of a
/// room belongs to it.
pub fn uses(prj: &Project, key: &str) -> bool {
    prj.property_db.families.iter().any(|f| f.key == key)
        || prj.layout.enclosures.iter().any(|e| e.items.iter().any(|it| super::of_item(prj, it).family == key))
}

/// The families of `now` that differ from what `before` holds (or the built-in family of
/// their key, when `before` has none): changed families and their drawings.
pub fn changed(before: &Project, now: &Project) -> Vec<String> {
    let mut out = Vec::new();
    for f in &now.property_db.families {
        let old = before.property_db.families.iter().find(|x| x.key == f.key);
        let differs = match old {
            Some(o) => o != f || drawings_of(f).iter().any(|k| before.symbols.iter().find(|u| u.key == *k) != now.symbols.iter().find(|u| u.key == *k)),
            None => builtin_family(&f.key).is_some(),
        };
        if differs {
            out.push(f.key.clone());
        }
    }
    out
}

/// Keeps the changes of family `key` in `now` as a copy under a new key, named by `name`
/// from the name of the family (its drawings copied too), and gives family `key` back
/// what `before` had (or takes it out, when it was built in). Gives the key of the copy.
pub fn keep_as_copy(before: &Project, now: &mut Project, key: &str, name: impl Fn(&str) -> String) -> Option<String> {
    let f = now.property_db.families.iter().find(|x| x.key == key)?.clone();
    let mut copy = derive(now, &f);
    copy.name = name(&copy.name);
    for which in Drawing::ALL {
        let old = match which {
            Drawing::Schematic => &f.schematic,
            Drawing::Plan => &f.plan,
        };
        if let Some(u) = now.symbols.iter().find(|u| !old.is_empty() && &u.key == old).cloned() {
            let new = drawings::symbol_key(&copy.key, which);
            now.symbols.push(UserSymbol { key: new.clone(), ..u });
            match which {
                Drawing::Schematic => copy.schematic = new,
                Drawing::Plan => copy.plan = new,
            }
        }
    }
    // The original as it was.
    let old = before.property_db.families.iter().find(|x| x.key == key).cloned();
    for sym in drawings_of(&f) {
        now.symbols.retain(|u| u.key != sym);
        if let Some(u) = before.symbols.iter().find(|u| u.key == sym) {
            now.symbols.push(u.clone());
        }
    }
    match old {
        Some(o) => {
            if let Some(x) = now.property_db.families.iter_mut().find(|x| x.key == key) {
                *x = o;
            }
        }
        None => now.property_db.families.retain(|x| x.key != key),
    }
    let k = copy.key.clone();
    now.property_db.families.push(copy);
    Some(k)
}

#[cfg(test)]
mod tests;
