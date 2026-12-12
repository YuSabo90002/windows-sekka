// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Giving a key back to the application in a CUAS context, behind the
//! commit's result messages
//!
//! In a context of the IMM32 compatibility layer (CUAS), the real stage eats
//! a key-down that libsekka commits and then forwards, and the original key
//! goes back to the focus window of this thread as a posted message (see
//! [`crate::replay`] and [`crate::transitory`]). CUAS delivers the commit's
//! result (`WM_IME_COMPOSITION` with `GCS_RESULTSTR`, `WM_IME_CHAR`,
//! `WM_IME_ENDCOMPOSITION`) as sent messages, after the real stage returns,
//! while it finishes the key: posting the key at once could still put it
//! ahead of them. So the key first travels through a message-only window of
//! this thread (`HWND_MESSAGE`), reposting itself to that window a few times
//! ([`HOPS`]), and only then is posted to the application's window. Each hop
//! goes to the back of the thread's posted-message queue, and sent messages
//! are handled before any posted message is retrieved, so whatever CUAS
//! sends or posts while it finishes the key is handled before the key comes
//! back. Several hops (TextVN does the same) also let CUAS's own posted
//! messages for the commit go first.
//!
//! Keys go back in the order they were handed in: a key-up handed in after
//! its key-down arrives after it. After a key has been posted to the
//! application's window, one more message to the message-only window tells
//! the text service that it has been delivered: the application has taken
//! the key off its queue by then, so a key given back that TSF hands to the
//! key sink again is still recognised as one.
//!
//! The only way a key goes back is `PostMessageW` to a window of this thread.
//! Nothing is injected into the input stream, and nothing is sent
//! synchronously. Every key still waiting when the text service deactivates
//! is posted at once rather than dropped.

use crate::dll::module_handle;
use crate::replay::key_message;
use sekka_protocol::KeyInput;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowThreadProcessId, IsWindow,
    PostMessageW, RegisterClassW, UnregisterClassW, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_APP, WM_NCDESTROY, WNDCLASSW,
};

/// The window class of the message-only window
const CLASS_NAME: PCWSTR = w!("SekkaReplayWindow");

/// One hop of a key on its way back; the wParam is the key's id
const WM_HOP: u32 = WM_APP + 0x5E1;

/// The key posted to the application before this message has been delivered
const WM_FORGET: u32 = WM_APP + 0x5E2;

/// How many times a key passes through the message-only window before it is
/// posted to the application's window
///
/// One hop already puts the key behind everything CUAS sends while it
/// finishes the key; the further hops put it behind messages CUAS posts for
/// the commit as well (its result can arrive from the handling of such a
/// message). The cost is a few posted messages per key given back.
pub(crate) const HOPS: u32 = 3;

/// What happens when a key given back has been delivered: the text service's
/// client forgets it
pub(crate) type DeliveredHandler = Rc<dyn Fn(KeyInput)>;

/// A key on its way back
struct Pending {
    id: usize,
    target: HWND,
    key: KeyInput,
    hops_left: u32,
}

thread_local! {
    /// The message-only window of this thread
    static WINDOW: Cell<Option<HWND>> = const { Cell::new(None) };
    /// The keys on their way back, oldest first
    static QUEUE: RefCell<VecDeque<Pending>> = const { RefCell::new(VecDeque::new()) };
    /// The keys posted to the application, waiting for their `WM_FORGET`
    static FORGETTING: RefCell<VecDeque<KeyInput>> = const { RefCell::new(VecDeque::new()) };
    /// The id of the next key handed in
    static NEXT_ID: Cell<usize> = const { Cell::new(0) };
    /// What happens when a key has been delivered
    static ON_DELIVERED: RefCell<Option<DeliveredHandler>> = const { RefCell::new(None) };
}

/// Sets what happens when a key given back has been delivered, `None` for
/// nothing
pub(crate) fn set_delivered_handler(handler: Option<DeliveredHandler>) {
    ON_DELIVERED.with(|h| *h.borrow_mut() = handler);
}

/// The window with the keyboard focus, when it belongs to this thread: the
/// window a key can be given back to
pub(crate) fn focus_target() -> Option<HWND> {
    // SAFETY: no arguments; returns null when this thread's queue has no
    // focus window.
    let focus = unsafe { GetFocus() };
    if focus.is_invalid() {
        return None;
    }
    // SAFETY: `focus` is a window handle; for a handle that is no longer
    // valid the call returns 0. No process id is asked for.
    let owner = unsafe { GetWindowThreadProcessId(focus, None) };
    // SAFETY: no arguments.
    let this_thread = unsafe { GetCurrentThreadId() };
    (owner != 0 && owner == this_thread).then_some(focus)
}

/// Gives `key` back to `target` (a window of this thread) after [`HOPS`]
/// hops through the message-only window
///
/// When the message-only window cannot be had, the key is posted at once
/// rather than lost.
pub(crate) fn give_back(target: HWND, key: KeyInput) {
    let Some(window) = window() else {
        deliver(target, key);
        return;
    };
    let id = NEXT_ID.with(|n| {
        let id = n.get();
        n.set(id.wrapping_add(1));
        id
    });
    QUEUE.with(|q| {
        q.borrow_mut().push_back(Pending {
            id,
            target,
            key,
            hops_left: HOPS,
        });
    });
    if !post_hop(window, id) {
        take_and_deliver(id);
    }
}

/// Posts every key still on its way back at once, destroys the message-only
/// window and releases what it used (the text service deactivates)
pub(crate) fn close() {
    let pending: Vec<Pending> = QUEUE.with(|q| q.borrow_mut().drain(..).collect());
    for item in pending {
        post_to_application(item.target, &item.key);
    }
    FORGETTING.with(|f| f.borrow_mut().clear());
    set_delivered_handler(None);
    if let Some(hwnd) = WINDOW.with(Cell::take) {
        // SAFETY: `hwnd` is this thread's message-only window, created by
        // `window` and not destroyed yet.
        let _ = unsafe { DestroyWindow(hwnd) };
    }
    unregister_class();
}

/// Unregisters the window class (the DLL may be unloaded)
///
/// Fails harmlessly while a thread's message-only window still uses it.
pub(crate) fn unregister_class() {
    if let Some(module) = module_handle() {
        // SAFETY: the class name is a static string; unregistering a class
        // that is not registered or still in use fails without harm.
        let _ = unsafe { UnregisterClassW(CLASS_NAME, Some(HINSTANCE(module.0))) };
    }
}

/// This thread's message-only window, created when there is none yet
fn window() -> Option<HWND> {
    if let Some(hwnd) = WINDOW.with(Cell::get) {
        return Some(hwnd);
    }
    let module = module_handle()?;
    let instance = HINSTANCE(module.0);
    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };
    // SAFETY: `class` is fully initialized and its name static; registering
    // an already registered class fails harmlessly.
    unsafe { RegisterClassW(&class) };
    // SAFETY: the class is registered with this DLL's instance; the parent
    // HWND_MESSAGE makes a message-only window, never shown.
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS_NAME,
            PCWSTR::null(),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance),
            None,
        )
    }
    .ok()?;
    WINDOW.with(|w| w.set(Some(hwnd)));
    Some(hwnd)
}

/// Posts one hop of the key `id` to the message-only window
fn post_hop(window: HWND, id: usize) -> bool {
    // SAFETY: `window` is this thread's live message-only window; the
    // message carries only an id.
    unsafe { PostMessageW(Some(window), WM_HOP, WPARAM(id), LPARAM(0)) }.is_ok()
}

/// A hop of the key `id` arrived: it hops again, or goes to the application
fn hop(window: HWND, id: usize) {
    let again = QUEUE.with(|q| {
        let mut queue = q.borrow_mut();
        match queue.iter_mut().find(|item| item.id == id) {
            Some(item) if item.hops_left > 1 => {
                item.hops_left -= 1;
                true
            }
            _ => false,
        }
    });
    if again && post_hop(window, id) {
        return;
    }
    take_and_deliver(id);
}

/// Takes the key `id` off the queue and delivers it, if it is still there
fn take_and_deliver(id: usize) {
    let item = QUEUE.with(|q| {
        let mut queue = q.borrow_mut();
        let index = queue.iter().position(|item| item.id == id)?;
        queue.remove(index)
    });
    if let Some(item) = item {
        deliver(item.target, item.key);
    }
}

/// Posts `key` to `target`, then lets the text service know once it has
/// been delivered
fn deliver(target: HWND, key: KeyInput) {
    post_to_application(target, &key);
    let window = WINDOW.with(Cell::get);
    FORGETTING.with(|f| f.borrow_mut().push_back(key));
    // SAFETY: `window` is this thread's live message-only window; the
    // message carries nothing.
    let queued = window.is_some_and(|window| unsafe {
        PostMessageW(Some(window), WM_FORGET, WPARAM(0), LPARAM(0)).is_ok()
    });
    if !queued {
        forget();
    }
}

/// Posts the key message of `key` to `target`, when that window still exists
fn post_to_application(target: HWND, key: &KeyInput) {
    let Some(message) = key_message(key) else {
        return;
    };
    // SAFETY: `target` is a window handle; IsWindow only checks it.
    if !unsafe { IsWindow(Some(target)) }.as_bool() {
        return;
    }
    // SAFETY: `target` is a live window of this thread; the message is a
    // plain key message with no pointer in it. The lParam keeps its 32 bits,
    // as Windows passes them.
    let _ = unsafe {
        PostMessageW(
            Some(target),
            message.message,
            WPARAM(message.wparam),
            LPARAM(message.lparam as isize),
        )
    };
}

/// The oldest key posted to the application has been delivered: the text
/// service forgets it
fn forget() {
    let Some(key) = FORGETTING.with(|f| f.borrow_mut().pop_front()) else {
        return;
    };
    // The handler is taken out of the cell first: it borrows the client.
    let handler = ON_DELIVERED.with(|h| h.borrow().clone());
    if let Some(handler) = handler {
        handler(key);
    }
}

/// The message-only window's procedure; a panic never leaves it
extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let handled = catch_unwind(AssertUnwindSafe(|| match msg {
        WM_HOP => {
            hop(hwnd, wparam.0);
            Some(LRESULT(0))
        }
        WM_FORGET => {
            forget();
            Some(LRESULT(0))
        }
        WM_NCDESTROY => {
            WINDOW.with(|w| {
                if w.get() == Some(hwnd) {
                    w.set(None);
                }
            });
            None
        }
        _ => None,
    }));
    match handled {
        Ok(Some(result)) => result,
        // SAFETY: the default processing of a message of this window.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::{WM_KEYDOWN, WM_KEYUP};
    use std::time::{Duration, Instant};
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, PeekMessageW, MSG, PM_REMOVE, WS_OVERLAPPED,
    };

    /// The window class of the test's stand-in for the application's window
    const TARGET_CLASS: PCWSTR = w!("SekkaReplayTestTarget");

    /// A message posted after the key was handed in, standing for the
    /// commit's result messages
    const MARKER: u32 = WM_APP + 0x700;

    thread_local! {
        /// The key messages and markers the stand-in window received, in order
        static SEEN: RefCell<Vec<(u32, usize, u32)>> = const { RefCell::new(Vec::new()) };
    }

    extern "system" fn target_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if matches!(msg, WM_KEYDOWN | WM_KEYUP | MARKER) {
            SEEN.with(|s| s.borrow_mut().push((msg, wparam.0, lparam.0 as u32)));
        }
        // SAFETY: the default processing of a message of this window.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    /// A hidden window of this thread standing for the application's
    fn target_window() -> HWND {
        let instance = HINSTANCE(module_handle().expect("this module").0);
        let class = WNDCLASSW {
            lpfnWndProc: Some(target_proc),
            hInstance: instance,
            lpszClassName: TARGET_CLASS,
            ..Default::default()
        };
        // SAFETY: `class` is fully initialized and its name static.
        unsafe { RegisterClassW(&class) };
        // SAFETY: the class is registered with this module; the window is
        // never shown.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                TARGET_CLASS,
                PCWSTR::null(),
                WS_OVERLAPPED,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(instance),
                None,
            )
        }
        .expect("create the stand-in window")
    }

    /// Runs this thread's messages until no key is on its way back
    fn pump() {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let mut msg = MSG::default();
            // SAFETY: `msg` is a writable MSG; any window of this thread.
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                // SAFETY: `msg` was just filled by PeekMessageW.
                unsafe { DispatchMessageW(&msg) };
            }
            let idle =
                QUEUE.with(|q| q.borrow().is_empty()) && FORGETTING.with(|f| f.borrow().is_empty());
            if idle || Instant::now() > deadline {
                return;
            }
        }
    }

    fn enter(is_release: bool) -> KeyInput {
        KeyInput {
            vk: 0x0D,
            scan_code: 0x1C,
            extended: false,
            is_release,
            modifiers: 0,
            ch: 0x0D,
            ch_plain: 0x0D,
        }
    }

    /// One test for both cases: the window classes are per process, and a
    /// second test on another thread could unregister them under this one
    #[test]
    fn replay_keys_given_back_arrive_once_after_a_message_posted_later() {
        let target = target_window();

        // The keys come back behind a message posted after them.
        SEEN.with(|s| s.borrow_mut().clear());
        let delivered = Rc::new(RefCell::new(Vec::new()));
        let record = delivered.clone();
        set_delivered_handler(Some(Rc::new(move |key| record.borrow_mut().push(key))));
        give_back(target, enter(false));
        give_back(target, enter(true));
        // Posted after the keys were handed in, like the commit's result.
        // SAFETY: `target` is a live window of this thread.
        unsafe { PostMessageW(Some(target), MARKER, WPARAM(0), LPARAM(0)) }
            .expect("post the marker");
        pump();
        let seen = SEEN.with(|s| s.borrow().clone());
        assert_eq!(
            seen,
            [
                (MARKER, 0, 0),
                (WM_KEYDOWN, 0x0D, 0x001C_0001),
                (WM_KEYUP, 0x0D, 0xC01C_0001),
            ],
            "the marker first, then one key-down and one key-up"
        );
        assert_eq!(*delivered.borrow(), [enter(false), enter(true)]);

        // Keys still on their way back when the service closes are posted
        // then, not dropped.
        SEEN.with(|s| s.borrow_mut().clear());
        give_back(target, enter(false));
        give_back(target, enter(true));
        close();
        assert!(WINDOW.with(Cell::get).is_none());
        pump();
        let seen = SEEN.with(|s| s.borrow().clone());
        assert_eq!(
            seen,
            [
                (WM_KEYDOWN, 0x0D, 0x001C_0001),
                (WM_KEYUP, 0x0D, 0xC01C_0001),
            ],
            "nothing is dropped"
        );

        // SAFETY: `target` is the stand-in window created above.
        let _ = unsafe { DestroyWindow(target) };
        let instance = HINSTANCE(module_handle().expect("this module").0);
        // SAFETY: the class name is static; its window is destroyed.
        let _ = unsafe { UnregisterClassW(TARGET_CLASS, Some(instance)) };
    }
}
