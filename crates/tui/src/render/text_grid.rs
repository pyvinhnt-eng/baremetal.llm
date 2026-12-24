//! Bounded terminal-style text grid with word-aware wrapping, per-row dirty
//! tracking, wide-glyph cells and a fixed-capacity scrollback ring.

use super::canvas::{intersect, Canvas};
use super::font::{self, BitmapFont};
use super::utf8::Utf8Decoder;
use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use platform_api::Rect;

/// Continuation cell marker used for the second cell of a wide glyph.
const CONT: char = '\u{0000}';

/// One character cell with RGB foreground/background attributes. A wide glyph
/// stores its scalar in the first cell and a [`CONT`] continuation marker in
/// the following cell; `row_text` skips continuation cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: u32,
    pub bg: u32,
}

impl Cell {
    pub const fn blank(fg: u32, bg: u32) -> Self {
        Self { ch: ' ', fg, bg }
    }
}

#[derive(Clone, Debug)]
struct Line {
    cells: Vec<Cell>,
    /// True when this row continues onto the next row due to automatic
    /// (word/column) wrapping rather than an explicit newline.
    soft: bool,
    /// True when a word-break space was consumed at the soft wrap boundary
    /// (the row was full, so the separator could not be stored in a cell).
    break_space: bool,
    /// Background over the whole width, behind cells of the default one.
    band: u32,
}

impl Line {
    fn blank(cols: usize, fg: u32, bg: u32) -> Self {
        Self {
            cells: vec![Cell::blank(fg, bg); cols],
            soft: false,
            break_space: false,
            band: bg,
        }
    }

    fn is_blank(&self) -> bool {
        self.cells.iter().all(|c| c.ch == ' ')
    }
}

/// Terminal grid with bounded scrollback history.
#[derive(Debug)]
pub struct TextGrid {
    cols: usize,
    rows: usize,
    history_cap: usize,
    screen: VecDeque<Line>,
    history: VecDeque<Line>,
    default_fg: u32,
    default_bg: u32,
    cursor_row: usize,
    cursor_col: usize,
    cursor_visible: bool,
    scroll_offset: usize,
    dirty: Vec<bool>,
    utf8: Utf8Decoder,
    band: u32,
}

impl TextGrid {
    /// Creates an empty grid. Memory is bounded to `cols * (rows + history_rows)`
    /// cells; scrolling reuses popped rows.
    pub fn new(cols: usize, rows: usize, history_rows: usize, fg: u32, bg: u32) -> Self {
        let cols = cols.max(1);
        let rows = rows.max(1);
        let mut screen = VecDeque::with_capacity(rows);
        for _ in 0..rows {
            screen.push_back(Line::blank(cols, fg, bg));
        }
        Self {
            cols,
            rows,
            history_cap: history_rows,
            screen,
            history: VecDeque::with_capacity(history_rows),
            default_fg: fg,
            default_bg: bg,
            cursor_row: 0,
            cursor_col: 0,
            cursor_visible: false,
            scroll_offset: 0,
            dirty: vec![true; rows],
            utf8: Utf8Decoder::new(),
            band: bg,
        }
    }

    /// Sets the background of the cursor's row and of every row begun from
    /// now on.
    pub fn set_band(&mut self, bg: u32) {
        self.band = bg;
        if let Some(line) = self.screen.get_mut(self.cursor_row) {
            if line.band != bg {
                line.band = bg;
                self.mark_row(self.cursor_row);
            }
        }
    }

    /// The background of viewport row `row`.
    pub fn row_band(&self, row: usize) -> u32 {
        self.source_line(row).map_or(self.default_bg, |l| l.band)
    }

    /// Whether anything was written, also if it has scrolled away.
    pub fn is_fresh(&self) -> bool {
        self.cursor_row == 0 && self.cursor_col == 0 && self.history.is_empty()
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn default_fg(&self) -> u32 {
        self.default_fg
    }

    pub fn default_bg(&self) -> u32 {
        self.default_bg
    }

    pub fn cursor(&self) -> (usize, usize) {
        (self.cursor_row, self.cursor_col)
    }

    pub fn cursor_visible(&self) -> bool {
        self.cursor_visible
    }

    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    pub fn scroll_offset(&self) -> usize {
        self.scroll_offset
    }

    pub fn dirty_rows(&self) -> &[bool] {
        &self.dirty
    }

    /// Inclusive `(first, last)` dirty viewport row indices, if any.
    pub fn dirty_bounds(&self) -> Option<(usize, usize)> {
        let first = self.dirty.iter().position(|&d| d)?;
        let last = self.dirty.iter().rposition(|&d| d)?;
        Some((first, last))
    }

    /// Resizes the grid, reflowing existing rows (including scrollback) into
    /// the new width. Soft-wrapped rows are joined back into their logical
    /// lines before re-wrapping so width/font changes reflow stably. Styles
    /// are preserved; trailing blank rows are dropped.
    pub fn resize(&mut self, cols: usize, rows: usize, history_rows: usize) {
        let cols = cols.max(1);
        let rows = rows.max(1);
        if cols == self.cols && rows == self.rows && history_rows == self.history_cap {
            return;
        }
        let mut old_lines: Vec<Line> = Vec::with_capacity(self.history.len() + self.screen.len());
        old_lines.extend(self.history.iter().cloned());
        old_lines.extend(self.screen.iter().cloned());
        while old_lines.last().is_some_and(|l| l.is_blank()) {
            old_lines.pop();
        }
        let mut logical: Vec<(u32, Vec<Cell>)> = Vec::new();
        let mut current: Vec<Cell> = Vec::new();
        for (i, line) in old_lines.iter().enumerate() {
            let take_len = if line.soft {
                // Keep content plus at most one trailing break space, dropping
                // padding blanks left when a trailing word was reflowed.
                match line.cells.iter().rposition(|c| c.ch != ' ') {
                    Some(last) => {
                        let mut end = last + 1;
                        if end < line.cells.len() && line.cells[end].ch == ' ' {
                            end += 1;
                        }
                        end.min(line.cells.len())
                    }
                    None => 0,
                }
            } else {
                line.cells
                    .iter()
                    .rposition(|c| c.ch != ' ')
                    .map(|p| p + 1)
                    .unwrap_or(0)
            };
            let is_last = i + 1 == old_lines.len();
            current.extend_from_slice(&line.cells[..take_len.min(line.cells.len())]);
            if line.soft && line.break_space && !is_last {
                let last = current.last().copied();
                let fg = last.map(|c| c.fg).unwrap_or(self.default_fg);
                let bg = last.map(|c| c.bg).unwrap_or(self.default_bg);
                current.push(Cell { ch: ' ', fg, bg });
            }
            if !line.soft || is_last {
                logical.push((line.band, core::mem::take(&mut current)));
            }
        }
        let mut fresh = TextGrid::new(cols, rows, history_rows, self.default_fg, self.default_bg);
        for (i, (band, cells)) in logical.iter().enumerate() {
            fresh.set_band(*band);
            for cell in cells {
                if cell.ch == CONT || cell.ch == '\0' {
                    continue;
                }
                let _ = fresh.place_char(cell.ch, cell.fg, cell.bg);
            }
            if i + 1 < logical.len() {
                fresh.newline_hard();
            }
        }
        fresh.band = self.band;
        fresh.cursor_visible = self.cursor_visible;
        fresh.scroll_offset = 0;
        *self = fresh;
        self.dirty.iter_mut().for_each(|d| *d = true);
    }

    /// Marks every viewport row dirty (e.g. after the scanout was lost or a
    /// full-screen background clear overwrote the area).
    pub fn invalidate(&mut self) {
        self.mark_all();
    }

    /// Clears the screen and scrollback.
    pub fn clear(&mut self) {
        for line in self.screen.iter_mut() {
            line.cells
                .fill(Cell::blank(self.default_fg, self.default_bg));
            line.soft = false;
            line.break_space = false;
            line.band = self.default_bg;
        }
        self.band = self.default_bg;
        self.history.clear();
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.scroll_offset = 0;
        self.utf8.reset();
        self.dirty.iter_mut().for_each(|d| *d = true);
    }

    pub fn set_cursor_visible(&mut self, visible: bool) {
        if self.cursor_visible != visible {
            self.cursor_visible = visible;
            self.mark_row(self.cursor_row);
        }
    }

    pub fn move_cursor(&mut self, row: usize, col: usize) {
        let old = self.cursor_row;
        self.cursor_row = row.min(self.rows - 1);
        self.cursor_col = col.min(self.cols - 1);
        self.scroll_offset = 0;
        if self.cursor_visible {
            self.mark_row(old);
            self.mark_row(self.cursor_row);
        }
    }

    fn mark_row(&mut self, row: usize) {
        if let Some(d) = self.dirty.get_mut(row) {
            *d = true;
        }
    }

    fn mark_all(&mut self) {
        self.dirty.iter_mut().for_each(|d| *d = true);
    }

    fn reset_view_for_write(&mut self) {
        if self.scroll_offset != 0 {
            self.scroll_offset = 0;
            self.mark_all();
        }
    }

    /// Advances to the next row, marking the row left behind as soft-wrapped
    /// when `soft` is true and pushing it into bounded history on scroll.
    fn advance_line(&mut self, soft: bool) {
        if let Some(line) = self.screen.get_mut(self.cursor_row) {
            line.soft = soft;
            if !soft {
                line.break_space = false;
            }
        }
        let old_row = self.cursor_row;
        self.cursor_col = 0;
        if self.cursor_row + 1 < self.rows {
            self.cursor_row += 1;
            let (row, band) = (self.cursor_row, self.band);
            if self.screen.get(row).is_some_and(|l| l.band != band) {
                self.screen[row].band = band;
                self.mark_row(row);
            }
            if self.cursor_visible {
                self.mark_row(old_row);
                self.mark_row(self.cursor_row);
            }
        } else {
            self.scroll_up_one();
        }
    }

    /// Explicit newline. If the cursor sits at the start of a still-blank row
    /// right after an automatic wrap, the previous row ends as a hard break
    /// and the cursor is already on the new line (no extra blank row).
    fn newline_hard(&mut self) {
        self.reset_view_for_write();
        if self.cursor_col == 0 && self.cursor_row > 0 {
            let current_blank = self
                .screen
                .get(self.cursor_row)
                .is_some_and(|l| l.is_blank());
            if current_blank {
                let prev_soft = self.screen.get(self.cursor_row - 1).is_some_and(|l| l.soft);
                if prev_soft {
                    if let Some(prev) = self.screen.get_mut(self.cursor_row - 1) {
                        prev.soft = false;
                        prev.break_space = false;
                    }
                    return;
                }
            }
        }
        self.advance_line(false);
    }

    fn scroll_up_one(&mut self) {
        let Some(mut old) = self.screen.pop_front() else {
            return;
        };
        if self.history_cap == 0 {
            old.soft = false;
            old.break_space = false;
            old.cells
                .fill(Cell::blank(self.default_fg, self.default_bg));
            self.screen.push_back(old);
        } else {
            let new_blank = if self.history.len() >= self.history_cap {
                let mut recycled = self
                    .history
                    .pop_front()
                    .unwrap_or_else(|| Line::blank(self.cols, self.default_fg, self.default_bg));
                recycled
                    .cells
                    .fill(Cell::blank(self.default_fg, self.default_bg));
                recycled.soft = false;
                recycled.break_space = false;
                recycled
            } else {
                Line::blank(self.cols, self.default_fg, self.default_bg)
            };
            self.history.push_back(old);
            self.screen.push_back(new_blank);
        }
        self.cursor_row = self.rows - 1;
        self.cursor_col = 0;
        self.scroll_offset = 0;
        if let Some(line) = self.screen.back_mut() {
            line.band = self.band;
        }
        self.mark_all();
    }

    /// Moves the trailing partial word of a soft-wrapped previous row onto
    /// the current (still empty) row so a word is not split at the boundary.
    fn try_reflow_prev_row(&mut self, prev_row: usize) {
        let cols = self.cols;
        let fg = self.default_fg;
        let bg = self.default_bg;
        let mut trailing: Vec<Cell> = Vec::new();
        {
            let Some(prev) = self.screen.get_mut(prev_row) else {
                return;
            };
            if prev.cells.len() < cols {
                return;
            }
            let Some(s) = prev.cells.iter().rposition(|c| c.ch == ' ') else {
                return;
            };
            if s == 0 || s + 1 >= cols {
                return;
            }
            if prev.cells[s + 1..cols].iter().all(|c| c.ch == ' ') {
                return;
            }
            trailing.extend_from_slice(&prev.cells[s + 1..cols]);
            for cell in &mut prev.cells[s + 1..cols] {
                *cell = Cell::blank(fg, bg);
            }
        }
        let row = self.cursor_row;
        if row >= self.rows {
            return;
        }
        let len = trailing.len().min(cols);
        if let Some(line) = self.screen.get_mut(row) {
            for (i, cell) in trailing.iter().take(len).enumerate() {
                if i < line.cells.len() {
                    line.cells[i] = *cell;
                }
            }
        }
        self.cursor_col = len;
        self.mark_row(prev_row);
        self.mark_row(row);
    }

    /// Breaks the current row at its last space, moving the trailing partial
    /// word to the next row. Returns false if there is no suitable space.
    fn try_break_current_at_space(&mut self) -> bool {
        let cols = self.cols;
        let row = self.cursor_row;
        let cursor_col = self.cursor_col.min(cols);
        if cursor_col == 0 {
            return false;
        }
        let fg = self.default_fg;
        let bg = self.default_bg;
        let mut trailing: Vec<Cell> = Vec::new();
        {
            let Some(line) = self.screen.get_mut(row) else {
                return false;
            };
            let Some(s) = line.cells[..cursor_col].iter().rposition(|c| c.ch == ' ') else {
                return false;
            };
            if s == 0 || s + 1 >= cursor_col {
                return false;
            }
            if line.cells[s + 1..cursor_col].iter().all(|c| c.ch == ' ') {
                return false;
            }
            trailing.extend_from_slice(&line.cells[s + 1..cursor_col]);
            for cell in &mut line.cells[s + 1..cols] {
                *cell = Cell::blank(fg, bg);
            }
            line.soft = true;
            line.break_space = false;
        }
        self.mark_row(row);
        self.advance_line(true);
        let new_row = self.cursor_row;
        let len = trailing.len().min(cols);
        if let Some(line) = self.screen.get_mut(new_row) {
            for (i, cell) in trailing.iter().take(len).enumerate() {
                if i < line.cells.len() {
                    line.cells[i] = *cell;
                }
            }
        }
        self.cursor_col = len;
        self.mark_row(new_row);
        true
    }

    /// Places one printable scalar with word-aware wrapping and wide-cell
    /// handling. Returns false when the scalar was a break space consumed at
    /// a soft line boundary (or a zero-width mark).
    fn place_char(&mut self, raw_ch: char, fg: u32, bg: u32) -> bool {
        if font::is_zero_width(raw_ch) || raw_ch == '\0' {
            return false;
        }
        self.reset_view_for_write();
        let mut ch = raw_ch;
        let mut w = font::char_cells(ch);
        if w == 0 {
            return false;
        }
        if w > self.cols {
            ch = '\u{FFFD}';
            w = 1;
        }
        // At the start of a row after an automatic wrap, reflow the previous
        // row's trailing word before placing this character.
        if self.cursor_col == 0 && self.cursor_row > 0 {
            let prev_row = self.cursor_row - 1;
            let prev_soft = self.screen.get(prev_row).is_some_and(|l| l.soft);
            if prev_soft {
                if ch == ' ' {
                    if let Some(prev) = self.screen.get_mut(prev_row) {
                        prev.break_space = true;
                    }
                    return false;
                }
                // A consumed break space already ended the previous word;
                // do not pull an earlier word across the boundary.
                let prev_break_space = self.screen.get(prev_row).is_some_and(|l| l.break_space);
                if !prev_break_space {
                    self.try_reflow_prev_row(prev_row);
                }
            }
        }
        while self.cursor_col + w > self.cols {
            if !self.try_break_current_at_space() {
                self.advance_line(true);
                break;
            }
        }
        let row = self.cursor_row;
        let col = self.cursor_col;
        if col < self.cols {
            if let Some(line) = self.screen.get_mut(row) {
                line.cells[col] = Cell { ch, fg, bg };
                if w == 2 && col + 1 < self.cols {
                    line.cells[col + 1] = Cell { ch: CONT, fg, bg };
                }
            }
        }
        self.mark_row(row);
        self.cursor_col += w;
        if self.cursor_col >= self.cols {
            self.advance_line(true);
        }
        true
    }

    fn write_char(&mut self, ch: char, fg: u32, bg: u32) {
        match ch {
            '\n' => self.newline_hard(),
            '\r' => {}
            '\t' => {
                let target = (self.cursor_col / 4 + 1) * 4;
                let count = target.min(self.cols).saturating_sub(self.cursor_col);
                for _ in 0..count {
                    let _ = self.place_char(' ', fg, bg);
                }
            }
            c if (c as u32) < 0x20 || c == '\u{7F}' => {}
            c => {
                let _ = self.place_char(c, fg, bg);
            }
        }
    }

    /// Writes text with the current row colours. `\n` starts a hard new line,
    /// `\t` advances to the next 4-column stop, spaces are word-break points,
    /// and only words wider than a line hard-break. Wide glyphs occupy 2 cells.
    pub fn write_styled(&mut self, text: &str, fg: u32, bg: u32) {
        for ch in text.chars() {
            self.write_char(ch, fg, bg);
        }
    }

    /// Writes text using the grid's default colours.
    pub fn write_str(&mut self, text: &str) {
        self.write_styled(text, self.default_fg, self.default_bg);
    }

    /// Streaming byte input decoded at the render boundary. Incomplete or
    /// malformed UTF-8 is buffered/replaced with U+FFFD and never panics.
    pub fn write_bytes(&mut self, bytes: &[u8], fg: u32, bg: u32) {
        let mut dec = core::mem::take(&mut self.utf8);
        dec.decode(bytes, &mut |ch| self.write_char(ch, fg, bg));
        self.utf8 = dec;
    }

    /// Finishes the streaming decoder, emitting one U+FFFD for any truncated
    /// trailing sequence.
    pub fn finish_bytes(&mut self, fg: u32, bg: u32) {
        let mut dec = core::mem::take(&mut self.utf8);
        dec.finish(&mut |ch| self.write_char(ch, fg, bg));
        self.utf8 = dec;
    }

    /// Scrolls the viewport back by `lines` (towards older history).
    pub fn scroll_up(&mut self, lines: usize) {
        let max = self.history.len();
        let next = (self.scroll_offset + lines).min(max);
        if next != self.scroll_offset {
            self.scroll_offset = next;
            self.mark_all();
        }
    }

    /// Scrolls the viewport forward by `lines` (towards live output).
    pub fn scroll_down(&mut self, lines: usize) {
        let next = self.scroll_offset.saturating_sub(lines);
        if next != self.scroll_offset {
            self.scroll_offset = next;
            self.mark_all();
        }
    }

    pub fn scroll_to_bottom(&mut self) {
        if self.scroll_offset != 0 {
            self.scroll_offset = 0;
            self.mark_all();
        }
    }

    /// Line index into `history` / `screen` for viewport row `view_row`.
    fn source_line(&self, view_row: usize) -> Option<&Line> {
        if view_row >= self.rows {
            return None;
        }
        let view_len = self.history.len() + self.screen.len();
        let start = view_len.checked_sub(self.rows + self.scroll_offset)?;
        let abs = start + view_row;
        if abs < self.history.len() {
            self.history.get(abs)
        } else {
            self.screen.get(abs - self.history.len())
        }
    }

    /// Returns the cell at viewport `(row, col)` (considering scrollback).
    pub fn cell(&self, row: usize, col: usize) -> Option<Cell> {
        if col >= self.cols {
            return None;
        }
        self.source_line(row)?.cells.get(col).copied()
    }

    /// Collects viewport row `row` as a string with trailing blanks trimmed.
    /// Continuation cells of wide glyphs are skipped.
    pub fn row_text(&self, row: usize) -> String {
        let mut out = String::new();
        if let Some(line) = self.source_line(row) {
            for c in &line.cells {
                if c.ch != CONT {
                    out.push(c.ch);
                }
            }
            while out.ends_with(' ') {
                out.pop();
            }
        }
        out
    }

    /// Renders viewport rows intersecting `rect` and the canvas clip.
    /// Returns the union of dirty rows drawn and clears their dirty flags.
    /// Rows outside the clip stay dirty.
    pub fn render(&mut self, canvas: &mut Canvas, rect: Rect, font: BitmapFont) -> Option<Rect> {
        let fw = font.width();
        let fh = font.height();
        let clip = canvas.clip();
        let mut union: Option<Rect> = None;
        let rows = self.rows;
        let cols = self.cols;
        let default_bg = self.default_bg;
        let default_fg = self.default_fg;
        for r in 0..rows {
            let Some(y) = rect.y.checked_add((r as u32).saturating_mul(fh)) else {
                continue;
            };
            let rect_y2 = rect.y.saturating_add(rect.h);
            if y >= rect_y2 {
                break;
            }
            let row_rect = Rect {
                x: rect.x,
                y,
                w: rect.w,
                h: fh.min(rect_y2.saturating_sub(y)),
            };
            let Some(visible) = intersect(row_rect, clip) else {
                continue;
            };
            let was_dirty = self.dirty[r];
            // A partial present may clear a wider rectangle than the dirty
            // rows alone, so repaint every row intersecting the clip.
            // The row background is filled once, then only cells with a
            // non-default background paint their own cell background before
            // the foreground mask is blitted (avoids per-glyph fills).
            canvas.fill_rect(row_rect, self.row_band(r));
            let mut cursor_cell: Option<(u32, Cell)> = None;
            {
                let line = self.source_line(r);
                if let Some(line) = line {
                    for (c, cell) in line.cells.iter().enumerate().take(cols) {
                        if cell.ch == CONT || font::is_zero_width(cell.ch) {
                            continue;
                        }
                        let Some(x) = rect.x.checked_add((c as u32).saturating_mul(fw)) else {
                            break;
                        };
                        if x >= rect.x.saturating_add(rect.w) {
                            break;
                        }
                        if cell.bg != default_bg {
                            let cells = font::char_cells(cell.ch).max(1) as u32;
                            canvas.fill_rect(
                                Rect {
                                    x,
                                    y,
                                    w: fw.saturating_mul(cells),
                                    h: fh,
                                },
                                cell.bg,
                            );
                        }
                        canvas.blit_glyph_fg(font, x, y, cell.ch, cell.fg);
                    }
                }
                // Draw the cursor block when live and visible.
                if self.cursor_visible
                    && self.scroll_offset == 0
                    && self.cursor_row == r
                    && self.cursor_col < cols
                {
                    if let Some(cell) = self
                        .screen
                        .get(r)
                        .and_then(|line| line.cells.get(self.cursor_col))
                        .copied()
                    {
                        if cell.ch != CONT {
                            let x = rect
                                .x
                                .saturating_add((self.cursor_col as u32).saturating_mul(fw));
                            cursor_cell = Some((x, cell));
                        }
                    }
                }
                if let Some((x, cell)) = cursor_cell {
                    let inv_fg = if cell.bg == cell.fg {
                        default_bg
                    } else {
                        cell.bg
                    };
                    let cursor_bg = if cell.ch == ' ' { default_fg } else { cell.fg };
                    let cells = font::char_cells(cell.ch).max(1) as u32;
                    canvas.fill_rect(
                        Rect {
                            x,
                            y,
                            w: fw.saturating_mul(cells),
                            h: fh,
                        },
                        cursor_bg,
                    );
                    canvas.blit_glyph_fg(font, x, y, cell.ch, inv_fg);
                }
            }
            if was_dirty {
                if let Some(prev) = union {
                    let x2 = prev
                        .x
                        .saturating_add(prev.w)
                        .max(visible.x.saturating_add(visible.w));
                    let y2 = prev
                        .y
                        .saturating_add(prev.h)
                        .max(visible.y.saturating_add(visible.h));
                    let x = prev.x.min(visible.x);
                    let yy = prev.y.min(visible.y);
                    union = Some(Rect {
                        x,
                        y: yy,
                        w: x2.saturating_sub(x),
                        h: y2.saturating_sub(yy),
                    });
                } else {
                    union = Some(visible);
                }
            }
            let fully_visible = clip.x <= row_rect.x
                && clip.y <= row_rect.y
                && clip.x.saturating_add(clip.w) >= row_rect.x.saturating_add(row_rect.w)
                && clip.y.saturating_add(clip.h) >= row_rect.y.saturating_add(row_rect.h);
            if fully_visible {
                self.dirty[r] = false;
            }
        }
        union
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::canvas::Canvas;
    use platform_api::{FramebufferInfo, PixelFormat};

    fn grid(cols: usize, rows: usize, history: usize) -> TextGrid {
        TextGrid::new(cols, rows, history, 0x00FF00, 0x000000)
    }

    fn row_strings(g: &TextGrid) -> Vec<String> {
        (0..g.rows()).map(|r| g.row_text(r)).collect()
    }

    #[test]
    fn wraps_long_words_at_column_boundary_like_before() {
        let mut g = grid(5, 3, 4);
        g.write_str("abcdefghij");
        assert_eq!(g.row_text(0), "abcde");
        assert_eq!(g.row_text(1), "fghij");
        assert_eq!(g.row_text(2), "");
        assert_eq!(g.cursor(), (2, 0));
    }

    #[test]
    fn wraps_at_spaces_instead_of_mid_word() {
        let mut g = grid(8, 4, 4);
        g.write_str("hello world");
        assert_eq!(row_strings(&g), vec!["hello", "world", "", ""]);
        // Streaming split tokens must give the same result as one string.
        let mut h = grid(8, 4, 4);
        for tok in ["hello", " wo", "rld"] {
            h.write_str(tok);
        }
        assert_eq!(row_strings(&h), vec!["hello", "world", "", ""]);
        // Words exactly filling a line do not carry a leading space.
        let mut k = grid(5, 4, 4);
        k.write_str("12345 678");
        assert_eq!(row_strings(&k), vec!["12345", "678", "", ""]);
    }

    #[test]
    fn only_words_longer_than_line_hard_break() {
        let mut g = grid(6, 4, 4);
        g.write_str("hi abcdefghij ok");
        assert_eq!(row_strings(&g), vec!["hi", "abcdef", "ghij", "ok"]);
    }

    #[test]
    fn wide_glyphs_count_two_cells_and_text_round_trips() {
        let mut g = grid(5, 3, 4);
        g.write_str("中文字符");
        assert_eq!(g.row_text(0), "中文");
        assert_eq!(g.row_text(1), "字符");
        // Second cell of a wide glyph is a continuation marker.
        assert_eq!(g.cell(0, 0).unwrap().ch, '中');
        assert_eq!(g.cell(0, 1).unwrap().ch, CONT);
        assert_eq!(g.cell(0, 2).unwrap().ch, '文');
        // A wide glyph on a 1-cell grid falls back to U+FFFD.
        let mut narrow = grid(1, 2, 2);
        narrow.write_str("中");
        assert_eq!(narrow.row_text(0), "\u{FFFD}");
    }

    #[test]
    fn empty_streaming_and_malformed_bytes_do_not_panic() {
        let mut g = grid(12, 4, 4);
        g.write_str("");
        assert_eq!(g.row_text(0), "");
        let mut g = grid(12, 4, 4);
        g.write_bytes(b"ok\xFF", 0xFF0000, 0);
        g.write_bytes(&[0xE2, 0x96], 0xFF0000, 0);
        g.write_bytes(&[0x81], 0xFF0000, 0);
        g.write_bytes(b" tail", 0xFF0000, 0);
        g.finish_bytes(0xFF0000, 0);
        assert_eq!(g.row_text(0), "ok\u{FFFD}▁ tail");
        // Truncated sequence at finish becomes one replacement char.
        let mut t = grid(8, 2, 2);
        t.write_bytes(&[0xE2, 0x96], 0, 0);
        t.finish_bytes(0, 0);
        assert_eq!(t.row_text(0), "\u{FFFD}");
    }

    #[test]
    fn combining_marks_and_odd_controls_are_ignored_by_width() {
        let mut g = grid(4, 2, 2);
        g.write_str("e\u{301}abc");
        // e + combining mark occupies one cell, a/b/c follow, then wrap.
        assert_eq!(g.row_text(0), "eabc");
        let mut h = grid(4, 2, 2);
        h.write_str("\r\u{200b}\u{7F}");
        assert_eq!(h.row_text(0), "");
        assert_eq!(h.cursor(), (0, 0));
    }

    #[test]
    fn resize_reflows_soft_wrapped_lines_stably() {
        let mut g = grid(5, 4, 4);
        g.write_str("hello world again");
        assert_eq!(row_strings(&g), vec!["hello", "world", "again", ""]);
        g.resize(11, 4, 4);
        assert_eq!(row_strings(&g), vec!["hello world", "again", "", ""]);
        g.resize(5, 4, 4);
        assert_eq!(row_strings(&g), vec!["hello", "world", "again", ""]);
        // Hard newlines remain hard boundaries across resize.
        let mut h = grid(4, 4, 4);
        h.write_str("ab\ncd");
        h.resize(8, 4, 4);
        assert_eq!(row_strings(&h), vec!["ab", "cd", "", ""]);
    }

    #[test]
    fn explicit_newlines_scroll_with_bounded_history() {
        let mut g = grid(4, 2, 2);
        g.write_str("a\nb\nc\nd\ne");
        assert_eq!(g.row_text(0), "d");
        assert_eq!(g.row_text(1), "e");
        assert_eq!(g.history_len(), 2);
        g.write_str("\nf\ng");
        assert_eq!(g.history_len(), 2);
        assert_eq!(g.row_text(0), "f");
        assert_eq!(g.row_text(1), "g");
    }

    #[test]
    fn scrollback_view_shows_history_and_returns_to_live() {
        let mut g = grid(4, 2, 4);
        g.write_str("1\n2\n3\n4");
        assert_eq!(row_strings(&g), vec!["3", "4"]);
        assert_eq!(g.history_len(), 2);
        g.scroll_up(1);
        assert_eq!(g.scroll_offset(), 1);
        assert_eq!(g.row_text(0), "2");
        assert_eq!(g.row_text(1), "3");
        g.scroll_up(99);
        assert_eq!(g.row_text(0), "1");
        assert_eq!(g.row_text(1), "2");
        g.scroll_down(1);
        assert_eq!(g.row_text(0), "2");
        assert_eq!(g.row_text(1), "3");
        g.scroll_to_bottom();
        assert_eq!(row_strings(&g), vec!["3", "4"]);
    }

    #[test]
    fn colour_attributes_are_stored_per_cell() {
        let mut g = grid(6, 2, 2);
        g.write_styled("hi", 0x112233, 0x445566);
        g.write_styled("!", 0xAABBCC, 0xDDEEFF);
        let a = g.cell(0, 0).unwrap();
        let b = g.cell(0, 1).unwrap();
        let c = g.cell(0, 2).unwrap();
        assert_eq!((a.ch, a.fg, a.bg), ('h', 0x112233, 0x445566));
        assert_eq!((b.ch, b.fg, b.bg), ('i', 0x112233, 0x445566));
        assert_eq!((c.ch, c.fg, c.bg), ('!', 0xAABBCC, 0xDDEEFF));
    }

    #[test]
    fn dirty_rows_track_only_changed_rows_and_render_clears_them() {
        let mut g = grid(8, 4, 4);
        assert_eq!(g.dirty_bounds(), Some((0, 3)));
        let inf = FramebufferInfo {
            width: 8 * 8,
            height: 4 * 16,
            stride_bytes: 8 * 8 * 4,
            format: PixelFormat::Xrgb8888,
        };
        let mut pixels = vec![0u8; (inf.stride_bytes * inf.height) as usize];
        {
            let mut c = Canvas::new(&mut pixels, inf);
            let drawn = g.render(
                &mut c,
                Rect {
                    x: 0,
                    y: 0,
                    w: inf.width,
                    h: inf.height,
                },
                BitmapFont::Spleen8x16,
            );
            assert!(drawn.is_some());
        }
        assert_eq!(g.dirty_bounds(), None);
        // Writing one character with hidden cursor dirties only row 0.
        g.write_str("x");
        assert_eq!(g.dirty_rows(), &[true, false, false, false]);
        {
            let mut c = Canvas::new(&mut pixels, inf);
            let dirty = g
                .render(
                    &mut c,
                    Rect {
                        x: 0,
                        y: 0,
                        w: inf.width,
                        h: inf.height,
                    },
                    BitmapFont::Spleen8x16,
                )
                .unwrap();
            assert_eq!(dirty.h, 16);
        }
        assert_eq!(g.dirty_bounds(), None);
        // Wrapping writes row 0 and row 1 only.
        g.write_str("123456789");
        assert_eq!(g.dirty_rows(), &[true, true, false, false]);
        // Scrolling history marks every row dirty.
        g.clear();
        assert_eq!(g.dirty_rows(), &[true, true, true, true]);
    }

    #[test]
    fn dirty_rows_outside_canvas_clip_stay_dirty() {
        let mut g = grid(4, 3, 2);
        let inf = FramebufferInfo {
            width: 32,
            height: 48,
            stride_bytes: 32 * 4,
            format: PixelFormat::Xrgb8888,
        };
        let mut pixels = vec![0u8; (inf.stride_bytes * inf.height) as usize];
        {
            let mut c = Canvas::new(&mut pixels, inf);
            c.set_clip(Rect {
                x: 0,
                y: 0,
                w: 32,
                h: 16,
            });
            let _ = g.render(
                &mut c,
                Rect {
                    x: 0,
                    y: 0,
                    w: 32,
                    h: 48,
                },
                BitmapFont::Spleen8x16,
            );
        }
        assert_eq!(g.dirty_rows(), &[false, true, true]);
    }

    #[test]
    fn history_memory_is_bounded_across_many_writes() {
        let mut g = grid(10, 4, 8);
        for i in 0..10_000u32 {
            let mut s = String::new();
            use core::fmt::Write;
            let _ = writeln!(&mut s, "{}", i % 1000);
            g.write_str(&s);
        }
        assert_eq!(g.history_len(), 8);
        assert_eq!(g.rows(), 4);
        assert_eq!(g.cols(), 10);
    }

    #[test]
    fn resize_preserves_retained_rows() {
        let mut g = grid(4, 3, 4);
        g.write_str("abcdefg");
        assert_eq!(row_strings(&g), vec!["abcd", "efg", ""]);
        g.resize(8, 2, 4);
        // Soft-wrapped word is reflowed at the new width (stable reflow).
        assert_eq!(g.row_text(0), "abcdefg");
        assert_eq!(g.row_text(1), "");
    }
}
