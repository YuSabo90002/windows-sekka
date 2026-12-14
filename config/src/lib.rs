// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! # sekka-config - the Sekka settings file for Windows
//!
//! `%APPDATA%\Sekka\config.json` holds the eight settings of fcitx5-sekka, with
//! the same names and the same defaults. The dictionary server reads it, and
//! the settings dialog checks and writes it; the TIP never reads it.
//!
//! Whether a key is accepted is libsekka's decision: key strings are read with
//! `sekka_key_from_string`, and the sticky shift key, the hint key and the
//! selection keys are tried on a throwaway libsekka context. The only libsekka calls are its C ABI.
//!
//! Nothing is written anywhere but to the settings file and its temporary file
//! in the same folder (by [`save`]).

use sekka::capi;
use serde::Serialize;
use std::ffi::{c_int, CString};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// The file name of the settings file
pub const FILE_NAME: &str = "config.json";

/// The most trigger keys libsekka takes (`sekka_context_set_trigger_keys`)
const MAX_TRIGGER_KEYS: usize = 16;

/// `%APPDATA%\Sekka\config.json`; `None` when `APPDATA` is not set
pub fn default_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("Sekka").join(FILE_NAME))
}

/// The default keys that pick a candidate in the candidate window: the home
/// row, seven candidates a page
pub const DEFAULT_SELECTION_KEYS: &str = "asdfjkl";

/// How the candidate window lays out the candidates
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CandidateLayout {
    /// One candidate a row
    #[default]
    Vertical,
    /// The candidates in one row
    Horizontal,
}

impl CandidateLayout {
    /// The value in the file
    pub fn as_str(self) -> &'static str {
        match self {
            CandidateLayout::Vertical => "Vertical",
            CandidateLayout::Horizontal => "Horizontal",
        }
    }

    fn from_json(text: &str) -> Option<CandidateLayout> {
        [CandidateLayout::Vertical, CandidateLayout::Horizontal]
            .into_iter()
            .find(|layout| layout.as_str() == text)
    }
}

/// The settings, as fcitx5-sekka has them
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// `DictionaryPath`: the master dictionary; empty takes the default place
    pub dictionary_path: String,
    /// `UserDictionaryPath`: the user dictionary; empty takes the default place
    pub user_dictionary_path: String,
    /// `TriggerKey`: the conversion keys, written the way fcitx5 writes keys
    pub trigger_keys: Vec<String>,
    /// `SandS`: Space held down is Shift
    pub sands: bool,
    /// `StickyShiftKey`: the sticky shift key; empty is none
    pub sticky_shift_key: String,
    /// `HintKey`: the hint key; empty is none
    pub hint_key: String,
    /// `SelectionKeys`: the keys that pick a candidate, in label order (1 to 10
    /// characters, each a lowercase letter, a digit or a printable ASCII symbol,
    /// without repeats; libsekka decides)
    pub selection_keys: String,
    /// `CandidateLayout`
    pub candidate_layout: CandidateLayout,
}

impl Default for Settings {
    /// fcitx5-sekka's defaults
    fn default() -> Settings {
        Settings {
            dictionary_path: String::new(),
            user_dictionary_path: String::new(),
            trigger_keys: vec!["Control+j".to_string()],
            sands: false,
            sticky_shift_key: String::new(),
            hint_key: "semicolon".to_string(),
            selection_keys: DEFAULT_SELECTION_KEYS.to_string(),
            candidate_layout: CandidateLayout::Vertical,
        }
    }
}

/// One setting
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Item {
    /// `DictionaryPath`
    DictionaryPath,
    /// `UserDictionaryPath`
    UserDictionaryPath,
    /// `TriggerKey`
    TriggerKey,
    /// `SandS`
    SandS,
    /// `StickyShiftKey`
    StickyShiftKey,
    /// `HintKey`
    HintKey,
    /// `SelectionKeys`
    SelectionKeys,
    /// `CandidateLayout`
    CandidateLayout,
}

impl Item {
    /// Every item, in order
    const ALL: [Item; 8] = [
        Item::DictionaryPath,
        Item::UserDictionaryPath,
        Item::TriggerKey,
        Item::SandS,
        Item::StickyShiftKey,
        Item::HintKey,
        Item::SelectionKeys,
        Item::CandidateLayout,
    ];

    /// The name of the item in the file (fcitx5-sekka's name)
    pub fn json_name(self) -> &'static str {
        match self {
            Item::DictionaryPath => "DictionaryPath",
            Item::UserDictionaryPath => "UserDictionaryPath",
            Item::TriggerKey => "TriggerKey",
            Item::SandS => "SandS",
            Item::StickyShiftKey => "StickyShiftKey",
            Item::HintKey => "HintKey",
            Item::SelectionKeys => "SelectionKeys",
            Item::CandidateLayout => "CandidateLayout",
        }
    }
}

/// What [`load`] read
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    /// Every invalid item already back at its default
    pub settings: Settings,
    /// The items that were present but not valid, in `Item` order
    pub invalid: Vec<Item>,
    /// The file exists but is empty or not a JSON object: every item is the default
    pub unreadable: bool,
}

impl Loaded {
    /// None when there is nothing to tell; otherwise one Japanese line that starts
    /// with "Sekka: " and names config.json and, unless unreadable, the json_name
    /// of every invalid item
    pub fn notice(&self) -> Option<String> {
        if self.unreadable {
            return Some(format!(
                "Sekka: 設定（{FILE_NAME}）を読めないので、すべて既定値を使っています"
            ));
        }
        if self.invalid.is_empty() {
            return None;
        }
        let names = self
            .invalid
            .iter()
            .map(|item| item.json_name())
            .collect::<Vec<_>>()
            .join("・");
        Some(format!(
            "Sekka: 設定（{FILE_NAME}）の {names} が正しくないので既定値を使っています"
        ))
    }
}

/// Reads the settings file at `path`
///
/// A missing file gives the defaults with nothing to tell. An empty file, or
/// one that is not a JSON object, gives the defaults and is `unreadable`. A
/// missing item takes its default; an item that is present but not valid takes
/// its default and is listed in `invalid`. Unknown names are ignored. Paths are
/// not opened here.
pub fn load(path: &Path) -> Loaded {
    let bytes = match retry_denied(|| fs::read(path)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Loaded {
                settings: Settings::default(),
                invalid: Vec::new(),
                unreadable: false,
            };
        }
        Err(_) => return unreadable(),
    };
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let Ok(serde_json::Value::Object(object)) = serde_json::from_slice(text) else {
        return unreadable();
    };

    let mut settings = Settings::default();
    let mut invalid = Vec::new();
    for item in Item::ALL {
        let Some(value) = object.get(item.json_name()) else {
            continue;
        };
        if !read_item(&mut settings, item, value) {
            invalid.push(item);
        }
    }
    Loaded {
        settings,
        invalid,
        unreadable: false,
    }
}

/// Every item at its default, unreadable
fn unreadable() -> Loaded {
    Loaded {
        settings: Settings::default(),
        invalid: Vec::new(),
        unreadable: true,
    }
}

/// Sets `item` of `settings` from `value` when it is valid; false (and
/// `settings` untouched) when it is not
fn read_item(settings: &mut Settings, item: Item, value: &serde_json::Value) -> bool {
    use serde_json::Value;
    match (item, value) {
        (Item::DictionaryPath, Value::String(path)) => {
            settings.dictionary_path = path.clone();
            true
        }
        (Item::UserDictionaryPath, Value::String(path)) => {
            settings.user_dictionary_path = path.clone();
            true
        }
        (Item::TriggerKey, Value::Array(keys)) => {
            let keys = keys
                .iter()
                .map(|key| key.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>();
            match keys {
                Some(keys) if trigger_keys_valid(&keys) => {
                    settings.trigger_keys = keys;
                    true
                }
                _ => false,
            }
        }
        (Item::SandS, Value::Bool(sands)) => {
            settings.sands = *sands;
            true
        }
        (Item::StickyShiftKey, Value::String(key)) if sticky_key_valid(key) => {
            settings.sticky_shift_key = key.clone();
            true
        }
        (Item::HintKey, Value::String(key)) if hint_key_valid(key) => {
            settings.hint_key = key.clone();
            true
        }
        (Item::SelectionKeys, Value::String(keys)) if selection_keys_valid(keys) => {
            settings.selection_keys = keys.clone();
            true
        }
        (Item::CandidateLayout, Value::String(text)) => match CandidateLayout::from_json(text) {
            Some(layout) => {
                settings.candidate_layout = layout;
                true
            }
            None => false,
        },
        _ => false,
    }
}

/// sekka_key_from_string: (keysym, modifiers); (0, 0) for ""; None when unreadable
pub fn parse_key(text: &str) -> Option<(u32, u32)> {
    let text = CString::new(text).ok()?;
    let mut keysym = 0u32;
    let mut modifiers = 0u32;
    // SAFETY: `text` is NUL-terminated and both outputs point to live locals,
    // all of which outlive the call.
    let read = unsafe { capi::sekka_key_from_string(text.as_ptr(), &mut keysym, &mut modifiers) };
    (read == 1).then_some((keysym, modifiers))
}

/// The items libsekka does not accept, in `Item` order (the same rules as `load`)
pub fn check(settings: &Settings) -> Vec<Item> {
    let mut invalid = Vec::new();
    if !trigger_keys_valid(&settings.trigger_keys) {
        invalid.push(Item::TriggerKey);
    }
    if !sticky_key_valid(&settings.sticky_shift_key) {
        invalid.push(Item::StickyShiftKey);
    }
    if !hint_key_valid(&settings.hint_key) {
        invalid.push(Item::HintKey);
    }
    if !selection_keys_valid(&settings.selection_keys) {
        invalid.push(Item::SelectionKeys);
    }
    invalid
}

/// 1 to 16 keys, each one that can be read (the empty string is no key)
fn trigger_keys_valid(keys: &[String]) -> bool {
    (1..=MAX_TRIGGER_KEYS).contains(&keys.len())
        && keys
            .iter()
            .all(|key| !key.is_empty() && parse_key(key).is_some())
}

/// Empty (no sticky shift), or a key libsekka takes as the sticky shift key
fn sticky_key_valid(key: &str) -> bool {
    accepted_by_libsekka(key, |ctx, keysym, modifiers| {
        // SAFETY: `ctx` is the live throwaway context of `accepted_by_libsekka`.
        unsafe { capi::sekka_context_set_sticky_key(ctx, keysym, modifiers) }
    })
}

/// Empty (no hint key), or a key libsekka takes as the hint key
fn hint_key_valid(key: &str) -> bool {
    accepted_by_libsekka(key, |ctx, keysym, modifiers| {
        // SAFETY: `ctx` is the live throwaway context of `accepted_by_libsekka`.
        unsafe { capi::sekka_context_set_hint_key_with_modifiers(ctx, keysym, modifiers) }
    })
}

/// Whether libsekka takes `keys` as the selection keys
/// (`sekka_context_set_selection_keys_v2`, tried on a throwaway context)
pub fn selection_keys_valid(keys: &str) -> bool {
    let Ok(keys) = CString::new(keys) else {
        return false;
    };
    let ctx = capi::sekka_context_new();
    if ctx.is_null() {
        return false;
    }
    // SAFETY: `ctx` is a live context from `sekka_context_new` and `keys` is
    // NUL-terminated; both outlive the call.
    let accepted = unsafe { capi::sekka_context_set_selection_keys_v2(ctx, keys.as_ptr()) } == 1;
    // SAFETY: `ctx` came from `sekka_context_new` and is freed only here.
    unsafe { capi::sekka_context_free(ctx) };
    accepted
}

/// Whether `key` is empty, or can be read and `apply` (a libsekka setter tried
/// on a throwaway context) returns 1 for it
fn accepted_by_libsekka(
    key: &str,
    apply: impl FnOnce(*mut capi::SekkaContextFfi, u32, u32) -> c_int,
) -> bool {
    if key.is_empty() {
        return true;
    }
    let Some((keysym, modifiers)) = parse_key(key) else {
        return false;
    };
    let ctx = capi::sekka_context_new();
    if ctx.is_null() {
        return false;
    }
    let accepted = apply(ctx, keysym, modifiers) == 1;
    // SAFETY: `ctx` came from `sekka_context_new` and is freed only here.
    unsafe { capi::sekka_context_free(ctx) };
    accepted
}

/// The file's form of [`Settings`], in fcitx5-sekka's order
#[derive(Serialize)]
struct SettingsFile<'a> {
    #[serde(rename = "DictionaryPath")]
    dictionary_path: &'a str,
    #[serde(rename = "UserDictionaryPath")]
    user_dictionary_path: &'a str,
    #[serde(rename = "TriggerKey")]
    trigger_key: &'a [String],
    #[serde(rename = "SandS")]
    sands: bool,
    #[serde(rename = "StickyShiftKey")]
    sticky_shift_key: &'a str,
    #[serde(rename = "HintKey")]
    hint_key: &'a str,
    #[serde(rename = "SelectionKeys")]
    selection_keys: &'a str,
    #[serde(rename = "CandidateLayout")]
    candidate_layout: &'static str,
}

/// The settings as the file holds them: a JSON object of the eight names
pub fn to_json(settings: &Settings) -> String {
    let file = SettingsFile {
        dictionary_path: &settings.dictionary_path,
        user_dictionary_path: &settings.user_dictionary_path,
        trigger_key: &settings.trigger_keys,
        sands: settings.sands,
        sticky_shift_key: &settings.sticky_shift_key,
        hint_key: &settings.hint_key,
        selection_keys: &settings.selection_keys,
        candidate_layout: settings.candidate_layout.as_str(),
    };
    let mut json = serde_json::to_string_pretty(&file).unwrap_or_else(|_| "{}".to_string());
    json.push('\n');
    json
}

/// Makes the temporary file names of one process distinct
static NEXT_TEMPORARY: AtomicU64 = AtomicU64::new(0);

/// Creates the folder, writes a temporary file in it, then replaces `path`
///
/// A reader sees the whole file before or after the save, never a part of it;
/// of two saves, the later one wins. No temporary file is left behind on failure.
pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    let folder = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    fs::create_dir_all(folder)?;
    let temporary = folder.join(format!(
        ".{FILE_NAME}.{}.{}.tmp",
        std::process::id(),
        NEXT_TEMPORARY.fetch_add(1, Ordering::Relaxed)
    ));
    let written = write_whole(&temporary, to_json(settings).as_bytes())
        .and_then(|()| retry_denied(|| fs::rename(&temporary, path)));
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

/// Writes `bytes` to a new file at `path` and flushes it to the disk
fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Runs `op` again for a short while when Windows refuses it because another
/// reader or writer of the same file is between its steps
fn retry_denied<T>(mut op: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    const TRIES: u32 = 50;
    let mut tries = 1;
    loop {
        match op() {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied && tries < TRIES => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(10));
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_fcitx5_sekkas() {
        let settings = Settings::default();
        assert_eq!(settings.trigger_keys, ["Control+j"]);
        assert_eq!(settings.hint_key, "semicolon");
        assert!(check(&settings).is_empty());
    }

    #[test]
    fn json_names_follow_the_item_order() {
        let names = Item::ALL.map(Item::json_name);
        assert_eq!(names[0], "DictionaryPath");
        assert_eq!(names[7], "CandidateLayout");
        let mut sorted = Item::ALL;
        sorted.sort();
        assert_eq!(sorted, Item::ALL);
    }
}
