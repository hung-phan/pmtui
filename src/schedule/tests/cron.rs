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

/// Every syntax form parses, and each spelling selects the same instants as its expansion.
///
/// THE PAIRS ARE COMPARED BY WHAT THEY SELECT, not by text, since `Display` now returns the
/// expression it parsed. The expansion is still the point: it is what says `*/15` really means
/// those four minutes and `mon-fri` really means 1 to 5.
#[test]
fn every_syntax_form_parses_and_selects_what_its_expansion_does() {
    for (expr, expansion) in [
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
        assert_eq!(
            parsed,
            cron(expansion),
            "{expr:?} does not select {expansion:?}"
        );
        assert_eq!(parsed.to_string(), expr, "{expr:?} must print as itself");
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

/// THE DATE PAIR IS AN **AND** WHEN EITHER FIELD BEGINS WITH `*`, AND AN **OR** OTHERWISE. That is
/// Vixie cron's rule, and all four combinations are here with a concrete date apiece.
///
/// REGRESSION, both halves found by `pmtui-codex` against `cronnext`. Comparing the whole field to
/// `*` made `0 0 */1 * mon` restrict both fields, so the OR added every day of the month to every
/// Monday and a weekly rule fired DAILY. Replacing that with an abstain rule then made
/// `0 0 */2 * *` fire daily instead, because day-of-week was `*` and matched everything, so the
/// step was discarded.
#[test]
fn the_date_pair_ands_when_either_field_is_star_led() {
    // 1970-01-05 was a Monday, day-of-month 5.
    let monday = 4 * 86_400;
    let day = |n: i64| n * 86_400;

    // NEITHER star: an OR. The 13th of January 1970 was a Tuesday, and the first Friday is the 9th.
    let both = parse("0 0 13 * fri").expect("parses");
    assert_eq!(
        both.next_after(monday + 60, 0),
        Some(day(8)),
        "Friday the 9th comes first"
    );
    assert!(
        both.next_after(day(12), 0) == Some(day(12))
            || both.next_after(day(11) + 60, 0) == Some(day(12)),
        "and the 13th matches on its own"
    );

    // DAY-OF-MONTH star-led with a step: an AND, so the step still decides. `*/2` is the ODD days.
    let odd_days = parse("0 0 */2 * *").expect("parses");
    assert_eq!(
        odd_days.next_after(monday + 60, 0),
        Some(day(6)),
        "the 5th is spent, so the next odd day of the month is the 7th"
    );

    // Star-led AND a restricted weekday: both must hold.
    let odd_mondays = parse("0 0 */2 * mon").expect("parses");
    assert_eq!(
        odd_mondays.next_after(monday + 60, 0),
        Some(day(18)),
        "the 19th is the next Monday whose day-of-month is odd"
    );

    // `*/1` covers every day-of-month, so the AND leaves day-of-week deciding alone.
    let weekly = parse("0 0 */1 * mon").expect("parses");
    assert_eq!(weekly.next_after(monday + 60, 0), Some(monday + 7 * 86_400));

    // DAY-OF-WEEK star: an AND, so day-of-month decides alone.
    let thirteenth = parse("0 0 13 * *").expect("parses");
    assert_eq!(thirteenth.next_after(monday + 60, 0), Some(day(12)));

    // DAY-OF-MONTH star: an AND, so day-of-week decides alone.
    let fridays = parse("0 0 * * fri").expect("parses");
    assert_eq!(fridays.next_after(monday + 60, 0), Some(day(8)));
}

/// DISPLAY IS THE TEXT IT PARSED, so a round trip cannot change the rule. Rebuilding it from the
/// masks could and did, both found by `pmtui-codex`: a mask has lost the step, so `*/7` in
/// day-of-week collapsed to the single value `0` and printed as `0`, which parses as a RESTRICTED
/// field and selects other days. And `*/31,4` printed as `*/3`, gaining every third day it never
/// named. A full range must also stay a list, since `0-6` is restricted where `*` is not.
#[test]
fn display_is_the_expression_it_parsed() {
    for text in [
        "0 0 */2 * mon",
        "0 0 1 * */7",
        "0 0 */31,4 * *",
        "0 0 1-3 * 0-6",
        "*/15 9-17 * * mon-fri",
        "5/10 * * * *",
    ] {
        let parsed = parse(text).expect("parses");
        assert_eq!(parsed.to_string(), text, "Display must not rewrite it");
        assert_eq!(
            parse(&parsed.to_string()).expect("re-parses"),
            parsed,
            "and the round trip selects the same instants"
        );
    }
    // Runs of whitespace collapse, which is the only change it may make.
    assert_eq!(
        parse("0   9 * * *").expect("parses").to_string(),
        "0 9 * * *"
    );
}

/// A NUMBER WITH A STEP RUNS TO THE TOP OF THE FIELD, as Vixie cron reads it: `5/10` is `5-59/10`.
///
/// REGRESSION, found by `pmtui-codex`: the step was silently DISCARDED and `5/10 * * * *` meant
/// `5`, an hourly rule wearing a ten-minute one's clothes. The subagent that wrote this module
/// reported the form as rejected with a message, and no such rejection existed.
#[test]
fn a_bare_number_with_a_step_spans_to_the_top_of_the_field() {
    let stepped = parse("5/10 * * * *").expect("parses");
    let nine = 9 * 3_600;
    assert_eq!(stepped.next_after(nine, 0), Some(nine + 5 * 60));
    assert_eq!(stepped.next_after(nine + 5 * 60, 0), Some(nine + 15 * 60));
    assert_eq!(
        parse("5/10 * * * *").expect("parses"),
        parse("5,15,25,35,45,55 * * * *").expect("parses"),
        "the two spellings select the same minutes"
    );
}

/// A CENTURY YEAR DIVISIBLE BY 100 BUT NOT 400 IS NOT A LEAP YEAR, so `29 2` skips from 2096 to
/// 2104 — 2,920 days. At a four-year search bound both finders answered `None` for every instant
/// between them, and `due` read that as `Idle` for ever. Found by `pmtui-codex`.
#[test]
fn a_leap_day_rule_crosses_a_century_non_leap_year() {
    let leap = parse("0 0 29 feb *").expect("parses");
    // THE 2,920-DAY GAP, which is the one a four-year bound could not cross: looking back from
    // 2104-02-28 the previous 29 February is 2096's, because 2100 is not a leap year. Probing
    // either side of 2100-03-01 instead measures gaps of 1,460 and 1,461 days, and a four-year
    // bound passes both — the first version of this test did exactly that and caught nothing.
    let just_before_2104 = days_from_civil(2104, 2, 28) * 86_400;
    assert_eq!(
        days_from_civil(2104, 2, 28) - days_from_civil(2096, 2, 29),
        2_920,
        "the gap this test exists for"
    );

    let last = leap
        .last_at_or_before(just_before_2104, 0)
        .expect("2096 is reachable looking back");
    assert_eq!(civil(last), (2096, 2, 29));
    let next = leap
        .next_after(just_before_2104, 0)
        .expect("2104 is reachable looking forward");
    assert_eq!(civil(next), (2104, 2, 29));
}

/// Howard Hinnant's `days_from_civil`, for the test table only.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = i64::from((m + 9) % 12);
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of an instant, for asserting on one.
fn civil(at: i64) -> (i64, u32, u32) {
    let d = at.div_euclid(86_400) + 719_468;
    let era = d.div_euclid(146_097);
    let doe = d.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        yoe + era * 400 + i64::from(month <= 2),
        month as u32,
        day as u32,
    )
}

/// THE SEARCH BOUND IS THE GREGORIAN CYCLE, because the AND rule on the date pair makes long gaps
/// ordinary. `0 0 29 feb */7` is leap-day Sundays: 2004-02-29 and 2032-02-29 are CONSECUTIVE
/// occurrences, 10,227 days apart. `0 0 */31 jan mon` gaps 4,018 days, 2007 to 2018.
///
/// REGRESSION, found by `pmtui-codex` with an independent Python `datetime` oracle over 1900-2150.
/// An eight-year bound cleared a plain leap day and answered `None` for both of these, which the
/// Scheduler tab draws as `?` and `due` reads as nothing owed.
#[test]
fn the_search_bound_covers_a_gap_the_date_pair_can_make() {
    let zone = 5 * 3_600 + 45 * 60;
    let leap_sundays = parse("0 0 29 feb */7").expect("parses");
    let in_2004 = days_from_civil(2004, 2, 29) * 86_400 - zone;
    let in_2032 = days_from_civil(2032, 2, 29) * 86_400 - zone;
    assert_eq!(
        in_2032 - in_2004,
        10_227 * 86_400,
        "the gap this test exists for"
    );

    assert_eq!(leap_sundays.next_after(in_2004 + 60, zone), Some(in_2032));
    assert_eq!(
        leap_sundays.last_at_or_before(in_2032 - 60, zone),
        Some(in_2004)
    );
    // And the occurrence itself is found from its own minute.
    assert_eq!(
        leap_sundays.last_at_or_before(in_2032 + 30, zone),
        Some(in_2032)
    );

    let january_mondays = parse("0 0 */31 jan mon").expect("parses");
    let in_2007 = days_from_civil(2007, 1, 1) * 86_400;
    let in_2018 = days_from_civil(2018, 1, 1) * 86_400;
    assert_eq!(january_mondays.next_after(in_2007 + 60, 0), Some(in_2018));
}

/// A RULE THAT CAN NEVER MATCH STILL TERMINATES, and pays the full span once per sweep rather than
/// hanging. 216us measured in release for `0 0 30 2 *`, which `due` asks for at most once because
/// `last_at_or_before` answering `None` ends the decision.
#[test]
fn a_rule_that_never_matches_walks_the_whole_cycle_and_stops() {
    let never = parse("0 0 30 2 *").expect("parses");
    assert_eq!(never.next_after(1_767_000_000, 0), None);
    assert_eq!(never.last_at_or_before(1_767_000_000, 0), None);
}

/// THE MONTH SKIP MUST NOT STEP OVER A MATCH. Walking to a month boundary is only safe when the
/// month is excluded, so this pins the day either side of one in both directions.
#[test]
fn skipping_an_excluded_month_lands_on_its_neighbours() {
    let februaries = parse("0 0 1 feb *").expect("parses");
    let feb_2024 = days_from_civil(2024, 2, 1) * 86_400;
    let feb_2025 = days_from_civil(2025, 2, 1) * 86_400;

    assert_eq!(februaries.next_after(feb_2024, 0), Some(feb_2025));
    assert_eq!(
        februaries.last_at_or_before(feb_2025 - 1, 0),
        Some(feb_2024)
    );
    // The last day of an excluded month, stepping forward into an included one.
    let jan_31 = days_from_civil(2025, 1, 31) * 86_400 + 23 * 3_600;
    assert_eq!(februaries.next_after(jan_31, 0), Some(feb_2025));
    // The first day of an excluded month, stepping back into an included one.
    let mar_1 = days_from_civil(2024, 3, 1) * 86_400;
    assert_eq!(februaries.last_at_or_before(mar_1, 0), Some(feb_2024));
}

/// NEITHER FINDER PANICS AT THE INTEGER EXTREMES, AND NEITHER LIES. Saturating stopped the panic
/// and replaced it with a representable WRONG ANSWER: `last_at_or_before` returned an instant 30,592
/// seconds in the FUTURE and `next_after` one 50,400 seconds in the past, each breaking the contract
/// its name states. Found by `pmtui-codex`, who also wrote the prescription — a wide intermediate
/// with a checked conversion, so an unrepresentable answer is `None`.
///
/// No operational date is near `i64::MAX`. A supervisor that panics, or answers backwards, on a
/// hand-edited clock is still a defect.
#[test]
fn the_finders_never_answer_in_the_wrong_direction() {
    let rules = [
        parse("* * * * *").expect("parses"),
        parse("0 0 29 feb */7").expect("parses"),
        parse("0 9 * * mon-fri").expect("parses"),
    ];
    let extremes = [
        i64::MIN,
        i64::MIN + 8,
        i64::MIN / 2,
        -1,
        0,
        1,
        1_767_000_000,
        i64::MAX / 2,
        i64::MAX - 19_808,
        i64::MAX,
    ];
    for rule in &rules {
        for &at in &extremes {
            for offset in [
                -14 * 3_600,
                -(5 * 3_600 + 45 * 60),
                0,
                5 * 3_600 + 45 * 60,
                14 * 3_600,
            ] {
                if let Some(last) = rule.last_at_or_before(at, offset) {
                    assert!(
                        last <= at,
                        "last_at_or_before({at}, {offset}) answered {last}, which is LATER"
                    );
                }
                if let Some(next) = rule.next_after(at, offset) {
                    assert!(
                        next > at,
                        "next_after({at}, {offset}) answered {next}, which is not later"
                    );
                }
            }
        }
    }
}
