# Using windows-sekka

[日本語版 / Japanese version](usage.md)

## Try it first

Switch the input method to Sekka. Try typing the following.

| Type | Result |
|---|---|
| `Nihongo` Ctrl-J | 日本語 |
| `desu` Ctrl-J | です |
| `kanJi` Ctrl-J | 感じ |

- For a word you want in kanji, make **the first letter uppercase**; where hiragana is fine, type in
  lowercase. For a word with okurigana, make **the letter where the okurigana starts uppercase**.
- A converted word is committed when you simply go on typing.
- If the word is not the one you want, press Ctrl-J again. The candidate window opens: press the label
  key (`a` `s` `d` `f` `j` `k` `l`) of the candidate you want.
- To type English, do not press Ctrl-J: type the word and press Space or Enter, and it goes in exactly
  as typed.

## How it looks on Windows

- **Underline**: text that is not committed yet is underlined, with a dotted line while you type
  romaji and a thick solid line after converting (applications may draw it differently).
- **The word shown before you press**: while you type romaji, the word that Ctrl-J would give right
  now is shown in a small window near the input position, like `[日本語]`.
- **The candidate window**: it appears below the input position, or above it when there is no room.
- **Registering a word** (Ctrl-R): the reading is shown at the input position of the application, and
  the word you are typing in a small window nearby. The first line of the window is 「登録」
  (register) and the second is the word with its cursor.
- **Deleting from the dictionary** (Ctrl-X): the question 「辞書から消す？」 is shown in a small window
  near the input position. While the candidate window is open, it is shown on the line above the
  candidates.

The words Sekka remembers and the words you register are shared by Notepad, Edge, 32-bit
applications and Store apps, and they remain after you sign in again. They are kept in
`%APPDATA%\Sekka\user-dict.db`.

The keys and the layout of the candidates can be changed in the Sekka settings dialog. See
[Configuration](settings.en.md) for the items.

## More

Everything beyond this works the same way in every version of Sekka and is described in
[Using Sekka](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.en.md).

- [Hiragana, katakana and letters](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.en.md#4-hiragana-katakana-and-letters)
- [Symbols and numbers](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.en.md#5-symbols-and-numbers)
- [Prefixes and suffixes](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.en.md#6-prefixes-and-suffixes)
- [Narrowing the candidates with a hint](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.en.md#7-narrowing-the-candidates-with-a-hint)
- [Registering and deleting words](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.en.md#8-registering-and-deleting-words)
- [Pressing Shift less (SandS and sticky shift)](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.en.md#9-pressing-shift-less)
- [Key reference](https://github.com/YuSabo90002/libsekka/blob/master/docs/usage.en.md#10-key-reference)
