//! Expressions of the rules of a device family (review R48.11): conditions with and, or,
//! not, brackets and comparisons, and values computed from the parameters, e.g.
//! `Schutzart in (IP44, IP55) und Anzahl > 1` or `5 * Anzahl + 2`.
//!
//! The words of the logic are taken in English, German and French (`and`/`und`/`et`,
//! `or`/`oder`/`ou`, `not`/`nicht`/`non`) and as signs (`&&`, `||`, `!`); comparisons are
//! `=`, `≠` (`!=`, `<>`), `<`, `≤` (`<=`), `>`, `≥` (`>=`) and `in (a, b)` (one of them, also
//! written `ist eine von`); sums `+ - * /` (`×`, `÷`). A name is a variable (a parameter,
//! the number `Anzahl`/`count`, a value as yes or no); a name with spaces is written in
//! braces `{Number of outlets}`, a text in quotes. A name the values do not know is the
//! text of the name, so that `Schutzart = IP44` compares the value chosen with `IP44`.

use crate::bodies::Values;

/// A value: a number (yes = 1, no = 0) or a text.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Num(f64),
    Text(String),
}

impl Val {
    /// Whether it is true: a number other than 0, a text that is not empty.
    pub fn truthy(&self) -> bool {
        match self {
            Val::Num(n) => *n != 0.0,
            Val::Text(t) => !t.is_empty(),
        }
    }

    /// As a number: a text that is a number, else 0.
    pub fn num(&self) -> f64 {
        match self {
            Val::Num(n) => *n,
            Val::Text(t) => t.trim().replace(',', ".").parse().unwrap_or(0.0),
        }
    }

    /// As a text: a whole number without decimals.
    pub fn text(&self) -> String {
        match self {
            Val::Num(n) if n.fract() == 0.0 && n.abs() < 1e15 => format!("{}", *n as i64),
            Val::Num(n) => format!("{n}"),
            Val::Text(t) => t.clone(),
        }
    }
}

/// What the names of an expression stand for.
pub trait Scope {
    /// The value of name `name`; `None`: not known (the name is a text then).
    fn get(&self, name: &str) -> Option<Val>;
    /// The parameter a known name restricts (a value name: the parameter it is a value of),
    /// for how exact a condition is (review R48, F-R48.1); `None`: no parameter.
    fn parameter(&self, name: &str) -> Option<String> {
        self.get(name).map(|_| name.to_string())
    }
}

/// The words for the number of a device (the variable `Anzahl`).
pub const COUNT_WORDS: [&str; 6] = ["count", "anzahl", "stückzahl", "nombre", "cantidad", "número"];

/// The values of a device as a scope: a name of the values is its number; `Name=Value`
/// keys (put in by the family) make `Name` the text of the value chosen and `Value` yes or
/// no; the words of [`COUNT_WORDS`] are `count`.
impl Scope for Values {
    fn get(&self, name: &str) -> Option<Val> {
        if let Some(v) = BTreeMapExt::get(self, name) {
            return Some(Val::Num(*v as f64));
        }
        let low = name.to_lowercase();
        if COUNT_WORDS.contains(&low.as_str()) {
            return BTreeMapExt::get(self, "count").map(|v| Val::Num(*v as f64));
        }
        if let Some((_, v)) = self.iter().find(|(k, _)| k.to_lowercase() == low) {
            return Some(Val::Num(*v as f64));
        }
        let mut known = false;
        for (k, v) in self.iter() {
            if let Some((p, value)) = k.split_once('=') {
                if p.to_lowercase() == low {
                    known = true;
                    if *v != 0.0 {
                        return Some(Val::Text(value.to_string()));
                    }
                }
            }
        }
        if known {
            return Some(Val::Text(String::new()));
        }
        let mut of = None;
        for (k, v) in self.iter() {
            if let Some((p, value)) = k.split_once('=') {
                if !p.is_empty() && value.to_lowercase() == low {
                    of = Some(of.unwrap_or(false) || *v != 0.0);
                }
            }
        }
        of.map(|on| Val::Num(if on { 1.0 } else { 0.0 }))
    }

    fn parameter(&self, name: &str) -> Option<String> {
        let low = name.to_lowercase();
        if COUNT_WORDS.contains(&low.as_str()) {
            return Some("count".into());
        }
        for k in self.keys() {
            match k.split_once('=') {
                Some((p, _)) if p.to_lowercase() == low => return Some(p.to_string()),
                None if k.to_lowercase() == low => return Some(k.clone()),
                _ => {}
            }
        }
        self.keys().find_map(|k| k.split_once('=').filter(|(p, v)| !p.is_empty() && v.to_lowercase() == low).map(|(p, _)| p.to_string()))
    }
}

/// The map's own `get` beside [`Scope::get`].
trait BTreeMapExt {
    fn get(&self, k: &str) -> Option<&f32>;
}

impl BTreeMapExt for Values {
    fn get(&self, k: &str) -> Option<&f32> {
        std::collections::BTreeMap::get(self, k)
    }
}

/// What is wrong with an expression, with the place (in characters) it was found at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    pub at: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// Nothing written.
    Empty,
    /// A character that is no part of an expression.
    Character(char),
    /// Ended where more was expected.
    UnexpectedEnd,
    /// Something where it does not fit (the text found).
    Unexpected(String),
    /// A bracket opened is not closed.
    Unclosed,
    /// A text in quotes is not closed.
    UnclosedText,
    /// More brackets, signs or operators inside each other than [`MAX_DEPTH`].
    TooDeep,
}

/// How deep brackets, signs and operators may nest: reading and evaluating recurse once a
/// level, so a longer chain (a rule field or an imported family of thousands of `(`) would
/// overflow the stack.
pub const MAX_DEPTH: usize = 64;

impl Error {
    /// The message in English with its argument, for translation where it is shown
    /// (`tr_fmt!` with the template and the argument).
    pub fn template(&self) -> (&'static str, String) {
        match &self.kind {
            ErrorKind::Empty => ("Nothing written", String::new()),
            ErrorKind::Character(c) => ("The character {} cannot be read", c.to_string()),
            ErrorKind::UnexpectedEnd => ("The expression ends too early", String::new()),
            ErrorKind::Unexpected(t) => ("{} does not fit here", t.clone()),
            ErrorKind::Unclosed => ("A bracket is not closed", String::new()),
            ErrorKind::UnclosedText => ("A text in quotes is not closed", String::new()),
            ErrorKind::TooDeep => ("The expression is nested too deeply", String::new()),
        }
    }
}

/// An expression read.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(f64),
    Text(String),
    /// A name: a variable, or the text of the name where the values do not know it.
    Name(String),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Cmp(Box<Expr>, Cmp, Box<Expr>),
    In(Box<Expr>, Vec<Expr>),
    Op(Box<Expr>, char, Box<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Text(String),
    Name(String),
    Brace(String),
    Sym(&'static str),
}

fn tokens(src: &str) -> Result<Vec<(Tok, usize)>, Error> {
    let cs: Vec<char> = src.chars().collect();
    let mut out: Vec<(Tok, usize)> = Vec::new();
    let mut i = 0;
    // Inside the list of `in (a, b)` (`ist eine von`, `is one of`) a comma separates the
    // values, so `in (1,2)` is 1 and 2; elsewhere `1,5` is a decimal comma. The bracket
    // depth the list started at, until it closes or a word of the logic follows.
    let mut depth = 0i32;
    let mut list: Option<i32> = None;
    while i < cs.len() {
        let c = cs[i];
        let at = i;
        if let Some((Tok::Name(w), _)) = out.last() {
            let w = w.to_lowercase();
            if ["in", "von", "of"].contains(&w.as_str()) {
                list = Some(depth);
            } else if ["and", "und", "et", "or", "oder", "ou", "not", "nicht", "non"].contains(&w.as_str()) {
                list = None;
            }
        }
        if let Some((Tok::Sym(s), _)) = out.last() {
            match *s {
                "&&" | "||" => list = None,
                ")" if list.is_some_and(|d| depth <= d) => list = None,
                _ => {}
            }
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && cs.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let mut s = String::new();
            let comma = list.is_none();
            while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.' || (comma && cs[i] == ',' && cs.get(i + 1).is_some_and(|d| d.is_ascii_digit()) && !s.contains('.'))) {
                s.push(if cs[i] == ',' { '.' } else { cs[i] });
                i += 1;
            }
            // A number followed by letters is a name (2fach, 16A).
            if i < cs.len() && (cs[i].is_alphabetic() || cs[i] == '_') {
                while i < cs.len() && is_name_char(cs[i]) {
                    s.push(cs[i]);
                    i += 1;
                }
                out.push((Tok::Name(s), at));
                continue;
            }
            out.push((Tok::Num(s.parse().map_err(|_| Error { kind: ErrorKind::Unexpected(s.clone()), at })?), at));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let mut s = String::new();
            while i < cs.len() && is_name_char(cs[i]) {
                s.push(cs[i]);
                i += 1;
            }
            out.push((Tok::Name(s), at));
            continue;
        }
        if c == '"' || c == '\'' || c == '„' || c == '“' {
            let close = if c == '„' { '“' } else { c };
            let mut s = String::new();
            i += 1;
            while i < cs.len() && cs[i] != close && !(c == '„' && cs[i] == '"') {
                s.push(cs[i]);
                i += 1;
            }
            if i >= cs.len() {
                return Err(Error { kind: ErrorKind::UnclosedText, at });
            }
            i += 1;
            out.push((Tok::Text(s), at));
            continue;
        }
        if c == '{' {
            let mut s = String::new();
            i += 1;
            while i < cs.len() && cs[i] != '}' {
                s.push(cs[i]);
                i += 1;
            }
            if i >= cs.len() {
                return Err(Error { kind: ErrorKind::Unclosed, at });
            }
            i += 1;
            out.push((Tok::Brace(s.trim().to_string()), at));
            continue;
        }
        let two: String = cs[i..(i + 2).min(cs.len())].iter().collect();
        let sym2 = ["&&", "||", "!=", "<>", "<=", ">=", "=="].into_iter().find(|s| *s == two);
        if let Some(s) = sym2 {
            out.push((Tok::Sym(match s { "<>" => "!=", "==" => "=", s => s }), at));
            i += 2;
            continue;
        }
        let sym = match c {
            '(' => "(",
            ')' => ")",
            ',' | ';' => ",",
            '+' => "+",
            '-' | '−' => "-",
            '*' | '×' | '·' => "*",
            '/' | '÷' | ':' => "/",
            '=' => "=",
            '≠' => "!=",
            '<' => "<",
            '>' => ">",
            '≤' => "<=",
            '≥' => ">=",
            '!' => "!",
            '&' => "&&",
            '|' => "||",
            c => return Err(Error { kind: ErrorKind::Character(c), at }),
        };
        match sym {
            "(" => depth += 1,
            ")" => depth -= 1,
            _ => {}
        }
        out.push((Tok::Sym(sym), at));
        i += 1;
    }
    Ok(out)
}

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.'
}

const AND: [&str; 3] = ["and", "und", "et"];
const OR: [&str; 3] = ["or", "oder", "ou"];
const NOT: [&str; 3] = ["not", "nicht", "non"];
const YES: [&str; 8] = ["yes", "ja", "true", "wahr", "oui", "vrai", "sí", "si"];
const NO: [&str; 6] = ["no", "nein", "false", "falsch", "faux", "nada"];

/// Text `text` as yes or no: the words of [`YES`] and [`NO`] in any case, `1` and `0`;
/// `None`: neither.
pub fn truth(text: &str) -> Option<bool> {
    let t = text.trim().to_lowercase();
    if t == "1" || YES.contains(&t.as_str()) {
        Some(true)
    } else if t == "0" || NO.contains(&t.as_str()) {
        Some(false)
    } else {
        None
    }
}

struct Parser {
    toks: Vec<(Tok, usize)>,
    i: usize,
    end: usize,
    /// The levels entered: brackets, signs and the operators of a chain (each makes the tree
    /// one deeper).
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i).map(|t| &t.0)
    }

    fn at(&self) -> usize {
        self.toks.get(self.i).map(|t| t.1).unwrap_or(self.end)
    }

    fn word(&self, words: &[&str]) -> bool {
        matches!(self.peek(), Some(Tok::Name(n)) if words.contains(&n.to_lowercase().as_str()))
    }

    fn sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Sym(x)) if *x == s)
    }

    /// Enters one level more, refused over [`MAX_DEPTH`].
    fn deeper(&mut self) -> Result<(), Error> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Error { kind: ErrorKind::TooDeep, at: self.at() });
        }
        Ok(())
    }

    fn unexpected(&self) -> Error {
        match self.toks.get(self.i) {
            None => Error { kind: ErrorKind::UnexpectedEnd, at: self.end },
            Some((t, at)) => Error {
                kind: ErrorKind::Unexpected(match t {
                    Tok::Num(n) => Val::Num(*n).text(),
                    Tok::Text(s) => format!("\"{s}\""),
                    Tok::Name(s) => s.clone(),
                    Tok::Brace(s) => format!("{{{s}}}"),
                    Tok::Sym(s) => s.to_string(),
                }),
                at: *at,
            },
        }
    }

    fn or(&mut self) -> Result<Expr, Error> {
        let mut e = self.and()?;
        let mut n = 0;
        while self.sym("||") || self.word(&OR) {
            self.deeper()?;
            n += 1;
            self.i += 1;
            e = Expr::Or(Box::new(e), Box::new(self.and()?));
        }
        self.depth -= n;
        Ok(e)
    }

    fn and(&mut self) -> Result<Expr, Error> {
        let mut e = self.not()?;
        let mut n = 0;
        while self.sym("&&") || self.word(&AND) {
            self.deeper()?;
            n += 1;
            self.i += 1;
            e = Expr::And(Box::new(e), Box::new(self.not()?));
        }
        self.depth -= n;
        Ok(e)
    }

    fn not(&mut self) -> Result<Expr, Error> {
        if self.sym("!") || self.word(&NOT) {
            self.deeper()?;
            self.i += 1;
            let e = Expr::Not(Box::new(self.not()?));
            self.depth -= 1;
            return Ok(e);
        }
        self.cmp()
    }

    fn cmp(&mut self) -> Result<Expr, Error> {
        let a = self.sum()?;
        let op = match self.peek() {
            Some(Tok::Sym("=")) => Some(Cmp::Eq),
            Some(Tok::Sym("!=")) => Some(Cmp::Ne),
            Some(Tok::Sym("<")) => Some(Cmp::Lt),
            Some(Tok::Sym("<=")) => Some(Cmp::Le),
            Some(Tok::Sym(">")) => Some(Cmp::Gt),
            Some(Tok::Sym(">=")) => Some(Cmp::Ge),
            _ => None,
        };
        if let Some(op) = op {
            self.i += 1;
            let b = self.sum()?;
            return Ok(Expr::Cmp(Box::new(a), op, Box::new(b)));
        }
        // `in (a, b)`, `ist eine von (a, b)`, `is one of (a, b)`.
        let n = self.toks.len();
        let words = |p: &Parser, ws: &[&str]| ws.iter().enumerate().all(|(k, w)| matches!(p.toks.get(p.i + k), Some((Tok::Name(x), _)) if x.to_lowercase() == *w));
        let skip = if self.word(&["in"]) {
            1
        } else if words(self, &["ist", "eine", "von"]) || words(self, &["is", "one", "of"]) {
            3
        } else {
            0
        };
        if skip > 0 && self.i + skip <= n {
            self.i += skip;
            let bracket = self.sym("(");
            if bracket {
                self.i += 1;
            }
            let mut list = vec![self.sum()?];
            while self.sym(",") {
                self.i += 1;
                list.push(self.sum()?);
            }
            if bracket {
                if !self.sym(")") {
                    return Err(if self.peek().is_none() { Error { kind: ErrorKind::Unclosed, at: self.end } } else { self.unexpected() });
                }
                self.i += 1;
            }
            return Ok(Expr::In(Box::new(a), list));
        }
        Ok(a)
    }

    fn sum(&mut self) -> Result<Expr, Error> {
        let mut e = self.prod()?;
        let mut n = 0;
        while self.sym("+") || self.sym("-") {
            self.deeper()?;
            n += 1;
            let op = if self.sym("+") { '+' } else { '-' };
            self.i += 1;
            e = Expr::Op(Box::new(e), op, Box::new(self.prod()?));
        }
        self.depth -= n;
        Ok(e)
    }

    fn prod(&mut self) -> Result<Expr, Error> {
        let mut e = self.unary()?;
        let mut n = 0;
        while self.sym("*") || self.sym("/") {
            self.deeper()?;
            n += 1;
            let op = if self.sym("*") { '*' } else { '/' };
            self.i += 1;
            e = Expr::Op(Box::new(e), op, Box::new(self.unary()?));
        }
        self.depth -= n;
        Ok(e)
    }

    fn unary(&mut self) -> Result<Expr, Error> {
        if self.sym("-") {
            self.deeper()?;
            self.i += 1;
            let e = Expr::Neg(Box::new(self.unary()?));
            self.depth -= 1;
            return Ok(e);
        }
        if self.sym("+") {
            self.deeper()?;
            self.i += 1;
            let e = self.unary();
            self.depth -= 1;
            return e;
        }
        self.atom()
    }

    fn atom(&mut self) -> Result<Expr, Error> {
        let open = self.at();
        let e = match self.peek().cloned() {
            Some(Tok::Num(n)) => Expr::Num(n),
            Some(Tok::Text(s)) => Expr::Text(s),
            Some(Tok::Brace(s)) => Expr::Name(s),
            Some(Tok::Name(s)) if YES.contains(&s.to_lowercase().as_str()) => Expr::Num(1.0),
            Some(Tok::Name(s)) if NO.contains(&s.to_lowercase().as_str()) => Expr::Num(0.0),
            Some(Tok::Name(s)) if !AND.contains(&s.to_lowercase().as_str()) && !OR.contains(&s.to_lowercase().as_str()) => Expr::Name(s),
            Some(Tok::Sym("(")) => {
                self.deeper()?;
                self.i += 1;
                let e = self.or()?;
                self.depth -= 1;
                if !self.sym(")") {
                    return Err(if self.peek().is_none() { Error { kind: ErrorKind::Unclosed, at: open } } else { self.unexpected() });
                }
                self.i += 1;
                return Ok(e);
            }
            _ => return Err(self.unexpected()),
        };
        self.i += 1;
        Ok(e)
    }
}

/// Reads expression `src`.
pub fn parse(src: &str) -> Result<Expr, Error> {
    let toks = tokens(src)?;
    if toks.is_empty() {
        return Err(Error { kind: ErrorKind::Empty, at: 0 });
    }
    let mut p = Parser { toks, i: 0, end: src.chars().count(), depth: 0 };
    let e = p.or()?;
    if p.i < p.toks.len() {
        return Err(p.unexpected());
    }
    Ok(e)
}

impl Expr {
    /// The value of the expression for the names of `scope`.
    pub fn eval(&self, scope: &dyn Scope) -> Val {
        match self {
            Expr::Num(n) => Val::Num(*n),
            Expr::Text(t) => Val::Text(t.clone()),
            Expr::Name(n) => scope.get(n).unwrap_or_else(|| Val::Text(n.clone())),
            Expr::Not(e) => Val::Num(if e.eval(scope).truthy() { 0.0 } else { 1.0 }),
            Expr::Neg(e) => Val::Num(-e.eval(scope).num()),
            Expr::And(a, b) => Val::Num(if a.eval(scope).truthy() && b.eval(scope).truthy() { 1.0 } else { 0.0 }),
            Expr::Or(a, b) => Val::Num(if a.eval(scope).truthy() || b.eval(scope).truthy() { 1.0 } else { 0.0 }),
            Expr::Op(a, op, b) => {
                let (x, y) = (a.eval(scope).num(), b.eval(scope).num());
                Val::Num(match op {
                    '+' => x + y,
                    '-' => x - y,
                    '*' => x * y,
                    _ if y == 0.0 => 0.0,
                    _ => x / y,
                })
            }
            Expr::Cmp(a, op, b) => {
                let (x, y) = pair(a, b, scope);
                let ord = match (&x, &y) {
                    (Val::Text(s), Val::Text(t)) => same_text(s, t).then_some(std::cmp::Ordering::Equal).or_else(|| s.partial_cmp(t)),
                    _ => x.num().partial_cmp(&y.num()),
                };
                let on = match (op, ord) {
                    (Cmp::Ne, o) => o != Some(std::cmp::Ordering::Equal),
                    (_, None) => false,
                    (Cmp::Eq, Some(o)) => o.is_eq(),
                    (Cmp::Lt, Some(o)) => o.is_lt(),
                    (Cmp::Le, Some(o)) => o.is_le(),
                    (Cmp::Gt, Some(o)) => o.is_gt(),
                    (Cmp::Ge, Some(o)) => o.is_ge(),
                };
                Val::Num(if on { 1.0 } else { 0.0 })
            }
            Expr::In(a, list) => Val::Num(if list.iter().any(|b| Expr::Cmp(a.clone(), Cmp::Eq, Box::new(b.clone())).eval(scope).truthy()) { 1.0 } else { 0.0 }),
        }
    }

    /// The parameters the expression reads (by [`Scope::parameter`]), each once: the more,
    /// the more exact a condition is (F-R48.1). A name compared as the text of a value
    /// (`IP44` in `Schutzart = IP44`) is not one.
    pub fn parameters(&self, scope: &dyn Scope) -> Vec<String> {
        let mut out = Vec::new();
        self.collect(scope, &mut out);
        out
    }

    fn collect(&self, scope: &dyn Scope, out: &mut Vec<String>) {
        let mut add = |n: &str| {
            if let Some(p) = scope.parameter(n) {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        };
        match self {
            Expr::Name(n) => add(n),
            Expr::Num(_) | Expr::Text(_) => {}
            Expr::Not(e) | Expr::Neg(e) => e.collect(scope, out),
            Expr::And(a, b) | Expr::Or(a, b) | Expr::Op(a, _, b) => {
                a.collect(scope, out);
                b.collect(scope, out);
            }
            Expr::Cmp(a, _, b) => {
                let text = |e: &Expr| matches!(e, Expr::Name(n) if matches!(scope.get(n), Some(Val::Text(_))));
                for (x, other) in [(a, b), (b, a)] {
                    // The value side of a comparison with a choice names no parameter.
                    if matches!(&**x, Expr::Name(_)) && text(other) {
                        continue;
                    }
                    x.collect(scope, out);
                }
            }
            Expr::In(a, list) => {
                a.collect(scope, out);
                if !matches!(&**a, Expr::Name(n) if matches!(scope.get(n), Some(Val::Text(_)))) {
                    list.iter().for_each(|e| e.collect(scope, out));
                }
            }
        }
    }

    /// The names the expression reads.
    pub fn names(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.visit(&mut |e| {
            if let Expr::Name(n) = e {
                if !out.contains(n) {
                    out.push(n.clone());
                }
            }
        });
        out
    }

    fn visit(&self, f: &mut dyn FnMut(&Expr)) {
        f(self);
        match self {
            Expr::Not(e) | Expr::Neg(e) => e.visit(f),
            Expr::And(a, b) | Expr::Or(a, b) | Expr::Op(a, _, b) | Expr::Cmp(a, _, b) => {
                a.visit(f);
                b.visit(f);
            }
            Expr::In(a, list) => {
                a.visit(f);
                list.iter().for_each(|e| e.visit(f));
            }
            _ => {}
        }
    }
}

/// What is wrong with an expression (building block B5 of the unification: one reader and one
/// check for conditions, numbers and placeholders).
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// It cannot be read, at the place of the error.
    Syntax(Error),
    /// A name that is no parameter, value or computed size, with the names known.
    Unknown { name: String, known: Vec<String> },
    /// A condition where a number is wanted.
    NotANumber,
}

/// The names that are always known: the computed parameters (`count`, `piece`, `width`,
/// `height`, `depth`) and the number of the piece in a text (`n`).
pub const COMPUTED: [&str; 6] = ["count", "piece", "width", "height", "depth", "n"];

/// What is wrong with expression `src`: its names checked against `known` (the keys of the
/// parameters and of their values) and [`COMPUTED`]; `number`: a number is wanted (a sum,
/// not a condition). Empty when it is fine.
pub fn check(src: &str, known: &[&str], number: bool) -> Vec<Problem> {
    let e = match parse(src) {
        Ok(e) => e,
        Err(err) => return vec![Problem::Syntax(err)],
    };
    let mut out = Vec::new();
    // Yes and no are no names.
    let words = |n: &str| truth(n).is_some();
    for name in e.names() {
        if !known.contains(&name.as_str()) && !COMPUTED.contains(&name.as_str()) && !words(&name) {
            let mut list: Vec<String> = known.iter().chain(COMPUTED.iter()).map(|k| k.to_string()).collect();
            list.sort();
            list.dedup();
            out.push(Problem::Unknown { name, known: list });
        }
    }
    if number && matches!(e, Expr::Not(_) | Expr::And(..) | Expr::Or(..) | Expr::Cmp(..) | Expr::In(..)) {
        out.push(Problem::NotANumber);
    }
    out
}

/// Whether conditions `a` and `b` mean the same: written alike but for spaces, brackets that
/// change nothing and the case of names (`! (pin)` and `!pin`); two empty ones are the same.
/// A text that is no expression is compared as written.
pub fn same(a: &str, b: &str) -> bool {
    let norm = |s: &str| parse(s.trim()).map(|e| format!("{e:?}").to_lowercase()).unwrap_or_else(|_| s.trim().to_lowercase());
    (a.trim().is_empty() && b.trim().is_empty()) || norm(a) == norm(b)
}

/// The old short form of a condition (a list of terms that all hold, each `a|b`, `!a`,
/// `count>=2`, `count=2`) as an expression (`a || b`, `!a`, `count >= 2`, `count == 2`, joined
/// by `&&`); empty: always. For the reader of the older files only.
pub fn from_terms(when: &[String]) -> String {
    let term = |t: &str| {
        let t = t.trim();
        for op in [">=", "<=", "!=", ">", "<", "="] {
            if let Some((k, n)) = t.split_once(op) {
                return format!("{} {} {}", k.trim(), if op == "=" { "==" } else { op }, n.trim());
            }
        }
        match t.strip_prefix('!') {
            Some(k) => format!("!{}", k.trim()),
            None => t.to_string(),
        }
    };
    let parts: Vec<String> = when
        .iter()
        .filter(|t| !t.trim().is_empty())
        .map(|t| {
            let any: Vec<String> = t.split('|').map(term).collect();
            if any.len() > 1 && when.len() > 1 { format!("({})", any.join(" || ")) } else { any.join(" || ") }
        })
        .collect();
    parts.join(" && ")
}

/// Expression `src` with name `old` written `new` wherever it is a name (not in a text in
/// quotes, not as a part of a longer name); the rest is kept as written. A name with spaces
/// is written in braces.
pub fn rename(src: &str, old: &str, new: &str) -> String {
    rename_by(src, |n| (n == old).then(|| new.to_string()))
}

/// Expression `src` with every name that `to` gives another name for written that way (see
/// [`rename`]); the rest is kept as written.
pub fn rename_by(src: &str, to: impl Fn(&str) -> Option<String>) -> String {
    let Ok(toks) = tokens(src) else { return src.to_string() };
    let cs: Vec<char> = src.chars().collect();
    let written = |new: &str| if new.chars().all(is_name_char) && new.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') { new.to_string() } else { format!("{{{new}}}") };
    let mut out = String::new();
    let mut from = 0;
    for (t, at) in toks {
        let (len, new) = match &t {
            Tok::Name(n) => match to(n) {
                Some(new) => (n.chars().count(), new),
                None => continue,
            },
            Tok::Brace(n) => match to(n) {
                Some(new) => ((at..cs.len()).find(|&j| cs[j] == '}').map_or(0, |j| j + 1 - at), new),
                None => continue,
            },
            _ => continue,
        };
        out.extend(&cs[from..at]);
        out.push_str(&written(&new));
        from = at + len;
    }
    out.extend(&cs[from..]);
    out
}

/// `src` with the texts in quotes `to` gives another for written as that one, the rest as
/// written (review R57.5: the values of a condition in the language shown and back).
pub fn retext_by(src: &str, to: impl Fn(&str) -> Option<String>) -> String {
    let Ok(toks) = tokens(src) else { return src.to_string() };
    let cs: Vec<char> = src.chars().collect();
    let mut out = String::new();
    let mut from = 0;
    for (t, at) in toks {
        let Tok::Text(old) = &t else { continue };
        let Some(new) = to(old) else { continue };
        // The text with its quotes: the opening one, the text, the closing one.
        let len = old.chars().count() + 2;
        out.extend(&cs[from..at]);
        out.push('"');
        out.push_str(&new);
        out.push('"');
        from = (at + len).min(cs.len());
    }
    out.extend(&cs[from..]);
    out
}

/// The values of the two sides of a comparison: where one side is a text (the value of a
/// choice), a name on the other side the values do not know as a text is its name.
fn pair(a: &Expr, b: &Expr, scope: &dyn Scope) -> (Val, Val) {
    let (x, y) = (a.eval(scope), b.eval(scope));
    let name = |e: &Expr| if let Expr::Name(n) = e { Some(n.clone()) } else { None };
    match (&x, &y) {
        (Val::Text(_), Val::Num(_)) => (x, name(b).map(Val::Text).unwrap_or(y)),
        (Val::Num(_), Val::Text(_)) => (name(a).map(Val::Text).unwrap_or(x), y),
        _ => (x, y),
    }
}

/// Texts are the same regardless of case and of spaces round them.
fn same_text(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

thread_local! {
    // Review R49.7: the same conditions are read for every body in every frame.
    static READ: std::cell::RefCell<std::collections::HashMap<String, Option<std::rc::Rc<Expr>>>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Expression `src` read once and kept (`None`: it cannot be read).
fn read(src: &str) -> Option<std::rc::Rc<Expr>> {
    if let Some(e) = READ.with(|m| m.borrow().get(src).cloned()) {
        return e;
    }
    let e = parse(src).ok().map(std::rc::Rc::new);
    READ.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() >= 2048 {
            m.clear();
        }
        m.insert(src.to_string(), e.clone());
    });
    e
}

/// Whether condition `src` holds for `scope`; an expression that cannot be read holds not.
pub fn holds(src: &str, scope: &dyn Scope) -> bool {
    read(src).is_some_and(|e| e.eval(scope).truthy())
}

/// The number of `src` for `scope`; `None` where it cannot be read.
pub fn number(src: &str, scope: &dyn Scope) -> Option<f64> {
    read(src).map(|e| e.eval(scope).num())
}

/// Text `src` with each `{expression}` in it replaced by its value (`{Schutzart}`: the
/// name of the value chosen, `{Anzahl * 2}`); one that cannot be read stays as written.
pub fn fill(src: &str, scope: &dyn Scope) -> String {
    let mut out = String::new();
    let mut rest = src;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('}') else {
            out.push_str(&rest[i..]);
            return out;
        };
        let inner = &rest[i + 1..i + j];
        match parse(inner) {
            // A single name: that variable (with spaces too).
            Ok(_) | Err(_) if scope.get(inner.trim()).is_some() => out.push_str(&scope.get(inner.trim()).map(|v| v.text()).unwrap_or_default()),
            Ok(e) if !matches!(e, Expr::Name(_)) => out.push_str(&e.eval(scope).text()),
            _ => out.push_str(&rest[i..=i + j]),
        }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests;
