// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The full master dictionary the installer ships, as the CI builds it on
//! Linux (`installer/master-dict.sh`), opened by the server
//!
//! The dictionary format is little-endian, so a `master-dict.db` written on
//! Linux must convert on Windows the same way. The root CI's `master-dict`
//! job builds it on ubuntu and the `windows-sekka` job runs this test with
//! `SEKKA_FULL_MASTER_DICT` set to the downloaded file.

// This test talks to the server in process only, so on Windows the shared
// module's re-export of the pipe helper (`RunningServer`) goes unused here.
#[allow(unused_imports)]
mod common;

use common::{ctrl_j, hello, keys, typing, Fixture};
use sekka_protocol::{Output, Transport};
use sekka_server::Server;
use std::path::PathBuf;

/// The environment variable that names the full master dictionary
const FULL_MASTER_DICT: &str = "SEKKA_FULL_MASTER_DICT";

/// The full master dictionary; a missing variable or file fails the test, so
/// a run with `--ignored` never passes without the dictionary
fn full_master_dict() -> PathBuf {
    let path = std::env::var_os(FULL_MASTER_DICT).unwrap_or_else(|| {
        panic!("{FULL_MASTER_DICT} is not set: point it at the full master-dict.db")
    });
    let path = PathBuf::from(path);
    assert!(
        path.is_file(),
        "{FULL_MASTER_DICT} names no file: {}",
        path.display()
    );
    path
}

/// Types `text`, presses Ctrl-J once, then once more, and returns both outputs
/// (the staged first candidate, then the candidate window)
fn convert(conn: &mut dyn Transport, text: &str) -> (Output, Output) {
    let staged = keys(conn, &[typing(text), vec![ctrl_j()]].concat());
    let window = keys(conn, &[ctrl_j()]);
    (staged, window)
}

// Ignored by default: it needs the full dictionary (about 62 MB, built from
// SKK-JISYO.L by the CI's `master-dict` job), which a plain `cargo test` does
// not have. The `windows-sekka` CI job runs it with `--ignored`.
#[test]
#[ignore = "needs SEKKA_FULL_MASTER_DICT (the CI's master-dict artifact)"]
fn e12_a_master_dictionary_built_on_linux_converts() {
    let fixture = Fixture::new("e12-full-dict");
    let mut config = fixture.config();
    config.master_dict = Some(full_master_dict());
    let server = Server::start(config);

    let mut conn = server.connect_in_process();
    hello(&mut conn);
    let (kanji, _) = convert(&mut conn, "Kanji");
    assert_eq!(kanji.preedit, "漢字", "Kanji Ctrl-J: {kanji:?}");

    let mut conn = server.connect_in_process();
    hello(&mut conn);
    let (staged, window) = convert(&mut conn, "kanJi");
    let shown = window
        .candidates
        .as_ref()
        .map(|page| page.candidates.clone())
        .unwrap_or_default();
    assert!(
        staged.preedit == "感じ" || shown.iter().any(|c| c == "感じ"),
        "kanJi Ctrl-J offers no 感じ: staged {staged:?}, window {window:?}"
    );
}
