// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The candidate window, reselection, the kind switches, hints and the guide
//! through the server, over an in-process connection everywhere and over the
//! real pipe of a running `sekka-server.exe` on Windows
//!
//! The expectations are fcitx5-sekka's docs/usage.md (the reselection key
//! table and "ヒントによる候補の絞り込み") and the end-to-end tests that type the same
//! keys on Linux. Pages, labels and candidates are libsekka's, as the server
//! passes them on.

mod common;

use common::{
    backspace, click, ctrl, ctrl_j, enter, escape, hello, key, keys, letter, release, semicolon,
    typing, Fixture, CALL_TIMEOUT, KOU,
};
use sekka_protocol::{
    CandidatePage, KeyInput, Output, PreeditState, Request, Response, Transport, PROTOCOL_VERSION,
};
use sekka_server::Server;

/// The labels of a full page with the default selection keys `asdfjkl`
const LABELS: [&str; 7] = ["a. ", "s. ", "d. ", "f. ", "j. ", "k. ", "l. "];

type Connect<'a> = &'a mut dyn FnMut() -> Box<dyn Transport>;

/// A new connection that has said hello
fn open(connect: Connect<'_>) -> Box<dyn Transport> {
    let mut conn = connect();
    hello(conn.as_mut());
    conn
}

/// The keys that type `text` and then press Ctrl-J `times` times
fn converted(text: &str, times: usize) -> Vec<KeyInput> {
    [typing(text), vec![ctrl_j(); times]].concat()
}

/// Types one letter and returns the answer to its press (the release that
/// follows changes nothing)
fn tap(conn: &mut dyn Transport, c: char) -> Output {
    let press = letter(c);
    let output = key(conn, press);
    key(conn, release(press));
    output
}

/// The shown page of `output`, which must have one
fn page(output: &Output) -> &CandidatePage {
    output
        .candidates
        .as_ref()
        .unwrap_or_else(|| panic!("no candidate window: {output:?}"))
}

/// The labels of the first `n` positions
fn labels(n: usize) -> Vec<String> {
    LABELS[..n].iter().map(|l| l.to_string()).collect()
}

/// Checks that a key changed only the display: nothing committed, nothing
/// forwarded
fn assert_display_only(output: &Output, what: &str) {
    assert!(output.eaten, "{what}: eaten");
    assert_eq!(output.commit, "", "{what}: commits nothing");
    assert!(!output.forward, "{what}: forwards nothing");
}

/// `Kanji` Ctrl-J Ctrl-J opens the window on page 1 with the labels `a. ` to
/// `l. `, the first candidate selected; a label key commits that candidate with
/// no newline; the last page carries only as many labels as candidates
fn page_labels(connect: Connect<'_>) {
    let mut conn = open(connect);
    let staged = keys(conn.as_mut(), &converted("Kanji", 1));
    assert_eq!(staged.preedit, "漢字");
    assert_eq!(staged.candidates, None, "Ctrl-J alone opens no window");
    let opened = key(conn.as_mut(), ctrl_j());
    assert_display_only(&opened, "Kanji Ctrl-J Ctrl-J");
    let shown = page(&opened);
    assert_eq!(shown.candidates.len(), 7, "{shown:?}");
    assert_eq!(shown.candidates[..3], ["漢字", "感じ", "幹事"]);
    assert_eq!(shown.labels, labels(7));
    assert_eq!(
        (shown.selected, shown.page, shown.first_index),
        (0, 0, 0),
        "page 1, its first candidate selected"
    );
    assert_eq!(shown.page_count, 2);
    assert_eq!(opened.preedit, "漢字");
    assert_eq!(opened.state, PreeditState::Converted);

    // The label key `s` commits the second candidate of the page, no newline.
    let committed = tap(conn.as_mut(), 's');
    assert_eq!(committed.commit, "感じ");
    assert!(!committed.forward, "a label key lets nothing through");
    assert_eq!(committed.preedit, "");
    assert_eq!(committed.candidates, None);
    assert_eq!(committed.state, PreeditState::Empty);

    // こう has 15 dictionary candidates: pages of 7, 7 and a short last page.
    let mut conn = open(connect);
    let first = keys(conn.as_mut(), &converted("Kou", 2));
    assert_eq!(page(&first).candidates, KOU[..7]);
    assert_eq!(page(&first).page_count, 3);
    let second = key(conn.as_mut(), ctrl('n'));
    assert_display_only(&second, "Ctrl-N to page 2");
    let second = page(&second);
    assert_eq!(second.candidates, KOU[7..14]);
    assert_eq!(second.labels, labels(7));
    assert_eq!(
        (second.page, second.first_index, second.selected),
        (1, 7, 0)
    );
    let last = key(conn.as_mut(), ctrl('n'));
    let last_page = page(&last).clone();
    assert_eq!(last_page.candidates[0], KOU[14]);
    let n = last_page.candidates.len();
    assert!((1..7).contains(&n), "the last page is short: {last_page:?}");
    assert_eq!(last_page.labels, labels(n), "a label per candidate only");
    assert_eq!((last_page.page, last_page.first_index), (2, 14));

    // The label of an empty position on the last page does nothing.
    let empty = tap(conn.as_mut(), 'k');
    assert_display_only(&empty, "an empty position's label");
    assert_eq!(empty.candidates.as_ref(), Some(&last_page));
    // A label on the last page commits that position of the last page.
    let committed = tap(conn.as_mut(), 's');
    assert_eq!(committed.commit, last_page.candidates[1]);
    assert!(!committed.forward);
    assert_eq!(committed.candidates, None);

    // Kanji's second page holds one candidate and one label.
    let mut conn = open(connect);
    let kanji_last = keys(
        conn.as_mut(),
        &[converted("Kanji", 2), vec![ctrl('n')]].concat(),
    );
    assert_eq!(page(&kanji_last).labels, labels(1));
    assert_eq!(page(&kanji_last).first_index, 7);
}

/// The reselection key table of fcitx5-sekka's docs/usage.md, key by key
fn reselect(connect: Connect<'_>) {
    // Ctrl-J and Ctrl-N go to the next page (the last goes to the first),
    // Ctrl-P to the previous one (the first goes to the last).
    let mut conn = open(connect);
    keys(conn.as_mut(), &converted("Kou", 2));
    let mut steps = Vec::new();
    for (name, k) in [
        ("Ctrl-J", ctrl_j()),
        ("Ctrl-N", ctrl('n')),
        ("Ctrl-N on the last page", ctrl('n')),
        ("Ctrl-P on the first page", ctrl('p')),
        ("Ctrl-P", ctrl('p')),
    ] {
        let output = key(conn.as_mut(), k);
        assert_display_only(&output, name);
        let shown = page(&output);
        assert_eq!(shown.selected, 0, "{name}: the head of the page");
        assert_eq!(output.preedit, shown.candidates[0], "{name}");
        steps.push((shown.page, output.preedit.clone()));
    }
    assert_eq!(
        steps,
        [
            (1, KOU[7].to_string()),
            (2, KOU[14].to_string()),
            (0, KOU[0].to_string()),
            (2, KOU[14].to_string()),
            (1, KOU[7].to_string()),
        ]
    );

    // Enter commits the selected candidate and lets the Enter through.
    let mut conn = open(connect);
    keys(
        conn.as_mut(),
        &[converted("Kou", 2), vec![ctrl('n')]].concat(),
    );
    let entered = key(conn.as_mut(), enter());
    assert!(entered.eaten && entered.forward, "{entered:?}");
    assert_eq!(entered.commit, KOU[7]);
    assert_eq!(entered.preedit, "");
    assert_eq!(entered.candidates, None);

    // Esc and Ctrl-G go back to the candidate before reselection began (the
    // staged first candidate, which the Enter above may have changed by
    // learning).
    for (name, cancel) in [("Esc", escape()), ("Ctrl-G", ctrl('g'))] {
        let mut conn = open(connect);
        let staged = keys(conn.as_mut(), &converted("Kou", 1)).preedit;
        keys(conn.as_mut(), &[ctrl_j(), ctrl('n'), ctrl('n')]);
        let back = key(conn.as_mut(), cancel);
        assert_display_only(&back, name);
        assert_eq!(back.preedit, staged, "{name}");
        assert_eq!(back.candidates, None, "{name} closes the window");
        assert_eq!(back.state, PreeditState::Converted, "{name}");
    }

    // BackSpace closes the window and deletes the last romaji letter.
    let mut conn = open(connect);
    keys(conn.as_mut(), &converted("Kanji", 2));
    let erased = key(conn.as_mut(), backspace());
    assert_display_only(&erased, "BackSpace");
    assert_eq!(erased.preedit, "Kanj");
    assert_eq!(erased.candidates, None);
    assert_eq!(erased.state, PreeditState::Input);

    // Ctrl-A, U, I, K, L and E switch to the kanji, hiragana, katakana,
    // katakana, ASCII and full-width candidates. Ctrl-A starts from another
    // candidate so that the switch shows.
    for (name, before, switch, expected) in [
        ("Ctrl-A", vec![ctrl('l')], ctrl('a'), "漢字"),
        ("Ctrl-U", vec![], ctrl('u'), "かんじ"),
        ("Ctrl-I", vec![], ctrl('i'), "カンジ"),
        ("Ctrl-K", vec![], ctrl('k'), "カンジ"),
        ("Ctrl-L", vec![], ctrl('l'), "Kanji"),
        ("Ctrl-E", vec![], ctrl('e'), "Ｋａｎｊｉ"),
    ] {
        let mut conn = open(connect);
        keys(conn.as_mut(), &[converted("Kanji", 2), before].concat());
        let switched = key(conn.as_mut(), switch);
        assert_display_only(&switched, name);
        assert_eq!(switched.preedit, expected, "{name}");
        let shown = page(&switched);
        assert_eq!(
            shown.candidates[shown.selected as usize], expected,
            "{name}: the window selects it"
        );
    }

    // While the first candidate is staged, Kanji Ctrl-J Ctrl-K shows カンジ
    // without opening the window.
    let mut conn = open(connect);
    keys(conn.as_mut(), &converted("Kanji", 1));
    let katakana = key(conn.as_mut(), ctrl('k'));
    assert_display_only(&katakana, "staged Ctrl-K");
    assert_eq!(katakana.preedit, "カンジ");
    assert_eq!(katakana.candidates, None);

    // On the romaji being typed, without Ctrl-J, the same keys convert it
    // straight to that kind: Kanji Ctrl-I is Kanji Ctrl-J Ctrl-I.
    for (name, switch, expected) in [
        ("typed Ctrl-U", ctrl('u'), "かんじ"),
        ("typed Ctrl-I", ctrl('i'), "カンジ"),
        ("typed Ctrl-K", ctrl('k'), "カンジ"),
        ("typed Ctrl-L", ctrl('l'), "Kanji"),
        ("typed Ctrl-E", ctrl('e'), "Ｋａｎｊｉ"),
    ] {
        let mut conn = open(connect);
        keys(conn.as_mut(), &typing("Kanji"));
        let switched = key(conn.as_mut(), switch);
        assert_display_only(&switched, name);
        assert_eq!(switched.preedit, expected, "{name}");
        assert_eq!(switched.candidates, None, "{name}");
        assert_eq!(switched.state, PreeditState::Converted, "{name}");
    }
}

/// The hint key `;` the server sets for every connection narrows the
/// candidates, before and after conversion
fn hint(connect: Connect<'_>) {
    let mut conn = open(connect);
    let typed = keys(conn.as_mut(), &typing("Kandou;aida"));
    assert_eq!(typed.preedit, "Kandou;aida", "typed as it is");
    let narrowed = key(conn.as_mut(), ctrl_j());
    assert_eq!(narrowed.preedit, "間道", "Kandou;aida + Ctrl-J");
    let window = key(conn.as_mut(), ctrl_j());
    assert_eq!(page(&window).candidates, ["間道"]);

    // After conversion: Kandou Ctrl-J ; aida Ctrl-J is 間道 too.
    let mut conn = open(connect);
    let staged = keys(conn.as_mut(), &converted("Kandou", 1));
    assert_eq!(staged.preedit, "感動");
    let reopened = key(conn.as_mut(), semicolon());
    assert_display_only(&reopened, "the hint key after conversion");
    assert_eq!(reopened.preedit, "Kandou;");
    assert_eq!(reopened.state, PreeditState::Input);
    let narrowed = keys(conn.as_mut(), &converted("aida", 1));
    assert_eq!(narrowed.commit, "");
    assert_eq!(narrowed.preedit, "間道", "Kandou Ctrl-J ;aida Ctrl-J");

    // Esc while typing the hint goes back to 感動.
    let mut conn = open(connect);
    keys(
        conn.as_mut(),
        &[converted("Kandou", 1), typing(";ai")].concat(),
    );
    let back = key(conn.as_mut(), escape());
    assert_display_only(&back, "Esc in the hint");
    assert_eq!(back.preedit, "感動");
    assert_eq!(back.state, PreeditState::Converted);
}

/// E5: a word with one dictionary candidate, and a window of exactly one
/// candidate: Ctrl-N, Ctrl-P and Ctrl-J keep the head of the only page
fn e5_one_candidate(connect: Connect<'_>) {
    for (typed, head) in [("Neko", "猫"), ("Kandou;aida", "間道")] {
        let mut conn = open(connect);
        let opened = keys(conn.as_mut(), &converted(typed, 2));
        let only = page(&opened).clone();
        assert_eq!(only.page_count, 1, "{typed}: one page");
        assert_eq!(only.candidates[0], head);
        for (name, k) in [
            ("Ctrl-N", ctrl('n')),
            ("Ctrl-P", ctrl('p')),
            ("Ctrl-J", ctrl_j()),
        ] {
            let output = key(conn.as_mut(), k);
            assert_display_only(&output, &format!("{typed} {name}"));
            assert_eq!(output.candidates.as_ref(), Some(&only), "{typed} {name}");
            assert_eq!(output.preedit, head, "{typed} {name}");
        }
    }
}

/// E6: Esc or Ctrl-G again, after going back to the candidate before
/// reselection, works as in the staged display: it commits that candidate
/// and lets the key through
fn e6_cancel_twice(connect: Connect<'_>) {
    for (name, cancel) in [("Esc", escape()), ("Ctrl-G", ctrl('g'))] {
        let mut conn = open(connect);
        let staged = keys(conn.as_mut(), &converted("Kou", 1)).preedit;
        keys(conn.as_mut(), &[ctrl_j(), ctrl('n')]);
        let back = key(conn.as_mut(), cancel);
        assert_eq!(back.preedit, staged, "{name}");
        assert_eq!(back.candidates, None, "{name}");
        let again = key(conn.as_mut(), cancel);
        assert!(again.eaten && again.forward, "{name} again: {again:?}");
        assert_eq!(again.commit, staged, "{name} again");
        assert_eq!(again.preedit, "");
        assert_eq!(again.candidates, None);
    }
}

/// E7: a hint no candidate matches leaves the candidates of the body alone
fn e7_unmatched_hint(connect: Connect<'_>) {
    let mut conn = open(connect);
    let body = keys(conn.as_mut(), &converted("Kandou", 2));
    let mut conn = open(connect);
    let hinted_staged = keys(conn.as_mut(), &converted("Kandou;zzzz", 1));
    assert_eq!(hinted_staged.preedit, "感動");
    let hinted = key(conn.as_mut(), ctrl_j());
    assert_eq!(hinted.candidates, body.candidates);
    assert!(
        page(&hinted).candidates.iter().any(|c| c == "Kandou"),
        "the ASCII candidate is there too"
    );
}

/// E9: the guide is there without any Ctrl-J; a consonant waiting for its
/// vowel keeps the last guide and says when it changes once the typing stops
fn e9_guide_settle(connect: Connect<'_>) {
    let mut conn = open(connect);
    tap(conn.as_mut(), 'K');
    let typed = tap(conn.as_mut(), 'o');
    let guide = typed.guide.expect("a guide without Ctrl-J");
    assert_eq!(guide.text, "[高]");
    assert_eq!(
        guide.settle, None,
        "complete romaji does not change by itself"
    );

    let waiting = tap(conn.as_mut(), 'k');
    let held = waiting.guide.expect("the last guide while the k waits");
    assert_eq!(held.text, "[高]", "kept, not the letters");
    let settle = held.settle.expect("a change once the typing stops");
    assert!(
        settle.after_ms > 0 && settle.after_ms <= 401,
        "within the settle time: {settle:?}"
    );

    // Ctrl-G commits the romaji, so nothing is left to guide; the next romaji
    // is guided again, as there is no window to close.
    let stopped = key(conn.as_mut(), ctrl('g'));
    assert_eq!(stopped.guide, None);
    tap(conn.as_mut(), 'K');
    let again = tap(conn.as_mut(), 'o');
    assert_eq!(again.guide.map(|g| g.text).as_deref(), Some("[高]"));
}

/// The guide and the candidate window are never in one answer
fn guide_and_candidates(connect: Connect<'_>) {
    let sequences = [
        [
            converted("Kanji", 1),
            typing("Kou"),
            vec![ctrl_j(), ctrl_j()],
        ]
        .concat(),
        [
            converted("Kandou", 1),
            typing(";aida"),
            vec![ctrl_j(), ctrl_j(), escape()],
        ]
        .concat(),
        [
            converted("Kou", 2),
            vec![ctrl('n'), backspace()],
            typing("u"),
            vec![ctrl_j(), ctrl_j(), ctrl('p'), escape()],
            typing("Neko"),
        ]
        .concat(),
    ];
    let (mut guides, mut windows) = (0, 0);
    for sequence in sequences {
        let mut conn = open(connect);
        for k in sequence {
            let output = key(conn.as_mut(), k);
            guides += usize::from(output.guide.is_some());
            windows += usize::from(output.candidates.is_some());
            assert!(
                output.guide.is_none() || output.candidates.is_none(),
                "{k:?}: {output:?}"
            );
        }
    }
    assert!(
        guides > 0 && windows > 0,
        "{guides} guides, {windows} windows"
    );
}

/// A click commits the candidate at its absolute index and closes the window
fn click_commits(connect: Connect<'_>) {
    let mut conn = open(connect);
    let opened = keys(conn.as_mut(), &converted("Kou", 2));
    let first = page(&opened).first_index;
    let clicked = click(conn.as_mut(), first + 1);
    assert_eq!(
        clicked,
        Output {
            commit: KOU[1].to_string(),
            ..Output::default()
        },
        "the second candidate of the page"
    );

    let mut conn = open(connect);
    keys(conn.as_mut(), &converted("Kou", 2));
    let second = key(conn.as_mut(), ctrl('n'));
    let second = page(&second);
    let clicked = click(conn.as_mut(), second.first_index + 1);
    assert!(!clicked.eaten && !clicked.forward);
    assert_eq!(clicked.commit, second.candidates[1]);
    assert_eq!(clicked.candidates, None);
    assert_eq!(clicked.preedit, "");
}

/// E16: the server speaks version 8 only; a client of a version before (7,
/// 6, 5, ...) gets an error, and the same connection can say hello again in
/// version 8 and go on
fn e16_previous_version_is_refused(connect: Connect<'_>) {
    assert_eq!(PROTOCOL_VERSION, 8);
    let mut conn = connect();
    for old in [PROTOCOL_VERSION - 1, 6, 5, 4, 3, 2, 1] {
        let refused = conn
            .call(&Request::Hello { version: old }, CALL_TIMEOUT)
            .expect("Hello is answered");
        assert!(matches!(refused, Response::Error(_)), "{old}: {refused:?}");
    }
    hello(conn.as_mut());
    let converted = keys(conn.as_mut(), &converted("Kanji", 1));
    assert_eq!(converted.preedit, "漢字");

    // A new connection speaks version 8 from the start.
    let mut fresh = open(connect);
    assert_eq!(keys(fresh.as_mut(), &typing("ka")).preedit, "ka");
}

fn in_process(name: &str, body: fn(Connect<'_>)) {
    let fixture = Fixture::new(name);
    let server = Server::start(fixture.config());
    body(&mut || Box::new(server.connect_in_process()) as Box<dyn Transport>);
    server.shutdown();
}

#[test]
fn page_labels_in_process() {
    in_process("page-labels-in-process", page_labels);
}

#[test]
fn reselect_in_process() {
    in_process("reselect-in-process", reselect);
}

#[test]
fn hint_in_process() {
    in_process("hint-in-process", hint);
}

#[test]
fn e5_one_candidate_in_process() {
    in_process("e5-in-process", e5_one_candidate);
}

#[test]
fn e6_cancel_twice_in_process() {
    in_process("e6-in-process", e6_cancel_twice);
}

#[test]
fn e7_unmatched_hint_in_process() {
    in_process("e7-in-process", e7_unmatched_hint);
}

#[test]
fn e9_guide_settle_in_process() {
    in_process("e9-in-process", e9_guide_settle);
}

#[test]
fn guide_and_candidates_never_together_in_process() {
    in_process("guide-and-candidates-in-process", guide_and_candidates);
}

#[test]
fn click_commits_in_process() {
    in_process("click-in-process", click_commits);
}

#[test]
fn e16_previous_version_is_refused_in_process() {
    in_process("e16-version-in-process", e16_previous_version_is_refused);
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
    fn page_labels_over_the_pipe() {
        over_the_pipe("page-labels-pipe", page_labels);
    }

    #[test]
    fn reselect_over_the_pipe() {
        over_the_pipe("reselect-pipe", reselect);
    }

    #[test]
    fn hint_over_the_pipe() {
        over_the_pipe("hint-pipe", hint);
    }

    #[test]
    fn e5_one_candidate_over_the_pipe() {
        over_the_pipe("e5-pipe", e5_one_candidate);
    }

    #[test]
    fn e6_cancel_twice_over_the_pipe() {
        over_the_pipe("e6-pipe", e6_cancel_twice);
    }

    #[test]
    fn e7_unmatched_hint_over_the_pipe() {
        over_the_pipe("e7-pipe", e7_unmatched_hint);
    }

    #[test]
    fn e9_guide_settle_over_the_pipe() {
        over_the_pipe("e9-pipe", e9_guide_settle);
    }

    #[test]
    fn guide_and_candidates_never_together_over_the_pipe() {
        over_the_pipe("guide-and-candidates-pipe", guide_and_candidates);
    }

    #[test]
    fn click_commits_over_the_pipe() {
        over_the_pipe("click-pipe", click_commits);
    }

    #[test]
    fn e16_previous_version_is_refused_over_the_pipe() {
        over_the_pipe("e16-version-pipe", e16_previous_version_is_refused);
    }
}
