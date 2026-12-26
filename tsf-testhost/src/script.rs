// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the test host types and how it reports a failure, on any platform
//!
//! The Windows part only sends these strokes through TSF and reads the
//! document back; what is typed, what is expected and the diagnostic part of
//! a failure live here so they are checked on Linux too.

/// The word the script leaves in the document
pub const EXPECTED: &str = "漢字";

const VK_RETURN: u16 = 0x0D;
const VK_BACK: u16 = 0x08;

/// One key press and its release
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stroke {
    /// The virtual key
    pub vk: u16,
    /// Shift is held while the key goes down and up
    pub shift: bool,
    /// Ctrl is held while the key goes down and up
    pub ctrl: bool,
}

impl Stroke {
    /// The stroke of one ASCII letter, with Shift when it is uppercase
    pub fn letter(c: char) -> Stroke {
        Stroke {
            vk: c.to_ascii_uppercase() as u16,
            shift: c.is_ascii_uppercase(),
            ctrl: false,
        }
    }

    /// A short name for a report line
    pub fn name(self) -> String {
        let key = match self.vk {
            VK_RETURN => "Enter".to_string(),
            VK_BACK => "BackSpace".to_string(),
            vk => char::from_u32(u32::from(vk)).map_or(format!("vk {vk:#04x}"), String::from),
        };
        match (self.ctrl, self.shift) {
            (true, _) => format!("Ctrl-{key}"),
            (false, true) => format!("Shift-{key}"),
            (false, false) if u8::try_from(self.vk).is_ok_and(|b| b.is_ascii_uppercase()) => {
                key.to_lowercase()
            }
            (false, false) => key,
        }
    }
}

/// The 20 words the `--perf` mode converts to reach the steady state (those
/// of `e2e/test_rss_budget.py`: readings of different lengths, with and
/// without okurigana, some only found by the fuzzy search)
pub const WORDS: [&str; 20] = [
    "Nihongo",
    "Kanji",
    "Nihogno",
    "Konnitiha",
    "OkonaU",
    "Henkan",
    "Tokyo",
    "Gakkou",
    "Sensei",
    "Denwa",
    "Shinbun",
    "Kaisha",
    "Benkyou",
    "Ryokou",
    "Atarashii",
    "Utsukushii",
    "Kyou",
    "Ashita",
    "Kinou",
    "Jikan",
];

/// Ctrl-J, the conversion key
pub const CTRL_J: Stroke = Stroke {
    vk: b'J' as u16,
    shift: false,
    ctrl: true,
};

/// Enter
pub const ENTER: Stroke = Stroke {
    vk: VK_RETURN,
    shift: false,
    ctrl: false,
};

/// BackSpace
pub const BACKSPACE: Stroke = Stroke {
    vk: VK_BACK,
    shift: false,
    ctrl: false,
};

/// The letters of `word`, with Shift on the uppercase ones
pub fn letters(word: &str) -> Vec<Stroke> {
    word.chars().map(Stroke::letter).collect()
}

/// The outcome of one run
pub type RunOutcome = Result<(), String>;

/// A diagnostic line: `[TSF-HOST] diag` and `key=value` pairs. Whitespace in
/// a value becomes `_` so that each pair stays one word.
pub fn diag_line(pairs: &[(&str, String)]) -> String {
    let mut line = String::from("[TSF-HOST] diag");
    for (key, value) in pairs {
        let value: String = value
            .chars()
            .map(|c| if c.is_whitespace() { '_' } else { c })
            .collect();
        line.push_str(&format!(" {key}={value}"));
    }
    line
}

/// Which text service owns the foreground key sink of the thread
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForegroundSink {
    /// The Sekka TIP
    Sekka,
    /// Another text service (its CLSID)
    Other(String),
    /// No text service has the foreground key sink
    Nothing,
}

/// The diagnostic line after a failed run: whether the server process is
/// alive, whether the host's own Hello on the same endpoint got through
/// (and the server's notice, if any), and whose key sink is in front
pub fn failure_diag_line(
    server_alive: bool,
    hello: &Result<Option<String>, String>,
    foreground: &Result<ForegroundSink, String>,
) -> String {
    let alive = if server_alive { "yes" } else { "no" };
    let hello = match hello {
        Ok(None) => "ok".to_string(),
        Ok(Some(notice)) => format!("notice:{notice}"),
        Err(e) => format!("fail:{e}"),
    };
    let foreground = match foreground {
        Ok(ForegroundSink::Sekka) => "sekka".to_string(),
        Ok(ForegroundSink::Other(clsid)) => format!("other:{clsid}"),
        Ok(ForegroundSink::Nothing) => "none".to_string(),
        Err(e) => format!("fail:{e}"),
    };
    diag_line(&[
        ("server_alive", alive.to_string()),
        ("hello", hello),
        ("foreground_sink", foreground),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_perf_words_are_twenty_ascii_words() {
        assert_eq!(WORDS.len(), 20);
        for word in WORDS {
            assert!(word.chars().all(|c| c.is_ascii_alphabetic()), "{word}");
            let strokes = letters(word);
            assert_eq!(strokes.len(), word.len());
            assert!(strokes.iter().all(|s| !s.ctrl));
        }
        let names: Vec<String> = letters("OkonaU").into_iter().map(Stroke::name).collect();
        assert_eq!(names, ["Shift-O", "k", "o", "n", "a", "Shift-U"]);
        assert_eq!(CTRL_J.name(), "Ctrl-J");
        assert_eq!(ENTER.name(), "Enter");
        assert_eq!(BACKSPACE.name(), "BackSpace");
    }

    #[test]
    fn diag_line_keeps_each_pair_one_word() {
        assert_eq!(
            diag_line(&[("a", "1".to_string()), ("b", "two words\there".to_string())]),
            "[TSF-HOST] diag a=1 b=two_words_here"
        );
        assert_eq!(diag_line(&[]), "[TSF-HOST] diag");
    }

    #[test]
    fn diag_line_after_a_failure() {
        assert_eq!(
            failure_diag_line(true, &Ok(None), &Ok(ForegroundSink::Sekka)),
            "[TSF-HOST] diag server_alive=yes hello=ok foreground_sink=sekka"
        );
        assert_eq!(
            failure_diag_line(
                false,
                &Err("pipe busy".to_string()),
                &Ok(ForegroundSink::Other("{0000}".to_string()))
            ),
            "[TSF-HOST] diag server_alive=no hello=fail:pipe_busy foreground_sink=other:{0000}"
        );
        assert_eq!(
            failure_diag_line(
                true,
                &Ok(Some("no dictionary".to_string())),
                &Ok(ForegroundSink::Nothing)
            ),
            "[TSF-HOST] diag server_alive=yes hello=notice:no_dictionary foreground_sink=none"
        );
        assert_eq!(
            failure_diag_line(true, &Ok(None), &Err("E_FAIL".to_string())),
            "[TSF-HOST] diag server_alive=yes hello=ok foreground_sink=fail:E_FAIL"
        );
    }
}
