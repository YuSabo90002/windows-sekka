// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The popup near the preedit: the candidate window, one line of text, or
//! the lines of a word registration
//!
//! One window class and one window per thread. It is an owned window of the
//! application's window (`WS_EX_TOOLWINDOW | WS_EX_TOPMOST |
//! WS_EX_NOACTIVATE`), answers `WM_MOUSEACTIVATE` with `MA_NOACTIVATE` and is
//! shown without activation, so neither showing it nor clicking it takes the
//! focus from the application. It draws with GDI and declares no DPI
//! awareness: the system scales it like the application.
//!
//! Showing it raises `EVENT_OBJECT_IME_SHOW`, a new content or position
//! `EVENT_OBJECT_IME_CHANGE`, hiding it `EVENT_OBJECT_IME_HIDE`.
//!
//! The candidates are drawn in the server's order with the server's labels,
//! as they came: nothing is reordered, filtered or left out. The page's
//! layout ([`CandidatePage::layout`], from the server) puts them one per row
//! (vertical) or all on one row, each after its label, with the page counter
//! at the end of the row (horizontal); [`crate::candidate_layout`] decides
//! where each cell goes and which candidate a click hits. A click on a
//! candidate hands its absolute index to the click handler (the text
//! service); the popup itself decides nothing.
//!
//! While a word is being registered, the popup shows libsekka's prompt (grey)
//! on one row, the word being assembled with a vertical bar at its cursor on
//! the next, and, when the innermost step has a candidate page, that page
//! below them, drawn and clicked like the candidate window. The prompt and the
//! word are the server's strings as they came.
//!
//! A line of text (the real-time guide) changes by itself once the typing
//! stops: [`hide_after`] sets a timer on the popup's window, and when it fires
//! the popup only hides and tells the expiry handler (the text service), which
//! may show the guide's next line. No document is written and no edit session
//! is opened from the timer, so it cannot touch the text of whatever
//! application or field has the focus by then.

use crate::candidate_layout::{arrange, page_lines, Arrangement, Cell as LayoutCell, Spacing};
use crate::client::RegistrationView;
use crate::dll::module_handle;
use crate::placement::{popup_position, Rect};
use sekka_protocol::{CandidateLayout, CandidatePage};
use std::cell::{Cell, RefCell};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontIndirectW, DeleteObject, DrawTextW, EndPaint, FillRect, GetDC,
    GetMonitorInfoW, GetSysColor, GetSysColorBrush, GetTextExtentPoint32W, InvalidateRect,
    MonitorFromRect, ReleaseDC, SelectObject, SetBkMode, SetTextColor, COLOR_GRAYTEXT,
    COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, DRAW_TEXT_FORMAT,
    DT_CALCRECT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, HDC, HFONT, HGDIOBJ,
    MONITORINFO, MONITOR_DEFAULTTONEAREST, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::UI::Accessibility::NotifyWinEvent;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, KillTimer, RegisterClassW,
    SetTimer, SetWindowPos, ShowWindow, SystemParametersInfoW, UnregisterClassW, CHILDID_SELF,
    EVENT_OBJECT_IME_CHANGE, EVENT_OBJECT_IME_HIDE, EVENT_OBJECT_IME_SHOW, HWND_TOPMOST,
    MA_NOACTIVATE, NONCLIENTMETRICSW, OBJID_CLIENT, SPI_GETNONCLIENTMETRICS, SWP_NOACTIVATE,
    SW_HIDE, SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_NCDESTROY, WM_PAINT, WM_TIMER, WNDCLASSW, WS_BORDER, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

/// The window class of the popup
const CLASS_NAME: PCWSTR = w!("SekkaPopupWindow");

/// Space between the border and the rows, in pixels
const PADDING: i32 = 4;

/// Space above and below the text of a row, in pixels
const ROW_GAP: i32 = 2;

/// Space between two candidates on one row (the horizontal window), in pixels
const CELL_GAP: i32 = 12;

/// Space left and right of the text inside a cell of the horizontal window's
/// row, in pixels
const CELL_INSET: i32 = 3;

/// The id of the timer that hides a line of text
const HIDE_TIMER: usize = 1;

/// What the popup shows
pub(crate) enum Content {
    /// The candidate window: one candidate per row, top to bottom, or all on
    /// one row, as the page's layout says
    Candidates(CandidatePage),
    /// One line of text, as it is (the real-time guide)
    Text(String),
    /// A word registration: the prompt, the word with its cursor, and the
    /// innermost step's candidate page when it has one
    Registration(RegistrationView, Option<CandidatePage>),
    /// The candidate window under one grey line: the line about deleting a
    /// dictionary entry with Ctrl-X
    Prompted(String, CandidatePage),
}

/// What a click on a candidate does: receives the candidate's absolute index
pub(crate) type ClickHandler = Rc<dyn Fn(u32)>;

/// What happens after the timer of [`hide_after`] hid the popup
pub(crate) type ExpireHandler = Rc<dyn Fn()>;

/// One cell as it is drawn: a row of its own, or a candidate or the page
/// counter on the row of the horizontal window
#[derive(Clone)]
struct Row {
    /// The text (UTF-16)
    text: Vec<u16>,
    /// Whether it is libsekka's selected candidate
    selected: bool,
    /// The absolute index of the candidate, `None` for a row that is not one
    index: Option<u32>,
    /// Whether it is the page counter, drawn right-aligned and grey
    counter: bool,
    /// Whether it is a registration prompt, drawn grey
    prompt: bool,
    /// The cursor in `text` (UTF-16 units) for the word being registered,
    /// drawn as a vertical bar
    cursor: Option<u32>,
    /// The start (UTF-16 units) of the part of the word being typed or
    /// converted, which runs up to `cursor` and is underlined
    segment: Option<u32>,
    /// Whether it is a cell of the horizontal window's row, which keeps
    /// [`CELL_INSET`] of room on each side of its text
    padded: bool,
}

impl Row {
    /// A row that is not a candidate, drawn plain
    fn plain(text: &str) -> Row {
        Row {
            text: text.encode_utf16().collect(),
            selected: false,
            index: None,
            counter: false,
            prompt: false,
            cursor: None,
            segment: None,
            padded: false,
        }
    }
}

thread_local! {
    /// The popup of this thread, shown or hidden
    static POPUP: Cell<Option<HWND>> = const { Cell::new(None) };
    /// The owner the popup was created with
    static OWNER: Cell<Option<HWND>> = const { Cell::new(None) };
    /// Whether it is shown
    static SHOWN: Cell<bool> = const { Cell::new(false) };
    /// The cells it draws, line by line, left to right
    static ROWS: RefCell<Vec<Row>> = const { RefCell::new(Vec::new()) };
    /// Where the cells go, and which candidate a click hits
    static ARRANGEMENT: RefCell<Arrangement> = RefCell::new(Arrangement::default());
    /// The font it draws with
    static FONT: Cell<Option<HFONT>> = const { Cell::new(None) };
    /// What a click on a candidate does
    static ON_CLICK: RefCell<Option<ClickHandler>> = const { RefCell::new(None) };
    /// What happens when the hide timer fires
    static ON_EXPIRE: RefCell<Option<ExpireHandler>> = const { RefCell::new(None) };
}

/// Sets what a click on a candidate does, `None` for nothing
pub(crate) fn set_click_handler(handler: Option<ClickHandler>) {
    ON_CLICK.with(|h| *h.borrow_mut() = handler);
}

/// Sets what happens after the hide timer hid the popup, `None` for nothing
pub(crate) fn set_expire_handler(handler: Option<ExpireHandler>) {
    ON_EXPIRE.with(|h| *h.borrow_mut() = handler);
}

/// Hides the popup `ms` milliseconds from now, replacing an earlier
/// [`hide_after`]; [`show`] with candidates and [`hide`] cancel it
///
/// The timer runs even when nothing is drawn (an application that draws the
/// guide itself), so the expiry handler still learns when the time is up.
/// The window is created hidden, owned by `owner`, when there is none yet.
pub(crate) fn hide_after(ms: u32, owner: HWND) {
    let hwnd = match POPUP.with(Cell::get) {
        Some(hwnd) => hwnd,
        None => {
            let Some(module) = module_handle() else {
                return;
            };
            let owner = (!owner.is_invalid()).then_some(owner);
            match create(HINSTANCE(module.0), owner) {
                Some(hwnd) => hwnd,
                None => return,
            }
        }
    };
    // SAFETY: `hwnd` is this thread's live popup; the same id replaces the
    // running timer, and WM_TIMER goes to the window procedure (no TIMERPROC).
    unsafe { SetTimer(Some(hwnd), HIDE_TIMER, ms.max(1), None) };
}

/// Cancels the hide timer, if it runs
pub(crate) fn stop_timer() {
    if let Some(hwnd) = POPUP.with(Cell::get) {
        // SAFETY: `hwnd` is this thread's live popup; killing a timer that is
        // not set fails harmlessly.
        let _ = unsafe { KillTimer(Some(hwnd), HIDE_TIMER) };
    }
}

/// Shows `content` near `anchor` (the preedit, in screen coordinates), owned
/// by `owner` (the application's window), in place of what the popup shows
/// now
pub(crate) fn show(content: &Content, anchor: Rect, owner: HWND) {
    let Some(module) = module_handle() else {
        return;
    };
    let instance = HINSTANCE(module.0);
    if matches!(
        content,
        Content::Candidates(_) | Content::Registration(..) | Content::Prompted(..)
    ) {
        // The candidate window and a registration stay until they are closed.
        stop_timer();
    }
    let lines = rows(content);
    let font = font();
    let arrangement = arrange(&measure(&lines, font), SPACING);
    // The border takes one pixel on each side.
    let width = arrangement.width + 2;
    let height = arrangement.height + 2;
    ROWS.with(|r| *r.borrow_mut() = lines.into_iter().flatten().collect());
    ARRANGEMENT.with(|a| *a.borrow_mut() = arrangement);
    let (x, y) = popup_position(anchor, width, height, work_area(anchor));

    let owner = (!owner.is_invalid()).then_some(owner);
    if POPUP.with(Cell::get).is_some() && OWNER.with(Cell::get) != owner {
        // A popup owned by another window cannot move to this one.
        destroy();
    }
    let hwnd = match POPUP.with(Cell::get) {
        Some(hwnd) => hwnd,
        None => match create(instance, owner) {
            Some(hwnd) => hwnd,
            None => return,
        },
    };
    // SAFETY: `hwnd` is this thread's live popup; it is moved without
    // activation and repainted.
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
    }
    if SHOWN.with(Cell::get) {
        notify(EVENT_OBJECT_IME_CHANGE, hwnd);
    } else {
        // SAFETY: as above; showing without activation keeps the focus in
        // the application.
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        SHOWN.with(|s| s.set(true));
        notify(EVENT_OBJECT_IME_SHOW, hwnd);
    }
}

/// Hides the popup, if it shows, and cancels the hide timer
pub(crate) fn hide() {
    stop_timer();
    let Some(hwnd) = POPUP.with(Cell::get) else {
        return;
    };
    if SHOWN.with(|s| s.replace(false)) {
        // SAFETY: `hwnd` is this thread's live popup.
        let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
        notify(EVENT_OBJECT_IME_HIDE, hwnd);
    }
}

/// Closes this thread's popup and releases what it used (the text service
/// deactivates)
pub(crate) fn close() {
    hide();
    destroy();
    set_click_handler(None);
    set_expire_handler(None);
    ROWS.with(|r| r.borrow_mut().clear());
    ARRANGEMENT.with(|a| *a.borrow_mut() = Arrangement::default());
    if let Some(font) = FONT.with(Cell::take) {
        // SAFETY: the font was created by `font` and is no longer selected.
        let _ = unsafe { DeleteObject(HGDIOBJ(font.0)) };
    }
    if let Some(module) = module_handle() {
        // SAFETY: fails harmlessly while another thread's popup still uses it.
        let _ = unsafe { UnregisterClassW(CLASS_NAME, Some(HINSTANCE(module.0))) };
    }
}

/// Creates the (hidden) popup owned by `owner`
fn create(instance: HINSTANCE, owner: Option<HWND>) -> Option<HWND> {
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
    // the application's window or none. The window starts hidden.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            CLASS_NAME,
            PCWSTR::null(),
            WS_POPUP | WS_BORDER,
            0,
            0,
            1,
            1,
            owner,
            None,
            Some(instance),
            None,
        )
    }
    .ok()?;
    POPUP.with(|p| p.set(Some(hwnd)));
    OWNER.with(|o| o.set(owner));
    SHOWN.with(|s| s.set(false));
    Some(hwnd)
}

/// Destroys this thread's popup window, if any
fn destroy() {
    if let Some(hwnd) = POPUP.with(Cell::take) {
        if SHOWN.with(|s| s.replace(false)) {
            notify(EVENT_OBJECT_IME_HIDE, hwnd);
        }
        // SAFETY: `hwnd` is this thread's popup.
        let _ = unsafe { DestroyWindow(hwnd) };
    }
    OWNER.with(|o| o.set(None));
}

/// Raises the accessibility event `event` for the popup
fn notify(event: u32, hwnd: HWND) {
    // SAFETY: `hwnd` is this thread's live popup; the event carries no data.
    unsafe { NotifyWinEvent(event, hwnd, OBJID_CLIENT.0, CHILDID_SELF as i32) };
}

/// The spacing of the popup's rows and cells
const SPACING: Spacing = Spacing {
    padding: PADDING,
    row_gap: ROW_GAP,
    cell_gap: CELL_GAP,
};

/// The lines of `content`, each its cells left to right: for the candidate
/// window, each candidate after its label in the server's order, then the
/// page counter, one per line or all on one line as the page's layout says
fn rows(content: &Content) -> Vec<Vec<Row>> {
    match content {
        Content::Candidates(page) => candidate_lines(page),
        Content::Text(text) => vec![vec![Row::plain(text)]],
        Content::Registration(lines, page) => {
            let mut rows = vec![
                vec![Row {
                    prompt: true,
                    ..Row::plain(&lines.prompt)
                }],
                vec![Row {
                    cursor: Some(lines.cursor),
                    segment: Some(lines.segment),
                    ..Row::plain(&lines.word)
                }],
            ];
            if let Some(page) = page {
                rows.extend(candidate_lines(page));
            }
            rows
        }
        Content::Prompted(line, page) => {
            let mut rows = vec![vec![Row {
                prompt: true,
                ..Row::plain(line)
            }]];
            rows.extend(candidate_lines(page));
            rows
        }
    }
}

/// The lines of a candidate page, as its layout puts them
fn candidate_lines(page: &CandidatePage) -> Vec<Vec<Row>> {
    let padded = page.layout == CandidateLayout::Horizontal;
    let rows = candidate_rows(page)
        .into_iter()
        .map(|row| Row { padded, ..row })
        .collect();
    page_lines(page.layout, rows)
}

/// The cells of a candidate page: each candidate after its label in the
/// server's order, then the page counter
fn candidate_rows(page: &CandidatePage) -> Vec<Row> {
    let mut rows: Vec<Row> = page
        .candidates
        .iter()
        .enumerate()
        .map(|(position, candidate)| {
            let label = page.labels.get(position).map_or("", String::as_str);
            let position = u32::try_from(position).unwrap_or(u32::MAX);
            Row {
                selected: position == page.selected,
                index: Some(page.first_index.saturating_add(position)),
                ..Row::plain(&format!("{label}{candidate}"))
            }
        })
        .collect();
    rows.push(Row {
        counter: true,
        ..Row::plain(&format!(
            "{}/{}",
            page.page.saturating_add(1),
            page.page_count
        ))
    });
    rows
}

/// The extent of each cell's text, line by line, with the room a cell of the
/// horizontal window's row keeps around its text
fn measure(lines: &[Vec<Row>], font: Option<HFONT>) -> Vec<Vec<LayoutCell>> {
    // SAFETY: the screen DC is released below.
    let dc = unsafe { GetDC(None) };
    // SAFETY: `dc` is live; the font is selected only for the measurement and
    // the previous one restored below.
    let previous = font.map(|f| unsafe { SelectObject(dc, HGDIOBJ(f.0)) });
    let measured = lines
        .iter()
        .map(|line| {
            line.iter()
                .map(|row| {
                    let (width, height) = text_extent(dc, row);
                    let room = if row.padded { 2 * CELL_INSET } else { 0 };
                    LayoutCell {
                        width: width + room,
                        height,
                        index: row.index,
                    }
                })
                .collect()
        })
        .collect();
    // SAFETY: `dc` came from GetDC above and goes back once, with its font
    // restored.
    unsafe {
        if let Some(previous) = previous {
            SelectObject(dc, previous);
        }
        ReleaseDC(None, dc);
    }
    measured
}

/// The width and height of `row`'s text on `dc`, with room for a word's
/// cursor bar
fn text_extent(dc: HDC, row: &Row) -> (i32, i32) {
    // DT_CALCRECT does not draw, but the text must still be mutable.
    let mut text = if row.text.is_empty() {
        vec![u16::from(b' ')]
    } else {
        row.text.clone()
    };
    let mut rect = RECT::default();
    // SAFETY: `dc` is the measuring screen DC of `measure`; `text` and `rect`
    // outlive the call.
    unsafe {
        DrawTextW(
            dc,
            &mut text,
            &mut rect,
            DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
        )
    };
    // Room for the cursor bar after the last character of a word.
    let bar = if row.cursor.is_some() { 3 } else { 0 };
    (rect.right - rect.left + bar, rect.bottom - rect.top)
}

/// The work area of the monitor `anchor` is on (the nearest one)
fn work_area(anchor: Rect) -> Rect {
    let rect = RECT {
        left: anchor.left,
        top: anchor.top,
        right: anchor.right,
        bottom: anchor.bottom,
    };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `rect` and `info` (with its size set) are valid for the calls;
    // DEFAULTTONEAREST always returns a monitor.
    let found = unsafe {
        let monitor = MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info).as_bool()
    };
    if !found {
        // No monitor to tell: keep the popup where it would go.
        return Rect {
            left: i32::MIN / 2,
            top: i32::MIN / 2,
            right: i32::MAX / 2,
            bottom: i32::MAX / 2,
        };
    }
    Rect {
        left: info.rcWork.left,
        top: info.rcWork.top,
        right: info.rcWork.right,
        bottom: info.rcWork.bottom,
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

/// The absolute index of the candidate at client point (`x`, `y`), if any
fn candidate_at(x: i32, y: i32) -> Option<u32> {
    ARRANGEMENT.with(|a| a.borrow().candidate_at(x, y))
}

/// A click at client point (`x`, `y`): the handler gets the clicked
/// candidate
fn click(x: i32, y: i32) {
    let Some(index) = candidate_at(x, y) else {
        return;
    };
    // The handler is taken out of the cell first: it shows or hides this
    // popup, and may set another handler.
    let handler = ON_CLICK.with(|h| h.borrow().clone());
    if let Some(handler) = handler {
        handler(index);
    }
}

/// The hide timer fired: the popup hides, and the expiry handler learns it
///
/// Nothing else happens here: no document is written and no edit session is
/// requested.
fn expire() {
    hide();
    // The handler is taken out of the cell first, as for a click.
    let handler = ON_EXPIRE.with(|h| h.borrow().clone());
    if let Some(handler) = handler {
        handler();
    }
}

/// The popup's window procedure
extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let handled = catch_unwind(AssertUnwindSafe(|| match msg {
        WM_PAINT => {
            paint(hwnd);
            Some(LRESULT(0))
        }
        WM_MOUSEACTIVATE => Some(LRESULT(MA_NOACTIVATE as isize)),
        WM_LBUTTONDOWN => Some(LRESULT(0)),
        WM_LBUTTONUP => {
            // The x and y coordinates are the signed low and high words of
            // the lParam.
            let x = i32::from(lparam.0 as u32 as u16 as i16);
            let y = i32::from((lparam.0 as u32 >> 16) as u16 as i16);
            click(x, y);
            Some(LRESULT(0))
        }
        WM_TIMER if wparam.0 == HIDE_TIMER => {
            expire();
            Some(LRESULT(0))
        }
        WM_NCDESTROY => {
            POPUP.with(|p| {
                if p.get() == Some(hwnd) {
                    p.set(None);
                    SHOWN.with(|s| s.set(false));
                    OWNER.with(|o| o.set(None));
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

/// Draws the cells where the arrangement puts them, on the window colours,
/// the selected candidate highlighted, a prompt and the page counter grey, a
/// word's cursor as a vertical bar and the part of it being typed or
/// converted underlined
fn paint(hwnd: HWND) {
    let font = FONT.with(Cell::get);
    // The cells are copied out so no borrow is held while GDI runs.
    let rows: Vec<Row> = ROWS.with(|r| r.borrow().clone());
    let rects = ARRANGEMENT.with(|a| a.borrow().rects());
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: a WM_PAINT of `hwnd`; BeginPaint and EndPaint pair up, and the
    // font is restored before the DC goes back.
    unsafe {
        let dc = BeginPaint(hwnd, &mut paint);
        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);
        FillRect(dc, &client, GetSysColorBrush(COLOR_WINDOW));
        SetBkMode(dc, TRANSPARENT);
        let previous = font.map(|f| SelectObject(dc, HGDIOBJ(f.0)));
        for (
            Row {
                mut text,
                selected,
                counter,
                prompt,
                cursor,
                segment,
                padded,
                ..
            },
            place,
        ) in rows.into_iter().zip(rects)
        {
            let row = RECT {
                left: client.left + place.left,
                top: client.top + place.top,
                right: client.left + place.right,
                bottom: client.top + place.bottom,
            };
            let colour = if selected {
                FillRect(dc, &row, GetSysColorBrush(COLOR_HIGHLIGHT));
                COLOR_HIGHLIGHTTEXT
            } else if counter || prompt {
                COLOR_GRAYTEXT
            } else {
                COLOR_WINDOWTEXT
            };
            SetTextColor(dc, COLORREF(GetSysColor(colour)));
            let inset = if padded { CELL_INSET } else { 1 };
            let mut inner = RECT {
                left: row.left + inset,
                right: row.right - inset,
                ..row
            };
            let align = if counter {
                DT_RIGHT
            } else {
                DRAW_TEXT_FORMAT(0)
            };
            if !text.is_empty() {
                DrawTextW(
                    dc,
                    &mut text,
                    &mut inner,
                    DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | align,
                );
            }
            if let Some(cursor) = cursor {
                let units = usize::try_from(cursor)
                    .unwrap_or(usize::MAX)
                    .min(text.len());
                let mut extent = SIZE::default();
                if units > 0 {
                    let _ = GetTextExtentPoint32W(dc, &text[..units], &mut extent);
                }
                let start = segment
                    .and_then(|start| usize::try_from(start).ok())
                    .unwrap_or(units)
                    .min(units);
                if start < units {
                    let mut before = SIZE::default();
                    if start > 0 {
                        let _ = GetTextExtentPoint32W(dc, &text[..start], &mut before);
                    }
                    let underline = RECT {
                        left: (inner.left + before.cx).min(row.right - 1),
                        top: row.bottom - ROW_GAP - 1,
                        right: (inner.left + extent.cx).min(row.right - 1),
                        bottom: row.bottom - ROW_GAP,
                    };
                    FillRect(dc, &underline, GetSysColorBrush(COLOR_WINDOWTEXT));
                }
                let x = (inner.left + extent.cx).min(row.right - 1);
                let bar = RECT {
                    left: x,
                    top: row.top + ROW_GAP,
                    right: x + 1,
                    bottom: row.bottom - ROW_GAP,
                };
                FillRect(dc, &bar, GetSysColorBrush(COLOR_WINDOWTEXT));
            }
        }
        if let Some(previous) = previous {
            SelectObject(dc, previous);
        }
        let _ = EndPaint(hwnd, &paint);
    }
}
