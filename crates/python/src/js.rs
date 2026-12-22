//! The thread that runs the front end, `packages/python/js`, in `QuickJS`.
//! It does one thing at a time: what Python calls for, and the ends of the
//! renders, which run on threads of their own, so that calls from several
//! Python threads render side by side.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use base64::prelude::{Engine as _, BASE64_STANDARD};
use rquickjs::prelude::Opt;
use rquickjs::{
    CatchResultExt, Context, Ctx, Function, Module, Object, Result, Runtime, TypedArray,
};

use crate::engine::{Engine, Files};
use crate::locale;
use crate::slot;

/// JSON, and a PDF.
pub type Answer = (String, Option<Vec<u8>>);

pub struct Call {
    pub name: String,
    pub args: String,
    pub files: Files,
    pub reply: slot::Sender<Answer>,
}

pub enum Message {
    Call(Call),
    Rendered {
        ticket: u32,
        result: std::result::Result<(Vec<u8>, String), String>,
    },
}

/// Documents nest, and so do the calls that read them.
const JS_STACK: usize = 32 << 20;
const RENDER_STACK: usize = 16 << 20;

type Bytes<'js> = TypedArray<'js, u8>;

struct Shared {
    engine: RefCell<Engine>,
    replies: RefCell<HashMap<u32, slot::Sender<Answer>>>,
    assets: PathBuf,
    messages: Sender<Message>,
}

/// Starts the thread, with the front end read from `assets`.
pub fn start(assets: PathBuf) -> std::result::Result<Sender<Message>, String> {
    let (messages, inbox) = mpsc::channel();
    let (ready, started) = slot::slot();
    let shared = Shared {
        engine: RefCell::default(),
        replies: RefCell::default(),
        assets,
        messages: messages.clone(),
    };
    thread::Builder::new()
        .name("inkoxide".into())
        .stack_size(2 * JS_STACK)
        .spawn(move || run(shared, &inbox, ready))
        .map_err(|e| e.to_string())?;
    loop {
        match started.wait(Duration::from_secs(1)) {
            Ok(Some(result)) => return result.map(|()| messages),
            Ok(None) => {}
            Err(()) => return Err("the front end stopped as it started".into()),
        }
    }
}

fn run(
    shared: Shared,
    inbox: &Receiver<Message>,
    ready: slot::Sender<std::result::Result<(), String>>,
) {
    let shared = Rc::new(shared);
    let (runtime, context) = match prepare(&shared) {
        Ok(prepared) => prepared,
        Err(e) => return ready.send(Err(e)),
    };
    ready.send(Ok(()));
    let mut last_id = 0;
    for message in inbox {
        last_id += 1;
        let handled = context.with(|ctx| {
            handle(&ctx, &shared, message, last_id)
                .catch(&ctx)
                .map_err(|e| e.to_string())
        });
        while context.with(|ctx| ctx.drain_jobs().is_err()) {}
        if let Err(e) = handled {
            eprintln!("inkoxide: {e}");
            shared.replies.borrow_mut().remove(&last_id);
        }
    }
    drop(context);
    drop(runtime);
}

/// `QuickJS` with the front end loaded.
fn prepare(shared: &Rc<Shared>) -> std::result::Result<(Runtime, Context), String> {
    let path = shared.assets.join("front-end.js");
    let code = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let runtime = Runtime::new().map_err(|e| e.to_string())?;
    runtime.set_max_stack_size(JS_STACK);
    let context = Context::full(&runtime).map_err(|e| e.to_string())?;
    context.with(|ctx| {
        load(&ctx, shared, code)
            .catch(&ctx)
            .map_err(|e| e.to_string())
    })?;
    Ok((runtime, context))
}

const EXPORTS: &str = "front end";

fn load(ctx: &Ctx<'_>, shared: &Rc<Shared>, code: Vec<u8>) -> Result<()> {
    ctx.globals().set("native", native(ctx, shared)?)?;
    let (module, done) = Module::declare(ctx.clone(), "inkoxide", code)?.eval()?;
    done.finish::<()>()?;
    ctx.globals().set(EXPORTS, module.namespace()?)
}

fn handle(ctx: &Ctx<'_>, shared: &Shared, message: Message, id: u32) -> Result<()> {
    let exports: Object = ctx.globals().get(EXPORTS)?;
    match message {
        Message::Call(call) => {
            shared.replies.borrow_mut().insert(id, call.reply);
            let files = Object::new(ctx.clone())?;
            for (name, bytes) in call.files {
                files.set(name, Bytes::new(ctx.clone(), bytes)?)?;
            }
            let run: Function = exports.get("call")?;
            run.call((id, call.name, call.args, files))
        }
        Message::Rendered { ticket, result } => {
            let (pdf, missing, failure) = match result {
                Ok((pdf, missing)) => (Some(Bytes::new(ctx.clone(), pdf)?), Some(missing), None),
                Err(failure) => (None, None, Some(failure)),
            };
            let settle: Function = exports.get("settle")?;
            settle.call((ticket, failure, pdf, missing))
        }
    }
}

/// A copy of the bytes, made before any JavaScript, which could write to
/// them or detach the buffer, runs again.
fn bytes(array: &Bytes<'_>) -> Vec<u8> {
    unsafe { array.as_bytes() }.unwrap_or_default().to_vec()
}

fn files(object: &Object<'_>) -> Result<Files> {
    object
        .props::<String, Bytes<'_>>()
        .map(|p| p.map(|(name, array)| (name, bytes(&array))))
        .collect()
}

/// The object `native` of `packages/python/js/native.ts`.
fn native<'js>(ctx: &Ctx<'js>, shared: &Rc<Shared>) -> Result<Object<'js>> {
    let native = Object::new(ctx.clone())?;
    macro_rules! define {
        ($name:literal, $f:expr) => {
            native.set($name, Function::new(ctx.clone(), $f)?)?;
        };
    }

    define!("version", || format!(
        r#"{{"engine":"{}","schema":{},"gitSha":"unknown"}}"#,
        inkoxide::ENGINE_VERSION,
        inkoxide::SCHEMA_VERSION
    ));
    let s = shared.clone();
    define!("registerFont", move |id: String, data: Bytes<'_>| {
        let result = s.engine.borrow_mut().register_font(id, bytes(&data));
        result.err()
    });
    let s = shared.clone();
    define!(
        "registerHyphenation",
        move |lang: String, data: Bytes<'_>| {
            let mut engine = s.engine.borrow_mut();
            engine.register_hyphenation(&lang, &bytes(&data)).err()
        }
    );
    let s = shared.clone();
    define!("validate", move |doc: String, images: Object<'_>| {
        Ok::<_, rquickjs::Error>(s.engine.borrow().validate(&doc, files(&images)?))
    });
    let s = shared.clone();
    define!(
        "render",
        move |ticket: u32,
              doc: String,
              options: String,
              images: Object<'_>,
              attachments: Object<'_>| {
            let (images, attachments) = (files(&images)?, files(&attachments)?);
            let render = s.engine.borrow().prepare(doc, options, images, attachments);
            let messages = s.messages.clone();
            thread::Builder::new()
                .name("inkoxide-render".into())
                .stack_size(RENDER_STACK)
                .spawn(move || {
                    let result = render.run();
                    let _ = messages.send(Message::Rendered { ticket, result });
                })
                .map_err(rquickjs::Error::from)?;
            Ok::<_, rquickjs::Error>(())
        }
    );
    let s = shared.clone();
    define!("readAsset", move |ctx: Ctx<'js>, path: String| {
        fs::read(s.assets.join(path))
            .ok()
            .map(|data| Bytes::new(ctx, data))
            .transpose()
    });
    let s = shared.clone();
    define!(
        "reply",
        move |id: u32, json: String, pdf: Opt<Option<Bytes<'_>>>| {
            if let Some(reply) = s.replies.borrow_mut().remove(&id) {
                reply.send((json, pdf.0.flatten().map(|pdf| bytes(&pdf))));
            }
        }
    );

    let start = Instant::now();
    define!("now", move || start.elapsed().as_secs_f64() * 1e3);
    define!("warn", |message: String| eprintln!("{message}"));
    define!("latin1", |data: Bytes<'_>| -> String {
        bytes(&data).into_iter().map(char::from).collect()
    });
    define!("encodeUtf8", |ctx: Ctx<'js>, text: String| {
        Bytes::new(ctx, text.into_bytes())
    });
    define!("atob", |text: String| -> Option<String> {
        let data = BASE64_STANDARD.decode(text).ok()?;
        Some(data.into_iter().map(char::from).collect())
    });
    define!("btoa", |text: String| {
        let data: Vec<u8> = text.chars().map(|c| c as u8).collect();
        BASE64_STANDARD.encode(data)
    });
    define!("upperCase", |text: String, lang: String| locale::upper(
        &text, &lang
    ));
    define!("lowerCase", |text: String, lang: String| locale::lower(
        &text, &lang
    ));
    define!("isLocale", |tag: String| locale::is_locale(&tag));
    Ok(native)
}
