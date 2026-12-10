pub const TOOL_DISPLAY_MAX_WIDTH: usize = 60;
pub const TOOL_ELLIPSIS: &str = "...";

pub(crate) use crate::terminal_palette::{
    ANSI_BOLD, ANSI_DIM, ANSI_RESET, ansi_accent, ansi_error, ansi_tool_name,
};

pub fn shorten_middle(s: &str, max_width: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_width {
        return s.to_string();
    }
    let elen = TOOL_ELLIPSIS.chars().count();
    let keep = max_width.saturating_sub(elen);
    let front = keep / 2;
    let back = keep - front;
    let mut out: String = chars.iter().take(front).collect();
    out.push_str(TOOL_ELLIPSIS);
    out.extend(chars.iter().skip(chars.len().saturating_sub(back)));
    out
}
