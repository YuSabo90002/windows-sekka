// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading, checking and writing the settings file, on every OS
//!
//! `e13_`: a missing, empty or broken file and invalid items; `e14_`: a BOM,
//! paths with Japanese and spaces, unknown names; `e15_`: saving through a
//! temporary file, so a reader sees a whole file before or after a save.

use sekka_config::{
    check, load, parse_key, save, selection_keys_valid, to_json, CandidateLayout, Item, Loaded,
    Settings, DEFAULT_SELECTION_KEYS, FILE_NAME,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// A scratch folder of one test, removed on drop
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("sekka-config-test-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn file(&self) -> PathBuf {
        self.0.join(FILE_NAME)
    }

    /// Writes `bytes` as the settings file and loads it
    fn load_bytes(&self, bytes: &[u8]) -> Loaded {
        std::fs::write(self.file(), bytes).unwrap();
        load(&self.file())
    }

    fn load_text(&self, text: &str) -> Loaded {
        self.load_bytes(text.as_bytes())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The names of the files in `dir`
fn files_in(dir: &Path) -> Vec<String> {
    let mut names = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    names.sort();
    names
}

/// Checks that only `item` went back to its default and is told
fn assert_only_invalid(loaded: &Loaded, item: Item, what: &str) {
    assert!(!loaded.unreadable, "{what}: {loaded:?}");
    assert_eq!(loaded.invalid, [item], "{what}");
    assert_eq!(loaded.settings, Settings::default(), "{what}");
    let notice = loaded.notice().expect("an invalid item is told");
    assert!(notice.starts_with("Sekka: "), "{notice}");
    assert!(notice.contains(FILE_NAME), "{notice}");
    assert!(notice.contains(item.json_name()), "{what}: {notice}");
    assert!(!notice.contains('\n'), "{notice}");
}

#[test]
fn e13_a_missing_file_gives_the_defaults_untold() {
    let scratch = Scratch::new("e13-missing");
    let loaded = load(&scratch.file());
    assert_eq!(loaded.settings, Settings::default());
    assert!(loaded.invalid.is_empty());
    assert!(!loaded.unreadable);
    assert_eq!(loaded.notice(), None);
}

#[test]
fn e13_an_empty_or_broken_file_is_unreadable_and_told() {
    let scratch = Scratch::new("e13-broken");
    for text in ["", "{", "[]", "\"x\"", "null", "{\"SandS\": tru"] {
        let loaded = scratch.load_text(text);
        assert!(loaded.unreadable, "{text:?}: {loaded:?}");
        assert_eq!(loaded.settings, Settings::default(), "{text:?}");
        assert!(loaded.invalid.is_empty(), "{text:?}");
        let notice = loaded.notice().expect("an unreadable file is told");
        assert!(notice.starts_with("Sekka: "), "{notice}");
        assert!(notice.contains(FILE_NAME), "{notice}");
        assert!(!notice.contains('\n'), "{notice}");
    }
}

#[test]
fn e13_a_missing_item_takes_its_default_untold() {
    let scratch = Scratch::new("e13-partial");
    let loaded = scratch.load_text(r#"{"SandS": true}"#);
    assert_eq!(
        loaded.settings,
        Settings {
            sands: true,
            ..Settings::default()
        }
    );
    assert!(loaded.invalid.is_empty());
    assert!(!loaded.unreadable);
    assert_eq!(loaded.notice(), None);
    assert_eq!(scratch.load_text("{}").settings, Settings::default());
}

#[test]
fn e13_an_invalid_item_alone_takes_its_default_and_is_told() {
    let scratch = Scratch::new("e13-invalid");
    let seventeen = vec!["Control+j"; 17];
    let cases: Vec<(String, Item)> = vec![
        (r#"{"TriggerKey": []}"#.to_string(), Item::TriggerKey),
        (
            r#"{"TriggerKey": ["Control+"]}"#.to_string(),
            Item::TriggerKey,
        ),
        (r#"{"TriggerKey": [""]}"#.to_string(), Item::TriggerKey),
        (
            r#"{"TriggerKey": "Control+j"}"#.to_string(),
            Item::TriggerKey,
        ),
        (r#"{"TriggerKey": [1]}"#.to_string(), Item::TriggerKey),
        (
            format!(
                r#"{{"TriggerKey": {}}}"#,
                serde_json::to_string(&seventeen).unwrap()
            ),
            Item::TriggerKey,
        ),
        (r#"{"HintKey": "Ctrl+;"}"#.to_string(), Item::HintKey),
        (
            r#"{"HintKey": "Control+semicolon"}"#.to_string(),
            Item::HintKey,
        ),
        (r#"{"HintKey": "a"}"#.to_string(), Item::HintKey),
        (
            r#"{"StickyShiftKey": "a"}"#.to_string(),
            Item::StickyShiftKey,
        ),
        (
            r#"{"StickyShiftKey": "nonsense"}"#.to_string(),
            Item::StickyShiftKey,
        ),
        (
            r#"{"SelectionKeys": "QWERTY"}"#.to_string(),
            Item::SelectionKeys,
        ),
        (
            r#"{"SelectionKeys": "as df"}"#.to_string(),
            Item::SelectionKeys,
        ),
        (
            r#"{"SelectionKeys": "asda"}"#.to_string(),
            Item::SelectionKeys,
        ),
        (
            r#"{"SelectionKeys": "abcdefghijk"}"#.to_string(),
            Item::SelectionKeys,
        ),
        (r#"{"SelectionKeys": ""}"#.to_string(), Item::SelectionKeys),
        (
            r#"{"SelectionKeys": "あい"}"#.to_string(),
            Item::SelectionKeys,
        ),
        (r#"{"SelectionKeys": 7}"#.to_string(), Item::SelectionKeys),
        (
            r#"{"CandidateLayout": "Diagonal"}"#.to_string(),
            Item::CandidateLayout,
        ),
        (r#"{"SandS": "yes"}"#.to_string(), Item::SandS),
        (r#"{"DictionaryPath": 3}"#.to_string(), Item::DictionaryPath),
        (
            r#"{"UserDictionaryPath": null}"#.to_string(),
            Item::UserDictionaryPath,
        ),
    ];
    for (text, item) in cases {
        assert_only_invalid(&scratch.load_text(&text), item, &text);
    }

    // Several invalid items: each named, in item order; the valid ones stay.
    let loaded = scratch.load_text(
        r#"{"HintKey": "Ctrl+;", "SandS": true, "TriggerKey": [], "SelectionKeys": "1234567890"}"#,
    );
    assert_eq!(loaded.invalid, [Item::TriggerKey, Item::HintKey]);
    assert!(loaded.settings.sands);
    assert_eq!(loaded.settings.selection_keys, "1234567890");
    assert_eq!(loaded.settings.trigger_keys, ["Control+j"]);
    assert_eq!(loaded.settings.hint_key, "semicolon");
    let notice = loaded.notice().unwrap();
    assert!(
        notice.contains("TriggerKey") && notice.contains("HintKey"),
        "{notice}"
    );
}

#[test]
fn e13_empty_sticky_and_hint_keys_are_valid() {
    let scratch = Scratch::new("e13-empty-keys");
    let loaded = scratch.load_text(r#"{"StickyShiftKey": "", "HintKey": ""}"#);
    assert!(loaded.invalid.is_empty(), "{loaded:?}");
    assert_eq!(loaded.settings.hint_key, "");
    // The same key for sticky shift and hints is not invalid: libsekka lets
    // sticky shift keep it.
    let loaded = scratch.load_text(r#"{"StickyShiftKey": "semicolon", "HintKey": ";"}"#);
    assert!(loaded.invalid.is_empty(), "{loaded:?}");
    assert_eq!(loaded.settings.sticky_shift_key, "semicolon");
}

#[test]
fn e14_a_file_with_a_bom_is_read() {
    let scratch = Scratch::new("e14-bom");
    let loaded =
        scratch.load_bytes(b"\xEF\xBB\xBF{\"SandS\": true, \"CandidateLayout\": \"Horizontal\"}");
    assert!(!loaded.unreadable, "{loaded:?}");
    assert!(loaded.invalid.is_empty());
    assert!(loaded.settings.sands);
    assert_eq!(
        loaded.settings.candidate_layout,
        CandidateLayout::Horizontal
    );
}

#[test]
fn e14_paths_with_japanese_and_spaces_are_kept_as_they_are() {
    let scratch = Scratch::new("e14-paths");
    let master = r"C:\Users\ゆうた\My Dictionaries\マスター 辞書.db";
    let user = r"D:\辞書 置き場\user dict.db";
    let text = serde_json::json!({ "DictionaryPath": master, "UserDictionaryPath": user });
    let loaded = scratch.load_text(&text.to_string());
    assert!(loaded.invalid.is_empty(), "{loaded:?}");
    assert_eq!(loaded.settings.dictionary_path, master);
    assert_eq!(loaded.settings.user_dictionary_path, user);
}

#[test]
fn e14_unknown_names_are_ignored_untold() {
    let scratch = Scratch::new("e14-unknown");
    let loaded = scratch.load_text(r#"{"Theme": "dark", "sands": true, "SandS": true}"#);
    assert!(loaded.invalid.is_empty());
    assert!(!loaded.unreadable);
    assert_eq!(loaded.notice(), None);
    assert!(loaded.settings.sands);
}

/// Settings that differ from the defaults in every item
fn every_item_changed() -> Settings {
    Settings {
        dictionary_path: r"C:\辞書\master dict.db".to_string(),
        user_dictionary_path: r"C:\辞書\user.db".to_string(),
        trigger_keys: vec!["Control+o".to_string(), "Shift+space".to_string()],
        sands: true,
        sticky_shift_key: "semicolon".to_string(),
        hint_key: String::new(),
        selection_keys: "aoeuhtns;".to_string(),
        candidate_layout: CandidateLayout::Horizontal,
    }
}

#[test]
fn e15_a_save_leaves_no_temporary_file_and_loads_back() {
    let scratch = Scratch::new("e15-save");
    let settings = every_item_changed();
    save(&scratch.file(), &settings).unwrap();
    assert_eq!(files_in(&scratch.0), [FILE_NAME]);
    let loaded = load(&scratch.file());
    assert_eq!(loaded.settings, settings);
    assert!(loaded.invalid.is_empty() && !loaded.unreadable);
}

#[test]
fn e15_a_save_creates_the_folder() {
    let scratch = Scratch::new("e15-folder");
    let path = scratch.0.join("Sekka").join(FILE_NAME);
    save(&path, &Settings::default()).unwrap();
    assert_eq!(load(&path).settings, Settings::default());
    assert_eq!(files_in(&scratch.0.join("Sekka")), [FILE_NAME]);
}

#[test]
fn e15_the_later_save_wins() {
    let scratch = Scratch::new("e15-later");
    save(&scratch.file(), &every_item_changed()).unwrap();
    let later = Settings {
        sands: false,
        ..every_item_changed()
    };
    save(&scratch.file(), &later).unwrap();
    assert_eq!(load(&scratch.file()).settings, later);
    assert_eq!(files_in(&scratch.0), [FILE_NAME]);
}

#[test]
fn e15_a_reader_sees_a_whole_file_while_another_thread_saves() {
    let scratch = Scratch::new("e15-race");
    let path = scratch.file();
    let first = Settings::default();
    let second = every_item_changed();
    save(&path, &first).unwrap();

    let stop = Arc::new(AtomicBool::new(false));
    let writer = {
        let (path, first, second, stop) =
            (path.clone(), first.clone(), second.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut n = 0u32;
            while !stop.load(Ordering::Relaxed) {
                let settings = if n % 2 == 0 { &second } else { &first };
                save(&path, settings).expect("a save while another reads");
                n += 1;
            }
        })
    };
    for _ in 0..300 {
        let loaded = load(&path);
        assert!(!loaded.unreadable, "a part of a file was read");
        assert!(loaded.invalid.is_empty(), "{loaded:?}");
        assert!(
            loaded.settings == first || loaded.settings == second,
            "{loaded:?}"
        );
    }
    stop.store(true, Ordering::Relaxed);
    writer.join().unwrap();
    assert_eq!(files_in(&scratch.0), [FILE_NAME]);
}

#[test]
fn check_matches_load() {
    let scratch = Scratch::new("check");
    let cases = [
        r#"{"TriggerKey": []}"#,
        r#"{"TriggerKey": ["Control+", "Control+j"]}"#,
        r#"{"HintKey": "Ctrl+;"}"#,
        r#"{"StickyShiftKey": "a"}"#,
        r#"{"StickyShiftKey": "Shift+semicolon", "HintKey": "Alt+comma"}"#,
        r#"{"TriggerKey": ["Control+o", "Shift+space"], "StickyShiftKey": "semicolon"}"#,
        r#"{"SelectionKeys": "ASDF"}"#,
        r#"{"SelectionKeys": "asdfjkl;", "HintKey": "Ctrl+;"}"#,
    ];
    for text in cases {
        let loaded = scratch.load_text(text);
        // The same values, unchecked, as `Settings` holds them
        let object: serde_json::Value = serde_json::from_str(text).unwrap();
        let mut raw = Settings::default();
        if let Some(keys) = object.get("TriggerKey") {
            raw.trigger_keys = serde_json::from_value(keys.clone()).unwrap();
        }
        if let Some(key) = object.get("StickyShiftKey") {
            raw.sticky_shift_key = key.as_str().unwrap().to_string();
        }
        if let Some(key) = object.get("HintKey") {
            raw.hint_key = key.as_str().unwrap().to_string();
        }
        if let Some(keys) = object.get("SelectionKeys") {
            raw.selection_keys = keys.as_str().unwrap().to_string();
        }
        assert_eq!(check(&raw), loaded.invalid, "{text}");
    }
    assert!(check(&Settings::default()).is_empty());
    assert!(check(&every_item_changed()).is_empty());
    let too_many = Settings {
        trigger_keys: vec!["Control+j".to_string(); 17],
        ..Settings::default()
    };
    assert_eq!(check(&too_many), [Item::TriggerKey]);
}

#[test]
fn check_to_json_writes_the_eight_names() {
    let json = to_json(&Settings::default());
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    let expected = serde_json::json!({
        "DictionaryPath": "",
        "UserDictionaryPath": "",
        "TriggerKey": ["Control+j"],
        "SandS": false,
        "StickyShiftKey": "",
        "HintKey": "semicolon",
        "SelectionKeys": "asdfjkl",
        "CandidateLayout": "Vertical"
    });
    assert_eq!(value, expected);
    let changed: serde_json::Value = serde_json::from_str(&to_json(&every_item_changed())).unwrap();
    assert_eq!(changed["SelectionKeys"], "aoeuhtns;");
    assert_eq!(changed["CandidateLayout"], "Horizontal");
    assert_eq!(
        changed["TriggerKey"],
        serde_json::json!(["Control+o", "Shift+space"])
    );
    // The order of fcitx5-sekka's settings
    let names = [
        "DictionaryPath",
        "UserDictionaryPath",
        "TriggerKey",
        "SandS",
        "StickyShiftKey",
        "HintKey",
        "SelectionKeys",
        "CandidateLayout",
    ];
    let positions = names.map(|name| json.find(&format!("\"{name}\"")).unwrap());
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{json}");
}

#[test]
fn check_parse_key_reads_fcitx5_key_strings() {
    assert_eq!(parse_key("Control+j"), Some(('j' as u32, 0x4)));
    assert_eq!(parse_key("semicolon"), Some((0x3B, 0)));
    assert_eq!(parse_key(";"), Some((0x3B, 0)));
    assert_eq!(parse_key("Shift+space"), Some((0x20, 0x1)));
    assert_eq!(parse_key(""), Some((0, 0)));
    assert_eq!(parse_key("Ctrl+;"), None);
    assert_eq!(parse_key("Control+"), None);
    assert_eq!(parse_key("a\0b"), None);
}

#[test]
fn e13_selection_keys_are_a_string_with_symbols() {
    let scratch = Scratch::new("e13-selection-keys");
    for keys in [
        "asdfjkl",
        "1234567890",
        "aoeuhtns",
        "asdfjkl;",
        ";:,./",
        "qwerty",
    ] {
        let text = serde_json::json!({ "SelectionKeys": keys }).to_string();
        let loaded = scratch.load_text(&text);
        assert!(loaded.invalid.is_empty(), "{keys}: {loaded:?}");
        assert_eq!(loaded.settings.selection_keys, keys);
        assert!(selection_keys_valid(keys), "{keys}");
        // Written back as the same string
        let written: serde_json::Value = serde_json::from_str(&to_json(&loaded.settings)).unwrap();
        assert_eq!(written["SelectionKeys"], keys);
    }
    // An invalid value takes the default and is told.
    let loaded = scratch.load_text(r#"{"SelectionKeys": "ASDF"}"#);
    assert_eq!(loaded.invalid, [Item::SelectionKeys]);
    assert_eq!(loaded.settings.selection_keys, DEFAULT_SELECTION_KEYS);
    assert_eq!(DEFAULT_SELECTION_KEYS, "asdfjkl");
    let notice = loaded.notice().unwrap();
    assert!(notice.contains("SelectionKeys"), "{notice}");
    for keys in ["", "ASDF", "as df", "asda", "abcdefghijk", "あ", "a\0"] {
        assert!(!selection_keys_valid(keys), "{keys:?}");
    }
}
