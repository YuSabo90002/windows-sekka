// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Assembling one key event from a TSF key sink callback, on any platform
//!
//! The `wParam` and `lParam` of the callback give the virtual key, the scan
//! code, the extended bit and (for `VK_PACKET`) an injected character. The
//! characters come from a function the caller supplies (`ToUnicodeEx` on
//! Windows), asked with the scan code [`translation_scan`] chooses.
//!
//! A release carries the same characters as its press: `ToUnicodeEx` gives
//! nothing for a scan code with the key-up bit (`0x8000`) set, and libsekka
//! reads some keys (Space) from the character alone. Without the character
//! the server could not tell what was released, and SandS would never learn
//! that Space went up.

use sekka_protocol::KeyInput;

/// The virtual key of a character injected with `KEYEVENTF_UNICODE`
pub const VK_PACKET: u32 = 0xE7;

/// Which keyboard state a character is asked with
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// The modifiers as they are held (gives [`KeyInput::ch`])
    Held,
    /// Ctrl and Alt released (gives [`KeyInput::ch_plain`])
    Plain,
}

/// The scan code the characters of a key event are asked with: the event's
/// own, for a press and a release alike, never with the key-up bit
pub fn translation_scan(scan_code: u32) -> u32 {
    scan_code
}

/// The key event of a key sink callback
///
/// `wparam` and `lparam` are the callback's, `modifiers` the mask of the held
/// modifiers, and `to_char(vk, scan, layer)` the character the key gives in
/// `layer` (0 when none). `to_char` is not asked for `VK_PACKET`, whose
/// character is in the high word of the `lParam`.
pub fn key_input(
    wparam: usize,
    lparam: usize,
    is_release: bool,
    modifiers: u32,
    mut to_char: impl FnMut(u32, u32, Layer) -> u32,
) -> KeyInput {
    let vk = (wparam & 0xFFFF) as u32;
    let scan_code = ((lparam >> 16) & 0xFF) as u32;
    let extended = (lparam >> 24) & 1 == 1;

    let (ch, ch_plain) = if vk == VK_PACKET {
        let c = ((lparam >> 16) & 0xFFFF) as u32;
        (c, c)
    } else {
        let scan = translation_scan(scan_code);
        (
            to_char(vk, scan, Layer::Held),
            to_char(vk, scan, Layer::Plain),
        )
    };

    KeyInput {
        vk,
        scan_code,
        extended,
        is_release,
        modifiers,
        ch,
        ch_plain,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VK_SPACE: usize = 0x20;
    const SCAN_SPACE: usize = 0x39;

    /// The `lParam` of a key event: repeat count 1, the scan code, and for a
    /// release the previous-state and transition bits
    fn lparam(scan: usize, is_release: bool) -> usize {
        let up = if is_release { (1 << 30) | (1 << 31) } else { 0 };
        1 | (scan << 16) | up
    }

    /// `ToUnicodeEx` as it treats a key-up scan code: no character
    fn fake(c: char) -> impl FnMut(u32, u32, Layer) -> u32 {
        move |_, scan, _| if scan & 0x8000 != 0 { 0 } else { c as u32 }
    }

    #[test]
    fn release_asks_with_the_scan_code_of_the_press() {
        let mut asked = Vec::new();
        for is_release in [false, true] {
            key_input(
                VK_SPACE,
                lparam(SCAN_SPACE, is_release),
                is_release,
                0,
                |vk, scan, layer| {
                    asked.push((is_release, vk, scan, layer));
                    0
                },
            );
        }
        assert_eq!(
            asked,
            [
                (false, 0x20, 0x39, Layer::Held),
                (false, 0x20, 0x39, Layer::Plain),
                (true, 0x20, 0x39, Layer::Held),
                (true, 0x20, 0x39, Layer::Plain),
            ]
        );
        assert!(asked.iter().all(|&(_, _, scan, _)| scan & 0x8000 == 0));
    }

    #[test]
    fn release_of_space_carries_the_space() {
        let pressed = key_input(VK_SPACE, lparam(SCAN_SPACE, false), false, 0, fake(' '));
        let released = key_input(VK_SPACE, lparam(SCAN_SPACE, true), true, 0, fake(' '));
        assert_eq!((released.ch, released.ch_plain), (0x20, 0x20));
        assert_eq!(released.scan_code, 0x39);
        assert!(released.is_release);
        assert!(!released.extended);
        assert_eq!(
            released,
            KeyInput {
                is_release: true,
                ..pressed
            },
            "a release is its press but for is_release"
        );
    }

    #[test]
    fn release_keeps_the_extended_bit_and_the_modifiers() {
        // ← (VK_LEFT, extended) released with Shift held
        let lp = lparam(0x4B, true) | (1 << 24);
        let key = key_input(0x25, lp, true, 0x1, |_, _, _| 0);
        assert_eq!(key.vk, 0x25);
        assert_eq!(key.scan_code, 0x4B);
        assert!(key.extended && key.is_release);
        assert_eq!(key.modifiers, 0x1);
    }

    #[test]
    fn packet_character_comes_from_the_lparam() {
        let lp = 0x3042 << 16;
        let key = key_input(VK_PACKET as usize, lp, false, 0, |_, _, _| {
            panic!("not asked for VK_PACKET")
        });
        assert_eq!((key.ch, key.ch_plain), (0x3042, 0x3042));
    }
}
