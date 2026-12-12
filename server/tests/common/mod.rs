// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Helpers shared by the server's integration tests: a small master
//! dictionary, Windows key events, and (on Windows) a real `sekka-server.exe`

// Each test file uses its own part of this module.
#![allow(dead_code)]

use sekka::dictionary::dict_format::write_dict;
use sekka::dictionary::DictEntry;
use sekka_protocol::{KeyInput, Output, Request, Response, Transport, Verdict, PROTOCOL_VERSION};
use sekka_server::ServerConfig;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a test waits for any one answer (debug builds on a CI runner)
pub const CALL_TIMEOUT: Duration = Duration::from_secs(5);

pub const SHIFT: u32 = 0x1;
pub const CTRL: u32 = 0x4;

/// The key table of fcitx5-sekka's docs/usage.md: what is typed before Ctrl-J,
/// and the preedit Ctrl-J leaves (the last two rows are symbol rules)
pub const KEYSTROKE_TABLE: [(&str, &str); 7] = [
    ("kanji", "かんじ"),
    ("Kanji", "漢字"),
    ("kanJi", "感じ"),
    ("OkonaU", "行う"),
    ("KAnji", "漢字"),
    ("zk", "↑"),
    ("c1", "①"),
];

/// A scratch folder with a small master dictionary, removed on drop
pub struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    /// A fresh folder for the test `name`
    pub fn new(name: &str) -> Fixture {
        let dir =
            std::env::temp_dir().join(format!("sekka-server-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create the scratch folder");
        write_master_dict(&dir.join("master-dict.db"));
        Fixture { dir }
    }

    pub fn master_dict(&self) -> PathBuf {
        self.dir.join("master-dict.db")
    }

    /// A user dictionary that does not exist yet
    pub fn user_dict(&self) -> PathBuf {
        self.dir.join("user").join("user-dict.db")
    }

    pub fn config(&self) -> ServerConfig {
        ServerConfig {
            master_dict: Some(self.master_dict()),
            user_dict: Some(self.user_dict()),
            settings: Some(self.settings()),
            reply_delay: Duration::ZERO,
            dictionary_open_delay: Duration::ZERO,
        }
    }

    /// The settings file, which does not exist until [`Fixture::write_settings`]
    /// writes it (so the developer's `%APPDATA%` settings never reach a test)
    pub fn settings(&self) -> PathBuf {
        self.dir.join("settings").join("config.json")
    }

    /// Writes `json` (a JSON object such as `{"SandS": true}`) as the settings file
    pub fn write_settings(&self, json: &str) {
        let path = self.settings();
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("create the folder");
        std::fs::write(&path, json).expect("write the settings file");
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The candidates of こう in the test dictionary, in order
pub const KOU: [&str; 15] = [
    "高", "後", "交", "公", "光", "口", "工", "功", "効", "好", "孝", "校", "構", "港", "項",
];

/// The headwords word registration is tried with, as fcitx5-sekka's end-to-end
/// tests (`e2e/test_word_registration.py`) use them: `Sekka` Ctrl-J stages
/// 赤化, Ctrl-R registers a word for せっか, and `Seki` Ctrl-J, `Ka` Ctrl-J
/// assemble 石火 (`Ishi` Ctrl-J for a nested step)
pub const REGISTRATION_HEADWORDS: [(&str, &[&str]); 4] = [
    ("せっか", &["赤化"]),
    ("せき", &["石", "席"]),
    ("か", &["火"]),
    ("いし", &["石"]),
];

/// Writes the headwords the docs/usage.md key table converts with, the ones
/// the candidate window tests page, narrow and reselect with, and the ones word
/// registration is tried with
fn write_master_dict(path: &Path) {
    let words = |list: &[&str]| list.iter().map(|w| DictEntry::new(*w)).collect::<Vec<_>>();
    let mut entries = BTreeMap::new();
    entries.insert("かんじ".to_string(), words(&["漢字", "感じ", "幹事"]));
    entries.insert("かんj".to_string(), words(&["感"]));
    entries.insert("おこなu".to_string(), words(&["行"]));
    // Two pages and a short last page with the default seven selection keys
    entries.insert("こう".to_string(), words(&KOU));
    // One candidate only
    entries.insert("ねこ".to_string(), words(&["猫"]));
    // Hint narrowing: かんどう narrowed by あいだ's 間 is 間道
    entries.insert("かんどう".to_string(), words(&["感動", "間道", "勘当"]));
    entries.insert("あいだ".to_string(), words(&["間"]));
    for (reading, list) in REGISTRATION_HEADWORDS {
        entries.insert(reading.to_string(), words(list));
    }
    write_dict(path, &entries).expect("write the master dictionary");
}

/// A key press: virtual key, the character with the modifiers as they are,
/// the character with Ctrl and Alt released, and the modifiers
pub fn press(vk: u32, ch: u32, ch_plain: u32, modifiers: u32) -> KeyInput {
    KeyInput {
        vk,
        scan_code: 0,
        extended: false,
        is_release: false,
        modifiers,
        ch,
        ch_plain,
    }
}

/// The release of a press
pub fn release(key: KeyInput) -> KeyInput {
    KeyInput {
        is_release: true,
        ..key
    }
}

/// The press of one ASCII letter, with Shift when it is uppercase
pub fn letter(c: char) -> KeyInput {
    let shift = if c.is_ascii_uppercase() { SHIFT } else { 0 };
    press(c.to_ascii_uppercase() as u32, c as u32, c as u32, shift)
}

/// The press of `;` (VK_OEM_1 on a US layout)
pub fn semicolon() -> KeyInput {
    press(0xBA, ';' as u32, ';' as u32, 0)
}

/// The presses and releases that type `text` (ASCII letters and `;`)
pub fn typing(text: &str) -> Vec<KeyInput> {
    text.chars()
        .flat_map(|c| {
            let key = if c == ';' { semicolon() } else { letter(c) };
            [key, release(key)]
        })
        .collect()
}

/// Ctrl and a letter as Windows reports it: `ToUnicodeEx` gives the control
/// character with Ctrl down (Ctrl+J is LF), the letter with Ctrl released
pub fn ctrl(c: char) -> KeyInput {
    let lower = c.to_ascii_lowercase();
    press(
        lower.to_ascii_uppercase() as u32,
        lower as u32 & 0x1F,
        lower as u32,
        CTRL,
    )
}

/// Space, with SandS the key that is Shift while it is held
pub fn space() -> KeyInput {
    press(0x20, ' ' as u32, ' ' as u32, 0)
}

/// Tab
pub fn tab() -> KeyInput {
    press(0x09, 0x09, 0x09, 0)
}

/// A digit key of the top row
pub fn digit(c: char) -> KeyInput {
    assert!(c.is_ascii_digit());
    press(c as u32, c as u32, c as u32, 0)
}

/// Ctrl+O as Windows reports it
pub fn ctrl_o() -> KeyInput {
    ctrl('o')
}

/// Ctrl+J as Windows reports it: `ToUnicodeEx` gives LF with Ctrl down
pub fn ctrl_j() -> KeyInput {
    press(0x4A, 0x0A, 'j' as u32, CTRL)
}

/// Enter
pub fn enter() -> KeyInput {
    press(0x0D, 0x0D, 0x0D, 0)
}

/// Esc
pub fn escape() -> KeyInput {
    press(0x1B, 0x1B, 0x1B, 0)
}

/// BackSpace
pub fn backspace() -> KeyInput {
    press(0x08, 0x08, 0x08, 0)
}

/// Ctrl+R (word registration) as Windows reports it
pub fn ctrl_r() -> KeyInput {
    ctrl('r')
}

/// Ctrl+G (cancel) as Windows reports it
pub fn ctrl_g() -> KeyInput {
    ctrl('g')
}

/// A navigation key as Windows reports it: an extended key with no character
fn navigation(vk: u32, scan_code: u32) -> KeyInput {
    KeyInput {
        scan_code,
        extended: true,
        ..press(vk, 0, 0, 0)
    }
}

/// ← (VK_LEFT)
pub fn left() -> KeyInput {
    navigation(0x25, 0x4B)
}

/// → (VK_RIGHT)
pub fn right() -> KeyInput {
    navigation(0x27, 0x4D)
}

/// Home (VK_HOME)
pub fn home() -> KeyInput {
    navigation(0x24, 0x47)
}

/// End (VK_END)
pub fn end() -> KeyInput {
    navigation(0x23, 0x4F)
}

/// Delete (VK_DELETE)
pub fn delete() -> KeyInput {
    navigation(0x2E, 0x53)
}

/// A click on the candidate at absolute `index`, returning the output
pub fn click(conn: &mut dyn Transport, index: u32) -> Output {
    match conn.call(&Request::Click { index }, CALL_TIMEOUT) {
        Ok(Response::Output(output)) => output,
        other => panic!("Click {index}: {other:?}"),
    }
}

/// Asks the server to read the settings file again and returns the notice
/// of its `Reloaded`
pub fn reload(conn: &mut dyn Transport) -> Option<String> {
    match conn.call(&Request::ReloadSettings, CALL_TIMEOUT) {
        Ok(Response::Reloaded { notice }) => notice,
        other => panic!("ReloadSettings: {other:?}"),
    }
}

/// Says hello and checks the server speaks this protocol with no complaint
pub fn hello(conn: &mut dyn Transport) {
    let response = conn
        .call(
            &Request::Hello {
                version: PROTOCOL_VERSION,
            },
            CALL_TIMEOUT,
        )
        .expect("Hello is answered");
    assert_eq!(
        response,
        Response::Hello {
            version: PROTOCOL_VERSION,
            notice: None
        }
    );
}

/// Sends a key the way the TIP does (TestKey, then ProcessKey) and returns
/// the output, checking that the test stage foretold the real one
pub fn key(conn: &mut dyn Transport, key: KeyInput) -> Output {
    let verdict = match conn.call(&Request::TestKey(key), CALL_TIMEOUT) {
        Ok(Response::Verdict(verdict)) => verdict,
        other => panic!("TestKey {key:?}: {other:?}"),
    };
    let output = match conn.call(&Request::ProcessKey(key), CALL_TIMEOUT) {
        Ok(Response::Output(output)) => output,
        other => panic!("ProcessKey {key:?}: {other:?}"),
    };
    let expected = match (output.eaten, output.forward) {
        (false, _) => Verdict::Pass,
        (true, false) => Verdict::Eat,
        (true, true) => Verdict::CommitThenForward,
    };
    assert_eq!(
        verdict, expected,
        "TestKey and ProcessKey disagree on {key:?}"
    );
    output
}

/// Sends every key and returns the last output
pub fn keys(conn: &mut dyn Transport, keys: &[KeyInput]) -> Output {
    let mut last = Output::default();
    for k in keys {
        last = key(conn, *k);
    }
    last
}

/// `target/<profile>/`: the folder of the workspace's exes
///
/// The nearest folder above this test's exe that holds `sekka-server.exe`.
/// With cargo's older build layout that is the parent of the test exe's
/// folder (`target/<profile>/deps/`); the current layout puts test exes deeper
/// (`target/<profile>/build/<package>/<hash>/out/`), so the folders are
/// searched upwards instead of counted.
pub fn target_dir() -> PathBuf {
    let exe = std::env::current_exe().expect("the test's own path");
    let server = format!("sekka-server{}", std::env::consts::EXE_SUFFIX);
    exe.ancestors()
        .skip(1)
        .find(|dir| dir.join(&server).is_file())
        .or_else(|| exe.parent().and_then(Path::parent))
        .expect("the test exe sits under target/<profile>/")
        .to_path_buf()
}

#[test]
fn target_dir_holds_the_server_exe() {
    let server = format!("sekka-server{}", std::env::consts::EXE_SUFFIX);
    assert!(
        target_dir().join(server).is_file(),
        "{}",
        target_dir().display()
    );
}

#[cfg(windows)]
pub use pipe::RunningServer;

#[cfg(windows)]
mod pipe {
    use super::{target_dir, Fixture};
    use sekka_protocol::{current_user_sid, CallError, Endpoint, PipeClient};
    use std::process::{Child, Command, ExitStatus};
    use std::time::{Duration, Instant};

    /// A `sekka-server.exe` of its own endpoint, killed on drop
    pub struct RunningServer {
        child: Child,
        pub endpoint: Endpoint,
        /// The `--endpoint-suffix` it was started with
        pub suffix: String,
    }

    impl RunningServer {
        /// The suffix of the endpoint a test called `name` uses
        pub fn endpoint_suffix(name: &str) -> String {
            format!("test-{}-{name}", std::process::id())
        }

        /// Starts `target/<profile>/sekka-server.exe` on the fixture's
        /// dictionaries and settings file, at an endpoint only this test uses
        pub fn start(fixture: &Fixture, name: &str) -> RunningServer {
            RunningServer::spawn(fixture, name, true)
        }

        /// [`RunningServer::start`] with no `--master-dict`, so the master
        /// dictionary is the settings' `DictionaryPath` (or the default)
        pub fn start_without_master_dict(fixture: &Fixture, name: &str) -> RunningServer {
            RunningServer::spawn(fixture, name, false)
        }

        fn spawn(fixture: &Fixture, name: &str, master_dict: bool) -> RunningServer {
            let suffix = RunningServer::endpoint_suffix(name);
            let sid = current_user_sid().expect("the user's SID");
            let endpoint = Endpoint::for_user(&sid, Some(&suffix));
            let exe = target_dir().join("sekka-server.exe");
            let mut command = Command::new(&exe);
            command.arg("--endpoint-suffix").arg(&suffix);
            if master_dict {
                command.arg("--master-dict").arg(fixture.master_dict());
            }
            let child = command
                .arg("--user-dict")
                .arg(fixture.user_dict())
                .arg("--settings")
                .arg(fixture.settings())
                .spawn()
                .unwrap_or_else(|e| panic!("start {} (cargo build first): {e}", exe.display()));
            RunningServer {
                child,
                endpoint,
                suffix,
            }
        }

        /// Waits at most `timeout` for the server process to end by itself;
        /// how it exited, or `None` when it is still running
        pub fn wait_exit(&mut self, timeout: Duration) -> Option<ExitStatus> {
            let deadline = Instant::now() + timeout;
            loop {
                match self.child.try_wait() {
                    Ok(Some(status)) => return Some(status),
                    Ok(None) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    _ => return None,
                }
            }
        }

        /// A new pipe connection, waiting for the server to come up
        pub fn connect(&self) -> PipeClient {
            let deadline = Instant::now() + Duration::from_secs(20);
            loop {
                match PipeClient::connect(&self.endpoint, Duration::from_secs(5)) {
                    Ok(client) => return client,
                    Err(CallError::Disconnected) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    Err(e) => panic!("connect to {}: {e}", self.endpoint.pipe_name),
                }
            }
        }
    }

    impl Drop for RunningServer {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
