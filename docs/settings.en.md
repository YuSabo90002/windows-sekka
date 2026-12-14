# Configuring windows-sekka

[日本語版 / Japanese version](settings.md)

The settings of Sekka for Windows are stored in the settings file `%APPDATA%\Sekka\config.json`.
Edit them with the settings dialog `sekka-settings.exe`, or write the file by hand. The items are
the same eight as in fcitx5-sekka, with the same names and defaults.

Only the dictionary server (`sekka-server.exe`) reads the settings file; the TIP
(`sekka_tip.dll`) does not. The TIP receives the candidate layout and the like in the server's
responses. The dialog and the server do not write the setting values to logs, to other files or
to the network (the dialog writes only `config.json` and its temporary file).

Open the settings dialog with "Sekka の設定" in the Start menu, change the items and click "保存"
(Save). After saving, the change takes effect from the next keystroke, even in applications that
are already open (the selection keys and the candidate layout from the next candidate window).

## Items and defaults

| Item (name in the file) | Meaning | Default |
|---|---|---|
| Dictionary path (`DictionaryPath`) | the master dictionary file | empty (`master-dict.db` in the folder of `sekka-server.exe`) |
| User dictionary path (`UserDictionaryPath`) | the user dictionary file | empty (`%APPDATA%\Sekka\user-dict.db`) |
| Conversion keys (`TriggerKey`) | the list of keys that convert (1 to 16; any of them converts) | `["Control+j"]` |
| SandS (`SandS`) | while Space is held, it acts as Shift | `false` (off) |
| Sticky shift key (`StickyShiftKey`) | the one letter after this key is uppercase | empty (sticky shift off) |
| Hint key (`HintKey`) | the key that narrows the candidates with another reading | `semicolon` (`;`) |
| Selection keys (`SelectionKeys`) | the keys that choose a candidate in the candidate window (the order is the label order, the number of characters the page size) | `asdfjkl` (7 per page). Any string of 1 to 10 lowercase letters, digits or symbols can be written (for example `1234567890`, `aoeuhtns`, `asdfjkl;`) |
| Candidate layout (`CandidateLayout`) | the arrangement of the candidate window | `Vertical`. `Horizontal` can also be chosen |

SandS, sticky shift, the hint key, the selection keys and the candidate layout behave as in
fcitx5-sekka. For details, see these sections of fcitx5-sekka's docs/usage.en.md and
docs/settings.en.md:

- [SandS and sticky shift](https://github.com/YuSabo90002/fcitx5-sekka/blob/master/docs/usage.en.md#sands-and-sticky-shift)
- [Narrowing the candidates with a hint](https://github.com/YuSabo90002/fcitx5-sekka/blob/master/docs/usage.en.md#narrowing-the-candidates-with-a-hint)
- [Configuration](https://github.com/YuSabo90002/fcitx5-sekka/blob/master/docs/settings.en.md#configuration)

On Windows, these points differ:

- When Space alone is pressed and released with SandS, the space goes in as committed text (a TSF
  IME cannot send a key press it has taken back to the application later). Even when Space is
  held down, there is one space.
- Even with the horizontal candidate layout (`Horizontal`), a candidate can be chosen by clicking
  it. Clicking between candidates or on the page indicator chooses nothing.
- When the hint key is empty, narrowing with a hint does not work (empty is a valid value, and no
  notice appears).

## The settings dialog (`sekka-settings.exe`)

### Starting it

`sekka-settings.exe` is in the artifact `windows-sekka-x64` of a GitHub Actions run. Put it in the
same folder as `sekka-server.exe` (for example `C:\Program Files\Sekka\`) and start it directly by
double-clicking it in Explorer. No registration is needed. The window title is "Sekka の設定".
When Sekka is installed with setup.exe (M027), it opens from "Sekka の設定" in the Start menu (the
executable behind it is `C:\Program Files\Sekka\sekka-settings.exe`). Where to put it and the
order of replacing it are in the manual check procedure ([manual-check.md](manual-check.md),
preparation 10 and 11; in Japanese).

When it opens, it reads `config.json` and shows each item. If the file does not exist, it shows
the defaults. If the file has an invalid item, it shows that item with its default, and the
result line says, for example, "config.json の ヒントのキー（HintKey） が正しくなかったので、
既定値で出しています。" (the hint key (HintKey) in config.json was invalid, so the default is
shown).

### Editing each item

- **Dictionary path, user dictionary path**: write a path. Empty means the default location (the
  table above).
- **Conversion keys**: click "キーを押して追加" (press a key to add), then press the key you want as
  a conversion key; it is added to the list. Select a key in the list and click "削除" (delete) to
  remove it. 1 to 16 keys. The same key cannot be in the list twice.
- **SandS**: check it to turn it on.
- **Sticky shift key, hint key**: click "キーを押して設定" (press a key to set), then press the key.
  "消す" (clear) sets it back to empty (shown as `なし`, none). Both accept only a symbol key
  without modifiers (letters, digits, Space, `Control+h` and so on are not accepted, and the
  result line gives the reason).
- **Selection keys**: write a string in the one-line box: 1 to 10 characters without repeats,
  each a lowercase letter, a digit or a symbol (not an uppercase letter or a space), for example
  `asdfjkl`, `1234567890`, `aoeuhtns`, `asdfjkl;`. An invalid value is not saved, and the result
  line says why.
- **Candidate layout**: choose vertical or horizontal.

### Capturing a key with "キーを押して設定"

- The key pressed after clicking the button goes in under its name in the fcitx5 notation ("How
  to write keys" below). Ctrl-O becomes `Control+o`, and `;` becomes `semicolon`.
- While Shift, Ctrl or Alt alone is held, the dialog keeps waiting; the key pressed together with
  the modifiers decides.
- Shift that is part of the character is not in the name (on the US layout, Shift+`;` is `colon`
  and Shift+`1` is `exclam`). When only Shift is applied to a letter, it is the uppercase letter
  (Shift+`a` is `A`).
- To stop, click somewhere else in the dialog. Esc is also captured as a key, so Esc does not
  stop it.
- Keys that the OS (Windows) takes first are not accepted: combinations with the Windows key, the
  Windows key alone, Alt+Tab (including Alt+Shift+Tab and the like), Alt+Esc, Ctrl+Esc,
  Ctrl+Shift+Esc and Ctrl+Alt+Delete. Pressing one shows "このキーは Windows が先に使うので設定
  できません。別のキーを押してください。" (Windows uses this key first, so it cannot be set; press
  another key) in the result line, and the dialog keeps waiting. Keys Sekka cannot read (such as
  the application key) are not accepted either.

### Saving

- "保存" (Save) does not save when a value is invalid. For example, when the conversion keys are
  empty (all removed), the result line says "変換キー（TriggerKey） が正しくないので保存しません
  でした。変換キーは1つ以上、16個までです。" (the conversion keys (TriggerKey) are invalid, so
  nothing was saved; there must be 1 to 16 conversion keys), and `config.json` is not changed.
- Saving writes a temporary file in the same folder and then replaces `config.json` with it (the
  folder is created if it does not exist). A reader sees only the complete contents from before
  or after the save. When two dialogs are open and both save, the later save wins.
- After saving, the dialog asks the dictionary server to reload and shows the result in one line.
  - "保存しました。次の打鍵から効きます。" (saved; takes effect from the next keystroke): the server
    has reloaded. Even applications that stay open (Notepad and so on) work with the new settings
    from the next keystroke, without being reopened. The selection keys and the candidate layout
    take effect from the next candidate window. When you save in the middle of input, the preedit
    stays, and a held Space and a pending sticky shift are dropped.
  - "保存しました。辞書サーバが動いていないので、次に起きたときに読みます。" (saved; the dictionary
    server is not running, so it reads the settings when it next starts): the server is not
    running. The dialog does not start the server. The server reads the new settings when the TIP
    starts it on the next keystroke.
  - "保存しました。辞書サーバに読み直しを頼めませんでした（…）。次に辞書サーバが起きたときに読みます。"
    (saved; could not ask the dictionary server to reload (…); it reads the settings when it next
    starts): the server does not respond, its version differs, or the like. The reason is in the
    parentheses.
- "閉じる" (Close) closes without saving.

### When the dictionary paths change

When you change the dictionary path or the user dictionary path and save, the server reopens the
dictionaries at the new paths and converts with the new dictionaries from the next keystroke. The
reopening runs on a thread separate from the one that handles keystrokes.

When a dictionary cannot be opened at the new path, the server keeps converting with the previous
dictionary and gives a notice.

- In the dialog, the result line "保存しました。次の打鍵から効きます。" is followed by the server's
  notice (for example "Sekka: マスター辞書を開けませんでした（C:\…）。前の辞書のまま変換します。",
  the master dictionary could not be opened (C:\…); converting with the previous dictionary).
- In connected applications, the same notice appears once in the popup near the input position on
  the next keystroke.

When you correct the path (or set it back to empty) and save, the notice goes away.

## The settings file (`%APPDATA%\Sekka\config.json`)

### Format

A JSON object in UTF-8, whose names are the same as the setting keys of fcitx5-sekka. The dialog
writes this form (the values are the defaults):

```json
{
  "DictionaryPath": "",
  "UserDictionaryPath": "",
  "TriggerKey": ["Control+j"],
  "SandS": false,
  "StickyShiftKey": "",
  "HintKey": "semicolon",
  "SelectionKeys": "asdfjkl",
  "CandidateLayout": "Vertical"
}
```

| Name | Type | Valid values |
|---|---|---|
| `DictionaryPath`, `UserDictionaryPath` | string | any path (empty means the default location). It may contain Japanese and spaces. In JSON, write `\` as `\\` |
| `TriggerKey` | array of strings | 1 to 16 keys. Each is a readable key string; no empty strings |
| `SandS` | boolean | `true` or `false` |
| `StickyShiftKey`, `HintKey` | string | empty (none), or a symbol key without modifiers (one that libsekka accepts) |
| `SelectionKeys` | string | 1 to 10 lowercase letters, digits or symbols (not an uppercase letter or a space), without repeats (what libsekka accepts) |
| `CandidateLayout` | string | `Vertical` or `Horizontal` |

When the file does not exist, every item has its default, and no notice appears. Saving in the
dialog creates it.

### Rules for writing it by hand

- The encoding is UTF-8. A BOM at the start is allowed.
- Unknown names are ignored (without a notice).
- Items not written have their defaults (without a notice).
- An invalid item (a wrong type, an unreadable key string, a choice out of range, selection keys
  with an uppercase letter or a space and so on) falls
  back to its default, for that item only. The other items work as written.
- Broken JSON (0 bytes, not readable as JSON, not an object) makes every item fall back to its
  default.
- When there is an invalid item or broken JSON, a one-line notice in Japanese appears once in the
  popup near the input position on the next keystroke in a connected application. For example:
  - "Sekka: 設定（config.json）の HintKey・SelectionKeys が正しくないので既定値を使っています"
    (HintKey and SelectionKeys in the settings (config.json) are invalid, so their defaults are
    used)
  - "Sekka: 設定（config.json）を読めないので、すべて既定値を使っています" (the settings
    (config.json) cannot be read, so all defaults are used)

  The same notice is not repeated until the file is corrected. When it coincides with the notice
  that a dictionary cannot be opened, the two are joined into one line.
- Paths are not checked when written. That a path cannot be opened becomes known when the
  dictionary is opened, and the same notice as in "When the dictionary paths change" above
  appears (if the dictionary cannot be opened when the server starts, there is no previous
  dictionary, so the notice says "漢字に変換できません。", cannot convert to kanji).
- After writing the file by hand, make the server reload it. Start the dialog and click "保存"
  (Save), or end `sekka-server.exe` in Task Manager and let the next keystroke start it again.
  "保存" in the dialog writes the values on the screen, so when you change the file by hand after
  opening the dialog, reopen the dialog before saving.

### How to write keys

Keys are written in the same notation as fcitx5.

- Join the modifiers `Control`, `Alt`, `Shift` and `Super`, in this order, with `+`, and put one key
  name last. For example: `Control+j`, `Shift+space`, `Control+Alt+Shift+J`.
- Key names are xkb names and are case-sensitive: the letters `a` to `z` and `A` to `Z`, the
  digits `0` to `9`, symbols such as `semicolon` (`;`), `colon` (`:`), `comma`, `period` and
  `slash`, keys such as `space`, `Return`, `Tab`, `Escape`, `BackSpace`, `Delete`, `Home`, `End`,
  `Prior`, `Next` and `Left`, and `F1` to `F24`. A single printable character (`;` is the same as
  `semicolon`) or `U` followed by the code point in hexadecimal (`U3042`) can also be written.
- Abbreviated modifier names (`Ctrl+j`), names in lowercase (`control+j`, `return`) and unknown
  names are unreadable keys and make the value invalid.
- For the conversion keys, `Control+j` and `Control+J` work as the same key.

### Examples in PowerShell

```powershell
# Show the contents
Get-Content "$env:APPDATA\Sekka\config.json"

# Make Ctrl-J and Ctrl-O the conversion keys and turn SandS on (items not written have their defaults)
New-Item -ItemType Directory -Force "$env:APPDATA\Sekka" | Out-Null
Set-Content -Encoding utf8 -Path "$env:APPDATA\Sekka\config.json" -Value '{"TriggerKey": ["Control+j", "Control+o"], "SandS": true}'

# Go back to the defaults (delete the file)
Remove-Item "$env:APPDATA\Sekka\config.json"
```

`-Encoding utf8` in Windows PowerShell 5.1 writes UTF-8 with a BOM, which is also read.

## How the server reads the settings

- The server reads `config.json` when it starts and when the dialog asks it to reload.
- On a reload, it applies the new settings again to the input of every connected application (the
  same as reloading the settings in fcitx5-sekka). If a dictionary path has changed, it reopens the
  dictionary.
- When the server is started with `--master-dict` or `--user-dict` on the command line, those take
  precedence over the dictionary paths in the settings. `--settings PATH` reads that file instead
  of `%APPDATA%\Sekka\config.json` (for tests; the server the TIP starts has no arguments).
