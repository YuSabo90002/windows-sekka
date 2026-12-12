// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a popup goes, apart from Win32
//!
//! The candidate window opens right under the preedit and, when it does not
//! fit there, right above it; either way it stays inside the work area of the
//! monitor the preedit is on. The TSF layer measures the preedit
//! (`ITfContextView::GetTextExt`) and the work area (`MonitorFromRect`) and
//! only moves the window where [`popup_position`] says.

/// A rectangle in screen coordinates, as Win32's `RECT` (right and bottom
/// exclusive)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    /// The left edge
    pub left: i32,
    /// The top edge
    pub top: i32,
    /// The right edge
    pub right: i32,
    /// The bottom edge
    pub bottom: i32,
}

impl Rect {
    /// Whether every edge is 0, which `GetTextExt` gives when the
    /// application has no layout to tell
    pub fn is_zero(&self) -> bool {
        *self
            == Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            }
    }
}

/// Top-left corner of a popup of `width` x `height` near `anchor`, kept
/// inside `work_area`
///
/// The popup goes under `anchor`, left edges aligned. When its bottom would
/// pass the bottom of the work area it goes above `anchor` instead; when it
/// fits on neither side it is pushed inside the work area (its top edge wins
/// when it is taller than the work area). Horizontally it is pushed left to
/// stay inside the right edge, and the left edge wins when it is wider than
/// the work area.
pub fn popup_position(anchor: Rect, width: i32, height: i32, work_area: Rect) -> (i32, i32) {
    let below = anchor.bottom;
    let above = anchor.top.saturating_sub(height);
    let y = if below.saturating_add(height) <= work_area.bottom {
        below
    } else if above >= work_area.top {
        above
    } else {
        work_area.bottom.saturating_sub(height)
    };
    let y = y.max(work_area.top);

    let x = anchor
        .left
        .min(work_area.right.saturating_sub(width))
        .max(work_area.left);
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1920x1080 primary monitor with a 40-pixel taskbar at the bottom
    const PRIMARY: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };

    fn caret(left: i32, top: i32) -> Rect {
        Rect {
            left,
            top,
            right: left + 2,
            bottom: top + 20,
        }
    }

    #[test]
    fn e2_goes_under_the_preedit_when_it_fits() {
        assert_eq!(
            popup_position(caret(300, 200), 200, 150, PRIMARY),
            (300, 220)
        );
    }

    #[test]
    fn e2_right_edge_pushes_it_left() {
        let (x, y) = popup_position(caret(1850, 200), 200, 150, PRIMARY);
        assert_eq!((x, y), (1720, 220), "its right edge on the work area's");
        assert!(x + 200 <= PRIMARY.right);
    }

    #[test]
    fn e2_bottom_edge_puts_it_above_the_preedit() {
        let anchor = caret(300, 950);
        let (x, y) = popup_position(anchor, 200, 150, PRIMARY);
        assert_eq!((x, y), (300, 800), "its bottom on the preedit's top");
        assert!(y + 150 <= anchor.top, "it does not cover the preedit");
    }

    #[test]
    fn e2_bottom_right_corner_moves_both_ways() {
        let (x, y) = popup_position(caret(1900, 1010), 300, 200, PRIMARY);
        assert_eq!((x, y), (1620, 810));
    }

    #[test]
    fn e2_fits_on_neither_side_stays_inside_the_work_area() {
        // 600 pixels tall: 500 under the preedit and 200 above it are free.
        let (x, y) = popup_position(
            caret(300, 200),
            200,
            600,
            Rect {
                bottom: 720,
                ..PRIMARY
            },
        );
        assert_eq!((x, y), (300, 120), "its bottom on the work area's");
        // Taller than the whole work area: its top stays visible.
        let (_, y) = popup_position(caret(300, 200), 200, 2000, PRIMARY);
        assert_eq!(y, PRIMARY.top);
    }

    #[test]
    fn e2_wider_than_the_work_area_keeps_its_left_edge() {
        let (x, _) = popup_position(caret(500, 200), 2500, 100, PRIMARY);
        assert_eq!(x, PRIMARY.left);
    }

    #[test]
    fn e2_monitor_left_of_the_primary_has_negative_coordinates() {
        // A second monitor to the left of the primary, its taskbar at the
        // bottom too.
        let left_monitor = Rect {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1040,
        };
        let (x, y) = popup_position(caret(-60, 300), 200, 150, left_monitor);
        assert_eq!(
            (x, y),
            (-200, 320),
            "kept on the left monitor, not spilled onto the primary"
        );
        let (x, y) = popup_position(caret(-1950, 1000), 200, 150, left_monitor);
        assert_eq!((x, y), (-1920, 850), "the left and bottom edges");
    }

    #[test]
    fn e2_monitor_above_the_primary_has_negative_coordinates() {
        let upper = Rect {
            left: -500,
            top: -1080,
            right: 1420,
            bottom: 0,
        };
        let (x, y) = popup_position(caret(100, -60), 200, 150, upper);
        assert_eq!(
            (x, y),
            (100, -210),
            "above the preedit, on the upper monitor"
        );
        let (_, y) = popup_position(caret(100, -1080), 200, 150, upper);
        assert_eq!(y, -1060, "under a preedit at its top edge");
    }

    #[test]
    fn zero_rect_is_recognized() {
        assert!(Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0
        }
        .is_zero());
        assert!(!caret(0, 0).is_zero());
    }
}
