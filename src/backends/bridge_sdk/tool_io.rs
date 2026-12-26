use std::collections::HashMap;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};

use serde_json::{Value, json};

use super::bridge_sdk::tool_io_text::{output_text, shortened};
use crate::backends::cursor_sdk::protocol::{BridgeEvent, ToolIo};
use crate::malvin_constants::TOOL_IO_JSONL;
use crate::secret_mask::SecretMasker;
use crate::sync_recover::MutexExt;

const OWNER_ONLY: u32 = 0o600;
pub struct ToolIoLog {
    path: PathBuf,
    masker: SecretMasker,
    recorded_inputs: Mutex<HashMap<String, Value>>,
    write_warning: Once,
}

struct Call<'a> {
    id: Option<&'a str>,
    name: Option<&'a str>,
    phase: &'a str,
    error: Option<&'a str>,
}

pub(crate) fn canonical_tool_phase(phase: &str) -> &str {
    match phase {
        "end" | "done" => "complete",
        other => other,
    }
}

impl ToolIoLog {
    #[must_use]
    pub fn beside_trace(trace: &Path, masker: SecretMasker) -> Self {
        Self {
            path: trace.with_file_name(TOOL_IO_JSONL),
            masker,
            recorded_inputs: Mutex::default(),
            write_warning: Once::new(),
        }
    }

    pub fn record(&self, event: &BridgeEvent) {
        match event {
            BridgeEvent::ToolCall {
                phase,
                name,
                tool_call_id,
                error,
                io,
                ..
            } => self.record_call(
                &Call {
                    id: tool_call_id.as_deref(),
                    name: name.as_deref(),
                    phase: canonical_tool_phase(phase),
                    error: error.as_deref(),
                },
                io,
            ),
            BridgeEvent::RunDone { .. } => self.recorded_inputs.lock_recover().clear(),
            _ => {}
        }
    }

    fn record_call(&self, call: &Call<'_>, io: &ToolIo) {
        let finished = match call.phase {
            "start" => false,
            "complete" | "error" => true,
            _ => return,
        };
        let new_input = self.take_new_input(call.id, io.input.as_ref(), finished);
        if !finished && new_input.is_none() {
            return;
        }
        let mut record = json!({
            "ts": crate::time_format::timestamp_now_string(),
            "toolCallId": call.id,
            "tool": crate::tool_summary::std_tool_name(call.name),
            "phase": call.phase,
        });
        if let Some(input) = new_input {
            record["input"] = self.masker.mask_value(&input);
        }
        if finished {
            self.add_result(&mut record, call.error, io);
        }
        if let Some(cut) = &io.backend_truncated {
            record["backendTruncated"] = cut.clone();
        }
        self.append(&record);
    }
    fn take_new_input(
        &self,
        id: Option<&str>,
        input: Option<&Value>,
        finished: bool,
    ) -> Option<Value> {
        let id = id.unwrap_or_default();
        let mut recorded = self.recorded_inputs.lock_recover();
        let new = input
            .filter(|input| recorded.get(id) != Some(*input))
            .cloned();
        if finished {
            recorded.remove(id);
        } else if let Some(input) = &new {
            recorded.insert(id.to_string(), input.clone());
        }
        drop(recorded);
        new
    }

    fn add_result(&self, record: &mut Value, error: Option<&str>, io: &ToolIo) {
        if let Some(output) = &io.output {
            let masked_before_any_cut = self.masker.mask_value(output);
            let text = output_text(&masked_before_any_cut);
            record["outputBytes"] = Value::from(text.len());
            let short = shortened(&text);
            record["outputShortened"] = Value::from(short.is_some());
            record["output"] = Value::from(short.unwrap_or(text));
        }
        if let Some(code) = io.exit_code {
            record["exitCode"] = Value::from(code);
        }
        if let Some(error) = error {
            let masked_before_any_cut = self.masker.mask_text(error);
            record["error"] =
                Value::from(shortened(&masked_before_any_cut).unwrap_or(masked_before_any_cut));
        }
    }

    fn append(&self, record: &Value) {
        let written = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(OWNER_ONLY)
            .open(&self.path)
            .and_then(|mut file| file.write_all(format!("{record}\n").as_bytes()));
        if let Err(e) = written {
            self.write_warning.call_once(|| {
                crate::output::print_log_warning(&format!(
                    "could not record tool inputs and outputs in {}: {e}",
                    self.path.display()
                ));
            });
        }
    }
}

#[cfg(test)]
#[path = "tool_io_tests.rs"]
mod tool_io_tests;
