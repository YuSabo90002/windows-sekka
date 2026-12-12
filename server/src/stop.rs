// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! `sekka-server.exe --stop`: asks the user's running server to stop
//!
//! It says `Hello` in this protocol version and sends
//! [`sekka_protocol::Request::Stop`]. The server answers `Stopping`, finishes
//! the requests queued before it, saves the user dictionary and ends; this
//! side then waits for the server's instance mutex to go away, at most
//! [`STOP_TIMEOUT`] in all. It uses only the local named pipe and the mutex:
//! it prints nothing, writes no file, and never kills the server (the
//! installer does that when the stop fails).

use sekka_protocol::{CallError, Request, Response, Transport, PROTOCOL_VERSION};
use std::time::Duration;

/// How long `--stop` waits in all for the server to answer and end
pub const STOP_TIMEOUT: Duration = Duration::from_secs(5);

/// How `--stop` ended
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopResult {
    /// The server saved the user dictionary and ended, or none was running
    Stopped,
    /// The server answered but refused (for example a server of another
    /// protocol version, which refuses the `Hello`)
    Refused,
    /// The server did not answer, or did not end in time
    NoAnswer,
}

impl StopResult {
    /// The exit code of `sekka-server.exe --stop`: 0 stopped (or not
    /// running), 3 refused, 4 no answer or still running
    pub fn exit_code(self) -> u8 {
        match self {
            StopResult::Stopped => 0,
            StopResult::Refused => 3,
            StopResult::NoAnswer => 4,
        }
    }
}

/// What the server said to `Hello` and `Stop`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// It answered `Stopping`, or the connection closed, as it does when the
    /// server ends: wait for the process to end
    Stopping,
    /// It answered something else, or something that is not a message
    Refused,
    /// No answer within the time limit
    NoAnswer,
}

/// Says `Hello` on `conn` and sends `Stop`, each within `timeout`
pub fn ask_to_stop(conn: &mut dyn Transport, timeout: Duration) -> Answer {
    let hello = Request::Hello {
        version: PROTOCOL_VERSION,
    };
    match conn.call(&hello, timeout) {
        Ok(Response::Hello { version, .. }) if version == PROTOCOL_VERSION => {}
        Ok(_) | Err(CallError::Protocol(_)) => return Answer::Refused,
        Err(CallError::Timeout) => return Answer::NoAnswer,
        Err(CallError::Disconnected) => return Answer::Stopping,
    }
    match conn.call(&Request::Stop, timeout) {
        Ok(Response::Stopping) | Err(CallError::Disconnected) => Answer::Stopping,
        Ok(_) | Err(CallError::Protocol(_)) => Answer::Refused,
        Err(CallError::Timeout) => Answer::NoAnswer,
    }
}

#[cfg(windows)]
pub use windows_side::stop_server;

#[cfg(windows)]
mod windows_side {
    use super::{ask_to_stop, Answer, StopResult, STOP_TIMEOUT};
    use sekka_protocol::{CallError, Endpoint, PipeClient};
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use std::thread;
    use std::time::{Duration, Instant};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};

    /// How often the mutex and the pipe are looked at again
    const POLL: Duration = Duration::from_millis(50);

    /// Asks the server of `endpoint` to stop and waits for it to end, at
    /// most [`STOP_TIMEOUT`]
    pub fn stop_server(endpoint: &Endpoint) -> StopResult {
        let deadline = Instant::now() + STOP_TIMEOUT;
        let left = || deadline.saturating_duration_since(Instant::now());
        // A server that is still opening its dictionaries holds the mutex but
        // has no pipe yet: wait for the pipe while the mutex is there.
        let mut client = loop {
            match PipeClient::connect(endpoint, left()) {
                Ok(client) => break client,
                Err(CallError::Disconnected) if !server_running(endpoint) => {
                    return StopResult::Stopped;
                }
                Err(CallError::Disconnected) if !left().is_zero() => thread::sleep(POLL),
                Err(_) => return StopResult::NoAnswer,
            }
        };
        match ask_to_stop(&mut client, left()) {
            Answer::Stopping => {}
            Answer::Refused => return StopResult::Refused,
            Answer::NoAnswer => return StopResult::NoAnswer,
        }
        drop(client);
        loop {
            if !server_running(endpoint) {
                return StopResult::Stopped;
            }
            if left().is_zero() {
                return StopResult::NoAnswer;
            }
            thread::sleep(POLL.min(left()));
        }
    }

    /// Whether the instance mutex of `endpoint` exists, that is, whether a
    /// server process of it is still running
    fn server_running(endpoint: &Endpoint) -> bool {
        let name: Vec<u16> = endpoint
            .instance_name
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `name` is a NUL-terminated wide string that outlives the call.
        match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(name.as_ptr())) } {
            Ok(handle) => {
                // SAFETY: OpenMutexW succeeded, so `handle` is an open handle we
                // own; dropping it closes it at once, so it does not keep the
                // mutex alive.
                drop(unsafe { OwnedHandle::from_raw_handle(handle.0) });
                true
            }
            // Any other failure (such as access denied) means the mutex is there.
            Err(e) => e.code() != ERROR_FILE_NOT_FOUND.to_hresult(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Server, ServerConfig};

    /// A scratch folder of one test, removed on drop
    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(test: &str) -> Scratch {
            let dir = std::env::temp_dir()
                .join(format!("sekka-server-stop-{}-{test}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }

        fn config(&self) -> ServerConfig {
            ServerConfig {
                master_dict: Some(self.0.join("missing").join("master-dict.db")),
                user_dict: Some(self.0.join("user-dict.db")),
                settings: Some(self.0.join("missing").join("config.json")),
                reply_delay: Duration::ZERO,
                dictionary_open_delay: Duration::ZERO,
            }
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A transport that answers from a list, for the answers no server of
    /// this version gives
    struct Scripted(Vec<Result<Response, CallError>>);

    impl Transport for Scripted {
        fn call(&mut self, _: &Request, _: Duration) -> Result<Response, CallError> {
            self.0.remove(0)
        }
    }

    #[test]
    fn stop_exit_codes() {
        assert_eq!(StopResult::Stopped.exit_code(), 0);
        assert_eq!(StopResult::Refused.exit_code(), 3);
        assert_eq!(StopResult::NoAnswer.exit_code(), 4);
    }

    #[test]
    fn stop_is_answered_and_the_server_ends() {
        let scratch = Scratch::new("ask");
        let server = Server::start(scratch.config());
        let mut conn = server.connect_in_process();
        assert_eq!(ask_to_stop(&mut conn, STOP_TIMEOUT), Answer::Stopping);
        assert!(server.wait_stopped(STOP_TIMEOUT));
        assert!(server.stop_signal().is_set());
    }

    #[test]
    fn stop_to_another_version_is_refused() {
        let old_server = |hello| Scripted(vec![Ok(hello)]);
        let mut refused = old_server(Response::Error("protocol version 5".into()));
        assert_eq!(ask_to_stop(&mut refused, STOP_TIMEOUT), Answer::Refused);
        let mut other = old_server(Response::Hello {
            version: PROTOCOL_VERSION - 1,
            notice: None,
        });
        assert_eq!(ask_to_stop(&mut other, STOP_TIMEOUT), Answer::Refused);
        let mut slow = Scripted(vec![Err(CallError::Timeout)]);
        assert_eq!(ask_to_stop(&mut slow, STOP_TIMEOUT), Answer::NoAnswer);
        let hello = Ok(Response::Hello {
            version: PROTOCOL_VERSION,
            notice: None,
        });
        let mut no_stop = Scripted(vec![hello.clone(), Ok(Response::Error("no".into()))]);
        assert_eq!(ask_to_stop(&mut no_stop, STOP_TIMEOUT), Answer::Refused);
        let mut gone = Scripted(vec![hello, Err(CallError::Disconnected)]);
        assert_eq!(ask_to_stop(&mut gone, STOP_TIMEOUT), Answer::Stopping);
    }
}
