//! The due-check as a table. Every case passes `now` and the offset explicitly; none waits on
//! wall time.

use super::{Due, GRACE_S, due, fmt_hhmm, parse_hhmm};
use crate::schedule::cron::{self as expr, Cron};

mod cron;

/// 1970-01-02T00:00:00Z, so a UTC day boundary is easy to reason about.
const DAY_1: i64 = 86_400;

/// 09:00 in seconds of day.
const NINE: u32 = 9 * 3_600;

fn at(day: i64, sod: u32) -> i64 {
    day * 86_400 + i64::from(sod)
}

/// `0 9 * * *` — the daily nine o'clock every `at_sod` test used to be about.
fn nine() -> Cron {
    expr::parse("0 9 * * *").expect("0 9 * * * parses")
}

fn every(text: &str) -> Cron {
    expr::parse(text).unwrap_or_else(|why| panic!("{text:?} must parse: {why}"))
}

#[test]
fn before_the_hour_is_idle() {
    let just_before = at(1, 8 * 3_600 + 59 * 60);
    assert_eq!(
        due(&nine(), Some(at(0, NINE)), just_before, 0),
        Due::Idle,
        "yesterday's 09:00 is spent and today's has not come"
    );
    // WITH NO LATCH the answer is about YESTERDAY's occurrence, which is a day old and therefore
    // missed. `fire::keep_schedules` spends it without reporting it, because an entry with no latch
    // has no history to have missed anything.
    assert_eq!(due(&nine(), None, just_before, 0), Due::Missed(at(0, NINE)));
}

#[test]
fn on_the_hour_fires() {
    assert_eq!(due(&nine(), None, at(1, NINE), 0), Due::Fire(at(1, NINE)));
}

#[test]
fn inside_the_grace_still_fires() {
    assert_eq!(
        due(&nine(), None, at(1, NINE + GRACE_S), 0),
        Due::Fire(at(1, NINE)),
        "the verdict names the occurrence, not the instant it was noticed"
    );
}

#[test]
fn past_the_grace_is_missed_and_sends_nothing() {
    assert_eq!(
        due(&nine(), None, at(1, NINE + GRACE_S + 1), 0),
        Due::Missed(at(1, NINE))
    );
}

#[test]
fn an_occurrence_already_stamped_is_idle_however_late() {
    let fired = Some(at(1, NINE));
    assert_eq!(due(&nine(), fired, at(1, NINE), 0), Due::Idle);
    assert_eq!(due(&nine(), fired, at(1, 23 * 3_600), 0), Due::Idle);
}

/// THE WHOLE POINT OF LOOKING AT ONE OCCURRENCE. Three nights asleep collapse to one firing, not
/// three, because the two older occurrences are never asked about.
#[test]
fn three_slept_through_days_fire_once() {
    let fired = Some(at(1, NINE));
    assert_eq!(due(&nine(), fired, at(4, NINE), 0), Due::Fire(at(4, NINE)));
}

#[test]
fn yesterdays_stamp_does_not_block_today() {
    assert_eq!(
        due(&nine(), Some(at(0, NINE)), at(1, NINE), 0),
        Due::Fire(at(1, NINE))
    );
}

/// The offset decides which day and which hour, so a west-of-UTC machine must not fire a day early.
#[test]
fn the_offset_moves_both_the_day_and_the_hour() {
    let utc_1600_on_day_1 = at(1, 16 * 3_600);
    // At UTC-08:00 that instant is 08:00 local, before a 09:00 appointment — so the occurrence in
    // hand is YESTERDAY's, a full day old.
    assert_eq!(
        due(&nine(), None, utc_1600_on_day_1, -8 * 3_600),
        Due::Missed(at(0, NINE + 8 * 3_600))
    );
    // At UTC+00:00 it is 16:00, seven hours past a window of one.
    assert_eq!(
        due(&nine(), None, utc_1600_on_day_1, 0),
        Due::Missed(at(1, NINE))
    );
}

/// A late appointment now keeps its WHOLE window across midnight, which the day-index latch could
/// not express: it shortened the grace at the end of the day because "yesterday is spent" and "this
/// occurrence is spent" were the same sentence. An instant separates them.
#[test]
fn a_late_window_carries_across_midnight() {
    let half_past_eleven = every("30 23 * * *");
    let occurrence = at(1, 23 * 3_600 + 30 * 60);
    assert_eq!(
        due(&half_past_eleven, None, at(1, 86_399), 0),
        Due::Fire(occurrence)
    );
    assert_eq!(
        due(&half_past_eleven, None, at(2, 0), 0),
        Due::Fire(occurrence),
        "thirty minutes late is inside the window, whatever the calendar did in between"
    );
    assert_eq!(
        due(&half_past_eleven, None, at(2, 1_800), 0),
        Due::Fire(occurrence),
        "and the window closes an hour after the occurrence, not at midnight"
    );
    assert_eq!(
        due(&half_past_eleven, None, at(2, 1_801), 0),
        Due::Missed(occurrence)
    );
}

#[test]
fn midnight_is_a_valid_appointment() {
    let midnight = every("0 0 * * *");
    assert_eq!(due(&midnight, None, at(1, 0), 0), Due::Fire(at(1, 0)));
    assert_eq!(
        due(&midnight, None, at(1, GRACE_S + 1), 0),
        Due::Missed(at(1, 0))
    );
}

/// WHAT A DAY INDEX COULD NOT DO AT ALL. Four firings in one day, each spent on its own.
#[test]
fn a_sub_daily_expression_fires_more_than_once_a_day() {
    let quarter = every("0,15,30,45 * * * *");
    let nine = at(1, NINE);
    assert_eq!(due(&quarter, None, nine, 0), Due::Fire(nine));
    assert_eq!(due(&quarter, Some(nine), nine, 0), Due::Idle);
    for step in 1..=3 {
        let occurrence = nine + step * 900;
        assert_eq!(
            due(&quarter, Some(occurrence - 900), occurrence, 0),
            Due::Fire(occurrence),
            "the occurrence {step} quarters past nine is its own"
        );
    }
}

/// THE MIDPOINT RULE. `GRACE_S` alone is longer than an hourly interval, so a laptop waking at 09:59
/// would fire 09:00 a minute before firing 10:00. Past the midpoint the next one is nearer and this
/// one is let go.
#[test]
fn catching_up_stops_at_the_midpoint_to_the_next_occurrence() {
    let hourly = every("0 * * * *");
    let nine = at(1, NINE);
    assert_eq!(
        due(&hourly, None, nine + 1_799, 0),
        Due::Fire(nine),
        "29:59 past the hour is still nearer to 09:00 than to 10:00"
    );
    assert_eq!(
        due(&hourly, None, nine + 1_800, 0),
        Due::Fire(nine),
        "the midpoint itself is a tie, and a tie fires"
    );
    assert_eq!(
        due(&hourly, None, nine + 1_801, 0),
        Due::Missed(nine),
        "past it, waiting for 10:00 costs nothing"
    );
    assert_eq!(
        due(&hourly, None, nine + 3_540, 0),
        Due::Missed(nine),
        "and 09:59 must NOT fire a minute before 10:00 does"
    );
}

/// The midpoint never shortens a window the grace already bounds: a daily task's next occurrence is
/// a day away, so the hour still decides.
#[test]
fn the_midpoint_does_not_shorten_a_daily_window() {
    assert_eq!(
        due(&nine(), None, at(1, NINE + GRACE_S), 0),
        Due::Fire(at(1, NINE))
    );
    assert_eq!(
        due(&nine(), None, at(1, NINE + GRACE_S + 1), 0),
        Due::Missed(at(1, NINE))
    );
}

#[test]
fn parse_accepts_a_padded_time() {
    assert_eq!(parse_hhmm("09:00"), Ok(NINE));
    assert_eq!(parse_hhmm("00:00"), Ok(0));
    assert_eq!(parse_hhmm("23:59"), Ok(23 * 3_600 + 59 * 60));
    assert_eq!(parse_hhmm("  09:30  "), Ok(9 * 3_600 + 30 * 60));
}

#[test]
fn parse_refuses_everything_else_and_says_the_shape() {
    for bad in [
        "9:00", "0900", "09:0", "", "09", "ab:cd", "24:00", "09:60", "-1:00",
    ] {
        let err = parse_hhmm(bad).expect_err(&format!("{bad:?} must not parse"));
        assert!(
            err.contains("HH:MM"),
            "the refusal must name the shape; {bad:?} gave {err:?}"
        );
    }
}

#[test]
fn format_round_trips_every_minute_of_the_day() {
    for minute in 0..1_440_u32 {
        let sod = minute * 60;
        let text = fmt_hhmm(sod);
        assert_eq!(parse_hhmm(&text), Ok(sod), "{text} did not round-trip");
    }
}

/// REGRESSION, found by `pmtui-codex` running the code: equality let a day fire twice when the
/// clock moved backwards. It fired days 1 and 2, moved the clock to day 1, and got a second day-1
/// firing. A clock goes back for ordinary reasons, so an occurrence at or before the mark is spent.
#[test]
fn a_clock_moved_backwards_does_not_re_fire_a_spent_occurrence() {
    let fired = Some(at(2, NINE));
    assert_eq!(
        due(&nine(), fired, at(1, NINE), 0),
        Due::Idle,
        "day 1 is spent"
    );
    assert_eq!(
        due(&nine(), fired, at(2, NINE), 0),
        Due::Idle,
        "day 2 is the mark"
    );
    assert_eq!(
        due(&nine(), fired, at(3, NINE), 0),
        Due::Fire(at(3, NINE)),
        "day 3 is later"
    );
}

/// The same hazard through the OFFSET rather than the clock: carrying a laptop west moves the local
/// day back, and must not buy a second firing.
#[test]
fn moving_west_does_not_re_fire_a_spent_occurrence() {
    let utc_0200_on_day_2 = at(2, 2 * 3_600);
    // At UTC-08:00 that instant is 18:00 on day 1 locally, so the occurrence in hand is day 1's
    // 09:00 local — which is 17:00 UTC on day 1, BEFORE a mark set from the UTC reading.
    let marked_in_utc = Some(at(1, NINE + 8 * 3_600));
    assert_eq!(
        due(&nine(), marked_in_utc, utc_0200_on_day_2, -8 * 3_600),
        Due::Idle,
        "the occurrence is spent, however the local day index moved"
    );
    assert_eq!(
        DAY_1 / 86_400,
        1,
        "day 1 is the day the constants above are about"
    );
}

/// AN OCCURRENCE'S OWN NAMED MINUTE IS NEVER LATE. The midpoint rule alone dropped the 09:00 slot
/// of `0,1 9 * * mon` at 09:00:31 — a weekly run lost 31 seconds after it came due, because the gap
/// to 09:01 is only 60 seconds and half of that is 30.
///
/// REGRESSION, measured by `pmtui-codex`.
#[test]
fn a_run_inside_its_own_minute_fires_however_the_midpoint_falls() {
    let adjacent = every("0,1 9 * * mon");
    // 1970-01-05 was a Monday.
    let monday_nine = 4 * 86_400 + 9 * 3_600;
    for late in [0, 30, 31, 59] {
        assert_eq!(
            due(&adjacent, None, monday_nine + late, 0),
            Due::Fire(monday_nine),
            "{late}s into the named minute is still on time"
        );
    }
    // The next minute is its own occurrence, not a late first one.
    assert_eq!(
        due(&adjacent, Some(monday_nine), monday_nine + 60, 0),
        Due::Fire(monday_nine + 60)
    );
}

/// The floor does not defeat the midpoint rule past the minute it covers: an hourly rule woken at
/// 09:59 still waits for 10:00.
#[test]
fn the_minute_floor_does_not_revive_a_run_an_hour_stale() {
    let hourly = every("0 * * * *");
    let nine = at(1, NINE);
    assert_eq!(due(&hourly, None, nine + 3_540, 0), Due::Missed(nine));
}
