// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! E6: stopping the server (`Request::Stop`, `sekka-server.exe --stop`)
//!
//! A server asked to stop answers `Stopping`, finishes the requests queued
//! before the stop, saves the user dictionary and ends; later requests get
//! `Disconnected`. A word registered before the stop is still there when a
//! new server opens the same user dictionary. In process everywhere, and with
//! the real `sekka-server.exe` and its pipe on Windows.

mod common;

use common::{ctrl_j, ctrl_r, enter, hello, key, keys, letter, typing, Fixture, CALL_TIMEOUT};
use sekka_protocol::{CallError, KeyInput, Request, Response, Transport};
use sekka_server::{Server, ServerConfig};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// The keys that type `text` and then press Ctrl-J
fn converted(text: &str) -> Vec<KeyInput> {
    [typing(text), vec![ctrl_j()]].concat()
}

/// Registers 石火 for せっか on `conn`: `Sekka` Ctrl-J Ctrl-R `Seki` Ctrl-J
/// `Ka` Ctrl-J Enter (as `registration.rs` does)
fn register_sekka(conn: &mut dyn Transport) {
    assert_eq!(keys(conn, &converted("Sekka")).preedit, "赤化");
    let begun = key(conn, ctrl_r());
    assert!(begun.registration.is_some(), "Ctrl-R registers: {begun:?}");
    keys(conn, &converted("Seki"));
    let assembled = keys(conn, &converted("Ka"));
    assert_eq!(assembled.preedit, "石火");
    let done = key(conn, enter());
    assert_eq!(done.commit, "石火");
    assert_eq!(done.registration, None);
}

/// The preedit `Sekka` Ctrl-J leaves on a new connection that said hello
fn sekka_converts_to(conn: &mut dyn Transport) -> String {
    hello(conn);
    keys(conn, &converted("Sekka")).preedit
}

/// Sends `Stop` and checks the answer is `Stopping`
fn stop(conn: &mut dyn Transport) {
    assert_eq!(
        conn.call(&Request::Stop, CALL_TIMEOUT),
        Ok(Response::Stopping)
    );
}

/// E6: a word registered on one connection, a `Stop` from another; the
/// server ends and later requests (old connections and new ones) get
/// `Disconnected`; a new server on the same user dictionary converts with
/// the registered word
#[test]
fn e6_registered_word_survives_a_stop_in_process() {
    let fixture = Fixture::new("e6-stop-in-process");
    let server = Server::start(fixture.config());
    let mut typist = server.connect_in_process();
    hello(&mut typist);
    register_sekka(&mut typist);

    let mut stopper = server.connect_in_process();
    hello(&mut stopper);
    stop(&mut stopper);
    assert!(
        server.wait_stopped(CALL_TIMEOUT),
        "the owner thread ends after Stop"
    );
    assert_eq!(
        typist.call(&Request::ProcessKey(letter('k')), CALL_TIMEOUT),
        Err(CallError::Disconnected)
    );
    assert_eq!(
        stopper.call(&Request::Reset, CALL_TIMEOUT),
        Err(CallError::Disconnected)
    );
    let mut late = server.connect_in_process();
    assert_eq!(
        late.call(&Request::Reset, CALL_TIMEOUT),
        Err(CallError::Disconnected)
    );
    drop((typist, stopper, late));
    server.shutdown();

    let server = Server::start(fixture.config());
    let mut conn = server.connect_in_process();
    assert_eq!(sekka_converts_to(&mut conn), "石火");
    drop(conn);
    server.shutdown();
}

/// E6: a key another connection sent before the `Stop` is answered before the
/// server stops
#[test]
fn e6_keys_queued_before_a_stop_are_answered_in_process() {
    let fixture = Fixture::new("e6-queued-in-process");
    // Every answer but Hello's takes this long, so the key is still being
    // answered when the Stop is queued behind it.
    let server = Server::start(ServerConfig {
        reply_delay: Duration::from_millis(400),
        ..fixture.config()
    });
    let mut typist = server.connect_in_process();
    hello(&mut typist);
    let mut stopper = server.connect_in_process();
    hello(&mut stopper);

    let (sending, sent) = mpsc::channel();
    let typing = thread::spawn(move || {
        sending.send(()).unwrap();
        let answer = typist.call(&Request::ProcessKey(letter('k')), CALL_TIMEOUT);
        (answer, typist)
    });
    sent.recv().unwrap();
    // The key goes into the owner thread's queue right after the signal.
    thread::sleep(Duration::from_millis(150));
    stop(&mut stopper);
    let (answer, mut typist) = typing.join().unwrap();
    match answer {
        Ok(Response::Output(output)) => assert_eq!(output.preedit, "k"),
        other => panic!("the key queued before Stop is answered: {other:?}"),
    }
    assert!(server.wait_stopped(CALL_TIMEOUT));
    assert_eq!(
        typist.call(&Request::ProcessKey(letter('a')), CALL_TIMEOUT),
        Err(CallError::Disconnected)
    );
    drop((typist, stopper));
    server.shutdown();
}

#[cfg(windows)]
mod pipe {
    use super::*;
    use common::RunningServer;
    use std::process::Command;

    /// Runs `sekka-server.exe` (`CARGO_BIN_EXE_sekka-server`) with `args` and
    /// returns its exit code
    fn server_exe(args: &[&str]) -> Option<i32> {
        Command::new(env!("CARGO_BIN_EXE_sekka-server"))
            .args(args)
            .status()
            .expect("run sekka-server.exe")
            .code()
    }

    /// `sekka-server.exe --stop --endpoint-suffix <suffix>`
    fn stop_exe(suffix: &str) -> Option<i32> {
        server_exe(&["--stop", "--endpoint-suffix", suffix])
    }

    /// E6 with the real exe: a word registered over the pipe, then
    /// `sekka-server.exe --stop` exits with 0, the server process has ended,
    /// and a new server on the same user dictionary converts with the word
    #[test]
    fn e6_stop_exe_saves_and_ends_the_server() {
        let name = "e6-stop-exe";
        let fixture = Fixture::new(name);
        let mut server = RunningServer::start(&fixture, name);
        let mut typist = server.connect();
        hello(&mut typist);
        register_sekka(&mut typist);

        assert_eq!(stop_exe(&server.suffix), Some(0));
        let exited = server.wait_exit(Duration::from_secs(5));
        assert!(
            exited.is_some_and(|status| status.success()),
            "the server ended by itself with 0: {exited:?}"
        );
        assert!(
            typist
                .call(&Request::ProcessKey(letter('k')), CALL_TIMEOUT)
                .is_err(),
            "the old connection is closed"
        );
        drop(typist);
        drop(server);

        let server = RunningServer::start(&fixture, name);
        let mut conn = server.connect();
        assert_eq!(sekka_converts_to(&mut conn), "石火");
    }

    /// `--stop` with no server at the endpoint exits with 0
    #[test]
    fn e6_stop_exe_without_a_server_is_zero() {
        assert_eq!(
            stop_exe(&RunningServer::endpoint_suffix("e6-no-server")),
            Some(0)
        );
    }

    /// `--stop` with a server argument is a bad command line (2)
    #[test]
    fn e6_stop_exe_refuses_server_arguments() {
        let code = server_exe(&["--stop", "--master-dict", "master-dict.db"]);
        assert_eq!(code, Some(2));
    }
}
