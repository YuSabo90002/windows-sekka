# windows-sekka

A Japanese input method for using the [Sekka](https://github.com/kiyoka/sekka) input style on
Windows. It consists of a text input processor (TIP) for the Text Services Framework (TSF), a
dictionary server (one per user), a settings dialog and a master dictionary generated from
SKK-JISYO.L.

The conversion engine is [libsekka](https://github.com/YuSabo90002/libsekka). Conversions give
the same results as [fcitx5-sekka](https://github.com/YuSabo90002/fcitx5-sekka), the Linux
version.

[日本語版 / Japanese version](README.md)

## Installation

Windows 11 on x64 is supported. 64-bit applications are served by the x64 TIP, and 32-bit
applications by the x86 TIP, which the same setup.exe installs. Sekka works in Notepad, Edge,
32-bit applications and Store apps. Other architectures (including Arm64) are not supported. The
Visual C++ Redistributable is not needed.

1. From the releases page <https://github.com/YuSabo90002/windows-sekka/releases>, download the
   two files: the installer `sekka-<version>-setup.exe` (`sekka-0.1.0-setup.exe` for `v0.1.0`)
   and `SHA256SUMS`.
2. In PowerShell, compute the SHA-256 of the downloaded installer and compare it with the value in
   `SHA256SUMS`.

   ```powershell
   Get-FileHash .\sekka-0.1.0-setup.exe -Algorithm SHA256
   Get-Content .\SHA256SUMS
   ```

   The `Hash` value of `Get-FileHash` must match the hexadecimal value on the line of that file in
   `SHA256SUMS` (letter case aside). If it does not match, do not run the file; delete it and
   download it again.
3. Run setup.exe. Neither setup.exe nor the files in it are signed, so Windows may warn when you
   download or run it. Get past the warning for this file only, as described in
   "[Unsigned binaries and warnings](#unsigned-binaries-and-warnings)". Setup runs with
   administrator rights, so allow it when User Account Control (UAC) asks.
4. Accept the license (GPL-3.0-or-later) and click Install.

setup.exe does the following:

- It puts the x64 TIP, the dictionary server (`sekka-server.exe`), the settings dialog
  (`sekka-settings.exe`), the master dictionary (`master-dict.db`), `LICENSE` and `DICTIONARY` in
  `C:\Program Files\Sekka`, and the x86 TIP for 32-bit applications in
  `C:\Program Files (x86)\Sekka`, and registers the two TIPs. It does not change the default input
  method.
- It adds Sekka to the input method list of the user who ran setup.exe. Other users add Sekka in
  Settings → Time & language → Language & region → Japanese → Language options → Add a keyboard.
- It registers the dictionary server to start when you sign in, and starts the server at the end.
- It adds "Sekka の設定" (the settings dialog) to the Start menu.

As the last page of the installer says, if Sekka does not appear in the input method list, sign
out and sign in again. Open an application, then choose Sekka with `Win+Space`.

To upgrade, run the setup.exe of the new version over the installed one. The user dictionary and
the settings stay as they are. If an application has loaded the TIP, setup asks for a restart at
the end.

When the TIP cannot reach the dictionary server (for example, right after signing in, before the
server has started), the typed letters go in as they are, and the notice "Sekka:
辞書サーバにつながりません（英字をそのまま入力しています）" (cannot reach the dictionary server; typing
letters as they are) appears near the input position for about 5 seconds. The TIP starts the
server on the next keystroke (the TIP in a Store app does not, so type in another application or
wait for the server to start).

## Uninstallation

In Settings → Apps → Installed apps, choose "…" → Uninstall for "Sekka" and confirm with Yes.
Applications that use Sekka may stay open. Sekka is removed from the input method list, and the
files in `C:\Program Files\Sekka` and `C:\Program Files (x86)\Sekka` and the "Sekka の設定" entry in
the Start menu are removed. A TIP DLL that an application has loaded (in use) is removed at the
next restart, and in that case uninstall asks for a restart at the end.

The user dictionary and the settings (`user-dict.db` and `config.json` in `%APPDATA%\Sekka`) are
not removed. A later installation uses them again. If you do not need them, delete the
`%APPDATA%\Sekka` folder by hand after uninstalling.

## Unsigned binaries and warnings

setup.exe and the TIP DLLs and executables in it are not code-signed (they are unsigned). Windows
may therefore warn when you download or run it. Get past a warning for this file only, as
described below. Do not change the settings of the Windows security features (SmartScreen, Smart
App Control, Microsoft Defender). Before you get past a warning, check that the SHA-256 of the file
matches `SHA256SUMS`, as in step 2 of "[Installation](#installation)".

Code signing will be applied for at the SignPath Foundation (whether it will be accepted is not
known yet).

### SmartScreen

- If Edge warns when you download the file (for example, that it "isn't commonly downloaded"),
  choose "…" → Keep → Show more → Keep anyway for that file in the download list.
- If "Windows protected your PC" (Microsoft Defender SmartScreen) appears when you run setup.exe,
  click "More info", then click "Run anyway". This runs this setup.exe once and has no effect on
  any other file.

### Smart App Control

Where Smart App Control is on, it blocks the unsigned setup.exe. Smart App Control offers no way
past its block for a single file, so the current version cannot be installed where Smart App
Control is on (this is planned to be addressed once the files are signed). We do not recommend
changing the Smart App Control setting for Sekka. You can see the state of Smart App Control under
"App & browser control" in Windows Security.

## Usage

There is no mode-switching key. The **position of the uppercase letters** in the romaji input
decides what kind of conversion happens. Type uppercase letters with Shift (SandS and sticky
shift can also be used; see below).

| Keystrokes | Result |
|---|---|
| `kanji` + Ctrl-J | かんじ (stays hiragana) |
| `Kanji` + Ctrl-J | 漢字 |
| `kanJi` + Ctrl-J | 感じ (with okurigana) |
| `OkonaU` + Ctrl-J | 行う |
| `KAnji` + Ctrl-J | 漢字 (rescues a Shift held too long; same as `Kanji`) |

When the input starts with an uppercase letter and the part before the second uppercase letter
(the stem) has not produced a single kana yet (consonants only), that second uppercase letter is
treated as lowercase (the same rule as SKK; `SHIneru` is the same as `Shineru`).

The preedit (the text not committed yet) is underlined: dotted while you type romaji, and a thick
solid line while a candidate is shown after Ctrl-J (applications draw it in their own way).

Ctrl-J means three different things depending on the state:

- while typing romaji: convert and place the first candidate in the preedit (not committed yet)
- with the first candidate placed: start reselection (this is when the candidate window appears)
- during reselection: advance to the next page

The commit of the first candidate is deferred until the next key that is not Ctrl-J. The next
character, Enter, Tab and so on arrive after the first candidate is committed (Enter on the first
candidate commits it and inserts a newline).

Right after Ctrl-J places the first candidate (the candidate window is closed), Ctrl-U switches
the display to the hiragana candidate and Ctrl-I or Ctrl-K to the katakana candidate, without
opening the candidate window (`Kanji` Ctrl-J Ctrl-K → カンジ). Nothing is committed; the switched
word is committed by the next key (generated hiragana and katakana are not learned).

Committed words are learned in the user dictionary and come first the next time you convert the
same reading.

For 30 seconds after Ctrl-J, each time you type romaji, the first candidate that Ctrl-J would give
right now is shown in a small window near the preedit in the form `[日本語]` (`Nihongo` →
[日本語], `nihongo` → [にほんご]). It disappears when the 30 seconds run out, when you press Ctrl-G,
or when the focus moves away. Ctrl-G while typing romaji commits the romaji as it is.

### Reselection and the candidate window

The candidate window appears near the preedit (below it, or above it when there is no room).
Each candidate is labeled with a candidate selection key (the `SelectionKeys` setting). The
default is the home row of the keyboard, `a s d f j k l`, with 7 candidates per page. With the
digits (`1 2 3 4 5 6 7 8 9 0`) a page holds 10 candidates. When the candidate window opens, the
first candidate of the first page is selected (when the display was switched with Ctrl-U, Ctrl-I
or Ctrl-K before it opened, the switched candidate is selected).

The keys during reselection (while the candidate window is open) are:

| Key | Action |
|---|---|
| a label key (by default `a` `s` `d` `f` `j` `k` `l`) | commit the candidate at that position on the shown page (no newline) |
| Ctrl-J, Ctrl-N | move to the next page and select its first candidate (after the last page comes the first) |
| Ctrl-P | move to the previous page and select its first candidate (before the first page comes the last) |
| Enter, Ctrl-M | commit the selected candidate and pass Enter to the application (a newline is inserted) |
| Esc, Ctrl-G | cancel (back to the candidate shown before reselection started) |
| BackSpace | close the candidate window, revert to the original romaji and delete its last character |
| Ctrl-A, Ctrl-U, Ctrl-I, Ctrl-K, Ctrl-L, Ctrl-E | switch to the kanji, hiragana, katakana, katakana, half-width alphabet or full-width alphabet candidate |
| Ctrl-R | start word registration (see below) |

Any key not in the table commits the selected candidate first and is then handled. Space commits
the selected candidate with a space appended, and `q` commits the selected candidate and becomes
the romaji of the next input. A candidate can also be committed by clicking it. Moving between
pages commits nothing. The exception is the hint key (`;` by default): it commits nothing and adds
the hint key to the original romaji (see "Narrowing the candidates with a hint" below). The
candidates can be laid out vertically (the default) or horizontally (the `CandidateLayout`
setting).

### Word registration

Pressing Ctrl-R during a conversion (while the first candidate is shown or during reselection)
starts word registration. The reading is the romaji you typed, turned into kana, and is shown at
the application's input position. The word to register is built with Sekka's own conversion
(romaji input, Ctrl-J, reselection) and is shown in a small window near the preedit (`登録 ` on
the first line, the word being built and its cursor on the second). Pressing Ctrl-R again while
building it registers that part as well. Enter stores the (reading, word) pair in the user
dictionary and commits the word to the application (no newline). The registered word becomes the
first candidate the next time you convert that reading. Cancelling with Esc (or Ctrl-G) returns to
the state right before Ctrl-R. Ctrl-R does nothing for a conversion with okurigana. Inside the word
being registered, ← → Home End move the cursor, and BackSpace and Delete delete one character.

The user dictionary (`%APPDATA%\Sekka\user-dict.db`) is held by the single dictionary server, so
registrations and learning are shared by Notepad, Edge, 32-bit applications and Store apps, and
they remain after signing in again.

### SandS and sticky shift

Two features reduce the Shift presses needed to type uppercase letters. Each is turned on in the
settings (both are off by default). Only the letters a-z get Shift.

**SandS** (the `SandS` option): while Space is held, it acts as Shift.

| Keys | Result |
|---|---|
| press Space → `k` → release Space → `anji` + Ctrl-J | 漢字 (the same as `Kanji` + Ctrl-J) |
| press and release Space alone | one space (just one, even when held down) |

A key other than a letter (a digit, a symbol, Enter and so on) typed while Space is held works as
usual without Shift, and releasing Space then types no space.

**Sticky shift** (the `StickyShiftKey` option): the one letter after the configured key is
uppercase. Only a printable symbol is accepted as the key; with `semicolon` (`;`):

| Keys | Result |
|---|---|
| `;` `kanji` + Ctrl-J | 漢字 (the same as `Kanji` + Ctrl-J) |
| `;` `;` | one `;` |

### Narrowing the candidates with a hint

As with SKK's hint conversion, the candidates can be narrowed with another reading. After the
romaji of the reading to convert, type the hint key (the `HintKey` option, `;` by default) and
another reading, then press Ctrl-J. The hint key also narrows after Ctrl-J has converted (while the
first candidate is shown and during reselection).

| Keys | Result |
|---|---|
| `Kandou;aida` + Ctrl-J | 間道 (of the candidates of かんどう, those that have a character of a candidate of あいだ, such as 間) |
| `Wa;heiwa` + Ctrl-J | 和 (of the candidates of わ, those that have 平 or 和, the characters of 平和, the candidate of へいわ) |
| `Kandou` Ctrl-J `;aida` Ctrl-J | 間道 (narrowed after seeing 感動; the same candidates as `Kandou;aida` + Ctrl-J) |

Narrowing works only when the input starts with an uppercase letter and has no okurigana. When no
character is shared or the hint reading is not in the dictionaries, the candidates are the same as
for the body converted alone (`Kandou` + Ctrl-J). Esc and Ctrl-G while typing after a hint key
pressed after conversion go back to the display before the hint key was pressed. Learning and word
registration use the reading of the body (かんどう) only.

The detailed rules are in the
[Usage](https://github.com/YuSabo90002/fcitx5-sekka/blob/master/README.en.md#usage) section of
the fcitx5-sekka README, and the results are the same on Windows.

## Configuration

Open the settings dialog with "Sekka の設定" in the Start menu, change the items and click "保存"
(Save). After saving, the change takes effect from the next keystroke, even in applications that
are already open (the selection keys and the candidate layout from the next candidate window).
The settings are stored in `%APPDATA%\Sekka\config.json` (JSON in UTF-8), which can also be
written by hand.

| Item (name in the file) | Default |
|---|---|
| Dictionary path (`DictionaryPath`) | empty (`master-dict.db` in the folder of `sekka-server.exe`) |
| User dictionary path (`UserDictionaryPath`) | empty (`%APPDATA%\Sekka\user-dict.db`) |
| Conversion keys (`TriggerKey`) | `["Control+j"]` (1 to 16 keys; any of them converts) |
| SandS (`SandS`) | `false` (off) |
| Sticky shift key (`StickyShiftKey`) | empty (sticky shift off) |
| Hint key (`HintKey`) | `semicolon` (`;`) |
| Selection keys (`SelectionKeys`) | `asdfjkl` (7 per page). `1234567890` (the digits, 10 per page) can also be chosen |
| Candidate layout (`CandidateLayout`) | `Vertical`. `Horizontal` can also be chosen |

When the settings file has an invalid value, only that item falls back to its default, and a
notice appears once near the input position. How to use the dialog, how to write the settings
file and how to write keys are described in [docs/settings.md](docs/settings.md) (in Japanese).

## License

GPL-3.0-or-later; see [LICENSE](LICENSE).

The master dictionary `master-dict.db` installed by setup.exe is generated from the dictionary
data SKK-JISYO.L (<https://github.com/skk-dev/dict>, at the commit pinned in
`installer/master-dict.sh`). It is a derived work of SKK-JISYO.L and is distributed under the same
license, GPL-2.0-or-later. The source, license, commit and SHA256 of the dictionary are in
[DICTIONARY](DICTIONARY). setup.exe installs `LICENSE` and `DICTIONARY` in
`C:\Program Files\Sekka`.
