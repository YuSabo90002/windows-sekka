// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The real-time guide: one line in the popup of the candidate window, and a
//! TSF UI element (`ITfToolTipUIElement`)
//!
//! libsekka never shows the guide and the candidate window at once, so both
//! use the same popup in turn. The guide is the server's text as it came.
//! While a consonant waits for its vowel the server also says what the guide
//! becomes once the typing stops, and when: the popup's own timer fires then
//! ([`popup::hide_after`]), and the guide shows that text, or goes and the
//! element ends when it is empty. Nothing is written into any document for
//! that, so the timer cannot touch the text of whatever has the focus by then.
//!
//! As for the candidate window, the text service tells TSF about the guide:
//! `BeginUIElement` when it appears, `UpdateUIElement` when its text changes,
//! `EndUIElement` when it goes (the typing stopped on letters Ctrl-J would
//! leave as they are, the next answer has none, the candidate window takes its
//! place, the focus moves, the composition ends).
//! An application that draws it itself answers `pbShow` FALSE (or calls
//! `Show(FALSE)`): then the popup is not drawn, and the application reads the
//! text through `ITfToolTipUIElement::GetString`.

use crate::dll::guard;
use crate::placement::Rect;
use crate::tsf::popup::{self, Content};
use sekka_protocol::GuideSettle;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::{implement, Interface, BOOL, BSTR, GUID};
use windows::Win32::Foundation::{E_FAIL, HWND};
use windows::Win32::UI::TextServices::{
    ITfThreadMgr, ITfToolTipUIElement, ITfToolTipUIElement_Impl, ITfUIElement, ITfUIElementMgr,
    ITfUIElement_Impl,
};

/// The GUID that identifies the guide among UI elements
const GUID_GUIDE: GUID = GUID::from_u128(0x7d3c51a8_64e2_4f0b_a91d_3e8b25c4f6d7);

/// What the guide shows, shared by the element and the text service
#[derive(Default)]
struct State {
    /// The guide's text, `None` while there is no guide
    text: Option<String>,
    /// Whether the popup may be drawn (`pbShow`, or the last `Show`)
    shown: bool,
    /// Where the popup goes and who owns it
    anchor: Option<(Rect, HWND)>,
    /// What the guide becomes once the typing stops, and when; `None` when
    /// it stays as it is
    settle: Option<(Instant, String)>,
}

type SharedState = Rc<RefCell<State>>;

/// The guide's UI element
#[implement(ITfToolTipUIElement, Agile = false)]
struct ToolTip {
    state: SharedState,
}

/// The guide of one text service: its UI element and its use of the popup
pub(crate) struct GuideWindow {
    state: SharedState,
    element: ITfUIElement,
    /// The element's id while TSF knows it (between Begin and End)
    id: Cell<Option<u32>>,
}

impl GuideWindow {
    /// A guide that shows nothing yet
    pub(crate) fn new() -> windows::core::Result<GuideWindow> {
        let state = SharedState::default();
        let element: ITfToolTipUIElement = ToolTip {
            state: state.clone(),
        }
        .into();
        Ok(GuideWindow {
            state,
            element: element.cast()?,
            id: Cell::new(None),
        })
    }

    /// Whether a guide is shown (or handed to the application)
    pub(crate) fn is_open(&self) -> bool {
        self.state.borrow().text.is_some()
    }

    /// Whether a change of the guide is still to come (the typing has not
    /// stopped yet)
    pub(crate) fn is_waiting(&self) -> bool {
        self.state.borrow().settle.is_some()
    }

    /// Where the guide was placed last
    pub(crate) fn last_anchor(&self) -> Option<Rect> {
        self.state.borrow().anchor.map(|(anchor, _)| anchor)
    }

    /// Shows `text` near `anchor`, owned by `owner`, in place of the guide
    /// shown now (nothing when `text` is empty), and after `settle.after_ms`
    /// shows `settle.text` instead
    ///
    /// The popup is drawn only when TSF lets the text service draw it; the
    /// timer runs either way.
    pub(crate) fn present(
        &self,
        thread_mgr: &ITfThreadMgr,
        text: String,
        settle: Option<GuideSettle>,
        anchor: Rect,
        owner: HWND,
    ) {
        if text.is_empty() {
            self.close(thread_mgr);
        } else {
            self.show(thread_mgr, text, anchor, owner);
        }
        match settle {
            Some(settle) => {
                {
                    let mut state = self.state.borrow_mut();
                    state.anchor = Some((anchor, owner));
                    state.settle = Some((
                        Instant::now() + Duration::from_millis(settle.after_ms.into()),
                        settle.text,
                    ));
                }
                popup::hide_after(settle.after_ms, owner);
            }
            None => {
                self.state.borrow_mut().settle = None;
                popup::stop_timer();
            }
        }
    }

    /// Shows `text` near `anchor`, owned by `owner`, in place of the guide
    /// shown now, beginning or updating the UI element
    fn show(&self, thread_mgr: &ITfThreadMgr, text: String, anchor: Rect, owner: HWND) {
        let changed = {
            let mut state = self.state.borrow_mut();
            let changed = state.text.as_deref() != Some(text.as_str());
            state.text = Some(text);
            state.anchor = Some((anchor, owner));
            changed
        };
        let manager = thread_mgr.cast::<ITfUIElementMgr>().ok();
        match (self.id.get(), manager) {
            (None, Some(manager)) => {
                let mut show = BOOL::from(true);
                let mut id = 0;
                // SAFETY: the element is a live COM object of this thread; both
                // out pointers are valid. No borrow is held: TSF and the
                // application may call the element from inside.
                let begun = unsafe { manager.BeginUIElement(&self.element, &mut show, &mut id) };
                match begun {
                    Ok(()) => {
                        self.id.set(Some(id));
                        self.state.borrow_mut().shown = show.as_bool();
                    }
                    // TSF does not track it: the popup is the only way to see it.
                    Err(_) => self.state.borrow_mut().shown = true,
                }
            }
            (Some(id), Some(manager)) if changed => {
                // SAFETY: `id` came from BeginUIElement and has not ended.
                let _ = unsafe { manager.UpdateUIElement(id) };
            }
            (Some(_), Some(_)) => {}
            (_, None) => self.state.borrow_mut().shown = true,
        }
        if !self.is_open() {
            // Closed from inside BeginUIElement.
            self.close(thread_mgr);
            return;
        }
        redraw(&self.state);
    }

    /// Takes the guide away: hides the popup (stopping its timer) and ends
    /// the UI element; with no guide shown, only stops a change still to come
    pub(crate) fn close(&self, thread_mgr: &ITfThreadMgr) {
        let (open, waiting) = {
            let state = self.state.borrow();
            (state.text.is_some(), state.settle.is_some())
        };
        if open {
            popup::hide();
        } else if waiting {
            popup::stop_timer();
        }
        *self.state.borrow_mut() = State::default();
        self.end(thread_mgr);
    }

    /// The popup's timer fired (and hid the popup): the typing has stopped,
    /// so the guide shows what the server said it becomes, or goes and its UI
    /// element ends when that is empty
    pub(crate) fn expired(&self, thread_mgr: &ITfThreadMgr) {
        let (settle, anchor) = {
            let mut state = self.state.borrow_mut();
            (state.settle.take(), state.anchor)
        };
        match (settle, anchor) {
            (Some((_, text)), Some((anchor, owner))) if !text.is_empty() => {
                self.show(thread_mgr, text, anchor, owner);
            }
            _ => {
                *self.state.borrow_mut() = State::default();
                self.end(thread_mgr);
            }
        }
    }

    /// Ends the UI element, if TSF knows it
    fn end(&self, thread_mgr: &ITfThreadMgr) {
        if let Some(id) = self.id.take() {
            if let Ok(manager) = thread_mgr.cast::<ITfUIElementMgr>() {
                // SAFETY: `id` came from BeginUIElement and has not ended.
                let _ = unsafe { manager.EndUIElement(id) };
            }
        }
    }
}

/// Draws the guide when it may be drawn; otherwise draws nothing (the
/// application shows it)
fn redraw(state: &SharedState) {
    // The state is copied out so no borrow is held while Win32 runs.
    let (text, anchor, shown) = {
        let state = state.borrow();
        (state.text.clone(), state.anchor, state.shown)
    };
    if let (Some(text), Some((anchor, owner)), true) = (text, anchor, shown) {
        popup::show(&Content::Text(text), anchor, owner);
    }
}

impl ITfUIElement_Impl for ToolTip_Impl {
    fn GetDescription(&self) -> windows::core::Result<BSTR> {
        guard(|| Ok(BSTR::from("Sekka guide")))
    }

    fn GetGUID(&self) -> windows::core::Result<GUID> {
        guard(|| Ok(GUID_GUIDE))
    }

    fn Show(&self, bshow: BOOL) -> windows::core::Result<()> {
        guard(|| {
            let (text, anchor, until) = {
                let mut state = self.state.borrow_mut();
                state.shown = bshow.as_bool();
                (
                    state.text.clone(),
                    state.anchor,
                    state.settle.as_ref().map(|(until, _)| *until),
                )
            };
            let (Some(text), Some((anchor, owner))) = (text, anchor) else {
                return Ok(());
            };
            if bshow.as_bool() {
                popup::show(&Content::Text(text), anchor, owner);
            } else {
                // The application draws it now. Hiding stops the timer, so it
                // is set again for the time left: the guide still changes then.
                popup::hide();
                if let Some(until) = until {
                    let left = until.saturating_duration_since(Instant::now());
                    popup::hide_after(u32::try_from(left.as_millis()).unwrap_or(u32::MAX), owner);
                }
            }
            Ok(())
        })
    }

    fn IsShown(&self) -> windows::core::Result<BOOL> {
        guard(|| {
            let state = self.state.borrow();
            Ok((state.shown && state.text.is_some()).into())
        })
    }
}

impl ITfToolTipUIElement_Impl for ToolTip_Impl {
    fn GetString(&self) -> windows::core::Result<BSTR> {
        guard(|| {
            self.state
                .borrow()
                .text
                .as_deref()
                .map(BSTR::from)
                .ok_or_else(|| E_FAIL.into())
        })
    }
}
