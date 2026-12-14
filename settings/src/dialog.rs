// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The settings dialog (Windows only)
//!
//! The template is `IDD_SETTINGS` in `settings.rc`, shown with
//! `DialogBoxParamW`. Opening reads `%APPDATA%\Sekka\config.json` into the
//! controls; `保存` reads them back, saves through [`crate::form::save`] and
//! asks the server to read the file again ([`crate::reload`]); the result is
//! the one line at the bottom.
//!
//! The "press a key" buttons are subclassed: while one waits for a key it
//! asks for every key (`WM_GETDLGCODE`), so Tab, Enter and Esc reach it
//! instead of the dialog, and it collects the key press the way the TIP does
//! for [`crate::capture::judge`]. Clicking elsewhere ends the wait.
//!
//! Every window procedure here catches panics, so none reaches Windows.

use crate::capture::{self, Outcome, RawKey};
use crate::{form, reload, IDD_SETTINGS, IDI_SEKKA};
use sekka_config::{CandidateLayout, Settings};
use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::process::ExitCode;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    CheckDlgButton, CheckRadioButton, IsDlgButtonChecked, BST_CHECKED, BST_UNCHECKED,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, GetKeyboardState, SetFocus, ToUnicodeEx,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    DialogBoxParamW, EndDialog, GetDlgItem, GetDlgItemTextW, GetParent, GetSystemMetrics,
    GetWindowTextLengthW, LoadImageW, MessageBoxW, SendDlgItemMessageW, SendMessageW,
    SetDlgItemTextW, DLGC_WANTALLKEYS, ICON_BIG, ICON_SMALL, IDCANCEL, IDOK, IMAGE_ICON,
    LB_ADDSTRING, LB_DELETESTRING, LB_GETCOUNT, LB_GETCURSEL, LB_GETTEXT, LB_GETTEXTLEN,
    LB_RESETCONTENT, LR_SHARED, MB_ICONERROR, MB_OK, SM_CXICON, SM_CXSMICON, SM_CYICON,
    SM_CYSMICON, SYSTEM_METRICS_INDEX, WM_CHAR, WM_CLOSE, WM_COMMAND, WM_DEADCHAR, WM_GETDLGCODE,
    WM_INITDIALOG, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_NCDESTROY, WM_SETICON, WM_SYSCHAR,
    WM_SYSDEADCHAR, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

// Control ids; settings.rc must match.
const IDC_DICTIONARY_PATH: i32 = 1001;
const IDC_USER_DICTIONARY_PATH: i32 = 1002;
const IDC_TRIGGER_KEYS: i32 = 1003;
const IDC_TRIGGER_ADD: i32 = 1004;
const IDC_TRIGGER_REMOVE: i32 = 1005;
const IDC_SANDS: i32 = 1006;
const IDC_STICKY_KEY: i32 = 1007;
const IDC_STICKY_SET: i32 = 1008;
const IDC_STICKY_CLEAR: i32 = 1009;
const IDC_HINT_KEY: i32 = 1010;
const IDC_HINT_SET: i32 = 1011;
const IDC_HINT_CLEAR: i32 = 1012;
const IDC_SELECTION_KEYS: i32 = 1013;
const IDC_LAYOUT_VERTICAL: i32 = 1015;
const IDC_LAYOUT_HORIZONTAL: i32 = 1016;
const IDC_RESULT: i32 = 1017;

/// `BN_CLICKED`, the notification code of a button click
const BN_CLICKED: u32 = 0;

/// `ToUnicodeEx`'s flag that keeps the keyboard state (dead keys) unchanged
const DO_NOT_CHANGE_KEYBOARD_STATE: u32 = 1 << 2;

/// The "previous key state" bit of a key message's `lParam` (auto-repeat)
const REPEAT_BIT: isize = 1 << 30;

/// The setting a captured key goes to
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Trigger,
    Sticky,
    Hint,
}

/// Where a "press a key" button is
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Capture {
    /// Not capturing: the button behaves as a button
    Idle,
    /// Waiting for the key of a setting
    Waiting(Target),
    /// The key with this virtual key was taken; its release and characters
    /// are kept from the dialog
    Swallowing(u32),
}

thread_local! {
    /// The dialog runs on one thread, and only one button captures at a time.
    static CAPTURE: Cell<Capture> = const { Cell::new(Capture::Idle) };
}

/// Shows the dialog and waits until it is closed.
pub fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let text = HSTRING::from(format!("sekka-settings could not start: {error}"));
            // SAFETY: `text` and the caption are NUL-terminated UTF-16 strings
            // that outlive the call, and no owner window is given.
            unsafe {
                MessageBoxW(None, &text, w!("Sekka"), MB_OK | MB_ICONERROR);
            }
            ExitCode::FAILURE
        }
    }
}

/// Loads the dialog template from this executable and runs it modally.
fn run() -> windows::core::Result<()> {
    // SAFETY: a null module name asks for this executable's own handle.
    let module = unsafe { GetModuleHandleW(None) }?;
    // MAKEINTRESOURCEW: an integer id in the low word of the pointer.
    let template = PCWSTR(usize::from(IDD_SETTINGS) as *const u16);
    // SAFETY: `module` is this executable, which holds the template; the
    // template name is an integer resource id; `dialog_proc` matches DLGPROC;
    // there is no owner window and no init parameter.
    let result = unsafe {
        DialogBoxParamW(
            Some(HINSTANCE::from(module)),
            template,
            None,
            Some(dialog_proc),
            LPARAM(0),
        )
    };
    if result == -1 {
        return Err(windows::core::Error::from_thread());
    }
    Ok(())
}

/// The dialog procedure. A panic is caught here and the message is reported
/// as not handled.
extern "system" fn dialog_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    catch_unwind(AssertUnwindSafe(|| handle(hwnd, msg, wparam, lparam))).unwrap_or(0)
}

/// Handles one dialog message; returns nonzero when the message was handled.
fn handle(dialog: HWND, msg: u32, wparam: WPARAM, _lparam: LPARAM) -> isize {
    match msg {
        WM_INITDIALOG => {
            init(dialog);
            // Nonzero: let the system put the focus on the first control.
            1
        }
        WM_COMMAND => {
            // The control id is the low word of wparam, the notification the
            // high word.
            let id = (wparam.0 & 0xFFFF) as i32;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if code != BN_CLICKED {
                return 0;
            }
            match id {
                _ if id == IDOK.0 => save(dialog),
                _ if id == IDCANCEL.0 => end(dialog, IDCANCEL.0),
                IDC_TRIGGER_ADD => start_capture(dialog, IDC_TRIGGER_ADD, Target::Trigger),
                IDC_STICKY_SET => start_capture(dialog, IDC_STICKY_SET, Target::Sticky),
                IDC_HINT_SET => start_capture(dialog, IDC_HINT_SET, Target::Hint),
                IDC_TRIGGER_REMOVE => remove_trigger_key(dialog),
                IDC_STICKY_CLEAR => {
                    set_text(dialog, IDC_STICKY_KEY, form::key_display(""));
                    set_result(dialog, "sticky shift のキーを消しました（なし）。");
                }
                IDC_HINT_CLEAR => {
                    set_text(dialog, IDC_HINT_KEY, form::key_display(""));
                    set_result(dialog, "ヒントのキーを消しました（なし）。");
                }
                _ => return 0,
            }
            1
        }
        WM_CLOSE => {
            end(dialog, IDCANCEL.0);
            1
        }
        _ => 0,
    }
}

/// Sets the Sekka icon, subclasses the "press a key" buttons and shows the
/// settings file
fn init(dialog: HWND) {
    set_icons(dialog);
    for id in [IDC_TRIGGER_ADD, IDC_STICKY_SET, IDC_HINT_SET] {
        if let Some(button) = item(dialog, id) {
            // SAFETY: `button` is a control of this dialog on this thread, and
            // `capture_proc` matches SUBCLASSPROC; it removes itself on
            // WM_NCDESTROY.
            unsafe {
                let _ = SetWindowSubclass(button, Some(capture_proc), id as usize, 0);
            }
        }
    }
    match sekka_config::default_path() {
        Some(path) => {
            let loaded = sekka_config::load(&path);
            write_form(dialog, &loaded.settings);
            set_result(dialog, &form::opening_line(&loaded).unwrap_or_default());
        }
        None => {
            write_form(dialog, &Settings::default());
            set_result(dialog, form::NO_APPDATA_LINE);
        }
    }
}

/// Gives the dialog the Sekka icon in the title bar (small) and the taskbar
/// and Alt+Tab (big). A dialog has no class icon, so without this the window
/// would show the default one. A missing icon only leaves the default.
fn set_icons(dialog: HWND) {
    // SAFETY: a null module name asks for this executable's own handle.
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    // MAKEINTRESOURCEW: an integer id in the low word of the pointer.
    let name = PCWSTR(usize::from(IDI_SEKKA) as *const u16);
    let sizes: [(u32, SYSTEM_METRICS_INDEX, SYSTEM_METRICS_INDEX); 2] = [
        (ICON_SMALL, SM_CXSMICON, SM_CYSMICON),
        (ICON_BIG, SM_CXICON, SM_CYICON),
    ];
    for (kind, cx, cy) in sizes {
        // SAFETY: `module` is this executable, which holds the icon; the name
        // is an integer resource id. LR_SHARED: the system owns the icon, so
        // it is never destroyed here.
        let icon = unsafe {
            LoadImageW(
                Some(HINSTANCE::from(module)),
                name,
                IMAGE_ICON,
                GetSystemMetrics(cx),
                GetSystemMetrics(cy),
                LR_SHARED,
            )
        };
        if let Ok(icon) = icon {
            // SAFETY: `dialog` is this dialog on this thread and `icon` is a
            // valid icon handle for its lifetime (shared).
            unsafe {
                SendMessageW(
                    dialog,
                    WM_SETICON,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(icon.0 as isize)),
                );
            }
        }
    }
}

/// `保存`: saves when every value is valid, then asks the server to read it
fn save(dialog: HWND) {
    let Some(path) = sekka_config::default_path() else {
        set_result(dialog, form::NO_APPDATA_LINE);
        return;
    };
    let settings = read_form(dialog);
    match form::save(&path, &settings) {
        Err(not_saved) => set_result(dialog, &not_saved.line()),
        Ok(()) => {
            set_result(dialog, "保存しました。辞書サーバに知らせています…");
            let reloaded = reload::send();
            set_result(dialog, &reload::result_line(&reloaded));
        }
    }
}

/// Starts waiting for a key on the button `id`
fn start_capture(dialog: HWND, id: i32, target: Target) {
    // The focus moves first, so the control that loses it cannot end this wait.
    if let Some(button) = item(dialog, id) {
        // SAFETY: `button` is a control of this dialog on this thread.
        unsafe {
            let _ = SetFocus(Some(button));
        }
    }
    CAPTURE.with(|capture| capture.set(Capture::Waiting(target)));
    let line = match target {
        Target::Trigger => "変換キーに足すキーを押してください（ほかの所を押すとやめます）。",
        Target::Sticky => {
            "sticky shift のキーにするキーを押してください（ほかの所を押すとやめます）。"
        }
        Target::Hint => "ヒントのキーにするキーを押してください（ほかの所を押すとやめます）。",
    };
    set_result(dialog, line);
}

/// `削除`: removes the selected conversion key
fn remove_trigger_key(dialog: HWND) {
    let selected = send(dialog, IDC_TRIGGER_KEYS, LB_GETCURSEL, 0, 0);
    if selected < 0 {
        set_result(dialog, "削除する変換キーを一覧で選んでください。");
        return;
    }
    send(
        dialog,
        IDC_TRIGGER_KEYS,
        LB_DELETESTRING,
        selected as usize,
        0,
    );
    set_result(dialog, "変換キーを1つ削除しました。");
}

/// Puts a captured key into its setting; false (and the line says why) when
/// the setting does not take it, so the capture goes on
fn apply(dialog: HWND, target: Target, key: &str) -> bool {
    let result = match target {
        Target::Trigger => {
            let mut keys = read_trigger_keys(dialog);
            form::add_trigger_key(&mut keys, key).map(|()| {
                add_list_item(dialog, key);
                format!("変換キーに {key} を足しました。")
            })
        }
        Target::Sticky => form::check_sticky_shift_key(key).map(|()| {
            set_text(dialog, IDC_STICKY_KEY, key);
            format!("sticky shift のキーを {key} にしました。")
        }),
        Target::Hint => form::check_hint_key(key).map(|()| {
            set_text(dialog, IDC_HINT_KEY, key);
            format!("ヒントのキーを {key} にしました。")
        }),
    };
    match result {
        Ok(line) => {
            set_result(dialog, &line);
            true
        }
        Err(line) => {
            set_result(dialog, &line);
            false
        }
    }
}

/// The subclass procedure of the "press a key" buttons. A panic is caught
/// and the message goes to the button as usual.
extern "system" fn capture_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        // SAFETY: removes the subclass this module set on `hwnd` with `id`.
        unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(capture_proc), id);
        }
    }
    let handled = catch_unwind(AssertUnwindSafe(|| {
        capture_message(hwnd, msg, wparam, lparam)
    }))
    .unwrap_or(None);
    match handled {
        Some(result) => result,
        // SAFETY: passes the message on, unchanged, to the button's own
        // procedure from within its subclass procedure.
        None => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
    }
}

/// Handles one message of a "press a key" button while it captures; `None`
/// lets the button handle it
fn capture_message(button: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let state = CAPTURE.with(Cell::get);
    if state == Capture::Idle {
        return None;
    }
    let set = |next: Capture| CAPTURE.with(|capture| capture.set(next));
    // SAFETY: `button` is a live control; its parent is the dialog.
    let dialog = unsafe { GetParent(button) }.ok()?;
    match msg {
        WM_GETDLGCODE => Some(LRESULT(DLGC_WANTALLKEYS as isize)),
        WM_KILLFOCUS => {
            if let Capture::Waiting(_) = state {
                set_result(dialog, "キーの設定をやめました。");
            }
            set(Capture::Idle);
            None
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => match state {
            Capture::Waiting(target) => {
                let key = collect(wparam, lparam);
                match capture::judge(&key) {
                    Outcome::KeepWaiting => {}
                    Outcome::Accepted(text) => {
                        if apply(dialog, target, &text) {
                            set(Capture::Swallowing(key.vk));
                        }
                    }
                    refused => {
                        if let Some(line) = refused.refusal_line() {
                            set_result(dialog, line);
                        }
                    }
                }
                Some(LRESULT(0))
            }
            Capture::Swallowing(vk) if wparam.0 as u32 == vk && lparam.0 & REPEAT_BIT != 0 => {
                Some(LRESULT(0))
            }
            _ => {
                set(Capture::Idle);
                None
            }
        },
        WM_KEYUP | WM_SYSKEYUP => {
            if state == Capture::Swallowing(wparam.0 as u32) {
                set(Capture::Idle);
            }
            Some(LRESULT(0))
        }
        WM_CHAR | WM_SYSCHAR | WM_DEADCHAR | WM_SYSDEADCHAR => Some(LRESULT(0)),
        _ => None,
    }
}

/// The key press of a `WM_KEYDOWN` / `WM_SYSKEYDOWN`, collected the way the
/// TIP collects one
fn collect(wparam: WPARAM, lparam: LPARAM) -> RawKey {
    let vk = (wparam.0 & 0xFFFF) as u32;
    let scan_code = ((lparam.0 >> 16) & 0xFF) as u32;
    let extended = (lparam.0 >> 24) & 1 != 0;
    let mut state = [0u8; 256];
    // SAFETY: `state` is the 256-byte buffer GetKeyboardState fills. On
    // failure it stays all up.
    let _ = unsafe { GetKeyboardState(&mut state) };
    let plain = capture::without_ctrl_alt(&state);
    RawKey {
        vk,
        scan_code,
        extended,
        ch: to_char(vk, scan_code, &state),
        ch_plain: to_char(vk, scan_code, &plain),
        modifiers: capture::modifiers_of(&state),
    }
}

/// The character the key gives with `state`, 0 when none (or a dead key)
fn to_char(vk: u32, scan: u32, state: &[u8; 256]) -> u32 {
    let mut buffer = [0u16; 8];
    // SAFETY: reads the layout of this thread; no handle to free.
    let layout = unsafe { GetKeyboardLayout(0) };
    // SAFETY: `state` and `buffer` are valid for the call, and the flag keeps
    // the keyboard state (pending dead keys) unchanged.
    let written = unsafe {
        ToUnicodeEx(
            vk,
            scan,
            state,
            &mut buffer,
            DO_NOT_CHANGE_KEYBOARD_STATE,
            Some(layout),
        )
    };
    if written <= 0 {
        return 0;
    }
    let units = &buffer[..(written as usize).min(buffer.len())];
    char::decode_utf16(units.iter().copied())
        .next()
        .and_then(Result::ok)
        .map_or(0, u32::from)
}

/// Shows `settings` in the controls
fn write_form(dialog: HWND, settings: &Settings) {
    set_text(dialog, IDC_DICTIONARY_PATH, &settings.dictionary_path);
    set_text(
        dialog,
        IDC_USER_DICTIONARY_PATH,
        &settings.user_dictionary_path,
    );
    send(dialog, IDC_TRIGGER_KEYS, LB_RESETCONTENT, 0, 0);
    for key in &settings.trigger_keys {
        add_list_item(dialog, key);
    }
    let sands = if settings.sands {
        BST_CHECKED
    } else {
        BST_UNCHECKED
    };
    // SAFETY: `dialog` is this dialog and IDC_SANDS one of its check boxes.
    unsafe {
        let _ = CheckDlgButton(dialog, IDC_SANDS, sands);
    }
    set_text(
        dialog,
        IDC_STICKY_KEY,
        form::key_display(&settings.sticky_shift_key),
    );
    set_text(dialog, IDC_HINT_KEY, form::key_display(&settings.hint_key));
    set_text(dialog, IDC_SELECTION_KEYS, &settings.selection_keys);
    let layout = match settings.candidate_layout {
        CandidateLayout::Vertical => IDC_LAYOUT_VERTICAL,
        CandidateLayout::Horizontal => IDC_LAYOUT_HORIZONTAL,
    };
    // SAFETY: `dialog` is this dialog, and the id range is one group of its
    // radio buttons.
    unsafe {
        let _ = CheckRadioButton(dialog, IDC_LAYOUT_VERTICAL, IDC_LAYOUT_HORIZONTAL, layout);
    }
}

/// The settings the controls show
fn read_form(dialog: HWND) -> Settings {
    let candidate_layout = if checked(dialog, IDC_LAYOUT_HORIZONTAL) {
        CandidateLayout::Horizontal
    } else {
        CandidateLayout::Vertical
    };
    Settings {
        dictionary_path: get_text(dialog, IDC_DICTIONARY_PATH),
        user_dictionary_path: get_text(dialog, IDC_USER_DICTIONARY_PATH),
        trigger_keys: read_trigger_keys(dialog),
        sands: checked(dialog, IDC_SANDS),
        sticky_shift_key: form::key_from_display(&get_text(dialog, IDC_STICKY_KEY)).to_string(),
        hint_key: form::key_from_display(&get_text(dialog, IDC_HINT_KEY)).to_string(),
        // As typed: `form::save` refuses (and tells) a value libsekka does not take.
        selection_keys: get_text(dialog, IDC_SELECTION_KEYS),
        candidate_layout,
    }
}

/// The conversion keys in the list, in order
fn read_trigger_keys(dialog: HWND) -> Vec<String> {
    let count = send(dialog, IDC_TRIGGER_KEYS, LB_GETCOUNT, 0, 0).max(0) as usize;
    (0..count)
        .filter_map(|index| {
            let length = send(dialog, IDC_TRIGGER_KEYS, LB_GETTEXTLEN, index, 0);
            if length < 0 {
                return None;
            }
            let mut buffer = vec![0u16; length as usize + 1];
            let copied = send(
                dialog,
                IDC_TRIGGER_KEYS,
                LB_GETTEXT,
                index,
                buffer.as_mut_ptr() as isize,
            );
            (copied >= 0).then(|| {
                String::from_utf16_lossy(&buffer[..(copied as usize).min(length as usize)])
            })
        })
        .collect()
}

/// Adds one line to the conversion key list
fn add_list_item(dialog: HWND, text: &str) {
    let text = HSTRING::from(text);
    send(
        dialog,
        IDC_TRIGGER_KEYS,
        LB_ADDSTRING,
        0,
        text.as_ptr() as isize,
    );
}

/// Sends a message to the control `id`; any pointer in `lparam` must be
/// valid for the message
fn send(dialog: HWND, id: i32, msg: u32, wparam: usize, lparam: isize) -> isize {
    // SAFETY: `dialog` is this dialog; the callers pass only list box
    // messages whose `lparam` is 0 or a buffer or string that outlives the
    // call and is as long as the message needs.
    unsafe { SendDlgItemMessageW(dialog, id, msg, WPARAM(wparam), LPARAM(lparam)) }.0
}

/// The control `id` of the dialog
fn item(dialog: HWND, id: i32) -> Option<HWND> {
    // SAFETY: a lookup of a child window of the dialog; no buffer.
    unsafe { GetDlgItem(Some(dialog), id) }.ok()
}

/// Whether the check box or radio button `id` is checked
fn checked(dialog: HWND, id: i32) -> bool {
    // SAFETY: `dialog` is this dialog; a pure query of one of its buttons.
    unsafe { IsDlgButtonChecked(dialog, id) == BST_CHECKED.0 }
}

/// The text of the control `id`
fn get_text(dialog: HWND, id: i32) -> String {
    let Some(control) = item(dialog, id) else {
        return String::new();
    };
    // SAFETY: `control` is a live control of this dialog; no buffer.
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0u16; length + 1];
    // SAFETY: `buffer` is writable for its whole length, which the call is
    // told through the slice.
    let copied = unsafe { GetDlgItemTextW(dialog, id, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..copied.min(length)])
}

/// Sets the text of the control `id`
fn set_text(dialog: HWND, id: i32, text: &str) {
    // SAFETY: `dialog` is this dialog and the text a NUL-terminated string
    // that outlives the call.
    unsafe {
        let _ = SetDlgItemTextW(dialog, id, &HSTRING::from(text));
    }
}

/// Shows `line` as the result line
fn set_result(dialog: HWND, line: &str) {
    set_text(dialog, IDC_RESULT, line);
}

/// Ends the dialog with `id` as its result.
fn end(dialog: HWND, id: i32) {
    // SAFETY: `dialog` is the dialog this procedure was called for, and the
    // call is on the thread that runs it.
    unsafe {
        let _ = EndDialog(dialog, id as isize);
    }
}
