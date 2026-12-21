//! A place for one answer from another thread. The channels of `std` park
//! the waiting thread on a semaphore that macOS does not let a forked
//! process use, which a server that forks after a render would; a condition
//! variable works in both.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

struct Shared<T> {
    state: Mutex<State<T>>,
    changed: Condvar,
}

enum State<T> {
    Waiting,
    Filled(T),
    /// The sender is gone.
    Closed,
}

pub struct Sender<T>(Arc<Shared<T>>);
pub struct Receiver<T>(Arc<Shared<T>>);

pub fn slot<T>() -> (Sender<T>, Receiver<T>) {
    let shared = Arc::new(Shared {
        state: Mutex::new(State::Waiting),
        changed: Condvar::new(),
    });
    (Sender(shared.clone()), Receiver(shared))
}

impl<T> Shared<T> {
    fn state(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T> Sender<T> {
    pub fn send(self, value: T) {
        *self.0.state() = State::Filled(value);
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        let mut state = self.0.state();
        if matches!(*state, State::Waiting) {
            *state = State::Closed;
        }
        self.0.changed.notify_all();
    }
}

impl<T> Receiver<T> {
    /// The value, `None` when there is none yet after `time`, and an error
    /// when none will come.
    pub fn wait(&self, time: Duration) -> Result<Option<T>, ()> {
        let waiting = |state: &mut State<T>| matches!(state, State::Waiting);
        let (mut state, _) = self
            .0
            .changed
            .wait_timeout_while(self.0.state(), time, waiting)
            .unwrap_or_else(PoisonError::into_inner);
        match std::mem::replace(&mut *state, State::Closed) {
            State::Filled(value) => Ok(Some(value)),
            State::Closed => Err(()),
            State::Waiting => {
                *state = State::Waiting;
                Ok(None)
            }
        }
    }
}
