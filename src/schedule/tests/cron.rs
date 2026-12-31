//! The cron parser and its two finders as a table. Every instant is a literal epoch second with
//! the date it names beside it, so a reader can check the arithmetic without running it.

use crate::clock::Epoch;
use crate::schedule::cron::{Cron, parse};

/// 2026-01-13T00:00:00Z, a TUESDAY and the 13th: the one instant the whole day-of-month versus
/// day-of-week table is anchored on.
const JAN_13: Epoch = 1_768_262_400;
/// 2026-01-09T00:00:00Z, the Friday before it.
const JAN_9: Epoch = 1_767_916_800;
/// 2026-01-14T00:00:00Z, the Wednesday after it.
const JAN_14: Epoch = 1_768_348_800;
/// 2026-01-16T00:00:00Z, the Friday after it.
const JAN_16: Epoch = 1_768_521_600;
/// 2026-02-13T00:00:00Z, the next 13th, which is also a Friday.
const FEB_13: Epoch = 1_770_940_800;

const HOUR: Epoch = 3_600;

fn cron(expr: &str) -> Cron {
    parse(expr).unwrap_or_else(|e| panic!("{expr:?} must parse: {e}"))
}

#[test]
fn every_syntax_form_parses_and_round_trips_through_display() {
    for (expr, canonical) in [
        ("* * * * *", "* * * * *"),
        ("0 9 * * *", "0 9 * * *"),
        ("0 0 13 * 5", "0 0 13 * 5"),
        ("5,10,20-22 * * * *", "5,10,20,21,22 * * * *"),
        ("0 0 1-7 1,7 *", "0 0 1,2,3,4,5,6,7 1,7 *"),
        ("*/15 * * * *", "0,15,30,45 * * * *"),
        ("0 */7 * * *", "0 0,7,14,21 * * *"),
        ("5-30/10 * * * *", "5,15,25 * * * *"),
        ("0 9 * * mon-fri", "0 9 * * 1,2,3,4,5"),
        ("0 0 1 jan-mar *", "0 0 1 1,2,3 *"),
        // A full range is a list, not a star, because day-of-month and day-of-week read the
        // difference.
        ("0 0 1-3 * 0-6", "0 0 1,2,3 * 0,1,2,3,4,5,6"),
        ("0-59 0-23 * 1-12 *", "* * * * *"),
    ] {
        let parsed = cron(expr);
        assert_eq!(parsed.to_string(), canonical, "{expr:?} formatted wrong");
        assert_eq!(
            cron(&parsed.to_string()),
            parsed,
            "{expr:?} did not round-trip"
        );
    }
}

/// A step spans the field's own range, and STOPS: `*/7` in hours is 0,7,14,21 and does not carry
/// the remainder into tomorrow's 04:00.
#[test]
fn a_step_covers_its_own_range_and_does_not_wrap() {
    let every_seventh_hour = cron("0 */7 * * *");
    assert_eq!(
        every_seventh_hour.next_after(JAN_13 + 21 * HOUR, 0),
        Some(JAN_14),
    );
    assert_eq!(
        every_seventh_hour.last_at_or_before(JAN_14 - 1, 0),
        Some(JAN_13 + 21 * HOUR),
    );

    let quarter_hours = cron("*/15 * * * *");
    assert_eq!(quarter_hours.next_after(JAN_13, 0), Some(JAN_13 + 900));

    let offset_step = cron("5-30/10 * * * *");
    assert_eq!(offset_step.next_after(JAN_13, 0), Some(JAN_13 + 5 * 60));
    assert_eq!(
        offset_step.next_after(JAN_13 + 25 * 60, 0),
        Some(JAN_13 + HOUR + 5 * 60),
        "25 is the last of 5,15,25, so the next is the following hour"
    );
}

#[test]
fn names_are_case_insensitive_everywhere_a_number_goes() {
    assert_eq!(cron("0 9 * * MON-fri"), cron("0 9 * * 1-5"));
    assert_eq!(cron("0 0 1 Jan-MAR *"), cron("0 0 1 1-3 *"));
    assert_eq!(cron("0 0 * * sun"), cron("0 0 * * 0"));
    assert_eq!(cron("0 0 * dec *"), cron("0 0 * 12 *"));
}

/// Both 0 and 7 are Sunday, so they must be the same expression.
#[test]
fn seven_is_sunday_too() {
    assert_eq!(cron("0 0 * * 7"), cron("0 0 * * 0"));
    assert_eq!(cron("0 0 * * 0-7"), cron("0 0 * * 0-6"));
}

/// THE RULE EVERY HAND-WRITTEN PARSER GETS WRONG. With both day fields restricted the two are
/// OR'd: `0 0 13 * 5` is the 13th AND every Friday. 2026-01-13 is a Tuesday, so only the
/// day-of-month half can match it.
#[test]
fn both_day_fields_restricted_are_ord_not_anded() {
    let thirteenth_or_friday = cron("0 0 13 * 5");
    assert_eq!(
        thirteenth_or_friday.last_at_or_before(JAN_13, 0),
        Some(JAN_13),
        "a Tuesday the 13th matches on the day-of-month alone"
    );
    assert_eq!(
        thirteenth_or_friday.next_after(JAN_13, 0),
        Some(JAN_16),
        "and the next Friday matches on the day-of-week alone"
    );
    assert_eq!(
        thirteenth_or_friday.last_at_or_before(JAN_14, 0),
        Some(JAN_13),
    );
}

#[test]
fn a_starred_day_of_week_leaves_the_day_of_month_deciding() {
    let thirteenth = cron("0 0 13 * *");
    assert_eq!(thirteenth.last_at_or_before(JAN_13, 0), Some(JAN_13));
    assert_eq!(thirteenth.next_after(JAN_13, 0), Some(FEB_13));
}

#[test]
fn a_starred_day_of_month_leaves_the_day_of_week_deciding() {
    let fridays = cron("0 0 * * 5");
    assert_eq!(
        fridays.last_at_or_before(JAN_13, 0),
        Some(JAN_9),
        "the 13th must not count when only the weekday is restricted"
    );
    assert_eq!(fridays.next_after(JAN_13, 0), Some(JAN_16));
}

#[test]
fn two_starred_day_fields_match_every_day() {
    let daily = cron("0 0 * * *");
    assert_eq!(daily.last_at_or_before(JAN_13, 0), Some(JAN_13));
    assert_eq!(daily.next_after(JAN_13, 0), Some(JAN_14));
}

/// A full range is restricted even though it names every day, so it OR's rather than abstaining.
#[test]
fn a_full_range_day_of_week_still_counts_as_restricted() {
    let every_day_written_out = cron("0 0 13 * 0-6");
    assert_eq!(
        every_day_written_out.next_after(JAN_13, 0),
        Some(JAN_14),
        "0-6 matches every weekday, so the OR fires daily"
    );
}

#[test]
fn an_instant_exactly_on_an_occurrence_is_the_last_one_and_not_the_next() {
    let daily = cron("0 0 * * *");
    assert_eq!(daily.last_at_or_before(JAN_13, 0), Some(JAN_13));
    assert_eq!(daily.next_after(JAN_13, 0), Some(JAN_14));
    // A second past it is still inside the same minute, which has already happened.
    assert_eq!(daily.last_at_or_before(JAN_13 + 1, 0), Some(JAN_13));
    assert_eq!(daily.next_after(JAN_13 + 1, 0), Some(JAN_14));
}

/// The offset decides which local date an instant falls on, and the expression reads THAT date.
#[test]
fn a_positive_offset_reads_the_local_date_not_the_utc_one() {
    let thirteenth = cron("0 0 13 * *");
    // 2026-01-12T17:00:00Z is 2026-01-13 00:00 at +0700.
    let midnight_at_plus_seven = 1_768_237_200;
    assert_eq!(
        thirteenth.last_at_or_before(midnight_at_plus_seven, 7 * HOUR),
        Some(midnight_at_plus_seven),
    );
    assert_eq!(
        thirteenth.last_at_or_before(midnight_at_plus_seven, 0),
        Some(1_765_584_000),
        "read as UTC the same instant is still 2025-12-13's occurrence"
    );
}

/// A WESTWARD OFFSET GOES NEGATIVE, and so does the day index before the epoch. `%` for
/// `rem_euclid` reads the local day, the seconds of day, or the weekday wrong here.
#[test]
fn a_negative_offset_reads_the_local_date_before_the_utc_one() {
    let thursdays = cron("0 0 * * thu");
    // 1970-01-01T02:00:00Z is 1969-12-31 18:00 at -0800, a Wednesday.
    let new_years_morning = 2 * HOUR;
    assert_eq!(
        thursdays.last_at_or_before(new_years_morning, -8 * HOUR),
        Some(-576_000),
        "the Thursday before is 1969-12-25, local midnight (1969-12-25T08:00:00Z)"
    );
    assert_eq!(
        thursdays.next_after(new_years_morning, -8 * HOUR),
        Some(28_800),
        "and the next is 1970-01-01 00:00 local (1970-01-01T08:00:00Z)"
    );

    // An hourly expression also makes the local SECONDS of day decide, which a `%` reads as 0.
    let hourly = cron("0 * * * *");
    assert_eq!(
        hourly.last_at_or_before(new_years_morning, -8 * HOUR),
        Some(new_years_morning),
        "18:00 local is itself an occurrence"
    );
    assert_eq!(
        hourly.next_after(new_years_morning, -8 * HOUR),
        Some(3 * HOUR),
        "and 19:00 local is 1970-01-01T03:00:00Z"
    );
}

/// 29 February exists in 2024 and not in 2023, which is the longest gap the search has to cross.
#[test]
fn a_leap_day_is_found_across_the_years_without_one() {
    let leap_day = cron("0 0 29 2 *");
    // 2023-03-01T00:00:00Z, just after a February that had no 29th.
    assert_eq!(leap_day.next_after(1_677_628_800, 0), Some(1_709_164_800));
    // 2024-03-01T00:00:00Z, just after the one that did.
    assert_eq!(
        leap_day.last_at_or_before(1_709_251_200, 0),
        Some(1_709_164_800),
    );
    // 2023-02-28T00:00:00Z is not itself an occurrence, and the one before it is three years back.
    assert_eq!(
        leap_day.last_at_or_before(1_677_542_400, 0),
        Some(1_582_934_400),
        "2020-02-29T00:00:00Z"
    );
}

/// A date that never comes must answer, not hang: the search stops after four years and a leap day.
#[test]
fn a_date_that_never_happens_returns_none_from_both_finders() {
    let never = cron("0 0 30 2 *");
    assert_eq!(never.next_after(JAN_13, 0), None);
    assert_eq!(never.last_at_or_before(JAN_13, 0), None);
}

#[test]
fn refusals_name_the_offending_field_and_say_how_to_fix_it() {
    for (expr, field, fix) in [
        (
            "0 9 * *",
            "five",
            "minute hour day-of-month month day-of-week",
        ),
        (
            "* * * * * *",
            "five",
            "minute hour day-of-month month day-of-week",
        ),
        ("", "five", "minute hour day-of-month month day-of-week"),
        ("60 * * * *", "minute", "it must be in 0-59"),
        ("* 24 * * *", "hour", "it must be in 0-23"),
        ("* * 0 * *", "day-of-month", "it must be in 1-31"),
        ("* * * 13 *", "month", "it must be in 1-12"),
        ("* * * * 8", "day-of-week", "it must be in 0-7"),
        ("xyz * * * *", "minute", "write a number in 0-59"),
        ("* * * jam *", "month", "write a number in 1-12"),
        ("-1 * * * *", "minute", "write a number in 0-59"),
        ("*/x * * * *", "minute", "write a whole step after the /"),
        ("*/0 * * * *", "minute", "a step must be 1 or more"),
        (
            "30-5 * * * *",
            "minute",
            "write the lower end of a range first",
        ),
        (
            "* * * * fri-sun",
            "day-of-week",
            "write the lower end of a range first",
        ),
    ] {
        let err = parse(expr).expect_err(&format!("{expr:?} must not parse"));
        assert!(
            err.contains(field) && err.contains(fix),
            "{expr:?} must blame {field} and say {fix:?}; it said {err:?}"
        );
    }
}
