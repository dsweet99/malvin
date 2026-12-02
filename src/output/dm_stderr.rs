const DETAIL_MAX_BYTES: usize = 180;

pub(crate) fn first_line_detail(stderr: &[u8]) -> String {
    let head = &stderr[..stderr.len().min(DETAIL_MAX_BYTES)];
    let text = String::from_utf8_lossy(head);
    let line = text.lines().next().unwrap_or("").trim();
    if line.is_empty() {
        String::new()
    } else {
        format!(": {line}")
    }
}

pub(crate) fn append_hook_log(summary: &str, stdout: &[u8], stderr: &[u8]) {
    let mut text = format!("{summary}\n");
    push_labeled(&mut text, "stdout", stdout);
    push_labeled(&mut text, "stderr", stderr);
    for line in text.lines() {
        super::style::append_stdout_log_line(&format!("dm-hook|{line}"));
    }
}

fn push_labeled(text: &mut String, label: &str, block: &[u8]) {
    if block.is_empty() {
        return;
    }
    text.push_str(label);
    text.push_str(":\n");
    text.push_str(&String::from_utf8_lossy(block));
    if !text.ends_with('\n') {
        text.push('\n');
    }
}
