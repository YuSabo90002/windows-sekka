// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The names the dialog writes read back, through libsekka's
//! `sekka_key_from_string` (`sekka_config::parse_key`), as the same key the
//! capture read with `sekka_keysym_from_windows_key`
//!
//! "The same key" is libsekka's comparison: both sides normalized with
//! `normalize_key`, as the trigger keys are compared.

use sekka::key_map::normalize_key;
use sekka_settings::capture::{keysym_of, RawKey};
use sekka_settings::keyname::{key_string, ALT, CTRL, SHIFT, SUPER};

/// The virtual keys of the fixed table of `sekka_keysym_from_windows_key`
const FIXED_VKS: &[u32] = &[
    0x08, 0x09, 0x0D, 0x1B, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C,
    0x2D, 0x2E, 0x10, 0x11, 0x12, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0x5B, 0x5C,
];

/// Every combination of the four modifiers
fn modifier_sets() -> Vec<u32> {
    (0..16u32)
        .map(|bits| {
            let mut modifiers = 0;
            for (index, bit) in [SHIFT, CTRL, ALT, SUPER].into_iter().enumerate() {
                if bits & (1 << index) != 0 {
                    modifiers |= bit;
                }
            }
            modifiers
        })
        .collect()
}

/// The virtual key a character's key has on a US layout (OEM keys share 0xBA)
fn vk_of(ch: char) -> u32 {
    match ch {
        'a'..='z' => ch.to_ascii_uppercase() as u32,
        'A'..='Z' | '0'..='9' => ch as u32,
        ' ' => 0x20,
        _ => 0xBA,
    }
}

/// Reads `key` the capture's way, writes its name, reads the name back with
/// libsekka, and checks it is the same key; returns the name
fn round_trip(key: RawKey) -> String {
    let (keysym, modifiers) = keysym_of(&key).unwrap_or_else(|| panic!("no keysym for {key:?}"));
    let name = key_string(keysym, modifiers)
        .unwrap_or_else(|| panic!("no name for {keysym:#x} {modifiers:#x} ({key:?})"));
    let (read_keysym, read_modifiers) = sekka_config::parse_key(&name)
        .unwrap_or_else(|| panic!("libsekka cannot read {name:?} ({key:?})"));
    assert_eq!(
        normalize_key(read_keysym, read_modifiers),
        normalize_key(keysym, modifiers),
        "{name:?} reads back as another key ({key:?})"
    );
    name
}

fn char_key(ch: char, modifiers: u32) -> RawKey {
    RawKey {
        vk: vk_of(ch),
        scan_code: 0x27,
        extended: false,
        ch: ch as u32,
        ch_plain: ch as u32,
        modifiers,
    }
}

#[test]
fn round_trip_every_fixed_key_with_every_modifier_set() {
    for &vk in FIXED_VKS {
        for extended in [false, true] {
            for scan_code in [0x2A, 0x36] {
                for &modifiers in &modifier_sets() {
                    round_trip(RawKey {
                        vk,
                        scan_code,
                        extended,
                        ch: 0,
                        ch_plain: 0,
                        modifiers,
                    });
                }
            }
        }
    }
    for vk in 0x70..=0x87 {
        for &modifiers in &modifier_sets() {
            round_trip(RawKey {
                vk,
                scan_code: 0x3B,
                ..RawKey::default()
            });
            round_trip(RawKey {
                vk,
                scan_code: 0x3B,
                modifiers,
                ..RawKey::default()
            });
        }
    }
}

#[test]
fn round_trip_every_printable_ascii_character_with_every_modifier_set() {
    for code in 0x20u8..=0x7E {
        let ch = char::from(code);
        for &modifiers in &modifier_sets() {
            round_trip(char_key(ch, modifiers));
            // With Ctrl, ToUnicodeEx gives no character (or a control one)
            // for most keys; the character comes from the state without Ctrl.
            round_trip(RawKey {
                ch: 0,
                ..char_key(ch, modifiers)
            });
        }
    }
}

#[test]
fn round_trip_latin1_and_other_characters() {
    let others = (0xA0u32..=0xFF).chain([0x3042, 0x30FC, 0x20AC, 0x1F600]);
    for code in others {
        let ch = char::from_u32(code).unwrap();
        for modifiers in [0, SHIFT, CTRL, ALT, CTRL | SHIFT] {
            round_trip(char_key(ch, modifiers));
        }
    }
}

#[test]
fn round_trip_examples() {
    let ctrl_o = RawKey {
        vk: 0x4F,
        scan_code: 0x18,
        extended: false,
        ch: 0x0F,
        ch_plain: 'o' as u32,
        modifiers: CTRL,
    };
    assert_eq!(round_trip(ctrl_o), "Control+o");
    let ctrl_j = RawKey {
        vk: 0x4A,
        scan_code: 0x24,
        extended: false,
        ch: 0x0A,
        ch_plain: 'j' as u32,
        modifiers: CTRL,
    };
    assert_eq!(round_trip(ctrl_j), "Control+j");
    assert_eq!(round_trip(char_key(';', 0)), "semicolon");
    assert_eq!(round_trip(char_key(' ', SHIFT)), "Shift+space");
    assert_eq!(round_trip(char_key(':', SHIFT)), "colon");
    assert_eq!(round_trip(char_key('あ', 0)), "U3042");
    assert_eq!(
        round_trip(RawKey {
            vk: 0x70,
            ..RawKey::default()
        }),
        "F1"
    );
    // The default trigger key reads as the key Ctrl+J gives.
    assert_eq!(
        sekka_config::parse_key("Control+j").map(|(k, m)| normalize_key(k, m)),
        Some(normalize_key('J' as u32, CTRL))
    );
}
