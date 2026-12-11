use super::*;
use crate::installation::Kind;

#[derive(Default)]
struct Rec {
    texts: Vec<String>,
    fills: usize,
    colored: usize,
    dashed: usize,
    lines: usize,
    links: Vec<usize>,
}

impl Draw for Rec {
    fn line(&mut self, _: P, _: P, _: f32, ink: Ink, dashed: bool) {
        self.colored += usize::from(matches!(ink, Ink::Color(_)));
        self.dashed += usize::from(dashed);
        self.lines += 1;
    }
    fn poly(&mut self, _: &[P], _: bool, _: f32, ink: Ink, fill: bool) {
        self.fills += usize::from(fill && ink == Ink::Fill);
        self.colored += usize::from(matches!(ink, Ink::Color(_)));
    }
    fn circle(&mut self, _: P, _: f32, _: f32, ink: Ink, _: bool) {
        self.colored += usize::from(matches!(ink, Ink::Color(_)));
    }
    fn text(&mut self, _: P, text: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {
        self.texts.push(text.into());
    }
    fn link(&mut self, _: P, _: P, page: usize) {
        self.links.push(page);
    }
}

/// The office building of the examples with an installation plan page of its ground
/// level.
fn office() -> (Project, u64) {
    let mut prj = crate::sample::example("office_building").expect("example");
    let b = prj.layout.buildings.iter().position(|b| b.name == "+B3").expect("building");
    let level = prj.layout.buildings[b].levels[0].id;
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "IP1", "Ground floor", PageKind::InstallationPlan(level)));
    (prj, level)
}

fn draw(prj: &Project) -> Rec {
    let an = Analysis::build(prj);
    let idx = crate::index::Index::build(prj);
    let mut rec = Rec::default();
    let i = prj.pages.len() - 1;
    super::super::draw_page(&mut rec, prj, &idx, &an, i, &Opts::default());
    rec
}

#[test]
fn installation_plan_draws_walls_rooms_devices_and_tags() {
    let (mut prj, level) = office();
    // A socket outlet of the example gets a tag.
    let (ri, k) = panel::rooms(&prj.layout)
        .into_iter()
        .filter(|&ri| prj.layout.enclosures[ri].level == level)
        .find_map(|ri| prj.layout.enclosures[ri].items.iter().position(|it| it.part == "GIRA.418803").map(|k| (ri, k)))
        .expect("a socket outlet on the ground level");
    prj.layout.enclosures[ri].items[k].tag = "-XD7".into();
    let rec = draw(&prj);
    let rooms: Vec<&str> = panel::rooms(&prj.layout).into_iter().map(|ri| &prj.layout.enclosures[ri]).filter(|e| e.level == level).map(|e| e.name.as_str()).collect();
    assert!(!rooms.is_empty());
    for r in rooms {
        assert!(rec.texts.iter().any(|t| t == r), "room {r} not named");
    }
    assert!(rec.fills >= 4, "walls drawn as filled bands");
    assert!(rec.texts.iter().any(|t| t == "-XD7"), "tag beside the symbol");
    assert!(rec.texts.iter().any(|t| t.contains("+B3")), "caption names the building");
}

#[test]
fn plan_view_switches_off_tags_names_and_colours() {
    let (mut prj, level) = office();
    let all = draw(&prj);
    let last = prj.pages.len() - 1;
    prj.pages[last].plan = PlanView { tags: false, circuit_colors: false, connections: false, room_names: false, ..Default::default() };
    let rec = draw(&prj);
    assert!(rec.texts.len() < all.texts.len());
    assert_eq!(rec.colored, 0);
    assert_eq!(rec.dashed, 0);
    let poses = panel::site_poses(&prj);
    for i in installation::items(&prj, &poses).into_iter().filter(|i| i.level == level && !i.tag.is_empty()) {
        assert!(!rec.texts.contains(&i.tag));
    }
}

#[test]
fn a_missing_level_is_reported_on_the_page() {
    let (mut prj, _) = office();
    let last = prj.pages.len() - 1;
    prj.pages[last].kind = PageKind::InstallationPlan(u64::MAX);
    let rec = draw(&prj);
    assert!(rec.texts.iter().any(|t| t == tr("Level not found - choose another one in the page properties")));
}

#[test]
fn page_scale_is_kept_and_written_in_the_caption() {
    let (mut prj, _) = office();
    let last = prj.pages.len() - 1;
    prj.pages[last].scale = 100.0;
    let rec = draw(&prj);
    assert!(rec.texts.iter().any(|t| t.ends_with(&tr_fmt!("Scale {}", "1 : 100"))));
}

#[test]
fn every_plan_symbol_is_in_the_library_and_draws() {
    let prj = Project::default();
    for (key, _) in crate::parts::PLAN_SYMBOLS {
        assert!(prj.symbol(key).is_some(), "{key} missing in the library");
        let mut r = Rec::default();
        symbol(&mut r, &prj, key, p(10.0, 10.0), Some(p(0.0, -1.0)), Ink::Color([1, 2, 3]));
        assert!(r.colored > 0, "{key} draws nothing");
    }
    for k in Kind::ALL {
        let key = installation::default_plan_symbol(k, None);
        assert!(crate::parts::PLAN_SYMBOLS.iter().any(|(s, _)| *s == key), "{key} of {k:?} not offered");
    }
}

#[test]
fn a_part_brings_its_own_plan_symbol() {
    let (mut prj, level) = office();
    let poses = panel::site_poses(&prj);
    let socket = installation::items(&prj, &poses).into_iter().find(|i| i.level == level && i.part == "GIRA.418803").expect("socket outlet");
    assert_eq!(socket.symbol, "inst_socket");
    let part = prj.parts.iter_mut().find(|p| p.number == "GIRA.418803").expect("project part");
    part.plan_symbol = "inst_thermostat".into();
    let poses = panel::site_poses(&prj);
    let item = installation::items(&prj, &poses).into_iter().find(|i| i.item == socket.item).unwrap();
    assert_eq!(item.symbol, "inst_thermostat");
    assert!(draw(&prj).texts.iter().any(|t| t == "T"), "the letter of the thermostat symbol is drawn");
    // An unknown key falls back to the symbol of the kind.
    prj.parts.iter_mut().find(|p| p.number == "GIRA.418803").unwrap().plan_symbol = "no_such_symbol".into();
    let poses = panel::site_poses(&prj);
    assert_eq!(installation::items(&prj, &poses).into_iter().find(|i| i.item == socket.item).unwrap().symbol, "inst_socket");
}

#[test]
fn default_plan_symbols_follow_the_subgroup() {
    let part = |sub: &str, number: &str| crate::parts::Part { subgroup: sub.into(), number: number.into(), ..Default::default() };
    assert_eq!(installation::default_plan_symbol(Kind::Switch, Some(&part("Dimmer", "X.DIM"))), "inst_dimmer");
    assert_eq!(installation::default_plan_symbol(Kind::Switch, Some(&part("Switch", "GEN.SW-2WAY-UP"))), "inst_switch2");
    assert_eq!(installation::default_plan_symbol(Kind::Switch, Some(&part("Blind switch", "X"))), "inst_switch_blind");
    assert_eq!(installation::default_plan_symbol(Kind::Socket, Some(&part("Socket outlet", "X.DOUBLE"))), "inst_socket2");
    assert_eq!(installation::default_plan_symbol(Kind::Light, Some(&part("Wall light", "X"))), "inst_wall_light");
    assert_eq!(installation::default_plan_symbol(Kind::Light, None), "inst_lamp");
}

#[test]
fn plan_symbols_are_chosen_by_whole_words() {
    let part = |sub: &str, number: &str| crate::parts::Part { subgroup: sub.into(), number: number.into(), ..Default::default() };
    // "inter" of "interface", "3x" and "pb" inside part numbers choose nothing.
    assert_eq!(installation::default_plan_symbol(Kind::Switch, Some(&part("Switch interface", "X"))), "inst_switch");
    assert_eq!(installation::default_plan_symbol(Kind::Socket, Some(&part("Socket outlet", "1032X00"))), "inst_socket");
    assert_eq!(installation::default_plan_symbol(Kind::Switch, Some(&part("Switch", "APB-12"))), "inst_switch");
    assert_eq!(installation::default_plan_symbol(Kind::Switch, Some(&part("Intermediate switch", "X"))), "inst_switch_inter");
    assert_eq!(installation::default_plan_symbol(Kind::Socket, Some(&part("Socket outlet", "GEN.SOCKET-F-2X-UP"))), "inst_socket2");
    assert_eq!(installation::default_plan_symbol(Kind::Switch, Some(&part("Switch", "X.TWO-WAY"))), "inst_switch2");
}

#[test]
fn symbols_turn_towards_their_wall() {
    #[derive(Default)]
    struct Pts(Vec<P>);
    impl Draw for Pts {
        fn line(&mut self, a: P, b: P, _: f32, _: Ink, _: bool) {
            self.0.extend([a, b]);
        }
        fn poly(&mut self, pts: &[P], _: bool, _: f32, _: Ink, _: bool) {
            self.0.extend_from_slice(pts);
        }
        fn circle(&mut self, c: P, _: f32, _: f32, _: Ink, _: bool) {
            self.0.push(c);
        }
        fn text(&mut self, _: P, _: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {}
    }
    let prj = Project::default();
    // The wall above: the symbol hangs below the point; the wall to the right: left of it.
    let mut above = Pts::default();
    symbol(&mut above, &prj, "inst_socket", p(0.0, 0.0), Some(p(0.0, -1.0)), Ink::Line);
    assert!(above.0.iter().all(|q| q.y >= -0.01));
    let mut right = Pts::default();
    symbol(&mut right, &prj, "inst_socket", p(0.0, 0.0), Some(p(1.0, 0.0)), Ink::Line);
    assert!(right.0.iter().all(|q| q.x <= 0.01));
}

#[test]
fn plan_view_round_trips_and_is_left_out_when_default() {
    let mut page = Page::new(1, "1", "", PageKind::InstallationPlan(7));
    let json = serde_json::to_string(&page).unwrap();
    assert!(!json.contains("\"plan\""));
    page.plan.tags = false;
    let back: Page = serde_json::from_str(&serde_json::to_string(&page).unwrap()).unwrap();
    assert_eq!(back.plan, page.plan);
    assert_eq!(back.kind, PageKind::InstallationPlan(7));
}

#[test]
fn tag_parts_shorten_the_tags() {
    let (mut prj, level) = office();
    let (ri, k) = panel::rooms(&prj.layout)
        .into_iter()
        .filter(|&ri| prj.layout.enclosures[ri].level == level)
        .find_map(|ri| prj.layout.enclosures[ri].items.iter().position(|it| it.part == "GIRA.418803").map(|k| (ri, k)))
        .expect("a socket outlet on the ground level");
    prj.layout.enclosures[ri].items[k].tag = "=SD1+F1-X1.6".into();
    assert!(draw(&prj).texts.iter().any(|t| t == "=SD1+F1-X1.6"), "the full tag by default");
    let last = prj.pages.len() - 1;
    prj.pages[last].plan.tag_parts = TagParts { product: true, ..TagParts::NONE };
    let rec = draw(&prj);
    assert!(rec.texts.iter().any(|t| t == "-X1.6"));
    assert!(!rec.texts.iter().any(|t| t == "=SD1+F1-X1.6"));
    prj.pages[last].plan.tag_parts.location = true;
    assert!(draw(&prj).texts.iter().any(|t| t == "+F1-X1.6"));
}

#[test]
fn cabinets_in_the_rooms_are_drawn_with_their_names() {
    let mut prj = crate::sample::example("plant_buildings").expect("example");
    let (ri, ci) = panel::rooms(&prj.layout)
        .into_iter()
        .find_map(|ri| panel::cabinets_in(&prj.layout, ri).first().map(|&ci| (ri, ci)))
        .expect("a cabinet standing in a room");
    let level = prj.layout.enclosures[ri].level;
    assert_ne!(level, 0, "the room is on a level");
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "IP1", "", PageKind::InstallationPlan(level)));
    let name = prj.layout.enclosures[ci].name.clone();
    let rec = draw(&prj);
    assert!(rec.texts.contains(&name), "{name} not written");
}

#[test]
fn tag_presets_shorten_the_tags() {
    let names: Vec<String> = TagParts::PRESETS.iter().map(|(_, t)| t.apply("=SD1+F1-X1.6")).collect();
    assert_eq!(names, ["=SD1+F1-X1.6", "+F1-X1.6", "=SD1-X1.6", "-X1.6"]);
}

/// Every point the plan itself (without frame and title block) draws.
#[derive(Default)]
struct Pts(Vec<P>);

impl Draw for Pts {
    fn line(&mut self, a: P, b: P, _: f32, _: Ink, _: bool) {
        self.0.extend([a, b]);
    }
    fn poly(&mut self, pts: &[P], _: bool, _: f32, _: Ink, _: bool) {
        self.0.extend_from_slice(pts);
    }
    fn circle(&mut self, c: P, r: f32, _: f32, _: Ink, _: bool) {
        self.0.extend([p(c.x - r, c.y - r), p(c.x + r, c.y + r)]);
    }
    fn text(&mut self, pos: P, _: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {
        self.0.push(pos);
    }
}

#[test]
fn a_large_scale_is_kept_and_cut_off_at_the_edge() {
    let (mut prj, level) = office();
    let last = prj.pages.len() - 1;
    prj.pages[last].scale = 10.0;
    let an = Analysis::build(&prj);
    let frame = crate::frame::of_page(&prj, last);
    let mut pts = Pts::default();
    super::draw_page(&mut pts, &prj, &an, &prj.pages[last], level, &frame, Some(false));
    let a = frame.area();
    assert!(!pts.0.is_empty());
    for q in &pts.0 {
        assert!(q.x >= a.min.x - 0.01 && q.x <= a.max.x + 0.01 && q.y >= a.min.y - 0.01 && q.y <= a.max.y + 0.01, "{q:?} outside {a:?}");
    }
    assert!(draw(&prj).texts.iter().any(|t| t.ends_with(&tr_fmt!("Scale {}", "1 : 10"))));
}

#[test]
fn chosen_rooms_are_fitted_onto_the_page() {
    // The office of the example and a small room beside it on the same level.
    let (mut prj, level) = office();
    let wc = panel::buildings::add_room(&mut prj, "+WC", Some(level)).expect("room");
    let e = &mut prj.layout.enclosures[wc];
    (e.width, e.depth) = (1500.0, 1200.0);
    e.site = Some(crate::model::panel::SitePlace { x: 9000.0, z: 0.0, angle: 0.0 });
    let n = |rec: &Rec| -> f32 {
        let caption = rec.texts.iter().find(|t| t.contains(" 1 : ")).expect("caption");
        caption.split(" : ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap()
    };
    let whole = n(&draw(&prj));
    let rooms = panel::buildings::rooms_on(&prj.layout, level);
    let area = |ri: usize| prj.layout.enclosures[ri].width * prj.layout.enclosures[ri].depth;
    let small = rooms.iter().copied().min_by(|&a, &b| area(a).total_cmp(&area(b))).unwrap();
    let last = prj.pages.len() - 1;
    prj.pages[last].plan.rooms = vec![prj.layout.enclosures[small].name.clone()];
    let one = n(&draw(&prj));
    assert!(one < whole, "1:{one} for one room, 1:{whole} for the level");
    assert!(draw(&prj).texts.iter().any(|t| t.ends_with(&tr_fmt!("Scale {} (fitted)", crate::graphics::scale_text(one)))));
}

#[test]
fn installation_plans_have_the_column_and_row_strips() {
    let (prj, _) = office();
    let f = crate::frame::of_page(&prj, prj.pages.len() - 1);
    assert!(f.strips);
    let rec = draw(&prj);
    assert!(rec.texts.contains(&f.column_labels.label(f.columns - 1)));
    assert!(rec.texts.contains(&f.row_labels.label(f.rows - 1)));
}

#[test]
fn fitting_chooses_a_fine_usual_scale() {
    // A bath of 3.76 m x 2 m on an A3 drawing area: 1:12.5, not the next coarse step 1:20.
    assert_eq!(fit_scale((3760.0, 2000.0), (330.0, 250.0)), 12.5);
    assert_eq!(fit_scale((8240.0, 4000.0), (330.0, 250.0)), 25.0);
    assert_eq!(fit_scale((8300.0, 4000.0), (330.0, 250.0)), 30.0);
}

/// The texts of a page with where and how tall they are drawn.
#[derive(Default)]
struct Texts(Vec<(P, String, f32)>);

impl Draw for Texts {
    fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
    fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
    fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
    fn text(&mut self, pos: P, text: &str, size: f32, _: Anchor, _: VAnchor, _: Ink) {
        self.0.push((pos, text.into(), size));
    }
}

fn texts(prj: &Project) -> Texts {
    let an = Analysis::build(prj);
    let idx = crate::index::Index::build(prj);
    let mut t = Texts::default();
    super::super::draw_page(&mut t, prj, &idx, &an, prj.pages.len() - 1, &Opts::default());
    t
}

/// The electrical room of the examples on a level of a building, a socket outlet of its
/// circuit -F2 put in, and an installation plan page of the level: a legend with a line.
fn office_with_circuit() -> Project {
    let mut prj = crate::sample::example("electrical_room").expect("example");
    let ri = prj.layout.enclosures.iter().position(|e| e.is_room()).expect("room");
    let b = panel::buildings::add_building(&mut prj, "+B9").expect("building");
    let level = prj.layout.buildings[b].levels[0].id;
    prj.layout.enclosures[ri].level = level;
    let an = Analysis::build(&prj);
    let f2 = installation::breakers(&prj, &an.netlist).into_iter().map(|b| b.tag).find(|t| t.ends_with("-F2")).expect("-F2");
    let w = panel::side(&prj.layout.enclosures[ri], crate::model::panel::Face::Wall(0)).expect("wall");
    let mid = [(w.a[0] + w.b[0]) / 2.0 + w.normal[0] * 200.0, (w.a[1] + w.b[1]) / 2.0 + w.normal[1] * 200.0];
    let q = panel::site_poses(&prj)[ri].apply([mid[0], 0.0, mid[1]]);
    let id = installation::place_at(&mut prj, ri, "GEN.SOCKET-F-UP", [q[0], q[2]], None).expect("placed");
    installation::into_schematic(&mut prj, &f2, id, &installation::Options::default()).expect("in the schematic");
    let page = prj.new_id();
    prj.pages.push(Page::new(page, "IP1", "", PageKind::InstallationPlan(level)));
    assert!(texts(&prj).0.iter().any(|t| t.1 == tr("Circuits")), "a legend of the circuit");
    prj
}

#[test]
fn the_legend_can_be_switched_off_and_moved() {
    let mut prj = office_with_circuit();
    let last = prj.pages.len() - 1;
    let frame = crate::frame::of_page(&prj, last);
    let a = frame.area();
    let title = |prj: &Project| texts(prj).0.into_iter().find(|t| t.1 == tr("Circuits")).map(|t| t.0);
    let right = title(&prj).expect("legend on the right");
    assert!(right.x > (a.min.x + a.max.x) / 2.0);
    prj.pages[last].plan.legend_at = LegendAt::Left;
    assert!(title(&prj).expect("legend on the left").x < (a.min.x + a.max.x) / 2.0);
    prj.pages[last].plan.legend_at = LegendAt::Top;
    assert!(title(&prj).expect("legend at the top").y < a.min.y + 15.0);
    prj.pages[last].plan.legend_at = LegendAt::Bottom;
    assert!(title(&prj).expect("legend at the bottom").y > (a.min.y + a.max.y) / 2.0);
    prj.pages[last].plan.legend = false;
    assert!(title(&prj).is_none());
}

#[test]
fn rooms_show_their_description_and_text_heights_are_kept() {
    let (mut prj, level) = office();
    let ri = panel::buildings::rooms_on(&prj.layout, level)[0];
    let name = prj.layout.enclosures[ri].name.clone();
    prj.structures.define(crate::structure::Aspect::Location, &room_location(&name), "Office");
    let t = texts(&prj);
    let (n, d) = (t.0.iter().find(|t| t.1 == name).expect("identifier"), t.0.iter().find(|t| t.1 == "Office").expect("description"));
    assert!(d.0.y > n.0.y, "the description below the identifier");
    let last = prj.pages.len() - 1;
    prj.pages[last].plan.room_names = false;
    let t = texts(&prj);
    assert!(t.0.iter().any(|t| t.1 == "Office") && !t.0.iter().any(|t| t.1 == name));
    prj.pages[last].plan.room_descriptions = false;
    prj.pages[last].plan.room_names = true;
    prj.pages[last].plan.room_size = 14.0;
    let t = texts(&prj);
    assert!(!t.0.iter().any(|t| t.1 == "Office"));
    assert_eq!(t.0.iter().find(|t| t.1 == name).unwrap().2, pt_to_mm(14.0));
    assert_eq!(room_location("+KIT"), "KIT");
    assert_eq!(room_location("KIT"), "KIT");
}

#[test]
fn long_legend_texts_are_wrapped_inside_the_frame() {
    let mut prj = office_with_circuit();
    // A long function text of the circuit's protective device.
    let long = "Sockets of the living room, the dining area and the terrace by the garden";
    for pg in &mut prj.pages {
        for s in &mut pg.symbols {
            if s.tag.ends_with("-F2") {
                s.function_text = long.into();
            }
        }
    }
    let last = prj.pages.len() - 1;
    let a = crate::frame::of_page(&prj, last).area();
    let t = texts(&prj);
    let mid = (a.min.x + a.max.x) / 2.0;
    let lines: Vec<&(P, String, f32)> = t.0.iter().filter(|x| x.0.x > mid && (x.1.contains("  Sockets") || (!x.1.is_empty() && long.contains(x.1.as_str())))).collect();
    assert!(lines.len() >= 2, "the text is wrapped: {:?}", t.0.iter().map(|x| &x.1).collect::<Vec<_>>());
    for (pos, text, size) in lines {
        let right = pos.x + printed_width(text, *size);
        assert!(right <= a.max.x + 0.5, "{text} ends at {right}, the frame at {}", a.max.x);
    }
}

#[test]
fn a_legend_line_as_long_as_the_column_is_wrapped_too() {
    // 38 characters fit by the canvas estimate but not as printed (capitals, Helvetica).
    let lines = wrap_printed("=HV+HWR-F14  Diele, WC, HWR Steckdosen", 2.2, LEGEND - 8.0 - 4.0);
    assert!(lines.len() >= 2, "{lines:?}");
    for l in &lines {
        assert!(printed_width(l, 2.2) <= LEGEND - 12.0, "{l}");
    }
}

#[test]
fn font_sizes_are_points_as_printed() {
    // 10 pt as printed: a text of 2.82 mm height (the exports print 1.25 × the height).
    assert!((pt_to_mm(10.0) * 1.25 * 72.0 / 25.4 - 10.0).abs() < 1e-4);
    assert!((pt_to_mm(PlanView::default().tag_size) - 1.8).abs() < 0.05, "the default looks as before");
}

#[test]
fn device_and_cabinet_symbols_can_be_enlarged() {
    let extent = |prj: &Project, key: &str| {
        let mut pts = Pts::default();
        symbol_sized(&mut pts, prj, key, p(0.0, 0.0), None, Ink::Line, 2.4 * if key.is_empty() { 1.0 } else { 2.0 });
        let xs: Vec<f32> = pts.0.iter().map(|q| q.x).collect();
        xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min)
    };
    let prj = Project::default();
    let mut normal = Pts::default();
    symbol(&mut normal, &prj, "inst_lamp", p(0.0, 0.0), None, Ink::Line);
    let w = normal.0.iter().map(|q| q.x).fold(f32::MIN, f32::max) - normal.0.iter().map(|q| q.x).fold(f32::MAX, f32::min);
    assert!((extent(&prj, "inst_lamp") - 2.0 * w).abs() < 1e-3, "twice the size");
    // The cabinet symbol at 300 % on the page of the plant example.
    let mut prj = crate::sample::example("plant_buildings").expect("example");
    let ri = panel::rooms(&prj.layout).into_iter().find(|&ri| !panel::cabinets_in(&prj.layout, ri).is_empty()).expect("a cabinet in a room");
    let level = prj.layout.enclosures[ri].level;
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "IP1", "", PageKind::InstallationPlan(level)));
    let name = prj.layout.enclosures[panel::cabinets_in(&prj.layout, ri)[0]].name.clone();
    let below = |prj: &Project| texts(prj).0.into_iter().find(|t| t.1 == name).expect("cabinet name").0.y;
    let small = below(&prj);
    let last = prj.pages.len() - 1;
    prj.pages[last].plan.cabinet_scale = 300.0;
    assert!(below(&prj) > small, "the name stands below a larger symbol");
}

#[test]
fn a_word_wider_than_the_column_is_broken() {
    let lines = wrap_printed("-F1  =HAUPTVERTEILUNG+HAUSWIRTSCHAFTSRAUM-STECKDOSEN", 2.2, 30.0);
    assert!(lines.len() >= 2, "{lines:?}");
    for l in &lines {
        assert!(printed_width(l, 2.2) <= 30.0, "{l}");
    }
}

#[test]
fn a_page_without_room_left_is_fitted_at_the_largest_scale() {
    assert_eq!(fit_scale((5000.0, 4000.0), (300.0, -20.0)), FIT_SCALES[FIT_SCALES.len() - 1]);
    assert_eq!(fit_scale((5000.0, 4000.0), (0.0, 200.0)), FIT_SCALES[FIT_SCALES.len() - 1]);
}

#[test]
fn a_large_legend_at_the_bottom_leaves_room_for_the_plan() {
    let mut prj = office_with_circuit();
    let last = prj.pages.len() - 1;
    prj.pages[last].plan.legend_at = LegendAt::Bottom;
    prj.pages[last].plan.legend_size = 72.0;
    let t = texts(&prj).0;
    let title = t.iter().find(|t| t.1 == tr("Circuits")).expect("legend");
    let room = &prj.layout.enclosures.iter().find(|e| e.is_room()).expect("room").name;
    let name = t.iter().find(|t| &t.1 == room).expect("the room is still drawn");
    assert!(name.0.y < title.0.y);
}

#[test]
fn a_typed_scale_is_written_as_in_the_page_properties() {
    let (mut prj, _) = office();
    let last = prj.pages.len() - 1;
    prj.pages[last].scale = 100.0 / 3.0;
    assert!(draw(&prj).texts.iter().any(|t| t.ends_with(&tr_fmt!("Scale {}", "1 : 33.333"))));
}

/// The colours drawn on a page before its legend and in it.
#[derive(Default)]
struct Colours {
    legend: bool,
    plan: Vec<[u8; 3]>,
    listed: Vec<[u8; 3]>,
}

impl Draw for Colours {
    fn line(&mut self, _: P, _: P, _: f32, ink: Ink, _: bool) {
        self.ink(ink);
    }
    fn poly(&mut self, _: &[P], _: bool, _: f32, ink: Ink, _: bool) {
        self.ink(ink);
    }
    fn circle(&mut self, _: P, _: f32, _: f32, ink: Ink, _: bool) {
        self.ink(ink);
    }
    fn text(&mut self, _: P, text: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {
        self.legend |= text == tr("Circuits");
    }
}

impl Colours {
    fn ink(&mut self, ink: Ink) {
        if let Ink::Color(c) = ink {
            if self.legend { self.listed.push(c) } else { self.plan.push(c) }
        }
    }
}

#[test]
fn only_circuits_of_the_legend_are_coloured() {
    // One room of the office: devices of neighbouring rooms seen beside it stay black.
    let (mut prj, level) = office();
    let last = prj.pages.len() - 1;
    for ri in panel::buildings::rooms_on(&prj.layout, level) {
        prj.pages[last].plan.rooms = vec![prj.layout.enclosures[ri].name.clone()];
        let an = Analysis::build(&prj);
        let frame = crate::frame::of_page(&prj, last);
        let mut c = Colours::default();
        super::draw_page(&mut c, &prj, &an, &prj.pages[last], level, &frame, Some(false));
        for col in &c.plan {
            assert!(c.listed.contains(col), "{col:?} on the plan of {} but not in its legend", prj.layout.enclosures[ri].name);
        }
    }
}

#[test]
fn a_point_of_the_page_is_a_point_of_the_plant() {
    let (prj, level) = office();
    let an = Analysis::build(&prj);
    let i = prj.pages.len() - 1;
    let map = page_map(&prj, &an, i).unwrap();
    // A corner of a room lies on the page where its wall is drawn, and back.
    let ri = panel::buildings::rooms_on(&prj.layout, level)[0];
    let corner = plant(&panel::site_poses(&prj)[ri], panel::outline(&prj.layout.enclosures[ri])[0]);
    let on_page = map.at(corner);
    let area = crate::frame::of_page(&prj, i).area();
    assert!(on_page.x > area.min.x && on_page.x < area.max.x && on_page.y > area.min.y && on_page.y < area.max.y, "{on_page:?}");
    let back = map.plant(on_page);
    assert!((back[0] - corner[0]).abs() < 0.5 && (back[1] - corner[1]).abs() < 0.5, "{back:?} {corner:?}");
    // A millimetre on the page is as many of the plant as the scale says.
    assert!(map.scale() >= 1.0 && ((map.plant(on_page + p(1.0, 0.0))[0] - back[0]) - map.scale()).abs() < 0.01);
    // Other pages and plans without rooms have no such map.
    assert!(page_map(&prj, &an, 0).is_none() || matches!(prj.pages[0].kind, PageKind::InstallationPlan(_)));
    let mut empty = prj.clone();
    empty.layout.enclosures.retain(|e| e.level != level);
    assert!(page_map(&empty, &Analysis::build(&empty), i).is_none());
}

#[test]
fn tag_parts_keep_aspects_in_any_order() {
    let only = |function, location| TagParts { function, installation: false, location, product: true, ..TagParts::NONE };
    assert_eq!(only(false, false).apply("-X1.6+F1"), "-X1.6");
    assert_eq!(only(false, true).apply("-X1.6+F1"), "-X1.6+F1");
    assert_eq!(only(false, true).apply("+KU=SD1-X1"), "+KU-X1");
    assert_eq!(only(true, false).apply("+KU=SD1-X1"), "=SD1-X1");
    assert_eq!(only(false, false).apply("+KU=SD1-U1-X1"), "-U1-X1");
    // The device name stays even when it is not written last.
    let none = TagParts::NONE;
    assert_eq!(none.apply("-U1-X1+KU"), "-X1");
}

#[test]
fn a_tag_takes_another_place_beside_its_symbol() {
    let (size, sym) = ((10.0, 2.0), 2.0);
    let c = p(50.0, 50.0);
    // A device on a wall at the top of the room: the tag in front of it, centred; the
    // other places right beside the symbol, never farther off.
    let v = tag_places(c, Some(p(0.0, 1.0)), sym, size);
    let (at, h, angle) = v[0];
    assert_eq!((h, angle), (Anchor::Center, 0.0));
    assert!(at.y > c.y + 2.0 * sym && (at.x - c.x).abs() < 1e-3, "{at:?}");
    let (at2, h2, a2) = v[1];
    assert!(!overlaps(tag_rect(at, h, angle, size), tag_rect(at2, h2, a2, size)));
    assert!((at2.x - c.x).abs() <= sym + 1.0 && (at2.y - c.y).abs() <= 2.0 * sym + 2.0, "{at2:?}");
    // On a wall running up the page: turned along the wall in front of it first (R12.4),
    // then turned beside it along the wall, level only after these.
    let v = tag_places(c, Some(p(1.0, 0.0)), sym, size);
    assert_eq!((v[0].1, v[0].2), (Anchor::Center, 90.0));
    assert!(v[0].0.x > c.x + sym && (v[0].0.y - c.y).abs() < 1e-3, "{:?}", v[0]);
    assert!(!overlaps(tag_rect(v[0].0, v[0].1, v[0].2, size), (p(c.x - sym, c.y - sym), p(c.x + sym, c.y + sym))));
    assert_eq!((v[1].2, v[2].2), (90.0, 90.0));
    assert!(v[1].0.y < c.y - sym && v[2].0.y > c.y + sym || v[2].0.y < c.y - sym && v[1].0.y > c.y + sym, "{v:?}");
    let level = v.iter().position(|q| q.2 == 0.0).unwrap();
    assert!(level >= 3, "{v:?}");
}

#[test]
fn tags_of_neighbouring_devices_do_not_overlap() {
    let mut prj = office_with_circuit();
    let ri = prj.layout.enclosures.iter().position(|e| e.is_room()).expect("room");
    let level = prj.layout.enclosures[ri].level;
    // Two more socket outlets right beside each other on the same wall.
    let w = panel::side(&prj.layout.enclosures[ri], crate::model::panel::Face::Wall(0)).expect("wall");
    let pose = panel::site_poses(&prj)[ri];
    for (k, off) in [0.0, 120.0].into_iter().enumerate() {
        let at = [(w.a[0] + w.b[0]) / 2.0 + off + 600.0 + w.normal[0] * 200.0, (w.a[1] + w.b[1]) / 2.0 + w.normal[1] * 200.0];
        let q = pose.apply([at[0], 0.0, at[1]]);
        let id = installation::place_at(&mut prj, ri, "GEN.SOCKET-F-UP", [q[0], q[2]], None).expect("placed");
        let it = prj.layout.enclosures[ri].items.iter_mut().find(|i| i.id == id).expect("item");
        it.tag = format!("=SD1+ROOM-XD{}", k + 10);
    }
    let last = prj.pages.len() - 1;
    prj.pages[last].kind = PageKind::InstallationPlan(level);
    prj.pages[last].plan.tag_size = 14.0;
    let t = texts(&prj);
    let a = t.0.iter().find(|x| x.1.ends_with("-XD10")).expect("first tag");
    let b = t.0.iter().find(|x| x.1.ends_with("-XD11")).expect("second tag");
    let w = printed_width(&a.1, a.2);
    assert!((a.0.y - b.0.y).abs() >= a.2 || (a.0.x - b.0.x).abs() >= w, "{a:?} and {b:?} overlap");
}


#[test]
fn plan_projections_have_keys() {
    use crate::model::{FacadeSide, PlanProjection};
    for pr in [PlanProjection::Floor, PlanProjection::Ceiling, PlanProjection::Wall { room: "+KIT".into(), face: "wall2".into() }, PlanProjection::Facade(FacadeSide::Rear)] {
        assert_eq!(PlanProjection::from_key(&pr.key()), Some(pr.clone()));
    }
    assert_eq!(PlanProjection::from_key("facade:top"), None);
    assert_eq!(PlanProjection::from_key("wall:+KIT"), None);
    let v = PlanView { projection: PlanProjection::Facade(FacadeSide::Left), ..Default::default() };
    let back: PlanView = serde_json::from_str(&serde_json::to_string(&v).unwrap()).unwrap();
    assert_eq!(back.projection, v.projection);
    assert!(!serde_json::to_string(&PlanView::default()).unwrap().contains("projection"));
}

/// The electrical room on a level with a tagged socket outlet on wall 1, a tagged ceiling
/// light and a tagged light on the outside of a wall.
fn office_with_views() -> (Project, usize) {
    let mut prj = office_with_circuit();
    let ri = prj.layout.enclosures.iter().position(|e| e.is_room()).expect("room");
    let pose = panel::site_poses(&prj)[ri];
    let (lo, hi) = panel::bounds(&panel::outline(&prj.layout.enclosures[ri]));
    let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let plant = |q: [f32; 2]| { let v = pose.apply([q[0], 0.0, q[1]]); [v[0], v[2]] };
    let light = installation::place(&mut prj, ri, "GEN.LAMP-CEILING-LED", plant(mid)).expect("ceiling light");
    let outdoor = installation::place(&mut prj, ri, "GEN.SOCKET-F-UP", plant([mid[0], lo[1] - 300.0])).expect("outside");
    for (id, tag) in [(light, "-EA90"), (outdoor, "-XD90")] {
        prj.layout.enclosures[ri].items.iter_mut().find(|i| i.id == id).unwrap().tag = tag.into();
    }
    assert!(panel::is_outside(prj.layout.enclosures[ri].item(outdoor).unwrap().face), "on the outside of a wall");
    let socket = prj.layout.enclosures[ri].items.iter_mut().find(|i| i.part == "GEN.SOCKET-F-UP" && !panel::is_outside(i.face)).expect("socket");
    socket.tag = "-XD91".into();
    (prj, ri)
}

#[test]
fn the_ceiling_view_shows_only_what_is_on_the_ceilings() {
    let (mut prj, _) = office_with_views();
    let has = |prj: &Project, t: &str| texts(prj).0.iter().any(|x| x.1.ends_with(t));
    assert!(has(&prj, "-EA90") && has(&prj, "-XD91"));
    let last = prj.pages.len() - 1;
    prj.pages[last].plan.projection = crate::model::PlanProjection::Ceiling;
    assert!(has(&prj, "-EA90"));
    assert!(!has(&prj, "-XD91"), "a socket on a wall is no part of the ceilings");
}

#[test]
fn a_wall_view_shows_its_devices_at_their_heights() {
    let (mut prj, ri) = office_with_views();
    let e = &prj.layout.enclosures[ri];
    let it = e.items.iter().find(|i| i.tag == "-XD91").unwrap();
    let face = panel::room_face_key(e, it.face);
    let room = e.name.clone();
    let last = prj.pages.len() - 1;
    prj.pages[last].plan.projection = crate::model::PlanProjection::Wall { room: room.clone(), face: face.clone() };
    let t = texts(&prj);
    let line = t.0.iter().find(|x| x.1.contains("-XD91")).expect("the socket on its wall");
    let words: Vec<&str> = line.1.split_whitespace().collect();
    assert_eq!(words[words.len() - 4..words.len() - 2], ["h", "="], "{line:?}");
    assert_eq!(words[words.len() - 1], "m");
    let height: f32 = words[words.len() - 2].parse().expect("its height in m");
    assert!(height > 0.05 && height < 2.0, "{line:?}");
    assert!(!t.0.iter().any(|x| x.1.contains("-EA90")), "the ceiling light is not on the wall");
    assert!(t.0.iter().any(|x| x.1.contains(&room) && x.1.contains("Scale")), "the caption names the room");
    // The heights switched off: the tag alone, and the caption says nothing of them.
    prj.pages[last].plan.heights = false;
    let t = texts(&prj);
    assert!(t.0.iter().any(|x| x.1 == "-XD91"), "{:?}", t.0);
    assert!(!t.0.iter().any(|x| x.1.contains("h = ") || x.1.contains("heights above")));
    prj.pages[last].plan.heights = true;
    // An unknown wall says so on the page.
    prj.pages[last].plan.projection = crate::model::PlanProjection::Wall { room, face: "wall99".into() };
    assert!(texts(&prj).0.iter().any(|x| x.1.starts_with("Nothing to show")));
}

#[test]
fn a_facade_shows_what_is_mounted_outside() {
    let (mut prj, _) = office_with_views();
    let last = prj.pages.len() - 1;
    let mut seen = 0;
    for side in crate::model::FacadeSide::ALL {
        prj.pages[last].plan.projection = crate::model::PlanProjection::Facade(side);
        let t = texts(&prj);
        assert!(!t.0.iter().any(|x| x.1.starts_with("Nothing to show")), "{side:?}: an outer wall faces every side of a lone room");
        assert!(!t.0.iter().any(|x| x.1.contains("-XD91") || x.1.contains("-EA90")), "nothing from inside");
        seen += usize::from(t.0.iter().any(|x| x.1.contains("-XD90") && x.1.contains(" m") && x.1.contains('+')));
    }
    assert_eq!(seen, 1, "the outdoor socket is on one side");
}

#[test]
fn the_walls_of_a_facade_meet_across_inner_walls_and_slabs() {
    // Two rooms 240 mm apart, a level above 300 mm higher; a room far away stays apart.
    let mut w = vec![([0.0, 0.0], [4000.0, 2500.0]), ([4240.0, 0.0], [7000.0, 2500.0]), ([0.0, 2800.0], [7000.0, 5300.0]), ([9000.0, 0.0], [10000.0, 2500.0])];
    elevation::close_gaps(&mut w);
    assert_eq!(w[0].1[0], 4120.0);
    assert_eq!(w[1].0[0], 4120.0);
    assert_eq!((w[0].1[1], w[2].0[1]), (2650.0, 2650.0));
    assert_eq!(w[1].1[0], 7000.0, "2 m to the next room: no wall between");
    assert_eq!(w[3], ([9000.0, 0.0], [10000.0, 2500.0]));
}

#[test]
fn close_symbols_on_a_wall_are_drawn_one_in_front_of_the_other() {
    let sym = 2.4;
    // A switch (1.05 m) right above a socket outlet (0.3 m) on a wall facing +y, a third
    // one far off.
    let mut at = vec![p(50.2, 50.0), p(50.0, 50.1), p(90.0, 90.0)];
    let into = vec![Some(p(0.0, 1.0)), Some(p(0.0, 1.0)), Some(p(1.0, 0.0))];
    stack_close(&mut at, &into, &[1050.0, 300.0, 300.0], sym);
    assert!(at[0].dist(at[1]) >= 2.0 * sym, "{at:?}");
    assert!((at[0].x - at[1].x).abs() < 1e-3, "at the same place along the wall: {at:?}");
    assert!((at[1].y - 50.0).abs() < 1e-3, "the socket outlet (lower) stays at the wall: {at:?}");
    assert!(at[0].y > at[1].y + 2.0 * sym, "the switch in front of it, into the room: {at:?}");
    assert_eq!(at[2], p(90.0, 90.0));
    // Two ceiling lights: side by side along x about their middle.
    let mut c = vec![p(10.0, 10.0), p(10.2, 10.0)];
    stack_close(&mut c, &[None, None], &[2400.0, 2400.0], sym);
    assert!((c[0].y - 10.0).abs() < 1e-3 && ((c[0].x + c[1].x) / 2.0 - 10.1).abs() < 1e-3 && c[0].dist(c[1]) >= 2.0 * sym, "{c:?}");
}

#[test]
fn symbols_on_both_sides_of_a_wall_are_not_stacked() {
    // Two socket outlets back to back on both sides of a wall (R12.5): each stays at its
    // own side of the wall.
    let sym = 2.4;
    let mut at = vec![p(50.0, 50.0), p(50.0, 50.6)];
    let before = at.clone();
    stack_close(&mut at, &[Some(p(0.0, -1.0)), Some(p(0.0, 1.0))], &[300.0, 300.0], sym);
    assert_eq!(at, before);
}

/// How many open polylines of 13 points (the swing of a door) a page draws, and its texts.
#[derive(Default)]
struct Swings(usize, Vec<String>, usize);

impl Draw for Swings {
    fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
    fn poly(&mut self, pts: &[P], closed: bool, _: f32, ink: Ink, fill: bool) {
        self.0 += usize::from(!closed && pts.len() == 13);
        self.2 += usize::from(fill && ink == Ink::Fill);
    }
    fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
    fn text(&mut self, _: P, text: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {
        self.1.push(text.into());
    }
}

#[test]
fn a_level_drawn_from_walls_shows_its_walls_and_a_door_once() {
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let o = walls::OUTER_WALL;
    for (a, bb) in [([-o, -o / 2.0], [7115.0 + o, -o / 2.0]), ([-o, 3000.0 + o / 2.0], [7115.0 + o, 3000.0 + o / 2.0]), ([-o / 2.0, -o], [-o / 2.0, 3000.0 + o]), ([7115.0 + o / 2.0, -o], [7115.0 + o / 2.0, 3000.0 + o])] {
        walls::add_wall(&mut prj, level, a, bb, o).unwrap();
    }
    let inner = walls::add_wall(&mut prj, level, [4057.5, 0.0], [4057.5, 3000.0], 115.0).unwrap();
    walls::add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    walls::add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "IP1", "", PageKind::InstallationPlan(level)));
    let draw = |prj: &Project| {
        let an = Analysis::build(prj);
        let idx = crate::index::Index::build(prj);
        let mut rec = Swings::default();
        super::super::draw_page(&mut rec, prj, &idx, &an, prj.pages.len() - 1, &Opts::default());
        rec
    };
    let before = draw(&prj);
    assert!(before.1.iter().any(|t| t == "+WZ") && before.1.iter().any(|t| t == "+KU"));
    assert_eq!(before.2, 5, "five walls filled");
    assert_eq!(before.0, 0);
    walls::add_opening(&mut prj, level, inner, Opening::Door, Some(1000.0), None, None, crate::model::panel::Swing::LeftIn, true).unwrap();
    let after = draw(&prj);
    assert_eq!(after.0, 1, "the door between both rooms is drawn once");
    assert_eq!(after.2, 6, "the wall with the door in two pieces");
}

#[test]
fn a_room_chosen_on_a_level_of_walls_is_all_the_plan_shows() {
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    // Two rooms side by side, 4 m and 6 m wide, in walls of 300 mm.
    for (a, z) in [([0.0, 0.0], [10000.0, 0.0]), ([10000.0, 0.0], [10000.0, 4000.0]), ([10000.0, 4000.0], [0.0, 4000.0]), ([0.0, 4000.0], [0.0, 0.0]), ([4000.0, 0.0], [4000.0, 4000.0])] {
        walls::add_wall(&mut prj, level, a, z, 300.0).unwrap();
    }
    walls::add_space(&mut prj, level, "+KI1", Some([2000.0, 2000.0]), None, false).unwrap();
    walls::add_space(&mut prj, level, "+WZ", Some([7000.0, 2000.0]), None, false).unwrap();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "IP1", "Ground floor", PageKind::InstallationPlan(level)));
    let last = prj.pages.len() - 1;
    prj.pages[last].plan.rooms = vec!["+KI1".into()];
    prj.pages[last].plan.legend = false;
    let an = Analysis::build(&prj);
    let frame = crate::frame::of_page(&prj, last);
    let ar = arrange(&prj, &an, &prj.pages[last], level, &frame).ok().unwrap();
    // The page shows the room with its walls round it, not the room beside it.
    let (lo, hi) = (ar.map.plant(ar.area.0), ar.map.plant(ar.area.1));
    let (w, d) = ((hi[0] - lo[0]).abs(), (hi[1] - lo[1]).abs());
    assert!(w < 4800.0 && d < 4800.0, "{w} × {d} mm shown");
    let mut pts = Pts::default();
    super::draw_page(&mut pts, &prj, &an, &prj.pages[last], level, &frame, None);
    let (a, b) = ar.area;
    // (The caption under it is the last.)
    pts.0.pop();
    let out: Vec<&P> = pts.0.iter().filter(|q| !(q.x >= a.x - 0.01 && q.x <= b.x + 0.01 && q.y >= a.y - 0.01 && q.y <= b.y + 0.01)).collect();
    assert!(out.is_empty(), "{out:?} outside {a:?} {b:?}");
}

#[test]
fn a_facade_shows_the_devices_of_the_outdoor_area_in_front_of_it() {
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    // A room of 6 × 4 m in walls of 300 mm, a garden in front of its wall at z 0.
    for (a, z) in [([0.0, 0.0], [6000.0, 0.0]), ([6000.0, 0.0], [6000.0, 4000.0]), ([6000.0, 4000.0], [0.0, 4000.0]), ([0.0, 4000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 300.0).unwrap();
    }
    let wz = walls::add_space(&mut prj, level, "+WZ", Some([3000.0, 2000.0]), None, false).unwrap();
    walls::add_space(&mut prj, level, "+GA", None, Some(vec![[0.0, -3500.0], [6000.0, -3500.0], [6000.0, -200.0], [0.0, -200.0]]), true).unwrap();
    // A socket outlet of the room moved out into the garden, close to the wall: on the
    // facade of the room (R11.5).
    let id = installation::place(&mut prj, wz, "GEN.SOCKET-F-UP", [3000.0, 200.0]).expect("in the room");
    let (to, _) = installation::move_item(&mut prj, wz, id, [3000.0, -400.0]).expect("moved");
    assert_eq!(to, wz);
    assert!(panel::is_outside(prj.layout.enclosures[to].item(id).unwrap().face), "on the outside of the wall");
    prj.layout.enclosures[to].items.iter_mut().find(|i| i.id == id).unwrap().tag = "-XD95".into();
    let pid = prj.new_id();
    prj.pages.push(Page::new(pid, "IP1", "Ground floor", PageKind::InstallationPlan(level)));
    let last = prj.pages.len() - 1;
    let sides: Vec<_> = crate::model::FacadeSide::ALL
        .into_iter()
        .filter(|&side| {
            prj.pages[last].plan.projection = crate::model::PlanProjection::Facade(side);
            texts(&prj).0.iter().any(|x| x.1.contains("-XD95"))
        })
        .collect();
    assert_eq!(sides.len(), 1, "on the façade it is in front of: {sides:?}");
}

#[test]
fn a_facade_shows_only_the_rooms_and_levels_chosen() {
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [10000.0, 0.0]), ([10000.0, 0.0], [10000.0, 4000.0]), ([10000.0, 4000.0], [0.0, 4000.0]), ([0.0, 4000.0], [0.0, 0.0]), ([4000.0, 0.0], [4000.0, 4000.0])] {
        walls::add_wall(&mut prj, level, a, z, 300.0).unwrap();
    }
    walls::add_space(&mut prj, level, "+KI1", Some([2000.0, 2000.0]), None, false).unwrap();
    walls::add_space(&mut prj, level, "+WZ", Some([7000.0, 2000.0]), None, false).unwrap();
    let poses = panel::site_poses(&prj);
    let width = |el: &elevation::Elevation| { let (lo, hi) = panel::bounds(&el.walls.iter().flat_map(|(a, b)| [*a, *b]).collect::<Vec<_>>()); hi[0] - lo[0] };
    let name = prj.layout.buildings[b].levels[0].name.clone();
    let mut wide = Vec::new();
    for (rooms, levels) in [(vec![], vec![]), (vec!["+KI1".to_string()], vec![]), (vec![], vec![name.clone()]), (vec![], vec!["nowhere".to_string()])] {
        let el = elevation::facade_view(&prj, &poses, b, crate::model::FacadeSide::Front, &rooms, &levels);
        wide.push(if el.walls.is_empty() { 0.0 } else { width(&el) });
    }
    assert!(wide[0] > 9000.0, "the whole façade: {wide:?}");
    assert!(wide[1] > 3000.0 && wide[1] < 5000.0, "the kitchen alone: {wide:?}");
    assert!((wide[2] - wide[0]).abs() < 1.0, "the level chosen: all of it");
    assert_eq!(wide[3], 0.0, "a level of no rooms: nothing");
}

#[test]
fn a_wall_view_shows_the_installation_zones_when_asked() {
    let (mut prj, ri) = office_with_views();
    let e = &prj.layout.enclosures[ri];
    let it = e.items.iter().find(|i| i.tag == "-XD91").unwrap();
    let (room, face) = (e.name.clone(), panel::room_face_key(e, it.face));
    let level = e.level;
    let last = prj.pages.len() - 1;
    prj.pages[last].plan.projection = crate::model::PlanProjection::Wall { room: room.clone(), face: face.clone() };
    let poses = panel::site_poses(&prj);
    let el = elevation::wall_view(&prj, &poses, level, &room, &face).unwrap();
    // Above the floor and below the ceiling along the whole wall, beside its corners.
    let (len, h) = (el.walls[0].1[0], el.walls[0].1[1]);
    assert!(el.zones.iter().any(|(a, b)| a[1] > 140.0 && b[1] < 460.0 && b[0] - a[0] > len / 2.0), "{:?}", el.zones);
    assert!(el.zones.iter().any(|(a, b)| a[1] > h - 460.0 && b[1] < h - 140.0), "below the ceiling");
    assert!(el.zones.iter().any(|(a, b)| (a[0] - 100.0).abs() < 1.0 && (b[0] - 300.0).abs() < 1.0), "beside the corner");
    // Drawn only when switched on: dashed grey lines.
    let dashed = |prj: &Project| { let mut r = Rec::default(); let an = Analysis::build(prj); let idx = crate::index::Index::build(prj); super::super::draw_page(&mut r, prj, &idx, &an, last, &Opts::default()); r.dashed };
    let off = dashed(&prj);
    prj.pages[last].plan.zones = true;
    assert!(dashed(&prj) >= off + 4 * el.zones.len(), "four dashed sides of every zone");
}

#[test]
fn tags_at_walls_running_up_the_page_are_written_along_the_wall() {
    // R12.4: turned by 90° along the wall, beside the symbol (read from the right).
    // (The page cuts off what lies outside its drawing area: the angle goes through.)
    #[derive(Default)]
    struct Angles(Vec<(String, f32)>);
    impl Draw for Angles {
        fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
        fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
        fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
        fn text(&mut self, _: P, text: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {
            self.0.push((text.into(), 0.0));
        }
        fn styled_text(&mut self, _: P, text: &str, style: &TextStyle, _: Ink) {
            self.0.push((text.into(), style.angle));
        }
    }
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [4000.0, 0.0]), ([4000.0, 0.0], [4000.0, 4000.0]), ([4000.0, 4000.0], [0.0, 4000.0]), ([0.0, 4000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    let ri = walls::add_space(&mut prj, level, "+KI1", Some([2000.0, 2000.0]), None, false).unwrap();
    let id = installation::place(&mut prj, ri, "GEN.SOCKET-F-UP", [3900.0, 2000.0]).unwrap();
    prj.layout.enclosures[ri].items.iter_mut().find(|i| i.id == id).unwrap().tag = "-X2".into();
    let pid = prj.new_id();
    prj.pages.push(Page::new(pid, "IP1", "", PageKind::InstallationPlan(level)));
    let last = prj.pages.len() - 1;
    let an = Analysis::build(&prj);
    let frame = crate::frame::of_page(&prj, last);
    let mut d = Angles::default();
    super::draw_page(&mut d, &prj, &an, &prj.pages[last], level, &frame, None);
    assert_eq!(d.0.iter().find(|t| t.0 == "-X2").map(|t| t.1), Some(90.0), "{:?}", d.0);
}

#[test]
fn tags_of_stacked_symbols_go_beside_them_along_the_wall() {
    // Two sockets one in front of the other on a wall running up the page: the solver
    // gives each tag a place of its own beside its symbol, turned along the wall (R12.4).
    let (size, sym) = ((6.0, 2.0), 2.0);
    let c = p(50.0, 50.0);
    let front = p(c.x + 2.0 * sym, c.y);
    let symbols = [(p(c.x - sym, c.y - sym), p(c.x + sym, c.y + sym)), (p(front.x - sym, front.y - sym), p(front.x + sym, front.y + sym))];
    let spots: Vec<Vec<labels::Spot>> = [c, front]
        .iter()
        .enumerate()
        .map(|(i, &q)| {
            tag_places(q, Some(p(1.0, 0.0)), sym, size)
                .iter()
                .enumerate()
                .map(|(rank, &(at, h, a))| {
                    let rect = tag_rect(at, h, a, size);
                    labels::Spot { rect: ([rect.0.x, rect.0.y], [rect.1.x, rect.1.y]), energy: labels::energy(([rect.0.x, rect.0.y], [rect.1.x, rect.1.y]), rank, &[], &symbols.map(|s| ([s.0.x, s.0.y], [s.1.x, s.1.y])), i, &[]) }
                })
                .collect()
        })
        .collect();
    let pick = labels::solve(&spots);
    let r: Vec<_> = pick.iter().enumerate().map(|(i, &k)| spots[i][k].rect).collect();
    assert!(!labels::overlap(r[0], r[1]), "{r:?}");
    for (i, rr) in r.iter().enumerate() {
        for s in &symbols {
            assert!(!labels::overlap(*rr, ([s.0.x, s.0.y], [s.1.x, s.1.y])), "tag {i} on a symbol: {rr:?}");
        }
    }
}

#[test]
fn no_tag_is_written_into_a_wall() {
    #[derive(Default)]
    struct Texts(Vec<(P, String)>);
    impl Draw for Texts {
        fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
        fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
        fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
        fn text(&mut self, at: P, text: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {
            self.0.push((at, text.into()));
        }
        fn styled_text(&mut self, at: P, text: &str, _: &TextStyle, _: Ink) {
            self.0.push((at, text.into()));
        }
    }
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [3000.0, 0.0]), ([3000.0, 0.0], [3000.0, 3000.0]), ([3000.0, 3000.0], [0.0, 3000.0]), ([0.0, 3000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 365.0).unwrap();
    }
    let ri = walls::add_space(&mut prj, level, "+KI1", Some([1500.0, 1500.0]), None, false).unwrap();
    // A switch above a socket outlet (a stack) and a socket in a corner.
    let mut tags = Vec::new();
    for (k, (part, at, h)) in [("GEN.SOCKET-F-UP", [1500.0, 200.0], 300.0), ("GEN.SW-ONOFF-UP", [1500.0, 200.0], 1050.0), ("GEN.SOCKET-F-UP", [2700.0, 300.0], 300.0)].into_iter().enumerate() {
        let id = installation::place_at(&mut prj, ri, part, at, Some(h)).unwrap();
        let tag = format!("-X{}", k + 1);
        prj.layout.enclosures[ri].items.iter_mut().find(|i| i.id == id).unwrap().tag = tag.clone();
        tags.push(tag);
    }
    let pid = prj.new_id();
    prj.pages.push(Page::new(pid, "IP1", "", PageKind::InstallationPlan(level)));
    let last = prj.pages.len() - 1;
    prj.pages[last].scale = 20.0;
    let an = Analysis::build(&prj);
    let frame = crate::frame::of_page(&prj, last);
    let ar = arrange(&prj, &an, &prj.pages[last], level, &frame).ok().unwrap();
    let boxes = wall_boxes(&prj, &ar.level.walls, ar.building, &ar.rooms, &ar.poses, &ar.map);
    let mut d = Texts::default();
    super::draw_page(&mut d, &prj, &an, &prj.pages[last], level, &frame, None);
    for t in &tags {
        let (q, _) = d.0.iter().find(|x| &x.1 == t).unwrap_or_else(|| panic!("{t} drawn: {:?}", d.0));
        assert!(!boxes.iter().any(|(a, b)| q.x > a.x + 0.1 && q.x < b.x - 0.1 && q.y > a.y + 0.1 && q.y < b.y - 0.1), "{t} at {q:?} in a wall");
    }
}

#[test]
fn room_names_keep_off_the_symbols_and_tags_off_the_names() {
    #[derive(Default)]
    struct Texts(Vec<(P, String)>);
    impl Draw for Texts {
        fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
        fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
        fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
        fn text(&mut self, at: P, text: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {
            self.0.push((at, text.into()));
        }
        fn styled_text(&mut self, at: P, text: &str, _: &TextStyle, _: Ink) {
            self.0.push((at, text.into()));
        }
    }
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [3000.0, 0.0]), ([3000.0, 0.0], [3000.0, 3000.0]), ([3000.0, 3000.0], [0.0, 3000.0]), ([0.0, 3000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    let ri = walls::add_space(&mut prj, level, "+KI1", Some([1500.0, 1500.0]), None, false).unwrap();
    // A ceiling light right in the middle of the room.
    let id = installation::place(&mut prj, ri, "GEN.LAMP-CEILING-LED", [1500.0, 1500.0]).unwrap();
    prj.layout.enclosures[ri].items.iter_mut().find(|i| i.id == id).unwrap().tag = "-E1".into();
    let pid = prj.new_id();
    prj.pages.push(Page::new(pid, "IP1", "", PageKind::InstallationPlan(level)));
    let last = prj.pages.len() - 1;
    prj.pages[last].scale = 20.0;
    let an = Analysis::build(&prj);
    let frame = crate::frame::of_page(&prj, last);
    let ar = arrange(&prj, &an, &prj.pages[last], level, &frame).ok().unwrap();
    let light = ar.map.at(ar.items[0].at);
    let mut d = Texts::default();
    super::draw_page(&mut d, &prj, &an, &prj.pages[last], level, &frame, None);
    let (name, _) = d.0.iter().find(|t| t.1 == "+KI1").unwrap();
    let (tag, _) = d.0.iter().find(|t| t.1 == "-E1").unwrap();
    let sym = symbol_radius(&prj.pages[last]);
    assert!(name.dist(light) > sym + 1.0, "the name off the light: {name:?} {light:?}");
    assert!(name.dist(*tag) > 1.5, "the tag off the name: {name:?} {tag:?}");
}

#[test]
fn the_outer_walls_of_a_building_are_there_to_choose_a_facade_from() {
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [6000.0, 0.0]), ([6000.0, 0.0], [6000.0, 4000.0]), ([6000.0, 4000.0], [0.0, 4000.0]), ([0.0, 4000.0], [0.0, 0.0]), ([3000.0, 0.0], [3000.0, 4000.0])] {
        walls::add_wall(&mut prj, level, a, z, 300.0).unwrap();
    }
    walls::add_space(&mut prj, level, "+A", Some([1500.0, 2000.0]), None, false).unwrap();
    walls::add_space(&mut prj, level, "+B", Some([4500.0, 2000.0]), None, false).unwrap();
    let faces = facade_faces(&prj, b);
    // Every side, the long ones made of the walls of both rooms; no inner wall.
    for side in crate::model::FacadeSide::ALL {
        assert!(faces.iter().any(|f| f.0 == side), "{side:?}");
    }
    assert_eq!(faces.len(), 6, "{faces:?}");
    // Up to the height of the rooms.
    assert!(faces.iter().all(|f| f.1[2][1] > 2000.0));
}

#[test]
fn the_dimension_plan_measures_walls_openings_and_rooms() {
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let o = walls::OUTER_WALL;
    let mut outer = Vec::new();
    for (a, bb) in [([-o, -o / 2.0], [7115.0 + o, -o / 2.0]), ([-o, 3000.0 + o / 2.0], [7115.0 + o, 3000.0 + o / 2.0]), ([-o / 2.0, -o], [-o / 2.0, 3000.0 + o]), ([7115.0 + o / 2.0, -o], [7115.0 + o / 2.0, 3000.0 + o])] {
        outer.push(walls::add_wall(&mut prj, level, a, bb, o).unwrap());
    }
    walls::add_wall(&mut prj, level, [4057.5, 0.0], [4057.5, 3000.0], 115.0).unwrap();
    walls::add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    walls::add_space(&mut prj, level, "+KU", Some([5000.0, 1500.0]), None, false).unwrap();
    // A window 1000 mm wide, 1000 mm from the start of the front wall's axis.
    walls::add_opening(&mut prj, level, outer[0], Opening::Window, Some(1000.0), Some((1000.0, 1200.0)), None, crate::model::panel::Swing::LeftIn, true).unwrap();
    let id = prj.new_id();
    let mut page = Page::new(id, "IP1", "", PageKind::InstallationPlan(level));
    page.plan.projection = crate::model::PlanProjection::Dimensions;
    prj.pages.push(page);
    let rec = draw(&prj);
    let has = |t: &str| rec.texts.iter().any(|x| x == t);
    // The whole length of the outer walls along their axes.
    let long = format!("{:.0}", 7115.0 + 2.0 * o);
    assert!(has(&long), "{:?}", rec.texts);
    // The window in the chain of its wall: before it, it and after it.
    let w = prj.layout.buildings[b].levels[0].walls.iter().find(|w| w.id == outer[0]).unwrap();
    let win = w.openings.iter().find(|x| x.opening == Opening::Window).unwrap();
    assert!(has(&format!("{:.0}", win.at)) && has(&format!("{:.0}", win.width)), "{:?}", rec.texts);
    // The clear widths of the rooms and their areas.
    assert!(has("3000") && has("4000"), "{:?}", rec.texts);
    assert!(has("+WZ") && rec.texts.iter().any(|t| t.ends_with(" m²")), "{:?}", rec.texts);
    assert!(rec.texts.iter().any(|t| t.contains(&tr("Dimension plan").to_string())), "caption");
    // No device tags or legend.
    assert_eq!(rec.links.len(), 0);
    // The view by its key.
    assert_eq!(crate::model::PlanProjection::from_key("dimensions"), Some(crate::model::PlanProjection::Dimensions));
}

#[test]
fn dimension_texts_read_from_left_or_from_below() {
    use super::dimensions::reading_angle;
    assert!(reading_angle(p(0.0, 0.0), p(10.0, 0.0)).abs() < 0.01);
    assert!(reading_angle(p(10.0, 0.0), p(0.0, 0.0)).abs() < 0.01);
    assert!((reading_angle(p(0.0, 10.0), p(0.0, 0.0)) - 90.0).abs() < 0.01);
    assert!((reading_angle(p(0.0, 0.0), p(0.0, 10.0)) - 90.0).abs() < 0.01);
    assert!((reading_angle(p(0.0, 0.0), p(10.0, -10.0)) - 45.0).abs() < 0.01);
}

#[test]
fn outdoor_areas_of_the_site_show_only_at_buildings_near_them() {
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [4000.0, 0.0]), ([4000.0, 0.0], [4000.0, 3000.0]), ([4000.0, 3000.0], [0.0, 3000.0]), ([0.0, 3000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    walls::add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    // A garden right behind it and a terrace far away (site areas).
    walls::add_space(&mut prj, level, "+GA", None, Some(vec![[0.0, -3000.0], [4000.0, -3000.0], [4000.0, -500.0], [0.0, -500.0]]), true).unwrap();
    walls::add_space(&mut prj, level, "+TE", None, Some(vec![[30000.0, 0.0], [34000.0, 0.0], [34000.0, 3000.0], [30000.0, 3000.0]]), true).unwrap();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "IP1", "", PageKind::InstallationPlan(level)));
    let rec = draw(&prj);
    assert!(rec.texts.iter().any(|t| t == "+GA"), "{:?}", rec.texts);
    assert!(!rec.texts.iter().any(|t| t == "+TE"), "{:?}", rec.texts);
}

#[test]
fn a_dimension_plan_page_writes_the_angles_of_slanted_walls() {
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [6000.0, 0.0]), ([6000.0, 0.0], [6000.0, 3000.0]), ([6000.0, 3000.0], [2000.0, 5000.0]), ([2000.0, 5000.0], [0.0, 5000.0]), ([0.0, 5000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    walls::add_space(&mut prj, level, "+WZ", Some([2000.0, 2000.0]), None, false).unwrap();
    // A page type of its own (R10.1).
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "BP1", "", PageKind::DimensionPlan(level)));
    assert_eq!(PageKind::DimensionPlan(level).plan_level(), Some(level));
    let rec = draw(&prj);
    // The two corners of the slanted wall (R10.2; 90° + 26.6° and 180° − 26.6°), not the
    // right angles.
    assert!(rec.texts.iter().any(|t| t == "117°") && rec.texts.iter().any(|t| t == "153°"), "{:?}", rec.texts);
    assert!(!rec.texts.iter().any(|t| t == "90°"), "{:?}", rec.texts);
    assert!(rec.texts.iter().any(|t| t.contains(&tr("Dimension plan").to_string())), "caption");
}

#[test]
fn plan_pages_are_described_from_what_they_show() {
    use crate::model::{PlanProjection, PlanView};
    let prj = office_with_circuit();
    let ri = prj.layout.enclosures.iter().position(|e| e.is_room()).expect("room");
    let level = prj.layout.enclosures[ri].level;
    let (b, l) = prj.layout.buildings.iter().find_map(|b| b.levels.iter().find(|l| l.id == level).map(|l| (b.name.clone(), l.name.clone()))).unwrap();
    let mut plan = PlanView::default();
    let installation = page_description(&prj.layout, PageKind::InstallationPlan(level), &plan).unwrap();
    assert!(installation.contains(&b) && installation.contains(&l), "{installation}");
    // Another view, another kind, rooms chosen: another description (R10.11).
    plan.projection = PlanProjection::Ceiling;
    let ceiling = page_description(&prj.layout, PageKind::InstallationPlan(level), &plan).unwrap();
    assert_ne!(ceiling, installation);
    let dims = page_description(&prj.layout, PageKind::DimensionPlan(level), &PlanView::default()).unwrap();
    assert!(dims.starts_with(&tr_fmt!("Dimension plan {}", "").trim().to_string()), "{dims}");
    plan.rooms = vec![prj.layout.enclosures[ri].name.clone()];
    assert!(page_description(&prj.layout, PageKind::InstallationPlan(level), &plan).unwrap().contains(&prj.layout.enclosures[ri].name));
    assert_eq!(page_description(&prj.layout, PageKind::Schematic, &plan), None);
}

#[test]
fn a_plan_page_may_show_only_an_outdoor_area_far_from_the_building() {
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [4000.0, 0.0]), ([4000.0, 0.0], [4000.0, 4000.0]), ([4000.0, 4000.0], [0.0, 4000.0]), ([0.0, 4000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    walls::add_space(&mut prj, level, "+KI1", Some([2000.0, 2000.0]), None, false).unwrap();
    // A garden 20 m away: not on the plan of the level, but on a page of it alone (R10.10).
    walls::add_space(&mut prj, level, "+GA", None, Some(vec![[24000.0, 0.0], [30000.0, 0.0], [30000.0, 5000.0], [24000.0, 5000.0]]), true).unwrap();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "IP1", "", PageKind::InstallationPlan(level)));
    assert!(!draw(&prj).texts.iter().any(|t| t == "+GA"), "far away: not on the plan of the level");
    let last = prj.pages.len() - 1;
    prj.pages[last].plan.rooms = vec!["+GA".into()];
    let rec = draw(&prj);
    assert!(rec.texts.iter().any(|t| t == "+GA"), "{:?}", rec.texts);
}

#[test]
fn a_dimension_plan_shows_a_wall_or_a_facade_with_its_dimensions() {
    use crate::model::{FacadeSide, PlanProjection};
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let mut front = 0;
    for (k, (a, z)) in [([0.0, 0.0], [5000.0, 0.0]), ([5000.0, 0.0], [5000.0, 4000.0]), ([5000.0, 4000.0], [0.0, 4000.0]), ([0.0, 4000.0], [0.0, 0.0])].into_iter().enumerate() {
        let id = walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
        if k == 0 {
            front = id;
        }
    }
    let ri = walls::add_space(&mut prj, level, "+WZ", Some([2500.0, 2000.0]), None, false).unwrap();
    walls::add_opening(&mut prj, level, front, Opening::Window, Some(1000.0), Some((1250.0, 1000.0)), Some(900.0), panel::Swing::LeftIn, false).unwrap();
    let id = installation::place(&mut prj, ri, "GEN.SOCKET-F-UP", [3500.0, 200.0]).unwrap();
    prj.layout.enclosures[ri].items.iter_mut().find(|i| i.id == id).unwrap().tag = "-XD1".into();
    let pid = prj.new_id();
    prj.pages.push(Page::new(pid, "BP1", "", PageKind::DimensionPlan(level)));
    let e = &prj.layout.enclosures[ri];
    let face = (0..4).map(Face::Wall).find(|&f| e.items.iter().any(|i| i.face == f && i.opening == Opening::Window)).unwrap();
    let wall = PlanProjection::Wall { room: e.name.clone(), face: panel::room_face_key(e, face) };
    let last = prj.pages.len() - 1;
    prj.pages[last].plan.projection = wall;
    let t = texts(&prj);
    let has = |t: &Texts, s: &str| t.0.iter().any(|x| x.1 == s);
    // The window 1250 wide and 1000 high on a sill of 900 (R11.1), no devices.
    assert!(has(&t, "1250") && has(&t, "1000") && has(&t, "900"), "{:?}", t.0);
    assert!(!t.0.iter().any(|x| x.1.contains("-XD1")), "no devices on a dimension plan");
    assert!(t.0.iter().any(|x| x.1.contains(&tr("Dimension plan").to_string())), "caption");
    // A façade too: the side with the window.
    let window_seen = FacadeSide::ALL.into_iter().any(|side| {
        prj.pages[last].plan.projection = PlanProjection::Facade(side);
        has(&texts(&prj), "1250")
    });
    assert!(window_seen);
}

#[test]
fn the_picture_to_choose_a_facade_from_has_no_gap_at_a_slanted_wall() {
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+GH").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let mut front = 0;
    for (k, (a, z)) in [([0.0, 0.0], [5000.0, 0.0]), ([5000.0, 0.0], [5000.0, 2500.0]), ([5000.0, 2500.0], [2000.0, 4000.0]), ([2000.0, 4000.0], [0.0, 4000.0]), ([0.0, 4000.0], [0.0, 0.0])].into_iter().enumerate() {
        let id = walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
        if k == 0 {
            front = id;
        }
    }
    walls::add_space(&mut prj, level, "+GH", Some([2000.0, 2000.0]), None, false).unwrap();
    walls::add_opening(&mut prj, level, front, Opening::Window, Some(1000.0), Some((1000.0, 1000.0)), Some(900.0), panel::Swing::LeftIn, false).unwrap();
    let pic = elevation::facade_picture(&prj, b);
    // Five walls, the slanted one too (R11.7), a window in one of them and a roof.
    assert_eq!(pic.faces.len(), 5, "{:?}", pic.faces);
    assert_eq!(pic.openings.len(), 1);
    let (k, q) = pic.openings[0];
    let f = pic.faces[k].1;
    let lo = f.iter().map(|c| c[1]).fold(f32::MAX, f32::min);
    let (y0, y1) = (q.iter().map(|c| c[1]).fold(f32::MAX, f32::min), q.iter().map(|c| c[1]).fold(f32::MIN, f32::max));
    assert!((y0 - lo - 900.0).abs() < 2.0 && (y1 - y0 - 1000.0).abs() < 2.0, "sill 900, 1000 high: {q:?}");
    assert_eq!(pic.roofs.len(), 1);
    // The façade pages show each wall, the slanted one too, on the side it belongs to in
    // the picture: five walls on the four sides.
    let poses = panel::site_poses(&prj);
    for s in crate::model::FacadeSide::ALL {
        let el = elevation::facade_view(&prj, &poses, b, s, &[], &[]);
        let page = el.walls.iter().map(|w| w.1[0]).fold(f32::MIN, f32::max) - el.walls.iter().map(|w| w.0[0]).fold(f32::MAX, f32::min);
        let right = s.axes().1;
        let along: Vec<f32> = pic.faces.iter().filter(|(f, _)| *f == s).flat_map(|(_, c)| c.iter().map(|q| q[0] * right[0] + q[2] * right[1])).collect();
        let pictured = along.iter().fold(f32::MIN, |a, &b| a.max(b)) - along.iter().fold(f32::MAX, |a, &b| a.min(b));
        assert!((page - pictured).abs() < 300.0, "{s:?}: {page} wide on the page, {pictured} in the picture");
    }
}

#[test]
fn a_symbol_on_a_slanted_wall_turns_with_it() {
    // R16.16: the same socket on a wall facing straight up and on one turned by 30°: its
    // points turned by 30° about its connection point.
    let prj = Project::default();
    let draw = |up: P| {
        let mut pts = Pts::default();
        symbol(&mut pts, &prj, "inst_socket", p(0.0, 0.0), Some(up), Ink::Line);
        pts.0
    };
    let (s, c) = 30f32.to_radians().sin_cos();
    let straight = draw(p(0.0, -1.0));
    let turned = draw(p(s, -c));
    assert_eq!(straight.len(), turned.len());
    assert!(!straight.is_empty());
    for (a, b) in straight.iter().zip(&turned) {
        let r = p(c * a.x - s * a.y, s * a.x + c * a.y);
        assert!((r.x - b.x).abs() < 1e-3 && (r.y - b.y).abs() < 1e-3, "{a:?} → {b:?}, not {r:?}");
    }
}

#[test]
fn the_facade_of_an_outer_wall_is_drawn_on_the_plan() {
    // R15.25: a facade adds its outer line (and its free ends) to the page.
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let t = 365.0;
    let front = panel::walls::add_wall(&mut prj, level, [0.0, 0.0], [5000.0, 0.0], t).unwrap();
    panel::walls::add_wall(&mut prj, level, [5000.0, 0.0], [5000.0, 4000.0], t).unwrap();
    panel::walls::add_wall(&mut prj, level, [5000.0, 4000.0], [0.0, 4000.0], t).unwrap();
    panel::walls::add_wall(&mut prj, level, [0.0, 4000.0], [0.0, 0.0], t).unwrap();
    panel::walls::add_space(&mut prj, level, "+WZ", Some([2500.0, 2000.0]), None, false).unwrap();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "IP1", "Ground floor", PageKind::InstallationPlan(level)));
    let before = draw(&prj).lines;
    panel::walls::set_facade(&mut prj, level, front, panel::walls::FACADE).unwrap();
    // Its outer line and both free ends.
    assert_eq!(draw(&prj).lines, before + 3);
}

#[test]
fn a_building_plan_shows_of_the_grounds_only_the_devices_at_the_building() {
    // R20.10: an outdoor area of the grounds is not drawn on the plan of a building, only
    // its devices at the building; ticking the area switches them on and off.
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [4000.0, 0.0]), ([4000.0, 0.0], [4000.0, 3000.0]), ([4000.0, 3000.0], [0.0, 3000.0]), ([0.0, 3000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    walls::add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    walls::add_space(&mut prj, level, "+GA", None, Some(vec![[0.0, -5000.0], [4000.0, -5000.0], [4000.0, -500.0], [0.0, -500.0]]), true).unwrap();
    walls::grounds::rooms_into_grounds(&mut prj).unwrap();
    let room = |prj: &Project, n: &str| prj.layout.enclosures.iter().position(|e| e.is_room() && e.name == n).unwrap();
    let (wz, ga) = (room(&prj, "+WZ"), room(&prj, "+GA"));
    assert_ne!(prj.layout.enclosures[ga].level, level, "on the grounds");
    // A socket outlet on the outside of the wall to the garden, one far out in the garden.
    let out = installation::place(&mut prj, wz, "GEN.SOCKET-F-UP", [2000.0, -300.0]).unwrap();
    assert!(panel::is_outside(prj.layout.enclosures[wz].item(out).unwrap().face));
    let far = installation::place(&mut prj, ga, "GEN.SOCKET-F-UP", [2000.0, -4700.0]).unwrap();
    for (ri, id, tag) in [(wz, out, "-XD1"), (ga, far, "-XD9")] {
        prj.layout.enclosures[ri].items.iter_mut().find(|i| i.id == id).unwrap().tag = tag.into();
    }
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "IP1", "", PageKind::InstallationPlan(level)));
    let has = |t: &Texts, s: &str| t.0.iter().any(|x| x.1.contains(s));
    let t = texts(&prj);
    assert!(!t.0.iter().any(|x| x.1 == "+GA"), "the area itself is not drawn: {:?}", t.0);
    assert!(has(&t, "-XD1") && !has(&t, "-XD9"), "{:?}", t.0);
    let last = prj.pages.len() - 1;
    prj.pages[last].plan.rooms = vec!["+WZ".into()];
    assert!(!has(&texts(&prj), "-XD1"), "the garden not ticked: off");
    prj.pages[last].plan.rooms = vec!["+WZ".into(), "+GA".into()];
    assert!(has(&texts(&prj), "-XD1"), "ticked: on");
}

#[test]
fn the_grounds_show_the_floor_plans_of_the_buildings_ticked() {
    // R21.1: a page of the grounds draws the walls and rooms of the levels of the
    // buildings named in its levels, fitted onto it; none named: the grounds alone.
    use crate::panel::walls;
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+H1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    for (a, z) in [([0.0, 0.0], [4000.0, 0.0]), ([4000.0, 0.0], [4000.0, 3000.0]), ([4000.0, 3000.0], [0.0, 3000.0]), ([0.0, 3000.0], [0.0, 0.0])] {
        walls::add_wall(&mut prj, level, a, z, 240.0).unwrap();
    }
    walls::add_space(&mut prj, level, "+WZ", Some([2000.0, 1500.0]), None, false).unwrap();
    walls::add_space(&mut prj, level, "+GA", None, Some(vec![[0.0, -5000.0], [4000.0, -5000.0], [4000.0, -500.0], [0.0, -500.0]]), true).unwrap();
    walls::grounds::rooms_into_grounds(&mut prj).unwrap();
    let grounds = panel::buildings::grounds_level(&prj.layout).expect("the grounds");
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "IP1", "", PageKind::InstallationPlan(grounds)));
    let alone = draw(&prj);
    let last = prj.pages.len() - 1;
    let label = panel::buildings::level_label(&prj.layout.buildings[b], &prj.layout.buildings[b].levels[0], " ");
    prj.pages[last].plan.levels = vec![label];
    let with = draw(&prj);
    assert!(with.fills > alone.fills + 3, "the walls of the house drawn too: {} {}", with.fills, alone.fills);
    // Fitted onto the page with the house.
    let an = Analysis::build(&prj);
    let map = page_map(&prj, &an, last).unwrap();
    prj.pages[last].plan.levels.clear();
    let map0 = page_map(&prj, &an, last).unwrap();
    assert!(map.n > map0.n, "the drawing grows by the house: 1:{} 1:{}", map.n, map0.n);
    // On the plan of the house the choice means nothing.
    let lb = panel::buildings::level_label(&prj.layout.buildings[b], &prj.layout.buildings[b].levels[0], " ");
    let h = &prj.layout.buildings[b];
    assert!(levels_with_grounds(&prj.layout, h, &PlanView { levels: vec![lb], ..Default::default() }).is_empty());
}
