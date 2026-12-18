// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! `sekka-tsf-testhost.exe`: drives the registered Sekka TIP through TSF
//!
//! `sekka-tsf-testhost.exe --perf --master-dict <PATH>` starts
//! `sekka-server.exe` (from its own folder) on this user's endpoint with the
//! given (full) dictionary. On a thread with its own TSF thread manager and
//! text store, it brings its window to the front, activates the Sekka
//! profile for this process and types real input (`SendInput` through its
//! message loop): 20 words converted with Ctrl-J and committed with Enter
//! [`perf::STEADY_ROUNDS`] times, the document checked after each. It then
//! prints the `[PERF]` record lines of [`perf`]: the raw `WorkingSetSize`
//! and `PrivateUsage` of the server and the host's own working set with and
//! without Sekka; the time from activating the profile to the first key in
//! the preedit; and the Ctrl-J latency.
//!
//! When a key does not reach the TIP, a conversion fails or something cannot
//! be measured, it prints `[PERF] fail <reason>` and exits with a failure, so
//! the CI job that runs it is a gate on the TIP converting through TSF. The
//! limits in the record lines never change the exit code.
//!
//! The TIP must be registered first (`regsvr32 sekka_tip.dll`), and no other
//! Sekka server may be running for this user: a second server on the same
//! endpoint exits at once and the TIP would talk to the first one.

// On other platforms only the unit tests use the script.
#[cfg_attr(not(windows), allow(dead_code))]
mod script;

// On other platforms only the unit tests use the record lines.
#[cfg_attr(not(windows), allow(dead_code))]
mod perf;

use std::process::ExitCode;

#[cfg(windows)]
mod host;

#[cfg(windows)]
fn main() -> ExitCode {
    match perf::parse_args(std::env::args().skip(1)) {
        Ok(master_dict) => host::perf_main(&master_dict),
        Err(e) => {
            eprintln!("sekka-tsf-testhost: {e}");
            eprintln!("usage: sekka-tsf-testhost --perf --master-dict <PATH>");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    eprintln!("sekka-tsf-testhost runs on Windows only");
    ExitCode::FAILURE
}
