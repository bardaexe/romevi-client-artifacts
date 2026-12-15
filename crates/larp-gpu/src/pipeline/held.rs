// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Host pipelines held for host lists that have not run yet (ROME VI).
//!
//! A host list that was given a pipeline (`crate::draw::State::bind`) holds
//! it until the list's holds are let go: after the list has run, or at its
//! reset. Each such hold is noted here by the pipeline's address, with the
//! list that took the last one ([`hold`], [`let_go`]). A host pipeline whose
//! own reference goes while a hold is noted ([`released`]) is said once per
//! address: it does not crash (the list's hold keeps the object, and the
//! pipeline's own references wait in the retire path), but it names the path
//! for an exact fix. The driver reads the pipeline a list had before when the
//! list is given another one: freed there, the game crashes in the driver.
//!
//! Cheap enough to stay on: one note per pipeline and list (not per change of
//! pipeline), in one of [`SHARDS`] maps.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use crate::host::{FastMap, FastSet};

/// Maps the notes are spread over, by address, so that lists recorded on
/// several threads seldom wait for one another.
const SHARDS: usize = 16;

/// By address: the holds noted, and the list (`HostList::id`) that took the
/// last.
type Holds = FastMap<usize, (u32, u64)>;

static HELD: [Mutex<Option<Holds>>; SHARDS] = [const { Mutex::new(None) }; SHARDS];

/// Addresses said by [`released`], at most [`SAID_MOST`].
static SAID: Mutex<Option<FastSet<usize>>> = Mutex::new(None);

/// Addresses [`released`] says at most; past that it counts.
const SAID_MOST: usize = 4096;

/// Host pipelines released while a list held them, since the start.
static RELEASED: AtomicU64 = AtomicU64::new(0);

fn shard(at: usize) -> &'static Mutex<Option<Holds>> {
    // Objects are 16-byte aligned or more: mix the bits above.
    &HELD[(at >> 4 ^ at >> 12 ^ at >> 20) % SHARDS]
}

/// A hold of the host pipeline at `at` for host list `list` begins.
pub(crate) fn hold(at: usize, list: u64) {
    let mut held = shard(at).lock().unwrap_or_else(|e| e.into_inner());
    let entry = held
        .get_or_insert_with(Default::default)
        .entry(at)
        .or_insert((0, list));
    entry.0 += 1;
    entry.1 = list;
}

/// A hold noted by [`hold`] ends.
pub(crate) fn let_go(at: usize) {
    let mut held = shard(at).lock().unwrap_or_else(|e| e.into_inner());
    let Some(map) = held.as_mut() else { return };
    if let Some(entry) = map.get_mut(&at) {
        entry.0 = entry.0.saturating_sub(1);
        if entry.0 == 0 {
            map.remove(&at);
        }
    }
}

/// The list that took the last hold of the pipeline at `at`, if one is held.
pub(crate) fn holder(at: usize) -> Option<u64> {
    let held = shard(at).lock().unwrap_or_else(|e| e.into_inner());
    held.as_ref()?.get(&at).map(|&(_, list)| list)
}

/// The host pipeline at `at` (`name`, its shaders) lets go of its own
/// references. Said once per address if a list still holds it; whether it
/// was said.
pub(crate) fn released(at: usize, name: &str) -> bool {
    let Some(list) = holder(at) else { return false };
    let times = RELEASED.fetch_add(1, Relaxed) + 1;
    let first = {
        let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        let said = said.get_or_insert_with(Default::default);
        said.len() < SAID_MOST && said.insert(at)
    };
    if first {
        tracing::warn!(
            list,
            times,
            pipeline = name,
            "pipeline: released while a list still has it bound; the list's hold keeps it until the list has run \
             (said once per pipeline; counted)"
        );
    }
    first
}

#[cfg(test)]
fn released_count() -> u64 {
    RELEASED.load(Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Addresses of their own for each test: the notes are shared by the
    // tests that run at once.

    #[test]
    fn holds_are_counted_and_the_last_list_is_named() {
        let at = 0x7001_0000;
        assert_eq!(holder(at), None);
        hold(at, 3);
        hold(at, 5);
        assert_eq!(holder(at), Some(5), "the list that took the last hold");
        let_go(at);
        assert_eq!(holder(at), Some(5), "one hold is left");
        let_go(at);
        assert_eq!(holder(at), None, "no hold is left");
        let_go(at);
        assert_eq!(holder(at), None, "a let-go without a hold changes nothing");
    }

    #[test]
    fn a_pipeline_released_while_held_is_said_once() {
        let at = 0x7002_0000;
        assert!(
            !released(at, "not held"),
            "nothing to say while no list holds it"
        );
        let before = released_count();
        hold(at, 9);
        assert!(released(at, "held"), "said the first time");
        assert!(!released(at, "held"), "said once per address");
        assert!(released_count() >= before + 2, "each time is counted");
        let_go(at);
        assert!(
            !released(at, "let go"),
            "nothing to say once the list let go"
        );
    }
}
