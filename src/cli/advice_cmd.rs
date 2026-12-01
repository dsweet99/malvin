use std::io::{self, Write};

use crate::advice_registry::{advice_list_text, advice_text};
use crate::tag_list::write_body;

pub(crate) fn print_advice_list_to_writer(mut out: impl Write) -> Result<(), String> {
    out.write_all(advice_list_text().as_bytes())
        .map_err(|e| format!("stdout: {e}"))
}

pub(crate) fn print_advice_list() -> Result<(), String> {
    print_advice_list_to_writer(io::stdout().lock())
}

pub(crate) fn print_advice_to_writer(tag: &str, out: impl Write) -> Result<(), String> {
    write_body(out, advice_text(tag)?)
}

pub(crate) fn print_advice(tag: &str) -> Result<(), String> {
    print_advice_to_writer(tag, io::stdout().lock())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::advice_registry::advice_entries;

    fn doc_design_tag_prints_document_design() {
        let mut buf = Vec::new();
        print_advice_to_writer("doc_design", &mut buf).expect("print");
        let s = String::from_utf8(buf).expect("utf8");
        assert!(s.contains("Design for the Reader"));
        assert!(s.contains("Make Structure Visible"));
    }

    fn scholar_tag_prints_scholarly_advice() {
        let mut buf = Vec::new();
        print_advice_to_writer("scholar", &mut buf).expect("print");
        let s = String::from_utf8(buf).expect("utf8");
        assert!(s.contains("XYZ+1"));
        assert!(s.contains("Canonical structure"));
    }

    fn report_tag_prints_report_advice() {
        let mut buf = Vec::new();
        print_advice_to_writer("report", &mut buf).expect("print");
        let s = String::from_utf8(buf).expect("utf8");
        assert!(s.contains("concrete evidence"));
        assert!(s.contains("complete sentences"));
    }

    fn advice_list_prints_tag_colon_description_lines() {
        let mut buf = Vec::new();
        print_advice_list_to_writer(&mut buf).expect("list");
        let s = String::from_utf8(buf).expect("utf8");
        let lines: Vec<&str> = s.lines().collect();
        assert_eq!(
            lines[0], "Type `malvin --advice TAG` to see a full document.",
            "{s}"
        );
        assert_eq!(lines[1], "", "{s}");
        assert_eq!(lines[2], "TAG: Description", "{s}");
        assert!(!s.contains("List format"), "{s}");
        assert!(s.ends_with("\n\n"), "{s}");
        let expected: Vec<String> = advice_entries()
            .iter()
            .map(|e| format!("{}: {}", e.tag, e.description))
            .collect();
        assert_eq!(lines[3..lines.len() - 1], expected[..], "{s}");
        assert_eq!(lines.last(), Some(&""), "{s}");
    }

    #[test]
    fn merged_doc_design_tag_prints_document_design() {
        doc_design_tag_prints_document_design();
        scholar_tag_prints_scholarly_advice();
        report_tag_prints_report_advice();
        advice_list_prints_tag_colon_description_lines();
    }
}
