// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The settings file through the server: the trigger keys, SandS, sticky
//! shift, the selection keys, the hint key and the dictionary path, over an
//! in-process connection everywhere and over the real pipe of a
//! `sekka-server.exe` started with `--settings` on Windows
//!
//! The expectations are libsekka's docs/usage.md (the chapters on
//! SandS and sticky shift and on the hint) and the end-to-end tests that type the same keys on Linux
//! (`e2e/test_sands_sticky.py`, `e2e/test_config_trigger_key.py`). What a key
//! does is libsekka's; the server only hands it the settings, and always turns
//! a forward asked for by a key release (a SandS Space tapped alone) into a
//! commit of its character, which a TSF text service can deliver.

mod common;

use common::{
    backspace, ctrl_j, ctrl_o, digit, enter, hello, key, keys, letter, release, semicolon, space,
    tab, typing, Fixture, CALL_TIMEOUT, KOU,
};
use sekka_protocol::{
    KeyInput, Output, PreeditState, Request, Response, Transport, Verdict, PROTOCOL_VERSION,
};
use sekka_server::Server;

type Connect<'a> = &'a mut dyn FnMut() -> Box<dyn Transport>;

/// A new connection that has said hello, with no notice
fn open(connect: Connect<'_>) -> Box<dyn Transport> {
    let mut conn = connect();
    hello(conn.as_mut());
    conn
}

/// A new connection that has said hello, and the notice of its `Hello`
fn open_with_notice(connect: Connect<'_>) -> (Box<dyn Transport>, Option<String>) {
    let mut conn = connect();
    let response = conn
        .call(
            &Request::Hello {
                version: PROTOCOL_VERSION,
            },
            CALL_TIMEOUT,
        )
        .expect("Hello is answered");
    let Response::Hello { version, notice } = response else {
        panic!("{response:?}");
    };
    assert_eq!(version, PROTOCOL_VERSION);
    (conn, notice)
}

/// The keys that type `text` and then press `trigger`
fn converted_with(text: &str, trigger: KeyInput) -> Vec<KeyInput> {
    [typing(text), vec![trigger]].concat()
}

/// What the server foretells for `key`, changing nothing
fn verdict(conn: &mut dyn Transport, key: KeyInput) -> Verdict {
    match conn.call(&Request::TestKey(key), CALL_TIMEOUT) {
        Ok(Response::Verdict(verdict)) => verdict,
        other => panic!("TestKey {key:?}: {other:?}"),
    }
}

/// Checks that an output committed and let through nothing
fn assert_nothing_out(output: &Output, what: &str) {
    assert_eq!(output.commit, "", "{what}: commits nothing");
    assert!(!output.forward, "{what}: forwards nothing");
}

/// `TriggerKey: ["Control+o"]`: `Kanji` + Ctrl-O converts, Ctrl-J does not
fn trigger_key(connect: Connect<'_>) {
    let mut conn = open(connect);
    let staged = keys(conn.as_mut(), &converted_with("Kanji", ctrl_o()));
    assert_eq!(staged.preedit, "漢字", "Kanji + Ctrl-O");
    assert_eq!(staged.state, PreeditState::Converted);

    let mut conn = open(connect);
    let not_converted = keys(conn.as_mut(), &converted_with("Kanji", ctrl_j()));
    assert_ne!(
        not_converted.preedit, "漢字",
        "Ctrl-J is no trigger key now"
    );
    assert_ne!(not_converted.state, PreeditState::Converted);
}

/// E1: an empty set of trigger keys, or one with no key that can be read, is
/// invalid: Ctrl-J (the default) converts and `Hello` tells `TriggerKey`
fn e1_no_trigger_key(connect: Connect<'_>) {
    let (mut conn, notice) = open_with_notice(connect);
    let notice = notice.expect("the invalid TriggerKey is told");
    assert!(notice.contains("TriggerKey"), "{notice}");
    assert!(notice.contains("config.json"), "{notice}");
    assert!(!notice.contains('\n'), "{notice}");
    let staged = keys(conn.as_mut(), &converted_with("Kanji", ctrl_j()));
    assert_eq!(staged.preedit, "漢字", "Kanji + Ctrl-J, the default");
}

/// E2: every key of the set converts
fn e2_two_trigger_keys(connect: Connect<'_>) {
    for trigger in [ctrl_j(), ctrl_o()] {
        let mut conn = open(connect);
        let staged = keys(conn.as_mut(), &converted_with("Kanji", trigger));
        assert_eq!(staged.preedit, "漢字", "Kanji + {trigger:?}");
    }
}

/// E2 and E8: the sticky shift key equal to the hint key (`;`) is sticky
/// shift: `Kandou;aida` is `KandouAida`, not a hint
fn e2_sticky_over_hint(connect: Connect<'_>) {
    let mut conn = open(connect);
    let typed = keys(conn.as_mut(), &typing("Kandou;aida"));
    assert_eq!(typed.preedit, "KandouAida", "; is sticky shift, not a hint");
    let staged = key(conn.as_mut(), ctrl_j());
    assert_ne!(staged.preedit, "間道", "no hint narrowing");
}

/// E2: a trigger key that is also a selection key (`f` with the default
/// `asdfjkl`) stays the trigger key while the window is open (libsekka's
/// order, as fcitx5-sekka has it): it pages on, and picks nothing
fn e2_trigger_and_selection_key(connect: Connect<'_>) {
    let f = letter('f');
    let mut conn = open(connect);
    let staged = keys(conn.as_mut(), &[typing("Kou"), vec![f]].concat());
    assert_eq!(staged.preedit, KOU[0], "Kou + f converts");
    key(conn.as_mut(), release(f));
    let opened = key(conn.as_mut(), f);
    key(conn.as_mut(), release(f));
    let first = opened.candidates.expect("a second f opens the window");
    assert_eq!((first.page, first.first_index), (0, 0));
    let paged = key(conn.as_mut(), f);
    assert_nothing_out(&paged, "f in the window");
    let next = paged.candidates.expect("the window stays open");
    assert_eq!(
        (next.page, next.first_index),
        (1, 7),
        "f pages on: {next:?}"
    );
    assert_eq!(paged.preedit, KOU[7]);
    // The other selection keys still pick.
    let picked = key(conn.as_mut(), letter('s'));
    assert_eq!(
        picked.commit, KOU[8],
        "s picks the second candidate of page 2"
    );
}

/// E6 and SC2: SandS on
fn e6_sands(connect: Connect<'_>) {
    // Space held, k, Space released, anji, Ctrl-J: 漢字.
    let mut conn = open(connect);
    let held = key(conn.as_mut(), space());
    assert!(held.eaten, "the press of Space is held");
    assert_nothing_out(&held, "Space pressed");
    keys(conn.as_mut(), &typing("k"));
    let released = key(conn.as_mut(), release(space()));
    assert_nothing_out(&released, "Space released after k");
    assert_eq!(released.preedit, "K");
    let staged = keys(conn.as_mut(), &converted_with("anji", ctrl_j()));
    assert_eq!(staged.preedit, "漢字", "Space+k anji Ctrl-J");

    // Space tapped alone: its release is eaten and commits one space.
    let mut conn = open(connect);
    key(conn.as_mut(), space());
    assert_eq!(verdict(conn.as_mut(), release(space())), Verdict::Eat);
    let tapped = key(conn.as_mut(), release(space()));
    assert!(tapped.eaten, "the release of the tap is eaten");
    assert!(
        !tapped.forward,
        "nothing to forward: the space is committed"
    );
    assert_eq!(tapped.commit, " ");
    assert_eq!(tapped.preedit, "");

    // Held down (auto-repeat): still one space.
    let mut commits = String::new();
    for _ in 0..3 {
        let repeat = key(conn.as_mut(), space());
        assert!(!repeat.forward);
        commits.push_str(&repeat.commit);
    }
    let released = key(conn.as_mut(), release(space()));
    assert!(!released.forward);
    commits.push_str(&released.commit);
    assert_eq!(commits, " ", "one space for a held Space");

    // Space held while Enter, a digit or a symbol is typed: no space.
    for (what, other) in [("Enter", enter()), ("1", digit('1')), (";", semicolon())] {
        let mut conn = open(connect);
        key(conn.as_mut(), space());
        key(conn.as_mut(), other);
        key(conn.as_mut(), release(other));
        let released = key(conn.as_mut(), release(space()));
        assert!(
            !released.commit.contains(' '),
            "Space+{what}: no space on release: {released:?}"
        );
        assert!(!released.forward, "Space+{what}: nothing forwarded");
    }

    // A tap with a preedit: libsekka commits it, then the space.
    let mut conn = open(connect);
    keys(conn.as_mut(), &typing("ka"));
    let pressed = key(conn.as_mut(), space());
    assert_nothing_out(&pressed, "Space pressed after ka");
    let tapped = key(conn.as_mut(), release(space()));
    assert!(tapped.eaten && !tapped.forward, "{tapped:?}");
    assert!(tapped.commit.ends_with(' '), "{tapped:?}");
    assert_eq!(tapped.commit.matches(' ').count(), 1, "{tapped:?}");
    assert!(
        tapped.commit.len() > 1,
        "the preedit goes first: {tapped:?}"
    );
    assert_eq!(tapped.preedit, "");

    // A forward asked for by a press is still a forward: Tab with a preedit.
    let mut conn = open(connect);
    keys(conn.as_mut(), &typing("ka"));
    assert_eq!(verdict(conn.as_mut(), tab()), Verdict::CommitThenForward);
    let tabbed = key(conn.as_mut(), tab());
    assert!(
        tabbed.eaten && tabbed.forward,
        "Tab commits, then goes on: {tabbed:?}"
    );
    assert!(!tabbed.commit.is_empty());
    // Enter with a preedit, likewise
    let mut conn = open(connect);
    keys(conn.as_mut(), &typing("ka"));
    let entered = key(conn.as_mut(), enter());
    assert!(entered.eaten && entered.forward, "{entered:?}");
    assert!(!entered.commit.is_empty());
}

/// E8 and SC3: `StickyShiftKey: ";"`
fn e8_sticky_shift(connect: Connect<'_>) {
    // ; kanji Ctrl-J: 漢字
    let mut conn = open(connect);
    let staged = keys(conn.as_mut(), &converted_with(";kanji", ctrl_j()));
    assert_eq!(staged.preedit, "漢字", "; kanji Ctrl-J");

    // ; ; puts one ; in (N8), as on Linux: the second ; is the character
    // itself, and Enter commits it.
    let mut conn = open(connect);
    let first = key(conn.as_mut(), semicolon());
    assert!(first.eaten);
    assert_nothing_out(&first, "the first ;");
    key(conn.as_mut(), release(semicolon()));
    let second = key(conn.as_mut(), semicolon());
    key(conn.as_mut(), release(semicolon()));
    assert_nothing_out(&second, "the second ;");
    assert_eq!(second.preedit, ";", "; ; is one ;");
    let entered = key(conn.as_mut(), enter());
    assert_eq!(entered.commit, ";", "Enter puts the one ; in the text");

    // BackSpace right after ; cancels the sticky shift alone.
    let mut conn = open(connect);
    keys(conn.as_mut(), &typing("ka"));
    key(conn.as_mut(), semicolon());
    key(conn.as_mut(), release(semicolon()));
    let cancelled = key(conn.as_mut(), backspace());
    assert!(cancelled.eaten, "BackSpace after ; is eaten");
    assert_nothing_out(&cancelled, "BackSpace after ;");
    assert_eq!(cancelled.preedit, "ka", "nothing typed is deleted");
    let next = keys(conn.as_mut(), &typing("k"));
    assert_eq!(next.preedit, "kak", "the next letter is not shifted");
}

/// `SelectionKeys: "1234567890"`: ten candidates a page, digit labels
fn selection_digits(connect: Connect<'_>) {
    let mut conn = open(connect);
    keys(conn.as_mut(), &converted_with("Kou", ctrl_j()));
    let opened = key(conn.as_mut(), ctrl_j());
    let page = opened.candidates.expect("the window opens");
    assert_eq!(page.candidates, KOU[..10]);
    let labels = "1234567890"
        .chars()
        .map(|c| format!("{c}. "))
        .collect::<Vec<_>>();
    assert_eq!(page.labels, labels);
    assert_eq!(page.page_count, 2);
    let picked = key(conn.as_mut(), digit('2'));
    assert_eq!(picked.commit, KOU[1], "2 picks the second candidate");
    assert!(!picked.forward);
    assert_eq!(picked.candidates, None);
}

/// `SelectionKeys: "asdfjkl;"`: eight candidates a page, `;` labels the
/// eighth and picks it in the window; outside the window `;` is the hint key
/// as before. With `StickyShiftKey: "semicolon"` as well, `;` still picks in
/// the window.
fn selection_with_a_symbol(connect: Connect<'_>) {
    let mut conn = open(connect);
    keys(conn.as_mut(), &converted_with("Kou", ctrl_j()));
    let opened = key(conn.as_mut(), ctrl_j());
    let page = opened.candidates.expect("the window opens");
    assert_eq!(page.candidates, KOU[..8]);
    let labels = "asdfjkl;"
        .chars()
        .map(|c| format!("{c}. "))
        .collect::<Vec<_>>();
    assert_eq!(page.labels, labels);
    let picked = key(conn.as_mut(), semicolon());
    assert_eq!(picked.commit, KOU[7], "; picks the eighth candidate");
    assert!(picked.eaten);
    assert!(!picked.forward);
    assert_eq!(picked.candidates, None);
    key(conn.as_mut(), release(semicolon()));
}

/// `HintKey: ""`: no hint narrowing; `;` is an ordinary character
fn hint_off(connect: Connect<'_>) {
    let mut conn = open(connect);
    let typed = keys(conn.as_mut(), &typing("Kandou;aida"));
    let staged = key(conn.as_mut(), ctrl_j());
    assert_ne!(staged.preedit, "間道", "no narrowing: {typed:?} {staged:?}");
    let window = key(conn.as_mut(), ctrl_j());
    if let Some(page) = window.candidates {
        assert_ne!(page.candidates, ["間道"], "no narrowing");
    }
}

/// The settings the server finds when it starts: Ctrl-O converts, with the
/// master dictionary of `DictionaryPath`
fn started_with_settings(connect: Connect<'_>) {
    let mut conn = open(connect);
    let staged = keys(conn.as_mut(), &converted_with("Kanji", ctrl_o()));
    assert_eq!(
        staged.preedit, "漢字",
        "Kanji + Ctrl-O, DictionaryPath's 漢字"
    );
}

/// The defaults, for a server that found no settings file
fn started_with_defaults(connect: Connect<'_>) {
    let mut conn = open(connect);
    let staged = keys(conn.as_mut(), &converted_with("Kanji", ctrl_j()));
    assert_eq!(staged.preedit, "漢字");
}

/// Writes `settings` as the fixture's settings file, then runs `body` on a
/// server started on the fixture
fn in_process(name: &str, settings: &str, body: fn(Connect<'_>)) {
    let fixture = Fixture::new(name);
    fixture.write_settings(settings);
    let server = Server::start(fixture.config());
    body(&mut || Box::new(server.connect_in_process()) as Box<dyn Transport>);
    server.shutdown();
}

const TRIGGER_CTRL_O: &str = r#"{"TriggerKey": ["Control+o"]}"#;
const TRIGGER_EMPTY: &str = r#"{"TriggerKey": []}"#;
const TRIGGER_UNREADABLE: &str = r#"{"TriggerKey": ["Control+"]}"#;
const TRIGGER_TWO: &str = r#"{"TriggerKey": ["Control+j", "Control+o"]}"#;
const STICKY_AND_HINT: &str = r#"{"StickyShiftKey": "semicolon", "HintKey": "semicolon"}"#;
const TRIGGER_F: &str = r#"{"TriggerKey": ["Control+j", "f"]}"#;
const SANDS: &str = r#"{"SandS": true}"#;
const STICKY: &str = r#"{"StickyShiftKey": ";"}"#;
const DIGITS: &str = r#"{"SelectionKeys": "1234567890"}"#;
const NO_HINT: &str = r#"{"HintKey": ""}"#;
const SYMBOL_SELECTION: &str = r#"{"SelectionKeys": "asdfjkl;"}"#;
const SYMBOL_SELECTION_AND_STICKY: &str =
    r#"{"SelectionKeys": "asdfjkl;", "StickyShiftKey": "semicolon"}"#;

#[test]
fn trigger_key_in_process() {
    in_process("trigger-in-process", TRIGGER_CTRL_O, trigger_key);
}

#[test]
fn e1_empty_trigger_keys_in_process() {
    in_process("e1-empty-in-process", TRIGGER_EMPTY, e1_no_trigger_key);
}

#[test]
fn e1_unreadable_trigger_keys_in_process() {
    in_process(
        "e1-unreadable-in-process",
        TRIGGER_UNREADABLE,
        e1_no_trigger_key,
    );
}

#[test]
fn e2_two_trigger_keys_in_process() {
    in_process("e2-two-in-process", TRIGGER_TWO, e2_two_trigger_keys);
}

#[test]
fn e2_sticky_over_hint_in_process() {
    in_process(
        "e2-sticky-hint-in-process",
        STICKY_AND_HINT,
        e2_sticky_over_hint,
    );
}

#[test]
fn e2_trigger_and_selection_key_in_process() {
    in_process(
        "e2-trigger-selection-in-process",
        TRIGGER_F,
        e2_trigger_and_selection_key,
    );
}

#[test]
fn e6_sands_in_process() {
    in_process("e6-in-process", SANDS, e6_sands);
}

#[test]
fn e8_sticky_shift_in_process() {
    in_process("e8-in-process", STICKY, e8_sticky_shift);
}

#[test]
fn e8_sticky_over_the_default_hint_key_in_process() {
    // The default hint key is `;` as well.
    in_process("e8-hint-in-process", STICKY, e2_sticky_over_hint);
}

#[test]
fn selection_digits_in_process() {
    in_process("selection-in-process", DIGITS, selection_digits);
}

#[test]
fn selection_with_a_symbol_in_process() {
    in_process(
        "selection-symbol-in-process",
        SYMBOL_SELECTION,
        selection_with_a_symbol,
    );
}

#[test]
fn selection_with_a_symbol_and_sticky_in_process() {
    in_process(
        "selection-symbol-sticky-in-process",
        SYMBOL_SELECTION_AND_STICKY,
        selection_with_a_symbol,
    );
}

#[test]
fn hint_off_in_process() {
    in_process("hint-off-in-process", NO_HINT, hint_off);
}

/// The settings of `start_`: Ctrl-O, and the fixture's master dictionary
fn start_settings(fixture: &Fixture) -> sekka_config::Settings {
    sekka_config::Settings {
        dictionary_path: fixture.master_dict().to_str().unwrap().to_string(),
        trigger_keys: vec!["Control+o".to_string()],
        ..sekka_config::Settings::default()
    }
}

/// E15 (the server's part): settings saved while no server runs are read by
/// the next server; `DictionaryPath` is the master dictionary when the
/// command line names none
#[test]
fn start_reads_the_settings_saved_before_in_process() {
    let fixture = Fixture::new("start-in-process");
    let without_master = || sekka_server::ServerConfig {
        master_dict: None,
        ..fixture.config()
    };

    // No settings file yet: the defaults (and the fixture's dictionary).
    let server = Server::start(fixture.config());
    started_with_defaults(&mut || Box::new(server.connect_in_process()) as Box<dyn Transport>);
    server.shutdown();

    // Saved while no server runs, then read by the next one.
    sekka_config::save(&fixture.settings(), &start_settings(&fixture)).unwrap();
    let server = Server::start(without_master());
    started_with_settings(&mut || Box::new(server.connect_in_process()) as Box<dyn Transport>);
    server.shutdown();
}

#[cfg(windows)]
mod pipe {
    use super::*;
    use common::RunningServer;

    fn over_the_pipe(name: &str, settings: &str, body: fn(Connect<'_>)) {
        let fixture = Fixture::new(name);
        fixture.write_settings(settings);
        let server = RunningServer::start(&fixture, name);
        body(&mut || Box::new(server.connect()) as Box<dyn Transport>);
    }

    #[test]
    fn trigger_key_over_the_pipe() {
        over_the_pipe("trigger-pipe", TRIGGER_CTRL_O, trigger_key);
    }

    #[test]
    fn e1_empty_trigger_keys_over_the_pipe() {
        over_the_pipe("e1-empty-pipe", TRIGGER_EMPTY, e1_no_trigger_key);
    }

    #[test]
    fn e1_unreadable_trigger_keys_over_the_pipe() {
        over_the_pipe("e1-unreadable-pipe", TRIGGER_UNREADABLE, e1_no_trigger_key);
    }

    #[test]
    fn e2_two_trigger_keys_over_the_pipe() {
        over_the_pipe("e2-two-pipe", TRIGGER_TWO, e2_two_trigger_keys);
    }

    #[test]
    fn e2_sticky_over_hint_over_the_pipe() {
        over_the_pipe("e2-sticky-hint-pipe", STICKY_AND_HINT, e2_sticky_over_hint);
    }

    #[test]
    fn e2_trigger_and_selection_key_over_the_pipe() {
        over_the_pipe(
            "e2-trigger-selection-pipe",
            TRIGGER_F,
            e2_trigger_and_selection_key,
        );
    }

    #[test]
    fn e6_sands_over_the_pipe() {
        over_the_pipe("e6-pipe", SANDS, e6_sands);
    }

    #[test]
    fn e8_sticky_shift_over_the_pipe() {
        over_the_pipe("e8-pipe", STICKY, e8_sticky_shift);
    }

    #[test]
    fn selection_digits_over_the_pipe() {
        over_the_pipe("selection-pipe", DIGITS, selection_digits);
    }

    #[test]
    fn selection_with_a_symbol_over_the_pipe() {
        over_the_pipe(
            "selection-symbol-pipe",
            SYMBOL_SELECTION_AND_STICKY,
            selection_with_a_symbol,
        );
    }

    #[test]
    fn hint_off_over_the_pipe() {
        over_the_pipe("hint-off-pipe", NO_HINT, hint_off);
    }

    #[test]
    fn start_reads_the_settings_saved_before_over_the_pipe() {
        let name = "start-pipe";
        let fixture = Fixture::new(name);
        {
            let server = RunningServer::start(&fixture, name);
            started_with_defaults(&mut || Box::new(server.connect()) as Box<dyn Transport>);
        }
        sekka_config::save(&fixture.settings(), &start_settings(&fixture)).unwrap();
        let server = RunningServer::start_without_master_dict(&fixture, name);
        started_with_settings(&mut || Box::new(server.connect()) as Box<dyn Transport>);
    }
}
