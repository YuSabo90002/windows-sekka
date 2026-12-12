// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The modifier mask and the keyboard states for `ToUnicodeEx`, on any
//! platform
//!
//! Inside a TSF key sink the array `GetKeyboardState` gives may not yet know
//! that Ctrl (or another modifier) is held: in Notepad, Ctrl-J came through as
//! a plain `j`. So the modifiers are read one by one with a function the
//! caller supplies (`GetKeyState` on Windows), and that reading overrides the
//! modifier bytes of the array. The array stays the base for everything else
//! (CapsLock and the other toggles, the other keys).

/// Shift is held
pub const SHIFT: u32 = 0x1;
/// Ctrl is held
pub const CTRL: u32 = 0x4;
/// Alt is held
pub const ALT: u32 = 0x8;
/// A Windows key is held
pub const SUPER: u32 = 0x40;

const VK_SHIFT: u16 = 0x10;
const VK_CONTROL: u16 = 0x11;
const VK_MENU: u16 = 0x12;
const VK_LWIN: u16 = 0x5B;
const VK_RWIN: u16 = 0x5C;
const VK_LSHIFT: u16 = 0xA0;
const VK_RSHIFT: u16 = 0xA1;
const VK_LCONTROL: u16 = 0xA2;
const VK_RCONTROL: u16 = 0xA3;
const VK_LMENU: u16 = 0xA4;
const VK_RMENU: u16 = 0xA5;

/// The virtual keys whose state is read with the caller's function
pub const MODIFIER_KEYS: [u16; 11] = [
    VK_SHIFT,
    VK_LSHIFT,
    VK_RSHIFT,
    VK_CONTROL,
    VK_LCONTROL,
    VK_RCONTROL,
    VK_MENU,
    VK_LMENU,
    VK_RMENU,
    VK_LWIN,
    VK_RWIN,
];

/// The keys cleared in the state without Ctrl and Alt
const CTRL_ALT_KEYS: [u16; 6] = [
    VK_CONTROL,
    VK_LCONTROL,
    VK_RCONTROL,
    VK_MENU,
    VK_LMENU,
    VK_RMENU,
];

/// The "key is down" bit of a keyboard state byte
const DOWN: u8 = 0x80;

/// The modifier mask and the two ToUnicodeEx states (with modifiers, and with Ctrl and Alt cleared)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyStates {
    /// [`SHIFT`], [`CTRL`], [`ALT`] and [`SUPER`] as held
    pub modifiers: u32,
    /// `base` with the modifier bytes as `is_down` read them
    pub state: [u8; 256],
    /// `state` with the Ctrl and Alt bytes cleared
    pub plain: [u8; 256],
}

/// The modifiers and the `ToUnicodeEx` states of one key event: `base` is
/// the thread's keyboard state, and `is_down` tells whether a modifier key
/// (one of [`MODIFIER_KEYS`]) is held. `is_down` wins over `base` for the
/// modifier keys; their toggle bits are kept.
pub fn key_states(base: &[u8; 256], is_down: impl Fn(u16) -> bool) -> KeyStates {
    let mut state = *base;
    for key in MODIFIER_KEYS {
        let byte = &mut state[usize::from(key)];
        *byte = if is_down(key) {
            *byte | DOWN
        } else {
            *byte & !DOWN
        };
    }
    let down = |key: u16| state[usize::from(key)] & DOWN != 0;
    let mut modifiers = 0;
    if down(VK_SHIFT) {
        modifiers |= SHIFT;
    }
    if down(VK_CONTROL) {
        modifiers |= CTRL;
    }
    if down(VK_MENU) {
        modifiers |= ALT;
    }
    if down(VK_LWIN) || down(VK_RWIN) {
        modifiers |= SUPER;
    }
    let mut plain = state;
    for key in CTRL_ALT_KEYS {
        plain[usize::from(key)] = 0;
    }
    KeyStates {
        modifiers,
        state,
        plain,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The state Notepad's key sink saw: the array knows no modifier
    const EMPTY: [u8; 256] = [0; 256];

    fn only(keys: &'static [u16]) -> impl Fn(u16) -> bool {
        move |key| keys.contains(&key)
    }

    #[test]
    fn ctrl_from_key_state_when_the_array_does_not_know_it() {
        let s = key_states(&EMPTY, only(&[VK_CONTROL, VK_LCONTROL]));
        assert_eq!(s.modifiers, CTRL);
        assert_eq!(s.state[usize::from(VK_CONTROL)], 0x80);
        assert_eq!(s.state[usize::from(VK_LCONTROL)], 0x80);
        for key in [VK_CONTROL, VK_LCONTROL, VK_RCONTROL] {
            assert_eq!(s.plain[usize::from(key)], 0);
        }
    }

    #[test]
    fn ctrl_from_key_state_shift_alt_and_win() {
        let s = key_states(&EMPTY, only(&[VK_SHIFT, VK_LSHIFT]));
        assert_eq!(s.modifiers, SHIFT);
        assert_eq!(s.state[usize::from(VK_SHIFT)], 0x80);
        // Shift stays in the state without Ctrl and Alt.
        assert_eq!(s.plain[usize::from(VK_SHIFT)], 0x80);

        let s = key_states(&EMPTY, only(&[VK_MENU, VK_RMENU]));
        assert_eq!(s.modifiers, ALT);
        assert_eq!(s.state[usize::from(VK_MENU)], 0x80);
        for key in [VK_MENU, VK_LMENU, VK_RMENU] {
            assert_eq!(s.plain[usize::from(key)], 0);
        }

        assert_eq!(key_states(&EMPTY, only(&[VK_LWIN])).modifiers, SUPER);
        assert_eq!(key_states(&EMPTY, only(&[VK_RWIN])).modifiers, SUPER);
    }

    #[test]
    fn ctrl_from_key_state_overrides_a_stale_array() {
        // The array says Ctrl is down, the key state says it is up.
        let mut base = EMPTY;
        base[usize::from(VK_CONTROL)] = 0x80;
        base[usize::from(VK_LCONTROL)] = 0x81;
        let s = key_states(&base, |_| false);
        assert_eq!(s.modifiers, 0);
        assert_eq!(s.state[usize::from(VK_CONTROL)], 0);
        // The toggle bit is kept.
        assert_eq!(s.state[usize::from(VK_LCONTROL)], 0x01);
    }

    #[test]
    fn ctrl_from_key_state_keeps_the_other_keys_of_the_array() {
        let mut base = EMPTY;
        base[0x14] = 0x01; // CapsLock on
        base[usize::from(b'J')] = 0x80;
        let s = key_states(&base, only(&[VK_CONTROL]));
        assert_eq!(s.state[0x14], 0x01);
        assert_eq!(s.state[usize::from(b'J')], 0x80);
        assert_eq!(s.plain[0x14], 0x01);
        assert_eq!(s.plain[usize::from(b'J')], 0x80);
        assert_eq!(s.modifiers, CTRL);
    }
}
