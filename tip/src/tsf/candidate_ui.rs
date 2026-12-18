// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The candidate window as a TSF UI element
//!
//! While the candidate window is open, the text service tells TSF about it
//! through `ITfUIElementMgr`: `BeginUIElement` when it opens,
//! `UpdateUIElement` when its page changes, `EndUIElement` when it closes. An
//! application that draws the candidates itself (a UI-less application, such
//! as a full-screen game) answers `BeginUIElement` with `pbShow` FALSE, or
//! calls `ITfUIElement::Show(FALSE)` later: then the popup is not drawn, and
//! the application reads the candidates through
//! `ITfCandidateListUIElement`.
//!
//! While a word is being registered and the innermost step has a candidate
//! page, this same element reports that page (libsekka's candidates as they
//! came), and the popup draws the registration's prompt and word above the
//! candidates; without a page the registration is reported by
//! [`super::registration_ui`] instead.
//!
//! The element answers with the server's page as it came: one page, the
//! candidates in libsekka's order, libsekka's selection. Its behaviour
//! methods make no decision of their own: `Finalize` commits the selected
//! candidate the way a click does, and the rest are not implemented.

use crate::client::RegistrationView;
use crate::dll::guard;
use crate::placement::Rect;
use crate::tsf::popup::{self, ClickHandler, Content};
use sekka_protocol::CandidatePage;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::core::{implement, Interface, BOOL, BSTR, GUID};
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, E_NOTIMPL, HWND};
use windows::Win32::UI::TextServices::{
    ITfCandidateListUIElementBehavior, ITfCandidateListUIElementBehavior_Impl,
    ITfCandidateListUIElement_Impl, ITfContext, ITfDocumentMgr, ITfThreadMgr, ITfUIElement,
    ITfUIElementMgr, ITfUIElement_Impl, TF_CLUIE_COUNT, TF_CLUIE_CURRENTPAGE, TF_CLUIE_DOCUMENTMGR,
    TF_CLUIE_PAGEINDEX, TF_CLUIE_SELECTION, TF_CLUIE_STRING,
};

/// The GUID that identifies the candidate window among UI elements
const GUID_CANDIDATE_WINDOW: GUID = GUID::from_u128(0xf6900e42_bad6_425b_8c67_2c96bc5f27a2);

/// What the popup draws above the candidate page
#[derive(Clone, Default)]
pub(crate) enum Above {
    /// Nothing
    #[default]
    Nothing,
    /// The registration's prompt and word, while a word is being registered
    Registration(RegistrationView),
    /// The line about deleting a dictionary entry with Ctrl-X
    Purge(String),
}

/// What the candidate window shows, shared by the element and the text
/// service
#[derive(Default)]
struct State {
    /// The shown page, `None` while the window is closed
    page: Option<CandidatePage>,
    /// What the popup draws above the page
    above: Above,
    /// Whether the popup may be drawn (`pbShow`, or the last `Show`)
    shown: bool,
    /// Where the popup goes and who owns it
    anchor: Option<(Rect, HWND)>,
    /// The context the window belongs to
    context: Option<ITfContext>,
    /// The document manager of that context
    document: Option<ITfDocumentMgr>,
    /// What changed with the last page (`TF_CLUIE_*`)
    flags: u32,
}

type SharedState = Rc<RefCell<State>>;

/// The candidate list UI element
#[implement(ITfCandidateListUIElementBehavior, Agile = false)]
struct CandidateList {
    state: SharedState,
    /// Commits the candidate at an absolute index
    on_click: ClickHandler,
}

/// The candidate window of one text service: its UI element and its popup
pub(crate) struct CandidateWindow {
    state: SharedState,
    element: ITfUIElement,
    /// The element's id while TSF knows it (between Begin and End)
    id: Cell<Option<u32>>,
}

impl CandidateWindow {
    /// A closed candidate window whose `Finalize` calls `on_click`
    pub(crate) fn new(on_click: ClickHandler) -> windows::core::Result<CandidateWindow> {
        let state = SharedState::default();
        let element: ITfCandidateListUIElementBehavior = CandidateList {
            state: state.clone(),
            on_click,
        }
        .into();
        Ok(CandidateWindow {
            state,
            element: element.cast()?,
            id: Cell::new(None),
        })
    }

    /// The context the open window belongs to
    pub(crate) fn context(&self) -> Option<ITfContext> {
        self.state.borrow().context.clone()
    }

    /// Where the open window was placed last
    pub(crate) fn last_anchor(&self) -> Option<Rect> {
        self.state.borrow().anchor.map(|(anchor, _)| anchor)
    }

    /// Opens the window on `page`, or shows `page` in the open window, near
    /// `anchor` and owned by `owner`; the popup draws `above` above the page
    /// (a registration's prompt and word, or the line about deleting an
    /// entry)
    ///
    /// The popup is drawn only when TSF lets the text service draw it.
    pub(crate) fn present(
        &self,
        thread_mgr: &ITfThreadMgr,
        context: &ITfContext,
        page: CandidatePage,
        above: Above,
        anchor: Rect,
        owner: HWND,
    ) {
        let opening = self.id.get().is_none();
        {
            let mut state = self.state.borrow_mut();
            state.flags = changes(state.page.as_ref(), &page, opening);
            state.page = Some(page);
            state.above = above;
            state.anchor = Some((anchor, owner));
            if opening || state.context.as_ref() != Some(context) {
                // SAFETY: a live context of this thread.
                state.document = unsafe { context.GetDocumentMgr() }.ok();
                state.context = Some(context.clone());
            }
        }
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
            (Some(id), Some(manager)) => {
                // SAFETY: `id` came from BeginUIElement and has not ended.
                let _ = unsafe { manager.UpdateUIElement(id) };
            }
            (_, None) => self.state.borrow_mut().shown = true,
        }
        if self.state.borrow().page.is_none() {
            // Closed from inside BeginUIElement (the application finalized it).
            self.close(thread_mgr);
            return;
        }
        redraw(&self.state);
    }

    /// Closes the window: hides the popup and ends the UI element
    pub(crate) fn close(&self, thread_mgr: &ITfThreadMgr) {
        popup::hide();
        *self.state.borrow_mut() = State::default();
        if let Some(id) = self.id.take() {
            if let Ok(manager) = thread_mgr.cast::<ITfUIElementMgr>() {
                // SAFETY: `id` came from BeginUIElement and has not ended.
                let _ = unsafe { manager.EndUIElement(id) };
            }
        }
    }
}

/// What changed from `old` to `new`, as `TF_CLUIE_*` flags
fn changes(old: Option<&CandidatePage>, new: &CandidatePage, opening: bool) -> u32 {
    let Some(old) = old.filter(|_| !opening) else {
        return TF_CLUIE_DOCUMENTMGR
            | TF_CLUIE_COUNT
            | TF_CLUIE_SELECTION
            | TF_CLUIE_STRING
            | TF_CLUIE_PAGEINDEX
            | TF_CLUIE_CURRENTPAGE;
    };
    let mut flags = 0;
    if old.candidates.len() != new.candidates.len() {
        flags |= TF_CLUIE_COUNT | TF_CLUIE_PAGEINDEX;
    }
    if old.candidates != new.candidates || old.labels != new.labels {
        flags |= TF_CLUIE_STRING;
    }
    if old.selected != new.selected || old.first_index != new.first_index {
        flags |= TF_CLUIE_SELECTION;
    }
    if old.page != new.page || old.page_count != new.page_count {
        flags |= TF_CLUIE_CURRENTPAGE;
    }
    flags
}

/// Draws the popup when it may be drawn and there is a page, hides it
/// otherwise
fn redraw(state: &SharedState) {
    // The state is copied out so no borrow is held while Win32 runs.
    let (page, above, anchor, shown) = {
        let state = state.borrow();
        (
            state.page.clone(),
            state.above.clone(),
            state.anchor,
            state.shown,
        )
    };
    match (page, anchor) {
        (Some(page), Some((anchor, owner))) if shown => {
            let content = match above {
                Above::Registration(lines) => Content::Registration(lines, Some(page)),
                Above::Purge(line) => Content::Prompted(line, page),
                Above::Nothing => Content::Candidates(page),
            };
            popup::show(&content, anchor, owner);
        }
        _ => popup::hide(),
    }
}

impl CandidateList {
    /// The shown page, or `E_FAIL` while the window is closed
    fn page(&self) -> windows::core::Result<CandidatePage> {
        self.state
            .borrow()
            .page
            .clone()
            .ok_or_else(|| E_FAIL.into())
    }
}

impl ITfUIElement_Impl for CandidateList_Impl {
    fn GetDescription(&self) -> windows::core::Result<BSTR> {
        guard(|| Ok(BSTR::from("Sekka candidate window")))
    }

    fn GetGUID(&self) -> windows::core::Result<GUID> {
        guard(|| Ok(GUID_CANDIDATE_WINDOW))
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
            Ok((state.shown && state.page.is_some()).into())
        })
    }
}

impl ITfCandidateListUIElement_Impl for CandidateList_Impl {
    fn GetUpdatedFlags(&self) -> windows::core::Result<u32> {
        guard(|| Ok(self.state.borrow().flags))
    }

    fn GetDocumentMgr(&self) -> windows::core::Result<ITfDocumentMgr> {
        guard(|| {
            self.state
                .borrow()
                .document
                .clone()
                .ok_or_else(|| E_FAIL.into())
        })
    }

    fn GetCount(&self) -> windows::core::Result<u32> {
        guard(|| Ok(u32::try_from(self.page()?.candidates.len()).unwrap_or(u32::MAX)))
    }

    fn GetSelection(&self) -> windows::core::Result<u32> {
        guard(|| Ok(self.page()?.selected))
    }

    fn GetString(&self, uindex: u32) -> windows::core::Result<BSTR> {
        guard(|| {
            let page = self.page()?;
            let candidate = usize::try_from(uindex)
                .ok()
                .and_then(|i| page.candidates.get(i))
                .ok_or(windows::core::Error::from(E_INVALIDARG))?;
            Ok(BSTR::from(candidate.as_str()))
        })
    }

    fn GetPageIndex(
        &self,
        pindex: *mut u32,
        usize: u32,
        pupagecnt: *mut u32,
    ) -> windows::core::Result<()> {
        guard(|| {
            self.page()?;
            if pupagecnt.is_null() {
                return Err(E_INVALIDARG.into());
            }
            // The page the server sent is the one page there is, starting at
            // the first candidate.
            // SAFETY: the caller passes a valid pointer for the page count.
            unsafe { pupagecnt.write(1) };
            if !pindex.is_null() && usize >= 1 {
                // SAFETY: the caller passes room for `usize` page starts.
                unsafe { pindex.write(0) };
            }
            Ok(())
        })
    }

    fn SetPageIndex(&self, _pindex: *const u32, _upagecnt: u32) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn GetCurrentPage(&self) -> windows::core::Result<u32> {
        guard(|| {
            self.page()?;
            Ok(0)
        })
    }
}

impl ITfCandidateListUIElementBehavior_Impl for CandidateList_Impl {
    fn SetSelection(&self, _nindex: u32) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn Finalize(&self) -> windows::core::Result<()> {
        guard(|| {
            let page = self.page()?;
            let index = page.first_index.saturating_add(page.selected);
            // The handler runs with no borrow of the state held.
            let on_click = self.on_click.clone();
            on_click(index);
            Ok(())
        })
    }

    fn Abort(&self) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }
}
