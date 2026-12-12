// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where each cell of the popup goes, and which candidate a click hits,
//! apart from Win32
//!
//! The popup is made of lines of equal height, top to bottom. A line holds
//! one cell (a candidate of the vertical candidate window, a registration
//! prompt, a line of text) or, for the horizontal candidate window, every
//! candidate of the page left to right followed by the page counter. The
//! TSF layer measures each cell's text with GDI and hands the sizes here;
//! [`arrange`] decides each cell's rectangle and [`Arrangement::candidate_at`]
//! which candidate a point is on.
//!
//! The cells come in the order they are given, which is the server's order:
//! nothing here reorders, filters or leaves out a cell.
//!
//! - A line of one cell spans the whole width, and any point at its height
//!   hits it, as the vertical candidate window has always been clicked (by
//!   the y coordinate alone).
//! - In a line of several cells, the x coordinate decides: a point in the
//!   gap between two cells, on a cell that is not a candidate (the page
//!   counter), or in the padding hits nothing.
//!
//! Points above the first line, below the last one or outside the window hit
//! nothing either.

use crate::placement::Rect;
use sekka_protocol::CandidateLayout;

/// One cell as measured: the extent of its text and the candidate it is
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// The width of its text, in pixels
    pub width: i32,
    /// The height of its text, in pixels
    pub height: i32,
    /// The absolute index of the candidate
    /// ([`sekka_protocol::CandidatePage::first_index`] plus its position on
    /// the page), `None` for a cell that is not a candidate
    pub index: Option<u32>,
}

/// The spacing of the popup, in pixels
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spacing {
    /// Between the window's client edges and the lines
    pub padding: i32,
    /// Above and below the text of a line
    pub row_gap: i32,
    /// Between two cells of one line
    pub cell_gap: i32,
}

/// The lines of a candidate page as `layout` puts them: one line per cell
/// when vertical, all of them on one line when horizontal
///
/// `cells` are the page's candidates in the server's order followed by the
/// page counter (measured [`Cell`]s, or whatever the caller draws them as);
/// their order is kept.
pub fn page_lines<T>(layout: CandidateLayout, cells: Vec<T>) -> Vec<Vec<T>> {
    match layout {
        CandidateLayout::Vertical => cells.into_iter().map(|cell| vec![cell]).collect(),
        CandidateLayout::Horizontal => vec![cells],
    }
}

/// The cells' places: each cell's rectangle in the client area, and the size
/// of the client area
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Arrangement {
    /// The lines, top to bottom, each its cells' rectangles and indexes, left
    /// to right
    lines: Vec<Vec<(Rect, Option<u32>)>>,
    /// The top of the first line
    top: i32,
    /// The height of every line
    line_height: i32,
    /// The width of the client area
    pub width: i32,
    /// The height of the client area
    pub height: i32,
}

impl Arrangement {
    /// Each cell's rectangle in client coordinates, in the order the cells
    /// were given (line by line, left to right)
    pub fn rects(&self) -> Vec<Rect> {
        self.lines
            .iter()
            .flat_map(|line| line.iter().map(|(rect, _)| *rect))
            .collect()
    }

    /// The height of every line
    pub fn line_height(&self) -> i32 {
        self.line_height
    }

    /// The absolute index of the candidate at client point (`x`, `y`), if any
    pub fn candidate_at(&self, x: i32, y: i32) -> Option<u32> {
        if y < self.top {
            return None;
        }
        let line = usize::try_from((y - self.top) / self.line_height.max(1)).ok()?;
        match self.lines.get(line)?.as_slice() {
            [(_, index)] => *index,
            cells => cells
                .iter()
                .find(|(rect, _)| rect.left <= x && x < rect.right)
                .and_then(|(_, index)| *index),
        }
    }
}

/// Places `lines` (each its cells left to right) with `spacing`
///
/// Every line is as high as the highest text plus the row gap above and
/// below it. A line of one cell spans the width of the widest line; in a line
/// of several cells each cell is as wide as its text, the cells `cell_gap`
/// apart.
pub fn arrange(lines: &[Vec<Cell>], spacing: Spacing) -> Arrangement {
    let text_height = lines
        .iter()
        .flatten()
        .map(|cell| cell.height)
        .max()
        .unwrap_or(0)
        .max(1);
    let line_height = text_height + 2 * spacing.row_gap;
    let line_width = |line: &Vec<Cell>| {
        let gaps = i32::try_from(line.len().saturating_sub(1)).unwrap_or(i32::MAX);
        line.iter()
            .map(|cell| cell.width)
            .fold(0i32, i32::saturating_add)
            .saturating_add(spacing.cell_gap.saturating_mul(gaps))
    };
    let content_width = lines.iter().map(line_width).max().unwrap_or(0);
    let mut top = spacing.padding;
    let placed = lines
        .iter()
        .map(|line| {
            let bottom = top + line_height;
            let cells = if let [cell] = line.as_slice() {
                vec![(
                    Rect {
                        left: spacing.padding,
                        top,
                        right: spacing.padding + content_width,
                        bottom,
                    },
                    cell.index,
                )]
            } else {
                let mut left = spacing.padding;
                line.iter()
                    .map(|cell| {
                        let rect = Rect {
                            left,
                            top,
                            right: left + cell.width,
                            bottom,
                        };
                        left = rect.right + spacing.cell_gap;
                        (rect, cell.index)
                    })
                    .collect()
            };
            top = bottom;
            cells
        })
        .collect();
    let lines_count = i32::try_from(lines.len()).unwrap_or(i32::MAX);
    Arrangement {
        lines: placed,
        top: spacing.padding,
        line_height,
        width: content_width + 2 * spacing.padding,
        height: line_height.saturating_mul(lines_count) + 2 * spacing.padding,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACING: Spacing = Spacing {
        padding: 4,
        row_gap: 2,
        cell_gap: 10,
    };

    fn candidate(width: i32, index: u32) -> Cell {
        Cell {
            width,
            height: 16,
            index: Some(index),
        }
    }

    fn counter(width: i32) -> Cell {
        Cell {
            width,
            height: 16,
            index: None,
        }
    }

    /// Three candidates 30, 40 and 50 wide from `first`, then a counter 20
    /// wide, on one line
    fn horizontal(first: u32) -> Arrangement {
        let cells = vec![
            candidate(30, first),
            candidate(40, first + 1),
            candidate(50, first + 2),
            counter(20),
        ];
        arrange(&page_lines(CandidateLayout::Horizontal, cells), SPACING)
    }

    #[test]
    fn e11_horizontal_point_in_a_candidate_gives_its_index() {
        let layout = horizontal(0);
        // Line: y from 4 to 24; cells x 4..34, 44..84, 94..144, 154..174.
        assert_eq!(layout.line_height(), 20);
        assert_eq!((layout.width, layout.height), (178, 28));
        for (x, index) in [
            (4, 0),
            (20, 0),
            (33, 0),
            (44, 1),
            (83, 1),
            (94, 2),
            (143, 2),
        ] {
            assert_eq!(layout.candidate_at(x, 10), Some(index), "x = {x}");
        }
        assert_eq!(layout.candidate_at(60, 4), Some(1), "top of the line");
        assert_eq!(layout.candidate_at(60, 23), Some(1), "bottom of the line");
    }

    #[test]
    fn e11_horizontal_gap_counter_padding_and_outside_select_nothing() {
        let layout = horizontal(0);
        for x in [34, 40, 43, 84, 93, 144, 153] {
            assert_eq!(layout.candidate_at(x, 10), None, "gap at x = {x}");
        }
        for x in [154, 165, 173] {
            assert_eq!(layout.candidate_at(x, 10), None, "counter at x = {x}");
        }
        assert_eq!(layout.candidate_at(0, 10), None, "left padding");
        assert_eq!(layout.candidate_at(176, 10), None, "right padding");
        assert_eq!(layout.candidate_at(20, 0), None, "top padding");
        assert_eq!(layout.candidate_at(20, 25), None, "bottom padding");
        assert_eq!(layout.candidate_at(-5, 10), None, "left of the window");
        assert_eq!(layout.candidate_at(500, 10), None, "right of the window");
        assert_eq!(layout.candidate_at(20, -3), None, "above the window");
        assert_eq!(layout.candidate_at(20, 400), None, "below the window");
    }

    #[test]
    fn e11_horizontal_later_page_gives_absolute_indexes() {
        let layout = horizontal(7);
        assert_eq!(layout.candidate_at(20, 10), Some(7));
        assert_eq!(layout.candidate_at(60, 10), Some(8));
        assert_eq!(layout.candidate_at(120, 10), Some(9));
        assert_eq!(layout.candidate_at(160, 10), None, "the counter");
    }

    #[test]
    fn e11_horizontal_under_header_lines_after_the_header() {
        // A registration: the prompt and the word, then the page on one line.
        let mut lines = vec![vec![counter(80)], vec![counter(60)]];
        lines.extend(page_lines(
            CandidateLayout::Horizontal,
            vec![candidate(30, 3), candidate(30, 4), counter(20)],
        ));
        let layout = arrange(&lines, SPACING);
        assert_eq!(layout.candidate_at(10, 10), None, "the prompt");
        assert_eq!(layout.candidate_at(10, 30), None, "the word");
        assert_eq!(layout.candidate_at(10, 50), Some(3));
        assert_eq!(layout.candidate_at(50, 50), Some(4));
        assert_eq!(layout.candidate_at(36, 50), None, "the gap");
        // Single-cell lines span the widest line.
        let rects = layout.rects();
        assert_eq!(rects[0].right - rects[0].left, 100);
    }

    /// What the vertical window did before the horizontal one existed: the
    /// row at `(y - padding) / row_height`, whatever x
    fn old_candidate_at(rows: &[Option<u32>], row_height: i32, y: i32) -> Option<u32> {
        if y < SPACING.padding {
            return None;
        }
        let row = usize::try_from((y - SPACING.padding) / row_height).ok()?;
        rows.get(row).copied().flatten()
    }

    #[test]
    fn e11_vertical_matches_the_old_lookup_by_y() {
        let cells = vec![
            candidate(30, 5),
            candidate(70, 6),
            candidate(50, 7),
            counter(20),
        ];
        let rows: Vec<Option<u32>> = cells.iter().map(|cell| cell.index).collect();
        let layout = arrange(&page_lines(CandidateLayout::Vertical, cells), SPACING);
        assert_eq!((layout.width, layout.height), (78, 88));
        for y in -5..100 {
            for x in [-3, 0, 4, 20, 60, 77, 200] {
                assert_eq!(
                    layout.candidate_at(x, y),
                    old_candidate_at(&rows, layout.line_height(), y),
                    "({x}, {y})"
                );
            }
        }
        // Every row spans the widest one, in the order given.
        let rects = layout.rects();
        assert_eq!(rects.len(), 4);
        assert!(rects.iter().all(|r| (r.left, r.right) == (4, 74)));
        assert_eq!(
            rects.iter().map(|r| r.top).collect::<Vec<_>>(),
            [4, 24, 44, 64]
        );
    }

    #[test]
    fn empty_lines_give_only_the_padding() {
        let layout = arrange(&[], SPACING);
        assert_eq!((layout.width, layout.height), (8, 8));
        assert_eq!(layout.candidate_at(4, 4), None);
    }
}
