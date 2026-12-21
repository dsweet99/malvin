pub const MALVIN_DONE: &str = "__MALVIN_DONE__";
pub const DM_START: &str = "__MALVIN_DM_START__";
pub const DM_END: &str = "__MALVIN_DM_END__";

#[must_use]
pub fn is_sentinel_line(line: &str, marker: &str) -> bool {
    line.trim_ascii() == marker
}

#[cfg(test)]
#[path = "sentinel_tests.rs"]
mod sentinel_tests;
