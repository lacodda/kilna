//! Stopping promptly without breaking anything off (ADR 0302).
//!
//! Reading waits on Telegram for half a minute at a time, and a call cannot be
//! taken back from another thread. So stopping does not wait for it: the gate
//! is closed, and what the call brings after that is neither acted on nor
//! confirmed - Telegram gives it again at the next start. Only what is being
//! acted on at that moment is waited for.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

#[derive(Default)]
struct State {
    closed: bool,
    inside: usize,
    rung: bool,
}

#[derive(Default)]
pub struct Gate {
    state: Mutex<State>,
    moved: Condvar,
}

/// Leave to act. The gate knows it is held until it is dropped.
pub struct Pass<'a>(&'a Gate);

impl Drop for Pass<'_> {
    fn drop(&mut self) {
        self.0.state().inside -= 1;
        self.0.moved.notify_all();
    }
}

impl Gate {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Leave to act, while the gate is open.
    pub fn enter(&self) -> Option<Pass<'_>> {
        let mut state = self.state();
        if state.closed {
            return None;
        }
        state.inside += 1;
        Some(Pass(self))
    }

    pub fn is_closed(&self) -> bool {
        self.state().closed
    }

    /// There is something to say: whoever rests need not.
    pub fn ring(&self) {
        self.state().rung = true;
        self.moved.notify_all();
    }

    /// Wait so long, or until the gate closes.
    pub fn pause(&self, long: Duration) {
        let state = self.state();
        drop(
            self.moved
                .wait_timeout_while(state, long, |state| !state.closed),
        );
    }

    /// Wait so long, or until the gate closes or somebody rings.
    pub fn rest(&self, long: Duration) {
        let state = self.state();
        let waited = self
            .moved
            .wait_timeout_while(state, long, |state| !state.closed && !state.rung);
        let (mut state, _) = waited.unwrap_or_else(PoisonError::into_inner);
        state.rung = false;
    }

    /// Let nobody in from here on, and wait for whoever is inside, though no
    /// longer than `within`: whether everybody left.
    pub fn close(&self, within: Duration) -> bool {
        let until = Instant::now() + within;
        let mut state = self.state();
        state.closed = true;
        self.moved.notify_all();
        while state.inside > 0 {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            (state, _) = self
                .moved
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    const LONG: Duration = Duration::from_secs(30);
    const SHORT: Duration = Duration::from_millis(50);

    #[test]
    fn closing_waits_for_whoever_acts_and_for_nobody_else() {
        let gate = Arc::new(Gate::default());
        let pass = gate.enter().unwrap();
        assert!(!gate.close(SHORT), "somebody is inside");
        assert!(gate.enter().is_none());
        drop(pass);
        assert!(gate.close(LONG));

        let gate = Arc::new(Gate::default());
        let inside = Arc::clone(&gate);
        let (entered, is_in) = std::sync::mpsc::channel();
        let acts = thread::spawn(move || {
            let _pass = inside.enter().unwrap();
            entered.send(()).unwrap();
            thread::sleep(SHORT);
        });
        is_in.recv().unwrap();
        assert!(gate.close(LONG));
        acts.join().unwrap();
    }

    #[test]
    fn whoever_waits_is_woken_by_the_end() {
        let gate = Arc::new(Gate::default());
        let waits: Vec<_> = [Gate::pause, Gate::rest]
            .into_iter()
            .map(|wait| {
                let gate = Arc::clone(&gate);
                thread::spawn(move || wait(&gate, LONG))
            })
            .collect();
        let began = Instant::now();
        gate.close(LONG);
        for one in waits {
            one.join().unwrap();
        }
        assert!(began.elapsed() < Duration::from_secs(5));
    }

    /// Rung while nobody rested, it is heard by the next who would.
    #[test]
    fn a_ring_ends_one_rest() {
        let gate = Gate::default();
        gate.ring();
        let began = Instant::now();
        gate.rest(LONG);
        assert!(began.elapsed() < Duration::from_secs(5));
        let again = Instant::now();
        gate.rest(SHORT);
        assert!(again.elapsed() >= SHORT);
        gate.ring();
        let paused = Instant::now();
        gate.pause(SHORT);
        assert!(paused.elapsed() >= SHORT, "a pause is not for ringing");
    }
}
