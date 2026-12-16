// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The TIP's decisions against a real server: the key table, committing
//! before a forwarded key, a slow server, a server that goes away, word
//! registration, a CUAS context, SandS, the notice of a reload of the
//! settings, the candidate layout, and (on Windows) servers started by two
//! TIPs at once
//!
//! Every test drives [`Client`] the way TSF does: the test stage first, the
//! real stage only when the test stage said so, and a key that is not eaten
//! reaches the application after the edit is written. After each stage the
//! pending notice is taken and shown, as the text service does. A small
//! document model records what the application ends up with, in order, and
//! the notices the user saw.
//!
//! On every platform the server runs in this process; on Windows the same
//! tests also run over the pipe of a real `sekka-server.exe` (`cargo build
//! --workspace` first).

use sekka::dictionary::dict_format::write_dict;
use sekka::dictionary::DictEntry;
use sekka_protocol::{
    CallError, CandidateLayout, KeyInput, Output, PreeditState, Request, Response, Transport,
    PROTOCOL_VERSION,
};
use sekka_server::{Server, ServerConfig};
use sekka_tip::client::{
    Client, ClientConfig, Connector, KeyAction, RegistrationView, View, SERVER_DOWN_NOTICE,
};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

const SHIFT: u32 = 0x1;
const CTRL: u32 = 0x4;

/// The key table of fcitx5-sekka's docs/usage.md: what is typed before Ctrl-J,
/// and the preedit Ctrl-J leaves
const KEY_TABLE: [(&str, &str); 4] = [
    ("kanji", "かんじ"),
    ("Kanji", "漢字"),
    ("kanJi", "感じ"),
    ("KAnji", "漢字"),
];

/// A scratch folder with a small master dictionary, removed on drop
struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Fixture {
        let dir =
            std::env::temp_dir().join(format!("sekka-tip-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create the scratch folder");
        let words = |list: &[&str]| list.iter().map(|w| DictEntry::new(*w)).collect::<Vec<_>>();
        let mut entries = BTreeMap::new();
        entries.insert("かんじ".to_string(), words(&["漢字", "感じ", "幹事"]));
        entries.insert("かんj".to_string(), words(&["感"]));
        // Word registration, as the server's tests try it: `Sekka` Ctrl-J
        // stages 赤化, and `Seki` Ctrl-J, `Ka` Ctrl-J assemble 石火.
        entries.insert("せっか".to_string(), words(&["赤化"]));
        entries.insert("せき".to_string(), words(&["石", "席"]));
        entries.insert("か".to_string(), words(&["火"]));
        write_dict(&dir.join("master-dict.db"), &entries).expect("write the master dictionary");
        Fixture { dir }
    }

    fn master_dict(&self) -> PathBuf {
        self.dir.join("master-dict.db")
    }

    fn user_dict(&self) -> PathBuf {
        self.dir.join("user").join("user-dict.db")
    }

    fn config(&self) -> ServerConfig {
        ServerConfig {
            master_dict: Some(self.master_dict()),
            user_dict: Some(self.user_dict()),
            // Not there: the developer's own settings never reach a test
            settings: Some(self.dir.join("settings").join("config.json")),
            reply_delay: Duration::ZERO,
            dictionary_open_delay: Duration::ZERO,
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn press(vk: u32, ch: u32, ch_plain: u32, modifiers: u32) -> KeyInput {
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

fn release(key: KeyInput) -> KeyInput {
    KeyInput {
        is_release: true,
        ..key
    }
}

fn letter(c: char) -> KeyInput {
    let shift = if c.is_ascii_uppercase() { SHIFT } else { 0 };
    press(c.to_ascii_uppercase() as u32, c as u32, c as u32, shift)
}

/// Ctrl+J as Windows reports it: `ToUnicodeEx` gives LF with Ctrl down
fn ctrl_j() -> KeyInput {
    press(0x4A, 0x0A, 'j' as u32, CTRL)
}

fn enter() -> KeyInput {
    press(0x0D, 0x0D, 0x0D, 0)
}

fn tab() -> KeyInput {
    press(0x09, 0x09, 0x09, 0)
}

/// Ctrl+`c` as Windows reports it: the control character with Ctrl down
fn ctrl(c: char) -> KeyInput {
    press(
        c.to_ascii_uppercase() as u32,
        c as u32 & 0x1F,
        c as u32,
        CTRL,
    )
}

/// Ctrl+R (word registration)
fn ctrl_r() -> KeyInput {
    ctrl('r')
}

/// Ctrl+G (cancel)
fn ctrl_g() -> KeyInput {
    ctrl('g')
}

fn escape() -> KeyInput {
    press(0x1B, 0x1B, 0x1B, 0)
}

/// ← (VK_LEFT): an extended key with no character
fn left() -> KeyInput {
    KeyInput {
        scan_code: 0x4B,
        extended: true,
        ..press(0x25, 0, 0, 0)
    }
}

/// What the application ends up with: the text written into it (commits and
/// the keys that reached it, in order) and the composition it shows; the
/// notices popped up over it, in order; and what the candidate window and
/// the guide show
#[derive(Default)]
struct Document {
    text: String,
    preedit: String,
    cursor: u32,
    state: PreeditState,
    notices: Vec<String>,
    view: View,
    /// The key messages the application received, virtual key and whether a
    /// key-up (filled by the CUAS tests)
    keys: Vec<(u32, bool)>,
}

/// One key through the client the way TSF calls it, returning the test
/// stage's answer and whether the real stage ate the key
fn tsf_key<C: Connector>(
    client: &mut Client<C>,
    doc: &mut Document,
    key: KeyInput,
    shown: &str,
) -> (bool, bool) {
    let tested = client.test_key(key);
    // The text service shows the notice after the test stage as well: a key
    // the test stage passes never reaches the real stage.
    doc.notices.extend(client.take_notice());
    let eaten = if tested {
        let action = client.process_key(key);
        if let Some(edit) = action.edit {
            doc.text.push_str(&edit.commit);
            doc.preedit = edit.preedit;
            doc.cursor = edit.cursor;
            doc.state = edit.state;
        }
        doc.view = action.view;
        doc.notices.extend(client.take_notice());
        action.eaten
    } else {
        false
    };
    if !eaten && !key.is_release {
        doc.text.push_str(shown);
    }
    (tested, eaten)
}

/// Types ASCII letters, presses and releases
fn type_text<C: Connector>(client: &mut Client<C>, doc: &mut Document, text: &str) {
    for c in text.chars() {
        let key = letter(c);
        tsf_key(client, doc, key, &c.to_string());
        tsf_key(client, doc, release(key), "");
    }
}

/// A server in this process that tests can stop and start again
#[derive(Clone)]
struct InProcess {
    server: Rc<RefCell<Option<Server>>>,
    starts: Rc<Cell<usize>>,
}

impl InProcess {
    fn start(config: ServerConfig) -> InProcess {
        InProcess {
            server: Rc::new(RefCell::new(Some(Server::start(config)))),
            starts: Rc::new(Cell::new(0)),
        }
    }

    fn none() -> InProcess {
        InProcess {
            server: Rc::new(RefCell::new(None)),
            starts: Rc::new(Cell::new(0)),
        }
    }

    fn stop(&self) {
        if let Some(server) = self.server.borrow_mut().take() {
            server.shutdown();
        }
    }

    fn restart(&self, config: ServerConfig) {
        self.stop();
        *self.server.borrow_mut() = Some(Server::start(config));
    }
}

impl Connector for InProcess {
    fn connect(&mut self, _timeout: Duration) -> Result<Box<dyn Transport>, CallError> {
        match self.server.borrow().as_ref() {
            Some(server) => Ok(Box::new(server.connect_in_process())),
            None => Err(CallError::Disconnected),
        }
    }

    fn start_server(&mut self) {
        self.starts.set(self.starts.get() + 1);
    }
}

// --- bodies shared by the in-process and the pipe tests ---

/// Each row of the key table: the preedit after Ctrl-J, then Enter commits
/// it first and the Enter itself reaches the application
fn key_table<C: Connector>(mut new_client: impl FnMut() -> Client<C>) {
    for (typed, expected) in KEY_TABLE {
        let mut client = new_client();
        let mut doc = Document::default();
        type_text(&mut client, &mut doc, typed);
        assert_eq!(doc.preedit, typed, "{typed}: the romaji is the preedit");

        let (tested, eaten) = tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
        assert!(tested && eaten, "{typed}: Ctrl-J is eaten");
        assert_eq!(doc.preedit, expected, "{typed} + Ctrl-J");
        assert_eq!(
            doc.cursor as usize,
            expected.chars().count(),
            "{typed}: cursor at the end, in UTF-16 units"
        );
        assert_eq!(doc.text, "", "{typed}: Ctrl-J commits nothing");

        let (tested, eaten) = tsf_key(&mut client, &mut doc, enter(), "⏎");
        assert!(
            tested,
            "{typed}: the test stage takes Enter (commit, then forward)"
        );
        assert!(!eaten, "{typed}: Enter is not eaten (pfEaten=FALSE)");
        assert_eq!(
            doc.text,
            format!("{expected}⏎"),
            "{typed}: the word first, then Enter"
        );
        assert_eq!(doc.preedit, "", "{typed}: the composition is closed");
        assert!(doc.notices.is_empty(), "{typed}: {:?}", doc.notices);
    }
}

/// With no preedit, Ctrl-J and Enter are what libsekka makes of them: passed
/// on untouched, as on Linux
fn empty_preedit<C: Connector>(
    mut new_client: impl FnMut() -> Client<C>,
    mut raw: Box<dyn Transport>,
) {
    let timeout = Duration::from_secs(5);
    let hello = raw.call(
        &Request::Hello {
            version: sekka_protocol::PROTOCOL_VERSION,
        },
        timeout,
    );
    assert!(matches!(hello, Ok(Response::Hello { .. })), "{hello:?}");
    for (key, shown) in [(ctrl_j(), "^J"), (enter(), "⏎")] {
        let server = raw.call(&Request::ProcessKey(key), timeout);
        let Ok(Response::Output(server)) = server else {
            panic!("{server:?}");
        };
        assert_eq!(
            server,
            Output::default(),
            "{shown}: libsekka passes it and changes nothing"
        );

        let mut client = new_client();
        let mut doc = Document::default();
        let (tested, eaten) = tsf_key(&mut client, &mut doc, key, shown);
        assert!(!tested && !eaten, "{shown}: passed in the test stage");
        assert_eq!(doc.text, shown, "{shown}: the application gets the key");
        assert_eq!(doc.preedit, "");
        // An application that skips the test stage gets the same answer.
        let action = client.process_key(key);
        assert!(
            !action.eaten && action.edit.is_none(),
            "{shown}: {action:?}"
        );
    }
}

/// A server slower than the key budget: the key is not eaten and goes to the
/// application without waiting for the late answer, and the user is told once
fn slow_server<C: Connector>(mut client: Client<C>) {
    let mut doc = Document::default();
    let started = Instant::now();
    let (tested, eaten) = tsf_key(&mut client, &mut doc, letter('a'), "a");
    let waited = started.elapsed();
    assert!(!tested && !eaten, "the key passes");
    assert!(
        waited < Duration::from_millis(150),
        "gave up after the 100ms budget, not after the 150ms answer: {waited:?}"
    );
    assert_eq!(doc.text, "a", "the application gets the key");
    assert_eq!(
        doc.notices,
        [SERVER_DOWN_NOTICE],
        "told at the key the test stage passed"
    );

    let started = Instant::now();
    let action = client.process_key(letter('b'));
    assert!(!action.eaten, "the real stage alone passes it too");
    assert!(started.elapsed() < Duration::from_millis(150));
    assert_eq!(client.take_notice(), None, "told once per outage");
}

/// The server goes away while a preedit shows: the preedit is committed as it
/// is, the key and the keys after it reach the application, the user is told
/// once
fn server_lost<C: Connector>(mut client: Client<C>, stop: impl FnOnce()) -> (Client<C>, Document) {
    let mut doc = Document::default();
    type_text(&mut client, &mut doc, "Kanji");
    tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
    assert_eq!(doc.preedit, "漢字");
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);

    stop();

    let (tested, eaten) = tsf_key(&mut client, &mut doc, letter('a'), "a");
    assert!(tested, "the real stage gets the key to commit the preedit");
    assert!(!eaten, "the key goes on");
    assert_eq!(
        doc.text, "漢字a",
        "nothing typed is lost, and the order holds"
    );
    assert_eq!(doc.preedit, "", "the composition is closed");
    assert_eq!(doc.notices, [SERVER_DOWN_NOTICE], "told at that key");

    type_text(&mut client, &mut doc, "bc");
    assert_eq!(doc.text, "漢字abc", "later keys pass");
    assert_eq!(doc.notices, [SERVER_DOWN_NOTICE], "told once per outage");
    (client, doc)
}

// --- in process, on every platform ---

fn in_process_client(server: &InProcess) -> Client<InProcess> {
    Client::new(server.clone(), ClientConfig::default())
}

#[test]
fn e4_key_table_in_process() {
    let fixture = Fixture::new("e4-table");
    let server = InProcess::start(fixture.config());
    key_table(|| in_process_client(&server));
    server.stop();
}

#[test]
fn e4_empty_preedit_ctrl_j_and_enter_pass_in_process() {
    let fixture = Fixture::new("e4-empty");
    let server = InProcess::start(fixture.config());
    let raw = server.clone().connect(Duration::from_secs(5)).unwrap();
    empty_preedit(|| in_process_client(&server), raw);
    server.stop();
}

#[test]
fn e8_slow_server_key_passes_in_process() {
    let fixture = Fixture::new("e8-slow");
    let server = InProcess::start(ServerConfig {
        reply_delay: Duration::from_millis(150),
        ..fixture.config()
    });
    slow_server(in_process_client(&server));
    server.stop();
}

#[test]
fn e9_server_lost_commits_the_preedit_in_process() {
    let fixture = Fixture::new("e9-lost");
    let server = InProcess::start(fixture.config());
    let (mut client, mut doc) = server_lost(in_process_client(&server), || server.stop());

    // The server comes back: the next keys connect and convert again.
    server.restart(fixture.config());
    type_text(&mut client, &mut doc, "Kanji");
    assert!(client.is_connected());
    assert_eq!(doc.preedit, "Kanji");
    tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
    assert_eq!(doc.preedit, "漢字");
    assert_eq!(doc.text, "漢字abc");
    server.stop();
}

#[test]
fn commit_then_forward_tab_comes_after_the_word() {
    let fixture = Fixture::new("tab");
    let server = InProcess::start(fixture.config());
    let mut client = in_process_client(&server);
    let mut doc = Document::default();
    type_text(&mut client, &mut doc, "Kanji");
    tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
    let (tested, eaten) = tsf_key(&mut client, &mut doc, tab(), "⇥");
    assert!(
        tested && !eaten,
        "test stage TRUE, real stage pfEaten=FALSE"
    );
    assert_eq!(doc.text, "漢字⇥");
    assert_eq!(doc.preedit, "");
    server.stop();
}

#[test]
fn reset_forgets_the_preedit_without_writing() {
    let fixture = Fixture::new("reset");
    let server = InProcess::start(fixture.config());
    let mut client = in_process_client(&server);
    let mut doc = Document::default();
    type_text(&mut client, &mut doc, "Kanji");
    tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
    client.reset();
    assert_eq!(client.preedit(), "");
    let mut after = Document::default();
    type_text(&mut client, &mut after, "ka");
    assert_eq!(after.text, "", "nothing of the old preedit is written");
    assert_eq!(after.preedit, "ka");
    server.stop();
}

#[test]
fn a_server_notice_is_shown_once() {
    let fixture = Fixture::new("notice");
    let server = InProcess::start(ServerConfig {
        master_dict: Some(fixture.dir.join("missing").join("master-dict.db")),
        ..fixture.config()
    });
    let mut client = in_process_client(&server);
    let mut doc = Document::default();
    type_text(&mut client, &mut doc, "k");
    let [notice] = doc.notices.as_slice() else {
        panic!("the server's notice once: {:?}", doc.notices);
    };
    assert!(notice.contains("マスター辞書"), "{notice}");
    type_text(&mut client, &mut doc, "a");
    assert_eq!(doc.notices.len(), 1, "{:?}", doc.notices);
    server.stop();
}

#[test]
fn a_missing_server_is_started_at_most_once_per_interval() {
    let connector = InProcess::none();
    let mut client = Client::new(
        connector.clone(),
        ClientConfig {
            may_start_server: true,
            ..ClientConfig::default()
        },
    );
    let mut doc = Document::default();
    type_text(&mut client, &mut doc, "ab");
    assert_eq!(
        doc.text, "ab",
        "the keys pass without waiting for the server"
    );
    assert_eq!(connector.starts.get(), 1, "started once in five seconds");
    assert_eq!(doc.notices, [SERVER_DOWN_NOTICE]);

    let mut forbidden = Client::new(connector.clone(), ClientConfig::default());
    let mut doc = Document::default();
    type_text(&mut forbidden, &mut doc, "c");
    assert_eq!(
        connector.starts.get(),
        1,
        "a TIP that may not start never does"
    );
    assert_eq!(doc.notices, [SERVER_DOWN_NOTICE]);
}

/// With no preedit and the server stopped, the test stage passes every key,
/// so the real stage never runs: the user is told at the first key all the
/// same, once, and not again late once the server is back
#[test]
fn a_down_server_is_told_at_the_first_passed_key() {
    let fixture = Fixture::new("down-first-key");
    let server = InProcess::none();
    let mut client = in_process_client(&server);
    let mut doc = Document::default();

    let (tested, eaten) = tsf_key(&mut client, &mut doc, letter('k'), "k");
    assert!(!tested && !eaten, "the key passes in the test stage");
    assert_eq!(doc.text, "k", "the application gets the key");
    assert_eq!(
        doc.notices,
        [SERVER_DOWN_NOTICE],
        "told at the first key, which never reached the real stage"
    );

    type_text(&mut client, &mut doc, "anji");
    assert_eq!(doc.text, "kanji", "later keys pass");
    assert_eq!(doc.notices, [SERVER_DOWN_NOTICE], "told once per outage");

    server.restart(fixture.config());
    let mut doc = Document::default();
    type_text(&mut client, &mut doc, "Kanji");
    tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
    assert_eq!(doc.preedit, "漢字", "converts once the server is back");
    assert!(
        doc.notices.is_empty(),
        "no stale notice once the server is back: {:?}",
        doc.notices
    );
    assert_eq!(client.take_notice(), None);
    server.stop();
}

/// The keys of `Kanji` Ctrl-J Ctrl-J, each letter pressed and released
fn kanji_window_keys() -> Vec<KeyInput> {
    let mut keys = Vec::new();
    for c in "Kanji".chars() {
        keys.push(letter(c));
        keys.push(release(letter(c)));
    }
    keys.extend([ctrl_j(), ctrl_j()]);
    keys
}

/// The server's own answer to `keys` on a fresh connection: the last output
fn server_output(server: &InProcess, keys: &[KeyInput]) -> Output {
    let timeout = Duration::from_secs(5);
    let mut raw = server.clone().connect(timeout).unwrap();
    let hello = raw.call(
        &Request::Hello {
            version: PROTOCOL_VERSION,
        },
        timeout,
    );
    assert!(matches!(hello, Ok(Response::Hello { .. })), "{hello:?}");
    let mut last = Output::default();
    for key in keys {
        match raw.call(&Request::ProcessKey(*key), timeout) {
            Ok(Response::Output(output)) => {
                if !key.is_release {
                    last = output;
                }
            }
            other => panic!("{key:?}: {other:?}"),
        }
    }
    last
}

/// `Kanji` Ctrl-J Ctrl-J through the client, the way TSF calls it
fn open_window<C: Connector>(client: &mut Client<C>, doc: &mut Document) {
    type_text(client, doc, "Kanji");
    tsf_key(client, doc, ctrl_j(), "^J");
    assert_eq!(doc.view, View::default(), "Ctrl-J alone opens no window");
    let (tested, eaten) = tsf_key(client, doc, ctrl_j(), "^J");
    assert!(tested && eaten, "the second Ctrl-J is eaten");
}

/// SC1: `Kanji` Ctrl-J Ctrl-J gives the server's page as it is (page 1 of
/// seven candidates, the labels `a. ` to `l. `, the first selected); the
/// preedit is a conversion result; the label key `s` commits the second
/// candidate and closes the window
#[test]
fn view_candidates_are_the_servers_page_in_process() {
    let fixture = Fixture::new("view");
    let server = InProcess::start(fixture.config());
    let expected = server_output(&server, &kanji_window_keys());
    let expected_page = expected
        .candidates
        .clone()
        .expect("the server opens a page");

    let mut client = in_process_client(&server);
    let mut doc = Document::default();
    open_window(&mut client, &mut doc);
    assert_eq!(
        doc.view,
        View {
            candidates: Some(expected_page.clone()),
            guide: expected.guide.clone(),
            ..View::default()
        },
        "the server's snapshot, unchanged"
    );
    let page = doc.view.candidates.clone().unwrap();
    assert_eq!(page.candidates.len(), 7, "{page:?}");
    assert_eq!(page.candidates[..3], ["漢字", "感じ", "幹事"]);
    assert_eq!(
        page.labels,
        ["a. ", "s. ", "d. ", "f. ", "j. ", "k. ", "l. "]
    );
    assert_eq!((page.selected, page.page, page.first_index), (0, 0, 0));
    assert_eq!(doc.preedit, "漢字");
    assert_eq!(doc.state, PreeditState::Converted, "a conversion result");
    assert_eq!(doc.text, "");

    // The label key `s` commits the second candidate, with no newline.
    let (tested, eaten) = tsf_key(&mut client, &mut doc, letter('s'), "s");
    assert!(tested && eaten, "the label key is eaten");
    assert_eq!(doc.text, "感じ");
    assert_eq!(doc.preedit, "");
    assert_eq!(doc.state, PreeditState::Empty);
    assert_eq!(doc.view, View::default(), "the window closes");
    tsf_key(&mut client, &mut doc, release(letter('s')), "");
    assert_eq!(doc.text, "感じ", "nothing else reaches the document");
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
    server.stop();
}

/// Each edit carries libsekka's preedit state: typed romaji is being typed,
/// and after Ctrl-J the preedit is a conversion result
#[test]
fn view_edit_carries_the_preedit_state_in_process() {
    let fixture = Fixture::new("view-state");
    let server = InProcess::start(fixture.config());
    let mut client = in_process_client(&server);
    let mut doc = Document::default();
    type_text(&mut client, &mut doc, "Kanji");
    assert_eq!(doc.state, PreeditState::Input, "being typed");
    tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
    assert_eq!(doc.state, PreeditState::Converted);
    server.stop();
}

/// SC4: the preedit state of each edit is libsekka's: `kanji` being typed is
/// input, Ctrl-J makes it a conversion result, and Enter's commit leaves no
/// preedit
#[test]
fn state_follows_input_conversion_and_commit_in_process() {
    let fixture = Fixture::new("state");
    let server = InProcess::start(fixture.config());
    let mut client = in_process_client(&server);
    let mut doc = Document::default();
    type_text(&mut client, &mut doc, "kanji");
    assert_eq!(doc.preedit, "kanji");
    assert_eq!(doc.state, PreeditState::Input, "being typed");
    tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
    assert_eq!(doc.preedit, "かんじ");
    assert_eq!(doc.state, PreeditState::Converted, "a conversion result");
    tsf_key(&mut client, &mut doc, enter(), "\n");
    assert_eq!(doc.text, "かんじ\n", "Enter commits, then reaches the app");
    assert_eq!(doc.preedit, "");
    assert_eq!(
        doc.state,
        PreeditState::Empty,
        "no preedit after the commit"
    );
    server.stop();
}

/// SC4: after `Kanji` Ctrl-J, typing `nihongo` brings the server's guide as it
/// is, with time left and no candidate window; Ctrl-J Ctrl-J then opens the
/// candidate window, and the guide is gone (never both at once)
#[test]
fn guide_is_the_servers_and_gives_way_to_the_candidates_in_process() {
    let fixture = Fixture::new("guide");
    let server = InProcess::start(fixture.config());
    let typed = [typing_keys("Kanji"), vec![ctrl_j()], typing_keys("nihongo")].concat();
    let expected = server_output(&server, &typed)
        .guide
        .expect("the server shows a guide while typing after Ctrl-J");

    let mut client = in_process_client(&server);
    let mut doc = Document::default();
    type_text(&mut client, &mut doc, "Kanji");
    tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
    type_text(&mut client, &mut doc, "nihongo");
    assert_eq!(doc.text, "漢字", "the next word commits the conversion");
    let guide = doc.view.guide.clone().expect("a guide while typing");
    assert_eq!(guide.text, expected.text, "the server's text, unchanged");
    assert!(!guide.text.is_empty());
    assert!(
        guide.remaining_ms > 0 && guide.remaining_ms <= 30_000,
        "{guide:?}"
    );
    assert_eq!(doc.view.candidates, None, "no candidate window with it");

    tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
    let (tested, eaten) = tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
    assert!(tested && eaten);
    assert_eq!(doc.view.guide, None, "the guide gives way");
    assert!(doc.view.candidates.is_some(), "to the candidate window");
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
    server.stop();
}

/// The keys that type `text`, each letter pressed and released
fn typing_keys(text: &str) -> Vec<KeyInput> {
    text.chars()
        .flat_map(|c| [letter(c), release(letter(c))])
        .collect()
}

/// SC1: a click commits that candidate through `Request::Click`; the key is
/// not involved, so nothing is eaten, and the window closes
#[test]
fn click_commits_the_clicked_candidate_in_process() {
    let fixture = Fixture::new("click");
    let server = InProcess::start(fixture.config());
    let mut client = in_process_client(&server);
    let mut doc = Document::default();
    open_window(&mut client, &mut doc);
    let page = doc.view.candidates.clone().expect("the window is open");

    let action = client.click(page.first_index + 1);
    assert!(!action.eaten, "a click eats no key");
    let edit = action.edit.expect("the click commits");
    assert_eq!(edit.commit, page.candidates[1], "the second candidate");
    assert_eq!(edit.commit, "感じ");
    assert_eq!(edit.preedit, "");
    assert_eq!(edit.state, PreeditState::Empty);
    assert_eq!(action.view, View::default(), "the window closes");
    assert_eq!(client.preedit(), "");
    assert_eq!(client.take_notice(), None);

    // The next word starts afresh.
    let mut after = Document::default();
    type_text(&mut client, &mut after, "ka");
    assert_eq!(after.text, "");
    assert_eq!(after.preedit, "ka");
    server.stop();
}

/// Without a server a click commits the preedit as it is and closes the
/// window, and the user is told once
#[test]
fn click_without_the_server_keeps_the_preedit_in_process() {
    let fixture = Fixture::new("click-down");
    let server = InProcess::start(fixture.config());
    let mut client = in_process_client(&server);
    let mut doc = Document::default();
    open_window(&mut client, &mut doc);
    server.stop();

    let action = client.click(1);
    assert!(!action.eaten);
    assert_eq!(action.edit.map(|e| e.commit).as_deref(), Some("漢字"));
    assert_eq!(action.view, View::default());
    assert_eq!(client.take_notice().as_deref(), Some(SERVER_DOWN_NOTICE));
}

/// A server that speaks version 1 only: it refuses the version 2 `Hello`
struct VersionOneServer {
    hellos: Rc<Cell<usize>>,
}

impl Transport for VersionOneServer {
    fn call(&mut self, request: &Request, _timeout: Duration) -> Result<Response, CallError> {
        match request {
            Request::Hello { version } if *version == 1 => Ok(Response::Hello {
                version: 1,
                notice: None,
            }),
            Request::Hello { version } => {
                self.hellos.set(self.hellos.get() + 1);
                Ok(Response::Error(format!(
                    "protocol version {version} is not supported (the server speaks 1)"
                )))
            }
            _ => Err(CallError::Protocol("not connected yet".to_string())),
        }
    }
}

#[derive(Clone)]
struct VersionOneConnector {
    hellos: Rc<Cell<usize>>,
}

impl Connector for VersionOneConnector {
    fn connect(&mut self, _timeout: Duration) -> Result<Box<dyn Transport>, CallError> {
        Ok(Box::new(VersionOneServer {
            hellos: self.hellos.clone(),
        }))
    }

    fn start_server(&mut self) {}
}

/// E14: a server that speaks version 1 only is a server the TIP cannot reach:
/// the keys reach the application untouched, and the user is told once
#[test]
fn e14_version_error_passes_keys_and_tells_once() {
    let connector = VersionOneConnector {
        hellos: Rc::new(Cell::new(0)),
    };
    let mut client = Client::new(connector.clone(), ClientConfig::default());
    let mut doc = Document::default();
    type_text(&mut client, &mut doc, "Kanji");
    let (tested, eaten) = tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
    assert!(!tested && !eaten, "Ctrl-J passes too");
    assert_eq!(doc.text, "Kanji^J", "every key reaches the application");
    assert_eq!(doc.preedit, "");
    assert_eq!(doc.view, View::default(), "no window");
    assert_eq!(doc.notices, [SERVER_DOWN_NOTICE], "told once, not silent");
    assert!(!client.is_connected());
    assert!(
        connector.hellos.get() > 0,
        "the version 2 Hello was refused"
    );
}

// --- word registration ---

/// The popup's lines while registering: the prompt `登録 `, the word, the
/// start of its part being typed or converted and its cursor, in UTF-16 units
fn lines(word: &str, segment: u32, cursor: u32) -> Option<RegistrationView> {
    Some(RegistrationView {
        prompt: "登録 ".to_string(),
        word: word.to_string(),
        cursor,
        segment,
    })
}

/// `Sekka` Ctrl-J stages 赤化, and Ctrl-R starts registering a word for せっか
fn begin_registration<C: Connector>(client: &mut Client<C>, doc: &mut Document) {
    begin_registration_of(client, doc, "Sekka", "赤化");
}

/// `typed` Ctrl-J stages `staged`, and Ctrl-R starts registering a word for
/// its reading
fn begin_registration_of<C: Connector>(
    client: &mut Client<C>,
    doc: &mut Document,
    typed: &str,
    staged: &str,
) {
    type_text(client, doc, typed);
    tsf_key(client, doc, ctrl_j(), "^J");
    assert_eq!(doc.preedit, staged);
    assert!(!client.is_registering());
    let (tested, eaten) = tsf_key(client, doc, ctrl_r(), "^R");
    assert!(tested && eaten, "Ctrl-R is eaten");
}

/// Types `text` and presses Ctrl-J
fn convert<C: Connector>(client: &mut Client<C>, doc: &mut Document, text: &str) {
    type_text(client, doc, text);
    tsf_key(client, doc, ctrl_j(), "^J");
}

/// E1: right after Ctrl-R the word is empty, yet the composition keeps the
/// reading せっか, being typed, with the cursor at its end; the popup has the
/// prompt and the empty word with the cursor at 0
fn e1_body<C: Connector>(mut client: Client<C>) {
    let mut doc = Document::default();
    begin_registration(&mut client, &mut doc);
    assert!(client.is_registering());
    assert_eq!(doc.preedit, "せっか", "the composition is not ended");
    assert_eq!(client.preedit(), "せっか");
    assert_eq!(doc.cursor, 3, "the cursor at the end of the reading");
    assert_eq!(doc.state, PreeditState::Input, "shown as being typed");
    assert_eq!(doc.text, "", "nothing committed");
    assert_eq!(doc.view.registration, lines("", 0, 0));
    assert_eq!(doc.view.candidates, None);
    assert_eq!(doc.view.guide, None);
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
}

/// SC1: the word and its cursor change in the popup while the composition
/// keeps the reading; a click on the step's candidate window puts that
/// candidate into the word; Enter commits the word in place of the reading
/// and registers it; Esc and Ctrl-G go back to what was shown before Ctrl-R
fn registration_body<C: Connector>(mut new_client: impl FnMut() -> Client<C>) {
    let mut client = new_client();
    let mut doc = Document::default();
    begin_registration(&mut client, &mut doc);

    type_text(&mut client, &mut doc, "Seki");
    assert_eq!(
        doc.view.registration,
        lines("Seki", 0, 4),
        "romaji being typed"
    );
    assert_eq!(doc.preedit, "せっか", "the composition keeps the reading");
    tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
    assert_eq!(doc.view.registration, lines("石", 0, 1));
    convert(&mut client, &mut doc, "Ka");
    assert_eq!(
        doc.view.registration,
        lines("石火", 1, 2),
        "火 is converted"
    );
    let (tested, eaten) = tsf_key(&mut client, &mut doc, left(), "←");
    assert!(tested && eaten, "← moves inside the word");
    assert_eq!(doc.view.registration, lines("石火", 1, 1), "UTF-16 cursor");
    assert_eq!(doc.preedit, "せっか");
    assert_eq!(doc.state, PreeditState::Input);
    assert_eq!(doc.text, "");

    let (tested, eaten) = tsf_key(&mut client, &mut doc, enter(), "⏎");
    assert!(tested && eaten, "Enter registers, and is eaten");
    assert_eq!(doc.text, "石火", "the word replaces the reading");
    assert_eq!(doc.preedit, "");
    assert_eq!(doc.view, View::default(), "the popup goes");
    assert!(!client.is_registering());

    let mut again = Document::default();
    convert(&mut client, &mut again, "Sekka");
    assert_eq!(again.preedit, "石火", "the registered word comes first");
    tsf_key(&mut client, &mut again, enter(), "⏎");

    // The step's candidate window: the server's page below the lines, and a
    // click puts the clicked candidate into the word.
    let mut client = new_client();
    let mut doc = Document::default();
    begin_registration_of(&mut client, &mut doc, "Kanji", "漢字");
    assert_eq!(doc.preedit, "かんじ");
    convert(&mut client, &mut doc, "Seki");
    tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
    let page = doc.view.candidates.clone().expect("the step's window");
    assert_eq!(page.candidates[..2], ["石", "席"]);
    assert_eq!(page.labels[..2], ["a. ", "s. "]);
    assert_eq!(doc.view.registration, lines("石", 0, 1));
    let action = client.click(page.first_index + 1);
    assert!(!action.eaten);
    assert_eq!(action.edit, None, "the composition keeps the reading");
    assert_eq!(
        action.view.registration,
        lines("席", 1, 1),
        "席 is in the word"
    );
    assert_eq!(action.view.candidates, None, "the window closes");
    tsf_key(&mut client, &mut doc, escape(), "⎋");

    for cancel in [escape(), ctrl_g()] {
        let mut client = new_client();
        let mut doc = Document::default();
        convert(&mut client, &mut doc, "Kanji");
        let before = (doc.preedit.clone(), doc.cursor, doc.state);
        tsf_key(&mut client, &mut doc, ctrl_r(), "^R");
        assert_eq!(doc.preedit, "かんじ", "{cancel:?}: the reading");
        convert(&mut client, &mut doc, "Seki");
        let (tested, eaten) = tsf_key(&mut client, &mut doc, cancel, "⎋");
        assert!(tested && eaten, "{cancel:?} is eaten");
        assert_eq!(
            (doc.preedit.clone(), doc.cursor, doc.state),
            before,
            "{cancel:?}: back to 漢字"
        );
        assert_eq!(doc.view, View::default(), "{cancel:?}: the popup goes");
        assert!(!client.is_registering());
        assert_eq!(doc.text, "", "{cancel:?}: nothing committed");
    }
}

/// A focus move while registering (`Client::reset`): nothing is written or
/// committed, the registration ends, and the word being assembled is not
/// registered
fn registration_reset_body<C: Connector>(mut client: Client<C>) {
    let mut doc = Document::default();
    begin_registration(&mut client, &mut doc);
    convert(&mut client, &mut doc, "Seki");
    type_text(&mut client, &mut doc, "Ka");
    assert!(client.is_registering());
    client.reset();
    assert!(!client.is_registering());
    assert_eq!(client.preedit(), "");
    assert_eq!(doc.text, "", "nothing committed");

    let mut after = Document::default();
    convert(&mut client, &mut after, "Sekka");
    assert_eq!(after.text, "", "neither the reading nor the word");
    assert_eq!(after.preedit, "赤化", "the word was not registered");
    assert_eq!(after.view.registration, None);
}

#[test]
fn e1_empty_word_keeps_the_reading_in_process() {
    let fixture = Fixture::new("e1-registration");
    let server = InProcess::start(fixture.config());
    e1_body(in_process_client(&server));
    server.stop();
}

#[test]
fn registration_commits_clicks_and_cancels_in_process() {
    let fixture = Fixture::new("registration");
    let server = InProcess::start(fixture.config());
    registration_body(|| in_process_client(&server));
    server.stop();
}

#[test]
fn registration_reset_registers_and_commits_nothing_in_process() {
    let fixture = Fixture::new("registration-reset");
    let server = InProcess::start(fixture.config());
    registration_reset_body(in_process_client(&server));
    server.stop();
}

// --- the IMM32 compatibility layer (CUAS) ---

/// A connector that counts the keys its connections send to the server
/// (`TestKey` and `ProcessKey`)
#[derive(Clone)]
struct Counted<C> {
    inner: C,
    keys: Rc<Cell<usize>>,
}

/// A connection of [`Counted`]
struct CountedTransport {
    inner: Box<dyn Transport>,
    keys: Rc<Cell<usize>>,
}

impl Transport for CountedTransport {
    fn call(&mut self, request: &Request, timeout: Duration) -> Result<Response, CallError> {
        if matches!(request, Request::TestKey(_) | Request::ProcessKey(_)) {
            self.keys.set(self.keys.get() + 1);
        }
        self.inner.call(request, timeout)
    }
}

impl<C: Connector> Connector for Counted<C> {
    fn connect(&mut self, timeout: Duration) -> Result<Box<dyn Transport>, CallError> {
        let inner = self.inner.connect(timeout)?;
        Ok(Box::new(CountedTransport {
            inner,
            keys: self.keys.clone(),
        }))
    }

    fn start_server(&mut self) {
        self.inner.start_server();
    }
}

/// Writes `action`'s edit and view into the document model, as the text
/// service does
fn write_action(doc: &mut Document, action: KeyAction) {
    if let Some(edit) = action.edit {
        doc.text.push_str(&edit.commit);
        doc.preedit = edit.preedit;
        doc.cursor = edit.cursor;
        doc.state = edit.state;
    }
    doc.view = action.view;
}

/// The application receives `key`: a key-down types `shown`, and every key
/// message is counted
fn app_receives(doc: &mut Document, key: KeyInput, shown: &str) {
    if !key.is_release {
        doc.text.push_str(shown);
    }
    doc.keys.push((key.vk, key.is_release));
}

/// One key through the client the way TSF calls it, in a CUAS context
/// (`cuas`) or not, and what the application then receives
///
/// The real stage comes only when the test stage said TRUE. In a CUAS context
/// a key the test stage took is gone from the application (CUAS turned it into
/// `VK_PROCESSKEY`) whatever the real stage answers; only a key the text
/// service gives back reaches it, later ([`key_given_back`]). Returns the test
/// stage's answer, whether the real stage ate the key, and the key to give
/// back.
fn cuas_key<C: Connector>(
    client: &mut Client<C>,
    doc: &mut Document,
    key: KeyInput,
    shown: &str,
    cuas: bool,
) -> (bool, bool, Option<KeyInput>) {
    let tested = client.test_key(key);
    doc.notices.extend(client.take_notice());
    let (eaten, returned) = if tested {
        let action = client.process_key_in(key, cuas);
        let answer = (action.eaten, action.returned);
        write_action(doc, action);
        doc.notices.extend(client.take_notice());
        answer
    } else {
        (false, None)
    };
    let lost = cuas && tested;
    if !eaten && !lost {
        app_receives(doc, key, shown);
    }
    (tested, eaten, returned)
}

/// A key the text service gave back arrives, after the commit: TSF hands the
/// posted key to the key sink once more, the application receives it, and the
/// message-only window tells the client it has been delivered
fn key_given_back<C: Connector>(
    client: &mut Client<C>,
    doc: &mut Document,
    key: KeyInput,
    shown: &str,
) {
    assert!(!client.test_key(key), "a key given back passes");
    let action = client.process_key_in(key, true);
    assert_eq!(
        action,
        KeyAction::default(),
        "a key given back is neither eaten, written nor given back again"
    );
    app_receives(doc, key, shown);
    client.delivered(key);
}

/// Types ASCII letters in a CUAS context (or not), presses and releases
fn cuas_type<C: Connector>(client: &mut Client<C>, doc: &mut Document, text: &str, cuas: bool) {
    for c in text.chars() {
        let key = letter(c);
        let (_, _, returned) = cuas_key(client, doc, key, &c.to_string(), cuas);
        assert_eq!(returned, None, "{c}: eaten, not given back");
        cuas_key(client, doc, release(key), "", cuas);
    }
}

/// `Kanji` Ctrl-J: 漢字 staged, Ctrl-J eaten as always, nothing given back
fn cuas_stage_kanji<C: Connector>(client: &mut Client<C>, doc: &mut Document, cuas: bool) {
    cuas_type(client, doc, "Kanji", cuas);
    let (tested, eaten, returned) = cuas_key(client, doc, ctrl_j(), "^J", cuas);
    assert!(
        tested && eaten && returned.is_none(),
        "Ctrl-J is eaten in the real stage, as in every context"
    );
    assert_eq!(doc.preedit, "漢字");
    assert_eq!(doc.text, "");
    doc.keys.clear();
}

/// Enter and Tab after a staged candidate in a CUAS context: the test stage
/// takes the key, the real stage writes 漢字 and eats the key, and the key
/// given back arrives after the word; its key-up follows it
fn cuas_eat_and_return<C: Connector>(mut new_client: impl FnMut() -> Client<C>) {
    for (key, shown) in [(enter(), "⏎"), (tab(), "⇥")] {
        let mut client = new_client();
        let mut doc = Document::default();
        cuas_stage_kanji(&mut client, &mut doc, true);
        let (tested, eaten, returned) = cuas_key(&mut client, &mut doc, key, shown, true);
        assert!(
            tested,
            "{shown}: the test stage takes it (commit, then forward)"
        );
        assert!(eaten, "{shown}: the real stage eats it");
        assert_eq!(
            returned,
            Some(key),
            "{shown}: the original key is given back"
        );
        assert_eq!(doc.text, "漢字", "{shown}: the word is written first");
        assert_eq!(doc.preedit, "", "the composition is closed");
        assert_eq!(doc.view, View::default(), "nothing else is shown");

        key_given_back(&mut client, &mut doc, key, shown);
        assert_eq!(
            doc.text,
            format!("漢字{shown}"),
            "the word first, then {shown}"
        );

        let (tested, eaten, returned) = cuas_key(&mut client, &mut doc, release(key), "", true);
        assert!(tested && eaten, "{shown}: its key-up is taken too");
        assert_eq!(returned, Some(release(key)), "and given back behind it");
        key_given_back(&mut client, &mut doc, release(key), "");
        assert_eq!(
            doc.keys,
            [(key.vk, false), (key.vk, true)],
            "{shown}: one key-down, then one key-up"
        );
        assert_eq!(doc.text, format!("漢字{shown}"));
        assert!(doc.notices.is_empty(), "{:?}", doc.notices);
    }
}

/// A key given back that comes round to the key sink again never reaches the
/// server and commits nothing twice; once delivered, the same key is
/// processed as usual again
fn cuas_following<C: Connector>(server: C) {
    let keys = Rc::new(Cell::new(0));
    let mut client = Client::new(
        Counted {
            inner: server,
            keys: keys.clone(),
        },
        ClientConfig::default(),
    );
    let mut doc = Document::default();
    cuas_stage_kanji(&mut client, &mut doc, true);
    let (_, eaten, returned) = cuas_key(&mut client, &mut doc, enter(), "⏎", true);
    assert!(eaten && returned == Some(enter()));
    let asked = keys.get();

    // TSF hands the posted Enter to the key sink, twice even: it passes, and
    // the server is not asked.
    assert!(!client.test_key(enter()));
    assert!(!client.test_key(enter()));
    let action = client.process_key_in(enter(), true);
    assert_eq!(action, KeyAction::default());
    app_receives(&mut doc, enter(), "⏎");
    client.delivered(enter());
    assert_eq!(
        keys.get(),
        asked,
        "the server never saw the Enter given back"
    );
    assert_eq!(doc.text, "漢字⏎", "committed once");

    // Its key-up: taken without the server, given back, delivered once.
    let (tested, eaten, returned) = cuas_key(&mut client, &mut doc, release(enter()), "", true);
    assert!(tested && eaten && returned == Some(release(enter())));
    key_given_back(&mut client, &mut doc, release(enter()), "");
    assert_eq!(keys.get(), asked, "nor its key-up");
    assert_eq!(doc.keys, [(0x0D, false), (0x0D, true)], "one down, one up");

    // Delivered and forgotten: typing goes on as usual, and the next Enter
    // after a staged word is given back again.
    cuas_type(&mut client, &mut doc, "ka", true);
    assert_eq!(doc.preedit, "ka");
    assert!(keys.get() > asked, "the server is asked again");
    let (tested, eaten, returned) = cuas_key(&mut client, &mut doc, ctrl_j(), "^J", true);
    assert!(tested && eaten && returned.is_none());
    let (_, eaten, returned) = cuas_key(&mut client, &mut doc, enter(), "⏎", true);
    assert!(eaten && returned == Some(enter()));
    key_given_back(&mut client, &mut doc, enter(), "⏎");
    assert!(doc.text.starts_with("漢字⏎"));
    assert!(doc.text.ends_with('⏎'));
    assert_eq!(doc.preedit, "");

    // With nothing shown, Enter passes in the test stage and reaches the
    // application as it was typed (CUAS leaves a passed key alone).
    let before = doc.text.clone();
    cuas_key(&mut client, &mut doc, release(enter()), "", true);
    key_given_back(&mut client, &mut doc, release(enter()), "");
    let (tested, eaten, returned) = cuas_key(&mut client, &mut doc, enter(), "⏎", true);
    assert!(!tested && !eaten && returned.is_none());
    assert_eq!(doc.text, format!("{before}⏎"));
}

/// Outside CUAS everything is as before (the test stage takes Enter, the
/// real stage commits and lets it go, nothing is given back), and in CUAS a
/// key the server eats (Ctrl-J, letters) or passes (Enter with nothing shown)
/// is as before too
fn cuas_other_contexts<C: Connector>(mut new_client: impl FnMut() -> Client<C>) {
    for (key, shown) in [(enter(), "⏎"), (tab(), "⇥")] {
        let mut client = new_client();
        let mut doc = Document::default();
        cuas_stage_kanji(&mut client, &mut doc, false);
        let (tested, eaten, returned) = cuas_key(&mut client, &mut doc, key, shown, false);
        assert!(tested, "{shown}: TRUE in the test stage");
        assert!(!eaten, "{shown}: pfEaten=FALSE in the real stage");
        assert_eq!(returned, None, "{shown}: nothing is given back");
        assert_eq!(doc.text, format!("漢字{shown}"));
        let (tested, eaten, returned) = cuas_key(&mut client, &mut doc, release(key), "", false);
        assert!(!tested && !eaten && returned.is_none(), "its key-up passes");
        assert_eq!(doc.keys, [(key.vk, false), (key.vk, true)]);
    }

    // In CUAS: letters and Ctrl-J are eaten in the real stage and never given
    // back (checked in cuas_type and cuas_stage_kanji).
    let mut client = new_client();
    let mut doc = Document::default();
    cuas_stage_kanji(&mut client, &mut doc, true);

    // In CUAS, Enter with nothing shown passes in the test stage.
    let mut client = new_client();
    let mut doc = Document::default();
    let (tested, eaten, returned) = cuas_key(&mut client, &mut doc, enter(), "⏎", true);
    assert!(
        !tested && !eaten && returned.is_none(),
        "Enter with nothing shown passes"
    );
    assert_eq!(doc.text, "⏎");
}

#[test]
fn cuas_eat_and_return_enter_and_tab_come_after_the_word_in_process() {
    let fixture = Fixture::new("cuas-return");
    let server = InProcess::start(fixture.config());
    cuas_eat_and_return(|| in_process_client(&server));
    server.stop();
}

#[test]
fn cuas_following_keys_given_back_pass_and_commit_once_in_process() {
    let fixture = Fixture::new("cuas-following");
    let server = InProcess::start(fixture.config());
    cuas_following(server.clone());
    server.stop();
}

#[test]
fn cuas_other_contexts_and_eaten_keys_are_unchanged_in_process() {
    let fixture = Fixture::new("cuas-other");
    let server = InProcess::start(fixture.config());
    cuas_other_contexts(|| in_process_client(&server));
    server.stop();
}

/// Without the server, a CUAS context takes the key while a preedit shows, as
/// any other, and the real stage commits the preedit as it is; the key is
/// eaten and given back, so it is not lost. With no preedit the test stage
/// passes the key, and it reaches the application untouched.
#[test]
fn cuas_server_lost_gives_the_key_back_in_process() {
    let fixture = Fixture::new("cuas-lost");
    let server = InProcess::start(fixture.config());
    let mut client = in_process_client(&server);
    let mut doc = Document::default();
    cuas_stage_kanji(&mut client, &mut doc, true);
    server.stop();
    let (tested, eaten, returned) = cuas_key(&mut client, &mut doc, enter(), "⏎", true);
    assert!(tested, "TRUE while the preedit shows");
    assert!(eaten && returned == Some(enter()), "eaten and given back");
    assert_eq!(doc.text, "漢字", "the preedit is committed as it is");
    key_given_back(&mut client, &mut doc, enter(), "⏎");
    assert_eq!(doc.text, "漢字⏎", "nothing lost, the order holds");
    cuas_key(&mut client, &mut doc, release(enter()), "", true);
    key_given_back(&mut client, &mut doc, release(enter()), "");
    assert_eq!(doc.keys, [(0x0D, false), (0x0D, true)]);
    assert_eq!(doc.notices, [SERVER_DOWN_NOTICE]);

    let (tested, eaten, returned) = cuas_key(&mut client, &mut doc, letter('a'), "a", true);
    assert!(
        !tested && !eaten && returned.is_none(),
        "no preedit: passed"
    );
    assert_eq!(doc.text, "漢字⏎a");
    assert_eq!(doc.notices, [SERVER_DOWN_NOTICE], "told once per outage");
}

/// When the text service cannot write the commit of a key it decided to give
/// back, it gives nothing back and tells the client to withdraw the key: the
/// key-up of that key then goes the usual way, and the next key-down of the
/// same key reaches the server and is given back after its commit, as usual
#[test]
fn cuas_write_failed_leaves_nothing_given_back_in_process() {
    let fixture = Fixture::new("cuas-write-failed");
    let server = InProcess::start(fixture.config());
    let keys = Rc::new(Cell::new(0));
    let mut client = Client::new(
        Counted {
            inner: server.clone(),
            keys: keys.clone(),
        },
        ClientConfig::default(),
    );
    let mut doc = Document::default();
    cuas_stage_kanji(&mut client, &mut doc, true);
    assert!(client.test_key(enter()), "the test stage takes Enter");
    let action = client.process_key_in(enter(), true);
    assert!(action.eaten && action.returned == Some(enter()));
    assert!(action.edit.is_some(), "a commit to write");
    // The write fails: the text service gives nothing back and withdraws it.
    client.withdraw(enter());

    // (1) Its key-up is not one to give back: it goes the usual way.
    let mut doc = Document::default();
    let (_, eaten, returned) = cuas_key(&mut client, &mut doc, release(enter()), "", true);
    assert!(!eaten, "the key-up is not taken to be given back");
    assert_eq!(returned, None, "nothing is given back");

    // (2) The next Enter after a staged word reaches the server, and goes
    // the usual way: TRUE in the test stage, the word written, given back.
    let mut doc = Document::default();
    cuas_stage_kanji(&mut client, &mut doc, true);
    let asked = keys.get();
    let (tested, eaten, returned) = cuas_key(&mut client, &mut doc, enter(), "⏎", true);
    assert!(keys.get() > asked, "the server is asked about Enter");
    assert!(tested, "TRUE in the test stage");
    assert!(eaten, "eaten in the real stage");
    assert_eq!(returned, Some(enter()), "and given back");
    assert_eq!(doc.text, "漢字", "the word is written first");
    key_given_back(&mut client, &mut doc, enter(), "⏎");
    let (tested, eaten, returned) = cuas_key(&mut client, &mut doc, release(enter()), "", true);
    assert!(tested && eaten && returned == Some(release(enter())));
    key_given_back(&mut client, &mut doc, release(enter()), "");
    assert_eq!(doc.text, "漢字⏎");
    assert_eq!(doc.keys, [(0x0D, false), (0x0D, true)], "one down, one up");
    server.stop();
}

// --- SandS: the release of Space as the key sink collects it ---

/// A key event as `keys::collect` assembles it from the key sink's `wParam`
/// and `lParam`, with `ToUnicodeEx` stood in for by a function that, like it,
/// gives no character for a scan code with the key-up bit (`0x8000`) set
fn collected(vk: u32, scan: u32, is_release: bool, c: char) -> KeyInput {
    let up = if is_release { (1 << 30) | (1 << 31) } else { 0 };
    let lparam = 1 | ((scan as usize) << 16) | up;
    sekka_tip::key_event::key_input(vk as usize, lparam, is_release, 0, |_, scan, _| {
        if scan & 0x8000 != 0 {
            0
        } else {
            c as u32
        }
    })
}

/// Space (VK_SPACE, scan code 0x39) pressed or released
fn collected_space(is_release: bool) -> KeyInput {
    collected(0x20, 0x39, is_release, ' ')
}

/// A lower-case letter pressed and released, as collected
fn collected_type<C: Connector>(client: &mut Client<C>, doc: &mut Document, text: &str) {
    for c in text.chars() {
        let vk = c.to_ascii_uppercase() as u32;
        // The scan codes of the US layout for the letters the tests type
        let scan = match c {
            'a' => 0x1E,
            'i' => 0x17,
            'j' => 0x24,
            'k' => 0x25,
            'n' => 0x31,
            _ => panic!("no scan code for {c}"),
        };
        tsf_key(client, doc, collected(vk, scan, false, c), &c.to_string());
        tsf_key(client, doc, collected(vk, scan, true, c), "");
    }
}

/// Writes `json` into the fixture's settings file
fn write_settings(fixture: &Fixture, json: &str) {
    let settings = fixture
        .config()
        .settings
        .expect("the fixture names a settings file");
    std::fs::create_dir_all(settings.parent().expect("a folder")).expect("create the folder");
    std::fs::write(&settings, json).expect("write the settings");
}

/// A server in this process with `{"SandS": true}` in its settings file
fn sands_server(fixture: &Fixture) -> InProcess {
    write_settings(fixture, r#"{"SandS": true}"#);
    InProcess::start(fixture.config())
}

/// M026-W1-1: Space held, `k`, Space released, `anji`: the letters after the
/// release stay lower case (`Kanji`, not `KANJI`), and Ctrl-J gives 漢字
#[test]
fn sands_release_ends_the_shift_in_process() {
    let fixture = Fixture::new("sands-release-shift");
    let server = sands_server(&fixture);
    let mut client = in_process_client(&server);
    let mut doc = Document::default();

    let (tested, eaten) = tsf_key(&mut client, &mut doc, collected_space(false), " ");
    assert!(tested && eaten, "the press of Space is held");
    collected_type(&mut client, &mut doc, "k");
    assert_eq!(doc.preedit, "K", "k with Space held is upper case");
    let released = collected_space(true);
    assert_eq!(released.ch, ' ' as u32, "the release carries the space");
    let (tested, _) = tsf_key(&mut client, &mut doc, released, "");
    assert!(tested, "the test stage takes the release of Space");
    collected_type(&mut client, &mut doc, "anji");
    assert_eq!(doc.preedit, "Kanji", "lower case after Space is released");

    tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
    assert_eq!(doc.preedit, "漢字");
    assert_eq!(doc.text, "", "nothing reached the application");
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
    server.stop();
}

/// M026-W1-2: Space pressed and released alone commits one space, and held
/// down (auto-repeat) still one
#[test]
fn sands_release_of_a_tap_commits_one_space_in_process() {
    let fixture = Fixture::new("sands-release-tap");
    let server = sands_server(&fixture);
    let mut client = in_process_client(&server);
    let mut doc = Document::default();

    tsf_key(&mut client, &mut doc, collected_space(false), " ");
    let (tested, eaten) = tsf_key(&mut client, &mut doc, collected_space(true), "");
    assert!(tested && eaten, "the release of the tap is eaten");
    assert_eq!(doc.text, " ", "one space is committed");
    assert_eq!(doc.preedit, "");

    for _ in 0..3 {
        tsf_key(&mut client, &mut doc, collected_space(false), " ");
    }
    tsf_key(&mut client, &mut doc, collected_space(true), "");
    assert_eq!(doc.text, "  ", "one more space for a held Space");

    // Letters after the taps are typed as they are.
    collected_type(&mut client, &mut doc, "ka");
    assert_eq!(doc.preedit, "ka");
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
    server.stop();
}

/// E7: a tap of Space with SandS on commits its space as a commit of the
/// composition in a CUAS context too: the release is taken in the test stage,
/// eaten in the real stage with `" "` to commit, and nothing is given back,
/// neither the release nor the press; the letters typed next are processed
/// as usual, with nothing left to give back
#[test]
fn e7_sands_tap_commits_without_giving_back_in_cuas() {
    let fixture = Fixture::new("e7-sands-cuas");
    let server = sands_server(&fixture);
    for cuas in [true, false] {
        let mut client = in_process_client(&server);
        let mut doc = Document::default();

        let pressed = collected_space(false);
        assert!(client.test_key(pressed), "cuas {cuas}: the press is taken");
        let action = client.process_key_in(pressed, cuas);
        assert!(action.eaten, "cuas {cuas}: the press is held");
        assert_eq!(action.returned, None, "cuas {cuas}: the press stays");
        write_action(&mut doc, action);

        let released = collected_space(true);
        assert!(
            client.test_key(released),
            "cuas {cuas}: the test stage takes the release"
        );
        let action = client.process_key_in(released, cuas);
        assert!(action.eaten, "cuas {cuas}: the release is eaten");
        assert_eq!(action.returned, None, "cuas {cuas}: nothing is given back");
        assert_eq!(
            action.edit.as_ref().map(|edit| edit.commit.as_str()),
            Some(" "),
            "cuas {cuas}: one space is committed"
        );
        write_action(&mut doc, action);
        assert_eq!(doc.text, " ");
        assert_eq!(doc.preedit, "");

        cuas_type(&mut client, &mut doc, "ka", cuas);
        assert_eq!(doc.preedit, "ka", "cuas {cuas}: typing goes on");
        assert_eq!(doc.text, " ");
        // Only the letters' key-ups the server passes reach the application;
        // no Space and no key-down does.
        assert!(
            doc.keys.iter().all(|&(vk, up)| up && vk != 0x20),
            "cuas {cuas}: {:?}",
            doc.keys
        );
        assert!(doc.notices.is_empty(), "cuas {cuas}: {:?}", doc.notices);
    }
    server.stop();
}

/// Sends `ReloadSettings` on a connection of its own, as the settings dialog
/// does, and returns the notice of the answer
fn reload_settings(server: &InProcess) -> Option<String> {
    let timeout = Duration::from_secs(10);
    let mut raw = server.clone().connect(timeout).unwrap();
    let hello = raw.call(
        &Request::Hello {
            version: PROTOCOL_VERSION,
        },
        timeout,
    );
    assert!(matches!(hello, Ok(Response::Hello { .. })), "{hello:?}");
    match raw.call(&Request::ReloadSettings, timeout) {
        Ok(Response::Reloaded { notice }) => notice,
        other => panic!("{other:?}"),
    }
}

/// SC5: a reload that finds the settings file broken tells the connected TIP
/// at its next key, once; the key after that tells nothing
#[test]
fn notice_of_a_reload_is_shown_once_at_the_next_key_in_process() {
    let fixture = Fixture::new("notice-reload");
    let server = InProcess::start(fixture.config());
    let mut client = in_process_client(&server);
    let mut doc = Document::default();
    type_text(&mut client, &mut doc, "ka");
    assert!(client.is_connected());
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);

    write_settings(&fixture, "{ broken");
    let told = reload_settings(&server).expect("a broken file is told");

    let key = letter('n');
    assert!(client.test_key(key));
    assert_eq!(client.take_notice(), None, "the test stage carries none");
    let action = client.process_key(key);
    assert!(action.eaten);
    assert_eq!(
        client.take_notice(),
        Some(told.clone()),
        "told once, as the server sent it"
    );
    assert!(told.starts_with("Sekka: "), "{told}");

    for c in ['n', 'j', 'i'] {
        let key = if c == 'n' {
            release(letter(c))
        } else {
            letter(c)
        };
        if client.test_key(key) {
            client.process_key(key);
        }
        assert_eq!(client.take_notice(), None, "{c}: not told again");
    }
    assert_eq!(client.preedit(), "kanji");
    server.stop();
}

/// SC4: with `"CandidateLayout": "Horizontal"` the page the client hands on
/// says so, and is otherwise the server's page as it came (candidates,
/// labels, selection)
#[test]
fn layout_horizontal_page_is_the_servers_in_process() {
    let fixture = Fixture::new("layout-horizontal");
    write_settings(&fixture, r#"{"CandidateLayout": "Horizontal"}"#);
    let server = InProcess::start(fixture.config());
    let expected = server_output(&server, &kanji_window_keys())
        .candidates
        .expect("the server opens a page");
    assert_eq!(expected.layout, CandidateLayout::Horizontal);

    let mut client = in_process_client(&server);
    let mut doc = Document::default();
    open_window(&mut client, &mut doc);
    let page = doc.view.candidates.clone().expect("a page");
    assert_eq!(page, expected, "the server's page, unchanged");
    assert_eq!(page.layout, CandidateLayout::Horizontal);
    assert_eq!(page.candidates[..3], ["漢字", "感じ", "幹事"]);
    assert_eq!(
        page.labels,
        ["a. ", "s. ", "d. ", "f. ", "j. ", "k. ", "l. "]
    );
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
    server.stop();
}

/// Without a settings file the page is vertical, as before
#[test]
fn layout_vertical_by_default_in_process() {
    let fixture = Fixture::new("layout-vertical");
    let server = InProcess::start(fixture.config());
    let mut client = in_process_client(&server);
    let mut doc = Document::default();
    open_window(&mut client, &mut doc);
    let page = doc.view.candidates.clone().expect("a page");
    assert_eq!(page.layout, CandidateLayout::Vertical);
    server.stop();
}

// --- over the pipe of a real sekka-server.exe, on Windows ---

/// `target/<profile>/`: the nearest folder above this test's exe that holds
/// `sekka-server.exe` (see the server's tests)
#[allow(dead_code)] // used on Windows only
fn target_dir() -> PathBuf {
    let exe = std::env::current_exe().expect("the test's own path");
    let server = format!("sekka-server{}", std::env::consts::EXE_SUFFIX);
    exe.ancestors()
        .skip(1)
        .find(|dir| dir.join(&server).is_file())
        .or_else(|| exe.parent().and_then(Path::parent))
        .expect("the test exe sits under target/<profile>/")
        .to_path_buf()
}

#[cfg(windows)]
mod pipe {
    use super::*;
    use sekka_protocol::{current_user_sid, Endpoint, PipeClient};
    use sekka_tip::launch::{launch_server, LaunchedServer, PipeConnector};

    /// A `sekka-server.exe` on an endpoint of its own, ended on drop
    struct RunningServer {
        process: LaunchedServer,
        endpoint: Endpoint,
    }

    fn server_args(fixture: &Fixture, suffix: &str, delay_ms: u64) -> Vec<String> {
        vec![
            "--endpoint-suffix".to_string(),
            suffix.to_string(),
            "--master-dict".to_string(),
            fixture.master_dict().to_string_lossy().into_owned(),
            "--user-dict".to_string(),
            fixture.user_dict().to_string_lossy().into_owned(),
            "--reply-delay-ms".to_string(),
            delay_ms.to_string(),
        ]
    }

    fn endpoint(suffix: &str) -> Endpoint {
        Endpoint::for_user(&current_user_sid().expect("the user's SID"), Some(suffix))
    }

    fn server_exe() -> PathBuf {
        let exe = target_dir().join("sekka-server.exe");
        assert!(
            exe.is_file(),
            "{} (cargo build --workspace first)",
            exe.display()
        );
        exe
    }

    /// Waits until the endpoint accepts a connection and answers `Hello`
    ///
    /// A readiness wait, with a long time limit of its own: the tests' keys
    /// that come after it keep the 100ms limit of every key.
    fn wait_listening(endpoint: &Endpoint) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            match PipeClient::connect(endpoint, Duration::from_secs(5)) {
                Ok(mut probe) => {
                    let hello = probe.call(
                        &Request::Hello {
                            version: PROTOCOL_VERSION,
                        },
                        Duration::from_secs(5),
                    );
                    assert!(matches!(hello, Ok(Response::Hello { .. })), "{hello:?}");
                    return;
                }
                Err(CallError::Disconnected) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => panic!("connect to {}: {e}", endpoint.pipe_name),
            }
        }
    }

    impl RunningServer {
        fn start(fixture: &Fixture, name: &str, delay_ms: u64) -> RunningServer {
            let suffix = format!("tip-{}-{name}", std::process::id());
            let args = server_args(fixture, &suffix, delay_ms);
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let process = launch_server(&server_exe(), &args).expect("start sekka-server.exe");
            let endpoint = endpoint(&suffix);
            wait_listening(&endpoint);
            RunningServer { process, endpoint }
        }

        fn client(&self) -> Client<PipeConnector> {
            let connector = PipeConnector::new(Some(self.endpoint.clone()), None, Vec::new());
            Client::new(connector, ClientConfig::default())
        }
    }

    impl Drop for RunningServer {
        fn drop(&mut self) {
            self.process.terminate();
            let _ = self.process.wait_exit(Duration::from_secs(10));
        }
    }

    #[test]
    fn e4_key_table_over_the_pipe() {
        let fixture = Fixture::new("e4-table-pipe");
        let server = RunningServer::start(&fixture, "e4-table", 0);
        key_table(|| server.client());
    }

    #[test]
    fn e4_empty_preedit_ctrl_j_and_enter_pass_over_the_pipe() {
        let fixture = Fixture::new("e4-empty-pipe");
        let server = RunningServer::start(&fixture, "e4-empty", 0);
        let raw = PipeClient::connect(&server.endpoint, Duration::from_secs(5)).unwrap();
        empty_preedit(|| server.client(), Box::new(raw));
    }

    #[test]
    fn e1_empty_word_keeps_the_reading_over_the_pipe() {
        let fixture = Fixture::new("e1-registration-pipe");
        let server = RunningServer::start(&fixture, "e1-registration", 0);
        e1_body(server.client());
    }

    #[test]
    fn registration_commits_clicks_and_cancels_over_the_pipe() {
        let fixture = Fixture::new("registration-pipe");
        let server = RunningServer::start(&fixture, "registration", 0);
        registration_body(|| server.client());
    }

    #[test]
    fn registration_reset_registers_and_commits_nothing_over_the_pipe() {
        let fixture = Fixture::new("registration-reset-pipe");
        let server = RunningServer::start(&fixture, "registration-reset", 0);
        registration_reset_body(server.client());
    }

    #[test]
    fn cuas_eat_and_return_enter_and_tab_come_after_the_word_over_the_pipe() {
        let fixture = Fixture::new("cuas-return-pipe");
        let server = RunningServer::start(&fixture, "cuas-return", 0);
        cuas_eat_and_return(|| server.client());
    }

    #[test]
    fn cuas_following_keys_given_back_pass_and_commit_once_over_the_pipe() {
        let fixture = Fixture::new("cuas-following-pipe");
        let server = RunningServer::start(&fixture, "cuas-following", 0);
        cuas_following(PipeConnector::new(
            Some(server.endpoint.clone()),
            None,
            Vec::new(),
        ));
    }

    #[test]
    fn cuas_other_contexts_and_eaten_keys_are_unchanged_over_the_pipe() {
        let fixture = Fixture::new("cuas-other-pipe");
        let server = RunningServer::start(&fixture, "cuas-other", 0);
        cuas_other_contexts(|| server.client());
    }

    #[test]
    fn e8_slow_server_key_passes_over_the_pipe() {
        let fixture = Fixture::new("e8-slow-pipe");
        let server = RunningServer::start(&fixture, "e8-slow", 150);
        slow_server(server.client());
    }

    #[test]
    fn e9_server_lost_commits_the_preedit_over_the_pipe() {
        let fixture = Fixture::new("e9-lost-pipe");
        let server = RunningServer::start(&fixture, "e9-lost", 0);
        let client = server.client();
        server_lost(client, || {
            server.process.terminate();
            assert!(server.process.wait_exit(Duration::from_secs(10)).is_some());
        });
    }

    /// Two TIPs start the server at the same moment: one server keeps
    /// running, the later one exits with 0 at once, and both TIPs connect
    #[test]
    fn e10_two_tips_starting_the_server_at_once_share_one() {
        let fixture = Fixture::new("e10-race");
        let suffix = format!("tip-{}-e10", std::process::id());
        let args = server_args(&fixture, &suffix, 0);
        let exe = server_exe();
        let barrier = std::sync::Barrier::new(2);
        let launched: Vec<LaunchedServer> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..2)
                .map(|_| {
                    scope.spawn(|| {
                        let args: Vec<&str> = args.iter().map(String::as_str).collect();
                        barrier.wait();
                        launch_server(&exe, &args).expect("start sekka-server.exe")
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });

        // Wait for the later one to give up.
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut exits = [None, None];
        while exits.iter().all(Option::is_none) && Instant::now() < deadline {
            for (exit, process) in exits.iter_mut().zip(&launched) {
                *exit = process.wait_exit(Duration::from_millis(50));
            }
        }
        let finished: Vec<_> = exits.iter().flatten().collect();
        assert_eq!(
            finished,
            [&0],
            "exactly one server exits, with 0: {exits:?}"
        );
        let survivor = &launched[exits.iter().position(Option::is_none).unwrap()];

        let endpoint = endpoint(&suffix);
        wait_listening(&endpoint);
        let tips: Vec<_> = (0..2)
            .map(|_| {
                let connector = PipeConnector::new(Some(endpoint.clone()), None, Vec::new());
                Client::new(connector, ClientConfig::default())
            })
            .collect();
        for mut client in tips {
            let mut doc = Document::default();
            type_text(&mut client, &mut doc, "Kanji");
            tsf_key(&mut client, &mut doc, ctrl_j(), "^J");
            assert!(client.is_connected());
            assert_eq!(doc.preedit, "漢字");
        }
        assert_eq!(
            survivor.wait_exit(Duration::ZERO),
            None,
            "the one server is still running"
        );
        survivor.terminate();
        let _ = survivor.wait_exit(Duration::from_secs(10));
    }
}
