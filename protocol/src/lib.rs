// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! # sekka-protocol - messages between the Sekka text service and its server
//!
//! The Windows text service (TIP) runs inside every application and stays thin:
//! it sends each key to the per-user dictionary server and shows what comes
//! back. This crate holds what both sides share: the request and response
//! types, their encoding on the wire, the [`Transport`] the TIP calls through,
//! the per-user pipe name ([`Endpoint`]) and the pipe's security descriptor
//! ([`pipe_sddl`]). On Windows it also has the pipe client ([`PipeClient`]).
//!
//! One connection is one libsekka input context on the server.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::Duration;

#[cfg(windows)]
mod pipe_client;
#[cfg(windows)]
mod sid;

#[cfg(windows)]
pub use pipe_client::PipeClient;
#[cfg(windows)]
pub use sid::current_user_sid;

/// The protocol version both sides exchange in [`Request::Hello`]
///
/// Version 2 added the candidate window, the real-time guide and the preedit
/// state to [`Output`], and [`Request::Click`]. Version 3 added word
/// registration ([`Output::registration`], [`Registration`]). Version 4 added
/// reading the settings file again ([`Request::ReloadSettings`],
/// [`Response::Reloaded`]), the layout of the candidate window
/// ([`CandidatePage::layout`], [`CandidateLayout`]) and the notice of a
/// connection after the settings were read again ([`Output::notice`]).
/// Version 5 added stopping the server ([`Request::Stop`],
/// [`Response::Stopping`]). Version 6 added the part of the word being typed
/// or converted ([`Registration::segment`]). Version 7 added the line about
/// deleting a dictionary entry with Ctrl-X ([`Output::purge`]). Version 8
/// made the guide always on: [`Guide::settle`] replaced the time it stayed.
/// The server answers any other version with [`Response::Error`].
pub const PROTOCOL_VERSION: u32 = 8;

/// One Windows key event, as the TIP collects it
///
/// The server maps it to libsekka's keysym and modifiers with
/// `sekka_keysym_from_windows_key`, so the field meanings are that function's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyInput {
    /// The virtual key (the `wParam` of the key event)
    pub vk: u32,
    /// Bits 16-23 of the `lParam`
    pub scan_code: u32,
    /// Bit 24 of the `lParam`
    pub extended: bool,
    /// Whether this is a key release
    pub is_release: bool,
    /// Shift `0x1`, Ctrl `0x4`, Alt `0x8`, Super `0x40`
    pub modifiers: u32,
    /// The UTF-32 character `ToUnicodeEx` gives with the modifiers as they are,
    /// 0 when none (for VK_PACKET, the injected character)
    pub ch: u32,
    /// The UTF-32 character `ToUnicodeEx` gives with Ctrl and Alt released, 0
    /// when none
    pub ch_plain: u32,
}

/// A request from the TIP to the server
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    /// The first request of a connection: the client's protocol version
    Hello {
        /// The client's [`PROTOCOL_VERSION`]
        version: u32,
    },
    /// What would the key do? Changes nothing on the server (TSF's test stage).
    TestKey(KeyInput),
    /// Handles the key (TSF's real stage)
    ProcessKey(KeyInput),
    /// Commits what is pending and empties the preedit (the composition ended)
    Reset,
    /// Commits the candidate at absolute `index` (a click in the candidate
    /// window: [`CandidatePage::first_index`] plus the position on the page)
    Click {
        /// The absolute index of the clicked candidate
        index: u32,
    },
    /// new in version 4: read the settings file again and apply it to
    /// every connection
    ReloadSettings,
    /// new in version 5: finish the requests queued before this one, save
    /// the user dictionary, and end the server process
    Stop,
}

/// What a key would do, the answer to [`Request::TestKey`]
///
/// One to one with libsekka's `SEKKA_KEY_*` (Pass = 0, Eat = 1,
/// CommitThenForward = 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    /// The key is not consumed; the application gets it untouched
    Pass,
    /// The key is consumed and not forwarded
    Eat,
    /// The key is consumed, its committed text goes out first, and then the key
    /// itself goes to the application
    CommitThenForward,
}

/// libsekka's preedit state (`sekka_context_get_preedit_state`)
///
/// One to one with libsekka's `SEKKA_PREEDIT_*` (Empty = 0, Input = 1,
/// Converted = 2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PreeditState {
    /// The preedit is empty
    #[default]
    Empty,
    /// The preedit is being typed (romaji, kana, or a hint not yet converted)
    Input,
    /// The preedit is a conversion result (the staged first candidate, or the
    /// selected candidate while reselecting)
    Converted,
}

/// new in version 4: how the candidate window lays out its candidates
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CandidateLayout {
    /// One candidate a row, from the top down
    #[default]
    Vertical,
    /// The candidates in one row, from left to right
    Horizontal,
}

/// The shown page of the candidate window, exactly as libsekka built it
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidatePage {
    /// The candidates of the page, in libsekka's order
    pub candidates: Vec<String>,
    /// One label per candidate, as libsekka gives it (for example `"a. "`)
    pub labels: Vec<String>,
    /// The position of libsekka's selected candidate on this page
    pub selected: u32,
    /// The page being shown, counted from 0
    pub page: u32,
    /// The number of pages
    pub page_count: u32,
    /// The absolute index of `candidates[0]`
    pub first_index: u32,
    /// new in version 4: the CandidateLayout of the settings
    pub layout: CandidateLayout,
}

/// The real-time guide, and what it becomes when the typing stops
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guide {
    /// sekka_context_get_live_guide_text: the guide text now, as libsekka gives it
    /// (for example `"漢字"`); empty when nothing is shown until `settle`
    pub text: String,
    /// new in version 8: the change that comes without a key, while a
    /// consonant waits for its vowel; `None` when the guide stays as it is
    pub settle: Option<GuideSettle>,
}

/// The change of the real-time guide once the typing stops
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuideSettle {
    /// sekka_context_live_guide_change_ms: the milliseconds from the answer
    /// until the change
    pub after_ms: u32,
    /// sekka_context_get_settled_guide_text: what the guide shows then; empty when
    /// it goes away
    pub text: String,
}

/// Word registration as libsekka shows it
///
/// Every field is a libsekka function's result as it is; the server builds
/// nothing of its own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registration {
    /// sekka_context_get_registration_reading: the outermost step's reading,
    /// for the application's own composition
    pub reading: String,
    /// sekka_context_get_registration_prompt: every nested step's reading
    /// followed by "登録 ", as libsekka gives it
    pub prompt: String,
    /// sekka_context_get_preedit while registering: the word being assembled
    /// in the innermost step
    pub word: String,
    /// sekka_context_get_preedit_cursor_pos: the cursor in `word`, as a UTF-8
    /// byte offset
    pub cursor: u32,
    /// sekka_context_get_registration_segment_start: where the part being
    /// typed or converted starts in `word`, as a UTF-8 byte offset; that part
    /// runs up to `cursor`
    pub segment: u32,
}

/// The result of [`Request::ProcessKey`], [`Request::Reset`] or
/// [`Request::Click`]
///
/// Every output is the whole display after the request, not a difference
/// from the last one. `candidates` and `guide` are never both `Some`.
///
/// While `registration` is `Some`, `preedit`, `cursor`, `state`, `candidates`
/// and `guide` are still libsekka's results as they are: the word being
/// assembled (`preedit == registration.word`), the cursor in it, and the state
/// and candidate page of the innermost step.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Output {
    /// Whether the key was consumed
    pub eaten: bool,
    /// Whether the key must go on to the application after `commit`
    pub forward: bool,
    /// The committed text, empty when nothing was committed
    pub commit: String,
    /// The preedit after the key
    pub preedit: String,
    /// The cursor in `preedit`, as a UTF-8 byte offset
    pub cursor: u32,
    /// Whether the preedit is empty, being typed, or a conversion result
    pub state: PreeditState,
    /// The shown page of the candidate window; `None` when it is closed
    pub candidates: Option<CandidatePage>,
    /// The real-time guide; `None` when there is none
    pub guide: Option<Guide>,
    /// new in version 3: Some while registering a word, None otherwise
    pub registration: Option<Registration>,
    /// new in version 4: one line for the user, Some once per connection
    /// after a reload found a problem with the settings or the dictionaries
    pub notice: Option<String>,
    /// new in version 7: sekka_context_get_purge_prompt, the line about
    /// deleting a dictionary entry with Ctrl-X, as libsekka gives it; `None`
    /// when there is none. It comes with the candidate window open, or on the
    /// staged candidate (then without a guide), never while registering.
    pub purge: Option<String>,
}

/// A response from the server, one per request
// Output is the common response and is moved once per request, so boxing it
// would add an allocation per key for no gain; the shape also stays as the TIP
// uses it.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Response {
    /// The answer to [`Request::Hello`]
    Hello {
        /// The server's [`PROTOCOL_VERSION`]
        version: u32,
        /// A one-line message for the user when something is wrong (for
        /// example, the master dictionary could not be opened)
        notice: Option<String>,
    },
    /// The answer to [`Request::TestKey`]
    Verdict(Verdict),
    /// The answer to [`Request::ProcessKey`], [`Request::Reset`] and
    /// [`Request::Click`]
    Output(Output),
    /// new in version 4: the answer to ReloadSettings, sent once the
    /// settings are applied and any dictionary change is done or has failed
    Reloaded {
        /// The line about the problems the reload found, when it is not the
        /// one the connections were told last; `None` otherwise
        notice: Option<String>,
    },
    /// new in version 5: the answer to Stop, sent before the server saves
    /// the user dictionary and ends
    Stopping,
    /// The request could not be handled
    Error(String),
}

/// Encodes a request as one pipe message
pub fn encode_request(r: &Request) -> Vec<u8> {
    encode(r)
}

/// Decodes one pipe message as a request
pub fn decode_request(b: &[u8]) -> Result<Request, String> {
    decode(b)
}

/// Encodes a response as one pipe message
pub fn encode_response(r: &Response) -> Vec<u8> {
    encode(r)
}

/// Decodes one pipe message as a response
pub fn decode_response(b: &[u8]) -> Result<Response, String> {
    decode(b)
}

fn encode<T: Serialize>(value: &T) -> Vec<u8> {
    // The message types hold only strings, integers, booleans and enums, which
    // serde_json always serializes; an error here would be a bug in this crate.
    serde_json::to_vec(value).expect("protocol messages always serialize")
}

fn decode<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Result<T, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("malformed message: {e}"))
}

/// Why a call through a [`Transport`] failed
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    /// No response came within the time limit. The connection is closed.
    Timeout,
    /// There is no connection (no server, or it went away)
    Disconnected,
    /// The other side sent something that is not a valid message
    Protocol(String),
}

impl fmt::Display for CallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CallError::Timeout => write!(f, "the server did not answer in time"),
            CallError::Disconnected => write!(f, "not connected to the server"),
            CallError::Protocol(message) => write!(f, "protocol error: {message}"),
        }
    }
}

impl std::error::Error for CallError {}

/// A connection to the server that answers one request at a time
pub trait Transport {
    /// Sends `request` and waits at most `timeout` for its response
    fn call(&mut self, request: &Request, timeout: Duration) -> Result<Response, CallError>;
}

/// Where one user's server listens
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    /// The full pipe name, directly under `\\.\pipe\`
    pub pipe_name: String,
    /// The name of the mutex that keeps one server per endpoint
    pub instance_name: String,
}

impl Endpoint {
    /// The endpoint of the user with the string SID `user_sid`
    ///
    /// `suffix` keeps servers apart (tests start one server each); production
    /// passes `None`.
    pub fn for_user(user_sid: &str, suffix: Option<&str>) -> Endpoint {
        let base = match suffix {
            Some(suffix) => format!("sekka-{user_sid}-{suffix}"),
            None => format!("sekka-{user_sid}"),
        };
        Endpoint {
            pipe_name: format!(r"\\.\pipe\{base}"),
            instance_name: format!(r"Local\{base}"),
        }
    }
}

/// The SDDL security descriptor of the server's pipe
///
/// Full access for the local system (SY), the administrators (BA) and the user
/// (`user_sid`), who owns the server; read and write for ALL APPLICATION
/// PACKAGES (AC), so a TIP inside an AppContainer application can connect. The
/// DACL is protected (no inherited entries), and the low mandatory label lets a
/// low-integrity TIP write to it. No other user, group or session gets in.
pub fn pipe_sddl(user_sid: &str) -> String {
    format!("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;{user_sid})(A;;GRGW;;;AC)S:(ML;;NW;;;LW)")
}

/// The input profile of the text service, in the form `InstallLayoutOrTip`
/// takes: `<LANGID>:{<CLSID>}{<profile GUID>}`
///
/// The TIP's LANGID (0x0411), the CLSID of its COM class and the GUID of its
/// language profile. `sekka-server.exe --add-profile` and `--remove-profile`
/// add it to and remove it from the calling user's input methods.
// One line, so a plain text search finds the whole value.
#[rustfmt::skip]
pub const INPUT_PROFILE: &str = "0411:{E33736E7-1F00-45E5-A275-BA13BCDBD607}{CEF5A5CD-D367-46D4-B5DD-B2ECD7FD715F}";

#[cfg(test)]
mod tests {
    use super::*;

    const USER: &str = "S-1-5-21-1111111111-2222222222-3333333333-1001";

    fn key(vk: u32, ch: u32) -> KeyInput {
        KeyInput {
            vk,
            scan_code: 0x24,
            extended: false,
            is_release: false,
            modifiers: 0x4,
            ch,
            ch_plain: 'j' as u32,
        }
    }

    #[test]
    fn frame_every_request_round_trips() {
        let requests = [
            Request::Hello {
                version: PROTOCOL_VERSION,
            },
            Request::TestKey(key(0x4A, 0x0A)),
            Request::ProcessKey(KeyInput {
                is_release: true,
                extended: true,
                ..key(0x4A, 0)
            }),
            Request::Reset,
            Request::Click { index: 0 },
            Request::Click { index: 8 },
            Request::ReloadSettings,
            Request::Stop,
        ];
        for request in requests {
            let bytes = encode_request(&request);
            assert_eq!(decode_request(&bytes), Ok(request));
        }
    }

    #[test]
    fn frame_every_response_round_trips() {
        let responses = [
            Response::Hello {
                version: PROTOCOL_VERSION,
                notice: None,
            },
            Response::Hello {
                version: PROTOCOL_VERSION,
                notice: Some("辞書を開けませんでした".to_string()),
            },
            Response::Verdict(Verdict::Pass),
            Response::Verdict(Verdict::Eat),
            Response::Verdict(Verdict::CommitThenForward),
            Response::Output(Output {
                eaten: true,
                forward: true,
                commit: "漢字".to_string(),
                preedit: "𠮟る".to_string(),
                cursor: 7,
                state: PreeditState::Input,
                candidates: None,
                guide: Some(Guide {
                    text: "𠮟る".to_string(),
                    settle: Some(GuideSettle {
                        after_ms: 399,
                        text: String::new(),
                    }),
                }),
                registration: None,
                notice: Some(
                    "Sekka: config.json の HintKey が正しくないので既定値にしました".to_string(),
                ),
                purge: None,
            }),
            Response::Output(Output {
                eaten: true,
                forward: false,
                commit: String::new(),
                preedit: "幹事".to_string(),
                cursor: 6,
                state: PreeditState::Converted,
                candidates: Some(CandidatePage {
                    candidates: vec!["感じ".to_string(), "幹事".to_string()],
                    labels: vec!["a. ".to_string(), "s. ".to_string()],
                    selected: 1,
                    page: 1,
                    page_count: 2,
                    first_index: 7,
                    layout: CandidateLayout::Vertical,
                }),
                guide: None,
                registration: None,
                notice: None,
                purge: Some("削除 消す候補のキーを押す（Esc: やめる）".to_string()),
            }),
            Response::Output(Output {
                eaten: true,
                forward: false,
                commit: String::new(),
                preedit: "石𠮟".to_string(),
                cursor: 3,
                state: PreeditState::Converted,
                candidates: Some(CandidatePage {
                    candidates: vec!["石".to_string(), "席".to_string()],
                    labels: vec!["a. ".to_string(), "s. ".to_string()],
                    selected: 0,
                    page: 0,
                    page_count: 1,
                    first_index: 0,
                    layout: CandidateLayout::Horizontal,
                }),
                guide: None,
                registration: Some(Registration {
                    reading: "せっか".to_string(),
                    prompt: "せっか せき 登録 ".to_string(),
                    word: "石𠮟".to_string(),
                    cursor: 3,
                    segment: 3,
                }),
                notice: None,
                purge: None,
            }),
            Response::Output(Output {
                eaten: true,
                registration: Some(Registration {
                    reading: "ねこ".to_string(),
                    prompt: "ねこ 登録 ".to_string(),
                    ..Registration::default()
                }),
                ..Output::default()
            }),
            Response::Output(Output::default()),
            Response::Reloaded { notice: None },
            Response::Reloaded {
                notice: Some("Sekka: マスター辞書を開けませんでした".to_string()),
            },
            Response::Stopping,
            Response::Error("bad".to_string()),
        ];
        for response in responses {
            let bytes = encode_response(&response);
            assert_eq!(decode_response(&bytes), Ok(response));
        }
    }

    #[test]
    fn frame_garbage_is_an_error() {
        assert!(decode_request(b"\xff\x00").is_err());
        assert!(decode_response(b"{\"Nope\":1}").is_err());
        assert!(decode_request(&encode_response(&Response::Verdict(Verdict::Eat))).is_err());
    }

    #[test]
    fn endpoint_is_per_user_and_suffix() {
        let plain = Endpoint::for_user(USER, None);
        assert_eq!(plain.pipe_name, format!(r"\\.\pipe\sekka-{USER}"));
        assert_eq!(plain.instance_name, format!(r"Local\sekka-{USER}"));
        let test = Endpoint::for_user(USER, Some("t1"));
        assert_eq!(test.pipe_name, format!(r"\\.\pipe\sekka-{USER}-t1"));
        assert_ne!(test.instance_name, plain.instance_name);
        let other = Endpoint::for_user("S-1-5-21-1-2-3-1002", None);
        assert_ne!(other.pipe_name, plain.pipe_name);
    }

    /// The access control entries of the DACL, as (type, rights, trustee)
    fn dacl_entries(sddl: &str) -> Vec<(String, String, String)> {
        let dacl = sddl
            .strip_prefix("D:P")
            .and_then(|rest| rest.split("S:").next())
            .expect("a protected DACL comes first");
        dacl.trim_start_matches('(')
            .trim_end_matches(')')
            .split(")(")
            .map(|ace| {
                let fields: Vec<&str> = ace.split(';').collect();
                assert_eq!(fields.len(), 6, "{ace}");
                (
                    fields[0].to_string(),
                    fields[2].to_string(),
                    fields[5].to_string(),
                )
            })
            .collect()
    }

    #[test]
    fn sddl_allows_only_system_admins_the_user_and_app_containers() {
        let sddl = pipe_sddl(USER);
        let entries = dacl_entries(&sddl);
        let trustees: Vec<&str> = entries.iter().map(|e| e.2.as_str()).collect();
        assert_eq!(trustees, ["SY", "BA", USER, "AC"]);
        assert!(entries.iter().all(|e| e.0 == "A"), "{sddl}");
        let ac = entries.iter().find(|e| e.2 == "AC").unwrap();
        assert_eq!(ac.1, "GRGW");
    }

    #[test]
    fn sddl_has_the_low_mandatory_label() {
        let sddl = pipe_sddl(USER);
        assert!(sddl.ends_with("S:(ML;;NW;;;LW)"), "{sddl}");
    }

    #[test]
    fn sddl_never_names_users_everyone_or_authenticated_users() {
        let sddl = pipe_sddl(USER);
        for trustee in ["BU", "WD", "AU"] {
            assert!(!sddl.contains(trustee), "{trustee} in {sddl}");
        }
        for (_, _, trustee) in dacl_entries(&sddl) {
            assert!(!["BU", "WD", "AU"].contains(&trustee.as_str()));
        }
    }

    #[test]
    fn input_profile_has_the_install_layout_or_tip_form() {
        let (langid, guids) = INPUT_PROFILE.split_once(':').unwrap();
        assert_eq!(langid, "0411");
        let parts: Vec<&str> = guids
            .strip_prefix('{')
            .and_then(|g| g.strip_suffix('}'))
            .unwrap()
            .split("}{")
            .collect();
        assert_eq!(parts.len(), 2, "{INPUT_PROFILE}");
        for guid in parts {
            let groups: Vec<usize> = guid.split('-').map(str::len).collect();
            assert_eq!(groups, [8, 4, 4, 4, 12], "{guid}");
            assert!(guid
                .chars()
                .all(|c| c == '-' || c.is_ascii_digit() || c.is_ascii_uppercase()));
        }
    }
}
