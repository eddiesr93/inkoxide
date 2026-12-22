//! The engine for the front end: the fonts and hyphenation patterns it
//! registers, and renders. Failures are JSON, which the front end reads.

use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

use inkoxide::{AttachmentStore, FontStore, HyphenationStore, ImageStore, InputFormat};
use inkoxide_binding::{json, missing_json, validation_json, Failure};

/// Largest `threads`: the engine's own cap on a pool size.
const MAX_THREADS: u32 = 256;

pub type Files = HashMap<String, Vec<u8>>;

#[derive(Default)]
pub struct Engine {
    fonts: Arc<FontStore>,
    hyphenation: HyphenationStore,
}

/// A render, ready to run on a thread of its own.
pub struct Render {
    doc: String,
    options: String,
    images: ImageStore,
    attachments: AttachmentStore,
    fonts: Arc<FontStore>,
    hyphenation: HyphenationStore,
}

/// Runs engine code, turning a panic into an `INTERNAL` failure.
fn guarded<T>(f: impl FnOnce() -> Result<T, Failure>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f))
        .unwrap_or_else(|_| Err(Failure::internal("the engine panicked")))
        .map_err(|e| e.to_json())
}

fn image_store(images: Files) -> ImageStore {
    let mut store = ImageStore::new();
    for (id, bytes) in images {
        store.insert(id, bytes);
    }
    store
}

impl Engine {
    pub fn register_font(&mut self, id: String, bytes: Vec<u8>) -> Result<(), String> {
        let fonts = Arc::make_mut(&mut self.fonts);
        guarded(|| Ok(fonts.register(id, bytes)?))
    }

    pub fn register_hyphenation(&mut self, lang: &str, bytes: &[u8]) -> Result<(), String> {
        guarded(|| Ok(self.hyphenation.register(lang, bytes)?))
    }

    /// The problems of `doc`, as JSON.
    pub fn validate(&self, doc: &str, images: Files) -> String {
        let store = image_store(images);
        guarded(|| {
            let problems =
                inkoxide::validate(doc.as_bytes(), InputFormat::Json, &self.fonts, &store);
            Ok(validation_json(&problems))
        })
        .unwrap_or_else(|failure| format!("[{failure}]"))
    }

    pub fn prepare(&self, doc: String, options: String, images: Files, files: Files) -> Render {
        let mut attachments = AttachmentStore::new();
        for (id, bytes) in files {
            attachments.insert(id, bytes);
        }
        Render {
            doc,
            options,
            images: image_store(images),
            attachments,
            fonts: self.fonts.clone(),
            hyphenation: self.hyphenation.clone(),
        }
    }
}

impl Render {
    /// The PDF, and the characters no font has, as JSON.
    pub fn run(self) -> Result<(Vec<u8>, String), String> {
        guarded(|| {
            let parsed = json::parse(self.options.as_bytes())?;
            let (format, options) = parsed.options.into_core(self.hyphenation, MAX_THREADS)?;
            let options = options.with_attachments(self.attachments);
            let report = inkoxide::render_report(
                self.doc.as_bytes(),
                format,
                &options,
                &self.fonts,
                &self.images,
            )?;
            Ok((report.pdf, missing_json(&report.missing_characters)))
        })
    }
}
