
use chrono::{DateTime, NaiveDateTime, Utc};

pub(crate) const RUN_ID_STAMP_FORMAT: &str = "%Y%m%d_%H%M%S";
pub(crate) const RUN_ID_STAMP_LEN: usize = 15;
pub(crate) const RUN_ID_TOKEN_LEN: usize = 8;

#[must_use]
pub(crate) fn utc_name_stamp_now() -> String {
    Utc::now().format(RUN_ID_STAMP_FORMAT).to_string()
}

#[must_use]
pub(crate) fn parse_utc_name_stamp(stamp: &str) -> Option<DateTime<Utc>> {
    let naive = NaiveDateTime::parse_from_str(stamp, RUN_ID_STAMP_FORMAT).ok()?;
    Some(DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_stamp_round_trips_as_utc() {
        let before = Utc::now().timestamp();
        let stamp = utc_name_stamp_now();
        let after = Utc::now().timestamp();
        assert_eq!(stamp.len(), RUN_ID_STAMP_LEN);
        let parsed = parse_utc_name_stamp(&stamp).expect("parse").timestamp();
        assert!(before - 1 <= parsed && parsed <= after, "{stamp}");
    }
}
