// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The preedit cursor in TSF's units
//!
//! The server reports the cursor as a UTF-8 byte offset into the preedit
//! (libsekka's unit); TSF counts UTF-16 code units.

/// The UTF-16 offset in `text` of the UTF-8 byte offset `byte_offset`
///
/// A character outside the Basic Multilingual Plane (a surrogate pair, such as
/// `𠮟`) counts as two units. An offset past the end is the end; an offset
/// inside a character counts that character as passed.
pub fn utf8_to_utf16(text: &str, byte_offset: u32) -> u32 {
    let byte_offset = usize::try_from(byte_offset).unwrap_or(usize::MAX);
    let units: usize = text
        .char_indices()
        .take_while(|(start, _)| *start < byte_offset)
        .map(|(_, c)| c.len_utf16())
        .sum();
    u32::try_from(units).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::utf8_to_utf16;

    #[test]
    fn e3_ascii_offsets_are_unchanged() {
        assert_eq!(utf8_to_utf16("kanji", 0), 0);
        assert_eq!(utf8_to_utf16("kanji", 3), 3);
        assert_eq!(utf8_to_utf16("kanji", 5), 5);
    }

    #[test]
    fn e3_kana_take_three_bytes_and_one_unit() {
        // か, ん, じ: three bytes each in UTF-8, one unit each in UTF-16.
        assert_eq!(utf8_to_utf16("かんじ", 0), 0);
        assert_eq!(utf8_to_utf16("かんじ", 3), 1);
        assert_eq!(utf8_to_utf16("かんじ", 6), 2);
        assert_eq!(utf8_to_utf16("かんじ", 9), 3);
        assert_eq!(utf8_to_utf16("漢字ka", 7), 3);
    }

    #[test]
    fn e3_a_surrogate_pair_moves_the_cursor_two_units() {
        // 𠮟 (U+20B9F) is four bytes in UTF-8 and a surrogate pair in UTF-16.
        let text = "𠮟る";
        assert_eq!(text.len(), 7);
        assert_eq!(utf8_to_utf16(text, 0), 0);
        assert_eq!(utf8_to_utf16(text, 4), 2);
        assert_eq!(utf8_to_utf16(text, 7), 3);
        assert_eq!(utf8_to_utf16("a𠮟", 5), 3);
    }

    #[test]
    fn e3_offsets_past_the_end_are_the_end() {
        assert_eq!(utf8_to_utf16("", 0), 0);
        assert_eq!(utf8_to_utf16("", 9), 0);
        assert_eq!(utf8_to_utf16("𠮟る", 100), 3);
        assert_eq!(utf8_to_utf16("かんじ", u32::MAX), 3);
    }

    #[test]
    fn e3_an_offset_inside_a_character_passes_it() {
        assert_eq!(utf8_to_utf16("かんじ", 1), 1);
        assert_eq!(utf8_to_utf16("𠮟る", 2), 2);
    }

    // E4: the cursor in the word being assembled while registering, which
    // libsekka sends as a UTF-8 byte offset into the word.

    #[test]
    fn e4_word_cursor_in_kana_and_kanji() {
        // 石火: three bytes each.
        assert_eq!(utf8_to_utf16("石火", 0), 0);
        assert_eq!(utf8_to_utf16("石火", 3), 1);
        assert_eq!(utf8_to_utf16("石火", 6), 2);
        // Romaji still being typed after a kanji: 石 + "ka".
        assert_eq!(utf8_to_utf16("石ka", 4), 2);
        assert_eq!(utf8_to_utf16("石ka", 5), 3);
        assert_eq!(utf8_to_utf16("せっか", 6), 2);
    }

    #[test]
    fn e4_word_cursor_around_and_inside_a_surrogate_pair() {
        // 𠮷 (U+20BB7) is four bytes in UTF-8 and two units in UTF-16.
        let word = "石𠮷火";
        assert_eq!(word.len(), 10);
        assert_eq!(utf8_to_utf16(word, 3), 1, "before 𠮷");
        assert_eq!(utf8_to_utf16(word, 7), 3, "after 𠮷, between the units");
        assert_eq!(utf8_to_utf16(word, 5), 3, "inside 𠮷 passes it whole");
        assert_eq!(utf8_to_utf16(word, 10), 4, "at the end of the word");
    }

    #[test]
    fn e4_word_cursor_at_the_end_and_in_an_empty_word() {
        assert_eq!(utf8_to_utf16("𠮷", 4), 2);
        assert_eq!(utf8_to_utf16("石火", 6), 2);
        // Right after Ctrl-R the word is empty and the cursor is 0.
        assert_eq!(utf8_to_utf16("", 0), 0);
    }
}
