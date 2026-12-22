//! Pages of other PDF files, as Form `XObjects`: a page's content and what
//! it is drawn with are copied as they are, each object of a file once.
//!
//! What acts is left behind (links, scripts, form fields), and what an
//! annotation or a field shows is drawn into the page. Layers keep the
//! visibility the file opens with.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Read as _;
use std::sync::Arc;

use flate2::read::ZlibDecoder;
use hayro_syntax::object::{
    Array, Dict, MaybeRef, Name as SourceName, ObjRef, Object, ObjectIdentifier, Rect, Stream,
};
use hayro_syntax::page::{Page, Rotation};
use pdf_writer::{Content, Finish, Name, Obj, Rect as PdfRect, Ref, Str};

use super::out::Out;
use super::{number, Writer};
use crate::images::pdf::{PdfFile, PdfPage};
use crate::InkoxideError;

/// Most arrays and dictionaries inside each other in one object.
const MAX_NESTING: usize = 64;

/// Most bytes the content of a page inflates to when it is in parts that
/// have to be joined.
const MAX_CONTENT: u64 = 64 << 20;

/// Entries of a stream that belong to the file it was in: its place in the
/// structure and the file's own notes; and data outside the file.
const LEFT_OUT: [&[u8]; 9] = [
    b"Length",
    b"DL",
    b"StructParent",
    b"StructParents",
    b"Metadata",
    b"PieceInfo",
    b"F",
    b"FFilter",
    b"FDecodeParms",
];

/// What was copied so far.
#[derive(Default)]
pub(super) struct Embedded {
    files: Vec<Source>,
    /// The layers of the pages, and whether each is shown.
    layers: BTreeMap<i32, bool>,
}

/// A file pages are copied from.
struct Source {
    file: Arc<PdfFile>,
    /// The number each object copied has here.
    copies: HashMap<ObjectIdentifier, Ref>,
    hidden: Hidden,
}

/// The layers a file opens with hidden.
struct Hidden {
    all: bool,
    shown: BTreeSet<ObjRefKey>,
    hidden: BTreeSet<ObjRefKey>,
}

type ObjRefKey = (u32, i32);

fn key(r: ObjRef) -> ObjRefKey {
    (r.obj_number, r.gen_number)
}

impl Hidden {
    fn of(file: &PdfFile) -> Self {
        let xref = file.pdf().xref();
        let config = xref
            .get::<Dict<'_>>(xref.root_id())
            .and_then(|root| root.get::<Dict<'_>>("OCProperties"))
            .and_then(|p| p.get::<Dict<'_>>("D"))
            .unwrap_or_default();
        let list = |name: &str| -> BTreeSet<ObjRefKey> {
            let array = config.get::<Array<'_>>(name).unwrap_or_default();
            let refs = array.raw_iter().filter_map(|o| o.as_obj_ref());
            refs.map(key).collect()
        };
        Self {
            all: is_name(&config, "BaseState", b"OFF"),
            shown: list("ON"),
            hidden: list("OFF"),
        }
    }

    fn has(&self, r: ObjRefKey) -> bool {
        self.hidden.contains(&r) || (self.all && !self.shown.contains(&r))
    }
}

fn is_name(dict: &Dict<'_>, entry: &str, value: &[u8]) -> bool {
    dict.get::<SourceName<'_>>(entry)
        .is_some_and(|n| n.as_ref() == value)
}

/// An object with its strings as they go into the file, and its references
/// to the copies.
enum Value {
    Null,
    Bool(bool),
    Int(i32),
    Real(f32),
    Name(Vec<u8>),
    Str(Vec<u8>),
    Ref(Ref),
    Array(Vec<Value>),
    Dict(Entries),
}

type Entries = Vec<(Vec<u8>, Value)>;

impl Value {
    fn write(&self, obj: Obj<'_>) {
        match self {
            Self::Null => obj.primitive(pdf_writer::Null),
            Self::Bool(v) => obj.primitive(*v),
            Self::Int(v) => obj.primitive(*v),
            Self::Real(v) => obj.primitive(*v),
            Self::Name(v) => obj.primitive(Name(v)),
            Self::Str(v) => obj.primitive(Str(v)),
            Self::Ref(v) => obj.primitive(*v),
            Self::Array(items) => {
                let mut a = obj.array();
                for v in items {
                    v.write(a.push());
                }
            }
            Self::Dict(entries) => write_entries(&mut obj.dict(), entries),
        }
    }
}

fn write_entries(dict: &mut pdf_writer::Dict<'_>, entries: &Entries) {
    for (name, v) in entries {
        v.write(dict.insert(Name(name)));
    }
}

fn number_value(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < f64::from(i32::MAX) {
        Value::Int(v as i32)
    } else {
        Value::Real(number(v as f32))
    }
}

/// Copies the objects of one file.
struct Copier<'w, 's> {
    w: &'w mut Writer,
    source: &'s mut Source,
    layers: &'s mut BTreeMap<i32, bool>,
    /// The objects given a number and not written yet.
    waiting: Vec<(ObjectIdentifier, Ref)>,
}

impl Copier<'_, '_> {
    /// The copy of the object `id`.
    fn copy_of(&mut self, id: ObjectIdentifier) -> Ref {
        *self.source.copies.entry(id).or_insert_with(|| {
            let r = self.w.alloc.next();
            self.waiting.push((id, r));
            r
        })
    }

    fn value(&mut self, o: &Object<'_>, depth: usize) -> Result<Value, InkoxideError> {
        if depth > MAX_NESTING {
            return Err(InkoxideError::Image(format!(
                "an object of the PDF is nested more than {MAX_NESTING} deep"
            )));
        }
        Ok(match o {
            Object::Null(_) | Object::Stream(_) => Value::Null,
            Object::Boolean(v) => Value::Bool(*v),
            Object::Number(n) => number_value(n.as_f64()),
            Object::String(s) => Value::Str(self.w.out.bytes(s.as_bytes())),
            Object::Name(n) => Value::Name(n.as_ref().to_vec()),
            Object::Dict(d) => Value::Dict(self.entries(d, &[], depth)?),
            Object::Array(a) => {
                let items = a.raw_iter().map(|item| self.item(item, depth));
                Value::Array(items.collect::<Result<_, _>>()?)
            }
        })
    }

    fn item(&mut self, o: MaybeRef<Object<'_>>, depth: usize) -> Result<Value, InkoxideError> {
        match o {
            MaybeRef::Ref(r) => Ok(Value::Ref(self.copy_of(r.into()))),
            MaybeRef::NotRef(o) => self.value(&o, depth + 1),
        }
    }

    /// The entries of `d` other than those in `but`.
    fn entries(
        &mut self,
        d: &Dict<'_>,
        but: &[&[u8]],
        depth: usize,
    ) -> Result<Entries, InkoxideError> {
        let mut out = Vec::with_capacity(d.len());
        for (name, o) in d.entries() {
            if !but.contains(&name.as_ref()) {
                out.push((name.as_ref().to_vec(), self.item(o, depth)?));
            }
        }
        Ok(out)
    }

    /// Writes the objects referred to, and those they refer to.
    fn finish(&mut self) -> Result<(), InkoxideError> {
        let file = self.source.file.clone();
        while let Some((id, r)) = self.waiting.pop() {
            match file.pdf().xref().get::<Object<'_>>(id) {
                Some(Object::Stream(s)) => {
                    let entries = self.entries(s.dict(), &LEFT_OUT, 0)?;
                    self.stream(r, &s.raw_data(), &entries);
                }
                Some(Object::Dict(d)) if outside(&d) => Value::Null.write(self.w.pdf.indirect(r)),
                Some(o) => {
                    if let Object::Dict(d) = &o {
                        if is_name(d, "Type", b"OCG") {
                            let hidden = self.source.hidden.has((id.obj_number, id.gen_number));
                            self.layers.insert(r.get(), !hidden);
                        }
                    }
                    let v = self.value(&o, 0)?;
                    v.write(self.w.pdf.indirect(r));
                }
                None => Value::Null.write(self.w.pdf.indirect(r)),
            }
        }
        Ok(())
    }

    fn stream(&mut self, r: Ref, data: &[u8], entries: &Entries) {
        let Writer { pdf, out, .. } = &mut *self.w;
        out.stream(pdf, r, data, |s| write_entries(s, entries));
    }

    /// The content of `page`, with its filters: its one stream as it is, or
    /// the parts of it joined.
    fn content(&mut self, page: &Page<'_>) -> Result<(Vec<u8>, Entries), InkoxideError> {
        const FILTERS: [&str; 2] = ["Filter", "DecodeParms"];
        let parts: Vec<Stream<'_>> = if let Some(s) = page.raw().get::<Stream<'_>>("Contents") {
            vec![s]
        } else {
            let parts = page.raw().get::<Array<'_>>("Contents").unwrap_or_default();
            parts.filter_iter::<Stream<'_>>().collect()
        };
        if let [one] = &parts[..] {
            let mut entries = Vec::new();
            for name in FILTERS {
                if let Some(o) = one.dict().get_raw::<Object<'_>>(name) {
                    entries.push((name.as_bytes().to_vec(), self.item(o, 0)?));
                }
            }
            return Ok((one.raw_data().into_owned(), entries));
        }
        let mut joined = Vec::new();
        for s in &parts {
            let left = MAX_CONTENT.saturating_sub(joined.len() as u64);
            decode_into(s, left, &mut joined)?;
            joined.push(b'\n');
        }
        let data = super::deflate(&joined, crate::flate::LEVEL)?;
        let filter = Value::Name(b"FlateDecode".to_vec());
        Ok((data, vec![(b"Filter".to_vec(), filter)]))
    }

    /// The resources of `page`.
    fn resources(&mut self, page: &Page<'_>) -> Result<Value, InkoxideError> {
        let r = page.resources();
        let mut out = Vec::new();
        for (name, d) in [
            ("ColorSpace", &r.color_spaces),
            ("ExtGState", &r.ext_g_states),
            ("Font", &r.fonts),
            ("Pattern", &r.patterns),
            ("Properties", &r.properties),
            ("Shading", &r.shadings),
            ("XObject", &r.x_objects),
        ] {
            if !d.is_empty() {
                let entries = self.entries(d, &[], 1)?;
                out.push((name.as_bytes().to_vec(), Value::Dict(entries)));
            }
        }
        Ok(Value::Dict(out))
    }

    /// What the annotations of `page` show: each appearance, and the matrix
    /// that puts it in its annotation's rectangle (ISO 32000-1, 12.5.5).
    fn appearances(&mut self, page: &Page<'_>) -> Vec<(Ref, [f32; 6])> {
        const HIDDEN: i32 = 1 << 1;
        const NO_VIEW: i32 = 1 << 5;
        let annots = page.raw().get::<Array<'_>>("Annots").unwrap_or_default();
        let mut out = Vec::new();
        for a in annots.filter_iter::<Dict<'_>>() {
            let flags = a.get::<i32>("F").unwrap_or(0);
            let layer = a.get_ref("OC").map(key);
            if flags & (HIDDEN | NO_VIEW) != 0
                || is_name(&a, "Subtype", b"Popup")
                || layer.is_some_and(|l| self.source.hidden.has(l))
            {
                continue;
            }
            let Some(ap) = a.get::<Dict<'_>>("AP") else {
                continue;
            };
            let normal = ap.get::<Stream<'_>>("N").or_else(|| {
                let state = a.get::<SourceName<'_>>("AS")?;
                ap.get::<Dict<'_>>("N")?.get::<Stream<'_>>(state.as_ref())
            });
            let (Some(form), Some(rect)) = (normal, a.get::<Rect>("Rect")) else {
                continue;
            };
            if let Some(matrix) = placed(&form, rect) {
                out.push((self.copy_of(form.obj_id()), matrix));
            }
        }
        out
    }

    /// Writes form `r` of `entries`: a box, a matrix and what else it has.
    fn form(
        &mut self,
        r: Ref,
        data: &[u8],
        (bbox, matrix): (Rect, Option<[f32; 6]>),
        entries: &Entries,
    ) {
        let bbox = [bbox.x0, bbox.y0, bbox.x1, bbox.y1].map(|v| number(v as f32));
        let Writer { pdf, out, .. } = &mut *self.w;
        out.stream(pdf, r, data, |s| {
            s.pair(Name(b"Type"), Name(b"XObject"));
            s.pair(Name(b"Subtype"), Name(b"Form"));
            s.pair(
                Name(b"BBox"),
                PdfRect::new(bbox[0], bbox[1], bbox[2], bbox[3]),
            );
            if let Some(m) = matrix {
                s.insert(Name(b"Matrix")).array().items(m);
            }
            write_entries(s, entries);
        });
    }
}

/// Whether `d` is part of the file's pages rather than of what they show.
fn outside(d: &Dict<'_>) -> bool {
    [&b"Page"[..], b"Pages", b"Catalog"]
        .iter()
        .any(|t| is_name(d, "Type", t))
}

/// Appends what `s` holds, at most `left` bytes. What is damaged is read as
/// far as it goes, as viewers do.
fn decode_into(s: &Stream<'_>, left: u64, out: &mut Vec<u8>) -> Result<(), InkoxideError> {
    /// Most bytes of a stream with another filter: some inflate more than
    /// a thousand times.
    const MAX_OTHER: usize = 1 << 20;
    let too_large = || {
        InkoxideError::Image(format!(
            "the content of the PDF's page is over {} MB",
            MAX_CONTENT >> 20
        ))
    };
    let raw = s.raw_data();
    let before = out.len();
    let filters = s.filters();
    let plain = !s.dict().contains_key("DecodeParms");
    if filters.is_empty() {
        out.extend_from_slice(&raw);
    } else if plain && matches!(filters[..], [hayro_syntax::Filter::FlateDecode]) {
        let _ = ZlibDecoder::new(&raw[..]).take(left + 1).read_to_end(out);
    } else if raw.len() > MAX_OTHER {
        return Err(too_large());
    } else if let Ok(data) = s.decoded_data() {
        out.extend_from_slice(&data);
    }
    if (out.len() - before) as u64 > left {
        return Err(too_large());
    }
    Ok(())
}

/// The matrix that draws appearance `form` in `rect`; `None` when either
/// is empty.
fn placed(form: &Stream<'_>, rect: Rect) -> Option<[f32; 6]> {
    let bbox = form.dict().get::<Rect>("BBox")?;
    let m = form.dict().get::<[f32; 6]>("Matrix");
    let [a, b, c, d, e, f] = m.unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]).map(f64::from);
    let corners = [
        (bbox.x0, bbox.y0),
        (bbox.x1, bbox.y0),
        (bbox.x0, bbox.y1),
        (bbox.x1, bbox.y1),
    ]
    .map(|(x, y)| (a * x + c * y + e, b * x + d * y + f));
    let least = |of: fn(&(f64, f64)) -> f64| corners.iter().map(of).fold(f64::MAX, f64::min);
    let most = |of: fn(&(f64, f64)) -> f64| corners.iter().map(of).fold(f64::MIN, f64::max);
    let (x0, y0) = (least(|p| p.0), least(|p| p.1));
    let (w, h) = (most(|p| p.0) - x0, most(|p| p.1) - y0);
    if !(w > 0.0 && h > 0.0 && rect.width() > 0.0 && rect.height() > 0.0) {
        return None;
    }
    let (sx, sy) = (rect.width() / w, rect.height() / h);
    let m = [sx, 0.0, 0.0, sy, rect.x0 - x0 * sx, rect.y0 - y0 * sy];
    Some(m.map(|v| number(v as f32)))
}

/// The matrix that draws what is in `b` over the unit square, turned
/// clockwise as `rotation` says.
fn over_unit_square(b: Rect, rotation: Rotation) -> [f32; 6] {
    let (w, h) = (b.width(), b.height());
    let (x, y) = (b.x0 / w, b.y0 / h);
    let m = match rotation {
        Rotation::None => [1.0 / w, 0.0, 0.0, 1.0 / h, -x, -y],
        Rotation::Horizontal => [0.0, -1.0 / w, 1.0 / h, 0.0, -y, 1.0 + x],
        Rotation::Flipped => [-1.0 / w, 0.0, 0.0, -1.0 / h, 1.0 + x, 1.0 + y],
        Rotation::FlippedHorizontal => [0.0, 1.0 / w, -1.0 / h, 0.0, 1.0 + y, -x],
    };
    m.map(|v| number(v as f32))
}

/// Writes `page` as a form that covers the unit square, as an image does.
pub(super) fn write_page(w: &mut Writer, page: &PdfPage) -> Result<Ref, InkoxideError> {
    let mut embedded = std::mem::take(&mut w.embedded);
    let at = embedded
        .files
        .iter()
        .position(|s| Arc::ptr_eq(&s.file, &page.file))
        .unwrap_or_else(|| {
            embedded.files.push(Source {
                file: page.file.clone(),
                copies: HashMap::new(),
                hidden: Hidden::of(&page.file),
            });
            embedded.files.len() - 1
        });
    let mut copier = Copier {
        w,
        source: &mut embedded.files[at],
        layers: &mut embedded.layers,
        waiting: Vec::new(),
    };
    let r = write_form(&mut copier, &page.file.pdf().pages()[page.index as usize]);
    w.embedded = embedded;
    r
}

fn write_form(c: &mut Copier<'_, '_>, page: &Page<'_>) -> Result<Ref, InkoxideError> {
    let crop = page.intersected_crop_box();
    let (w, h) = page.base_dimensions();
    let (w, h) = (f64::from(w), f64::from(h));
    let shown = Rect::new(crop.x0, crop.y0, crop.x0 + w, crop.y0 + h);
    let unit = over_unit_square(shown, page.rotation());

    let id = c.w.alloc.next();
    let (data, mut entries) = c.content(page)?;
    entries.push((b"Resources".to_vec(), c.resources(page)?));
    if let Some(group) = page.raw().get_raw::<Object<'_>>("Group") {
        entries.push((b"Group".to_vec(), c.item(group, 0)?));
    }
    let shows = c.appearances(page);
    if shows.is_empty() {
        c.form(id, &data, (shown, Some(unit)), &entries);
    } else {
        let content = c.w.alloc.next();
        c.form(content, &data, (shown, None), &entries);
        let mut all = Content::new();
        let mut names = vec![(b"P".to_vec(), Value::Ref(content))];
        all.x_object(Name(b"P"));
        for (i, (form, matrix)) in shows.into_iter().enumerate() {
            let name = format!("A{i}").into_bytes();
            all.save_state()
                .transform(matrix)
                .x_object(Name(&name))
                .restore_state();
            names.push((name, Value::Ref(form)));
        }
        let forms = Value::Dict(vec![(b"XObject".to_vec(), Value::Dict(names))]);
        let entries = vec![(b"Resources".to_vec(), forms)];
        c.form(id, &all.finish(), (shown, Some(unit)), &entries);
    }
    c.finish()?;
    Ok(id)
}

impl Embedded {
    /// Writes the catalog's `OCProperties`, when a page has layers.
    pub fn write_layers(&self, catalog: &mut pdf_writer::Dict<'_>, out: &mut Out) {
        if self.layers.is_empty() {
            return;
        }
        let of = |hidden: bool| {
            let layers = self.layers.iter().filter(move |l| !hidden || !*l.1);
            layers.map(|(r, _)| Ref::new(*r))
        };
        let mut p = catalog.insert(Name(b"OCProperties")).dict();
        p.insert(Name(b"OCGs")).array().items(of(false));
        let mut d = p.insert(Name(b"D")).dict();
        d.pair(Name(b"Name"), Str(&out.text("Layers")));
        d.insert(Name(b"Order")).array().items(of(false));
        d.insert(Name(b"OFF")).array().items(of(true));
        d.finish();
    }
}
