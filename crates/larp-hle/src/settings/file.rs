// SPDX-License-Identifier: GPL-3.0-or-later
// Changed by the ROME VI contributors, 2026 (NOTICE.md).

//! The settings file: an ini of `key = value` lines under `[section]`
//! headers, with `;` or `#` comments. Kept as its lines, so that a value
//! changed from the menu replaces only the value and every comment stays.

use larp_game::settings::{Page, Setting, When};

pub(super) struct File {
    bom: bool,
    newline: &'static str,
    lines: Vec<String>,
}

/// One `key = value` line: its number (from 1), the key and the value,
/// trimmed, without an inline comment.
pub(super) struct Entry<'a> {
    pub(super) line: usize,
    pub(super) key: &'a str,
    pub(super) value: &'a str,
}

/// The key and the byte range of its value, excluding whitespace and comments.
fn entry(line: &str) -> Option<(&str, std::ops::Range<usize>)> {
    let t = line.trim_start();
    if t.is_empty() || t.starts_with([';', '#', '[']) {
        return None;
    }
    let (key, value) = t.split_once('=')?;
    let value = value.trim_start();
    let start = line.len() - value.len();
    let value = value.split([';', '#']).next()?.trim_end();
    Some((key.trim(), start..start + value.len()))
}

/// The section a page's options are in.
pub(super) fn section(page: Page) -> &'static str {
    match page {
        Page::Picture => "picture",
        Page::Untested => "untested",
        Page::Controller => "controller",
    }
}

impl File {
    pub(super) fn parse(text: &str) -> File {
        let bom = text.starts_with('\u{feff}');
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        File {
            bom,
            newline: if text.contains("\r\n") { "\r\n" } else { "\n" },
            lines: text.lines().map(str::to_owned).collect(),
        }
    }

    /// Lines that are not entries, comments, blank or a section header.
    pub(super) fn strays(&self) -> impl Iterator<Item = usize> + '_ {
        self.lines.iter().enumerate().filter_map(|(i, l)| {
            let t = l.trim();
            let plain = t.is_empty()
                || t.starts_with([';', '#'])
                || (t.starts_with('[') && t.ends_with(']'));
            (!plain && entry(l).is_none()).then_some(i + 1)
        })
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = Entry<'_>> {
        self.lines.iter().enumerate().filter_map(|(i, l)| {
            entry(l).map(|(key, value)| Entry {
                line: i + 1,
                key,
                value: &l[value],
            })
        })
    }

    /// Update the last occurrence in place. Append missing keys to their
    /// section and missing sections to the end of the file.
    pub(super) fn set(&mut self, key: &str, value: &str, page: Page) {
        for line in self.lines.iter_mut().rev() {
            if let Some((k, range)) = entry(line)
                && k == key
            {
                line.replace_range(range, value);
                return;
            }
        }
        let line = format!("{key} = {value}");
        let header = format!("[{}]", section(page));
        match self.lines.iter().position(|l| l.trim() == header) {
            Some(start) => {
                // After the section's last entry, or its header.
                let end = self.lines[start + 1..]
                    .iter()
                    .position(|l| l.trim().starts_with('['))
                    .map_or(self.lines.len(), |n| start + 1 + n);
                let after = (start + 1..end)
                    .rev()
                    .find(|&i| entry(&self.lines[i]).is_some())
                    .unwrap_or(start);
                self.lines.insert(after + 1, line);
            }
            None => {
                self.lines.push(String::new());
                self.lines.push(header);
                self.lines.push(line);
            }
        }
    }

    /// Adds an option the file does not have, at its default, with the
    /// comment a new file gives it, at the end of its section (a file
    /// written by an older build lacks the options added since). Returns
    /// whether it was added.
    pub(super) fn add_missing(&mut self, setting: &Setting) -> bool {
        if self.entries().any(|e| e.key == setting.key) {
            return false;
        }
        self.set(setting.key, "default", setting.page);
        let at = self
            .lines
            .iter()
            .rposition(|l| entry(l).is_some_and(|(k, _)| k == setting.key))
            .expect("just set");
        let comment = comment(setting);
        for (n, line) in std::iter::once(String::new()).chain(comment).enumerate() {
            self.lines.insert(at + n, line);
        }
        true
    }

    pub(super) fn text(&self) -> String {
        let mut text = String::from(if self.bom { "\u{feff}" } else { "" });
        text.push_str(&self.lines.join(self.newline));
        text.push_str(self.newline);
        text
    }
}

/// The values an option takes, for its comment and for a warning.
pub(super) fn values(setting: &Setting) -> String {
    let numbers: Vec<Option<i64>> = setting
        .choices
        .iter()
        .map(|c| c.text.parse::<i64>().ok().filter(|&n| n as f64 == c.value))
        .collect();
    let consecutive = numbers.len() > 4
        && numbers.iter().all(Option::is_some)
        && numbers
            .windows(2)
            .all(|w| w[1].unwrap() == w[0].unwrap() + 1);
    if consecutive {
        return format!(
            "default, {} to {}",
            setting.choices[0].text,
            setting.choices[setting.choices.len() - 1].text
        );
    }
    let mut out = String::from("default");
    for c in setting.choices {
        out.push_str(", ");
        out.push_str(c.text);
    }
    out
}

/// When a change takes effect, as the file's comments and the menu say it.
pub(super) fn when(when: When) -> String {
    match when {
        When::Now => "Takes effect at once.".into(),
        When::Reset => "Takes effect at once: the title makes its renderer's resources again.".into(),
        When::Start(why) => format!("Takes effect at the next start ({why})."),
    }
}

/// An option's two comment lines: what it is, and its values and when a
/// change takes effect.
fn comment(s: &Setting) -> [String; 2] {
    let mut tail = format!("Values: {}. {}", values(s), when(s.when));
    if let Some(var) = s.env {
        tail.push_str(&format!(" {var} wins over it."));
    }
    [format!("; {}. {}", told(s.label), told(s.about)), format!("; {tail}")]
}

/// VODKA's words for an option, without the keys and the menu a build without them does not have
/// (`super::LAYER_MENU`).
fn told(words: &str) -> String {
    if super::LAYER_MENU {
        return words.to_owned();
    }
    [
        (", the map and F10", " and the map"),
        (" (F10)", ""),
        (" (F11 hides it)", ""),
    ]
    .into_iter()
    .fold(words.to_owned(), |words, (menu, without)| words.replace(menu, without))
}

/// Options a new file sets: the frame-rate cap at 60 frames a second, which
/// ROME VI's launch used to fix for the whole run before the cap moved into
/// this file (where it changes while the title runs).
const STARTING: &[(&str, &str)] = &[("frame_rate", "60")];

/// The file as it is written when there is none: every option at its
/// default, which leaves the title's own values, but those of [`STARTING`].
pub(super) fn default_text() -> String {
    let mut out = String::from(
        "; The compatibility layer's settings for this title: the title's graphics settings, which the
; console build has no menu for, and the layer's own options.
;
; `default` leaves the title's own value (the layer's, for one of the layer's options): with every key at
; default this file changes nothing. The ROME VI launcher shows the same options (the build's game
; settings) and changes one line at a time here, keeping these comments; while the game runs it reads
; this file again and applies a change as each option's comment says (at once, or at the next start).
; An environment variable that sets the same thing (each option's comment names it) wins over this
; file. Unknown keys and values not listed are reported in the log and ignored.
",
    );
    for page in [Page::Picture, Page::Controller, Page::Untested] {
        out.push('\n');
        match page {
            Page::Picture => out.push_str("; Settings whose effect was read in the title's code.\n"),
            Page::Controller => out.push_str("; The controller: the DualSense, as the PS5 version has it, and what each\n; button presses while you play.\n"),
            Page::Untested => out.push_str(
                "; Untested: settings the title reads whose effect on this host is not known. Quality levels:\n\
                 ; low, medium, high, ultra.\n",
            ),
        }
        out.push_str(&format!("[{}]\n", section(page)));
        for s in super::definitions().filter(|s| s.page == page && super::in_file(s)) {
            out.push('\n');
            for line in comment(s) {
                out.push_str(&line);
                out.push('\n');
            }
            let value = STARTING.iter().find(|(k, _)| *k == s.key).map_or("default", |(_, v)| *v);
            out.push_str(&format!("{} = {value}\n", s.key));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{LAYER_MENU, definitions, in_file};

    #[test]
    fn an_older_file_gets_the_options_added_since_with_their_comments_once() {
        // A file without the performance overlay, as builds before it wrote.
        let old: String = default_text()
            .lines()
            .filter(|l| !l.contains("perf_overlay") && !l.starts_with("; Performance overlay."))
            .map(|l| format!("{l}\n"))
            .collect();
        let mut file = File::parse(&old);
        let perf = definitions().find(|s| s.key == "perf_overlay").unwrap();
        assert!(file.add_missing(perf));
        let text = file.text();
        assert!(text.contains("\nperf_overlay = default\n"));
        assert!(text.contains("; Performance overlay. "));
        // In its section, before the next one.
        let at = text.find("perf_overlay = default").unwrap();
        assert!(at > text.find("[picture]").unwrap() && at < text.find("[untested]").unwrap());
        // Once only; every other option was there already.
        assert!(!file.add_missing(perf));
        assert!(definitions().filter(|s| in_file(s)).all(|s| !file.add_missing(s)));
        assert_eq!(file.text(), text);
    }

    /// What the player set in game build 0.1.33 is what this build puts in: every option and value of
    /// it is known here and stands for the same.
    #[test]
    fn a_file_of_build_0_1_33_keeps_every_value() {
        let options: Vec<(&str, Vec<(&str, f64)>)> = include_str!("options-0.1.33.txt")
            .lines()
            .filter(|l| !l.starts_with(';'))
            .map(|l| {
                let (key, values) = l.split_once(": ").unwrap();
                let value = |v: &'static str| v.rsplit_once(" = ").map(|(text, v)| (text, v.parse().unwrap())).unwrap();
                (key, values.split(" | ").map(value).collect())
            })
            .collect();
        assert_eq!(options.len(), 111);
        let most = options.iter().map(|(_, values)| values.len()).max().unwrap();
        for n in 0..most {
            // Each option at its n-th value, or its last.
            let set = |values: &[(&'static str, f64)]| values[n.min(values.len() - 1)];
            let old: String = options.iter().map(|(key, values)| format!("{key} = {}\n", set(values).0)).collect();
            let mut file = File::parse(&format!("[picture]\n{old}"));
            for def in definitions().filter(|s| in_file(s)) {
                file.add_missing(def);
            }
            let kept = super::super::options(std::path::Path::new("settings.ini"), &file);
            for (key, values) in &options {
                let option = kept.iter().find(|o| o.def.key == *key).unwrap_or_else(|| panic!("{key} is gone"));
                let (text, value) = set(values);
                let picked = option.wanted.map(|i| option.def.choices[i].value);
                // The resolution is the launch's, and no line of the file, in both builds.
                let from_file = (!option.def.at_launch()).then_some(value);
                assert_eq!(picked, from_file, "{key} = {text}");
                assert_eq!(option.def.at_launch(), *key == "resolution", "{key}");
            }
        }
    }

    #[test]
    fn a_new_file_starts_at_60_frames_a_second_and_every_other_option_at_default() {
        let text = default_text();
        let file = File::parse(&text);
        let mut seen = 0;
        for e in file.entries() {
            let s = definitions().find(|s| s.key == e.key).expect(e.key);
            assert!(s.choices.iter().any(|c| c.text == e.value) || e.value == "default", "{}", e.key);
            let starting = if e.key == "frame_rate" { "60" } else { "default" };
            assert_eq!(e.value, starting, "{}", e.key);
            seen += 1;
        }
        assert_eq!(seen, definitions().filter(|s| in_file(s)).count());
        assert!(LAYER_MENU || !(text.contains("F10") || text.contains("F11")));
    }
}
