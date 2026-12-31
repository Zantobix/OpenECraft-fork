use super::*;

fn socket() -> Vec<Picture> {
    pictures(&Project::default(), &["socket.schuko".to_string()])
}

#[test]
fn every_case_of_a_family_has_its_drawings_and_its_model() {
    let list = socket();
    assert!(list.len() > 4);
    let prj = Project::default();
    assert_eq!(list.len(), families::cases(&prj, "socket.schuko").len());
    for p in &list {
        assert!(p.plan.starts_with("<svg") && p.plan.contains("</svg>"), "{}", p.case);
        assert!(p.model.contains("<polygon"), "{}", p.case);
    }
    // Every case is named once, and the names make files of their own.
    let mut stems: Vec<String> = list.iter().map(Picture::file_stem).collect();
    stems.sort();
    stems.dedup();
    assert_eq!(stems.len(), list.len());
    assert!(stems.iter().all(|s| s.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))));
}

#[test]
fn the_pictures_of_a_case_stay_the_same_and_differ_between_cases() {
    // The same code draws the same pictures (else the comparison would mark every case), and
    // a case with more options looks different from one without.
    let (a, b) = (socket(), socket());
    assert_eq!(a, b);
    let plain = a.iter().find(|p| p.case == "1").expect("one outlet");
    let usb = a.iter().find(|p| p.case.starts_with("1 +") && p.model != plain.model);
    assert!(usb.is_some(), "an option changes the model");
}

#[test]
fn a_sheet_puts_the_cases_that_differ_first_and_marks_them() {
    let before = socket();
    let mut after = before.clone();
    let last = after.len() - 1;
    after[last].plan.push_str("<!-- changed -->");
    after.remove(0);
    assert!(differs(Some(&before[last]), Some(&after[last - 1])));
    assert!(!differs(Some(&before[1]), Some(&after[0])));
    let page = sheet(&before, &after, ("before", "after"), false);
    assert!(page.contains(&format!("{} cases, 2 differ", before.len())));
    // The changed case and the one only before come first.
    let changed = page.find(&format!("after/{}_plan.svg", after[last - 1].file_stem())).unwrap();
    let same = page.find(&format!("after/{}_plan.svg", after[0].file_stem())).unwrap();
    assert!(changed < same);
    assert!(page.contains("(no case)"));
    let short = sheet(&before, &after, ("before", "after"), true);
    assert!(!short.contains(&format!("after/{}_plan.svg", after[0].file_stem())));
}
