//! Hand-written deserialisers for the few schema shapes serde cannot express
//! directly (number-or-string unions, the node discriminator).
//!
//! Errors raised here carry a `[CODE]` or `[CODE@field]` prefix that
//! `validate` turns into a structured [`crate::ValidationError`].

use std::fmt;
use std::marker::PhantomData;

use serde::de::{self, Deserializer, IntoDeserializer, Visitor};
use serde::Deserialize;

use super::{
    Attachment, AttachmentDecl, BackgroundImage, Bookmark, BookmarkZoom, BorderRadius, BorderStyle,
    BorderStyles, Break, ColumnSpec, ColumnWidth, Corners, Edges, Field, FieldValue, FontFeature,
    FontVariation, Gradient, ImageFit, ImageSource, InlineData, Node, NodeKind, Note,
    ObjectPosition, OptEdges, PageFilter, PagePattern, PdfPages, Relationship, Role, RunAlign,
    RunImage, ShapeOutside, Style, Table, TableRow, TextRun, TransformOp,
};

/// A length: points, a fraction of the containing block, or `auto`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length {
    Points(f32),
    /// Fraction in [0, 1] (`"50%"` → `0.5`).
    Percent(f32),
    Auto,
}

/// A length without `auto` (padding, gaps).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LengthPercent {
    Points(f32),
    Percent(f32),
}

impl Default for LengthPercent {
    fn default() -> Self {
        LengthPercent::Points(0.0)
    }
}

impl LengthPercent {
    /// In points, a percentage taken of `of`.
    pub fn resolve(self, of: f32) -> f32 {
        match self {
            LengthPercent::Points(v) => v,
            LengthPercent::Percent(p) => p * of,
        }
    }
}

/// One grid track sizing value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrackBreadth {
    Points(f32),
    Percent(f32),
    Fr(f32),
    Auto,
    MinContent,
    MaxContent,
}

/// A grid track: a single breadth, `minmax(min, max)` or `fit-content(limit)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrackSize {
    Breadth(TrackBreadth),
    MinMax(TrackBreadth, TrackBreadth),
    FitContent(LengthPercent),
}

/// The first argument of `repeat()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatCount {
    Count(u16),
    AutoFill,
    AutoFit,
}

/// An entry of `gridTemplateColumns` / `gridTemplateRows`.
#[derive(Debug, Clone, PartialEq)]
pub enum GridTrack {
    Single(TrackSize),
    Repeat(RepeatCount, Box<[TrackSize]>),
}

/// Most `repeat()` count accepted; Taffy caps a grid at 10 000 tracks anyway.
pub const MAX_REPEAT: u16 = 1000;

/// A 1-based, non-zero grid line index (negative counts from the end).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridLine(pub i16);

/// The number of a percentage (`"-12.5%"`) or a flexible size (`"2fr"`),
/// written as the schema's `Percent` and `Fr` patterns allow: digits, then
/// optionally `.` and more digits; a percentage may start with `-`.
///
/// The patterns bound the digits as written, so the number keeps where it
/// stands against a bound: digits past a whole number (`"10000.0001"`,
/// which is `10000` as an `f32`) read as the next `f32` away from zero,
/// past a bound of `10000`, and digits that are not all zero never read
/// as 0, so a tiny negative stays negative.
fn parse_suffixed(s: &str, suffix: &str) -> Option<f32> {
    let n = s.strip_suffix(suffix)?;
    let unsigned = match suffix {
        "%" => n.strip_prefix('-').unwrap_or(n),
        _ => n,
    };
    let (int, frac) = unsigned.split_once('.').unwrap_or((unsigned, "0"));
    let digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    if !(digits(int) && digits(frac)) {
        return None;
    }
    let v = n.parse::<f32>().ok().filter(|v| v.is_finite())?;
    let away = |v: f32| {
        if n.starts_with('-') {
            v.next_down()
        } else {
            v.next_up()
        }
    };
    if v.fract() == 0.0 && v.abs() < 16_777_216.0 {
        let whole = int.trim_start_matches('0');
        let written = if whole.len() > 8 {
            u32::MAX
        } else {
            whole.parse().unwrap_or(0)
        };
        let fraction = frac.bytes().any(|b| b != b'0');
        let at = v.abs() as u32;
        if written > at || (written == at && fraction) {
            return Some(away(v));
        }
    }
    Some(v)
}

/// A percentage (`"50%"`) as a fraction, as [`parse_suffixed`] reads it:
/// one that is not 0 does not become 0.
fn percent(s: &str) -> Option<f32> {
    let p = parse_suffixed(s, "%")?;
    let f = p / 100.0;
    Some(if f == 0.0 && p != 0.0 {
        f32::from_bits(1).copysign(p)
    } else {
        f
    })
}

/// A `Deserialize` for `$ty` from a number or a string. The string arm
/// gives `Option<$ty>` (`None`: "expected {expecting}"), or after
/// `@result` a `Result<$ty, String>` with its own message.
macro_rules! num_or_str_visitor {
    ($ty:ident, $expecting:expr, |$v:ident| $num:expr, |$s:ident| @result $str:expr) => {
        impl<'de> Deserialize<'de> for $ty {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct V;
                impl<'de> Visitor<'de> for V {
                    type Value = $ty;
                    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                        f.write_str($expecting)
                    }
                    fn visit_f64<E: de::Error>(self, $v: f64) -> Result<$ty, E> {
                        $num
                    }
                    fn visit_i64<E: de::Error>(self, v: i64) -> Result<$ty, E> {
                        self.visit_f64(v as f64)
                    }
                    fn visit_u64<E: de::Error>(self, v: u64) -> Result<$ty, E> {
                        self.visit_f64(v as f64)
                    }
                    fn visit_str<E: de::Error>(self, $s: &str) -> Result<$ty, E> {
                        let r: Result<$ty, String> = $str;
                        r.map_err(E::custom)
                    }
                }
                d.deserialize_any(V)
            }
        }
    };
    ($ty:ident, $expecting:expr, |$v:ident| $num:expr, |$s:ident| $str:expr) => {
        num_or_str_visitor!($ty, $expecting, |$v| $num, |$s| @result $str.ok_or_else(|| {
            format!("[INVALID_VALUE] expected {}, found \"{}\"", $expecting, $s)
        }));
    };
}

fn finite<E: de::Error>(v: f64) -> Result<f32, E> {
    let f = v as f32;
    if f.is_finite() {
        Ok(f)
    } else {
        Err(E::custom(
            "[OUT_OF_RANGE] number is not a finite 32-bit float",
        ))
    }
}

num_or_str_visitor!(
    Length,
    "a number of points, a percentage like \"50%\", or \"auto\"",
    |v| finite(v).map(Length::Points),
    |s| if s == "auto" {
        Some(Length::Auto)
    } else {
        percent(s).map(Length::Percent)
    }
);

num_or_str_visitor!(
    LengthPercent,
    "a number of points or a percentage like \"50%\"",
    |v| finite(v).map(LengthPercent::Points),
    |s| percent(s).map(LengthPercent::Percent)
);

/// One axis of an [`ObjectPosition`]: a percentage, or that axis's keywords
/// (`start`, `"center"`, `end`) as 0 %, 50 % and 100 %.
fn position_axis(s: &str, start: &str, end: &str) -> Option<LengthPercent> {
    let fraction = match s {
        "center" => 0.5,
        _ if s == start => 0.0,
        _ if s == end => 1.0,
        _ => percent(s)?,
    };
    Some(LengthPercent::Percent(fraction))
}

/// The horizontal axis of an [`ObjectPosition`].
struct PositionX(LengthPercent);
/// The vertical axis of an [`ObjectPosition`].
struct PositionY(LengthPercent);

num_or_str_visitor!(
    PositionX,
    "a number of points, a percentage, \"left\", \"center\" or \"right\"",
    |v| finite(v).map(|p| PositionX(LengthPercent::Points(p))),
    |s| position_axis(s, "left", "right").map(PositionX)
);

num_or_str_visitor!(
    PositionY,
    "a number of points, a percentage, \"top\", \"center\" or \"bottom\"",
    |v| finite(v).map(|p| PositionY(LengthPercent::Points(p))),
    |s| position_axis(s, "top", "bottom").map(PositionY)
);

impl<'de> Deserialize<'de> for super::BorderSpacing {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = super::BorderSpacing;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a length in points or an [x, y] pair")
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Self::Value, E> {
                let v = finite(v)?;
                Ok(super::BorderSpacing { x: v, y: v })
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
                self.visit_f64(v as f64)
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
                self.visit_f64(v as f64)
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let x: f32 = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(0, &self))?;
                let y: f32 = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(1, &self))?;
                if seq.next_element::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::invalid_length(3, &self));
                }
                Ok(super::BorderSpacing { x, y })
            }
        }
        d.deserialize_any(V)
    }
}

impl<'de> Deserialize<'de> for ObjectPosition {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = ObjectPosition;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an [x, y] pair")
            }
            fn visit_seq<A: de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<ObjectPosition, A::Error> {
                let PositionX(x) = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(0, &self))?;
                let PositionY(y) = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(1, &self))?;
                if seq.next_element::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::invalid_length(3, &self));
                }
                Ok(ObjectPosition { x, y })
            }
        }
        d.deserialize_seq(V)
    }
}

impl<'de> Deserialize<'de> for BorderRadius {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = BorderRadius;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a radius in points or a per-corner object")
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<BorderRadius, E> {
                finite(v).map(BorderRadius::Uniform)
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<BorderRadius, E> {
                self.visit_f64(v as f64)
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<BorderRadius, E> {
                self.visit_f64(v as f64)
            }
            fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<BorderRadius, A::Error> {
                Corners::deserialize(de::value::MapAccessDeserializer::new(map))
                    .map(BorderRadius::Corners)
            }
        }
        d.deserialize_any(V)
    }
}

impl<'de> Deserialize<'de> for BorderStyles {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = BorderStyles;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("\"solid\", \"dashed\", \"dotted\" or a per-side object")
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<BorderStyles, E> {
                BorderStyle::deserialize(de::value::StrDeserializer::<E>::new(s))
                    .map(BorderStyles::Uniform)
            }
            fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<BorderStyles, A::Error> {
                OptEdges::<BorderStyle>::deserialize(de::value::MapAccessDeserializer::new(map))
                    .map(BorderStyles::Sides)
            }
        }
        d.deserialize_any(V)
    }
}

impl<'de> Deserialize<'de> for PageFilter {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = PageFilter;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("\"first\", \"last\", \"notFirst\", \"notLast\", \"odd\", \"even\" or an array of page numbers")
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<PageFilter, E> {
                PagePattern::deserialize(de::value::StrDeserializer::<E>::new(s))
                    .map(PageFilter::Pattern)
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, seq: A) -> Result<PageFilter, A::Error> {
                Vec::<Int<i32>>::deserialize(de::value::SeqAccessDeserializer::new(seq))
                    .map(|v| PageFilter::List(v.into_iter().map(|i| i.0).collect()))
            }
        }
        d.deserialize_any(V)
    }
}

impl<'de> Deserialize<'de> for FieldValue {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = FieldValue;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a string, or an array of strings")
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<FieldValue, E> {
                Ok(FieldValue::One(s.to_string()))
            }
            fn visit_string<E: de::Error>(self, s: String) -> Result<FieldValue, E> {
                Ok(FieldValue::One(s))
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, seq: A) -> Result<FieldValue, A::Error> {
                Vec::<String>::deserialize(de::value::SeqAccessDeserializer::new(seq))
                    .map(|v| FieldValue::Many(shrink(v)))
            }
        }
        d.deserialize_any(V)
    }
}

impl<'de> Deserialize<'de> for TransformOp {
    /// An object with exactly one key. serde's externally tagged enum
    /// reports a second key, or none, as malformed input with no path.
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = TransformOp;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a transform function: an object with one key")
            }
            fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<TransformOp, A::Error> {
                const ONE_KEY: &str = "[INVALID_VALUE] a transform function is an object with exactly one key: `translate`, `scale`, `rotate`, `skew` or `matrix`";
                let Some(key) = map.next_key::<String>()? else {
                    return Err(de::Error::custom(ONE_KEY));
                };
                let op = match key.as_str() {
                    "translate" => TransformOp::Translate(map.next_value()?),
                    "scale" => TransformOp::Scale(map.next_value()?),
                    "rotate" => TransformOp::Rotate(map.next_value()?),
                    "skew" => TransformOp::Skew(map.next_value()?),
                    "matrix" => TransformOp::Matrix(map.next_value()?),
                    _ => {
                        return Err(de::Error::custom(format_args!(
                            "[INVALID_VALUE] unknown transform function `{key}`, expected `translate`, `scale`, `rotate`, `skew` or `matrix`"
                        )))
                    }
                };
                if map.next_key::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::custom(ONE_KEY));
                }
                Ok(op)
            }
        }
        d.deserialize_map(V)
    }
}

impl<'de> Deserialize<'de> for Gradient {
    /// An object with exactly one key, as [`TransformOp`].
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Gradient;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a gradient: an object with one key")
            }
            fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Gradient, A::Error> {
                const ONE_KEY: &str = "[INVALID_VALUE] a gradient is an object with exactly one key: `linear` or `radial`";
                let Some(key) = map.next_key::<String>()? else {
                    return Err(de::Error::custom(ONE_KEY));
                };
                let gradient = match key.as_str() {
                    "linear" => Gradient::Linear(map.next_value()?),
                    "radial" => Gradient::Radial(map.next_value()?),
                    _ => {
                        return Err(de::Error::custom(format_args!(
                        "[INVALID_VALUE] unknown gradient `{key}`, expected `linear` or `radial`"
                    )))
                    }
                };
                if map.next_key::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::custom(ONE_KEY));
                }
                Ok(gradient)
            }
        }
        d.deserialize_map(V)
    }
}

impl<'de> Deserialize<'de> for ShapeOutside {
    /// An object with exactly one key, as [`TransformOp`].
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = ShapeOutside;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a shape: an object with one key")
            }
            fn visit_map<A: de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<ShapeOutside, A::Error> {
                const ONE_KEY: &str = "[INVALID_VALUE] a shape is an object with exactly one key: `circle`, `ellipse`, `inset` or `polygon`";
                let Some(key) = map.next_key::<String>()? else {
                    return Err(de::Error::custom(ONE_KEY));
                };
                let shape = match key.as_str() {
                    "circle" => ShapeOutside::Circle(map.next_value()?),
                    "ellipse" => ShapeOutside::Ellipse(map.next_value()?),
                    "inset" => ShapeOutside::Inset(map.next_value()?),
                    "polygon" => ShapeOutside::Polygon(map.next_value()?),
                    _ => {
                        return Err(de::Error::custom(format_args!(
                            "[INVALID_VALUE] unknown shape `{key}`, expected `circle`, `ellipse`, `inset` or `polygon`"
                        )))
                    }
                };
                if map.next_key::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::custom(ONE_KEY));
                }
                Ok(shape)
            }
        }
        d.deserialize_map(V)
    }
}

const BREADTH: &str =
    "a number of points, a percentage, \"<n>fr\", \"auto\", \"min-content\" or \"max-content\"";

fn breadth_str(s: &str) -> Option<TrackBreadth> {
    match s {
        "auto" => Some(TrackBreadth::Auto),
        "min-content" => Some(TrackBreadth::MinContent),
        "max-content" => Some(TrackBreadth::MaxContent),
        _ => parse_suffixed(s, "fr")
            .map(TrackBreadth::Fr)
            .or_else(|| percent(s).map(TrackBreadth::Percent)),
    }
}

num_or_str_visitor!(
    TrackBreadth,
    BREADTH,
    |v| finite(v).map(TrackBreadth::Points),
    |s| breadth_str(s)
);

num_or_str_visitor!(
    RepeatCount,
    "an integer repeat count, \"auto-fill\" or \"auto-fit\"",
    |v| if v.fract() == 0.0 && (1.0..=f64::from(MAX_REPEAT)).contains(&v) {
        Ok(RepeatCount::Count(v as u16))
    } else {
        Err(de::Error::custom(format_args!(
            "[OUT_OF_RANGE] repeat count must be an integer within 1..={MAX_REPEAT}, found {v}"
        )))
    },
    |s| match s {
        "auto-fill" => Some(RepeatCount::AutoFill),
        "auto-fit" => Some(RepeatCount::AutoFit),
        _ => None,
    }
);

/// Object form of a track: `{min, max}`, `{fitContent}` or, in templates
/// only, `{repeat, tracks}`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RawTrack {
    min: Option<TrackBreadth>,
    max: Option<TrackBreadth>,
    fit_content: Option<LengthPercent>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RawTemplateTrack {
    min: Option<TrackBreadth>,
    max: Option<TrackBreadth>,
    fit_content: Option<LengthPercent>,
    repeat: Option<RepeatCount>,
    tracks: Option<Vec<TrackSize>>,
}

const TRACK_OBJECT: &str =
    "[INVALID_VALUE] a track object is either `{min, max}` or `{fitContent}`";

fn track_object(
    min: Option<TrackBreadth>,
    max: Option<TrackBreadth>,
    fit: Option<LengthPercent>,
) -> Result<TrackSize, &'static str> {
    match (min, max, fit) {
        (Some(TrackBreadth::Fr(_)), Some(_), None) => {
            Err("[INVALID_VALUE] the `min` of a minmax track cannot be a flexible (fr) size")
        }
        (Some(min), Some(max), None) => Ok(TrackSize::MinMax(min, max)),
        (None, None, Some(f)) => Ok(TrackSize::FitContent(f)),
        _ => Err(TRACK_OBJECT),
    }
}

struct TrackVisitor<const TEMPLATE: bool>;

impl<'de, const TEMPLATE: bool> Visitor<'de> for TrackVisitor<TEMPLATE> {
    type Value = GridTrack;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{BREADTH}, or a track object")
    }
    fn visit_f64<E: de::Error>(self, v: f64) -> Result<GridTrack, E> {
        let b = finite(v).map(TrackBreadth::Points)?;
        Ok(GridTrack::Single(TrackSize::Breadth(b)))
    }
    fn visit_i64<E: de::Error>(self, v: i64) -> Result<GridTrack, E> {
        self.visit_f64(v as f64)
    }
    fn visit_u64<E: de::Error>(self, v: u64) -> Result<GridTrack, E> {
        self.visit_f64(v as f64)
    }
    fn visit_str<E: de::Error>(self, s: &str) -> Result<GridTrack, E> {
        breadth_str(s)
            .map(|b| GridTrack::Single(TrackSize::Breadth(b)))
            .ok_or_else(|| {
                E::custom(format_args!(
                    "[INVALID_VALUE] expected {BREADTH}, found \"{s}\""
                ))
            })
    }
    fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<GridTrack, A::Error> {
        let d = de::value::MapAccessDeserializer::new(map);
        if !TEMPLATE {
            let r = RawTrack::deserialize(d)?;
            return track_object(r.min, r.max, r.fit_content)
                .map(GridTrack::Single)
                .map_err(de::Error::custom);
        }
        let r = RawTemplateTrack::deserialize(d)?;
        match (r.repeat, r.tracks) {
            (None, None) => track_object(r.min, r.max, r.fit_content)
                .map(GridTrack::Single)
                .map_err(de::Error::custom),
            (Some(n), Some(t)) if r.min.is_none() && r.max.is_none() && r.fit_content.is_none() => {
                if t.is_empty() {
                    return Err(de::Error::custom(
                        "[INVALID_VALUE] `repeat` needs at least one track",
                    ));
                }
                Ok(GridTrack::Repeat(n, t.into_boxed_slice()))
            }
            _ => Err(de::Error::custom(
                "[INVALID_VALUE] a repeat object has exactly `repeat` and `tracks`",
            )),
        }
    }
}

impl<'de> Deserialize<'de> for TrackSize {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        match d.deserialize_any(TrackVisitor::<false>)? {
            GridTrack::Single(t) => Ok(t),
            GridTrack::Repeat(..) => Err(de::Error::custom(TRACK_OBJECT)),
        }
    }
}

impl<'de> Deserialize<'de> for GridTrack {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(TrackVisitor::<true>)
    }
}

impl<'de> Deserialize<'de> for GridLine {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let Int(v) = Int::<i128>::deserialize(d)?;
        if v == 0 || v.unsigned_abs() > i16::MAX as u128 {
            return Err(de::Error::custom(
                "[OUT_OF_RANGE] grid line must be a non-zero integer within ±32767",
            ));
        }
        Ok(GridLine(v as i16))
    }
}

/// An integer of type `T`, read as any integer: one past `T`'s range is
/// `OUT_OF_RANGE`, like one past a bound the schema states (serde would
/// call it `INVALID_VALUE`). The schema states `T`'s range where it has no
/// tighter bound.
struct Int<T>(T);

impl<'de, T: TryFrom<i128>> Deserialize<'de> for Int<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl Visitor<'_> for V {
            type Value = i128;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an integer")
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<i128, E> {
                Ok(v.into())
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<i128, E> {
                Ok(v.into())
            }
            /// An integer written as a float (`400.0`), as JSON Schema
            /// reads it; a whole number past `i128` saturates, and is out
            /// of range as `T`.
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<i128, E> {
                if v.fract() == 0.0 {
                    Ok(v as i128)
                } else {
                    Err(E::invalid_type(de::Unexpected::Float(v), &self))
                }
            }
        }
        let v = d.deserialize_i64(V)?;
        T::try_from(v)
            .map(Int)
            .map_err(|_| de::Error::custom(format_args!("[OUT_OF_RANGE] {v} is out of range")))
    }
}

/// `deserialize_with` for an integer field: see [`Int`].
pub(super) fn int<'de, D: Deserializer<'de>, T: TryFrom<i128>>(d: D) -> Result<T, D::Error> {
    Int::deserialize(d).map(|i| i.0)
}

/// [`int`] for an optional field (with `#[serde(default)]`).
pub(super) fn opt_int<'de, D: Deserializer<'de>, T: TryFrom<i128>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<Int<T>>::deserialize(d).map(|o| o.map(|i| i.0))
}

/// `deserialize_with` for [`TextRun::font_features`]: an object of feature
/// tags to integer values, kept in the order written (validation checks
/// the tags, values and count).
pub(super) fn font_features<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<Box<[FontFeature]>>, D::Error> {
    tag_map(
        d,
        "an object of OpenType feature tags to integers",
        |tag, Int(value)| FontFeature { tag, value },
    )
}

/// `deserialize_with` for [`FontDecl::variations`]: an object of axis tags
/// to numbers, kept in the order written (validation checks the tags,
/// values and count).
///
/// [`FontDecl::variations`]: super::FontDecl::variations
pub(super) fn font_variations<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<Box<[FontVariation]>>, D::Error> {
    tag_map(
        d,
        "an object of variation axis tags to numbers",
        |tag, value| FontVariation { tag, value },
    )
}

/// An optional object of tags to values, as `make` turns each entry into
/// a `T`, in the order written.
fn tag_map<'de, D, V, T>(
    d: D,
    expecting: &'static str,
    make: fn(String, V) -> T,
) -> Result<Option<Box<[T]>>, D::Error>
where
    D: Deserializer<'de>,
    V: Deserialize<'de>,
{
    struct Entries<V, T> {
        expecting: &'static str,
        make: fn(String, V) -> T,
    }
    impl<'de, V: Deserialize<'de>, T> Visitor<'de> for Entries<V, T> {
        type Value = Box<[T]>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str(self.expecting)
        }
        fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut out = Vec::new();
            while let Some((tag, value)) = map.next_entry::<String, V>()? {
                out.push((self.make)(tag, value));
            }
            Ok(out.into_boxed_slice())
        }
    }
    impl<'de, V: Deserialize<'de>, T> de::DeserializeSeed<'de> for Entries<V, T> {
        type Value = Box<[T]>;
        fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
            d.deserialize_map(self)
        }
    }
    struct Optional<V, T>(Entries<V, T>);
    impl<'de, V: Deserialize<'de>, T> Visitor<'de> for Optional<V, T> {
        type Value = Option<Box<[T]>>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str(self.0.expecting)
        }
        fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
            de::DeserializeSeed::deserialize(self.0, d).map(Some)
        }
    }
    d.deserialize_option(Optional(Entries { expecting, make }))
}

/// `deserialize_with` for a list that, when present, has at least one item
/// (the schema's `minItems: 1`), whatever its owner.
pub(super) fn non_empty<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Vec<T>, D::Error> {
    let v = Vec::<T>::deserialize(d)?;
    if v.is_empty() {
        return Err(de::Error::custom(
            "[INVALID_VALUE] the list needs at least one item",
        ));
    }
    Ok(v)
}

/// `deserialize_with` for [`super::GridPlacement::span`]: at least one track.
pub(super) fn grid_span<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u16>, D::Error> {
    let Some(Int(v)) = Option::<Int<i128>>::deserialize(d)? else {
        return Ok(None);
    };
    match u16::try_from(v) {
        Ok(n) if n >= 1 => Ok(Some(n)),
        _ => Err(de::Error::custom(
            "[OUT_OF_RANGE] grid span must be an integer within [1, 65535]",
        )),
    }
}

num_or_str_visitor!(
    ColumnWidth,
    "points, \"<n>fr\" or \"auto\"",
    |v| if v > 0.0 && v.is_finite() {
        Ok(ColumnWidth::Points(v as f32))
    } else {
        Err(E::custom(format_args!(
            "[OUT_OF_RANGE] column width must be a positive number, found {v}"
        )))
    },
    |s| @result match parse_suffixed(s, "fr") {
        _ if s == "auto" => Ok(ColumnWidth::Auto),
        Some(v) if v > 0.0 => Ok(ColumnWidth::Fr(v)),
        Some(_) => Err(format!(
            "[OUT_OF_RANGE] column width must be positive, found \"{s}\""
        )),
        None => Err(format!(
            "[INVALID_VALUE] column width must be points, \"<n>fr\" or \"auto\", found \"{s}\""
        )),
    }
);

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum NodeType {
    Box,
    Text,
    Image,
    Table,
    PageBreak,
    Spacer,
    Field,
    Note,
    Attachment,
}

/// Properties that most node types take.
const COMMON: &[&str] = &[
    "style", "break", "link", "linkSlop", "bookmark", "pages", "debug",
];

impl NodeType {
    #[cfg(test)]
    pub(super) const ALL: [Self; 9] = [
        Self::Box,
        Self::Text,
        Self::Image,
        Self::Table,
        Self::PageBreak,
        Self::Spacer,
        Self::Field,
        Self::Note,
        Self::Attachment,
    ];

    /// The `type` value.
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Box => "box",
            Self::Text => "text",
            Self::Image => "image",
            Self::Table => "table",
            Self::PageBreak => "pageBreak",
            Self::Spacer => "spacer",
            Self::Field => "field",
            Self::Note => "note",
            Self::Attachment => "attachment",
        }
    }

    /// The properties a node of this type takes, besides `type` and `id`.
    pub(super) fn fields(self) -> impl Iterator<Item = &'static str> {
        let (common, own): (&[&str], &[&str]) = match self {
            Self::Box => (COMMON, &["children", "backgroundImage", "role", "alt"]),
            Self::Text => (COMMON, &["runs", "role", "font", "size", "color"]),
            Self::Image => (
                COMMON,
                &[
                    "src",
                    "data",
                    "page",
                    "objectFit",
                    "objectPosition",
                    "alt",
                    "role",
                ],
            ),
            Self::Table => (COMMON, &["columns", "headerRows", "rows"]),
            Self::PageBreak => (&[], &[]),
            Self::Spacer => (COMMON, &[]),
            Self::Field => (
                &["style", "break", "pages", "debug"],
                payload_fields::<Field>(),
            ),
            Self::Note => (
                &["style", "break", "pages", "debug"],
                payload_fields::<Note>(),
            ),
            Self::Attachment => (
                &["style", "break", "pages", "debug"],
                payload_fields::<Attachment>(),
            ),
        };
        common.iter().chain(own).copied()
    }
}

/// Every field any node type may carry. Converted into [`Node`] with
/// per-type checks so that a field on the wrong node type is reported as
/// `UNKNOWN_FIELD` at its own path.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RawNode {
    #[serde(rename = "type")]
    ty: NodeType,
    id: Option<String>,
    /// Boxed: the parser's frame for each level of nesting holds it.
    style: Option<Box<Style>>,
    #[serde(rename = "break")]
    brk: Option<Break>,
    link: Option<Box<str>>,
    #[serde(default, deserialize_with = "opt_boxed_edges")]
    link_slop: Option<Box<Edges<f32>>>,
    bookmark: Option<Box<Bookmark>>,
    pages: Option<Box<PageFilter>>,
    debug: Option<bool>,
    children: Option<Vec<Node>>,
    runs: Option<Vec<TextRun>>,
    src: Option<String>,
    data: Option<String>,
    #[serde(default, deserialize_with = "opt_int")]
    page: Option<u32>,
    object_fit: Option<ImageFit>,
    object_position: Option<ObjectPosition>,
    alt: Option<String>,
    columns: Option<Vec<ColumnSpec>>,
    #[serde(default, deserialize_with = "opt_int")]
    header_rows: Option<u32>,
    rows: Option<Vec<TableRow>>,
    background_image: Option<Box<BackgroundImage>>,
    role: Option<Role>,
}

/// Drops the spare capacity serde leaves when growing a `Vec` of unknown
/// length. Node vectors are short and numerous (one per table cell), so the
/// slack would otherwise be most of a large document's memory.
fn shrink<T>(mut v: Vec<T>) -> Vec<T> {
    v.shrink_to_fit();
    v
}

/// `deserialize_with` form of [`shrink`].
pub(crate) fn shrunk<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Vec::<T>::deserialize(d).map(shrink)
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Node;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a node object")
            }
            fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<Node, A::Error> {
                let mut payload = Payload::new();
                let raw =
                    RawNode::deserialize(de::value::MapAccessDeserializer::new(PayloadApart {
                        map,
                        payload: &mut payload,
                        apart: is_payload_key,
                    }))?;
                node(raw, payload).map_err(de::Error::custom)
            }
        }
        d.deserialize_map(V)
    }
}

/// The payload keys of a node (those of a field, a note or an attachment),
/// read apart from its own.
type Payload = serde_json::Map<String, serde_json::Value>;

/// The keys of the derived struct `T`: the list its `Deserialize` hands to
/// `deserialize_struct`.
fn struct_fields<T: de::DeserializeOwned>() -> &'static [&'static str] {
    struct Probe<'a>(&'a mut &'static [&'static str]);
    impl<'de> Deserializer<'de> for Probe<'_> {
        type Error = de::value::Error;
        fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Self::Error> {
            Err(de::Error::custom("probe"))
        }
        fn deserialize_struct<V: Visitor<'de>>(
            self,
            _: &'static str,
            fields: &'static [&'static str],
            _: V,
        ) -> Result<V::Value, Self::Error> {
            *self.0 = fields;
            Err(de::Error::custom("probe"))
        }
        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
            bytes byte_buf option unit unit_struct newtype_struct seq tuple
            tuple_struct map enum identifier ignored_any
        }
    }
    let mut fields: &'static [&'static str] = &[];
    let _ = T::deserialize(Probe(&mut fields));
    fields
}

/// The keys of payload `T` ([`Field`], [`Note`] or [`Attachment`]).
fn payload_fields<T: de::DeserializeOwned + 'static>() -> &'static [&'static str] {
    use std::any::TypeId;
    use std::sync::OnceLock;
    static FIELDS: OnceLock<[(TypeId, &'static [&'static str]); 3]> = OnceLock::new();
    let all = FIELDS.get_or_init(|| {
        [
            (TypeId::of::<Field>(), struct_fields::<Field>()),
            (TypeId::of::<Note>(), struct_fields::<Note>()),
            (TypeId::of::<Attachment>(), struct_fields::<Attachment>()),
        ]
    });
    all.iter()
        .find(|(id, _)| *id == TypeId::of::<T>())
        .map_or(&[], |(_, f)| f)
}

/// Whether `key` belongs to a payload: the keys of every payload, sorted.
pub(super) fn is_payload_key(key: &str) -> bool {
    use std::sync::OnceLock;
    static KEYS: OnceLock<Vec<&'static str>> = OnceLock::new();
    if matches!(key, "type" | "style" | "children" | "runs" | "id") {
        return false;
    }
    KEYS.get_or_init(|| {
        let mut keys: Vec<_> = [
            payload_fields::<Field>(),
            payload_fields::<Note>(),
            payload_fields::<Attachment>(),
        ]
        .concat();
        keys.sort_unstable();
        keys.dedup();
        keys
    })
    .binary_search(&key)
    .is_ok()
}

/// A map key, borrowed from the input where it can be.
struct Key<'de>(std::borrow::Cow<'de, str>);

impl<'de> Deserialize<'de> for Key<'de> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Key<'de>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a key")
            }
            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Key<'de>, E> {
                Ok(Key(v.into()))
            }
            fn visit_str<E>(self, v: &str) -> Result<Key<'de>, E> {
                Ok(Key(v.to_owned().into()))
            }
            fn visit_string<E>(self, v: String) -> Result<Key<'de>, E> {
                Ok(Key(v.into()))
            }
        }
        d.deserialize_str(V)
    }
}

/// A node's map with its payload keys taken out into `payload`, for
/// [`RawNode`] to read the rest.
struct PayloadApart<'a, A> {
    map: A,
    payload: &'a mut Payload,
    apart: fn(&str) -> bool,
}

impl<'de, A: de::MapAccess<'de>> de::MapAccess<'de> for PayloadApart<'_, A> {
    type Error = A::Error;

    fn next_key_seed<K: de::DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, A::Error> {
        while let Some(Key(key)) = self.map.next_key::<Key<'de>>()? {
            if !(self.apart)(&key) {
                return seed.deserialize(key.as_ref().into_deserializer()).map(Some);
            }
            if self.payload.contains_key(key.as_ref()) {
                return Err(de::Error::custom(format_args!("duplicate field `{key}`")));
            }
            let value = self.map.next_value()?;
            self.payload.insert(key.into_owned(), value);
        }
        Ok(None)
    }

    fn next_value_seed<V: de::DeserializeSeed<'de>>(
        &mut self,
        seed: V,
    ) -> Result<V::Value, A::Error> {
        self.map.next_value_seed(seed)
    }
}

/// Payload `T` from the keys read apart, with an error at its own path.
fn payload<T: de::DeserializeOwned>(keys: Payload) -> Result<Box<T>, String> {
    serde_path_to_error::deserialize(serde_json::Value::Object(keys))
        .map(Box::new)
        .map_err(|e| {
            let path = crate::validate::format_path(e.path());
            let raw = e.into_inner().to_string();
            let e = crate::validate::classify(path, &raw);
            let message = if e.code == crate::ValidationCode::UnknownField {
                &raw
            } else {
                &e.message
            };
            if e.path.is_empty() {
                format!("[{}] {message}", e.code.as_str())
            } else {
                format!("[{}@{}] {message}", e.code.as_str(), e.path)
            }
        })
}

/// The node `r` reads, with the payload keys read apart.
fn node(r: RawNode, payload_keys: Payload) -> Result<Node, String> {
    let type_name = r.ty.name();
    let present = [
        ("style", r.style.is_some()),
        ("break", r.brk.is_some()),
        ("link", r.link.is_some()),
        ("linkSlop", r.link_slop.is_some()),
        ("bookmark", r.bookmark.is_some()),
        ("pages", r.pages.is_some()),
        ("debug", r.debug.is_some()),
        ("children", r.children.is_some()),
        ("runs", r.runs.is_some()),
        ("src", r.src.is_some()),
        ("data", r.data.is_some()),
        ("page", r.page.is_some()),
        ("objectFit", r.object_fit.is_some()),
        ("objectPosition", r.object_position.is_some()),
        ("alt", r.alt.is_some()),
        ("columns", r.columns.is_some()),
        ("headerRows", r.header_rows.is_some()),
        ("rows", r.rows.is_some()),
        ("backgroundImage", r.background_image.is_some()),
        ("role", r.role.is_some()),
    ];
    if let Some((field, _)) = present
        .iter()
        .find(|(f, set)| *set && !r.ty.fields().any(|a| a == *f))
    {
        return Err(format!(
            "[UNKNOWN_FIELD@{field}] field `{field}` is not allowed on a `{type_name}` node"
        ));
    }
    if !matches!(
        r.ty,
        NodeType::Text | NodeType::Field | NodeType::Note | NodeType::Attachment
    ) {
        if let Some(field) = payload_keys.keys().next() {
            return Err(format!(
                "[UNKNOWN_FIELD@{field}] field `{field}` is not allowed on a `{type_name}` node"
            ));
        }
    }
    let missing = |field: &str| format!("[MISSING_FIELD] `{type_name}` node requires `{field}`");

    let kind = match r.ty {
        NodeType::Box => NodeKind::Box {
            children: shrink(r.children.unwrap_or_default()),
            alt: r.alt,
        },
        NodeType::Text => {
            let defaults: Box<TextDefaults> = if payload_keys.is_empty() {
                Box::new(TextDefaults::NONE)
            } else {
                payload(payload_keys)?
            };
            let mut runs = shrink(r.runs.ok_or_else(|| missing("runs"))?);
            defaults.give(&mut runs)?;
            NodeKind::Text { runs }
        }
        NodeType::Image => {
            let source = image_source(r.src, r.data, "an `image` node")?;
            NodeKind::Image {
                source,
                page: r.page.unwrap_or(1),
                fit: r.object_fit.unwrap_or_default(),
                object_position: r.object_position.unwrap_or_default(),
                alt: r.alt,
            }
        }
        NodeType::Table => NodeKind::Table(Table {
            columns: r.columns.ok_or_else(|| missing("columns"))?,
            header_rows: r.header_rows.unwrap_or(0),
            rows: shrink(r.rows.ok_or_else(|| missing("rows"))?),
        }),
        NodeType::PageBreak => NodeKind::PageBreak,
        NodeType::Spacer => NodeKind::Spacer,
        NodeType::Field => NodeKind::Field(payload(payload_keys)?),
        NodeType::Note => NodeKind::Note(payload(payload_keys)?),
        NodeType::Attachment => NodeKind::Attachment(payload(payload_keys)?),
    };
    Ok(Node {
        id: r.id,
        style: r
            .style
            .map(|s| super::NodeStyle::new(*s))
            .unwrap_or_default(),
        brk: r.brk.unwrap_or_default(),
        link: r.link,
        link_slop: r.link_slop,
        bookmark: r.bookmark,
        pages: r.pages,
        debug: r.debug.unwrap_or(false),
        background_image: r.background_image,
        role: r.role,
        kind,
    })
}

/// What a text node gives its runs: the `font`, `size` and `color` of
/// those that set none.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TextDefaults {
    font: Option<String>,
    size: Option<f32>,
    #[serde(default, deserialize_with = "opt_color")]
    color: Option<super::Color>,
}

impl TextDefaults {
    /// A text node that gives its runs nothing.
    const NONE: Self = Self {
        font: None,
        size: None,
        color: None,
    };

    /// Gives `runs` what they leave to their text node. An icon's colour is
    /// its own: a note or an attachment keeps its default.
    fn give(&self, runs: &mut [TextRun]) -> Result<(), String> {
        if let Some(size) = self.size {
            let max = crate::validate::MAX_FONT_SIZE;
            if !(size > 0.0 && size <= max) {
                return Err(format!("[OUT_OF_RANGE@size] must be within (0, {max}]"));
            }
        }
        for (i, run) in runs.iter_mut().enumerate() {
            let missing = |key: &str| {
                format!(
                    "[MISSING_FIELD@runs[{i}]] a run takes `{key}` from itself or from its text node, which sets none"
                )
            };
            if run.font == INHERITED_FONT {
                run.font = self.font.clone().ok_or_else(|| missing("font"))?;
            }
            if run.size.is_nan() {
                run.size = self.size.ok_or_else(|| missing("size"))?;
            }
            if run.color.is_none() && !run.is_icon() {
                run.color = self.color;
            }
        }
        Ok(())
    }
}

/// What a run is: its `kind`, `"text"` when left out.
#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum RunKind {
    Text,
    PageNumber,
    TotalPages,
    BookmarkTitle,
    Leader,
    Image,
    Note,
    Attachment,
}

impl RunKind {
    #[cfg(test)]
    pub(super) const ALL: [Self; 8] = [
        Self::Text,
        Self::PageNumber,
        Self::TotalPages,
        Self::BookmarkTitle,
        Self::Leader,
        Self::Image,
        Self::Note,
        Self::Attachment,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::PageNumber => "pageNumber",
            Self::TotalPages => "totalPages",
            Self::BookmarkTitle => "bookmarkTitle",
            Self::Leader => "leader",
            Self::Image => "image",
            Self::Note => "note",
            Self::Attachment => "attachment",
        }
    }

    /// The keys a run of this kind takes besides those of every run.
    pub(super) fn fields(self) -> &'static [&'static str] {
        match self {
            Self::Text => &["text", "footnote"],
            Self::PageNumber => &["of"],
            Self::TotalPages => &[],
            Self::BookmarkTitle => &["level"],
            Self::Leader => &["pattern"],
            Self::Image => run_payload_fields::<RunImage>(),
            Self::Note => run_payload_fields::<Note>(),
            Self::Attachment => run_payload_fields::<Attachment>(),
        }
    }
}

/// The keys of an image, note or attachment run's payload `T`: those of
/// [`RawRunImage`], [`Note`] or [`Attachment`], but `color`, which every
/// run takes.
fn run_payload_fields<T: 'static>() -> &'static [&'static str] {
    use std::any::TypeId;
    use std::sync::OnceLock;
    static FIELDS: OnceLock<[(TypeId, Vec<&'static str>); 3]> = OnceLock::new();
    let all = FIELDS.get_or_init(|| {
        let without_color = |f: &'static [&'static str]| -> Vec<&'static str> {
            f.iter().copied().filter(|k| *k != "color").collect()
        };
        [
            (
                TypeId::of::<RunImage>(),
                without_color(struct_fields::<RawRunImage>()),
            ),
            (TypeId::of::<Note>(), without_color(struct_fields::<Note>())),
            (
                TypeId::of::<Attachment>(),
                without_color(struct_fields::<Attachment>()),
            ),
        ]
    });
    all.iter()
        .find(|(id, _)| *id == TypeId::of::<T>())
        .map_or(&[], |(_, f)| f.as_slice())
}

/// Whether `key` belongs to the payload of an image, note or attachment
/// run.
pub(super) fn is_run_payload_key(key: &str) -> bool {
    use std::sync::OnceLock;
    static KEYS: OnceLock<Vec<&'static str>> = OnceLock::new();
    if matches!(key, "text" | "font" | "size" | "color" | "kind") {
        return false;
    }
    KEYS.get_or_init(|| {
        let mut keys = [
            run_payload_fields::<RunImage>(),
            run_payload_fields::<Note>(),
            run_payload_fields::<Attachment>(),
        ]
        .concat();
        keys.sort_unstable();
        keys.dedup();
        keys
    })
    .binary_search(&key)
    .is_ok()
}

/// A [`TextRun`] as written, but for the keys of its payload: what every
/// run takes, and the keys of the kinds without a payload.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RawRun {
    kind: Option<RunKind>,
    text: Option<String>,
    font: Option<String>,
    size: Option<f32>,
    #[serde(default, deserialize_with = "opt_color")]
    color: Option<super::Color>,
    letter_spacing: Option<f32>,
    decoration: Option<super::Decoration>,
    #[serde(default, deserialize_with = "opt_color")]
    decoration_color: Option<super::Color>,
    decoration_thickness: Option<f32>,
    decoration_style: Option<super::DecorationStyle>,
    of: Option<String>,
    #[serde(default, deserialize_with = "opt_int")]
    level: Option<u8>,
    pattern: Option<String>,
    footnote: Option<Box<Node>>,
    link: Option<String>,
    #[serde(default, deserialize_with = "opt_boxed_edges")]
    link_slop: Option<Box<Edges<f32>>>,
    hyphenate: Option<bool>,
    vertical_align: Option<RunAlign>,
    #[serde(default, deserialize_with = "font_features")]
    font_features: Option<Box<[FontFeature]>>,
}

impl<'de> Deserialize<'de> for TextRun {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = TextRun;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a run object")
            }
            fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<TextRun, A::Error> {
                let mut payload = Payload::new();
                let raw =
                    RawRun::deserialize(de::value::MapAccessDeserializer::new(PayloadApart {
                        map,
                        payload: &mut payload,
                        apart: is_run_payload_key,
                    }))?;
                run(raw, payload).map_err(de::Error::custom)
            }
        }
        d.deserialize_map(V)
    }
}

/// The font of a run that sets none, until its text node gives it one: no
/// font id holds a NUL.
const INHERITED_FONT: &str = "\0";

/// The run `r` reads, with the keys of its payload read apart. A run
/// without a `font` or a `size` has [`INHERITED_FONT`] and a NaN size
/// until its text node gives it them ([`TextDefaults::give`]).
fn run(mut r: RawRun, payload_keys: Payload) -> Result<TextRun, String> {
    use super::Placeholder;
    let kind = r.kind.unwrap_or(RunKind::Text);
    let name = kind.name();
    for (key, set) in [
        ("text", r.text.is_some()),
        ("of", r.of.is_some()),
        ("level", r.level.is_some()),
        ("pattern", r.pattern.is_some()),
        ("footnote", r.footnote.is_some()),
    ] {
        if set && !kind.fields().contains(&key) {
            return Err(format!(
                "[UNKNOWN_FIELD@{key}] field `{key}` is not allowed on a `{name}` run"
            ));
        }
    }
    if !matches!(kind, RunKind::Image | RunKind::Note | RunKind::Attachment) {
        if let Some(key) = payload_keys.keys().next() {
            return Err(format!(
                "[UNKNOWN_FIELD@{key}] field `{key}` is not allowed on a `{name}` run"
            ));
        }
    }
    let requires = |key: &str| format!("[MISSING_FIELD] a `{name}` run requires `{key}`");
    let mut out = TextRun {
        text: None,
        font: r.font.unwrap_or_else(|| INHERITED_FONT.to_owned()),
        font_key: None,
        size: r.size.unwrap_or(f32::NAN),
        color: None,
        letter_spacing: r.letter_spacing,
        decoration: r.decoration,
        decoration_color: r.decoration_color,
        decoration_thickness: r.decoration_thickness,
        decoration_style: r.decoration_style,
        placeholder: None,
        page_of: None,
        bookmark_title: None,
        leader: None,
        link: r.link,
        link_slop: r.link_slop,
        hyphenate: r.hyphenate,
        vertical_align: r.vertical_align,
        font_features: r.font_features,
        image: None,
        note: None,
        attachment: None,
        footnote: r.footnote,
    };
    match kind {
        RunKind::Text => out.text = Some(r.text.ok_or_else(|| requires("text"))?),
        RunKind::PageNumber => match r.of {
            Some(id) => out.page_of = Some(id),
            None => out.placeholder = Some(Placeholder::PageNumber),
        },
        RunKind::TotalPages => out.placeholder = Some(Placeholder::TotalPages),
        RunKind::BookmarkTitle => {
            out.bookmark_title = Some(r.level.ok_or_else(|| requires("level"))?);
        }
        RunKind::Leader => out.leader = Some(r.pattern.ok_or_else(|| requires("pattern"))?),
        RunKind::Image => out.image = Some(payload(payload_keys)?),
        RunKind::Note => {
            let mut note: Box<Note> = payload(payload_keys)?;
            note.color = r.color.take();
            out.note = Some(note);
        }
        RunKind::Attachment => {
            let mut attachment: Box<Attachment> = payload(payload_keys)?;
            attachment.color = r.color.take();
            out.attachment = Some(attachment);
        }
    }
    out.color = r.color;
    Ok(out)
}

/// The source of an image from its `src` and `data`, exactly one of which
/// `what` (for the message) must set.
fn image_source(
    src: Option<String>,
    data: Option<String>,
    what: &str,
) -> Result<ImageSource, String> {
    src_or_data(src, data, what, ImageSource::Ref, |d| {
        ImageSource::Inline(InlineData::new(d))
    })
}

/// `by_id(src)` or `inline(data)`, exactly one of which `what` (for the
/// message) must set.
fn src_or_data<T>(
    src: Option<String>,
    data: Option<String>,
    what: &str,
    by_id: impl FnOnce(String) -> T,
    inline: impl FnOnce(String) -> T,
) -> Result<T, String> {
    match (src, data) {
        (Some(s), None) => Ok(by_id(s)),
        (None, Some(d)) => Ok(inline(d)),
        (Some(_), Some(_)) => Err(format!(
            "[INVALID_VALUE@data] {what} takes either `src` or `data`, not both"
        )),
        (None, None) => Err(format!("[MISSING_FIELD] {what} requires `src` or `data`")),
    }
}

/// A [`BackgroundImage`] as written: `src` or `data`, checked on conversion.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RawBackgroundImage {
    src: Option<String>,
    data: Option<String>,
    object_fit: Option<ImageFit>,
    object_position: Option<ObjectPosition>,
}

impl TryFrom<RawBackgroundImage> for BackgroundImage {
    type Error = String;

    fn try_from(r: RawBackgroundImage) -> Result<Self, String> {
        Ok(Self {
            source: image_source(r.src, r.data, "`backgroundImage`")?,
            fit: r.object_fit.unwrap_or_default(),
            object_position: r.object_position.unwrap_or_default(),
        })
    }
}

/// A [`PdfPages`] as written: `src` or `data`, checked on conversion.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RawPdfPages {
    src: Option<String>,
    data: Option<String>,
    #[serde(default, deserialize_with = "opt_int")]
    from: Option<u32>,
    #[serde(default, deserialize_with = "opt_int")]
    to: Option<u32>,
    alt: Option<String>,
}

impl TryFrom<RawPdfPages> for PdfPages {
    type Error = String;

    fn try_from(r: RawPdfPages) -> Result<Self, String> {
        Ok(Self {
            source: image_source(r.src, r.data, "`pdf`")?,
            from: r.from,
            to: r.to,
            alt: r.alt,
        })
    }
}

/// An [`AttachmentDecl`] as written: `src` or `data`, checked on
/// conversion.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RawAttachmentDecl {
    name: String,
    src: Option<String>,
    data: Option<String>,
    mime_type: Option<String>,
    description: Option<String>,
    #[serde(default)]
    relationship: Relationship,
    modified: Option<String>,
}

impl TryFrom<RawAttachmentDecl> for AttachmentDecl {
    type Error = String;

    fn try_from(r: RawAttachmentDecl) -> Result<Self, String> {
        use crate::attachments::{FileSource, InlineFile};
        let source = src_or_data(r.src, r.data, "an attachment", FileSource::Ref, |d| {
            FileSource::Inline(InlineFile::new(d))
        })?;
        Ok(Self {
            name: r.name,
            source,
            mime_type: r.mime_type,
            description: r.description,
            relationship: r.relationship,
            modified: r.modified,
        })
    }
}

/// A [`RunImage`] as written: `src` or `data`, checked on conversion.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RawRunImage {
    src: Option<String>,
    data: Option<String>,
    width: Option<f32>,
    height: Option<f32>,
    object_fit: Option<ImageFit>,
    object_position: Option<ObjectPosition>,
    alt: Option<String>,
}

impl TryFrom<RawRunImage> for RunImage {
    type Error = String;

    fn try_from(r: RawRunImage) -> Result<Self, String> {
        Ok(Self {
            source: image_source(r.src, r.data, "an `image` run")?,
            width: r.width,
            height: r.height,
            fit: r.object_fit.unwrap_or_default(),
            object_position: r.object_position.unwrap_or_default(),
            alt: r.alt,
        })
    }
}

num_or_str_visitor!(
    BookmarkZoom,
    "page, width or a number",
    |v| Ok(BookmarkZoom::Scale(v as f32)),
    |s| @result match s {
        "page" => Ok(BookmarkZoom::Page),
        "width" => Ok(BookmarkZoom::Width),
        _ => Err(format!(
            "[INVALID_VALUE] a bookmark's `zoom` must be page, width or a number, found \"{s}\""
        )),
    }
);

num_or_str_visitor!(
    RunAlign,
    "baseline, super, sub, middle, text-top, text-bottom, top, bottom or a number",
    |v| Ok(RunAlign::Points(v as f32)),
    |s| @result match s {
        "baseline" => Ok(RunAlign::Baseline),
        "super" => Ok(RunAlign::Super),
        "sub" => Ok(RunAlign::Sub),
        "middle" => Ok(RunAlign::Middle),
        "text-top" => Ok(RunAlign::TextTop),
        "text-bottom" => Ok(RunAlign::TextBottom),
        "top" => Ok(RunAlign::Top),
        "bottom" => Ok(RunAlign::Bottom),
        _ => Err(format!(
            "[INVALID_VALUE] `verticalAlign` must be baseline, super, sub, middle, \
             text-top, text-bottom, top, bottom or a number, found \"{s}\""
        )),
    }
);

/// A colour as the schema takes it: `[r, g, b, a]` in [0, 1], or a CSS
/// colour string ([`css_color`]).
#[derive(Clone)]
pub(crate) struct CssColor(pub(crate) super::Color);

impl<'de> Deserialize<'de> for CssColor {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = CssColor;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str(
                    "[r, g, b, a] or a CSS colour such as \"#1e40af\" or \"rgb(30 64 175)\"",
                )
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, seq: A) -> Result<CssColor, A::Error> {
                <[f32; 4]>::deserialize(de::value::SeqAccessDeserializer::new(seq)).map(CssColor)
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<CssColor, E> {
                css_color(s).map(CssColor).ok_or_else(|| {
                    E::custom(format!(
                        "[INVALID_VALUE] expected a CSS colour (#rgb, #rgba, #rrggbb, #rrggbbaa, \
                         rgb() or rgba()), found \"{s}\""
                    ))
                })
            }
        }
        d.deserialize_any(V)
    }
}

/// A [`CssColor`].
pub(crate) fn color<'de, D: Deserializer<'de>>(d: D) -> Result<super::Color, D::Error> {
    Ok(CssColor::deserialize(d)?.0)
}

/// An optional [`CssColor`].
pub(crate) fn opt_color<'de, D: Deserializer<'de>>(d: D) -> Result<Option<super::Color>, D::Error> {
    Ok(Option::<CssColor>::deserialize(d)?.map(|c| c.0))
}

/// Optional per-side [`CssColor`]s.
pub(crate) fn opt_edges_color<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<OptEdges<super::Color>>, D::Error> {
    Ok(
        Option::<OptEdges<CssColor>>::deserialize(d)?.map(|e| OptEdges {
            top: e.top.map(|c| c.0),
            right: e.right.map(|c| c.0),
            bottom: e.bottom.map(|c| c.0),
            left: e.left.map(|c| c.0),
        }),
    )
}

/// A CSS colour: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, or `rgb()` /
/// `rgba()` with three channels (numbers 0–255 or percentages) and an
/// optional alpha (a number 0–1 or a percentage), separated by commas or by
/// spaces with the alpha after `/`. A value past its range is clamped, as
/// in CSS. The schema's pattern for colour strings accepts the same strings.
pub(crate) fn css_color(s: &str) -> Option<super::Color> {
    if let Some(hex) = s.strip_prefix('#') {
        let d = hex
            .chars()
            .map(|c| c.to_digit(16).map(|v| v as u8))
            .collect::<Option<Vec<u8>>>()?;
        let v: Vec<f32> = match d.len() {
            3 | 4 => d.iter().map(|&x| f32::from(x * 17) / 255.0).collect(),
            6 | 8 => d
                .chunks(2)
                .map(|p| f32::from(p[0] * 16 + p[1]) / 255.0)
                .collect(),
            _ => return None,
        };
        return Some([v[0], v[1], v[2], v.get(3).copied().unwrap_or(1.0)]);
    }
    let inner = s
        .strip_prefix("rgba(")
        .or_else(|| s.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let (channels, alpha): (Vec<&str>, Option<&str>) = if inner.contains(',') {
        let p: Vec<&str> = inner.split(',').map(str::trim).collect();
        match p.len() {
            3 => (p, None),
            4 => (p[..3].to_vec(), Some(p[3])),
            _ => return None,
        }
    } else {
        let (c, a) = match inner.split_once('/') {
            Some((c, a)) => (c, Some(a.trim())),
            None => (inner, None),
        };
        (c.split_whitespace().collect(), a)
    };
    if channels.len() != 3 {
        return None;
    }
    let unit = |x: &str, whole: f32| -> Option<f32> {
        let v = match x.strip_suffix('%') {
            Some(p) => css_number(p)? / 100.0,
            None => css_number(x)? / whole,
        };
        Some(v.clamp(0.0, 1.0))
    };
    Some([
        unit(channels[0], 255.0)?,
        unit(channels[1], 255.0)?,
        unit(channels[2], 255.0)?,
        alpha.map_or(Some(1.0), |a| unit(a, 1.0))?,
    ])
}

/// A CSS number: `[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?`, finite.
fn css_number(s: &str) -> Option<f32> {
    let b = s.as_bytes();
    let mut i = usize::from(matches!(b.first(), Some(b'+' | b'-')));
    let digits = |i: &mut usize| {
        let start = *i;
        while b.get(*i).is_some_and(u8::is_ascii_digit) {
            *i += 1;
        }
        *i - start
    };
    let int = digits(&mut i);
    let frac = if b.get(i) == Some(&b'.') {
        i += 1;
        digits(&mut i)
    } else {
        0
    };
    if int == 0 && frac == 0 {
        return None;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return None;
        }
    }
    if i != b.len() {
        return None;
    }
    s.parse::<f32>().ok().filter(|v| v.is_finite())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sides<T> {
    top: Option<T>,
    right: Option<T>,
    bottom: Option<T>,
    left: Option<T>,
}

impl<'de, T: Deserialize<'de> + Clone> Deserialize<'de> for OptEdges<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V<T>(PhantomData<T>);
        impl<T: Clone> V<T> {
            fn all(v: T) -> OptEdges<T> {
                OptEdges {
                    top: Some(v.clone()),
                    right: Some(v.clone()),
                    bottom: Some(v.clone()),
                    left: Some(v),
                }
            }
        }
        impl<'de, T: Deserialize<'de> + Clone> Visitor<'de> for V<T> {
            type Value = OptEdges<T>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("one value for every side, or an object of top, right, bottom and left")
            }
            fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<OptEdges<T>, A::Error> {
                let s = Sides::<T>::deserialize(de::value::MapAccessDeserializer::new(map))?;
                Ok(OptEdges {
                    top: s.top,
                    right: s.right,
                    bottom: s.bottom,
                    left: s.left,
                })
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<OptEdges<T>, E> {
                T::deserialize(v.into_deserializer()).map(Self::all)
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<OptEdges<T>, E> {
                T::deserialize(v.into_deserializer()).map(Self::all)
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<OptEdges<T>, E> {
                T::deserialize(v.into_deserializer()).map(Self::all)
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> Result<OptEdges<T>, E> {
                T::deserialize(v.into_deserializer()).map(Self::all)
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<OptEdges<T>, E> {
                T::deserialize(de::value::StrDeserializer::<E>::new(v)).map(Self::all)
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, seq: A) -> Result<OptEdges<T>, A::Error> {
                T::deserialize(de::value::SeqAccessDeserializer::new(seq)).map(Self::all)
            }
        }
        d.deserialize_any(V(PhantomData))
    }
}

/// [`Edges`] read as an [`OptEdges`], an unset side its default.
pub(crate) fn edges<'de, D, T>(d: D) -> Result<Edges<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Clone + Default,
{
    let e = OptEdges::<T>::deserialize(d)?;
    Ok(Edges {
        top: e.top.unwrap_or_default(),
        right: e.right.unwrap_or_default(),
        bottom: e.bottom.unwrap_or_default(),
        left: e.left.unwrap_or_default(),
    })
}

/// Optional, boxed [`edges`].
pub(crate) fn opt_boxed_edges<'de, D, T>(d: D) -> Result<Option<Box<Edges<T>>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Clone + Default,
{
    Ok(Option::<OptEdges<T>>::deserialize(d)?.map(|e| {
        Box::new(Edges {
            top: e.top.unwrap_or_default(),
            right: e.right.unwrap_or_default(),
            bottom: e.bottom.unwrap_or_default(),
            left: e.left.unwrap_or_default(),
        })
    }))
}
