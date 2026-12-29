use super::*;
use crate::geom::p;
use crate::model::families::DeviceFamily;

fn line(x: f32) -> Prim {
    Prim::Line { a: p(x, 0.0), b: p(x, 10.0), dashed: Default::default(), color: None, width: 0.0 }
}

/// A base family with a plan drawing of three lines and a family built on it with the drawing
/// taken over (made its own as the editor does on the first change).
fn two_families() -> (Project, String, String) {
    let mut prj = Project::default();
    for (key, parent) in [("user.base", ""), ("user.child", "user.base")] {
        super::super::super::define(&mut prj, DeviceFamily { key: key.into(), name: key.into(), parent: parent.into(), ..Default::default() }).unwrap();
    }
    let base = super::super::ensure(&mut prj, "user.base", Drawing::Plan, &|_, _| None).unwrap();
    let u = prj.symbols.iter_mut().find(|u| u.key == base).unwrap();
    u.prims = vec![line(0.0), line(5.0), line(10.0)];
    u.name_elements();
    let child = super::super::ensure(&mut prj, "user.child", Drawing::Plan, &|_, _| None).unwrap();
    (prj, base, child)
}

fn sym<'a>(prj: &'a mut Project, key: &str) -> &'a mut UserSymbol {
    prj.symbols.iter_mut().find(|u| u.key == key).unwrap()
}

#[test]
fn a_drawing_taken_over_follows_its_base_element_by_element() {
    // Review R59.2: changing one element taken over makes only that one the family's own; the
    // others keep following the base (no copy of the whole drawing).
    let (mut prj, base, child) = two_families();
    assert_eq!(sym(&mut prj, &child).inherited, Some(Inherited::default()));
    editing(&mut prj, "user.child", |prj| sym(prj, &child).prims[1] = line(6.0));
    let rec = sym(&mut prj, &child).inherited.clone().unwrap();
    assert_eq!(rec.changed, vec![[String::new(), "e2".to_string()]]);
    assert!(rec.added.is_empty() && rec.hidden.is_empty() && !rec.whole);
    // The base changes its first and its second line: the first carries over, the second stays
    // as the family changed it.
    editing(&mut prj, "user.base", |prj| {
        let u = sym(prj, &base);
        u.prims[0] = line(1.0);
        u.prims[1] = line(7.0);
    });
    assert_eq!(sym(&mut prj, &child).prims, vec![line(1.0), line(6.0), line(10.0)]);
}

#[test]
fn deleting_an_element_taken_over_hides_it_in_this_family_only() {
    // Review R59.2 (as R58.16 for the bodies): deleted in the family built on another, the
    // element of the base is hidden there; the base keeps it, and it is shown again.
    let (mut prj, base, child) = two_families();
    editing(&mut prj, "user.child", |prj| {
        let u = sym(prj, &child);
        u.prims.remove(0);
        u.ids.remove(0);
    });
    assert_eq!(sym(&mut prj, &base).prims.len(), 3);
    assert_eq!(sym(&mut prj, &child).prims, vec![line(5.0), line(10.0)]);
    let gone = hidden(&prj, "user.child", Drawing::Plan);
    assert_eq!(gone, vec![([String::new(), "e1".to_string()], line(0.0))]);
    // Still hidden when the base changes the element.
    editing(&mut prj, "user.base", |prj| sym(prj, &base).prims[0] = line(2.0));
    assert_eq!(sym(&mut prj, &child).prims.len(), 2);
    let again = shown_again(&prj, "user.child", Drawing::Plan, &gone[0].0).unwrap();
    assert_eq!(again.prims, vec![line(2.0), line(5.0), line(10.0)]);
}

#[test]
fn an_element_added_in_the_family_stays_its_own_when_the_base_adds_one() {
    let (mut prj, base, child) = two_families();
    editing(&mut prj, "user.child", |prj| {
        let u = sym(prj, &child);
        u.prims.push(line(20.0));
        u.name_elements();
    });
    editing(&mut prj, "user.base", |prj| {
        let u = sym(prj, &base);
        u.prims.push(line(30.0));
        u.name_elements();
    });
    let u = sym(&mut prj, &child).clone();
    assert_eq!(u.prims, vec![line(0.0), line(5.0), line(10.0), line(30.0), line(20.0)]);
    let mut ids = u.ids.clone();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 5, "every element its own name: {:?}", u.ids);
    // Taken back: the family draws all of its base again.
    let back = taken_back(&prj, "user.child", Drawing::Plan, false).unwrap();
    assert_eq!(back.prims, vec![line(0.0), line(5.0), line(10.0), line(30.0)]);
}

#[test]
fn a_whole_copy_of_a_file_from_before_still_loads_and_then_inherits() {
    // A drawing of a family built on another saved before R59.2 is a whole copy without a
    // record: it is read as it is; from then on what equals the base is taken over.
    let (mut prj, base, child) = two_families();
    {
        let u = sym(&mut prj, &child);
        u.inherited = None;
        u.prims[2] = line(12.0);
    }
    let before = sym(&mut prj, &child).prims.clone();
    settle(&mut prj);
    assert_eq!(sym(&mut prj, &child).prims, before, "drawn as saved");
    let rec = sym(&mut prj, &child).inherited.clone().unwrap();
    assert_eq!(rec.changed, vec![[String::new(), "e3".to_string()]]);
    editing(&mut prj, "user.base", |prj| sym(prj, &base).prims[0] = line(3.0));
    assert_eq!(sym(&mut prj, &child).prims, vec![line(3.0), line(5.0), line(12.0)]);
    // Read from a file: the record is kept with the drawing.
    let text = serde_json::to_string(sym(&mut prj, &child)).unwrap();
    let read: UserSymbol = serde_json::from_str(&text).unwrap();
    assert_eq!(read.inherited, Some(rec));
}

#[test]
fn elements_taken_over_in_another_order_make_the_drawing_its_own() {
    let (mut prj, base, child) = two_families();
    editing(&mut prj, "user.child", |prj| {
        let u = sym(prj, &child);
        u.prims.swap(0, 2);
        u.ids.swap(0, 2);
    });
    assert!(sym(&mut prj, &child).inherited.as_ref().unwrap().whole);
    editing(&mut prj, "user.base", |prj| sym(prj, &base).prims[1] = line(8.0));
    assert_eq!(sym(&mut prj, &child).prims[1], line(5.0), "its own as a whole, as the bodies");
}

#[test]
fn the_elements_changed_in_the_family_are_named_by_their_place() {
    // Review P21: green wherever something is changed against what is inherited; an element
    // only taken over or added is not changed.
    let (mut prj, _, child) = two_families();
    let mine = sym(&mut prj, &child).clone();
    assert!(changed(&prj, "user.child", Drawing::Plan, &mine, "").is_empty(), "taken over as it is");
    editing(&mut prj, "user.child", |prj| {
        let u = sym(prj, &child);
        u.prims[2] = line(11.0);
        u.prims.push(line(20.0));
    });
    let mine = sym(&mut prj, &child).clone();
    assert_eq!(changed(&prj, "user.child", Drawing::Plan, &mine, ""), vec![2]);
    assert!(changed(&prj, "user.base", Drawing::Plan, &mine, "").is_empty(), "no base");
}
