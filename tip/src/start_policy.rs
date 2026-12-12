// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! When a TIP may start the dictionary server
//!
//! The server holds the user's dictionary, so it must be able to write it. A
//! TIP inside an AppContainer or at low integrity would start a server
//! confined like itself (its child inherits the container or the low
//! integrity) that cannot write the user dictionary, so such a TIP does not
//! start it and waits for another one to. A TIP at medium integrity or above
//! outside any AppContainer starts it. That includes high integrity: an
//! application run as administrator, or any application where UAC is turned
//! off. The server it starts runs elevated, but as the same user, so the user
//! dictionary is kept in the same place. Normally the server starts at logon;
//! a start from a TIP is the fallback when the server is not running.
//!
//! [`server_exe_path`] decides which exe a TIP starts. The x64 TIP starts the
//! server next to its own DLL. The x86 TIP lives in `Program Files (x86)`,
//! but the server is 64-bit only and lives in the 64-bit `Program Files`, so
//! the x86 TIP starts `%ProgramW6432%\Sekka\sekka-server.exe`: an absolute
//! path in a folder only administrators can write. It never uses
//! `%ProgramFiles%` (in a 32-bit process that is `Program Files (x86)`), the
//! working folder or a `PATH` search.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The file name of the server exe
pub const SERVER_EXE: &str = "sekka-server.exe";

/// The lowest integrity RID of the medium level (`SECURITY_MANDATORY_MEDIUM_RID`)
pub const MEDIUM_RID: u32 = 0x2000;

/// The lowest integrity RID of the high level (`SECURITY_MANDATORY_HIGH_RID`)
pub const HIGH_RID: u32 = 0x3000;

/// How often one TIP may start the server at most
pub const START_INTERVAL: Duration = Duration::from_secs(5);

/// Whether a TIP whose token has the integrity RID `integrity_rid` and is (or
/// is not) inside an AppContainer may start the server: outside any
/// AppContainer and at medium integrity or above (high and system included)
pub fn may_start_server(integrity_rid: u32, is_app_container: bool) -> bool {
    !is_app_container && integrity_rid >= MEDIUM_RID
}

/// The server exe a TIP starts, or `None` when it starts none
///
/// A 64-bit TIP (`is_32_bit` false) starts [`SERVER_EXE`] in `dll_folder`,
/// the folder of its own DLL. A 32-bit TIP starts
/// `<program_w6432>\Sekka\sekka-server.exe`, where `program_w6432` is the
/// value of the `ProgramW6432` environment variable, and only when that value
/// is an absolute path with a drive letter (`X:\...`); a missing, empty,
/// relative or UNC value starts nothing.
pub fn server_exe_path(
    is_32_bit: bool,
    program_w6432: Option<&OsStr>,
    dll_folder: Option<&Path>,
) -> Option<PathBuf> {
    if !is_32_bit {
        return Some(dll_folder?.join(SERVER_EXE));
    }
    let root = program_w6432?.to_str()?;
    if !is_drive_absolute(root) {
        return None;
    }
    // Drop trailing backslashes (`C:\` becomes `C:`); one is put back below.
    let root = root.trim_end_matches('\\');
    Some(PathBuf::from(format!("{root}\\Sekka\\{SERVER_EXE}")))
}

/// Whether `path` starts with a drive letter, a colon and a backslash
fn is_drive_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\'
}

/// Keeps one TIP from starting the server more often than once per interval
#[derive(Debug, Clone)]
pub struct StartThrottle {
    interval: Duration,
    last: Option<Instant>,
}

impl StartThrottle {
    /// A throttle that allows one start per `interval`
    pub fn new(interval: Duration) -> StartThrottle {
        StartThrottle {
            interval,
            last: None,
        }
    }

    /// Whether a start is allowed at `now`; when it is, `now` counts as the
    /// last start
    pub fn try_start(&mut self, now: Instant) -> bool {
        let allowed = match self.last {
            Some(last) => now.saturating_duration_since(last) >= self.interval,
            None => true,
        };
        if allowed {
            self.last = Some(now);
        }
        allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNTRUSTED: u32 = 0x0000;
    const LOW: u32 = 0x1000;
    const MEDIUM_PLUS: u32 = 0x2100;
    const SYSTEM: u32 = 0x4000;
    const PROTECTED: u32 = 0x5000;

    #[test]
    fn e11_a_medium_tip_starts_the_server() {
        assert!(may_start_server(MEDIUM_RID, false));
        assert!(may_start_server(MEDIUM_PLUS, false));
        assert!(may_start_server(HIGH_RID - 1, false));
    }

    #[test]
    fn e11_a_high_tip_starts_the_server() {
        // An application run as administrator, or any application where UAC
        // is turned off, runs at this level.
        assert!(may_start_server(HIGH_RID, false));
        assert!(may_start_server(HIGH_RID + 0x100, false));
    }

    #[test]
    fn e11_system_and_above_tips_start_the_server() {
        assert!(may_start_server(SYSTEM, false));
        assert!(may_start_server(PROTECTED, false));
    }

    #[test]
    fn e11_low_and_untrusted_tips_do_not() {
        for rid in [UNTRUSTED, LOW, MEDIUM_RID - 1] {
            assert!(!may_start_server(rid, false), "{rid:#x}");
        }
    }

    #[test]
    fn e11_an_app_container_tip_does_not_at_any_level() {
        for rid in [LOW, MEDIUM_RID, MEDIUM_PLUS, HIGH_RID, SYSTEM] {
            assert!(!may_start_server(rid, true), "{rid:#x}");
        }
    }

    fn x86(program_w6432: Option<&str>) -> Option<PathBuf> {
        server_exe_path(
            true,
            program_w6432.map(OsStr::new),
            Some(Path::new(r"C:\Program Files (x86)\Sekka")),
        )
    }

    #[test]
    fn e9_a_64_bit_tip_starts_the_server_next_to_its_dll() {
        let folder = Path::new(r"C:\Program Files\Sekka");
        assert_eq!(
            server_exe_path(false, Some(OsStr::new(r"D:\Elsewhere")), Some(folder)),
            Some(folder.join(SERVER_EXE))
        );
        assert_eq!(
            server_exe_path(false, None, Some(folder)),
            Some(folder.join(SERVER_EXE))
        );
        assert_eq!(server_exe_path(false, None, None), None);
    }

    #[test]
    fn e9_a_32_bit_tip_starts_the_server_in_program_w6432() {
        let expected = Some(PathBuf::from(r"C:\Program Files\Sekka\sekka-server.exe"));
        assert_eq!(x86(Some(r"C:\Program Files")), expected);
        assert_eq!(x86(Some(r"C:\Program Files\")), expected);
        assert_eq!(
            x86(Some(r"D:\")),
            Some(PathBuf::from(r"D:\Sekka\sekka-server.exe"))
        );
        // Not the DLL's own folder, even when the variable is missing.
        assert_eq!(
            server_exe_path(true, Some(OsStr::new(r"C:\Program Files")), None),
            expected
        );
    }

    #[test]
    fn e9_a_32_bit_tip_without_program_w6432_starts_nothing() {
        assert_eq!(x86(None), None);
        assert_eq!(x86(Some("")), None);
    }

    #[test]
    fn e9_a_32_bit_tip_with_a_relative_or_unc_value_starts_nothing() {
        for value in [
            "Program Files",
            r"Program Files\Sekka",
            r".\Program Files",
            r"\Program Files",
            r"\\server\share",
            r"\\?\C:\Program Files",
            "C:",
            r"C:Program Files",
            "C:/Program Files",
            r"1:\Program Files",
        ] {
            assert_eq!(x86(Some(value)), None, "{value}");
        }
    }

    #[test]
    fn e11_one_start_per_interval() {
        let mut throttle = StartThrottle::new(START_INTERVAL);
        let t0 = Instant::now();
        assert!(throttle.try_start(t0));
        assert!(!throttle.try_start(t0));
        assert!(!throttle.try_start(t0 + Duration::from_millis(4_999)));
        assert!(throttle.try_start(t0 + START_INTERVAL));
        assert!(!throttle.try_start(t0 + START_INTERVAL + Duration::from_secs(1)));
    }
}
