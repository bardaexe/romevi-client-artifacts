// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The settings file watched while the title runs, so that a change the
//! launcher writes reaches the game without a restart.
//!
//! A thread (`settings-watch`) reads the file every [`EVERY`]. Two reads in
//! a row that are equal and differ from the text this run last applied or
//! wrote ([`super::State::applied`]) make that text pending ([`Debounce`]):
//! a file being written shows as two different reads and waits. The pending
//! text is taken at the next poll of the input ([`super::poll`]), the
//! thread that changes the settings, and applied there ([`super::reload`]).
//!
//! The same thread writes the status file beside the settings file
//! ([`super::status_text`]): what this run puts into the title for each
//! option and when a change of it takes effect. It is written when
//! something changed ([`status_changed`]) and looked at again every
//! [`STATUS_EVERY`], since a status the layer reports (the upscaler that
//! answers, the HDR state) can change on its own.
//!
//! The only input is the file at the path the launch gave; its text is
//! never run or used as a path, every value is checked against its
//! option's own list, and a file over [`MOST`] bytes is not read.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How often the file is read.
pub(super) const EVERY: Duration = Duration::from_millis(300);
/// How often the status is looked at when nothing asked for it.
const STATUS_EVERY: Duration = Duration::from_secs(2);
/// The largest settings file read.
pub(super) const MOST: u64 = 64 * 1024;

/// A text found stable on disk, waiting for the next poll.
static PENDING: Mutex<Option<String>> = Mutex::new(None);
static HAS_PENDING: AtomicBool = AtomicBool::new(false);
/// The status file is to be written again.
static STATUS: AtomicBool = AtomicBool::new(true);

/// The file's text, if it reads and is not over [`MOST`] bytes.
pub(super) fn read(path: &Path) -> Option<String> {
    use std::io::Read as _;
    let file = std::fs::File::open(path).ok()?;
    let mut text = String::new();
    file.take(MOST + 1).read_to_string(&mut text).ok()?;
    if text.len() as u64 > MOST {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Ordering::Relaxed) {
            tracing::warn!(
                "settings: {} is over {} KiB; changes to it are not read",
                path.display(),
                MOST / 1024
            );
        }
        return None;
    }
    Some(text)
}

/// Two reads in a row that are equal make a text stable; a stable text
/// that is not the one applied is given once.
#[derive(Default)]
pub(super) struct Debounce {
    previous: Option<String>,
    pending: bool,
}

impl Debounce {
    /// One read of the file (`None`: it did not read). `applied` says
    /// whether a text is the one this run applied or wrote last.
    pub(super) fn observe(
        &mut self,
        text: Option<String>,
        applied: impl Fn(&str) -> bool,
    ) -> Option<String> {
        if text != self.previous {
            self.pending = text.as_deref().is_some_and(|t| !applied(t));
            self.previous = text;
            return None;
        }
        if !std::mem::take(&mut self.pending) {
            return None;
        }
        self.previous.clone().filter(|t| !applied(t))
    }
}

/// A text found stable is pending, if none newer was taken.
fn put(text: String) {
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(text);
    HAS_PENDING.store(true, Ordering::Release);
}

/// The pending text, once.
pub(super) fn take() -> Option<String> {
    if !HAS_PENDING.swap(false, Ordering::AcqRel) {
        return None;
    }
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// The status file is written again at the watch's next turn.
pub(super) fn status_changed() {
    STATUS.store(true, Ordering::Release);
}

/// The status file beside the settings file at `path`.
pub(super) fn status_path(path: &Path) -> PathBuf {
    path.with_file_name("settings.status.json")
}

/// Writes `text` through a file beside `path` put in its place.
pub(super) fn write(path: &Path, text: &str) -> std::io::Result<()> {
    let new = path.with_extension("json.new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, path)
}

/// Starts the watch of the settings file at `path`, once a run.
pub(super) fn start(path: PathBuf) {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let started = std::thread::Builder::new()
        .name("settings-watch".into())
        .spawn(move || run(&path));
    if let Err(e) = started {
        tracing::warn!(
            "settings: the file is not watched ({e}); changes take effect at the next start"
        );
    }
}

fn run(path: &Path) {
    larp_tracy::thread_name("settings-watch");
    let status = status_path(path);
    let mut debounce = Debounce::default();
    let mut written = String::new();
    let mut rev = 0u64;
    let mut looked = Instant::now();
    loop {
        std::thread::sleep(EVERY);
        if let Some(text) = debounce.observe(read(path), super::is_applied) {
            put(text);
        }
        if STATUS.swap(false, Ordering::AcqRel) || looked.elapsed() >= STATUS_EVERY {
            looked = Instant::now();
            let Some(body) = super::status_text() else {
                continue;
            };
            if body == written {
                continue;
            }
            rev += 1;
            let text = format!(
                "{{\"format\":1,\"pid\":{},\"rev\":{rev},{body}}}\n",
                std::process::id()
            );
            match write(&status, &text) {
                Ok(()) => written = body,
                Err(e) => tracing::debug!("settings: {} not written ({e})", status.display()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_as(d: &mut Debounce, text: &str, applied: &str) -> Option<String> {
        d.observe(Some(text.to_owned()), |t| t == applied)
    }

    #[test]
    fn a_stable_new_text_is_given_once() {
        let mut d = Debounce::default();
        assert_eq!(read_as(&mut d, "a", "old"), None);
        assert_eq!(read_as(&mut d, "a", "old").as_deref(), Some("a"));
        assert_eq!(read_as(&mut d, "a", "old"), None);
    }

    #[test]
    fn a_half_written_file_waits_for_two_equal_reads() {
        let mut d = Debounce::default();
        assert_eq!(read_as(&mut d, "a = 1\nb", "old"), None);
        assert_eq!(read_as(&mut d, "a = 1\nb = 2\n", "old"), None);
        assert_eq!(
            read_as(&mut d, "a = 1\nb = 2\n", "old").as_deref(),
            Some("a = 1\nb = 2\n")
        );
    }

    #[test]
    fn the_runs_own_save_is_not_given() {
        let mut d = Debounce::default();
        assert_eq!(read_as(&mut d, "saved", "saved"), None);
        assert_eq!(read_as(&mut d, "saved", "saved"), None);
        // Applied between the two reads (taken by a key press first).
        assert_eq!(read_as(&mut d, "new", "old"), None);
        assert_eq!(read_as(&mut d, "new", "new"), None);
    }

    #[test]
    fn a_missing_file_gives_nothing() {
        let mut d = Debounce::default();
        assert_eq!(d.observe(None, |_| false), None);
        assert_eq!(d.observe(None, |_| false), None);
    }

    #[test]
    fn a_file_over_the_cap_is_not_read() {
        let dir = std::env::temp_dir().join(format!("larp-watch-cap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let big = dir.join("big.ini");
        std::fs::write(&big, "x".repeat(MOST as usize + 1)).unwrap();
        assert_eq!(read(&big), None);
        let small = dir.join("small.ini");
        std::fs::write(&small, "a = 1\n").unwrap();
        assert_eq!(read(&small).as_deref(), Some("a = 1\n"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_status_is_written_beside_the_settings() {
        let p = Path::new("C:/p/preferences/7952987A/settings.ini");
        assert_eq!(
            status_path(p),
            Path::new("C:/p/preferences/7952987A/settings.status.json")
        );
    }
}
