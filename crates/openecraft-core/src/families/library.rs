//! The library of device families of the user: the families made or changed in the
//! family editor with their drawings, kept beside the program (in the user's data
//! folder) and independent of a project. A project takes along the families of the
//! library it uses (`adopt`), so that it opens elsewhere as it was drawn.
//!
//! In the editor the library is held as a [`Project`] with only families and symbols,
//! so that everything made for the families of a project works on it unchanged.

use super::drawings::{self, Drawing};
use super::{builtin_family, derive, lineage};
use crate::model::families::DeviceFamily;
use crate::model::symlib::UserSymbol;
use crate::model::Project;
use serde::{Deserialize, Serialize};

/// The file of the library (`library.json`).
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
}

/// The symbols that are drawings of family `f`.
fn drawings_of(f: &DeviceFamily) -> Vec<&str> {
    [f.schematic.as_str(), f.plan.as_str()].into_iter().filter(|k| !k.is_empty()).collect()
}

/// Puts family `key` of the library `lib` into the project `prj`, with the base families
/// it builds on (those not built in) and their drawings; a version the project has is
/// replaced. Gives the keys of the families put in.
pub fn adopt(prj: &mut Project, lib: &Project, key: &str) -> Vec<String> {
    let chain: Vec<DeviceFamily> = lineage(lib, key).into_iter().filter(|f| !f.builtin).cloned().collect();
    let mut out = Vec::new();
    for f in chain {
        for sym in drawings_of(&f) {
            if let Some(u) = lib.symbols.iter().find(|u| u.key == sym) {
                prj.symbols.retain(|x| x.key != sym);
                prj.symbols.push(u.clone());
            }
        }
        out.push(f.key.clone());
        match prj.property_db.families.iter_mut().find(|x| x.key == f.key) {
            Some(x) => *x = f,
            None => prj.property_db.families.push(f),
        }
    }
    out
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
