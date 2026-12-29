use super::*;
use openecraft_core::engine::journal::Line;
use openecraft_core::engine::{ClientId, Op, Origin, PropRef, Txn, TypedOp, Value as OpValue, PROJECT};
use openecraft_core::fsys::MemoryFs;

fn line(seq: u64, origin: Origin, name: &str) -> Line {
    let op = TypedOp::SetProp { object: 7, page: PROJECT, prop: PropRef::PageName, before: OpValue::Text(String::new()), after: OpValue::Text(name.into()) };
    Line::at(seq, 12, "a1b2", &Txn::new(ClientId(12), origin, "rename_page", 0, vec![Op::Typed(op)]), 1_796_256_000_000 + seq)
}

fn ask(fs: &MemoryFs, args: Value) -> Result<Value, String> {
    let map = args.as_object().unwrap().clone();
    crate::params::check(QUERY.params, &map)?;
    query(fs, Path::new("/plant"), &Args(&map))
}

/// Roadmap 2.25 PR 3.
#[test]
fn list_deletions_names_who_deleted_what_a_revision_still_has() {
    use openecraft_core::engine::{Object, Place};
    let mut prj = openecraft_core::sample::demo_project();
    openecraft_core::revision::add_checkpoint(&mut prj, "B1", "", "", "").unwrap();
    let before = prj.clone();
    let page = prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    let (page_id, symbol) = (prj.pages[page].id, prj.pages[page].symbols.remove(0));
    let gone = prj.pages.remove(prj.pages.len() - 1);
    let delete = |parent: u64, object: Object| Op::Typed(TypedOp::Delete { at: Place { parent, index: 0 }, object });
    let txn = Txn::new(ClientId(12), Origin::Cli, "delete_page", 0, vec![delete(PROJECT, Object::Page(Box::new(gone.clone())))]);
    let fs = MemoryFs::default();
    journal_history::keep(&fs, Path::new("/plant"), &[Line::at(1, 12, "a1b2", &txn, 1_796_256_000_000).by("Ann")]).unwrap();
    let ask = |prj: &Project, args: Value| {
        let map = args.as_object().unwrap().clone();
        crate::params::check(DELETIONS.params, &map)?;
        deletions(&fs, Path::new("/plant"), prj, &Args(&map))
    };
    let by_revision = ask(&prj, json!({ "revision": "B1" })).unwrap();
    let find = |of: &Value, id: u64| of["deleted"].as_array().unwrap().iter().find(|d| d["id"] == id).cloned().unwrap();
    let of_page = find(&by_revision, gone.id);
    assert_eq!((&of_page["object"], &of_page["author"], &of_page["command"], &of_page["front_end"]), (&json!("Page"), &json!("Ann"), &json!("delete_page"), &json!("cli")));
    assert!(of_page["time"].as_str().unwrap().starts_with("2026-"), "{of_page}");
    // The history does not have the deletion of the symbol: it is listed without one.
    let of_symbol = find(&by_revision, symbol.id);
    let name = &prj.pages.iter().find(|p| p.id == page_id).unwrap().name;
    assert_eq!((&of_symbol["object"], &of_symbol["page"], &of_symbol["time"], &of_symbol["author"]), (&json!("Symbol"), &json!(name), &Value::Null, &Value::Null));
    assert_eq!((&by_revision["revision"], &by_revision["cleaned_before"]), (&json!("B1"), &Value::Null));

    let by_file = ask(&prj, json!({ "other": serde_json::to_value(&before).unwrap() })).unwrap();
    assert_eq!((&by_file["deleted"], &by_file["revision"]), (&by_revision["deleted"], &Value::Null));
    assert_eq!((&by_revision["pages_only"], &by_file["pages_only"]), (&json!(false), &json!(false)));
    // A revision that keeps no project of its own, as one released before #1178, says that it knows the pages alone.
    let mut old = prj.clone();
    old.revisions[0].project = Default::default();
    assert_eq!(ask(&old, json!({ "revision": "B1" })).unwrap()["pages_only"], json!(true));
    assert_eq!(ask(&before, json!({ "revision": "B1" })).unwrap()["deleted"], json!([]));
    assert!(ask(&prj, json!({ "revision": "none" })).is_err());
    assert_eq!(ask(&Project::default(), json!({})).unwrap_err(), ask(&Project::default(), json!({ "revision": " " })).unwrap_err(), "nothing released");
}

#[test]
fn project_history_takes_its_filters_from_the_parameters() {
    let fs = MemoryFs::default();
    journal_history::keep(&fs, Path::new("/plant"), &[line(1, Origin::Editor, "A"), line(2, Origin::Mcp, "B").by("Ann"), line(3, Origin::Editor, "C")]).unwrap();
    let seqs = |v: Value| v["lines"].as_array().unwrap().iter().map(|l| l["seq"].as_u64().unwrap()).collect::<Vec<_>>();
    assert_eq!(seqs(ask(&fs, json!({})).unwrap()), [1, 2, 3]);
    assert_eq!(seqs(ask(&fs, json!({ "front_end": "mcp" })).unwrap()), [2]);
    assert_eq!(seqs(ask(&fs, json!({ "author": "Ann" })).unwrap()), [2]);
    assert_eq!(seqs(ask(&fs, json!({ "object": 7, "limit": 1 })).unwrap()), [3]);
    assert_eq!(seqs(ask(&fs, json!({ "object": 8 })).unwrap()), Vec::<u64>::new());
    assert_eq!(ask(&fs, json!({ "limit": 0 })).unwrap()["matched"], 3);
    assert!(ask(&fs, json!({ "front_end": "fax" })).is_err());
}
