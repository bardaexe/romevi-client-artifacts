// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a crash report says of the graphics side: the pipeline the thread was giving to a list when
//! it crashed, where that pipeline is from, and the state of the device.
//!
//! The driver has crashed on a list being given a pipeline, and the report named only the driver.
//! The thread notes the pipeline around that one call ([`Giving`]), and a report, which is written on
//! the thread that crashed, reads the note ([`crash_note`]).

use std::cell::Cell;
use std::ptr::null;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use super::host::HostPipeline;

/// [`Origin::state`] of a pipeline that is there, and of one that was let go of.
const THERE: u32 = 0x5645_4948;
const GONE: u32 = 0x454E_4F47;

const SECONDS_A_DAY: f64 = 86_400.0;

/// Where a host pipeline is from.
pub(crate) struct Origin {
    made: Made,
    /// When it was made ([`crate::host::now_us`]), and by which thread.
    at: u64,
    thread: u32,
    /// [`THERE`] until the pipeline goes: a list given one that is gone is said in the report.
    state: AtomicU32,
}

/// How it was made: its name on disk, and the bytes of the cached blob it was made from, if it was.
#[derive(Clone, Default)]
pub(super) struct Made {
    pub(super) name: String,
    pub(super) from_cache: Option<usize>,
}

impl Origin {
    /// Of the pipeline this thread just made (`super::blobs::pipeline`).
    pub(super) fn of_the_last_made() -> Self {
        Self {
            made: super::blobs::take_last_made(),
            at: crate::host::now_us(),
            thread: crate::host::thread_id(),
            state: AtomicU32::new(THERE),
        }
    }

    /// The pipeline is let go of.
    pub(super) fn gone(&self) {
        self.state.store(GONE, Relaxed);
    }

    /// In words, at `now`; `file_days` is how long ago its blob was written.
    fn words(&self, now: u64, file_days: Option<f64>) -> String {
        let made = match self.made.from_cache {
            Some(bytes) => {
                let age = file_days
                    .map_or_else(String::new, |days| format!(", written {days:.1} days ago"));
                format!(
                    "from the cache (blob {}, {bytes} bytes{age})",
                    self.made.name
                )
            }
            None => format!("compiled in this run (blob {})", self.made.name),
        };
        let ms = now.saturating_sub(self.at) as f64 / 1e3;
        format!("{made}, made {ms:.1} ms ago on thread {}", self.thread)
    }
}

thread_local! {
    /// The pipeline this thread is giving to a list now.
    static GIVEN: Cell<*const HostPipeline> = const { Cell::new(null()) };
}

/// While it lives, this thread is giving `pipeline` to a list.
pub(crate) struct Giving;

impl Giving {
    pub(crate) fn new(pipeline: &HostPipeline) -> Self {
        GIVEN.set(pipeline);
        Self
    }
}

impl Drop for Giving {
    fn drop(&mut self) {
        GIVEN.set(null());
    }
}

/// Tells `say` a line at a time what a crash report of this thread says of the graphics side. Each line
/// is told as soon as it is known: what follows it may fault in its turn.
pub fn crash_note(say: &mut dyn FnMut(&str)) {
    let given = GIVEN.get();
    if !given.is_null() {
        say("it was giving a pipeline to a list:");
        // SAFETY: noted by `Giving`, whose borrow of the pipeline outlives the note. Should that borrow
        // be wrong after all, its memory is most often still there and says so below.
        let pipeline = unsafe { &*given };
        if pipeline.origin.state.load(Relaxed) == THERE {
            say(&pipeline.name);
            let days = super::blobs::written_ago(&pipeline.origin.made.name)
                .map(|ago| ago.as_secs_f64() / SECONDS_A_DAY);
            say(&pipeline.origin.words(crate::host::now_us(), days));
            say(if pipeline.on_lists.load(Relaxed) {
                "lists had been given it before"
            } else {
                "no list had been given it before"
            });
        } else {
            say("one that had been let go of already");
        }
    }
    let [compiled, loaded, making, queued] = super::host_counts();
    say(&format!(
        "pipelines: {compiled} compiled, {loaded} from the cache, {making} being made, {queued} queued"
    ));
    if crate::host::host().is_some() {
        let device = crate::descriptor::host::device_removed()
            .map_or_else(|| "not removed".to_owned(), |why| format!("removed: {why}"));
        say(&format!("graphics device: {device}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn origin(from_cache: Option<usize>) -> Origin {
        Origin {
            made: Made {
                name: "ab12".into(),
                from_cache,
            },
            at: 2_000,
            thread: 7,
            state: AtomicU32::new(THERE),
        }
    }

    #[test]
    fn a_pipeline_says_whether_it_is_from_the_cache_and_how_old() {
        assert_eq!(
            origin(Some(345)).words(5_500, Some(13.04)),
            "from the cache (blob ab12, 345 bytes, written 13.0 days ago), made 3.5 ms ago on thread 7"
        );
        assert_eq!(
            origin(None).words(2_000, None),
            "compiled in this run (blob ab12), made 0.0 ms ago on thread 7"
        );
    }

    #[test]
    fn a_thread_giving_no_pipeline_names_none() {
        let mut said = Vec::new();
        crash_note(&mut |line| said.push(line.to_owned()));
        assert!(
            said.iter().any(|line| line.starts_with("pipelines: ")),
            "{said:?}"
        );
        assert!(!said.iter().any(|line| line.contains("giving")), "{said:?}");
    }
}
