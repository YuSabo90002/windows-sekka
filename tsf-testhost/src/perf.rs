// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `--perf` mode's command line and its `[PERF]` record lines, on any
//! platform
//!
//! The Windows part measures (the process memory counters and the clock);
//! how the values become the record lines lives here so that the form of
//! the lines and the arithmetic are checked on Linux too. The lines are a
//! record only: the exit code never depends on whether a limit is exceeded.

use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The limit of the server's working set plus the TIP's increase, in KiB
/// (45 MB, counting 1 MB as 1000 KiB as `e2e/test_rss_budget.py` does)
pub const LIMIT_KIB: u64 = 45_000;

/// The limit from the profile's activation to the first key in the preedit
pub const ACTIVATE_LIMIT_MS: u64 = 200;

/// The limit (exclusive) of the Ctrl-J latency, for the median and the maximum
pub const LATENCY_LIMIT_MS: u64 = 100;

/// How many Ctrl-J latencies are measured
pub const LATENCY_SAMPLES: usize = 23;

/// How many of the first latencies are dropped (the warm-up); no other
/// sample is ever dropped
pub const LATENCY_DROPPED: usize = 3;

/// How many times the 20 words are converted before the memory is read
pub const STEADY_ROUNDS: u32 = 3;

/// What one invocation of the test host does
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// No arguments: the small dictionary and the `[TSF-HOST]` runs
    Plain,
    /// `--perf --master-dict <PATH>`: the full dictionary and the `[PERF]`
    /// record lines
    Perf {
        /// The master dictionary the server opens
        master_dict: PathBuf,
    },
}

/// Reads the command line (without the program name)
pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<Mode, String> {
    let mut perf = false;
    let mut master_dict = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--perf" => perf = true,
            "--master-dict" => {
                let path = args.next().ok_or("--master-dict needs a path")?;
                master_dict = Some(PathBuf::from(path));
            }
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    match (perf, master_dict) {
        (false, None) => Ok(Mode::Plain),
        (true, Some(master_dict)) => Ok(Mode::Perf { master_dict }),
        (true, None) => Err("--perf needs --master-dict <PATH>".into()),
        (false, Some(_)) => Err("--master-dict is used only with --perf".into()),
    }
}

/// The raw memory counters (`GetProcessMemoryInfo`), in bytes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    /// The server's `WorkingSetSize` in the steady state
    pub server_working_set: u64,
    /// The server's `PrivateUsage` in the steady state
    pub server_private_usage: u64,
    /// The host's own `WorkingSetSize` before the Sekka profile is activated
    pub host_without_sekka: u64,
    /// The host's own `WorkingSetSize` in the steady state
    pub host_with_sekka: u64,
}

/// Bytes as whole KiB (rounded down)
fn kib(bytes: u64) -> i64 {
    i64::try_from(bytes / 1024).unwrap_or(i64::MAX)
}

/// A duration as milliseconds with three decimals (whole microseconds)
fn ms(d: Duration) -> String {
    let us = d.as_micros();
    format!("{}.{:03}", us / 1000, us % 1000)
}

/// The memory line. The TIP's increase is the host's working set with Sekka
/// minus without it (it may be negative), and the sum adds it to the
/// server's working set.
pub fn memory_line(m: &Memory) -> String {
    let server = kib(m.server_working_set);
    let without = kib(m.host_without_sekka);
    let with = kib(m.host_with_sekka);
    let delta = with - without;
    format!(
        "[PERF] memory server_working_set_kib={server} server_private_usage_kib={} \
         host_without_sekka_kib={without} host_with_sekka_kib={with} tip_delta_kib={delta} \
         sum_kib={} limit_kib={LIMIT_KIB}",
        kib(m.server_private_usage),
        server + delta,
    )
}

/// The activation line: from just before the profile is activated until the
/// first key is in the preedit (the pipe connection included)
pub fn activate_line(elapsed: Duration) -> String {
    format!(
        "[PERF] activate ms={} limit_ms={ACTIVATE_LIMIT_MS}",
        ms(elapsed)
    )
}

/// The median and the maximum of the samples after the first
/// [`LATENCY_DROPPED`]; an error unless there are exactly
/// [`LATENCY_SAMPLES`]. The median of an even count is the mean of the two
/// middle values.
pub fn latency_stats(samples: &[Duration]) -> Result<(Duration, Duration), String> {
    if samples.len() != LATENCY_SAMPLES {
        return Err(format!(
            "{} latency samples, not {LATENCY_SAMPLES}",
            samples.len()
        ));
    }
    let mut kept = samples[LATENCY_DROPPED..].to_vec();
    kept.sort();
    let n = kept.len();
    let median = if n % 2 == 0 {
        (kept[n / 2 - 1] + kept[n / 2]) / 2
    } else {
        kept[n / 2]
    };
    Ok((median, kept[n - 1]))
}

/// The latency line, from exactly [`LATENCY_SAMPLES`] samples in the order
/// they were taken
pub fn latency_line(samples: &[Duration]) -> Result<String, String> {
    let (median, max) = latency_stats(samples)?;
    Ok(format!(
        "[PERF] latency count={LATENCY_SAMPLES} dropped={LATENCY_DROPPED} median_ms={} max_ms={} \
         limit_ms={LATENCY_LIMIT_MS}",
        ms(median),
        ms(max)
    ))
}

/// How long the server the host started may take to answer keys in time
/// (counted from its start)
pub const SERVER_READY_LIMIT: Duration = Duration::from_secs(30);

/// The server the host started answers keys in time, with the full
/// dictionary: the precondition of the activation clock ("the dictionary
/// server is running", constitution IV)
///
/// Only the host's wait for the server makes one ([`ServerReady::reached`]),
/// and [`ActivateClock::start`] needs one, so the clock cannot start before
/// the server is ready.
#[derive(Debug)]
pub struct ServerReady {
    /// When the server was found ready
    at: Instant,
    /// From the server's start until then
    waited: Duration,
    /// How many readiness probes were sent
    probes: u32,
}

impl ServerReady {
    /// The server started at `launched` is ready now, after `probes` probes
    pub fn reached(launched: Instant, probes: u32) -> ServerReady {
        let at = Instant::now();
        ServerReady {
            at,
            waited: at.saturating_duration_since(launched),
            probes,
        }
    }

    /// The `[TSF-HOST] perf server-ready` line of this wait
    pub fn line(&self) -> String {
        server_ready_line(self.waited, self.probes)
    }
}

/// The record line of the wait for the server (a record only, no limit),
/// printed before the `[PERF]` lines
pub fn server_ready_line(waited: Duration, probes: u32) -> String {
    format!(
        "[TSF-HOST] perf server-ready ms={} probes={probes}",
        ms(waited)
    )
}

/// The activation clock: it starts only once the server is ready, so the
/// time it gives never includes the wait for the server
#[derive(Debug)]
pub struct ActivateClock {
    started: Instant,
}

impl ActivateClock {
    /// Starts the clock now; `ready` proves the server is ready
    pub fn start(ready: &ServerReady) -> ActivateClock {
        ActivateClock {
            started: Instant::now().max(ready.at),
        }
    }

    /// The time since the clock started
    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }
}

/// The left Shift key (`VK_LSHIFT`)
const VK_LSHIFT: u16 = 0xA0;

/// The left Ctrl key (`VK_LCONTROL`)
const VK_LCONTROL: u16 = 0xA2;

/// The real input of one `--perf` stroke, as `(virtual key, is release)` in
/// the order it goes into one `SendInput`: the modifiers go down (Shift, then
/// Ctrl), the key goes down and up, then the modifiers go up in the reverse
/// order. No pause is put between them, so no fixed wait is added to a
/// measured time.
pub fn perf_key_sequence(vk: u16, shift: bool, ctrl: bool) -> Vec<(u16, bool)> {
    let modifiers: Vec<u16> = [(shift, VK_LSHIFT), (ctrl, VK_LCONTROL)]
        .into_iter()
        .filter_map(|(held, key)| held.then_some(key))
        .collect();
    let mut sequence: Vec<(u16, bool)> = modifiers.iter().map(|&key| (key, false)).collect();
    sequence.push((vk, false));
    sequence.push((vk, true));
    sequence.extend(modifiers.iter().rev().map(|&key| (key, true)));
    sequence
}

/// The line printed instead of the record when something could not be
/// measured
pub fn fail_line(reason: &str) -> String {
    format!("[PERF] fail {reason}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms_of(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn e11_memory_line_has_raw_counters_delta_sum_and_limit() {
        let m = Memory {
            server_working_set: 30_000 * 1024 + 1023,
            server_private_usage: 12_345 * 1024,
            host_without_sekka: 20_000 * 1024,
            host_with_sekka: 27_500 * 1024 + 512,
        };
        assert_eq!(
            memory_line(&m),
            "[PERF] memory server_working_set_kib=30000 server_private_usage_kib=12345 \
             host_without_sekka_kib=20000 host_with_sekka_kib=27500 tip_delta_kib=7500 \
             sum_kib=37500 limit_kib=45000"
        );
    }

    #[test]
    fn e11_memory_line_keeps_a_negative_delta() {
        let m = Memory {
            server_working_set: 40_000 * 1024,
            server_private_usage: 0,
            host_without_sekka: 21_000 * 1024,
            host_with_sekka: 20_000 * 1024,
        };
        let line = memory_line(&m);
        assert!(line.contains(" tip_delta_kib=-1000 "), "{line}");
        assert!(line.contains(" sum_kib=39000 "), "{line}");
        assert!(line.contains(" server_private_usage_kib=0 "), "{line}");
    }

    #[test]
    fn e11_activate_line_in_milliseconds_with_three_decimals() {
        assert_eq!(
            activate_line(Duration::from_micros(123_456)),
            "[PERF] activate ms=123.456 limit_ms=200"
        );
        assert_eq!(
            activate_line(Duration::from_nanos(7_999)),
            "[PERF] activate ms=0.007 limit_ms=200"
        );
    }

    #[test]
    fn e11_latency_drops_only_the_first_three_and_keeps_the_slowest_of_the_rest() {
        // The first three hold the slowest values; they are dropped and the
        // maximum is that of the remaining twenty.
        let mut samples = vec![ms_of(900), ms_of(800), ms_of(700)];
        samples.extend((1..=20).map(ms_of));
        assert_eq!(
            latency_line(&samples).unwrap(),
            "[PERF] latency count=23 dropped=3 median_ms=10.500 max_ms=20.000 limit_ms=100"
        );
    }

    #[test]
    fn e11_latency_keeps_a_slow_sample_after_the_warm_up() {
        let mut samples = vec![ms_of(1); 3];
        samples.extend(vec![ms_of(5); 19]);
        samples.push(ms_of(250));
        let (median, max) = latency_stats(&samples).unwrap();
        assert_eq!(median, ms_of(5));
        assert_eq!(max, ms_of(250));
    }

    #[test]
    fn e11_latency_needs_exactly_twenty_three_samples() {
        assert!(latency_line(&vec![ms_of(1); 22]).is_err());
        assert!(latency_line(&vec![ms_of(1); 24]).is_err());
        assert!(latency_line(&[]).is_err());
        assert!(latency_line(&vec![ms_of(1); 23]).is_ok());
    }

    #[test]
    fn e11_fail_line() {
        assert_eq!(
            fail_line("the server did not answer"),
            "[PERF] fail the server did not answer"
        );
    }

    #[test]
    fn e11_server_ready_line_in_milliseconds_with_the_probe_count() {
        assert_eq!(
            server_ready_line(Duration::ZERO, 0),
            "[TSF-HOST] perf server-ready ms=0.000 probes=0"
        );
        assert_eq!(
            server_ready_line(Duration::from_micros(123_456), 3),
            "[TSF-HOST] perf server-ready ms=123.456 probes=3"
        );
    }

    #[test]
    fn e11_server_ready_line_is_not_a_perf_line() {
        let line = ServerReady::reached(Instant::now(), 1).line();
        assert!(
            line.starts_with("[TSF-HOST] perf server-ready ms="),
            "{line}"
        );
        assert!(line.ends_with(" probes=1"), "{line}");
        assert!(!line.starts_with("[PERF]"), "{line}");
    }

    #[test]
    fn e11_activate_clock_starts_only_after_the_server_is_ready() {
        // A server that took a long time to become ready: the wait is in the
        // ready line, never in the activation clock.
        let wait = Duration::from_secs(5);
        let launched = Instant::now()
            .checked_sub(wait)
            .expect("the clock is far enough from its origin");
        let ready = ServerReady::reached(launched, 4);
        assert!(ready.waited >= wait);
        let clock = ActivateClock::start(&ready);
        assert!(clock.started >= ready.at);
        assert!(clock.started > launched);
        assert!(clock.elapsed() < wait, "{:?}", clock.elapsed());
        assert!(clock.elapsed() < ready.waited);
    }

    #[test]
    fn e11_perf_keys_plain_letter_is_one_press_and_one_release() {
        assert_eq!(
            perf_key_sequence(0x4B, false, false),
            [(0x4B, false), (0x4B, true)]
        );
    }

    #[test]
    fn e11_perf_keys_shift_wraps_the_key() {
        assert_eq!(
            perf_key_sequence(0x4B, true, false),
            [(0xA0, false), (0x4B, false), (0x4B, true), (0xA0, true)]
        );
    }

    #[test]
    fn e11_perf_keys_ctrl_j_wraps_the_key() {
        assert_eq!(
            perf_key_sequence(0x4A, false, true),
            [(0xA2, false), (0x4A, false), (0x4A, true), (0xA2, true)]
        );
    }

    #[test]
    fn e11_perf_keys_modifiers_go_up_in_the_reverse_order() {
        assert_eq!(
            perf_key_sequence(0x4A, true, true),
            [
                (0xA0, false),
                (0xA2, false),
                (0x4A, false),
                (0x4A, true),
                (0xA2, true),
                (0xA0, true)
            ]
        );
    }

    #[test]
    fn arguments() {
        let parse = |a: &[&str]| parse_args(a.iter().map(|s| s.to_string()));
        assert_eq!(parse(&[]), Ok(Mode::Plain));
        let perf = Ok(Mode::Perf {
            master_dict: PathBuf::from("C:\\d\\master-dict.db"),
        });
        assert_eq!(
            parse(&["--perf", "--master-dict", "C:\\d\\master-dict.db"]),
            perf
        );
        assert_eq!(
            parse(&["--master-dict", "C:\\d\\master-dict.db", "--perf"]),
            perf
        );
        assert!(parse(&["--perf"]).is_err());
        assert!(parse(&["--perf", "--master-dict"]).is_err());
        assert!(parse(&["--master-dict", "x"]).is_err());
        assert!(parse(&["--other"]).is_err());
    }
}
