// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Trusted launcher policy for persistent local preferences, separate from saves.
use std::{fs, path::{Path, PathBuf}, sync::OnceLock};

use super::{copy_file, plain, seed_once};

static POLICY: OnceLock<Policy> = OnceLock::new();

pub(crate) struct Policy {
    root: PathBuf,
    entries: Vec<(u32, String)>,
}

impl Policy {
    pub(crate) fn new(root: PathBuf, text: &str) -> Result<Self, String> {
        if !root.is_absolute() || text.len() > 1024 {
            return Err("invalid persistent preference policy".into());
        }
        let mut entries = Vec::new();
        for entry in text.split(';').filter(|entry| !entry.is_empty()) {
            let (title, name) = entry.split_once(':').ok_or("invalid preference policy")?;
            if title.len() != 8 || !title.bytes().all(|b| b.is_ascii_hexdigit())
                || name.is_empty() || name.len() > 96
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            {
                return Err("invalid preference policy".into());
            }
            let title = u32::from_str_radix(title, 16).map_err(|error| error.to_string())?;
            let item = (title, name.to_owned());
            if entries.contains(&item) || entries.len() == 8 {
                return Err("duplicate or excessive preference policy".into());
            }
            entries.push(item);
        }
        Ok(Self { root, entries })
    }

    pub(crate) fn settings_file(&self, title: u32) -> Option<PathBuf> {
        self.entries.iter().any(|(id, _)| *id == title)
            .then(|| self.root.join(format!("{title:08X}")).join("settings.ini"))
    }

    pub(crate) fn provider(&self, title: u32) -> Option<(PathBuf, Vec<String>)> {
        let names: Vec<_> = self.entries.iter().filter(|(id, _)| *id == title)
            .map(|(_, name)| name.clone()).collect();
        (!names.is_empty()).then(|| (self.root.join(format!("{title:08X}/saves")), names))
    }

    pub(crate) fn bootstrap(&self, source: Option<&Path>) -> Result<(), String> {
        fs::create_dir_all(&self.root).map_err(|error| error.to_string())?;
        plain(&self.root).map_err(|error| error.to_string())?;
        for (title, name) in &self.entries {
            let directory = self.root.join(format!("{title:08X}"));
            fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
            if let Some(source) = source {
                if !source.is_absolute() { return Err("preference source must be absolute".into()); }
                let source = source.join(format!("{title:08X}"));
                seed_once(&source.join("saves"), &directory.join("saves"), name)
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

/// Called once before any title thread, for both single-player and online launches.
pub(crate) fn configure() -> Result<(), String> {
    let Some(root) = std::env::var_os("ROMEVI_PREFERENCES_DIR") else { return Ok(()); };
    let text = std::env::var("ROMEVI_PREFERENCE_CONTAINERS")
        .map_err(|_| "persistent preferences require an explicit container policy")?;
    let policy = Policy::new(PathBuf::from(root), &text)?;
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
