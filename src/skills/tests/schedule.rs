//! The `pmtui-schedule` skill's cron examples must describe what the parser actually does.
//!
//! A SKILL THAT LIES IS WORSE THAN NO SKILL, and this file exists because one did. The skill was
//! written against the parser as it stood, and five review rounds then changed two of the rules it
//! taught: the day-pair became an AND when either field is star-led, and `5/10` stopped being a
//! refusal. Nothing caught it, because prose has no compiler. Each test below reads an example OUT
//! of the shipped text and asserts the behaviour the text claims for it, so an example that goes
//! stale fails here rather than in somebody's crontab.
//! → `docs/decisions.md`, "the cron date pair ANDs when either field is star-led, and Display
//! returns its own text".

use crate::schedule::cron::parse;
use crate::skills::SCHEDULE_SKILL_MD;

/// 1970-01-05 was a Monday, day-of-month 5.
const MONDAY: i64 = 4 * 86_400;

fn day(n: i64) -> i64 {
    n * 86_400
}

/// The skill must still SHOW this example, so the assertion below is about text a reader sees.
fn quoted(example: &str) {
    assert!(
        SCHEDULE_SKILL_MD.contains(example),
        "the skill no longer shows {example:?}; change this test in the same commit"
    );
}

#[test]
fn the_rule_table_means_what_it_says() {
    for (expr, after, expect) in [
        // `0 9 * * *` — 09:00 every day.
        ("0 9 * * *", MONDAY + 9 * 3_600, MONDAY + 86_400 + 9 * 3_600),
        // `*/15 * * * *` — every fifteen minutes.
        ("*/15 * * * *", MONDAY, MONDAY + 15 * 60),
        // `0 9 * * mon-fri` — 09:00 on weekdays. Friday the 9th is day 8; the next is Monday.
        ("0 9 * * mon-fri", day(8) + 9 * 3_600, day(11) + 9 * 3_600),
        // `30 6,18 * * *` — 06:30 and 18:30.
        (
            "30 6,18 * * *",
            MONDAY + 6 * 3_600 + 1_800,
            MONDAY + 18 * 3_600 + 1_800,
        ),
        // `0 3 1 * *` — 03:00 on the first of the month. 1970-01-01 is day 0, February is day 31.
        ("0 3 1 * *", 3 * 3_600, day(31) + 3 * 3_600),
    ] {
        quoted(expr);
        let cron = parse(expr).unwrap_or_else(|why| panic!("the skill shows {expr:?}: {why}"));
        assert_eq!(
            cron.next_after(after, 0),
            Some(expect),
            "{expr:?} does not run when the skill's table says"
        );
    }
}

/// "If you restrict BOTH fields, the two are OR'd. So `0 0 13 * fri` runs on the 13th AND on every
/// Friday."
#[test]
fn the_or_example_ors() {
    quoted(
        "`0 0 13 * fri` runs on the 13th AND on every
  Friday",
    );
    let both = parse("0 0 13 * fri").expect("parses");
    // The first Friday of 1970 is the 9th, which is day 8 — reached before the 13th.
    assert_eq!(both.next_after(MONDAY, 0), Some(day(8)));
    // And the 13th matches although it is a Tuesday.
    assert_eq!(both.next_after(day(11), 0), Some(day(12)));
}

/// "If EITHER field starts with `*`, the two are AND'd. So `0 0 */2 * mon` runs only on a Monday
/// whose day of the month is odd."
#[test]
fn the_and_example_ands() {
    quoted("`0 0 */2 * mon` runs only on a Monday whose\n  day of the month is odd");
    let odd_mondays = parse("0 0 */2 * mon").expect("parses");
    // 1970-01-19 is the next Monday with an odd day-of-month; the 12th is a Monday and even.
    assert_eq!(odd_mondays.next_after(MONDAY + 60, 0), Some(day(18)));
    assert_ne!(odd_mondays.next_after(MONDAY + 60, 0), Some(day(11)));
}

/// "So `5/10` in the minute field is the same as `5-59/10`, which is minute 5, 15, 25, 35, 45 and
/// 55." This was a REFUSAL when the skill was written, and the skill said so.
#[test]
fn the_step_example_runs_to_the_top_of_the_field() {
    quoted("`5/10` in the minute field is the same\nas `5-59/10`");
    assert_eq!(
        parse("5/10 * * * *").expect("parses"),
        parse("5,15,25,35,45,55 * * * *").expect("parses")
    );
}

/// "Write `0,6` for the weekend. `sat-sun` does not parse."
#[test]
fn the_weekend_example_is_the_one_that_parses() {
    quoted("Write `0,6` for the weekend. `sat-sun` does not parse.");
    assert!(parse("0 0 * * 0,6").is_ok());
    assert!(parse("0 0 * * sat-sun").is_err());
}

/// "`--at 09:00` … is sugar for `--cron \"0 9 * * *\"`. One field reaches disk either way."
#[test]
fn the_sugar_example_reaches_one_field() {
    quoted("It is sugar for `--cron \"0 9 * * *\"`");
    assert_eq!(
        crate::scheduler::when_to_cron("09:00").as_deref(),
        Ok("0 9 * * *")
    );
}
