// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the title stood while it made no progress, written to the crash log
//! before its watchdog ends it.
//!
//! The title's watchdog (`hooks.rs`, `HEARTBEAT`) ends the process when its
//! heartbeat stands still for 30 s, and nothing says where the title was. A
//! thread of ours ([`start_stall_sampler`]) reads the heartbeat once a second,
//! with the count of our own feeds of it (the pipeline feeder adds one to it
//! while pipelines are made). The title advanced when the heartbeat moved by
//! more than our feeds explain ([`Progress::step`]). Without title progress
//! for [`FIRST_SAMPLE_AFTER`] and again for [`SECOND_SAMPLE_AFTER`] it writes
//! a block to the crash log: `larp: stall N s without progress`, a line with
//! the title frames the threads stand in, and every thread's stack, threads
//! with the same stack written once with their count. The heartbeat is only
//! read, and threads are suspended only for the walk (`stacks.rs`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::crash::{append_to_log, locate};
use crate::stacks::every_stack;

/// Time without title progress before the first sample.
pub(crate) const FIRST_SAMPLE_AFTER: Duration = Duration::from_secs(10);

/// Time without title progress before the second, last sample of a stall
/// (the watchdog ends the title at 30 s).
pub(crate) const SECOND_SAMPLE_AFTER: Duration = Duration::from_secs(25);

/// The samples of one stall, in order.
const SAMPLES_AFTER: [Duration; 2] = [FIRST_SAMPLE_AFTER, SECOND_SAMPLE_AFTER];

/// How often the sampler reads the heartbeat.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// Heartbeat steps our feeds may add beyond their count: the feeder adds to
/// the heartbeat before it counts the feed, so a look between the two sees
/// one step that is ours but not yet counted.
const UNCOUNTED_FEED_STEPS: u64 = 1;

/// Title frames named on a block's summary line: four keep it within the 300 characters
/// the launcher keeps of a crash log line.
const SUMMARY_FRAMES: usize = 4;

/// How the title's image is named in a located frame
/// (`PreparedImage::file_name`).
const TITLE_IMAGE_PREFIX: &str = "larp-image-";

/// What the thread is called.
const THREAD_NAME: &str = "larp-stall-sampler";

/// A sample asked for: how long the title has made no progress.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Sample {
    pub(crate) stalled: Duration,
}

/// One look at the heartbeat and our feeds of it.
#[derive(Clone, Copy)]
struct Look {
    heartbeat: u64,
    feeds: u64,
}

/// Whether the title advances, from one look to the next.
#[derive(Default)]
pub(crate) struct Progress {
    /// The last look (none before the first).
    last: Option<Look>,
    /// When the title last advanced (or the first look).
    since: Duration,
    /// Samples taken since then.
    taken: usize,
}

impl Progress {
    /// Takes a look at `now` (time on any steady clock) and says whether to
    /// sample: the title advanced when the heartbeat moved by more than our
    /// feeds since the last look explain; without that for each of
    /// [`SAMPLES_AFTER`] in turn, a sample. Progress starts over.
    pub(crate) fn step(&mut self, heartbeat: u64, feeds: u64, now: Duration) -> Option<Sample> {
        let look = Look { heartbeat, feeds };
        let Some(last) = self.last.replace(look) else {
            self.since = now;
            return None;
        };
        let moved = heartbeat.wrapping_sub(last.heartbeat);
        let ours = feeds.wrapping_sub(last.feeds);
        if moved > ours.saturating_add(UNCOUNTED_FEED_STEPS) {
            self.since = now;
            self.taken = 0;
            return None;
        }
        let stalled = now.saturating_sub(self.since);
        let due = *SAMPLES_AFTER.get(self.taken)?;
        if stalled < due {
            return None;
        }
        self.taken += 1;
        Some(Sample { stalled })
    }
}

/// A thread's stack with its frames located (`module+rva`).
pub(crate) struct Located {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) frames: Vec<String>,
}

/// Threads that stand in the same stack.
struct Group<'a> {
    threads: Vec<&'a Located>,
    frames: &'a [String],
}

/// Threads grouped by their stack, in the order the first of each comes.
fn groups(stacks: &[Located]) -> Vec<Group<'_>> {
    let mut groups: Vec<Group<'_>> = Vec::new();
    for stack in stacks {
        match groups
            .iter_mut()
            .find(|group| group.frames == stack.frames.as_slice())
        {
            Some(group) => group.threads.push(stack),
            None => groups.push(Group {
                threads: vec![stack],
                frames: &stack.frames,
            }),
        }
    }
    groups
}

/// "1 thread", "3 threads".
fn threads(count: usize) -> String {
    if count == 1 {
        "1 thread".to_owned()
    } else {
        format!("{count} threads")
    }
}

/// The summary line: the first title frame of each stack, the threads in it
/// counted, at most [`SUMMARY_FRAMES`].
fn summary(groups: &[Group<'_>]) -> String {
    let mut frames: Vec<(&str, usize)> = Vec::new();
    for group in groups {
        let Some(frame) = group
            .frames
            .iter()
            .find(|frame| frame.starts_with(TITLE_IMAGE_PREFIX))
        else {
            continue;
        };
        match frames.iter_mut().find(|(seen, _)| *seen == frame.as_str()) {
            Some((_, count)) => *count += group.threads.len(),
            None => frames.push((frame.as_str(), group.threads.len())),
        }
    }
    if frames.is_empty() {
        return "larp: stall frames: none in the title".to_owned();
    }
    let named: Vec<String> = frames
        .into_iter()
        .take(SUMMARY_FRAMES)
        .map(|(frame, count)| format!("{frame} ({})", threads(count)))
        .collect();
    format!("larp: stall frames: {}", named.join(", "))
}

/// The block written for a sample: the header, the summary line, then each
/// stack once with the threads standing in it.
pub(crate) fn block(stalled: Duration, stacks: &[Located]) -> String {
    use std::fmt::Write;
    let groups = groups(stacks);
    let mut text = format!(
        "larp: stall {} s without progress ({}, {} different stacks)\n{}\n",
        stalled.as_secs(),
        threads(stacks.len()),
        groups.len(),
        summary(&groups)
    );
    for group in &groups {
        let names: Vec<String> = group
            .threads
            .iter()
            .map(|thread| match thread.name.as_str() {
                "" => thread.id.to_string(),
                name => format!("{} \"{name}\"", thread.id),
            })
            .collect();
        let _ = writeln!(
            text,
            "  {}: {}",
            threads(group.threads.len()),
            names.join(", ")
        );
        if group.frames.is_empty() {
            text.push_str("    (no frames)\n");
        }
        for (i, frame) in group.frames.iter().enumerate() {
            let _ = writeln!(text, "    #{i:<2} {frame}");
        }
    }
    text
}

/// Every other thread's stack, its frames located.
fn located_stacks() -> Vec<Located> {
    every_stack()
        .into_iter()
        .map(|stack| Located {
            id: stack.id,
            name: stack.name,
            frames: stack.frames.iter().map(|pc| locate(*pc as usize)).collect(),
        })
        .collect()
}

/// Writes a sample's block to the crash log, and its first two lines to
/// stderr.
fn take(sample: &Sample) {
    let text = block(sample.stalled, &located_stacks());
    for line in text.lines().take(2) {
        eprintln!("{line}");
    }
    append_to_log(&text);
}

/// Starts, once, the thread that samples every thread's stack when the
/// title stops advancing. `heartbeat` is the title's watchdog heartbeat
/// (`watchdog_heartbeat`), `feeds` counts our own feeds of it.
pub fn start_stall_sampler(heartbeat: usize, feeds: fn() -> u64) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let spawned = std::thread::Builder::new()
            .name(THREAD_NAME.into())
            .spawn(move || {
                let start = Instant::now();
                let mut progress = Progress::default();
                loop {
                    // SAFETY: the heartbeat of this build of the title, an
                    // aligned 8-byte value in its mapped data; only read.
                    let beat =
                        unsafe { (*(heartbeat as *const AtomicU64)).load(Ordering::Relaxed) };
                    if let Some(sample) = progress.step(beat, feeds(), start.elapsed()) {
                        take(&sample);
                    }
                    std::thread::sleep(LOOK_EVERY);
                }
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "stall sampler: no thread");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The title's heartbeat step in one look of these tests (a time).
    const TITLE_STEP: u64 = 1000;

    fn secs(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    /// Steps `progress` once a second from `from` to `to` (inclusive) with
    /// `heartbeat` and `feeds` given per second; the seconds a sample came.
    fn run(
        progress: &mut Progress,
        seconds: std::ops::RangeInclusive<u64>,
        beat: impl Fn(u64) -> (u64, u64),
    ) -> Vec<u64> {
        seconds
            .filter(|&second| {
                let (heartbeat, feeds) = beat(second);
                progress.step(heartbeat, feeds, secs(second)).is_some()
            })
            .collect()
    }

    #[test]
    fn steady_progress_asks_for_nothing() {
        let mut progress = Progress::default();
        let samples = run(&mut progress, 0..=120, |second| (second * TITLE_STEP, 0));
        assert!(samples.is_empty());
    }

    #[test]
    fn a_stall_asks_twice_then_waits() {
        let mut progress = Progress::default();
        let frozen = 5 * TITLE_STEP;
        let samples = run(&mut progress, 0..=60, |second| {
            (second.min(5) * TITLE_STEP, 0)
        });
        assert_eq!(
            samples,
            [15, 30],
            "10 s and 25 s after the last progress at 5 s"
        );
        assert_eq!(progress.step(frozen, 0, secs(61)), None);
    }

    #[test]
    fn a_sample_says_how_long_the_title_stood() {
        let mut progress = Progress::default();
        progress.step(0, 0, secs(0));
        for second in 1..10 {
            assert_eq!(progress.step(0, 0, secs(second)), None);
        }
        assert_eq!(
            progress.step(0, 0, secs(10)),
            Some(Sample { stalled: secs(10) })
        );
    }

    #[test]
    fn a_stall_hidden_only_by_our_feeds_is_a_stall() {
        let mut progress = Progress::default();
        // Our feeder adds two a second; the feeds counter lags it by one at
        // every other look.
        let samples = run(&mut progress, 0..=30, |second| {
            let fed = 2 * second;
            (fed, fed - second % 2)
        });
        assert_eq!(samples, [10, 25]);
    }

    #[test]
    fn the_title_and_our_feeds_together_are_progress() {
        let mut progress = Progress::default();
        let samples = run(&mut progress, 0..=60, |second| {
            (second * TITLE_STEP + 2 * second, 2 * second)
        });
        assert!(samples.is_empty());
    }

    #[test]
    fn recovery_between_samples_starts_over() {
        let mut progress = Progress::default();
        // Stands still from 0 s, advances once at 15 s, then stands again.
        let beat = |second: u64| (if second >= 15 { TITLE_STEP } else { 0 }, 0);
        let samples = run(&mut progress, 0..=60, beat);
        assert_eq!(samples, [10, 25, 40], "10 s, then 10 s and 25 s after 15 s");
    }

    fn thread(id: u32, name: &str, frames: &[&str]) -> Located {
        Located {
            id,
            name: name.to_owned(),
            frames: frames.iter().map(|frame| (*frame).to_owned()).collect(),
        }
    }

    #[test]
    fn a_block_writes_each_stack_once_with_its_threads() {
        let title = "larp-image-0123456789abcdef.dll+0x2215b10";
        let wait = ["ntdll.dll+0x9f8a4", title];
        let stacks = [
            thread(
                1,
                "main",
                &["ntdll.dll+0x1", "larp-image-0123456789abcdef.dll+0x10"],
            ),
            thread(2, "", &wait),
            thread(3, "worker", &wait),
            thread(4, "", &[]),
        ];
        let text = block(secs(10), &stacks);
        let expected = "\
larp: stall 10 s without progress (4 threads, 3 different stacks)
larp: stall frames: larp-image-0123456789abcdef.dll+0x10 (1 thread), larp-image-0123456789abcdef.dll+0x2215b10 (2 threads)
  1 thread: 1 \"main\"
    #0  ntdll.dll+0x1
    #1  larp-image-0123456789abcdef.dll+0x10
  2 threads: 2, 3 \"worker\"
    #0  ntdll.dll+0x9f8a4
    #1  larp-image-0123456789abcdef.dll+0x2215b10
  1 thread: 4
    (no frames)
";
        assert_eq!(text, expected);
    }

    #[test]
    fn a_block_without_title_frames_says_so() {
        let text = block(secs(25), &[thread(7, "", &["ntdll.dll+0x2"])]);
        assert!(
            text.contains("larp: stall frames: none in the title\n"),
            "{text}"
        );
    }
}
