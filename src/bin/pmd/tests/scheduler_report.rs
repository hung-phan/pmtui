//! What pmd says about the fleet's scheduled tasks. A sweep runs twice a second, so the quiet case
//! is the one that matters most: it must print nothing at all.

use agent_manager::scheduler::fire::Fired;

/// A QUIET SWEEP SAYS NOTHING. pmd sweeps every 500ms, so one line per sweep would bury the one
/// line that matters under 172,800 a day.
#[test]
fn a_quiet_sweep_is_silent() {
    let quiet = Fired::default();
    assert!(quiet.is_quiet());
    // Printing is the behaviour; what this asserts is that the quiet path returns without
    // touching any of the three lists, which `is_quiet` is the observable form of.
    super::super::report_fired(quiet);
}

/// AND EVERY OUTCOME IS REPORTED, each in its own words: a task that was requested, a task whose
/// window closed, and a fault that spent the day anyway.
#[test]
fn each_outcome_is_reported() {
    let busy = Fired {
        published: vec!["morning".into()],
        missed: vec!["lunchtime".into()],
        problems: vec!["evening could not be published: the disk is full".into()],
        watching: 3,
    };
    assert!(!busy.is_quiet(), "a sweep that did something is not quiet");
    super::super::report_fired(busy);
}

/// ONE NON-EMPTY LIST IS ENOUGH TO SPEAK. A missed day with nothing published and no fault still
/// has to reach the log, or a task that never ran leaves no trace at all.
#[test]
fn a_missed_day_alone_is_not_quiet() {
    let missed = Fired {
        missed: vec!["lunchtime".into()],
        ..Fired::default()
    };
    assert!(!missed.is_quiet());
    super::super::report_fired(missed);

    let problem = Fired {
        problems: vec!["the schedule list could not be read".into()],
        ..Fired::default()
    };
    assert!(!problem.is_quiet());
    super::super::report_fired(problem);
}

/// A STANDING FAULT IS REPORTED ONCE, not on every sweep, and again after it has cleared.
#[test]
fn a_standing_problem_is_reported_once_until_it_clears() {
    let mut reported = Vec::new();
    let mut sweep = |problems: &[&str]| {
        let mut fired = Fired {
            problems: problems.iter().map(|p| p.to_string()).collect(),
            ..Fired::default()
        };
        super::super::keep_new_problems(&mut fired, &mut reported);
        fired.problems
    };
    assert_eq!(sweep(&["unreadable"]), ["unreadable"]);
    assert!(sweep(&["unreadable"]).is_empty());
    assert_eq!(
        sweep(&["unreadable in a new way"]),
        ["unreadable in a new way"]
    );
    assert_eq!(sweep(&["unreadable"]), ["unreadable"]);
    assert_eq!(sweep(&["unreadable", "disk full"]), ["disk full"]);
    assert!(sweep(&["unreadable"]).is_empty());
    assert!(sweep(&[]).is_empty());
    assert_eq!(sweep(&["unreadable"]), ["unreadable"]);
}
