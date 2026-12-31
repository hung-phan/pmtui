//! When a scheduled appointment is due, as arithmetic over values a caller supplies.
//!
//! NO I/O AND NO CLOCK HERE. The decision is "given this appointment, this latch, this instant and
//! this offset, should it fire?", which is a pure function and therefore a test table. The two
//! callers that matter disagree about almost everything else: pmd fires, the dashboard renders, and
//! both must answer this identically or the tab shows a time the supervisor does not keep.
//! → `docs/decisions.md`, "a schedule is intent, and the day it fired is runtime state".

use crate::clock::Epoch;

pub mod cron;

/// How late an appointment may fire and still count.
///
/// A WINDOW, NOT A DEADLINE, because the machine sleeps. Past this the occurrence is recorded as
/// missed and nothing is sent: a 09:00 task that arrives at 23:00 is worse than silence, since the
/// human reads the hour it ran as the hour it mattered. One hour is a judgement, not a measurement.
///
/// IT IS A CEILING, NOT THE WHOLE RULE. [`due`] also stops catching up at the midpoint to the next
/// occurrence, which is what keeps this honest on an expression recurring faster than an hour.
pub const GRACE_S: u32 = 3_600;

/// What should happen to one appointment on this tick, and which occurrence it is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// Not this tick's business: the latest occurrence is spent, or none has come.
    Idle,
    /// Fire it, and stamp the occurrence it carries.
    Fire(Epoch),
    /// The window closed while nobody was running. Stamp the occurrence, send nothing.
    Missed(Epoch),
}

impl Due {
    /// The occurrence this verdict is about, for a caller that spends it either way.
    pub fn occurrence(self) -> Option<Epoch> {
        match self {
            Due::Idle => None,
            Due::Fire(at) | Due::Missed(at) => Some(at),
        }
    }
}

/// Whether `cron` is due at `now`, given the occurrence it last fired.
///
/// `fired_at` is the latch and carries the whole "each occurrence at most once" guarantee: a caller
/// that stamps it before sending can crash between the two and lose ONE firing, which is the
/// direction to be wrong in. Stamping after would risk a loop that sends every tick forever.
///
/// THE LATCH IS A HIGH-WATER MARK, NOT AN EQUALITY TEST. Equality held only while the clock moved
/// forward: `pmtui-codex` fired days 1 and 2, moved the clock back to day 1, and measured a SECOND
/// firing for day 1. A clock goes backwards for ordinary reasons — ntp correcting a drifted laptop,
/// a timezone carried west — so an occurrence at or before the mark is spent, and only a LATER one
/// fires.
///
/// ONLY THE LATEST OCCURRENCE IS EVER CONSIDERED, so a machine that slept through twenty fires at
/// most one on waking and never looks at the other nineteen. The catch-up policy is a consequence
/// of that shape rather than a rule with a counter behind it.
/// → `docs/decisions.md`, "a scheduled occurrence is keyed by its instant, not by its day".
pub fn due(cron: &cron::Cron, fired_at: Option<Epoch>, now: Epoch, offset_secs: i64) -> Due {
    let Some(occurrence) = cron.last_at_or_before(now, offset_secs) else {
        return Due::Idle;
    };
    if fired_at.is_some_and(|fired| occurrence <= fired) {
        return Due::Idle;
    }
    let elapsed = now - occurrence;
    // STOP CATCHING UP AT THE MIDPOINT. `GRACE_S` alone is longer than the interval of every
    // sub-hourly expression, so a laptop waking at 09:59 would fire the 09:00 occurrence of
    // `0 * * * *` one minute before firing 10:00 — two children a minute apart. Past the midpoint
    // the next occurrence is the nearer one, and waiting for it loses a run that was coming anyway.
    // INSIDE ITS OWN NAMED MINUTE IS NEVER LATE. An expression names a minute, so a sweep that lands
    // anywhere in it is on time — the midpoint rule alone dropped the 09:00 slot of `0,1 9 * * mon`
    // at 09:00:31, a weekly run lost 31 seconds after it came due. Measured by `pmtui-codex`.
    if elapsed < 60 {
        return Due::Fire(occurrence);
    }
    let room = cron
        .next_after(occurrence, offset_secs)
        .map_or(i64::MAX, |next| next - now);
    if elapsed <= i64::from(GRACE_S) && elapsed <= room {
        Due::Fire(occurrence)
    } else {
        Due::Missed(occurrence)
    }
}

/// Parse `HH:MM` into seconds of day. `Err` carries what to tell the human.
pub fn parse_hhmm(text: &str) -> Result<u32, String> {
    let text = text.trim();
    let (hh, mm) = text
        .split_once(':')
        .ok_or_else(|| format!("{text:?} is not a time; write it as HH:MM, for example 09:00"))?;
    let bad = |what: &str| format!("{text:?} has {what}; write it as HH:MM, for example 09:00");
    if hh.len() != 2 || mm.len() != 2 || !hh.bytes().chain(mm.bytes()).all(|b| b.is_ascii_digit()) {
        return Err(bad("a part that is not two digits"));
    }
    // Both parts are two ASCII digits by now, so this cannot fail.
    let number = |part: &str| part.bytes().fold(0, |n, b| n * 10 + u32::from(b - b'0'));
    let (hours, minutes) = (number(hh), number(mm));
    if hours > 23 {
        return Err(bad("an hour past 23"));
    }
    if minutes > 59 {
        return Err(bad("a minute past 59"));
    }
    Ok(hours * 3_600 + minutes * 60)
}

/// `at_sod` as `HH:MM`, for the tab and for a status line.
pub fn fmt_hhmm(at_sod: u32) -> String {
    let at_sod = at_sod.min(86_399);
    format!("{:02}:{:02}", at_sod / 3_600, (at_sod % 3_600) / 60)
}

#[cfg(test)]
mod tests;
