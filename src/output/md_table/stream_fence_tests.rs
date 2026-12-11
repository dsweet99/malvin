use super::stream::{MdPiece, format_markdown_document};
use crate::ansi_strip::strip_ansi_escapes;
use crate::output::{
    DO_DM_TEST_LOCK, STDOUT_LOG_TEST_LOCK, WHO_M, enable_stdout_capture,
    flush_formatted_markdown_tables, init_stdout_style_for_test, print_stdout_line_with_markdown,
    set_do_dm_stdout_mode, take_captured_stdout,
};
use crate::sync_recover::MutexExt;

fn pieces(text: &str) -> Vec<String> {
    format_markdown_document(text, 80)
        .into_iter()
        .map(|piece| match piece {
            MdPiece::Source(line) => format!("md: {line}"),
            MdPiece::Rendered(line) => format!("table: {line}"),
            MdPiece::Code { lang, text } => format!("code[{lang}]: {text}"),
        })
        .collect()
}

fn shown_lines(text: &str) -> Vec<String> {
    let _dm = DO_DM_TEST_LOCK.lock_recover();
    let _guard = STDOUT_LOG_TEST_LOCK.lock_recover();
    set_do_dm_stdout_mode(false);
    init_stdout_style_for_test(true);
    enable_stdout_capture();
    print_stdout_line_with_markdown(WHO_M, text, true);
    flush_formatted_markdown_tables();
    strip_ansi_escapes(&take_captured_stdout())
        .lines()
        .map(|line| {
            line.split_once('|')
                .map_or(line, |(_, rest)| rest)
                .to_string()
        })
        .collect()
}

const NESTED: &str = "````markdown\n```python\ndef f(*args, **kwargs):\n# setup\n```\n````\nDone.";
const INFO_LINE_INSIDE: &str = "```sh\necho hi\n```bash\n```\n**Done.**";
const TILDE: &str = "~~~python\n# not a heading\n~~~\nafter";

#[test]
fn a_shorter_inner_fence_does_not_close_a_longer_outer_fence() {
    assert_eq!(
        pieces(NESTED),
        [
            "md: ````markdown",
            "code[markdown]: ```python",
            "code[markdown]: def f(*args, **kwargs):",
            "code[markdown]: # setup",
            "code[markdown]: ```",
            "md: ````",
            "md: Done.",
        ]
    );
}

#[test]
fn a_fence_line_with_an_info_string_does_not_close_a_block() {
    assert_eq!(
        pieces(INFO_LINE_INSIDE),
        [
            "md: ```sh",
            "code[sh]: echo hi",
            "code[sh]: ```bash",
            "md: ```",
            "md: **Done.**",
        ]
    );
}

#[test]
fn tilde_fences_open_and_close_a_code_block() {
    assert_eq!(
        pieces(TILDE),
        [
            "md: ~~~python",
            "code[python]: # not a heading",
            "md: ~~~",
            "md: after"
        ]
    );
}

#[test]
fn a_line_of_inline_triple_backtick_code_is_not_a_fence() {
    assert_eq!(pieces("```a`b```\nprose"), ["md: ```a`b```", "md: prose"]);
}

#[test]
fn nested_fence_code_and_the_prose_after_it_are_displayed_faithfully() {
    let nested = shown_lines(NESTED);
    assert!(
        nested.iter().any(|l| l == "def f(*args, **kwargs):"),
        "{nested:#?}"
    );
    assert!(nested.iter().any(|l| l == "# setup"), "{nested:#?}");
    let after = shown_lines(INFO_LINE_INSIDE);
    assert_eq!(
        after.last().map(String::as_str),
        Some("Done."),
        "{after:#?}"
    );
}
