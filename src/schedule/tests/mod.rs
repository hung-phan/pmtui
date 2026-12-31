//! The due-check as a table. Every case passes `now` and the offset explicitly; none waits on
//! wall time.

use super::{Due, GRACE_S, due, fmt_hhmm, parse_hhmm};

mod cron;

/// 1970-01-02T00:00:00Z, so a UTC day boundary is easy to reason about.
const DAY_1: i64 = 86_400;

/// 09:00 in seconds of day.
const NINE: u32 = 9 * 3_600;

fn at(day: i64, sod: u32) -> i64 {
    day * 86_400 + i64::from(sod)
}

#[test]
fn before_the_hour_is_idle() {
    assert_eq!(due(NINE, None, at(1, 8 * 3_600 + 59 * 60), 0), Due::Idle);
}

#[test]
fn on_the_hour_fires() {
    assert_eq!(due(NINE, None, at(1, NINE), 0), Due::Fire);
}

#[test]
fn inside_the_grace_still_fires() {
    assert_eq!(due(NINE, None, at(1, NINE + GRACE_S), 0), Due::Fire);
}

#[test]
fn past_the_grace_is_missed_and_sends_nothing() {
    assert_eq!(due(NINE, None, at(1, NINE + GRACE_S + 1), 0), Due::Missed);
}

#[test]
fn a_day_already_stamped_is_idle_however_late() {
    let today = DAY_1 / 86_400;
    assert_eq!(due(NINE, Some(today), at(1, NINE), 0), Due::Idle);
    assert_eq!(due(NINE, Some(today), at(1, 23 * 3_600), 0), Due::Idle);
}

/// THE WHOLE POINT OF A DAY INDEX. Three nights asleep collapse to one firing, not three.
#[test]
fn three_slept_through_days_fire_once() {
    let fired = Some(1_i64);
    assert_eq!(due(NINE, fired, at(4, NINE), 0), Due::Fire);
}

#[test]
fn yesterdays_stamp_does_not_block_today() {
    assert_eq!(due(NINE, Some(0), at(1, NINE), 0), Due::Fire);
}

/// The offset decides which day and which hour, so a west-of-UTC machine must not fire a day early.
#[test]
fn the_offset_moves_both_the_day_and_the_hour() {
    let utc_1600_on_day_1 = at(1, 16 * 3_600);
    // At UTC-08:00 that instant is 08:00 local, before a 09:00 appointment.
    assert_eq!(due(NINE, None, utc_1600_on_day_1, -8 * 3_600), Due::Idle);
    // At UTC+00:00 it is 16:00, well past the grace.
    assert_eq!(due(NINE, None, utc_1600_on_day_1, 0), Due::Missed);
}

/// A late-evening appointment's window is clamped to the day rather than wrapping into the next,
/// so 23:30 never fires as though it were tomorrow's 00:30.
#[test]
fn a_late_window_does_not_wrap_past_midnight() {
    let half_past_eleven = 23 * 3_600 + 30 * 60;
    assert_eq!(due(half_past_eleven, None, at(1, 86_399), 0), Due::Fire);
    assert_eq!(due(half_past_eleven, None, at(2, 0), 0), Due::Idle);
}

#[test]
fn midnight_is_a_valid_appointment() {
    assert_eq!(due(0, None, at(1, 0), 0), Due::Fire);
    assert_eq!(due(0, None, at(1, GRACE_S + 1), 0), Due::Missed);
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
/// firing. A clock goes back for ordinary reasons, so a day at or before the mark is spent.
#[test]
fn a_clock_moved_backwards_does_not_re_fire_a_spent_day() {
    let fired = Some(2_i64);
    assert_eq!(
        due(NINE, fired, at(1, NINE), 0),
        Due::Idle,
        "day 1 is spent"
    );
    assert_eq!(
        due(NINE, fired, at(2, NINE), 0),
        Due::Idle,
        "day 2 is the mark"
    );
    assert_eq!(
        due(NINE, fired, at(3, NINE), 0),
        Due::Fire,
        "day 3 is later"
    );
}

/// The same hazard through the OFFSET rather than the clock: carrying a laptop west moves the local
/// day index back, and must not buy a second firing.
#[test]
fn moving_west_does_not_re_fire_a_spent_day() {
    let utc_0200_on_day_2 = at(2, 2 * 3_600);
    let today_utc = super::local_day_index(utc_0200_on_day_2, 0);
    // At UTC-08:00 that instant is still day 1 locally, 18:00.
    let today_west = super::local_day_index(utc_0200_on_day_2, -8 * 3_600);
    assert_eq!(
        today_west,
        today_utc - 1,
        "the offset must move the day back"
    );
    assert_eq!(
        due(NINE, Some(today_utc), utc_0200_on_day_2, -8 * 3_600),
        Due::Idle,
        "a day behind the mark is spent, however the index moved"
    );
}

/// 09:00 at +0700 IS 02:00 UTC, and the reverse. The conversion only moves the clock face.
#[test]
fn a_time_reads_the_same_instant_in_another_zone() {
    use crate::schedule::{day_shift, in_zone};

    assert_eq!(in_zone(9 * 3_600, 7 * 3_600, 0), 2 * 3_600);
    assert_eq!(in_zone(2 * 3_600, 0, 7 * 3_600), 9 * 3_600);
    // Same zone is identity, which is the ordinary local case and must cost nothing.
    assert_eq!(in_zone(9 * 3_600, 0, 0), 9 * 3_600);

    // WRAPPING IS NOT AN ERROR, and the day marker is how a reader is told. 01:00 at +0700 is
    // 18:00 the day BEFORE in UTC; 23:00 UTC is 06:00 the day AFTER at +0700.
    assert_eq!(in_zone(3_600, 7 * 3_600, 0), 18 * 3_600);
    assert_eq!(day_shift(3_600, 7 * 3_600, 0), -1);
    assert_eq!(in_zone(23 * 3_600, 0, 7 * 3_600), 6 * 3_600);
    assert_eq!(day_shift(23 * 3_600, 0, 7 * 3_600), 1);
    assert_eq!(day_shift(9 * 3_600, 7 * 3_600, 0), 0);

    // A WESTWARD CONVERSION GOES NEGATIVE before the wrap, which must read as an hour and not
    // panic: 00:30 at UTC is 17:30 the day before at -0700.
    assert_eq!(in_zone(1_800, 0, -7 * 3_600), 17 * 3_600 + 1_800);
    assert_eq!(day_shift(1_800, 0, -7 * 3_600), -1);
}
