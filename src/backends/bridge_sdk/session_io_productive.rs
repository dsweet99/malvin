use super::bridge_sdk::stream_log::StreamLog;
use crate::sync_recover::MutexExt;

pub(crate) fn tools_in_flight(session: &StreamLog) -> bool {
    !session.tool_starts.lock_recover().is_empty()
}
