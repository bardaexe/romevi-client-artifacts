// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whose turn it is to write a crash report.
//!
//! Several threads may crash at once. A report is written in steps, its
//! details last, and the process ends once a crashing thread's filter
//! returns: a second thread that wrote its own report beside the first and
//! returned sooner could end the process while the first was still writing.
//! So crashing threads take turns. One writes; the others wait until it is
//! done, up to [`TURN_WAITS`] waits of [`TURN_WAIT_MS`], in case the writer
//! itself hangs. Nothing here calls the system: the caller says who it is
//! and how to wait.

use std::sync::atomic::{AtomicU32, Ordering};

/// How long one wait for the turn lasts, in milliseconds.
pub(crate) const TURN_WAIT_MS: u32 = 10;

/// How many waits a thread makes before it gives up on the turn: with
/// [`TURN_WAIT_MS`], 5 seconds, ample for a report and short enough that a
/// writer that hangs does not keep the game from closing.
pub(crate) const TURN_WAITS: u32 = 500;

/// The value of a holder no thread holds (no thread has id 0).
const FREE: u32 = 0;

/// What [`take`] got.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Turn {
    /// The turn is this thread's: write, then [`give_back`].
    Mine,
    /// This thread already holds it: it crashed again while writing.
    Again,
    /// Another thread kept it past the last wait.
    GaveUp,
}

/// Takes the turn in `holder` for `thread` (a thread id, never 0). While
/// another thread holds it, calls `wait` once per wait; `wait` returns false
/// once the limit has passed, and the turn is given up.
pub(crate) fn take(holder: &AtomicU32, thread: u32, mut wait: impl FnMut() -> bool) -> Turn {
    loop {
        match holder.compare_exchange(FREE, thread, Ordering::Acquire, Ordering::Acquire) {
            Ok(_) => return Turn::Mine,
            Err(current) if current == thread => return Turn::Again,
            Err(_) => {
                if !wait() {
                    return Turn::GaveUp;
                }
            }
        }
    }
}

/// Gives the turn in `holder` back, after [`take`] gave [`Turn::Mine`].
pub(crate) fn give_back(holder: &AtomicU32) {
    holder.store(FREE, Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thread id for the tests.
    const THIS_THREAD: u32 = 7;
    /// Another thread's id.
    const OTHER_THREAD: u32 = 9;

    /// A wait that allows [`TURN_WAITS`] waits and counts them.
    fn counted(waits: &mut u32) -> impl FnMut() -> bool + '_ {
        move || {
            *waits += 1;
            *waits <= TURN_WAITS
        }
    }

    #[test]
    fn a_free_turn_is_taken_without_waiting() {
        let holder = AtomicU32::new(FREE);
        let mut waits = 0;
        assert_eq!(take(&holder, THIS_THREAD, counted(&mut waits)), Turn::Mine);
        assert_eq!(waits, 0);
        assert_eq!(holder.load(Ordering::Relaxed), THIS_THREAD);
    }

    #[test]
    fn a_held_turn_is_taken_once_it_is_given_back() {
        let holder = AtomicU32::new(OTHER_THREAD);
        let mut waits = 0;
        let turn = take(&holder, THIS_THREAD, || {
            waits += 1;
            if waits == 3 {
                give_back(&holder);
            }
            true
        });
        assert_eq!(turn, Turn::Mine);
        assert_eq!(waits, 3);
        assert_eq!(holder.load(Ordering::Relaxed), THIS_THREAD);
    }

    #[test]
    fn the_holder_asking_again_gets_again() {
        let holder = AtomicU32::new(THIS_THREAD);
        let mut waits = 0;
        assert_eq!(take(&holder, THIS_THREAD, counted(&mut waits)), Turn::Again);
        assert_eq!(waits, 0);
        assert_eq!(holder.load(Ordering::Relaxed), THIS_THREAD);
    }

    #[test]
    fn a_turn_never_given_back_is_given_up_after_the_last_wait() {
        let holder = AtomicU32::new(OTHER_THREAD);
        let mut waits = 0;
        assert_eq!(
            take(&holder, THIS_THREAD, counted(&mut waits)),
            Turn::GaveUp
        );
        assert_eq!(waits, TURN_WAITS + 1);
        assert_eq!(holder.load(Ordering::Relaxed), OTHER_THREAD);
    }

    #[test]
    fn giving_back_frees_the_turn() {
        let holder = AtomicU32::new(THIS_THREAD);
        give_back(&holder);
        assert_eq!(holder.load(Ordering::Relaxed), FREE);
    }
}
