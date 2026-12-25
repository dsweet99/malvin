use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimedOut;

fn deadline_after(wait: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(wait)
        .unwrap_or_else(|| now + Duration::from_hours(24 * 365))
}

fn next_sleep(deadline: Instant, interval: Duration) -> Option<Duration> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    (!remaining.is_zero()).then(|| interval.min(remaining))
}

pub fn poll_until<T>(
    wait: Duration,
    interval: Duration,
    mut probe: impl FnMut() -> Option<T>,
) -> Result<T, TimedOut> {
    let deadline = deadline_after(wait);
    loop {
        if let Some(value) = probe() {
            return Ok(value);
        }
        let Some(pause) = next_sleep(deadline, interval) else {
            return Err(TimedOut);
        };
        std::thread::sleep(pause);
    }
}

pub async fn poll_until_async<T>(
    wait: Duration,
    interval: Duration,
    mut probe: impl FnMut() -> Option<T>,
) -> Result<T, TimedOut> {
    let deadline = deadline_after(wait);
    loop {
        if let Some(value) = probe() {
            return Ok(value);
        }
        let Some(pause) = next_sleep(deadline, interval) else {
            return Err(TimedOut);
        };
        tokio::time::sleep(pause).await;
    }
}

#[cfg(test)]
mod tests {
    use super::{TimedOut, deadline_after, poll_until, poll_until_async};
    use std::time::{Duration, Instant};

    #[test]
    fn returns_first_ready_value() {
        let mut calls = 0;
        let got = poll_until(Duration::from_secs(5), Duration::from_millis(1), || {
            calls += 1;
            (calls == 3).then_some(calls)
        });
        assert_eq!(got, Ok(3));
    }

    #[test]
    fn times_out_without_overshooting_and_probes_at_the_deadline() {
        let start = Instant::now();
        let mut calls = 0;
        let got: Result<(), _> =
            poll_until(Duration::from_millis(30), Duration::from_secs(10), || {
                calls += 1;
                None
            });
        assert_eq!(got, Err(TimedOut));
        assert!(start.elapsed() < Duration::from_secs(2));
        assert_eq!(calls, 2, "once at the start, once at the deadline");
    }

    #[test]
    fn zero_wait_probes_exactly_once() {
        let mut calls = 0;
        let got: Result<(), _> = poll_until(Duration::ZERO, Duration::from_millis(1), || {
            calls += 1;
            None
        });
        assert_eq!((got, calls), (Err(TimedOut), 1));
    }

    #[test]
    fn unrepresentable_wait_gets_a_far_deadline_instead_of_panicking() {
        let remaining = deadline_after(Duration::MAX).saturating_duration_since(Instant::now());
        assert!(remaining > Duration::from_hours(24 * 364), "{remaining:?}");
    }

    #[tokio::test]
    async fn async_variant_matches_sync_behaviour() {
        let mut calls = 0;
        let got = poll_until_async(Duration::from_secs(5), Duration::from_millis(1), || {
            calls += 1;
            (calls == 2).then_some("ok")
        })
        .await;
        assert_eq!(got, Ok("ok"));
        let late: Result<(), _> =
            poll_until_async(Duration::from_millis(5), Duration::from_millis(1), || None).await;
        assert_eq!(late, Err(TimedOut));
    }
}
