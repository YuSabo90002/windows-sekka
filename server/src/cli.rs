// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The command line of `sekka-server.exe`

use crate::ServerConfig;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

/// What `sekka-server.exe` does
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Action {
    /// Serve the user's pipe (no action flag)
    #[default]
    Serve,
    /// --add-profile: InstallLayoutOrTip(INPUT_PROFILE, 0) for the calling user
    AddProfile,
    /// --remove-profile: InstallLayoutOrTip(INPUT_PROFILE, ILOT_UNINSTALL)
    RemoveProfile,
    /// --stop: ask the user's server to stop and wait up to 5 seconds
    Stop,
}

/// The parsed command line:
/// `sekka-server.exe [--master-dict PATH] [--user-dict PATH] [--settings PATH]
/// [--endpoint-suffix NAME] [--reply-delay-ms N]`, or
/// `sekka-server.exe --add-profile` or `sekka-server.exe --remove-profile`
/// alone, or `sekka-server.exe --stop [--endpoint-suffix NAME]`
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandLine {
    /// What to do: serve, add or remove the input profile and exit, or stop
    /// the running server and exit
    pub action: Action,
    /// `--master-dict PATH`
    pub master_dict: Option<PathBuf>,
    /// `--user-dict PATH`
    pub user_dict: Option<PathBuf>,
    /// `--settings PATH`: the settings file instead of `%APPDATA%\Sekka\config.json`
    pub settings: Option<PathBuf>,
    /// `--endpoint-suffix NAME`: listen on a separate endpoint (tests)
    pub endpoint_suffix: Option<String>,
    /// `--reply-delay-ms N`: answer slowly (tests)
    pub reply_delay_ms: u64,
}

impl CommandLine {
    /// Parses the arguments after the program name
    ///
    /// `--add-profile` and `--remove-profile` take no other argument, and
    /// `--stop` takes only `--endpoint-suffix`.
    pub fn parse<I: IntoIterator<Item = OsString>>(args: I) -> Result<CommandLine, String> {
        let mut parsed = CommandLine::default();
        let mut args = args.into_iter();
        let mut count = 0;
        let mut actions = 0;
        let mut server_flags = 0;
        while let Some(flag) = args.next() {
            count += 1;
            let flag = flag
                .into_string()
                .map_err(|f| format!("unknown argument {f:?}"))?;
            if !matches!(
                flag.as_str(),
                "--add-profile" | "--remove-profile" | "--stop" | "--endpoint-suffix"
            ) {
                server_flags += 1;
            }
            let mut value = || args.next().ok_or_else(|| format!("{flag} needs a value"));
            match flag.as_str() {
                "--add-profile" => {
                    parsed.action = Action::AddProfile;
                    actions += 1;
                }
                "--remove-profile" => {
                    parsed.action = Action::RemoveProfile;
                    actions += 1;
                }
                "--stop" => {
                    parsed.action = Action::Stop;
                    actions += 1;
                }
                "--master-dict" => parsed.master_dict = Some(PathBuf::from(value()?)),
                "--user-dict" => parsed.user_dict = Some(PathBuf::from(value()?)),
                "--settings" => parsed.settings = Some(PathBuf::from(value()?)),
                "--endpoint-suffix" => {
                    let suffix = value()?
                        .into_string()
                        .map_err(|_| "--endpoint-suffix must be text".to_string())?;
                    if suffix.is_empty()
                        || !suffix
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                    {
                        return Err(
                            "--endpoint-suffix takes letters, digits, '-' and '_'".to_string()
                        );
                    }
                    parsed.endpoint_suffix = Some(suffix);
                }
                "--reply-delay-ms" => {
                    let text = value()?;
                    parsed.reply_delay_ms = text
                        .to_str()
                        .and_then(|t| t.parse().ok())
                        .ok_or_else(|| "--reply-delay-ms takes a number".to_string())?;
                }
                _ => return Err(format!("unknown argument {flag}")),
            }
        }
        match parsed.action {
            Action::Serve => {}
            Action::AddProfile | Action::RemoveProfile if count != 1 => {
                return Err("--add-profile and --remove-profile take no other argument".to_string());
            }
            Action::AddProfile | Action::RemoveProfile => {}
            Action::Stop if actions != 1 || server_flags != 0 => {
                return Err("--stop takes no other argument but --endpoint-suffix".to_string());
            }
            Action::Stop => {}
        }
        Ok(parsed)
    }

    /// The server settings this command line asks for
    pub fn server_config(&self) -> ServerConfig {
        ServerConfig {
            master_dict: self.master_dict.clone(),
            user_dict: self.user_dict.clone(),
            settings: self.settings.clone(),
            reply_delay: Duration::from_millis(self.reply_delay_ms),
            dictionary_open_delay: Duration::ZERO,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<CommandLine, String> {
        CommandLine::parse(args.iter().map(OsString::from))
    }

    #[test]
    fn no_arguments_take_the_defaults() {
        assert_eq!(parse(&[]), Ok(CommandLine::default()));
        let config = parse(&[]).unwrap().server_config();
        assert!(config.master_dict.is_none() && config.user_dict.is_none());
        assert!(config.settings.is_none());
        assert!(config.reply_delay.is_zero());
    }

    #[test]
    fn every_flag_is_read() {
        let parsed = parse(&[
            "--master-dict",
            "m.db",
            "--user-dict",
            "u.db",
            "--settings",
            "config.json",
            "--endpoint-suffix",
            "test-1",
            "--reply-delay-ms",
            "150",
        ])
        .unwrap();
        assert_eq!(parsed.master_dict, Some(PathBuf::from("m.db")));
        assert_eq!(parsed.user_dict, Some(PathBuf::from("u.db")));
        assert_eq!(
            parsed.server_config().settings,
            Some(PathBuf::from("config.json"))
        );
        assert_eq!(parsed.endpoint_suffix.as_deref(), Some("test-1"));
        assert_eq!(
            parsed.server_config().reply_delay,
            Duration::from_millis(150)
        );
    }

    #[test]
    fn the_profile_flags_are_read() {
        let add = parse(&["--add-profile"]).unwrap();
        assert_eq!(add.action, Action::AddProfile);
        assert_eq!(
            add,
            CommandLine {
                action: Action::AddProfile,
                ..CommandLine::default()
            }
        );
        assert_eq!(
            parse(&["--remove-profile"]).unwrap().action,
            Action::RemoveProfile
        );
        assert_eq!(parse(&[]).unwrap().action, Action::Serve);
    }

    #[test]
    fn the_profile_flags_take_no_other_argument() {
        assert!(parse(&["--add-profile", "--remove-profile"]).is_err());
        assert!(parse(&["--remove-profile", "--add-profile"]).is_err());
        assert!(parse(&["--add-profile", "--add-profile"]).is_err());
        assert!(parse(&["--add-profile", "--master-dict", "m.db"]).is_err());
        assert!(parse(&["--settings", "config.json", "--remove-profile"]).is_err());
        assert!(parse(&["--remove-profile", "--reply-delay-ms", "5"]).is_err());
        assert!(parse(&["--add-profile", "--verbose"]).is_err());
    }

    #[test]
    fn the_stop_flag_is_read() {
        let stop = parse(&["--stop"]).unwrap();
        assert_eq!(
            stop,
            CommandLine {
                action: Action::Stop,
                ..CommandLine::default()
            }
        );
        for args in [
            ["--stop", "--endpoint-suffix", "test-1"],
            ["--endpoint-suffix", "test-1", "--stop"],
        ] {
            let parsed = parse(&args).unwrap();
            assert_eq!(parsed.action, Action::Stop);
            assert_eq!(parsed.endpoint_suffix.as_deref(), Some("test-1"));
        }
    }

    #[test]
    fn the_stop_flag_takes_only_the_endpoint_suffix() {
        assert!(parse(&["--stop", "--stop"]).is_err());
        assert!(parse(&["--stop", "--add-profile"]).is_err());
        assert!(parse(&["--remove-profile", "--stop"]).is_err());
        assert!(parse(&["--stop", "--master-dict", "m.db"]).is_err());
        assert!(parse(&["--user-dict", "u.db", "--stop"]).is_err());
        assert!(parse(&["--stop", "--settings", "config.json"]).is_err());
        assert!(parse(&["--stop", "--reply-delay-ms", "5"]).is_err());
        assert!(parse(&["--stop", "--endpoint-suffix"]).is_err());
        assert!(parse(&["--stop", "--endpoint-suffix", r"a\b"]).is_err());
        assert!(parse(&["--stop", "--verbose"]).is_err());
    }

    #[test]
    fn bad_arguments_are_refused() {
        assert!(parse(&["--master-dict"]).is_err());
        assert!(parse(&["--settings"]).is_err());
        assert!(parse(&["--reply-delay-ms", "soon"]).is_err());
        assert!(parse(&["--endpoint-suffix", r"a\b"]).is_err());
        assert!(parse(&["--endpoint-suffix", ""]).is_err());
        assert!(parse(&["--verbose"]).is_err());
    }
}
