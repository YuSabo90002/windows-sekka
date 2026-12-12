// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! `sekka-settings.exe`: the Sekka settings dialog
//!
//! The dialog is a template in `settings.rc` (id `IDD_SETTINGS`), embedded by
//! the build script and shown by `sekka_settings::dialog` with
//! `DialogBoxParamW`. It edits `%APPDATA%\Sekka\config.json`, the only file
//! this program writes.

// A GUI program: no console window opens when it is started by double-click.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

#[cfg(windows)]
fn main() -> ExitCode {
    sekka_settings::dialog::main()
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    eprintln!("sekka-settings runs on Windows only");
    ExitCode::FAILURE
}
