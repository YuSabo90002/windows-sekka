// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The lines the probe window shows, built from the message number, `wParam`
//! and `lParam` alone
//!
//! Nothing here calls Win32, so the module builds and its tests run on every
//! platform. The Win32 constants it needs are copied here with their values.

use std::collections::VecDeque;

/// `WM_KEYDOWN`.
pub const WM_KEYDOWN: u32 = 0x0100;
/// `WM_KEYUP`.
pub const WM_KEYUP: u32 = 0x0101;
/// `WM_CHAR`.
pub const WM_CHAR: u32 = 0x0102;
/// `WM_SYSKEYDOWN`.
pub const WM_SYSKEYDOWN: u32 = 0x0104;
/// `WM_SYSKEYUP`.
pub const WM_SYSKEYUP: u32 = 0x0105;
/// `WM_SYSCHAR`.
pub const WM_SYSCHAR: u32 = 0x0106;
/// `WM_IME_STARTCOMPOSITION`.
pub const WM_IME_STARTCOMPOSITION: u32 = 0x010D;
/// `WM_IME_ENDCOMPOSITION`.
pub const WM_IME_ENDCOMPOSITION: u32 = 0x010E;
/// `WM_IME_COMPOSITION`.
pub const WM_IME_COMPOSITION: u32 = 0x010F;
/// `WM_IME_SETCONTEXT`.
pub const WM_IME_SETCONTEXT: u32 = 0x0281;
/// `WM_IME_NOTIFY`.
pub const WM_IME_NOTIFY: u32 = 0x0282;
/// `WM_IME_CHAR`.
pub const WM_IME_CHAR: u32 = 0x0286;
/// `WM_IME_REQUEST`.
pub const WM_IME_REQUEST: u32 = 0x0288;
/// `WM_IME_KEYDOWN`.
pub const WM_IME_KEYDOWN: u32 = 0x0290;
/// `WM_IME_KEYUP`.
pub const WM_IME_KEYUP: u32 = 0x0291;

/// How many message lines the probe keeps; older lines are dropped.
pub const MAX_LINES: usize = 40;

/// How many characters the `text:` line keeps; older characters are dropped.
const MAX_TEXT_TOKENS: usize = 200;

/// The `GCS_*` flags of a `WM_IME_COMPOSITION` `lParam`, in bit order.
const GCS_FLAGS: &[(usize, &str)] = &[
    (0x0001, "GCS_COMPREADSTR"),
    (0x0002, "GCS_COMPREADATTR"),
    (0x0004, "GCS_COMPREADCLAUSE"),
    (0x0008, "GCS_COMPSTR"),
    (0x0010, "GCS_COMPATTR"),
    (0x0020, "GCS_COMPCLAUSE"),
    (0x0080, "GCS_CURSORPOS"),
    (0x0100, "GCS_DELTASTART"),
    (0x0200, "GCS_RESULTREADSTR"),
    (0x0400, "GCS_RESULTREADCLAUSE"),
    (0x0800, "GCS_RESULTSTR"),
    (0x1000, "GCS_RESULTCLAUSE"),
    (0x2000, "CS_INSERTCHAR"),
    (0x4000, "CS_NOMOVECARET"),
];

/// The Win32 name of a message the probe records, or `None` for any other
/// message.
pub fn message_name(msg: u32) -> Option<&'static str> {
    Some(match msg {
        WM_KEYDOWN => "WM_KEYDOWN",
        WM_KEYUP => "WM_KEYUP",
        WM_CHAR => "WM_CHAR",
        WM_SYSKEYDOWN => "WM_SYSKEYDOWN",
        WM_SYSKEYUP => "WM_SYSKEYUP",
        WM_SYSCHAR => "WM_SYSCHAR",
        WM_IME_STARTCOMPOSITION => "WM_IME_STARTCOMPOSITION",
        WM_IME_ENDCOMPOSITION => "WM_IME_ENDCOMPOSITION",
        WM_IME_COMPOSITION => "WM_IME_COMPOSITION",
        WM_IME_SETCONTEXT => "WM_IME_SETCONTEXT",
        WM_IME_NOTIFY => "WM_IME_NOTIFY",
        WM_IME_CHAR => "WM_IME_CHAR",
        WM_IME_REQUEST => "WM_IME_REQUEST",
        WM_IME_KEYDOWN => "WM_IME_KEYDOWN",
        WM_IME_KEYUP => "WM_IME_KEYUP",
        _ => return None,
    })
}

/// The name of a virtual-key code (`VK_RETURN`, `VK_A`, ...), or `None` for
/// a code without one here.
pub fn vk_name(vk: u32) -> Option<String> {
    let fixed = match vk {
        0x08 => "VK_BACK",
        0x09 => "VK_TAB",
        0x0D => "VK_RETURN",
        0x10 => "VK_SHIFT",
        0x11 => "VK_CONTROL",
        0x12 => "VK_MENU",
        0x19 => "VK_KANJI",
        0x1B => "VK_ESCAPE",
        0x1C => "VK_CONVERT",
        0x1D => "VK_NONCONVERT",
        0x20 => "VK_SPACE",
        0x25 => "VK_LEFT",
        0x26 => "VK_UP",
        0x27 => "VK_RIGHT",
        0x28 => "VK_DOWN",
        0x2E => "VK_DELETE",
        0xE5 => "VK_PROCESSKEY",
        0x41..=0x5A => return char::from_u32(vk).map(|c| format!("VK_{c}")),
        _ => return None,
    };
    Some(fixed.to_owned())
}

/// The `GCS_*` names set in a `WM_IME_COMPOSITION` `lParam`, joined by `|`.
pub fn gcs_names(lparam: isize) -> String {
    let bits = lparam as usize;
    GCS_FLAGS
        .iter()
        .filter(|(flag, _)| bits & flag != 0)
        .map(|(_, name)| *name)
        .collect::<Vec<_>>()
        .join("|")
}

/// How the `text:` line shows one character: `<CR>`, `<TAB>`, `<U+XXXX>`
/// for any other control character, else the character itself.
pub fn text_token(c: char) -> String {
    match c {
        '\r' => "<CR>".to_owned(),
        '\t' => "<TAB>".to_owned(),
        c if c.is_control() => format!("<U+{:04X}>", c as u32),
        c => c.to_string(),
    }
}

/// The body of a key message line: `vk=0xHH <name> scan=0xHH`, then `up`
/// for a key up and `repeat` for an auto-repeated key down.
fn key_body(msg: u32, wparam: usize, lparam: isize) -> String {
    let vk = (wparam & 0xFFFF) as u32;
    let bits = lparam as usize;
    let scan = (bits >> 16) & 0xFF;
    let mut body = format!("vk=0x{vk:02X}");
    if let Some(name) = vk_name(vk) {
        body.push(' ');
        body.push_str(&name);
    }
    body.push_str(&format!(" scan=0x{scan:02X}"));
    if bits & (1 << 24) != 0 {
        body.push_str(" ext");
    }
    let up = matches!(msg, WM_KEYUP | WM_SYSKEYUP | WM_IME_KEYUP);
    if up {
        body.push_str(" up");
    } else if bits & (1 << 30) != 0 {
        body.push_str(" repeat");
    }
    body
}

/// The body of a character message line: `ch=U+XXXX`, then the character
/// when it is printable.
fn char_body(wparam: usize) -> String {
    let code = (wparam & 0xFFFF) as u32;
    let mut body = format!("ch=U+{code:04X}");
    if let Some(c) = char::from_u32(code).filter(|c| !c.is_control()) {
        body.push(' ');
        body.push(c);
    }
    body
}

/// The message line `<seq> <name> <body>` for a recorded message, or `None`
/// for a message the probe does not record.
pub fn describe(seq: u64, msg: u32, wparam: usize, lparam: isize) -> Option<String> {
    let name = message_name(msg)?;
    let body = match msg {
        WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP | WM_IME_KEYDOWN | WM_IME_KEYUP => {
            key_body(msg, wparam, lparam)
        }
        WM_CHAR | WM_SYSCHAR | WM_IME_CHAR => char_body(wparam),
        WM_IME_COMPOSITION => format!("lparam=0x{:X} {}", lparam as usize, gcs_names(lparam))
            .trim_end()
            .to_owned(),
        _ => format!("wparam=0x{:X} lparam=0x{:X}", wparam, lparam as usize),
    };
    Some(format!("{seq} {name} {body}"))
}

/// What the probe window shows: the `text:` line and the latest message lines.
#[derive(Debug, Default)]
pub struct Probe {
    seq: u64,
    lines: VecDeque<String>,
    text: VecDeque<String>,
    high_surrogate: Option<u16>,
}

impl Probe {
    /// An empty probe.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records one message; returns whether it was one the probe records.
    pub fn record(&mut self, msg: u32, wparam: usize, lparam: isize) -> bool {
        let Some(line) = describe(self.seq + 1, msg, wparam, lparam) else {
            return false;
        };
        self.seq += 1;
        self.lines.push_back(line);
        while self.lines.len() > MAX_LINES {
            self.lines.pop_front();
        }
        if msg == WM_CHAR {
            self.push_text_unit((wparam & 0xFFFF) as u16);
        }
        true
    }

    /// Appends one UTF-16 unit of a `WM_CHAR` to the `text:` line, joining a
    /// surrogate pair into one character.
    fn push_text_unit(&mut self, unit: u16) {
        let token = match (self.high_surrogate.take(), unit) {
            (_, 0xD800..=0xDBFF) => {
                self.high_surrogate = Some(unit);
                return;
            }
            (Some(high), 0xDC00..=0xDFFF) => {
                let code =
                    0x10000 + ((u32::from(high) - 0xD800) << 10) + (u32::from(unit) - 0xDC00);
                char::from_u32(code).map_or_else(|| format!("<U+{code:04X}>"), text_token)
            }
            (_, unit) => char::from_u32(u32::from(unit))
                .map_or_else(|| format!("<U+{unit:04X}>"), text_token),
        };
        self.text.push_back(token);
        while self.text.len() > MAX_TEXT_TOKENS {
            self.text.pop_front();
        }
    }

    /// The first line of the window: `text: ` and the received characters.
    pub fn text_line(&self) -> String {
        let mut line = String::from("text: ");
        self.text.iter().for_each(|token| line.push_str(token));
        line
    }

    /// The message lines, oldest first.
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describe_keydown_return() {
        // Enter: scan code 0x1C, repeat count 1.
        let line = describe(1, WM_KEYDOWN, 0x0D, 0x001C_0001).unwrap();
        assert_eq!(line, "1 WM_KEYDOWN vk=0x0D VK_RETURN scan=0x1C");
        let up = describe(2, WM_KEYUP, 0x0D, 0xC01C_0001_u32 as i32 as isize).unwrap();
        assert_eq!(up, "2 WM_KEYUP vk=0x0D VK_RETURN scan=0x1C up");
    }

    #[test]
    fn describe_processkey() {
        let line = describe(7, WM_KEYDOWN, 0xE5, 0x001C_0001).unwrap();
        assert_eq!(line, "7 WM_KEYDOWN vk=0xE5 VK_PROCESSKEY scan=0x1C");
        let tab = describe(8, WM_KEYDOWN, 0x09, 0x000F_0001).unwrap();
        assert_eq!(tab, "8 WM_KEYDOWN vk=0x09 VK_TAB scan=0x0F");
        let letter = describe(9, WM_KEYDOWN, 0x4A, 0x0024_0001).unwrap();
        assert_eq!(letter, "9 WM_KEYDOWN vk=0x4A VK_J scan=0x24");
        let unnamed = describe(10, WM_KEYDOWN, 0xBA, 0x0027_0001).unwrap();
        assert_eq!(unnamed, "10 WM_KEYDOWN vk=0xBA scan=0x27");
    }

    #[test]
    fn describe_char_cr_and_text_line() {
        assert_eq!(
            describe(3, WM_CHAR, 0x0D, 0x001C_0001).unwrap(),
            "3 WM_CHAR ch=U+000D"
        );
        assert_eq!(
            describe(4, WM_IME_CHAR, 0x6F22, 1).unwrap(),
            "4 WM_IME_CHAR ch=U+6F22 漢"
        );

        let mut probe = Probe::new();
        for (msg, wparam) in [
            (WM_CHAR, 0x6F22),
            (WM_CHAR, 0x000D),
            (WM_CHAR, 0x0009),
            (WM_CHAR, 0x0001),
            (WM_SYSCHAR, 0x0061),
            (WM_IME_CHAR, 0x0062),
            (WM_CHAR, 0xD83D),
            (WM_CHAR, 0xDE00),
        ] {
            assert!(probe.record(msg, wparam, 0));
        }
        assert_eq!(probe.text_line(), "text: 漢<CR><TAB><U+0001>😀");
        assert!(!probe.record(0x0200, 0, 0));
        assert_eq!(probe.lines().count(), 8);
        assert!(probe
            .lines()
            .last()
            .unwrap()
            .starts_with("8 WM_CHAR ch=U+DE00"));
    }

    #[test]
    fn describe_ime_composition_gcs_resultstr() {
        let line = describe(5, WM_IME_COMPOSITION, 0x6F22, 0x1E00).unwrap();
        assert_eq!(
            line,
            "5 WM_IME_COMPOSITION lparam=0x1E00 \
             GCS_RESULTREADSTR|GCS_RESULTREADCLAUSE|GCS_RESULTSTR|GCS_RESULTCLAUSE"
        );
        let comp = describe(6, WM_IME_COMPOSITION, 0, 0x01B9).unwrap();
        assert_eq!(
            comp,
            "6 WM_IME_COMPOSITION lparam=0x1B9 \
             GCS_COMPREADSTR|GCS_COMPSTR|GCS_COMPATTR|GCS_COMPCLAUSE|GCS_CURSORPOS|GCS_DELTASTART"
        );
        let other = describe(9, WM_IME_NOTIFY, 0x10D, 0).unwrap();
        assert_eq!(other, "9 WM_IME_NOTIFY wparam=0x10D lparam=0x0");
    }

    #[test]
    fn describe_keeps_the_latest_lines() {
        let mut probe = Probe::new();
        for _ in 0..(MAX_LINES + 5) {
            probe.record(WM_KEYDOWN, 0x41, 0x001E_0001);
        }
        assert_eq!(probe.lines().count(), MAX_LINES);
        assert!(probe
            .lines()
            .next()
            .unwrap()
            .starts_with("6 WM_KEYDOWN vk=0x41 VK_A"));
    }
}
