// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! A client inside an AppContainer reaches the server's pipe
//!
//! Starts a real `sekka-server.exe`, then runs `sekka-pipe-probe.exe` (crate
//! `sekka-testsupport`) inside an AppContainer made for this test. The probe
//! connects, says Hello and converts `Kanji` + Ctrl-J. It also reports the
//! token of a child it starts from inside the AppContainer, which is recorded
//! (printed) but not judged. Windows only; `cargo build --workspace` first.
//!
//! The sharing tests (E6) have the probe type keys inside the AppContainer
//! while a connection from outside it talks to the same server: a word
//! registered and a candidate learned on either side come out on the other.
//! The probe reports only pass or fail, never the text.

#![cfg(windows)]

mod common;

use common::{
    ctrl_j, ctrl_r, enter, hello, key, keys, letter, target_dir, typing, Fixture, RunningServer,
};
use sekka_protocol::KeyInput;
use std::ffi::c_void;
use std::fs::File;
use std::io::Read;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::process::Command;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    SetHandleInformation, ERROR_ALREADY_EXISTS, HANDLE, HANDLE_FLAGS, HANDLE_FLAG_INHERIT,
    WAIT_OBJECT_0,
};
use windows::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeleteAppContainerProfile, DeriveAppContainerSidFromAppContainerName,
};
use windows::Win32::Security::{FreeSid, PSID, SECURITY_ATTRIBUTES, SECURITY_CAPABILITIES};
use windows::Win32::System::Pipes::CreatePipe;
use windows::Win32::System::Threading::{
    CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess,
    InitializeProcThreadAttributeList, TerminateProcess, UpdateProcThreadAttribute,
    WaitForSingleObject, EXTENDED_STARTUPINFO_PRESENT, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROCESS_INFORMATION, PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, STARTF_USESTDHANDLES,
    STARTUPINFOEXW,
};

/// The well-known SID of ALL APPLICATION PACKAGES
const ALL_APPLICATION_PACKAGES: &str = "*S-1-15-2-1";

/// How long the probe may run
const PROBE_TIMEOUT_MS: u32 = 60_000;

#[test]
fn appcontainer_client_reaches_the_server() {
    let fixture = Fixture::new("appcontainer");
    let server = RunningServer::start(&fixture, "appcontainer");
    let (exit_code, stdout) = run_probe(&server, "reach", &[]);
    // The probe's report, [SPIKE] child-token line included, goes to the log.
    println!("{stdout}");
    assert!(stdout.contains("[PROBE] hello ok"), "{stdout}");
    assert!(stdout.contains("[PROBE] conversion ok"), "{stdout}");
    assert_eq!(exit_code, 0, "{stdout}");
}

/// E6, from outside in: a word registered (石火 for せっか) and a candidate
/// learned (席 for せき) on a connection outside the AppContainer are the first
/// candidates the probe inside it sees
#[test]
fn appcontainer_sees_what_outside_registered_and_learned() {
    let fixture = Fixture::new("appcontainer-share-in");
    let server = RunningServer::start(&fixture, "appcontainer-share-in");
    let mut outside = server.connect();
    hello(&mut outside);
    let registered = keys(
        &mut outside,
        &[
            converted("Sekka"),
            vec![ctrl_r()],
            converted("Seki"),
            converted("Ka"),
            vec![enter()],
        ]
        .concat(),
    );
    assert_eq!(registered.commit, "石火");
    keys(&mut outside, &[converted("Seki"), vec![ctrl_j()]].concat());
    assert_eq!(key(&mut outside, letter('s')).commit, "席");

    let (exit_code, stdout) = run_probe(
        &server,
        "share-in",
        &[
            ("--keys", "Sekka C-j"),
            ("--expect-preedit", "石火"),
            ("--keys", "Enter"),
            ("--keys", "Seki C-j"),
            ("--expect-preedit", "席"),
        ],
    );
    println!("{stdout}");
    assert!(stdout.contains("[PROBE] preedit 1 ok"), "{stdout}");
    assert!(stdout.contains("[PROBE] preedit 3 ok"), "{stdout}");
    assert!(stdout.contains("[PROBE] steps ok"), "{stdout}");
    assert_eq!(exit_code, 0, "{stdout}");
}

/// E6, from inside out: a word the probe registers (石火 for せっか) and a
/// candidate it learns (席 for せき) inside the AppContainer are the first
/// candidates a connection outside it sees
#[test]
fn appcontainer_registration_and_learning_reach_outside() {
    let fixture = Fixture::new("appcontainer-share-out");
    let server = RunningServer::start(&fixture, "appcontainer-share-out");
    let (exit_code, stdout) = run_probe(
        &server,
        "share-out",
        &[
            ("--keys", "Sekka C-j C-r Seki C-j Ka C-j Enter"),
            ("--expect-commit", "石火"),
            ("--keys", "Seki C-j C-j s"),
            ("--expect-commit", "席"),
        ],
    );
    println!("{stdout}");
    assert!(stdout.contains("[PROBE] commit 1 ok"), "{stdout}");
    assert!(stdout.contains("[PROBE] commit 2 ok"), "{stdout}");
    assert!(stdout.contains("[PROBE] steps ok"), "{stdout}");
    assert_eq!(exit_code, 0, "{stdout}");

    let mut outside = server.connect();
    hello(&mut outside);
    assert_eq!(keys(&mut outside, &converted("Sekka")).preedit, "石火");
    key(&mut outside, enter());
    assert_eq!(keys(&mut outside, &converted("Seki")).preedit, "席");
}

/// The keys that type `text` and then press Ctrl-J
fn converted(text: &str) -> Vec<KeyInput> {
    [typing(text), vec![ctrl_j()]].concat()
}

/// Runs the probe inside an AppContainer made for `name` against `server`,
/// with `steps` (flag and value pairs) after `--pipe <name>`, and returns its
/// exit code and what it wrote
fn run_probe(server: &RunningServer, name: &str, steps: &[(&str, &str)]) -> (u32, String) {
    // Wait until the server is listening before the probe tries.
    drop(server.connect());

    let probe = target_dir().join("sekka-pipe-probe.exe");
    assert!(
        probe.is_file(),
        "{} (cargo build --workspace first)",
        probe.display()
    );
    grant_app_packages(&target_dir(), &probe);

    let profile =
        AppContainerProfile::create(&format!("sekka-test-probe-{}-{name}", std::process::id()));
    let mut command_line = format!(
        "\"{}\" --pipe {}",
        probe.display(),
        server.endpoint.pipe_name
    );
    for (flag, value) in steps {
        command_line.push_str(&format!(" {flag} \"{value}\""));
    }
    run_in_app_container(&profile, &command_line)
}

/// Lets AppContainer processes read and run the probe in `dir`
fn grant_app_packages(dir: &Path, exe: &Path) {
    for path in [dir, exe] {
        let status = Command::new("icacls")
            .arg(path)
            .arg("/grant")
            .arg(format!("{ALL_APPLICATION_PACKAGES}:(RX)"))
            .status()
            .expect("run icacls");
        assert!(status.success(), "icacls {}", path.display());
    }
}

/// An AppContainer profile of this test, deleted on drop
struct AppContainerProfile {
    name: Vec<u16>,
    sid: PSID,
}

impl AppContainerProfile {
    fn create(name: &str) -> AppContainerProfile {
        let name = wide(name);
        let label = wide("Sekka test probe");
        // SAFETY: the strings are NUL-terminated and outlive the call; no
        // capabilities are given.
        let created = unsafe {
            CreateAppContainerProfile(
                PCWSTR(name.as_ptr()),
                PCWSTR(label.as_ptr()),
                PCWSTR(label.as_ptr()),
                None,
            )
        };
        let sid = match created {
            Ok(sid) => sid,
            Err(e) if e.code() == ERROR_ALREADY_EXISTS.to_hresult() => {
                // SAFETY: `name` is NUL-terminated and outlives the call.
                unsafe { DeriveAppContainerSidFromAppContainerName(PCWSTR(name.as_ptr())) }
                    .expect("derive the AppContainer SID")
            }
            Err(e) => panic!("CreateAppContainerProfile: {e}"),
        };
        AppContainerProfile { name, sid }
    }
}

impl Drop for AppContainerProfile {
    fn drop(&mut self) {
        // SAFETY: the SID came from CreateAppContainerProfile or
        // DeriveAppContainerSidFromAppContainerName and is freed once; `name`
        // is NUL-terminated.
        unsafe {
            FreeSid(self.sid);
            let _ = DeleteAppContainerProfile(PCWSTR(self.name.as_ptr()));
        }
    }
}

/// Runs `command_line` inside the AppContainer and returns its exit code and
/// what it wrote to stdout and stderr
fn run_in_app_container(profile: &AppContainerProfile, command_line: &str) -> (u32, String) {
    let (stdout_read, stdout_write) = inheritable_pipe();

    let mut capabilities = SECURITY_CAPABILITIES {
        AppContainerSid: profile.sid,
        ..Default::default()
    };
    let mut size = 0usize;
    // SAFETY: a size query; only `size` is written.
    let _ = unsafe { InitializeProcThreadAttributeList(None, 1, None, &mut size) };
    // u64 elements keep the attribute list aligned.
    let mut list_buffer = vec![0u64; size / 8 + 1];
    let list = LPPROC_THREAD_ATTRIBUTE_LIST(list_buffer.as_mut_ptr().cast());
    // SAFETY: `list_buffer` holds at least `size` bytes.
    unsafe { InitializeProcThreadAttributeList(Some(list), 1, None, &mut size) }
        .expect("InitializeProcThreadAttributeList");
    // SAFETY: `capabilities` outlives the attribute list's use in CreateProcessW.
    unsafe {
        UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
            Some(&mut capabilities as *mut SECURITY_CAPABILITIES as *const c_void),
            std::mem::size_of::<SECURITY_CAPABILITIES>(),
            None,
            None,
        )
    }
    .expect("UpdateProcThreadAttribute");

    let mut startup = STARTUPINFOEXW::default();
    startup.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
    startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    startup.StartupInfo.hStdOutput = HANDLE(stdout_write.as_raw_handle());
    startup.StartupInfo.hStdError = HANDLE(stdout_write.as_raw_handle());
    startup.lpAttributeList = list;
    let mut command_line = wide(command_line);
    let mut process = PROCESS_INFORMATION::default();
    // SAFETY: every pointer refers to a live local; the command line buffer is
    // writable as CreateProcessW requires; only the inheritable stdout pipe
    // end is inherited.
    let created = unsafe {
        CreateProcessW(
            PCWSTR::null(),
            Some(PWSTR(command_line.as_mut_ptr())),
            None,
            None,
            true,
            EXTENDED_STARTUPINFO_PRESENT,
            None,
            PCWSTR::null(),
            &startup.StartupInfo,
            &mut process,
        )
    };
    // SAFETY: the list was initialized above and is not used after this.
    unsafe { DeleteProcThreadAttributeList(list) };
    created.expect("start the probe in the AppContainer");
    // SAFETY: CreateProcessW succeeded, so both handles are open and ours.
    let (process_handle, _thread) = unsafe {
        (
            OwnedHandle::from_raw_handle(process.hProcess.0),
            OwnedHandle::from_raw_handle(process.hThread.0),
        )
    };
    // Only the child holds the write end now, so the read ends with it.
    drop(stdout_write);

    let mut stdout = String::new();
    let _ = File::from(stdout_read).read_to_string(&mut stdout);
    let process = HANDLE(process_handle.as_raw_handle());
    // SAFETY: `process` is an open process handle.
    if unsafe { WaitForSingleObject(process, PROBE_TIMEOUT_MS) } != WAIT_OBJECT_0 {
        // SAFETY: as above.
        let _ = unsafe { TerminateProcess(process, 1) };
        panic!("the probe did not finish: {stdout}");
    }
    let mut exit_code = 1u32;
    // SAFETY: `process` is an open process handle that has exited.
    unsafe { GetExitCodeProcess(process, &mut exit_code) }.expect("GetExitCodeProcess");
    (exit_code, stdout)
}

/// An anonymous pipe whose write end the child inherits
fn inheritable_pipe() -> (OwnedHandle, OwnedHandle) {
    let attributes = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: true.into(),
    };
    let mut read = HANDLE::default();
    let mut write = HANDLE::default();
    // SAFETY: `read`, `write` and `attributes` are live locals.
    unsafe { CreatePipe(&mut read, &mut write, Some(&attributes), 0) }.expect("CreatePipe");
    // SAFETY: CreatePipe succeeded, so both handles are open and ours.
    let (read, write) = unsafe {
        (
            OwnedHandle::from_raw_handle(read.0),
            OwnedHandle::from_raw_handle(write.0),
        )
    };
    // SAFETY: `read` is an open handle; it must not leak into the child.
    unsafe {
        SetHandleInformation(
            HANDLE(read.as_raw_handle()),
            HANDLE_FLAG_INHERIT.0,
            HANDLE_FLAGS(0),
        )
    }
    .expect("SetHandleInformation");
    (read, write)
}

/// A NUL-terminated UTF-16 copy of `text`
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
