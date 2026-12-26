// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! One connection's libsekka input context and how it answers requests
//!
//! Everything here runs on the owner thread. The only libsekka calls are the
//! C ABI (`sekka::capi::sekka_*`); the server makes no conversion decision of
//! its own.

use sekka::capi::{self, SekkaContextFfi, SekkaDictionaryFfi};
use sekka_config::{parse_key, Settings};
use sekka_protocol::{
    CandidateLayout, CandidatePage, Guide, GuideSettle, KeyInput, Output, PreeditState,
    Registration, Request, Response, Verdict, PROTOCOL_VERSION,
};
use std::ffi::{c_char, c_int, CStr, CString};

/// A libsekka input context, freed on drop
pub(crate) struct Session {
    ctx: *mut SekkaContextFfi,
    /// The settings' CandidateLayout, carried on every candidate page
    layout: CandidateLayout,
    /// The line this connection's next output carries once (after a reload
    /// found a problem the connection has not been told)
    notice: Option<String>,
}

impl Session {
    /// A new context on `dicts` (higher priority first; null entries are
    /// skipped by libsekka), with `settings` applied
    ///
    /// `None` when libsekka cannot create a context.
    pub(crate) fn new(dicts: &[*mut SekkaDictionaryFfi], settings: &Settings) -> Option<Session> {
        let ctx = capi::sekka_context_new();
        if ctx.is_null() {
            return None;
        }
        let mut session = Session {
            ctx,
            layout: CandidateLayout::default(),
            notice: None,
        };
        session.set_dictionaries(dicts);
        session.apply(settings);
        Some(session)
    }

    /// Hands the context `dicts` (higher priority first; null entries are
    /// skipped by libsekka) in place of the ones it had
    ///
    /// libsekka resets the context: its preedit is thrown away.
    pub(crate) fn set_dictionaries(&mut self, dicts: &[*mut SekkaDictionaryFfi]) {
        let mut dicts = dicts.to_vec();
        // SAFETY: `self.ctx` is a live context owned by this session; `dicts`
        // holds `len` entries, each null or a live dictionary handle owned by
        // the owner thread, which keeps it until no context uses it.
        unsafe {
            capi::sekka_context_set_dictionaries(self.ctx, dicts.as_mut_ptr(), dicts.len() as c_int)
        };
    }

    /// The connection's next output carries `notice` (replacing one it has
    /// not carried yet); `None` takes that one back
    pub(crate) fn tell(&mut self, notice: Option<String>) {
        self.notice = notice;
    }

    /// Hands `settings` to libsekka, as fcitx5-sekka's `applyKeyOptions` does
    ///
    /// Each value goes as it is; libsekka decides what it means (a key it does
    /// not take turns that feature off). A forward that a key release asks for
    /// (a SandS Space tapped alone) always becomes a commit of its character:
    /// a TSF text service cannot send a key press to the application after it
    /// has eaten the press.
    ///
    /// Applied again to a context in use (a reload), the preedit stays, and a
    /// Space held down and a pending sticky shift are dropped, as libsekka's
    /// setting functions document.
    pub(crate) fn apply(&mut self, settings: &Settings) {
        self.layout = match settings.candidate_layout {
            sekka_config::CandidateLayout::Vertical => CandidateLayout::Vertical,
            sekka_config::CandidateLayout::Horizontal => CandidateLayout::Horizontal,
        };
        let trigger_keys = settings
            .trigger_keys
            .iter()
            .filter_map(|key| parse_key(key))
            .flat_map(|(keysym, modifiers)| [keysym, modifiers])
            .collect::<Vec<u32>>();
        // SAFETY: `self.ctx` is a live context owned by this session;
        // `trigger_keys` holds `2 * (len / 2)` readable values.
        unsafe {
            capi::sekka_context_set_trigger_keys(
                self.ctx,
                trigger_keys.as_ptr(),
                trigger_keys.len() / 2,
            )
        };
        // SAFETY: as above.
        unsafe { capi::sekka_context_set_sands(self.ctx, c_int::from(settings.sands)) };
        let (keysym, modifiers) = parse_key(&settings.sticky_shift_key).unwrap_or((0, 0));
        // SAFETY: as above.
        unsafe { capi::sekka_context_set_sticky_key(self.ctx, keysym, modifiers) };
        let (keysym, modifiers) = parse_key(&settings.hint_key).unwrap_or((0, 0));
        // SAFETY: as above.
        unsafe { capi::sekka_context_set_hint_key_with_modifiers(self.ctx, keysym, modifiers) };
        // `load` already put an invalid value back to its default (and told it),
        // so libsekka takes these keys; symbols are allowed.
        if let Ok(keys) = CString::new(settings.selection_keys.as_str()) {
            // SAFETY: as above; `keys` is NUL-terminated and outlives the call.
            unsafe { capi::sekka_context_set_selection_keys_v2(self.ctx, keys.as_ptr()) };
        }
        // SAFETY: as above.
        unsafe { capi::sekka_context_set_release_forward_as_text(self.ctx, 1) };
    }

    /// The response to `request`
    ///
    /// `notice` is the line `Hello` carries when something is wrong with the
    /// dictionaries or the settings. A `Hello` tells it, so a notice the
    /// connection was to carry in its next output is dropped.
    ///
    /// [`Request::ReloadSettings`] and [`Request::Stop`] concern every
    /// connection, so the owner thread answers them; a session given one
    /// answers with an error.
    pub(crate) fn respond(&mut self, request: &Request, notice: Option<&str>) -> Response {
        match request {
            Request::Hello { version } if *version == PROTOCOL_VERSION => {
                self.notice = None;
                Response::Hello {
                    version: PROTOCOL_VERSION,
                    notice: notice.map(str::to_string),
                }
            }
            Request::Hello { version } => Response::Error(format!(
                "protocol version {version} is not supported (the server speaks {PROTOCOL_VERSION})"
            )),
            Request::TestKey(key) => Response::Verdict(self.test_key(key)),
            Request::ProcessKey(key) => {
                let output = self.process_key(key);
                Response::Output(self.with_notice(output))
            }
            Request::Reset => {
                let output = self.reset();
                Response::Output(self.with_notice(output))
            }
            Request::Click { index } => {
                let output = self.click(*index);
                Response::Output(self.with_notice(output))
            }
            Request::ReloadSettings => {
                Response::Error("ReloadSettings is answered by the server, not a session".into())
            }
            Request::Stop => {
                Response::Error("Stop is answered by the server, not a session".into())
            }
        }
    }

    /// `output` with the notice this connection is to carry once, taken out
    fn with_notice(&mut self, output: Output) -> Output {
        Output {
            notice: self.notice.take(),
            ..output
        }
    }

    /// Commits the candidate at absolute `index`, as fcitx5-sekka does for a
    /// click in its candidate window
    fn click(&mut self, index: u32) -> Output {
        if let Ok(index) = c_int::try_from(index) {
            // SAFETY: `self.ctx` is a live context owned by this session.
            unsafe { capi::sekka_context_select_candidate(self.ctx, index) };
            // SAFETY: as above.
            unsafe { capi::sekka_context_confirm_candidate(self.ctx) };
        }
        Output {
            eaten: false,
            forward: false,
            ..self.output()
        }
    }

    /// What `process_key` would do with `key`, changing nothing
    fn test_key(&self, key: &KeyInput) -> Verdict {
        let Some((keysym, modifiers)) = map_key(key) else {
            return Verdict::Pass;
        };
        // SAFETY: `self.ctx` is a live context owned by this session.
        let verdict = unsafe {
            capi::sekka_context_query_key(self.ctx, keysym, modifiers, c_int::from(key.is_release))
        };
        match verdict {
            capi::SEKKA_KEY_EAT => Verdict::Eat,
            capi::SEKKA_KEY_COMMIT_AND_FORWARD => Verdict::CommitThenForward,
            _ => Verdict::Pass,
        }
    }

    /// Handles `key` and reports what came of it
    fn process_key(&mut self, key: &KeyInput) -> Output {
        let Some((keysym, modifiers)) = map_key(key) else {
            return Output {
                eaten: false,
                ..self.output()
            };
        };
        // SAFETY: `self.ctx` is a live context owned by this session.
        let eaten = unsafe {
            capi::sekka_context_handle_key(self.ctx, keysym, modifiers, c_int::from(key.is_release))
        };
        let mut output = self.output();
        output.eaten = eaten == 1;
        output
    }

    /// Commits what is pending and empties the preedit, as fcitx5-sekka does
    /// when a composition ends
    fn reset(&mut self) -> Output {
        // SAFETY: `self.ctx` is a live context owned by this session.
        unsafe { capi::sekka_context_finalize_for_reset(self.ctx) };
        let commit = self.take_commit();
        // SAFETY: as above.
        unsafe { capi::sekka_context_reset(self.ctx) };
        Output {
            eaten: false,
            forward: false,
            commit,
            ..self.output()
        }
    }

    /// The committed text, the forward request and the preedit now, taking
    /// the committed text and the forward request out of the context
    fn output(&mut self) -> Output {
        let commit = self.take_commit();
        // SAFETY: `self.ctx` is a live context owned by this session.
        let forward = unsafe { capi::sekka_context_take_forward_key(self.ctx) } == 1;
        // SAFETY: as above; the returned string is freed by `take_string`.
        let preedit = take_string(unsafe { capi::sekka_context_get_preedit(self.ctx) });
        // SAFETY: as above.
        let cursor = unsafe { capi::sekka_context_get_preedit_cursor_pos(self.ctx) };
        let cursor = u32::try_from(cursor).unwrap_or(0);
        let registration = self.registration(&preedit, cursor);
        Output {
            eaten: false,
            forward,
            commit,
            preedit,
            cursor,
            state: self.preedit_state(),
            candidates: self.candidate_page(),
            guide: self.guide(),
            registration,
            notice: None,
            purge: self.purge(),
        }
    }

    /// The line about deleting a dictionary entry with Ctrl-X, `None` when
    /// there is none
    fn purge(&self) -> Option<String> {
        // SAFETY: `self.ctx` is a live context owned by this session; the
        // returned string is freed by `take_string`.
        let text = take_string(unsafe { capi::sekka_context_get_purge_prompt(self.ctx) });
        (!text.is_empty()).then_some(text)
    }

    /// Word registration as libsekka shows it, `None` when not registering
    ///
    /// `word` and `cursor` are `sekka_context_get_preedit` and
    /// `sekka_context_get_preedit_cursor_pos`, which give the word being
    /// assembled and the cursor in it while registering. An out-of-range
    /// segment start leaves nothing marked (the segment starts at the cursor).
    fn registration(&self, word: &str, cursor: u32) -> Option<Registration> {
        // SAFETY: `self.ctx` is a live context owned by this session.
        if unsafe { capi::sekka_context_is_registering(self.ctx) } != 1 {
            return None;
        }
        // SAFETY: as above; the returned string is freed by `take_string`.
        let reading =
            take_string(unsafe { capi::sekka_context_get_registration_reading(self.ctx) });
        // SAFETY: as above.
        let prompt = take_string(unsafe { capi::sekka_context_get_registration_prompt(self.ctx) });
        // SAFETY: as above.
        let segment = unsafe { capi::sekka_context_get_registration_segment_start(self.ctx) };
        let segment = u32::try_from(segment)
            .ok()
            .filter(|start| *start <= cursor)
            .unwrap_or(cursor);
        Some(Registration {
            reading,
            prompt,
            word: word.to_string(),
            cursor,
            segment,
        })
    }

    /// libsekka's preedit state
    fn preedit_state(&self) -> PreeditState {
        // SAFETY: `self.ctx` is a live context owned by this session.
        match unsafe { capi::sekka_context_get_preedit_state(self.ctx) } {
            capi::SEKKA_PREEDIT_INPUT => PreeditState::Input,
            capi::SEKKA_PREEDIT_CONVERTED => PreeditState::Converted,
            _ => PreeditState::Empty,
        }
    }

    /// The shown page of the candidate window as libsekka builds it, `None`
    /// when the window is closed
    fn candidate_page(&self) -> Option<CandidatePage> {
        // SAFETY: `self.ctx` is a live context owned by this session.
        let start = unsafe { capi::sekka_context_get_page_start(self.ctx) };
        let first_index = u32::try_from(start).ok()?;
        // SAFETY: as above.
        let count = unsafe { capi::sekka_context_get_page_candidate_count(self.ctx) };
        // SAFETY: as above.
        let page_count = unsafe { capi::sekka_context_get_page_count(self.ctx) };
        // SAFETY: as above.
        let page = unsafe { capi::sekka_context_get_current_page(self.ctx) };
        // SAFETY: as above.
        let index = unsafe { capi::sekka_context_get_candidate_index(self.ctx) };
        let count = usize::try_from(count).unwrap_or(0);
        let mut slots: Vec<*mut c_char> = vec![std::ptr::null_mut(); count];
        let written = if count == 0 {
            0
        } else {
            // SAFETY: `slots` has `count` writable entries, and `count` fits a
            // c_int because libsekka returned it as one.
            unsafe {
                capi::sekka_context_get_candidates(
                    self.ctx,
                    slots.as_mut_ptr(),
                    count as c_int,
                    start,
                )
            }
        };
        let written = usize::try_from(written).unwrap_or(0).min(count);
        let candidates = slots[..written]
            .iter()
            .map(|&slot| copy_string(slot))
            .collect::<Vec<_>>();
        // SAFETY: `slots` holds the `written` strings libsekka just wrote, freed
        // here once and not used again.
        unsafe { capi::sekka_free_candidate_list(slots.as_mut_ptr(), written as c_int) };
        let labels = (0..written)
            .map(|position| {
                // SAFETY: `self.ctx` is a live context owned by this session;
                // the label is freed by `take_string`.
                let label =
                    unsafe { capi::sekka_context_get_page_label(self.ctx, position as c_int) };
                take_string(label)
            })
            .collect();
        Some(CandidatePage {
            candidates,
            labels,
            selected: u32::try_from(index - start).unwrap_or(0),
            page: u32::try_from(page).unwrap_or(0),
            page_count: u32::try_from(page_count).unwrap_or(0),
            first_index,
            layout: self.layout,
        })
    }

    /// The real-time guide now and what it becomes once the typing stops,
    /// `None` when there is none either way
    fn guide(&self) -> Option<Guide> {
        // SAFETY: `self.ctx` is a live context owned by this session; the
        // returned string is freed by `take_string`.
        let text = take_string(unsafe { capi::sekka_context_get_live_guide_text(self.ctx) });
        // SAFETY: as above.
        let change = unsafe { capi::sekka_context_live_guide_change_ms(self.ctx) };
        let settle = (change > 0).then(|| GuideSettle {
            after_ms: u32::try_from(change).unwrap_or(0),
            // SAFETY: as above.
            text: take_string(unsafe { capi::sekka_context_get_settled_guide_text(self.ctx) }),
        });
        if text.is_empty() && !settle.as_ref().is_some_and(|s| !s.text.is_empty()) {
            return None;
        }
        Some(Guide { text, settle })
    }

    /// Every committed string in the output queue, joined in order
    fn take_commit(&mut self) -> String {
        let mut commit = String::new();
        loop {
            // SAFETY: `self.ctx` is a live context owned by this session.
            let next = unsafe { capi::sekka_context_poll_output(self.ctx) };
            if next.is_null() {
                return commit;
            }
            commit.push_str(&take_string(next));
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: `self.ctx` came from `sekka_context_new` and is freed only here.
        unsafe { capi::sekka_context_free(self.ctx) };
    }
}

/// The libsekka keysym and modifiers of a Windows key, `None` for a key that
/// has none
fn map_key(key: &KeyInput) -> Option<(u32, u32)> {
    let mut keysym = 0u32;
    let mut modifiers = 0u32;
    // SAFETY: both output pointers point to live locals.
    let mapped = unsafe {
        capi::sekka_keysym_from_windows_key(
            key.vk,
            key.scan_code,
            c_int::from(key.extended),
            key.ch,
            key.ch_plain,
            key.modifiers,
            &mut keysym,
            &mut modifiers,
        )
    };
    (mapped == 1).then_some((keysym, modifiers))
}

/// Copies a string libsekka returned and frees it; empty for NULL
fn take_string(ptr: *mut c_char) -> String {
    let text = copy_string(ptr);
    if !ptr.is_null() {
        // SAFETY: `ptr` came from libsekka and is freed exactly once.
        unsafe { capi::sekka_free_string(ptr) };
    }
    text
}

/// Copies a string libsekka returned without freeing it; empty for NULL
fn copy_string(ptr: *mut c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    // SAFETY: a non-null string from libsekka is NUL-terminated and stays
    // valid until the caller frees it, after this copy.
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}
