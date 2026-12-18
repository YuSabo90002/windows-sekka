// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The TSF text service: receives TSF's callbacks and maps the client's
//! decisions onto TSF
//!
//! The state lives in `RefCell`s. No borrow is held across a call into TSF
//! or Win32, because TSF, the application or a window procedure may call back
//! into the service from inside it (a synchronous edit session, a terminated
//! composition, `BeginUIElement`, a click on the candidate window, the
//! guide's timer).
//!
//! Besides the document, the service shows what the server's answer carries:
//! the candidate window or the real-time guide, never both, in the same
//! popup. While a word is being registered, the composition holds the
//! registration reading and the popup holds the prompt, the word and (when
//! there is one) the innermost step's candidate page; the guide is not shown
//! then. The service is also the provider of the preedit's display
//! attributes.
//!
//! When the focus moves away while a word is being registered, the service
//! takes the reading out of the composition it ends, and the server ends the
//! registration with nothing registered or committed. A composition the
//! application ends itself keeps its text, as always.
//!
//! In a context of the IMM32 compatibility layer (CUAS, see
//! [`crate::transitory`]), a key-down the server commits and then forwards is
//! eaten in the real stage after its commit is written, and the original key
//! is given back to the focus window of this thread through the message-only
//! window of [`replay_window`], so it arrives behind the commit's result
//! messages; its key-up follows it the same way. When there is no focus
//! window of this thread, or the commit cannot be written, the key takes the
//! usual way. Every other context answers as before.

mod candidate_ui;
mod display_attr;
mod edit;
mod guide_ui;
mod keys;
mod notice;
mod popup;
mod registration_ui;
pub(crate) mod replay_window;

use crate::client::{Client, ClientConfig, Edit, RegistrationView, View};
use crate::dll::{guard, InUse};
use crate::launch::{this_process_may_start_server, PipeConnector};
use crate::placement::Rect;
use crate::transitory::{self, CompartmentValue};
use candidate_ui::{Above, CandidateWindow};
use display_attr::Atoms;
use edit::{AnchorSlot, CompositionSlot, EditSession, Op};
use guide_ui::GuideWindow;
use popup::{ClickHandler, ExpireHandler};
use registration_ui::RegistrationWindow;
use sekka_protocol::{CandidatePage, Guide};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::core::{implement, IUnknown, IUnknownImpl, Interface, Ref, BOOL, GUID};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Variant::{VariantClear, VT_EMPTY, VT_I4};
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::TextServices::{
    ITfCompartmentMgr, ITfComposition, ITfCompositionSink, ITfCompositionSink_Impl, ITfContext,
    ITfDisplayAttributeProvider, ITfDocumentMgr, ITfEditSession, ITfKeyEventSink,
    ITfKeyEventSink_Impl, ITfKeystrokeMgr, ITfSource, ITfTextInputProcessorEx,
    ITfTextInputProcessorEx_Impl, ITfTextInputProcessor_Impl, ITfThreadFocusSink,
    ITfThreadFocusSink_Impl, ITfThreadMgr, ITfThreadMgrEventSink, ITfThreadMgrEventSink_Impl,
    TF_CONTEXT_EDIT_CONTEXT_FLAGS, TF_ES_ASYNCDONTCARE, TF_ES_READ, TF_ES_READWRITE, TF_ES_SYNC,
    TF_SS_TRANSITORY,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

// The pure decision tests the same bit TSF defines.
const _: () = assert!(transitory::TF_SS_TRANSITORY == TF_SS_TRANSITORY);

/// How long the line about deleting the staged candidate (Ctrl-X) may stay in
/// the guide's popup: `USER_TIMER_MAXIMUM`, so in practice until the next
/// answer from the server replaces or removes it.
const PURGE_LINE_MS: u32 = 0x7FFF_FFFF;

/// What the service holds while it is active on a thread
struct Active {
    thread_mgr: ITfThreadMgr,
    client_id: u32,
    /// Sink cookies on the thread manager's ITfSource
    cookies: Vec<u32>,
    key_sink: bool,
}

/// The Sekka text service, one per thread that activates it
#[implement(
    ITfTextInputProcessorEx,
    ITfThreadMgrEventSink,
    ITfThreadFocusSink,
    ITfKeyEventSink,
    ITfCompositionSink,
    ITfDisplayAttributeProvider,
    Agile = false
)]
pub(crate) struct TextService {
    _in_use: InUse,
    active: RefCell<Option<Active>>,
    client: RefCell<Option<Client<PipeConnector>>>,
    composition: CompositionSlot,
    /// The candidate window, while the service is active
    candidates: RefCell<Option<Rc<CandidateWindow>>>,
    /// The real-time guide, while the service is active
    guide: RefCell<Option<Rc<GuideWindow>>>,
    /// The word registration without a candidate page, while the service is
    /// active
    registration: RefCell<Option<Rc<RegistrationWindow>>>,
    /// The atoms of the display attributes, while the service is active
    atoms: Cell<Option<Atoms>>,
}

impl TextService {
    pub(crate) fn new() -> TextService {
        TextService {
            _in_use: InUse::new(),
            active: RefCell::new(None),
            client: RefCell::new(None),
            composition: Rc::new(RefCell::new(None)),
            candidates: RefCell::new(None),
            guide: RefCell::new(None),
            registration: RefCell::new(None),
            atoms: Cell::new(None),
        }
    }
}

impl TextService_Impl {
    /// Runs `f` on the client, if the service is active; the borrow ends
    /// before this returns
    fn with_client<T>(&self, f: impl FnOnce(&mut Client<PipeConnector>) -> T) -> Option<T> {
        self.client.borrow_mut().as_mut().map(f)
    }

    fn client_id(&self) -> Option<u32> {
        self.active.borrow().as_ref().map(|a| a.client_id)
    }

    fn thread_mgr(&self) -> Option<ITfThreadMgr> {
        self.active.borrow().as_ref().map(|a| a.thread_mgr.clone())
    }

    /// The candidate window; the borrow ends before this returns
    fn candidate_window(&self) -> Option<Rc<CandidateWindow>> {
        self.candidates.borrow().clone()
    }

    /// The guide; the borrow ends before this returns
    fn guide_window(&self) -> Option<Rc<GuideWindow>> {
        self.guide.borrow().clone()
    }

    /// The registration window; the borrow ends before this returns
    fn registration_window(&self) -> Option<Rc<RegistrationWindow>> {
        self.registration.borrow().clone()
    }

    /// Runs an edit session on `context` with `flags`; with `anchor`, the
    /// session also measures the composition afterwards
    fn edit(
        &self,
        context: &ITfContext,
        op: Op,
        flags: TF_CONTEXT_EDIT_CONTEXT_FLAGS,
        anchor: Option<AnchorSlot>,
    ) -> windows::core::Result<()> {
        let Some(client_id) = self.client_id() else {
            return Ok(());
        };
        let session: ITfEditSession = EditSession {
            context: context.clone(),
            composition: self.composition.clone(),
            sink: self.to_interface::<ITfCompositionSink>(),
            op,
            anchor,
            atoms: self.atoms.get(),
        }
        .into();
        // SAFETY: `context` is a live context of this thread, the session a
        // live COM object; TSF calls it before returning (synchronous) or
        // later on this thread.
        let result = unsafe { context.RequestEditSession(client_id, &session, flags) }?;
        result.ok()
    }

    /// Writes `edit` into `context` synchronously; with `locate`, returns
    /// where the composition is on the screen afterwards
    fn write(
        &self,
        context: Option<&ITfContext>,
        edit: Edit,
        locate: bool,
    ) -> windows::core::Result<Option<Rect>> {
        let Some(context) = context else {
            return Ok(None);
        };
        let anchor = locate.then(AnchorSlot::default);
        self.edit(
            context,
            Op::Write(edit),
            TF_ES_SYNC | TF_ES_READWRITE,
            anchor.clone(),
        )?;
        Ok(anchor.and_then(|a| a.get()))
    }

    /// Where the composition in `context` is on the screen, read in a
    /// synchronous session; `None` when the document cannot tell
    fn locate(&self, context: &ITfContext) -> Option<Rect> {
        let anchor = AnchorSlot::default();
        self.edit(
            context,
            Op::Locate,
            TF_ES_SYNC | TF_ES_READ,
            Some(anchor.clone()),
        )
        .ok()?;
        anchor.get()
    }

    /// The context of the composition this service owns, if any
    fn composition_context(&self) -> Option<ITfContext> {
        let composition = self.composition.borrow().clone()?;
        // SAFETY: a live composition owned by this service.
        unsafe { composition.GetRange() }
            .and_then(|r| unsafe { r.GetContext() })
            .ok()
    }

    /// Ends the composition and makes the server forget the preedit
    ///
    /// The composition's text stays where it is, except while a word is
    /// being registered: then the text is the registration reading, which is
    /// taken out before the composition ends (written as an empty preedit),
    /// and the server ends the registration with nothing registered; what it
    /// commits is thrown away by [`Client::reset`].
    fn finish_composition(&self) {
        self.close_views();
        let registering = self.with_client(|c| c.is_registering()).unwrap_or(false);
        if let Some(context) = self.composition_context() {
            let op = if registering {
                Op::Write(Edit::default())
            } else {
                Op::End
            };
            let _ = self.edit(&context, op, TF_ES_ASYNCDONTCARE | TF_ES_READWRITE, None);
        }
        self.with_client(Client::reset);
    }

    /// Shows `view`: a word registration (with the innermost step's
    /// candidate page, if any), else the candidate window, else the guide,
    /// else nothing
    ///
    /// libsekka never sends the candidates and the guide both; should both
    /// come, the candidate window wins and the guide is not shown. While
    /// registering, the guide is not shown either, as in fcitx5-sekka.
    /// `measured` is the composition's rectangle from the session that just
    /// wrote (`Some(None)` when that session could not measure it); `None`
    /// measures it now.
    fn present(&self, context: Option<&ITfContext>, view: View, measured: Option<Option<Rect>>) {
        match view {
            View {
                registration: Some(lines),
                candidates,
                ..
            } => {
                self.close_guide();
                self.present_registration(context, lines, candidates, measured);
            }
            View {
                candidates: Some(page),
                purge,
                ..
            } => {
                self.close_guide();
                self.close_registration();
                let above = purge.map_or(Above::Nothing, Above::Purge);
                self.present_candidates(context, page, above, measured);
            }
            View {
                purge: Some(text), ..
            } => {
                // The line about deleting the staged candidate (Ctrl-X) goes
                // in the guide's one-line popup, which has no guide then. It
                // stays until the next answer takes it away.
                if self
                    .candidate_window()
                    .is_some_and(|w| w.context().is_some())
                {
                    self.close_candidates();
                }
                self.close_registration();
                let guide = Guide {
                    text,
                    remaining_ms: PURGE_LINE_MS,
                };
                self.present_guide(context, guide, measured);
            }
            View {
                guide: Some(guide), ..
            } => {
                // Close only an open window: closing hides the popup the
                // guide is about to use.
                if self
                    .candidate_window()
                    .is_some_and(|w| w.context().is_some())
                {
                    self.close_candidates();
                }
                self.close_registration();
                self.present_guide(context, guide, measured);
            }
            View { .. } => self.close_views(),
        }
    }

    /// Shows a word registration: with a candidate page, in the candidate
    /// window (its UI element reports the page, the popup draws the prompt
    /// and the word above it); without one, in the registration window
    fn present_registration(
        &self,
        context: Option<&ITfContext>,
        lines: RegistrationView,
        candidates: Option<CandidatePage>,
        measured: Option<Option<Rect>>,
    ) {
        match candidates {
            Some(page) => {
                self.close_registration();
                self.present_candidates(context, page, Above::Registration(lines), measured);
            }
            None => {
                // Close only an open window: closing hides the popup the
                // registration is about to use.
                if self
                    .candidate_window()
                    .is_some_and(|w| w.context().is_some())
                {
                    self.close_candidates();
                }
                self.present_registration_lines(context, lines, measured);
            }
        }
    }

    /// Opens or updates the registration window on `lines`, near the
    /// composition, else where it was last, else near the caret, the owner
    /// window or the mouse
    fn present_registration_lines(
        &self,
        context: Option<&ITfContext>,
        lines: RegistrationView,
        measured: Option<Option<Rect>>,
    ) {
        let (Some(window), Some(thread_mgr)) = (self.registration_window(), self.thread_mgr())
        else {
            return;
        };
        let context = context.cloned().or_else(|| self.composition_context());
        let owner = match &context {
            Some(context) => candidate_owner(context),
            None => owner_window(None).unwrap_or_default(),
        };
        let anchor = measured
            .unwrap_or_else(|| context.as_ref().and_then(|c| self.locate(c)))
            .or_else(|| window.last_anchor())
            .unwrap_or_else(|| notice::fallback_anchor((!owner.is_invalid()).then_some(owner)));
        window.present(&thread_mgr, lines, anchor, owner);
    }

    /// Takes the registration window away and ends its UI element, when it
    /// is open; writes nothing
    fn close_registration(&self) {
        if let (Some(window), Some(thread_mgr)) = (self.registration_window(), self.thread_mgr()) {
            if window.is_open() {
                window.close(&thread_mgr);
            }
        }
    }

    /// Opens or updates the candidate window on `page`
    ///
    /// When the document cannot tell where the composition is, the window
    /// keeps its last place, or goes near the caret, the owner window or the
    /// mouse.
    fn present_candidates(
        &self,
        context: Option<&ITfContext>,
        page: CandidatePage,
        above: Above,
        measured: Option<Option<Rect>>,
    ) {
        let (Some(window), Some(thread_mgr)) = (self.candidate_window(), self.thread_mgr()) else {
            return;
        };
        let Some(context) = context.cloned().or_else(|| window.context()) else {
            return;
        };
        let owner = candidate_owner(&context);
        let anchor = measured
            .unwrap_or_else(|| self.locate(&context))
            .or_else(|| window.last_anchor())
            .unwrap_or_else(|| notice::fallback_anchor((!owner.is_invalid()).then_some(owner)));
        window.present(&thread_mgr, &context, page, above, anchor, owner);
    }

    /// Shows the server's guide as it came, until its remaining time is up
    ///
    /// It goes near the composition, else where the guide was last, else
    /// near the caret, the owner window or the mouse.
    fn present_guide(
        &self,
        context: Option<&ITfContext>,
        guide: Guide,
        measured: Option<Option<Rect>>,
    ) {
        let (Some(window), Some(thread_mgr)) = (self.guide_window(), self.thread_mgr()) else {
            return;
        };
        let context = context.cloned().or_else(|| self.composition_context());
        let owner = match &context {
            Some(context) => candidate_owner(context),
            None => owner_window(None).unwrap_or_default(),
        };
        let anchor = measured
            .unwrap_or_else(|| context.as_ref().and_then(|c| self.locate(c)))
            .or_else(|| window.last_anchor())
            .unwrap_or_else(|| notice::fallback_anchor((!owner.is_invalid()).then_some(owner)));
        window.present(&thread_mgr, guide.text, guide.remaining_ms, anchor, owner);
    }

    /// Takes the guide away and ends its UI element; writes nothing
    fn close_guide(&self) {
        if let (Some(window), Some(thread_mgr)) = (self.guide_window(), self.thread_mgr()) {
            if window.is_open() {
                window.close(&thread_mgr);
            }
        }
    }

    /// Closes the candidate window, the guide and the registration window;
    /// writes nothing
    fn close_views(&self) {
        self.close_guide();
        self.close_registration();
        self.close_candidates();
    }

    /// The guide's time is up and the popup has hidden it: its UI element
    /// ends. Nothing is written into any document.
    fn guide_expired(&self) {
        if let (Some(window), Some(thread_mgr)) = (self.guide_window(), self.thread_mgr()) {
            window.expired(&thread_mgr);
        }
    }

    /// Closes the candidate window and ends its UI element; writes nothing
    fn close_candidates(&self) {
        if let (Some(window), Some(thread_mgr)) = (self.candidate_window(), self.thread_mgr()) {
            window.close(&thread_mgr);
        }
    }

    /// A click on the candidate at absolute `index` (or the application's
    /// `Finalize`): the server commits it, and the commit is written in an
    /// asynchronous session, as it comes outside a key
    fn click(&self, index: u32) -> windows::core::Result<()> {
        let action = self.with_client(|c| c.click(index)).unwrap_or_default();
        let context = self
            .composition_context()
            .or_else(|| self.candidate_window().and_then(|w| w.context()));
        if let (Some(edit), Some(context)) = (action.edit, context.as_ref()) {
            self.edit(
                context,
                Op::Write(edit),
                TF_ES_ASYNCDONTCARE | TF_ES_READWRITE,
                None,
            )?;
        }
        self.present(context.as_ref(), action.view, None);
        self.show_notice(context.as_ref());
        Ok(())
    }

    /// Shows the client's pending notice, near `context`'s window
    fn show_notice(&self, context: Option<&ITfContext>) {
        let Some(Some(text)) = self.with_client(Client::take_notice) else {
            return;
        };
        notice::show(&text, owner_window(context));
    }

    /// The test stage of a key
    ///
    /// The notice is shown here too: a key the test stage passes never
    /// reaches the real stage, and with no preedit an unreachable server
    /// makes the test stage pass every key, so the user would not be told
    /// until the server is back.
    fn test_key(
        &self,
        context: Option<&ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
        is_release: bool,
    ) -> BOOL {
        let key = keys::collect(wparam, lparam, is_release);
        let eat = self.with_client(|c| c.test_key(key)).unwrap_or(false);
        self.show_notice(context);
        eat.into()
    }

    /// The real stage of a key
    fn process_key(
        &self,
        context: Option<&ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
        is_release: bool,
    ) -> windows::core::Result<BOOL> {
        let key = keys::collect(wparam, lparam, is_release);
        // Read before the client is borrowed: the reads call into TSF and
        // Win32. A key can be given back only in a CUAS context, to a focus
        // window of this thread.
        let target = context
            .filter(|c| is_cuas_context(c))
            .and_then(|_| replay_window::focus_target());
        let action = self
            .with_client(|c| c.process_key_in(key, target.is_some()))
            .unwrap_or_default();
        let mut measured = None;
        if let Some(edit) = action.edit {
            // A failed write must not eat the key silently: the result goes
            // back as the error of the callback, and the key is not given
            // back ahead of a commit that was not written.
            let locate = action.view.candidates.is_some()
                || action.view.guide.is_some()
                || action.view.registration.is_some();
            match self.write(context, edit, locate) {
                Ok(written) => measured = Some(written),
                Err(error) => {
                    // Nothing is posted, so the client must not wait for
                    // the key, nor take its key-up to give back.
                    if let Some(returned) = action.returned {
                        self.with_client(|c| c.withdraw(returned));
                    }
                    return Err(error);
                }
            }
        }
        self.present(context, action.view, measured);
        if let (Some(target), Some(returned)) = (target, action.returned) {
            replay_window::give_back(target, returned);
        }
        self.show_notice(context);
        Ok(action.eaten.into())
    }

    /// Releases every sink, the client and the popup
    fn shut_down(&self) {
        self.finish_composition();
        *self.composition.borrow_mut() = None;
        let active = self.active.borrow_mut().take();
        if let Some(active) = active {
            if active.key_sink {
                if let Ok(keystrokes) = active.thread_mgr.cast::<ITfKeystrokeMgr>() {
                    // SAFETY: unadvises the sink this service advised.
                    let _ = unsafe { keystrokes.UnadviseKeyEventSink(active.client_id) };
                }
            }
            if let Ok(source) = active.thread_mgr.cast::<ITfSource>() {
                for cookie in active.cookies {
                    // SAFETY: each cookie came from AdviseSink on this source.
                    let _ = unsafe { source.UnadviseSink(cookie) };
                }
            }
        }
        // Keys still on their way back go to the application now.
        replay_window::close();
        *self.client.borrow_mut() = None;
        *self.candidates.borrow_mut() = None;
        *self.guide.borrow_mut() = None;
        *self.registration.borrow_mut() = None;
        self.atoms.set(None);
        popup::close();
        notice::close();
    }

    /// Creates the candidate window; a click on it (or its `Finalize`) reaches
    /// this service through a weak reference, so neither keeps the other alive
    fn open_candidate_window(&self) -> windows::core::Result<()> {
        let weak = self.to_interface::<IUnknown>().downgrade()?;
        let on_click: ClickHandler = Rc::new(move |index| {
            let service = weak
                .upgrade()
                .and_then(|unknown| unknown.cast_object::<TextService>().ok());
            if let Some(service) = service {
                let _ = guard(|| service.click(index));
            }
        });
        let window = CandidateWindow::new(on_click.clone())?;
        *self.candidates.borrow_mut() = Some(Rc::new(window));
        popup::set_click_handler(Some(on_click));
        Ok(())
    }

    /// Creates the guide; when the popup's timer hides it, this service
    /// learns it through a weak reference and ends the guide's UI element
    fn open_guide(&self) -> windows::core::Result<()> {
        let weak = self.to_interface::<IUnknown>().downgrade()?;
        let on_expire: ExpireHandler = Rc::new(move || {
            let service = weak
                .upgrade()
                .and_then(|unknown| unknown.cast_object::<TextService>().ok());
            if let Some(service) = service {
                let _ = guard(|| {
                    service.guide_expired();
                    Ok(())
                });
            }
        });
        *self.guide.borrow_mut() = Some(Rc::new(GuideWindow::new()?));
        popup::set_expire_handler(Some(on_expire));
        Ok(())
    }

    /// Creates the registration window
    fn open_registration(&self) -> windows::core::Result<()> {
        *self.registration.borrow_mut() = Some(Rc::new(RegistrationWindow::new()?));
        Ok(())
    }

    /// Lets the client know when a key given back has been delivered; the
    /// message-only window reaches this service through a weak reference
    fn open_replay(&self) -> windows::core::Result<()> {
        let weak = self.to_interface::<IUnknown>().downgrade()?;
        let on_delivered: replay_window::DeliveredHandler = Rc::new(move |key| {
            let service = weak
                .upgrade()
                .and_then(|unknown| unknown.cast_object::<TextService>().ok());
            if let Some(service) = service {
                let _ = guard(|| {
                    service.with_client(|c| c.delivered(key));
                    Ok(())
                });
            }
        });
        replay_window::set_delivered_handler(Some(on_delivered));
        Ok(())
    }
}

/// Whether `context` is one of the IMM32 compatibility layer's (CUAS): the
/// transitory flag and the emulated document manager's compartment, read
/// through TSF only (see [`transitory::is_cuas`])
fn is_cuas_context(context: &ITfContext) -> bool {
    // SAFETY: a live context of this thread; GetStatus only fills the
    // returned structure.
    let flags = unsafe { context.GetStatus() }
        .ok()
        .map(|status| status.dwStaticFlags);
    if !transitory::is_transitory(flags) {
        return false;
    }
    transitory::is_cuas(flags, emulated_document(context))
}

/// The value of the emulated document manager's compartment on `context`'s
/// document manager
fn emulated_document(context: &ITfContext) -> CompartmentValue {
    // SAFETY: a live context of this thread.
    let Ok(document) = (unsafe { context.GetDocumentMgr() }) else {
        return CompartmentValue::Missing;
    };
    let Ok(compartments) = document.cast::<ITfCompartmentMgr>() else {
        return CompartmentValue::Missing;
    };
    let guid = GUID::from_u128(transitory::GUID_COMPARTMENT_EMULATED_DOCUMENTMGR);
    // SAFETY: a live compartment manager; `guid` outlives the call.
    let Ok(compartment) = (unsafe { compartments.GetCompartment(&guid) }) else {
        return CompartmentValue::Missing;
    };
    // SAFETY: a live compartment; the returned VARIANT is owned here.
    let Ok(mut value) = (unsafe { compartment.GetValue() }) else {
        return CompartmentValue::Missing;
    };
    // SAFETY: GetValue returned an initialized VARIANT; its tag says which
    // member is valid, and `lVal` is read only for VT_I4.
    let read = unsafe {
        let inner = &value.Anonymous.Anonymous;
        if inner.vt == VT_I4 {
            CompartmentValue::I4(inner.Anonymous.lVal)
        } else if inner.vt == VT_EMPTY {
            CompartmentValue::Missing
        } else {
            CompartmentValue::Other
        }
    };
    // SAFETY: `value` is an initialized VARIANT owned here; clearing frees
    // whatever it holds (nothing for VT_I4).
    let _ = unsafe { VariantClear(&mut value) };
    read
}

/// The window that owns the candidate window: the context's view, else the
/// window with the keyboard focus, else the foreground window
fn candidate_owner(context: &ITfContext) -> HWND {
    // SAFETY: a live context of this thread.
    let from_view = unsafe { context.GetActiveView() }
        .and_then(|view| unsafe { view.GetWnd() })
        .ok()
        .filter(|w| !w.is_invalid());
    from_view.unwrap_or_else(|| {
        // SAFETY: no arguments; each returns null when there is none.
        let focus = unsafe { GetFocus() };
        if focus.is_invalid() {
            // SAFETY: as above.
            unsafe { GetForegroundWindow() }
        } else {
            focus
        }
    })
}

/// The window that owns the notice: the context's view, else the foreground
/// window
fn owner_window(context: Option<&ITfContext>) -> Option<HWND> {
    let from_view = context.and_then(|c| {
        // SAFETY: a live context of this thread.
        let view = unsafe { c.GetActiveView() }.ok()?;
        // SAFETY: as above.
        unsafe { view.GetWnd() }.ok()
    });
    // SAFETY: no arguments; returns null when there is none.
    let window = from_view.unwrap_or_else(|| unsafe { GetForegroundWindow() });
    (!window.is_invalid()).then_some(window)
}

impl ITfTextInputProcessor_Impl for TextService_Impl {
    fn Activate(&self, ptim: Ref<ITfThreadMgr>, tid: u32) -> windows::core::Result<()> {
        ITfTextInputProcessorEx_Impl::ActivateEx(self, ptim, tid, 0)
    }

    fn Deactivate(&self) -> windows::core::Result<()> {
        guard(|| {
            self.shut_down();
            Ok(())
        })
    }
}

impl ITfTextInputProcessorEx_Impl for TextService_Impl {
    fn ActivateEx(
        &self,
        ptim: Ref<ITfThreadMgr>,
        tid: u32,
        _dwflags: u32,
    ) -> windows::core::Result<()> {
        guard(|| {
            let thread_mgr = ptim.ok()?.clone();
            *self.active.borrow_mut() = Some(Active {
                thread_mgr: thread_mgr.clone(),
                client_id: tid,
                cookies: Vec::new(),
                key_sink: false,
            });
            let config = ClientConfig {
                may_start_server: this_process_may_start_server(),
                ..ClientConfig::default()
            };
            *self.client.borrow_mut() = Some(Client::new(PipeConnector::for_this_user(), config));
            // Without the atoms the preedit is written with no attribute.
            self.atoms.set(Atoms::register().ok());

            let advised = self
                .open_candidate_window()
                .and_then(|()| self.open_guide())
                .and_then(|()| self.open_registration())
                .and_then(|()| self.open_replay())
                .and_then(|()| self.advise(&thread_mgr, tid));
            if advised.is_err() {
                self.shut_down();
            }
            advised
        })
    }
}

impl TextService_Impl {
    /// Advises the thread manager, thread focus and key event sinks
    fn advise(&self, thread_mgr: &ITfThreadMgr, tid: u32) -> windows::core::Result<()> {
        let source: ITfSource = thread_mgr.cast()?;
        let unknown = self.to_interface::<IUnknown>();
        for iid in [ITfThreadMgrEventSink::IID, ITfThreadFocusSink::IID] {
            // SAFETY: `unknown` implements both sink interfaces.
            let cookie = unsafe { source.AdviseSink(&iid, &unknown) }?;
            if let Some(active) = self.active.borrow_mut().as_mut() {
                active.cookies.push(cookie);
            }
        }
        let keystrokes: ITfKeystrokeMgr = thread_mgr.cast()?;
        let sink = self.to_interface::<ITfKeyEventSink>();
        // SAFETY: `sink` is this service's key event sink, advised in the
        // foreground for this client id.
        unsafe { keystrokes.AdviseKeyEventSink(tid, &sink, true) }?;
        if let Some(active) = self.active.borrow_mut().as_mut() {
            active.key_sink = true;
        }
        Ok(())
    }
}

impl ITfThreadMgrEventSink_Impl for TextService_Impl {
    fn OnInitDocumentMgr(&self, _pdim: Ref<ITfDocumentMgr>) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnUninitDocumentMgr(&self, _pdim: Ref<ITfDocumentMgr>) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnSetFocus(
        &self,
        _pdimfocus: Ref<ITfDocumentMgr>,
        _pdimprevfocus: Ref<ITfDocumentMgr>,
    ) -> windows::core::Result<()> {
        guard(|| {
            // The focus moved to another document: what is left of the
            // preedit stays where it was (a registration reading is taken
            // out), and the server forgets it.
            self.finish_composition();
            Ok(())
        })
    }

    fn OnPushContext(&self, _pic: Ref<ITfContext>) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnPopContext(&self, _pic: Ref<ITfContext>) -> windows::core::Result<()> {
        Ok(())
    }
}

impl ITfThreadFocusSink_Impl for TextService_Impl {
    fn OnSetThreadFocus(&self) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnKillThreadFocus(&self) -> windows::core::Result<()> {
        guard(|| {
            // Another thread has the focus now: the window and the guide go,
            // and no document is touched.
            self.close_views();
            Ok(())
        })
    }
}

impl ITfKeyEventSink_Impl for TextService_Impl {
    fn OnSetFocus(&self, fforeground: BOOL) -> windows::core::Result<()> {
        guard(|| {
            if !fforeground.as_bool() {
                self.finish_composition();
            }
            Ok(())
        })
    }

    fn OnTestKeyDown(
        &self,
        pic: Ref<ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> windows::core::Result<BOOL> {
        guard(|| Ok(self.test_key(pic.as_ref(), wparam, lparam, false)))
    }

    fn OnTestKeyUp(
        &self,
        pic: Ref<ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> windows::core::Result<BOOL> {
        guard(|| Ok(self.test_key(pic.as_ref(), wparam, lparam, true)))
    }

    fn OnKeyDown(
        &self,
        pic: Ref<ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> windows::core::Result<BOOL> {
        guard(|| self.process_key(pic.as_ref(), wparam, lparam, false))
    }

    fn OnKeyUp(
        &self,
        pic: Ref<ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> windows::core::Result<BOOL> {
        guard(|| self.process_key(pic.as_ref(), wparam, lparam, true))
    }

    fn OnPreservedKey(
        &self,
        _pic: Ref<ITfContext>,
        _rguid: *const GUID,
    ) -> windows::core::Result<BOOL> {
        Ok(false.into())
    }
}

impl ITfCompositionSink_Impl for TextService_Impl {
    fn OnCompositionTerminated(
        &self,
        _ecwrite: u32,
        _pcomposition: Ref<ITfComposition>,
    ) -> windows::core::Result<()> {
        guard(|| {
            // The application ended the composition and keeps its text; the
            // server only forgets the preedit, and nothing is written twice.
            *self.composition.borrow_mut() = None;
            self.close_views();
            self.with_client(Client::reset);
            Ok(())
        })
    }
}
