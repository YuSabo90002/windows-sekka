// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Adding the text service to the calling user's input methods and removing it
//!
//! `sekka-server.exe --add-profile` and `--remove-profile` call
//! `InstallLayoutOrTip` (input.dll) with [`sekka_protocol::INPUT_PROFILE`].
//! It changes the input methods of the user whose token runs the process, so
//! the installer starts them as the user who ran it, not as the administrator.
//! The TIP's COM class and language profile are registered by its
//! `DllRegisterServer`; this only adds the profile to the user's list.
//!
//! Nothing is printed or written to a file: a release build has no console.

use windows::core::{BOOL, PCWSTR};

// input.dll has no import library in the Windows SDK; link it by name.
windows::core::link!("input.dll" "system" fn InstallLayoutOrTip(psz: PCWSTR, dwflags: u32) -> BOOL);

/// `ILOT_UNINSTALL`: remove the profile instead of adding it
const ILOT_UNINSTALL: u32 = 0x0000_0001;

/// Adds [`sekka_protocol::INPUT_PROFILE`] to the calling user's input methods;
/// `true` when it succeeded
pub fn add() -> bool {
    install_layout_or_tip(0)
}

/// Removes [`sekka_protocol::INPUT_PROFILE`] from the calling user's input
/// methods; `true` when it succeeded
pub fn remove() -> bool {
    install_layout_or_tip(ILOT_UNINSTALL)
}

fn install_layout_or_tip(flags: u32) -> bool {
    let profile: Vec<u16> = sekka_protocol::INPUT_PROFILE
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `profile` is a NUL-terminated UTF-16 string that outlives the
    // call, and InstallLayoutOrTip only reads it; the flags are a plain value.
    let done = unsafe { InstallLayoutOrTip(PCWSTR(profile.as_ptr()), flags) };
    done.as_bool()
}
