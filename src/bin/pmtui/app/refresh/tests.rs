//! The working-vs-idle CONFIRMATION GATE, which is pure and so can be tested without tmux.
//!
//! Moved out of `refresh.rs` but kept beside it: the four things it exercises are private to that
//! module, and this path leaves them reachable without widening what production exposes.

use agent_manager::registry::Engine;

use super::{ACTIVITY_IDLE_CONFIRMATIONS, ActivityObservation, idle_gate_step, merge_activity};

#[test]
fn the_idle_gate_confirms_only_a_byte_stable_transcript() {
    // m76. This is the guard that keeps an idle-at-prompt claude reading idle WITHOUT flipping a
    // WORKING one idle mid-stream (m70 streaming-blindness). The rule: a pane that classifies Idle
    // is only trusted as idle after ACTIVITY_IDLE_CONFIRMATIONS byte-stable observations.

    // First Idle observation ARMS the gate (count 1) but does not yet confirm idle.
    let (fp, c) = idle_gate_step(None, 42);
    assert_eq!((fp, c), (42, 1));
    assert!(
        c < ACTIVITY_IDLE_CONFIRMATIONS,
        "one observation is not idle yet ⇒ still running"
    );

    // A SECOND observation with the SAME fingerprint confirms idle.
    let (fp2, c2) = idle_gate_step(Some((42, 1)), 42);
    assert_eq!((fp2, c2), (42, 2));
    assert!(
        c2 >= ACTIVITY_IDLE_CONFIRMATIONS,
        "two stable observations ⇒ confirmed idle"
    );

    // A CHANGED fingerprint — a streaming transcript growing between captures — RESETS the count,
    // so a mid-stream agent never reaches the threshold and never falsely reads idle.
    let (fp3, c3) = idle_gate_step(Some((42, 5)), 99);
    assert_eq!((fp3, c3), (99, 1));
    assert!(
        c3 < ACTIVITY_IDLE_CONFIRMATIONS,
        "a changed transcript re-arms ⇒ stays running"
    );
}

#[test]
fn live_activity_combines_with_the_hook_in_the_fail_safe_direction() {
    for hook in [None, Some(false), Some(true)] {
        assert_eq!(
            merge_activity(Some(Engine::Claude), hook, ActivityObservation::Missing),
            Some(false),
            "no live pane is idle regardless of stale hook state"
        );
        for active in [
            ActivityObservation::Unreadable,
            ActivityObservation::Busy,
            ActivityObservation::IdleUnconfirmed,
        ] {
            assert_eq!(
                merge_activity(Some(Engine::Claude), hook, active),
                Some(true),
                "a live pane without confirmed idleness stays working: {hook:?} {active:?}"
            );
        }
    }
    assert_eq!(
        merge_activity(
            Some(Engine::Claude),
            Some(true),
            ActivityObservation::IdleConfirmed
        ),
        Some(true),
        "an outstanding hook-backed turn cannot be softened by pixels"
    );
    assert_eq!(
        merge_activity(
            Some(Engine::Claude),
            Some(false),
            ActivityObservation::IdleConfirmed
        ),
        Some(false),
        "a completed turn plus confirmed idle pane is idle"
    );
    assert_eq!(
        merge_activity(
            Some(Engine::Claude),
            None,
            ActivityObservation::IdleConfirmed
        ),
        Some(false),
        "without a hook, stable pane content confirms idle"
    );
    assert_eq!(
        merge_activity(
            Some(Engine::Codex),
            Some(true),
            ActivityObservation::IdleConfirmed
        ),
        Some(false),
        "Codex's stable idle composer overrides a stale optional notify byte"
    );
}

/// A VISIBLY WORKING AGENT OUTRANKS A FROZEN RECORD, and `fresh`/`idle` is as frozen as `needs you`.
///
/// Reported by the human against a session they were watching work: the gate asked only whether the
/// posture needed ATTENTION, so a Standard row mid-turn drew the quiet word. `docs/SPEC.md` already
/// said a working terminal sets the state the dashboard shows.
mod live_work {
    use super::super::live_work_outranks_the_record;
    use agent_manager::registry::Mode;
    use agent_manager::state::Tier;
    use agent_manager::view::Posture;

    fn row(
        posture: Posture,
        tier: Tier,
        working: Option<bool>,
    ) -> agent_manager::view::ProjectView {
        let mut v = crate::tests::view("row", posture, Vec::new());
        v.mode = Mode::AgentLoop;
        v.tier = Some(tier);
        // A LIVE TERMINAL, which the local reading requires: a pane that is gone cannot be working,
        // whatever `agent_working` last said.
        v.session_live = true;
        v.agent_working = working;
        v
    }

    #[test]
    fn a_working_pane_outranks_a_quiet_record_on_an_undriven_row() {
        for posture in [Posture::Fresh, Posture::NeedsYou, Posture::Stuck] {
            assert!(
                live_work_outranks_the_record(&row(posture, Tier::Standard, Some(true))),
                "{posture:?} is frozen on an undriven row, and the pane is working"
            );
        }
    }

    /// A CONFIRMED IDLE PANE, AND A DEAD ONE, LEAVE THE RECORD ALONE.
    #[test]
    fn a_quiet_pane_leaves_the_record_alone() {
        assert!(
            !live_work_outranks_the_record(&row(Posture::Fresh, Tier::Standard, Some(false))),
            "the stability gate confirmed it idle"
        );
        let mut dead = row(Posture::Fresh, Tier::Standard, None);
        dead.session_live = false;
        assert!(
            !live_work_outranks_the_record(&dead),
            "a terminal that is gone cannot be working"
        );
    }

    /// BUT A LIVE PANE THE GATE HAS NOT CLASSIFIED YET IS WORKING, which is the report this fixes:
    /// the human saw `idle` beside a CORRECT filled glyph, because `status_category` counts such a
    /// pane as running and the word demanded `Some(true)`.
    #[test]
    fn an_unclassified_live_pane_reads_working_as_the_glyph_does() {
        let v = row(Posture::Fresh, Tier::Standard, None);
        assert!(live_work_outranks_the_record(&v));
        assert_eq!(
            crate::display::status_category(&v),
            1,
            "and the glyph says the same thing"
        );
    }

    /// A FAR ROW IS ITS HOST'S TO SEE, so not-known is NOT working there — `refresh` blanks a stale
    /// host's rows to `None`, and reading that as work would call every stale row busy.
    #[test]
    fn a_far_row_needs_its_hosts_word_for_it() {
        let mut v = row(Posture::Fresh, Tier::Standard, None);
        v.host = Some("devbox".into());
        assert!(
            !live_work_outranks_the_record(&v),
            "a blanked far row is not evidence of work"
        );
        v.agent_working = Some(true);
        assert!(live_work_outranks_the_record(&v), "its host said so");
    }

    /// ON A DRIVEN ROW THE RECORD IS LIVE, so it is never overridden: pmd advances the ledger there,
    /// and `running` is the word that belongs to a turn it started.
    #[test]
    fn a_driven_row_keeps_its_record() {
        for posture in [Posture::Fresh, Posture::NeedsYou] {
            assert!(
                !live_work_outranks_the_record(&row(posture, Tier::Autopilot, Some(true))),
                "{posture:?} on autopilot is pmd's to move"
            );
        }
    }

    /// AND A POSTURE THAT ALREADY NAMES LIVE WORK IS NOT REWRITTEN, so the override cannot mask a
    /// state that came from somewhere better informed.
    #[test]
    fn a_posture_that_already_names_work_is_left_alone() {
        for posture in [Posture::Working, Posture::Running, Posture::Monitoring] {
            assert!(
                !live_work_outranks_the_record(&row(posture, Tier::Standard, Some(true))),
                "{posture:?} is not a frozen quiet record"
            );
        }
    }
}
