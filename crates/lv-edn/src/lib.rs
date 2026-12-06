//! A reader and printer for EDN (<https://github.com/edn-format/edn>), with
//! the extras Logseq writes: `#:ns{…}` maps, `##Inf`, and `\uXXXX` pairs.
//!
//! Tags are kept as written (`#uuid "…"` is `Tagged`), never checked.

mod read;

use std::fmt::{self, Write};
use std::hash::{Hash, Hasher};

/// A symbol or keyword name: `ns/name` or just `name`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Name {
    pub ns: Option<String>,
    pub name: String,
}

impl Name {
    #[must_use]
    pub fn new(ns: Option<&str>, name: &str) -> Self {
        Self {
            ns: ns.map(str::to_string),
            name: name.to_string(),
        }
    }

    /// True if this is `key`, written `ns/name` or `name`.
    fn is(&self, key: &str) -> bool {
        match &self.ns {
            Some(ns) => key
                .strip_prefix(ns.as_str())
                .and_then(|rest| rest.strip_prefix('/'))
                .is_some_and(|rest| rest == self.name),
            None => key == self.name,
        }
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some(ns) = &self.ns {
            write!(f, "{ns}/")?;
        }
        f.write_str(&self.name)
    }
}

/// One EDN value. Maps and sets keep the order of the file.
///
/// Equality is structural; floats compare by bits, so `NaN == NaN`.
#[derive(Debug, Clone)]
pub enum Value {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    /// A number that doesn't fit the others (`12N`, `1.5M`, `1/2`, a huge
    /// integer), as written.
    BigNum(String),
    Str(String),
    Char(char),
    Symbol(Name),
    Keyword(Name),
    List(Vec<Value>),
    Vector(Vec<Value>),
    Map(Vec<(Value, Value)>),
    Set(Vec<Value>),
    Tagged(Name, Box<Value>),
}

impl Value {
    /// Looks up the keyword `key` (written `ns/name` or `name`, without the
    /// colon) in a map. `None` if this is not a map or has no such key.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        let Value::Map(pairs) = self else { return None };
        pairs
            .iter()
            .find(|(k, _)| matches!(k, Value::Keyword(name) if name.is(key)))
            .map(|(_, v)| v)
    }

    /// The items of a list or a vector. Logseq mixes the two freely.
    #[must_use]
    pub fn items(&self) -> Option<&[Value]> {
        match self {
            Value::List(items) | Value::Vector(items) => Some(items),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(text) => Some(text),
            _ => None,
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        use Value::{
            BigNum, Bool, Char, Float, Int, Keyword, List, Map, Nil, Set, Str, Symbol, Tagged,
            Vector,
        };
        match (self, other) {
            (Nil, Nil) => true,
            (Bool(a), Bool(b)) => a == b,
            (Int(a), Int(b)) => a == b,
            (Float(a), Float(b)) => a.to_bits() == b.to_bits(),
            (BigNum(a), BigNum(b)) | (Str(a), Str(b)) => a == b,
            (Char(a), Char(b)) => a == b,
            (Symbol(a), Symbol(b)) | (Keyword(a), Keyword(b)) => a == b,
            (List(a), List(b)) | (Vector(a), Vector(b)) | (Set(a), Set(b)) => a == b,
            (Map(a), Map(b)) => a == b,
            (Tagged(a, x), Tagged(b, y)) => a == b && x == y,
            _ => false,
        }
    }
}

impl Eq for Value {}

impl Hash for Value {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            Value::Nil => {}
            Value::Bool(b) => b.hash(state),
            Value::Int(n) => n.hash(state),
            Value::Float(x) => x.to_bits().hash(state),
            Value::BigNum(text) | Value::Str(text) => text.hash(state),
            Value::Char(c) => c.hash(state),
            Value::Symbol(name) | Value::Keyword(name) => name.hash(state),
            Value::List(items) | Value::Vector(items) | Value::Set(items) => items.hash(state),
            Value::Map(pairs) => pairs.hash(state),
            Value::Tagged(name, value) => {
                name.hash(state);
                value.hash(state);
            }
        }
    }
}

/// Prints valid EDN: `parse(&value.to_string()) == Ok(value)`.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Nil => f.write_str("nil"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Int(n) => write!(f, "{n}"),
            Value::Float(x) if x.is_nan() => f.write_str("##NaN"),
            Value::Float(x) if x.is_infinite() => {
                f.write_str(if *x > 0.0 { "##Inf" } else { "##-Inf" })
            }
            // Debug always keeps a `.0` or an exponent, so it reads back as a float.
            Value::Float(x) => write!(f, "{x:?}"),
            Value::BigNum(text) => f.write_str(text),
            Value::Str(text) => {
                f.write_char('"')?;
                for c in text.chars() {
                    match c {
                        '"' => f.write_str("\\\"")?,
                        '\\' => f.write_str("\\\\")?,
                        '\n' => f.write_str("\\n")?,
                        '\t' => f.write_str("\\t")?,
                        '\r' => f.write_str("\\r")?,
                        '\u{8}' => f.write_str("\\b")?,
                        '\u{c}' => f.write_str("\\f")?,
                        c => f.write_char(c)?,
                    }
                }
                f.write_char('"')
            }
            Value::Char(c) => match read::CHAR_NAMES.iter().find(|(_, named)| named == c) {
                Some((name, _)) => write!(f, "\\{name}"),
                None => write!(f, "\\{c}"),
            },
            Value::Symbol(name) => write!(f, "{name}"),
            Value::Keyword(name) => write!(f, ":{name}"),
            Value::List(items) => sequence(f, "(", items, ")"),
            Value::Vector(items) => sequence(f, "[", items, "]"),
            Value::Set(items) => sequence(f, "#{", items, "}"),
            Value::Map(pairs) => {
                f.write_char('{')?;
                for (i, (key, value)) in pairs.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{key} {value}")?;
                }
                f.write_char('}')
            }
            Value::Tagged(name, value) => write!(f, "#{name} {value}"),
        }
    }
}

fn sequence(f: &mut fmt::Formatter, open: &str, items: &[Value], close: &str) -> fmt::Result {
    f.write_str(open)?;
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            f.write_char(' ')?;
        }
        write!(f, "{item}")?;
    }
    f.write_str(close)
}

/// Why the text is not EDN, and where (1-based, counted in characters).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "line {}, column {}: {}",
            self.line, self.column, self.message
        )
    }
}

impl std::error::Error for Error {}

/// Reads exactly one value.
///
/// # Errors
/// Anything that isn't one EDN value: see [`Error`]. Never panics.
pub fn parse(text: &str) -> Result<Value, Error> {
    read::parse(text)
}
