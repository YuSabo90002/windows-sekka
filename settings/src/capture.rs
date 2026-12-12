// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! What one key pressed in "press a key" turns into
//!
//! The dialog collects the key as the TIP does (virtual key, scan code,
//! extended flag, the characters `ToUnicodeEx` gives and the modifiers) and
//! [`judge`] decides: a lone modifier key keeps the capture waiting, a key
//! Windows takes before any application (a Windows key combination, Alt+Tab,
//! Ctrl+Esc, Ctrl+Alt+Delete, ...) is refused, and any other key is read with
//! libsekka's `sekka_keysym_from_windows_key` (the same reading the server
//! gives the TIP's keys) and written with [`crate::keyname`].

use crate::keyname::{self, ALT, CTRL, SHIFT, SUPER};
use sekka::capi;

const VK_TAB: u32 = 0x09;
const VK_ESCAPE: u32 = 0x1B;
const VK_DELETE: u32 = 0x2E;
const VK_LWIN: u32 = 0x5B;
const VK_RWIN: u32 = 0x5C;

/// The virtual keys of the modifier keys (Shift, Ctrl, Alt and the Windows
/// keys, generic, left and right) and of the lock keys, which never make a key
/// on their own
const MODIFIER_VKS: [u32; 14] = [
    0x10, // VK_SHIFT
    0x11, // VK_CONTROL
    0x12, // VK_MENU
    0x14, // VK_CAPITAL
    0x90, // VK_NUMLOCK
    0x91, // VK_SCROLL
    VK_LWIN, VK_RWIN, 0xA0, // VK_LSHIFT
    0xA1, // VK_RSHIFT
    0xA2, // VK_LCONTROL
    0xA3, // VK_RCONTROL
    0xA4, // VK_LMENU
    0xA5, // VK_RMENU
];

/// One key press, as the dialog collects it
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RawKey {
    /// The virtual key (the `wParam` of `WM_KEYDOWN` / `WM_SYSKEYDOWN`)
    pub vk: u32,
    /// Bits 16-23 of the `lParam`
    pub scan_code: u32,
    /// Bit 24 of the `lParam`
    pub extended: bool,
    /// The character `ToUnicodeEx` gives with the modifiers as they are, 0
    /// when none
    pub ch: u32,
    /// The character `ToUnicodeEx` gives with Ctrl and Alt released, 0 when
    /// none
    pub ch_plain: u32,
    /// Shift `0x1`, Ctrl `0x4`, Alt `0x8`, Super `0x40`
    pub modifiers: u32,
}

/// What a captured key press turns into
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The key, written the way fcitx5 writes it
    Accepted(String),
    /// A modifier or lock key on its own: the capture waits for the next key
    KeepWaiting,
    /// Windows takes the key before any application, so it can not work as a
    /// Sekka key
    Reserved,
    /// libsekka has no keysym for the key
    Unreadable,
}

impl Outcome {
    /// The result line for a key that is not taken; `None` for
    /// [`Outcome::Accepted`] and [`Outcome::KeepWaiting`]
    pub fn refusal_line(&self) -> Option<&'static str> {
        match self {
            Outcome::Reserved => {
                Some("このキーは Windows が先に使うので設定できません。別のキーを押してください。")
            }
            Outcome::Unreadable => {
                Some("このキーは Sekka で読めないので設定できません。別のキーを押してください。")
            }
            Outcome::Accepted(_) | Outcome::KeepWaiting => None,
        }
    }
}

/// Whether the virtual key is a modifier or lock key, which is not a key on
/// its own
pub fn is_modifier_only(vk: u32) -> bool {
    MODIFIER_VKS.contains(&vk)
}

/// Whether Windows takes the key before any application can see it, so a
/// Sekka key set to it would never work
///
/// Every combination with a Windows key (Super), Alt+Tab and Alt+Shift+Tab
/// (and Ctrl+Alt+Tab), Alt+Esc, Ctrl+Esc, Ctrl+Shift+Esc, Ctrl+Alt+Delete, and
/// a Windows key on its own.
pub fn is_reserved(vk: u32, modifiers: u32) -> bool {
    if modifiers & SUPER != 0 || vk == VK_LWIN || vk == VK_RWIN {
        return true;
    }
    match vk {
        VK_TAB => modifiers & ALT != 0,
        VK_ESCAPE => modifiers & (CTRL | ALT) != 0,
        VK_DELETE => modifiers & (CTRL | ALT) == CTRL | ALT,
        _ => false,
    }
}

/// The keysym and modifiers libsekka reads the key press as
/// (`sekka_keysym_from_windows_key`), `None` when it has none
pub fn keysym_of(key: &RawKey) -> Option<(u32, u32)> {
    let mut keysym = 0u32;
    let mut modifiers = 0u32;
    // SAFETY: plain values in, and both outputs point to live locals that
    // outlive the call; the function writes nothing else.
    let read = unsafe {
        capi::sekka_keysym_from_windows_key(
            key.vk,
            key.scan_code,
            i32::from(key.extended),
            key.ch,
            key.ch_plain,
            key.modifiers,
            &mut keysym,
            &mut modifiers,
        )
    };
    (read == 1).then_some((keysym, modifiers))
}

/// What the key press turns into
pub fn judge(key: &RawKey) -> Outcome {
    if is_reserved(key.vk, key.modifiers) {
        return Outcome::Reserved;
    }
    if is_modifier_only(key.vk) {
        return Outcome::KeepWaiting;
    }
    match keysym_of(key).and_then(|(keysym, modifiers)| keyname::key_string(keysym, modifiers)) {
        Some(text) => Outcome::Accepted(text),
        None => Outcome::Unreadable,
    }
}

/// The modifiers held in a keyboard state (`GetKeyboardState`)
pub fn modifiers_of(state: &[u8; 256]) -> u32 {
    let down = |vk: usize| state[vk] & 0x80 != 0;
    let mut modifiers = 0;
    if down(0x10) {
        modifiers |= SHIFT;
    }
    if down(0x11) {
        modifiers |= CTRL;
    }
    if down(0x12) {
        modifiers |= ALT;
    }
    if down(VK_LWIN as usize) || down(VK_RWIN as usize) {
        modifiers |= SUPER;
    }
    modifiers
}

/// The keyboard state with Ctrl and Alt released, for the character the key
/// gives without them
pub fn without_ctrl_alt(state: &[u8; 256]) -> [u8; 256] {
    let mut plain = *state;
    for vk in [0x11, 0x12, 0xA2, 0xA3, 0xA4, 0xA5] {
        plain[vk] = 0;
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key press with characters `ch` and `ch_plain`
    fn key(vk: u32, ch: char, ch_plain: char, modifiers: u32) -> RawKey {
        RawKey {
            vk,
            scan_code: 0x20,
            extended: false,
            ch: ch as u32,
            ch_plain: ch_plain as u32,
            modifiers,
        }
    }

    /// A key press with no character
    fn bare(vk: u32, modifiers: u32) -> RawKey {
        RawKey {
            vk,
            scan_code: 0x01,
            extended: false,
            ch: 0,
            ch_plain: 0,
            modifiers,
        }
    }

    #[test]
    fn n7_refuses_the_keys_windows_takes_first() {
        // Win+J
        assert_eq!(judge(&key(0x4A, 'j', 'j', SUPER)), Outcome::Reserved);
        // Alt+Tab and Alt+Shift+Tab
        assert_eq!(judge(&bare(VK_TAB, ALT)), Outcome::Reserved);
        assert_eq!(judge(&bare(VK_TAB, ALT | SHIFT)), Outcome::Reserved);
        // Ctrl+Esc, Ctrl+Shift+Esc and Alt+Esc
        assert_eq!(judge(&bare(VK_ESCAPE, CTRL)), Outcome::Reserved);
        assert_eq!(judge(&bare(VK_ESCAPE, CTRL | SHIFT)), Outcome::Reserved);
        assert_eq!(judge(&bare(VK_ESCAPE, ALT)), Outcome::Reserved);
        // Ctrl+Alt+Delete
        assert_eq!(judge(&bare(VK_DELETE, CTRL | ALT)), Outcome::Reserved);
        assert!(Outcome::Reserved.refusal_line().is_some());
    }

    #[test]
    fn n7_does_not_take_a_lone_windows_or_modifier_key() {
        for vk in [VK_LWIN, VK_RWIN] {
            assert_ne!(
                std::mem::discriminant(&judge(&bare(vk, SUPER))),
                std::mem::discriminant(&Outcome::Accepted(String::new())),
            );
            assert_ne!(
                std::mem::discriminant(&judge(&bare(vk, 0))),
                std::mem::discriminant(&Outcome::Accepted(String::new())),
            );
        }
        for (vk, modifiers) in [
            (0x10, SHIFT),
            (0xA0, SHIFT),
            (0xA1, SHIFT),
            (0x11, CTRL),
            (0xA2, CTRL),
            (0xA3, CTRL),
            (0x12, ALT),
            (0xA4, ALT),
            (0xA5, ALT),
            (0x14, 0),
        ] {
            assert_eq!(judge(&bare(vk, modifiers)), Outcome::KeepWaiting, "{vk:#x}");
        }
    }

    #[test]
    fn n7_takes_ordinary_keys() {
        // Ctrl+O: ToUnicodeEx gives a control character with Ctrl held
        assert_eq!(
            judge(&key(0x4F, '\u{0F}', 'o', CTRL)),
            Outcome::Accepted("Control+o".to_string())
        );
        // `;` on a US layout
        assert_eq!(
            judge(&key(0xBA, ';', ';', 0)),
            Outcome::Accepted("semicolon".to_string())
        );
        assert_eq!(judge(&bare(0x70, 0)), Outcome::Accepted("F1".to_string()));
        // Shift+Space, Ctrl+Tab, Esc and Delete alone stay with the application
        assert_eq!(
            judge(&key(0x20, ' ', ' ', SHIFT)),
            Outcome::Accepted("Shift+space".to_string())
        );
        assert_eq!(
            judge(&bare(VK_TAB, CTRL)),
            Outcome::Accepted("Control+Tab".to_string())
        );
        assert_eq!(
            judge(&bare(VK_ESCAPE, 0)),
            Outcome::Accepted("Escape".to_string())
        );
        assert_eq!(
            judge(&bare(VK_DELETE, CTRL)),
            Outcome::Accepted("Control+Delete".to_string())
        );
    }

    #[test]
    fn n7_refuses_a_key_with_no_keysym() {
        // VK_APPS with no character has no keysym in libsekka's table
        let outcome = judge(&bare(0x5D, 0));
        assert_eq!(outcome, Outcome::Unreadable);
        assert!(outcome.refusal_line().is_some());
    }

    #[test]
    fn modifiers_and_plain_state() {
        let mut state = [0u8; 256];
        state[0x11] = 0x80;
        state[0xA2] = 0x80;
        state[0x10] = 0x80;
        state[0x14] = 0x01;
        assert_eq!(modifiers_of(&state), CTRL | SHIFT);
        let plain = without_ctrl_alt(&state);
        assert_eq!(modifiers_of(&plain), SHIFT);
        assert_eq!(plain[0x14], 0x01);
        state[0x5C] = 0x80;
        assert_eq!(modifiers_of(&state), CTRL | SHIFT | SUPER);
    }
}
