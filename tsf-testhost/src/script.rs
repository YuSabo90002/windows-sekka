// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the test host types and how it reports, on any platform
//!
//! The Windows part only sends these strokes through TSF and reads the
//! document back; what is typed, what is expected and the `[TSF-HOST]` lines
//! live here so they are checked on Linux too.

/// How many times one invocation types the script through `ITfKeystrokeMgr`
pub const RUNS: u32 = 5;

/// How many times one invocation types the script with `SendInput` through
/// the message loop
pub const SENDINPUT_RUNS: u32 = 3;

/// The word the script leaves in the document
pub const EXPECTED: &str = "漢字";

const VK_RETURN: u16 = 0x0D;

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

    /// Whether this is Enter
    pub fn is_enter(self) -> bool {
        self.vk == VK_RETURN
    }

    /// A short name for a report line
    pub fn name(self) -> String {
        let key = match self.vk {
            VK_RETURN => "Enter".to_string(),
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

/// The letters of `word`, with Shift on the uppercase ones
pub fn letters(word: &str) -> Vec<Stroke> {
    word.chars().map(Stroke::letter).collect()
}

/// `word` + Ctrl-J (the preedit is converted), then Enter (the conversion
/// is committed and Enter goes on to the application)
pub fn conversion(word: &str) -> Vec<Stroke> {
    let mut strokes = letters(word);
    strokes.push(CTRL_J);
    strokes.push(ENTER);
    strokes
}

/// `Kanji` + Ctrl-J (the preedit becomes 漢字), then Enter (漢字 is committed
/// and Enter goes on to the application)
pub fn script() -> Vec<Stroke> {
    conversion("Kanji")
}

/// The lParam of a WM_KEYDOWN / WM_KEYUP for `scan_code`: a repeat count of
/// 1, the scan code, and for a release the previous-state and transition bits
pub fn key_lparam(scan_code: u32, is_release: bool) -> isize {
    let mut lparam: u32 = 1 | ((scan_code & 0xFF) << 16);
    if is_release {
        lparam |= (1 << 30) | (1 << 31);
    }
    // The bits are those of a 32-bit LPARAM; it is sign-extended like Windows does.
    lparam as i32 as isize
}

/// The outcome of one run
pub type RunOutcome = Result<(), String>;

/// The report line of run `n` (counted from 1)
pub fn run_line(n: u32, outcome: &RunOutcome) -> String {
    match outcome {
        Ok(()) => format!("[TSF-HOST] run {n}: ok"),
        Err(reason) => format!("[TSF-HOST] run {n}: fail {reason}"),
    }
}

/// The report line of SendInput run `n` (counted from 1)
pub fn sendinput_line(n: u32, outcome: &RunOutcome) -> String {
    match outcome {
        Ok(()) => format!("[TSF-HOST] sendinput {n}: ok"),
        Err(reason) => format!("[TSF-HOST] sendinput {n}: fail {reason}"),
    }
}

/// The last report line: the runs through `ITfKeystrokeMgr` and the runs
/// through `SendInput` are counted together
pub fn summary_line(runs: &[RunOutcome], sendinputs: &[RunOutcome]) -> String {
    let all = || runs.iter().chain(sendinputs);
    let ok = all().filter(|o| o.is_ok()).count();
    let fail = all().count() - ok;
    format!("[TSF-HOST] summary ok={ok} fail={fail}")
}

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

/// The diagnostic line taken while a real Ctrl (SendInput) is held: what
/// `GetKeyState`, `GetKeyboardState` and `GetAsyncKeyState` say of VK_CONTROL
pub fn ctrl_state_diag_line(key_state: i16, keyboard_state: u8, async_key_state: i16) -> String {
    diag_line(&[
        ("when", "ctrl-held".to_string()),
        ("GetKeyState", format!("{:#06x}", key_state as u16)),
        ("GetKeyboardState", format!("{keyboard_state:#04x}")),
        (
            "GetAsyncKeyState",
            format!("{:#06x}", async_key_state as u16),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_types_kanji_then_ctrl_j_then_enter() {
        let names: Vec<String> = script().into_iter().map(Stroke::name).collect();
        assert_eq!(names, ["Shift-K", "a", "n", "j", "i", "Ctrl-J", "Enter"]);
        assert!(script().last().is_some_and(|s| s.is_enter()));
    }

    #[test]
    fn the_perf_words_are_twenty_ascii_words_converted_with_ctrl_j() {
        assert_eq!(WORDS.len(), 20);
        for word in WORDS {
            assert!(word.chars().all(|c| c.is_ascii_alphabetic()), "{word}");
            let strokes = conversion(word);
            assert_eq!(strokes.len(), word.len() + 2);
            assert_eq!(strokes[word.len()], CTRL_J);
            assert!(strokes[word.len() + 1].is_enter());
        }
        let names: Vec<String> = conversion("OkonaU").into_iter().map(Stroke::name).collect();
        assert_eq!(
            names,
            ["Shift-O", "k", "o", "n", "a", "Shift-U", "Ctrl-J", "Enter"]
        );
    }

    #[test]
    fn lparam_carries_the_scan_code_and_the_release_bits() {
        assert_eq!(key_lparam(0x24, false), 0x0024_0001);
        assert_eq!(key_lparam(0x24, true), 0xC024_0001_u32 as i32 as isize);
        assert_eq!(key_lparam(0x1FF, false), 0x00FF_0001);
    }

    #[test]
    fn report_lines() {
        let outcomes = vec![Ok(()), Err("no composition".to_string()), Ok(())];
        assert_eq!(run_line(1, &outcomes[0]), "[TSF-HOST] run 1: ok");
        assert_eq!(
            run_line(2, &outcomes[1]),
            "[TSF-HOST] run 2: fail no composition"
        );
        assert_eq!(
            summary_line(&outcomes, &[]),
            "[TSF-HOST] summary ok=2 fail=1"
        );
        assert_eq!(summary_line(&[], &[]), "[TSF-HOST] summary ok=0 fail=0");
    }

    #[test]
    fn sendinput_lines_are_counted_in_the_summary() {
        let runs = vec![Ok(()), Ok(())];
        let sendinputs = vec![
            Err("environment: SendInput inserted 0 of 4".to_string()),
            Ok(()),
        ];
        assert_eq!(
            sendinput_line(2, &sendinputs[1]),
            "[TSF-HOST] sendinput 2: ok"
        );
        assert_eq!(
            sendinput_line(1, &sendinputs[0]),
            "[TSF-HOST] sendinput 1: fail environment: SendInput inserted 0 of 4"
        );
        assert_eq!(
            summary_line(&runs, &sendinputs),
            "[TSF-HOST] summary ok=3 fail=1"
        );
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

    #[test]
    fn diag_line_of_the_ctrl_state() {
        assert_eq!(
            ctrl_state_diag_line(-128, 0x80, i16::MIN),
            "[TSF-HOST] diag when=ctrl-held GetKeyState=0xff80 GetKeyboardState=0x80 GetAsyncKeyState=0x8000"
        );
        assert_eq!(
            ctrl_state_diag_line(0, 0, 0),
            "[TSF-HOST] diag when=ctrl-held GetKeyState=0x0000 GetKeyboardState=0x00 GetAsyncKeyState=0x0000"
        );
    }
}
