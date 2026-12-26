//! The work a render spreads over threads ([`map`], [`try_map`]), and the
//! thread pools for `RenderOptions::threads`. `None` uses rayon's global
//! pool and `Some(0)` or `Some(1)` the calling thread (no pool); any other
//! size gets its own pool, built once per size and kept for the life of
//! the process (pools are expensive to start). Sizes above
//! [`MAX_THREADS`] share the pool of that size.
//!
//! Without the `parallel` feature there are no pools: everything runs on
//! the calling thread.

#[cfg(feature = "parallel")]
use std::collections::HashMap;
#[cfg(feature = "parallel")]
use std::sync::{Arc, Mutex};

#[cfg(feature = "parallel")]
use rayon::{prelude::*, ThreadPool, ThreadPoolBuilder};

use crate::InkoxideError;

/// `f` of each of `items`, in order: on the current rayon pool when
/// `parallel`, and otherwise on the calling thread.
pub(crate) fn map<T: Sync, R: Send>(
    parallel: bool,
    items: &[T],
    f: impl Fn(&T) -> R + Sync + Send,
) -> Vec<R> {
    #[cfg(feature = "parallel")]
    if parallel {
        return items.par_iter().map(f).collect();
    }
    let _ = parallel;
    items.iter().map(f).collect()
}

/// [`map`] for an `f` that can fail.
pub(crate) fn try_map<T: Sync, R: Send>(
    parallel: bool,
    items: &[T],
    f: impl Fn(&T) -> Result<R, InkoxideError> + Sync + Send,
) -> Result<Vec<R>, InkoxideError> {
    #[cfg(feature = "parallel")]
    if parallel {
        return items.par_iter().map(f).collect();
    }
    let _ = parallel;
    items.iter().map(f).collect()
}

/// `f` of each of `items`, on the current rayon pool.
pub(crate) fn each_mut<T: Send>(items: &mut [T], f: impl Fn(&mut T) + Sync + Send) {
    #[cfg(feature = "parallel")]
    items.par_iter_mut().for_each(f);
    #[cfg(not(feature = "parallel"))]
    items.iter_mut().for_each(f);
}

/// Drops `items`, on the current rayon pool.
#[cfg(feature = "parallel")]
pub(crate) fn free(items: impl IntoParallelIterator) {
    items.into_par_iter().for_each(drop);
}

/// Drops `items`.
#[cfg(not(feature = "parallel"))]
pub(crate) fn free<T>(items: T) {
    drop(items);
}

/// Threads of the current rayon pool when `parallel`, and otherwise 1.
pub(crate) fn threads(parallel: bool) -> usize {
    #[cfg(feature = "parallel")]
    if parallel {
        return rayon::current_num_threads();
    }
    let _ = parallel;
    1
}

/// `render`, told whether to use the current rayon pool, on `threads`
/// threads ([`RenderOptions::threads`](crate::RenderOptions::threads)).
pub(crate) fn run<R: Send>(
    threads: Option<usize>,
    render: impl FnOnce(bool) -> Result<R, InkoxideError> + Send,
) -> Result<R, InkoxideError> {
    match threads {
        None => render(true),
        Some(0 | 1) => render(false),
        #[cfg(feature = "parallel")]
        Some(n) => get(n)?.install(|| render(true)),
        #[cfg(not(feature = "parallel"))]
        Some(n) => Err(one_thread(n)),
    }
}

#[cfg(any(target_family = "wasm", not(feature = "parallel")))]
fn one_thread(threads: usize) -> InkoxideError {
    InkoxideError::Validation(crate::ValidationError {
        code: crate::ValidationCode::InvalidValue,
        path: "options.threads".into(),
        message: format!("{threads} threads: this build renders on one thread"),
    })
}

/// Upper bound on a requested pool size (stated in the `RenderOptions::threads`
/// docs, docs/API.md and the Node binding, which rejects larger values).
#[cfg(feature = "parallel")]
const MAX_THREADS: usize = 256;

#[cfg(feature = "parallel")]
static POOLS: Mutex<Option<HashMap<usize, Arc<ThreadPool>>>> = Mutex::new(None);

#[cfg(feature = "parallel")]
fn get(threads: usize) -> Result<Arc<ThreadPool>, InkoxideError> {
    let n = threads.clamp(1, MAX_THREADS);
    #[cfg(target_family = "wasm")]
    if n > 1 {
        return Err(one_thread(threads));
    }
    let mut pools = POOLS
        .lock()
        .map_err(|_| InkoxideError::Internal("thread pool registry poisoned".into()))?;
    let pools = pools.get_or_insert_with(HashMap::new);
    if let Some(p) = pools.get(&n) {
        return Ok(p.clone());
    }
    let pool = ThreadPoolBuilder::new()
        .num_threads(n)
        .thread_name(|i| format!("inkoxide-{i}"))
        .build()
        .map_err(|e| InkoxideError::Internal(format!("thread pool: {e}")))?;
    let pool = Arc::new(pool);
    pools.insert(n, pool.clone());
    Ok(pool)
}
