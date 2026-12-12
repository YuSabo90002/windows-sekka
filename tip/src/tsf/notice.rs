// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The notice popup: one line for the user, near the input position, for
//! about five seconds
//!
//! It is a small owned window (`WS_EX_TOOLWINDOW | WS_EX_TOPMOST |
//! WS_EX_NOACTIVATE`) that never takes the focus, so the application keeps
//! receiving keys while it shows. The client decides when to show what; this
//! module only draws it. Nothing is written anywhere else.

use crate::dll::module_handle;
use crate::placement::Rect;
use std::cell::{Cell, RefCell};
use std::panic::{catch_unwind, AssertUnwindSafe};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::COLORREF;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, CreateFontIndirectW, DeleteObject, DrawTextW, EndPaint, FillRect,
    GetDC, GetSysColor, GetSysColorBrush, InvalidateRect, ReleaseDC, SelectObject, SetBkMode,
    SetTextColor, COLOR_INFOBK, COLOR_INFOTEXT, DT_CALCRECT, DT_NOPREFIX, DT_SINGLELINE,
    DT_VCENTER, HFONT, HGDIOBJ, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetCursorPos, GetGUIThreadInfo,
    GetWindowRect, RegisterClassW, SetTimer, SetWindowPos, ShowWindow, SystemParametersInfoW,
    UnregisterClassW, GUITHREADINFO, HWND_TOPMOST, MA_NOACTIVATE, NONCLIENTMETRICSW,
    SPI_GETNONCLIENTMETRICS, SWP_NOACTIVATE, SW_SHOWNOACTIVATE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_MOUSEACTIVATE, WM_NCDESTROY, WM_PAINT, WM_TIMER,
    WNDCLASSW, WS_BORDER, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

/// The window class of the popup
const CLASS_NAME: PCWSTR = w!("SekkaNoticeWindow");

/// How long the popup stays
const SHOW_MS: u32 = 5_000;

/// The timer that closes it
const CLOSE_TIMER: usize = 1;

/// Space around the text, in pixels
const PADDING: i32 = 8;

thread_local! {
    /// The popup of this thread, if one is showing
    static POPUP: Cell<Option<HWND>> = const { Cell::new(None) };
    /// The text it shows (UTF-16)
    static TEXT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
    /// The font it draws with
    static FONT: Cell<Option<HFONT>> = const { Cell::new(None) };
}

/// Shows `text` near the input position, owned by `owner` (the application's
/// window), replacing the popup that shows now
pub(crate) fn show(text: &str, owner: Option<HWND>) {
    let Some(module) = module_handle() else {
        return;
    };
    let instance = HINSTANCE(module.0);
    TEXT.with(|t| *t.borrow_mut() = text.encode_utf16().collect());
    let font = font();
    let (width, height) = measure(font);
    let (x, y) = position(owner);

    if let Some(hwnd) = POPUP.with(Cell::get) {
        // SAFETY: `hwnd` is this thread's live popup; it is moved, repainted
        // and its close timer restarted.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE,
            );
            let _ = InvalidateRect(Some(hwnd), None, true);
            SetTimer(Some(hwnd), CLOSE_TIMER, SHOW_MS, None);
        }
        return;
    }

    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };
    // SAFETY: `class` is fully initialized; registering an already registered
    // class fails harmlessly.
    unsafe { RegisterClassW(&class) };
    // SAFETY: the class is registered with this DLL's instance; the owner is
    // the application's window or none.
    let created = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            CLASS_NAME,
            PCWSTR::null(),
            WS_POPUP | WS_BORDER,
            x,
            y,
            width,
            height,
            owner,
            None,
            Some(instance),
            None,
        )
    };
    let Ok(hwnd) = created else {
        return;
    };
    POPUP.with(|p| p.set(Some(hwnd)));
    // SAFETY: `hwnd` was just created on this thread; showing it without
    // activation keeps the focus in the application.
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(Some(hwnd), CLOSE_TIMER, SHOW_MS, None);
    }
}

/// Closes this thread's popup and releases what it used (the text service
/// deactivates)
pub(crate) fn close() {
    if let Some(hwnd) = POPUP.with(Cell::take) {
        // SAFETY: `hwnd` is this thread's popup.
        let _ = unsafe { DestroyWindow(hwnd) };
    }
    if let Some(font) = FONT.with(Cell::take) {
        // SAFETY: the font was created by `font` and is no longer selected.
        let _ = unsafe { DeleteObject(HGDIOBJ(font.0)) };
    }
    if let Some(module) = module_handle() {
        // SAFETY: fails harmlessly while another thread's popup still uses it.
        let _ = unsafe { UnregisterClassW(CLASS_NAME, Some(HINSTANCE(module.0))) };
    }
}

/// The message font of the system, created once per thread
fn font() -> Option<HFONT> {
    if let Some(font) = FONT.with(Cell::get) {
        return Some(font);
    }
    let mut metrics = NONCLIENTMETRICSW {
        cbSize: std::mem::size_of::<NONCLIENTMETRICSW>() as u32,
        ..Default::default()
    };
    // SAFETY: `metrics` is a NONCLIENTMETRICSW with its size set.
    unsafe {
        SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS,
            metrics.cbSize,
            Some((&mut metrics as *mut NONCLIENTMETRICSW).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .ok()?;
    // SAFETY: the LOGFONTW comes from the system and outlives the call.
    let font = unsafe { CreateFontIndirectW(&metrics.lfMessageFont) };
    if font.is_invalid() {
        return None;
    }
    FONT.with(|f| f.set(Some(font)));
    Some(font)
}

/// The popup's size for the current text
fn measure(font: Option<HFONT>) -> (i32, i32) {
    let mut text = TEXT.with(|t| t.borrow().clone());
    let mut rect = RECT::default();
    // SAFETY: the screen DC is released below; the font is selected only for
    // the measurement and the previous one restored.
    unsafe {
        let dc = GetDC(None);
        let previous = font.map(|f| SelectObject(dc, HGDIOBJ(f.0)));
        DrawTextW(
            dc,
            &mut text,
            &mut rect,
            DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
        );
        if let Some(previous) = previous {
            SelectObject(dc, previous);
        }
        ReleaseDC(None, dc);
    }
    (
        rect.right - rect.left + 2 * PADDING,
        rect.bottom - rect.top + 2 * PADDING,
    )
}

/// Where the popup goes: under the input position of [`fallback_anchor`]
fn position(owner: Option<HWND>) -> (i32, i32) {
    let anchor = fallback_anchor(owner);
    (anchor.left, anchor.bottom + 4)
}

/// The input position when the document cannot tell it: the caret, else a
/// point near the owner window's top-left corner, else a point near the
/// mouse pointer (in screen coordinates)
///
/// A popup goes 4 pixels under its bottom edge (the notice) or right under it
/// (the candidate window).
pub(crate) fn fallback_anchor(owner: Option<HWND>) -> Rect {
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a GUITHREADINFO with its size set; this thread's id.
    let caret = unsafe { GetGUIThreadInfo(GetCurrentThreadId(), &mut info) }.is_ok()
        && !info.hwndCaret.is_invalid();
    if caret {
        let mut top_left = POINT {
            x: info.rcCaret.left,
            y: info.rcCaret.top,
        };
        let mut bottom_right = POINT {
            x: info.rcCaret.right,
            y: info.rcCaret.bottom,
        };
        // SAFETY: `hwndCaret` is a window of this thread; both points are valid.
        let converted = unsafe {
            ClientToScreen(info.hwndCaret, &mut top_left).as_bool()
                && ClientToScreen(info.hwndCaret, &mut bottom_right).as_bool()
        };
        if converted {
            return Rect {
                left: top_left.x,
                top: top_left.y,
                right: bottom_right.x,
                bottom: bottom_right.y,
            };
        }
    }
    if let Some(owner) = owner {
        let mut rect = RECT::default();
        // SAFETY: `owner` is the application's window; `rect` is valid.
        if unsafe { GetWindowRect(owner, &mut rect) }.is_ok() {
            return point(rect.left + 16, rect.top + 44);
        }
    }
    let mut cursor = POINT::default();
    // SAFETY: `cursor` is valid.
    let _ = unsafe { GetCursorPos(&mut cursor) };
    point(cursor.x, cursor.y + 16)
}

/// An empty rectangle at (`x`, `y`)
fn point(x: i32, y: i32) -> Rect {
    Rect {
        left: x,
        top: y,
        right: x,
        bottom: y,
    }
}

/// The popup's window procedure
extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let handled = catch_unwind(AssertUnwindSafe(|| match msg {
        WM_PAINT => {
            paint(hwnd);
            Some(LRESULT(0))
        }
        WM_TIMER if wparam.0 == CLOSE_TIMER => {
            // SAFETY: `hwnd` is the popup this procedure serves.
            let _ = unsafe { DestroyWindow(hwnd) };
            Some(LRESULT(0))
        }
        WM_MOUSEACTIVATE => Some(LRESULT(MA_NOACTIVATE as isize)),
        WM_NCDESTROY => {
            POPUP.with(|p| {
                if p.get() == Some(hwnd) {
                    p.set(None);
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

/// Draws the text on the tooltip colours
fn paint(hwnd: HWND) {
    let mut text = TEXT.with(|t| t.borrow().clone());
    let font = FONT.with(Cell::get);
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: a WM_PAINT of `hwnd`; BeginPaint and EndPaint pair up, and the
    // font is restored before the DC goes back.
    unsafe {
        let dc = BeginPaint(hwnd, &mut paint);
        let mut rect = paint.rcPaint;
        let _ = GetClientRect(hwnd, &mut rect);
        FillRect(dc, &rect, GetSysColorBrush(COLOR_INFOBK));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(GetSysColor(COLOR_INFOTEXT)));
        let previous = font.map(|f| SelectObject(dc, HGDIOBJ(f.0)));
        let mut inner = RECT {
            left: rect.left + PADDING,
            top: rect.top,
            right: rect.right - PADDING,
            bottom: rect.bottom,
        };
        DrawTextW(
            dc,
            &mut text,
            &mut inner,
            DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
        if let Some(previous) = previous {
            SelectObject(dc, previous);
        }
        let _ = EndPaint(hwnd, &paint);
    }
}
