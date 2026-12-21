//! Python binding for Inkoxide (`inkoxide` on `PyPI`): the engine, and the JSON
//! front end that builds its documents, which `js` runs in `QuickJS`. The
//! Python side, `packages/python`, turns its arguments into JSON and bytes.

#![allow(missing_debug_implementations)]

mod engine;
mod js;
mod locale;
mod slot;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use js::{Call, Message};

/// The thread the front end runs on, once started.
static FRONT_END: Mutex<Option<Sender<Message>>> = Mutex::new(None);

/// How often a call waiting for its answer looks for Ctrl+C.
const SIGNALS: Duration = Duration::from_millis(100);

/// Starts the front end, whose files are in the folder `assets`. In a
/// process forked from one that had started it, starts it again: a fork has
/// none of the threads.
#[pyfunction]
fn start(assets: PathBuf) -> PyResult<()> {
    let sender = js::start(assets).map_err(PyRuntimeError::new_err)?;
    *FRONT_END.lock().unwrap_or_else(PoisonError::into_inner) = Some(sender);
    Ok(())
}

/// What the front end answers to the call `name`, JSON, and the PDF if it
/// makes one. Other Python threads run meanwhile.
#[pyfunction]
fn call(
    py: Python<'_>,
    name: String,
    args: String,
    files: HashMap<String, Vec<u8>>,
) -> PyResult<(String, Option<Bound<'_, PyBytes>>)> {
    let gone = || PyRuntimeError::new_err("the front end of inkoxide is not running");
    let front_end = FRONT_END
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .ok_or_else(gone)?;
    let (reply, answer) = slot::slot();
    let call = Call {
        name,
        args,
        files,
        reply,
    };
    front_end.send(Message::Call(call)).map_err(|_| gone())?;
    loop {
        match py.detach(|| answer.wait(SIGNALS)) {
            Ok(Some((json, pdf))) => return Ok((json, pdf.map(|pdf| PyBytes::new(py, &pdf)))),
            Ok(None) => py.check_signals()?,
            Err(()) => return Err(gone()),
        }
    }
}

#[pymodule]
fn _engine(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", inkoxide::ENGINE_VERSION)?;
    m.add_function(wrap_pyfunction!(start, m)?)?;
    m.add_function(wrap_pyfunction!(call, m)?)
}
