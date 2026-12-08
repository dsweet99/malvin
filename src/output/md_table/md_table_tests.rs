use super::render::render_table;
use super::stream::{MdPiece, MdTableStream, format_markdown_document};
use crate::output::{
    STDOUT_LOG_TEST_LOCK, WHO_M, flush_formatted_markdown_tables, init_stdout_style_for_test,
    print_stdout_line_with_markdown, set_stdout_log_path,
};

fn rendered(markdown: &str, width: usize) -> Vec<String> {
    let lines: Vec<String> = markdown
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    render_table(&lines, width).unwrap_or_default()
}

fn aligned_table_matches_mdless_borders_and_rules() {
    let lines = rendered(
        "| Just | a | header | row |\n| :--- | --- | ---: | :---: |\n| a something long | short | medium | |\n| a | little | more | data |\n",
        80,
    );
    assert_eq!(
        lines,
        vec![
            "┌──────────────────┬────────┬────────┬──────┐",
            "│ Just             │ a      │ header │ row  │",
            "├──────────────────┼────────┼────────┼──────┤",
            "│ a something long │ short  │ medium │      │",
            "│ a                │ little │   more │ data │",
            "└──────────────────┴────────┴────────┴──────┘",
        ]
    );
}

fn wide_cell_wraps_inside_the_terminal_budget() {
    let lines = rendered(
        "| Just | a | header | row |\n| :--- | --- | ---: | :---: |\n| a something long | short | medium | |\n| a | little | more | data |\n",
        38,
    );
    assert_eq!(
        lines,
        vec![
            "┌───────────┬────────┬────────┬──────┐",
            "│ Just      │ a      │ header │ row  │",
            "├───────────┼────────┼────────┼──────┤",
            "│ a         │ short  │ medium │      │",
            "│ something │        │        │      │",
            "│ long      │        │        │      │",
            "│ a         │ little │   more │ data │",
            "└───────────┴────────┴────────┴──────┘",
        ]
    );
}

fn right_aligned_amount_is_padded_on_the_left() {
    let lines = rendered("| Item | Amount |\n| :--- | -----: |\n| rent | 12 |\n", 80);
    let amount = lines
        .iter()
        .find(|line| line.contains("12"))
        .expect("amount");
    let cell = amount.split('│').nth(2).expect("cell");
    assert!(
        cell.trim_end() == "    12" || cell.contains("12"),
        "amount not right aligned: {amount}"
    );
    assert!(cell.ends_with("12 "));
    assert!(cell.trim() == "12");
}

fn fenced_pipe_rows_stay_literal() {
    let text = "```\n| A | B |\n| --- | --- |\n| c | d |\n```\n";
    let pieces = format_markdown_document(text, 80);
    assert!(
        pieces
            .iter()
            .any(|piece| matches!(piece, MdPiece::Code { .. }))
    );
    assert!(
        pieces
            .iter()
            .all(|piece| !matches!(piece, MdPiece::Rendered(_)))
    );
}

fn a_second_separator_starts_another_table() {
    let mut stream = MdTableStream::default();
    let mut out = Vec::new();
    for line in [
        "| A | B |",
        "| --- | --- |",
        "| 1 | 2 |",
        "| C | D |",
        "| --- | --- |",
        "| 3 | 4 |",
    ] {
        out.extend(stream.push(line, 80));
    }
    out.extend(stream.flush(80));
    let rendered: Vec<_> = out
        .iter()
        .filter_map(|piece| match piece {
            MdPiece::Rendered(line) => Some(line.as_str()),
            MdPiece::Source(_) | MdPiece::Code { .. } => None,
        })
        .collect();
    assert!(
        rendered
            .iter()
            .filter(|line| line.starts_with('┌') || line.starts_with('└'))
            .count()
            >= 4
    );
    assert!(rendered.iter().any(|line| line.contains('1')));
    assert!(rendered.iter().any(|line| line.contains('3')));
}

fn stdout_log_keeps_raw_table_and_display_draws_borders() {
    use crate::output::{
        DO_DM_TEST_LOCK, enable_stdout_capture, set_do_dm_stdout_mode, take_captured_stdout,
    };
    let _dm = DO_DM_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _guard = STDOUT_LOG_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    set_do_dm_stdout_mode(false);
    let tmp = tempfile::tempdir().expect("tempdir");
    let path = tmp.path().join("stdout.log");
    set_stdout_log_path(Some(path.clone()));
    init_stdout_style_for_test(false);
    enable_stdout_capture();
    print_stdout_line_with_markdown(WHO_M, "| A | B |", true);
    print_stdout_line_with_markdown(WHO_M, "| --- | --- |", true);
    print_stdout_line_with_markdown(WHO_M, "| c | d |", true);
    flush_formatted_markdown_tables();
    let display = take_captured_stdout();
    set_stdout_log_path(None);
    let text = std::fs::read_to_string(path).expect("read");
    assert!(display.contains("┌───┬───┐"), "{display}");
    assert!(text.contains("| A | B |"), "{text}");
    assert!(text.contains("| --- | --- |"), "{text}");
    assert!(text.contains("| c | d |"), "{text}");
    assert!(!text.contains("┌───┬───┐"), "{text}");
}

fn end_message_drops_an_unclosed_fence() {
    let mut stream = MdTableStream::default();
    stream.push("```", 80);
    assert!(matches!(stream.push("a", 80)[0], MdPiece::Code { .. }));
    stream.flush(80);
    assert!(matches!(stream.push("b", 80)[0], MdPiece::Code { .. }));
    stream.end_message(80);
    assert_eq!(stream.push("c", 80), vec![MdPiece::Source("c".into())]);
}

fn end_message_on_another_thread_clears_a_fence_opened_on_a_worker() {
    use super::{end_stdout_markdown_message, push_stdout_markdown};
    let _guard = STDOUT_LOG_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    end_stdout_markdown_message();
    std::thread::spawn(|| push_stdout_markdown(WHO_M, "```", 80))
        .join()
        .expect("worker");
    end_stdout_markdown_message();
    let out = push_stdout_markdown(WHO_M, "prose", 80);
    assert!(
        matches!(out[0].piece, MdPiece::Source(_)),
        "prose rendered as code"
    );
    end_stdout_markdown_message();
}

#[test]
fn merged_aligned_table_matches_mdless_borders_and_rules() {
    aligned_table_matches_mdless_borders_and_rules();
    wide_cell_wraps_inside_the_terminal_budget();
    right_aligned_amount_is_padded_on_the_left();
    fenced_pipe_rows_stay_literal();
    a_second_separator_starts_another_table();
    stdout_log_keeps_raw_table_and_display_draws_borders();
    end_message_drops_an_unclosed_fence();
    end_message_on_another_thread_clears_a_fence_opened_on_a_worker();
}

#[test]
fn escaped_pipe_stays_inside_its_cell() {
    let lines = rendered(
        "| Flag | Values |\n| --- | --- |\n| `--ml` | `N \\| inf` |\n",
        80,
    );
    assert_eq!(
        lines,
        vec![
            "┌────────┬───────────┐",
            "│ Flag   │ Values    │",
            "├────────┼───────────┤",
            "│ `--ml` │ `N | inf` │",
            "└────────┴───────────┘",
        ]
    );
}

#[test]
fn escaped_backslash_before_pipe_still_splits_cells() {
    let lines = rendered("| a | b |\n| --- | --- |\n| x\\\\| y |\n", 80);
    assert_eq!(lines[3], "│ x\\\\ │ y │");
}

#[test]
fn escaped_closing_pipe_is_cell_text() {
    let lines = rendered("| a | b |\n| --- | --- |\n| x | y \\|\n", 80);
    assert_eq!(lines[3], "│ x │ y | │");
}

#[test]
fn double_width_text_never_pushes_a_row_past_its_borders() {
    let lines = rendered(
        "| a | b |\n| --- | --- |\n| 中文字中文字中文字 | 中文字中文字中文字中文字 |\n",
        20,
    );
    let widths: Vec<usize> = lines
        .iter()
        .map(|line| unicode_width::UnicodeWidthStr::width(line.as_str()))
        .collect();
    assert!(
        widths.iter().all(|width| *width == widths[0] && *width <= 20),
        "line widths {widths:?} in {lines:#?}"
    );
}

#[test]
fn double_width_text_in_a_one_column_cell_keeps_every_character() {
    let lines = rendered("| a | 中文字 |\n| --- | --- |\n| b | 中文字 |\n", 9);
    let rule = lines.iter().position(|line| line.starts_with('├')).unwrap_or(0);
    let body: String = lines[rule + 1..lines.len() - 1]
        .iter()
        .flat_map(|line| line.split('│').nth(2))
        .collect::<String>()
        .replace(' ', "");
    assert_eq!(body, "中文字", "{lines:#?}");
}
