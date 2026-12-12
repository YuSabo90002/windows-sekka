// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The IMM32 compatibility layer (CUAS): how to tell its contexts apart, and
//! how the real stage answers a key in them
//!
//! A legacy IMM32 application (for example the 32-bit Notepad++) reaches the
//! TIP through CUAS (`msctfime.ime`). There, a key the test stage takes
//! (`OnTestKeyDown` returns TRUE) has its `WM_KEYDOWN` rewritten to
//! `VK_PROCESSKEY` before the real stage runs, and answering FALSE in the real
//! stage does not give the original key back: a key libsekka commits and then
//! forwards (Enter after a staged candidate) would never reach the
//! application. Writing the commit earlier, in the test stage, does not help
//! either: CUAS delivers the commit's result messages after the key.
//!
//! So in a CUAS context only, a key-down the test stage took and the real
//! stage would let through after its commit (libsekka's commit-then-forward,
//! or the preedit committed as it is when the server cannot answer) is eaten
//! in the real stage, and the text service gives the original key back to the
//! application behind the commit ([`RealAnswer::EatAndReturn`], see
//! [`crate::replay`]). Every other key, every other context, and a key that
//! cannot be posted again keep the usual answers. Whether a key commits and
//! then forwards is still libsekka's verdict; nothing here decides about
//! conversion.
//!
//! The context is told apart as Mozc does (`tip_transitory_extension.cc`):
//! the context's static flags carry [`TF_SS_TRANSITORY`], and the document
//! manager's compartment [`GUID_COMPARTMENT_EMULATED_DOCUMENTMGR`]
//! (undocumented) holds a `VT_I4` with [`EMULATED_DOCUMENT_BIT`] set. The
//! transitory flag alone is not enough: TSF-aware controls that use the
//! transitory extension (EDIT, RichEdit) carry it too.

use crate::replay::is_returnable;
use sekka_protocol::KeyInput;

/// `TF_SS_TRANSITORY` (`TS_SS_TRANSITORY`): the context's document is a
/// short-lived one, as CUAS makes for an IMM32 application
pub const TF_SS_TRANSITORY: u32 = 0x4;

/// The compartment of a document manager that CUAS emulates
/// (`{A94C5FD2-C471-4031-9546-709C17300CB9}`, Mozc's
/// `kTsfEmulatedDocumentMgrGuid`; not documented by Microsoft)
pub const GUID_COMPARTMENT_EMULATED_DOCUMENTMGR: u128 = 0xa94c5fd2_c471_4031_9546_709c17300cb9;

/// The bit of [`GUID_COMPARTMENT_EMULATED_DOCUMENTMGR`]'s `VT_I4` value that
/// marks the document manager as CUAS's
pub const EMULATED_DOCUMENT_BIT: i32 = 0x01;

/// The value of the [`GUID_COMPARTMENT_EMULATED_DOCUMENTMGR`] compartment, as
/// the text service could read it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompartmentValue {
    /// No value (`VT_EMPTY`), or the compartment could not be read
    Missing,
    /// A `VT_I4`
    I4(i32),
    /// A value of another type
    Other,
}

/// Whether static flags read from the context (`ITfContext::GetStatus`) say
/// transitory; `None` when they could not be read
pub fn is_transitory(static_flags: Option<u32>) -> bool {
    static_flags.is_some_and(|flags| flags & TF_SS_TRANSITORY != 0)
}

/// Whether a context is one of CUAS's: transitory, and its document manager
/// marked as emulated
///
/// Anything that could not be read counts as "not CUAS", which keeps the
/// usual answers.
pub fn is_cuas(static_flags: Option<u32>, emulated: CompartmentValue) -> bool {
    is_transitory(static_flags)
        && matches!(emulated, CompartmentValue::I4(value) if value & EMULATED_DOCUMENT_BIT != 0)
}

/// How the real stage answers a key
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RealAnswer {
    /// FALSE: the key goes on to the application after the edit
    Pass,
    /// TRUE: the key is eaten
    Eat,
    /// TRUE, and the original key is given back to the application after the
    /// edit (a CUAS context)
    EatAndReturn,
}

/// The real stage's answer to a key
///
/// - `cuas`: the context is CUAS's ([`is_cuas`]) and there is a window of
///   this thread to give the key back to;
/// - `key`: the key, a key-down or a key-up;
/// - `test_took`: the test stage of this same key answered TRUE, so CUAS has
///   taken the key away from the application;
/// - `eaten`: whether the real stage eats the key otherwise (`false` for a
///   key whose commit is written and that then goes on).
///
/// Only a key-down in a CUAS context that the test stage took and that would
/// otherwise go on after its commit is eaten and given back; everything else
/// answers as `eaten` says.
pub fn real_answer(cuas: bool, key: &KeyInput, test_took: bool, eaten: bool) -> RealAnswer {
    if eaten {
        RealAnswer::Eat
    } else if cuas && test_took && !key.is_release && is_returnable(key) {
        RealAnswer::EatAndReturn
    } else {
        RealAnswer::Pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OTHER_FLAGS: u32 = 0x2;

    #[test]
    fn cuas_needs_both_the_transitory_flag_and_the_emulated_document() {
        let both = is_cuas(
            Some(TF_SS_TRANSITORY | OTHER_FLAGS),
            CompartmentValue::I4(0x01),
        );
        assert!(both);
        assert!(is_cuas(Some(TF_SS_TRANSITORY), CompartmentValue::I4(0x03)));

        // The transitory flag alone (EDIT, RichEdit with the transitory
        // extension) is not CUAS.
        for value in [
            CompartmentValue::Missing,
            CompartmentValue::Other,
            CompartmentValue::I4(0),
            CompartmentValue::I4(0x02),
        ] {
            assert!(!is_cuas(Some(TF_SS_TRANSITORY), value), "{value:?}");
        }
        // The emulated document alone is not either.
        assert!(!is_cuas(Some(OTHER_FLAGS), CompartmentValue::I4(0x01)));
        assert!(!is_cuas(Some(0), CompartmentValue::I4(0x01)));
    }

    #[test]
    fn cuas_is_false_when_the_flags_cannot_be_read() {
        assert!(!is_cuas(None, CompartmentValue::I4(0x01)));
        assert!(!is_cuas(None, CompartmentValue::Missing));
        assert!(!is_transitory(None));
        assert!(is_transitory(Some(TF_SS_TRANSITORY)));
    }

    fn key(vk: u32) -> KeyInput {
        KeyInput {
            vk,
            scan_code: 0x1C,
            extended: false,
            is_release: false,
            modifiers: 0,
            ch: 0,
            ch_plain: 0,
        }
    }

    fn up(key: KeyInput) -> KeyInput {
        KeyInput {
            is_release: true,
            ..key
        }
    }

    const ENTER: u32 = 0x0D;
    const TAB: u32 = 0x09;

    #[test]
    fn cuas_commit_then_forward_key_down_is_eaten_and_returned() {
        // libsekka's CommitThenForward: the test stage took the key, the real
        // stage writes the commit and would let the key go on.
        for vk in [ENTER, TAB] {
            assert_eq!(
                real_answer(true, &key(vk), true, false),
                RealAnswer::EatAndReturn,
                "{vk:#x}"
            );
        }
    }

    #[test]
    fn cuas_fall_back_commit_is_eaten_and_returned_too() {
        // Without the server the test stage takes any key while a preedit
        // shows, and the real stage commits it as it is and lets the key go
        // on: the same shape, so the key is given back as well.
        let a = KeyInput {
            ch: 'a' as u32,
            ch_plain: 'a' as u32,
            ..key(0x41)
        };
        assert_eq!(real_answer(true, &a, true, false), RealAnswer::EatAndReturn);
    }

    #[test]
    fn cuas_eat_pass_packets_and_key_ups_keep_their_answers() {
        // A key the server eats stays eaten, and nothing is given back.
        assert_eq!(real_answer(true, &key(0x4A), true, true), RealAnswer::Eat);
        // A key the test stage passed never reaches the real stage; should
        // it, it goes on as usual.
        assert_eq!(
            real_answer(true, &key(ENTER), false, false),
            RealAnswer::Pass
        );
        // An injected character and a modifier key alone cannot be posted
        // again: the usual answer.
        assert_eq!(
            real_answer(true, &key(crate::replay::VK_PACKET), true, false),
            RealAnswer::Pass
        );
        assert_eq!(real_answer(true, &key(0x10), true, false), RealAnswer::Pass);
        // A key-up keeps its answer (the key-up of a key given back is the
        // tracker's, see crate::replay).
        assert_eq!(
            real_answer(true, &up(key(ENTER)), true, false),
            RealAnswer::Pass
        );
        assert_eq!(
            real_answer(true, &up(key(ENTER)), true, true),
            RealAnswer::Eat
        );
    }

    #[test]
    fn cuas_other_contexts_keep_every_answer() {
        for k in [key(ENTER), up(key(ENTER)), key(TAB), key(0x41)] {
            for test_took in [false, true] {
                assert_eq!(real_answer(false, &k, test_took, false), RealAnswer::Pass);
                assert_eq!(real_answer(false, &k, test_took, true), RealAnswer::Eat);
            }
        }
    }

    #[test]
    fn cuas_compartment_guid_is_mozcs() {
        assert_eq!(
            format!("{GUID_COMPARTMENT_EMULATED_DOCUMENTMGR:032x}"),
            "a94c5fd2c47140319546709c17300cb9"
        );
    }
}
