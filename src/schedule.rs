//! When a daily appointment is due, as arithmetic over values a caller supplies.
//!
//! NO I/O AND NO CLOCK HERE. The decision is "given this appointment, this latch, this instant and
//! this offset, should it fire?", which is a pure function and therefore a test table. The two
//! callers that matter disagree about almost everything else: pmd fires, the dashboard renders, and
//! both must answer this identically or the tab shows a time the supervisor does not keep.
//! → `docs/decisions.md`, "a schedule is intent, and the day it fired is runtime state".

use crate::clock::{Epoch, local_day_index, local_seconds_of_day};

pub mod cron;

/// How late an appointment may fire and still count.
///
/// A WINDOW, NOT A DEADLINE, because the machine sleeps. Past this the day is recorded as missed
/// and nothing is sent: a 09:00 task that arrives at 23:00 is worse than silence, since the human
/// reads the hour it ran as the hour it mattered. One hour is a judgement, not a measurement.
pub const GRACE_S: u32 = 3_600;

/// What should happen to one appointment on this tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// Not today's business: already fired today, or the hour has not come.
    Idle,
    /// Fire it, and stamp the day.
    Fire,
    /// The window closed while nobody was running. Stamp the day, send nothing.
    Missed,
}

/// Whether `at_sod` is due at `now`, given the day it last fired.
///
/// `fired_day` is the latch and carries the whole "at most once a day" guarantee: a caller that
/// stamps it before sending can crash between the two and lose ONE firing, which is the direction
/// to be wrong in. Stamping after would risk a loop that sends every tick forever.
///
/// THE LATCH IS A HIGH-WATER MARK, NOT AN EQUALITY TEST. Equality held only while the clock moved
/// forward: `pmtui-codex` fired days 1 and 2, moved the clock back to day 1, and measured a SECOND
/// firing for day 1. A clock goes backwards for ordinary reasons — ntp correcting a drifted laptop,
/// a timezone carried west — so a day at or before the mark is spent, and only a LATER day fires.
pub fn due(at_sod: u32, fired_day: Option<i64>, now: Epoch, offset_secs: i64) -> Due {
    let today = local_day_index(now, offset_secs);
    if fired_day.is_some_and(|fired| today <= fired) {
        return Due::Idle;
    }
    let sod = local_seconds_of_day(now, offset_secs);
    if sod < at_sod {
        return Due::Idle;
    }
    // Saturating because `at_sod + GRACE_S` can cross midnight, and an appointment at 23:30 whose
    // window would end at 00:30 tomorrow is still inside today's window at 23:59. Clamping to the
    // end of the day shortens such a window rather than wrapping it onto the wrong day.
    if sod.saturating_sub(at_sod) <= GRACE_S {
        Due::Fire
    } else {
        Due::Missed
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

/// The same wall-clock moment, read in another zone. Both offsets are seconds EAST of UTC.
///
/// PURE, AND IT ONLY MOVES THE CLOCK FACE. `09:00` at `+0700` is the same instant as `02:00` at
/// UTC, so this answers `2 * 3_600` for `(9 * 3_600, 7 * 3_600, 0)`. It does NOT say which calendar
/// day that instant falls on: a time that crosses midnight wraps, which is why the tab draws a day
/// marker beside a converted time rather than letting `HH:MM` imply "today".
///
/// `rem_euclid` rather than `%`: a westward conversion goes negative, and `-1` must read as 23:59
/// and not panic.
/// → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
pub fn in_zone(at_sod: u32, from_offset_secs: i64, to_offset_secs: i64) -> u32 {
    let shifted = i64::from(at_sod) + (to_offset_secs - from_offset_secs);
    u32::try_from(shifted.rem_euclid(86_400)).unwrap_or(0)
}

/// Whether a time read in `to` lands on the day before, the same day, or the day after the day it
/// names in `from`. `-1`, `0` or `1`.
///
/// NEEDED BECAUSE `HH:MM` ALONE LIES ACROSS A ZONE. `23:30` at `+0700` is `16:30` UTC the same day,
/// but `01:00` at `+0700` is `18:00` UTC the day BEFORE — and a tab that drew `18:00` with no mark
/// would have a person read it as tonight when it is last night's instant recurring.
/// → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
pub fn day_shift(at_sod: u32, from_offset_secs: i64, to_offset_secs: i64) -> i64 {
    let shifted = i64::from(at_sod) + (to_offset_secs - from_offset_secs);
    shifted.div_euclid(86_400)
}

/// `at_sod` as `HH:MM`, for the tab and for a status line.
pub fn fmt_hhmm(at_sod: u32) -> String {
    let at_sod = at_sod.min(86_399);
    format!("{:02}:{:02}", at_sod / 3_600, (at_sod % 3_600) / 60)
}

#[cfg(test)]
mod tests;
