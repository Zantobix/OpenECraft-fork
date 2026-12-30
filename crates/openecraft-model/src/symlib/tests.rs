use super::*;
use crate::model::SymbolInst;

/// A project with the user symbol `key` and one placed symbol of it on its first page.
fn placed(key: &str, id: u64, sym: &str) -> Project {
    let mut prj = Project::default();
    prj.symbols.push(UserSymbol { key: key.into(), name: "Test symbol".into(), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id, sym: sym.into(), ..Default::default() });
    prj
}

/// The ids a selection holds.
fn sel(ids: &[u64]) -> BTreeSet<u64> {
    ids.iter().copied().collect()
}

#[test]
fn selected_gives_the_key_of_the_selected_user_symbol() {
    let prj = placed("user:test", 7, "user:test");
    assert_eq!(selected(&prj, 0, &sel(&[7])).as_deref(), Some("user:test"));
    // Nothing selected, another id and another page.
    assert_eq!(selected(&prj, 0, &sel(&[])), None);
    assert_eq!(selected(&prj, 0, &sel(&[8])), None);
    assert_eq!(selected(&prj, 1, &sel(&[7])), None);
}

#[test]
fn selected_gives_the_key_without_the_scale_of_a_placed_symbol() {
    let prj = placed("user:test", 7, "user:test@0.5");
    assert_eq!(selected(&prj, 0, &sel(&[7])).as_deref(), Some("user:test"));
}

#[test]
fn selected_passes_over_builtin_and_missing_symbols() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 7, sym: "coil".into(), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 8, sym: "user:gone".into(), ..Default::default() });
    assert_eq!(selected(&prj, 0, &sel(&[7])), None);
    assert_eq!(selected(&prj, 0, &sel(&[8])), None);
}

#[test]
fn selected_takes_the_first_symbol_of_the_page() {
    let mut prj = placed("user:test", 7, "user:test");
    prj.pages[0].symbols.push(SymbolInst { id: 8, sym: "coil".into(), ..Default::default() });
    // The page decides, not the order the selection was made in.
    assert_eq!(selected(&prj, 0, &sel(&[8, 7])).as_deref(), Some("user:test"));
    assert_eq!(selected(&prj, 0, &sel(&[7, 8])).as_deref(), Some("user:test"));
}

#[test]
fn a_click_on_filled_shapes_meets_the_one_seen_on_top() {
    // Review R56.2: the same rule as in 3D, a click meets what is seen. Inside two filled shapes
    // lying over each other the top one (drawn last) is seen; it took the bottom one.
    let square = |x: f32| Prim::Poly { pts: vec![p(x, 0.0), p(x + 10.0, 0.0), p(x + 10.0, 10.0), p(x, 10.0)], closed: true, fill: true, color: None, dashed: Default::default(), paint: Default::default(), width: 0.0 };
    let u = UserSymbol { prims: vec![square(0.0), square(5.0)], ..Default::default() };
    assert_eq!(hit(&u, p(7.0, 5.0), 1.0), Some(Hit::Prim(1)), "inside both: the top one");
    assert_eq!(hit(&u, p(2.0, 5.0), 1.0), Some(Hit::Prim(0)), "inside the bottom one only");
    assert_eq!(hit(&u, p(5.2, 12.0), 1.0), None);
}

#[test]
fn a_symbol_whose_points_are_on_its_variants_has_connection_points() {
    // Review R57.5 (test version 3): the device connection box has its points on the layers of
    // its variants (230 V, 400 V 3N) and was reported without connection points.
    use crate::symbols::layers::{LayerPin, SymbolLayer};
    let none = |u: &UserSymbol| problems(u).iter().any(|m| m.contains("no connection points"));
    let mut u = UserSymbol { key: "user:box".into(), name: "Box".into(), func: crate::symbols::Func::Main { mirror: false }, letter: "X".into(), ..Default::default() };
    assert!(none(&u));
    u.layers.push(SymbolLayer { key: "1".into(), pins: vec![LayerPin { pos: crate::geom::p(0.0, -4.0), label: "L".into(), internal: false, step: None }], ..Default::default() });
    assert!(!none(&u), "{:?}", problems(&u));
}

#[test]
fn the_strokes_of_a_socket_in_the_schematic_end_above_its_arc() {
    // Review R57.8 (picture 2: "der Boden darf nicht die vertikalen Striche berühren"): every
    // stroke of a built-in socket outlet ends with a gap above the arc, never on it.
    let sockets: Vec<&UserSymbol> = builtin_drawings().iter().filter(|u| u.key.contains("socket") && u.key.ends_with(":schematic")).collect();
    assert!(sockets.len() >= 2, "{:?}", builtin_drawings().iter().map(|u| &u.key).collect::<Vec<_>>());
    for u in sockets {
        let arc: Vec<crate::geom::P> = u.prims.iter().filter_map(|q| if let Prim::Curve { pts, handles, closed, .. } = q { Some(crate::symbols::curve_points(pts, handles, *closed, 64)) } else { None }).flatten().collect();
        assert!(!arc.is_empty(), "{}", u.key);
        for q in &u.prims {
            let Prim::Line { a, b, .. } = q else { continue };
            let gap = arc.iter().map(|c| ((c.x - b.x).powi(2) + (c.y - b.y).powi(2)).sqrt()).fold(f32::INFINITY, f32::min);
            assert!(gap > 1.0, "{}: the stroke from {a:?} ends {gap} mm from the arc", u.key);
        }
    }
}

#[test]
fn the_marks_usb_and_spd_stand_above_a_socket_in_the_plan() {
    // B25.4 (decision 25.12.2026, found with the mouse in P22c): the frames of USB and SPD
    // stand over the symbol – between the wall (its connection point) and the cups, beside
    // the feed – clear of the cups and of the mark of the number of pieces.
    let family = builtin_drawings().iter().find(|u| u.key == "user:builtin:socket.schuko:plan").expect("the plan of the socket outlet");
    let old = crate::symbols::builtin("inst_socket2").expect("the double socket outlet");
    // The points of the lines, curves and frames (no margin as `bounds_of` adds).
    let points = |q: &Prim| -> Vec<P> {
        match q {
            Prim::Line { a, b, .. } => vec![*a, *b],
            Prim::Curve { pts, handles, closed, .. } => symbols::curve_points(pts, handles, *closed, 16),
            Prim::Poly { pts, .. } => pts.clone(),
            _ => Vec::new(),
        }
    };
    let bounds = |prims: &[Prim]| prims.iter().flat_map(points).fold(R::nothing(), |mut r, q| {
        r.extend(q);
        r
    });
    for (name, prims, layers, pin) in [(family.key.as_str(), &family.prims, &family.layers, family.pins[0].pos), (old.key, &old.prims, &old.layers, old.pins[0].pos)] {
        let feed = |q: &&Prim| points(q).iter().all(|x| (x.x - pin.x).abs() < 1e-3);
        let cups: Vec<Prim> = prims.iter().filter(|q| !feed(q)).cloned().collect();
        let cups = bounds(&cups);
        let frame = |key: &str| layers.iter().find(|l| l.key == key).map(|l| bounds(&l.prims)).unwrap_or_else(|| panic!("{name}: no layer {key}"));
        let count = layers.iter().find(|l| l.key == "count>1 mark").map(|l| bounds(&l.prims));
        for key in ["usb", "spd"] {
            let f = frame(key);
            assert!(f.max.y < cups.min.y && f.min.y > pin.y, "{name}: {key} {f:?} is not between the wall at {pin:?} and the cups {cups:?}");
            assert!(f.min.x > pin.x || f.max.x < pin.x, "{name}: {key} lies on the feed");
            if let Some(c) = count {
                assert!(f.min.y > c.max.y || f.max.x < c.min.x || f.min.x > c.max.x, "{name}: {key} {f:?} on the mark of the count {c:?}");
            }
        }
    }
}

#[test]
fn what_every_variant_of_a_built_in_family_draws_is_in_the_base_form() {
    // B25.2 (P25): the circuit breaker kept every element of its first pole in the variant
    // 1-pole, on which every other variant builds; what every variant draws belongs to the base
    // form, a variant holds only what it adds.
    use crate::symbols::layers::LayerRole;
    for u in builtin_drawings() {
        let variants: Vec<_> = u.layers.iter().filter(|l| l.role == LayerRole::Variant).collect();
        let chain = |key: &str| {
            let mut out = vec![key.to_string()];
            while let Some(base) = variants.iter().find(|l| Some(&l.key) == out.last()).map(|l| l.base.clone()).filter(|b| !b.is_empty() && !out.contains(b)) {
                out.push(base);
            }
            out
        };
        for l in &variants {
            let everywhere = variants.len() > 1 && variants.iter().all(|v| chain(&v.key).contains(&l.key));
            assert!(!everywhere || l.prims.is_empty(), "{}: every variant builds on {}; its {} elements belong to the base form", u.key, l.key, l.prims.len());
        }
    }
}

#[test]
fn origin_symbol_follows_copies_while_the_function_stays() {
    let mut prj = Project::default();
    let copy = |prj: &mut Project, of: &str| {
        let u = from_def(&prj.symbol(of).unwrap(), &prj.symbols);
        prj.symbols.push(u.clone());
        u.key
    };
    let first = copy(&mut prj, "term_pe");
    let second = copy(&mut prj, &first);
    let swiss = copy(&mut prj, "ch_term_pe");
    for key in ["term_pe", "ch_term_pe", &first, &second, &swiss] {
        assert_eq!(prj.origin_symbol(key), "term_pe", "{key}");
    }
    assert_eq!(prj.origin_symbol("no_such_symbol"), "no_such_symbol");
    // A copy made into something else is no longer the symbol it came from.
    let func = prj.symbol("lamp").unwrap().func;
    assert_ne!(func, prj.symbol("term_pe").unwrap().func);
    prj.symbols.iter_mut().find(|u| u.key == second).unwrap().func = func;
    assert_eq!(prj.origin_symbol(&second), second);
    // Copies that name each other end.
    prj.symbols.iter_mut().find(|u| u.key == first).unwrap().based_on = first.clone();
    assert_eq!(prj.origin_symbol(&first), first);
}
