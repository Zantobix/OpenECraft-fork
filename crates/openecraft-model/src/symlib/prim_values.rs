//! The properties of an element of a drawing as values of the description of the families
//! (`families::schema`, kind "drawing element"): read and written by the key of the property,
//! as the values store them (a position `x; y`, a colour `#rrggbb`, a size of text in points).
//! The windows, the rules and the command line set the geometry of an element through these
//! values instead of each knowing the fields of every kind of element.

use crate::geom::P;
use crate::symbols::{Anchor, Dash, LineStyle, Paint, Prim, VAlign};
use openecraft_parts::rules as r;

/// The usual width of symbol lines (as the drawing draws a line of width 0), given to a path
/// set back to it: a path has no usual width of its own.
const USUAL_WIDTH: f32 = 0.25;

/// Points per mm of a size of text (typed in points, kept in mm).
const PT: f32 = 72.0 / 25.4;

fn number(v: f32) -> String {
    format!("{}", (f64::from(v) * 1000.0).round() / 1000.0)
}

fn point(q: P) -> String {
    format!("{}; {}", number(q.x), number(q.y))
}

fn read_point(value: &str) -> Option<P> {
    let mut it = value.split(';').map(|t| t.trim().replace(',', ".").parse::<f32>().ok().filter(|n| n.is_finite()));
    let (x, y) = (it.next()??, it.next()??);
    Some(P { x, y })
}

fn read_number(value: &str) -> Option<f32> {
    value.trim().replace(',', ".").parse::<f32>().ok().filter(|n| n.is_finite())
}

fn colour(c: Option<[u8; 3]>) -> String {
    c.map(|c| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])).unwrap_or_default()
}

/// The line of `prim` (width 0: the usual width), where it can have one of its own.
fn style(prim: &Prim) -> Option<LineStyle> {
    match prim.plain() {
        Prim::Circle { fill: true, .. } => None,
        p => crate::symbols::layers::style_of(p),
    }
}

/// The fill and outline of their own of a filled shape (G12); none for another element.
fn paint(prim: &Prim) -> Option<&Paint> {
    match prim {
        Prim::Poly { fill: true, paint, .. } | Prim::Path { fill: true, paint, .. } | Prim::Circle { fill: true, paint, .. } => Some(paint),
        _ => None,
    }
}

fn paint_mut(prim: &mut Prim) -> Option<&mut Paint> {
    match prim {
        Prim::Poly { fill: true, paint, .. } | Prim::Path { fill: true, paint, .. } | Prim::Circle { fill: true, paint, .. } => Some(paint),
        _ => None,
    }
}

/// The point an element is placed by: the point of a text, a field or a block, the centre of a
/// circle, the first point of anything else.
fn anchor_point(prim: &Prim) -> Option<P> {
    Some(match prim.plain() {
        Prim::When { .. } => return None,
        Prim::Text { pos, .. } | Prim::Field { pos, .. } => *pos,
        Prim::PropertyBlock(b) => b.pos,
        Prim::Circle { c, .. } => *c,
        Prim::Line { a, .. } => *a,
        Prim::Poly { pts, .. } | Prim::Curve { pts, .. } | Prim::Path { pts, .. } => *pts.first()?,
        Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => corners[0],
    })
}

/// Moves every point of `prim` by `d`.
fn shift(prim: &mut Prim, d: P) {
    let mv = |q: &mut P| *q = P { x: q.x + d.x, y: q.y + d.y };
    match prim.plain_mut() {
        Prim::When { .. } => {}
        Prim::Text { pos, .. } | Prim::Field { pos, .. } => mv(pos),
        Prim::PropertyBlock(b) => mv(&mut b.pos),
        Prim::Circle { c, .. } => mv(c),
        Prim::Line { a, b, .. } => {
            mv(a);
            mv(b);
        }
        Prim::Poly { pts, .. } | Prim::Path { pts, .. } => pts.iter_mut().for_each(mv),
        Prim::Curve { pts, handles, .. } => {
            pts.iter_mut().for_each(mv);
            handles.iter_mut().flatten().for_each(mv);
        }
        Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => corners.iter_mut().for_each(mv),
    }
}

/// The key of a kind of line as the description lists it.
fn dash_key(d: Dash) -> &'static str {
    d.name()
}

fn anchor_key(a: Anchor) -> &'static str {
    match a {
        Anchor::Left => "left",
        Anchor::Center => "center",
        Anchor::Right => "right",
    }
}

fn read_anchor(v: &str) -> Option<Anchor> {
    Some(match v.trim() {
        "left" => Anchor::Left,
        "center" => Anchor::Center,
        "right" => Anchor::Right,
        _ => return None,
    })
}

/// The value of property `key` of `prim` as the values store it; `None` where the element has
/// no such property.
/// The shape of a drawn element as the description names it (line, curve, rect, ellipse,
/// text); `None` for an element of another kind (a picture, a field).
pub fn shape(prim: &Prim) -> Option<&'static str> {
    Some(match prim {
        Prim::Line { .. } => "line",
        Prim::Curve { .. } => "curve",
        Prim::Poly { .. } | Prim::Path { .. } => "rect",
        Prim::Circle { .. } => "ellipse",
        Prim::Text { .. } => "text",
        _ => return None,
    })
}

pub fn get(prim: &Prim, key: &str) -> Option<String> {
    match key {
        r::AT => anchor_point(prim).map(point),
        "rotation" => match prim {
            Prim::Text { angle, .. } | Prim::Field { angle, .. } => Some(number(angle.unwrap_or_default())),
            Prim::PropertyBlock(b) => Some(number(b.angle)),
            _ => None,
        },
        r::COLOR => match prim {
            Prim::Path { color, .. } | Prim::Circle { color, .. } | Prim::Text { color, .. } => Some(colour(*color)),
            Prim::PropertyBlock(b) => Some(colour(b.color)),
            _ => None,
        },
        "line_width" => style(prim).map(|s| number(s.width.max(0.0))),
        "line_style" => style(prim).map(|s| dash_key(s.dash).to_string()),
        "fill" => match prim {
            Prim::Poly { fill, .. } | Prim::Path { fill, .. } | Prim::Curve { fill, .. } | Prim::Circle { fill, .. } => Some(fill.to_string()),
            _ => None,
        },
        // G12: the fill and the outline of their own, of a filled shape only.
        "fill_color" => paint(prim).map(|p| colour(p.fill_color)),
        "stroked" => paint(prim).map(|p| (!p.no_stroke).to_string()),
        r::TEXT => match prim {
            Prim::Text { text, .. } => Some(text.clone()),
            _ => None,
        },
        "text_width" => match prim {
            Prim::Text { width_factor, .. } => Some(number(*width_factor)),
            _ => None,
        },
        "text_size" => match prim {
            Prim::Text { size, .. } | Prim::Field { size, .. } => Some(number((size * PT * 10.0).round() / 10.0)),
            _ => None,
        },
        "align" => match prim {
            Prim::Text { anchor, .. } | Prim::Field { anchor, .. } => Some(anchor_key(*anchor).into()),
            Prim::PropertyBlock(b) => Some(anchor_key(b.anchor).into()),
            _ => None,
        },
        "valign" => match prim {
            Prim::Text { valign, .. } => Some(match valign { VAlign::Top => "top", VAlign::Middle => "middle", VAlign::Bottom => "bottom" }.into()),
            _ => None,
        },
        _ => None,
    }
}

/// Sets property `key` of `prim` to `value` (as the values store it); whether the element has
/// the property and the value was one of its kind. A line given a width or a dash it cannot
/// keep becomes a curve, as a change of its line in the editor does.
pub fn set(prim: &mut Prim, key: &str, value: &str) -> bool {
    let v = value.trim();
    match key {
        r::AT => {
            let (Some(to), Some(from)) = (read_point(v), anchor_point(prim)) else { return false };
            shift(prim, P { x: to.x - from.x, y: to.y - from.y });
            true
        }
        "rotation" => {
            let Some(n) = read_number(v).map(|n| n.clamp(-360.0, 360.0)) else { return false };
            match prim {
                Prim::Text { angle, .. } | Prim::Field { angle, .. } => *angle = (n != 0.0).then_some(n),
                Prim::PropertyBlock(b) => b.angle = n,
                _ => return false,
            }
            true
        }
        r::COLOR => {
            let c = if v.is_empty() { None } else { match r::color(v) { Some(c) => Some(c), None => return false } };
            match prim {
                Prim::Path { color, .. } | Prim::Circle { color, .. } | Prim::Text { color, .. } => *color = c,
                Prim::PropertyBlock(b) => b.color = c,
                _ => return false,
            }
            true
        }
        "line_width" | "line_style" => {
            let Some(mut s) = style(prim) else { return false };
            if key == "line_width" {
                let Some(n) = read_number(v).filter(|n| *n >= 0.0) else { return false };
                s.width = n;
            } else {
                let Some(d) = Dash::ALL.into_iter().find(|d| dash_key(*d) == v) else { return false };
                s.dash = d;
            }
            // A path of a library has a width of its own; the usual one is that of symbol lines.
            if matches!(prim.plain(), Prim::Path { .. }) && s.width <= 0.0 {
                s.width = USUAL_WIDTH;
            }
            crate::symbols::layers::set_style(prim, s);
            true
        }
        "fill" => {
            let Some(on) = openecraft_parts::expr::truth(v) else { return false };
            match prim {
                Prim::Poly { fill, .. } | Prim::Path { fill, .. } | Prim::Curve { fill, .. } | Prim::Circle { fill, .. } => *fill = on,
                _ => return false,
            }
            true
        }
        "fill_color" => {
            let c = if v.is_empty() { None } else { match r::color(v) { Some(c) => Some(c), None => return false } };
            let Some(p) = paint_mut(prim) else { return false };
            p.fill_color = c;
            true
        }
        "stroked" => {
            let (Some(on), Some(p)) = (openecraft_parts::expr::truth(v), paint_mut(prim)) else { return false };
            p.no_stroke = !on;
            true
        }
        "text_width" => {
            let Some(n) = read_number(v).filter(|n| *n > 0.0) else { return false };
            match prim {
                Prim::Text { width_factor, .. } => *width_factor = n.clamp(0.1, 10.0),
                _ => return false,
            }
            true
        }
        r::TEXT => match prim {
            Prim::Text { text, .. } => {
                *text = value.to_string();
                true
            }
            _ => false,
        },
        "text_size" => {
            let Some(pt) = read_number(v).filter(|n| *n > 0.0) else { return false };
            match prim {
                Prim::Text { size, .. } | Prim::Field { size, .. } => *size = pt.clamp(1.0, 60.0) / PT,
                _ => return false,
            }
            true
        }
        "align" => {
            let Some(a) = read_anchor(v) else { return false };
            match prim {
                Prim::Text { anchor, .. } | Prim::Field { anchor, .. } => *anchor = a,
                Prim::PropertyBlock(b) => b.anchor = a,
                _ => return false,
            }
            true
        }
        "valign" => {
            let va = match v {
                "top" => VAlign::Top,
                "middle" => VAlign::Middle,
                "bottom" => VAlign::Bottom,
                _ => return false,
            };
            match prim {
                Prim::Text { valign, .. } => *valign = va,
                _ => return false,
            }
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;
