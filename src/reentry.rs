//! Exclusive access with re-entry deferral (see `with_app` in main.rs).
//!
//! Win32 re-enters window procedures from inside calls that run their own
//! message loop. A `Gate` hands out `&mut T` to one handler at a time; work
//! that arrives while it is held is queued and runs, in order, right after the
//! holder's own work, still inside the holder's turn.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

/// Work waiting for the holder to finish.
type Queue<T> = RefCell<VecDeque<Box<dyn FnOnce(&mut T)>>>;

pub struct Gate<T: 'static> {
    held: Cell<bool>,
    queued: Queue<T>,
}

impl<T: 'static> Gate<T> {
    pub const fn new() -> Self {
        Self { held: Cell::new(false), queued: RefCell::new(VecDeque::new()) }
    }

    #[cfg(test)]
    pub fn is_held(&self) -> bool {
        self.held.get()
    }

    /// Run `f` with `target` exclusively, then the work queued meanwhile.
    /// None (nothing runs) while the gate is held or `target` is null.
    ///
    /// # Safety
    /// `target` is null or valid, and nothing else holds a reference to it
    /// while the gate is not held.
    pub unsafe fn run<R>(&self, target: *mut T, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        if self.held.get() {
            return None;
        }
        let value = target.as_mut()?;
        self.held.set(true);
        let result = f(value);
        loop {
            // Pop in its own statement: queued work may queue more, and a
            // borrow held over `next(value)` would make that panic.
            let next = self.queued.borrow_mut().pop_front();
            let Some(next) = next else { break };
            next(value);
        }
        self.held.set(false);
        Some(result)
    }

    /// Run `f` now, or after the current holder when the gate is held.
    ///
    /// # Safety
    /// As for `run`.
    pub unsafe fn run_or_queue(&self, target: *mut T, f: impl FnOnce(&mut T) + 'static) {
        if self.held.get() {
            self.queued.borrow_mut().push_back(Box::new(f));
        } else {
            let _ = self.run(target, f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        static GATE: Gate<Vec<&'static str>> = const { Gate::new() };
    }

    #[test]
    fn nested_work_is_queued_and_runs_after_the_holder_in_order() {
        let mut log: Vec<&'static str> = Vec::new();
        let target: *mut Vec<&'static str> = &mut log;
        GATE.with(|gate| unsafe {
            gate.run(target, |v| {
                v.push("outer start");
                // A modal loop re-enters: state-changing work waits ...
                GATE.with(|g| {
                    g.run_or_queue(target, move |v| {
                        v.push("queued 1");
                        // Queued work that queues more (a handler re-entered again).
                        GATE.with(|g| g.run_or_queue(target, |v| v.push("queued by queued")));
                    });
                });
                GATE.with(|g| g.run_or_queue(target, |v| v.push("queued 2")));
                // ... and act-now handlers do nothing while held.
                assert!(GATE.with(|g| g.run(target, |v| v.push("never"))).is_none());
                assert!(GATE.with(Gate::is_held));
                v.push("outer end");
            });
            assert!(!gate.is_held());
            // Not held: work runs at once.
            gate.run_or_queue(target, |v| v.push("direct"));
        });
        assert_eq!(log, ["outer start", "outer end", "queued 1", "queued 2", "queued by queued", "direct"]);
        assert!(GATE.with(|g| unsafe { g.run(std::ptr::null_mut(), |_| ()) }).is_none());
    }
}
