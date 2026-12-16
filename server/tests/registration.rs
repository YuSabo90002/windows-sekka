// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Word registration (Ctrl-R) through the server, over an in-process
//! connection everywhere and over the real pipe of a running
//! `sekka-server.exe` on Windows
//!
//! The expectations are fcitx5-sekka's docs/usage.md (the word registration
//! section) and the end-to-end tests that type the same keys on Linux
//! (`e2e/test_word_registration.py`, `e2e/test_registration_cursor.py`).
//! The reading, the prompt, the word and its cursor are libsekka's, as the
//! server passes them on. The test dictionary's registration headwords are
//! [`common::REGISTRATION_HEADWORDS`].

mod common;

use common::{
    backspace, ctrl_g, ctrl_j, ctrl_r, delete, end, enter, escape, hello, home, key, keys, left,
    letter, release, right, typing, Fixture, CALL_TIMEOUT,
};
use sekka_protocol::{KeyInput, Output, PreeditState, Registration, Request, Response, Transport};
use sekka_server::Server;

type Connect<'a> = &'a mut dyn FnMut() -> Box<dyn Transport>;

/// A new connection that has said hello
fn open(connect: Connect<'_>) -> Box<dyn Transport> {
    let mut conn = connect();
    hello(conn.as_mut());
    conn
}

/// The keys that type `text` and then press Ctrl-J
fn converted(text: &str) -> Vec<KeyInput> {
    [typing(text), vec![ctrl_j()]].concat()
}

/// `Sekka` Ctrl-J (赤化 staged) and Ctrl-R: registering a word for せっか
fn begin(conn: &mut dyn Transport) -> Output {
    let staged = keys(conn, &converted("Sekka"));
    assert_eq!(staged.preedit, "赤化");
    assert_eq!(staged.registration, None, "not registering before Ctrl-R");
    key(conn, ctrl_r())
}

/// The registration of `output`, which must have one
fn registration(output: &Output) -> &Registration {
    output
        .registration
        .as_ref()
        .unwrap_or_else(|| panic!("not registering: {output:?}"))
}

/// Checks that a key changed only the display: eaten, nothing committed,
/// nothing forwarded
fn assert_display_only(output: &Output, what: &str) {
    assert!(output.eaten, "{what}: eaten");
    assert_eq!(output.commit, "", "{what}: commits nothing");
    assert!(!output.forward, "{what}: forwards nothing");
}

/// Checks that `output` shows the word `word` with the cursor at byte `cursor`
/// in the outermost step, the preedit and its cursor being libsekka's own
fn assert_word(output: &Output, word: &str, cursor: usize, what: &str) {
    let shown = registration(output);
    assert_eq!(shown.reading, "せっか", "{what}: the reading");
    assert_eq!(shown.prompt, "登録 ", "{what}: the prompt");
    assert_eq!(shown.word, word, "{what}: the word");
    assert_eq!(shown.cursor as usize, cursor, "{what}: the cursor");
    assert_eq!(
        output.preedit, shown.word,
        "{what}: the preedit is the word"
    );
    assert_eq!(output.cursor, shown.cursor, "{what}: the preedit's cursor");
}

/// The preedit `text` Ctrl-J leaves on a new connection
fn first_candidate(connect: Connect<'_>, text: &str) -> String {
    let mut conn = open(connect);
    keys(conn.as_mut(), &converted(text)).preedit
}

/// Registers 石火 for せっか on `conn`: `Sekka` Ctrl-J Ctrl-R `Seki` Ctrl-J
/// `Ka` Ctrl-J Enter
fn register_sekka(conn: &mut dyn Transport) {
    begin(conn);
    keys(conn, &converted("Seki"));
    let assembled = keys(conn, &converted("Ka"));
    assert_eq!(registration(&assembled).word, "石火");
    let done = key(conn, enter());
    assert_eq!(done.commit, "石火");
    assert_eq!(done.registration, None);
}

/// Learns 席 for せき on `conn`: `Seki` Ctrl-J Ctrl-J opens the window, and
/// the label key `s` commits its second candidate
fn learn_seki(conn: &mut dyn Transport) {
    let window = keys(conn, &[converted("Seki"), vec![ctrl_j()]].concat());
    let page = window.candidates.as_ref().expect("the candidate window");
    assert_eq!(page.candidates[..2], ["石", "席"]);
    let chosen = key(conn, letter('s'));
    key(conn, release(letter('s')));
    assert_eq!(chosen.commit, "席");
}

/// `Sekka` Ctrl-J Ctrl-R `Seki` Ctrl-J `Ka` Ctrl-J Enter registers 石火, which
/// comes out committed and is the first candidate of せっか from then on;
/// `Sekka` Ctrl-J Ctrl-R `Seki` Ctrl-J then Esc or Ctrl-G goes back to 赤化
fn registration_commits_and_cancels(connect: Connect<'_>) {
    let mut conn = open(connect);
    let begun = begin(conn.as_mut());
    assert_display_only(&begun, "Ctrl-R");
    assert_word(&begun, "", 0, "Ctrl-R");

    keys(conn.as_mut(), &typing("Sek"));
    let typed = key(conn.as_mut(), letter('i'));
    key(conn.as_mut(), release(letter('i')));
    assert_display_only(&typed, "Seki");
    assert_eq!(typed.state, PreeditState::Input);
    assert_eq!(registration(&typed).word, typed.preedit);

    let seki = key(conn.as_mut(), ctrl_j());
    assert_display_only(&seki, "Seki Ctrl-J");
    assert_word(&seki, "石", "石".len(), "Seki Ctrl-J");
    assert_eq!(seki.state, PreeditState::Converted);

    let sekka = keys(conn.as_mut(), &converted("Ka"));
    assert_display_only(&sekka, "Ka Ctrl-J");
    assert_word(&sekka, "石火", "石火".len(), "Ka Ctrl-J");

    let done = key(conn.as_mut(), enter());
    assert_eq!(
        done,
        Output {
            eaten: true,
            forward: false,
            commit: "石火".to_string(),
            ..Output::default()
        },
        "Enter registers and commits the word"
    );
    let again = keys(conn.as_mut(), &converted("Sekka"));
    assert_eq!(again.preedit, "石火", "the registered word comes first");
    assert_eq!(again.registration, None);

    for cancel in [escape(), ctrl_g()] {
        let mut conn = open(connect);
        let before = keys(conn.as_mut(), &converted("Kanji"));
        let begun = key(conn.as_mut(), ctrl_r());
        assert_eq!(registration(&begun).reading, "かんじ");
        keys(conn.as_mut(), &converted("Seki"));
        let cancelled = key(conn.as_mut(), cancel);
        assert_display_only(&cancelled, "cancel");
        assert_eq!(cancelled.registration, None, "{cancel:?} ends registration");
        assert_eq!(
            cancelled.preedit, before.preedit,
            "{cancel:?}: back to 漢字"
        );
        assert_eq!(cancelled.state, PreeditState::Converted);
        let committed = key(conn.as_mut(), enter());
        assert_eq!(committed.commit, "漢字", "the staged candidate goes on");
        assert_eq!(
            first_candidate(connect, "Kanji"),
            "漢字",
            "{cancel:?} registers nothing"
        );
    }
}

/// The candidate window of the registration step (`Seki` Ctrl-J Ctrl-J): a
/// label key puts the chosen candidate into the word, which Enter registers
fn registration_candidate_window_labels(connect: Connect<'_>) {
    let mut conn = open(connect);
    begin(conn.as_mut());
    let window = keys(conn.as_mut(), &[converted("Seki"), vec![ctrl_j()]].concat());
    assert_display_only(&window, "Seki Ctrl-J Ctrl-J");
    let page = window.candidates.as_ref().expect("the candidate window");
    assert_eq!(page.candidates[..2], ["石", "席"]);
    assert_eq!(page.labels[..2], ["a. ", "s. "]);
    assert_eq!(registration(&window).word, window.preedit);

    let chosen = key(conn.as_mut(), letter('s'));
    assert_display_only(&chosen, "the label s");
    assert_word(&chosen, "席", "席".len(), "the label s");
    assert_eq!(chosen.candidates, None);

    let done = key(conn.as_mut(), enter());
    assert_eq!(done.commit, "席");
    assert_eq!(done.registration, None);
    assert_eq!(first_candidate(connect, "Sekka"), "席");
}

/// ← → Home End Delete BackSpace move and edit inside the word:
/// `Sekka` Ctrl-J Ctrl-R `Ka` Ctrl-J `Seki` Ctrl-J assembles 火石, and the keys
/// work on it as fcitx5-sekka's docs/usage.md says
fn registration_cursor_keys(connect: Connect<'_>) {
    let mut conn = open(connect);
    begin(conn.as_mut());
    keys(conn.as_mut(), &converted("Ka"));
    let word = keys(conn.as_mut(), &converted("Seki"));
    assert_word(&word, "火石", 6, "Ka Ctrl-J Seki Ctrl-J");

    let steps: [(KeyInput, &str, &str, usize); 7] = [
        (left(), "←", "火石", 3),
        (home(), "Home", "火石", 0),
        (right(), "→", "火石", 3),
        (end(), "End", "火石", 6),
        (left(), "← again", "火石", 3),
        (delete(), "Delete", "火", 3),
        (backspace(), "BackSpace", "", 0),
    ];
    for (k, what, word, cursor) in steps {
        let output = key(conn.as_mut(), k);
        assert_display_only(&output, what);
        assert_word(&output, word, cursor, what);
    }

    // Typed kana go in at the cursor: 火 + Home + 石 is 石火.
    keys(conn.as_mut(), &converted("Ka"));
    key(conn.as_mut(), home());
    let inserted = keys(conn.as_mut(), &converted("Seki"));
    assert_word(&inserted, "石火", 3, "Home Seki Ctrl-J");
    let done = key(conn.as_mut(), enter());
    assert_eq!(done.commit, "石火");
}

/// E1: right after Ctrl-R the word is empty, but the output carries a
/// non-empty reading and prompt, an empty word and the cursor at 0
fn e1_empty_word_keeps_the_reading(connect: Connect<'_>) {
    let mut conn = open(connect);
    let begun = begin(conn.as_mut());
    assert_display_only(&begun, "Ctrl-R");
    let shown = registration(&begun);
    assert!(!shown.reading.is_empty(), "{begun:?}");
    assert!(!shown.prompt.is_empty(), "{begun:?}");
    assert_eq!(shown.word, "");
    assert_eq!(shown.cursor, 0);
    assert_eq!(begun.preedit, "");
    assert_eq!(begun.cursor, 0);
    assert_eq!(begun.state, PreeditState::Empty);
    assert_eq!(begun.candidates, None);
}

/// E2: Ctrl-R in the middle of assembling (`Seki` Ctrl-J Ctrl-R) nests a step
/// for せき: the prompt and the word are the innermost step's, the reading stays
/// the outermost one; Enter and Esc go back out one step at a time
fn e2_nested_registration(connect: Connect<'_>) {
    let mut conn = open(connect);
    begin(conn.as_mut());
    keys(conn.as_mut(), &converted("Seki"));
    let nested = key(conn.as_mut(), ctrl_r());
    assert_display_only(&nested, "the second Ctrl-R");
    assert_eq!(
        registration(&nested),
        &Registration {
            reading: "せっか".to_string(),
            prompt: "せき 登録 ".to_string(),
            word: String::new(),
            cursor: 0,
            segment: 0,
        }
    );

    let ishi = keys(conn.as_mut(), &converted("Ishi"));
    assert_display_only(&ishi, "Ishi Ctrl-J");
    assert_eq!(registration(&ishi).prompt, "せき 登録 ");
    assert_eq!(registration(&ishi).reading, "せっか");
    assert_eq!(registration(&ishi).word, "石");

    // The inner Enter registers 石 for せき and goes back to the outer step,
    // committing nothing.
    let inner_done = key(conn.as_mut(), enter());
    assert_display_only(&inner_done, "the inner Enter");
    assert_word(&inner_done, "石", "石".len(), "the inner Enter");

    let assembled = keys(conn.as_mut(), &converted("Ka"));
    assert_word(&assembled, "石火", "石火".len(), "Ka Ctrl-J");
    let done = key(conn.as_mut(), enter());
    assert_eq!(done.commit, "石火");
    assert_eq!(done.registration, None);
    assert_eq!(first_candidate(connect, "Sekka"), "石火");
    assert_eq!(first_candidate(connect, "Seki"), "石");

    // Esc cancels the inner step only, then the outer one.
    let mut conn = open(connect);
    let before = keys(conn.as_mut(), &converted("Kanji"));
    key(conn.as_mut(), ctrl_r());
    keys(conn.as_mut(), &converted("Seki"));
    key(conn.as_mut(), ctrl_r());
    keys(conn.as_mut(), &typing("Ishi"));
    let inner_cancelled = key(conn.as_mut(), escape());
    assert_display_only(&inner_cancelled, "the first Esc");
    let shown = registration(&inner_cancelled);
    assert_eq!(shown.reading, "かんじ");
    assert_eq!(shown.prompt, "登録 ");
    assert_eq!(shown.word, "石", "back to the outer step before Ctrl-R");
    let outer_cancelled = key(conn.as_mut(), escape());
    assert_display_only(&outer_cancelled, "the second Esc");
    assert_eq!(outer_cancelled.registration, None);
    assert_eq!(outer_cancelled.preedit, before.preedit);
}

/// E3: Enter with the word empty does nothing and stays in registration; Ctrl-R
/// on a conversion with okurigana (`OkonaU` Ctrl-J) enters registration with
/// the stem and the okurigana joined by `*`, and Esc returns to the conversion
fn e3_empty_enter_and_okurigana(connect: Connect<'_>) {
    let mut conn = open(connect);
    begin(conn.as_mut());
    let empty = key(conn.as_mut(), enter());
    assert_display_only(&empty, "Enter on an empty word");
    assert_word(&empty, "", 0, "Enter on an empty word");
    let cancelled = key(conn.as_mut(), escape());
    assert_eq!(cancelled.registration, None);
    assert_eq!(cancelled.preedit, "赤化");

    let mut conn = open(connect);
    let okurigana = keys(conn.as_mut(), &converted("OkonaU"));
    assert_eq!(okurigana.preedit, "行う");
    let entered = key(conn.as_mut(), ctrl_r());
    assert_display_only(&entered, "Ctrl-R on a conversion with okurigana");
    let shown = registration(&entered);
    assert_eq!(shown.reading, "おこな*う");
    assert_eq!(shown.prompt, "登録 ");
    let cancelled = key(conn.as_mut(), escape());
    assert_eq!(cancelled.registration, None);
    assert_eq!(cancelled.preedit, "行う", "Esc returns to the conversion");
    let committed = key(conn.as_mut(), enter());
    assert_eq!(committed.commit, "行う");
}

/// E6: a word registered and a candidate learned on one connection come out
/// on another connection to the same server, both ways
fn e6_two_connections_share(connect: Connect<'_>) {
    assert_eq!(first_candidate(connect, "Sekka"), "赤化");
    assert_eq!(first_candidate(connect, "Seki"), "石");
    let mut first = open(connect);
    let mut second = open(connect);

    register_sekka(first.as_mut());
    learn_seki(second.as_mut());

    assert_eq!(keys(second.as_mut(), &converted("Sekka")).preedit, "石火");
    assert_eq!(keys(first.as_mut(), &converted("Seki")).preedit, "席");
}

/// The response to a `Reset`, which must be an output
fn reset(conn: &mut dyn Transport) -> Output {
    match conn.call(&Request::Reset, CALL_TIMEOUT) {
        Ok(Response::Output(output)) => output,
        other => panic!("Reset: {other:?}"),
    }
}

/// A `Reset` while registering (the focus moved) ends registration with
/// nothing registered: only the outermost reading comes out in `commit`,
/// which the TIP throws away; nested steps likewise
fn focus_reset_registers_nothing(connect: Connect<'_>) {
    let mut conn = open(connect);
    begin(conn.as_mut());
    keys(conn.as_mut(), &converted("Seki"));
    keys(conn.as_mut(), &typing("Ka"));
    let ended = reset(conn.as_mut());
    assert_eq!(
        ended,
        Output {
            commit: "せっか".to_string(),
            ..Output::default()
        }
    );
    assert_eq!(keys(conn.as_mut(), &converted("Sekka")).preedit, "赤化");

    let mut conn = open(connect);
    begin(conn.as_mut());
    keys(conn.as_mut(), &converted("Seki"));
    key(conn.as_mut(), ctrl_r());
    keys(conn.as_mut(), &converted("Ishi"));
    let ended = reset(conn.as_mut());
    assert_eq!(ended.commit, "せっか");
    assert_eq!(ended.registration, None);
    assert_eq!(keys(conn.as_mut(), &converted("Sekka")).preedit, "赤化");
    assert_eq!(first_candidate(connect, "Seki"), "石");
}

fn in_process(name: &str, body: fn(Connect<'_>)) {
    let fixture = Fixture::new(name);
    let server = Server::start(fixture.config());
    body(&mut || Box::new(server.connect_in_process()) as Box<dyn Transport>);
    server.shutdown();
}

#[test]
fn registration_commits_and_cancels_in_process() {
    in_process(
        "registration-commit-in-process",
        registration_commits_and_cancels,
    );
}

#[test]
fn registration_candidate_window_labels_in_process() {
    in_process(
        "registration-labels-in-process",
        registration_candidate_window_labels,
    );
}

#[test]
fn registration_cursor_keys_in_process() {
    in_process("registration-cursor-in-process", registration_cursor_keys);
}

#[test]
fn e1_empty_word_keeps_the_reading_in_process() {
    in_process(
        "e1-registration-in-process",
        e1_empty_word_keeps_the_reading,
    );
}

#[test]
fn e2_nested_registration_in_process() {
    in_process("e2-registration-in-process", e2_nested_registration);
}

#[test]
fn e3_empty_enter_and_okurigana_in_process() {
    in_process("e3-registration-in-process", e3_empty_enter_and_okurigana);
}

#[test]
fn e6_two_connections_share_in_process() {
    in_process("e6-registration-in-process", e6_two_connections_share);
}

#[test]
fn focus_reset_registers_nothing_in_process() {
    in_process(
        "reset-registration-in-process",
        focus_reset_registers_nothing,
    );
}

/// E10: what was registered and learned survives a proper stop (Shutdown) and
/// a new start of the server on the same user dictionary
#[test]
fn e10_registration_and_learning_survive_a_restart() {
    let fixture = Fixture::new("e10-registration-in-process");
    let server = Server::start(fixture.config());
    {
        let mut conn = server.connect_in_process();
        hello(&mut conn);
        register_sekka(&mut conn);
        learn_seki(&mut conn);
    }
    server.shutdown();

    let server = Server::start(fixture.config());
    let mut connect = || Box::new(server.connect_in_process()) as Box<dyn Transport>;
    assert_eq!(first_candidate(&mut connect, "Sekka"), "石火");
    assert_eq!(first_candidate(&mut connect, "Seki"), "席");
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
    fn registration_commits_and_cancels_over_the_pipe() {
        over_the_pipe("registration-commit-pipe", registration_commits_and_cancels);
    }

    #[test]
    fn registration_candidate_window_labels_over_the_pipe() {
        over_the_pipe(
            "registration-labels-pipe",
            registration_candidate_window_labels,
        );
    }

    #[test]
    fn registration_cursor_keys_over_the_pipe() {
        over_the_pipe("registration-cursor-pipe", registration_cursor_keys);
    }

    #[test]
    fn e1_empty_word_keeps_the_reading_over_the_pipe() {
        over_the_pipe("e1-registration-pipe", e1_empty_word_keeps_the_reading);
    }

    #[test]
    fn e2_nested_registration_over_the_pipe() {
        over_the_pipe("e2-registration-pipe", e2_nested_registration);
    }

    #[test]
    fn e3_empty_enter_and_okurigana_over_the_pipe() {
        over_the_pipe("e3-registration-pipe", e3_empty_enter_and_okurigana);
    }

    #[test]
    fn e6_two_connections_share_over_the_pipe() {
        over_the_pipe("e6-registration-pipe", e6_two_connections_share);
    }

    #[test]
    fn focus_reset_registers_nothing_over_the_pipe() {
        over_the_pipe("reset-registration-pipe", focus_reset_registers_nothing);
    }
}
