// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reaching the server from a TIP on Windows: the pipe connector, starting
//! `sekka-server.exe`, and reading this process's integrity level

use crate::client::Connector;
use crate::dll::module_path;
use crate::start_policy::{may_start_server, server_exe_path};
use sekka_protocol::{current_user_sid, CallError, Endpoint, PipeClient, Transport};
use std::ffi::c_void;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{E_FAIL, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenIntegrityLevel,
    TokenIsAppContainer, TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
};
use windows::Win32::System::Threading::{
    CreateProcessW, GetCurrentProcess, GetExitCodeProcess, OpenProcessToken, TerminateProcess,
    WaitForSingleObject, CREATE_BREAKAWAY_FROM_JOB, CREATE_NO_WINDOW, PROCESS_INFORMATION,
    STARTUPINFOW,
};

pub use crate::start_policy::SERVER_EXE;

/// The server exe this TIP starts (see [`server_exe_path`]): the one next to
/// this DLL for the x64 TIP, and `%ProgramW6432%\Sekka\sekka-server.exe` for
/// the x86 TIP, whose DLL is in `Program Files (x86)` while the 64-bit server
/// is in `Program Files`; `None` when there is none to start
pub fn server_exe() -> Option<PathBuf> {
    let dll = module_path();
    server_exe_path(
        cfg!(target_pointer_width = "32"),
        std::env::var_os("ProgramW6432").as_deref(),
        dll.as_deref().and_then(Path::parent),
    )
}

/// Whether this process may start the server: not in an AppContainer and at
/// medium integrity or above (see [`may_start_server`]); `false` when the
/// token's integrity cannot be read
pub fn this_process_may_start_server() -> bool {
    match token_level() {
        Some((rid, is_app_container)) => may_start_server(rid, is_app_container),
        None => false,
    }
}

/// The integrity RID of this process's token and whether it is an AppContainer
fn token_level() -> Option<(u32, bool)> {
    let mut raw = HANDLE::default();
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing,
    // and `raw` is a valid place for the new token handle.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) }.ok()?;
    // SAFETY: OpenProcessToken succeeded, so `raw` is an open handle we own.
    let token = unsafe { OwnedHandle::from_raw_handle(raw.0) };
    let token = HANDLE(token.as_raw_handle());

    let mut is_app_container = 0u32;
    let mut length = 0u32;
    // SAFETY: the buffer is a u32, the size TokenIsAppContainer writes.
    unsafe {
        GetTokenInformation(
            token,
            TokenIsAppContainer,
            Some((&mut is_app_container as *mut u32).cast::<c_void>()),
            std::mem::size_of::<u32>() as u32,
            &mut length,
        )
    }
    .ok()?;

    let mut needed = 0u32;
    // SAFETY: a size query: no buffer is passed, only the length is written.
    let _ = unsafe { GetTokenInformation(token, TokenIntegrityLevel, None, 0, &mut needed) };
    // u64 elements keep the buffer aligned for the label and the SID after it.
    let mut buffer = vec![0u64; (needed as usize + 7) / 8];
    // SAFETY: `buffer` holds at least `needed` writable bytes.
    unsafe {
        GetTokenInformation(
            token,
            TokenIntegrityLevel,
            Some(buffer.as_mut_ptr().cast()),
            needed,
            &mut needed,
        )
    }
    .ok()?;
    // SAFETY: GetTokenInformation(TokenIntegrityLevel) filled the aligned
    // buffer with a TOKEN_MANDATORY_LABEL whose SID points into the buffer.
    let label = unsafe { &*(buffer.as_ptr() as *const TOKEN_MANDATORY_LABEL) };
    let sid = label.Label.Sid;
    // SAFETY: `sid` is a valid SID while `buffer` lives; an integrity SID has
    // one subauthority, the RID, which is the last one.
    let rid = unsafe {
        let count = *GetSidSubAuthorityCount(sid);
        if count == 0 {
            return None;
        }
        *GetSidSubAuthority(sid, u32::from(count) - 1)
    };
    Some((rid, is_app_container != 0))
}

/// A server process this TIP started
pub struct LaunchedServer {
    process: OwnedHandle,
}

impl LaunchedServer {
    /// The exit code once the process ends, waiting at most `timeout`; `None`
    /// while it still runs
    pub fn wait_exit(&self, timeout: Duration) -> Option<u32> {
        let ms = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: the process handle is open for the life of `self`.
        if unsafe { WaitForSingleObject(self.handle(), ms) } != WAIT_OBJECT_0 {
            return None;
        }
        let mut code = 0u32;
        // SAFETY: as above; `code` is a valid out pointer.
        unsafe { GetExitCodeProcess(self.handle(), &mut code) }.ok()?;
        Some(code)
    }

    /// Ends the process (tests clean up with it)
    pub fn terminate(&self) {
        // SAFETY: the process handle is open for the life of `self`.
        let _ = unsafe { TerminateProcess(self.handle(), 1) };
    }

    fn handle(&self) -> HANDLE {
        HANDLE(self.process.as_raw_handle())
    }
}

/// Starts `exe` with `args` in the background, in its own folder, without a
/// window and without inheriting any handle, and returns at once
///
/// The process breaks away from the application's job when the job allows it,
/// so closing the application does not end the server.
pub fn launch_server(exe: &Path, args: &[&str]) -> windows::core::Result<LaunchedServer> {
    let application = HSTRING::from(exe.as_os_str());
    let folder = exe.parent().map(|f| HSTRING::from(f.as_os_str()));
    let command_line = std::iter::once(quote(&exe.to_string_lossy()))
        .chain(args.iter().map(|a| quote(a)))
        .collect::<Vec<_>>()
        .join(" ");
    let mut first_error = None;
    for flags in [
        CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB,
        CREATE_NO_WINDOW,
    ] {
        // CreateProcessW may write to the command line, so each try gets a copy.
        let mut command: Vec<u16> = command_line
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let startup = STARTUPINFOW {
            cb: std::mem::size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut info = PROCESS_INFORMATION::default();
        let directory = folder
            .as_ref()
            .map_or(PCWSTR::null(), |f| PCWSTR(f.as_ptr()));
        // SAFETY: every string is NUL-terminated and outlives the call; the
        // command line buffer is writable; `startup` and `info` are valid.
        let started = unsafe {
            CreateProcessW(
                &application,
                Some(PWSTR(command.as_mut_ptr())),
                None,
                None,
                false,
                flags,
                None,
                directory,
                &startup,
                &mut info,
            )
        };
        match started {
            Ok(()) => {
                // SAFETY: CreateProcessW succeeded, so both handles are open
                // and ours; the thread handle is closed at once.
                let (process, _thread) = unsafe {
                    (
                        OwnedHandle::from_raw_handle(info.hProcess.0),
                        OwnedHandle::from_raw_handle(info.hThread.0),
                    )
                };
                return Ok(LaunchedServer { process });
            }
            Err(e) => {
                first_error.get_or_insert(e);
            }
        }
    }
    Err(first_error.unwrap_or_else(|| E_FAIL.into()))
}

/// One command-line argument quoted the way the C runtime splits it back
fn quote(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '"']) {
        return arg.to_string();
    }
    let mut quoted = String::from('"');
    let mut backslashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                quoted.push_str(&"\\".repeat(backslashes * 2 + 1));
                quoted.push('"');
                backslashes = 0;
            }
            _ => {
                quoted.push_str(&"\\".repeat(backslashes));
                quoted.push(c);
                backslashes = 0;
            }
        }
    }
    quoted.push_str(&"\\".repeat(backslashes * 2));
    quoted.push('"');
    quoted
}

/// Reaches the server over its named pipe and starts it when allowed
pub struct PipeConnector {
    endpoint: Option<Endpoint>,
    server_exe: Option<PathBuf>,
    server_args: Vec<String>,
}

impl PipeConnector {
    /// The production connector: this user's endpoint and the server from
    /// [`server_exe`], started with no arguments
    pub fn for_this_user() -> PipeConnector {
        let endpoint = current_user_sid()
            .ok()
            .map(|sid| Endpoint::for_user(&sid, None));
        PipeConnector::new(endpoint, server_exe(), Vec::new())
    }

    /// A connector to `endpoint` (`None`: never connects) that starts
    /// `server_exe` with `server_args`
    pub fn new(
        endpoint: Option<Endpoint>,
        server_exe: Option<PathBuf>,
        server_args: Vec<String>,
    ) -> PipeConnector {
        PipeConnector {
            endpoint,
            server_exe,
            server_args,
        }
    }
}

impl Connector for PipeConnector {
    fn connect(&mut self, timeout: Duration) -> Result<Box<dyn Transport>, CallError> {
        let endpoint = self.endpoint.as_ref().ok_or(CallError::Disconnected)?;
        let client = PipeClient::connect(endpoint, timeout)?;
        Ok(Box::new(client))
    }

    fn start_server(&mut self) {
        if let Some(exe) = &self.server_exe {
            let args: Vec<&str> = self.server_args.iter().map(String::as_str).collect();
            // The handle is closed at once: the server runs on its own. A
            // failure shows as the next keys not connecting.
            let _ = launch_server(exe, &args);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::quote;

    #[test]
    fn arguments_are_quoted_only_when_needed() {
        assert_eq!(quote("--endpoint-suffix"), "--endpoint-suffix");
        assert_eq!(
            quote(r"C:\Program Files\Sekka\x.db"),
            r#""C:\Program Files\Sekka\x.db""#
        );
        assert_eq!(quote(""), r#""""#);
        assert_eq!(quote(r#"a"b"#), r#""a\"b""#);
        assert_eq!(quote(r"C:\dir with space\"), r#""C:\dir with space\\""#);
    }
}
