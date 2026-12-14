// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! # sekka-settings - the Sekka settings dialog for Windows
//!
//! `sekka-settings.exe` edits the eight settings of fcitx5-sekka in
//! `%APPDATA%\Sekka\config.json`, saves them with `sekka_config::save` and asks
//! the running dictionary server to read them again.
//!
//! The parts that do not need Windows live here and are tested on every
//! platform:
//!
//! - [`keyname`]: a key (keysym and modifiers) written the way fcitx5 writes
//!   it (`Control+o`, `semicolon`, `Shift+space`).
//! - [`capture`]: what one key pressed in "press a key" turns into, including
//!   the keys Windows takes first and that are refused.
//! - [`form`]: the values of the dialog, whether they may be saved, and the
//!   result line.
//! - [`reload`]: asking the server to read the settings again, and the line
//!   that tells the result.
//!
//! The dialog itself (`dialog`) is Windows only. Nothing here writes anywhere
//! but to the settings file (and the temporary file `sekka_config::save` uses).

pub mod capture;
#[cfg(windows)]
pub mod dialog;
pub mod form;
pub mod keyname;
pub mod reload;

/// The resource id of the settings dialog template in `settings.rc`
pub const IDD_SETTINGS: u16 = 100;

/// The resource id of the Sekka icon in `settings.rc`
pub const IDI_SEKKA: u16 = 1;
