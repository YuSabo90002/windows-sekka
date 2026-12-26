// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! # sekka-tip - the Sekka TSF text service for Windows
//!
//! `sekka_tip.dll` is an in-process COM server that every application loads
//! through TSF. It stays thin: it links no libsekka, makes no conversion
//! decision, and reads and writes no file and no registry value (except when
//! `regsvr32` registers or unregisters it). Every key goes to the per-user
//! dictionary server (`sekka-server.exe`) over a named pipe, and the TIP shows
//! what comes back.
//!
//! The crate has two layers:
//!
//! - the decisions, on any platform: [`client`] (what each key does, and what
//!   happens when the server is missing, slow or gone), [`candidate_layout`]
//!   (where each cell of the candidate window goes, vertical or horizontal,
//!   and which candidate a click hits), [`cursor`] (the
//!   preedit cursor in UTF-16), [`key_event`] (assembling one key event from
//!   the key sink's callback, a release carrying the characters of its
//!   press), [`modifiers`] (the modifier mask and the keyboard states of one
//!   key event), [`placement`] (where the candidate
//!   window goes), [`start_policy`] (which TIP may start the server),
//!   [`transitory`] (how to tell a context of the IMM32 compatibility layer,
//!   CUAS, apart, and how the real stage answers a key in one) and [`replay`]
//!   (the message that gives a key back to the application in a CUAS
//!   context, and telling such a key apart when it comes round again), and
//!   [`empty_text`] (an empty text whose pointer an application can read);
//! - on Windows, a thin COM and Win32 layer that receives TSF's callbacks and
//!   maps those decisions onto TSF: the text service, the key sink, the
//!   composition and its display attributes, the candidate window and the
//!   real-time guide with their UI elements, the notice popup, giving keys
//!   back through a message-only window, starting the server, and
//!   registration.
//!
//! While a word is being registered (Ctrl-R), the composition shows
//! libsekka's registration reading (the outermost step's), being typed, even
//! while the word is still empty; the popup near it shows libsekka's prompt,
//! the word being assembled with its cursor, and the innermost step's
//! candidate page when it has one, each as the server sent it. Enter replaces
//! the reading with the registered word, Esc and Ctrl-G go back to what was
//! shown before Ctrl-R. When the focus moves away during a registration, the
//! TIP takes the reading out of the composition it ends, and nothing is
//! registered or committed.
//!
//! In a CUAS context (a legacy IMM32 application), a key-down that libsekka
//! commits and then forwards (Enter or Tab after a staged candidate) is eaten
//! in the real stage after its commit is written, and the original key is
//! posted back to the focus window of the same thread, behind the commit's
//! result messages, because CUAS turns a key the test stage takes into
//! `VK_PROCESSKEY` and never gives it back. Its key-up follows the same way.
//! Everywhere else the real stage writes the commit and lets the key go on,
//! as before. The keys go back only as posted messages to a window of the
//! same thread; nothing is injected into the input stream.
//!
//! Nothing typed, previewed or committed goes anywhere but to the pipe and the
//! document.

pub mod candidate_layout;
pub mod client;
pub mod cursor;
pub mod empty_text;
pub mod key_event;
pub mod modifiers;
pub mod placement;
pub mod replay;
pub mod start_policy;
pub mod transitory;

#[cfg(windows)]
mod dll;
#[cfg(windows)]
pub mod launch;
#[cfg(windows)]
mod register;
#[cfg(windows)]
mod tsf;

/// The language of the text service's profile (Japanese)
pub const LANGID_JAPANESE: u16 = 0x0411;

/// The display name of the text service in the list of input methods
pub const DISPLAY_NAME: &str = "Sekka";

/// The CLSID of the text service's COM class
#[cfg(windows)]
pub const CLSID_TEXT_SERVICE: windows::core::GUID =
    windows::core::GUID::from_u128(0xe33736e7_1f00_45e5_a275_ba13bcdbd607);

/// The GUID of the text service's language profile (LANGID 0x0411)
#[cfg(windows)]
pub const GUID_PROFILE: windows::core::GUID =
    windows::core::GUID::from_u128(0xcef5a5cd_d367_46d4_b5dd_b2ecd7fd715f);

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn braced(guid: windows::core::GUID) -> String {
        format!("{{{guid:?}}}")
    }

    #[test]
    fn the_input_profile_names_this_text_service() {
        let built = format!(
            "{LANGID_JAPANESE:04X}:{}{}",
            braced(CLSID_TEXT_SERVICE),
            braced(GUID_PROFILE)
        );
        assert!(
            built.eq_ignore_ascii_case(sekka_protocol::INPUT_PROFILE),
            "{built} != {}",
            sekka_protocol::INPUT_PROFILE
        );
    }
}
