//! The yardstick of the device families (test only, ratchet S9 of the unification
//! concept): for many combinations of the values of a family, what its devices come to
//! (part, plan and schematic drawing, connection points, zero point, 3D model) as one
//! line each. The lines of the built-in families and of a library holding every older
//! form of the files are kept beside the tests; a change of the families has to give the
//! same lines, or the difference is wanted and the kept lines are written anew
//! (`OEC_BASELINE_WRITE=1`).

use crate::model::families::FamilyChoice;
use crate::model::Project;
use crate::symbols::{layers, Prim};

/// The combinations of family `key` compared: every variant (or number) with every
/// subset of the options the family allows (at most 2^10 subsets per variant).
pub fn cases(prj: &Project, key: &str) -> Vec<FamilyChoice> {
    let variants: Vec<String> = match super::count_range(prj, key) {
        Some((min, max, _)) => (min.max(1)..=max.max(min.max(1))).map(|n| n.to_string()).collect(),
        None => super::variants(prj, key).into_iter().map(|(_, v)| v.key.clone()).collect(),
    };
    let options: Vec<String> = super::options(prj, key).into_iter().map(|(_, o)| o.key.clone()).take(10).collect();
    let mut out = Vec::new();
    for v in if variants.is_empty() { vec![String::new()] } else { variants } {
        for mask in 0u32..(1 << options.len()) {
            let chosen: Vec<String> = options.iter().enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|(_, o)| o.clone()).collect();
            if super::resolve(prj, key, &v, &chosen).is_ok() {
                out.push(super::choice(prj, key, &v, &chosen));
            }
        }
    }
    out
}

/// A number rounded to a hundredth, without a sign on zero.
fn r(v: f32) -> String {
    let x = (v * 100.0).round() / 100.0;
    format!("{}", if x == 0.0 { 0.0 } else { x })
}

/// FNV-1a of `text`, as 16 hex digits.
fn hash(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// `value` with every number rounded to a hundredth (so that a change of the arithmetic
/// below that does not count).
fn rounded(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(n) => n.as_f64().map_or(serde_json::Value::Number(n), |f| serde_json::json!(r(f as f32))),
        serde_json::Value::Array(a) => serde_json::Value::Array(a.into_iter().map(rounded).collect()),
        serde_json::Value::Object(o) => serde_json::Value::Object(o.into_iter().map(|(k, v)| (k, rounded(v))).collect()),
        other => other,
    }
}

/// The drawing `key` of a device with `choice` as drawn: its elements with the texts filled
/// in and its connection points, as count and fingerprint (`-`: none).
fn drawing(prj: &Project, key: &str, c: &FamilyChoice) -> String {
    if key.is_empty() {
        return "-".into();
    }
    let Some(def) = prj.symbol(layers::parse_variant_key(key).map_or(key, |(b, _, _)| b)) else { return format!("missing {key}") };
    let mut prims: Vec<Prim> = def.visible_prims(c.variant(), &c.options()).into_owned();
    layers::fill_texts(&mut prims, &super::shown_values(prj, c));
    layers::fill_count(&mut prims, c.variant());
    let mut pins: Vec<String> = def.pins.iter().map(|p| format!("{}@{},{}", p.label, r(p.pos.x), r(p.pos.y))).collect();
    pins.extend(layers::pins(&def.layers, c.variant(), &c.options()).iter().map(|p| format!("{}@{},{}", p.label, r(p.pos.x), r(p.pos.y))));
    let text = rounded(serde_json::to_value(&prims).unwrap_or_default()).to_string();
    format!("{} {} [{}]", prims.len(), &hash(&text)[..12], pins.join(" "))
}

/// The 3D model as what does not depend on how it is cut into triangles: its box, its
/// volume and the area of each colour (`-`: none).
fn model(prj: &Project, c: &FamilyChoice) -> String {
    let Some((_, mesh)) = super::model(prj, c, [80.0, 80.0, 40.0]) else { return "-".into() };
    if mesh.vertices.is_empty() {
        return "empty".into();
    }
    let (lo, hi) = mesh.bounds();
    let mut volume = 0.0f64;
    let mut area: std::collections::BTreeMap<[u8; 3], f64> = Default::default();
    for (i, t) in mesh.triangles.iter().enumerate() {
        let [a, b, cc] = t.map(|k| mesh.vertices[k as usize].map(|v| v as f64));
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [cc[0] - a[0], cc[1] - a[1], cc[2] - a[2]];
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        *area.entry(mesh.colors.get(i).copied().unwrap_or_default()).or_default() += 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        volume += (a[0] * (b[1] * cc[2] - b[2] * cc[1]) - a[1] * (b[0] * cc[2] - b[2] * cc[0]) + a[2] * (b[0] * cc[1] - b[1] * cc[0])) / 6.0;
    }
    let areas: Vec<String> = area.iter().filter(|(_, a)| **a > 0.05).map(|(c, a)| format!("{:02x}{:02x}{:02x}:{:.0}", c[0], c[1], c[2], a)).collect();
    format!("box {} {} {} .. {} {} {} vol {:.0} area {}", r(lo[0]), r(lo[1]), r(lo[2]), r(hi[0]), r(hi[1]), r(hi[2]), volume, areas.join(","))
}

/// One line for `choice`: what a device with it comes to.
pub fn line(prj: &Project, c: &FamilyChoice) -> String {
    // The options in the order of the family, as the lines were first written.
    let options: Vec<String> = super::options(prj, &c.family).into_iter().map(|(_, o)| o.key.clone()).filter(|k| c.has(k)).collect();
    let head = format!("{} {}{}", c.family, if c.variant().is_empty() { "-" } else { c.variant() }, if options.is_empty() { String::new() } else { format!(" +{}", options.join("+")) });
    let Ok(res) = super::resolve_choice(prj, c) else { return format!("{head}: refused") };
    let points: Vec<String> = super::connection_points(prj, c).into_iter().map(|(n, q)| format!("{n}@{},{},{}", r(q[0]), r(q[1]), r(q[2]))).collect();
    let zero = super::zero_for(prj, c);
    format!(
        "{head}\n  part {} {:?} marks {:?} number {}\n  plan {}\n  schematic {}\n  zero {},{},{} points [{}]\n  model {}",
        res.part,
        res.accessories,
        res.marks,
        res.number.unwrap_or_default(),
        drawing(prj, &res.plan_symbol, c),
        drawing(prj, &res.schematic_symbol, c),
        r(zero[0]),
        r(zero[1]),
        r(zero[2]),
        points.join(" "),
        model(prj, c)
    )
}

/// The lines of every case of the families `keys` of `prj`.
pub fn report(prj: &Project, keys: &[String]) -> String {
    let mut out = String::new();
    for k in keys {
        for c in cases(prj, k) {
            out.push_str(&line(prj, &c));
            out.push('\n');
        }
    }
    out
}

/// Compares `now` with the kept lines in file `name` beside this module; writes them
/// anew with `OEC_BASELINE_WRITE=1`. The first differing case is named.
pub fn compare(name: &str, kept: &str, now: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/families/baseline").join(name);
    if std::env::var("OEC_BASELINE_WRITE").is_ok_and(|v| v == "1") {
        std::fs::write(&path, now).unwrap();
        return;
    }
    if kept == now {
        return;
    }
    let (a, b): (Vec<&str>, Vec<&str>) = (kept.lines().collect(), now.lines().collect());
    let at = (0..a.len().max(b.len())).find(|&i| a.get(i) != b.get(i)).unwrap_or(0);
    let case = (0..=at.min(b.len().saturating_sub(1))).rev().find(|&i| b.get(i).is_some_and(|l| !l.starts_with(' '))).map_or("", |i| b[i]);
    panic!("{name}: the families come to something else than before (case {case}):\n  kept: {}\n  now:  {}", a.get(at).unwrap_or(&"(none)"), b.get(at).unwrap_or(&"(none)"));
}

#[cfg(test)]
mod tests;
