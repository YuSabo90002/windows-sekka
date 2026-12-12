// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Giving a key back to the application in a CUAS context: the message that
//! carries it, and telling a key given back apart when it comes round again
//!
//! In a context of the IMM32 compatibility layer (CUAS, see
//! [`crate::transitory`]), a key-down that libsekka commits and then forwards
//! is eaten in the real stage, and the text service posts the original key
//! back to the focus window of its own thread after the commit (see
//! [`crate::transitory::real_answer`]). The key-up of that key is eaten and
//! posted back the same way, behind the key-down, so the application sees
//! exactly one key-down and one key-up, in that order.
//!
//! [`key_message`] builds the message (`WM_KEYDOWN`, `WM_KEYUP`, or their
//! `WM_SYS…` forms when Alt is held) as Windows would have delivered it.
//! [`ReplayTracker`] remembers the keys being given back, so that a key the
//! text service posted is not converted again when TSF hands it to the key
//! sink once more: it goes to the application without reaching the server.
//! Once the posted key has been delivered, it is forgotten, and the same key
//! typed later is processed as usual.
//!
//! Nothing here decides about conversion: whether a key commits and then
//! forwards is libsekka's verdict.

use crate::modifiers::{ALT, CTRL, MODIFIER_KEYS};
use sekka_protocol::KeyInput;

/// `WM_KEYDOWN`
pub const WM_KEYDOWN: u32 = 0x0100;
/// `WM_KEYUP`
pub const WM_KEYUP: u32 = 0x0101;
/// `WM_SYSKEYDOWN`
pub const WM_SYSKEYDOWN: u32 = 0x0104;
/// `WM_SYSKEYUP`
pub const WM_SYSKEYUP: u32 = 0x0105;

/// `VK_PACKET`: a character injected with `KEYEVENTF_UNICODE`, carried in the
/// lParam, which a posted message cannot rebuild
pub const VK_PACKET: u32 = 0xE7;

/// `VK_PROCESSKEY`: the key an input method took; there is no original key to
/// give back
pub const VK_PROCESSKEY: u32 = 0xE5;

/// The lParam's bit 24: an extended key
const LPARAM_EXTENDED: u32 = 1 << 24;
/// The lParam's bit 29: the context code (Alt held, `WM_SYS…` messages)
const LPARAM_CONTEXT: u32 = 1 << 29;
/// The lParam's bit 30: the previous key state (down)
const LPARAM_PREVIOUS: u32 = 1 << 30;
/// The lParam's bit 31: the transition state (being released)
const LPARAM_TRANSITION: u32 = 1 << 31;

/// A key message to post to the application's window
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyMessage {
    /// `WM_KEYDOWN`, `WM_KEYUP`, `WM_SYSKEYDOWN` or `WM_SYSKEYUP`
    pub message: u32,
    /// The virtual key
    pub wparam: usize,
    /// The repeat count, the scan code and the flags, as Windows builds them
    pub lparam: u32,
}

/// Whether `key` can be given back as a posted message: not an injected
/// character (`VK_PACKET`), not a key an input method already took
/// (`VK_PROCESSKEY`), and not a modifier key alone
pub fn is_returnable(key: &KeyInput) -> bool {
    key.vk != 0
        && key.vk != VK_PACKET
        && key.vk != VK_PROCESSKEY
        && !MODIFIER_KEYS.iter().any(|&m| u32::from(m) == key.vk)
}

/// The message that gives `key` back, `None` when it cannot be given back
/// ([`is_returnable`])
///
/// A key with Alt held and Ctrl not held is a `WM_SYS…` message with the
/// context code set, as Windows sends it; with Ctrl too (AltGr) it is a plain
/// one. The repeat count is 1; a key-down was up before, a key-up down.
pub fn key_message(key: &KeyInput) -> Option<KeyMessage> {
    if !is_returnable(key) {
        return None;
    }
    let system = key.modifiers & ALT != 0 && key.modifiers & CTRL == 0;
    let message = match (key.is_release, system) {
        (false, false) => WM_KEYDOWN,
        (false, true) => WM_SYSKEYDOWN,
        (true, false) => WM_KEYUP,
        (true, true) => WM_SYSKEYUP,
    };
    let mut lparam = 1 | ((key.scan_code & 0xFF) << 16);
    if key.extended {
        lparam |= LPARAM_EXTENDED;
    }
    if system {
        lparam |= LPARAM_CONTEXT;
    }
    if key.is_release {
        lparam |= LPARAM_PREVIOUS | LPARAM_TRANSITION;
    }
    Some(KeyMessage {
        message,
        wparam: key.vk as usize,
        lparam,
    })
}

/// How a key that reaches the key sink relates to the keys being given back
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// An ordinary key: the server decides
    New,
    /// A key the text service posted itself, come round again: it goes to the
    /// application untouched (FALSE in both stages), without the server
    Returning,
    /// The key-up of a key-down that was given back: it is eaten and given
    /// back too, behind that key-down, without the server
    HeldRelease,
}

/// The keys being given back on one thread
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReplayTracker {
    /// Keys posted (or about to be) and not yet delivered: virtual key and
    /// whether it is a key-up
    in_flight: Vec<(u32, bool)>,
    /// Virtual keys whose key-down was given back and whose key-up has not
    /// come yet
    held: Vec<u32>,
}

impl ReplayTracker {
    /// A tracker with nothing being given back
    pub fn new() -> ReplayTracker {
        ReplayTracker::default()
    }

    /// How `key` relates to the keys being given back
    pub fn seen(&self, key: &KeyInput) -> Seen {
        if self.in_flight.contains(&(key.vk, key.is_release)) {
            Seen::Returning
        } else if key.is_release && self.held.contains(&key.vk) {
            Seen::HeldRelease
        } else {
            Seen::New
        }
    }

    /// `key` is being given back now: it counts as in flight until
    /// [`ReplayTracker::delivered`]; a key-down waits for its key-up, a key-up
    /// ends that wait
    pub fn give_back(&mut self, key: &KeyInput) {
        self.in_flight.push((key.vk, key.is_release));
        if key.is_release {
            self.release(key.vk);
        } else if !self.held.contains(&key.vk) {
            self.held.push(key.vk);
        }
    }

    /// The key-up of `vk` will not be given back (it goes the usual way)
    pub fn release(&mut self, vk: u32) {
        self.held.retain(|&held| held != vk);
    }

    /// `key` will not be given back after all (it was never posted): it is
    /// no longer in flight, and a key-down no longer waits for its key-up
    pub fn withdraw(&mut self, key: &KeyInput) {
        let entry = (key.vk, key.is_release);
        if let Some(i) = self.in_flight.iter().rposition(|e| *e == entry) {
            self.in_flight.remove(i);
        }
        if !key.is_release {
            self.release(key.vk);
        }
    }

    /// A posted key has been delivered: it is forgotten
    pub fn delivered(&mut self, key: &KeyInput) {
        let entry = (key.vk, key.is_release);
        if let Some(i) = self.in_flight.iter().position(|e| *e == entry) {
            self.in_flight.remove(i);
        }
    }

    /// Whether nothing is being given back
    pub fn is_idle(&self) -> bool {
        self.in_flight.is_empty() && self.held.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers::SHIFT;

    fn key(vk: u32, scan_code: u32) -> KeyInput {
        KeyInput {
            vk,
            scan_code,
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

    #[test]
    fn replay_enter_and_tab_down_and_up_carry_the_lparam_bits() {
        let enter = key(0x0D, 0x1C);
        assert_eq!(
            key_message(&enter),
            Some(KeyMessage {
                message: WM_KEYDOWN,
                wparam: 0x0D,
                // repeat 1 (bits 0-15), scan 0x1C (16-23), nothing else
                lparam: 0x001C_0001,
            })
        );
        assert_eq!(
            key_message(&up(enter)),
            Some(KeyMessage {
                message: WM_KEYUP,
                wparam: 0x0D,
                // bits 30 (was down) and 31 (being released)
                lparam: 0xC01C_0001,
            })
        );
        let tab = key(0x09, 0x0F);
        assert_eq!(key_message(&tab).map(|m| m.lparam), Some(0x000F_0001));
        assert_eq!(key_message(&up(tab)).map(|m| m.lparam), Some(0xC00F_0001));
        // Shift does not change the message.
        let shifted = KeyInput {
            modifiers: SHIFT,
            ..tab
        };
        assert_eq!(key_message(&shifted).map(|m| m.message), Some(WM_KEYDOWN));
    }

    #[test]
    fn replay_alt_makes_a_system_key_with_the_context_code() {
        let alt_enter = KeyInput {
            modifiers: ALT,
            ..key(0x0D, 0x1C)
        };
        let down = key_message(&alt_enter).unwrap();
        assert_eq!(down.message, WM_SYSKEYDOWN);
        assert_eq!(down.lparam, 0x201C_0001, "bit 29 set");
        let release = key_message(&up(alt_enter)).unwrap();
        assert_eq!(release.message, WM_SYSKEYUP);
        assert_eq!(release.lparam, 0xE01C_0001, "bits 29, 30 and 31");
        // Ctrl and Alt together (AltGr) is a plain key message.
        let altgr = KeyInput {
            modifiers: ALT | CTRL,
            ..key(0x0D, 0x1C)
        };
        let plain = key_message(&altgr).unwrap();
        assert_eq!(plain.message, WM_KEYDOWN);
        assert_eq!(plain.lparam & (1 << 29), 0);
    }

    #[test]
    fn replay_extended_keys_set_bit_24() {
        let numpad_enter = KeyInput {
            extended: true,
            ..key(0x0D, 0x1C)
        };
        assert_eq!(
            key_message(&numpad_enter).map(|m| m.lparam),
            Some(0x011C_0001)
        );
        assert_eq!(
            key_message(&up(numpad_enter)).map(|m| m.lparam),
            Some(0xC11C_0001)
        );
        // Only the low byte of the scan code goes into bits 16-23.
        assert_eq!(
            key_message(&key(0x0D, 0x11C)).map(|m| m.lparam),
            Some(0x001C_0001)
        );
    }

    #[test]
    fn replay_never_gives_back_packets_or_modifier_keys() {
        assert_eq!(key_message(&key(VK_PACKET, 0)), None);
        assert_eq!(key_message(&key(VK_PROCESSKEY, 0)), None);
        assert_eq!(key_message(&key(0, 0)), None);
        for vk in MODIFIER_KEYS {
            assert!(!is_returnable(&key(u32::from(vk), 0)), "{vk:#x}");
            assert_eq!(key_message(&up(key(u32::from(vk), 0))), None);
        }
        assert!(is_returnable(&key(0x0D, 0x1C)));
        assert!(is_returnable(&key(0x09, 0x0F)));
        assert!(is_returnable(&key(0x20, 0x39)));
    }

    #[test]
    fn replay_a_key_given_back_passes_when_it_comes_round_until_delivered() {
        let enter = key(0x0D, 0x1C);
        let mut tracker = ReplayTracker::new();
        assert_eq!(tracker.seen(&enter), Seen::New);
        assert_eq!(tracker.seen(&up(enter)), Seen::New);

        tracker.give_back(&enter);
        assert_eq!(tracker.seen(&enter), Seen::Returning, "the posted down");
        assert_eq!(
            tracker.seen(&up(enter)),
            Seen::HeldRelease,
            "its key-up is given back too"
        );
        assert_eq!(tracker.seen(&key(0x09, 0x0F)), Seen::New, "other keys");

        tracker.give_back(&up(enter));
        assert_eq!(tracker.seen(&up(enter)), Seen::Returning, "the posted up");
        tracker.delivered(&enter);
        tracker.delivered(&up(enter));
        assert_eq!(tracker.seen(&enter), Seen::New, "the next Enter as usual");
        assert_eq!(tracker.seen(&up(enter)), Seen::New);
        assert!(tracker.is_idle());
    }

    #[test]
    fn replay_a_release_not_given_back_ends_the_wait() {
        let tab = key(0x09, 0x0F);
        let mut tracker = ReplayTracker::new();
        tracker.give_back(&tab);
        tracker.delivered(&tab);
        assert_eq!(tracker.seen(&up(tab)), Seen::HeldRelease);
        tracker.release(tab.vk);
        assert_eq!(tracker.seen(&up(tab)), Seen::New);
        assert!(tracker.is_idle());
        // Delivering what is not in flight changes nothing.
        tracker.delivered(&tab);
        assert!(tracker.is_idle());
    }

    #[test]
    fn replay_a_key_withdrawn_is_forgotten_with_its_key_up() {
        let enter = key(0x0D, 0x1C);
        let mut tracker = ReplayTracker::new();
        tracker.give_back(&enter);
        tracker.withdraw(&enter);
        assert_eq!(tracker.seen(&enter), Seen::New, "the next Enter as usual");
        assert_eq!(tracker.seen(&up(enter)), Seen::New, "its key-up too");
        assert!(tracker.is_idle());

        // A key-up withdrawn: only that key-up is forgotten.
        tracker.give_back(&enter);
        tracker.give_back(&up(enter));
        tracker.withdraw(&up(enter));
        assert_eq!(tracker.seen(&up(enter)), Seen::New);
        assert_eq!(tracker.seen(&enter), Seen::Returning, "the down is posted");
        tracker.delivered(&enter);
        assert!(tracker.is_idle());

        // Withdrawing what is not in flight changes nothing else.
        let tab = key(0x09, 0x0F);
        tracker.give_back(&tab);
        tracker.withdraw(&enter);
        assert_eq!(tracker.seen(&tab), Seen::Returning);
        assert_eq!(tracker.seen(&up(tab)), Seen::HeldRelease);
    }
}
