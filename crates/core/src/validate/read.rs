//! The deserialiser documents are read with: JSON text ([`Text`]), or the
//! [`Value`]s a node's payload was kept as. It is one type, so each type of
//! the schema is compiled once for both, and an error carries its path:
//! each map or list an error leaves adds where it was, so that nothing is
//! kept while there is none.
//!
//! It reads what `serde_json` reads, and gives the same errors.

use std::borrow::Cow;

use serde::de::{self, DeserializeSeed, Deserializer, Expected, Unexpected, Visitor};
use serde_json::{Map, Number, Value};

use super::parse::push_key;
use crate::schema::{NodeStyle, NODE_STYLE};

/// Nesting `serde_json` allows.
const MAX_DEPTH: u8 = 128;

/// Digits read without a check for overflow; numbers with more, or with an
/// exponent, are read by `serde_json`.
const FAST_DIGITS: usize = 18;

/// The powers of ten a number of at most [`FAST_DIGITS`] digits is divided
/// by.
const POW10: [f64; FAST_DIGITS + 1] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    1e17, 1e18,
];

/// What is wrong, as `serde_json` tells it apart.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Problem {
    /// Not the document it should be, with serde's message.
    Data(String),
    /// Not JSON: `serde_json` says what is wrong, given the text.
    Syntax,
    /// A list has more items than were read.
    TooMany,
    /// Another value where the name of a variant should be, at this offset.
    NotAName(usize),
}

#[derive(Debug, Clone)]
enum Step {
    Key(String),
    Index(usize),
}

#[derive(Debug)]
struct Fault {
    problem: Problem,
    /// Where it is, innermost first.
    path: Vec<Step>,
}

/// A [`Problem`], and where it is.
#[derive(Debug)]
pub(crate) struct Error(Box<Fault>);

impl Error {
    #[cold]
    fn new(problem: Problem) -> Self {
        Self(Box::new(Fault {
            problem,
            path: Vec::new(),
        }))
    }

    #[cold]
    fn at(mut self, step: Step) -> Self {
        self.0.path.push(step);
        self
    }

    /// The path (`pages[0].children[2].style`), and the problem there.
    pub fn into_parts(self) -> (String, Problem) {
        let mut path = String::new();
        for step in self.0.path.iter().rev() {
            match step {
                Step::Key(k) => push_key(&mut path, k),
                Step::Index(i) => {
                    path.push('[');
                    path.push_str(&i.to_string());
                    path.push(']');
                }
            }
        }
        (path, self.0.problem)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0.problem {
            Problem::Data(message) => f.write_str(message),
            other => write!(f, "{other:?}"),
        }
    }
}

impl std::error::Error for Error {}

/// `what` as `serde_json` names it.
fn named(what: Unexpected<'_>) -> String {
    match what {
        Unexpected::Unit => "null".into(),
        Unexpected::Float(v) => match Number::from_f64(v) {
            Some(n) => format!("floating point `{n}`"),
            None => what.to_string(),
        },
        _ => what.to_string(),
    }
}

impl de::Error for Error {
    #[cold]
    fn custom<T: std::fmt::Display>(message: T) -> Self {
        Self::new(Problem::Data(message.to_string()))
    }

    #[cold]
    fn invalid_type(found: Unexpected<'_>, expected: &dyn Expected) -> Self {
        let found = named(found);
        Self::new(Problem::Data(format!(
            "invalid type: {found}, expected {expected}"
        )))
    }

    #[cold]
    fn invalid_value(found: Unexpected<'_>, expected: &dyn Expected) -> Self {
        let found = named(found);
        Self::new(Problem::Data(format!(
            "invalid value: {found}, expected {expected}"
        )))
    }
}

/// JSON text being read.
#[derive(Debug)]
pub(crate) struct Text<'de> {
    input: &'de [u8],
    at: usize,
    depth: u8,
    styles: Vec<Written<'de>>,
    /// Which of `styles` the next one replaces, once there are [`STYLES`].
    oldest: usize,
}

/// A style as the text writes it, and what it read as.
#[derive(Debug)]
struct Written<'de> {
    text: &'de [u8],
    /// The nesting left where it was read: a style is not taken from its
    /// text where it might be nested too deep.
    depth: u8,
    style: NodeStyle,
}

/// Styles remembered with their text. A template writes the same few
/// styles for thousands of nodes, and comparing the text of one costs far
/// less than reading it.
const STYLES: usize = 32;

impl<'de> Text<'de> {
    pub fn new(input: &'de [u8]) -> Self {
        Self {
            input,
            at: 0,
            depth: MAX_DEPTH,
            styles: Vec::new(),
            oldest: 0,
        }
    }

    /// Passes a style written before, when one is next.
    fn known_style(&mut self) -> Option<NodeStyle> {
        self.peek()?;
        let rest = &self.input[self.at..];
        let known = self
            .styles
            .iter()
            .find(|w| rest.starts_with(w.text) && w.depth <= self.depth)?;
        self.at += known.text.len();
        Some(known.style.clone())
    }

    /// Remembers `style`, read from `start` to here.
    fn remember(&mut self, start: usize, style: NodeStyle) {
        let written = Written {
            text: &self.input[start..self.at],
            depth: self.depth,
            style,
        };
        if self.styles.len() < STYLES {
            self.styles.push(written);
        } else {
            self.styles[self.oldest] = written;
            self.oldest = (self.oldest + 1) % STYLES;
        }
    }

    /// The next byte that is not white space, which is not passed.
    fn peek(&mut self) -> Option<u8> {
        while let Some(&b) = self.input.get(self.at) {
            if !matches!(b, b' ' | b'\n' | b'\t' | b'\r') {
                return Some(b);
            }
            self.at += 1;
        }
        None
    }

    /// Checks that nothing is left but white space.
    pub fn end(&mut self) -> Result<(), Error> {
        match self.peek() {
            None => Ok(()),
            Some(_) => Err(Error::new(Problem::Syntax)),
        }
    }

    fn word(&mut self, word: &'static str) -> Result<(), Error> {
        if self.input[self.at..].starts_with(word.as_bytes()) {
            self.at += word.len();
            Ok(())
        } else {
            Err(Error::new(Problem::Syntax))
        }
    }

    fn string(&mut self) -> Result<Cow<'de, str>, Error> {
        let syntax = || Error::new(Problem::Syntax);
        let start = self.at;
        let mut end = start + 1;
        let mut escaped = false;
        loop {
            let rest = self.input.get(end..).unwrap_or_default();
            end += rest
                .iter()
                .position(|b| matches!(b, b'"' | b'\\' | 0..=0x1f))
                .ok_or_else(syntax)?;
            match self.input[end] {
                b'"' => break,
                b'\\' => {
                    escaped = true;
                    end += 2;
                }
                _ => return Err(syntax()),
            }
        }
        self.at = end + 1;
        if escaped {
            let string = serde_json::from_slice(&self.input[start..=end]);
            return string.map(Cow::Owned).map_err(|_| syntax());
        }
        std::str::from_utf8(&self.input[start + 1..end])
            .map(Cow::Borrowed)
            .map_err(|_| syntax())
    }

    fn number(&mut self) -> Result<Token<'_, 'de>, Error> {
        let start = self.at;
        let negative = self.input[start] == b'-';
        let first = start + usize::from(negative);
        let mut at = first;
        let mut digits = 0u64;
        let mut point = None;
        while let Some(&b) = self.input.get(at) {
            match b {
                b'0'..=b'9' if at - first <= FAST_DIGITS => {
                    digits = digits * 10 + u64::from(b - b'0');
                }
                b'.' if point.is_none() && at > first => point = Some(at),
                b'0'..=b'9' | b'e' | b'E' => return self.any_number(),
                _ => break,
            }
            at += 1;
        }
        let whole = point.unwrap_or(at) - first;
        let count = at - first - usize::from(point.is_some());
        let zeros = whole > 1 && self.input[first] == b'0';
        if whole == 0 || zeros || count > FAST_DIGITS || point.is_some_and(|p| p + 1 == at) {
            return self.any_number();
        }
        self.at = at;
        Ok(if point.is_some() {
            let v = digits as f64 / POW10[count - whole];
            Token::Float(if negative { -v } else { v })
        } else if !negative {
            Token::Unsigned(digits)
        } else if digits == 0 {
            Token::Float(-0.0)
        } else {
            Token::Signed(-(digits as i64))
        })
    }

    /// A number `serde_json` reads.
    #[cold]
    fn any_number(&mut self) -> Result<Token<'_, 'de>, Error> {
        let rest = &self.input[self.at..];
        let digits = |from: usize| {
            let digits = rest[from..].iter().take_while(|b| b.is_ascii_digit());
            from + digits.count()
        };
        let mut len = digits(usize::from(rest[0] == b'-'));
        if rest.get(len) == Some(&b'.') {
            len = digits(len + 1);
        }
        if let Some(b'e' | b'E') = rest.get(len) {
            let sign = matches!(rest.get(len + 1), Some(b'+' | b'-'));
            len = digits(len + 1 + usize::from(sign));
        }
        let number: Number =
            serde_json::from_slice(&rest[..len]).map_err(|_| Error::new(Problem::Syntax))?;
        self.at += len;
        Ok(Token::of_number(&number))
    }

    /// Passes a `[` or `{`.
    fn enter(&mut self) -> Result<(), Error> {
        self.at += 1;
        self.depth -= 1;
        if self.depth == 0 {
            return Err(Error::new(Problem::Syntax));
        }
        Ok(())
    }

    fn token<'a>(&'a mut self) -> Result<Token<'a, 'de>, Error> {
        match self.peek() {
            Some(b'"') => self.string().map(Token::String),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b'{') => {
                self.enter()?;
                Ok(Token::Map(Items::new(Source::Text(self))))
            }
            Some(b'[') => {
                self.enter()?;
                Ok(Token::List(Items::new(Source::Text(self))))
            }
            Some(b't') => self.word("true").map(|()| Token::Bool(true)),
            Some(b'f') => self.word("false").map(|()| Token::Bool(false)),
            Some(b'n') => self.word("null").map(|()| Token::Null),
            _ => Err(Error::new(Problem::Syntax)),
        }
    }

    /// Whether the map or list that `close` ends has another item, which is
    /// then next.
    fn more(&mut self, first: bool, close: u8) -> Result<bool, Error> {
        match self.peek() {
            Some(b) if b == close => return Ok(false),
            Some(b',') if !first => {
                self.at += 1;
                if self.peek().is_none_or(|b| b == close) {
                    return Err(Error::new(Problem::Syntax));
                }
            }
            Some(_) if first => {}
            _ => return Err(Error::new(Problem::Syntax)),
        }
        Ok(true)
    }

    /// Ends a list whose items were read.
    fn end_list(&mut self) -> Result<(), Error> {
        let problem = match self.peek() {
            Some(b']') => {
                self.at += 1;
                self.depth += 1;
                return Ok(());
            }
            Some(b',') => {
                self.at += 1;
                match self.peek() {
                    Some(b']') => Problem::Syntax,
                    _ => Problem::TooMany,
                }
            }
            Some(_) => Problem::TooMany,
            None => Problem::Syntax,
        };
        Err(Error::new(problem))
    }

    /// Ends a map whose entries were read.
    fn end_map(&mut self) -> Result<(), Error> {
        if self.peek() != Some(b'}') {
            return Err(Error::new(Problem::Syntax));
        }
        self.at += 1;
        self.depth += 1;
        Ok(())
    }
}

/// A value, or the start of a map or a list.
enum Token<'a, 'de> {
    Null,
    Bool(bool),
    Unsigned(u64),
    Signed(i64),
    Float(f64),
    String(Cow<'de, str>),
    List(Items<'a, 'de>),
    Map(Items<'a, 'de>),
}

impl Token<'_, '_> {
    fn of_number(n: &Number) -> Self {
        if let Some(v) = n.as_u64() {
            Self::Unsigned(v)
        } else if let Some(v) = n.as_i64() {
            Self::Signed(v)
        } else {
            Self::Float(n.as_f64().unwrap_or_default())
        }
    }

    #[cold]
    fn unexpected(&self, expected: &dyn Expected) -> Error {
        let found = match self {
            Self::Null => Unexpected::Unit,
            Self::Bool(v) => Unexpected::Bool(*v),
            Self::Unsigned(v) => Unexpected::Unsigned(*v),
            Self::Signed(v) => Unexpected::Signed(*v),
            Self::Float(v) => Unexpected::Float(*v),
            Self::String(v) => Unexpected::Str(v),
            Self::List(_) => Unexpected::Seq,
            Self::Map(_) => Unexpected::Map,
        };
        de::Error::invalid_type(found, expected)
    }
}

/// Where the items of a map or a list come from.
enum Source<'a, 'de> {
    Text(&'a mut Text<'de>),
    List(std::vec::IntoIter<Value>),
    Map(serde_json::map::IntoIter, Option<Value>),
}

/// The items of a map or a list, as they are read.
struct Items<'a, 'de> {
    source: Source<'a, 'de>,
    /// Items read.
    count: usize,
    /// The key of the entry being read.
    key: Option<Cow<'de, str>>,
}

impl<'a, 'de> Items<'a, 'de> {
    fn new(source: Source<'a, 'de>) -> Self {
        Self {
            source,
            count: 0,
            key: None,
        }
    }

    fn next_key(&mut self) -> Result<Option<Cow<'de, str>>, Error> {
        let key = match &mut self.source {
            Source::Text(text) => {
                if !text.more(self.count == 0, b'}')? {
                    return Ok(None);
                }
                if text.peek() != Some(b'"') {
                    return Err(Error::new(Problem::Syntax));
                }
                text.string()?
            }
            Source::Map(entries, value) => {
                let Some((k, v)) = entries.next() else {
                    return Ok(None);
                };
                *value = Some(v);
                Cow::Owned(k)
            }
            Source::List(_) => return Ok(None),
        };
        self.count += 1;
        self.key = Some(key.clone());
        Ok(Some(key))
    }

    /// The value of the key read last.
    fn value(&mut self) -> Result<Reader<'_, 'de>, Error> {
        match &mut self.source {
            Source::Text(text) => {
                if text.peek() != Some(b':') {
                    return Err(Error::new(Problem::Syntax));
                }
                text.at += 1;
                Ok(Reader::Text(text))
            }
            Source::Map(_, value) => Ok(Reader::Value(value.take().unwrap_or_default())),
            Source::List(_) => Ok(Reader::Value(Value::Null)),
        }
    }

    fn next_item(&mut self) -> Result<Option<Reader<'_, 'de>>, Error> {
        let item = match &mut self.source {
            Source::Text(text) => {
                if !text.more(self.count == 0, b']')? {
                    return Ok(None);
                }
                Reader::Text(text)
            }
            Source::List(items) => match items.next() {
                Some(v) => Reader::Value(v),
                None => return Ok(None),
            },
            Source::Map(..) => return Ok(None),
        };
        self.count += 1;
        Ok(Some(item))
    }

    fn at_key(&mut self, e: Error) -> Error {
        match self.key.take() {
            Some(k) => e.at(Step::Key(k.into_owned())),
            None => e,
        }
    }

    fn end_list(self) -> Result<(), Error> {
        match self.source {
            Source::Text(text) => text.end_list(),
            Source::List(rest) if rest.len() > 0 => Err(de::Error::invalid_length(
                self.count + rest.len(),
                &"fewer elements in array",
            )),
            _ => Ok(()),
        }
    }

    fn end_map(self) -> Result<(), Error> {
        match self.source {
            Source::Text(text) => text.end_map(),
            Source::Map(rest, _) if rest.len() > 0 => Err(de::Error::invalid_length(
                self.count + rest.len(),
                &"fewer elements in map",
            )),
            _ => Ok(()),
        }
    }

    fn size_hint(&self) -> Option<usize> {
        match &self.source {
            Source::Text(_) => None,
            Source::List(rest) => Some(rest.len()),
            Source::Map(rest, _) => Some(rest.len()),
        }
    }
}

impl<'de> de::SeqAccess<'de> for Items<'_, 'de> {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Error> {
        let index = self.count;
        match self.next_item()? {
            Some(item) => match seed.deserialize(item) {
                Ok(v) => Ok(Some(v)),
                Err(e) => Err(e.at(Step::Index(index))),
            },
            None => Ok(None),
        }
    }

    fn size_hint(&self) -> Option<usize> {
        self.size_hint()
    }
}

impl<'de> de::MapAccess<'de> for Items<'_, 'de> {
    type Error = Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Error> {
        match self.next_key()? {
            Some(key) => match seed.deserialize(Key(key)) {
                Ok(k) => Ok(Some(k)),
                Err(e) => Err(self.at_key(e)),
            },
            None => Ok(None),
        }
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Error> {
        match seed.deserialize(self.value()?) {
            Ok(v) => Ok(v),
            Err(e) => Err(self.at_key(e)),
        }
    }

    fn size_hint(&self) -> Option<usize> {
        self.size_hint()
    }
}

/// A string that names a key or a variant.
struct Key<'de>(Cow<'de, str>);

impl<'de> Deserializer<'de> for Key<'de> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.0 {
            Cow::Borrowed(s) => visitor.visit_borrowed_str(s),
            Cow::Owned(s) => visitor.visit_string(s),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_enum(Variant {
            name: self.0,
            tagged: None,
        })
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct seq tuple tuple_struct map struct
        identifier ignored_any
    }
}

/// The name of a variant, alone or the key of a map's one entry.
struct Variant<'v, 'a, 'de> {
    name: Cow<'de, str>,
    tagged: Option<&'v mut Items<'a, 'de>>,
}

impl<'de, 'v, 'a> de::EnumAccess<'de> for Variant<'v, 'a, 'de> {
    type Error = Error;
    type Variant = Content<'v, 'a, 'de>;

    fn variant_seed<V: DeserializeSeed<'de>>(
        self,
        seed: V,
    ) -> Result<(V::Value, Self::Variant), Error> {
        let name = seed.deserialize(Key(self.name))?;
        Ok((name, Content(self.tagged)))
    }
}

/// What a variant holds. The schema's are names alone.
struct Content<'v, 'a, 'de>(Option<&'v mut Items<'a, 'de>>);

#[cold]
fn not_a_name(expected: &str) -> Error {
    de::Error::invalid_type(Unexpected::UnitVariant, &expected)
}

impl<'de> de::VariantAccess<'de> for Content<'_, '_, 'de> {
    type Error = Error;

    fn unit_variant(self) -> Result<(), Error> {
        match self.0 {
            Some(items) => de::MapAccess::next_value(items),
            None => Ok(()),
        }
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, Error> {
        match self.0 {
            Some(items) => de::MapAccess::next_value_seed(items, seed),
            None => Err(not_a_name("newtype variant")),
        }
    }

    fn tuple_variant<V: Visitor<'de>>(self, _: usize, _: V) -> Result<V::Value, Error> {
        Err(not_a_name("tuple variant"))
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        _: &'static [&'static str],
        _: V,
    ) -> Result<V::Value, Error> {
        Err(not_a_name("struct variant"))
    }
}

/// A value to read.
pub(crate) enum Reader<'a, 'de> {
    Text(&'a mut Text<'de>),
    Value(Value),
}

impl Reader<'_, '_> {
    /// The object of `entries`.
    pub fn of(entries: Map<String, Value>) -> Self {
        Self::Value(Value::Object(entries))
    }
}

impl<'a, 'de> Reader<'a, 'de> {
    fn token(self) -> Result<Token<'a, 'de>, Error> {
        match self {
            Self::Text(text) => text.token(),
            Self::Value(v) => Ok(match v {
                Value::Null => Token::Null,
                Value::Bool(v) => Token::Bool(v),
                Value::Number(n) => Token::of_number(&n),
                Value::String(s) => Token::String(Cow::Owned(s)),
                Value::Array(v) => Token::List(Items::new(Source::List(v.into_iter()))),
                Value::Object(v) => Token::Map(Items::new(Source::Map(v.into_iter(), None))),
            }),
        }
    }

    /// Whether the value is `null`, which is then passed.
    fn null(&mut self) -> Result<bool, Error> {
        match self {
            Self::Text(text) => {
                let null = text.peek() == Some(b'n');
                if null {
                    text.word("null")?;
                }
                Ok(null)
            }
            Self::Value(v) => Ok(v.is_null()),
        }
    }

    /// The name of a variant, or the map whose one key is.
    fn name(mut self) -> Result<(Cow<'de, str>, Option<Items<'a, 'de>>), Error> {
        if let Self::Text(text) = &mut self {
            if !matches!(text.peek(), Some(b'"' | b'{') | None) {
                return Err(Error::new(Problem::NotAName(text.at)));
            }
        }
        match self.token()? {
            Token::String(name) => Ok((name, None)),
            Token::Map(mut items) => {
                let one = items.size_hint().is_none_or(|n| n == 1);
                match items.next_key()? {
                    Some(name) if one => Ok((name, Some(items))),
                    _ => Err(match items.source {
                        Source::Text(text) => Error::new(Problem::NotAName(text.at)),
                        _ => de::Error::invalid_value(Unexpected::Map, &"map with a single key"),
                    }),
                }
            }
            other => Err(other.unexpected(&"string or map")),
        }
    }
}

fn read_list<'de, V: Visitor<'de>>(
    mut items: Items<'_, 'de>,
    visitor: V,
) -> Result<V::Value, Error> {
    let v = visitor.visit_seq(&mut items)?;
    items.end_list()?;
    Ok(v)
}

fn read_map<'de, V: Visitor<'de>>(
    mut items: Items<'_, 'de>,
    visitor: V,
) -> Result<V::Value, Error> {
    let v = visitor.visit_map(&mut items)?;
    items.end_map()?;
    Ok(v)
}

/// Numbers, whatever type is asked for: the visitor takes the one written.
macro_rules! numbers {
    ($($method:ident)*) => {
        $(fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
            match self.token()? {
                Token::Unsigned(v) => visitor.visit_u64(v),
                Token::Signed(v) => visitor.visit_i64(v),
                Token::Float(v) => visitor.visit_f64(v),
                other => Err(other.unexpected(&visitor)),
            }
        })*
    };
}

/// Strings, whatever type is asked for.
macro_rules! strings {
    ($($method:ident)*) => {
        $(fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
            match self.token()? {
                Token::String(s) => Key(s).deserialize_any(visitor),
                other => Err(other.unexpected(&visitor)),
            }
        })*
    };
}

impl<'de> Deserializer<'de> for Reader<'_, 'de> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.token()? {
            Token::Null => visitor.visit_unit(),
            Token::Bool(v) => visitor.visit_bool(v),
            Token::Unsigned(v) => visitor.visit_u64(v),
            Token::Signed(v) => visitor.visit_i64(v),
            Token::Float(v) => visitor.visit_f64(v),
            Token::String(s) => Key(s).deserialize_any(visitor),
            Token::List(items) => read_list(items, visitor),
            Token::Map(items) => read_map(items, visitor),
        }
    }

    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.token()? {
            Token::Bool(v) => visitor.visit_bool(v),
            other => Err(other.unexpected(&visitor)),
        }
    }

    numbers! {
        deserialize_i8 deserialize_i16 deserialize_i32 deserialize_i64 deserialize_i128
        deserialize_u8 deserialize_u16 deserialize_u32 deserialize_u64 deserialize_u128
        deserialize_f32 deserialize_f64
    }

    strings! { deserialize_char deserialize_str deserialize_string deserialize_identifier }

    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.token()? {
            Token::Null => visitor.visit_unit(),
            other => Err(other.unexpected(&visitor)),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(mut self, visitor: V) -> Result<V::Value, Error> {
        if self.null()? {
            visitor.visit_none()
        } else {
            visitor.visit_some(self)
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        let text = match self {
            Self::Text(text) if name == NODE_STYLE => text,
            other => return visitor.visit_newtype_struct(other),
        };
        if let Some(style) = text.known_style() {
            style.pass();
            return visitor.visit_unit();
        }
        let start = text.at;
        let v = visitor.visit_newtype_struct(Reader::Text(text))?;
        if let Some(style) = NodeStyle::passed() {
            text.remember(start, style);
        }
        Ok(v)
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.token()? {
            Token::List(items) => read_list(items, visitor),
            other => Err(other.unexpected(&visitor)),
        }
    }

    fn deserialize_tuple<V: Visitor<'de>>(self, _: usize, visitor: V) -> Result<V::Value, Error> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.token()? {
            Token::Map(items) => read_map(items, visitor),
            other => Err(other.unexpected(&visitor)),
        }
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        match self.token()? {
            Token::Map(items) => read_map(items, visitor),
            Token::List(items) => read_list(items, visitor),
            other => Err(other.unexpected(&visitor)),
        }
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        let (name, mut tagged) = self.name()?;
        let v = visitor.visit_enum(Variant {
            name,
            tagged: tagged.as_mut(),
        })?;
        match tagged.map(|items| items.source) {
            Some(Source::Text(text)) => {
                if text.peek().is_some_and(|b| b != b'}') {
                    return Err(Error::new(Problem::NotAName(text.at.saturating_sub(1))));
                }
                text.end_map().map(|()| v)
            }
            _ => Ok(v),
        }
    }

    serde::forward_to_deserialize_any! {
        bytes byte_buf unit_struct tuple_struct ignored_any
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::super::parse::{classify, format_path, parse, too_many_items, version_error};
    use super::*;
    use crate::schema::Document;
    use crate::{InputFormat, ValidationCode, ValidationError};

    /// The document as `serde_json` reads it, with the paths
    /// `serde_path_to_error` gives.
    fn reference(doc: &[u8]) -> Result<Document, ValidationError> {
        let mut de = serde_json::Deserializer::from_slice(doc);
        let parse_error = |message: String| ValidationError {
            code: ValidationCode::ParseError,
            path: String::new(),
            message,
        };
        let err = match serde_path_to_error::deserialize::<_, Document>(&mut de) {
            Ok(d) => return de.end().map(|()| d).map_err(|e| parse_error(e.to_string())),
            Err(e) => e,
        };
        if let Some(e) = version_error(&mut serde_json::Deserializer::from_slice(doc)) {
            return Err(e);
        }
        let path = format_path(err.path());
        let inner = err.into_inner();
        let raw = inner.to_string();
        if inner.is_syntax() && !path.is_empty() && raw.starts_with("trailing characters") {
            return Err(too_many_items(path));
        }
        if !inner.is_data() {
            return Err(parse_error(raw));
        }
        let end = raw.rfind(" at line ").unwrap_or(raw.len());
        Err(classify(path, &raw[..end]))
    }

    fn assert_same(doc: &[u8]) {
        let read = parse(doc, InputFormat::Json).map(|d| format!("{d:?}"));
        let want = reference(doc).map(|d| format!("{d:?}"));
        assert_eq!(read, want, "{}", String::from_utf8_lossy(doc));
    }

    /// The fixtures whose documents are small enough to change in many ways.
    fn fixtures() -> Vec<Vec<u8>> {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/docs");
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect();
        paths.sort();
        paths.iter().map(|p| std::fs::read(p).unwrap()).collect()
    }

    #[test]
    fn reads_every_fixture_as_serde_json_does() {
        for doc in fixtures() {
            assert_same(&doc);
        }
    }

    #[test]
    fn reads_changed_documents_as_serde_json_does() {
        const VALUES: [&str; 24] = [
            "null",
            "true",
            "tru",
            "-1",
            "0",
            "-0",
            "01",
            "1.",
            "1e400",
            "2.50",
            "1e3",
            "[]",
            "[1, 2]",
            "[1,]",
            "{}",
            "{\"a\":1}",
            "{\"flex\":null}",
            "\"\"",
            "\"50%\"",
            "\"\\u00e9\"",
            "\"\\ud800\"",
            "\"\n\"",
            "123456789012345678901234567890",
            "\"#12\"",
        ];
        let mut state = 7u64;
        let mut below = |n: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (state >> 33) as usize % n
        };
        for doc in fixtures().iter().filter(|d| d.len() < 30_000) {
            let colons: Vec<usize> = (0..doc.len()).filter(|&i| doc[i] == b':').collect();
            for _ in 0..40 {
                let mut changed = doc.clone();
                let value = VALUES[below(VALUES.len())].bytes();
                match below(4) {
                    0 => {
                        let at = below(doc.len());
                        changed.remove(at);
                    }
                    1 => changed.truncate(below(doc.len())),
                    2 => {
                        let at = below(doc.len());
                        changed.splice(at..at, value);
                    }
                    _ => {
                        let at = colons[below(colons.len())] + 1;
                        let rest = &doc[at..];
                        let len = rest.iter().position(|b| b",]}".contains(b)).unwrap_or(0);
                        changed.splice(at..at + len, value);
                    }
                }
                assert_same(&changed);
            }
        }
    }

    #[test]
    fn reads_numbers_as_serde_json_does() {
        for n in [
            "0",
            "-0",
            "0.0",
            "-0.0",
            "7",
            "-7",
            "0.1",
            "12.345",
            "-12.345",
            "00",
            "-",
            "-.5",
            ".5",
            "1.",
            "1.2.3",
            "1-2",
            "1e",
            "1e5",
            "1E-5",
            "2.5e+3",
            "1e999",
            "-1e-999",
            "999999999999999999",
            "9999999999999999999",
            "18446744073709551615",
            "18446744073709551616",
            "-9223372036854775808",
            "-9223372036854775809",
            "0.123456789012345678",
            "0.1234567890123456789",
            "123456789.012345678901",
        ] {
            let mut text = Text::new(n.as_bytes());
            let read = Value::deserialize(Reader::Text(&mut text))
                .and_then(|v| text.end().map(|()| v))
                .ok();
            assert_eq!(read, serde_json::from_str(n).ok(), "{n}");
        }
    }

    #[test]
    fn refuses_documents_nested_too_deep() {
        let nested = |n: usize| [b"[".repeat(n), b"]".repeat(n)].concat();
        for n in [126, 127, 128, 5000] {
            let doc = nested(n);
            let read = Value::deserialize(Reader::Text(&mut Text::new(&doc)));
            assert_eq!(
                read.is_ok(),
                serde_json::from_slice::<Value>(&doc).is_ok(),
                "{n}"
            );
        }
    }
}
