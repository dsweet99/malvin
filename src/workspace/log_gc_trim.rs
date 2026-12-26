use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::malvin_constants::{
    COMMAND_LOG, MAIN_DIR, QUALITY_GATES_LOG, REQUEST_SUMMARY_TXT, RUN_META_DIR, SANDBOX_OOM_JSON,
    STATUS_SUMMARY_TXT, STDOUT_LOG, TOOL_IO_JSONL, TRACE_JSONL,
};
use crate::output::print_log_warning;
use crate::run_timing::RUN_TIMING_JSON_FILE;
use crate::workspace::run_owner::OWNER_PID_FILE;
use crate::workspace::workspace_paths::WORK_DIR_MANIFEST;

const MAX_UNNAMED_FILE_BYTES: u64 = 64 * 1024;
const TRIM_MARKER: &str = "log_trim.txt";

const RECORDS_AT_TOP: [&str; 10] = [
    COMMAND_LOG,
    "prompts.log",
    "malvin_error.log",
    QUALITY_GATES_LOG,
    RUN_TIMING_JSON_FILE,
    REQUEST_SUMMARY_TXT,
    STATUS_SUMMARY_TXT,
    SANDBOX_OOM_JSON,
    WORK_DIR_MANIFEST,
    OWNER_PID_FILE,
];

fn has_affixes(name: &str, prefix: &str, suffix: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|rest| rest.ends_with(suffix))
}

pub(crate) fn is_run_record(relative: &Path) -> bool {
    let Some(name) = relative.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    match relative.parent().and_then(Path::to_str) {
        Some("") => {
            RECORDS_AT_TOP.contains(&name)
                || has_affixes(name, "", ".md")
                || has_affixes(name, "router_", ".log")
        }
        Some(MAIN_DIR) => [STDOUT_LOG, TRACE_JSONL, TOOL_IO_JSONL].contains(&name),
        Some(RUN_META_DIR) => name == "understanding.md" || has_affixes(name, "exp_log_", ".md"),
        _ => false,
    }
}

fn is_text(bytes: &[u8]) -> bool {
    !bytes.contains(&0) && std::str::from_utf8(bytes).is_ok()
}

fn is_small_text(path: &Path, len: u64) -> std::io::Result<bool> {
    Ok(len <= MAX_UNNAMED_FILE_BYTES && is_text(&std::fs::read(path)?))
}

#[derive(Debug, Default)]
struct Trim {
    run_dir: PathBuf,
    files: usize,
    bytes: u64,
    failure: Option<(PathBuf, std::io::Error)>,
}

impl Trim {
    fn note<T>(&mut self, path: &Path, outcome: std::io::Result<T>) -> Option<T> {
        match outcome {
            Ok(value) => Some(value),
            Err(e) => {
                if e.kind() != ErrorKind::NotFound && self.failure.is_none() {
                    self.failure = Some((path.to_path_buf(), e));
                }
                None
            }
        }
    }

    fn visit_dir(&mut self, dir: &Path) {
        let Some(entries) = self.note(dir, std::fs::read_dir(dir)) else {
            return;
        };
        for entry in entries {
            if let Some(entry) = self.note(dir, entry) {
                self.visit(&entry.path());
            }
        }
    }

    fn visit(&mut self, path: &Path) {
        let Some(meta) = self.note(path, std::fs::symlink_metadata(path)) else {
            return;
        };
        if meta.is_dir() {
            let files_before = self.files;
            self.visit_dir(path);
            if self.files > files_before {
                self.remove_dir_if_empty(path);
            }
        } else if meta.is_file() {
            self.visit_file(path, meta.len());
        }
    }

    fn visit_file(&mut self, path: &Path, len: u64) {
        if path.strip_prefix(&self.run_dir).is_ok_and(is_run_record) {
            return;
        }
        let keep = self.note(path, is_small_text(path, len));
        if keep == Some(false) && self.note(path, std::fs::remove_file(path)).is_some() {
            self.files += 1;
            self.bytes = self.bytes.saturating_add(len);
        }
    }

    fn remove_dir_if_empty(&mut self, dir: &Path) {
        match std::fs::remove_dir(dir) {
            Err(e) if e.kind() == ErrorKind::DirectoryNotEmpty => {}
            outcome => {
                self.note(dir, outcome);
            }
        }
    }

    fn write_marker(&mut self) {
        let marker = self.run_dir.join(TRIM_MARKER);
        let text = format!(
            "Trimmed at {} by malvin log GC: deleted {} files ({} bytes) that were binary or larger than {} bytes.\n",
            chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ"),
            self.files,
            self.bytes,
            MAX_UNNAMED_FILE_BYTES,
        );
        let written = std::fs::write(&marker, text);
        self.note(&marker, written);
    }
}

pub(crate) fn trim_run(run_dir: &Path) -> u64 {
    if run_dir.join(TRIM_MARKER).is_file() {
        return 0;
    }
    let mut trim = Trim {
        run_dir: run_dir.to_path_buf(),
        ..Trim::default()
    };
    trim.visit_dir(run_dir);
    if trim.failure.is_none() {
        trim.write_marker();
    }
    if let Some((path, e)) = &trim.failure {
        print_log_warning(&format!(
            "log GC could not finish trimming a run log, and will try again later: {}: {e}",
            path.display()
        ));
    }
    trim.bytes
}

#[cfg(test)]
#[path = "log_gc_trim_tests.rs"]
mod log_gc_trim_tests;
