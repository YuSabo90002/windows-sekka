// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading the settings file again (`Request::ReloadSettings`, protocol
//! version 4) through the server, over in-process connections everywhere and
//! over the real pipe of a `sekka-server.exe` started with `--settings` on
//! Windows
//!
//! Each test writes the settings file, sends `ReloadSettings` on one
//! connection (as the settings dialog does), and types on connections that
//! were open before the reload (as the TIPs of running applications are). The
//! expectations are fcitx5-sekka's `reloadConfig`: the new settings apply from
//! the next key, the preedit stays, and a held Space and a pending sticky
//! shift are dropped (libsekka's setting functions). A dictionary whose place
//! changes is opened off the owner thread; one that cannot be opened leaves
//! the dictionary in use, and the problem is told once per connection.

mod common;

use common::{
    ctrl_j, ctrl_o, hello, key, keys, letter, release, reload, semicolon, space, typing, Fixture,
    CALL_TIMEOUT, KOU,
};
use sekka::dictionary::dict_format::write_dict;
use sekka::dictionary::DictEntry;
use sekka_protocol::{
    CandidateLayout, KeyInput, Output, PreeditState, Request, Response, Transport, PROTOCOL_VERSION,
};
use sekka_server::{Server, ServerConfig};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

type Connect<'a> = &'a mut dyn FnMut() -> Box<dyn Transport>;

/// The TIP's time limit of one key (`KEY_BUDGET` in `tip/src/client.rs`)
const KEY_BUDGET: Duration = Duration::from_millis(100);

/// The labels of a full page with the default selection keys `asdfjkl`
const LABELS: [&str; 7] = ["a. ", "s. ", "d. ", "f. ", "j. ", "k. ", "l. "];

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

/// Commits what is pending and empties the preedit; returns the output
fn reset(conn: &mut dyn Transport) -> Output {
    match conn.call(&Request::Reset, CALL_TIMEOUT) {
        Ok(Response::Output(output)) => output,
        other => panic!("Reset: {other:?}"),
    }
}

/// Writes `json` as the settings file and has the server read it again,
/// through `dialog`; returns the notice of `Reloaded`
fn save_and_reload(fixture: &Fixture, dialog: &mut dyn Transport, json: &str) -> Option<String> {
    fixture.write_settings(json);
    reload(dialog)
}

/// Saves `settings` as the settings file and has the server read it again,
/// through `dialog`; returns the notice of `Reloaded`
fn save_settings_and_reload(
    fixture: &Fixture,
    dialog: &mut dyn Transport,
    settings: &sekka_config::Settings,
) -> Option<String> {
    sekka_config::save(&fixture.settings(), settings).expect("save the settings");
    reload(dialog)
}

/// SC1 and SC4: each setting written and read again applies from the next
/// key of a connection that was open before
fn reload_settings_apply_to_open_connections(fixture: &Fixture, connect: Connect<'_>) {
    let mut dialog = open(connect);
    let mut tip = open(connect);
    let staged = keys(tip.as_mut(), &converted_with("Kanji", ctrl_j()));
    assert_eq!(staged.preedit, "漢字", "Ctrl-J before the reload");
    reset(tip.as_mut());

    // TriggerKey: Ctrl-O converts, Ctrl-J does not
    let mut other = open(connect);
    let notice = save_and_reload(fixture, dialog.as_mut(), r#"{"TriggerKey": ["Control+o"]}"#);
    assert_eq!(notice, None);
    let staged = keys(tip.as_mut(), &converted_with("Kanji", ctrl_o()));
    assert_eq!(staged.preedit, "漢字", "Kanji + Ctrl-O after the reload");
    assert_eq!(staged.state, PreeditState::Converted);
    let not_converted = keys(other.as_mut(), &converted_with("Kanji", ctrl_j()));
    assert_ne!(
        not_converted.preedit, "漢字",
        "Ctrl-J is no trigger key now"
    );
    assert_ne!(not_converted.state, PreeditState::Converted);
    reset(tip.as_mut());
    drop(other);

    // SandS: Space tapped alone commits one space
    let notice = save_and_reload(fixture, dialog.as_mut(), r#"{"SandS": true}"#);
    assert_eq!(notice, None);
    let pressed = key(tip.as_mut(), space());
    assert!(pressed.eaten, "the press of Space is held: {pressed:?}");
    assert_eq!(pressed.commit, "");
    let tapped = key(tip.as_mut(), release(space()));
    assert!(tapped.eaten && !tapped.forward, "{tapped:?}");
    assert_eq!(tapped.commit, " ", "Space tapped alone");

    // SelectionKeys: ten candidates a page, digit labels
    let notice = save_and_reload(
        fixture,
        dialog.as_mut(),
        r#"{"SelectionKeys": "1234567890"}"#,
    );
    assert_eq!(notice, None);
    keys(tip.as_mut(), &converted_with("Kou", ctrl_j()));
    let opened = key(tip.as_mut(), ctrl_j());
    let page = opened.candidates.expect("the window opens");
    assert_eq!(page.candidates, KOU[..10]);
    let digits = "1234567890"
        .chars()
        .map(|c| format!("{c}. "))
        .collect::<Vec<_>>();
    assert_eq!(page.labels, digits);
    assert_eq!(page.page_count, 2);
    assert_eq!(page.layout, CandidateLayout::Vertical);
    reset(tip.as_mut());

    // CandidateLayout: the page says Horizontal; the candidates and labels
    // are libsekka's as before
    let notice = save_and_reload(
        fixture,
        dialog.as_mut(),
        r#"{"CandidateLayout": "Horizontal"}"#,
    );
    assert_eq!(notice, None);
    keys(tip.as_mut(), &converted_with("Kou", ctrl_j()));
    let opened = key(tip.as_mut(), ctrl_j());
    let page = opened.candidates.expect("the window opens");
    assert_eq!(page.layout, CandidateLayout::Horizontal);
    assert_eq!(page.candidates, KOU[..7]);
    assert_eq!(page.labels, LABELS.map(String::from));
    reset(tip.as_mut());

    // HintKey: with the default `;` the hint narrows, with "" it does not
    let mut hinted = open(connect);
    keys(hinted.as_mut(), &typing("Kandou;aida"));
    let narrowed = key(hinted.as_mut(), ctrl_j());
    assert_eq!(narrowed.preedit, "間道", "the default hint key narrows");
    let mut plain = open(connect);
    let notice = save_and_reload(fixture, dialog.as_mut(), r#"{"HintKey": ""}"#);
    assert_eq!(notice, None);
    keys(plain.as_mut(), &typing("Kandou;aida"));
    let staged = key(plain.as_mut(), ctrl_j());
    assert_ne!(staged.preedit, "間道", "no narrowing: {staged:?}");
    let window = key(plain.as_mut(), ctrl_j());
    if let Some(page) = window.candidates {
        assert_ne!(page.candidates, ["間道"], "no narrowing");
    }
}

/// E3: a reload in the middle of typing keeps the preedit, and drops a held
/// Space and a pending sticky shift
fn e3_reload_while_typing(fixture: &Fixture, connect: Connect<'_>) {
    let mut dialog = open(connect);

    // The preedit stays: Kan, reload (Ctrl-O), ji, Ctrl-O is 漢字.
    let mut tip = open(connect);
    let typed = keys(tip.as_mut(), &typing("Kan"));
    assert_eq!(typed.preedit, "Kan");
    save_and_reload(fixture, dialog.as_mut(), r#"{"TriggerKey": ["Control+o"]}"#);
    let staged = keys(tip.as_mut(), &converted_with("ji", ctrl_o()));
    assert_eq!(staged.preedit, "漢字", "the preedit Kan stayed: {staged:?}");

    // A held Space is dropped: k after the reload is not shifted, and the
    // release puts no space in.
    save_and_reload(fixture, dialog.as_mut(), r#"{"SandS": true}"#);
    let mut tip = open(connect);
    let held = key(tip.as_mut(), space());
    assert!(held.eaten, "Space is held: {held:?}");
    save_and_reload(fixture, dialog.as_mut(), r#"{"SandS": true}"#);
    let typed = keys(tip.as_mut(), &typing("k"));
    assert_eq!(typed.preedit, "k", "the held Space was dropped");
    let released = key(tip.as_mut(), release(space()));
    assert!(!released.commit.contains(' '), "{released:?}");
    assert!(!released.forward, "{released:?}");

    // A pending sticky shift is dropped: k after the reload is not shifted.
    save_and_reload(
        fixture,
        dialog.as_mut(),
        r#"{"StickyShiftKey": "semicolon"}"#,
    );
    let mut tip = open(connect);
    let pending = key(tip.as_mut(), semicolon());
    assert!(pending.eaten, "; waits to shift: {pending:?}");
    key(tip.as_mut(), release(semicolon()));
    save_and_reload(
        fixture,
        dialog.as_mut(),
        r#"{"StickyShiftKey": "semicolon"}"#,
    );
    let typed = keys(tip.as_mut(), &typing("k"));
    assert_eq!(typed.preedit, "k", "the pending sticky shift was dropped");
}

/// The test's second master dictionary: かんじ is 幹事 alone
fn other_master_dict(fixture: &Fixture) -> PathBuf {
    let path = fixture.master_dict().with_file_name("other-master-dict.db");
    let mut entries = BTreeMap::new();
    entries.insert("かんじ".to_string(), vec![DictEntry::new("幹事")]);
    write_dict(&path, &entries).expect("write the other master dictionary");
    path
}

/// A master dictionary path that cannot be opened
fn missing_master_dict(fixture: &Fixture) -> PathBuf {
    fixture
        .master_dict()
        .with_file_name("missing")
        .join("master-dict.db")
}

/// The settings naming `master` as `DictionaryPath`
fn with_master(master: &std::path::Path) -> sekka_config::Settings {
    sekka_config::Settings {
        dictionary_path: master.to_str().expect("a UTF-8 path").to_string(),
        ..sekka_config::Settings::default()
    }
}

/// Writes the settings an `e4_` server starts with: `DictionaryPath` is the
/// fixture's master dictionary
fn e4_prepare(fixture: &Fixture) {
    sekka_config::save(&fixture.settings(), &with_master(&fixture.master_dict()))
        .expect("save the settings");
}

/// E4: a new `DictionaryPath` that opens converts from the next key after
/// `Reloaded`; one that cannot be opened leaves the dictionary in use, and
/// the problem is told once in `Reloaded` and once in the next output of each
/// connection, and not again while it stays the same
fn e4_dictionary_path(fixture: &Fixture, connect: Connect<'_>) {
    let mut dialog = open(connect);
    let mut tip = open(connect);
    // Staged, never committed: the user dictionary learns nothing of 漢字.
    let staged = keys(tip.as_mut(), &converted_with("Kanji", ctrl_j()));
    assert_eq!(staged.preedit, "漢字", "the first master dictionary");

    let other = other_master_dict(fixture);
    let notice = save_settings_and_reload(fixture, dialog.as_mut(), &with_master(&other));
    assert_eq!(notice, None, "the other dictionary opens");
    let staged = keys(tip.as_mut(), &converted_with("Kanji", ctrl_j()));
    assert_eq!(staged.preedit, "幹事", "the other master dictionary");
    assert_eq!(staged.notice, None);
    reset(tip.as_mut());

    // A path that cannot be opened: the other dictionary stays.
    let mut second_tip = open(connect);
    let missing = missing_master_dict(fixture);
    let notice = save_settings_and_reload(fixture, dialog.as_mut(), &with_master(&missing))
        .expect("Reloaded tells the dictionary that cannot be opened");
    assert!(notice.starts_with("Sekka: "), "{notice}");
    assert!(notice.contains("マスター辞書"), "{notice}");
    assert!(
        notice.contains(missing.to_str().unwrap()),
        "names the path: {notice}"
    );
    assert!(!notice.contains('\n'), "{notice}");
    for conn in [&mut tip, &mut second_tip] {
        let first = key(conn.as_mut(), letter('K'));
        assert_eq!(first.notice.as_deref(), Some(notice.as_str()), "once");
        let second = key(conn.as_mut(), release(letter('K')));
        assert_eq!(second.notice, None, "and not in the output after it");
        let staged = keys(conn.as_mut(), &converted_with("anji", ctrl_j()));
        assert_eq!(staged.preedit, "幹事", "the dictionary in use stays");
        assert_eq!(staged.notice, None);
        reset(conn.as_mut());
    }
    let dialog_output = reset(dialog.as_mut());
    assert_eq!(
        dialog_output.notice.as_deref(),
        Some(notice.as_str()),
        "every connection, the one that asked too"
    );

    // The same again: told no more.
    let again = save_settings_and_reload(fixture, dialog.as_mut(), &with_master(&missing));
    assert_eq!(again, None, "the same problem is not told again");
    let next = key(tip.as_mut(), letter('k'));
    assert_eq!(next.notice, None);
    reset(tip.as_mut());

    // A new connection hears of it in its Hello.
    let (_fresh, hello_notice) = open_with_notice(connect);
    assert_eq!(hello_notice.as_deref(), Some(notice.as_str()));

    // Back to a path that opens: nothing to tell, and the next problem is
    // told again.
    let notice = save_settings_and_reload(fixture, dialog.as_mut(), &with_master(&other));
    assert_eq!(notice, None);
    let next = key(tip.as_mut(), letter('k'));
    assert_eq!(next.notice, None);
    reset(tip.as_mut());
    let (_fresh, hello_notice) = open_with_notice(connect);
    assert_eq!(hello_notice, None, "nothing is wrong now");
}

/// SC5: a hand-written invalid value takes its default and is told once in
/// the next output of every open connection; fixed and broken again, it is
/// told again
fn notice_invalid_values(fixture: &Fixture, connect: Connect<'_>) {
    let mut dialog = open(connect);
    let mut tips = [open(connect), open(connect)];

    // A key that cannot be read: TriggerKey takes Ctrl-J, its default.
    let told = save_and_reload(fixture, dialog.as_mut(), r#"{"TriggerKey": ["Control+"]}"#)
        .expect("the invalid TriggerKey is told");
    assert!(told.starts_with("Sekka: "), "{told}");
    assert!(told.contains("TriggerKey"), "{told}");
    assert!(told.contains("config.json"), "{told}");
    assert!(!told.contains('\n'), "{told}");
    for tip in &mut tips {
        let first = key(tip.as_mut(), letter('K'));
        assert_eq!(first.notice.as_deref(), Some(told.as_str()));
        let rest = keys(tip.as_mut(), &converted_with("anji", ctrl_j()));
        assert_eq!(rest.notice, None, "once only");
        assert_eq!(rest.preedit, "漢字", "Ctrl-J, the default, converts");
        let after = reset(tip.as_mut());
        assert_eq!(after.notice, None);
    }

    // The same again: not told again.
    let again = save_and_reload(fixture, dialog.as_mut(), r#"{"TriggerKey": ["Control+"]}"#);
    assert_eq!(again, None);
    assert_eq!(key(tips[0].as_mut(), letter('k')).notice, None);
    reset(tips[0].as_mut());

    // Fixed: nothing told. Broken the same way again: told once more.
    let fixed = save_and_reload(fixture, dialog.as_mut(), r#"{"TriggerKey": ["Control+j"]}"#);
    assert_eq!(fixed, None);
    assert_eq!(key(tips[0].as_mut(), letter('k')).notice, None);
    reset(tips[0].as_mut());
    let broken = save_and_reload(fixture, dialog.as_mut(), r#"{"TriggerKey": ["Control+"]}"#);
    assert_eq!(broken.as_deref(), Some(told.as_str()), "told again");
    for tip in &mut tips {
        let first = key(tip.as_mut(), letter('k'));
        assert_eq!(first.notice.as_deref(), Some(told.as_str()));
        assert_eq!(key(tip.as_mut(), letter('a')).notice, None);
        reset(tip.as_mut());
    }

    // A choice out of range: SelectionKeys takes asdfjkl, its default.
    let told = save_and_reload(fixture, dialog.as_mut(), r#"{"SelectionKeys": "QWERTY"}"#)
        .expect("the invalid SelectionKeys is told");
    assert!(told.contains("SelectionKeys"), "{told}");
    keys(tips[0].as_mut(), &converted_with("Kou", ctrl_j()));
    let opened = key(tips[0].as_mut(), ctrl_j());
    let page = opened.candidates.expect("the window opens");
    assert_eq!(page.labels, LABELS.map(String::from), "the default labels");
    reset(tips[0].as_mut());

    // Broken JSON: every item takes its default (Ctrl-O no longer converts).
    let valid = save_and_reload(fixture, dialog.as_mut(), r#"{"TriggerKey": ["Control+o"]}"#);
    assert_eq!(valid, None);
    let staged = keys(tips[1].as_mut(), &converted_with("Kanji", ctrl_o()));
    assert_eq!(staged.preedit, "漢字", "Ctrl-O before the file breaks");
    reset(tips[1].as_mut());
    let told = save_and_reload(fixture, dialog.as_mut(), r#"{"TriggerKey": ["Control+o"#)
        .expect("the broken file is told");
    assert!(told.contains("config.json"), "{told}");
    for tip in &mut tips {
        let first = key(tip.as_mut(), letter('K'));
        assert_eq!(first.notice.as_deref(), Some(told.as_str()));
        let rest = keys(tip.as_mut(), &converted_with("anji", ctrl_j()));
        assert_eq!(rest.notice, None);
        assert_eq!(rest.preedit, "漢字", "Ctrl-J, the default, converts");
        reset(tip.as_mut());
    }
    let not_converted = keys(tips[0].as_mut(), &converted_with("Kanji", ctrl_o()));
    assert_ne!(not_converted.preedit, "漢字", "Ctrl-O is default no more");
    reset(tips[0].as_mut());

    // A new connection hears the notice now in effect in its Hello.
    let (_fresh, hello_notice) = open_with_notice(connect);
    assert_eq!(hello_notice.as_deref(), Some(told.as_str()));
}

/// Runs `body` on a server started on the fixture (settings file not yet
/// written)
fn in_process(name: &str, body: fn(&Fixture, Connect<'_>)) {
    let fixture = Fixture::new(name);
    let server = Server::start(fixture.config());
    body(&fixture, &mut || {
        Box::new(server.connect_in_process()) as Box<dyn Transport>
    });
    server.shutdown();
}

/// The config of an `e4_` server: no master dictionary on the command line,
/// so `DictionaryPath` names it
fn e4_config(fixture: &Fixture) -> ServerConfig {
    ServerConfig {
        master_dict: None,
        ..fixture.config()
    }
}

#[test]
fn reload_settings_apply_to_open_connections_in_process() {
    in_process(
        "reload-in-process",
        reload_settings_apply_to_open_connections,
    );
}

#[test]
fn e3_reload_while_typing_in_process() {
    in_process("e3-reload-in-process", e3_reload_while_typing);
}

#[test]
fn e4_dictionary_path_in_process() {
    let fixture = Fixture::new("e4-reload-in-process");
    e4_prepare(&fixture);
    let server = Server::start(e4_config(&fixture));
    e4_dictionary_path(&fixture, &mut || {
        Box::new(server.connect_in_process()) as Box<dyn Transport>
    });
    server.shutdown();
}

/// E4: while a slow disk opens the new dictionary (300ms), another
/// connection's keys are answered within the key's time limit, with the
/// dictionary in use; `Reloaded` comes once the new one is in, and the next
/// key converts with it
#[test]
fn e4_keys_do_not_wait_for_a_dictionary_being_opened_in_process() {
    let open_delay = Duration::from_millis(300);
    let fixture = Fixture::new("e4-slow-in-process");
    e4_prepare(&fixture);
    let server = Server::start(ServerConfig {
        dictionary_open_delay: open_delay,
        ..e4_config(&fixture)
    });
    let mut tip = server.connect_in_process();
    hello(&mut tip);
    let mut dialog = server.connect_in_process();
    hello(&mut dialog);

    let other = other_master_dict(&fixture);
    sekka_config::save(&fixture.settings(), &with_master(&other)).unwrap();
    let done = Arc::new(AtomicBool::new(false));
    let reloading = {
        let done = Arc::clone(&done);
        std::thread::spawn(move || {
            let started = Instant::now();
            let notice = reload(&mut dialog);
            done.store(true, Ordering::SeqCst);
            (notice, started.elapsed())
        })
    };

    // Keys while the dictionary is being opened, each within the budget
    let mut answered_meanwhile = 0;
    let mut last = Output::default();
    for k in converted_with("Kanji", ctrl_j()) {
        let deadline = Instant::now() + KEY_BUDGET;
        let verdict = tip.call(&Request::TestKey(k), KEY_BUDGET);
        assert!(
            matches!(verdict, Ok(Response::Verdict(_))),
            "TestKey within the key budget: {verdict:?}"
        );
        let left = deadline.saturating_duration_since(Instant::now());
        match tip.call(&Request::ProcessKey(k), left) {
            Ok(Response::Output(output)) => last = output,
            other => panic!("ProcessKey within the key budget: {other:?}"),
        }
        if !done.load(Ordering::SeqCst) {
            answered_meanwhile += 1;
        }
    }
    if !done.load(Ordering::SeqCst) {
        assert_eq!(last.preedit, "漢字", "the dictionary in use answers");
    }
    assert!(
        answered_meanwhile > 0,
        "keys were answered while the dictionary was being opened"
    );

    let (notice, took) = reloading.join().expect("the reload thread");
    assert_eq!(notice, None);
    assert!(
        took >= open_delay,
        "Reloaded waits for the dictionary: {took:?}"
    );
    let staged = keys(&mut tip, &converted_with("Kanji", ctrl_j()));
    assert_eq!(staged.preedit, "幹事", "the new dictionary after Reloaded");
    server.shutdown();
}

#[test]
fn notice_invalid_values_in_process() {
    in_process("notice-reload-in-process", notice_invalid_values);
}

#[cfg(windows)]
mod pipe {
    use super::*;
    use common::RunningServer;

    fn over_the_pipe(name: &str, body: fn(&Fixture, Connect<'_>)) {
        let fixture = Fixture::new(name);
        let server = RunningServer::start(&fixture, name);
        body(&fixture, &mut || {
            Box::new(server.connect()) as Box<dyn Transport>
        });
    }

    #[test]
    fn reload_settings_apply_to_open_connections_over_the_pipe() {
        over_the_pipe("reload-pipe", reload_settings_apply_to_open_connections);
    }

    #[test]
    fn e3_reload_while_typing_over_the_pipe() {
        over_the_pipe("e3-reload-pipe", e3_reload_while_typing);
    }

    #[test]
    fn e4_dictionary_path_over_the_pipe() {
        let name = "e4-reload-pipe";
        let fixture = Fixture::new(name);
        e4_prepare(&fixture);
        let server = RunningServer::start_without_master_dict(&fixture, name);
        e4_dictionary_path(&fixture, &mut || {
            Box::new(server.connect()) as Box<dyn Transport>
        });
    }

    #[test]
    fn notice_invalid_values_over_the_pipe() {
        over_the_pipe("notice-reload-pipe", notice_invalid_values);
    }
}
