// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Trusted launcher policy for persistent local preferences, separate from saves.
//!
//! `title:container`, separated by `;`. A container may be followed by `=` and the numbers it may hold,
//! separated by `,`: it is then kept, and taken over from the source, only while it is a list of those
//! numbers and nothing else ([`super::numbers`]). So what the player agreed to outlasts an online run and
//! nothing of a story or a session does.
use std::{fs, path::{Path, PathBuf}, sync::OnceLock};

use super::{copy_file, holds_only, plain, seed_once};

static POLICY: OnceLock<Policy> = OnceLock::new();

pub(crate) struct Policy {
    root: PathBuf,
    entries: Vec<Entry>,
}

/// One container kept between runs.
struct Entry {
    title: u32,
    name: String,
    /// The only numbers it may hold; `None`: whatever the title puts in it.
    only: Option<Vec<u32>>,
}

/// The most numbers an entry names.
const NUMBERS_MAX: usize = 32;

fn numbers(text: &str) -> Result<Vec<u32>, String> {
    let numbers: Result<Vec<u32>, _> = text.split(',').map(str::parse).collect();
    numbers.ok().filter(|numbers| numbers.len() <= NUMBERS_MAX)
        .ok_or_else(|| "invalid preference policy".into())
}

impl Policy {
    pub(crate) fn new(root: PathBuf, text: &str) -> Result<Self, String> {
        if !root.is_absolute() || text.len() > 1024 {
            return Err("invalid persistent preference policy".into());
        }
        let mut entries = Vec::new();
        for entry in text.split(';').filter(|entry| !entry.is_empty()) {
            let (title, name) = entry.split_once(':').ok_or("invalid preference policy")?;
            let (name, only) = match name.split_once('=') {
                Some((name, only)) => (name, Some(numbers(only)?)),
                None => (name, None),
            };
            if title.len() != 8 || !title.bytes().all(|b| b.is_ascii_hexdigit())
                || name.is_empty() || name.len() > 96
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            {
                return Err("invalid preference policy".into());
            }
            let title = u32::from_str_radix(title, 16).map_err(|error| error.to_string())?;
            if entries.iter().any(|entry: &Entry| entry.title == title && entry.name == name)
                || entries.len() == 8
            {
                return Err("duplicate or excessive preference policy".into());
            }
            entries.push(Entry { title, name: name.to_owned(), only });
        }
        Ok(Self { root, entries })
    }

    pub(crate) fn settings_file(&self, title: u32) -> Option<PathBuf> {
        self.entries.iter().any(|entry| entry.title == title)
            .then(|| self.root.join(format!("{title:08X}")).join("settings.ini"))
    }

    pub(crate) fn provider(&self, title: u32) -> Option<(PathBuf, Vec<String>)> {
        let names: Vec<_> = self.entries.iter().filter(|entry| entry.title == title)
            .map(|entry| entry.name.clone()).collect();
        (!names.is_empty()).then(|| (self.root.join(format!("{title:08X}/saves")), names))
    }

    pub(crate) fn bootstrap(&self, source: Option<&Path>) -> Result<(), String> {
        fs::create_dir_all(&self.root).map_err(|error| error.to_string())?;
        plain(&self.root).map_err(|error| error.to_string())?;
        for Entry { title, name, only } in &self.entries {
            let directory = self.root.join(format!("{title:08X}"));
            fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
            let holds = |blob: &[u8]| only.as_ref().is_some_and(|only| holds_only(blob, only));
            let accepts: Option<super::Accepts> = only.is_some().then_some(&holds);
            if let Some(accepts) = accepts {
                super::drop_unless(&directory.join("saves"), name, accepts)
                    .map_err(|error| format!("checking native preferences: {error}"))?;
            }
            if let Some(source) = source {
                if !source.is_absolute() { return Err("preference source must be absolute".into()); }
                let source = source.join(format!("{title:08X}"));
                seed_once(&source.join("saves"), &directory.join("saves"), name, accepts)
                    .map_err(|error| format!("initializing native preferences: {error}"))?;
                let target = directory.join("settings.ini");
                match plain(&target) {
                    Ok(metadata) if metadata.is_file() => {},
                    Ok(_) => return Err("preference settings file expected".into()),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        let initial = source.join("settings.ini");
                        match plain(&initial) {
                            Ok(_) => copy_file(&initial, &target, 256 * 1024).map_err(|error| error.to_string())?,
                            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
                            Err(error) => return Err(error.to_string()),
                        }
                    },
                    Err(error) => return Err(error.to_string()),
                }
            }
        }
        Ok(())
    }
}

/// The policy the launch asks for, if it asks for one.
fn asked() -> Result<Option<Policy>, String> {
    let Some(root) = std::env::var_os("ROMEVI_PREFERENCES_DIR") else { return Ok(None); };
    let text = std::env::var("ROMEVI_PREFERENCE_CONTAINERS")
        .map_err(|_| "persistent preferences require an explicit container policy")?;
    Policy::new(PathBuf::from(root), &text).map(Some)
}

/// [`settings_file`], also before [`configure`]: what it will be. Makes no folder.
pub(crate) fn asked_settings_file(title: u32) -> Option<PathBuf> {
    match POLICY.get() {
        Some(policy) => policy.settings_file(title),
        None => asked().ok()??.settings_file(title),
    }
}

/// Called once before any title thread, for both single-player and online launches.
pub(crate) fn configure() -> Result<(), String> {
    let Some(policy) = asked()? else { return Ok(()); };
    let source = std::env::var_os("ROMEVI_PREFERENCE_SOURCE").map(PathBuf::from);
    policy.bootstrap(source.as_deref())?;
    POLICY.set(policy).map_err(|_| "preference policy already initialized".into())
}

pub(crate) fn settings_file(title: u32) -> Option<PathBuf> {
    POLICY.get()?.settings_file(title)
}

pub(crate) fn provider(title: u32) -> Option<(PathBuf, Vec<String>)> {
    POLICY.get()?.provider(title)
}
