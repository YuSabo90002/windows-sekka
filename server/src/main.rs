// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! `sekka-server.exe`: the per-user Sekka dictionary server
//!
//! `sekka-server.exe [--master-dict PATH] [--user-dict PATH] [--settings PATH]
//! [--endpoint-suffix NAME] [--reply-delay-ms N]`
//!
//! `--settings` names the settings file; without it the server reads
//! `%APPDATA%\Sekka\config.json`.
//!
//! Exits with 0 at once when a server for the same endpoint is already running.
//!
//! `sekka-server.exe --add-profile` and `sekka-server.exe --remove-profile`
//! add the text service to the calling user's input methods or remove it, and
//! exit with 0 on success and 1 on failure without serving.
//!
//! `sekka-server.exe --stop [--endpoint-suffix NAME]` asks the user's running
//! server to save the user dictionary and end, and waits up to 5 seconds: it
//! exits with 0 when the server ended or none was running, 3 when the server
//! refused (another protocol version), and 4 when it did not answer or end in
//! time. It never kills the server.
//!
//! A serving server exits with 0 once a `Stop` request has ended it.
//!
//! A bad command line exits with 2.

// A release build shows no console window: TIPs start it in the background.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

#[cfg(windows)]
fn main() -> ExitCode {
    use sekka_protocol::{current_user_sid, Endpoint};
    use sekka_server::pipe_server::{run, Stopped};
    use sekka_server::{profile, stop, Action, CommandLine};

    let Ok(args) = CommandLine::parse(std::env::args_os().skip(1)) else {
        return ExitCode::from(2);
    };
    let changed = match args.action {
        Action::Serve | Action::Stop => None,
        Action::AddProfile => Some(profile::add()),
        Action::RemoveProfile => Some(profile::remove()),
    };
    if let Some(changed) = changed {
        return if changed {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    let Ok(sid) = current_user_sid() else {
        // --stop could not reach any server: "did not answer".
        return match args.action {
            Action::Stop => ExitCode::from(stop::StopResult::NoAnswer.exit_code()),
            _ => ExitCode::FAILURE,
        };
    };
    let endpoint = Endpoint::for_user(&sid, args.endpoint_suffix.as_deref());
    if args.action == Action::Stop {
        return ExitCode::from(stop::stop_server(&endpoint).exit_code());
    }
    match run(&endpoint, &sid, args.server_config()) {
        Stopped::AlreadyRunning | Stopped::Requested => ExitCode::SUCCESS,
        Stopped::Failed(_) => ExitCode::FAILURE,
    }
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    eprintln!("sekka-server runs on Windows only");
    ExitCode::FAILURE
}
