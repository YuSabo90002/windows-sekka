// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Asking the running dictionary server to read the settings file again
//!
//! After a save the dialog connects to the user's server pipe, says `Hello`
//! with this build's protocol version and sends `Request::ReloadSettings`.
//! The server answers once the settings are applied to every connection and
//! any dictionary change is done, so the wait allows several seconds. When no
//! server runs, the saved file is read when the server next starts. The
//! dialog never starts the server (the TIP does).

use sekka_protocol::{CallError, Request, Response, Transport, PROTOCOL_VERSION};
use std::time::Duration;

/// How long `Hello` may take
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(2);

/// How long the reload may take: the server may open a new dictionary first
pub const RELOAD_TIMEOUT: Duration = Duration::from_secs(10);

/// What came of asking the server to read the settings again
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reload {
    /// The server read the settings again; `notice` is its line about a
    /// problem it found (`Response::Reloaded`)
    Delivered {
        /// The server's line, when it has one
        notice: Option<String>,
    },
    /// No server is running
    NotRunning,
    /// A server is there but did not do it; the reason, for the user
    Failed(String),
}

/// The result line of a save whose reload ended as `reload`
pub fn result_line(reload: &Reload) -> String {
    match reload {
        Reload::Delivered { notice: None } => "保存しました。次の打鍵から効きます。".to_string(),
        Reload::Delivered {
            notice: Some(notice),
        } => format!("保存しました。次の打鍵から効きます。{notice}"),
        Reload::NotRunning => {
            "保存しました。辞書サーバが動いていないので、次に起きたときに読みます。".to_string()
        }
        Reload::Failed(reason) => format!(
            "保存しました。辞書サーバに読み直しを頼めませんでした（{reason}）。次に辞書サーバが起きたときに読みます。"
        ),
    }
}

/// The reason of a failed call, for the user
fn call_failure(error: &CallError) -> Reload {
    match error {
        CallError::Timeout => Reload::Failed("応答がありません".to_string()),
        CallError::Disconnected => Reload::Failed("つながりが切れました".to_string()),
        CallError::Protocol(_) => Reload::Failed("応答を読めません".to_string()),
    }
}

/// Says `Hello` on `conn` and sends `Request::ReloadSettings`
pub fn request_reload(conn: &mut dyn Transport) -> Reload {
    let hello = Request::Hello {
        version: PROTOCOL_VERSION,
    };
    match conn.call(&hello, HELLO_TIMEOUT) {
        Ok(Response::Hello { version, .. }) if version == PROTOCOL_VERSION => {}
        Ok(Response::Hello { .. }) | Ok(Response::Error(_)) => {
            return Reload::Failed("辞書サーバの版が違います".to_string());
        }
        Ok(_) => return Reload::Failed("応答を読めません".to_string()),
        Err(error) => return call_failure(&error),
    }
    match conn.call(&Request::ReloadSettings, RELOAD_TIMEOUT) {
        Ok(Response::Reloaded { notice }) => Reload::Delivered { notice },
        Ok(Response::Error(_)) => Reload::Failed("辞書サーバが読み直しを断りました".to_string()),
        Ok(_) => Reload::Failed("応答を読めません".to_string()),
        Err(error) => call_failure(&error),
    }
}

/// Connects to this user's server and asks it to read the settings again
#[cfg(windows)]
pub fn send() -> Reload {
    use sekka_protocol::{current_user_sid, Endpoint, PipeClient};

    let sid = match current_user_sid() {
        Ok(sid) => sid,
        Err(error) => return call_failure(&error),
    };
    let endpoint = Endpoint::for_user(&sid, None);
    match PipeClient::connect(&endpoint, HELLO_TIMEOUT) {
        Ok(mut client) => request_reload(&mut client),
        Err(CallError::Disconnected) => Reload::NotRunning,
        Err(error) => call_failure(&error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A connection that answers from a list and records the requests
    struct Scripted {
        answers: Vec<Result<Response, CallError>>,
        requests: Vec<(Request, Duration)>,
    }

    impl Transport for Scripted {
        fn call(&mut self, request: &Request, timeout: Duration) -> Result<Response, CallError> {
            self.requests.push((request.clone(), timeout));
            self.answers.remove(0)
        }
    }

    fn scripted(answers: Vec<Result<Response, CallError>>) -> Scripted {
        Scripted {
            answers,
            requests: Vec::new(),
        }
    }

    fn hello() -> Result<Response, CallError> {
        Ok(Response::Hello {
            version: PROTOCOL_VERSION,
            notice: None,
        })
    }

    #[test]
    fn reload_sends_hello_then_reload_settings() {
        let mut conn = scripted(vec![hello(), Ok(Response::Reloaded { notice: None })]);
        assert_eq!(
            request_reload(&mut conn),
            Reload::Delivered { notice: None }
        );
        assert_eq!(
            conn.requests,
            [
                (
                    Request::Hello {
                        version: PROTOCOL_VERSION
                    },
                    HELLO_TIMEOUT
                ),
                (Request::ReloadSettings, RELOAD_TIMEOUT),
            ]
        );
    }

    #[test]
    fn reload_carries_the_servers_notice() {
        let notice = Some("Sekka: 辞書を開けませんでした".to_string());
        let mut conn = scripted(vec![
            hello(),
            Ok(Response::Reloaded {
                notice: notice.clone(),
            }),
        ]);
        assert_eq!(request_reload(&mut conn), Reload::Delivered { notice });
    }

    #[test]
    fn reload_failures_are_told() {
        let mut conn = scripted(vec![Ok(Response::Error("version".to_string()))]);
        assert!(matches!(request_reload(&mut conn), Reload::Failed(_)));
        assert_eq!(conn.requests.len(), 1);

        let mut conn = scripted(vec![hello(), Err(CallError::Timeout)]);
        assert_eq!(
            request_reload(&mut conn),
            Reload::Failed("応答がありません".to_string())
        );

        let mut conn = scripted(vec![Err(CallError::Disconnected)]);
        assert!(matches!(request_reload(&mut conn), Reload::Failed(_)));
    }
}
