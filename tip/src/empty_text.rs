// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The empty text the text service hands to TSF
//!
//! An empty Rust slice (`&[]`, or an empty `Vec`) points at a dangling
//! address such as `0x2`: neither null nor readable. The windows crate passes
//! that pointer on with a length of 0, and an application may look at the
//! text without checking the length first. So an empty text goes out as the
//! start of a NUL-terminated empty string, like `L""` in C.

/// The terminator the empty text points at
static NUL: [u16; 1] = [0];

/// A text of no units whose pointer can be read (it points at a NUL)
pub fn empty_text() -> &'static [u16] {
    &NUL[..0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_empty_text_points_at_a_nul() {
        assert!(empty_text().is_empty());
        assert_eq!(empty_text().as_ptr(), NUL.as_ptr());
        assert_eq!(NUL, [0]);
    }
}
