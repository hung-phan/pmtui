//! A 5-field cron expression, and the occurrence either side of an instant, as arithmetic over
//! values a caller supplies.
//!
//! NO I/O AND NO CLOCK HERE, for the reason the parent module gives: pmd fires and the dashboard
//! renders, and both must answer "when does this run?" identically. The calendar is written out
//! longhand because this crate has no date dependency and will not grow one for five fields.
//! → `docs/decisions.md`, "a schedule is intent, and the day it fired is runtime state".

use crate::clock::{Epoch, local_day_index, local_seconds_of_day};
use std::fmt;

/// How far a search walks before it gives up.
///
/// EIGHT YEARS AND SLACK, not four. A century year divisible by 100 but not 400 is NOT a leap year,
/// so `29 2` skips from 2096 to 2104 — 2,920 days. At four years `last_at_or_before` answered `None`
/// for every instant between those two, and `due` then read that as `Idle` for ever.
const SEARCH_DAYS: i64 = 2_940;

const MONTH_NAMES: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];
const DAY_NAMES: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

/// A parsed 5-field cron expression. Each field is a bitmask over its own range.
#[derive(Debug, Clone)]
pub struct Cron {
    /// The text this was parsed from, for [`fmt::Display`] alone.
    ///
    /// REBUILDING THE EXPRESSION FROM THE MASKS CANNOT BE MADE RIGHT, and nothing in production ever
    /// needed it: every caller formats the stored `ScheduleEntry::cron` string. A mask has lost the
    /// step, so `*/7` in day-of-week collapsed to the single value `0` and printed as `0`, which
    /// parses as a RESTRICTED field and means something else. A list whose first elements happen to
    /// sit evenly, like `*/31,4`, printed as `*/3` and gained days it never named. Both measured by
    /// `pmtui-codex`. Holding the text makes the round trip exact by construction.
    text: String,
    minute: u64,
    hour: u64,
    dom: u64,
    month: u64,
    dow: u64,
    /// Whether day-of-month BEGINS with `*`. Decides the OR rule in [`Cron::date_matches`], and a
    /// full range (`1-31`) is deliberately NOT the same thing.
    ///
    /// THE FIRST CHARACTER, NOT THE WHOLE FIELD, which is how Vixie cron reads it: `*/2` is a
    /// wildcard with a step and still abstains. Comparing the whole field made `0 0 */1 * mon`
    /// restrict BOTH date fields, so the OR added every day of the month to every Monday and the
    /// rule fired daily. Found by `pmtui-codex` against `cronnext`.
    dom_star: bool,
    /// Whether day-of-week BEGINS with `*`.
    dow_star: bool,
}

/// Parse `minute hour day-of-month month day-of-week`. `Err` carries what to tell the human.
pub fn parse(expr: &str) -> Result<Cron, String> {
    let fields: Vec<&str> = expr.split_whitespace().collect();
    let [minute, hour, dom, month, dow] = fields[..] else {
        return Err(format!(
            "{expr:?} has {} fields; write five, as minute hour day-of-month month day-of-week, for example 0 9 * * mon-fri",
            fields.len()
        ));
    };
    // Fields are checked left to right, so a human with two mistakes hears about the first.
    let (dom_star, dow_star) = (dom.starts_with('*'), dow.starts_with('*'));
    let minute = field(minute, "minute", 0, 59, &[])?;
    let hour = field(hour, "hour", 0, 23, &[])?;
    let dom = field(dom, "day-of-month", 1, 31, &[])?;
    let month = field(month, "month", 1, 12, &MONTH_NAMES)?;
    // The 7 is Sunday twice over, so day-of-week parses against 0-7 and folds the spare bit down.
    let dow = field(dow, "day-of-week", 0, 7, &DAY_NAMES)?;
    let dow = (dow & !(1 << 7)) | ((dow >> 7) & 1);
    Ok(Cron {
        text: expr.split_whitespace().collect::<Vec<_>>().join(" "),
        minute,
        hour,
        dom,
        month,
        dow,
        dom_star,
        dow_star,
    })
}

impl Cron {
    /// The latest occurrence at or before `at`, as an instant, reading wall-clock fields in the
    /// zone `offset_secs` (seconds EAST of UTC). `None` when no occurrence falls in
    /// [`SEARCH_DAYS`].
    pub fn last_at_or_before(&self, at: Epoch, offset_secs: i64) -> Option<Epoch> {
        let (day, sod) = (
            local_day_index(at, offset_secs),
            local_seconds_of_day(at, offset_secs),
        );
        (0..SEARCH_DAYS).find_map(|back| {
            let day = day - back;
            if !self.date_matches(day) {
                return None;
            }
            let ceiling = if back == 0 { sod } else { 86_399 };
            self.minute_sods()
                .rev()
                .find(|&m| m <= ceiling)
                .map(|m| instant(day, m, offset_secs))
        })
    }

    /// The first occurrence strictly after `at`. `None` past the search bound.
    pub fn next_after(&self, at: Epoch, offset_secs: i64) -> Option<Epoch> {
        let (day, sod) = (
            local_day_index(at, offset_secs),
            local_seconds_of_day(at, offset_secs),
        );
        (0..SEARCH_DAYS).find_map(|ahead| {
            let day = day + ahead;
            if !self.date_matches(day) {
                return None;
            }
            let floor = if ahead == 0 { sod + 1 } else { 0 };
            self.minute_sods()
                .find(|&m| m >= floor)
                .map(|m| instant(day, m, offset_secs))
        })
    }

    /// Whether the date fields name `day`.
    ///
    /// EITHER DATE FIELD BEGINNING WITH `*` MAKES THE PAIR AN **AND**; otherwise it is an **OR**.
    /// That is Vixie cron's rule exactly, and both halves matter. `0 0 13 * fri` restricts both, so
    /// it is the 13th OR every Friday. `0 0 */2 * *` is star-led, so the step still decides and the
    /// rule is every other DAY OF THE MONTH.
    ///
    /// AN ABSTAIN RULE IS NOT THE SAME THING, and was wrong twice over. Letting a star-led field
    /// hand the decision to the other one made `0 0 */2 * *` fire daily, because day-of-week was
    /// `*` and matched everything — the step was discarded. `pmtui-codex` measured it against
    /// `cronnext`, which answers the next odd day of the month.
    fn date_matches(&self, day: i64) -> bool {
        let (_, month, dom) = civil_from_days(day);
        if !bit(self.month, month) {
            return false;
        }
        // 1970-01-01 was a Thursday.
        let dow_hit = bit(self.dow, (day + 4).rem_euclid(7) as u32);
        let dom_hit = bit(self.dom, dom);
        match self.dom_star || self.dow_star {
            true => dom_hit && dow_hit,
            false => dom_hit || dow_hit,
        }
    }

    /// The earliest seconds-of-day this expression names, on any day it runs at all.
    ///
    /// FOR ORDERING A LIST WITHOUT A CLOCK. Sorting by the next occurrence would need `now`, and the
    /// dashboard sorts while reloading a file; this answers "where in a day does this task sit",
    /// which is the order a reader of the column expects and is stable between frames.
    pub fn first_sod(&self) -> Option<u32> {
        self.minute_sods().next()
    }

    /// The seconds-of-day this expression names, ascending.
    fn minute_sods(&self) -> impl DoubleEndedIterator<Item = u32> {
        let (hours, minutes) = (self.hour, self.minute);
        (0..24).filter(move |&h| bit(hours, h)).flat_map(move |h| {
            (0..60)
                .filter(move |&m| bit(minutes, m))
                .map(move |m| h * 3_600 + m * 60)
        })
    }
}

/// Two expressions are equal when they SELECT the same instants, whatever they were spelled.
/// `0 0 * * 7` and `0 0 * * 0` are one rule, because day-of-week 7 folds onto 0 at parse time.
impl PartialEq for Cron {
    fn eq(&self, other: &Self) -> bool {
        (
            self.minute,
            self.hour,
            self.dom,
            self.month,
            self.dow,
            self.dom_star,
            self.dow_star,
        ) == (
            other.minute,
            other.hour,
            other.dom,
            other.month,
            other.dow,
            other.dom_star,
            other.dow_star,
        )
    }
}

impl Eq for Cron {}

impl fmt::Display for Cron {
    /// The expression as it was written, with runs of whitespace collapsed to one space.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

fn bit(mask: u64, value: u32) -> bool {
    (mask & (1 << value)) != 0
}

fn full(lo: u32, hi: u32) -> u64 {
    (lo..=hi).fold(0, |mask, v| mask | 1 << v)
}

fn instant(day: i64, sod: u32, offset_secs: i64) -> Epoch {
    day * 86_400 + i64::from(sod) - offset_secs
}

/// One field: `*`, `n`, `a-b`, a comma list of those, or any of them with a `/step`.
fn field(text: &str, name: &str, lo: u32, hi: u32, names: &[&str]) -> Result<u64, String> {
    if text == "*" {
        return Ok(full(lo, hi));
    }
    text.split(',').try_fold(0, |mask, term| {
        let has_step = term.contains('/');
        let (range, step) = match term.split_once('/') {
            Some((range, step)) => {
                let step: u32 = step.parse().map_err(|_| {
                    format!("{term:?} is not a {name}; write a whole step after the /")
                })?;
                if step == 0 {
                    return Err(format!(
                        "{term:?} is not a {name}; a step must be 1 or more"
                    ));
                }
                (range, step)
            }
            None => (term, 1),
        };
        // A step spans the field's own range unless a range is written, so */7 in hours is
        // 0,7,14,21 and stops rather than wrapping into tomorrow.
        let (first, last) = match range {
            "*" => (lo, hi),
            _ => match range.split_once('-') {
                Some((a, b)) => (
                    value(a, term, name, lo, hi, names)?,
                    value(b, term, name, lo, hi, names)?,
                ),
                None => {
                    let only = value(range, term, name, lo, hi, names)?;
                    // A NUMBER WITH A STEP RUNS TO THE TOP OF THE FIELD, as Vixie cron reads it:
                    // `5/10` is `5-59/10`. Without this the step was silently discarded and
                    // `5/10 * * * *` meant `5`, an hourly rule wearing a ten-minute one's clothes.
                    // Found by `pmtui-codex`.
                    match has_step {
                        true => (only, hi),
                        false => (only, only),
                    }
                }
            },
        };
        if first > last {
            return Err(format!(
                "{term:?} is not a {name}; write the lower end of a range first"
            ));
        }
        Ok((first..=last)
            .step_by(step as usize)
            .fold(mask, |mask, v| mask | 1 << v))
    })
}

/// One endpoint: a number in range, or a three-letter name where the field has them.
fn value(
    part: &str,
    term: &str,
    name: &str,
    lo: u32,
    hi: u32,
    names: &[&str],
) -> Result<u32, String> {
    let lower = part.to_ascii_lowercase();
    if let Some(index) = names.iter().position(|known| *known == lower) {
        return Ok(lo + index as u32);
    }
    match part.parse::<u32>() {
        Ok(v) if (lo..=hi).contains(&v) => Ok(v),
        Ok(_) => Err(format!("{term:?} is not a {name}; it must be in {lo}-{hi}")),
        Err(_) => Err(format!(
            "{term:?} is not a {name}; write a number in {lo}-{hi}, a name, or *, a-b, a,b or */n"
        )),
    }
}

/// Howard Hinnant's `civil_from_days`: a day index since 1970-01-01 as (year, month, day).
///
/// Shifts the era to start in March so a leap day is the last day of the cycle and needs no
/// special case.
fn civil_from_days(day: i64) -> (i64, u32, u32) {
    let shifted = day + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day_of_month = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    (
        year_of_era + era * 400 + i64::from(month <= 2),
        month as u32,
        day_of_month as u32,
    )
}
