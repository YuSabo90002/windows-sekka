// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deleting a dictionary entry with Ctrl-X through the server, over an
//! in-process connection everywhere and over the real pipe of a running
//! `sekka-server.exe` on Windows
//!
//! The expectations are fcitx5-sekka's docs/usage.md and the end-to-end test
//! that types the same keys on Linux (`e2e/test_purge_candidate.py`). The line
//! about the deletion is libsekka's, as the server passes it on in
//! `Output::purge`.

mod common;

use common::{ctrl, ctrl_j, enter, escape, hello, key, keys, letter, typing, Fixture};
use sekka_protocol::{KeyInput, Output, Transport};
use sekka_server::Server;

type Connect<'a> = &'a mut dyn FnMut() -> Box<dyn Transport>;

/// The question libsekka asks about deleting a candidate
const ASK: &str = "を辞書から消す？（Enter: 消す／Esc: やめる）";

/// The keys that type `text` and then press Ctrl-J
fn converted(text: &str) -> Vec<KeyInput> {
    [typing(text), vec![ctrl_j()]].concat()
}

/// Checks that a key changed only the display: eaten, nothing committed,
/// nothing forwarded
fn assert_display_only(output: &Output, what: &str) {
    assert!(output.eaten, "{what}: eaten");
    assert_eq!(output.commit, "", "{what}: commits nothing");
    assert!(!output.forward, "{what}: forwards nothing");
}

/// `Kanji` Ctrl-J Ctrl-X Enter deletes 漢字, staging 感じ; Ctrl-J then opens
/// the window without it, and Ctrl-X `s` Escape asks about 幹事 and keeps it.
/// The line comes with the candidate window when it is open.
fn ctrl_x_deletes_and_asks(connect: Connect<'_>) {
    let mut conn = connect();
    hello(conn.as_mut());

    let staged = keys(conn.as_mut(), &converted("Kanji"));
    assert_eq!(staged.preedit, "漢字");
    assert_eq!(staged.purge, None);

    let asked = key(conn.as_mut(), ctrl('x'));
    assert_display_only(&asked, "Ctrl-X");
    assert_eq!(asked.preedit, "漢字");
    assert_eq!(asked.candidates, None);
    assert_eq!(
        asked.purge.as_deref(),
        Some(format!("削除 漢字（かんじ）{ASK}").as_str())
    );

    let deleted = key(conn.as_mut(), enter());
    assert_display_only(&deleted, "Enter");
    assert_eq!(deleted.preedit, "感じ");
    assert_eq!(
        deleted.purge.as_deref(),
        Some("削除 漢字（かんじ）を辞書から消した")
    );

    let window = key(conn.as_mut(), ctrl_j());
    assert_display_only(&window, "Ctrl-J");
    assert_eq!(window.purge, None, "the next key takes the notice away");
    let page = window.candidates.expect("the candidate window opens");
    assert_eq!(&page.candidates[..2], ["感じ", "幹事"]);
    assert!(!page.candidates.contains(&"漢字".to_string()));

    let picking = key(conn.as_mut(), ctrl('x'));
    assert_display_only(&picking, "Ctrl-X in the window");
    assert_eq!(
        picking.purge.as_deref(),
        Some("削除 消す候補のキーを押す（Esc: やめる）")
    );
    assert!(picking.candidates.is_some(), "the window stays open");

    let asked = key(conn.as_mut(), letter('s'));
    assert_display_only(&asked, "Ctrl-X s");
    assert_eq!(
        asked.purge.as_deref(),
        Some(format!("削除 幹事（かんじ）{ASK}").as_str())
    );
    assert!(asked.candidates.is_some());

    let kept = key(conn.as_mut(), escape());
    assert_display_only(&kept, "Escape");
    assert_eq!(kept.purge, None);
    let page = kept.candidates.expect("the window stays open");
    assert_eq!(&page.candidates[..2], ["感じ", "幹事"]);
}

/// While registering a word, Ctrl-X changes nothing
fn ctrl_x_does_nothing_while_registering(connect: Connect<'_>) {
    let mut conn = connect();
    hello(conn.as_mut());
    keys(conn.as_mut(), &converted("Kanji"));
    let registering = key(conn.as_mut(), ctrl('r'));
    assert!(registering.registration.is_some());
    let pressed = key(conn.as_mut(), ctrl('x'));
    assert_display_only(&pressed, "Ctrl-X while registering");
    assert_eq!(pressed.purge, None);
    assert!(pressed.registration.is_some());
}

fn in_process(name: &str, body: fn(Connect<'_>)) {
    let fixture = Fixture::new(name);
    let server = Server::start(fixture.config());
    body(&mut || Box::new(server.connect_in_process()) as Box<dyn Transport>);
    server.shutdown();
}

#[test]
fn ctrl_x_deletes_and_asks_in_process() {
    in_process("purge-in-process", ctrl_x_deletes_and_asks);
}

#[test]
fn ctrl_x_does_nothing_while_registering_in_process() {
    in_process(
        "purge-registering-in-process",
        ctrl_x_does_nothing_while_registering,
    );
}

/// The deleted master word stays hidden after a proper stop (Shutdown) and a
/// new start of the server on the same user dictionary
#[test]
fn a_deleted_master_word_stays_hidden_after_a_restart() {
    let fixture = Fixture::new("purge-restart-in-process");
    let server = Server::start(fixture.config());
    {
        let mut conn = server.connect_in_process();
        hello(&mut conn);
        keys(&mut conn, &converted("Kanji"));
        key(&mut conn, ctrl('x'));
        assert_eq!(key(&mut conn, enter()).preedit, "感じ");
    }
    server.shutdown();

    let server = Server::start(fixture.config());
    let mut conn = server.connect_in_process();
    hello(&mut conn);
    assert_eq!(keys(&mut conn, &converted("Kanji")).preedit, "感じ");
    server.shutdown();
}

#[cfg(windows)]
mod pipe {
    use super::*;
    use common::RunningServer;

    fn over_the_pipe(name: &str, body: fn(Connect<'_>)) {
        let fixture = Fixture::new(name);
        let server = RunningServer::start(&fixture, name);
        body(&mut || Box::new(server.connect()) as Box<dyn Transport>);
    }

    #[test]
    fn ctrl_x_deletes_and_asks_over_the_pipe() {
        over_the_pipe("purge-pipe", ctrl_x_deletes_and_asks);
    }
}
