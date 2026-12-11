use super::{recolor_termimad_inline, recolor_termimad_text, show_code_line};

const KEYWORD: &str = "\x1b[38;2;203;166;247m";
const STRING: &str = "\x1b[38;2;166;227;161m";
const COMMENT: &str = "\x1b[38;2;108;112;134m";

#[test]
fn inline_rust_keywords_are_colored_and_backticks_are_removed() {
    let shown = recolor_termimad_inline("call `fn main()` now");
    assert!(!shown.contains('`'), "{shown:?}");
    assert!(shown.contains(KEYWORD), "{shown:?}");
    assert!(shown.contains("fn"), "{shown:?}");
    assert!(shown.contains("call"), "{shown:?}");
}

#[test]
fn list_item_backticks_are_highlighted() {
    let shown = recolor_termimad_text("- run `fn go()`", 80);
    assert!(!shown.contains('`'), "{shown:?}");
    assert!(shown.contains(KEYWORD), "{shown:?}");
    assert!(shown.contains("go"), "{shown:?}");
}

#[test]
fn keyword_phrase_without_punctuation_is_highlighted() {
    let shown = recolor_termimad_inline("use `let mut x`");
    assert!(!shown.contains('`'), "{shown:?}");
    assert!(shown.contains(KEYWORD), "{shown:?}");
    assert!(shown.contains("mut"), "{shown:?}");
}

#[test]
fn plain_backtick_span_uses_code_color() {
    let shown = recolor_termimad_inline("see `src/lib.rs`");
    assert!(!shown.contains('`'), "{shown:?}");
    assert!(
        shown.contains(crate::terminal_palette::ansi_accent()),
        "{shown:?}"
    );
    assert!(!shown.contains(KEYWORD), "{shown:?}");
}

#[test]
fn fenced_language_colors_strings_and_comments() {
    let shown = show_code_line("rust", "let name = \"ada\"; // hi", true);
    assert!(shown.contains(STRING), "{shown:?}");
    assert!(shown.contains(COMMENT), "{shown:?}");
    assert!(shown.contains(KEYWORD), "{shown:?}");
}

#[test]
fn color_off_keeps_the_code_line_plain() {
    let shown = show_code_line("rust", "fn main() {}", false);
    assert_eq!(shown, "fn main() {}");
}

fn comment_text(shown: &str) -> String {
    shown
        .split(COMMENT)
        .skip(1)
        .filter_map(|part| part.split('\x1b').next())
        .collect::<Vec<_>>()
        .join("|")
}

#[test]
fn only_real_comments_get_the_comment_color() {
    let cases = [
        ("bash", "curl https://example.com/a.json # fetch", "# fetch"),
        ("", "curl -sSL https://example.com/install.sh | sh", ""),
        ("yaml", "url: http://localhost:8080/api", ""),
        ("python", "half = n // 2  # floor", "# floor"),
        ("python", "path = base /* glob */", ""),
        ("bash", "echo ${#items[@]} files#1 done", ""),
        ("rust", "let x = 1; // hi", "// hi"),
        ("rust", "/* a */ fn f() {}", "/* a */"),
        ("", "x = 1 // note", "// note"),
    ];
    for (lang, line, want) in cases {
        let shown = show_code_line(lang, line, true);
        assert_eq!(comment_text(&shown), want, "lang={lang:?} line={line:?}");
    }
}

fn string_text(shown: &str) -> String {
    shown
        .split(STRING)
        .skip(1)
        .filter_map(|part| part.split('\x1b').next())
        .collect::<Vec<_>>()
        .join("|")
}

#[test]
fn rust_lifetimes_are_not_strings_but_char_literals_are() {
    let cases = [
        ("fn f<'a>(x: &'a str) -> &'a str { x } // ok", "", "// ok"),
        ("struct S<'de> { s: &'static str } // ok", "", "// ok"),
        ("'outer: loop { break 'outer; } // ok", "", "// ok"),
        ("let c = 'x'; // ok", "'x'", "// ok"),
        (
            r"let t = ['\n', '\'', '\u{1F600}', 'é'];",
            r"'\n'|'\''|'\u{1F600}'|'é'",
            "",
        ),
        ("let s = \"it's\"; // ok", "\"it's\"", "// ok"),
    ];
    for (line, strings, comment) in cases {
        let shown = show_code_line("rust", line, true);
        assert_eq!(string_text(&shown), strings, "strings in {line:?}");
        assert_eq!(comment_text(&shown), comment, "comment in {line:?}");
    }
}
