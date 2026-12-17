//! Writes the pictures of every case of the device families (plan symbol, schematic symbol,
//! 3D model, `openecraft_core::family_pictures`) into a folder, and with a folder written
//! before a page comparing both:
//!
//!     cargo run -p openecraft-core --example family_pictures -- <folder> [--library <library.json>] [--before <folder>] [--changed]
//!
//! Without `--library` the built-in families are drawn, with it those of a family library.
//! The folder gets one SVG per case and view and `cases.json` (the list read back as
//! `--before` of a later run); with `--before`, `compare.html` beside both folders shows the
//! cases side by side, those that differ first (`--changed`: only those).

use openecraft_core::family_pictures::{self, Picture};
use openecraft_core::model::Project;
use std::path::{Path, PathBuf};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let out = PathBuf::from(args.first().filter(|a| !a.starts_with("--")).ok_or("usage: family_pictures <folder> [--library <file>] [--before <folder>] [--changed]")?);
    let prj = match value("--library") {
        Some(file) => {
            let text = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
            openecraft_core::families::library::FamilyLibrary::from_json(&text)?.to_project()
        }
        None => Project::default(),
    };
    let keys: Vec<String> = if prj.property_db.families.is_empty() { openecraft_core::families::builtin().iter().map(|f| f.key.clone()).collect() } else { prj.property_db.families.iter().map(|f| f.key.clone()).collect() };
    let list = family_pictures::pictures(&prj, &keys);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut cases = Vec::new();
    for p in &list {
        for (view, svg) in [("plan", &p.plan), ("schematic", &p.schematic), ("model", &p.model)] {
            if !svg.is_empty() {
                std::fs::write(out.join(format!("{}_{view}.svg", p.file_stem())), svg).map_err(|e| e.to_string())?;
            }
        }
        cases.push(serde_json::json!({ "family": p.family, "case": p.case, "plan": p.plan, "schematic": p.schematic, "model": p.model }));
    }
    std::fs::write(out.join("cases.json"), serde_json::to_string(&cases).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    println!("{} cases of {} families in {}", list.len(), keys.len(), out.display());
    if let Some(before) = value("--before") {
        let text = std::fs::read_to_string(Path::new(&before).join("cases.json")).map_err(|e| format!("{before}: {e}"))?;
        let read: Vec<serde_json::Value> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let field = |v: &serde_json::Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
        let old: Vec<Picture> = read.iter().map(|v| Picture { family: field(v, "family"), case: field(v, "case"), plan: field(v, "plan"), schematic: field(v, "schematic"), model: field(v, "model") }).collect();
        let parent = out.parent().unwrap_or(Path::new("."));
        let rel = |p: &Path| p.strip_prefix(parent).unwrap_or(p).display().to_string();
        let page = family_pictures::sheet(&old, &list, (&rel(Path::new(&before)), &rel(&out)), args.iter().any(|a| a == "--changed"));
        let file = parent.join("compare.html");
        std::fs::write(&file, page).map_err(|e| e.to_string())?;
        let changed = list.iter().filter(|p| family_pictures::differs(old.iter().find(|o| o.family == p.family && o.case == p.case), Some(p))).count();
        println!("{changed} cases differ: {}", file.display());
    }
    Ok(())
}
