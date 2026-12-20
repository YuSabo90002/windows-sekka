# Using windows-sekka

[日本語版 / Japanese version](usage.md)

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
the display to the hiragana candidate, Ctrl-I or Ctrl-K to the katakana candidate, Ctrl-L to the
half-width alphabet candidate and Ctrl-E to the full-width alphabet candidate, without opening the
candidate window (`Kanji` Ctrl-J Ctrl-K → カンジ). Nothing is committed; the switched word is
committed by the next key (generated hiragana and katakana are not learned).

These five keys also work while you are typing romaji, without pressing Ctrl-J. They act as Ctrl-J
followed by the key (`Kanji` Ctrl-I → カンジ). If there is no candidate of that kind, nothing
changes and the romaji stays as typed. While you are typing romaji these keys do not reach the
application.

Committed words are learned in the user dictionary and come first the next time you convert the
same reading.

When the preedit is just the key pair of a symbol rule (SKK's `z.` → …, `zk` → ↑ and so on, and
SKKFEP's circled numbers such as `c1` → ①), Ctrl-J turns it into the symbol. The list is in the
[Typing symbols](https://github.com/YuSabo90002/fcitx5-sekka/blob/master/docs/usage.en.md#typing-symbols)
section of fcitx5-sekka, and the results are the same on Windows.
The corner brackets 「」 are typed the same way, with `[` alone or `]` alone and Ctrl-J (`[`
Ctrl-J `Kagi` Ctrl-J `]` Ctrl-J → 「鍵」).

Each time you type romaji, the first candidate that Ctrl-J would give right now is shown in a small
window near the preedit in the form `[日本語]` (`Nihongo` → [日本語], `nihongo` → [にほんご]). It
is shown before any Ctrl-J and does not go away with time. While a consonant waits for its vowel
(the `h` of `nihongoh`, for example), the guide stays as it was before it. If you stop typing there
for about 0.4 seconds, it changes to what Ctrl-J would give for the input as it is. When Ctrl-J
would only change the width of the letters (`the`, `return` and so on), nothing is shown. It
disappears when you press Ctrl-G or when the focus moves away. Ctrl-G while typing romaji commits
the romaji as it is.

### Reselection and the candidate window

The candidate window appears near the preedit (below it, or above it when there is no room).
Each candidate is labeled with a candidate selection key (the `SelectionKeys` setting). The
default is the home row of the keyboard, `a s d f j k l`, with 7 candidates per page. With the
digits (`1 2 3 4 5 6 7 8 9 0`) a page holds 10 candidates. When the candidate window opens, the
first candidate of the first page is selected (when the display was switched with Ctrl-U, Ctrl-I,
Ctrl-K, Ctrl-L or Ctrl-E before it opened, the switched candidate is selected).

The selection keys can be any string of 1 to 10 lowercase letters, digits or symbols (for example
`aoeuhtns` or `asdfjkl;`). A symbol selection key (such as the `;` of `asdfjkl;`) picks a
candidate only while the candidate window is open and works as before outside it. When it is the
same character as the hint key or the sticky shift key, the selection comes first inside the
window.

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
| Ctrl-X | delete a dictionary entry (see below) |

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
the state right before Ctrl-R.
Ctrl-R also works for a conversion with okurigana (`ShiraBeru`, `kanJi`); the reading shows the
stem and the okurigana joined by `*` (しら*べる). Only the stem goes into the user dictionary: when
the word you built ends with the okurigana or with its leading part, that part is removed (調べる,
調べ and 調 all register 調). The registered word then becomes the first candidate for any input
with the same okurigana consonant (`ShiraBe`, `ShiraBeta`), and Enter commits the stem followed
by the okurigana you typed (調べる).
In the word being built, the part you are typing or converting right now is underlined (after `Ishi`
Ctrl-J `Bi`, only Bi).
Inside the word
being registered, ← → Home End move the cursor, and BackSpace and Delete delete one character.

The user dictionary (`%APPDATA%\Sekka\user-dict.db`) is held by the single dictionary server, so
registrations and learning are shared by Notepad, Edge, 32-bit applications and Store apps, and
they remain after signing in again.

### Deleting a dictionary entry

Ctrl-X deletes an unwanted candidate from the dictionary. Pressing Ctrl-X while the first
candidate is shown asks about the shown word in a small window near the preedit:
「削除 感じ（かんじ）を辞書から消す？（Enter: 消す／Esc: やめる）」. During reselection (while the
candidate window is open), Ctrl-X shows 「削除 消す候補のキーを押す（Esc: やめる）」 on a line above the
candidates; pressing the label key of the candidate to delete asks the same question. Ctrl-J,
Ctrl-N and Ctrl-P still move between pages while picking. Enter (Ctrl-M) deletes and Esc (Ctrl-G)
cancels. Other keys do nothing while the question is shown. For a word with okurigana, the word
has its okurigana and the reading shows the stem with `*` (感じ（かん*）).

After the deletion, 「削除 感じ（かんじ）を辞書から消した」 is shown (it disappears at the next key),
the word leaves the candidates and the conversion goes on. When the shown word is deleted, the
first of the remaining candidates is shown. When no candidate remains, the conversion goes back
to the typed romaji. The deleted word is not committed.

- A word in the user dictionary (learned or registered) is removed from the user dictionary.
- A word in the master dictionary is not rewritten. The user dictionary marks it as hidden, and it
  no longer appears among the candidates. A hidden word appears again once it is registered for
  that reading again with Ctrl-R (once it is learned).
- A candidate that is not a dictionary word, such as hiragana, katakana or alphabet (including one
  switched to with Ctrl-U and the like), cannot be deleted, and 「削除 かんじは辞書の語ではないので消せない」
  is shown.
- Ctrl-X while typing romaji or with nothing converted works as before. Ctrl-X does nothing during
  word registration.

The deletion goes into the user dictionary, so it applies to every application. Older versions of
Sekka do not read the hidden marks, so going back to one shows the hidden words again.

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
[Usage](https://github.com/YuSabo90002/fcitx5-sekka/blob/master/docs/usage.en.md#usage) section
of fcitx5-sekka's docs/usage.en.md, and the results are the same on Windows.
