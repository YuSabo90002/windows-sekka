// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! A word registration without a candidate page: the prompt and the word in
//! the popup of the candidate window, and a TSF UI element
//! (`ITfToolTipUIElement`)
//!
//! While a word is being registered, the composition shows the registration
//! reading, and the popup shows libsekka's prompt on one row and the word
//! being assembled, with its cursor, on the next. When the innermost step has
//! a candidate page, the candidate window ([`super::candidate_ui`]) reports
//! it as an `ITfCandidateListUIElement` and draws the same two rows above the
//! candidates; this element is ended then, so only one element is open at a
//! time and both use the same popup in turn.
//!
//! The text service tells TSF about it as about the guide: `BeginUIElement`
//! when the registration appears without a page, `UpdateUIElement` when the
//! prompt, the word or its cursor change, `EndUIElement` when it goes (the
//! registration ends, a page takes its place, the focus moves, the
//! composition ends). An application that draws it itself answers `pbShow`
//! FALSE (or calls `Show(FALSE)`): then the popup is not drawn, and the
//! application reads the prompt followed by the word, as libsekka gives them,
//! through `ITfToolTipUIElement::GetString`. There is no timer: the
//! registration stays until libsekka ends it.

use crate::client::RegistrationView;
use crate::dll::guard;
use crate::placement::Rect;
use crate::tsf::popup::{self, Content};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::core::{implement, Interface, BOOL, BSTR, GUID};
use windows::Win32::Foundation::{E_FAIL, HWND};
use windows::Win32::UI::TextServices::{
    ITfThreadMgr, ITfToolTipUIElement, ITfToolTipUIElement_Impl, ITfUIElement, ITfUIElementMgr,
    ITfUIElement_Impl,
};

/// The GUID that identifies the registration among UI elements
const GUID_REGISTRATION: GUID = GUID::from_u128(0x2b8f4e61_9c3a_4d57_b0e2_6a1d93c5f8e4);

/// What the registration shows, shared by the element and the text service
#[derive(Default)]
struct State {
    /// The prompt and the word, `None` while nothing is shown
    lines: Option<RegistrationView>,
    /// Whether the popup may be drawn (`pbShow`, or the last `Show`)
    shown: bool,
    /// Where the popup goes and who owns it
    anchor: Option<(Rect, HWND)>,
}

type SharedState = Rc<RefCell<State>>;

/// The registration's UI element
#[implement(ITfToolTipUIElement, Agile = false)]
struct RegistrationTip {
    state: SharedState,
}

/// The registration of one text service: its UI element and its use of the
/// popup
pub(crate) struct RegistrationWindow {
    state: SharedState,
    element: ITfUIElement,
    /// The element's id while TSF knows it (between Begin and End)
    id: Cell<Option<u32>>,
}

impl RegistrationWindow {
    /// A registration that shows nothing yet
    pub(crate) fn new() -> windows::core::Result<RegistrationWindow> {
        let state = SharedState::default();
        let element: ITfToolTipUIElement = RegistrationTip {
            state: state.clone(),
        }
        .into();
        Ok(RegistrationWindow {
            state,
            element: element.cast()?,
            id: Cell::new(None),
        })
    }

    /// Whether the registration is shown (or handed to the application)
    pub(crate) fn is_open(&self) -> bool {
        self.state.borrow().lines.is_some()
    }

    /// Where the registration was placed last
    pub(crate) fn last_anchor(&self) -> Option<Rect> {
        self.state.borrow().anchor.map(|(anchor, _)| anchor)
    }

    /// Shows `lines` near `anchor`, owned by `owner`, in place of what it
    /// shows now
    ///
    /// The popup is drawn only when TSF lets the text service draw it.
    pub(crate) fn present(
        &self,
        thread_mgr: &ITfThreadMgr,
        lines: RegistrationView,
        anchor: Rect,
        owner: HWND,
    ) {
        let changed = {
            let mut state = self.state.borrow_mut();
            let changed = state.lines.as_ref() != Some(&lines);
            state.lines = Some(lines);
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

    /// Takes the registration away: hides the popup and ends the UI element;
    /// does nothing to the popup when nothing is shown
    pub(crate) fn close(&self, thread_mgr: &ITfThreadMgr) {
        if self.is_open() {
            popup::hide();
        }
        *self.state.borrow_mut() = State::default();
        if let Some(id) = self.id.take() {
            if let Ok(manager) = thread_mgr.cast::<ITfUIElementMgr>() {
                // SAFETY: `id` came from BeginUIElement and has not ended.
                let _ = unsafe { manager.EndUIElement(id) };
            }
        }
    }
}

/// Draws the registration when it may be drawn, hides the popup otherwise
/// (the application shows it)
fn redraw(state: &SharedState) {
    // The state is copied out so no borrow is held while Win32 runs.
    let (lines, anchor, shown) = {
        let state = state.borrow();
        (state.lines.clone(), state.anchor, state.shown)
    };
    match (lines, anchor) {
        (Some(lines), Some((anchor, owner))) if shown => {
            popup::show(&Content::Registration(lines, None), anchor, owner);
        }
        _ => popup::hide(),
    }
}

impl ITfUIElement_Impl for RegistrationTip_Impl {
    fn GetDescription(&self) -> windows::core::Result<BSTR> {
        guard(|| Ok(BSTR::from("Sekka word registration")))
    }

    fn GetGUID(&self) -> windows::core::Result<GUID> {
        guard(|| Ok(GUID_REGISTRATION))
    }

    fn Show(&self, bshow: BOOL) -> windows::core::Result<()> {
        guard(|| {
            self.state.borrow_mut().shown = bshow.as_bool();
            redraw(&self.state);
            Ok(())
        })
    }

    fn IsShown(&self) -> windows::core::Result<BOOL> {
        guard(|| {
            let state = self.state.borrow();
            Ok((state.shown && state.lines.is_some()).into())
        })
    }
}

impl ITfToolTipUIElement_Impl for RegistrationTip_Impl {
    fn GetString(&self) -> windows::core::Result<BSTR> {
        guard(|| {
            // libsekka's prompt ends with its own separator, so the word goes
            // right after it; nothing else is added.
            self.state
                .borrow()
                .lines
                .as_ref()
                .map(|lines| BSTR::from(format!("{}{}", lines.prompt, lines.word)))
                .ok_or_else(|| E_FAIL.into())
        })
    }
}
