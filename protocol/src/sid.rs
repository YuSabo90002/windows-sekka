// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The string SID of the user this process runs as

use crate::CallError;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows::core::PWSTR;
use windows::Win32::Foundation::{LocalFree, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// The string SID (`S-1-5-21-...`) of the user of this process's token
///
/// Inside an AppContainer this is still the user's SID, so a TIP in any
/// application finds the same [`crate::Endpoint`].
pub fn current_user_sid() -> Result<String, CallError> {
    let failed = |what: &str, e: windows::core::Error| CallError::Protocol(format!("{what}: {e}"));

    let mut raw = HANDLE::default();
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing,
    // and `raw` is a valid place for the new token handle.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) }
        .map_err(|e| failed("OpenProcessToken", e))?;
    // SAFETY: OpenProcessToken succeeded, so `raw` is an open handle we own.
    let token = unsafe { OwnedHandle::from_raw_handle(raw.0) };
    let token = HANDLE(token.as_raw_handle());

    let mut needed = 0u32;
    // SAFETY: a size query: no buffer is passed, only the length is written.
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut needed) };
    // u64 elements keep the buffer aligned for TOKEN_USER and the SID after it.
    let mut buffer = vec![0u64; (needed as usize + 7) / 8];
    // SAFETY: `buffer` holds at least `needed` writable bytes.
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            needed,
            &mut needed,
        )
    }
    .map_err(|e| failed("GetTokenInformation", e))?;
    // SAFETY: GetTokenInformation(TokenUser) filled the aligned buffer with a
    // TOKEN_USER, whose SID pointer points into the same buffer.
    let user = unsafe { &*(buffer.as_ptr() as *const TOKEN_USER) };

    let mut text = PWSTR::null();
    // SAFETY: the SID is valid while `buffer` lives; `text` receives a
    // LocalAlloc'ed string that is freed below.
    unsafe { ConvertSidToStringSidW(user.User.Sid, &mut text) }
        .map_err(|e| failed("ConvertSidToStringSidW", e))?;
    // SAFETY: ConvertSidToStringSidW returned a NUL-terminated wide string.
    let sid = unsafe { text.to_string() };
    // SAFETY: `text` was allocated by ConvertSidToStringSidW with LocalAlloc and
    // is not used after this.
    unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    sid.map_err(|e| CallError::Protocol(format!("SID is not UTF-16: {e}")))
}
