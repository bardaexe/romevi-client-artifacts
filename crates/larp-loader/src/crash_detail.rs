// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a crash report says beyond the faulting place and its frames: the
//! thread that crashed, and what the registers' memory refers to.
//!
//! An object is often named only by its first word, its vtable, and a report
//! whose registers hold bare numbers loses it. For each register that points
//! at readable memory the report lists that memory's first words, each as
//! `0`, as a place in a module (`module+rva`: a vtable, a function, a
//! constant) or as `.` for anything else. Only offsets in modules are shown,
//! never the data itself. Memory is read with `ReadProcessMemory`, which
//! fails instead of faulting when another thread frees it meanwhile.
//!
//! A crash report is often passed on: [`without_home`] takes the name of the
//! player's folder out of what it says.

use std::ffi::c_void;

use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, ReadProcessMemory};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, GetCurrentThreadId,
};

use crate::crash::locate_in_module;

/// Words read from where each register points.
const WORDS: usize = 8;

/// Below this nothing is mapped in a Windows process (the first 64 KiB are
/// kept free), so a register holding less is a number, not a pointer.
const LOWEST_POINTER: u64 = 0x1_0000;

/// The highest user-mode address of x64 Windows (128 TiB): a register
/// holding more is not a pointer into this process.
const HIGHEST_POINTER: u64 = 0x7FFF_FFFF_FFFF;

/// The longest thread name shown.
const LONGEST_NAME: usize = 64;

/// What stands for the player's folder.
const HOME_WORD: &str = "%USERPROFILE%";

/// A folder shorter than this (`C:\\` and the like) names nobody.
const SHORTEST_HOME: usize = 4;

/// How a word that is neither zero nor a place in a module is shown.
const OTHER_WORD: &str = ".";

/// The general registers by name, in the order the report lists them.
fn registers(context: &CONTEXT) -> [(&'static str, u64); 16] {
    [
        ("rax", context.Rax),
        ("rbx", context.Rbx),
        ("rcx", context.Rcx),
        ("rdx", context.Rdx),
        ("rsi", context.Rsi),
        ("rdi", context.Rdi),
        ("rsp", context.Rsp),
        ("rbp", context.Rbp),
        ("r8", context.R8),
        ("r9", context.R9),
        ("r10", context.R10),
        ("r11", context.R11),
        ("r12", context.R12),
        ("r13", context.R13),
        ("r14", context.R14),
        ("r15", context.R15),
    ]
}

/// All of it: the thread, then the registers, a line each.
pub(crate) fn lines(context: &CONTEXT) -> String {
    let mut lines = vec![thread_line()];
    lines.extend(register_lines(context));
    lines.push(String::new());
    lines.join("\n")
}

/// The report's line for the thread that crashed: its id and, when it has
/// one, its name. The handler runs on the faulting thread.
fn thread_line() -> String {
    // SAFETY: plain queries of the current thread.
    let (id, name) = unsafe {
        (
            GetCurrentThreadId(),
            crate::stacks::name_of(GetCurrentThread()),
        )
    };
    let name: String = name
        .chars()
        .filter(|letter| !letter.is_control())
        .take(LONGEST_NAME)
        .collect();
    if name.is_empty() {
        format!("  crashed on thread {id}")
    } else {
        format!("  crashed on thread {id} ({name})")
    }
}

/// `text` with every place in the player's folder `home` (`C:\\Users\\name`) written from
/// [`HOME_WORD`] on, however it is written: any case, slashes, or doubled backslashes as Rust
/// prints a path for debugging.
pub(crate) fn without_home(text: &str, home: &str) -> String {
    let home = home.trim_end_matches(['\\', '/']);
    if home.len() < SHORTEST_HOME {
        return text.to_owned();
    }
    let mut text = text.to_owned();
    for written in [
        home.to_owned(),
        home.replace('\\', "\\\\"),
        home.replace('\\', "/"),
    ] {
        // Lower case letter by letter keeps every place where it was.
        let written = written.to_ascii_lowercase();
        while let Some(at) = text.to_ascii_lowercase().find(&written) {
            text.replace_range(at..at + written.len(), HOME_WORD);
        }
    }
    text
}

/// The report's lines for what the registers point at: one per register
/// whose value is a place in a module or readable memory, none for the rest.
fn register_lines(context: &CONTEXT) -> Vec<String> {
    registers(context)
        .into_iter()
        .filter_map(|(name, value)| register_line(name, value, locate_in_module))
        .collect()
}

/// One register's line, `locate` naming an address in a module.
fn register_line(name: &str, value: u64, locate: impl Fn(u64) -> Option<String>) -> Option<String> {
    if !may_point(value) {
        return None;
    }
    if let Some(place) = locate(value) {
        return Some(format!("  {name} = {place}"));
    }
    let mut words = [0u64; WORDS];
    let count = read_words(value as usize, &mut words);
    if count == 0 {
        return None;
    }
    Some(format!(
        "  {name} -> {}",
        describe_words(&words[..count], locate)
    ))
}

/// Whether `value` can be an address in this process at all.
fn may_point(value: u64) -> bool {
    (LOWEST_POINTER..=HIGHEST_POINTER).contains(&value)
}

/// The words as the report shows them, space-separated.
fn describe_words(words: &[u64], locate: impl Fn(u64) -> Option<String>) -> String {
    let shown: Vec<String> = words
        .iter()
        .map(|&word| match word {
            0 => "0".to_owned(),
            _ if may_point(word) => locate(word).unwrap_or_else(|| OTHER_WORD.to_owned()),
            _ => OTHER_WORD.to_owned(),
        })
        .collect();
    shown.join(" ")
}

/// Reads up to `out.len()` words at `at`, none past the end of its region:
/// how many were read (0 when the memory is not committed and readable).
fn read_words(at: usize, out: &mut [u64]) -> usize {
    // SAFETY: a zeroed MEMORY_BASIC_INFORMATION is valid.
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: reads the address space's bookkeeping, not `at` itself.
    if unsafe { VirtualQuery(at as *const c_void, &mut info, size_of_val(&info)) } == 0 {
        return 0;
    }
    let unreadable = info.Protect & (PAGE_GUARD | PAGE_NOACCESS) != 0 || info.Protect == 0;
    if info.State != MEM_COMMIT || unreadable {
        return 0;
    }
    let region_end = info.BaseAddress as usize + info.RegionSize;
    let count = (region_end.saturating_sub(at) / size_of::<u64>()).min(out.len());
    let mut got = 0;
    // SAFETY: into our own buffer of at least `count` words; a read of memory
    // gone meanwhile fails the call instead of faulting.
    let read = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            at as *const c_void,
            out.as_mut_ptr().cast(),
            count * size_of::<u64>(),
            &mut got,
        )
    };
    if read == 0 { 0 } else { got / size_of::<u64>() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A module mapped at 0x1_4000_0000, a megabyte long, for the tests.
    fn in_title(at: u64) -> Option<String> {
        (0x1_4000_0000..0x1_4010_0000)
            .contains(&at)
            .then(|| format!("title.exe+{:#x}", at - 0x1_4000_0000))
    }

    #[test]
    fn the_player_s_folder_is_not_named_however_it_is_written() {
        let home = r"C:\Users\Jo Doe";
        for (said, shown) in [
            (
                r"saved to C:\Users\Jo Doe\Saves",
                r"saved to %USERPROFILE%\Saves",
            ),
            (
                r#"open "c:\\users\\jo doe\\x""#,
                r#"open "%USERPROFILE%\\x""#,
            ),
            (
                "C:/Users/Jo Doe and C:/USERS/JO DOE/a",
                "%USERPROFILE% and %USERPROFILE%/a",
            ),
            (r"D:\Games\é", r"D:\Games\é"),
        ] {
            assert_eq!(without_home(said, home), shown);
        }
        assert_eq!(without_home(r"C:\x", ""), r"C:\x");
        assert_eq!(without_home(r"C:\x", r"C:\"), r"C:\x");
    }

    #[test]
    fn numbers_are_no_pointers() {
        assert!(!may_point(0));
        assert!(!may_point(0x258));
        assert!(!may_point(0xFFFF));
        assert!(may_point(0x1_0000));
        assert!(may_point(0x7FF6_1234_5678));
        assert!(!may_point(0x8000_0000_0000));
        assert!(!may_point(u64::MAX));
    }

    #[test]
    fn words_show_zeros_and_module_places_only() {
        let words = [0x1_4000_1230, 0, 0x2B_4FBE_F6A0, 7, 0x1_400F_FFF8, u64::MAX];
        assert_eq!(
            describe_words(&words, in_title),
            "title.exe+0x1230 0 . . title.exe+0xffff8 ."
        );
    }

    #[test]
    fn a_register_in_a_module_is_named_without_reading_it() {
        let line = register_line("rcx", 0x1_4000_0040, in_title);
        assert_eq!(line.as_deref(), Some("  rcx = title.exe+0x40"));
        assert_eq!(register_line("rax", 0x258, in_title), None);
    }

    #[test]
    fn a_register_on_readable_memory_lists_its_words() {
        let object = [0x1_4000_1230u64, 0, 3, 0, 0, 0, 0, 0];
        let line = register_line("r14", object.as_ptr() as u64, in_title).expect("readable");
        assert_eq!(line, "  r14 -> title.exe+0x1230 0 . 0 0 0 0 0");
    }

    #[test]
    fn a_register_on_memory_given_back_has_no_line() {
        use windows_sys::Win32::System::Memory::{
            MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
        };
        // SAFETY: a page of our own, given back at once; only its address is kept.
        let page = unsafe {
            let page = VirtualAlloc(
                std::ptr::null(),
                4096,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            );
            assert!(!page.is_null());
            assert_ne!(VirtualFree(page, 0, MEM_RELEASE), 0);
            page as u64
        };
        assert_eq!(register_line("rdx", page, |_| None), None);
    }
}
