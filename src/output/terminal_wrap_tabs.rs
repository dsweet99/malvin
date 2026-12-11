use std::borrow::Cow;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub(crate) fn char_display_cell(ch: char) -> usize {
    let w = UnicodeWidthChar::width(ch).unwrap_or(0);
    if w == 0 && !ch.is_whitespace() { 1 } else { w }
}

const TAB_STOP: usize = 8;

const fn next_tab_stop(col: usize) -> usize {
    (col / TAB_STOP + 1) * TAB_STOP
}

pub(crate) fn payload_display_width(prefix_len: usize, line: &str) -> usize {
    if !line.contains('\t') {
        return line.width();
    }
    let end = line.chars().fold(prefix_len, |col, ch| {
        if ch == '\t' {
            next_tab_stop(col)
        } else {
            col + char_display_cell(ch)
        }
    });
    end - prefix_len
}

pub(crate) fn expand_tabs(text: &str) -> Cow<'_, str> {
    if !text.contains('\t') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + TAB_STOP);
    let mut col = 0;
    for ch in text.chars() {
        if ch == '\t' {
            let stop = next_tab_stop(col);
            out.extend(std::iter::repeat_n(' ', stop - col));
            col = stop;
        } else {
            out.push(ch);
            col += char_display_cell(ch);
        }
    }
    Cow::Owned(out)
}
