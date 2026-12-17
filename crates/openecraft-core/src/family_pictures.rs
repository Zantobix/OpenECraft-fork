//! Pictures of every case of the device families, for comparing two states of the code side
//! by side (the comparison images of the unification of the family editor, part 10 of its
//! concept): for each family and each combination of its values the installation plan symbol,
//! the schematic symbol (with the connection points) and the 3D model seen from the front
//! above, each as SVG. [`pictures`] makes them, [`sheet`] puts two sets beside each other and
//! marks the cases that differ. `cargo run -p openecraft-core --example family_pictures` writes
//! them into a folder.

use crate::families;
use crate::geom::{p, P};
use crate::model::families::FamilyChoice;
use crate::model::{Project, SymbolInst};
use crate::symbols::{self, layers};
use std::fmt::Write;

/// The pictures of one case of a family.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    pub family: String,
    /// The variant and the options chosen (`2 +usb`), as the baseline names the case.
    pub case: String,
    pub plan: String,
    pub schematic: String,
    pub model: String,
}

impl Picture {
    /// The name of its files: family and case with every character outside letters, digits,
    /// `.`, `-` and `_` as `_`.
    pub fn file_stem(&self) -> String {
        format!("{}__{}", self.family, self.case).chars().map(|c| if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' }).collect()
    }
}

/// The case of choice `c` in words: its variant (`-` for none) and its options.
pub fn case_of(prj: &Project, c: &FamilyChoice) -> String {
    let options: Vec<String> = families::options(prj, &c.family).into_iter().map(|(_, o)| o.key.clone()).filter(|k| c.has(k)).collect();
    let variant = if c.variant().is_empty() { "-" } else { c.variant() };
    if options.is_empty() {
        variant.to_string()
    } else {
        format!("{variant} +{}", options.join("+"))
    }
}

/// The pictures of every case of families `keys` (the cases of the baseline).
pub fn pictures(prj: &Project, keys: &[String]) -> Vec<Picture> {
    let mut out = Vec::new();
    for k in keys {
        for c in families::cases(prj, k) {
            let (plan, schematic) = match families::resolve_choice(prj, &c) {
                Ok(r) => (drawing(prj, &r.plan_symbol, &c), drawing(prj, &r.schematic_symbol, &c)),
                Err(_) => (String::new(), String::new()),
            };
            out.push(Picture { family: k.clone(), case: case_of(prj, &c), plan, schematic, model: model(prj, &c) });
        }
    }
    out
}

/// Drawing `key` as `c` shows it, with its connection points as small circles; empty when
/// there is none.
pub fn drawing(prj: &Project, key: &str, c: &FamilyChoice) -> String {
    if key.is_empty() {
        return String::new();
    }
    let Some(def) = prj.symbol(layers::parse_variant_key(key).map_or(key, |(b, _, _)| b)) else { return String::new() };
    let mut prims = def.visible_prims(c.variant(), &c.options()).into_owned();
    layers::fill_texts(&mut prims, &families::shown_values(prj, c));
    layers::fill_count(&mut prims, c.variant());
    let mut pins: Vec<P> = def.pins.iter().map(|p| p.pos).collect();
    pins.extend(layers::pins(&def.layers, c.variant(), &c.options()).iter().map(|p| p.pos));
    let b = symbols::bounds_of(&prims, pins.iter().copied());
    let (lo, hi) = if b.min.x <= b.max.x { (b.min, b.max) } else { (p(0.0, 0.0), p(1.0, 1.0)) };
    let margin = 3.0;
    let at = p(margin - lo.x, margin - lo.y);
    crate::svg::drawing_svg(hi.x - lo.x + 2.0 * margin, hi.y - lo.y + 2.0 * margin, |d| {
        crate::render::draw_prims(d, &prims, &SymbolInst { pos: at, ..Default::default() }, crate::draw::Ink::Line);
        for q in &pins {
            crate::draw::Draw::circle(d, p(q.x + at.x, q.y + at.y), 0.6, 0.2, crate::draw::Ink::Wire, false);
        }
    })
}

/// The 3D model of `c` seen from the front above (x to the right, z up, y away), its
/// triangles shaded by how much they face the viewer; empty when the family has none.
pub fn model(prj: &Project, c: &FamilyChoice) -> String {
    let Some((_, mesh)) = families::model(prj, c, [80.0, 80.0, 40.0]) else { return String::new() };
    if mesh.vertices.is_empty() {
        return String::new();
    }
    // Turned 30° round z and tipped 25° towards the viewer.
    let (s1, c1) = 30f32.to_radians().sin_cos();
    let (s2, c2) = 25f32.to_radians().sin_cos();
    let view = |v: [f32; 3]| {
        let x = v[0] * c1 + v[1] * s1;
        let y = -v[0] * s1 + v[1] * c1;
        [x, v[2] * c2 - y * s2, y * c2 + v[2] * s2]
    };
    let pts: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| view(*v)).collect();
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in &pts {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let margin = 3.0;
    let (w, h) = (hi[0] - lo[0] + 2.0 * margin, hi[1] - lo[1] + 2.0 * margin);
    // Far triangles first.
    let mut order: Vec<usize> = (0..mesh.triangles.len()).collect();
    let depth = |i: usize| mesh.triangles[i].iter().map(|k| pts[*k as usize][2]).sum::<f32>();
    order.sort_by(|a, b| depth(*b).total_cmp(&depth(*a)));
    let mut out = String::new();
    let _ = writeln!(out, "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.0}mm\" height=\"{h:.0}mm\" viewBox=\"0 0 {w:.2} {h:.2}\">");
    let _ = writeln!(out, "<rect x=\"0\" y=\"0\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"#fff\"/>");
    for i in order {
        let [a, b, cc] = mesh.triangles[i].map(|k| pts[k as usize]);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [cc[0] - a[0], cc[1] - a[1], cc[2] - a[2]];
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len < 1e-6 {
            continue;
        }
        let light = 0.45 + 0.55 * (n[2] / len).abs();
        let col = mesh.colors.get(i).copied().unwrap_or([200, 200, 200]).map(|x| (x as f32 * light).round().min(255.0) as u8);
        let pt = |q: [f32; 3]| format!("{:.2},{:.2}", q[0] - lo[0] + margin, hi[1] - q[1] + margin);
        let _ = writeln!(out, "<polygon points=\"{} {} {}\" fill=\"#{:02x}{:02x}{:02x}\"/>", pt(a), pt(b), pt(cc), col[0], col[1], col[2]);
    }
    out.push_str("</svg>\n");
    out
}

/// One row of a sheet: the pictures of a case before and after (`None`: the case is not there).
pub fn differs(before: Option<&Picture>, after: Option<&Picture>) -> bool {
    match (before, after) {
        (Some(b), Some(a)) => (&b.plan, &b.schematic, &b.model) != (&a.plan, &a.schematic, &a.model),
        _ => true,
    }
}

/// An HTML page with the pictures of `before` and `after` beside each other, case by case
/// (both in the order of `after`, then the cases only `before` has), files named by
/// [`Picture::file_stem`] in the folders `before_dir` and `after_dir` (relative to the page);
/// the cases that differ come first and are marked. `only_changed`: the others are left out.
pub fn sheet(before: &[Picture], after: &[Picture], (before_dir, after_dir): (&str, &str), only_changed: bool) -> String {
    let key = |p: &Picture| (p.family.clone(), p.case.clone());
    let mut rows: Vec<(Option<&Picture>, Option<&Picture>)> = after.iter().map(|a| (before.iter().find(|b| key(b) == key(a)), Some(a))).collect();
    rows.extend(before.iter().filter(|b| !after.iter().any(|a| key(a) == key(b))).map(|b| (Some(b), None)));
    rows.sort_by_key(|(b, a)| !differs(*b, *a));
    let changed = rows.iter().filter(|(b, a)| differs(*b, *a)).count();
    let mut out = String::new();
    let _ = writeln!(out, "<!doctype html><html><head><meta charset=\"utf-8\"><title>Family pictures</title><style>body{{font-family:sans-serif}}td{{vertical-align:top;padding:4px;border-bottom:1px solid #ccc}}img{{max-width:160px;max-height:160px}}.d{{background:#fde8e8}}</style></head><body>");
    let _ = writeln!(out, "<p>{} cases, {} differ</p><table><tr><th>Family</th><th>Case</th><th>View</th><th>Before</th><th>After</th></tr>", rows.len(), changed);
    for (b, a) in rows {
        let d = differs(b, a);
        if only_changed && !d {
            continue;
        }
        let p = a.or(b).expect("a row has a side");
        for (view, of) in [("plan", (|x: &Picture| x.plan.clone()) as fn(&Picture) -> String), ("schematic", |x: &Picture| x.schematic.clone()), ("model", |x: &Picture| x.model.clone())] {
            let cell = |x: Option<&Picture>, dir: &str| match x {
                Some(x) if !of(x).is_empty() => format!("<img src=\"{dir}/{}_{view}.svg\">", x.file_stem()),
                Some(_) => "–".to_string(),
                None => "(no case)".to_string(),
            };
            let row_differs = b.map(of) != a.map(of);
            let _ = writeln!(out, "<tr class=\"{}\"><td>{}</td><td>{}</td><td>{view}</td><td>{}</td><td>{}</td></tr>", if row_differs { "d" } else { "" }, p.family, p.case, cell(b, before_dir), cell(a, after_dir));
        }
    }
    out.push_str("</table></body></html>\n");
    out
}

#[cfg(test)]
mod tests;
