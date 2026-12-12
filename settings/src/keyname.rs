// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing a key the way fcitx5 writes it
//!
//! The modifiers `Control`, `Alt`, `Shift` and `Super` come first, in that
//! order, each followed by `+`, then one key name: the xkb name of the keysym
//! (`semicolon`, `space`, `Return`, `F1`, `yen`, ...), a letter or a digit as
//! itself, or `U` and the code point in hex for any other character
//! (`U3042`). These are exactly the names libsekka's `sekka_key_from_string`
//! reads, so a key written here reads back as the same key
//! (`tests/keyname.rs` checks every key the dialog can capture).

/// Shift is held
pub const SHIFT: u32 = 0x1;
/// Ctrl is held
pub const CTRL: u32 = 0x4;
/// Alt is held
pub const ALT: u32 = 0x8;
/// A Windows key is held
pub const SUPER: u32 = 0x40;

/// The modifiers in the order fcitx5 writes them, with their names
const MODIFIER_NAMES: [(u32, &str); 4] = [
    (CTRL, "Control"),
    (ALT, "Alt"),
    (SHIFT, "Shift"),
    (SUPER, "Super"),
];

/// The keysym of F1; F2-F24 follow it
const F1: u32 = 0xFFBE;

/// The keysyms that are not written as themselves, with the xkb name fcitx5
/// writes for each
///
/// The keys of the fixed table of `sekka_keysym_from_windows_key` (BackSpace,
/// Tab, ..., the lone modifier keys; F1-F24 are counted from [`F1`]), the
/// printable ASCII
/// characters other than letters and digits, and Latin-1.
const KEY_NAMES: &[(u32, &str)] = &[
    // The fixed table
    (0xFF08, "BackSpace"),
    (0xFF09, "Tab"),
    (0xFF0D, "Return"),
    (0xFF1B, "Escape"),
    (0xFF50, "Home"),
    (0xFF51, "Left"),
    (0xFF52, "Up"),
    (0xFF53, "Right"),
    (0xFF54, "Down"),
    (0xFF55, "Prior"),
    (0xFF56, "Next"),
    (0xFF57, "End"),
    (0xFF60, "Select"),
    (0xFF61, "Print"),
    (0xFF62, "Execute"),
    (0xFF63, "Insert"),
    (0xFFFF, "Delete"),
    (0xFFE1, "Shift_L"),
    (0xFFE2, "Shift_R"),
    (0xFFE3, "Control_L"),
    (0xFFE4, "Control_R"),
    (0xFFE9, "Alt_L"),
    (0xFFEA, "Alt_R"),
    (0xFFEB, "Super_L"),
    (0xFFEC, "Super_R"),
    // Printable ASCII other than letters and digits
    (0x20, "space"),
    (0x21, "exclam"),
    (0x22, "quotedbl"),
    (0x23, "numbersign"),
    (0x24, "dollar"),
    (0x25, "percent"),
    (0x26, "ampersand"),
    (0x27, "apostrophe"),
    (0x28, "parenleft"),
    (0x29, "parenright"),
    (0x2A, "asterisk"),
    (0x2B, "plus"),
    (0x2C, "comma"),
    (0x2D, "minus"),
    (0x2E, "period"),
    (0x2F, "slash"),
    (0x3A, "colon"),
    (0x3B, "semicolon"),
    (0x3C, "less"),
    (0x3D, "equal"),
    (0x3E, "greater"),
    (0x3F, "question"),
    (0x40, "at"),
    (0x5B, "bracketleft"),
    (0x5C, "backslash"),
    (0x5D, "bracketright"),
    (0x5E, "asciicircum"),
    (0x5F, "underscore"),
    (0x60, "grave"),
    (0x7B, "braceleft"),
    (0x7C, "bar"),
    (0x7D, "braceright"),
    (0x7E, "asciitilde"),
    // Latin-1
    (0xA0, "nobreakspace"),
    (0xA1, "exclamdown"),
    (0xA2, "cent"),
    (0xA3, "sterling"),
    (0xA4, "currency"),
    (0xA5, "yen"),
    (0xA6, "brokenbar"),
    (0xA7, "section"),
    (0xA8, "diaeresis"),
    (0xA9, "copyright"),
    (0xAA, "ordfeminine"),
    (0xAB, "guillemotleft"),
    (0xAC, "notsign"),
    (0xAD, "hyphen"),
    (0xAE, "registered"),
    (0xAF, "macron"),
    (0xB0, "degree"),
    (0xB1, "plusminus"),
    (0xB2, "twosuperior"),
    (0xB3, "threesuperior"),
    (0xB4, "acute"),
    (0xB5, "mu"),
    (0xB6, "paragraph"),
    (0xB7, "periodcentered"),
    (0xB8, "cedilla"),
    (0xB9, "onesuperior"),
    (0xBA, "masculine"),
    (0xBB, "guillemotright"),
    (0xBC, "onequarter"),
    (0xBD, "onehalf"),
    (0xBE, "threequarters"),
    (0xBF, "questiondown"),
    (0xC0, "Agrave"),
    (0xC1, "Aacute"),
    (0xC2, "Acircumflex"),
    (0xC3, "Atilde"),
    (0xC4, "Adiaeresis"),
    (0xC5, "Aring"),
    (0xC6, "AE"),
    (0xC7, "Ccedilla"),
    (0xC8, "Egrave"),
    (0xC9, "Eacute"),
    (0xCA, "Ecircumflex"),
    (0xCB, "Ediaeresis"),
    (0xCC, "Igrave"),
    (0xCD, "Iacute"),
    (0xCE, "Icircumflex"),
    (0xCF, "Idiaeresis"),
    (0xD0, "ETH"),
    (0xD1, "Ntilde"),
    (0xD2, "Ograve"),
    (0xD3, "Oacute"),
    (0xD4, "Ocircumflex"),
    (0xD5, "Otilde"),
    (0xD6, "Odiaeresis"),
    (0xD7, "multiply"),
    (0xD8, "Oslash"),
    (0xD9, "Ugrave"),
    (0xDA, "Uacute"),
    (0xDB, "Ucircumflex"),
    (0xDC, "Udiaeresis"),
    (0xDD, "Yacute"),
    (0xDE, "THORN"),
    (0xDF, "ssharp"),
    (0xE0, "agrave"),
    (0xE1, "aacute"),
    (0xE2, "acircumflex"),
    (0xE3, "atilde"),
    (0xE4, "adiaeresis"),
    (0xE5, "aring"),
    (0xE6, "ae"),
    (0xE7, "ccedilla"),
    (0xE8, "egrave"),
    (0xE9, "eacute"),
    (0xEA, "ecircumflex"),
    (0xEB, "ediaeresis"),
    (0xEC, "igrave"),
    (0xED, "iacute"),
    (0xEE, "icircumflex"),
    (0xEF, "idiaeresis"),
    (0xF0, "eth"),
    (0xF1, "ntilde"),
    (0xF2, "ograve"),
    (0xF3, "oacute"),
    (0xF4, "ocircumflex"),
    (0xF5, "otilde"),
    (0xF6, "odiaeresis"),
    (0xF7, "division"),
    (0xF8, "oslash"),
    (0xF9, "ugrave"),
    (0xFA, "uacute"),
    (0xFB, "ucircumflex"),
    (0xFC, "udiaeresis"),
    (0xFD, "yacute"),
    (0xFE, "thorn"),
    (0xFF, "ydiaeresis"),
];

/// The flag of a keysym that is a Unicode code point (`0x01000000` + code point)
const UNICODE_KEYSYM: u32 = 0x0100_0000;

fn is_upper_letter(keysym: u32) -> bool {
    (0x41..=0x5A).contains(&keysym)
}

fn is_lower_letter(keysym: u32) -> bool {
    (0x61..=0x7A).contains(&keysym)
}

/// Whether the keysym is a printable character other than a letter or Space,
/// so that Shift is already part of it (`!` is Shift and `1` on a US layout)
fn is_symbol_keysym(keysym: u32) -> bool {
    let printable = (0x21..=0x7E).contains(&keysym)
        || (0xA0..=0xFF).contains(&keysym)
        || keysym & 0xFF00_0000 == UNICODE_KEYSYM;
    printable && !is_upper_letter(keysym) && !is_lower_letter(keysym)
}

/// The name of one keysym, or `None` when libsekka has no name for it
pub fn keysym_name(keysym: u32) -> Option<String> {
    if let Some((_, name)) = KEY_NAMES.iter().find(|(sym, _)| *sym == keysym) {
        return Some((*name).to_string());
    }
    if (F1..F1 + 24).contains(&keysym) {
        return Some(format!("F{}", keysym - F1 + 1));
    }
    if is_upper_letter(keysym) || is_lower_letter(keysym) || (0x30..=0x39).contains(&keysym) {
        return char::from_u32(keysym).map(String::from);
    }
    if keysym & 0xFF00_0000 == UNICODE_KEYSYM {
        let code_point = keysym & 0x00FF_FFFF;
        // A code point up to 0xFF has its own keysym; such a value is not a key.
        if code_point > 0xFF && char::from_u32(code_point).is_some() {
            return Some(format!("U{code_point:04X}"));
        }
    }
    None
}

/// A key (keysym and modifiers, as `sekka_keysym_from_windows_key` gives them)
/// written the way fcitx5 writes it, or `None` when the keysym has no name
///
/// The key is written as libsekka compares keys, so it reads back as the
/// same key: Shift that is already part of a character is dropped (`!`, not
/// `Shift+exclam`; a letter with Shift alone is the uppercase letter), and a
/// letter with Ctrl, Alt or Super but no Shift is written in lowercase, the
/// way the default `Control+j` is.
pub fn key_string(keysym: u32, modifiers: u32) -> Option<String> {
    let mut keysym = keysym;
    let mut modifiers = modifiers & (SHIFT | CTRL | ALT | SUPER);
    if is_upper_letter(keysym) || is_lower_letter(keysym) {
        if modifiers == SHIFT {
            keysym = u32::from(char::from_u32(keysym)?.to_ascii_uppercase());
            modifiers = 0;
        } else if modifiers != 0 && modifiers & SHIFT == 0 {
            keysym = u32::from(char::from_u32(keysym)?.to_ascii_lowercase());
        } else if modifiers & SHIFT != 0 {
            keysym = u32::from(char::from_u32(keysym)?.to_ascii_uppercase());
        }
    } else if is_symbol_keysym(keysym) {
        modifiers &= !SHIFT;
    }
    let name = keysym_name(keysym)?;
    let mut text = String::new();
    for (bit, modifier) in MODIFIER_NAMES {
        if modifiers & bit != 0 {
            text.push_str(modifier);
            text.push('+');
        }
    }
    text.push_str(&name);
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_the_examples() {
        assert_eq!(key_string(0x4F, CTRL).as_deref(), Some("Control+o"));
        assert_eq!(key_string(0x6A, CTRL).as_deref(), Some("Control+j"));
        assert_eq!(key_string(0x3B, 0).as_deref(), Some("semicolon"));
        assert_eq!(key_string(0x20, SHIFT).as_deref(), Some("Shift+space"));
        assert_eq!(key_string(0x3A, SHIFT).as_deref(), Some("colon"));
        assert_eq!(key_string(0x41, SHIFT).as_deref(), Some("A"));
        assert_eq!(
            key_string(0x4A, CTRL | SHIFT | ALT).as_deref(),
            Some("Control+Alt+Shift+J")
        );
        assert_eq!(key_string(0xFFBE, 0).as_deref(), Some("F1"));
        assert_eq!(key_string(0xFFD5, SHIFT).as_deref(), Some("Shift+F24"));
        assert_eq!(key_string(0xFFD6, 0), None);
        assert_eq!(key_string(0x0100_3042, 0).as_deref(), Some("U3042"));
        assert_eq!(key_string(0x0100_0041, 0), None);
    }
}
