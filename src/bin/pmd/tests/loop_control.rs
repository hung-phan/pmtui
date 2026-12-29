use super::*;

fn report(all_enabled_done: bool, idle_expired: bool) -> agent_manager::daemon::SweepReport {
    agent_manager::daemon::SweepReport {
        all_enabled_done,
        idle_expired,
    }
}

#[test]
fn all_done_precedes_idle_expiry() {
    assert_eq!(
        choose_loop_action(&report(true, true), false),
        LoopAction::AllEnabledDone
    );
}

#[test]
fn idle_expiry_stops_an_otherwise_active_loop() {
    assert_eq!(
        choose_loop_action(&report(false, true), false),
        LoopAction::IdleExpired
    );
}

#[test]
fn active_daemon_without_a_stop_request_continues() {
    assert_eq!(
        choose_loop_action(&report(false, false), false),
        LoopAction::Continue
    );
}

#[test]
fn exit_messages_explain_why_the_daemon_stopped() {
    assert_eq!(
        loop_exit_message(LoopAction::StopRequested),
        Some("pmd: stop requested — leaving project terminals running".to_string())
    );
    assert_eq!(
        loop_exit_message(LoopAction::AllEnabledDone),
        Some("pmd: all enabled projects done".to_string())
    );
    assert_eq!(
        loop_exit_message(LoopAction::IdleExpired),
        Some(format!(
            "pmd: nothing to drive for {}s — exiting (a flip will respawn)",
            agent_manager::daemon::IDLE_EXIT_S
        ))
    );
    assert_eq!(loop_exit_message(LoopAction::Continue), None);
}

/// A SCHEDULED TASK OUTRANKS BOTH EXITS. Residency is decided from session rows, and an entry is not
/// a row, so a fleet of scheduled tasks and nothing else exited at the idle boundary and never fired
/// again. pmd is the only thing that fires an entry, so it has to stay.
/// -> `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no session".
#[test]
fn a_scheduled_task_keeps_the_daemon_past_both_exits() {
    assert_eq!(
        choose_loop_action(&report(false, true), true),
        LoopAction::Continue,
        "the idle boundary must not end a fleet that still has a task to fire"
    );
    assert_eq!(
        choose_loop_action(&report(true, true), true),
        LoopAction::Continue,
        "nor must every session being done"
    );
}

/// AND NOTHING SCHEDULED CHANGES NOTHING. Turning every task off, or deleting the last one, must
/// hand residency straight back to the rows.
#[test]
fn no_scheduled_task_leaves_the_exits_alone() {
    assert_eq!(
        choose_loop_action(&report(true, true), false),
        LoopAction::AllEnabledDone
    );
    assert_eq!(
        choose_loop_action(&report(false, true), false),
        LoopAction::IdleExpired
    );
}
