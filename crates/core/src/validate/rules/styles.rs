//! The checks of style values: colours, lengths, edges, grid tracks and
//! templates, transforms, and each style property.

use super::{
    Alpha, Checker, Len, MAX_BOX_SHADOWS, MAX_GRADIENT_STOPS, MAX_HYPHENATION_PENALTY,
    MAX_LINE_HEIGHT, MAX_NUMBER, MAX_ORPHANS, MAX_PERCENT, MAX_POLYGON_POINTS, MAX_RULE_WIDTH,
};
use crate::error::ValidationCode as Code;
use crate::layout::MAX_COLUMNS;
use crate::schema::{
    is_area_name, parse_areas, BorderRadius, BoxShadow, Color, Gradient, GridTrack, LengthPercent,
    OptEdges, RepeatCount, ShapeOutside, Style, TrackBreadth, TrackSize, TransformOp,
};

impl Checker<'_> {
    pub(super) fn color(&mut self, field: Option<&str>, c: &Color) {
        self.color_as(field, c, Alpha::Blended);
    }

    /// A colour whose alpha the painter uses as `alpha` says.
    pub(super) fn color_as(&mut self, field: Option<&str>, c: &Color, alpha: Alpha) {
        if c.iter().any(|v| !(0.0..=1.0).contains(v)) {
            self.err(
                Code::OutOfRange,
                field,
                "colour components must be within [0, 1]",
            );
        } else if c[3] < 1.0 && (alpha == Alpha::Blended || alpha == Alpha::Fill && c[3] > 0.0) {
            self.transparent(field, "a colour with alpha below 1");
        }
    }

    /// A non-negative number of at most [`MAX_NUMBER`].
    /// [`non_neg`](Self::non_neg) at the current path.
    fn non_neg_here(&mut self, v: f32) {
        if !(v >= 0.0) {
            self.err(Code::OutOfRange, None, "must be non-negative");
        } else if !(v <= MAX_NUMBER) {
            self.err(
                Code::OutOfRange,
                None,
                format!("must be at most {MAX_NUMBER}"),
            );
        }
    }

    pub(super) fn non_neg(&mut self, field: &str, v: Option<f32>) {
        if let Some(v) = v {
            if !(v >= 0.0) {
                self.err(Code::OutOfRange, Some(field), "must be non-negative");
            } else if !(v <= MAX_NUMBER) {
                self.err(
                    Code::OutOfRange,
                    Some(field),
                    format!("must be at most {MAX_NUMBER}"),
                );
            }
        }
    }

    /// A number within ±[`MAX_NUMBER`] (an angle, a scale factor).
    pub(super) fn signed(&mut self, field: Option<&str>, v: f32) {
        if !(v.abs() <= MAX_NUMBER) {
            self.err(
                Code::OutOfRange,
                field,
                format!("must be within [-{MAX_NUMBER}, {MAX_NUMBER}]"),
            );
        }
    }

    /// Bounds a length, the one check for every length in the document:
    /// points (and `fr`) within ±[`MAX_NUMBER`], percentages within
    /// ±[`MAX_PERCENT`], neither negative unless `negative` allows it.
    /// Untrusted input: past these, layout overflows `f32`.
    pub(super) fn len(&mut self, field: Option<&str>, v: impl Into<Len>, negative: bool) {
        let (v, max, unit, what) = match v.into() {
            Len::Points(p) => (p, MAX_NUMBER, "", "points"),
            Len::Percent(f) => (f, MAX_PERCENT, "%", "percentages"),
            Len::Fr(f) => (f, MAX_NUMBER, "fr", "flexible sizes"),
            Len::Keyword => return,
        };
        if !negative && v < 0.0 {
            self.err(Code::OutOfRange, field, "must be non-negative");
        } else if !(v.abs() <= max) {
            let max = if unit == "%" { max * 100.0 } else { max };
            let min = if negative {
                format!("-{max}")
            } else {
                "0".into()
            };
            self.err(
                Code::OutOfRange,
                field,
                format!("{what} must be within [{min}{unit}, {max}{unit}]"),
            );
        }
    }

    /// [`Self::len`] on each side that is set.
    pub(super) fn edges<T: Copy + Into<Len>>(
        &mut self,
        field: &str,
        e: Option<&OptEdges<T>>,
        negative: bool,
    ) {
        let Some(e) = e else { return };
        self.at(field, |c| {
            for (k, v) in e.iter() {
                c.len(Some(k), *v, negative);
            }
        });
    }

    /// A grid track: its breadth, or each bound of `{min, max}` or
    /// `{fitContent}`.
    pub(super) fn track(&mut self, t: &TrackSize) {
        match *t {
            TrackSize::Breadth(b) => self.len(None, b, false),
            TrackSize::MinMax(min, max) => {
                self.len(Some("min"), min, false);
                self.len(Some("max"), max, false);
            }
            TrackSize::FitContent(f) => self.len(Some("fitContent"), f, false),
        }
    }

    /// The width of a line between columns or above footnotes.
    pub(super) fn rule_width(&mut self, width: f32) {
        if !(0.0..=MAX_RULE_WIDTH).contains(&width) {
            self.err(
                Code::OutOfRange,
                Some("width"),
                format!("must be within [0, {MAX_RULE_WIDTH}]"),
            );
        }
    }

    /// How many columns a box has, how wide, and the line between them.
    fn column_props(&mut self, s: &Style) {
        if s.column_count
            .is_some_and(|n| !(1..=MAX_COLUMNS).contains(&n))
        {
            self.err(
                Code::OutOfRange,
                Some("columnCount"),
                format!("must be within 1..={MAX_COLUMNS}"),
            );
        }
        if s.column_width
            .is_some_and(|w| !(w > 0.0 && w <= MAX_NUMBER))
        {
            self.err(
                Code::OutOfRange,
                Some("columnWidth"),
                format!("must be within (0, {MAX_NUMBER}] points"),
            );
        }
        if let Some(rule) = &s.column_rule {
            self.at("columnRule", |c| {
                c.rule_width(rule.width);
                if let Some(color) = &rule.color {
                    c.color(Some("color"), color);
                }
            });
            if !s.columns() {
                self.err(
                    Code::InvalidValue,
                    Some("columnRule"),
                    "`columnRule` requires `columnCount` or `columnWidth`",
                );
            }
        }
    }

    pub(super) fn style(&mut self, s: &Style, is_text: bool, is_cell: bool) {
        if !is_text {
            let props: Vec<_> = s.text_props_set().collect();
            for p in props {
                self.err(
                    Code::StyleNotApplicable,
                    Some(p),
                    format!("`{p}` only applies to text nodes"),
                );
            }
        }
        self.non_neg("flexGrow", s.flex_grow);
        self.non_neg("flexShrink", s.flex_shrink);
        match s.border_radius {
            Some(BorderRadius::Uniform(r)) => self.non_neg("borderRadius", Some(r)),
            Some(BorderRadius::Corners(c)) => {
                for (k, v) in [
                    ("topLeft", c.top_left),
                    ("topRight", c.top_right),
                    ("bottomRight", c.bottom_right),
                    ("bottomLeft", c.bottom_left),
                ] {
                    self.non_neg(&format!("borderRadius.{k}"), v);
                }
            }
            None => {}
        }
        self.column_props(s);
        if is_cell {
            self.box_only(s, "boxes");
            for (name, set) in [
                ("boxDecorationBreak", s.box_decoration_break.is_some()),
                ("transform", s.transform.is_some()),
                ("transformOrigin", s.transform_origin.is_some()),
                ("zIndex", s.z_index.is_some()),
                ("opacity", s.opacity.is_some()),
                ("backgroundGradient", s.background_gradient.is_some()),
                ("boxShadow", s.box_shadow.is_some()),
                ("overflow", s.overflow.is_some()),
                ("float", s.float.is_some()),
                ("clear", s.clear.is_some()),
                ("margin", s.margin.is_some()),
                ("position", s.position.is_some()),
                ("inset", s.inset.is_some()),
                ("width", s.width.is_some()),
                ("minWidth", s.min_width.is_some()),
                ("maxWidth", s.max_width.is_some()),
                ("maxHeight", s.max_height.is_some()),
                ("alignSelf", s.align_self.is_some()),
                ("justifySelf", s.justify_self.is_some()),
                ("flexGrow", s.flex_grow.is_some()),
                ("flexShrink", s.flex_shrink.is_some()),
                ("flexBasis", s.flex_basis.is_some()),
                ("gridColumn", s.grid_column.is_some()),
                ("gridRow", s.grid_row.is_some()),
                ("gridArea", s.grid_area.is_some()),
            ] {
                if set {
                    self.err(
                        Code::StyleNotApplicable,
                        Some(name),
                        format!("`{name}` does not apply to table cells"),
                    );
                }
            }
        }
        if let Some(ops) = &s.transform {
            self.at("transform", |c| {
                for (k, op) in ops.iter().enumerate() {
                    c.at_index(k, |c| c.transform_op(op));
                }
            });
        }
        if s.floats().is_none() {
            for (name, set) in [
                ("shapeOutside", s.shape_outside.is_some()),
                ("shapeMargin", s.shape_margin.is_some()),
            ] {
                if set {
                    self.err(
                        Code::StyleNotApplicable,
                        Some(name),
                        format!("`{name}` only applies to floats"),
                    );
                }
            }
        } else if s.shape_outside.is_none() && s.shape_margin.is_some() {
            self.err(
                Code::StyleNotApplicable,
                Some("shapeMargin"),
                "`shapeMargin` only applies with a `shapeOutside`",
            );
        }
        if let Some(shape) = &s.shape_outside {
            self.at("shapeOutside", |c| c.shape(shape));
        }
        self.non_neg("shapeMargin", s.shape_margin);
        if let Some(origin) = &s.transform_origin {
            self.at("transformOrigin", |c| {
                for (i, v) in origin.iter().enumerate() {
                    c.at_index(i, |c| c.len(None, *v, true));
                }
            });
        }
        match s.border_spacing {
            Some(sp) if sp.x == sp.y => self.non_neg("borderSpacing", Some(sp.x)),
            Some(sp) => self.at("borderSpacing", |c| {
                for (i, v) in [sp.x, sp.y].into_iter().enumerate() {
                    c.at_index(i, |c| c.non_neg_here(v));
                }
            }),
            None => {}
        }
        for (name, v) in [
            ("flexBasis", s.flex_basis),
            ("width", s.width),
            ("height", s.height),
            ("minWidth", s.min_width),
            ("minHeight", s.min_height),
            ("maxWidth", s.max_width),
            ("maxHeight", s.max_height),
        ] {
            if let Some(v) = v {
                self.len(Some(name), v, false);
            }
        }
        for (name, v) in [
            ("gap", s.gap),
            ("rowGap", s.row_gap),
            ("columnGap", s.column_gap),
        ] {
            if let Some(v) = v {
                self.len(Some(name), v, false);
            }
        }
        self.edges("padding", s.padding.as_ref(), false);
        self.edges("margin", s.margin.as_ref(), true);
        self.edges("inset", s.inset.as_ref(), true);
        if let Some(bw) = &s.border_width {
            self.at("borderWidth", |c| {
                for (k, v) in bw.iter() {
                    c.non_neg(k, Some(*v));
                }
            });
        }
        if let Some(bc) = &s.border_color {
            for (k, v) in bc.iter() {
                let f = format!("borderColor.{k}");
                self.color(Some(&f), v);
            }
        }
        if let Some(bg) = &s.background_color {
            self.color_as(Some("backgroundColor"), bg, Alpha::Fill);
        }
        if let Some(g) = &s.background_gradient {
            self.at("backgroundGradient", |c| c.gradient(g));
        }
        if let Some(shadows) = &s.box_shadow {
            self.at("boxShadow", |c| {
                if !(1..=MAX_BOX_SHADOWS).contains(&shadows.len()) {
                    c.err(
                        Code::OutOfRange,
                        None,
                        format!("a box has 1 to {MAX_BOX_SHADOWS} shadows"),
                    );
                }
                for (k, s) in shadows.iter().enumerate() {
                    c.at_index(k, |c| c.box_shadow(s));
                }
            });
        }
        if let Some(o) = s.opacity {
            if !(0.0..=1.0).contains(&o) {
                self.err(Code::OutOfRange, Some("opacity"), "must be within [0, 1]");
            } else if o > 0.0 && o < 1.0 {
                self.transparent(Some("opacity"), "an `opacity` below 1");
            }
        }
        if let Some(a) = s.aspect_ratio {
            if !(a > 0.0) {
                self.err(Code::OutOfRange, Some("aspectRatio"), "must be positive");
            } else if !((1.0 / MAX_NUMBER..=MAX_NUMBER).contains(&a)) {
                self.err(
                    Code::OutOfRange,
                    Some("aspectRatio"),
                    format!("must be within [{}, {MAX_NUMBER}]", 1.0 / MAX_NUMBER),
                );
            }
        }
        if let Some(lh) = s.line_height {
            if !(lh > 0.0 && lh <= MAX_LINE_HEIGHT) {
                self.err(
                    Code::OutOfRange,
                    Some("lineHeight"),
                    format!("must be within (0, {MAX_LINE_HEIGHT}]"),
                );
            }
        }
        if s.max_lines == Some(0) {
            self.err(Code::OutOfRange, Some("maxLines"), "must be at least 1");
        }
        if let Some(v) = s.text_indent {
            self.len(Some("textIndent"), v, true);
        }
        if s.hyphenation_penalty
            .is_some_and(|v| !(0.0..=MAX_HYPHENATION_PENALTY).contains(&v))
        {
            self.err(
                Code::OutOfRange,
                Some("hyphenationPenalty"),
                format!("must be within [0, {MAX_HYPHENATION_PENALTY}]"),
            );
        }
        for (name, v) in [("orphans", s.orphans), ("widows", s.widows)] {
            if v.is_some_and(|v| !(1..=MAX_ORPHANS).contains(&v)) {
                self.err(
                    Code::OutOfRange,
                    Some(name),
                    format!("must be within [1, {MAX_ORPHANS}]"),
                );
            }
        }
        for (name, tracks) in [
            ("gridTemplateColumns", &s.grid_template_columns),
            ("gridTemplateRows", &s.grid_template_rows),
        ] {
            if let Some(tracks) = tracks {
                self.at(name, |c| c.template(tracks));
            }
        }
        for (name, tracks) in [
            ("gridAutoColumns", &s.grid_auto_columns),
            ("gridAutoRows", &s.grid_auto_rows),
        ] {
            if let Some(tracks) = tracks {
                self.at(name, |c| {
                    for (i, t) in tracks.iter().enumerate() {
                        c.at_index(i, |c| c.track(t));
                    }
                });
            }
        }
        if let Some(rows) = &s.grid_template_areas {
            if let Err((code, msg)) = parse_areas(rows) {
                self.err(code, Some("gridTemplateAreas"), msg);
            }
        }
        if let Some(name) = &s.grid_area {
            if !is_area_name(name) {
                self.err(
                    Code::InvalidValue,
                    Some("gridArea"),
                    format!("`{name}` is not a valid area name"),
                );
            } else if s.grid_row.is_some() || s.grid_column.is_some() {
                self.err(
                    Code::InvalidValue,
                    Some("gridArea"),
                    "`gridArea` cannot be combined with `gridRow` or `gridColumn`",
                );
            }
        }
    }

    /// `gridTemplateColumns` / `gridTemplateRows`. Auto-repeat follows CSS:
    /// at most one per list, and only with tracks of a fixed size.
    pub(super) fn template(&mut self, tracks: &[GridTrack]) {
        let mut auto_repeats = 0;
        for (i, t) in tracks.iter().enumerate() {
            let (sizes, auto) = match t {
                GridTrack::Single(t) => (std::slice::from_ref(t), false),
                GridTrack::Repeat(n, t) => (&t[..], !matches!(n, RepeatCount::Count(_))),
            };
            self.at_index(i, |c| match t {
                GridTrack::Single(t) => c.track(t),
                GridTrack::Repeat(_, t) => c.at("tracks", |c| {
                    for (j, t) in t.iter().enumerate() {
                        c.at_index(j, |c| c.track(t));
                    }
                }),
            });
            if auto {
                auto_repeats += 1;
                if auto_repeats > 1 {
                    self.at_index(i, |c| {
                        c.err(
                            Code::InvalidValue,
                            Some("repeat"),
                            "only one auto-fill / auto-fit repeat is allowed per track list",
                        );
                    });
                } else if sizes.iter().all(|t| fixed_size(t).is_some())
                    && !sizes.iter().any(|t| fixed_size(t).is_some_and(|v| v > 0.0))
                {
                    self.at_index(i, |c| {
                        c.err(
                            Code::InvalidValue,
                            Some("tracks"),
                            "an auto-fill / auto-fit repeat needs a track with a positive fixed size",
                        );
                    });
                }
            }
        }
        if auto_repeats > 0 {
            let all_fixed = tracks.iter().all(|t| match t {
                GridTrack::Single(t) => fixed_size(t).is_some(),
                GridTrack::Repeat(_, t) => t.iter().all(|t| fixed_size(t).is_some()),
            });
            if !all_fixed {
                self.err(
                    Code::InvalidValue,
                    None,
                    "with an auto-fill / auto-fit repeat, every track needs a fixed size (points or a percentage) as its minimum or maximum",
                );
            }
        }
    }

    /// A float's shape: lengths as everywhere, radii not negative, and a
    /// polygon of 3 to [`MAX_POLYGON_POINTS`] corners.
    pub(super) fn shape(&mut self, shape: &ShapeOutside) {
        let xy = |c: &mut Self, p: [LengthPercent; 2]| {
            for (i, v) in p.into_iter().enumerate() {
                c.at_index(i, |c| c.len(None, v, true));
            }
        };
        let point = |c: &mut Self, name: &str, at: Option<[LengthPercent; 2]>| {
            if let Some(at) = at {
                c.at(name, |c| xy(c, at));
            }
        };
        let radius = |c: &mut Self, name: &str, r: Option<LengthPercent>| {
            if let Some(r) = r {
                c.len(Some(name), r, false);
            }
        };
        match shape {
            ShapeOutside::Circle(s) => self.at("circle", |c| {
                radius(c, "radius", s.radius);
                point(c, "at", s.at);
            }),
            ShapeOutside::Ellipse(s) => self.at("ellipse", |c| {
                radius(c, "rx", s.rx);
                radius(c, "ry", s.ry);
                point(c, "at", s.at);
            }),
            ShapeOutside::Inset(s) => self.at("inset", |c| {
                for (name, v) in [
                    ("top", s.top),
                    ("right", s.right),
                    ("bottom", s.bottom),
                    ("left", s.left),
                ] {
                    if let Some(v) = v {
                        c.len(Some(name), v, true);
                    }
                }
                c.non_neg("radius", s.radius);
            }),
            ShapeOutside::Polygon(points) => self.at("polygon", |c| {
                if !(3..=MAX_POLYGON_POINTS).contains(&points.len()) {
                    c.err(
                        Code::OutOfRange,
                        None,
                        format!("a polygon has 3 to {MAX_POLYGON_POINTS} corners"),
                    );
                }
                for (k, &p) in points.iter().enumerate() {
                    c.at_index(k, |c| xy(c, p));
                }
            }),
        }
    }

    /// A gradient: 2 to [`MAX_GRADIENT_STOPS`] stops, an angle or a corner.
    fn gradient(&mut self, gradient: &Gradient) {
        let stops = match gradient {
            Gradient::Linear(g) => {
                self.at("linear", |c| {
                    if let Some(angle) = g.angle {
                        c.signed(Some("angle"), angle);
                        if g.to.is_some() {
                            c.err(
                                Code::InvalidValue,
                                Some("to"),
                                "a gradient has an `angle` or a corner it goes `to`, not both",
                            );
                        }
                    }
                });
                ("linear", &g.stops)
            }
            Gradient::Radial(g) => {
                if let Some(at) = g.at {
                    self.at("radial", |c| {
                        c.at("at", |c| {
                            for (i, v) in at.into_iter().enumerate() {
                                c.at_index(i, |c| c.len(None, v, true));
                            }
                        });
                    });
                }
                ("radial", &g.stops)
            }
        };
        let (kind, stops) = stops;
        self.at(kind, |c| {
            c.at("stops", |c| {
                if !(2..=MAX_GRADIENT_STOPS).contains(&stops.len()) {
                    c.err(
                        Code::OutOfRange,
                        None,
                        format!("a gradient has 2 to {MAX_GRADIENT_STOPS} stops"),
                    );
                }
                for (k, s) in stops.iter().enumerate() {
                    c.at_index(k, |c| {
                        c.color(Some("color"), &s.color);
                        if s.offset.is_some_and(|o| !(0.0..=1.0).contains(&o)) {
                            c.err(Code::OutOfRange, Some("offset"), "must be within [0, 1]");
                        }
                    });
                }
            });
        });
    }

    fn box_shadow(&mut self, s: &BoxShadow) {
        for (name, v) in [("x", s.x), ("y", s.y), ("spread", s.spread)] {
            self.len(Some(name), LengthPercent::Points(v), true);
        }
        self.non_neg("blur", Some(s.blur));
        self.color_as(Some("color"), &s.color, Alpha::Fill);
        if s.blur > 0.0 {
            self.transparent(Some("blur"), "a shadow with `blur`");
        }
    }

    /// One transform function: lengths as everywhere, angles and factors
    /// within ±[`MAX_NUMBER`], skew angles short of ±90°.
    pub(super) fn transform_op(&mut self, op: &TransformOp) {
        let each = |c: &mut Self, name: &str, xs: &[f32], f: fn(&mut Self, f32)| {
            c.at(name, |c| {
                for (i, &x) in xs.iter().enumerate() {
                    c.at_index(i, |c| f(c, x));
                }
            });
        };
        match op {
            TransformOp::Translate(v) => self.at("translate", |c| {
                for (i, &v) in v.iter().enumerate() {
                    c.at_index(i, |c| c.len(None, v, true));
                }
            }),
            TransformOp::Scale(v) => each(self, "scale", v, |c, x| c.signed(None, x)),
            TransformOp::Rotate(v) => self.signed(Some("rotate"), *v),
            TransformOp::Skew(v) => each(self, "skew", v, |c, a| {
                if !(a.abs() < 90.0) {
                    c.err(
                        Code::OutOfRange,
                        None,
                        "skew angles must be within (-90, 90) degrees",
                    );
                }
            }),
            TransformOp::Matrix(m) => each(self, "matrix", m, |c, x| c.signed(None, x)),
        }
    }
}

/// The fixed (points or percentage) part of a track, as Taffy uses it to
/// count auto repetitions; percentages count as their raw fraction.
fn fixed_size(t: &TrackSize) -> Option<f32> {
    let fixed = |b: TrackBreadth| match b {
        TrackBreadth::Points(v) | TrackBreadth::Percent(v) => Some(v),
        _ => None,
    };
    match *t {
        TrackSize::Breadth(b) => fixed(b),
        TrackSize::MinMax(a, b) => fixed(b).or(fixed(a)),
        TrackSize::FitContent(_) => None,
    }
}
