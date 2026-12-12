// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! # sekka-server - the per-user Sekka dictionary server for Windows
//!
//! One server runs per user, at medium integrity. It links libsekka
//! statically and calls only its C ABI (`sekka::capi::sekka_*`). It opens the
//! master dictionary and the user dictionary when it starts (and again when
//! the settings move them), and keeps one libsekka input
//! context per connection. Every TIP (one per application) connects over a
//! named pipe; tests can also connect in process ([`Server::connect_in_process`]).
//!
//! All libsekka state lives on one owner thread. Connections hand it requests
//! over a channel and wait for its responses.
//!
//! The settings file (`%APPDATA%\Sekka\config.json`, [`sekka_config`]) is
//! read when the server starts and again on every
//! `sekka_protocol::Request::ReloadSettings`, and applied to every context. A
//! dictionary whose place the settings change is opened off the owner thread,
//! so keys never wait for it.
//!
//! A `sekka_protocol::Request::Stop` (sent by `sekka-server.exe --stop`,
//! [`stop`]) ends the owner thread once the requests queued before it are
//! answered and the user dictionary is saved; the pipe server then ends the
//! process.
//!
//! Nothing typed, previewed or committed is written anywhere but to the pipe
//! (and, through libsekka's learning, to the user dictionary).

mod cli;
mod owner;
mod paths;
#[cfg(windows)]
pub mod pipe_server;
#[cfg(windows)]
pub mod profile;
mod session;
pub mod stop;

pub use cli::{Action, CommandLine};
pub use owner::{InProcessConnection, Server, StopSignal};
pub use paths::{default_master_dict, default_user_dict};

use std::path::PathBuf;
use std::time::Duration;

/// How to start a [`Server`]
#[derive(Debug, Clone, Default)]
pub struct ServerConfig {
    /// The master dictionary; `Some` wins over the settings' `DictionaryPath`,
    /// and with neither the server takes [`default_master_dict`]
    pub master_dict: Option<PathBuf>,
    /// The user dictionary; `Some` wins over the settings' `UserDictionaryPath`,
    /// and with neither the server takes [`default_user_dict`]
    pub user_dict: Option<PathBuf>,
    /// The settings file; `None` takes [`sekka_config::default_path`]
    pub settings: Option<PathBuf>,
    /// For tests only (zero in production): how long the server waits before
    /// it answers each request other than `Hello`, to play a slow server
    pub reply_delay: Duration,
    /// For tests only (zero in production): how much longer opening a
    /// dictionary takes, to play a slow disk
    pub dictionary_open_delay: Duration,
}
