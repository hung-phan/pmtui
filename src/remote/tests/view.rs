//! A remote listing becoming a row, and the round-trip that keeps the two sides honest.

use crate::registry::Engine;
use crate::remote::fleet::parse_listing;
use crate::remote::view::{UNKNOWN_POSTURE, remote_view};
use crate::view::{Posture, SessionSummary};

/// THE ANTI-DRIFT TEST. `SessionSummary::state` is `posture.label()`, so every variant must come
/// back through `from_label`. A new `Posture` with no arm there would read as `UNKNOWN_POSTURE`
/// on every remote row, silently.
#[test]
fn every_posture_survives_the_wire() {
    for p in [
        Posture::Fresh,
        Posture::Working,
        Posture::Monitoring,
        Posture::NeedsYou,
        Posture::Running,
        Posture::Stuck,
        Posture::Done,
    ] {
        assert_eq!(
            Posture::from_label(p.label()),
            Some(p),
            "{} did not round-trip",
            p.label()
        );
    }
}

/// A word this build does not know is NOT guessed as idle, and not as needs-you either.
#[test]
fn an_unknown_state_word_is_neither_idle_nor_alarming() {
    assert_eq!(Posture::from_label("transcendent"), None);
    let v = remote_view("devbox", &summary(|s| s.state = "transcendent".into()));
    assert_eq!(v.posture, UNKNOWN_POSTURE);
    assert!(
        !v.posture.needs_attention(),
        "an unknown word must not cry wolf in NEEDS YOU"
    );
}

/// A needy remote row lands in the section a human trusts.
#[test]
fn a_needy_remote_row_keeps_its_urgency() {
    let v = remote_view("devbox", &summary(|s| s.state = "needs you".into()));
    assert_eq!(v.posture, Posture::NeedsYou);
    assert!(v.posture.needs_attention());
}

/// THE GATE every refusal reads.
#[test]
fn a_remote_row_is_marked_with_its_host() {
    let v = remote_view("devbox", &summary(|_| {}));
    assert_eq!(v.host.as_deref(), Some("devbox"));
}

/// The row shows the directory's basename; the full remote path is not this machine's.
#[test]
fn the_project_name_is_the_basename() {
    let v = remote_view("h", &summary(|s| s.root = "/workplace/me/blackbolt".into()));
    assert_eq!(v.project_name.as_deref(), Some("blackbolt"));
}

/// `default` is the ABSENCE of an engine, not an engine called default.
#[test]
fn the_engine_word_maps_or_is_absent() {
    assert_eq!(
        remote_view("h", &summary(|s| s.engine = "claude".into())).engine,
        Some(Engine::Claude)
    );
    assert_eq!(
        remote_view("h", &summary(|s| s.engine = "codex".into())).engine,
        Some(Engine::Codex)
    );
    assert_eq!(
        remote_view("h", &summary(|s| s.engine = "default".into())).engine,
        None
    );
}

/// THE LOCAL WORKING SET STAYS EMPTY. Nothing here was read from the far host's ledger, so
/// nothing here may claim to have been.
#[test]
fn the_local_working_set_is_not_invented() {
    let v = remote_view("devbox", &summary(|_| {}));
    assert!(v.stops.is_empty());
    assert!(v.autopilot_events.is_empty());
    assert!(v.turn_trace.is_empty());
    assert!(v.advice_queue.is_empty());
    assert!(v.decider_runs.is_empty());
    assert_eq!(v.step_id, 0);
    assert_eq!(v.cadence_s, None);
    assert!(!v.decider_live);
    assert_eq!(v.oldest_stop_since, None);
}

/// A real document end to end: the bytes a remote host prints become a row.
#[test]
fn a_real_listing_becomes_rows() {
    let doc = r#"{"registry":"/r","sessions":[
      {"id":"prototypes","name":"prototypes","root":"/workplace/me/personal/prototypes",
       "engine":"claude","job":false,"enabled":false,"mode":"agent_loop",
       "state":"needs you","needs_you":true,"next_action":"you drive it",
       "working_confirmed":false,"attached":false,"live":false,"self":false}]}"#;
    let sessions = parse_listing(doc).unwrap();
    let v = remote_view("devbox", &sessions[0]);
    assert_eq!(v.id, "prototypes");
    assert_eq!(v.label(), "prototypes");
    assert_eq!(v.host.as_deref(), Some("devbox"));
    assert_eq!(v.posture, Posture::NeedsYou);
    assert!(!v.enabled, "a paused remote row stays paused");
}

/// A minimal summary, mutated per test.
fn summary(f: impl FnOnce(&mut SessionSummary)) -> SessionSummary {
    let doc = r#"{"registry":"/r","sessions":[
      {"id":"alpha","root":"/w/alpha","engine":"claude","job":false,"enabled":true,
       "mode":"agent_loop","state":"fresh","needs_you":false,"next_action":"",
       "working_confirmed":false,"attached":false,"live":false,"self":false}]}"#;
    let mut s = parse_listing(doc).unwrap().remove(0);
    f(&mut s);
    s
}

/// A FAR JOB IS A JOB ROW, so the dashboard's job rules (no message, `a`) apply to it; its commit
/// and branch name the far worktree and stay unknown here.
#[test]
fn a_far_job_is_drawn_as_a_job() {
    let v = remote_view("devbox", &summary(|s| s.job = true));
    assert!(v.job);
    assert_eq!(v.job_commit, None);
    assert_eq!(v.job_branch, None);
    assert!(!remote_view("devbox", &summary(|_| {})).job);
}

/// A FAR CHILD NAMES ITS PARENT as the parent's row shows it, and falls back to the id once that
/// row is gone from the listing.
#[test]
fn a_far_child_names_its_parent_by_label() {
    use crate::remote::view::remote_view_in;
    let parent = summary(|s| {
        s.id = "alpha".into();
        s.name = Some("conductor".into());
    });
    let child = summary(|s| {
        s.id = "kid-1".into();
        s.job = true;
        s.spawned_by = Some("alpha".into());
    });
    let listing = vec![parent.clone(), child.clone()];
    let v = remote_view_in("devbox", &child, &listing);
    assert_eq!(v.spawned_by_label.as_deref(), Some("conductor"));
    assert_eq!(
        v.spawned_by.as_deref(),
        Some("alpha"),
        "the address is still the id"
    );
    let orphan = remote_view_in("devbox", &child, std::slice::from_ref(&child));
    assert_eq!(orphan.spawned_by_label.as_deref(), Some("alpha"));
    assert_eq!(
        remote_view_in("devbox", &parent, &listing).spawned_by_label,
        None
    );
}

/// A STAGED FAR JOB crosses as staged, so it reads as being created rather than finished; an older
/// host omits the field and reads as not staged, and a false one is not written at all.
#[test]
fn a_staged_far_job_is_drawn_as_staged() {
    let staged = remote_view(
        "devbox",
        &summary(|s| {
            s.job = true;
            s.enabled = false;
            s.staged = true;
        }),
    );
    assert!(staged.spawn_staged);
    assert!(!remote_view("devbox", &summary(|_| {})).spawn_staged);
    let plain = serde_json::to_string(&summary(|_| {})).unwrap();
    assert!(!plain.contains("staged"), "{plain}");
    let back: SessionSummary =
        serde_json::from_str(&serde_json::to_string(&summary(|s| s.staged = true)).unwrap())
            .unwrap();
    assert!(back.staged);
}
