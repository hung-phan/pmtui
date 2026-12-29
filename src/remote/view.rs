//! Turning one remote session's listing into a row the dashboard already knows how to draw.
//!
//! A synthesized `ProjectView` reuses the pane, the grouping, `j`/`k`, the selection band and
//! `row_hits` — all written against `&ProjectView`, with `App::selected` an index into that one
//! vec. The local working set (`step_id`, `turn_trace`, stops, advice) is left EMPTY rather than
//! invented: nothing here was read from the far host's ledger.
//!
//! `ProjectView::host` being `Some` is the gate every lifecycle action reads.

use crate::job::DecisionCounters;
use crate::registry::Engine;
use crate::view::{Posture, ProjectView, SessionSummary};

/// The posture for a `state` word this build does not know, which a newer remote can send.
///
/// `Running` does not claim the row needs a human, which would cry wolf in the one count a human
/// must trust.
///
/// IT NO LONGER KEEPS THE ROW OUT OF THE IDLE BUCKET, on an UNDRIVEN row. `status_category` answers
/// for an undriven far row from `agent_working` alone, before it reads any posture, so an unknown
/// state word there buckets idle unless that host says the pane is working — which is the safe
/// direction and the same answer a known-but-quiet state word gets. The choice still governs a
/// DRIVEN far row, which keeps the posture arms.
/// → `docs/decisions.md`, "a far row's glyph follows its host's answer".
pub const UNKNOWN_POSTURE: Posture = Posture::Running;

/// One remote session as a dashboard row. `host` is the label drawn, not the ssh target.
pub fn remote_view(host: &str, s: &SessionSummary) -> ProjectView {
    ProjectView {
        schedule: None,
        schedule_fired_day: None,
        id: s.id.clone(),
        host: Some(host.to_string()),
        display_name: s.name.clone(),
        work_summary: None,
        project_name: project_basename(&s.root),
        forked_from: None,
        incomplete_fork: false,
        spawned_by: s.spawned_by.clone(),
        spawned_by_label: s.spawned_by.clone(),
        // A STAGED far job is disabled too, and must not read as finished.
        spawn_staged: s.staged,
        // A far JOB arrives through `session --jobs` (`fleet::fetch_jobs`), never `message --list`.
        // Its commit and branch stay unknown: they name the far host's worktree, which `a` here
        // could not apply, so `a` refuses a remote row instead.
        job: s.job,
        job_commit: None,
        job_branch: None,
        enabled: s.enabled,
        tier: s.tier,
        posture: Posture::from_label(&s.state).unwrap_or(UNKNOWN_POSTURE),
        next_action: s.next_action.clone(),
        step_id: 0,
        last_activity: s.last_activity,
        stops: s.stops.clone(),
        oldest_stop_since: None,
        cadence_s: s.cadence_s,
        mode: s.mode,
        engine: engine_of(&s.engine),
        // NOT the wire's `live`. It is now usually right (`run_list` falls back to `DEFAULT_SOCKET`),
        // but a host whose pmd owns another socket still reports `false`, and so does one
        // for EVERY row that crossed ssh — including a working one. `true` here means NOT KNOWN,
        // and `App::refresh` replaces it with what that host's own tmux listed. Copying the wire's
        // flag made a remote view built anywhere else read as a dead terminal, which is how a
        // working session got called offline once already.
        session_live: true,
        human_attached: s.attached,
        agent_working: s.working,

        // The local working set, left empty (see the module doc). Enumerated rather than
        // defaulted so a new field fails HERE, where someone must decide if a remote row knows it.
        // `stops` is NOT here: the listing carries the questions themselves, so the preview can
        // show what is being asked and `s` can answer it.
        autopilot_events: Vec::new(),
        turn_trace: Vec::new(),
        decision_digest: DecisionCounters::default(),
        advice_inflight: None,
        decider_live: false,
        advice_queue: Vec::new(),
        decider_runs: Vec::new(),
        decider_engine: None,
        decider_model: None,
    }
}

/// [`remote_view`], with `spawned from` naming the parent as ITS row shows it: the label of the
/// sibling in the same host's `listing`, or the raw id once that row is gone — the local rule.
pub fn remote_view_in(host: &str, s: &SessionSummary, listing: &[SessionSummary]) -> ProjectView {
    let mut v = remote_view(host, s);
    v.spawned_by_label = s.spawned_by.as_deref().map(|parent| {
        listing
            .iter()
            .find(|row| row.id == parent)
            .and_then(|row| row.name.as_deref())
            // Normalized HERE too, as the local rule is: the name is another machine's.
            .and_then(|name| crate::registry::normalize_display_name(name).ok().flatten())
            .unwrap_or_else(|| parent.to_string())
    });
    v
}

/// The project directory's basename — all the row shows of a path that is not this machine's.
fn project_basename(root: &str) -> Option<String> {
    std::path::Path::new(root)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
}

/// `default` is the ABSENCE of an engine, not an engine called default.
fn engine_of(engine: &str) -> Option<Engine> {
    match engine {
        "claude" => Some(Engine::Claude),
        "codex" => Some(Engine::Codex),
        _ => None,
    }
}
