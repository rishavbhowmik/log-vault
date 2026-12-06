//! The reader. A loop with an explicit stack of open forms, so deep nesting
//! can't overflow the call stack.

use std::collections::HashSet;

use crate::{Error, Name, Value};

/// Deepest nesting accepted. Values are walked recursively elsewhere
/// (printing, dropping), so this keeps those walks shallow too.
const MAX_DEPTH: usize = 1024;

pub const CHAR_NAMES: [(&str, char); 6] = [
    ("newline", '\n'),
    ("space", ' '),
    ("tab", '\t'),
    ("return", '\r'),
    ("formfeed", '\u{c}'),
    ("backspace", '\u{8}'),
];

const END: &str = "unexpected end of input";

enum Kind {
    List,
    Vector,
    Set,
    /// With the namespace of a `#:ns{…}` map.
    Map(Option<String>),
    /// `#name`, waiting for its value.
    Tag(Name),
    /// `#_`, waiting for the form to skip.
    Discard,
}

/// A form that has started and not finished.
struct Open {
    kind: Kind,
    start: usize,
    items: Vec<Value>,
    /// Where each item started (sets and maps only), to point at duplicates.
    starts: Vec<usize>,
}

struct Reader<'a> {
    text: &'a str,
    pos: usize,
    stack: Vec<Open>,
    result: Option<Value>,
}

pub fn parse(text: &str) -> Result<Value, Error> {
    let mut reader = Reader {
        text,
        // A byte-order mark is not part of the value.
        pos: if text.starts_with('\u{feff}') { 3 } else { 0 },
        stack: Vec::new(),
        result: None,
    };
    reader.run()
}

fn is_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}' | ',')
}

fn ends_token(c: char) -> bool {
    is_whitespace(c) || matches!(c, '(' | ')' | '[' | ']' | '{' | '}' | '"' | ';')
}

impl<'a> Reader<'a> {
    fn error<T>(&self, at: usize, message: impl Into<String>) -> Result<T, Error> {
        let before = &self.text[..at];
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        Err(Error {
            line: before.matches('\n').count() + 1,
            column: before[line_start..].chars().count() + 1,
            message: message.into(),
        })
    }

    fn peek(&self) -> Option<char> {
        self.text[self.pos..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    /// Takes characters up to the next delimiter.
    fn token(&mut self) -> &'a str {
        let text: &'a str = self.text;
        let rest = &text[self.pos..];
        let token = &rest[..rest.find(ends_token).unwrap_or(rest.len())];
        self.pos += token.len();
        token
    }

    fn skip_blank(&mut self) {
        while let Some(c) = self.peek() {
            if c == ';' {
                let rest = &self.text[self.pos..];
                self.pos += rest.find('\n').unwrap_or(rest.len());
            } else if is_whitespace(c) {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
    }

    fn run(&mut self) -> Result<Value, Error> {
        loop {
            self.skip_blank();
            let start = self.pos;
            let Some(c) = self.peek() else { break };
            match c {
                '(' => self.open(Kind::List, start, 1)?,
                '[' => self.open(Kind::Vector, start, 1)?,
                '{' => self.open(Kind::Map(None), start, 1)?,
                ')' | ']' | '}' => {
                    self.pos += 1;
                    let value = self.close(c, start)?;
                    self.emit(value, start)?;
                }
                '"' => {
                    self.pos += 1;
                    let value = Value::Str(self.string()?);
                    self.emit(value, start)?;
                }
                '\\' => {
                    self.pos += 1;
                    let value = Value::Char(self.character(start)?);
                    self.emit(value, start)?;
                }
                '#' => {
                    self.pos += 1;
                    self.dispatch(start)?;
                }
                _ => {
                    let token = self.token();
                    let value = match atom(token) {
                        Ok(value) => value,
                        Err(what) => {
                            let message = format!("bad {what} `{token}`");
                            return self.error(start, message);
                        }
                    };
                    self.emit(value, start)?;
                }
            }
        }
        if !self.stack.is_empty() {
            return self.error(self.text.len(), END);
        }
        match self.result.take() {
            Some(value) => Ok(value),
            None => self.error(self.text.len(), END),
        }
    }

    /// Starts a form whose opening text is `len` bytes long.
    fn open(&mut self, kind: Kind, start: usize, len: usize) -> Result<(), Error> {
        if self.stack.len() >= MAX_DEPTH {
            return self.error(start, format!("nested deeper than {MAX_DEPTH} levels"));
        }
        if self.stack.is_empty() && self.result.is_some() {
            return self.error(start, "more than one value");
        }
        self.pos = start + len;
        self.stack.push(Open {
            kind,
            start,
            items: Vec::new(),
            starts: Vec::new(),
        });
        Ok(())
    }

    /// What follows a `#`.
    fn dispatch(&mut self, start: usize) -> Result<(), Error> {
        match self.peek() {
            None => self.error(self.pos, END),
            Some('{') => self.open(Kind::Set, start, 2),
            Some('_') => self.open(Kind::Discard, start, 2),
            Some('#') => {
                self.pos += 1;
                let value = match self.token() {
                    "Inf" => f64::INFINITY,
                    "-Inf" => f64::NEG_INFINITY,
                    "NaN" => f64::NAN,
                    _ => return self.error(start, "unknown `##` value"),
                };
                self.emit(Value::Float(value), start)
            }
            Some(':') => {
                self.pos += 1;
                let ns = self.token().to_string();
                if name(&ns).is_none_or(|n| n.ns.is_some()) {
                    return self.error(start, "bad map namespace");
                }
                self.skip_blank();
                if self.peek() != Some('{') {
                    return self.error(self.pos, "expected `{` after a map namespace");
                }
                self.open(Kind::Map(Some(ns)), start, self.pos + 1 - start)
            }
            Some(c) if c.is_alphabetic() => {
                let token = self.token();
                let len = token.len() + 1;
                match name(token) {
                    Some(tag) => self.open(Kind::Tag(tag), start, len),
                    None => self.error(start, "bad tag"),
                }
            }
            Some(c) => self.error(self.pos, format!("unexpected `{c}` after `#`")),
        }
    }

    /// Finishes the innermost collection, which must end with `closer`.
    fn close(&mut self, closer: char, at: usize) -> Result<Value, Error> {
        let expected = self.stack.last().map(|open| match open.kind {
            Kind::List => ')',
            Kind::Vector => ']',
            Kind::Set | Kind::Map(_) => '}',
            Kind::Tag(_) | Kind::Discard => '\0',
        });
        if expected != Some(closer) {
            return self.error(at, format!("unexpected `{closer}`"));
        }
        let Some(open) = self.stack.pop() else {
            return self.error(at, format!("unexpected `{closer}`"));
        };
        let mut items = open.items;
        Ok(match open.kind {
            Kind::List => Value::List(items),
            Kind::Vector => Value::Vector(items),
            Kind::Set => {
                if let Some(at) = duplicate(items.iter(), &open.starts) {
                    return self.error(at, "duplicate value in a set");
                }
                Value::Set(items)
            }
            Kind::Map(ns) => {
                if items.len() % 2 == 1 {
                    return self.error(open.start, "map with an odd number of forms");
                }
                if let Some(ns) = ns {
                    items
                        .iter_mut()
                        .step_by(2)
                        .for_each(|key| qualify(key, &ns));
                }
                if let Some(at) = duplicate(items.iter().step_by(2), &open.starts) {
                    return self.error(at, "duplicate key in a map");
                }
                let mut pairs = Vec::with_capacity(items.len() / 2);
                let mut items = items.into_iter();
                while let (Some(key), Some(value)) = (items.next(), items.next()) {
                    pairs.push((key, value));
                }
                Value::Map(pairs)
            }
            // Ruled out above: they expect no closer.
            Kind::Tag(_) | Kind::Discard => Value::Nil,
        })
    }

    /// Hands a finished value to whatever is waiting for it.
    fn emit(&mut self, mut value: Value, start: usize) -> Result<(), Error> {
        loop {
            let Some(open) = self.stack.last_mut() else {
                if self.result.is_some() {
                    return self.error(start, "more than one value");
                }
                self.result = Some(value);
                return Ok(());
            };
            match open.kind {
                Kind::List | Kind::Vector => open.items.push(value),
                Kind::Set => {
                    open.items.push(value);
                    open.starts.push(start);
                }
                Kind::Map(_) => {
                    if open.items.len() % 2 == 0 {
                        open.starts.push(start);
                    }
                    open.items.push(value);
                }
                Kind::Discard => {
                    self.stack.pop();
                }
                Kind::Tag(_) => {
                    if let Some(Open {
                        kind: Kind::Tag(tag),
                        ..
                    }) = self.stack.pop()
                    {
                        value = Value::Tagged(tag, Box::new(value));
                        continue;
                    }
                }
            }
            return Ok(());
        }
    }

    /// The rest of a string, after its opening quote.
    fn string(&mut self) -> Result<String, Error> {
        let mut out = String::new();
        loop {
            let at = self.pos;
            match self.bump() {
                None => return self.error(at, END),
                Some('"') => return Ok(out),
                Some('\\') => out.push(match self.bump() {
                    None => return self.error(self.pos, END),
                    Some('n') => '\n',
                    Some('t') => '\t',
                    Some('r') => '\r',
                    Some('b') => '\u{8}',
                    Some('f') => '\u{c}',
                    Some(c @ ('"' | '\\')) => c,
                    Some('u') => self.unicode_escape(at)?,
                    Some(c) => return self.error(at, format!("unknown escape `\\{c}`")),
                }),
                Some(c) => out.push(c),
            }
        }
    }

    /// The character of a `\uXXXX` escape, after the `u`. Two escapes that
    /// form a surrogate pair give one character.
    fn unicode_escape(&mut self, at: usize) -> Result<char, Error> {
        let Some(unit) = self.hex4() else {
            return self.error(at, "bad `\\u` escape");
        };
        if (0xD800..0xDC00).contains(&unit) && self.text[self.pos..].starts_with("\\u") {
            let back = self.pos;
            self.pos += 2;
            match self.hex4() {
                Some(low) if (0xDC00..0xE000).contains(&low) => {
                    let code = 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00);
                    return Ok(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
                }
                _ => self.pos = back,
            }
        }
        // A lone surrogate is not a character.
        Ok(char::from_u32(unit).unwrap_or(char::REPLACEMENT_CHARACTER))
    }

    fn hex4(&mut self) -> Option<u32> {
        let digits = self.text.get(self.pos..self.pos + 4)?;
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        self.pos += 4;
        u32::from_str_radix(digits, 16).ok()
    }

    /// A character literal, after its backslash.
    fn character(&mut self, start: usize) -> Result<char, Error> {
        let Some(first) = self.bump() else {
            return self.error(self.pos, END);
        };
        let rest = self.token();
        if rest.is_empty() {
            return Ok(first);
        }
        let whole = &self.text[start + 1..self.pos];
        if let Some((_, c)) = CHAR_NAMES.iter().find(|(name, _)| *name == whole) {
            return Ok(*c);
        }
        if first == 'u' && rest.len() == 4 {
            if let Ok(code) = u32::from_str_radix(rest, 16) {
                return Ok(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
            }
        }
        self.error(start, format!("unknown character `\\{whole}`"))
    }
}

/// Where the first repeated item starts, if any.
fn duplicate<'a>(items: impl Iterator<Item = &'a Value>, starts: &[usize]) -> Option<usize> {
    let mut seen = HashSet::new();
    items
        .zip(starts)
        .find(|(item, _)| !seen.insert(*item))
        .map(|(_, at)| *at)
}

/// Gives a key of a `#:ns{…}` map its namespace. `:_/k` means "none".
fn qualify(key: &mut Value, ns: &str) {
    if let Value::Keyword(name) | Value::Symbol(name) = key {
        match name.ns.as_deref() {
            None => name.ns = Some(ns.to_string()),
            Some("_") => name.ns = None,
            Some(_) => {}
        }
    }
}

/// Reads a token that is not a string, character or collection. On failure
/// says what it looked like.
fn atom(token: &str) -> Result<Value, &'static str> {
    match token {
        "nil" => return Ok(Value::Nil),
        "true" => return Ok(Value::Bool(true)),
        "false" => return Ok(Value::Bool(false)),
        _ => {}
    }
    if let Some(rest) = token.strip_prefix(':') {
        return name(rest).map(Value::Keyword).ok_or("keyword");
    }
    let unsigned = token.strip_prefix(['+', '-']).unwrap_or(token);
    if unsigned.starts_with(|c: char| c.is_ascii_digit()) {
        return number(token, unsigned).ok_or("number");
    }
    name(token).map(Value::Symbol).ok_or("symbol")
}

fn name(text: &str) -> Option<Name> {
    if text.is_empty() || text.starts_with(':') {
        return None;
    }
    match text.split_once('/') {
        _ if text == "/" => Some(Name::new(None, text)),
        None => Some(Name::new(None, text)),
        Some((ns, name)) if !ns.is_empty() && (name == "/" || !name.contains('/')) => {
            (!name.is_empty()).then(|| Name::new(Some(ns), name))
        }
        Some(_) => None,
    }
}

fn number(token: &str, unsigned: &str) -> Option<Value> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let integer = |s: &str| digits(s) && (s.len() == 1 || !s.starts_with('0'));
    let big = || Value::BigNum(token.to_string());

    if let Some((above, below)) = unsigned.split_once('/') {
        return (integer(above) && digits(below)).then(big);
    }
    let (body, suffix) = match unsigned.strip_suffix(['N', 'M']) {
        Some(body) => (body, unsigned.chars().last()),
        None => (unsigned, None),
    };
    let whole = body.bytes().take_while(u8::is_ascii_digit).count();
    let (whole, rest) = body.split_at(whole);
    if !integer(whole) {
        return None;
    }
    if rest.is_empty() {
        return Some(match suffix {
            Some(_) => big(),
            None => token.parse().map_or_else(|_| big(), Value::Int),
        });
    }
    // A fraction, an exponent, or both.
    let rest = match rest.strip_prefix('.') {
        Some(fraction) => fraction.trim_start_matches(|c: char| c.is_ascii_digit()),
        None => rest,
    };
    if !rest.is_empty() {
        let exponent = rest.strip_prefix(['e', 'E'])?;
        if !digits(exponent.strip_prefix(['+', '-']).unwrap_or(exponent)) {
            return None;
        }
    }
    match suffix {
        Some('N') => None,
        Some(_) => Some(big()),
        None => token.parse().ok().map(Value::Float),
    }
}
