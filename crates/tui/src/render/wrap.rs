//! Word-aware wrapping helper shared by text blocks and tested alongside
//! [`crate::render::text_grid::TextGrid`].
//!
//! Break at spaces, hard-break only words wider than the line, count wide
//! glyphs as two cells and keep combining marks attached to their base
//! character without consuming a cell.

use super::font;
use alloc::string::String;
use alloc::vec::Vec;

fn trimmed(s: &str) -> &str {
    s.trim_end_matches(' ')
}

fn cells_width(chars: &[char]) -> usize {
    chars.iter().map(|&c| font::char_cells(c)).sum()
}

fn emit_chars<F: FnMut(&str)>(chars: &[char], emit: &mut F) {
    let mut s = String::with_capacity(chars.len());
    for &c in chars {
        s.push(c);
    }
    let out = trimmed(&s);
    emit(out);
}

/// Wraps one logical line into segments, emitting each segment to `emit`.
/// The input must not contain `\n`; use [`wrap_text`] for multi-line text.
/// An empty line emits one empty segment.
pub fn wrap_line<F: FnMut(&str)>(line: &str, cols: usize, mut emit: F) {
    let cols = cols.max(1);
    if line.is_empty() {
        emit("");
        return;
    }
    let mut cur: Vec<char> = Vec::new();
    let mut cur_w = 0usize;
    let mut emitted_any = false;

    for raw_ch in line.chars() {
        if raw_ch == '\r' {
            continue;
        }
        if raw_ch == '\t' {
            // Expand tabs to the next 4-column stop within the current line.
            let spaces = 4 - (cur_w % 4);
            for _ in 0..spaces {
                push_char(' ', &mut cur, &mut cur_w, cols, &mut emit, &mut emitted_any);
            }
            continue;
        }
        if font::is_zero_width(raw_ch) {
            // Combining/format marks stay attached to the current prefix.
            cur.push(raw_ch);
            continue;
        }
        let mut ch = raw_ch;
        let mut w = font::char_cells(ch);
        if w == 0 {
            continue;
        }
        if w > cols {
            ch = '\u{FFFD}';
            w = 1;
        }
        push_char(ch, &mut cur, &mut cur_w, cols, &mut emit, &mut emitted_any);
        let _ = w;
    }
    if !cur.is_empty() || !emitted_any {
        emit_chars(&cur, &mut emit);
    }
}

fn push_char<F: FnMut(&str)>(
    ch: char,
    cur: &mut Vec<char>,
    cur_w: &mut usize,
    cols: usize,
    emit: &mut F,
    emitted_any: &mut bool,
) {
    let w = font::char_cells(ch).max(1);
    if *cur_w + w <= cols {
        cur.push(ch);
        *cur_w += w;
        return;
    }
    if ch == ' ' {
        // The space that would overflow is the line break.
        emit_chars(cur, emit);
        *emitted_any = true;
        cur.clear();
        *cur_w = 0;
        return;
    }
    // Overflow with a non-space: try to break at the last space.
    loop {
        if *cur_w + w <= cols {
            break;
        }
        if let Some(pos) = cur.iter().rposition(|&c| c == ' ') {
            let prefix_non_space = cur[..pos].iter().any(|&c| c != ' ');
            if prefix_non_space {
                emit_chars(&cur[..pos], emit);
                *emitted_any = true;
            }
            let rest: Vec<char> = cur[pos + 1..]
                .iter()
                .copied()
                .skip_while(|&c| c == ' ')
                .collect();
            *cur = rest;
            *cur_w = cells_width(cur);
            if *cur_w + w <= cols {
                break;
            }
            if cur.is_empty() {
                break;
            }
        } else {
            // Hard break a word longer than a line.
            if !cur.is_empty() {
                emit_chars(cur, emit);
                *emitted_any = true;
            }
            cur.clear();
            *cur_w = 0;
            break;
        }
    }
    cur.push(ch);
    *cur_w += w;
}

/// Wraps multi-line text, appending each wrapped line to `out`.
pub fn wrap_text(text: &str, cols: usize, out: &mut Vec<String>) {
    for line in text.split('\n') {
        wrap_line(line, cols, |seg| out.push(String::from(seg)));
    }
}

/// Convenience allocating wrapper around [`wrap_text`].
pub fn wrap_to_vec(text: &str, cols: usize) -> Vec<String> {
    let mut out = Vec::new();
    wrap_text(text, cols, &mut out);
    out
}

/// Total cell width of `text` (wide glyphs 2, combining marks 0).
pub fn display_width(text: &str) -> usize {
    text.chars().map(font::char_cells).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_yields_one_empty_line() {
        assert_eq!(wrap_to_vec("", 10), alloc::vec![String::new()]);
        let mut v = Vec::new();
        wrap_text("", 10, &mut v);
        assert_eq!(v, alloc::vec![String::new()]);
    }

    #[test]
    fn breaks_at_spaces_before_hard_breaking() {
        assert_eq!(
            wrap_to_vec("hello world again", 11),
            alloc::vec![String::from("hello world"), String::from("again")]
        );
        assert_eq!(
            wrap_to_vec("one two three four", 7),
            alloc::vec![
                String::from("one two"),
                String::from("three"),
                String::from("four")
            ]
        );
    }

    #[test]
    fn hard_breaks_only_words_longer_than_a_line() {
        assert_eq!(
            wrap_to_vec("abcdefghij", 4),
            alloc::vec![
                String::from("abcd"),
                String::from("efgh"),
                String::from("ij")
            ]
        );
        assert_eq!(
            wrap_to_vec("hi abcdefghij ok", 4),
            alloc::vec![
                String::from("hi"),
                String::from("abcd"),
                String::from("efgh"),
                String::from("ij"),
                String::from("ok")
            ]
        );
    }

    #[test]
    fn wide_cjk_wraps_on_cell_width() {
        // Each hanzi is 2 cells wide; 5 cells fit two hanzi per line.
        assert_eq!(
            wrap_to_vec("中文字符测试", 5),
            alloc::vec![
                String::from("中文"),
                String::from("字符"),
                String::from("测试")
            ]
        );
        // A single wide glyph on a 1-cell line falls back to U+FFFD.
        assert_eq!(wrap_to_vec("中", 1), alloc::vec![String::from("\u{FFFD}")]);
    }

    #[test]
    fn combining_and_control_marks_do_not_consume_cells() {
        assert_eq!(display_width("e\u{301}x"), 2);
        assert_eq!(
            wrap_to_vec("e\u{301}xyz", 3),
            alloc::vec![String::from("e\u{301}xy"), String::from("z")]
        );
        let odd = "a\r\nb\u{200b}c\u{0}";
        let wrapped = wrap_to_vec(odd, 4);
        assert!(!wrapped.is_empty());
    }
}
