pub(super) fn split_cells(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let without_lead = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let inner = strip_closing_pipe(without_lead);
    let mut cells = vec![String::new()];
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        match (ch, cells.last_mut()) {
            ('|', _) => cells.push(String::new()),
            ('\\', Some(cell)) => push_escape(cell, chars.next()),
            (_, Some(cell)) => cell.push(ch),
            (_, None) => {}
        }
    }
    cells.iter().map(|cell| cell.trim().to_string()).collect()
}

fn push_escape(cell: &mut String, next: Option<char>) {
    match next {
        Some('|') => cell.push('|'),
        Some(other) => {
            cell.push('\\');
            cell.push(other);
        }
        None => cell.push('\\'),
    }
}

fn strip_closing_pipe(text: &str) -> &str {
    let Some(body) = text.strip_suffix('|') else {
        return text;
    };
    let backslashes = body.chars().rev().take_while(|ch| *ch == '\\').count();
    if backslashes % 2 == 1 { text } else { body }
}
