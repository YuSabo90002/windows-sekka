// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The values of the dialog, whether they may be saved, and the result line
//!
//! The dialog shows a [`sekka_config::Settings`] in its controls and reads one
//! back from them. Whether a value is valid is `sekka_config::check`'s
//! decision (libsekka's); the dialog never saves a value it refuses.

use sekka_config::{Item, Loaded, Settings};
use std::io;
use std::path::Path;

/// The most conversion keys (`sekka_context_set_trigger_keys` takes 16)
pub const MAX_TRIGGER_KEYS: usize = 16;

/// The result line when `APPDATA` is not set, so there is no place to save
pub const NO_APPDATA_LINE: &str =
    "環境変数 APPDATA が無いので、設定（config.json）の場所が決まらず保存できません。";

/// What the selection keys may be, told when they are not saved
pub const SELECTION_KEYS_RULE: &str =
    "選択キーは英小文字・数字・記号（大文字とスペース以外）を重ねずに1〜10文字で書きます。";

/// The item's name in the dialog, followed by its name in the file
pub fn item_label(item: Item) -> String {
    let label = match item {
        Item::DictionaryPath => "辞書のパス",
        Item::UserDictionaryPath => "ユーザー辞書のパス",
        Item::TriggerKey => "変換キー",
        Item::SandS => "SandS",
        Item::StickyShiftKey => "sticky shift のキー",
        Item::HintKey => "ヒントのキー",
        Item::SelectionKeys => "選択キー",
        Item::CandidateLayout => "候補の配置",
    };
    format!("{label}（{}）", item.json_name())
}

/// The labels of `items`, joined
fn item_labels(items: &[Item]) -> String {
    items
        .iter()
        .map(|&item| item_label(item))
        .collect::<Vec<_>>()
        .join("・")
}

/// The result line when the dialog opens, after reading the settings file;
/// `None` when every item was read as it is (or the file does not exist yet)
pub fn opening_line(loaded: &Loaded) -> Option<String> {
    if loaded.unreadable {
        return Some(
            "config.json を読めなかったので、すべての項目を既定値で出しています。".to_string(),
        );
    }
    if loaded.invalid.is_empty() {
        return None;
    }
    Some(format!(
        "config.json の {} が正しくなかったので、既定値で出しています。",
        item_labels(&loaded.invalid)
    ))
}

/// The result line when the settings are not saved because of invalid items
pub fn invalid_line(items: &[Item]) -> String {
    let mut line = format!(
        "{} が正しくないので保存しませんでした。",
        item_labels(items)
    );
    if items.contains(&Item::TriggerKey) {
        line.push_str(&format!(
            "変換キーは1つ以上、{MAX_TRIGGER_KEYS}個までです。"
        ));
    }
    if items.contains(&Item::SelectionKeys) {
        line.push_str(SELECTION_KEYS_RULE);
    }
    line
}

/// The result line when writing the file failed
pub fn save_failed_line(error: &io::Error) -> String {
    format!("config.json を保存できませんでした（{error}）。")
}

/// Why the settings were not saved
#[derive(Debug)]
pub enum NotSaved {
    /// `sekka_config::check` refused these items; nothing was written
    Invalid(Vec<Item>),
    /// Writing the file failed
    Io(io::Error),
}

impl NotSaved {
    /// The result line
    pub fn line(&self) -> String {
        match self {
            NotSaved::Invalid(items) => invalid_line(items),
            NotSaved::Io(error) => save_failed_line(error),
        }
    }
}

/// Saves `settings` to `path` when `sekka_config::check` takes every item;
/// otherwise writes nothing
///
/// The file is written by `sekka_config::save` (a temporary file in the same
/// folder, then a rename), the only thing this program writes.
pub fn save(path: &Path, settings: &Settings) -> Result<(), NotSaved> {
    let invalid = sekka_config::check(settings);
    if !invalid.is_empty() {
        return Err(NotSaved::Invalid(invalid));
    }
    sekka_config::save(path, settings).map_err(NotSaved::Io)
}

/// Adds a captured conversion key to `keys`; the result line when it is not
/// added
pub fn add_trigger_key(keys: &mut Vec<String>, key: &str) -> Result<(), String> {
    if keys.iter().any(|existing| existing == key) {
        return Err(format!("{key} はもう変換キーにあります。"));
    }
    if keys.len() >= MAX_TRIGGER_KEYS {
        return Err(format!("変換キーは{MAX_TRIGGER_KEYS}個までです。"));
    }
    let candidate = Settings {
        trigger_keys: vec![key.to_string()],
        ..Settings::default()
    };
    if sekka_config::check(&candidate).contains(&Item::TriggerKey) {
        return Err(format!("{key} は変換キーにできません。"));
    }
    keys.push(key.to_string());
    Ok(())
}

/// Whether a captured key can be the sticky shift key (libsekka takes only a
/// printable symbol with no modifier); the result line when it can not
pub fn check_sticky_shift_key(key: &str) -> Result<(), String> {
    let candidate = Settings {
        sticky_shift_key: key.to_string(),
        ..Settings::default()
    };
    if sekka_config::check(&candidate).contains(&Item::StickyShiftKey) {
        return Err(format!(
            "{key} は sticky shift のキーにできません（修飾の無い記号のキーだけです）。"
        ));
    }
    Ok(())
}

/// Whether a captured key can be the hint key (libsekka takes only a
/// printable symbol with no modifier); the result line when it can not
pub fn check_hint_key(key: &str) -> Result<(), String> {
    let candidate = Settings {
        hint_key: key.to_string(),
        ..Settings::default()
    };
    if sekka_config::check(&candidate).contains(&Item::HintKey) {
        return Err(format!(
            "{key} はヒントのキーにできません（修飾の無い記号のキーだけです）。"
        ));
    }
    Ok(())
}

/// What a key shows in the dialog: the key itself, or "なし" when empty
pub fn key_display(key: &str) -> &str {
    if key.is_empty() {
        "なし"
    } else {
        key
    }
}

/// The key a displayed value stands for: "なし" is the empty key
pub fn key_from_display(text: &str) -> &str {
    if text == "なし" {
        ""
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reload::{result_line, Reload};
    use sekka_config::CandidateLayout;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A fresh folder of this test run, removed by the caller
    fn scratch(name: &str) -> PathBuf {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "sekka-settings-form-{}-{}-{name}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn form_defaults_are_fcitx5_sekkas() {
        let settings = Settings::default();
        assert_eq!(settings.dictionary_path, "");
        assert_eq!(settings.user_dictionary_path, "");
        assert_eq!(settings.trigger_keys, ["Control+j"]);
        assert!(!settings.sands);
        assert_eq!(key_display(&settings.sticky_shift_key), "なし");
        assert_eq!(key_display(&settings.hint_key), "semicolon");
        assert_eq!(settings.selection_keys, "asdfjkl");
        assert_eq!(settings.candidate_layout, CandidateLayout::Vertical);
        // A missing file opens with the defaults and nothing to tell.
        let dir = scratch("missing");
        let loaded = sekka_config::load(&dir.join("config.json"));
        assert_eq!(loaded.settings, settings);
        assert_eq!(opening_line(&loaded), None);
    }

    #[test]
    fn form_does_not_save_without_a_trigger_key() {
        let dir = scratch("empty");
        let path = dir.join("Sekka").join("config.json");
        let settings = Settings {
            trigger_keys: Vec::new(),
            ..Settings::default()
        };
        let error = save(&path, &settings).unwrap_err();
        match &error {
            NotSaved::Invalid(items) => assert_eq!(items, &[Item::TriggerKey]),
            NotSaved::Io(error) => panic!("unexpected io error {error}"),
        }
        assert!(error.line().contains("TriggerKey"), "{}", error.line());
        assert!(!path.exists());
        assert!(!dir.exists());
    }

    #[test]
    fn form_does_not_save_more_than_sixteen_trigger_keys() {
        let dir = scratch("many");
        let path = dir.join("config.json");
        let keys: Vec<String> = (1..=17).map(|n| format!("F{n}")).collect();
        let settings = Settings {
            trigger_keys: keys,
            ..Settings::default()
        };
        match save(&path, &settings) {
            Err(NotSaved::Invalid(items)) => assert_eq!(items, [Item::TriggerKey]),
            other => panic!("unexpected {other:?}"),
        }
        assert!(!path.exists());

        let mut keys: Vec<String> = (1..=16).map(|n| format!("F{n}")).collect();
        assert!(add_trigger_key(&mut keys, "F17").is_err());
        assert_eq!(keys.len(), MAX_TRIGGER_KEYS);
    }

    #[test]
    fn form_names_every_invalid_item() {
        let settings = Settings {
            trigger_keys: vec!["Ctrl+j".to_string()],
            hint_key: "Control+j".to_string(),
            ..Settings::default()
        };
        let line = save(&scratch("bad").join("config.json"), &settings)
            .unwrap_err()
            .line();
        assert!(line.contains("TriggerKey"), "{line}");
        assert!(line.contains("HintKey"), "{line}");
        assert!(!line.contains("StickyShiftKey"), "{line}");
    }

    #[test]
    fn form_does_not_save_invalid_selection_keys() {
        for keys in ["", "ASDF", "as df", "asda", "abcdefghijk", "あ"] {
            let dir = scratch("selection");
            let path = dir.join("config.json");
            let settings = Settings {
                selection_keys: keys.to_string(),
                ..Settings::default()
            };
            let error = save(&path, &settings).unwrap_err();
            match &error {
                NotSaved::Invalid(items) => assert_eq!(items, &[Item::SelectionKeys], "{keys:?}"),
                NotSaved::Io(error) => panic!("unexpected io error {error}"),
            }
            let line = error.line();
            assert!(line.contains("選択キー（SelectionKeys）"), "{line}");
            assert!(line.contains(SELECTION_KEYS_RULE), "{line}");
            assert!(!path.exists());
        }
        // Symbols are saved.
        for keys in ["asdfjkl;", "aoeuhtns", "1234567890", ";:,./"] {
            let dir = scratch("selection-ok");
            let path = dir.join("config.json");
            let settings = Settings {
                selection_keys: keys.to_string(),
                ..Settings::default()
            };
            save(&path, &settings).unwrap();
            assert_eq!(sekka_config::load(&path).settings.selection_keys, keys);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn form_saves_valid_values_and_reads_them_back() {
        let dir = scratch("save");
        let path = dir.join("Sekka").join("config.json");
        let mut keys = vec!["Control+j".to_string()];
        add_trigger_key(&mut keys, "Control+o").unwrap();
        assert!(add_trigger_key(&mut keys, "Control+o").is_err());
        check_sticky_shift_key("colon").unwrap();
        check_hint_key("").unwrap();
        assert!(check_hint_key("Control+h").is_err());
        assert!(check_sticky_shift_key("Shift+space").is_err());
        let settings = Settings {
            dictionary_path: r"C:\辞書\SKK-JISYO.L.sekkadict".to_string(),
            user_dictionary_path: String::new(),
            trigger_keys: keys,
            sands: true,
            sticky_shift_key: "colon".to_string(),
            hint_key: key_from_display("なし").to_string(),
            selection_keys: "aoeuhtns;".to_string(),
            candidate_layout: CandidateLayout::Horizontal,
        };
        save(&path, &settings).unwrap();
        let loaded = sekka_config::load(&path);
        assert_eq!(loaded.settings, settings);
        assert!(loaded.invalid.is_empty());
        assert_eq!(opening_line(&loaded), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn form_opening_line_names_the_items_put_back() {
        let dir = scratch("open");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(
            &path,
            r#"{"HintKey": "Control+x", "SelectionKeys": "QWER"}"#,
        )
        .unwrap();
        let line = opening_line(&sekka_config::load(&path)).unwrap();
        assert!(line.contains("HintKey"), "{line}");
        assert!(line.contains("SelectionKeys"), "{line}");
        std::fs::write(&path, "{").unwrap();
        let line = opening_line(&sekka_config::load(&path)).unwrap();
        assert!(line.contains("すべての項目"), "{line}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn form_result_lines_of_the_reload() {
        assert_eq!(
            result_line(&Reload::Delivered { notice: None }),
            "保存しました。次の打鍵から効きます。"
        );
        let line = result_line(&Reload::Delivered {
            notice: Some("Sekka: 辞書を開けませんでした".to_string()),
        });
        assert!(
            line.starts_with("保存しました。次の打鍵から効きます。"),
            "{line}"
        );
        assert!(line.contains("Sekka: 辞書を開けませんでした"), "{line}");
        assert_eq!(
            result_line(&Reload::NotRunning),
            "保存しました。辞書サーバが動いていないので、次に起きたときに読みます。"
        );
        let line = result_line(&Reload::Failed("応答がありません".to_string()));
        assert!(line.starts_with("保存しました。"), "{line}");
        assert!(line.contains("応答がありません"), "{line}");
        assert!(NO_APPDATA_LINE.contains("保存できません"));
        let error = io::Error::new(io::ErrorKind::PermissionDenied, "denied");
        assert!(save_failed_line(&error).contains("保存できませんでした"));
    }
}
