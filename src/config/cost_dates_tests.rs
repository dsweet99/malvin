use chrono::NaiveDate;

use super::{costs_are_stale, format_costs_date, local_today, parse_costs_updated};

fn day(year: i32, month: u32, day_of_month: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day_of_month).expect("calendar date")
}

fn table(body: &str) -> toml::map::Map<String, toml::Value> {
    toml::from_str(body).expect("toml table")
}

#[test]
fn costs_updated_accepts_native_and_quoted_dates_and_rejects_others() {
    let want = Some(day(2026, 12, 22));
    assert_eq!(
        parse_costs_updated(&table("costs_updated = 2026-12-22")),
        Ok(want)
    );
    assert_eq!(
        parse_costs_updated(&table("costs_updated = \"2026-12-22\"")),
        Ok(want)
    );
    assert_eq!(
        parse_costs_updated(&table("usd_per_megatoken_in = 1.0")),
        Ok(None)
    );
    for bad in [
        "costs_updated = 20261222",
        "costs_updated = \"last week\"",
        "costs_updated = 2026-12-22T10:00:00",
        "costs_updated = 2026-02-30",
    ] {
        let Ok(parsed) = toml::from_str::<toml::map::Map<String, toml::Value>>(bad) else {
            continue;
        };
        let err = parse_costs_updated(&parsed).expect_err(bad);
        assert!(err.contains("costs_updated must be a date"), "{bad}: {err}");
    }
}

#[test]
fn rates_become_stale_exactly_one_calendar_month_after_their_date() {
    let added = day(2026, 11, 22);
    assert!(!costs_are_stale(Some(added), day(2026, 12, 21)));
    assert!(costs_are_stale(Some(added), day(2026, 12, 22)));
    assert!(costs_are_stale(Some(added), day(2027, 6, 1)));
    assert!(!costs_are_stale(Some(day(2027, 1, 5)), day(2026, 12, 22)));
}

#[test]
fn month_end_dates_clamp_and_missing_dates_are_stale() {
    let jan31 = day(2027, 1, 31);
    assert!(!costs_are_stale(Some(jan31), day(2027, 2, 27)));
    assert!(costs_are_stale(Some(jan31), day(2027, 2, 28)));
    assert!(costs_are_stale(None, day(2026, 12, 22)));
}

#[test]
fn dates_format_as_iso_calendar_dates() {
    assert_eq!(format_costs_date(day(2027, 3, 4)), "2027-03-04");
    assert!(local_today() > day(2026, 1, 1));
}
