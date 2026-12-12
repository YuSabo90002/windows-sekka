// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Collecting one key event as the server needs it
//!
//! Only collection happens here: the virtual key, the scan code, the
//! modifiers and the characters `ToUnicodeEx` gives. Which keysym the key is
//! decides the server (libsekka's `sekka_keysym_from_windows_key`).

use crate::key_event::{self, Layer};
use crate::modifiers::{key_states, MODIFIER_KEYS};
use sekka_protocol::KeyInput;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayout, GetKeyboardState, ToUnicodeEx,
};

/// `ToUnicodeEx`'s flag that keeps the keyboard state (dead keys) unchanged
const DO_NOT_CHANGE_KEYBOARD_STATE: u32 = 1 << 2;

/// The key event of a TSF key sink callback
///
/// The assembly (and the scan code the characters are asked with: the same
/// for a release as for its press) is [`key_event::key_input`]'s; only the
/// keyboard state and `ToUnicodeEx` are read here.
pub(crate) fn collect(wparam: WPARAM, lparam: LPARAM, is_release: bool) -> KeyInput {
    // Each modifier is read with GetKeyState first: inside the key sink the
    // array of GetKeyboardState may not know yet that Ctrl is held, and
    // GetKeyState also brings this thread's keyboard state up to date.
    let held = MODIFIER_KEYS.map(|key| {
        // SAFETY: a pure query of this thread's key state; no buffer.
        let state = unsafe { GetKeyState(i32::from(key)) };
        (key, state < 0)
    });
    let mut base = [0u8; 256];
    // SAFETY: `base` is the 256-byte buffer GetKeyboardState fills. On
    // failure it stays all up; the modifiers still come from GetKeyState.
    let _ = unsafe { GetKeyboardState(&mut base) };
    let states = key_states(&base, |key| {
        held.iter().any(|&(held_key, down)| held_key == key && down)
    });

    key_event::key_input(
        wparam.0,
        lparam.0 as usize,
        is_release,
        states.modifiers,
        |vk, scan, layer| match layer {
            Layer::Held => to_char(vk, scan, &states.state),
            Layer::Plain => to_char(vk, scan, &states.plain),
        },
    )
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
