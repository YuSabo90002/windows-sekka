// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! `sekka-imm-probe.exe`: shows the key and IME messages a plain Win32 window
//! receives
//!
//! A diagnostic for the IMM32 compatibility layer (CUAS) that 32-bit legacy
//! applications such as Notepad++ run the Sekka TIP through. The probe is one
//! top-level window with the same message loop as those applications
//! (`GetMessageW`, `TranslateMessage`, `DispatchMessageW`). It does not use the
//! text framework itself and does not change the input method of its window,
//! so the IME the user selected works on it as on any IMM32 application.
//!
//! The window shows a `text:` line with the characters of the `WM_CHAR`
//! messages it received, then one line per key or IME message, newest at the
//! bottom (see [`describe`]). Every message goes on to `DefWindowProcW`, so the
//! default IME handling turns a composition result into `WM_IME_CHAR` and
//! `WM_CHAR`; the probe never acts on a key itself. It writes nothing anywhere
//! but its own window.

// A GUI program: no console window opens when it is started by double-click.
#![cfg_attr(windows, windows_subsystem = "windows")]

// On other platforms only the unit tests use the line builder.
#[cfg_attr(not(windows), allow(dead_code))]
mod describe;

use std::process::ExitCode;

#[cfg(windows)]
mod window {
    use std::cell::RefCell;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::process::ExitCode;

    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, EndPaint, GetStockObject, GetTextMetricsW, InvalidateRect, SelectObject,
        TextOutW, COLOR_WINDOW, DEFAULT_GUI_FONT, HBRUSH, PAINTSTRUCT, TEXTMETRICW,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW, LoadCursorW,
        MessageBoxW, PostQuitMessage, RegisterClassW, TranslateMessage, CS_HREDRAW, CS_VREDRAW,
        CW_USEDEFAULT, IDC_ARROW, MB_ICONERROR, MB_OK, MSG, WINDOW_EX_STYLE, WM_DESTROY, WM_PAINT,
        WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };

    use crate::describe::Probe;

    /// The window title, which names the build's architecture.
    #[cfg(target_arch = "x86")]
    const TITLE: PCWSTR = w!("Sekka IMM probe (x86)");
    /// The window title, which names the build's architecture.
    #[cfg(not(target_arch = "x86"))]
    const TITLE: PCWSTR = w!("Sekka IMM probe (x64)");

    /// The window class name.
    const CLASS: PCWSTR = w!("SekkaImmProbe");

    /// The left margin of the text, in pixels.
    const MARGIN: i32 = 6;

    thread_local! {
        /// What the window shows; the window lives on this thread only.
        static PROBE: RefCell<Probe> = RefCell::new(Probe::new());
    }

    /// Creates the window and runs its message loop until it is closed.
    pub fn main() -> ExitCode {
        match run() {
            Ok(code) => code,
            Err(error) => {
                let text: Vec<u16> = format!("sekka-imm-probe could not start: {error}")
                    .encode_utf16()
                    .chain(Some(0))
                    .collect();
                // SAFETY: `text` and the caption are NUL-terminated UTF-16
                // strings that outlive the call, and no owner window is given.
                unsafe {
                    MessageBoxW(None, PCWSTR(text.as_ptr()), TITLE, MB_OK | MB_ICONERROR);
                }
                ExitCode::FAILURE
            }
        }
    }

    /// Registers the class, creates the window and pumps its messages.
    fn run() -> windows::core::Result<ExitCode> {
        // SAFETY: a null module name asks for this executable's own handle.
        let module = unsafe { GetModuleHandleW(None) }?;
        let instance = HINSTANCE::from(module);
        // SAFETY: IDC_ARROW is a predefined system cursor, loaded with no
        // module handle as the API requires.
        let cursor = unsafe { LoadCursorW(None, IDC_ARROW) }?;
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: cursor,
            // The system color index plus one, as WNDCLASSW documents.
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            lpszClassName: CLASS,
            ..Default::default()
        };
        // SAFETY: `class` is fully initialized, and its class name is a
        // static string.
        if unsafe { RegisterClassW(&class) } == 0 {
            return Err(windows::core::Error::from_thread());
        }
        // SAFETY: the class was registered above with this module; the
        // title and class name are static strings; there is no parent, menu
        // or creation parameter.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS,
                TITLE,
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                760,
                680,
                None,
                None,
                Some(instance),
                None,
            )
        }?;
        let mut msg = MSG::default();
        // SAFETY: `msg` is a valid MSG that GetMessageW fills; no window
        // filter is given, so it reads every message of this thread.
        while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
            // SAFETY: `msg` was filled by GetMessageW just above.
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        Ok(ExitCode::SUCCESS)
    }

    /// The window procedure: records the message, repaints and passes every
    /// message but `WM_PAINT` to `DefWindowProcW`. A panic is caught here and
    /// the message still goes to `DefWindowProcW`.
    extern "system" fn window_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let handled = catch_unwind(AssertUnwindSafe(|| handle(hwnd, msg, wparam, lparam)));
        match handled {
            Ok(Some(result)) => result,
            // SAFETY: the arguments are the ones this window procedure was
            // called with for `hwnd`.
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    /// Handles one message; `None` sends it on to `DefWindowProcW`.
    fn handle(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_PAINT => {
                paint(hwnd);
                Some(LRESULT(0))
            }
            WM_DESTROY => {
                // SAFETY: called on the thread that runs the message loop.
                unsafe { PostQuitMessage(0) };
                None
            }
            _ => {
                let recorded = PROBE.with(|p| p.borrow_mut().record(msg, wparam.0, lparam.0));
                if recorded {
                    // SAFETY: `hwnd` is this window; the whole client area
                    // is invalidated and erased.
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, true);
                    }
                }
                None
            }
        }
    }

    /// Draws the `text:` line, then as many of the newest message lines as
    /// fit below it.
    fn paint(hwnd: HWND) {
        let mut ps = PAINTSTRUCT::default();
        // SAFETY: `hwnd` is this window, handling WM_PAINT; `ps` is filled
        // by BeginPaint and given back to EndPaint below.
        let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
        // SAFETY: DEFAULT_GUI_FONT is a stock object, selected into the
        // paint DC that BeginPaint returned.
        unsafe {
            SelectObject(hdc, GetStockObject(DEFAULT_GUI_FONT));
        }
        let mut metrics = TEXTMETRICW::default();
        // SAFETY: `hdc` is the paint DC and `metrics` a valid TEXTMETRICW.
        let line_height = if unsafe { GetTextMetricsW(hdc, &mut metrics) }.as_bool() {
            (metrics.tmHeight + metrics.tmExternalLeading).max(1)
        } else {
            16
        };
        let mut rect = Default::default();
        // SAFETY: `hwnd` is this window and `rect` a valid RECT.
        let height = match unsafe { GetClientRect(hwnd, &mut rect) } {
            Ok(()) => rect.bottom - rect.top,
            Err(_) => 0,
        };
        let rows = usize::try_from(height / line_height).unwrap_or(0);
        PROBE.with(|p| {
            let probe = p.borrow();
            let lines: Vec<&str> = probe.lines().collect();
            let shown = rows.saturating_sub(1).min(lines.len());
            let first = probe.text_line();
            let visible = lines[lines.len() - shown..].iter().copied();
            for (row, line) in std::iter::once(first.as_str()).chain(visible).enumerate() {
                let text: Vec<u16> = line.encode_utf16().collect();
                let y = i32::try_from(row)
                    .unwrap_or(i32::MAX)
                    .saturating_mul(line_height);
                // SAFETY: `hdc` is the paint DC and `text` outlives the call.
                unsafe {
                    let _ = TextOutW(hdc, MARGIN, y, &text);
                }
            }
        });
        // SAFETY: `ps` was filled by the BeginPaint above for this window.
        unsafe {
            let _ = EndPaint(hwnd, &ps);
        }
    }
}

#[cfg(windows)]
fn main() -> ExitCode {
    window::main()
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    eprintln!("sekka-imm-probe runs on Windows only");
    ExitCode::FAILURE
}
