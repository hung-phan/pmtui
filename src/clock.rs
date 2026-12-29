//! A minimal clock abstraction so the scheduler is deterministically testable.
//! Real code uses [`SystemClock`]; tests use `test_support::FakeClock`.

use std::time::{SystemTime, UNIX_EPOCH};

/// Wall-clock time in whole seconds since the Unix epoch.
pub type Epoch = i64;

/// Source of "now".
pub trait Clock: Send + Sync {
    fn now(&self) -> Epoch;
}

/// Real system clock.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Epoch {
        // A clock before 1970 is nonsensical here; clamp to 0 rather than panic.
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as Epoch)
            .unwrap_or(0)
    }
}

/// Seconds east of UTC for this machine, read once per process from `date +%z`.
///
/// ONE DEFINITION OF "LOCAL" FOR BOTH BINARIES. The dashboard renders a schedule's time and pmd
/// decides when it is due, so a disagreement here would fire an appointment at a time the tab
/// never showed. Cached for the process's life, which is why a laptop carried across a timezone
/// needs a restart to render and fire at the new local time; the alternative is a subprocess per
/// frame, and the dashboard redraws twice a second.
/// shortcut: no DST transition tracking, and the cache does NOT expire at the transition, so a pmd
/// or dashboard that was already running fires and renders an hour out UNTIL IT RESTARTS — not for
/// one day. Upgrade this to a real timezone database if a daily appointment ever matters to the
/// minute across a transition.
pub fn local_utc_offset_secs() -> i64 {
    static OFFSET: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *OFFSET.get_or_init(|| {
        std::process::Command::new("date")
            .arg("+%z")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .and_then(|s| parse_utc_offset(s.trim()))
            .unwrap_or(0)
    })
}

/// Parse a `date +%z` offset (`"+HHMM"` / `"-HHMM"`, e.g. `"-0700"`) into seconds. `None` on
/// any shape it does not recognise, so the caller can fall back to UTC.
pub fn parse_utc_offset(z: &str) -> Option<i64> {
    let sign = match z.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let hh: i64 = z.get(1..3)?.parse().ok()?;
    let mm: i64 = z.get(3..5)?.parse().ok()?;
    Some(sign * (hh * 3600 + mm * 60))
}

/// The local day `at` falls in, as a day index, with `offset_secs` east of UTC.
///
/// The index itself is arbitrary; only equality and ordering matter, because it exists to answer
/// "did this already fire today?". Uses floor division so a pre-epoch instant does not land in the
/// same day as an early-epoch one.
pub fn local_day_index(at: Epoch, offset_secs: i64) -> i64 {
    at.saturating_add(offset_secs).div_euclid(86_400)
}

/// Seconds after local midnight for `at`, in `0..86_400`.
pub fn local_seconds_of_day(at: Epoch, offset_secs: i64) -> u32 {
    let sod = at.saturating_add(offset_secs).rem_euclid(86_400);
    u32::try_from(sod).unwrap_or(0)
}

#[cfg(test)]
pub mod test_support;
#[cfg(test)]
mod tests;
