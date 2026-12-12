// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks that the build embedded the settings dialog into
//! `sekka-settings.exe`, so an executable without its dialog fails the build.

#![cfg(windows)]

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::FreeLibrary;
use windows::Win32::System::LibraryLoader::{
    FindResourceW, LoadLibraryExW, LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE,
};
use windows::Win32::UI::WindowsAndMessaging::RT_DIALOG;

/// The dialog template id; `IDD_SETTINGS` in `src/lib.rs` and `settings.rc`.
const IDD_SETTINGS: u16 = 100;

#[test]
fn the_executable_holds_the_settings_dialog() {
    let exe = HSTRING::from(env!("CARGO_BIN_EXE_sekka-settings"));
    // SAFETY: `exe` is a NUL-terminated path that outlives the call; the
    // file is mapped as resource data only, so none of its code runs.
    let module = unsafe {
        LoadLibraryExW(
            &exe,
            None,
            LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE,
        )
    }
    .expect("sekka-settings.exe could not be opened as resource data");
    // MAKEINTRESOURCEW: an integer id in the low word of the pointer.
    let name = PCWSTR(usize::from(IDD_SETTINGS) as *const u16);
    // SAFETY: `module` was loaded above; the name is an integer resource id
    // and RT_DIALOG a predefined resource type.
    let found = unsafe { FindResourceW(Some(module), name, RT_DIALOG) };
    // SAFETY: `module` was loaded above and is not used after this.
    unsafe {
        let _ = FreeLibrary(module);
    }
    assert!(
        !found.0.is_null(),
        "sekka-settings.exe has no RT_DIALOG resource {IDD_SETTINGS}"
    );
}
