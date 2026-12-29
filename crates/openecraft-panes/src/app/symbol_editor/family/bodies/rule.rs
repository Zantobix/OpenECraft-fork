//! What a body is to the variant shown and how it is drawn after the rule of the symbol editor
//! (building block B19, reviews R58.12, R58.15), and what deleting it does there (R58.16).
use super::*;

/// Whether body `b` is one the value or variant row `row` edits changes without having it
/// (review R38.10; review P21: a variant as a value, the one rule of what is changed against
/// what is inherited): to be chosen on the drawing area and marked as changed. A variant of
/// the number changes by repeating, which is no change of the body.
pub fn changed_body(b: &Body, row: &Row) -> bool {
    match row {
        Row::Option(k) => !k.starts_with(lay::COUNT_ABOVE) && changed_by(b, k) && !own_body(b, row),
        Row::Variant(v) => v.parse::<u32>().is_err() && changed_by(b, v) && !mentions(&b.when, v),
        Row::Family | Row::Base => false,
    }
}

/// The bodies of family `key` (indices in [`layered`]) changed against those of its base
/// family it takes over (review P21: green as what a value changes, with the one rule
/// `openecraft_parts::inherit::changed`); none for a family without a base or with a list of
/// its own.
pub fn changed_in_family(prj: &Project, key: &str) -> Vec<usize> {
    let Some(f) = families::get(prj, key).filter(|f| !f.parent.is_empty() && f.parent != key) else { return Vec::new() };
    let list = layered(prj, key);
    let base = layered_as(prj, key, families::bodies_of(prj, &f.parent));
    let keys = openecraft_parts::inherit::changed(&base, &list, |b| families::body_id(b).to_string());
    list.iter().enumerate().filter(|(_, b)| keys.iter().any(|k| k == families::body_id(b))).map(|(i, _)| i).collect()
}

/// What a value does to a body (review R60.9, R60.10: the effect of a value is everything it adds,
/// changes or hides, by a layer, a condition, a group or a rule alike).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Added,
    Changed,
    Hidden,
}

/// What the values `with` do to body `b` against `without`: drawn with them only (added), drawn
/// otherwise (changed: colour, place, size, how it moves or grows; not how often it repeats,
/// review R42.2) or no longer drawn (hidden). The one count of the card, the structure and the colours.
pub fn effect(b: &Body, (with, without): (&openecraft_parts::bodies::Values, &openecraft_parts::bodies::Values)) -> Effect {
    use openecraft_parts::bodies::present;
    let numbers = |v: &openecraft_parts::bodies::Values| -> Vec<Option<f64>> { [&b.raise, &b.shift, &b.grow].into_iter().chain(b.steps.iter()).flat_map(|e| e.split(';').map(|x| openecraft_parts::expr::number(x, v)).collect::<Vec<_>>()).collect() };
    match (present(b, with), present(b, without)) {
        (true, false) => Effect::Added,
        (false, true) => Effect::Hidden,
        (true, true) if b.applied(with) != b.applied(without) || numbers(with) != numbers(without) => Effect::Changed,
        _ => Effect::None,
    }
}

/// The values of family `key` seen with `(look, shown)` with and without value `k` (a variant of
/// the number: without it, one piece; empty: the values shown against those of the base form).
pub fn with_and_without(prj: &Project, key: &str, (look, shown): (&str, &[String]), k: &str) -> (openecraft_parts::bodies::Values, openecraft_parts::bodies::Values) {
    let without: Vec<String> = shown.iter().filter(|x| !k.is_empty() && *x != k).cloned().collect();
    let with: Vec<String> = shown.iter().cloned().chain((!k.is_empty() && !shown.iter().any(|x| x == k)).then(|| k.to_string())).collect();
    let base_look = if look.parse::<u32>().is_ok() && k.is_empty() { "1" } else { look };
    (values_for(prj, key, look, &with), values_for(prj, key, base_look, &without))
}

/// What value `k` of family `key` does to each of its bodies ([`layered`]) seen with `(look,
/// shown)`; `k` empty: what the values shown do against the base form.
pub fn effects(prj: &Project, key: &str, (look, shown): (&str, &[String]), k: &str) -> Vec<Effect> {
    let (with, without) = with_and_without(prj, key, (look, shown), k);
    layered(prj, key).iter().map(|b| effect(b, (&with, &without))).collect()
}

/// Whether body `b` of family `key` is there only in what row `row` edits (review R60.6, B3.12,
/// U1: the one rule of deleting): in the base form always; with a value only while it is chosen,
/// whatever else is (by its own condition, its group's or a rule); in a variant in no other
/// variant. Deleted there it is deleted; any other is only hidden there.
pub fn only_here(prj: &Project, key: &str, b: &Body, row: &Row) -> bool {
    use openecraft_parts::bodies::present;
    let options: Vec<String> = families::options(prj, key).into_iter().map(|(_, o)| o.key).collect();
    // Without the value: none of the others, or one of them alone (a body of `v||w` holds with w).
    let elsewhere = |look: &str, but: &str| std::iter::once(None).chain(options.iter().filter(|o| *o != but).map(Some)).any(|o| present(b, &values_for(prj, key, look, &o.cloned().into_iter().collect::<Vec<_>>())));
    let variants = families::variants(prj, key);
    match row {
        Row::Option(k) => present(b, &values_for(prj, key, "", std::slice::from_ref(k))) && !elsewhere("", k),
        Row::Variant(v) if variants.iter().any(|(_, x)| &x.key == v) => (present(b, &values_for(prj, key, v, &[])) || elsewhere(v, "")) && variants.iter().filter(|(_, x)| &x.key != v).all(|(_, x)| !elsewhere(&x.key, "")),
        Row::Variant(v) => mentions(&b.when, v) && !b.when.iter().any(|t| t.split('|').any(|x| x.trim_start_matches('!') != v.as_str())),
        Row::Family | Row::Base => true,
    }
}

/// The bodies of family `key` a 3D view of row `row` with `(look, shown)` draws as the row's own
/// (`.0`, what the value edited adds) and as changed (`.1`, green): what the value edited changes,
/// in the base form what the values shown change, and what the family changed of its base on what
/// is drawn as its own (review P21, R60.2, R60.9).
pub fn row_effects(prj: &Project, key: &str, (look, shown): (&str, &[String]), row: &Row) -> (Vec<usize>, Vec<usize>) {
    let effects = match row {
        Row::Option(k) if !k.starts_with(lay::COUNT_ABOVE) => effects(prj, key, (look, shown), k),
        // A variant changes as a value does (R60.5): against what it inherits, itself left out.
        Row::Variant(v) if v.parse::<u32>().is_err() => {
            let with = values_for(prj, key, v, shown);
            let mut without = with.clone();
            without.remove(v.as_str());
            layered(prj, key).iter().map(|b| effect(b, (&with, &without))).collect()
        }
        // In the base form what the values shown add or change is green (R60.2): nothing there is inherited.
        Row::Family | Row::Base => effects(prj, key, (look, shown), "").into_iter().map(|e| if matches!(e, Effect::Changed | Effect::Added) { Effect::Changed } else { Effect::None }).collect(),
        _ => Vec::new(),
    };
    let of = |want: Effect| effects.iter().enumerate().filter(|(_, e)| **e == want).map(|(i, _)| i).collect::<Vec<_>>();
    let added = of(Effect::Added);
    let list = layered(prj, key);
    let family = changed_in_family(prj, key).into_iter().filter(|i| added.contains(i) || list.get(*i).is_some_and(|b| own_body(b, row)));
    let mut changed = of(Effect::Changed);
    changed.extend(family.filter(|i| !changed.contains(i)).collect::<Vec<_>>());
    (added, changed)
}

/// What body `b` is to the variant shown while row `row` is edited (B19).
pub fn body_state(b: &Body, row: &Row) -> marks::State {
    state_in(b, row, (false, false))
}

/// [`body_state`] of a body the row's value adds (`added`) or changes (`changed`) as [`row_effects`]
/// finds it (review P21: green wherever something is changed against what is inherited).
/// In the base form nothing is inherited (review R60.3): what the values shown add is green, the
/// rest its own.
pub fn state_in(b: &Body, row: &Row, (added, changed): (bool, bool)) -> marks::State {
    let own = own_body(b, row) || added || matches!(row, Row::Base | Row::Family);
    [(changed_body(b, row) || changed, marks::State::Changed), (own, marks::State::Own)].into_iter().find(|(c, _)| *c).map_or(marks::State::Inherited, |(_, s)| s)
}

/// Body `b` in the colour of `mark` (its changes of colour left out; those of its place
/// and size stay, review R39.9).
pub(super) fn marked_as(b: &mut Body, mark: Mark) {
    b.color = mark.key();
    b.changes.iter_mut().for_each(|c| c.color = None);
}

/// `bodies` as a 3D view of row `row` draws them – the same rule on the drawing area and in the
/// preview (B19): with `marks` those the value edited changes green, the others in their own
/// colours, inherited too (review R58.12); the one `chosen` in [`CHOSEN`]. No colour of a body is
/// taken for a mark ([`free_colour`]).
pub fn tinted(bodies: &[Body], row: &Row, chosen: Option<usize>, marks: Option<Preview>) -> Vec<Body> {
    tinted_in(bodies, row, chosen, marks, (&[], &[]))
}

/// [`tinted`] with the bodies at `(added, changed)` as [`row_effects`] finds them (P21).
pub fn tinted_in(bodies: &[Body], row: &Row, chosen: Option<usize>, marks: Option<Preview>, (added, changed): (&[usize], &[usize])) -> Vec<Body> {
    bodies
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let mut b = b.clone();
            b.color = free_colour(b.color);
            b.changes.iter_mut().for_each(|c| c.color = c.color.map(free_colour));
            if Some(i) == chosen {
                b.color = CHOSEN;
                b.changes.iter_mut().for_each(|c| c.color = None);
            } else if let Some(mark) = marks::mark_of(state_in(&b, row, (added.contains(&i), changed.contains(&i)))).filter(|m| marks.is_some_and(|p| m.on(p))) {
                marked_as(&mut b, mark); // B19, review R58.12, R60.3: inherited blue, changed green
            }
            b
        })
        .collect()
}

/// The bodies at `of` of a list made with [`tinted_in`] that are drawn as they are (their own,
/// not chosen, no other mark) marked orange with *Mark hidden elsewhere* of `p` on: drawn here,
/// hidden in another value or variant (review R61.8, the same rule as in 2D).
pub fn elsewhere_marked(list: &mut [Body], of: &[usize], p: Preview) {
    if !p.elsewhere {
        return;
    }
    for i in of {
        if let Some(b) = list.get_mut(*i).filter(|b| b.color != CHOSEN && !Mark::ALL.iter().any(|m| m.key() == b.color)) {
            marked_as(b, Mark::Elsewhere);
        }
    }
}

/// The value or variant a body taken over is hidden with when it is deleted while row `row`
/// is edited (reviews R47.14, R58.16: one rule for every value and variant; a number has none).
pub fn hiding_value(row: &Row) -> Option<&str> {
    match row {
        Row::Option(v) | Row::Variant(v) if !v.starts_with(lay::COUNT_ABOVE) && v.parse::<u32>().is_err() => Some(v),
        _ => None,
    }
}

impl Shown {
    /// The drawing area with its marks switched as those of the preview (B19, review R58.15).
    pub fn canvas(context: bool) -> Shown {
        Shown::Canvas { context, faded: false, marks: Preview::default() }
    }

    pub fn expert(faded: bool) -> Shown {
        Shown::Expert { faded, marks: Preview::default() }
    }
}

/// [`repeated_marked`] with the index in `bodies` of the body each one shows; `keep`: the
/// further pieces of a body marked otherwise keep its mark (the drawing area, reviews R41.7,
/// R55.9: taken over wins). The steps are numbers then, as with all bodies together (a step
/// The further pieces of `split` in the colours of their bodies of `list` where the switch
/// *Mark repeated* of `p` is off (review R58.15: every colour of the rule can be switched off).
pub(super) fn switched_copies(split: Vec<(usize, Body)>, list: &[Body], p: Preview) -> Vec<(usize, Body)> {
    split.into_iter().map(|(i, b)| if p.repeated || b.color != Mark::Repeated.key() { (i, b) } else { (i, Body { color: list[i].color, changes: list[i].changes.clone(), ..b }) }).collect()
}

/// The bodies of `list` the values hide drawn grey when `faded` (B19, review R58.12; in every
/// level, review R58.9). A body that cuts and is not there cuts nothing, also when faded.
pub(super) fn faded_hidden(list: &mut [Body], values: &openecraft_parts::bodies::Values, faded: bool) {
    for b in list.iter_mut().filter(|b| faded && b.join == Join::Union) {
        if !openecraft_parts::bodies::present(b, values) {
            (b.when, b.group) = Default::default(); // review R56.13: its group's condition too
            b.rules.retain(|r| r.field != openecraft_parts::rules::VISIBLE);
            marked_as(b, Mark::Hidden);
        }
    }
}

/// How many bodies of family `key` the values `(look, shown)` hide (review R58.9: every level
/// says so, with "Show pale").
pub fn unseen(prj: &Project, key: &str, (look, shown): (&str, &[String])) -> usize {
    let values = values_for(prj, key, look, shown);
    layered(prj, key).iter().filter(|b| b.join == Join::Union && !openecraft_parts::bodies::present(b, &values)).count()
}

/// The line over a drawing area when the values shown hide `n` elements (review R58.9, in
/// every level): how many, and a link that shows them pale (`faded`) or hides them again.
pub fn unseen_line(ui: &mut egui::Ui, n: usize, faded: &mut bool) {
    if n == 0 {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        let text = if n == 1 { tr("1 element is hidden with the values shown").to_string() } else { tr_fmt!("{} elements are hidden with the values shown", n) };
        ui.weak(text);
        let (link, tip) = if *faded { (tr("Hide them"), tr("The hidden elements are not drawn")) } else { (tr("Show them pale"), tr("What the values hide stays on the drawing area, pale and dashed, so that it can be chosen")) };
        if ui.link(link).on_hover_text(tip).clicked() {
            *faded = !*faded;
        }
    });
}

/// B13.7 (*Place without the rules*): the boxes of the bodies of family `key` a change of a
/// value or a rule moves or sizes with the values shown, each where it would be without them,
/// in the coordinates of the mesh.
pub fn unruled_boxes(prj: &Project, key: &str, (look, shown): (&str, &[String])) -> Vec<([f32; 3], [f32; 3])> {
    let zero = shown_zero(prj, key, (look, shown));
    let values = values_for(prj, key, look, shown);
    let bounds = |b: &Body| {
        let mesh = openecraft_parts::bodies::mesh(std::slice::from_ref(b), &values);
        (!mesh.vertices.is_empty()).then(|| mesh.bounds())
    };
    layered(prj, key)
        .iter()
        .filter(|b| !b.changes.is_empty() || !b.rules.is_empty())
        .filter_map(|b| {
            let ruled = Body { join: Join::Union, ..b.clone() };
            let plain = Body { changes: Vec::new(), rules: Vec::new(), ..ruled.clone() };
            let (now, before) = (bounds(&ruled)?, bounds(&plain)?);
            (now != before).then(|| (std::array::from_fn(|k| before.0[k] - zero[k]), std::array::from_fn(|k| before.1[k] - zero[k])))
        })
        .collect()
}

/// The condition a body, copy or group made while `row` is edited gets: a variant is a value
/// too (R60.5), what is made in it belongs to it alone (R41.21).
pub fn condition_of_new(row: &Row) -> Vec<String> {
    match row {
        Row::Variant(v) if v.parse::<u32>().is_err() => vec![v.clone()],
        _ => condition_of_row(row),
    }
}

/// The title of name `k` of a condition that is no option: a variant by its name, a constant
/// of the family (`known`), else marked as unknown (R35.7).
pub fn other_title(prj: &Project, key: &str, known: &[String], k: &str) -> String {
    match families::variants(prj, key).into_iter().find(|(_, v)| v.key == k) {
        Some((f, v)) => families::name_of(f, &v.name),
        None if known.iter().any(|x| x == k) => families::constant_title(k),
        None => tr_fmt!("{} (unknown)", k),
    }
}

/// The value or variant whose change an edit of body `b` is while row `row` is edited: a body
/// taken over stays, the value or variant changes it (R39.9, R59.2: a variant as a value).
pub fn changed_in<'a>(b: &Body, row: &'a Row) -> Option<&'a str> {
    hiding_value(row).filter(|_| !own_body(b, row))
}

/// [`apply`] while row `row` is edited: a body taken over turned or mirrored is changed by the
/// value or variant only, whatever its shape (TV7 e: a cylinder or an outline turned in one
/// variant turned it in all); the base form stays.
pub fn apply_in(bodies: &mut Vec<Body>, op: &BodyOp, chosen: Option<usize>, row: &Row) -> Option<usize> {
    // TV7 a: every body hidden with the value seen again with it.
    if let BodyOp::ShowAgainWith(v) = op {
        let not = format!("!{v}");
        bodies.iter_mut().for_each(|b| b.when.retain(|t| !t.split('|').all(|x| x == not)));
        return None;
    }
    if let BodyOp::Turn(i) | BodyOp::Mirror(i) = *op {
        let turn = matches!(op, BodyOp::Turn(_));
        if let Some((b, v)) = bodies.get_mut(i).and_then(|b| changed_in(b, row).map(|v| (b, v))) {
            let mut one = vec![b.changed_by_value(v)];
            apply(&mut one, &if turn { BodyOp::Turn(0) } else { BodyOp::Mirror(0) }, chosen);
            b.set_change_by(v, &one[0]);
            return Some(i);
        }
    }
    apply(bodies, op, chosen)
}

/// [`apply_many_in`] in the base form.
pub fn apply_many(bodies: &mut Vec<Body>, ops: &[BodyOp], chosen: Option<usize>) -> Vec<usize> {
    apply_many_in(bodies, ops, chosen, &Row::Base)
}
