// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The server end to end: the key table of fcitx5-sekka's docs/usage.md and
//! connections kept apart, over an in-process connection everywhere and over
//! the real pipe of a running `sekka-server.exe` on Windows

mod common;

use common::{ctrl_j, enter, hello, key, keys, typing, Fixture, KEYSTROKE_TABLE};
use sekka_protocol::{Output, Request, Response, Transport};
use sekka_server::Server;

/// Each row of the key table on a fresh connection: the preedit after Ctrl-J,
/// then Enter commits it and lets the Enter through
fn keystroke_table(mut connect: impl FnMut() -> Box<dyn Transport>) {
    for (typed, expected) in KEYSTROKE_TABLE {
        let mut conn = connect();
        hello(conn.as_mut());
        keys(conn.as_mut(), &typing(typed));
        let converted = key(conn.as_mut(), ctrl_j());
        assert!(converted.eaten, "{typed}: Ctrl-J is eaten");
        assert_eq!(converted.preedit, expected, "{typed} + Ctrl-J");
        assert_eq!(
            converted.cursor as usize,
            expected.len(),
            "{typed}: cursor at the end"
        );
        assert_eq!(converted.commit, "", "{typed}: Ctrl-J commits nothing");

        let committed = key(conn.as_mut(), enter());
        assert_eq!(
            committed,
            Output {
                eaten: true,
                forward: true,
                commit: expected.to_string(),
                preedit: String::new(),
                cursor: 0,
                ..Output::default()
            },
            "{typed} + Ctrl-J, Enter"
        );
    }
}

/// The output without the time left before the guide changes, which counts
/// down from each answer and so differs between runs
fn timeless(mut output: Output) -> Output {
    if let Some(settle) = output.guide.as_mut().and_then(|g| g.settle.as_mut()) {
        settle.after_ms = 0;
    }
    output
}

/// Two connections typing in turns, key by key, see exactly what each would
/// see alone
fn e14_connections_stay_apart(mut connect: impl FnMut() -> Box<dyn Transport>) {
    let first_keys = [typing("Kanji"), vec![ctrl_j()]].concat();
    let second_keys = [typing("OkonaU"), vec![ctrl_j()]].concat();

    let alone = |keys: &[_], connect: &mut dyn FnMut() -> Box<dyn Transport>| {
        let mut conn = connect();
        hello(conn.as_mut());
        keys.iter()
            .map(|k| key(conn.as_mut(), *k))
            .map(timeless)
            .collect::<Vec<_>>()
    };
    let first_alone = alone(&first_keys, &mut connect);
    let second_alone = alone(&second_keys, &mut connect);

    let mut first = connect();
    let mut second = connect();
    hello(first.as_mut());
    hello(second.as_mut());
    let mut first_seen = Vec::new();
    let mut second_seen = Vec::new();
    for i in 0..first_keys.len().max(second_keys.len()) {
        if let Some(k) = first_keys.get(i) {
            first_seen.push(timeless(key(first.as_mut(), *k)));
        }
        if let Some(k) = second_keys.get(i) {
            second_seen.push(timeless(key(second.as_mut(), *k)));
        }
    }
    assert_eq!(first_seen, first_alone);
    assert_eq!(second_seen, second_alone);
    assert_eq!(first_seen.last().unwrap().preedit, "漢字");
    assert_eq!(second_seen.last().unwrap().preedit, "行う");

    // Committing one leaves the other's preedit where it was.
    let committed = key(first.as_mut(), enter());
    assert_eq!(committed.commit, "漢字");
    let reset = second
        .call(&Request::Reset, common::CALL_TIMEOUT)
        .expect("Reset is answered");
    let Response::Output(reset) = reset else {
        panic!("{reset:?}");
    };
    assert_eq!(reset.commit, "行う");
    assert_eq!(reset.preedit, "");
}

/// Reset commits the preedit and empties it
fn reset_commits_the_preedit(mut connect: impl FnMut() -> Box<dyn Transport>) {
    let mut conn = connect();
    hello(conn.as_mut());
    keys(conn.as_mut(), &[typing("Kanji"), vec![ctrl_j()]].concat());
    let response = conn
        .call(&Request::Reset, common::CALL_TIMEOUT)
        .expect("Reset is answered");
    let Response::Output(output) = response else {
        panic!("{response:?}");
    };
    assert_eq!(output.commit, "漢字");
    assert_eq!(output.preedit, "");
    let after = keys(conn.as_mut(), &typing("ka"));
    assert_eq!(after.preedit, "ka", "the context goes on after Reset");
}

/// An unmappable key (no keysym) passes and leaves the preedit alone
fn unmappable_keys_pass(mut connect: impl FnMut() -> Box<dyn Transport>) {
    let mut conn = connect();
    hello(conn.as_mut());
    let typed = keys(conn.as_mut(), &typing("ka"));
    // VK 0xFF with no character has no keysym.
    let none = key(conn.as_mut(), common::press(0xFF, 0, 0, 0));
    assert!(!none.eaten && !none.forward);
    assert_eq!(none.preedit, typed.preedit);
}

fn in_process(fixture: &Fixture) -> (Server, impl Fn(&Server) -> Box<dyn Transport>) {
    (Server::start(fixture.config()), |server: &Server| {
        Box::new(server.connect_in_process()) as Box<dyn Transport>
    })
}

#[test]
fn keystroke_table_in_process() {
    let fixture = Fixture::new("keystroke-table-in-process");
    let (server, connect) = in_process(&fixture);
    keystroke_table(|| connect(&server));
    server.shutdown();
}

#[test]
fn e14_connections_stay_apart_in_process() {
    let fixture = Fixture::new("e14-in-process");
    let (server, connect) = in_process(&fixture);
    e14_connections_stay_apart(|| connect(&server));
    server.shutdown();
}

#[test]
fn reset_commits_the_preedit_in_process() {
    let fixture = Fixture::new("reset-in-process");
    let (server, connect) = in_process(&fixture);
    reset_commits_the_preedit(|| connect(&server));
    server.shutdown();
}

#[test]
fn unmappable_keys_pass_in_process() {
    let fixture = Fixture::new("unmappable-in-process");
    let (server, connect) = in_process(&fixture);
    unmappable_keys_pass(|| connect(&server));
    server.shutdown();
}

#[cfg(windows)]
mod pipe {
    use super::*;
    use common::RunningServer;

    fn over_the_pipe(name: &str, body: fn(&mut dyn FnMut() -> Box<dyn Transport>)) {
        let fixture = Fixture::new(name);
        let server = RunningServer::start(&fixture, name);
        body(&mut || Box::new(server.connect()) as Box<dyn Transport>);
    }

    #[test]
    fn keystroke_table_over_the_pipe() {
        over_the_pipe("keystroke-table-pipe", |connect| keystroke_table(connect));
    }

    #[test]
    fn e14_connections_stay_apart_over_the_pipe() {
        over_the_pipe("e14-pipe", |connect| e14_connections_stay_apart(connect));
    }

    #[test]
    fn reset_commits_the_preedit_over_the_pipe() {
        over_the_pipe("reset-pipe", |connect| reset_commits_the_preedit(connect));
    }

    #[test]
    fn unmappable_keys_pass_over_the_pipe() {
        over_the_pipe("unmappable-pipe", |connect| unmappable_keys_pass(connect));
    }
}
