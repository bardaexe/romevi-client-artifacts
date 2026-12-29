// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A real crash and its report: this test starts itself again, that process reads a place nothing is
//! mapped at, and what the crash log then holds is read back.

#![cfg(windows)]

use std::path::PathBuf;
use std::process::Command;

use windows_sys::Win32::System::Diagnostics::Debug::{
    SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode,
};

/// Names the crash log to the process that crashes.
const LOG: &str = "ROMEVI_TEST_CRASH_LOG";
/// The name of the thread that crashes.
const THREAD: &str = "pretend title thread";
/// A place in the first 64 KiB, where nothing is ever mapped.
const NOWHERE: usize = 0x10;
/// What the object a register points at holds and no report may show.
const SECRET: [u8; 8] = *b"TICKET42";
/// The folder of a player as Windows names it to the process that crashes.
const HOME: &str = r"C:\Users\Jo Doe";
/// What the part of the runtime that is asked last says before it faults itself.
const NOTED: &str = "the last thing known";
/// How `mov rax, [rax]`, the instruction that crashes, is encoded.
const MOV_RAX_FROM_RAX: &str = "48 8b 00";
/// What a process ends with after an access violation nobody handled.
const ACCESS_VIOLATION: i32 = 0xC000_0005_u32 as i32;

/// Not a test of its own: what the crashing process runs.
#[test]
#[ignore = "crashes on purpose; started by the test below"]
fn crash_on_purpose() {
    let Some(log) = std::env::var_os(LOG) else {
        return;
    };
    // SAFETY: only tells Windows to show no window about this crash.
    unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX) };
    larp_loader::log_crashes_to(PathBuf::from(log));
    larp_loader::report_crashes();
    larp_loader::add_to_crash_reports(|say| {
        say(NOTED);
        // SAFETY: not sound at all, and meant so: a note that faults itself.
        unsafe { std::arch::asm!("mov rax, [rax]", in("rax") NOWHERE, options(noreturn)) };
    });
    larp_loader::note_title_output(&format!(r"saved to {HOME}\Saves"));
    let crashes = || {
        let object = [
            crash_on_purpose as fn() as usize as u64,
            0,
            u64::from_le_bytes(SECRET),
        ];
        // SAFETY: not sound at all, and meant so: reads `NOWHERE` with `object` in r14.
        unsafe {
            std::arch::asm!(
                "mov rax, [rax]",
                in("rax") NOWHERE,
                in("r14") object.as_ptr(),
                options(noreturn)
            );
        }
    };
    std::thread::Builder::new()
        .name(THREAD.to_owned())
        .spawn(crashes)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn a_real_crash_names_its_thread_and_its_object_and_nothing_private() {
    let log = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("crash-report-{}.log", std::process::id()));
    let _ = std::fs::remove_file(&log);
    let ended = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "crash_on_purpose", "--nocapture"])
        .env(LOG, &log)
        .env("USERPROFILE", HOME)
        .output()
        .unwrap();
    assert_eq!(ended.status.code(), Some(ACCESS_VIOLATION));
    let text = std::fs::read_to_string(&log).unwrap();
    let _ = std::fs::remove_file(&log);
    let line = |start: &str| {
        text.lines()
            .find(|line| line.trim_start().starts_with(start))
            .unwrap_or_else(|| panic!("no line {start:?} in:\n{text}"))
    };
    let this = std::env::current_exe().unwrap();
    let program = this.file_name().unwrap().to_string_lossy().into_owned();
    // The report as it always was, whole and once.
    assert_eq!(
        text.matches("unhandled exception 0xc0000005").count(),
        1,
        "{text}"
    );
    assert!(line("larp: unhandled exception").contains("(read 0x10: nothing mapped there)"));
    assert!(line("#0").contains(&program), "{text}");
    // Then its thread, and the object by its first word: a function of this program.
    assert!(
        line("crashed on thread").ends_with(&format!("({THREAD})")),
        "{text}"
    );
    let object = line("r14 ->");
    let words: Vec<&str> = object.split_whitespace().skip(2).collect();
    assert!(words[0].starts_with(&format!("{program}+0x")), "{object}");
    assert_eq!(words[1..3], ["0", "."], "{object}");
    assert!(text.find("#0") < text.find("crashed on thread"));
    // The code it stopped at, as the program holds it: `mov rax, [rax]`.
    assert!(
        line("code at the crash:")
            .trim_start()
            .starts_with(&format!("code at the crash: {MOV_RAX_FROM_RAX}")),
        "{text}"
    );
    assert_eq!(text.matches("code at the crash:").count(), 1, "{text}");
    // Last what was asked for, although asking for more faulted.
    assert!(text.find("r14 ->") < text.find(NOTED), "{text}");
    // Nothing of the player's, and not what the object holds.
    assert_eq!(
        line("title said:").trim(),
        r"title said: saved to %USERPROFILE%\Saves"
    );
    let number = format!("{:x}", u64::from_le_bytes(SECRET));
    for private in ["Jo Doe", "TICKET42", &number] {
        assert!(!text.contains(private), "{private} in:\n{text}");
    }
}
